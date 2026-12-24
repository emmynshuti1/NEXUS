//! Turns files the user chose into text or images. Extraction only, nothing in a document is ever executed.
use crate::{
    conversations::Attachment,
    error::{Error, Result},
    formats, pictures,
    providers::Image,
    settings::floor_char,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{io::Read, path::Path};

pub const MAX_TEXT: usize = 200_000;
const MAX_FILE: u64 = 100 * 1024 * 1024;
const MAX_IMAGE: u64 = 10 * 1024 * 1024;

/// Texts that are worth putting into the search index. Any other file is still read if it contains text.
const TEXT: &[&str] = &[
    "txt", "md", "markdown", "rst", "adoc", "org", "log", "csv", "tsv", "json", "jsonl", "yaml", "yml", "toml", "ini", "cfg", "conf", "env", "properties", "xml", "xsd", "xsl", "html", "htm", "css", "scss",
    "sass", "less", "js", "cjs", "mjs", "ts", "tsx", "jsx", "py", "rs", "go", "java", "kt", "kts", "c", "h", "cpp", "hpp", "cc", "cs", "vb", "rb", "php", "pl", "sql", "sh", "bash", "ps1", "bat", "cmd", "swift",
    "m", "r", "jl", "ex", "exs", "erl", "hs", "ml", "clj", "scala", "groovy", "tex", "bib", "vue", "svelte", "astro", "dart", "lua", "gradle", "srt", "vtt", "sub", "ass", "lrc", "svg", "graphql", "proto", "tf",
    "diff", "patch", "ics", "vcf", "geojson", "gpx", "kml", "asm", "f90", "pas", "sol", "zig", "nim", "dockerfile", "makefile", "cmake", "reg", "nfo", "opml", "rss", "atom", "webmanifest", "plist",
];
/// Files with a structure of their own, see `formats`.
const RICH: &[&str] = &[
    "pdf", "docx", "docm", "dotx", "doc", "rtf", "odt", "ott", "odp", "pptx", "pptm", "ppsx", "ppt", "pps", "xlsx", "xlsm", "xltx", "xlsb", "xls", "ods", "epub", "eml", "msg", "ipynb",
];
const ARCHIVE: &[&str] = &["zip", "jar", "apk", "cbz"];
/// Pictures that models accept as they are, and those that are turned into one first.
const OTHER_IMAGE: &[&str] = &["bmp", "dib", "tif", "tiff", "ico", "heic", "heif", "avif", "jxl", "jxr", "wdp", "dng", "cr2", "nef", "arw", "jfif"];
/// Recordings whose speech becomes text.
pub const MEDIA: &[&str] = &["mp3", "wav", "m4a", "aac", "wma", "flac", "ogg", "oga", "opus", "amr", "mp4", "m4v", "mov", "mkv", "webm", "avi", "wmv", "3gp", "mpg", "mpeg"];

pub fn ext(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
pub fn is_document(p: &Path) -> bool {
    let e = ext(p);
    TEXT.contains(&e.as_str()) || RICH.contains(&e.as_str())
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
        return Err(Error::invalid("That file is larger than 100 MB."));
    }
    let e = ext(p);
    if image_mime(&e).is_some() || OTHER_IMAGE.contains(&e.as_str()) {
        let t = pictures::lines(&pictures::read(std::fs::read(p)?)?);
        return if t.trim().is_empty() { Err(Error::invalid("No text was found in that picture.")) } else { Ok(t) };
    }
    text_of(&e, std::fs::read(p)?, Some(p))
}
/// The text of a file with the ending `e`. `p` is given when it lies on the disk by itself.
pub fn text_of(e: &str, b: Vec<u8>, p: Option<&Path>) -> Result<String> {
    // Parsers of complicated formats can panic on malformed files. A bad attachment must not take the application down.
    let safe = |f: &mut dyn FnMut() -> Result<String>| std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err(Error::invalid("That file is damaged and could not be read.")));
    let mut b = Some(b);
    let mut take = || b.take().unwrap_or_default();
    let t = match e {
        "pdf" => {
            let b = take();
            let text = std::panic::catch_unwind(|| crate::pdf_text::read(&b)).ok().and_then(|r| r.ok()).unwrap_or_default();
            // Scanned pages contain no letters, only pictures of them.
            if text.chars().filter(|c| c.is_alphanumeric()).count() < 20 {
                match pictures::read_pdf(b, SCANNED_PAGES) {
                    Ok((t, n)) if !t.trim().is_empty() => if n > SCANNED_PAGES { format!("{t}[Only the first {SCANNED_PAGES} of {n} pages were read.]") } else { t },
                    Ok(_) => text,
                    Err(_) if !text.trim().is_empty() => text,
                    Err(e) => return Err(e),
                }
            } else {
                text
            }
        }
        "docx" | "docm" | "dotx" => safe(&mut || formats::docx(take()))?,
        "doc" => safe(&mut || formats::doc(take()))?,
        "rtf" => safe(&mut || formats::rtf(&take()))?,
        "odt" | "ott" | "odp" => safe(&mut || formats::odt(take()))?,
        "pptx" | "pptm" | "ppsx" => safe(&mut || formats::pptx(take()))?,
        "ppt" | "pps" => safe(&mut || formats::ppt(take()))?,
        "xlsx" | "xlsm" | "xltx" | "xlsb" | "xls" | "ods" => safe(&mut || formats::spreadsheet(take()))?,
        "epub" => safe(&mut || formats::epub(take()))?,
        "eml" => safe(&mut || formats::eml(&take()))?,
        "msg" => safe(&mut || formats::msg(take()))?,
        "gz" => {
            let mut out = vec![];
            flate2::read::GzDecoder::new(&take()[..]).take(MAX_FILE).read_to_end(&mut out).map_err(|_| Error::invalid("That archive could not be read."))?;
            let inner = p.and_then(|p| p.file_stem()).map(|s| ext(Path::new(s))).unwrap_or_default();
            if inner == "gz" { return Err(Error::invalid("That looks like a binary file, which NEXUS cannot read.")) }
            return text_of(&inner, out, None);
        }
        _ if ARCHIVE.contains(&e) => safe(&mut || formats::archive(take(), MAX_TEXT))?,
        _ => {
            let t = formats::plain(&take()).ok_or_else(|| Error::invalid("That looks like a binary file, which NEXUS cannot read."))?;
            match e {
                "ipynb" => formats::notebook(&t)?,
                "html" | "htm" | "mhtml" => { let r = crate::web::readable(&t); if r.trim().len() < 40 { t } else { r } }
                _ => t,
            }
        }
    };
    let t = t.replace("\r\n", "\n");
    if t.trim().is_empty() {
        return Err(Error::invalid("No text was found in that file."));
    }
    Ok(t)
}
const SCANNED_PAGES: u32 = 40;

/// Decides the symbol in the interface.
pub fn kind(e: &str) -> &'static str {
    match e {
        "pdf" => "pdf",
        "xlsx" | "xlsm" | "xltx" | "xlsb" | "xls" | "ods" | "csv" | "tsv" => "table",
        "eml" | "msg" => "mail",
        _ if ARCHIVE.contains(&e) || e == "gz" => "archive",
        _ if MEDIA.contains(&e) => "recording",
        _ => "document",
    }
}
/// A recording whose speech has been written down.
pub fn recording(p: &Path, text: String) -> Attachment {
    let truncated = text.len() > MAX_TEXT;
    let mut t = format!("[Speech in this recording]\n{text}");
    t.truncate(floor_char(&t, MAX_TEXT));
    Attachment { name: p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), kind: "recording".into(), size: std::fs::metadata(p).map_or(0, |m| m.len()), text: Some(t), truncated, ..Default::default() }
}
pub fn attach(p: &Path) -> Result<Attachment> {
    let meta = std::fs::metadata(p)?;
    if !meta.is_file() {
        return Err(Error::invalid("Only files can be attached."));
    }
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let e = ext(p);
    let other = OTHER_IMAGE.contains(&e.as_str());
    if image_mime(&e).is_some() || other {
        if meta.len() > MAX_FILE {
            return Err(Error::invalid("That file is larger than 100 MB."));
        }
        let mut b = std::fs::read(p)?;
        if other || meta.len() > MAX_IMAGE {
            b = pictures::convert(b, "jpg", pictures::Change { longest: Some(2400), ..Default::default() })?;
        }
        let mime = sniff(&b).ok_or_else(|| Error::invalid(format!("{name} is not a valid image.")))?;
        return Ok(Attachment { name, kind: "image".into(), size: meta.len(), image: Some(Image { mime: mime.into(), data: STANDARD.encode(b) }), ..Default::default() });
    }
    let mut t = extract_text(p)?;
    let truncated = t.len() > MAX_TEXT;
    t.truncate(floor_char(&t, MAX_TEXT));
    Ok(Attachment { name, kind: kind(&e).into(), size: meta.len(), text: Some(t), truncated, ..Default::default() })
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
        for (n, b) in [("a.txt", &b"ab\0cd"[..]), ("a.png", b"not a png"), ("a.pdf", b"%PDF-1.7 broken"), ("a.exe", b"MZ\0\x01"), ("a.docx", b"zip?"), ("e.txt", b"  ")] {
            let p = d.path().join(n);
            std::fs::write(&p, b).unwrap();
            assert!(attach(&p).is_err(), "{n}");
        }
        assert!(attach(d.path()).is_err());
        // Any text is read, whatever its ending says.
        let p = d.path().join("settings.weird");
        std::fs::write(&p, "colour = blue").unwrap();
        assert_eq!(attach(&p).unwrap().text.unwrap(), "colour = blue");
        let p = d.path().join("a.bmp");
        std::fs::write(&p, pictures::convert(pictures::tests::sample(30, 20), "bmp", Default::default()).unwrap()).unwrap();
        assert_eq!(attach(&p).unwrap().image.unwrap().mime, "image/jpeg");
        let p = d.path().join("a.log.gz");
        let mut z = flate2::write::GzEncoder::new(std::fs::File::create(&p).unwrap(), Default::default());
        z.write_all(b"line one").unwrap();
        z.finish().unwrap();
        assert_eq!(attach(&p).unwrap().kind, "archive");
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
