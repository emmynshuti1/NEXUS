//! Incremental line reader for SSE and NDJSON bodies. Splits on bytes, so a character cut by a packet boundary is safe.
use crate::error::{Error, Result};
use futures_util::{Stream, StreamExt};
use std::pin::Pin;

type Bytes = Pin<Box<dyn Stream<Item = reqwest::Result<Vec<u8>>> + Send>>;

pub struct Lines {
    body: Bytes,
    buf: Vec<u8>,
    done: bool,
}

const MAX_LINE: usize = 32 * 1024 * 1024;

impl Lines {
    pub fn new(r: reqwest::Response) -> Self {
        Self { body: Box::pin(r.bytes_stream().map(|b| b.map(|b| b.to_vec()))), buf: vec![], done: false }
    }
    pub async fn next(&mut self) -> Result<Option<String>> {
        loop {
            if let Some(i) = self.buf.iter().position(|b| *b == b'\n') {
                let mut l: Vec<u8> = self.buf.drain(..=i).collect();
                l.pop();
                if l.last() == Some(&b'\r') {
                    l.pop();
                }
                return Ok(Some(String::from_utf8_lossy(&l).into_owned()));
            }
            if self.done {
                return Ok((!self.buf.is_empty()).then(|| String::from_utf8_lossy(&std::mem::take(&mut self.buf)).into_owned()));
            }
            match self.body.next().await {
                Some(b) => self.buf.extend(b?),
                None => self.done = true,
            }
            if self.buf.len() > MAX_LINE {
                return Err(Error::provider("rejected", "The service sent an oversized response."));
            }
        }
    }
    /// Next SSE `data:` payload. Event names are repeated inside the payload by every provider used here.
    pub async fn data(&mut self) -> Result<Option<String>> {
        while let Some(l) = self.next().await? {
            if let Some(d) = l.strip_prefix("data:") {
                let d = d.trim_start();
                if !d.is_empty() && d != "[DONE]" {
                    return Ok(Some(d.to_string()));
                }
            }
        }
        Ok(None)
    }
}

/// The first words of an answer. Small models begin with empty lines, or repeat the date that stands before each
/// question in square brackets. Both are left out, also when they arrive in pieces.
#[derive(Default)]
pub struct Opening {
    begun: bool,
    hold: String,
}
impl Opening {
    pub fn push(&mut self, s: &str) -> String {
        if self.begun {
            return s.to_string();
        }
        self.hold.push_str(s);
        loop {
            let t = self.hold.trim_start();
            if t.is_empty() || (t.starts_with('[') && t.len() <= 60 && !t.contains(']')) {
                return String::new();
            }
            let date = t.strip_prefix('[').and_then(|x| x.split_once(']')).filter(|(d, _)| d.len() <= 60 && d.contains(':') && d.chars().filter(char::is_ascii_digit).count() >= 8);
            match date {
                Some((_, rest)) => self.hold = rest.trim_start_matches(']').to_string(),
                None => {
                    let out = t.to_string();
                    (self.begun, self.hold) = (true, String::new());
                    return out;
                }
            }
        }
    }
    pub fn finish(&mut self) -> String {
        self.begun = true;
        std::mem::take(&mut self.hold).trim_start().to_string()
    }
}

/// Separates `<think>` blocks that some local servers leave inside the visible text, even when a tag is split between chunks.
#[derive(Default)]
pub struct ThinkSplitter {
    inside: bool,
    hold: String,
}
impl ThinkSplitter {
    pub fn push(&mut self, s: &str) -> Vec<(bool, String)> {
        self.hold.push_str(s);
        let mut out = vec![];
        loop {
            let tag = if self.inside { "</think>" } else { "<think>" };
            if let Some(i) = self.hold.find(tag) {
                let head: String = self.hold.drain(..i + tag.len()).collect();
                let head = &head[..i];
                if !head.is_empty() {
                    out.push((self.inside, head.to_string()));
                }
                self.inside = !self.inside;
                continue;
            }
            // keep back the longest tail that could still become the tag
            let keep = (1..tag.len()).rev().find(|n| self.hold.ends_with(&tag[..*n])).unwrap_or(0);
            let cut = self.hold.len() - keep;
            if cut > 0 {
                out.push((self.inside, self.hold.drain(..cut).collect()));
            }
            return out;
        }
    }
    pub fn finish(&mut self) -> Option<(bool, String)> {
        (!self.hold.is_empty()).then(|| (self.inside, std::mem::take(&mut self.hold)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_answer_does_not_begin_with_the_date_of_the_question() {
        let say = |c: &[&str]| { let mut o = Opening::default(); let mut t: String = c.iter().map(|x| o.push(x)).collect(); t += &o.finish(); t };
        assert_eq!(say(&["\n", "[Satur", "day, 26 December 2026, 23:", "41]", "\n\nThe sky", " is blue [1]."]), "The sky is blue [1].");
        assert_eq!(say(&["[[Sat, 26 Dec 2026, 23:41]]", "  Hello"]), "Hello");
        assert_eq!(say(&["[", "Read", " this](https://a.com) at 12:30"]), "[Read this](https://a.com) at 12:30");
        assert_eq!(say(&["[1, 2, 3]"]), "[1, 2, 3]");
        assert_eq!(say(&["[x"]), "[x");
        assert_eq!(say(&["  ", "Paris", "  \n"]), "Paris  \n");
    }
    #[test]
    fn think_tags_across_chunks() {
        let mut t = ThinkSplitter::default();
        let (mut r, mut v) = (String::new(), String::new());
        for c in ["<th", "ink>plan", " it</thi", "nk>", "Hello <", "b> world"] {
            for (think, s) in t.push(c) {
                if think { r += &s } else { v += &s }
            }
        }
        if let Some((_, s)) = t.finish() {
            v += &s;
        }
        assert_eq!((r.as_str(), v.as_str()), ("plan it", "Hello <b> world"));
    }
}
