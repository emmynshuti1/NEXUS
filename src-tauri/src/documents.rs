//! Turns files the user chose into text or images. Extraction only, nothing in a document is ever executed.
use crate::{
    conversations::Attachment,
    error::{Error, Result},
    providers::Image,
    settings::floor_char,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{io::Read, path::Path};

pub const MAX_TEXT: usize = 200_000;
const MAX_FILE: u64 = 40 * 1024 * 1024;
const MAX_IMAGE: u64 = 10 * 1024 * 1024;

const TEXT: &[&str] = &[
    "txt", "md", "markdown", "rst", "log", "csv", "tsv", "json", "jsonl", "yaml", "yml", "toml", "ini", "cfg", "xml", "html", "htm", "css", "scss", "js",
    "mjs", "ts", "tsx", "jsx", "py", "rs", "go", "java", "kt", "c", "h", "cpp", "hpp", "cs", "rb", "php", "sql", "sh", "ps1", "bat", "swift", "r", "tex",
    "vue", "svelte", "dart", "lua", "gradle", "srt",
];

pub fn ext(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
pub fn is_document(p: &Path) -> bool {
    let e = ext(p);
    TEXT.contains(&e.as_str()) || matches!(e.as_str(), "pdf" | "docx")
}
fn image_mime(e: &str) -> Option<&'static str> {
    Some(match e {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => return None,
    })
}
/// File contents must agree with the extension.
fn sniff(b: &[u8]) -> Option<&'static str> {
    match b {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

pub fn extract_text(p: &Path) -> Result<String> {
    let size = std::fs::metadata(p)?.len();
    if size > MAX_FILE {
        return Err(Error::invalid("That file is larger than 40 MB."));
    }
    let t = match ext(p).as_str() {
        "pdf" => {
            // The PDF parser can panic on malformed files. A bad attachment must not take the app down.
            let path = p.to_path_buf();
            std::panic::catch_unwind(|| pdf_extract::extract_text(&path))
                .map_err(|_| Error::invalid("That PDF is damaged and could not be read."))?
                .map_err(|_| Error::invalid("That PDF could not be read. It may be encrypted."))?
        }
        "docx" => docx(p)?,
        _ => {
            let b = std::fs::read(p)?;
            if b.starts_with(&[0xFF, 0xFE]) || b.starts_with(&[0xFE, 0xFF]) {
                let le = b[0] == 0xFF;
                let u: Vec<u16> =
                    b[2..].as_chunks::<2>().0.iter().map(|c| if le { u16::from_le_bytes(*c) } else { u16::from_be_bytes(*c) }).collect();
                String::from_utf16_lossy(&u)
            } else if b.iter().take(8000).any(|c| *c == 0) {
                return Err(Error::invalid("That looks like a binary file, which NEXUS cannot read."));
            } else {
                String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string()
            }
        }
    };
    let t = t.replace("\r\n", "\n");
    if t.trim().is_empty() {
        return Err(Error::invalid("No text was found in that file. Scanned pages need a vision model, attach them as images."));
    }
    Ok(t)
}

fn docx(p: &Path) -> Result<String> {
    use quick_xml::events::Event;
    let bad = || Error::invalid("That Word document could not be read.");
    let mut z = zip::ZipArchive::new(std::fs::File::open(p)?).map_err(|_| bad())?;
    let mut xml = String::new();
    // Bounded read: a small archive can expand to gigabytes.
    z.by_name("word/document.xml").map_err(|_| bad())?.take(64 * 1024 * 1024).read_to_string(&mut xml).map_err(|_| bad())?;
    let mut r = quick_xml::Reader::from_str(&xml);
    let mut out = String::new();
    let mut in_text = false;
    loop {
        match r.read_event().map_err(|_| bad())? {
            Event::Start(e) if e.local_name().as_ref() == "t" => in_text = true,
            Event::End(e) => match e.local_name().as_ref() {
                "t" => in_text = false,
                "p" => out.push('\n'),
                "tc" => out.push('\t'),
                _ => {}
            },
            Event::Empty(e) => match e.local_name().as_ref() {
                "tab" => out.push('\t'),
                "br" => out.push('\n'),
                _ => {}
            },
            Event::Text(t) if in_text => out += &t,
            Event::GeneralRef(t) if in_text => {
                out.push(match &*t {
                    "amp" => '&',
                    "lt" => '<',
                    "gt" => '>',
                    "quot" => '"',
                    "apos" => '\'',
                    _ => t.resolve_char_ref().ok().flatten().unwrap_or(' '),
                });
            }
            Event::Eof => return Ok(out),
            _ => {}
        }
    }
}

pub fn attach(p: &Path) -> Result<Attachment> {
    let meta = std::fs::metadata(p)?;
    if !meta.is_file() {
        return Err(Error::invalid("Only files can be attached."));
    }
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let e = ext(p);
    if image_mime(&e).is_some() {
        if meta.len() > MAX_IMAGE {
            return Err(Error::invalid(format!("{name} is larger than 10 MB.")));
        }
        let b = std::fs::read(p)?;
        let mime = sniff(&b).ok_or_else(|| Error::invalid(format!("{name} is not a valid image.")))?;
        return Ok(Attachment { name, kind: "image".into(), size: meta.len(), image: Some(Image { mime: mime.into(), data: STANDARD.encode(b) }), ..Default::default() });
    }
    if !is_document(p) && !e.is_empty() {
        return Err(Error::invalid(format!("NEXUS cannot read .{e} files. Supported: PDF, Word, text, code, and images.")));
    }
    let mut t = extract_text(p)?;
    let truncated = t.len() > MAX_TEXT;
    t.truncate(floor_char(&t, MAX_TEXT));
    Ok(Attachment { name, kind: if e == "pdf" { "pdf" } else { "document" }.into(), size: meta.len(), text: Some(t), truncated, ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn reads_text_and_utf16() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.txt");
        std::fs::write(&p, "\u{feff}héllo\r\nworld").unwrap();
        assert_eq!(extract_text(&p).unwrap(), "héllo\nworld");
        let mut b = vec![0xFF, 0xFE];
        b.extend("hi".encode_utf16().flat_map(u16::to_le_bytes));
        std::fs::write(&p, b).unwrap();
        assert_eq!(extract_text(&p).unwrap(), "hi");
    }
    #[test]
    fn rejects_binary_fake_images_and_broken_pdfs() {
        let d = tempfile::tempdir().unwrap();
        for (n, b) in [("a.txt", &b"ab\0cd"[..]), ("a.png", b"not a png"), ("a.pdf", b"%PDF-1.7 broken"), ("a.exe", b"MZ"), ("a.docx", b"zip?"), ("e.txt", b"  ")] {
            let p = d.path().join(n);
            std::fs::write(&p, b).unwrap();
            assert!(attach(&p).is_err(), "{n}");
        }
        assert!(attach(d.path()).is_err());
    }
    #[test]
    fn reads_docx() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.docx");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(br#"<w:document xmlns:w="x"><w:p><w:r><w:t>Fish &amp; chips</w:t></w:r></w:p><w:p><w:r><w:t>Two</w:t></w:r></w:p></w:document>"#).unwrap();
        z.finish().unwrap();
        assert_eq!(attach(&p).unwrap().text.unwrap().trim(), "Fish & chips\nTwo");
    }
    #[test]
    fn long_documents_are_marked_as_cut() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.md");
        std::fs::write(&p, "é".repeat(MAX_TEXT)).unwrap();
        let a = attach(&p).unwrap();
        assert!(a.truncated && a.text.unwrap().len() <= MAX_TEXT);
    }
}
