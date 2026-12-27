//! The languages of the interface. English is the source. Every other language is a list of translated texts, each under
//! a short number made from the English text. The user can correct any of them, and let their own AI model complete or
//! improve a language. What comes from the user lies in the data folder and always goes before what NEXUS brings.
use crate::{
    activity, chat,
    error::{Error, Result},
    state::AppState,
};
use serde::Serialize;
use serde_json::json;
use std::{collections::BTreeMap, io::Read, path::PathBuf};
use tauri::{AppHandle, Emitter, Manager};

const PACKS: &[(&str, usize, &[u8])] = include!(concat!(env!("OUT_DIR"), "/languages.rs"));
const LIST: &str = include_str!("../../languages/list.txt");
const KEYS: &str = include_str!("../../languages/keys.txt");
/// What a short text means, for a translator who sees nothing but the words.
const HINTS: &str = include_str!("../../languages/hints.txt");
/// Texts asked for at once. More would make a model lose lines.
const BATCH: usize = 40;

/// Code and English name.
pub fn all() -> impl Iterator<Item = (&'static str, &'static str)> {
    LIST.lines().filter_map(|l| { let mut p = l.split('|'); Some((p.next()?.trim(), p.nth(1)?.trim())) })
}
pub fn known(code: &str) -> bool {
    all().any(|l| l.0 == code)
}
/// Finds a language by its code, its English name or its own name.
pub fn find(s: &str) -> Option<&'static str> {
    let s = s.trim().to_lowercase();
    LIST.lines().find_map(|l| { let mut p = l.split('|'); let c = p.next()?.trim(); (c.to_lowercase() == s || p.take(2).any(|n| n.trim().to_lowercase() == s || (s.len() > 3 && n.to_lowercase().starts_with(&s)))).then_some(c) })
}
/// The same number as in src/lib/i18n.ts.
pub fn number(s: &str) -> String {
    format!("{:08x}", s.encode_utf16().fold(0x811c_9dc5u32, |h, c| (h ^ c as u32).wrapping_mul(0x0100_0193)))
}
fn keys() -> impl Iterator<Item = &'static str> {
    KEYS.lines().map(|l| l.trim_end_matches('\r')).filter(|l| !l.is_empty())
}
fn brought(code: &str) -> String {
    let Some(p) = PACKS.iter().find(|p| p.0 == code) else { return String::new() };
    let mut s = String::new();
    let _ = flate2::read::ZlibDecoder::new(p.2).read_to_string(&mut s);
    s
}
fn path(st: &AppState, code: &str) -> Result<PathBuf> {
    if known(code) { Ok(st.data_dir.join("languages").join(format!("{code}.tsv"))) } else { Err(Error::invalid("NEXUS does not know that language.")) }
}
fn mine(st: &AppState, code: &str) -> BTreeMap<String, String> {
    path(st, code).ok().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| lines(&t)).unwrap_or_default()
}
fn lines(t: &str) -> BTreeMap<String, String> {
    t.lines().filter_map(|l| l.trim_end_matches('\r').split_once('\t')).filter(|x| !x.1.is_empty()).map(|(a, b)| (a.to_string(), b.to_string())).collect()
}
fn keep(st: &AppState, code: &str, m: &BTreeMap<String, String>) -> Result<()> {
    let p = path(st, code)?;
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    let new = p.with_extension("new");
    std::fs::write(&new, m.iter().map(|(k, v)| format!("{k}\t{}\n", v.replace(['\t', '\n', '\r'], " "))).collect::<String>())?;
    std::fs::rename(new, p)?;
    Ok(())
}
pub fn pack(st: &AppState, code: &str) -> String {
    let mut s = brought(code);
    s.push('\n');
    for (k, v) in mine(st, code) {
        s += &format!("{k}\t{v}\n");
    }
    s
}
#[derive(Debug, Serialize)]
pub struct Info {
    code: &'static str,
    /// How many of a hundred texts are translated.
    done: usize,
    /// How many texts the user or their model has written.
    own: usize,
}
pub fn info(st: &AppState) -> Vec<Info> {
    let n = keys().count().max(1);
    all()
        .map(|(code, _)| {
            let own = mine(st, code);
            let have = if own.is_empty() { PACKS.iter().find(|p| p.0 == code).map_or(0, |p| p.1) } else { let b = lines(&brought(code)); b.len() + own.keys().filter(|k| !b.contains_key(*k)).count() };
            Info { code, done: if matches!(code, "en" | "fr") { 100 } else { (have * 100 / n).min(100) }, own: own.len() }
        })
        .collect()
}

/// `{name}` and the like must come out of a translation as they went in.
fn holes(s: &str) -> Vec<String> {
    let mut v: Vec<String> = s.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|p| p.0.to_string()).filter(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric())).collect();
    v.sort();
    v
}
fn sound(key: &str, text: &str) -> bool {
    !text.trim().is_empty() && holes(key) == holes(text) && text.chars().count() <= key.chars().count() * 4 + 40
}
/// A correction by the user. An empty text takes the correction back.
pub fn correct(app: &AppHandle, code: &str, key: &str, text: &str) -> Result<()> {
    let st = app.state::<AppState>();
    let mut m = mine(&st, code);
    if text.trim().is_empty() {
        m.remove(&number(key));
    } else if sound(key, text) {
        m.insert(number(key), text.trim().into());
    } else {
        return Err(Error::invalid(format!("Keep the parts in braces: {}.", holes(key).iter().map(|h| format!("{{{h}}}")).collect::<Vec<_>>().join(", "))));
    }
    keep(&st, code, &m)?;
    app.emit("changed", "language")?;
    Ok(())
}
#[derive(Debug, Serialize)]
pub struct Text {
    key: &'static str,
    text: String,
    own: bool,
}
pub fn texts(st: &AppState, code: &str, find: &str) -> Vec<Text> {
    let (b, o, f) = (lines(&brought(code)), mine(st, code), find.trim().to_lowercase());
    keys()
        .filter_map(|key| {
            let n = number(key);
            let own = o.get(&n);
            let text = own.or(b.get(&n)).cloned().unwrap_or_default();
            (f.is_empty() || key.to_lowercase().contains(&f) || text.to_lowercase().contains(&f)).then(|| Text { key, text, own: own.is_some() })
        })
        .take(80)
        .collect()
}
/// The whole language as one file, with the English texts, for giving it to others.
pub fn file(st: &AppState, code: &str) -> String {
    let (b, o) = (lines(&brought(code)), mine(st, code));
    let m: serde_json::Map<String, serde_json::Value> = keys().filter_map(|k| { let n = number(k); o.get(&n).or(b.get(&n)).map(|t| (k.to_string(), json!(t))) }).collect();
    serde_json::to_string_pretty(&json!({"nexusLanguage": code, "texts": m})).unwrap_or_default()
}
pub fn read(app: &AppHandle, text: &str) -> Result<(String, usize)> {
    let st = app.state::<AppState>();
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| Error::invalid("That is not a language file of NEXUS."))?;
    let code = v["nexusLanguage"].as_str().filter(|c| known(c) && *c != "en").ok_or_else(|| Error::invalid("That is not a language file of NEXUS."))?.to_string();
    let (b, mut m) = (lines(&brought(&code)), mine(&st, &code));
    let mut n = 0;
    for k in keys() {
        if let Some(t) = v["texts"][k].as_str().filter(|t| sound(k, t) && b.get(&number(k)).is_none_or(|x| x != t)) {
            m.insert(number(k), t.trim().into());
            n += 1;
        }
    }
    keep(&st, &code, &m)?;
    app.emit("changed", "language")?;
    Ok((code, n))
}
pub fn reset(app: &AppHandle, code: &str) -> Result<()> {
    let p = path(&app.state::<AppState>(), code)?;
    if p.is_file() {
        std::fs::remove_file(p)?;
    }
    app.emit("changed", "language")?;
    Ok(())
}

fn hint(key: &str) -> Option<&'static str> {
    HINTS.lines().find_map(|l| l.split_once('|').filter(|x| x.0 == key).map(|x| x.1.trim()))
}
/// Headings in capital letters are rare in what a model has read, so it sees them in small ones.
fn small(key: &str) -> String {
    let loud = key.len() > 3 && key.chars().any(char::is_alphabetic) && !key.chars().any(char::is_lowercase) && !key.contains("NEXUS");
    match key.chars().next().filter(|_| loud) {
        Some(f) => f.to_string() + &key[f.len_utf8()..].to_lowercase(),
        None => key.to_string(),
    }
}
fn question(name: &str, batch: &[&str]) -> String {
    format!(
        "Translate texts of the interface of NEXUS, a desktop assistant for Windows, from English into {name}. They are buttons, titles, hints and messages. Use the everyday words that people who speak {name} know from their phone and computer. Address the user politely. \
         Keep every text about as short as the original. Keep parts in braces such as {{name}} exactly, and keep NEXUS, Windows, keys such as Ctrl and the names of products. \
         Answer with exactly one line for each text, in the same order, in the form number|translation, and nothing else. Words in square brackets explain what a text means. Do not translate them and do not repeat them.\n\n{}",
        batch.iter().enumerate().map(|(i, t)| format!("{}|{}{}", i + 1, small(t), hint(t).map(|h| format!("   [{h}]")).unwrap_or_default())).collect::<Vec<_>>().join("\n")
    )
}
/// The script of a letter, 0 for Latin and signs.
fn script(c: char) -> u32 {
    let c = c as u32;
    let of = [(0x370, 0x3FF), (0x400, 0x52F), (0x530, 0x58F), (0x590, 0x5FF), (0x600, 0x8FF), (0x1000, 0x109F), (0x10A0, 0x10FF), (0x1200, 0x139F), (0x1780, 0x17FF), (0x2E80, 0xFAFF)];
    match of.iter().position(|(a, b)| (*a..=*b).contains(&c)) {
        Some(n) => n as u32 + 1,
        None if (0x900..0xF00).contains(&c) => 100 + c / 0x80,
        None => 0,
    }
}
/// Small models slip into a neighbour's script, such as Tamil in the middle of Kannada.
fn spelled(own: &str, key: &str, text: &str) -> bool {
    let known: Vec<u32> = own.chars().chain(key.chars()).filter(|c| c.is_alphabetic()).map(script).collect();
    let used: Vec<u32> = text.chars().filter(|c| c.is_alphabetic()).map(script).collect();
    let latin = own.chars().filter(|c| c.is_alphabetic()).any(|c| script(c) == 0);
    // Without a single letter of its own script it is another language, unless only names such as USB are left.
    let named = || text.split(|c: char| !c.is_ascii_alphabetic()).all(|w| key.contains(w));
    used.iter().all(|s| *s == 0 || known.contains(s)) && (latin || used.iter().any(|s| *s != 0) || named())
}
fn answers(reply: &str, batch: &[&str], own: &str) -> Vec<(String, String)> {
    reply
        .lines()
        .filter_map(|l| {
            let (n, t) = l.trim().split_once('|')?;
            let key = batch.get(n.trim().trim_start_matches(['*', '-', ' ']).parse::<usize>().ok()?.checked_sub(1)?)?;
            let t = t.trim().trim_matches('|').trim();
            let t = if hint(key).is_some() { t.split('[').next().unwrap_or("").trim() } else { t };
            // A heading in capital letters gets them back.
            let t = if small(key) == **key { t.to_string() } else { t.to_uppercase() };
            // Far too short means that a line has slipped and this is the translation of another text.
            let whole = key.chars().count() <= 25 || t.chars().count() * 7 >= key.chars().count();
            (whole && sound(key, &t) && spelled(own, key, &t)).then(|| (number(key), t))
        })
        .collect()
}
/// Lets the active AI model translate what is missing, or everything that the user has not written.
pub async fn improve(app: AppHandle, code: String, everything: bool) -> Result<usize> {
    let st = app.state::<AppState>();
    let name = all().find(|l| l.0 == code).map(|l| l.1).filter(|_| code != "en").ok_or_else(|| Error::invalid("NEXUS does not know that language."))?;
    let own = LIST.lines().find_map(|l| l.split_once('|').filter(|x| x.0 == code).map(|x| x.1.split('|').next().unwrap_or(""))).unwrap_or("");
    let job = format!("install-language-{code}");
    if st.jobs.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&job) {
        return Err(Error::invalid("This language is already being translated."));
    }
    let (b, mut m) = (if everything { BTreeMap::new() } else { lines(&brought(&code)) }, mine(&st, &code));
    let open: Vec<&str> = keys().filter(|k| { let n = number(k); !m.contains_key(&n) && !b.contains_key(&n) }).collect();
    if open.is_empty() {
        return Ok(0);
    }
    let cancel = st.begin_job(&job);
    let id = format!("language-{code}");
    let show = |n: usize| { let _ = app.emit("install", json!({"model": id, "phase": "translating", "done": n, "total": open.len(), "speed": 0, "eta": null})); };
    show(0);
    let (mut done, mut empty, mut r) = (0, 0, Ok(()));
    for (i, batch) in open.chunks(BATCH).enumerate() {
        let a = match chat::ask_once(&app, &question(name, batch), &cancel).await {
            Ok(t) => answers(&t, batch, own),
            Err(e) => {
                r = Err(e);
                break;
            }
        };
        // A model that answers with nothing useful several times does not know the language.
        empty = if a.is_empty() { empty + 1 } else { 0 };
        if empty >= 3 {
            r = Err(Error::Other(format!("The AI model does not know {name} well enough. Choose a larger model and try again.")));
            break;
        }
        done += a.len();
        m.extend(a);
        keep(&st, &code, &m)?;
        show(((i + 1) * BATCH).min(open.len()));
        let _ = app.emit("changed", "language");
    }
    st.end_job(&job);
    let _ = app.emit("install", json!({"model": id, "phase": if r.is_ok() {"done"} else {"ended"}, "error": r.as_ref().err().map(|e: &Error| e.to_string())}));
    activity::info(&app, "nexus", "info", "globe", "Language improved", format!("{name}: {done} texts"));
    match r {
        Err(e) if done == 0 || !matches!(e, Error::Cancelled) => Err(e),
        _ => Ok(done),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn languages_are_found_by_every_name() {
        assert!(all().count() >= 200 && known("rw") && !known("xx") && !known("../a"));
        assert_eq!([find("Kinyarwanda"), find("sw"), find("deutsch"), find("chinese"), find("nothing")], [Some("rw"), Some("sw"), Some("de"), Some("zh"), None]);
        let mut c: Vec<_> = all().map(|l| l.0).collect();
        c.sort_unstable();
        c.dedup();
        assert_eq!(c.len(), all().count());
        assert!(LIST.lines().all(|l| (3..=4).contains(&l.split('|').count())));
    }
    #[test]
    fn numbers_are_those_of_the_interface() {
        // tests/unit/lib.test.ts checks the same two
        assert_eq!((number("Settings").as_str(), number("“{name}” – é").as_str()), ("4b058728", "4c0fdb3f"));
        let mut n: Vec<_> = keys().map(number).collect();
        let all = n.len();
        n.sort();
        n.dedup();
        assert_eq!(n.len(), all, "two texts share a number");
    }
    #[test]
    fn every_pack_is_sound() {
        let k: BTreeMap<String, &str> = keys().map(|k| (number(k), k)).collect();
        for (code, n, _) in PACKS {
            assert!(known(code), "{code}");
            let l = lines(&brought(code));
            assert_eq!(l.len(), *n, "{code}");
            for (h, t) in l {
                if let Some(key) = k.get(&h) {
                    assert!(holes(key) == holes(&t), "{code}: {key} -> {t}");
                }
            }
        }
    }
    #[test]
    fn answers_are_checked() {
        let b = ["Open {name}", "Save", "Close"];
        let a = answers("Here you are:\n1|Fungura {name}\n 2 | Bika \n3|\n9|x\nand 2|y", &b, "Kinyarwanda");
        assert_eq!(a, [(number("Open {name}"), "Fungura {name}".to_string()), (number("Save"), "Bika".into())]);
        let loud = ["RECENT CONVERSATIONS", "CPU"];
        assert!(question("Russian", &loud).contains("1|Recent conversations\n2|CPU"));
        assert_eq!(answers("1|Недавние беседы\n2|CPU", &loud, "Русский").into_iter().map(|x| x.1).collect::<Vec<_>>(), ["НЕДАВНИЕ БЕСЕДЫ", "CPU"]);
        assert!(answers("1|Fungura", &b, "Kinyarwanda").is_empty() && question("Kinyarwanda", &b).contains("2|Save"));
        assert!(question("French", &["Clear"]).contains("1|Clear   [button: delete the messages]"));
        assert_eq!(answers("1|Effacer [bouton]", &["Clear"], "Français")[0].1, "Effacer");
        assert!(answers("1|Tout voir", &["Live readings. Take any card by its title to move it, and drop it where you like it."], "Français").is_empty());
        assert!(spelled("ಕನ್ನಡ", "Holidays", "ರಜಾದಿನಗಳು USB") && !spelled("ಕನ್ನಡ", "Holidays", "விடுமுறை") && spelled("日本語", "a", "設定を開く") && !spelled("Deutsch", "a", "Дом") && !spelled("Татарча", "Thinking", "Düşünür") && spelled("Татарча", "USB", "USB") && spelled("Deutsch", "20 µs Ω", "20 Ω"));
        assert!(HINTS.lines().all(|l| l.split_once('|').is_some_and(|x| keys().any(|k| k == x.0) && !x.1.is_empty())));
    }
    #[test]
    fn corrections_go_first() {
        let d = tempfile::tempdir().unwrap();
        let st = AppState::new(crate::db::Db::open(&d.path().join("t.db")).unwrap().0, d.path().into());
        let k = keys().next().unwrap();
        keep(&st, "rw", &BTreeMap::from([(number(k), "Icyo nanditse".to_string())])).unwrap();
        assert!(pack(&st, "rw").trim_end().ends_with("Icyo nanditse"));
        assert!(texts(&st, "rw", "nanditse").iter().any(|t| t.own && t.key == k));
        assert!(path(&st, "../x").is_err() && file(&st, "rw").contains("Icyo nanditse"));
        assert!(info(&st).iter().any(|i| i.code == "rw" && i.own == 1));
    }
}
