//! What the preview shows of a file: pictures, pages, tables, slides, texts with their form, recordings and archives.
//! Only files the user has attached can be shown. Nothing in them is executed and nothing leaves this computer.
use crate::{
    conversations::{self, Attachment},
    documents, formats, pictures,
    error::{Error, Result},
    state::AppState,
};
use base64::{prelude::BASE64_STANDARD as B64, Engine};
use quick_xml::events::{BytesStart, Event};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

/// An attachment that waits in the message field, or one of a message.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Source {
    Waiting { id: u64 },
    Sent { message: i64, index: usize },
}
impl Source {
    pub fn load(&self, st: &AppState, waiting: impl Fn(u64) -> Option<Attachment>) -> Result<Attachment> {
        match self {
            Source::Waiting { id } => waiting(*id),
            Source::Sent { message, index } => conversations::message_by_id(st, *message)?.attachments.get(*index).cloned(),
        }
        .ok_or_else(|| Error::NotFound("That attachment is no longer there.".into()))
    }
}

const LARGEST: u64 = 300 * 1024 * 1024;
const ROWS: usize = 5000;
const COLUMNS: usize = 80;

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct Run {
    pub x: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub b: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub i: bool,
}
/// A part of a text document.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum Block {
    Head { level: u8, text: String },
    Text { runs: Vec<Run>, list: bool },
    Table { rows: Vec<Vec<String>> },
    Picture { entry: String },
}
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct Slide {
    pub title: String,
    pub lines: Vec<String>,
    pub pictures: Vec<String>,
    pub notes: String,
}

fn there(a: &Attachment) -> Option<PathBuf> {
    a.path.as_deref().map(PathBuf::from).filter(|p| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= LARGEST))
}
/// The bytes of the file as it is now. The last one is kept, because its pages are asked for one by one.
fn bytes_of(a: &Attachment) -> Result<Arc<Vec<u8>>> {
    type Last = Option<(PathBuf, Option<std::time::SystemTime>, Arc<Vec<u8>>)>;
    static LAST: Mutex<Last> = Mutex::new(None);
    if let Some(p) = there(a) {
        let when = std::fs::metadata(&p)?.modified().ok();
        let mut l = LAST.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(x) = l.as_ref().filter(|x| x.0 == p && x.1 == when) {
            return Ok(x.2.clone());
        }
        let b = Arc::new(std::fs::read(&p)?);
        *l = Some((p, when, b.clone()));
        return Ok(b);
    }
    match &a.image {
        Some(i) => B64.decode(&i.data).map(Arc::new).map_err(|_| Error::invalid("That picture could not be read. It may be damaged, or Windows has no reader for this type.")),
        None => Err(Error::NotFound("The file has been moved or deleted. NEXUS still has the text it read from it.".into())),
    }
}

fn view_of(e: &str, a: &Attachment, here: bool) -> &'static str {
    match e {
        _ if a.image.is_some() => "image",
        "pdf" if here => "pages",
        "docx" | "docm" | "dotx" if here => "doc",
        "pptx" | "pptm" | "ppsx" if here => "slides",
        "xlsx" | "xlsm" | "xltx" | "xlsb" | "xls" | "ods" | "csv" | "tsv" if here => "table",
        "zip" | "jar" | "apk" | "cbz" if here => "archive",
        _ if documents::MEDIA.contains(&e) => if here { "media" } else { "text" },
        "md" | "markdown" => "markdown",
        _ if CODE.contains(&e) => "code",
        _ => "text",
    }
}
const CODE: &[&str] = &[
    "json", "jsonl", "yaml", "yml", "toml", "ini", "cfg", "xml", "xsd", "xsl", "html", "htm", "css", "scss", "sass", "less", "js", "cjs", "mjs", "ts", "tsx", "jsx", "py", "rs", "go", "java", "kt", "kts", "c", "h", "cpp", "hpp",
    "cc", "cs", "vb", "rb", "php", "pl", "sql", "sh", "bash", "ps1", "bat", "cmd", "swift", "m", "r", "jl", "ex", "exs", "erl", "hs", "ml", "clj", "scala", "groovy", "tex", "vue", "svelte", "astro", "dart", "lua", "gradle", "svg",
    "graphql", "proto", "tf", "diff", "patch", "asm", "pas", "sol", "zig", "nim", "dockerfile", "makefile", "cmake", "reg", "log", "ipynb",
];

/// Everything about a file except its large parts, which the interface asks for when they are seen.
pub fn open(a: &Attachment) -> Result<Value> {
    let e = documents::ext(Path::new(&a.name));
    let file = there(a);
    let view = view_of(&e, a, file.is_some());
    let mut v = json!({"name": a.name, "ending": e, "kind": a.kind, "size": a.size, "view": view, "here": file.is_some(), "text": a.text, "truncated": a.truncated,
        "changed": file.as_ref().and_then(|p| std::fs::metadata(p).ok()?.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64)});
    // A file that cannot be shown in its own form is still shown as the text that was read from it.
    let mut put = |k: &str, r: Result<Value>| match r {
        Ok(x) => v[k] = x,
        Err(e) => {
            tracing::warn!("preview {view}: {}", e.code());
            v["view"] = json!("text");
        }
    };
    match view {
        "pages" => put("pages", bytes_of(a).and_then(|b| pictures::pdf_sizes(b.to_vec())).map(|s| json!(s))),
        "doc" => put("blocks", bytes_of(a).and_then(|b| document(b.to_vec())).map(|b| json!(b))),
        "slides" => put("slides", bytes_of(a).and_then(|b| slides(b.to_vec())).map(|s| json!(s))),
        "table" => put("sheets", bytes_of(a).and_then(|b| tables(&e, b.to_vec())).map(|l| {
            json!(l.into_iter().map(|s| {
                let (total, wide) = (s.rows.len(), s.rows.iter().map(Vec::len).max().unwrap_or(0));
                json!({"name": s.name, "total": total, "columns": wide, "rows": s.rows.into_iter().take(ROWS).map(|mut r| { r.truncate(COLUMNS); r }).collect::<Vec<_>>()})
            }).collect::<Vec<_>>())
        })),
        "archive" => put("entries", bytes_of(a).and_then(|b| formats::unzip(b.to_vec(), "archive")).map(|mut z| {
            let n = z.len();
            json!((0..n.min(3000)).filter_map(|i| { let f = z.by_index(i).ok()?; (!f.is_dir()).then(|| json!({"name": f.name().map(|n| n.to_string()).unwrap_or_default(), "size": f.size()})) }).collect::<Vec<_>>())
        })),
        _ => {}
    }
    Ok(v)
}
/// The file itself, or one entry of it, such as a picture in a Word document.
pub fn bytes(a: &Attachment, entry: Option<&str>) -> Result<Vec<u8>> {
    let b = bytes_of(a)?;
    let Some(name) = entry else {
        // Types the interface cannot draw were turned into an ordinary picture when the file was attached.
        let known = matches!(documents::ext(Path::new(&a.name)).as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp");
        return match &a.image {
            Some(i) if !known => B64.decode(&i.data).map_err(|_| Error::invalid("That picture could not be read. It may be damaged, or Windows has no reader for this type.")),
            _ => Ok(b.to_vec()),
        };
    };
    let mut z = formats::unzip(b.to_vec(), "archive")?;
    formats::entry(&mut z, name).ok_or_else(|| Error::NotFound("That attachment is no longer there.".into()))
}
/// The text of one file inside an archive.
pub fn inner_text(a: &Attachment, name: &str) -> Result<String> {
    let mut t = documents::text_of(&documents::ext(Path::new(name)), bytes(a, Some(name))?, None)?;
    t.truncate(crate::settings::floor_char(&t, documents::MAX_TEXT));
    Ok(t)
}
pub fn page(a: &Attachment, number: u32, width: u32) -> Result<Vec<u8>> {
    pictures::pdf_page(bytes_of(a)?.to_vec(), number, width.clamp(80, 4000))
}
/// Words with their places, as parts of the width and the height, so that text in pictures and scans can be selected.
pub fn words(a: &Attachment, number: Option<u32>) -> Result<Value> {
    let img = match number {
        Some(n) => page(a, n, 1700)?,
        None => bytes(a, None)?,
    };
    let (w, h) = pictures::size(img.clone())?;
    let (w, h) = (w as f32, h as f32);
    Ok(json!(pictures::read(img)?.into_iter().map(|l| l.into_iter().map(|x| json!([x.text, x.x / w, x.y / h, x.w / w, x.h / h])).collect::<Vec<_>>()).collect::<Vec<_>>()))
}

fn tables(e: &str, b: Vec<u8>) -> Result<Vec<formats::Sheet>> {
    if !matches!(e, "csv" | "tsv") {
        return std::panic::catch_unwind(|| formats::sheets(b)).unwrap_or_else(|_| Err(Error::invalid("That file is damaged and could not be read.")));
    }
    let t = formats::plain(&b).ok_or_else(|| Error::invalid("That looks like a binary file, which NEXUS cannot read."))?;
    Ok(vec![formats::Sheet { name: String::new(), rows: separated(&t, (e == "tsv").then_some('\t')) }])
}
/// Values separated by commas, semicolons or tabs, with quotes around those that contain one.
pub fn separated(t: &str, by: Option<char>) -> Vec<Vec<String>> {
    let first = t.lines().next().unwrap_or("");
    let by = by.unwrap_or_else(|| [',', ';', '\t', '|'].into_iter().max_by_key(|c| first.matches(*c).count()).unwrap_or(','));
    let (mut rows, mut row, mut cell, mut quoted) = (vec![], vec![], String::new(), false);
    let mut it = t.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => { cell.push('"'); it.next(); }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            '\r' if !quoted => {}
            '\n' if !quoted => { row.push(std::mem::take(&mut cell)); rows.push(std::mem::take(&mut row)); }
            c if c == by && !quoted => row.push(std::mem::take(&mut cell)),
            c => cell.push(c),
        }
        if rows.len() > 200_000 { break }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

fn attr(e: &BytesStart, name: &str) -> Option<String> {
    e.attributes().flatten().find(|a| a.key.local_name().as_ref() == name).map(|a| a.value.to_string())
}
/// Names of the pictures by the number the document uses for them.
fn links(z: &mut formats::Zip, rels: &str, base: &str) -> HashMap<String, String> {
    let Some(x) = formats::entry(z, rels) else { return HashMap::new() };
    let x = String::from_utf8_lossy(&x).to_string();
    let mut r = quick_xml::Reader::from_str(&x);
    let mut m = HashMap::new();
    while let Ok(ev) = r.read_event() {
        match ev {
            Event::Eof => break,
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == "Relationship" => {
                if let (Some(id), Some(to)) = (attr(&e, "Id"), attr(&e, "Target")) {
                    let to = if let Some(t) = to.strip_prefix("../") { format!("{}{t}", base.trim_end_matches('/').rsplit_once('/').map_or(String::new(), |p| format!("{}/", p.0))) } else if let Some(t) = to.strip_prefix('/') { t.into() } else { format!("{base}{to}") };
                    m.insert(id, to);
                }
            }
            _ => {}
        }
    }
    m
}
fn letter(t: &quick_xml::events::BytesRef) -> char {
    match &**t { "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', _ => t.resolve_char_ref().ok().flatten().unwrap_or(' ') }
}
/// A Word document with its headings, lists, emphasis, tables and pictures.
pub fn document(b: Vec<u8>) -> Result<Vec<Block>> {
    let bad = || Error::invalid("That Word document could not be read. It may be damaged or protected with a password.");
    let mut z = formats::unzip(b, "Word document")?;
    let rel = links(&mut z, "word/_rels/document.xml.rels", "word/");
    let x = String::from_utf8_lossy(&formats::entry(&mut z, "word/document.xml").ok_or_else(bad)?).to_string();
    let mut r = quick_xml::Reader::from_str(&x);
    let mut out = vec![];
    let (mut runs, mut level, mut list): (Vec<Run>, u8, bool) = (vec![], 0, false);
    let (mut bold, mut italic, mut inside, mut props) = (false, false, false, false);
    // Tables inside tables are written into the cell of the outer one.
    let (mut deep, mut rows, mut row, mut cell) = (0, vec![], vec![], String::new());
    let mut pics: Vec<String> = vec![];
    loop {
        let ev = r.read_event().map_err(|_| bad())?;
        let on = |e: &BytesStart| !matches!(attr(e, "val").as_deref(), Some("0" | "false" | "none"));
        match &ev {
            Event::Eof => break,
            Event::Start(e) | Event::Empty(e) => match e.local_name().as_ref() {
                "p" => (runs, level, list) = (vec![], 0, false),
                "r" => (bold, italic) = (false, false),
                "rPr" => props = matches!(ev, Event::Start(_)),
                "pStyle" => if let Some(s) = attr(e, "val").map(|s| s.to_lowercase()) {
                    let n = s.chars().find(char::is_ascii_digit).and_then(|c| c.to_digit(10)).unwrap_or(1) as u8;
                    // Word writes the names of its styles in the language of the user.
                    if s == "title" || s == "titre" || s == "titel" { level = 1 } else if ["heading", "titre", "berschrift", "ttulo", "titolo", "kop"].iter().any(|w| s.contains(w)) { level = n.clamp(1, 6) } else if s.contains("list") { list = true }
                },
                "numPr" => list = true,
                "b" if props => bold = on(e),
                "i" if props => italic = on(e),
                "t" => inside = matches!(ev, Event::Start(_)),
                "tab" if !props => runs.push(Run { x: "\t".into(), b: bold, i: italic }),
                "br" => runs.push(Run { x: "\n".into(), b: bold, i: italic }),
                "tbl" => deep += 1,
                "blip" => if let Some(t) = attr(e, "embed").and_then(|id| rel.get(&id)) { pics.push(t.clone()) },
                _ => {}
            },
            Event::Text(t) if inside => push(&mut runs, t, bold, italic),
            Event::GeneralRef(t) if inside => push(&mut runs, &letter(t).to_string(), bold, italic),
            Event::End(e) => match e.local_name().as_ref() {
                "t" => inside = false,
                "rPr" => props = false,
                "p" => {
                    let text: String = runs.iter().map(|r| r.x.as_str()).collect();
                    if deep > 0 {
                        if !cell.is_empty() && !text.is_empty() { cell.push('\n') }
                        cell += &text;
                    } else if !text.trim().is_empty() {
                        out.push(if level > 0 { Block::Head { level, text } } else { Block::Text { runs: std::mem::take(&mut runs), list } });
                    }
                    if deep == 0 { out.extend(pics.drain(..).map(|entry| Block::Picture { entry })) }
                }
                "tc" if deep == 1 => row.push(std::mem::take(&mut cell)),
                "tr" if deep == 1 => rows.push(std::mem::take(&mut row)),
                "tbl" => {
                    deep -= 1;
                    if deep == 0 && !rows.is_empty() {
                        out.push(Block::Table { rows: std::mem::take(&mut rows) });
                        out.extend(pics.drain(..).map(|entry| Block::Picture { entry }));
                    }
                }
                _ => {}
            },
            _ => {}
        }
        if out.len() > 20_000 { break }
    }
    if out.is_empty() { Err(bad()) } else { Ok(out) }
}
/// Word cuts sentences into many small pieces. Pieces that look the same are put together.
fn push(runs: &mut Vec<Run>, x: &str, b: bool, i: bool) {
    match runs.last_mut() {
        Some(l) if l.b == b && l.i == i => l.x += x,
        _ => runs.push(Run { x: x.into(), b, i }),
    }
}
/// The slides of a presentation with title, text, pictures and notes.
pub fn slides(b: Vec<u8>) -> Result<Vec<Slide>> {
    let mut z = formats::unzip(b, "presentation")?;
    let number = |s: &str| s.rsplit('/').next().unwrap_or(s).chars().filter(char::is_ascii_digit).collect::<String>().parse::<u32>().unwrap_or(0);
    let mut names: Vec<String> = formats::names(&z).into_iter().filter(|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml")).collect();
    names.sort_by_key(|n| number(n));
    let mut out = vec![];
    for n in names.iter().take(500) {
        let rel = links(&mut z, &format!("ppt/slides/_rels/slide{}.xml.rels", number(n)), "ppt/slides/");
        let x = String::from_utf8_lossy(&formats::entry(&mut z, n).unwrap_or_default()).to_string();
        let mut s = Slide::default();
        let mut r = quick_xml::Reader::from_str(&x);
        let (mut title, mut inside, mut line) = (false, false, String::new());
        while let Ok(ev) = r.read_event() {
            match &ev {
                Event::Eof => break,
                Event::Start(e) | Event::Empty(e) => match e.local_name().as_ref() {
                    "sp" => title = false,
                    "ph" => title = attr(e, "type").is_some_and(|t| t == "title" || t == "ctrTitle"),
                    "t" => inside = matches!(ev, Event::Start(_)),
                    "br" => line.push(' '),
                    "blip" => if let Some(t) = attr(e, "embed").and_then(|id| rel.get(&id)) { if !s.pictures.contains(t) { s.pictures.push(t.clone()) } },
                    _ => {}
                },
                Event::Text(t) if inside => line += t,
                Event::GeneralRef(t) if inside => line.push(letter(t)),
                Event::End(e) => match e.local_name().as_ref() {
                    "t" => inside = false,
                    "p" => {
                        let l = std::mem::take(&mut line);
                        if !l.trim().is_empty() {
                            if title { if !s.title.is_empty() { s.title.push(' ') } s.title += l.trim() } else { s.lines.push(l.trim().into()) }
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        s.notes = formats::entry(&mut z, &format!("ppt/notesSlides/notesSlide{}.xml", number(n))).and_then(|x| formats::xml_text(&String::from_utf8_lossy(&x), Some("t"), &["p"], &["tc"])).map(|t| t.lines().map(str::trim).filter(|l| l.chars().any(char::is_alphabetic)).collect::<Vec<_>>().join("\n")).unwrap_or_default();
        out.push(s);
    }
    if out.is_empty() { Err(Error::invalid("That presentation could not be read. It may be damaged or protected with a password.")) } else { Ok(out) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn zip(list: &[(&str, &str)]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        for (n, t) in list {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(t.as_bytes()).unwrap();
        }
        z.finish().unwrap().into_inner()
    }
    #[test]
    fn a_word_document_keeps_its_form() {
        let b = zip(&[
            ("word/_rels/document.xml.rels", r#"<Relationships><Relationship Id="rId7" Target="media/image1.png"/></Relationships>"#),
            ("word/document.xml", r#"<w:document xmlns:w="x" xmlns:a="y" xmlns:r="z"><w:body><w:p><w:pPr><w:pStyle w:val="Heading2"/></w:pPr><w:r><w:t>Plan &amp; costs</w:t></w:r></w:p>
              <w:p><w:r><w:t>We </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>must</w:t></w:r><w:r><w:rPr><w:b w:val="0"/></w:rPr><w:t> go.</w:t></w:r></w:p>
              <w:p><w:pPr><w:numPr/></w:pPr><w:r><w:t>One</w:t></w:r></w:p>
              <w:tbl><w:tr><w:tc><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
              <w:p><w:r><w:drawing><a:blip r:embed="rId7"/></w:drawing></w:r></w:p></w:body></w:document>"#),
        ]);
        let run = |x: &str, b| Run { x: x.into(), b, i: false };
        assert_eq!(document(b).unwrap(), [
            Block::Head { level: 2, text: "Plan & costs".into() }, Block::Text { runs: vec![run("We ", false), run("must", true), run(" go.", false)], list: false },
            Block::Text { runs: vec![run("One", false)], list: true }, Block::Table { rows: vec![vec!["A".into(), "B".into()]] }, Block::Picture { entry: "word/media/image1.png".into() },
        ]);
    }
    #[test]
    fn slides_have_title_text_and_pictures() {
        let b = zip(&[
            ("ppt/slides/slide10.xml", r#"<p:sld xmlns:p="x" xmlns:a="y"><a:p><a:t>Last</a:t></a:p></p:sld>"#),
            ("ppt/slides/slide2.xml", r#"<p:sld xmlns:p="x" xmlns:a="y" xmlns:r="z"><p:sp><p:ph type="title"/><a:p><a:t>Our year</a:t></a:p></p:sp><p:sp><a:p><a:t>More </a:t><a:t>sun</a:t></a:p></p:sp><a:blip r:embed="r1"/></p:sld>"#),
            ("ppt/slides/_rels/slide2.xml.rels", r#"<Relationships><Relationship Id="r1" Target="../media/a.png"/></Relationships>"#),
        ]);
        let s = slides(b).unwrap();
        assert_eq!((s.len(), s[0].title.as_str(), s[0].lines.join("|"), s[0].pictures.join("|"), s[1].lines.join("|")), (2, "Our year", "More sun".into(), "ppt/media/a.png".into(), "Last".into()));
    }
    #[test]
    fn separated_values() {
        assert_eq!(separated("a;b\n\"x;\"\"y\";2\n", None), [vec!["a", "b"], vec!["x;\"y", "2"]]);
        assert_eq!(separated("name,city\nAnn,\"Kigali\nRwanda\"", None)[1][1], "Kigali\nRwanda");
        assert!(separated("", None).is_empty());
    }
    #[test]
    fn a_missing_file_is_shown_as_its_text() {
        let a = Attachment { name: "a.pdf".into(), kind: "pdf".into(), text: Some("Words".into()), path: Some("C:\\no\\such\\a.pdf".into()), ..Default::default() };
        let v = open(&a).unwrap();
        assert_eq!((v["view"].as_str(), v["here"].as_bool(), v["text"].as_str()), (Some("text"), Some(false), Some("Words")));
        assert!(bytes(&a, None).is_err());
    }
    #[test]
    fn pages_of_a_pdf_are_drawn_and_their_words_have_places() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.pdf");
        if crate::office::edge().is_none() { return }
        crate::office::pdf(&crate::office::html("# Hello preview\n\nSome words.", "Test"), &p, d.path()).unwrap();
        let a = Attachment { path: Some(p.display().to_string()), ..documents::attach(&p).unwrap() };
        let v = open(&a).unwrap();
        assert_eq!((v["view"].as_str(), v["pages"].as_array().map(Vec::len)), (Some("pages"), Some(1)), "{v}");
        let img = page(&a, 0, 600).unwrap();
        // Windows draws in the sharpness of the screen, so it may be larger than asked for.
        let (w, h) = pictures::size(img).unwrap();
        assert!(w >= 600 && (h as f32 / w as f32 - 1.414).abs() < 0.02, "{w} x {h}");
        assert!(page(&a, 5, 600).is_err());
        if let Ok(w) = words(&a, Some(0)) {
            let t = w.to_string();
            assert!(t.contains("Hello"), "{t}");
        }
    }
}
