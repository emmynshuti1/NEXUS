//! One microphone and one voice for the whole program.
//!
//! NEXUS has several windows. Until 1.4.0 each of them decided for itself when to listen and when to speak, so two could
//! speak the same answer, one could hear the other, and a microphone could stay open in a window that had been closed.
//! Now everything asks here. There is at most one open microphone and at most one voice. Whoever comes later takes over,
//! and every window is told. A window whose turn is over is told so with the next piece of sound it brings, and closes
//! its microphone. Nothing is heard while NEXUS speaks.
use crate::{
    ear::{self, Ear},
    error::{Error, Result},
    natural, voice,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter};

/// What somebody listens for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// A spoken conversation: one phrase.
    Talk,
    /// Words for the message field: one phrase, or as long as the button is held.
    Note,
    Hold,
    /// Words for another program: one phrase after the other.
    Dictate,
    /// The name of NEXUS, while hands-free listening is on. It gives way to everything else.
    Wake,
}
impl Kind {
    fn ear(self) -> Ear {
        match self {
            Kind::Talk => Ear::new(1100, 120),
            Kind::Note => Ear::new(1500, 120),
            Kind::Hold => Ear::new(600_000, 120),
            Kind::Dictate => Ear::new(850, 40),
            Kind::Wake => Ear::new(800, 12),
        }
    }
    fn once(self) -> bool {
        matches!(self, Kind::Talk | Kind::Note | Kind::Hold)
    }
}
struct Session {
    id: u64,
    window: String,
    kind: Kind,
    ear: Ear,
    fed: Instant,
}
#[derive(Default)]
struct Mouth {
    /// Who speaks. The numbers only grow, so an older one never speaks again.
    now: Option<(u64, String)>,
    ended: Option<Instant>,
}
/// The answer to a piece of sound.
#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Heard {
    /// False: this microphone has had its turn and must be closed.
    pub open: bool,
    pub speaking: bool,
    pub level: f32,
    /// Milliseconds without a word.
    pub idle: usize,
    /// Phrases that are complete, to be asked for with `words`.
    pub parts: Vec<u64>,
}
/// After NEXUS has spoken, the room still echoes for a moment.
const ECHO: Duration = Duration::from_millis(280);
/// A microphone that brings no sound for this long belongs to a window that is gone.
const LOST: Duration = Duration::from_secs(5);

static MIC: Mutex<Option<Session>> = Mutex::new(None);
static MOUTH: Mutex<Mouth> = Mutex::new(Mouth { now: None, ended: None });
static PARTS: Mutex<Option<HashMap<u64, Vec<i16>>>> = Mutex::new(None);
static NEXT: AtomicU64 = AtomicU64::new(1);

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}
/// All windows show the truth about the microphone, whichever of them has it.
fn tell(app: &AppHandle) {
    let now = held(&MIC).as_ref().map(|s| json!({"id": s.id, "window": s.window, "kind": s.kind}));
    let _ = app.emit("mic", now);
}

pub fn open(app: &AppHandle, window: &str, kind: Kind) -> Result<u64> {
    let id = NEXT.fetch_add(1, Relaxed);
    {
        let mut m = held(&MIC);
        if kind == Kind::Wake && m.as_ref().is_some_and(|s| s.kind != Kind::Wake) {
            return Err(Error::provider("busy", "The microphone is in use."));
        }
        // Generous at first: Windows may ask the user for permission.
        *m = Some(Session { id, window: window.into(), kind, ear: kind.ear(), fed: Instant::now() + Duration::from_secs(25) });
    }
    held(&PARTS).get_or_insert_default().clear();
    if kind != Kind::Wake {
        hush(app);
    }
    tell(app);
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        {
            let mut m = held(&MIC);
            match m.as_ref() {
                Some(s) if s.id == id => {
                    if Instant::now().saturating_duration_since(s.fed) < LOST {
                        continue;
                    }
                    tracing::warn!("a microphone was left open and has been released");
                    *m = None;
                }
                _ => return,
            }
        }
        return tell(&app);
    });
    Ok(id)
}
/// Listens to a piece of sound. `pcm` is 16-bit mono with 16 000 samples a second.
pub fn feed(app: &AppHandle, id: u64, pcm: &[i16]) -> Heard {
    let echo = {
        let m = held(&MOUTH);
        m.now.is_some() || m.ended.is_some_and(|t| t.elapsed() < ECHO)
    };
    let mut m = held(&MIC);
    let Some(s) = m.as_mut().filter(|s| s.id == id) else { return Heard::default() };
    s.fed = Instant::now();
    if echo {
        s.ear.forget();
        return Heard { open: true, ..Default::default() };
    }
    let parts: Vec<u64> = s.ear.feed(pcm).into_iter().map(keep).collect();
    let r = Heard { open: parts.is_empty() || !s.kind.once(), speaking: s.ear.speaking(), level: s.ear.level(), idle: s.ear.idle(), parts };
    if !r.open {
        *m = None;
        drop(m);
        tell(app);
    }
    r
}
fn keep(pcm: Vec<i16>) -> u64 {
    let n = NEXT.fetch_add(1, Relaxed);
    held(&PARTS).get_or_insert_default().insert(n, pcm);
    n
}
/// Closes the microphone. `finish` keeps the phrase that was being spoken, because the user pressed the button.
pub fn close(app: &AppHandle, id: u64, finish: bool) -> Option<u64> {
    let mut m = held(&MIC);
    let mut s = m.take_if(|s| s.id == id)?;
    drop(m);
    tell(app);
    if finish { s.ear.take().map(keep) } else { None }
}
/// A window was hidden or closed. Its microphone goes with it, whatever its page believes.
pub fn leave(app: &AppHandle, window: &str) {
    let had = held(&MIC).take_if(|s| s.window == window).is_some();
    if had {
        tell(app);
    }
    let _ = app.emit_to(window, "left", ());
}
/// The words of a phrase. Empty when there were none.
pub async fn words(app: &AppHandle, part: u64) -> Result<String> {
    let Some(pcm) = held(&PARTS).get_or_insert_default().remove(&part) else { return Ok(String::new()) };
    let ms = pcm.len() * 1000 / ear::RATE;
    let text = match voice::transcribe(app, pcm.iter().flat_map(|x| x.to_le_bytes()).collect()).await {
        Ok(t) => t,
        Err(Error::Invalid(_)) => return Ok(String::new()),
        Err(e) => return Err(e),
    };
    if ear::invented(&text, ms) {
        tracing::info!("words without a speaker were left out");
        return Ok(String::new());
    }
    Ok(text)
}

/// Asks for the turn to speak. None while the user is speaking to NEXUS: a voice would talk into the microphone.
pub fn speak(app: &AppHandle, window: &str) -> Option<u64> {
    if held(&MIC).as_ref().is_some_and(|s| s.kind != Kind::Wake) {
        return None;
    }
    let id = NEXT.fetch_add(1, Relaxed);
    let old = held(&MOUTH).now.replace((id, window.into()));
    if let Some((old, _)) = old {
        natural::hush(old);
    }
    let _ = app.emit("mouth", id);
    Some(id)
}
pub fn may_speak(id: u64) -> bool {
    held(&MOUTH).now.as_ref().is_some_and(|m| m.0 == id)
}
/// The voice with this number has finished or was stopped.
pub fn spoken(id: u64) {
    let mut m = held(&MOUTH);
    if m.now.take_if(|x| x.0 == id).is_some() {
        m.ended = Some(Instant::now());
    }
    drop(m);
    natural::hush(id);
}
/// Silence in all windows.
pub fn hush(app: &AppHandle) {
    let old = held(&MOUTH).now.take();
    if let Some((id, _)) = old {
        held(&MOUTH).ended = Some(Instant::now());
        natural::hush(id);
    }
    let _ = app.emit("mouth", 0);
}
