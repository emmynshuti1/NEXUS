//! Folders the user authorises. They are the only places tools may read, and are indexed locally with SQLite FTS5.
use crate::{db::now, documents, error::{Error, Result}, settings::floor_char, state::AppState};
use rusqlite::params;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Serialize)]
pub struct Folder {
    pub id: i64,
    pub path: String,
    pub docs: i64,
}
#[derive(Debug, Serialize)]
pub struct Hit {
    pub path: String,
    pub name: String,
    pub snippet: String,
}

const MAX_DOCS: usize = 5000;
const MAX_DOC: u64 = 15 * 1024 * 1024;

pub fn folders(st: &AppState) -> Result<Vec<Folder>> {
    let c = st.db.lock();
    let mut q = c.prepare("SELECT f.id,f.path,(SELECT count(*) FROM kb_docs d WHERE d.folder_id=f.id) FROM kb_folders f ORDER BY f.path")?;
    let r = q.query_map([], |r| Ok(Folder { id: r.get(0)?, path: r.get(1)?, docs: r.get(2)? }))?.collect::<rusqlite::Result<_>>()?;
    Ok(r)
}

pub fn add(st: &AppState, p: &Path) -> Result<()> {
    let p = p.canonicalize()?;
    if !p.is_dir() {
        return Err(Error::invalid("Choose a folder."));
    }
    let sys = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    if p.parent().is_none() || plain(&p).to_lowercase().starts_with(&sys.to_lowercase()) {
        return Err(Error::invalid("Choose a specific folder, not a whole drive or a Windows folder."));
    }
    st.db.lock().execute("INSERT OR IGNORE INTO kb_folders(path,added_at) VALUES(?1,?2)", params![plain(&p), now()])?;
    Ok(())
}

pub fn remove(st: &AppState, id: i64) -> Result<()> {
    st.db.lock().execute("DELETE FROM kb_folders WHERE id=?1", [id])?;
    Ok(())
}

/// Windows canonical paths start with \\?\, which people and other programs do not expect.
pub fn plain(p: &Path) -> String {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\UNC\") {
        Some(r) => format!(r"\\{r}"),
        None => s.strip_prefix(r"\\?\").unwrap_or(&s).to_string(),
    }
}

/// Resolves a path and proves that it is inside an authorised folder. Links and `..` are resolved first.
pub fn authorize(st: &AppState, path: &str) -> Result<PathBuf> {
    let deny = || Error::Denied("That file is outside the folders you have authorised in Settings, Privacy.".into());
    let real = Path::new(path).canonicalize().map_err(|_| Error::NotFound("That file was not found.".into()))?;
    let ok = st.picked.lock().unwrap_or_else(|p| p.into_inner()).contains(&real) || folders(st)?.iter().any(|f| Path::new(&f.path).canonicalize().is_ok_and(|root| real.starts_with(root)));
    if ok { Ok(PathBuf::from(plain(&real))) } else { Err(deny()) }
}

pub fn walk(root: &Path, cancel: &CancellationToken, mut each: impl FnMut(&Path, &std::fs::Metadata) -> bool) {
    const SKIP: &[&str] = &["node_modules", "target", "__pycache__", "venv", "dist", "build", "$RECYCLE.BIN"];
    let mut stack = vec![(root.to_path_buf(), 0)];
    let mut seen = 0usize;
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            seen += 1;
            if cancel.is_cancelled() || seen > 200_000 {
                return;
            }
            // file_type does not follow links, so loops and escapes are impossible
            let Ok(t) = e.file_type() else { continue };
            let n = e.file_name().to_string_lossy().to_string();
            if t.is_dir() {
                if depth < 12 && !n.starts_with('.') && !SKIP.contains(&n.as_str()) {
                    stack.push((e.path(), depth + 1));
                }
            } else if t.is_file() {
                if let Ok(m) = e.metadata() {
                    if !each(&e.path(), &m) {
                        return;
                    }
                }
            }
        }
    }
}

/// Brings the index up to date. Unchanged files are skipped, vanished ones removed. Returns (documents, unreadable).
pub fn index(st: &AppState, cancel: &CancellationToken, mut progress: impl FnMut(usize)) -> Result<(usize, usize)> {
    let (mut total, mut bad) = (0, 0);
    for f in folders(st)? {
        let mut files = vec![];
        walk(Path::new(&f.path), cancel, |p, m| {
            if documents::is_document(p) && m.len() <= MAX_DOC {
                let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64);
                files.push((plain(p), t, m.len() as i64));
            }
            files.len() < MAX_DOCS
        });
        let known: std::collections::HashMap<String, (i64, i64)> = {
            let c = st.db.lock();
            let mut q = c.prepare("SELECT path,id,mtime FROM kb_docs WHERE folder_id=?1")?;
            let r = q.query_map([f.id], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.collect::<rusqlite::Result<_>>()?;
            r
        };
        for (path, mtime, size) in &files {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            total += 1;
            if known.get(path).is_some_and(|k| k.1 == *mtime) {
                continue;
            }
            let Ok(mut body) = documents::extract_text(Path::new(path)) else {
                bad += 1;
                continue;
            };
            body.truncate(floor_char(&body, 1_000_000));
            let mut c = st.db.lock();
            let tx = c.transaction()?;
            tx.execute("DELETE FROM kb_docs WHERE path=?1", [path])?;
            tx.execute("INSERT INTO kb_docs(folder_id,path,mtime,size) VALUES(?1,?2,?3,?4)", params![f.id, path, mtime, size])?;
            let id = tx.last_insert_rowid();
            let name = Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            tx.execute("INSERT INTO kb_fts(body,doc_id) VALUES(?1,?2)", params![format!("{name}\n{body}"), id])?;
            tx.commit()?;
            drop(c);
            progress(total);
        }
        let live: std::collections::HashSet<&String> = files.iter().map(|f| &f.0).collect();
        let c = st.db.lock();
        for (p, (id, _)) in &known {
            if !live.contains(p) {
                c.execute("DELETE FROM kb_docs WHERE id=?1", [id])?;
            }
        }
    }
    Ok((total, bad))
}

/// Plain words become a safe FTS query. Operators typed by a person or a model have no special meaning.
fn fts_query(s: &str) -> Option<String> {
    let w: Vec<String> = s.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 1).take(16).map(|w| format!("\"{w}\"*")).collect();
    (!w.is_empty()).then(|| w.join(" OR "))
}

pub fn search(st: &AppState, text: &str, limit: u32) -> Result<Vec<Hit>> {
    let Some(q) = fts_query(text) else { return Ok(vec![]) };
    let c = st.db.lock();
    let mut s = c.prepare(
        "SELECT d.path, snippet(kb_fts,0,'','',' … ',48) FROM kb_fts JOIN kb_docs d ON d.id=kb_fts.doc_id WHERE kb_fts MATCH ?1 ORDER BY rank LIMIT ?2",
    )?;
    let r = s
        .query_map(params![q, limit.min(50)], |r| {
            let path: String = r.get(0)?;
            Ok(Hit { name: path.rsplit('\\').next().unwrap_or("").into(), path, snippet: r.get(1)? })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    #[test]
    fn index_search_and_boundaries() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("docs");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("sub/budget.md"), "The quarterly budget is about penguins.").unwrap();
        std::fs::write(root.join("b.txt"), "unrelated").unwrap();
        std::fs::write(d.path().join("secret.txt"), "secret").unwrap();
        let (db, _) = Db::open(&d.path().join("t.db")).unwrap();
        let st = AppState::new(db, d.path().into());
        add(&st, &root).unwrap();
        let no = CancellationToken::new();
        assert_eq!(index(&st, &no, |_| {}).unwrap(), (2, 0));
        assert_eq!(search(&st, "penguin", 5).unwrap()[0].name, "budget.md");
        for odd in ["\" OR *", "AND NOT (", "a:b^c", ""] {
            search(&st, odd, 5).unwrap();
        }
        // outside, and escaping with ..
        assert!(authorize(&st, root.join("b.txt").to_str().unwrap()).is_ok());
        assert!(authorize(&st, d.path().join("secret.txt").to_str().unwrap()).is_err());
        assert!(authorize(&st, root.join("..\\secret.txt").to_str().unwrap()).is_err());
        std::fs::remove_file(root.join("sub/budget.md")).unwrap();
        index(&st, &no, |_| {}).unwrap();
        assert!(search(&st, "penguin", 5).unwrap().is_empty());
        assert!(add(&st, Path::new("C:\\")).is_err());
        let id = folders(&st).unwrap()[0].id;
        remove(&st, id).unwrap();
        assert!(authorize(&st, root.join("b.txt").to_str().unwrap()).is_err());
    }
}
