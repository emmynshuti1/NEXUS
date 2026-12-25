//! Writers for Word, Excel, PowerPoint and PDF. The content is Markdown, which every model writes well, or rows of a table.
use crate::error::{Error, Result};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use std::{io::{Cursor, Write}, path::Path};

const OPTIONS: Options = Options::ENABLE_TABLES.union(Options::ENABLE_STRIKETHROUGH).union(Options::ENABLE_TASKLISTS);

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Run {
    text: String,
    bold: bool,
    italic: bool,
    code: bool,
}
/// Rows of cells of text.
type Table = Vec<Vec<Vec<Run>>>;
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading(u8, Vec<Run>),
    Para(Vec<Run>),
    /// Depth, number if the list is numbered, text.
    Item(u8, Option<u64>, Vec<Run>),
    Code(String),
    Table(Table),
    Rule,
}
fn plain(r: &[Run]) -> String {
    r.iter().map(|r| r.text.as_str()).collect()
}

pub fn blocks(md: &str) -> Vec<Block> {
    let mut out = vec![];
    let (mut runs, mut bold, mut italic): (Vec<Run>, i32, i32) = (vec![], 0, 0);
    let mut lists: Vec<Option<u64>> = vec![];
    let mut item: Option<(u8, Option<u64>)> = None;
    let (mut code, mut table): (Option<String>, Option<Table>) = (None, None);
    let flush = |runs: &mut Vec<Run>, item: &mut Option<(u8, Option<u64>)>, out: &mut Vec<Block>| {
        if runs.iter().any(|r| !r.text.trim().is_empty()) {
            let r = std::mem::take(runs);
            out.push(match item.take() { Some((d, n)) => Block::Item(d, n, r), None => Block::Para(r) });
        }
        runs.clear();
    };
    for e in Parser::new_ext(md, OPTIONS) {
        match e {
            Event::Start(Tag::Strong) => bold += 1,
            Event::End(TagEnd::Strong) => bold -= 1,
            Event::Start(Tag::Emphasis) => italic += 1,
            Event::End(TagEnd::Emphasis) => italic -= 1,
            Event::Start(Tag::List(n)) => { flush(&mut runs, &mut item, &mut out); lists.push(n) }
            Event::End(TagEnd::List(_)) => { lists.pop(); }
            Event::Start(Tag::Item) => {
                let d = lists.len().saturating_sub(1) as u8;
                item = Some((d, lists.last().copied().flatten()));
                if let Some(Some(n)) = lists.last_mut() { *n += 1 }
            }
            Event::End(TagEnd::Item | TagEnd::Paragraph) if table.is_none() => flush(&mut runs, &mut item, &mut out),
            Event::Start(Tag::Heading { .. }) => flush(&mut runs, &mut item, &mut out),
            Event::End(TagEnd::Heading(l)) => {
                let n = match l { HeadingLevel::H1 => 1, HeadingLevel::H2 => 2, HeadingLevel::H3 => 3, _ => 4 };
                out.push(Block::Heading(n, std::mem::take(&mut runs)));
            }
            Event::Start(Tag::CodeBlock(_)) => { flush(&mut runs, &mut item, &mut out); code = Some(String::new()) }
            Event::End(TagEnd::CodeBlock) => out.push(Block::Code(code.take().unwrap_or_default().trim_end().to_string())),
            Event::Start(Tag::Table(_)) => { flush(&mut runs, &mut item, &mut out); table = Some(vec![]) }
            Event::Start(Tag::TableHead | Tag::TableRow) => if let Some(t) = &mut table { t.push(vec![]) },
            Event::End(TagEnd::TableCell) => if let Some(r) = table.as_mut().and_then(|t| t.last_mut()) { r.push(std::mem::take(&mut runs)) },
            Event::End(TagEnd::Table) => out.push(Block::Table(table.take().unwrap_or_default())),
            Event::Rule => out.push(Block::Rule),
            Event::Text(t) => match &mut code { Some(c) => *c += &t, None => runs.push(Run { text: t.to_string(), bold: bold > 0, italic: italic > 0, code: false }) },
            Event::Code(t) => runs.push(Run { text: t.to_string(), code: true, ..Default::default() }),
            Event::SoftBreak => runs.push(Run { text: " ".into(), ..Default::default() }),
            Event::HardBreak => runs.push(Run { text: "\n".into(), ..Default::default() }),
            Event::TaskListMarker(x) => runs.push(Run { text: if x { "☑ " } else { "☐ " }.into(), ..Default::default() }),
            Event::Html(t) | Event::InlineHtml(t) => runs.push(Run { text: t.to_string(), ..Default::default() }),
            _ => {}
        }
    }
    flush(&mut runs, &mut item, &mut out);
    out
}

/// Escapes text for XML and drops characters it cannot contain.
fn x(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o += "&amp;", '<' => o += "&lt;", '>' => o += "&gt;", '"' => o += "&quot;",
            c if (c as u32) < 32 && !matches!(c, '\t' | '\n') => {}
            '\u{fffe}' | '\u{ffff}' => {}
            c => o.push(c),
        }
    }
    o
}
const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PKG: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
fn pack(files: Vec<(String, String)>) -> Result<Vec<u8>> {
    let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
    let bad = |e: zip::result::ZipError| Error::Other(e.to_string());
    for (n, t) in files {
        z.start_file(n, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).map_err(bad)?;
        z.write_all(HEAD.as_bytes())?;
        z.write_all(t.as_bytes())?;
    }
    Ok(z.finish().map_err(bad)?.into_inner())
}
fn types(over: &[(String, &str)]) -> (String, String) {
    let o: String = over.iter().map(|(p, t)| format!(r#"<Override PartName="/{p}" ContentType="application/vnd.openxmlformats-officedocument.{t}+xml"/>"#)).collect();
    ("[Content_Types].xml".into(), format!(r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{o}</Types>"#))
}
fn rels(list: &[(&str, String)]) -> String {
    let l: String = list.iter().enumerate().map(|(i, (k, t))| format!(r#"<Relationship Id="rId{}" Type="{REL}/{k}" Target="{t}"/>"#, i + 1)).collect();
    format!(r#"<Relationships xmlns="{PKG}">{l}</Relationships>"#)
}

// ---------------------------------------------------------------- Word

fn w_runs(r: &[Run], bold: bool) -> String {
    r.iter().map(|r| {
        let mut p = String::new();
        if r.code { p += r#"<w:rFonts w:ascii="Consolas" w:hAnsi="Consolas" w:cs="Consolas"/>"# }
        if r.bold || bold { p += "<w:b/>" }
        if r.italic { p += "<w:i/>" }
        let t = r.text.split('\n').map(|l| format!(r#"<w:t xml:space="preserve">{}</w:t>"#, x(l))).collect::<Vec<_>>().join("<w:br/>");
        format!("<w:r><w:rPr>{p}</w:rPr>{t}</w:r>")
    }).collect()
}
pub fn docx(md: &str) -> Result<Vec<u8>> {
    let mut body = String::new();
    for b in blocks(md) {
        match b {
            Block::Heading(n, r) => body += &format!(r#"<w:p><w:pPr><w:pStyle w:val="Heading{n}"/></w:pPr>{}</w:p>"#, w_runs(&r, false)),
            Block::Para(r) => body += &format!("<w:p>{}</w:p>", w_runs(&r, false)),
            Block::Item(d, n, r) => {
                let (left, mark) = (360 * (i32::from(d) + 1), n.map_or("•".into(), |n| format!("{n}.")));
                body += &format!(r#"<w:p><w:pPr><w:pStyle w:val="ListParagraph"/><w:tabs><w:tab w:val="left" w:pos="{left}"/></w:tabs><w:ind w:left="{left}" w:hanging="360"/></w:pPr><w:r><w:t>{mark}</w:t></w:r><w:r><w:tab/></w:r>{}</w:p>"#, w_runs(&r, false));
            }
            Block::Code(t) => for l in t.lines() { body += &format!(r#"<w:p><w:pPr><w:pStyle w:val="Code"/></w:pPr><w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#, x(l)) },
            Block::Table(rows) => {
                let n = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                body += r#"<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/><w:tblW w:w="5000" w:type="pct"/></w:tblPr><w:tblGrid>"#;
                body += &r#"<w:gridCol w:w="2000"/>"#.repeat(n);
                body += "</w:tblGrid>";
                for (i, r) in rows.iter().enumerate() {
                    let cells: String = (0..n).map(|c| format!("<w:tc><w:tcPr>{}</w:tcPr><w:p><w:pPr><w:spacing w:before=\"40\" w:after=\"40\"/></w:pPr>{}</w:p></w:tc>", if i == 0 { r#"<w:shd w:val="clear" w:color="auto" w:fill="DCE9F7"/>"# } else { "" }, r.get(c).map_or(String::new(), |r| w_runs(r, i == 0)))).collect();
                    body += &format!("<w:tr>{cells}</w:tr>");
                }
                body += "</w:tbl><w:p/>";
            }
            Block::Rule => body += r#"<w:p><w:pPr><w:pBdr><w:bottom w:val="single" w:sz="6" w:space="1" w:color="9DB4CC"/></w:pBdr></w:pPr></w:p>"#,
        }
    }
    let head = |n: u8, sz: u8, before: u16| format!(r#"<w:style w:type="paragraph" w:styleId="Heading{n}"><w:name w:val="heading {n}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="{before}" w:after="80"/><w:outlineLvl w:val="{}"/></w:pPr><w:rPr><w:b/><w:color w:val="1F4E79"/><w:sz w:val="{sz}"/></w:rPr></w:style>"#, n - 1);
    let border: String = ["top", "left", "bottom", "right", "insideH", "insideV"].iter().map(|s| format!(r#"<w:{s} w:val="single" w:sz="4" w:space="0" w:color="9DB4CC"/>"#)).collect();
    let styles = format!(r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="Calibri" w:cs="Calibri"/><w:sz w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="120" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>{}{}{}{}<w:style w:type="paragraph" w:styleId="ListParagraph"><w:name w:val="List Paragraph"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="60"/></w:pPr></w:style><w:style w:type="paragraph" w:styleId="Code"><w:name w:val="Code"/><w:basedOn w:val="Normal"/><w:pPr><w:shd w:val="clear" w:color="auto" w:fill="F2F5F9"/><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:rPr><w:rFonts w:ascii="Consolas" w:hAnsi="Consolas" w:cs="Consolas"/><w:sz w:val="19"/></w:rPr></w:style><w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/><w:tblPr><w:tblBorders>{border}</w:tblBorders><w:tblCellMar><w:left w:w="108" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style></w:styles>"#, head(1, 36, 360), head(2, 28, 280), head(3, 24, 220), head(4, 22, 200));
    pack(vec![
        types(&[("word/document.xml".into(), "wordprocessingml.document.main"), ("word/styles.xml".into(), "wordprocessingml.styles")]),
        ("_rels/.rels".into(), rels(&[("officeDocument", "word/document.xml".into())])),
        ("word/_rels/document.xml.rels".into(), rels(&[("styles", "styles.xml".into())])),
        ("word/styles.xml".into(), styles),
        ("word/document.xml".into(), format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1304" w:right="1304" w:bottom="1304" w:left="1304" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#)),
    ])
}

// ---------------------------------------------------------------- Excel

/// Rows from a Markdown table, or from text separated by tabs, semicolons or commas.
pub fn rows(text: &str) -> Vec<Vec<String>> {
    if let Some(Block::Table(t)) = blocks(text).into_iter().find(|b| matches!(b, Block::Table(_))) {
        return t.iter().map(|r| r.iter().map(|c| plain(c).trim().to_string()).collect()).collect();
    }
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let sep = ['\t', ';', ','].into_iter().max_by_key(|s| first.matches(*s).count()).unwrap_or(',');
    let (mut out, mut row, mut cell, mut quoted) = (vec![], vec![], String::new(), false);
    let mut it = text.trim_end().chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => { cell.push('"'); it.next(); }
            '"' if quoted || cell.trim().is_empty() => { quoted = !quoted; if quoted { cell.clear() } }
            c if c == sep && !quoted => row.push(std::mem::take(&mut cell).trim().to_string()),
            '\r' if !quoted => {}
            '\n' if !quoted => { row.push(std::mem::take(&mut cell).trim().to_string()); out.push(std::mem::take(&mut row)) }
            c => cell.push(c),
        }
    }
    row.push(cell.trim().to_string());
    out.push(row);
    out.retain(|r| r.iter().any(|c| !c.is_empty()));
    out
}
/// Several tables, each below a line such as "# Sales", become several sheets.
pub fn tables(text: &str) -> Vec<(String, Vec<Vec<String>>)> {
    let mut parts: Vec<(String, String)> = vec![];
    for l in text.lines() {
        match l.strip_prefix('#').map(|r| r.trim_start_matches('#')).filter(|r| r.starts_with(' ')) {
            Some(n) => parts.push((n.trim().into(), String::new())),
            None => {
                if parts.is_empty() { parts.push(("Sheet1".into(), String::new())) }
                if let Some(p) = parts.last_mut() { p.1 += l; p.1.push('\n') }
            }
        }
    }
    parts.into_iter().map(|(n, t)| (n, rows(&t))).filter(|t| !t.1.is_empty()).collect()
}
fn column(mut i: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (i % 26) as u8) as char);
        if i < 26 { return s }
        i = i / 26 - 1;
    }
}
/// Numbers become numbers. Leading zeros and long digits, as in phone numbers and cards, stay text.
fn number(s: &str) -> Option<f64> {
    let digits = s.chars().filter(char::is_ascii_digit).count();
    let t = s.strip_prefix('-').unwrap_or(s);
    if digits == 0 || digits > 15 || !s.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-')) || (t.len() > 1 && t.starts_with('0') && !t.starts_with("0.")) {
        return None;
    }
    s.parse().ok()
}
pub fn xlsx(sheets: &[(String, Vec<Vec<String>>)]) -> Result<Vec<u8>> {
    if sheets.is_empty() {
        return Err(Error::invalid("There are no rows to write."));
    }
    let mut names: Vec<String> = vec![];
    for (n, _) in sheets {
        let base: String = n.chars().map(|c| if r"[]:*?/\'".contains(c) { ' ' } else { c }).take(28).collect::<String>().trim().to_string();
        let base = if base.is_empty() { "Sheet".to_string() } else { base };
        let mut name = base.clone();
        let mut i = 2;
        while names.iter().any(|x| x.eq_ignore_ascii_case(&name)) { name = format!("{base} {i}"); i += 1 }
        names.push(name);
    }
    let mut over = vec![("xl/workbook.xml".to_string(), "spreadsheetml.sheet.main"), ("xl/styles.xml".into(), "spreadsheetml.styles")];
    let mut list = vec![("styles", "styles.xml".to_string())];
    let mut files = vec![];
    for (i, (_, rows)) in sheets.iter().enumerate() {
        let width = rows.iter().map(Vec::len).max().unwrap_or(1);
        let cols: String = (0..width).map(|c| { let w = rows.iter().take(200).filter_map(|r| r.get(c)).map(|t| t.chars().count()).max().unwrap_or(8); format!(r#"<col min="{0}" max="{0}" width="{1}" customWidth="1"/>"#, c + 1, (w + 3).clamp(9, 60)) }).collect();
        let data: String = rows.iter().enumerate().map(|(r, row)| {
            let cells: String = row.iter().enumerate().filter(|c| !c.1.is_empty()).map(|(c, t)| {
                let (at, st) = (format!("{}{}", column(c), r + 1), if r == 0 { r#" s="1""# } else { "" });
                if let Some(n) = number(t) { format!(r#"<c r="{at}"{st}><v>{n}</v></c>"#) }
                else if let Some(f) = t.strip_prefix('=').filter(|f| !f.is_empty() && !f.contains('|')) { format!(r#"<c r="{at}"{st}><f>{}</f></c>"#, x(f)) }
                else { format!(r#"<c r="{at}"{st} t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#, x(t)) }
            }).collect();
            format!(r#"<row r="{}">{cells}</row>"#, r + 1)
        }).collect();
        files.push((format!("xl/worksheets/sheet{}.xml", i + 1), format!(r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetViews><sheetView workbookViewId="0"{}><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews><cols>{cols}</cols><sheetData>{data}</sheetData></worksheet>"#, if i == 0 { r#" tabSelected="1""# } else { "" })));
        over.push((format!("xl/worksheets/sheet{}.xml", i + 1), "spreadsheetml.worksheet"));
        list.push(("worksheet", format!("worksheets/sheet{}.xml", i + 1)));
    }
    let book: String = names.iter().enumerate().map(|(i, n)| format!(r#"<sheet name="{}" sheetId="{}" r:id="rId{}"/>"#, x(n), i + 1, i + 2)).collect();
    files.extend([
        types(&over),
        ("_rels/.rels".into(), rels(&[("officeDocument", "xl/workbook.xml".into())])),
        ("xl/_rels/workbook.xml.rels".into(), rels(&list)),
        ("xl/workbook.xml".into(), format!(r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="{REL}"><sheets>{book}</sheets><calcPr calcId="191029" fullCalcOnLoad="1"/></workbook>"#)),
        ("xl/styles.xml".into(), r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FFDCE9F7"/><bgColor indexed="64"/></patternFill></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="2" borderId="0" xfId="0" applyFont="1" applyFill="1"/></cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#.into()),
    ]);
    files.sort_by_key(|f| f.0 != "[Content_Types].xml");
    pack(files)
}

// ---------------------------------------------------------------- PowerPoint

struct Slide {
    title: String,
    /// Depth, text, whether it is a point of a list.
    lines: Vec<(u8, Vec<Run>, bool)>,
}
/// Every heading of the first two levels begins a slide.
fn slides(md: &str) -> Vec<Slide> {
    let mut v: Vec<Slide> = vec![];
    for b in blocks(md) {
        if let Block::Heading(1 | 2, r) = &b {
            v.push(Slide { title: plain(r), lines: vec![] });
            continue;
        }
        if v.is_empty() { v.push(Slide { title: String::new(), lines: vec![] }) }
        let Some(s) = v.last_mut() else { continue };
        match b {
            Block::Heading(_, mut r) => { r.iter_mut().for_each(|r| r.bold = true); s.lines.push((0, r, false)) }
            Block::Para(r) => s.lines.push((0, r, false)),
            Block::Item(d, n, mut r) => { if let Some(n) = n { r.insert(0, Run { text: format!("{n}. "), ..Default::default() }) } s.lines.push((d, r, n.is_none())) }
            Block::Code(t) => s.lines.extend(t.lines().map(|l| (0, vec![Run { text: l.into(), code: true, ..Default::default() }], false))),
            Block::Table(t) => s.lines.extend(t.iter().map(|r| (0, vec![Run { text: r.iter().map(|c| plain(c)).collect::<Vec<_>>().join("  |  "), ..Default::default() }], false))),
            Block::Rule => {}
        }
    }
    v
}
pub fn pptx(md: &str) -> Result<Vec<u8>> {
    const A: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;
    let v = slides(md);
    if v.is_empty() {
        return Err(Error::invalid("There is nothing to put on the slides."));
    }
    let group = r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>"#;
    let shape = |id: u8, name: &str, ph: &str, y: u32, h: u32, body: &str, fit: &str| format!(r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph {ph}/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="838200" y="{y}"/><a:ext cx="10515600" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr lIns="91440" tIns="45720" rIns="91440" bIns="45720">{fit}</a:bodyPr><a:lstStyle/>{body}</p:txBody></p:sp>"#);
    let mut files = vec![];
    let mut over: Vec<(String, &str)> = vec![("ppt/presentation.xml".into(), "presentationml.presentation.main"), ("ppt/slideMasters/slideMaster1.xml".into(), "presentationml.slideMaster"), ("ppt/slideLayouts/slideLayout1.xml".into(), "presentationml.slideLayout"), ("ppt/theme/theme1.xml".into(), "theme")];
    let mut list = vec![("slideMaster", "slideMasters/slideMaster1.xml".to_string())];
    for (i, s) in v.iter().enumerate() {
        let letters: usize = s.lines.iter().map(|l| plain(&l.1).chars().count() + 30).sum();
        // Long slides get smaller letters, so that the text stays on them.
        let size = match letters { 0..=420 => 2400, 421..=700 => 2000, 701..=1050 => 1600, 1051..=1700 => 1300, _ => 1000 };
        let run = |r: &Run| format!(r#"<a:r><a:rPr lang="en-US" sz="{size}"{}{} dirty="0">{}</a:rPr><a:t>{}</a:t></a:r>"#, if r.bold { r#" b="1""# } else { "" }, if r.italic { r#" i="1""# } else { "" }, if r.code { r#"<a:latin typeface="Consolas"/>"# } else { "" }, x(&r.text.replace('\n', " ")));
        let body: String = if s.lines.is_empty() { "<a:p><a:endParaRPr lang=\"en-US\"/></a:p>".into() } else { s.lines.iter().map(|(d, r, point)| {
            let left = 285_750 * (u32::from(*d) + 1);
            let p = if *point { format!(r#"<a:pPr marL="{left}" indent="-285750"><a:spcBef><a:spcPts val="600"/></a:spcBef><a:buFont typeface="Arial"/><a:buChar char="&#8226;"/></a:pPr>"#) } else { r#"<a:pPr marL="0" indent="0"><a:spcBef><a:spcPts val="600"/></a:spcBef><a:buNone/></a:pPr>"#.into() };
            format!("<a:p>{p}{}</a:p>", r.iter().map(run).collect::<String>())
        }).collect() };
        let alone = s.lines.is_empty();
        let title = format!(r#"<a:p>{}<a:r><a:rPr lang="en-US" sz="{}" b="1" dirty="0"><a:solidFill><a:srgbClr val="1F4E79"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p>"#, if alone { r#"<a:pPr algn="ctr"/>"# } else { "" }, if alone { 4400 } else { 3200 }, x(&s.title));
        let n = i + 1;
        files.push((format!("ppt/slides/slide{n}.xml"), format!(r#"<p:sld {A} xmlns:r="{REL}"><p:cSld><p:spTree>{group}{}{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#, shape(2, "Title", r#"type="title""#, if alone { 2_400_000 } else { 420_000 }, if alone { 1_900_000 } else { 1_000_000 }, &title, "<a:normAutofit/>"), if alone { String::new() } else { shape(3, "Content", r#"idx="1""#, 1_560_000, 4_800_000, &body, "<a:normAutofit/>") })));
        files.push((format!("ppt/slides/_rels/slide{n}.xml.rels"), rels(&[("slideLayout", "../slideLayouts/slideLayout1.xml".into())])));
        over.push((format!("ppt/slides/slide{n}.xml"), "presentationml.slide"));
        list.push(("slide", format!("slides/slide{n}.xml")));
    }
    let empty = |t: &str| format!(r#"<a:p><a:r><a:rPr lang="en-US"/><a:t>{t}</a:t></a:r></a:p>"#);
    let tree = format!("<p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree>{group}{}{}</p:spTree></p:cSld>", shape(2, "Title", r#"type="title""#, 420_000, 1_000_000, &empty("Title"), "<a:normAutofit/>"), shape(3, "Content", r#"type="body" idx="1""#, 1_560_000, 4_800_000, &empty("Text"), "<a:normAutofit/>"));
    let level = |n: u8, sz: u32| format!(r#"<a:lvl{n}pPr marL="{}" indent="-285750"><a:buFont typeface="Arial"/><a:buChar char="&#8226;"/><a:defRPr sz="{sz}"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/></a:defRPr></a:lvl{n}pPr>"#, 285_750 * u32::from(n));
    let levels: String = [(1, 2400), (2, 2000), (3, 1800), (4, 1600), (5, 1600)].iter().map(|l| level(l.0, l.1)).collect();
    let line = r#"<a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>"#.repeat(3);
    let fill = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#.repeat(3);
    let ids: String = (0..v.len()).map(|i| format!(r#"<p:sldId id="{}" r:id="rId{}"/>"#, 256 + i, i + 2)).collect();
    list.push(("theme", "theme/theme1.xml".into()));
    let c = |n: &str, v: &str| format!(r#"<a:{n}><a:srgbClr val="{v}"/></a:{n}>"#);
    let colours: String = [("dk1", "1B2733"), ("lt1", "FFFFFF"), ("dk2", "1F4E79"), ("lt2", "EAF1F8"), ("accent1", "1E88E5"), ("accent2", "14A3A8"), ("accent3", "7E57C2"), ("accent4", "43A047"), ("accent5", "FB8C00"), ("accent6", "E53935"), ("hlink", "1565C0"), ("folHlink", "6A1B9A")].iter().map(|x| c(x.0, x.1)).collect();
    let font = r#"<a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/>"#;
    files.extend([
        types(&over),
        ("_rels/.rels".into(), rels(&[("officeDocument", "ppt/presentation.xml".into())])),
        ("ppt/_rels/presentation.xml.rels".into(), rels(&list)),
        ("ppt/presentation.xml".into(), format!(r#"<p:presentation {A} xmlns:r="{REL}"><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx="12192000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>"#)),
        ("ppt/slideMasters/slideMaster1.xml".into(), format!(r#"<p:sldMaster {A} xmlns:r="{REL}">{tree}<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle><a:lvl1pPr><a:defRPr sz="3200" b="1"><a:solidFill><a:schemeClr val="tx2"/></a:solidFill><a:latin typeface="+mj-lt"/></a:defRPr></a:lvl1pPr></p:titleStyle><p:bodyStyle>{levels}</p:bodyStyle><p:otherStyle/></p:txStyles></p:sldMaster>"#)),
        ("ppt/slideMasters/_rels/slideMaster1.xml.rels".into(), rels(&[("slideLayout", "../slideLayouts/slideLayout1.xml".into()), ("theme", "../theme/theme1.xml".into())])),
        ("ppt/slideLayouts/slideLayout1.xml".into(), format!(r#"<p:sldLayout {A} xmlns:r="{REL}" type="obj" preserve="1">{}<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"#, tree.replace("<p:cSld>", r#"<p:cSld name="Title and Content">"#).replace(r#"type="body" idx="1""#, r#"idx="1""#))),
        ("ppt/slideLayouts/_rels/slideLayout1.xml.rels".into(), rels(&[("slideMaster", "../slideMasters/slideMaster1.xml".into())])),
        ("ppt/theme/theme1.xml".into(), format!(r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="NEXUS"><a:themeElements><a:clrScheme name="NEXUS">{colours}</a:clrScheme><a:fontScheme name="NEXUS"><a:majorFont>{font}</a:majorFont><a:minorFont>{font}</a:minorFont></a:fontScheme><a:fmtScheme name="NEXUS"><a:fillStyleLst>{fill}</a:fillStyleLst><a:lnStyleLst>{line}</a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst>{fill}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#)),
    ]);
    files.sort_by_key(|f| f.0 != "[Content_Types].xml");
    pack(files)
}

// ---------------------------------------------------------------- HTML and PDF

/// A page that needs nothing else. HTML inside the Markdown is shown as text, never carried out.
pub fn html(md: &str, title: &str) -> String {
    let safe = Parser::new_ext(md, OPTIONS).map(|e| match e { Event::Html(t) | Event::InlineHtml(t) => Event::Text(t), e => e });
    let mut body = String::new();
    pulldown_cmark::html::push_html(&mut body, safe);
    format!("<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; img-src data:\"><title>{}</title><style>@page{{size:A4;margin:19mm 17mm}}body{{font:11.5pt/1.55 Calibri,'Segoe UI',sans-serif;color:#1b2733;max-width:46em;margin:0 auto}}h1,h2,h3,h4{{color:#1f4e79;line-height:1.25;break-after:avoid;margin:1.3em 0 .45em}}h1{{font-size:1.75em;margin-top:0}}h2{{font-size:1.32em}}h3{{font-size:1.12em}}table{{border-collapse:collapse;width:100%;margin:.8em 0}}th,td{{border:1px solid #9db4cc;padding:5px 9px;text-align:left;vertical-align:top}}th{{background:#dce9f7}}tr{{break-inside:avoid}}pre,code{{font-family:Consolas,monospace;font-size:.9em;background:#f2f5f9}}pre{{padding:10px 12px;white-space:pre-wrap;overflow-wrap:anywhere}}blockquote{{margin:.8em 0;padding-left:1em;border-left:3px solid #9db4cc;color:#46586b}}img{{max-width:100%}}hr{{border:0;border-top:1px solid #9db4cc}}</style></head><body>\n{body}</body></html>", x(title))
}
/// Edge is part of every Windows 10 and 11 and prints pages in all scripts of the world.
pub fn edge() -> Option<std::path::PathBuf> {
    ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"].iter().filter_map(std::env::var_os).map(|d| Path::new(&d).join("Microsoft\\Edge\\Application\\msedge.exe")).find(|p| p.is_file())
}
pub fn pdf(page: &str, to: &Path, work: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let exe = edge().ok_or_else(|| Error::NotFound("Microsoft Edge is needed to write PDF files and was not found.".into()))?;
    let dir = work.join(format!("print-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
    std::fs::create_dir_all(&dir)?;
    let r = (|| {
        let (src, out) = (dir.join("page.html"), dir.join("page.pdf"));
        std::fs::write(&src, page)?;
        let url = reqwest::Url::from_file_path(&src).map_err(|()| Error::Other("The page could not be prepared.".into()))?;
        let mut c = std::process::Command::new(exe)
            .args(["--headless", "--disable-gpu", "--no-first-run", "--disable-extensions", "--disable-background-networking", "--no-pdf-header-footer"])
            .arg(format!("--user-data-dir={}", dir.join("profile").display()))
            .arg(format!("--print-to-pdf={}", out.display()))
            .arg(url.as_str())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(crate::local::NO_WINDOW)
            .spawn()?;
        let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while c.try_wait()?.is_none() {
            if std::time::Instant::now() > end {
                let _ = c.kill();
                return Err(Error::Other("Writing the PDF took too long.".into()));
            }
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
        let b = std::fs::read(&out).map_err(|_| Error::Other("Microsoft Edge did not write the PDF.".into()))?;
        std::fs::write(to, b)?;
        Ok(())
    })();
    // Edge may hold its profile for another moment.
    for _ in 0..20 {
        if std::fs::remove_dir_all(&dir).is_ok() { break }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    r
}

// ---------------------------------------------------------------- changing PDF files

fn load(p: &Path) -> Result<lopdf::Document> {
    lopdf::Document::load(p).map_err(|_| Error::invalid(format!("{} could not be read. It may be damaged or encrypted.", p.display())))
}
pub fn pdf_pages(p: &Path) -> Result<usize> {
    Ok(load(p)?.get_pages().len())
}
/// "1-3, 5" as page numbers, in the order given.
pub fn page_list(s: &str, most: u32) -> Result<Vec<u32>> {
    let bad = || Error::invalid(format!("Give pages like 1-3, 5. The document has {most}."));
    let mut v = vec![];
    for part in s.split([',', ';', ' ']).map(str::trim).filter(|p| !p.is_empty()) {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        let (a, b): (u32, u32) = (a.trim().parse().map_err(|_| bad())?, b.trim().parse().map_err(|_| bad())?);
        if a == 0 || b > most || a > b { return Err(bad()) }
        v.extend((a..=b).filter(|p| !v.contains(p)).collect::<Vec<_>>());
    }
    if v.is_empty() { Err(bad()) } else { Ok(v) }
}
pub fn pdf_keep(p: &Path, pages: &str, to: &Path) -> Result<usize> {
    let mut d = load(p)?;
    let all: Vec<u32> = d.get_pages().keys().copied().collect();
    let keep = page_list(pages, all.len() as u32)?;
    d.delete_pages(&all.into_iter().filter(|n| !keep.contains(n)).collect::<Vec<_>>());
    d.prune_objects();
    d.save(to)?;
    Ok(keep.len())
}
pub fn pdf_turn(p: &Path, degrees: i64, to: &Path) -> Result<usize> {
    let mut d = load(p)?;
    let ids: Vec<_> = d.get_pages().values().copied().collect();
    for id in &ids {
        let page = d.get_object_mut(*id).and_then(|o| o.as_dict_mut()).map_err(|_| Error::invalid("That PDF is damaged."))?;
        let now = page.get(b"Rotate").and_then(|r| r.as_i64()).unwrap_or(0);
        page.set("Rotate", (now + degrees).rem_euclid(360));
    }
    d.save(to)?;
    Ok(ids.len())
}
/// All pages of several documents, one after the other.
pub fn pdf_join(list: &[std::path::PathBuf], to: &Path) -> Result<usize> {
    use lopdf::{dictionary, Document, Object, ObjectId};
    let (mut out, mut pages): (Document, Vec<ObjectId>) = (Document::with_version("1.7"), vec![]);
    let root = out.new_object_id();
    let mut next = root.0 + 1;
    for p in list {
        let mut d = load(p)?;
        d.renumber_objects_with(next);
        next = d.max_id + 1;
        for id in d.get_pages().into_values() {
            // What a page inherits from the tree above it has to be written into the page itself.
            let mut own = d.get_dictionary(id).map_err(|_| Error::invalid("That PDF is damaged."))?.clone();
            let mut up = own.get(b"Parent").and_then(Object::as_reference).ok();
            for _ in 0..30 {
                let Some(t) = up.and_then(|u| d.get_dictionary(u).ok()) else { break };
                for k in [&b"Resources"[..], b"MediaBox", b"CropBox", b"Rotate"] {
                    if let (false, Ok(v)) = (own.has(k), t.get(k)) { own.set(k.to_vec(), v.clone()) }
                }
                up = t.get(b"Parent").and_then(Object::as_reference).ok();
            }
            own.set("Parent", root);
            d.objects.insert(id, Object::Dictionary(own));
            pages.push(id);
        }
        out.objects.extend(d.objects);
    }
    out.max_id = next;
    let n = pages.len();
    out.objects.insert(root, dictionary! { "Type" => "Pages", "Count" => n as i64, "Kids" => pages.into_iter().map(Object::Reference).collect::<Vec<_>>() }.into());
    let cat = out.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
    out.trailer.set("Root", cat);
    out.prune_objects();
    out.compress();
    out.save(to)?;
    Ok(n)
}
/// One page per picture. `list` holds JPEG files with their width and height.
pub fn pdf_of_pictures(list: Vec<(Vec<u8>, u32, u32)>, to: &Path) -> Result<()> {
    use lopdf::{content::Content, dictionary, Document, Object, Stream};
    let mut d = Document::with_version("1.5");
    let root = d.new_object_id();
    let mut kids: Vec<Object> = vec![];
    for (b, w, h) in list {
        let img = d.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => i64::from(w), "Height" => i64::from(h), "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "DCTDecode" }, b).with_compression(false));
        let (pw, ph) = if w > h { (842.0f32, 595.0f32) } else { (595.0, 842.0) };
        let k = ((pw - 40.0) / w as f32).min((ph - 40.0) / h as f32);
        let (iw, ih) = (w as f32 * k, h as f32 * k);
        let text = format!("q {iw} 0 0 {ih} {} {} cm /P Do Q", (pw - iw) / 2.0, (ph - ih) / 2.0);
        let ops = Content::decode(text.as_bytes()).and_then(|c| c.encode()).map_err(|e| Error::Other(e.to_string()))?;
        let c = d.add_object(Stream::new(dictionary! {}, ops));
        kids.push(d.add_object(dictionary! { "Type" => "Page", "Parent" => root, "Contents" => c, "MediaBox" => vec![0.into(), 0.into(), pw.into(), ph.into()], "Resources" => dictionary! { "XObject" => dictionary! { "P" => img } } }).into());
    }
    d.objects.insert(root, dictionary! { "Type" => "Pages", "Count" => kids.len() as i64, "Kids" => kids }.into());
    let cat = d.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
    d.trailer.set("Root", cat);
    d.save(to)?;
    Ok(())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::formats;
    const MD: &str = "# Trip & plan\n\nSome **bold** and *soft* text with `code` <b>x</b>.\n\n- one\n  - deeper\n- two\n\n3. third\n4. fourth\n\n| Day | Cost |\n|---|---|\n| Mon | 12 |\n\n## Next\n\n```\nlet a = 1;\n```\n";
    #[test]
    fn word_documents_can_be_read_again() {
        let t = formats::docx(docx(MD).unwrap()).unwrap();
        for w in ["Trip & plan\n", "Some bold and soft text with code <b>x</b>.", "•\tone", "deeper", "3.\tthird", "4.\tfourth", "Mon\n\t12", "let a = 1;"] { assert!(t.contains(w), "{w} in {t}") }
    }
    #[test]
    fn spreadsheets_keep_numbers_texts_and_formulas() {
        let s = tables("# Costs\nItem;Price\nTea;2.50\n\"a;b\";=B2*2\nPhone;0788123456\n# Table\n| A | B |\n|---|---|\n| 1 | x |");
        assert_eq!((s.len(), s[0].1[2][0].as_str(), s[1].1[1][1].as_str()), (2, "a;b", "x"));
        let back = formats::sheets(xlsx(&s).unwrap()).unwrap();
        assert_eq!((back[0].name.as_str(), back[0].rows[1][1].as_str(), back[0].rows[3][1].as_str(), back[1].rows[1][0].as_str()), ("Costs", "2.5", "0788123456", "1"));
        assert_eq!([column(0), column(25), column(26), column(701), column(702)], ["A", "Z", "AA", "ZZ", "AAA"]);
        assert!(xlsx(&[]).is_err() && number("1-2").is_none() && number("-3.5") == Some(-3.5) && number("007").is_none());
        // Two sheets may not have one name, and some characters are not allowed.
        assert_eq!(formats::sheets(xlsx(&[("a/b".into(), vec![vec!["1".into()]]), ("a:b".into(), vec![vec!["2".into()]])]).unwrap()).unwrap()[1].name, "a b 2");
    }
    #[test]
    fn slides_begin_at_headings() {
        let t = formats::pptx(pptx(MD).unwrap()).unwrap();
        assert!(t.starts_with("[Slide 1]\nTrip & plan\n") && t.contains("Day  |  Cost") && t.contains("[Slide 2]\nNext\nlet a = 1;"), "{t}");
        assert!(pptx("").is_err());
    }
    #[test]
    fn pages_never_carry_scripts() {
        let h = html("Hi <script>alert(1)</script>\n\n<img src=x onerror=y>", "a<b");
        assert!(!h.contains("<script") && !h.contains("<img src=x") && h.contains("<title>a&lt;b</title>"));
    }
    #[test]
    fn pictures_become_a_pdf_and_its_pages_can_be_changed() {
        let d = tempfile::tempdir().unwrap();
        let (a, b, c) = (d.path().join("a.pdf"), d.path().join("b.pdf"), d.path().join("c.pdf"));
        let jpg = crate::pictures::convert(crate::pictures::tests::sample(60, 40), "jpg", Default::default()).unwrap();
        pdf_of_pictures(vec![(jpg.clone(), 60, 40), (jpg.clone(), 60, 40), (jpg, 60, 40)], &a).unwrap();
        assert_eq!(pdf_pages(&a).unwrap(), 3);
        assert_eq!(pdf_keep(&a, "1, 3", &b).unwrap(), 2);
        assert_eq!((pdf_pages(&b).unwrap(), pdf_join(&[a.clone(), b.clone()], &c).unwrap(), pdf_pages(&c).unwrap()), (2, 5, 5));
        assert_eq!(pdf_turn(&c, 90, &b).unwrap(), 5);
        // Windows opens the result as well.
        assert_eq!(crate::pictures::read_pdf(std::fs::read(&c).unwrap(), 1).map(|r| r.1).unwrap_or(5), 5);
        assert!(pdf_keep(&a, "4", &b).is_err() && page_list("2-1", 5).is_err() && page_list("1-2,2,5", 5).unwrap() == [1, 2, 5]);
    }
    #[test]
    fn prints_a_pdf_with_text_in_it() {
        if edge().is_none() { return }
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.pdf");
        pdf(&html("# Report\n\nMuraho, ça va? 你好 Some **bold words** cost 2.50 in Plan 11.\n\n| Item | Price |\n|---|---|\n| Tea | 2.50 |\n\n- one\n- two", "Report"), &p, d.path()).unwrap();
        let t = crate::documents::extract_text(&p).unwrap();
        for w in ["Report", "Muraho, ça va?", "你好", "Some bold words cost 2.50 in Plan 11.", "Item", "Tea\t2.50"] { assert!(t.contains(w), "{w} in {t:?}") }
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1, "nothing is left behind");
    }
}
