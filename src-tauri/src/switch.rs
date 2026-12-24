//! Another model takes over when the chosen one cannot answer.
//!
//! An online model is followed by up to five other online models, first those of the same service, then those of the
//! other connected services, and at last by the models installed on this computer. A local model is followed only by
//! other local ones, because a conversation the user keeps on this computer must never leave it by itself.
use crate::{
    chat,
    error::Error,
    local,
    providers::{self, ModelInfo},
    state::AppState,
};
use std::{
    collections::{HashSet, VecDeque},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

pub const ONLINE_MAX: usize = 5;
const LOCAL_MAX: usize = 3;

#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub provider: String,
    /// Name of the service, for people.
    pub service: String,
    pub model: String,
    pub local: bool,
}
impl Choice {
    pub fn key(&self) -> String {
        format!("{}/{}", self.provider, self.model)
    }
}

/// Whether a different model could still answer. A refusal is the answer of a model, and trying others until one
/// agrees would be wrong. A stopped reply was stopped by the user.
pub fn worth_it(code: &str) -> bool {
    matches!(
        code,
        "auth" | "billing" | "model_not_found" | "timeout" | "rate_limited" | "unavailable" | "network" | "rejected" | "empty" | "context_length" | "runtime_missing" | "format" | "denied" | "not_found"
    )
}
/// Problems of the whole service. Its other models would fail in the same way.
fn whole_service(code: &str) -> bool {
    matches!(code, "auth" | "network" | "runtime_missing" | "denied" | "not_found")
}
/// How long a model is left alone after it failed, so that the next messages do not wait for it again.
fn rest(code: &str) -> Option<Duration> {
    Some(Duration::from_secs(match code {
        "rate_limited" | "unavailable" | "timeout" | "network" => 90,
        "billing" | "auth" | "model_not_found" => 600,
        // These depend on the message, not on the model.
        _ => return None,
    }))
}
pub fn reason(code: &str) -> &'static str {
    match code {
        "auth" => "its key was not accepted",
        "billing" => "your key has no quota left for it",
        "model_not_found" | "not_found" => "it is no longer offered",
        "timeout" => "it took too long",
        "rate_limited" => "the limit of your key is reached for now",
        "unavailable" => "it is overloaded",
        "network" => "it could not be reached",
        "context_length" => "the conversation is too long for it",
        "denied" => "local-only mode is on",
        "runtime_missing" => "its program is not installed",
        "empty" => "it returned nothing",
        _ => "it did not accept the request",
    }
}

pub fn note_failure(st: &AppState, c: &Choice, code: &str) {
    if let Some(d) = rest(code) {
        st.resting.lock().unwrap_or_else(|p| p.into_inner()).insert(c.key(), (Instant::now() + d, code.to_string()));
    }
}
pub fn note_success(st: &AppState, c: &Choice, first: &Choice) {
    st.resting.lock().unwrap_or_else(|p| p.into_inner()).remove(&c.key());
    *st.stand_in.lock().unwrap_or_else(|p| p.into_inner()) = (c != first).then(|| (first.key(), c.clone()));
}
/// Why a model is being left alone at the moment, if it is.
pub fn resting(st: &AppState, key: &str) -> Option<String> {
    st.resting.lock().unwrap_or_else(|p| p.into_inner()).get(key).filter(|r| r.0 > Instant::now()).map(|r| r.1.clone())
}
/// A new choice, key or address deserves a new try.
pub fn forget(st: &AppState) {
    st.resting.lock().unwrap_or_else(|p| p.into_inner()).clear();
    *st.stand_in.lock().unwrap_or_else(|p| p.into_inner()) = None;
}
/// The model that currently answers in place of `key`.
pub fn stand_in(st: &AppState, key: &str) -> Option<Choice> {
    resting(st, key)?;
    st.stand_in.lock().unwrap_or_else(|p| p.into_inner()).as_ref().filter(|s| s.0 == key).map(|s| s.1.clone())
}

/// Price class by the usual words in model names: 0 small and cheap, 1 ordinary, 2 the largest.
fn class(id: &str) -> u8 {
    let s = id.to_lowercase().replace("gemini", "").replace("minimax", "");
    let has = |l: &[&str]| l.iter().any(|w| s.contains(w));
    if has(&["lite", "nano", "mini", "flash", "haiku", "small", "instant", "fast", "gemma", "8b"]) {
        0
    } else if has(&["pro", "opus", "fable", "ultra", "max", "large", "deep"]) {
        2
    } else {
        1
    }
}
fn version(id: &str) -> f32 {
    id.split(['-', ':', '/']).find_map(|p| p.trim_start_matches(|c: char| c.is_ascii_alphabetic()).parse::<f32>().ok()).filter(|v| *v < 100.0).unwrap_or(0.0)
}
fn talks(id: &str) -> bool {
    let s = id.to_lowercase();
    !["tts", "whisper", "embed", "image", "audio", "guard", "moderation", "rerank", "transcribe", "orpheus", "realtime", "live", "search", "computer-use"].iter().any(|w| s.contains(w))
}

/// The models of one service in the order in which they should help out. Nothing dearer than `like` is ever chosen.
fn ranked(list: &[ModelInfo], like: &str, vision: bool) -> Vec<String> {
    let top = class(like);
    let mut v: Vec<&ModelInfo> = list.iter().filter(|m| m.id != like && talks(&m.id) && class(&m.id) <= top).collect();
    v.sort_by(|a, b| {
        let k = |m: &ModelInfo| (vision && !m.caps.vision, !m.caps.tools, m.id.contains("latest"), top - class(&m.id));
        k(a).cmp(&k(b)).then(version(&b.id).total_cmp(&version(&a.id))).then(a.id.len().cmp(&b.id.len()))
    });
    v.into_iter().map(|m| m.id.clone()).collect()
}
/// Three of the same service, then one of every other service in turn, then the rest.
fn mix(own: Vec<Choice>, mut others: Vec<VecDeque<Choice>>) -> VecDeque<Choice> {
    let mut own: VecDeque<Choice> = own.into();
    let mut out: VecDeque<Choice> = own.drain(..own.len().min(3)).collect();
    while others.iter().any(|o| !o.is_empty()) {
        out.extend(others.iter_mut().filter_map(VecDeque::pop_front));
    }
    out.extend(own);
    out
}

async fn list(st: &AppState, id: &str) -> Vec<ModelInfo> {
    let ask = async {
        let (cfg, p) = chat::connect(st, id).ok()?;
        let m = p.models().await.ok()?;
        chat::cache_caps(st, &cfg.id, &m);
        Some(m)
    };
    if let Some(m) = st.model_lists.lock().unwrap_or_else(|p| p.into_inner()).get(id).filter(|x| x.0.elapsed() < Duration::from_secs(3600)) {
        return m.1.clone();
    }
    let m = tokio::time::timeout(Duration::from_secs(8), ask).await.ok().flatten().unwrap_or_default();
    if !m.is_empty() {
        st.model_lists.lock().unwrap_or_else(|p| p.into_inner()).insert(id.into(), (Instant::now(), m.clone()));
    }
    m
}

async fn online(st: &AppState, first: &Choice, vision: bool) -> VecDeque<Choice> {
    if first.local || st.cfg().local_only {
        return VecDeque::new();
    }
    let all: Vec<_> = chat::provider_configs(st).unwrap_or_default().into_iter().filter(|c| !c.is_local() && chat::has_key(c)).collect();
    let lists = futures_util::future::join_all(all.iter().map(|c| list(st, &c.id))).await;
    let (mut own, mut others) = (vec![], vec![]);
    for (c, l) in all.iter().zip(lists) {
        let v = ranked(&l, &first.model, vision).into_iter().map(|model| Choice { provider: c.id.clone(), service: c.name.clone(), model, local: false });
        if c.id == first.provider { own = v.collect() } else { others.push(v.collect()) }
    }
    mix(own, others)
}
async fn installed(app: &AppHandle, first: &Choice, vision: bool) -> VecDeque<Choice> {
    let st = app.state::<AppState>();
    local::known(&st);
    let ram = st.snap().map_or(8_000_000_000, |s| s.mem_total) as f64;
    let mut v: Vec<(ModelInfo, Choice)> = vec![];
    for c in chat::provider_configs(&st).unwrap_or_default().into_iter().filter(providers::Config::is_local) {
        // Another failed model of a program says nothing about the program, so it is asked again.
        if local::ensure_running(app, &c.id).await.is_err() {
            continue;
        }
        let l = match chat::connect(&st, &c.id) {
            Ok((_, p)) => tokio::time::timeout(Duration::from_secs(8), p.models()).await.ok().and_then(|r| r.ok()).unwrap_or_default(),
            Err(_) => continue,
        };
        chat::cache_caps(&st, &c.id, &l);
        v.extend(l.into_iter().filter(|m| (m.local || c.kind != "ollama") && talks(&m.id) && !(c.id == first.provider && m.id == first.model)).map(|m| {
            let choice = Choice { provider: c.id.clone(), service: c.name.clone(), model: m.id.clone(), local: true };
            (m, choice)
        }));
    }
    order_local(&mut v, vision, ram);
    v.into_iter().map(|x| x.1).collect()
}
/// What is loaded answers soonest. Then the most capable one that runs well in this much memory.
fn order_local(v: &mut [(ModelInfo, Choice)], vision: bool, ram: f64) {
    let need = |m: &ModelInfo| m.size.unwrap_or(0) as f64 * 1.12 + 9e8;
    v.sort_by_key(|(m, _)| {
        // Somebody is waiting. Of the models that run well the largest, of the slow ones the smallest.
        let (slow, size) = (need(m) > ram * 0.35, m.size.unwrap_or(0) as i64);
        (vision && !m.caps.vision, need(m) > ram * 0.6, !m.loaded, !m.caps.tools, slow, if slow { size } else { -size })
    });
}

/// Walks through the models that may help out.
pub struct Walk {
    pub first: Choice,
    vision: bool,
    online: Option<VecDeque<Choice>>,
    local: Option<VecDeque<Choice>>,
    dead: HashSet<String>,
    /// Models that did not answer, with the code of the reason.
    pub failed: Vec<(Choice, String)>,
    count: usize,
}
impl Walk {
    pub fn new(first: Choice, vision: bool) -> Self {
        Self { first, vision, online: None, local: None, dead: HashSet::new(), failed: vec![], count: 0 }
    }
    pub fn failed(&mut self, c: &Choice, code: &str) {
        if whole_service(code) && !c.local {
            self.dead.insert(c.provider.clone());
        }
        self.failed.push((c.clone(), code.into()));
    }
    /// Two services that cannot be reached mean that there is no internet connection.
    fn no_internet(&self) -> bool {
        self.failed.iter().filter(|f| f.1 == "network" && !f.0.local).map(|f| &f.0.provider).collect::<HashSet<_>>().len() >= 2
    }
    pub async fn next(&mut self, app: &AppHandle) -> Option<Choice> {
        let st = app.state::<AppState>();
        if self.online.is_none() {
            self.online = Some(online(&st, &self.first, self.vision).await);
        }
        while self.count < ONLINE_MAX && !self.no_internet() {
            let Some(c) = self.online.as_mut().and_then(VecDeque::pop_front) else { break };
            if !self.dead.contains(&c.provider) && !self.failed.iter().any(|f| f.0 == c) && resting(&st, &c.key()).is_none() {
                self.count += 1;
                return Some(c);
            }
        }
        if self.local.is_none() {
            let mut l = installed(app, &self.first, self.vision).await;
            l.truncate(LOCAL_MAX);
            self.local = Some(l);
        }
        let l = self.local.as_mut()?;
        std::iter::from_fn(|| l.pop_front()).find(|c| !self.failed.iter().any(|f| f.0 == *c))
    }
    /// Shown when nobody could answer. It says what happened and what helps, once and in plain words.
    pub fn explain(&self) -> Error {
        let mut why = vec![];
        for (c, code) in self.failed.iter().take(7) {
            why.push(format!("- {}: {}", c.model, reason(code)));
        }
        let help = if self.first.local {
            "No other local model could take over. Install a second one in Settings, Local Models, and NEXUS changes to it by itself next time."
        } else if self.failed.iter().any(|f| f.0.local) {
            "The models on this computer could not answer either."
        } else {
            "No model is installed on this computer. Install one in Settings, Local Models, and NEXUS answers with it whenever the online ones are busy."
        };
        Error::provider("nobody", format!("No model could answer just now.\n{}\n{help}", why.join("\n")))
    }
}

pub fn choice(st: &AppState, provider: &str, model: &str) -> Choice {
    let c = chat::provider_config(st, provider).ok();
    Choice { provider: provider.into(), service: c.as_ref().map_or_else(|| provider.into(), |c| c.name.clone()), model: model.into(), local: c.is_some_and(|c| c.is_local()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::Caps;
    fn m(id: &str, tools: bool, vision: bool) -> ModelInfo {
        ModelInfo { id: id.into(), name: id.into(), local: true, caps: Caps { tools, vision, ..Default::default() }, ..Default::default() }
    }
    fn c(p: &str, m: &str) -> Choice {
        Choice { provider: p.into(), service: p.into(), model: m.into(), local: false }
    }
    #[test]
    fn helpers_are_similar_and_never_dearer() {
        let l = [m("gemini-3.8-flash", true, true), m("gemini-3.8-pro", true, true), m("gemini-3.6-flash", true, true), m("gemini-3.8-flash-lite", true, true), m("gemini-flash-latest", true, true), m("gemma-4-31b", false, true), m("gemini-3.8-flash-tts", true, true)];
        assert_eq!(ranked(&l, "gemini-3.8-flash", false), ["gemini-3.8-flash-lite", "gemini-3.6-flash", "gemini-flash-latest", "gemma-4-31b"]);
        assert_eq!(ranked(&l, "gemini-3.8-pro", false)[0], "gemini-3.8-flash");
        assert!(ranked(&[m("claude-opus-5-6", true, true), m("claude-sonnet-5-6", true, true)], "claude-haiku-5-5", false).is_empty());
    }
    #[test]
    fn names_of_whole_families_do_not_decide_the_price() {
        assert_eq!([class("gemini-3.8-pro"), class("gemini-3.8-flash"), class("gpt-5.6"), class("gpt-5.6-mini"), class("claude-opus-5-6")], [2, 0, 1, 0, 2]);
        assert_eq!((version("gemini-3.8-flash"), version("gpt-5.6"), version("qwen3.5:4b"), version("model-20250805")), (3.8, 5.6, 3.5, 0.0));
    }
    #[test]
    fn other_services_get_their_turn_before_the_fourth_of_the_same() {
        let own = (1..=5).map(|i| c("a", &i.to_string())).collect();
        let v = mix(own, vec![[c("b", "x"), c("b", "y")].into(), [c("d", "z")].into()]);
        assert_eq!(v.iter().map(Choice::key).collect::<Vec<_>>(), ["a/1", "a/2", "a/3", "b/x", "d/z", "b/y", "a/4", "a/5"]);
    }
    #[test]
    fn local_models_in_a_sensible_order() {
        let f = |id: &str, gb: f64, loaded: bool, tools: bool| (ModelInfo { size: Some((gb * 1e9) as u64), loaded, ..m(id, tools, false) }, c("o", id));
        let mut v = vec![f("huge", 30.0, false, true), f("slow", 5.2, false, true), f("small", 2.0, false, true), f("plain", 3.0, false, false), f("good", 3.4, false, true), f("ready", 1.0, true, false)];
        order_local(&mut v, false, 16e9);
        assert_eq!(v.iter().map(|x| x.1.model.as_str()).collect::<Vec<_>>(), ["ready", "good", "small", "slow", "plain", "huge"]);
    }
    #[test]
    fn a_refusal_or_a_stop_is_final() {
        assert!(!worth_it("refused") && !worth_it("cancelled") && !worth_it("no_model") && worth_it("unavailable") && worth_it("auth"));
        for code in ["auth", "billing", "timeout", "rate_limited", "unavailable", "network", "rejected"] { assert!(!reason(code).is_empty()) }
    }
    #[test]
    fn a_resting_model_is_left_alone_until_something_changes() {
        let d = tempfile::tempdir().unwrap();
        let st = AppState::new(crate::db::Db::open(&d.path().join("t.db")).unwrap().0, d.path().into());
        let (a, b) = (c("a", "1"), c("a", "2"));
        note_failure(&st, &a, "unavailable");
        note_failure(&st, &b, "context_length");
        assert_eq!((resting(&st, "a/1").as_deref(), resting(&st, "a/2")), (Some("unavailable"), None));
        note_success(&st, &b, &a);
        assert_eq!(stand_in(&st, "a/1"), Some(b));
        forget(&st);
        assert!(resting(&st, "a/1").is_none() && stand_in(&st, "a/1").is_none());
    }
    #[test]
    fn the_explanation_fits_the_situation() {
        let mut w = Walk::new(Choice { local: true, ..c("o", "qwen") }, false);
        w.failed(&Choice { local: true, ..c("o", "qwen") }, "unavailable");
        assert!(w.explain().to_string().contains("Install a second one"));
        let mut w = Walk::new(c("g", "flash"), false);
        w.failed(&c("g", "flash"), "network");
        assert!(!w.no_internet() && w.dead.contains("g"));
        w.failed(&c("x", "y"), "network");
        assert!(w.no_internet() && w.explain().to_string().contains("flash: it could not be reached"));
    }
}
