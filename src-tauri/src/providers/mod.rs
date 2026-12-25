//! One trait for every AI provider. Adding a provider means adding a module and one line in `build`.
pub mod anthropic;
pub mod compat;
pub mod gemini;
pub mod ollama;
pub mod openai;
pub mod sse;
#[cfg(test)]
mod protocol_tests;

use crate::error::{Error, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Caps {
    pub streaming: bool,
    pub vision: bool,
    pub tools: bool,
    pub reasoning: bool,
    pub structured: bool,
    /// Whether temperature and top_p are accepted.
    pub sampling: bool,
    pub context: Option<u64>,
    pub max_output: Option<u64>,
    /// True when the provider does not publish capabilities and these come from the model's name.
    pub inferred: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub size: Option<u64>,
    pub params: Option<String>,
    pub quant: Option<String>,
    pub family: Option<String>,
    pub loaded: bool,
    /// Runs on this computer. An Ollama "cloud" model does not, even though Ollama lists it.
    pub local: bool,
    pub caps: Caps,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Image {
    pub mime: String,
    /// base64
    pub data: String,
}

#[derive(Debug, Clone, Default)]
pub struct Turn {
    pub assistant: bool,
    pub text: String,
    pub images: Vec<Image>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub schema: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    /// `Err` carries the raw text when the model produced arguments that are not JSON.
    pub args: std::result::Result<Value, String>,
}

#[derive(Debug, Clone)]
pub struct ToolResult {
    pub id: String,
    pub name: String,
    pub content: String,
    pub is_error: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Request {
    pub model: String,
    pub caps: Caps,
    pub system: String,
    pub turns: Vec<Turn>,
    pub tools: Vec<ToolSpec>,
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    pub max_tokens: u32,
    /// "default" leaves the provider's own default in place.
    pub effort: String,
    pub context_tokens: u32,
    pub keep_alive: String,
    pub gpu_layers: Option<i32>,
}

#[derive(Debug, Clone)]
pub enum Delta {
    Text(String),
    Reasoning(String),
}

#[derive(Debug, Clone, Default)]
pub struct Reply {
    pub text: String,
    pub calls: Vec<ToolCall>,
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
    /// Output hit the length limit.
    pub truncated: bool,
}

/// A provider conversation. It keeps the provider's native history so that tool rounds can replay reasoning
/// signatures and call ids exactly as they were received.
#[async_trait]
pub trait Session: Send {
    async fn run(&mut self, tx: &UnboundedSender<Delta>) -> Result<Reply>;
    fn push_results(&mut self, results: Vec<ToolResult>);
}

#[async_trait]
pub trait Provider: Send + Sync {
    async fn models(&self) -> Result<Vec<ModelInfo>>;
    fn open(&self, req: Request) -> Result<Box<dyn Session>>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub base_url: String,
}

pub const KINDS: &[(&str, &str, &str)] = &[
    ("ollama", "Ollama", "http://127.0.0.1:11434"),
    ("lmstudio", "LM Studio", "http://127.0.0.1:1234"),
    ("openai", "OpenAI", "https://api.openai.com/v1"),
    ("anthropic", "Anthropic Claude", "https://api.anthropic.com"),
    ("gemini", "Google Gemini", "https://generativelanguage.googleapis.com/v1beta"),
    ("compatible", "OpenAI-compatible", "http://127.0.0.1:8080/v1"),
];

pub fn needs_key(kind: &str) -> bool {
    matches!(kind, "openai" | "anthropic" | "gemini")
}

impl Config {
    /// Local means the traffic never leaves this computer, decided by the address and not by the label.
    pub fn is_local(&self) -> bool {
        is_loopback(&self.base_url)
    }
    pub fn validate(&mut self) -> Result<()> {
        if !KINDS.iter().any(|k| k.0 == self.kind) {
            return Err(Error::invalid("Unknown provider type."));
        }
        self.name = self.name.trim().chars().take(60).collect();
        if self.name.is_empty() {
            return Err(Error::invalid("Give the provider a name."));
        }
        self.base_url = self.base_url.trim().trim_end_matches('/').to_string();
        let u = reqwest::Url::parse(&self.base_url).map_err(|_| Error::invalid("The endpoint must be a full address such as https://example.com/v1."))?;
        if !u.username().is_empty() || u.password().is_some() || u.query().is_some() {
            return Err(Error::invalid("Put the key in the API key field, not in the address."));
        }
        match u.scheme() {
            "https" => Ok(()),
            // Keys and conversations must not cross a network in clear text.
            "http" if is_private(&u) => Ok(()),
            _ => Err(Error::invalid("Use https:// for services outside your own network.")),
        }
    }
}

fn is_loopback(url: &str) -> bool {
    reqwest::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).is_some_and(|h| {
        let h = h.trim_matches(['[', ']']);
        h == "localhost" || h.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
    })
}
fn is_private(u: &reqwest::Url) -> bool {
    is_loopback(u.as_str())
        || u.host_str().is_some_and(|h| h.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_private()) || h.ends_with(".local"))
}

pub fn build(cfg: &Config, key: Option<String>, http: reqwest::Client) -> Result<Box<dyn Provider>> {
    if needs_key(&cfg.kind) && key.is_none() {
        return Err(Error::provider("auth", format!("{} needs an API key. Add one in Settings, AI Providers.", cfg.name)));
    }
    let base = cfg.base_url.clone();
    Ok(match cfg.kind.as_str() {
        "ollama" => Box::new(ollama::Ollama { base, http, local: cfg.is_local() }),
        "openai" => Box::new(openai::OpenAi { base, http, key: key.unwrap_or_default() }),
        "anthropic" => Box::new(anthropic::Anthropic::new(&base, key.unwrap_or_default())?),
        "gemini" => Box::new(gemini::Gemini { base, http, key: key.unwrap_or_default() }),
        "lmstudio" => Box::new(compat::Compat { base: format!("{}/v1", base.trim_end_matches("/v1")), http, key, lmstudio: true, local: cfg.is_local() }),
        _ => Box::new(compat::Compat { base, http, key, lmstudio: false, local: cfg.is_local() }),
    })
}

/// Turns an HTTP failure into a stable code and a message a person can act on.
pub fn http_error(status: u16, body: &str) -> Error {
    let full = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| {
            let e = if v.is_array() { v[0]["error"].clone() } else { v["error"].clone() };
            e["message"].as_str().or(e.as_str()).or(v["message"].as_str()).map(str::to_string)
        })
        .unwrap_or_default();
    let detail = redact(&crate::activity::clip(&full, 400));
    // Google puts the waiting time at the end of a long text, so the whole text decides.
    let low = full.to_lowercase();
    let with = |m: &str| if detail.is_empty() { m.to_string() } else { format!("{m} ({detail})") };
    match status {
        401 | 403 => Error::provider("auth", with("The API key was rejected. Check it in Settings.")),
        400 if low.contains("api key") => Error::provider("auth", with("The API key was rejected. Check it in Settings.")),
        402 => Error::provider("billing", with("The provider account has no available credit.")),
        404 => Error::provider("model_not_found", with("The model or endpoint was not found.")),
        408 | 504 => Error::provider("timeout", with("The service took too long to respond.")),
        413 => Error::provider("context_length", with("The request is too large for this model.")),
        // Google calls every limit a quota. A zero limit means the model is not free, a waiting time means it soon works again.
        429 if low.contains("limit: 0") => Error::provider("billing", with("This model is not part of the free tier of your key. Choose another model.")),
        429 if retry_hint(&full).is_some() => Error::provider(
            "rate_limited",
            format!("The limit of your key for this model is reached for now. Try again in {}, or choose another model.", span(retry_hint(&full).unwrap_or(60))),
        ),
        429 if low.contains("quota") || low.contains("billing") => Error::provider("billing", with("The provider quota is used up.")),
        429 => Error::provider("rate_limited", with("The provider is limiting requests. Wait a moment and try again.")),
        400 if low.contains("context") && (low.contains("length") || low.contains("window") || low.contains("exceed")) => {
            Error::provider("context_length", with("The conversation is too long for this model."))
        }
        500..=599 => Error::provider("unavailable", with("The provider is having trouble right now. Try again shortly.")),
        _ => Error::provider("rejected", with(&format!("The provider rejected the request (HTTP {status})."))),
    }
}

/// Seconds from texts such as "Please retry in 23.4s." or "in 5h57m25s", which is how a daily limit looks.
fn retry_hint(text: &str) -> Option<u64> {
    let mut rest = text.split("retry in ").nth(1)?;
    let (mut secs, mut any) = (0f64, false);
    loop {
        let len = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
        let Ok(n) = rest[..len].trim_end_matches('.').parse::<f64>() else { break };
        let unit = &rest[len..];
        let (factor, skip) = if unit.starts_with("ms") { (0.001, 2) } else if unit.starts_with('h') { (3600.0, 1) } else if unit.starts_with('m') { (60.0, 1) } else if unit.starts_with('s') { (1.0, 1) } else { break };
        secs += n * factor;
        any = true;
        rest = &unit[skip..];
    }
    any.then(|| secs.ceil().max(1.0) as u64)
}
fn span(secs: u64) -> String {
    match secs {
        0..=119 => format!("{secs} seconds"),
        120..=7199 => format!("{} minutes", secs.div_ceil(60)),
        _ => format!("{} hours", secs.div_ceil(3600)),
    }
}
/// How long the service wants to be left alone, read back from the text for the user.
pub fn wait_of(e: &Error) -> Option<std::time::Duration> {
    let text = e.to_string();
    let mut w = text.split("Try again in ").nth(1)?.split_whitespace();
    let n: u64 = w.next()?.parse().ok()?;
    let unit = w.next()?;
    Some(std::time::Duration::from_secs(n * if unit.starts_with("hour") { 3600 } else if unit.starts_with("minute") { 60 } else { 1 }))
}

/// Some providers echo part of the key in their error text.
pub fn redact(s: &str) -> String {
    s.split_inclusive(char::is_whitespace)
        .map(|w| {
            let t = w.trim_matches(|c: char| !c.is_ascii_alphanumeric());
            if t.len() >= 12 && (t.starts_with("sk-") || t.starts_with("AIza") || t.contains("****")) {
                w.replace(t, "[key hidden]")
            } else {
                w.to_string()
            }
        })
        .collect()
}

tokio::task_local! {
    /// Set while another model could take over: then a busy service is not waited for.
    pub static HURRY: bool;
    /// Becomes true when the service has accepted the question.
    pub static BEGUN: std::sync::Arc<std::sync::atomic::AtomicBool>;
}

/// Sends a request, retrying a rate limit or overload at most twice and only for short waits.
pub async fn send(make: impl Fn() -> reqwest::RequestBuilder) -> Result<reqwest::Response> {
    let mut tries = 0;
    let hurry = HURRY.try_with(|h| *h).unwrap_or(false);
    let (most, longest) = if hurry { (1, 2) } else { (2, 15) };
    loop {
        let r = make().send().await?;
        let s = r.status().as_u16();
        if r.status().is_success() {
            let _ = BEGUN.try_with(|b| b.store(true, std::sync::atomic::Ordering::Relaxed));
            return Ok(r);
        }
        let after = r.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
        let body = r.text().await.unwrap_or_default();
        let err = http_error(s, &body);
        let wait = after.or_else(|| retry_hint(&body)).unwrap_or(1 << tries);
        if tries < most && matches!(err.code(), "rate_limited" | "unavailable") && matches!(s, 429 | 503 | 529) && wait <= longest {
            tries += 1;
            tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
            continue;
        }
        return Err(err);
    }
}

/// Asks once more after a second when a service stumbles, because most of these moments are over by then.
pub async fn get_json(rb: reqwest::RequestBuilder) -> Result<Value> {
    let again = rb.try_clone();
    match (get_once(rb).await, again) {
        (Err(e), Some(r)) if matches!(e.code(), "unavailable" | "network") => {
            tokio::time::sleep(std::time::Duration::from_millis(900)).await;
            get_once(r).await
        }
        (r, _) => r,
    }
}
async fn get_once(rb: reqwest::RequestBuilder) -> Result<Value> {
    let r = rb.timeout(std::time::Duration::from_secs(20)).send().await?;
    let s = r.status();
    let t = r.text().await?;
    if !s.is_success() {
        return Err(http_error(s.as_u16(), &t));
    }
    serde_json::from_str(&t).map_err(|_| Error::provider("rejected", "The service answered, but not in the expected format."))
}

pub fn parse_args(s: &str) -> std::result::Result<Value, String> {
    if s.trim().is_empty() {
        return Ok(Value::Object(Default::default()));
    }
    serde_json::from_str::<Value>(s).ok().filter(Value::is_object).ok_or_else(|| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cfg(url: &str) -> Config {
        Config { id: "x".into(), kind: "compatible".into(), name: "n".into(), base_url: url.into() }
    }
    #[test]
    fn endpoint_rules() {
        assert!(cfg("https://api.example.com/v1/").validate().is_ok());
        assert!(cfg("http://127.0.0.1:8080/v1").validate().is_ok());
        assert!(cfg("http://192.168.1.20:8080").validate().is_ok());
        assert!(cfg("http://api.example.com").validate().is_err());
        assert!(cfg("https://user:pw@example.com").validate().is_err());
        assert!(cfg("file:///c:/x").validate().is_err());
    }
    #[test]
    fn local_is_decided_by_address() {
        assert!(cfg("http://localhost:1").is_local() && cfg("http://[::1]:1").is_local());
        assert!(!cfg("https://localhost.evil.com").is_local() && !cfg("http://192.168.1.2").is_local());
    }
    #[test]
    fn errors_are_classified() {
        for (s, b, code) in [
            (401, "{}", "auth"),
            (400, r#"[{"error":{"message":"API key not valid"}}]"#, "auth"),
            (404, r#"{"error":"model 'x' not found"}"#, "model_not_found"),
            (429, "{}", "rate_limited"),
            (429, r#"{"error":{"message":"You exceeded your current quota"}}"#, "billing"),
            (400, r#"{"error":{"message":"maximum context length is 8192"}}"#, "context_length"),
            (429, r#"{"error":{"message":"You exceeded your current quota, please check your plan and billing details. Quota exceeded for metric: x, limit: 10\nPlease retry in 23.4s."}}"#, "rate_limited"),
            (429, r#"{"error":{"message":"You exceeded your current quota. Quota exceeded for metric: x, limit: 0, model: pro\nPlease retry in 9s."}}"#, "billing"),
            (503, "<html>", "unavailable"),
        ] {
            assert_eq!(http_error(s, b).code(), code, "{s} {b}");
        }
    }
    #[test]
    fn waiting_times() {
        assert_eq!((retry_hint("Please retry in 23.4s."), retry_hint("retry in 350.2ms"), retry_hint("retry in a while"), retry_hint("no")), (Some(24), Some(1), None, None));
        assert_eq!((retry_hint("Please retry in 5h57m25s or upgrade"), retry_hint("retry in 2m3.5s.")), (Some(21_445), Some(124)));
        let e = http_error(429, r#"{"error":{"message":"Rate limit exceeded (limit: 10 requests per day on Free Tier). Please retry in 5h57m25s."}}"#);
        assert!(e.to_string().contains("Try again in 6 hours") && wait_of(&e).unwrap().as_secs() == 21_600);
        let long = format!(r#"{{"error":{{"message":"You exceeded your current quota. {} Please retry in 23.4s."}}}}"#, "* Quota exceeded for metric: x, limit: 10 ".repeat(30));
        assert!(http_error(429, &long).to_string().contains("in 24 seconds"));
    }
    #[test]
    fn keys_never_reach_messages() {
        let e = http_error(401, r#"{"error":{"message":"Incorrect API key provided: sk-abcdefghijklmnop123."}}"#).to_string();
        assert!(!e.contains("abcdefgh") && e.contains("[key hidden]"));
    }
    #[test]
    fn tool_arguments() {
        assert!(parse_args("").unwrap().is_object());
        assert_eq!(parse_args("{\"a\":1}").unwrap()["a"], 1);
        assert!(parse_args("{\"a\":").is_err() && parse_args("[1]").is_err());
    }
}
