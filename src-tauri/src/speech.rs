//! Online speech: recognition and spoken replies through the providers the user has connected.
//!
//! | Provider | Recognition | Speech |
//! |---|---|---|
//! | Gemini | yes | yes |
//! | OpenAI | yes | yes |
//! | OpenAI-compatible (Groq, local servers) | if it offers a model | if it offers a model |
//! | Claude, Ollama | no such service | no such service |
use crate::{
    chat, credentials,
    error::{Error, Result},
    providers::{self, Config},
    state::AppState,
};
use base64::{prelude::BASE64_STANDARD as B64, Engine};
use serde::Serialize;
use serde_json::{json, Value};
use std::time::Duration;

const GEMINI_VOICES: &[&str] = &[
    "Kore", "Puck", "Zephyr", "Charon", "Fenrir", "Leda", "Orus", "Aoede", "Callirrhoe", "Autonoe", "Enceladus", "Iapetus", "Umbriel", "Algieba", "Despina", "Erinome",
    "Algenib", "Rasalgethi", "Laomedeia", "Achernar", "Alnilam", "Schedar", "Gacrux", "Pulcherrima", "Achird", "Zubenelgenubi", "Vindemiatrix", "Sadachbia", "Sadaltager", "Sulafat",
];
const OPENAI_VOICES: &[&str] = &["marin", "cedar", "alloy", "ash", "ballad", "coral", "echo", "sage", "shimmer", "verse"];
const ORPHEUS_VOICES: &[&str] = &["hannah", "autumn", "diana", "austin", "daniel", "troy"];

fn speaks(kind: &str) -> bool {
    matches!(kind, "gemini" | "openai" | "compatible" | "lmstudio")
}
fn voices(kind: &str) -> &'static [&'static str] {
    match kind {
        "gemini" => GEMINI_VOICES,
        "openai" => OPENAI_VOICES,
        _ => ORPHEUS_VOICES,
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechEngine {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub local: bool,
    pub voices: &'static [&'static str],
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub engines: Vec<SpeechEngine>,
    /// What "automatic" currently means. None is the offline engine.
    pub hears: Option<String>,
    pub speaks: Option<String>,
    /// Connected providers that have no speech service at all.
    pub silent: Vec<String>,
}

fn ready(st: &AppState) -> Result<Vec<Config>> {
    let only_local = st.cfg().local_only;
    Ok(chat::provider_configs(st)?.into_iter().filter(|c| speaks(&c.kind) && chat::has_key(c) && (!only_local || c.is_local())).collect())
}

/// The automatic choice. A conversation with a local model stays on this computer: its text and the user's voice go
/// online only if the model is online as well. Compatible servers are never guessed, because most have no speech model.
fn automatic(ready: &[Config], active: Option<&Config>) -> Option<Config> {
    let active = active.filter(|a| !a.is_local())?;
    let sure = |c: &&Config| matches!(c.kind.as_str(), "gemini" | "openai");
    ready.iter().filter(sure).find(|c| c.id == active.id).or_else(|| ready.iter().find(sure)).cloned()
}
/// `choice` is "auto", "local", "windows", a provider id, or a provider kind from version 1.0.
fn resolve(st: &AppState, choice: &str) -> Result<Option<Config>> {
    if matches!(choice, "local" | "windows" | "here") {
        return Ok(None);
    }
    let list = ready(st)?;
    if choice == "auto" {
        let active = st.cfg().default_provider.and_then(|p| chat::provider_config(st, &p).ok());
        return Ok(automatic(&list, active.as_ref()));
    }
    if let Some(c) = list.iter().find(|c| c.id == choice).or_else(|| list.iter().find(|c| c.kind == choice)) {
        return Ok(Some(c.clone()));
    }
    let known = chat::provider_configs(st)?.into_iter().find(|c| c.id == choice || c.kind == choice);
    Err(match known {
        Some(c) if st.cfg().local_only && !c.is_local() => Error::Denied("Local-only mode is on, so online speech is blocked.".into()),
        Some(c) => Error::provider("auth", format!("{} needs an API key. Add one in Settings, AI Providers.", c.name)),
        None => Error::invalid("The chosen speech provider is no longer connected. Choose another one in Settings, Voice."),
    })
}
/// Who may turn a recording into text, in this order. None is the engine on this computer. As with the models, a choice
/// that stays on this computer never falls back to an online service.
pub fn listeners(st: &AppState) -> Vec<Option<Config>> {
    let s = st.cfg();
    let first = resolve(st, &s.stt_engine);
    let mut v: Vec<Option<Config>> = first.as_ref().ok().cloned().into_iter().collect();
    let stays_here = matches!(&first, Ok(None)) || matches!(&first, Ok(Some(c)) if c.is_local());
    if s.auto_switch && !stays_here {
        v.extend(ready(st).unwrap_or_default().into_iter().filter(|c| matches!(c.kind.as_str(), "gemini" | "openai")).map(Some));
    }
    if s.auto_switch || v.is_empty() {
        v.push(None);
    }
    let mut seen = std::collections::HashSet::new();
    v.retain(|c| seen.insert(c.as_ref().map(|c| c.id.clone())));
    v
}
/// Languages this person probably speaks: the one of NEXUS, then those set up in Windows. Short recordings are easily
/// taken for another language without this.
fn probable_languages(own: &str) -> String {
    let win: Vec<String> = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(r"Control Panel\International\User Profile").and_then(|k| k.get_value("Languages")).unwrap_or_default();
    let mut v = vec![language(own).to_string()];
    for w in &win {
        let l = language(w.split('-').next().unwrap_or(w)).to_string();
        if !v.contains(&l) && v.len() < 4 {
            v.push(l);
        }
    }
    v.join(", ")
}
pub fn options(st: &AppState) -> Result<Options> {
    let silent = chat::provider_configs(st)?.into_iter().filter(|c| c.kind == "anthropic" && chat::has_key(c)).map(|c| c.name).collect();
    let name = |c: Option<Config>| c.map(|c| c.name);
    Ok(Options {
        engines: ready(st)?.into_iter().map(|c| SpeechEngine { voices: voices(&c.kind), local: c.is_local(), id: c.id, name: c.name, kind: c.kind }).collect(),
        hears: name(resolve(st, "auto")?),
        speaks: order(st).into_iter().next().filter(|s| s.id != "windows").map(|s| s.name),
        silent,
    })
}

struct Api<'a> {
    st: &'a AppState,
    cfg: &'a Config,
    base: String,
    key: Option<String>,
}
impl<'a> Api<'a> {
    fn new(st: &'a AppState, cfg: &'a Config) -> Result<Self> {
        // The same gate as chat, in case the setting changed between choosing and sending.
        if st.cfg().local_only && !cfg.is_local() {
            return Err(Error::Denied("Local-only mode is on, so online speech is blocked.".into()));
        }
        let base = if cfg.kind == "lmstudio" { format!("{}/v1", cfg.base_url.trim_end_matches("/v1")) } else { cfg.base_url.clone() };
        Ok(Self { st, cfg, base, key: credentials::get(&cfg.id)? })
    }
    fn auth(&self, r: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match (&self.key, self.cfg.kind.as_str()) {
            (Some(k), "gemini") => r.header("x-goog-api-key", k),
            (Some(k), _) => r.bearer_auth(k),
            _ => r,
        }
    }
    async fn post(&self, path: &str, body: &Value) -> Result<reqwest::Response> {
        // Another voice is always there, so a busy one is not waited for.
        providers::HURRY.scope(true, self.post_now(path, body)).await
    }
    async fn post_now(&self, path: &str, body: &Value) -> Result<reqwest::Response> {
        providers::send(|| self.auth(self.st.http.post(format!("{}/{path}", self.base))).timeout(Duration::from_secs(120)).json(body)).await
    }
    /// Model ids, newest first when the provider says when they were made. Remembered for the session.
    async fn models(&self) -> Result<Vec<String>> {
        if let Some(m) = self.st.speech_models.lock().unwrap_or_else(|p| p.into_inner()).get(&self.cfg.id) {
            return Ok(m.clone());
        }
        let v = providers::get_json(self.auth(self.st.http.get(format!("{}/models?pageSize=1000", self.base)))).await?;
        let m = model_ids(&v);
        self.st.speech_models.lock().unwrap_or_else(|p| p.into_inner()).insert(self.cfg.id.clone(), m.clone());
        Ok(m)
    }
}

fn model_ids(v: &Value) -> Vec<String> {
    let mut m: Vec<(i64, String)> = v["data"]
        .as_array()
        .or(v["models"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let id = m["id"].as_str().or(m["name"].as_str())?.trim_start_matches("models/").to_string();
            Some((m["created"].as_i64().unwrap_or(0), id))
        })
        .collect();
    m.sort_by_key(|x| std::cmp::Reverse(x.0));
    m.into_iter().map(|x| x.1).collect()
}
/// The number in ids such as "gemini-3.8-flash-tts".
fn version(id: &str) -> f32 {
    id.split('-').find_map(|p| p.parse().ok()).unwrap_or(0.0)
}
/// Errors after which another model of the same provider may still work.
fn try_next(e: &Error) -> bool {
    matches!(e.code(), "model_not_found" | "rejected" | "billing" | "rate_limited" | "unavailable" | "refused" | "empty")
}

fn hearing_models(kind: &str, ids: &[String]) -> Vec<String> {
    let mut v: Vec<String> = match kind {
        "gemini" => {
            let flash = |s: &str| s.starts_with("gemini-") && s.contains("flash") && !["tts", "image", "live", "audio", "embedding", "transcribe", "computer"].iter().any(|x| s.contains(x));
            let mut f: Vec<String> = ids.iter().filter(|s| flash(s)).cloned().collect();
            f.sort_by(|a, b| version(b).total_cmp(&version(a)).then(b.contains("lite").cmp(&a.contains("lite"))).then(a.len().cmp(&b.len())));
            let own = ids.iter().filter(|s| s.contains("transcribe") && !s.contains("live")).cloned();
            own.chain(f).collect()
        }
        _ => {
            let bad = |s: &str| ["diarize", "realtime", "live"].iter().any(|x| s.contains(x));
            let has = |w: &'static str| ids.iter().filter(move |s| s.to_lowercase().contains(w) && !bad(s)).cloned();
            has("transcribe").chain(has("whisper")).collect()
        }
    };
    if v.is_empty() && kind == "openai" {
        v.push("gpt-transcribe".into());
    }
    v.dedup();
    v.truncate(4);
    v
}
fn speaking_models(kind: &str, ids: &[String]) -> Vec<String> {
    let mut v: Vec<String> = match kind {
        "gemini" => {
            let mut v: Vec<String> = ids.iter().filter(|s| s.contains("tts")).cloned().collect();
            v.sort_by(|a, b| version(b).total_cmp(&version(a)).then(a.contains("lite").cmp(&b.contains("lite"))).then(a.contains("pro").cmp(&b.contains("pro"))));
            v
        }
        // Models of the speech endpoint read the text exactly. Audio chat models follow when those are gone.
        "openai" => {
            let has = |w: &'static str| ids.iter().filter(move |s| s.contains(w) && !s.contains("realtime")).cloned();
            has("mini-tts").chain(has("tts-1")).chain(has("gpt-audio")).collect()
        }
        _ => ids.iter().filter(|s| ["tts", "orpheus", "kokoro", "speech"].iter().any(|w| s.to_lowercase().contains(w)) && !s.contains("arabic")).cloned().collect(),
    };
    if v.is_empty() {
        match kind {
            "gemini" => v.push("gemini-3.8-flash-tts".into()),
            "openai" => v.push("gpt-audio-1.5".into()),
            _ => {}
        }
    }
    v.dedup();
    v.truncate(4);
    v
}

fn none_offered(cfg: &Config, what: &str) -> Error {
    Error::invalid(format!("{} offers no model for {what}. Choose another engine in Settings, Voice.", cfg.name))
}

pub async fn transcribe(st: &AppState, cfg: &Config, wav: Vec<u8>, lang: &str) -> Result<String> {
    let api = Api::new(st, cfg)?;
    let list = hearing_models(&cfg.kind, &api.models().await?);
    let mut last = none_offered(cfg, "speech recognition");
    for m in list {
        let r = if cfg.kind == "gemini" { gemini_hear(&api, &m, &wav, lang).await } else { form_hear(&api, &m, &wav, lang).await };
        match r {
            Ok(t) => return Ok(t),
            Err(e) if try_next(&e) => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}
async fn form_hear(api: &Api<'_>, model: &str, wav: &[u8], lang: &str) -> Result<String> {
    let part = reqwest::multipart::Part::bytes(wav.to_vec()).file_name("speech.wav").mime_str("audio/wav").map_err(Error::from)?;
    let mut form = reqwest::multipart::Form::new().text("model", model.to_string()).part("file", part);
    if lang != "auto" {
        form = form.text(if model.starts_with("gpt-transcribe") { "languages[]" } else { "language" }, lang.to_string());
    }
    let own = own_words(api.st);
    if !own.is_empty() {
        form = form.text("prompt", own);
    }
    let r = api.auth(api.st.http.post(format!("{}/audio/transcriptions", api.base))).timeout(Duration::from_secs(120)).multipart(form).send().await?;
    let (s, t) = (r.status(), r.text().await?);
    if !s.is_success() {
        return Err(providers::http_error(s.as_u16(), &t));
    }
    Ok(serde_json::from_str::<Value>(&t)?["text"].as_str().unwrap_or("").to_string())
}
async fn gemini_hear(api: &Api<'_>, model: &str, wav: &[u8], lang: &str) -> Result<String> {
    let audio = B64.encode(wav);
    if model.contains("transcribe") {
        let b = json!({"model": model, "store": false, "input": [{"type": "audio", "data": audio, "mime_type": "audio/wav"}]});
        let v: Value = api.post("interactions", &b).await?.json().await?;
        return Ok(outputs(&v, "text").filter_map(|c| c["text"].as_str()).collect());
    }
    let hint = if lang == "auto" { format!(" The speaker most likely uses one of these languages, often with an accent: {}. Choose another language only if it is clearly spoken.", probable_languages(&api.st.cfg().language)) } else { format!(" The language is {}.", language(lang)) };
    let own = own_words(api.st);
    let hint = if own.is_empty() { hint } else { format!("{hint} These names and words may occur, spelled like this: {own}. Use them only where they are really spoken.") };
    let ask = format!(
        "Write down exactly what is said in this recording, in the language that is spoken.{hint} Do not translate, answer, or describe it. \
         Reply with the spoken words only. If nobody speaks, reply with [silence]."
    );
    let b = json!({"contents": [{"role": "user", "parts": [{"inlineData": {"mimeType": "audio/wav", "data": audio}}, {"text": ask}]}]});
    let v: Value = api.post(&format!("models/{model}:generateContent"), &b).await?.json().await?;
    if v["candidates"][0]["content"]["parts"].is_null() {
        return Err(Error::provider("empty", "The provider returned no text for that recording."));
    }
    Ok(v["candidates"][0]["content"]["parts"].as_array().into_iter().flatten().filter(|p| p["thought"] != true).filter_map(|p| p["text"].as_str()).collect())
}
/// Content blocks of one type in an Interactions answer.
fn outputs<'a>(v: &'a Value, kind: &'a str) -> impl Iterator<Item = &'a Value> {
    v["steps"].as_array().into_iter().flatten().filter(|s| s["type"] == "model_output").flat_map(|s| s["content"].as_array().into_iter().flatten()).filter(move |c| c["type"] == kind)
}
/// The names and special words of the user, on one line.
pub fn own_words(st: &AppState) -> String {
    st.cfg().own_words.split(['\n', ',', ';']).map(str::trim).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(", ")
}
/// English names, which every model understands as a hint.
fn language(code: &str) -> &str {
    match code {
        "rw" => "Kinyarwanda", "sw" => "Swahili", "fr" => "French", "en" => "English", "es" => "Spanish", "de" => "German", "pt" => "Portuguese", "it" => "Italian", "ar" => "Arabic",
        "zh" => "Chinese", "ja" => "Japanese", "ko" => "Korean", "hi" => "Hindi", "ru" => "Russian", "tr" => "Turkish", "nl" => "Dutch", "pl" => "Polish", "uk" => "Ukrainian",
        "am" => "Amharic", "ha" => "Hausa", "yo" => "Yoruba", "ig" => "Igbo", "zu" => "Zulu", "so" => "Somali", "ln" => "Lingala", "lg" => "Luganda", "id" => "Indonesian", "vi" => "Vietnamese",
        "th" => "Thai", "bn" => "Bengali", "ur" => "Urdu", "fa" => "Persian", "he" => "Hebrew", "el" => "Greek", "sv" => "Swedish", "ro" => "Romanian", "cs" => "Czech", "hu" => "Hungarian",
        c => c,
    }
}

/// One who can read aloud. `id` is "natural", "windows" or the id of a provider.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Speaker {
    pub id: String,
    pub name: String,
}
/// Who reads aloud, in this order. The voices of Windows come last, because they sound worse than any online voice and
/// know only the languages that are installed. A choice that stays on this computer never falls back to a service.
pub fn order(st: &AppState) -> Vec<Speaker> {
    let s = st.cfg();
    plan(&s.tts_engine, crate::natural::possible(st), crate::monitor::internet(), crate::here::any(st), &ready(st).unwrap_or_default(), |c| !tired(st, c))
}
fn plan(choice: &str, natural: bool, internet: bool, here: bool, ready: &[Config], fresh: impl Fn(&Config) -> bool) -> Vec<Speaker> {
    let mut v = vec![];
    let named = |c: &Config| Speaker { id: c.id.clone(), name: c.name.clone() };
    let can = |c: &&Config| (internet || c.is_local()) && fresh(c);
    let wish = ready.iter().find(|c| c.id == choice).or_else(|| ready.iter().find(|c| c.kind == choice));
    if !matches!(choice, "windows" | "here") {
        v.extend(wish.filter(can).map(named));
        if !wish.is_some_and(Config::is_local) {
            if natural {
                v.push(Speaker { id: "natural".into(), name: "Microsoft".into() });
            }
            v.extend(ready.iter().filter(|c| matches!(c.kind.as_str(), "gemini" | "openai")).filter(can).map(named).filter(|x| wish.is_none_or(|w| w.id != x.id)).collect::<Vec<_>>());
        }
    }
    // The downloaded voices sound far better than those of Windows.
    if here && choice != "windows" {
        v.push(Speaker { id: "here".into(), name: "NEXUS".into() });
    }
    v.push(Speaker { id: "windows".into(), name: "Windows".into() });
    v
}
fn rest_key(cfg: &Config, model: &str) -> String {
    format!("{}/{model}", cfg.id)
}
fn rests(st: &AppState, key: &str) -> bool {
    st.speech_rest.lock().unwrap_or_else(|p| p.into_inner()).get(key).is_some_and(|t| *t > std::time::Instant::now())
}
/// All speaking models of this service have reached their limit.
fn tired(st: &AppState, cfg: &Config) -> bool {
    let Some(ids) = st.speech_models.lock().unwrap_or_else(|p| p.into_inner()).get(&cfg.id).cloned() else {
        // Not asked yet in this session: only a memory of the last one can tell.
        let g = st.speech_rest.lock().unwrap_or_else(|p| p.into_inner());
        let mine: Vec<_> = g.iter().filter(|x| x.0.starts_with(&format!("{}/", cfg.id))).collect();
        return mine.len() >= 3 && mine.iter().all(|x| *x.1 > std::time::Instant::now());
    };
    rests(st, &rest_key(cfg, "")) || speaking_models(&cfg.kind, &ids).iter().all(|m| rests(st, &rest_key(cfg, m)))
}
fn let_rest(st: &AppState, key: String, e: &Error) {
    let secs = match e.code() {
        "rate_limited" => providers::wait_of(e).map_or(60, |d| d.as_secs().clamp(20, 86_400)),
        "billing" => 3600,
        "auth" | "model_not_found" => 1800,
        "network" => 45,
        // The voice that stepped in stays for a while. Two voices that take turns are worse than either.
        "unavailable" | "timeout" | "rejected" | "refused" | "empty" => 600,
        _ => return,
    };
    st.speech_rest.lock().unwrap_or_else(|p| p.into_inner()).insert(key.clone(), std::time::Instant::now() + Duration::from_secs(secs));
    // A limit of the day is still reached after a restart. Asking all models again would only delay the first word.
    if secs >= 900 {
        let mut all = stored_rests(st);
        all.insert(key, crate::db::now() + secs as i64 * 1000);
        let _ = serde_json::to_string(&all).map(|t| st.db.set_setting("voiceRests", &t));
    }
}
fn stored_rests(st: &AppState) -> std::collections::HashMap<String, i64> {
    let all: std::collections::HashMap<String, i64> = st.db.get_setting("voiceRests").ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let now = crate::db::now();
    all.into_iter().filter(|x| x.1 > now).collect()
}
/// Called once at the start, and again when a key or an address has changed.
pub fn recall(st: &AppState) {
    let now = (crate::db::now(), std::time::Instant::now());
    let v = stored_rests(st).into_iter().map(|(k, until)| (k, now.1 + Duration::from_millis((until - now.0).max(0) as u64))).collect();
    *st.speech_rest.lock().unwrap_or_else(|p| p.into_inner()) = v;
}
pub fn forget(st: &AppState) {
    let _ = st.db.set_setting("voiceRests", "{}");
    st.speech_rest.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// The interface waited too long for this service.
pub fn slow(st: &AppState, engine: &str) {
    if let Ok(Some(c)) = resolve(st, engine) {
        let_rest(st, rest_key(&c, ""), &Error::provider("timeout", ""));
    }
}

/// Lets the voice of a connected service read `text` and returns a WAV file.
pub async fn speak(st: &AppState, text: &str, engine: &str) -> Result<Vec<u8>> {
    let text = text.trim();
    if text.is_empty() || text.len() > 6000 {
        return Err(Error::invalid("That text cannot be read aloud in one piece."));
    }
    let s = st.cfg();
    let cfg = resolve(st, engine)?.ok_or_else(|| Error::invalid("The chosen speech provider is no longer connected. Choose another one in Settings, Voice."))?;
    let r = say_with(st, &cfg, text, &s).await;
    if let Err(e) = &r {
        // Without this line nobody could tell later why another voice spoke.
        tracing::warn!("online voice: {}", e.code());
        if !matches!(e.code(), "rate_limited" | "billing" | "model_not_found") {
            let_rest(st, rest_key(&cfg, ""), e);
        }
    }
    r
}
async fn say_with(st: &AppState, cfg: &Config, text: &str, s: &crate::settings::Settings) -> Result<Vec<u8>> {
    let api = Api::new(st, cfg)?;
    let known = voices(&cfg.kind);
    let voice = s.cloud_voices.get(&cfg.id).filter(|v| !v.is_empty()).cloned().unwrap_or_else(|| known[0].to_string());
    let mut last = none_offered(cfg, "speech");
    for m in speaking_models(&cfg.kind, &api.models().await?) {
        let key = rest_key(cfg, &m);
        if rests(st, &key) {
            last = Error::provider("rate_limited", "The limit of your key for this voice is reached for now.");
            continue;
        }
        let r = match cfg.kind.as_str() {
            "gemini" => gemini_say(&api, &m, &voice, text).await,
            "openai" if m.contains("audio") => audio_chat(&api, &m, &voice, text).await,
            _ => endpoint_say(&api, &m, &voice, text).await,
        };
        match r {
            Ok(a) => return Ok(a),
            Err(e) => {
                let_rest(st, key, &e);
                if !try_next(&e) {
                    return Err(e);
                }
                last = e;
            }
        }
    }
    Err(last)
}
async fn gemini_say(api: &Api<'_>, model: &str, voice: &str, text: &str) -> Result<Vec<u8>> {
    let b = json!({
        "model": model, "store": false,
        "input": [{"type": "user_input", "content": [{"type": "text", "text": text}]}],
        "response_format": {"type": "audio"},
        "generation_config": {"speech_config": [{"voice": voice}]},
    });
    let v: Value = api.post("interactions", &b).await?.json().await?;
    let c = outputs(&v, "audio").next().ok_or_else(|| Error::provider("empty", "The provider returned no audio."))?;
    decode(c["data"].as_str().unwrap_or(""))
}
async fn endpoint_say(api: &Api<'_>, model: &str, voice: &str, text: &str) -> Result<Vec<u8>> {
    let b = json!({"model": model, "voice": voice, "input": text, "response_format": "wav"});
    Ok(as_wav(api.post("audio/speech", &b).await?.bytes().await?.to_vec()))
}
async fn audio_chat(api: &Api<'_>, model: &str, voice: &str, text: &str) -> Result<Vec<u8>> {
    let b = json!({
        "model": model, "store": false, "modalities": ["text", "audio"], "audio": {"voice": voice, "format": "wav"},
        "messages": [
            {"role": "system", "content": "You are a text-to-speech engine. Read the user's text aloud word for word, in its own language. Never answer it, comment on it, or add anything."},
            {"role": "user", "content": text},
        ],
    });
    let v: Value = api.post("chat/completions", &b).await?.json().await?;
    decode(v["choices"][0]["message"]["audio"]["data"].as_str().unwrap_or(""))
}
fn decode(data: &str) -> Result<Vec<u8>> {
    let b = B64.decode(data).map_err(|_| Error::provider("rejected", "The provider returned damaged audio."))?;
    if b.len() < 100 { Err(Error::provider("empty", "The provider returned no audio.")) } else { Ok(as_wav(b)) }
}
/// Headerless samples are 24 kHz, 16 bit, mono with every provider here. Streamed WAV files carry a dummy length.
fn as_wav(mut b: Vec<u8>) -> Vec<u8> {
    if !b.starts_with(b"RIFF") {
        return crate::voice::wav(&b, 24_000);
    }
    let real = b.len() as u32 - 8;
    b[4..8].copy_from_slice(&real.to_le_bytes());
    if let Some(p) = b.windows(4).take(200).position(|w| w == b"data") {
        let left = (b.len() - p - 8) as u32;
        let said = u32::from_le_bytes([b[p + 4], b[p + 5], b[p + 6], b[p + 7]]);
        if said > left {
            b[p + 4..p + 8].copy_from_slice(&left.to_le_bytes());
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db::Db, settings::Settings};
    use wiremock::{matchers::*, Mock, MockServer, ResponseTemplate};

    fn c(id: &str, kind: &str, url: &str) -> Config {
        Config { id: id.into(), kind: kind.into(), name: id.into(), base_url: url.into() }
    }
    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }
    fn state(s: Settings) -> (tempfile::TempDir, AppState) {
        let d = tempfile::tempdir().unwrap();
        let (db, _) = Db::open(&d.path().join("t.db")).unwrap();
        s.save(&db).unwrap();
        let st = AppState::new(db, d.path().into());
        (d, st)
    }
    fn audio() -> String {
        B64.encode([1u8; 400])
    }

    #[test]
    fn automatic_never_sends_local_conversations_online() {
        let (g, o, l, a) = (c("g", "gemini", "https://g.example"), c("o", "openai", "https://o.example"), c("l", "ollama", "http://127.0.0.1:1"), c("a", "anthropic", "https://a.example"));
        let ready = [g.clone(), o.clone()];
        assert!(automatic(&ready, Some(&l)).is_none() && automatic(&ready, None).is_none());
        assert_eq!(automatic(&ready, Some(&o)).unwrap().id, "o");
        // Claude has no speech of its own, so another connected provider helps out
        assert_eq!(automatic(&ready, Some(&a)).unwrap().id, "g");
        assert!(automatic(&[c("x", "compatible", "https://x.example")], Some(&a)).is_none());
    }
    #[test]
    fn model_choice() {
        let g = ids(&["gemini-2.5-flash", "gemini-3.6-flash", "gemini-3.8-flash-tts", "gemini-3.8-flash-lite-tts", "gemini-2.5-pro-preview-tts", "gemini-3.6-flash-lite", "gemini-3.6-flash-image", "gemini-transcribe-1", "gemini-3.5-transcribe-live"]);
        assert_eq!(hearing_models("gemini", &g), ids(&["gemini-transcribe-1", "gemini-3.6-flash-lite", "gemini-3.6-flash", "gemini-2.5-flash"]));
        assert_eq!(speaking_models("gemini", &g)[..2], ids(&["gemini-3.8-flash-tts", "gemini-3.8-flash-lite-tts"]));
        assert_eq!(speaking_models("openai", &ids(&["gpt-audio-1.5", "tts-1", "gpt-4o-mini-tts", "gpt-realtime-2.1"])), ids(&["gpt-4o-mini-tts", "tts-1", "gpt-audio-1.5"]));
        assert_eq!(speaking_models("openai", &ids(&["gpt-audio-1.5"])), ids(&["gpt-audio-1.5"]));
        assert_eq!(hearing_models("openai", &[]), ids(&["gpt-transcribe"]));
        assert_eq!(hearing_models("compatible", &ids(&["llama", "whisper-large-v3"])), ids(&["whisper-large-v3"]));
        assert!(speaking_models("compatible", &ids(&["llama"])).is_empty());
    }
    #[test]
    fn raw_samples_become_a_file_and_dummy_lengths_are_repaired() {
        let w = as_wav(vec![0; 200]);
        assert_eq!((&w[..4], w.len()), (&b"RIFF"[..], 244));
        let mut s = w.clone();
        s[40..44].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(as_wav(s), w);
    }
    #[tokio::test]
    async fn gemini_speaks_and_falls_back_to_the_next_model() {
        let s = MockServer::start().await;
        Mock::given(path("/models")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"models":[{"name":"models/gemini-3.8-flash-tts"},{"name":"models/gemini-3.1-flash-tts-preview"}]}))).expect(1).mount(&s).await;
        Mock::given(path("/interactions")).and(body_partial_json(json!({"model":"gemini-3.8-flash-tts"}))).respond_with(ResponseTemplate::new(404).set_body_json(json!({"error":{"message":"gone"}}))).mount(&s).await;
        Mock::given(path("/interactions"))
            .and(body_partial_json(json!({"model":"gemini-3.1-flash-tts-preview","store":false,"generation_config":{"speech_config":[{"voice":"Puck"}]},"response_format":{"type":"audio"}})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"status":"completed","steps":[{"type":"model_output","content":[{"type":"audio","data":audio(),"mime_type":"audio/wav"}]}]})))
            .mount(&s)
            .await;
        // a compatible id is used so that no key has to exist in the credential store
        let (_d, st) = state(Settings { cloud_voices: [("g".to_string(), "Puck".to_string())].into(), ..Default::default() });
        let cfg = c("g", "gemini", &s.uri());
        let api = Api::new(&st, &cfg).unwrap();
        let m = speaking_models("gemini", &api.models().await.unwrap());
        assert_eq!(gemini_say(&api, &m[0], "Puck", "Hola").await.unwrap_err().code(), "model_not_found");
        assert!(gemini_say(&api, &m[1], "Puck", "Hola").await.unwrap().starts_with(b"RIFF"));
        api.models().await.unwrap(); // the list is asked for once
    }
    #[tokio::test]
    async fn gemini_hears_through_both_kinds_of_model() {
        let s = MockServer::start().await;
        Mock::given(path("/models")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"models":[{"name":"models/gemini-transcribe-1"},{"name":"models/gemini-3.6-flash"}]}))).mount(&s).await;
        Mock::given(path("/interactions")).respond_with(ResponseTemplate::new(400).set_body_json(json!({"error":{"message":"not enabled"}}))).mount(&s).await;
        Mock::given(path("/models/gemini-3.6-flash:generateContent")).and(body_partial_json(json!({"contents":[{"role":"user"}]}))).respond_with(ResponseTemplate::new(200).set_body_json(json!({"candidates":[{"content":{"parts":[{"thought":true,"text":"hm"},{"text":"Hola amigo"}]}}]}))).mount(&s).await;
        let (_d, st) = state(Settings::default());
        assert_eq!(transcribe(&st, &c("g", "gemini", &s.uri()), vec![0; 500], "rw").await.unwrap(), "Hola amigo");
    }
    #[tokio::test]
    async fn a_rejected_key_is_reported_at_once() {
        let s = MockServer::start().await;
        Mock::given(any()).respond_with(ResponseTemplate::new(401)).expect(1).mount(&s).await;
        let (_d, st) = state(Settings::default());
        assert_eq!(transcribe(&st, &c("g", "gemini", &s.uri()), vec![0; 500], "auto").await.unwrap_err().code(), "auth");
    }
    #[tokio::test]
    async fn compatible_servers_and_audio_chat() {
        let s = MockServer::start().await;
        Mock::given(path("/models")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[{"id":"whisper-large-v3"},{"id":"canopylabs/orpheus-v1-english"}]}))).mount(&s).await;
        Mock::given(path("/audio/transcriptions")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"text":"hello"}))).mount(&s).await;
        Mock::given(path("/audio/speech")).and(body_partial_json(json!({"voice":"hannah","response_format":"wav"}))).respond_with(ResponseTemplate::new(200).set_body_bytes(vec![0; 300])).mount(&s).await;
        Mock::given(path("/chat/completions")).and(body_partial_json(json!({"modalities":["text","audio"],"store":false}))).respond_with(ResponseTemplate::new(200).set_body_json(json!({"choices":[{"message":{"audio":{"data":audio()}}}]}))).mount(&s).await;
        let cfg = c("x", "compatible", &s.uri());
        let (_d, st) = state(Settings { tts_engine: "x".into(), ..Default::default() });
        st.db.lock().execute("INSERT INTO providers(id,kind,name,base_url,created_at) VALUES('x','compatible','X',?1,1)", [&s.uri()]).unwrap();
        assert_eq!(transcribe(&st, &cfg, vec![0; 500], "auto").await.unwrap(), "hello");
        assert!(speak(&st, "Hi there", "x").await.unwrap().starts_with(b"RIFF"));
        assert!(audio_chat(&Api::new(&st, &cfg).unwrap(), "gpt-audio-1.5", "marin", "Hi").await.unwrap().starts_with(b"RIFF"));
        assert!(speak(&st, "  ", "x").await.is_err());
    }
    #[tokio::test]
    async fn local_only_mode_blocks_online_speech() {
        let (_d, st) = state(Settings { local_only: true, ..Default::default() });
        let g = c("g", "gemini", "https://example.invalid");
        assert_eq!(transcribe(&st, &g, vec![0; 500], "auto").await.unwrap_err().code(), "denied");
    }
    #[test]
    fn online_voices_come_first_and_windows_last() {
        let (g, o, l) = (c("g", "gemini", "https://g.example"), c("o", "openai", "https://o.example"), c("l", "lmstudio", "http://127.0.0.1:1"));
        let all = [g, o, l];
        let ids = |choice, natural, internet, tired: &str| plan(choice, natural, internet, false, &all, |c| c.id != tired).into_iter().map(|s| s.id).collect::<Vec<_>>().join(" ");
        assert_eq!(ids("auto", true, true, ""), "natural g o windows");
        assert_eq!(ids("g", true, true, ""), "g natural o windows");
        // The limit of the day is reached: the natural voice speaks at once, not the one of Windows
        assert_eq!(ids("g", true, true, "g"), "natural o windows");
        assert_eq!((ids("windows", true, true, ""), ids("auto", false, false, "")), ("windows".into(), "windows".into()));
        // A voice on this computer stays there
        assert_eq!(ids("l", true, true, ""), "l windows");
        // Voices that were downloaded are better than the ones of Windows, and can be chosen for everything
        let here = |choice| plan(choice, true, true, true, &all, |_| true).into_iter().map(|s| s.id).collect::<Vec<_>>().join(" ");
        assert_eq!((here("auto"), here("here"), here("windows")), ("natural g o here windows".into(), "here windows".into(), "windows".into()));
    }
    #[tokio::test]
    async fn a_used_up_limit_is_not_asked_again() {
        let s = MockServer::start().await;
        Mock::given(path("/models")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[{"id":"some-tts"}]}))).mount(&s).await;
        let limit = json!({"error":{"message":"Rate limit exceeded for model some-tts (limit: 10 requests per day on Free Tier). Please retry in 5h57m25s or upgrade your tier."}});
        Mock::given(path("/audio/speech")).respond_with(ResponseTemplate::new(429).set_body_json(limit)).expect(1).mount(&s).await;
        let (_d, st) = state(Settings { tts_engine: "x".into(), ..Default::default() });
        st.db.lock().execute("INSERT INTO providers(id,kind,name,base_url,created_at) VALUES('x','compatible','X',?1,1)", [&s.uri()]).unwrap();
        assert_eq!(speak(&st, "One", "x").await.unwrap_err().code(), "rate_limited");
        assert_eq!(speak(&st, "Two", "x").await.unwrap_err().code(), "rate_limited");
        assert!(tired(&st, &c("x", "compatible", &s.uri())) && !order(&st).iter().any(|x| x.id == "x"));
        let left = st.speech_rest.lock().unwrap()["x/some-tts"].duration_since(std::time::Instant::now()).as_secs();
        assert!((20_000..=21_700).contains(&left), "{left}");
    }
}
