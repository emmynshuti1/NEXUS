//! Readers for the many kinds of files people have: tables, slides, books, letters, notebooks and archives.
//! They take text out and nothing else. No macro, script or link in a file is ever followed.
use crate::error::{Error, Result};
use calamine::{Data, Reader};
use std::{io::{Cursor, Read}, path::Path};

/// Text taken out of one file at most. Archives can expand to gigabytes.
const MAX: u64 = 64 * 1024 * 1024;

fn broken(what: &str) -> Error {
    Error::invalid(format!("That {what} could not be read. It may be damaged or protected with a password."))
}
pub type Zip = zip::ZipArchive<Cursor<Vec<u8>>>;
pub fn unzip(b: Vec<u8>, what: &str) -> Result<Zip> {
    zip::ZipArchive::new(Cursor::new(b)).map_err(|_| broken(what))
}
/// Names that cannot be read are left out.
pub fn names(z: &Zip) -> Vec<String> {
    z.file_names().filter_map(|n| n.ok().map(|n| n.to_string())).collect()
}
pub fn entry(z: &mut Zip, name: &str) -> Option<Vec<u8>> {
    let mut v = vec![];
    z.by_name(name).ok()?.take(MAX).read_to_end(&mut v).ok()?;
    Some(v)
}

/// Text inside XML. `line` lists the elements after which a new line begins, `cell` those that end with a tab.
/// `only` limits it to the text directly inside one element, as in Word, where other elements hold field codes.
pub fn xml_text(xml: &str, only: Option<&str>, line: &[&str], cell: &[&str]) -> Option<String> {
    use quick_xml::events::Event;
    let mut r = quick_xml::Reader::from_str(xml);
    let mut out = String::new();
    let mut inside = only.is_none();
    let mut stops = false;
    loop {
        match r.read_event().ok()? {
            Event::Start(e) if Some(e.local_name().as_ref()) == only => inside = true,
            // Positions of tab stops look like tabs.
            Event::Start(e) if e.local_name().as_ref() == "tabs" => stops = true,
            Event::End(e) => {
                let n = e.local_name();
                let n = n.as_ref();
                stops = stops && n != "tabs";
                if Some(n) == only {
                    inside = false;
                } else if line.contains(&n) {
                    out.push('\n');
                } else if cell.contains(&n) {
                    out.push('\t');
                }
            }
            Event::Empty(e) => match e.local_name().as_ref() {
                "tab" if !stops => out.push('\t'),
                "br" | "line-break" => out.push('\n'),
                "s" => out.push(' '),
                _ => {}
            },
            Event::Text(t) if inside => out += &t,
            Event::GeneralRef(t) if inside => out.push(match &*t {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                _ => t.resolve_char_ref().ok().flatten().unwrap_or(' '),
            }),
            Event::Eof => return Some(out),
            _ => {}
        }
    }
}

pub fn docx(b: Vec<u8>) -> Result<String> {
    let mut z = unzip(b, "Word document")?;
    let mut out = String::new();
    for part in ["word/document.xml", "word/footnotes.xml", "word/comments.xml"] {
        if let Some(x) = entry(&mut z, part) {
            out += &xml_text(&String::from_utf8_lossy(&x), Some("t"), &["p"], &["tc"]).ok_or_else(|| broken("Word document"))?;
        } else if part == "word/document.xml" {
            return Err(broken("Word document"));
        }
    }
    Ok(out)
}
/// Numbers in names such as slide12.xml, so that ten follows nine.
fn number(s: &str) -> u32 {
    s.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)
}
pub fn pptx(b: Vec<u8>) -> Result<String> {
    let mut z = unzip(b, "presentation")?;
    let mut slides: Vec<String> = names(&z).into_iter().filter(|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml")).collect();
    slides.sort_by_key(|s| number(s));
    if slides.is_empty() {
        return Err(broken("presentation"));
    }
    let mut out = String::new();
    for (i, s) in slides.iter().enumerate() {
        let get = |z: &mut Zip, n: &str| entry(z, n).and_then(|x| xml_text(&String::from_utf8_lossy(&x), Some("t"), &["p"], &["tc"])).unwrap_or_default();
        let t = get(&mut z, s);
        out += &format!("[Slide {}]\n{}\n", i + 1, squeeze(&t));
        let notes = squeeze(&get(&mut z, &format!("ppt/notesSlides/notesSlide{}.xml", number(s))));
        if notes.chars().any(char::is_alphabetic) {
            out += &format!("Notes: {notes}\n");
        }
        out.push('\n');
    }
    Ok(out)
}
fn squeeze(t: &str) -> String {
    t.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join("\n")
}
/// Texts and slides of LibreOffice and other OpenDocument programs.
pub fn odt(b: Vec<u8>) -> Result<String> {
    let mut z = unzip(b, "document")?;
    let x = entry(&mut z, "content.xml").ok_or_else(|| broken("document"))?;
    xml_text(&String::from_utf8_lossy(&x), None, &["p", "h", "list-item", "page"], &["table-cell"]).ok_or_else(|| broken("document"))
}
pub fn epub(b: Vec<u8>) -> Result<String> {
    let mut z = unzip(b, "book")?;
    let names = names(&z);
    let opf = names.iter().find(|n| n.ends_with(".opf")).cloned().ok_or_else(|| broken("book"))?;
    let text = String::from_utf8_lossy(&entry(&mut z, &opf).unwrap_or_default()).to_string();
    let base = opf.rsplit_once('/').map_or(String::new(), |p| format!("{}/", p.0));
    let attr = |tag: &str, a: &str| tag.split(&format!(" {a}=\"")).nth(1).and_then(|r| r.split('"').next()).map(str::to_string);
    let items: std::collections::HashMap<String, String> = text.split("<item ").skip(1).filter_map(|t| { let t = format!(" {}", t.split('>').next()?); Some((attr(&t, "id")?, attr(&t, "href")?)) }).collect();
    let mut order: Vec<String> = text.split("<itemref").skip(1).filter_map(|t| items.get(&attr(t.split('>').next()?, "idref")?)).map(|h| format!("{base}{}", h.replace("%20", " "))).collect();
    if order.is_empty() {
        order = names.into_iter().filter(|n| n.ends_with("html") || n.ends_with(".htm")).collect();
    }
    let mut out = String::new();
    for n in order {
        if let Some(b) = entry(&mut z, &n) {
            out += &crate::web::readable(&String::from_utf8_lossy(&b));
            out += "\n\n";
        }
        if out.len() > 8_000_000 {
            break;
        }
    }
    Ok(out)
}

pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<String>>,
}
fn cell(d: &Data) -> String {
    match d {
        Data::Empty => String::new(),
        Data::DateTime(t) if t.is_datetime() => t.as_datetime().map_or_else(|| t.to_string(), |x| { let s = x.format("%Y-%m-%d %H:%M").to_string(); s.strip_suffix(" 00:00").map(str::to_string).unwrap_or(s) }),
        Data::Error(e) => format!("#{e:?}"),
        d => d.to_string(),
    }
}
pub fn sheets(b: Vec<u8>) -> Result<Vec<Sheet>> {
    let mut w = calamine::open_workbook_auto_from_rs(Cursor::new(b)).map_err(|_| broken("spreadsheet"))?;
    let mut out = vec![];
    for name in w.sheet_names().to_vec() {
        if let Ok(r) = w.worksheet_range(&name) {
            let rows = r.rows().map(|r| { let mut v: Vec<String> = r.iter().map(cell).collect(); while v.last().is_some_and(String::is_empty) { v.pop(); } v }).collect();
            out.push(Sheet { name, rows });
        }
    }
    if out.is_empty() { Err(broken("spreadsheet")) } else { Ok(out) }
}
pub fn spreadsheet(b: Vec<u8>) -> Result<String> {
    Ok(sheets(b)?.iter().map(|s| format!("[Sheet {}]\n{}\n", s.name, s.rows.iter().map(|r| r.join("\t")).collect::<Vec<_>>().join("\n"))).collect::<Vec<_>>().join("\n"))
}

/// Rich text, as saved by WordPad and many others.
pub fn rtf(b: &[u8]) -> Result<String> {
    if !b.starts_with(b"{\\rtf") {
        return Err(broken("document"));
    }
    let page = String::from_utf8_lossy(&b[..b.len().min(400)]).split("\\ansicpg").nth(1).and_then(|r| r.chars().take_while(char::is_ascii_digit).collect::<String>().parse::<u16>().ok()).unwrap_or(1252);
    let enc = encoding_rs::Encoding::for_label(format!("windows-{page}").as_bytes()).unwrap_or(encoding_rs::WINDOWS_1252);
    let (mut out, mut raw) = (String::new(), Vec::<u8>::new());
    // Whether a group is hidden, and how many characters stand in for one Unicode character.
    let mut stack = vec![(false, 1usize)];
    let (mut i, mut skip) = (0, 0usize);
    let flush = |raw: &mut Vec<u8>, out: &mut String| if !raw.is_empty() { *out += &enc.decode_without_bom_handling(raw).0; raw.clear() };
    while i < b.len() {
        let (hidden, uc) = *stack.last().unwrap_or(&(false, 1));
        match b[i] {
            b'{' => { stack.push((hidden, uc)); i += 1 }
            b'}' => { if stack.len() > 1 { stack.pop(); } i += 1 }
            b'\\' if i + 1 < b.len() => {
                let c = b[i + 1];
                if c == b'\'' {
                    let v = b.get(i + 2..i + 4).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
                    i += 4;
                    if skip > 0 { skip -= 1 } else if let (Some(v), false) = (v, hidden) { raw.push(v) }
                } else if c.is_ascii_alphabetic() {
                    let s = i + 1;
                    i = s;
                    while i < b.len() && b[i].is_ascii_alphabetic() { i += 1 }
                    let word = std::str::from_utf8(&b[s..i]).unwrap_or("");
                    let ns = i;
                    if i < b.len() && b[i] == b'-' { i += 1 }
                    while i < b.len() && b[i].is_ascii_digit() { i += 1 }
                    let n: Option<i32> = std::str::from_utf8(&b[ns..i]).ok().and_then(|x| x.parse().ok());
                    if i < b.len() && b[i] == b' ' { i += 1 }
                    let top = stack.len() - 1;
                    match word {
                        "fonttbl" | "colortbl" | "stylesheet" | "info" | "pict" | "header" | "footer" | "object" | "themedata" | "datastore" | "listtable" | "listoverridetable" | "fldinst" => stack[top].0 = true,
                        "uc" => stack[top].1 = n.unwrap_or(1).clamp(0, 9) as usize,
                        "bin" => i += n.unwrap_or(0).max(0) as usize,
                        _ if hidden => {}
                        "par" | "line" | "row" | "sect" | "page" => { flush(&mut raw, &mut out); out.push('\n') }
                        "tab" | "cell" => { flush(&mut raw, &mut out); out.push('\t') }
                        "u" => {
                            flush(&mut raw, &mut out);
                            // Characters beyond the first plane come as two halves, which are joined at the end.
                            out.push(char::from_u32((n.unwrap_or(63) & 0xFFFF) as u32).unwrap_or('\u{fffd}'));
                            skip = uc;
                        }
                        "emdash" => out.push('—'), "endash" => out.push('–'), "bullet" => out.push('•'),
                        "lquote" => out.push('‘'), "rquote" => out.push('’'), "ldblquote" => out.push('“'), "rdblquote" => out.push('”'),
                        _ => {}
                    }
                } else {
                    let top = stack.len() - 1;
                    match c { b'*' => stack[top].0 = true, b'~' if !hidden => raw.push(b' '), b'{' | b'}' | b'\\' if !hidden => raw.push(c), _ => {} }
                    i += 2;
                }
            }
            b'\r' | b'\n' => i += 1,
            c => { if skip > 0 { skip -= 1 } else if !hidden { raw.push(c) } i += 1 }
        }
        if i < b.len() && matches!(b[i], b'{' | b'}') {
            flush(&mut raw, &mut out);
        }
    }
    flush(&mut raw, &mut out);
    Ok(out)
}

pub fn eml(b: &[u8]) -> Result<String> {
    let m = mail_parser::MessageParser::default().parse(b).ok_or_else(|| broken("email"))?;
    let who = |a: Option<&mail_parser::Address>| a.map(|a| a.iter().map(|x| match (x.name(), x.address()) { (Some(n), Some(a)) => format!("{n} <{a}>"), (n, a) => n.or(a).unwrap_or("").to_string() }).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let body = m.body_text(0).map(|t| t.to_string()).unwrap_or_default();
    let files: Vec<String> = { use mail_parser::MimeHeaders; m.attachments().filter_map(|a| a.attachment_name().map(str::to_string)).collect() };
    let mut out = format!("From: {}\nTo: {}\nDate: {}\nSubject: {}\n", who(m.from()), who(m.to()), m.date().map(|d| d.to_rfc3339()).unwrap_or_default(), m.subject().unwrap_or(""));
    if !files.is_empty() {
        out += &format!("Attachments: {}\n", files.join(", "));
    }
    Ok(format!("{out}\n{body}"))
}

fn part(c: &mut cfb::CompoundFile<Cursor<Vec<u8>>>, name: &str) -> Option<Vec<u8>> {
    let mut v = vec![];
    c.open_stream(name).ok()?.take(MAX).read_to_end(&mut v).ok()?;
    Some(v)
}
fn utf16(b: &[u8]) -> String {
    String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())
}
fn old_text(b: &[u8]) -> String {
    encoding_rs::WINDOWS_1252.decode_without_bom_handling(b).0.to_string()
}
/// Emails saved by Outlook.
pub fn msg(b: Vec<u8>) -> Result<String> {
    let mut c = cfb::CompoundFile::open(Cursor::new(b)).map_err(|_| broken("email"))?;
    let mut get = |id: &str| part(&mut c, &format!("/__substg1.0_{id}001F")).map(|b| utf16(&b)).or_else(|| part(&mut c, &format!("/__substg1.0_{id}001E")).map(|b| old_text(&b))).unwrap_or_default();
    let (subject, from, to, body) = (get("0037"), get("0C1A"), get("0E04"), get("1000"));
    if subject.is_empty() && body.is_empty() {
        return Err(broken("email"));
    }
    Ok(format!("From: {from}\nTo: {to}\nSubject: {subject}\n\n{body}"))
}
/// Word documents from before 2007. The text lies in pieces that a table in a second stream puts in order.
pub fn doc(b: Vec<u8>) -> Result<String> {
    if b.starts_with(b"{\\rtf") {
        return rtf(&b);
    }
    let bad = || broken("Word document");
    let mut c = cfb::CompoundFile::open(Cursor::new(b)).map_err(|_| bad())?;
    let d = part(&mut c, "/WordDocument").ok_or_else(bad)?;
    let u16at = |b: &[u8], i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]));
    let u32at = |b: &[u8], i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    let flags = u16at(&d, 0x0A).ok_or_else(bad)?;
    if flags & 0x100 != 0 {
        return Err(bad());
    }
    let t = part(&mut c, if flags & 0x200 != 0 { "/1Table" } else { "/0Table" }).ok_or_else(bad)?;
    let (at, len) = (u32at(&d, 0x1A2).ok_or_else(bad)?, u32at(&d, 0x1A6).ok_or_else(bad)?);
    let clx = t.get(at..at.saturating_add(len)).ok_or_else(bad)?;
    let mut i = 0;
    while clx.get(i) == Some(&1) {
        i += 3 + usize::from(u16at(clx, i + 1).ok_or_else(bad)?);
    }
    if clx.get(i) != Some(&2) {
        return Err(bad());
    }
    let size = u32at(clx, i + 1).ok_or_else(bad)?;
    let p = clx.get(i + 5..(i + 5).saturating_add(size)).ok_or_else(bad)?;
    let n = p.len().saturating_sub(4) / 12;
    let mut out = String::new();
    for k in 0..n {
        let (a, z) = (u32at(p, k * 4).ok_or_else(bad)?, u32at(p, k * 4 + 4).ok_or_else(bad)?);
        let fc = u32at(p, (n + 1) * 4 + k * 8 + 2).ok_or_else(bad)?;
        let chars = z.saturating_sub(a);
        if fc & 0x4000_0000 != 0 {
            let s = (fc & 0x3FFF_FFFF) / 2;
            out += &old_text(d.get(s..s.saturating_add(chars)).ok_or_else(bad)?);
        } else {
            out += &utf16(d.get(fc..fc.saturating_add(chars * 2)).ok_or_else(bad)?);
        }
    }
    // 13 starts instructions of a field, 14 its result, 15 ends it. 7 ends a cell.
    let (mut clean, mut depth) = (String::new(), 0i32);
    for ch in out.chars() {
        match ch {
            '\u{13}' => depth += 1,
            '\u{14}' | '\u{15}' => depth = (depth - 1).max(0),
            _ if depth > 0 => {}
            '\r' | '\u{b}' | '\u{c}' => clean.push('\n'),
            '\u{7}' => clean.push('\t'),
            c if (c as u32) < 32 && c != '\t' => {}
            c => clean.push(c),
        }
    }
    Ok(clean)
}
/// Presentations from before 2007.
pub fn ppt(b: Vec<u8>) -> Result<String> {
    let mut c = cfb::CompoundFile::open(Cursor::new(b)).map_err(|_| broken("presentation"))?;
    let d = part(&mut c, "/PowerPoint Document").ok_or_else(|| broken("presentation"))?;
    fn walk(b: &[u8], depth: usize, out: &mut String) {
        let mut i = 0;
        while i + 8 <= b.len() {
            let (ver, kind, len) = (b[i] & 0x0F, u16::from_le_bytes([b[i + 2], b[i + 3]]), u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize);
            let end = (i + 8).saturating_add(len).min(b.len());
            let body = &b[i + 8..end];
            match kind {
                4000 => { *out += &utf16(body); out.push('\n') }
                4008 => { *out += &old_text(body); out.push('\n') }
                _ if ver == 0x0F && depth < 12 => walk(body, depth + 1, out),
                _ => {}
            }
            i = end;
        }
    }
    let mut out = String::new();
    walk(&d, 0, &mut out);
    let mut seen = std::collections::HashSet::new();
    // Every text is stored twice, in its slide and in the outline.
    Ok(out.replace(['\r', '\u{b}'], "\n").lines().filter(|l| !l.trim().is_empty() && seen.insert(l.to_string())).collect::<Vec<_>>().join("\n"))
}

pub fn notebook(text: &str) -> Result<String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|_| broken("notebook"))?;
    let lines = |v: &serde_json::Value| v.as_str().map(str::to_string).unwrap_or_else(|| v.as_array().into_iter().flatten().filter_map(|l| l.as_str()).collect());
    let mut out = String::new();
    for c in v["cells"].as_array().ok_or_else(|| broken("notebook"))? {
        let s = lines(&c["source"]);
        if c["cell_type"] == "code" {
            out += &format!("```\n{s}\n```\n");
            for o in c["outputs"].as_array().into_iter().flatten() {
                let t = if o["text"].is_null() { lines(&o["data"]["text/plain"]) } else { lines(&o["text"]) };
                if !t.trim().is_empty() {
                    out += &format!("Output:\n{}\n", t.chars().take(4000).collect::<String>());
                }
            }
        } else {
            out += &format!("{s}\n");
        }
        out.push('\n');
    }
    Ok(out)
}

/// Names and sizes of what is inside, for people and models.
pub fn listing(z: &mut Zip) -> String {
    let n = z.len();
    let mut l: Vec<String> = (0..n.min(500)).filter_map(|i| { let f = z.by_index(i).ok()?; (!f.is_dir()).then(|| format!("{} ({} KB)", f.name().unwrap_or_default(), f.size().div_ceil(1024))) }).collect();
    if n > 500 {
        l.push(format!("… and {} more", n - 500));
    }
    l.join("\n")
}
/// The list of an archive, followed by the texts in it as far as there is room.
pub fn archive(b: Vec<u8>, room: usize) -> Result<String> {
    let mut z = unzip(b, "archive")?;
    let mut out = format!("[Contents]\n{}\n", listing(&mut z));
    let names = names(&z);
    for n in names.iter().filter(|n| !n.ends_with('/')).take(300) {
        let p = Path::new(n);
        let e = crate::documents::ext(p);
        if out.len() >= room || !crate::documents::is_document(p) || e == "zip" {
            continue;
        }
        let Some(b) = entry(&mut z, n).filter(|b| b.len() < 15_000_000) else { continue };
        if let Ok(t) = crate::documents::text_of(&e, b, None) {
            let t: String = t.chars().take(20_000).collect();
            out += &format!("\n[File {n}]\n{t}\n");
        }
    }
    Ok(out)
}
/// Plain texts in any of the usual encodings. None for anything that is not text.
pub fn plain(b: &[u8]) -> Option<String> {
    if let Some((e, n)) = encoding_rs::Encoding::for_bom(b) {
        return Some(e.decode_without_bom_handling(&b[n..]).0.to_string());
    }
    if b.iter().take(8000).any(|c| *c == 0) {
        return None;
    }
    match std::str::from_utf8(b) {
        Ok(s) => Some(s.to_string()),
        Err(_) => {
            // Control characters do not occur in texts of any old encoding.
            let odd = b.iter().take(8000).filter(|c| **c < 9 || (**c > 13 && **c < 32 && **c != 27)).count();
            (odd == 0).then(|| old_text(b))
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write;
    pub fn zipped(files: &[(&str, &str)]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        for (n, t) in files {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(t.as_bytes()).unwrap();
        }
        z.finish().unwrap().into_inner()
    }
    #[test]
    fn slides_in_their_order_with_notes() {
        let s = |t: &str| format!(r#"<p:sld xmlns:p="p" xmlns:a="a"><a:p><a:r><a:t>{t}</a:t></a:r></a:p></p:sld>"#);
        let b = zipped(&[("ppt/slides/slide10.xml", &s("Ten")), ("ppt/slides/slide2.xml", &s("Two &amp; a half")), ("ppt/notesSlides/notesSlide2.xml", &s("Smile"))]);
        assert_eq!(pptx(b).unwrap(), "[Slide 1]\nTwo & a half\nNotes: Smile\n\n[Slide 2]\nTen\n\n");
        assert!(pptx(zipped(&[("a", "b")])).is_err() && pptx(b"x".to_vec()).is_err());
    }
    #[test]
    fn books_follow_their_table_of_contents() {
        let b = zipped(&[("OEBPS/x.opf", r#"<package><manifest><item id="b" href="b.xhtml"/><item href="a.xhtml" id="a"/></manifest><spine><itemref idref="a"/><itemref idref="b"/></spine></package>"#), ("OEBPS/a.xhtml", "<html><body><p>First</p></body></html>"), ("OEBPS/b.xhtml", "<html><body><p>Second</p></body></html>")]);
        let t = epub(b).unwrap();
        assert!(t.find("First").unwrap() < t.find("Second").unwrap());
    }
    #[test]
    fn open_documents_and_notebooks() {
        let b = zipped(&[("content.xml", r#"<office:document-content xmlns:office="o" xmlns:text="t"><text:h>Title</text:h><text:p>One<text:tab/>two &lt;3</text:p></office:document-content>"#)]);
        assert_eq!(odt(b).unwrap(), "Title\nOne\ttwo <3\n");
        let n = notebook(r##"{"cells":[{"cell_type":"markdown","source":["# Hi\n","there"]},{"cell_type":"code","source":"1+1","outputs":[{"data":{"text/plain":["2"]}}]}]}"##).unwrap();
        assert!(n.contains("# Hi\nthere") && n.contains("```\n1+1\n```\nOutput:\n2"));
    }
    #[test]
    fn rich_text() {
        let t = rtf(br"{\rtf1\ansi\ansicpg1252{\fonttbl{\f0 Arial;}}{\*\generator X;}\f0 Caf\'e9 \b bold\b0 \{x\}\par \u20320?\u22909? end\tab z}").unwrap();
        assert_eq!(t, "Café bold{x}\n你好 end\tz");
        assert!(rtf(b"hello").is_err());
        for cut in 0..60 { let _ = rtf(&br"{\rtf1\ansi{\fonttbl}\u-10179?\bin99999 \'e\uc2 \u1"[..cut.min(50)]); }
    }
    #[test]
    fn emails() {
        let t = eml(b"From: Ann <ann@example.org>\r\nTo: bob@example.org\r\nSubject: =?utf-8?B?SMOpbGxv?=\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\nCaf=C3=A9 at 5\r\n").unwrap();
        assert!(t.contains("Ann <ann@example.org>") && t.contains("Subject: Héllo") && t.contains("Café at 5"), "{t}");
    }
    #[test]
    fn old_word_documents_are_put_together_from_their_pieces() {
        let mut d = vec![0u8; 0x400];
        d[0x0A..0x0C].copy_from_slice(&0x200u16.to_le_bytes());
        d.extend(b"Hello \x13 LINK \x14caf\xE9\x15\r");
        let wide = d.len();
        d.extend("你好\u{7}".encode_utf16().flat_map(u16::to_le_bytes));
        let first = (wide - 0x400) as u32;
        let mut clx = vec![2u8];
        let mut p: Vec<u8> = vec![];
        for x in [0, first, first + 3] { p.extend(x.to_le_bytes()) }
        for fc in [0x4000_0000 | (0x400u32 * 2), wide as u32] { p.extend([0, 0]); p.extend(fc.to_le_bytes()); p.extend([0, 0]) }
        clx.extend((p.len() as u32).to_le_bytes());
        clx.extend(p);
        d[0x1A6..0x1AA].copy_from_slice(&(clx.len() as u32).to_le_bytes());
        let mut c = cfb::CompoundFile::create(Cursor::new(vec![])).unwrap();
        c.create_stream("/WordDocument").unwrap().write_all(&d).unwrap();
        c.create_stream("/1Table").unwrap().write_all(&clx).unwrap();
        c.flush().unwrap();
        assert_eq!(doc(c.into_inner().into_inner()).unwrap(), "Hello café\n你好\t");
        assert!(doc(b"nothing".to_vec()).is_err());
    }
    #[test]
    fn old_presentations_and_outlook_emails() {
        let rec = |kind: u16, ver: u8, body: &[u8]| { let mut v = vec![ver, 0]; v.extend(kind.to_le_bytes()); v.extend((body.len() as u32).to_le_bytes()); v.extend(body); v };
        let inner = [rec(4008, 0, b"Plain"), rec(4000, 0, &"Weit é".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>()), rec(4008, 0, b"Plain")].concat();
        let mut c = cfb::CompoundFile::create(Cursor::new(vec![])).unwrap();
        c.create_stream("/PowerPoint Document").unwrap().write_all(&rec(1000, 0x0F, &inner)).unwrap();
        c.flush().unwrap();
        assert_eq!(ppt(c.into_inner().into_inner()).unwrap(), "Plain\nWeit é");
        let mut c = cfb::CompoundFile::create(Cursor::new(vec![])).unwrap();
        for (id, t) in [("0037", "Lunch"), ("0C1A", "Ann"), ("1000", "At one?")] { c.create_stream(format!("/__substg1.0_{id}001F")).unwrap().write_all(&t.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>()).unwrap(); }
        c.flush().unwrap();
        assert!(msg(c.into_inner().into_inner()).unwrap().ends_with("Subject: Lunch\n\nAt one?"));
    }
    #[test]
    fn archives_show_their_contents() {
        let t = archive(zipped(&[("a.txt", "hello"), ("sub/b.exe", "MZ\0"), ("c.docx", "broken")]), 10_000).unwrap();
        assert!(t.contains("sub/b.exe (1 KB)") && t.contains("[File a.txt]\nhello") && !t.contains("[File sub/b.exe]"));
    }
    #[test]
    fn old_encodings() {
        assert_eq!(plain(b"caf\xE9").unwrap(), "café");
        assert!(plain(b"\x01\x02\xFF\xFE\x80").is_none() && plain(b"a\0b").is_none());
        assert_eq!(plain(&[0xFE, 0xFF, 0, b'h', 0, b'i']).unwrap(), "hi");
    }
}
