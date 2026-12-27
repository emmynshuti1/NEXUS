//! A client for the Model Context Protocol, the common language of plugins for AI programs. It speaks the revision of
//! July 2026, in which every request stands for itself, and the older ones, which begin with a handshake. Servers are
//! reached over the internet or started as a program on this computer.
use crate::{
    error::{Error, Result},
    local::Job,
};
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Arc, Mutex,
    },
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    sync::oneshot,
};

const MODERN: &str = "2026-07-28";
const LEGACY: &str = "2025-11-25";
const MAX: usize = 4 * 1024 * 1024;
const PATIENCE: Duration = Duration::from_secs(120);

/// How a server is reached. Secrets have been filled in already.
#[derive(Debug, Clone, PartialEq)]
pub enum Way {
    Web { url: String, headers: BTreeMap<String, String> },
    Program { command: String, args: Vec<String>, env: BTreeMap<String, String>, dir: PathBuf },
}
#[derive(Debug, Clone, Default)]
struct Era {
    modern: bool,
    version: String,
    session: Option<String>,
}
type Waiting = Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>;
struct Program {
    input: tokio::sync::Mutex<tokio::process::ChildStdin>,
    waiting: Waiting,
    /// The last words on the error channel, for people who look for a mistake.
    said: Arc<Mutex<String>>,
    child: Mutex<tokio::process::Child>,
    /// Ends the program and everything it has started.
    _job: Job,
}
pub struct Client {
    way: Way,
    http: reqwest::Client,
    era: Mutex<Era>,
    program: Option<Program>,
    next: AtomicU64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    pub name: String,
    pub title: String,
    pub description: String,
    pub schema: Value,
    /// The server says that this only reads, or that it destroys something.
    pub reads: bool,
    pub destroys: bool,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}
fn who() -> Value {
    json!({"name": "NEXUS", "version": env!("CARGO_PKG_VERSION")})
}

/// Finds a program the way Windows does, but never in the current folder.
pub fn find(command: &str) -> Option<PathBuf> {
    let p = PathBuf::from(command);
    if p.is_absolute() {
        return p.is_file().then_some(p);
    }
    if command.is_empty() || command.contains(['/', '\\', ':']) {
        return None;
    }
    // What was installed a moment ago is in the registry, but not yet in the environment of this process.
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Ok(k) = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE).open_subkey(r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment") {
        dirs.extend(k.get_value::<String, _>("Path").ok().map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default());
    }
    if let Ok(h) = std::env::var("USERPROFILE") {
        dirs.push(PathBuf::from(h).join(".local\\bin"));
    }
    let names = if command.contains('.') { vec![command.to_string()] } else { ["exe", "cmd", "bat"].iter().map(|e| format!("{command}.{e}")).collect() };
    dirs.iter().filter(|d| d.is_absolute()).flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}
fn missing(command: &str) -> Error {
    match command {
        "npx" | "npm" | "node" => Error::provider("needs_node", "This plugin needs Node.js. Install it from nodejs.org, then try again."),
        "uvx" | "uv" => Error::provider("needs_uv", "This plugin needs uv, which runs Python programs. Install it from docs.astral.sh/uv, then try again."),
        c => Error::NotFound(format!("The program “{c}” was not found on this computer.")),
    }
}

/// Plain letters go into a header as they are, everything else in a wrapped form.
fn wrapped(v: &str) -> String {
    use base64::Engine;
    let plain = !v.is_empty() && v.chars().all(|c| (' '..='~').contains(&c)) && v.trim() == v && !(v.starts_with("=?base64?") && v.ends_with("?="));
    if plain { v.to_string() } else { format!("=?base64?{}?=", base64::engine::general_purpose::STANDARD.encode(v)) }
}
/// Parameters a server wants to see in the header as well. `None`: the description breaks the rules, and the action is left out.
fn mirrored(schema: &Value) -> Option<Vec<(String, Vec<String>)>> {
    fn walk(s: &Value, path: &mut Vec<String>, legal: bool, out: &mut Vec<(String, Vec<String>)>) -> bool {
        if let Some(h) = s.get("x-mcp-header").filter(|_| !path.is_empty() || !legal) {
            let name = h.as_str().unwrap_or("");
            let good = legal && !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c)) && matches!(s["type"].as_str(), Some("string" | "integer" | "boolean")) && !out.iter().any(|o| o.0.eq_ignore_ascii_case(name));
            if !good {
                return false;
            }
            out.push((name.into(), path.clone()));
        }
        match s {
            Value::Object(o) => o.iter().all(|(k, v)| {
                if k == "properties" && legal {
                    return v.as_object().into_iter().flatten().all(|(n, p)| {
                        path.push(n.clone());
                        let ok = walk(p, path, true, out);
                        path.pop();
                        ok
                    });
                }
                // Names in examples and defaults are data and no description.
                matches!(k.as_str(), "x-mcp-header" | "default" | "examples" | "enum" | "const") || walk(v, path, false, out)
            }),
            Value::Array(a) => a.iter().all(|v| walk(v, path, false, out)),
            _ => true,
        }
    }
    let mut out = vec![];
    walk(schema, &mut vec![], true, &mut out).then_some(out)
}

impl Client {
    pub async fn connect(way: Way, http: reqwest::Client) -> Result<Self> {
        let program = match &way {
            Way::Program { command, args, env, dir } => Some(launch(command, args, env, dir)?),
            Way::Web { .. } => None,
        };
        let c = Self { way, http, era: Default::default(), program, next: AtomicU64::new(1) };
        c.greet().await?;
        Ok(c)
    }
    pub fn alive(&self) -> bool {
        self.program.as_ref().is_none_or(|p| matches!(lock(&p.child).try_wait(), Ok(None)))
    }

    /// Finds out which revision the other side speaks.
    async fn greet(&self) -> Result<()> {
        *lock(&self.era) = Era { modern: true, version: MODERN.into(), session: None };
        // A program that is loaded from the internet first needs its time. An old one may never answer this question.
        let probe = if self.program.is_some() { Duration::from_secs(60) } else { Duration::from_secs(25) };
        match tokio::time::timeout(probe, self.request("server/discover", json!({}), &[])).await {
            Ok(Ok(r)) => {
                let list = &r["supportedVersions"];
                if list.as_array().is_none_or(|l| l.iter().any(|v| v == MODERN)) {
                    return Ok(());
                }
            }
            Ok(Err(e)) if matches!(e.code(), "auth" | "network" | "ended") => return Err(e),
            _ => {}
        }
        *lock(&self.era) = Era { modern: false, version: LEGACY.into(), session: None };
        let r = self.request("initialize", json!({"protocolVersion": LEGACY, "capabilities": {}, "clientInfo": who()}), &[]).await?;
        if let Some(v) = r["protocolVersion"].as_str() {
            lock(&self.era).version = v.into();
        }
        self.tell("notifications/initialized").await
    }

    pub async fn tools(&self) -> Result<Vec<Tool>> {
        let (mut out, mut cursor) = (vec![], None::<String>);
        for _ in 0..20 {
            let r = self.request("tools/list", cursor.map_or(json!({}), |c| json!({"cursor": c})), &[]).await?;
            for t in r["tools"].as_array().into_iter().flatten() {
                let Some(name) = t["name"].as_str().filter(|n| !n.is_empty() && n.len() <= 200) else { continue };
                if mirrored(&t["inputSchema"]).is_none() {
                    tracing::warn!("an action of a plugin was left out, because its description breaks the rules");
                    continue;
                }
                let a = &t["annotations"];
                let title = t["title"].as_str().or(a["title"].as_str()).filter(|x| !x.trim().is_empty()).map_or_else(|| pretty(name), str::to_string);
                out.push(Tool { name: name.into(), title, description: t["description"].as_str().unwrap_or("").trim().into(), schema: t["inputSchema"].clone(), reads: a["readOnlyHint"] == true, destroys: a["destructiveHint"] == true && a["readOnlyHint"] != true });
            }
            cursor = r["nextCursor"].as_str().filter(|c| !c.is_empty()).map(Into::into);
            if cursor.is_none() || out.len() > 400 {
                break;
            }
        }
        Ok(out)
    }

    pub async fn call(&self, tool: &str, schema: &Value, args: &Value) -> Result<String> {
        let mut extra = vec![("Mcp-Name".to_string(), wrapped(tool))];
        for (name, path) in mirrored(schema).unwrap_or_default() {
            let v = path.iter().fold(args, |v, k| &v[k]);
            let v = match v { Value::String(s) => s.clone(), Value::Bool(_) | Value::Number(_) => v.to_string(), _ => continue };
            extra.push((format!("Mcp-Param-{name}"), wrapped(&v)));
        }
        let ask = json!({"name": tool, "arguments": args});
        let r = match self.request("tools/call", ask.clone(), &extra).await {
            // The server has forgotten the session, for example after its own restart.
            Err(e) if e.code() == "session" => {
                self.greet().await?;
                self.request("tools/call", ask, &extra).await?
            }
            r => r?,
        };
        if r["resultType"] == "input_required" {
            return Err(Error::Other("The plugin needs an answer or a sign-in that NEXUS cannot give it.".into()));
        }
        let t = words(&r);
        if r["isError"] == true { Err(Error::Other(if t.is_empty() { "The plugin reports an error.".into() } else { t })) } else { Ok(if t.is_empty() { "Done.".into() } else { t }) }
    }

    async fn request(&self, method: &str, mut params: Value, extra: &[(String, String)]) -> Result<Value> {
        let id = self.next.fetch_add(1, Relaxed);
        let era = lock(&self.era).clone();
        if era.modern {
            params["_meta"] = json!({"io.modelcontextprotocol/protocolVersion": era.version, "io.modelcontextprotocol/clientCapabilities": {}, "io.modelcontextprotocol/clientInfo": who()});
        }
        let m = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let v = match &self.way {
            Way::Web { url, headers } => tokio::time::timeout(PATIENCE, self.post(url, headers, &era, method, &m, Some(id), extra)).await.map_err(|_| Error::provider("timeout", "The plugin took too long."))??.ok_or_else(|| Error::provider("rejected", "The plugin sent no answer."))?,
            Way::Program { .. } => self.write_and_wait(id, &m).await?,
        };
        if v["error"].is_object() {
            let e = &v["error"];
            return Err(Error::Other(format!("The plugin answered: {}", crate::activity::clip(e["message"].as_str().unwrap_or("unknown error"), 400))));
        }
        Ok(v["result"].clone())
    }
    async fn tell(&self, method: &str) -> Result<()> {
        let m = json!({"jsonrpc": "2.0", "method": method});
        let era = lock(&self.era).clone();
        match &self.way {
            Way::Web { url, headers } => self.post(url, headers, &era, method, &m, None, &[]).await.map(drop),
            Way::Program { .. } => self.write(&m).await,
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn post(&self, url: &str, headers: &BTreeMap<String, String>, era: &Era, method: &str, m: &Value, id: Option<u64>, extra: &[(String, String)]) -> Result<Option<Value>> {
        let mut rq = self.http.post(url).header("Accept", "application/json, text/event-stream").json(m);
        if method != "initialize" {
            rq = rq.header("MCP-Protocol-Version", &era.version);
        }
        if era.modern {
            rq = rq.header("Mcp-Method", method);
            for (k, v) in extra {
                rq = rq.header(k, v);
            }
        }
        if let Some(s) = &era.session {
            rq = rq.header("Mcp-Session-Id", s);
        }
        for (k, v) in headers {
            rq = rq.header(k, v);
        }
        let r = rq.send().await?;
        let code = r.status().as_u16();
        if method == "initialize" {
            lock(&self.era).session = r.headers().get("mcp-session-id").and_then(|h| h.to_str().ok()).map(Into::into);
        }
        if matches!(code, 401 | 403) {
            return Err(Error::provider("auth", if headers.is_empty() { "This plugin needs a sign-in or a key." } else { "The plugin did not accept the key." }));
        }
        if code == 404 && era.session.is_some() {
            return Err(Error::provider("session", "The plugin has forgotten the connection."));
        }
        if id.is_none() {
            return Ok(None);
        }
        let stream = r.headers().get("content-type").and_then(|c| c.to_str().ok()).is_some_and(|c| c.contains("event-stream"));
        let (mut buf, mut s, mut from) = (Vec::<u8>::new(), r.bytes_stream(), 0);
        let ours = |v: &Value| v["id"].as_u64() == id && (v.get("result").is_some() || v.get("error").is_some());
        while let Some(c) = s.next().await {
            buf.extend_from_slice(&c?);
            if buf.len() > MAX {
                return Err(Error::Other("The answer of the plugin is too long.".into()));
            }
            if !stream {
                continue;
            }
            // An event ends with an empty line. The answer may be followed by silence, so it is taken as soon as it is there.
            while let Some((end, skip)) = event_end(&buf[from..]) {
                let e = String::from_utf8_lossy(&buf[from..from + end]).into_owned();
                from += end + skip;
                if let Some(v) = data(&e).filter(ours) {
                    return Ok(Some(v));
                }
            }
        }
        if stream {
            return Ok(data(&String::from_utf8_lossy(&buf[from..])).filter(ours));
        }
        let v: Option<Value> = serde_json::from_slice(&buf).ok();
        // Errors about the request as a whole may come without its number.
        let v = v.filter(|v| ours(v) || v["error"].is_object());
        if v.is_none() && code >= 400 {
            return Err(Error::provider("rejected", format!("The plugin answered with error {code}.")));
        }
        Ok(v)
    }

    async fn write(&self, m: &Value) -> Result<()> {
        let p = self.program.as_ref().ok_or_else(|| Error::Other("The plugin has no program.".into()))?;
        let mut i = p.input.lock().await;
        let r = async { i.write_all(format!("{m}\n").as_bytes()).await?; i.flush().await }.await;
        r.map_err(|_| self.ended())
    }
    fn ended(&self) -> Error {
        let said = self.program.as_ref().map(|p| lock(&p.said).trim().to_string()).unwrap_or_default();
        let last = said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").to_string();
        Error::provider("ended", format!("The program of the plugin has ended.{}", if last.is_empty() { String::new() } else { format!(" It said: {}", crate::activity::clip(&last, 300)) }))
    }
    async fn write_and_wait(&self, id: u64, m: &Value) -> Result<Value> {
        let p = self.program.as_ref().ok_or_else(|| Error::Other("The plugin has no program.".into()))?;
        let (tx, rx) = oneshot::channel();
        lock(&p.waiting).insert(id, tx);
        /// Somebody who stops waiting must not leave an entry behind, and the program may stop its work.
        struct Gone<'a>(&'a Waiting, u64);
        impl Drop for Gone<'_> {
            fn drop(&mut self) {
                lock(self.0).remove(&self.1);
            }
        }
        let _g = Gone(&p.waiting, id);
        self.write(m).await?;
        match tokio::time::timeout(PATIENCE, rx).await {
            Ok(Ok(v)) => Ok(v),
            Ok(Err(_)) => Err(self.ended()),
            Err(_) => {
                let _ = self.write(&json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id}})).await;
                Err(Error::provider("timeout", "The plugin took too long."))
            }
        }
    }
}

fn event_end(b: &[u8]) -> Option<(usize, usize)> {
    let a = b.windows(2).position(|w| w == b"\n\n").map(|i| (i, 2));
    let c = b.windows(4).position(|w| w == b"\r\n\r\n").map(|i| (i, 4));
    [a, c].into_iter().flatten().min()
}
fn data(e: &str) -> Option<Value> {
    let d: Vec<&str> = e.lines().filter_map(|l| l.strip_prefix("data:")).map(|l| l.strip_prefix(' ').unwrap_or(l)).collect();
    if d.is_empty() { None } else { serde_json::from_str(&d.join("\n")).ok() }
}
/// `get_library_docs` becomes "Get library docs".
pub fn pretty(name: &str) -> String {
    let mut s = String::new();
    let mut before = ' ';
    for c in name.chars() {
        if c.is_uppercase() && before.is_lowercase() {
            s.push(' ');
        }
        s.push(if "_-./".contains(c) { ' ' } else { c.to_ascii_lowercase() });
        before = c;
    }
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    s.chars().next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + &s[f.len_utf8()..])
}
fn words(r: &Value) -> String {
    let mut out: Vec<String> = vec![];
    for c in r["content"].as_array().into_iter().flatten() {
        match c["type"].as_str() {
            Some("text") => out.push(c["text"].as_str().unwrap_or("").into()),
            Some("resource") => out.push(c["resource"]["text"].as_str().or(c["resource"]["uri"].as_str()).unwrap_or("").into()),
            Some("resource_link") => out.push(format!("{} {}", c["name"].as_str().unwrap_or(""), c["uri"].as_str().unwrap_or(""))),
            Some(k @ ("image" | "audio")) => out.push(format!("[{k}]")),
            _ => {}
        }
    }
    let t = out.join("\n").trim().to_string();
    if t.is_empty() && !r["structuredContent"].is_null() { r["structuredContent"].to_string() } else { t }
}

fn launch(command: &str, args: &[String], env: &BTreeMap<String, String>, dir: &PathBuf) -> Result<Program> {
    use std::process::Stdio;
    let exe = find(command).ok_or_else(|| missing(command))?;
    std::fs::create_dir_all(dir)?;
    let mut c = tokio::process::Command::new(&exe);
    c.args(args).envs(env).current_dir(dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(crate::local::NO_WINDOW).kill_on_drop(true);
    let mut child = c.spawn()?;
    let job = Job::new()?;
    if let Some(h) = child.raw_handle() {
        job.take(h)?;
    }
    let none = || Error::Other("The program of the plugin could not be started.".into());
    let (input, out, mut err) = (child.stdin.take().ok_or_else(none)?, child.stdout.take().ok_or_else(none)?, child.stderr.take().ok_or_else(none)?);
    let waiting: Waiting = Default::default();
    let said: Arc<Mutex<String>> = Default::default();
    let (w, s) = (waiting.clone(), said.clone());
    tauri::async_runtime::spawn(async move {
        let mut r = BufReader::new(out);
        let mut line = vec![];
        loop {
            line.clear();
            // One endless line must not fill the memory.
            match (&mut r).take(MAX as u64).read_until(b'\n', &mut line).await {
                Ok(n) if n > 0 => {}
                _ => break,
            }
            let Ok(v) = serde_json::from_slice::<Value>(&line) else { continue };
            // Requests of old servers, such as a ping, are not answered. NEXUS has told them that it can do nothing of that kind.
            if v.get("method").is_none() {
                if let Some(tx) = v["id"].as_u64().and_then(|i| lock(&w).remove(&i)) {
                    let _ = tx.send(v);
                }
            }
        }
        lock(&w).clear();
    });
    tauri::async_runtime::spawn(async move {
        let mut b = [0u8; 2048];
        while let Ok(n) = err.read(&mut b).await {
            if n == 0 {
                break;
            }
            let mut t = lock(&s);
            t.push_str(&String::from_utf8_lossy(&b[..n]));
            let cut = t.len().saturating_sub(4000);
            let cut = (cut..t.len()).find(|i| t.is_char_boundary(*i)).unwrap_or(0);
            t.drain(..cut);
        }
    });
    Ok(Program { input: tokio::sync::Mutex::new(input), waiting, said, child: Mutex::new(child), _job: job })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::{matchers::*, Mock, MockServer, Request, ResponseTemplate};
    fn web(s: &MockServer) -> Way {
        Way::Web { url: s.uri(), headers: BTreeMap::from([("Authorization".into(), "Bearer k".into())]) }
    }
    fn reply(r: &Request, result: Value) -> ResponseTemplate {
        let id = serde_json::from_slice::<Value>(&r.body).unwrap()["id"].clone();
        ResponseTemplate::new(200).set_body_json(json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }
    fn asked(m: &'static str) -> impl Fn(&Request) -> bool {
        move |r: &Request| serde_json::from_slice::<Value>(&r.body).is_ok_and(|v| v["method"] == m)
    }
    const SCHEMA: &str = r#"{"type":"object","properties":{"place":{"type":"string","x-mcp-header":"Place"},"n":{"type":"integer"}}}"#;
    #[tokio::test]
    async fn a_server_of_today() {
        let s = MockServer::start().await;
        Mock::given(asked("server/discover")).respond_with(|r: &Request| reply(r, json!({"supportedVersions": [MODERN], "resultType": "complete"}))).mount(&s).await;
        Mock::given(asked("tools/list")).respond_with(|r: &Request| reply(r, json!({"tools": [
            {"name": "get_weather", "description": "Weather", "inputSchema": serde_json::from_str::<Value>(SCHEMA).unwrap(), "annotations": {"readOnlyHint": true}},
            {"name": "bad", "inputSchema": {"type": "object", "properties": {"a": {"type": "array", "items": {"type": "string", "x-mcp-header": "A"}}}}},
            {"name": "wipe", "inputSchema": {"type": "object"}, "annotations": {"destructiveHint": true}}]}))).mount(&s).await;
        // The answer comes in a stream, after a message about the progress and with an odd end of line
        Mock::given(asked("tools/call")).and(header("Mcp-Name", "get_weather")).and(header("Mcp-Param-Place", "=?base64?S8O2bG4=?=")).and(header("Mcp-Method", "tools/call")).and(header("MCP-Protocol-Version", MODERN)).respond_with(|r: &Request| {
            let id = serde_json::from_slice::<Value>(&r.body).unwrap()["id"].clone();
            let b = format!(": hello\r\n\r\ndata: {}\r\n\r\nevent: message\r\ndata: {}\r\n\r\n", json!({"jsonrpc": "2.0", "method": "notifications/progress"}), json!({"jsonrpc": "2.0", "id": id, "result": {"content": [{"type": "text", "text": "sunny"}, {"type": "image", "data": "x"}]}}));
            ResponseTemplate::new(200).set_body_raw(b, "text/event-stream")
        }).mount(&s).await;
        let c = Client::connect(web(&s), reqwest::Client::new()).await.unwrap();
        let t = c.tools().await.unwrap();
        assert_eq!(t.iter().map(|t| (t.name.as_str(), t.title.as_str(), t.reads, t.destroys)).collect::<Vec<_>>(), [("get_weather", "Get weather", true, false), ("wipe", "Wipe", false, true)]);
        assert_eq!(c.call("get_weather", &t[0].schema, &json!({"place": "Köln"})).await.unwrap(), "sunny\n[image]");
        let r = s.received_requests().await.unwrap();
        assert!(r.iter().all(|r| r.headers["authorization"] == "Bearer k" && serde_json::from_slice::<Value>(&r.body).unwrap()["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"] == MODERN));
    }
    #[tokio::test]
    async fn a_server_of_yesterday() {
        let s = MockServer::start().await;
        Mock::given(asked("server/discover")).respond_with(ResponseTemplate::new(400).set_body_json(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32000, "message": "Mcp-Session-Id header is required"}}))).mount(&s).await;
        Mock::given(asked("initialize")).respond_with(|r: &Request| reply(r, json!({"protocolVersion": "2025-06-18", "capabilities": {}})).insert_header("Mcp-Session-Id", "s1")).mount(&s).await;
        Mock::given(asked("notifications/initialized")).and(header("Mcp-Session-Id", "s1")).respond_with(ResponseTemplate::new(202)).mount(&s).await;
        // The session is lost once
        Mock::given(asked("tools/call")).respond_with(ResponseTemplate::new(404)).up_to_n_times(1).with_priority(1).mount(&s).await;
        Mock::given(asked("tools/call")).and(header("MCP-Protocol-Version", "2025-06-18")).respond_with(|r: &Request| reply(r, json!({"content": [{"type": "text", "text": "no such place"}], "isError": true}))).mount(&s).await;
        let c = Client::connect(web(&s), reqwest::Client::new()).await.unwrap();
        assert_eq!(c.call("x", &json!({}), &json!({})).await.unwrap_err().to_string(), "no such place");
        let r = s.received_requests().await.unwrap();
        assert_eq!(r.iter().filter(|r| asked("initialize")(r)).count(), 2);
        assert!(r.iter().filter(|r| asked("tools/call")(r)).all(|r| !r.headers.contains_key("mcp-method")));
    }
    #[tokio::test]
    async fn a_locked_server_says_so() {
        let s = MockServer::start().await;
        Mock::given(any()).respond_with(ResponseTemplate::new(401)).mount(&s).await;
        assert_eq!(Client::connect(web(&s), reqwest::Client::new()).await.err().unwrap().code(), "auth");
    }
    /// A small server in PowerShell, which every Windows has: old, slow to understand and talkative on the error channel.
    #[tokio::test]
    async fn a_program_on_this_computer() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("s.ps1");
        std::fs::write(&p, r#"
[Console]::Error.WriteLine('starting')
while ($null -ne ($l = [Console]::In.ReadLine())) {
  $m = $l | ConvertFrom-Json
  if ($null -eq $m.id) { continue }
  if ($m.method -eq 'initialize') { $r = '{"protocolVersion":"2025-06-18","capabilities":{}}' }
  elseif ($m.method -eq 'tools/list') { $r = '{"tools":[{"name":"echo","inputSchema":{"type":"object","properties":{"t":{"type":"string"}}}}]}' }
  elseif ($m.method -eq 'tools/call' -and $m.params.arguments.t -eq 'die') { [Console]::Error.WriteLine('fatal: gone'); exit 3 }
  elseif ($m.method -eq 'tools/call') { $r = '{"content":[{"type":"text","text":"you said ' + $m.params.arguments.t + ' ' + $env:WORD + '"}]}' }
  else { [Console]::Out.WriteLine('{"jsonrpc":"2.0","id":' + $m.id + ',"error":{"code":-32601,"message":"unknown"}}'); continue }
  [Console]::Out.WriteLine('not json'); [Console]::Out.WriteLine('{"jsonrpc":"2.0","id":' + $m.id + ',"result":' + $r + '}')
}"#).unwrap();
        let way = Way::Program { command: "powershell".into(), args: vec!["-NoProfile".into(), "-ExecutionPolicy".into(), "Bypass".into(), "-File".into(), p.display().to_string()], env: BTreeMap::from([("WORD".into(), "ok".into())]), dir: d.path().into() };
        let c = Client::connect(way, reqwest::Client::new()).await.unwrap();
        assert_eq!(c.tools().await.unwrap()[0].name, "echo");
        assert_eq!(c.call("echo", &json!({}), &json!({"t": "hi"})).await.unwrap(), "you said hi ok");
        let e = c.call("echo", &json!({}), &json!({"t": "die"})).await.unwrap_err();
        assert!(e.code() == "ended", "{e}");
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!c.alive());
    }
    #[test]
    fn programs_are_found_only_in_known_places() {
        assert!(find("powershell").is_some() && find("cmd.exe").is_some());
        assert!(find(".\\x.exe").is_none() && find("nexus-does-not-exist").is_none() && find("").is_none());
        assert_eq!(missing("npx").code(), "needs_node");
        assert_eq!((pretty("getLibraryDocs"), pretty("read-wiki_page")), ("Get library docs".into(), "Read wiki page".into()));
    }
}
