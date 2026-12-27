//! SQLite persistence: migrations, integrity checks, backup and restore.
use crate::error::{Error, Result};
use rusqlite::{backup::Backup, params, Connection, OpenFlags};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::Duration,
};

/// Append only. Never edit a migration that has shipped.
const MIGRATIONS: &[&str] = &[
    r#"
    CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
    CREATE TABLE conversations(
      id INTEGER PRIMARY KEY, title TEXT NOT NULL, folder TEXT NOT NULL DEFAULT '', pinned INTEGER NOT NULL DEFAULT 0,
      provider TEXT, model TEXT, parent_id INTEGER, temporary INTEGER NOT NULL DEFAULT 0,
      created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
    CREATE INDEX conversations_updated ON conversations(pinned DESC, updated_at DESC);
    CREATE TABLE messages(
      id INTEGER PRIMARY KEY, conversation_id INTEGER NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
      role TEXT NOT NULL CHECK(role IN ('user','assistant')), content TEXT NOT NULL, reasoning TEXT NOT NULL DEFAULT '',
      status TEXT NOT NULL DEFAULT 'ok', error TEXT, provider TEXT, model TEXT,
      tokens_in INTEGER, tokens_out INTEGER, latency_ms INTEGER, first_token_ms INTEGER,
      attachments TEXT NOT NULL DEFAULT '[]', tools TEXT NOT NULL DEFAULT '[]', created_at INTEGER NOT NULL);
    CREATE INDEX messages_conversation ON messages(conversation_id, id);
    CREATE INDEX messages_created ON messages(created_at);
    CREATE TABLE activity(
      id INTEGER PRIMARY KEY, ts INTEGER NOT NULL, source TEXT NOT NULL, category TEXT NOT NULL,
      level TEXT NOT NULL DEFAULT 'info', icon TEXT NOT NULL DEFAULT '', title TEXT NOT NULL, detail TEXT NOT NULL DEFAULT '');
    CREATE INDEX activity_ts ON activity(ts DESC);
    CREATE TABLE tasks(
      id INTEGER PRIMARY KEY, title TEXT NOT NULL, detail TEXT NOT NULL DEFAULT '', status TEXT NOT NULL DEFAULT 'pending',
      source TEXT NOT NULL DEFAULT 'user', due_at INTEGER, created_at INTEGER NOT NULL, finished_at INTEGER);
    CREATE TABLE reminders(
      id INTEGER PRIMARY KEY, text TEXT NOT NULL, due_at INTEGER NOT NULL, repeat TEXT NOT NULL DEFAULT 'none',
      done INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL);
    CREATE TABLE notes(id INTEGER PRIMARY KEY, title TEXT NOT NULL, body TEXT NOT NULL DEFAULT '', created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
    CREATE TABLE prompts(id INTEGER PRIMARY KEY, title TEXT NOT NULL, body TEXT NOT NULL, created_at INTEGER NOT NULL);
    CREATE TABLE memories(id INTEGER PRIMARY KEY, text TEXT NOT NULL, created_at INTEGER NOT NULL);
    CREATE TABLE workflows(
      id INTEGER PRIMARY KEY, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', steps TEXT NOT NULL DEFAULT '[]',
      created_at INTEGER NOT NULL, last_run INTEGER);
    CREATE TABLE providers(
      id TEXT PRIMARY KEY, kind TEXT NOT NULL, name TEXT NOT NULL, base_url TEXT NOT NULL, created_at INTEGER NOT NULL);
    CREATE TABLE metrics(
      ts INTEGER PRIMARY KEY, cpu REAL NOT NULL, mem REAL NOT NULL, disk REAL NOT NULL, disk_active REAL,
      net_down REAL NOT NULL, net_up REAL NOT NULL, battery REAL, gpu REAL, temp REAL);
    CREATE TABLE health(ts INTEGER NOT NULL, provider TEXT NOT NULL, ok INTEGER NOT NULL);
    CREATE INDEX health_ts ON health(ts);
    "#,
    r#"
    CREATE TABLE kb_folders(id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, added_at INTEGER NOT NULL);
    CREATE TABLE kb_docs(
      id INTEGER PRIMARY KEY, folder_id INTEGER NOT NULL REFERENCES kb_folders(id) ON DELETE CASCADE,
      path TEXT NOT NULL UNIQUE, mtime INTEGER NOT NULL, size INTEGER NOT NULL);
    CREATE VIRTUAL TABLE kb_fts USING fts5(body, doc_id UNINDEXED, tokenize='unicode61 remove_diacritics 2');
    CREATE TRIGGER kb_docs_delete AFTER DELETE ON kb_docs BEGIN DELETE FROM kb_fts WHERE doc_id = old.id; END;
    "#,
    r#"
    ALTER TABLE messages ADD COLUMN starred INTEGER NOT NULL DEFAULT 0;
    CREATE INDEX messages_starred ON messages(starred) WHERE starred=1;
    CREATE TABLE focus(id INTEGER PRIMARY KEY, started_at INTEGER NOT NULL, minutes INTEGER NOT NULL, label TEXT NOT NULL DEFAULT '');
    "#,
    r#"
    CREATE TABLE calendars(
      id INTEGER PRIMARY KEY, name TEXT NOT NULL, hue INTEGER NOT NULL DEFAULT 205, kind TEXT NOT NULL, host TEXT NOT NULL DEFAULT '',
      visible INTEGER NOT NULL DEFAULT 1, alert INTEGER NOT NULL DEFAULT -1, synced_at INTEGER, error TEXT NOT NULL DEFAULT '', created_at INTEGER NOT NULL);
    CREATE TABLE events(
      id INTEGER PRIMARY KEY, calendar_id INTEGER NOT NULL REFERENCES calendars(id) ON DELETE CASCADE, uid TEXT NOT NULL,
      title TEXT NOT NULL, place TEXT NOT NULL DEFAULT '', note TEXT NOT NULL DEFAULT '', url TEXT NOT NULL DEFAULT '',
      start_at INTEGER NOT NULL, end_at INTEGER NOT NULL, all_day INTEGER NOT NULL DEFAULT 0, zone TEXT NOT NULL DEFAULT '',
      rule TEXT NOT NULL DEFAULT '', skip TEXT NOT NULL DEFAULT '[]', also TEXT NOT NULL DEFAULT '[]', instead INTEGER,
      cancelled INTEGER NOT NULL DEFAULT 0, alarm INTEGER, updated_at INTEGER NOT NULL);
    CREATE INDEX events_calendar ON events(calendar_id, uid);
    CREATE TABLE plugins(
      id TEXT PRIMARY KEY, source TEXT NOT NULL, manifest TEXT NOT NULL, enabled INTEGER NOT NULL DEFAULT 1, trusted INTEGER NOT NULL DEFAULT 0,
      options TEXT NOT NULL DEFAULT '{}', tools TEXT NOT NULL DEFAULT '[]', error TEXT NOT NULL DEFAULT '', created_at INTEGER NOT NULL);
    "#,
];

pub struct Db {
    conn: Mutex<Connection>,
    path: PathBuf,
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn configure(c: &Connection) -> Result<()> {
    c.busy_timeout(Duration::from_secs(5))?;
    c.pragma_update(None, "journal_mode", "WAL")?;
    c.pragma_update(None, "synchronous", "NORMAL")?;
    c.pragma_update(None, "foreign_keys", "ON")?;
    Ok(())
}

pub fn migrate(c: &mut Connection) -> Result<()> {
    let have: usize = c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
    if have > MIGRATIONS.len() {
        return Err(Error::Other("This data was created by a newer version of NEXUS. Update NEXUS to open it.".into()));
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(have) {
        let tx = c.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

fn healthy(c: &Connection) -> bool {
    c.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0)).map(|s| s == "ok").unwrap_or(false)
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

impl Db {
    /// Opens the database. A corrupt file is set aside, never deleted, and a fresh one is started.
    /// Returns the path of the preserved file when that happens.
    pub fn open(path: &Path) -> Result<(Self, Option<PathBuf>)> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut quarantined = None;
        let open = || -> Result<Connection> {
            let c = Connection::open(path)?;
            configure(&c)?;
            Ok(c)
        };
        let mut conn = match open() {
            Ok(c) if healthy(&c) => c,
            other => {
                drop(other);
                let keep = sidecar(path, &format!(".corrupt-{}", now()));
                std::fs::rename(path, &keep)?;
                for s in ["-wal", "-shm"] {
                    let _ = std::fs::rename(sidecar(path, s), sidecar(&keep, s));
                }
                quarantined = Some(keep);
                open()?
            }
        };
        migrate(&mut conn)?;
        // A reply that was streaming when the app stopped can never complete.
        conn.execute("UPDATE messages SET status='cancelled' WHERE status='streaming'", [])?;
        Ok((Self { conn: Mutex::new(conn), path: path.to_path_buf() }, quarantined))
    }

    pub fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn backup_to(&self, dest: &Path) -> Result<()> {
        let src = self.lock();
        let mut dst = Connection::open(dest)?;
        Backup::new(&src, &mut dst)?.run_to_completion(200, Duration::from_millis(1), None)?;
        Ok(())
    }

    /// Validates a backup completely before touching live data, then replaces it.
    pub fn restore_from(&self, src: &Path) -> Result<()> {
        let check = Connection::open_with_flags(src, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let version: i64 = check.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let known: i64 = check.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('conversations','messages','settings')",
            [],
            |r| r.get(0),
        )?;
        if !healthy(&check) || known != 3 || version < 1 || version as usize > MIGRATIONS.len() {
            return Err(Error::invalid("That file is not a usable NEXUS backup."));
        }
        let safety = sidecar(&self.path, ".before-restore");
        self.backup_to(&safety)?;
        let mut live = self.lock();
        Backup::new(&check, &mut live)?.run_to_completion(200, Duration::from_millis(1), None)?;
        migrate(&mut live)
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        use rusqlite::OptionalExtension;
        Ok(self.lock().query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0)).optional()?)
    }
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.lock().execute(
            "INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_from_every_older_version() {
        for start in 0..MIGRATIONS.len() {
            let mut c = Connection::open_in_memory().unwrap();
            for (i, sql) in MIGRATIONS.iter().enumerate().take(start) {
                c.execute_batch(sql).unwrap();
                c.pragma_update(None, "user_version", (i + 1) as i64).unwrap();
            }
            migrate(&mut c).unwrap();
            let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
            assert_eq!(v as usize, MIGRATIONS.len());
        }
    }

    #[test]
    fn upgrade_keeps_existing_rows() {
        let mut c = Connection::open_in_memory().unwrap();
        c.execute_batch(MIGRATIONS[0]).unwrap();
        c.pragma_update(None, "user_version", 1).unwrap();
        c.execute("INSERT INTO conversations(title,created_at,updated_at) VALUES('kept',1,1)", []).unwrap();
        migrate(&mut c).unwrap();
        let t: String = c.query_row("SELECT title FROM conversations", [], |r| r.get(0)).unwrap();
        assert_eq!(t, "kept");
    }

    #[test]
    fn refuses_data_from_a_newer_version() {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "user_version", 999).unwrap();
        assert!(migrate(&mut c).is_err());
    }

    #[test]
    fn corrupt_file_is_preserved_and_replaced() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("nexus.db");
        std::fs::write(&p, vec![7u8; 8192]).unwrap();
        let (db, kept) = Db::open(&p).unwrap();
        assert_eq!(std::fs::read(kept.unwrap()).unwrap(), vec![7u8; 8192]);
        db.set_setting("a", "b").unwrap();
        assert_eq!(db.get_setting("a").unwrap().as_deref(), Some("b"));
    }

    #[test]
    fn backup_and_restore_round_trip() {
        let d = tempfile::tempdir().unwrap();
        let (db, _) = Db::open(&d.path().join("a.db")).unwrap();
        db.set_setting("k", "original").unwrap();
        let b = d.path().join("backup.db");
        db.backup_to(&b).unwrap();
        db.set_setting("k", "changed").unwrap();
        db.restore_from(&b).unwrap();
        assert_eq!(db.get_setting("k").unwrap().as_deref(), Some("original"));
    }

    #[test]
    fn restore_rejects_foreign_files_and_keeps_data() {
        let d = tempfile::tempdir().unwrap();
        let (db, _) = Db::open(&d.path().join("a.db")).unwrap();
        db.set_setting("k", "v").unwrap();
        let other = d.path().join("other.db");
        Connection::open(&other).unwrap().execute_batch("CREATE TABLE x(y)").unwrap();
        assert!(db.restore_from(&other).is_err());
        std::fs::write(&other, b"not a database at all").unwrap();
        assert!(db.restore_from(&other).is_err());
        assert_eq!(db.get_setting("k").unwrap().as_deref(), Some("v"));
    }
}
