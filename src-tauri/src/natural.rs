//! The natural online voices of Microsoft Edge: about 320 voices in more than 70 languages, without a key and without a
//! daily limit.
//!
//! Web pages in Edge may use these voices through the ordinary Web Speech interface. The browser part inside NEXUS does
//! not offer them, so NEXUS keeps an invisible Edge window of its own with an empty page and lets that page speak. It
//! talks with it through two pipes that no other program can reach, and Edge ends by itself when the pipes are closed.
//! The text that is spoken goes to Microsoft. Local-only mode and the choice "Windows voice" prevent that.
use crate::{
    error::{Error, Result},
    office,
    state::AppState,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, PipeWriter, Write},
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc, Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use windows::Win32::Foundation::{SetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Voice {
    pub name: String,
    pub lang: String,
}
/// What the page reports while it speaks: "start", "at" with the position in the text, "end" or "error".
#[derive(Debug, Clone, Deserialize)]
pub struct Said {
    pub id: u64,
    pub k: String,
    /// Position in UTF-16 units, as the interface counts.
    #[serde(default)]
    pub i: usize,
    #[serde(default)]
    pub n: usize,
}
type Waiting = Arc<Mutex<HashMap<u64, mpsc::Sender<Value>>>>;
type Listeners = Arc<Mutex<HashMap<u64, tokio::sync::mpsc::UnboundedSender<Said>>>>;

struct Edge {
    out: Mutex<PipeWriter>,
    child: Mutex<Child>,
    next: AtomicU64,
    waiting: Waiting,
    talks: Listeners,
    session: OnceLock<String>,
    voices: OnceLock<Vec<Voice>>,
    used: Mutex<Instant>,
}
static EDGE: Mutex<Option<Arc<Edge>>> = Mutex::new(None);
/// Without use Edge is closed after this time, so that it does not hold memory for nothing.
const IDLE: Duration = Duration::from_secs(240);

const PAGE: &str = r#"(async () => {
  const tell = (o) => nx(JSON.stringify(o)); let now = 0
  window.hush = () => { now = 0; speechSynthesis.cancel() }
  window.say = (id, text, name, rate) => {
    speechSynthesis.cancel(); now = id
    const v = speechSynthesis.getVoices().find((v) => v.name === name)
    if (!v) return tell({ id, k: 'error' })
    const u = new SpeechSynthesisUtterance(text); window.keep = u
    u.voice = v; u.lang = v.lang; u.rate = rate
    u.onstart = () => { if (now === id) tell({ id, k: 'start' }) }
    u.onboundary = (e) => { if (now === id) tell({ id, k: 'at', i: e.charIndex, n: e.charLength || 0 }) }
    u.onend = () => { if (now === id) { now = 0; tell({ id, k: 'end' }) } }
    u.onerror = () => { if (now === id) { now = 0; tell({ id, k: 'error' }) } }
    speechSynthesis.speak(u)
  }
  for (let i = 0; i < 60; i++) { if (speechSynthesis.getVoices().some((v) => !v.localService)) break; await new Promise((r) => setTimeout(r, 100)) }
  // The first use connects with the service. Done silently now, it does not delay the first real word.
  const v = speechSynthesis.getVoices().find((v) => !v.localService && /Ava/.test(v.name)); if (v) { const u = new SpeechSynthesisUtterance('a'); u.voice = v; u.lang = v.lang; u.volume = 0; window.keep = u; speechSynthesis.speak(u) }
  return JSON.stringify(speechSynthesis.getVoices().filter((v) => !v.localService && !/undefined/.test(v.name)).map((v) => ({ name: v.name, lang: v.lang })))
})()"#;

fn quiet<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}
fn inheritable(h: &impl AsRawHandle) -> Result<usize> {
    let h = h.as_raw_handle();
    unsafe { SetHandleInformation(HANDLE(h), HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT)? };
    Ok(h as usize)
}
fn silent() -> Error {
    Error::provider("unavailable", "The natural online voice does not answer at the moment.")
}

impl Edge {
    fn start(profile: &Path) -> Result<Arc<Self>> {
        let exe = office::edge().ok_or_else(|| Error::provider("runtime_missing", "Microsoft Edge is not installed."))?;
        std::fs::create_dir_all(profile)?;
        let (their_in, out) = std::io::pipe()?;
        let (back, their_out) = std::io::pipe()?;
        let child = Command::new(exe)
            .args(["--headless=new", "--remote-debugging-pipe"])
            .arg(format!("--remote-debugging-io-pipes={},{}", inheritable(&their_in)?, inheritable(&their_out)?))
            .arg(format!("--user-data-dir={}", profile.display()))
            .args(["--no-first-run", "--no-default-browser-check", "--disable-extensions", "--disable-sync", "--disable-gpu", "--disable-component-update", "--autoplay-policy=no-user-gesture-required"])
            .args(if muted() { vec!["--mute-audio"] } else { vec![] })
            .arg("about:blank")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(crate::local::NO_WINDOW)
            .spawn()?;
        drop((their_in, their_out));
        let (waiting, talks) = (Waiting::default(), Listeners::default());
        let me = Arc::new(Self { out: Mutex::new(out), child: Mutex::new(child), next: AtomicU64::new(1), waiting: waiting.clone(), talks: talks.clone(), session: OnceLock::new(), voices: OnceLock::new(), used: Mutex::new(Instant::now()) });
        std::thread::spawn(move || {
            let mut r = BufReader::new(back);
            let mut b = vec![];
            while r.read_until(0, &mut b).is_ok_and(|n| n > 0) {
                b.pop_if(|x| *x == 0);
                if let Ok(v) = serde_json::from_slice::<Value>(&b) {
                    if let Some(tx) = v["id"].as_u64().and_then(|id| quiet(&waiting).remove(&id)) {
                        let _ = tx.send(v);
                    } else if v["method"] == "Runtime.bindingCalled" {
                        if let Ok(s) = serde_json::from_str::<Said>(v["params"]["payload"].as_str().unwrap_or("")) {
                            if let Some(tx) = quiet(&talks).get(&s.id) {
                                let _ = tx.send(s);
                            }
                        }
                    }
                }
                b.clear();
            }
            // Edge has ended. Whoever still waits is told by the closed channel.
            quiet(&waiting).clear();
            quiet(&talks).clear();
            quiet(&EDGE).take();
        });
        me.prepare()?;
        let watch = Arc::downgrade(&me);
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(20));
            let Some(e) = watch.upgrade() else { return };
            if quiet(&e.talks).is_empty() && quiet(&e.used).elapsed() > IDLE {
                e.end();
                return;
            }
        });
        Ok(me)
    }
    fn end(&self) {
        quiet(&EDGE).take();
        let _ = self.ask("Browser.close", json!({}), false);
        std::thread::sleep(Duration::from_millis(300));
        let _ = quiet(&self.child).kill();
    }
    fn ask(&self, method: &str, params: Value, page: bool) -> Result<Value> {
        let id = self.next.fetch_add(1, Relaxed);
        let (tx, rx) = mpsc::channel();
        quiet(&self.waiting).insert(id, tx);
        let mut m = json!({"id": id, "method": method, "params": params});
        if page {
            m["sessionId"] = json!(self.session.get());
        }
        let mut b = serde_json::to_vec(&m)?;
        b.push(0);
        {
            let mut o = quiet(&self.out);
            o.write_all(&b)?;
            o.flush()?;
        }
        let v = rx.recv_timeout(Duration::from_secs(12)).map_err(|_| silent())?;
        if v["error"].is_object() { Err(silent()) } else { Ok(v["result"].clone()) }
    }
    fn run(&self, js: &str) -> Result<Value> {
        let r = self.ask("Runtime.evaluate", json!({"expression": js, "awaitPromise": true, "returnByValue": true, "userGesture": true}), true)?;
        if r["exceptionDetails"].is_object() { Err(silent()) } else { Ok(r["result"]["value"].clone()) }
    }
    fn prepare(&self) -> Result<()> {
        let find = || -> Result<Option<String>> {
            let t = self.ask("Target.getTargets", json!({}), false)?;
            Ok(t["targetInfos"].as_array().into_iter().flatten().find(|t| t["type"] == "page").and_then(|t| t["targetId"].as_str()).map(str::to_string))
        };
        let mut target = None;
        for _ in 0..30 {
            target = find()?;
            if target.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let target = target.ok_or_else(silent)?;
        let s = self.ask("Target.attachToTarget", json!({"targetId": target, "flatten": true}), false)?;
        let _ = self.session.set(s["sessionId"].as_str().unwrap_or("").to_string());
        self.ask("Runtime.enable", json!({}), true)?;
        self.ask("Runtime.addBinding", json!({"name": "nx"}), true)?;
        let list: Vec<Voice> = serde_json::from_str(self.run(PAGE)?.as_str().unwrap_or("[]"))?;
        if list.is_empty() {
            return Err(silent());
        }
        let _ = self.voices.set(list);
        Ok(())
    }
}
/// Tests ask for the voices without disturbing anybody.
fn muted() -> bool {
    std::env::var_os("NEXUS_DATA_DIR").is_some() && std::env::var_os("NEXUS_TEST_SILENT").is_some() || cfg!(test)
}

fn edge(profile: &Path) -> Result<Arc<Edge>> {
    // Held while Edge starts, so that two questions at the same moment do not start it twice.
    static STARTING: Mutex<()> = Mutex::new(());
    let _one = quiet(&STARTING);
    if let Some(e) = quiet(&EDGE).as_ref() {
        return Ok(e.clone());
    }
    let e = Edge::start(profile)?;
    *quiet(&EDGE) = Some(e.clone());
    Ok(e)
}
/// Whether these voices may be used right now.
pub fn possible(st: &AppState) -> bool {
    !st.cfg().local_only && office::edge().is_some() && crate::monitor::internet()
}
/// All online voices. The list is remembered, so that Settings can show it at once.
pub async fn voices(st: &AppState) -> Result<Vec<Voice>> {
    if !possible(st) {
        return Err(Error::provider("network", "The natural online voices need Microsoft Edge and an internet connection."));
    }
    let dir = st.data_dir.join("voice-online");
    tauri::async_runtime::spawn_blocking(move || Ok(edge(&dir)?.voices.get().cloned().unwrap_or_default())).await?
}

/// Pleasant voices for the most common languages. Any other language takes the first voice it has.
const GOOD: &[(&str, &str)] = &[
    ("en", "Ava Multilingual"), ("fr", "Vivienne"), ("es", "Elvira"), ("de", "Seraphina"), ("it", "Elsa"), ("pt", "Francisca"), ("nl", "Colette"), ("sw", "Zuri"), ("zh", "Xiaoxiao"), ("ja", "Nanami"), ("ko", "SunHi"),
    ("ar", "Salma"), ("hi", "Swara"), ("ru", "Svetlana"), ("tr", "Emel"), ("pl", "Zofia"), ("am", "Mekdes"), ("id", "Gadis"), ("vi", "HoaiMy"), ("uk", "Polina"), ("zu", "Thando"), ("so", "Ubax"),
];
/// Languages without a voice of their own are read by the closest relative, whose letters sound almost the same.
fn relative(lang: &str) -> &str {
    match lang {
        "rw" | "rn" | "lg" | "ln" => "sw",
        "no" | "nn" => "nb",
        "tl" => "fil",
        l => l,
    }
}
/// The voice for a text. `wish` is the choice of the user for this language, `main` the one for the language of NEXUS.
pub fn choose<'a>(list: &'a [Voice], lang: &str, wish: Option<&str>) -> Option<&'a Voice> {
    let l = relative(lang);
    let speaks = |v: &&Voice| v.lang.split('-').next().is_some_and(|x| x.eq_ignore_ascii_case(l));
    // A voice that speaks many languages may be wished for any of them.
    if let Some(v) = wish.and_then(|w| list.iter().find(|v| v.name == w)).filter(|v| speaks(v) || v.name.contains("Multiling")) {
        return Some(v);
    }
    let good = GOOD.iter().find(|g| g.0 == l).map(|g| g.1);
    list.iter().filter(speaks).find(|v| good.is_some_and(|g| v.name.contains(g))).or_else(|| list.iter().find(speaks))
}

/// Speaks a text and reports the progress. Returns when the voice has finished, was stopped, or has failed.
pub async fn say(st: &AppState, id: u64, text: String, lang: &str, progress: impl Fn(&Said) + Send) -> Result<()> {
    let list = voices(st).await?;
    let s = st.cfg();
    let v = choose(&list, lang, s.natural_voices.get(relative(lang)).map(String::as_str)).ok_or_else(|| Error::provider("voice_missing", "There is no online voice for this language."))?.name.clone();
    let e = quiet(&EDGE).clone().ok_or_else(silent)?;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    // One voice at a time. Whoever spoke before, perhaps in another window, has finished.
    for (old, tx) in quiet(&e.talks).drain() {
        let _ = tx.send(Said { id: old, k: "end".into(), i: 0, n: 0 });
    }
    quiet(&e.talks).insert(id, tx);
    struct Leave(Arc<Edge>, u64);
    impl Drop for Leave {
        fn drop(&mut self) {
            quiet(&self.0.talks).remove(&self.1);
            *quiet(&self.0.used) = Instant::now();
        }
    }
    let _leave = Leave(e.clone(), id);
    let js = format!("say({id}, {}, {}, {})", serde_json::to_string(&text)?, serde_json::to_string(&v)?, s.tts_rate.clamp(0.5, 3.0));
    let to = e.clone();
    tauri::async_runtime::spawn_blocking(move || to.run(&js)).await??;
    let mut begun = false;
    loop {
        // The first sound comes within a second. Between two words there is never a long silence.
        let wait = Duration::from_secs(if begun { 14 } else { 6 });
        let Ok(got) = tokio::time::timeout(wait, rx.recv()).await else {
            hush();
            return Err(silent());
        };
        let Some(x) = got else { return Err(silent()) };
        begun = true;
        progress(&x);
        match x.k.as_str() {
            "end" => return Ok(()),
            "error" => return Err(silent()),
            _ => {}
        }
    }
}
/// Silence at once. The one who waits in `say` is released as if the text had ended.
pub fn hush() {
    if let Some(e) = quiet(&EDGE).clone() {
        for (id, tx) in quiet(&e.talks).iter() {
            let _ = tx.send(Said { id: *id, k: "end".into(), i: 0, n: 0 });
        }
        std::thread::spawn(move || e.run("hush()"));
    }
}
pub fn close() {
    if let Some(e) = quiet(&EDGE).take() {
        let _ = quiet(&e.child).kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(name: &str, lang: &str) -> Voice {
        Voice { name: name.into(), lang: lang.into() }
    }
    #[test]
    fn every_language_gets_a_voice_that_speaks_it() {
        let l = [v("Microsoft Adri Online (Natural) - Afrikaans", "af-ZA"), v("Microsoft Denise Online (Natural) - French (France)", "fr-FR"), v("Microsoft Vivienne Multilingue Online (Natural) - French (France)", "fr-FR"), v("Microsoft Ava Multilingual Online (Natural) - English (United States)", "en-US"), v("Microsoft Guy Online (Natural) - English (United States)", "en-US"), v("Microsoft Rafiki Online (Natural) - Swahili (Kenya)", "sw-KE")];
        let name = |lang, wish| choose(&l, lang, wish).map(|v| v.name.split(' ').nth(1).unwrap());
        assert_eq!((name("fr", None), name("en", None), name("af", None)), (Some("Vivienne"), Some("Ava"), Some("Adri")));
        assert_eq!(name("fr", Some(&l[1].name)), Some("Denise"));
        // An English voice never reads French, unless it speaks many languages
        assert_eq!((name("fr", Some(&l[4].name)), name("fr", Some(&l[3].name))), (Some("Vivienne"), Some("Ava")));
        assert_eq!((name("rw", None), name("ja", None)), (Some("Rafiki"), None));
    }
    /// Needs Edge and the internet, so it runs only when asked for: cargo test natural -- --ignored
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn edge_really_speaks() {
        let d = tempfile::tempdir().unwrap();
        let (db, _) = crate::db::Db::open(&d.path().join("t.db")).unwrap();
        let st = AppState::new(db, d.path().into());
        let t = Instant::now();
        let n = voices(&st).await.unwrap().len();
        println!("{n} voices after {:?}", t.elapsed());
        for (i, (lang, text)) in [("fr", "Bonjour, ceci est un essai."), ("en", "This is a short test."), ("sw", "Habari yako rafiki.")].into_iter().enumerate() {
            let t = Instant::now();
            let seen = Arc::new(Mutex::new(vec![]));
            let s = seen.clone();
            say(&st, i as u64 + 1, text.into(), lang, move |x| quiet(&s).push(format!("{}@{} {:?}", x.k, x.i, t.elapsed()))).await.unwrap();
            println!("{lang}: {:?}", quiet(&seen));
            assert!(quiet(&seen).len() > 3);
        }
        close();
    }
}
