//! The text of a PDF. A PDF knows only letters and their places, so spaces and lines have to be found from the gaps.
use crate::error::{Error, Result};
use pdf_extract::{output_doc, MediaBox, OutputDev, OutputError, Transform};

#[derive(Default)]
struct Page {
    out: String,
    /// End of the last letter, its base line, and its size.
    end: f64,
    y: f64,
    size: f64,
    /// Whether anything was written on this page yet.
    begun: bool,
    pages: u32,
}
impl OutputDev for Page {
    fn begin_page(&mut self, number: u32, _: &MediaBox, _: Option<(f64, f64, f64, f64)>) -> std::result::Result<(), OutputError> {
        if !self.out.is_empty() {
            self.out += "\n\n";
        }
        self.pages += 1;
        self.out += &format!("[Page {number}]\n");
        self.begun = false;
        Ok(())
    }
    fn end_page(&mut self) -> std::result::Result<(), OutputError> {
        Ok(())
    }
    fn output_character(&mut self, t: &Transform, width: f64, _: f64, font: f64, text: &str) -> std::result::Result<(), OutputError> {
        // Letters may be turned or stretched. What counts is their size along the line and across it.
        let along = (t.m11 * t.m11 + t.m12 * t.m12).sqrt() * font;
        let across = (t.m21 * t.m21 + t.m22 * t.m22).sqrt() * font;
        let size = if across > 0.0 { across } else { along.abs() };
        let turned = t.m12.abs() > t.m11.abs();
        let (x, y) = if turned { (t.m32, -t.m31) } else { (t.m31, t.m32) };
        if self.begun {
            let (step, gap) = ((y - self.y).abs(), x - self.end);
            let big = size.max(self.size);
            if step > big * 0.6 {
                self.out += if step > big * 2.2 { "\n\n" } else { "\n" };
            } else if gap < -big * 1.5 {
                self.out.push('\n');
            } else if gap > big * 3.0 {
                // Columns of a table.
                self.out.push('\t');
            } else if gap > big * 0.17 && !self.out.ends_with(char::is_whitespace) && !text.starts_with(char::is_whitespace) {
                self.out.push(' ');
            }
        }
        self.out += text;
        self.begun = true;
        // The width of some letters is not known, when the file gives the usual width as a fraction. A generous guess
        // keeps their words whole. Files that do this write their spaces as letters.
        let width = if width > 0.0 { width } else { 0.7 };
        (self.end, self.y, self.size) = (x + width * along, y, size);
        Ok(())
    }
    fn begin_word(&mut self) -> std::result::Result<(), OutputError> {
        Ok(())
    }
    fn end_word(&mut self) -> std::result::Result<(), OutputError> {
        Ok(())
    }
    fn end_line(&mut self) -> std::result::Result<(), OutputError> {
        Ok(())
    }
}

pub fn read(b: &[u8]) -> Result<String> {
    let bad = |_| Error::invalid("That PDF could not be read. It may be encrypted.");
    let mut d = pdf_extract::Document::load_mem(b).map_err(bad)?;
    if d.is_encrypted() {
        // Many files are protected against changes only and open without a password.
        d.decrypt("").map_err(bad)?;
    }
    let mut p = Page::default();
    output_doc(&d, &mut p).map_err(|_| Error::invalid("That PDF could not be read. It may be damaged."))?;
    let mark = |l: &&str| l.starts_with("[Page ") && l.ends_with(']');
    let lines: Vec<&str> = p.out.lines().map(str::trim_end).collect();
    // The marks tell where something stands. They are worth nothing on a single page, and on pages without a text layer.
    if !lines.iter().any(|l| !mark(l) && l.chars().any(char::is_alphanumeric)) {
        return Ok(String::new());
    }
    Ok(lines.into_iter().filter(|l| p.pages > 1 || !mark(l)).collect::<Vec<_>>().join("\n").trim_start_matches('\n').to_string())
}
