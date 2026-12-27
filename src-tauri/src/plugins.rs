//! Plugins: further actions and commands the user adds. A plugin is a description and never a program of its own: it
//! says which web service is asked for what, or which MCP server offers its actions. What a plugin may do is therefore
//! limited to what this file can do for it. Its keys lie in Windows Credential Manager.
use crate::{
    activity, credentials,
    db::now,
    error::{Error, Result},
    mcp::{self, Client, Way},
    state::AppState,
    tools::{Def, Risk},
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex, OnceLock, RwLock},
};
use tauri::{AppHandle, Emitter, Manager};

/// Plugins that come with NEXUS. They are switched off until somebody adds them.
const CATALOG: &str = include_str!("../plugins/catalog.json");
const REGISTRY: &str = "https://registry.modelcontextprotocol.io/v0/servers";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub author: String,
    pub homepage: String,
    pub icon: String,
    pub category: String,
    /// What the user fills in, such as a key or an address.
    pub options: Vec<Opt>,
    pub actions: Vec<Action>,
    pub commands: Vec<Command>,
    pub server: Option<Server>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Opt {
    pub id: String,
    pub label: String,
    pub help: String,
    pub placeholder: String,
    pub default: String,
    pub secret: bool,
    pub optional: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Action {
    pub name: String,
    pub title: String,
    pub description: String,
    /// Further words by which a request for this action is recognised.
    pub words: String,
    pub parameters: Map<String, Value>,
    pub required: Vec<String>,
    pub request: Option<Request>,
    /// An address that is opened in the browser instead.
    pub open: String,
    pub result: Shape,
    /// It changes or sends something, so it always counts as an action outside NEXUS.
    pub writes: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Request {
    pub method: String,
    pub url: String,
    pub query: BTreeMap<String, String>,
    pub headers: BTreeMap<String, String>,
    /// Sent as JSON, or as it is when it is a text.
    pub body: Value,
}
/// Which part of the answer is worth reading.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Shape {
    /// Path to the list or the object, such as `data/items`.
    pub path: String,
    /// `title`, or `author=user/name`.
    pub fields: Vec<String>,
    pub limit: usize,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Command {
    pub key: String,
    pub title: String,
    pub prompt: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Server {
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub command: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
}

/// FNV-1a, for names that must be the same at every start.
pub fn hash(s: &str) -> String {
    format!("{:08x}", s.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)))
}
fn word(s: &str, max: usize) -> String {
    let mut o = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            o.push(c);
        } else if !o.is_empty() && !o.ends_with('_') {
            o.push('_');
        }
    }
    let o = o.trim_end_matches('_');
    o[..o.len().min(max)].trim_end_matches('_').to_string()
}

impl Manifest {
    /// Brings a description into order, or says in plain words what is wrong with it.
    pub fn check(mut self) -> Result<Self> {
        let clip = |s: &str, n: usize| s.trim().chars().take(n).collect::<String>();
        self.name = clip(&self.name, 60);
        if self.name.is_empty() {
            return Err(Error::invalid("The plugin has no name."));
        }
        self.id = word(if self.id.is_empty() { &self.name } else { &self.id }, 24);
        if self.id.is_empty() {
            self.id = format!("p{}", hash(&self.name));
        }
        (self.description, self.author, self.version, self.icon, self.category) = (clip(&self.description, 400), clip(&self.author, 80), clip(&self.version, 20), clip(&self.icon, 20), clip(&self.category, 30));
        if !self.homepage.is_empty() && crate::tools::check_url(&self.homepage).is_err() {
            self.homepage.clear();
        }
        self.commands.retain(|c| !c.prompt.trim().is_empty() && !word(&c.key, 30).is_empty());
        self.commands.truncate(30);
        for c in &mut self.commands {
            c.key = word(&c.key, 30).replace('_', "-");
            (c.title, c.prompt) = (clip(&c.title, 120), clip(&c.prompt, 8000));
        }
        if self.actions.is_empty() && self.commands.is_empty() && self.server.is_none() {
            return Err(Error::invalid("The plugin contains no actions, no commands and no server."));
        }
        if self.actions.len() > 60 || self.options.len() > 20 {
            return Err(Error::invalid("The plugin is too large."));
        }
        for o in &mut self.options {
            o.id = word(&o.id, 40);
            if o.id.is_empty() {
                return Err(Error::invalid("A setting of the plugin has no id."));
            }
            if o.label.is_empty() {
                o.label = o.id.clone();
            }
        }
        for a in &mut self.actions {
            a.name = word(if a.name.is_empty() { &a.title } else { &a.name }, 36);
            if a.name.is_empty() || a.description.trim().is_empty() {
                return Err(Error::invalid("Every action of a plugin needs a name and a description."));
            }
            let bad = |t: &str| Error::invalid(format!("Action “{}”: {t}", a.name));
            if a.title.is_empty() {
                a.title = mcp::pretty(&a.name);
            }
            a.required.retain(|r| a.parameters.contains_key(r));
            for (k, p) in &a.parameters {
                if !p.is_object() || k.is_empty() || k.len() > 40 {
                    return Err(bad("a parameter must be an object with a type and a description."));
                }
            }
            let url = match (&mut a.request, a.open.is_empty()) {
                (Some(r), true) => {
                    r.method = if r.method.is_empty() { "GET".into() } else { r.method.to_uppercase() };
                    if !["GET", "POST", "PUT", "PATCH", "DELETE"].contains(&r.method.as_str()) {
                        return Err(bad("unknown method."));
                    }
                    a.writes |= !matches!(r.method.as_str(), "GET" | "POST") || (r.method == "POST" && a.writes);
                    r.url.clone()
                }
                (None, false) => a.open.clone(),
                _ => return Err(bad("it needs either a request or an address to open.")),
            };
            host_is_fixed(&url, &self.options).map_err(|e| bad(&e.to_string()))?;
        }
        if let Some(s) = &self.server {
            match (s.url.is_empty(), s.command.is_empty()) {
                (false, true) => host_is_fixed(&s.url, &self.options)?,
                (true, false) => {}
                _ => return Err(Error::invalid("A server needs either an address or a program.")),
            }
        }
        Ok(self)
    }
}
/// The words of a model may fill in a search, but never decide which computer is asked.
fn host_is_fixed(url: &str, options: &[Opt]) -> Result<()> {
    let own = options.iter().filter(|o| url.starts_with(&format!("{{option.{}}}", o.id))).any(|o| !o.id.is_empty());
    if own {
        return Ok(());
    }
    let rest = url.strip_prefix("https://").ok_or_else(|| Error::invalid("the address must begin with https://."))?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || host.contains(['{', '}', '@']) {
        return Err(Error::invalid("the name of the server must stand in the address and cannot be a placeholder."));
    }
    crate::tools::check_url(&format!("https://{host}/")).map(drop)
}

// ---- stored plugins

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plugin {
    #[serde(flatten)]
    pub manifest: Manifest,
    /// built-in, file, own, server
    pub source: String,
    pub enabled: bool,
    /// Its actions run without asking.
    pub trusted: bool,
    pub options_set: BTreeMap<String, String>,
    /// Names of the options that still have to be filled in.
    pub missing: Vec<String>,
    pub tools: Vec<Shown>,
    pub error: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct Shown {
    pub name: String,
    pub title: String,
    pub description: String,
    pub risk: Risk,
}
struct Row {
    manifest: Manifest,
    source: String,
    enabled: bool,
    trusted: bool,
    options: BTreeMap<String, String>,
    tools: Vec<mcp::Tool>,
    error: String,
}
fn rows(st: &AppState) -> Result<Vec<Row>> {
    let c = st.db.lock();
    let mut q = c.prepare("SELECT manifest,source,enabled,trusted,options,tools,error FROM plugins ORDER BY created_at")?;
    let r = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get::<_, String>(4)?, r.get::<_, String>(5)?, r.get(6)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(r.into_iter()
        .filter_map(|(m, source, enabled, trusted, o, t, error): (String, String, bool, bool, String, String, String)| {
            let old: Manifest = serde_json::from_str(&m).ok()?;
            // Plugins that come with NEXUS are renewed together with it.
            let manifest = if source == "built-in" { catalog().iter().find(|c| c.id == old.id).cloned().unwrap_or(old) } else { old };
            Some(Row { manifest, source, enabled, trusted, options: serde_json::from_str(&o).unwrap_or_default(), tools: serde_json::from_str(&t).unwrap_or_default(), error })
        })
        .collect())
}
fn row(st: &AppState, id: &str) -> Result<Row> {
    rows(st)?.into_iter().find(|r| r.manifest.id == id).ok_or_else(|| Error::NotFound("That plugin is not installed.".into()))
}
fn secret(id: &str, option: &str) -> String {
    format!("plugin-{id}-{option}")
}
fn values(r: &Row) -> HashMap<String, String> {
    r.manifest.options.iter().filter_map(|o| {
        let v = if o.secret { credentials::get(&secret(&r.manifest.id, &o.id)).ok().flatten() } else { r.options.get(&o.id).cloned() };
        v.filter(|v| !v.is_empty()).or_else(|| Some(o.default.clone()).filter(|d| !d.is_empty())).map(|v| (o.id.clone(), v))
    }).collect()
}

pub fn catalog() -> &'static [Manifest] {
    static C: OnceLock<Vec<Manifest>> = OnceLock::new();
    C.get_or_init(|| serde_json::from_str::<Vec<Manifest>>(CATALOG).unwrap_or_default().into_iter().filter_map(|m| m.check().ok()).collect())
}
pub fn list(st: &AppState) -> Result<Vec<Plugin>> {
    Ok(rows(st)?
        .into_iter()
        .map(|r| {
            let v = values(&r);
            let missing = r.manifest.options.iter().filter(|o| !o.optional && !v.contains_key(&o.id)).map(|o| o.id.clone()).collect();
            // A key is never shown again, only that there is one.
            let options_set = r.manifest.options.iter().filter_map(|o| v.get(&o.id).map(|x| (o.id.clone(), if o.secret { credentials::hint(x) } else { x.clone() }))).collect();
            let tools = lives(&r).into_iter().map(|l| Shown { name: l.def.name.into(), title: l.def.title.into(), description: l.def.description.into(), risk: l.def.risk }).collect();
            Plugin { manifest: r.manifest, source: r.source, enabled: r.enabled, trusted: r.trusted, options_set, missing, tools, error: r.error }
        })
        .collect())
}

// ---- actions in the registry

#[derive(Clone)]
struct Live {
    def: &'static Def,
    plugin: Arc<str>,
    /// The name inside the plugin.
    action: String,
    schema: Option<Arc<Value>>,
    online: bool,
}
static LIVE: RwLock<Vec<Live>> = RwLock::new(vec![]);
fn live() -> Vec<Live> {
    LIVE.read().unwrap_or_else(|p| p.into_inner()).clone()
}
pub fn defs() -> Vec<&'static Def> {
    LIVE.read().unwrap_or_else(|p| p.into_inner()).iter().map(|l| l.def).collect()
}
/// Reached over the internet, and so blocked by local-only mode.
pub fn online(name: &str) -> bool {
    LIVE.read().unwrap_or_else(|p| p.into_inner()).iter().any(|l| l.def.name == name && l.online)
}
/// The registry of actions holds texts that live as long as the program. Equal texts are kept once, so switching a
/// plugin off and on again needs no more memory.
fn keep(s: &str) -> &'static str {
    static KEPT: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);
    let mut k = KEPT.lock().unwrap_or_else(|p| p.into_inner());
    k.get_or_insert_with(HashMap::new).entry(s.to_string()).or_insert_with(|| Box::leak(s.to_string().into_boxed_str()))
}
fn define(name: String, title: &str, description: &str, risk: Risk, words: String, props: &Value, required: &[String]) -> &'static Def {
    static MADE: Mutex<Option<HashMap<String, &'static Def>>> = Mutex::new(None);
    let props = if props.is_object() { props.to_string() } else { "{}".into() };
    let key = format!("{name}\0{title}\0{description}\0{risk:?}\0{words}\0{props}\0{}", required.join("\0"));
    let mut m = MADE.lock().unwrap_or_else(|p| p.into_inner());
    m.get_or_insert_with(HashMap::new).entry(key).or_insert_with(|| {
        let required: Vec<&'static str> = required.iter().map(|r| keep(r)).collect();
        Box::leak(Box::new(Def { name: keep(&name), title: keep(title), description: keep(description), risk, group: "plugins", words: keep(&words), props: keep(&props), required: Box::leak(required.into_boxed_slice()) }))
    })
}
fn lives(r: &Row) -> Vec<Live> {
    let m = &r.manifest;
    let plugin: Arc<str> = m.id.as_str().into();
    // What comes with NEXUS has been read by its makers. Everything else asks, until the user says otherwise.
    let safe = r.source == "built-in" || r.trusted;
    let mut out: Vec<Live> = m
        .actions
        .iter()
        .map(|a| {
            let risk = if (a.writes || !a.open.is_empty()) && !r.trusted || !safe { Risk::Act } else { Risk::Create };
            // Examples are for tests. Some services refuse descriptions that contain them.
            let props: Map<String, Value> = a.parameters.iter().map(|(k, p)| (k.clone(), Value::Object(p.as_object().into_iter().flatten().filter(|x| x.0 != "examples").map(|(k, v)| (k.clone(), v.clone())).collect()))).collect();
            let def = define(format!("{}_{}", m.id, a.name), &a.title, &a.description, risk, format!("{} {}", m.name, a.words), &Value::Object(props), &a.required);
            Live { def, plugin: plugin.clone(), action: a.name.clone(), schema: None, online: a.open.is_empty() }
        })
        .collect();
    let online = m.server.as_ref().is_some_and(|s| !s.url.is_empty());
    let mut used: std::collections::HashSet<String> = out.iter().map(|l| l.def.name.to_string()).collect();
    for t in &r.tools {
        let risk = if t.destroys { Risk::Danger } else if r.trusted || (safe && t.reads) || (r.source == "built-in" && online) { Risk::Create } else { Risk::Act };
        let base = format!("{}_{}", m.id, word(&t.name, 38));
        let mut name = base.clone();
        for n in 2.. {
            if used.insert(name.clone()) {
                break;
            }
            name = format!("{base}_{n}");
        }
        let s = resolved(&t.schema);
        let required: Vec<String> = s["required"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(Into::into)).collect();
        let words = activity::clip(&format!("{} {}", m.name, t.description), 300);
        let description = if t.description.is_empty() { t.title.clone() } else { activity::clip(&t.description, 1500) };
        out.push(Live { def: define(name, &t.title, &description, risk, words, &s["properties"], &required), plugin: plugin.clone(), action: t.name.clone(), schema: Some(Arc::new(t.schema.clone())), online });
    }
    out
}
/// Puts shared parts of a description where they are used, because models are shown the parameters alone.
fn resolved(s: &Value) -> Value {
    fn walk(v: &Value, root: &Value, depth: u8) -> Value {
        match v {
            Value::Object(o) => {
                if let Some(p) = o.get("$ref").and_then(Value::as_str).and_then(|r| r.strip_prefix('#')) {
                    return if depth > 6 { json!({}) } else { root.pointer(p).map_or(json!({}), |t| walk(t, root, depth + 1)) };
                }
                Value::Object(o.iter().filter(|(k, _)| !matches!(k.as_str(), "$defs" | "definitions" | "$schema" | "x-mcp-header")).map(|(k, x)| (k.clone(), walk(x, root, depth))).collect())
            }
            Value::Array(a) => Value::Array(a.iter().map(|x| walk(x, root, depth)).collect()),
            _ => v.clone(),
        }
    }
    walk(s, s, 0)
}
pub fn load(st: &AppState) -> Result<()> {
    let ready = |r: &Row| { let v = values(r); r.manifest.options.iter().all(|o| o.optional || v.contains_key(&o.id)) };
    let v: Vec<Live> = rows(st)?.iter().filter(|r| r.enabled && ready(r)).flat_map(lives).collect();
    *LIVE.write().unwrap_or_else(|p| p.into_inner()) = v;
    Ok(())
}

// ---- adding and changing

fn insert(st: &AppState, m: &Manifest, source: &str) -> Result<()> {
    st.db.lock().execute(
        "INSERT INTO plugins(id,source,manifest,created_at) VALUES(?1,?2,?3,?4) ON CONFLICT(id) DO UPDATE SET source=excluded.source, manifest=excluded.manifest, enabled=1, trusted=0, tools='[]', error=''",
        params![m.id, source, serde_json::to_string(m)?, now()],
    )?;
    Ok(())
}
fn changed(app: &AppHandle) -> Result<()> {
    load(&app.state::<AppState>())?;
    app.emit("changed", "plugins")?;
    Ok(())
}
/// Adds a plugin. A server is contacted at once, so the user sees whether it works.
pub async fn add(app: &AppHandle, m: Manifest, source: &str) -> Result<String> {
    let st = app.state::<AppState>();
    let mut m = m.check()?;
    if source != "built-in" {
        // A stranger must not take the place of another plugin, or of its keys.
        let taken = |id: &str| rows(&st).is_ok_and(|r| r.iter().any(|r| r.manifest.id == id && (r.manifest.name != m.name || r.source != source))) || catalog().iter().any(|c| c.id == id);
        if taken(&m.id) {
            m.id = (2..).map(|n| format!("{}{n}", &m.id[..m.id.len().min(21)])).find(|i| !taken(i)).unwrap_or_default();
        }
    }
    insert(&st, &m, source)?;
    disconnect(&m.id).await;
    let r = refresh(app, &m.id).await;
    activity::info(app, "user", "command", "layers", "Plugin added", m.name.clone());
    changed(app)?;
    // Without a key or the program it needs, it stays in the list and says what is missing.
    match r {
        Err(e) if !matches!(e.code(), "auth" | "needs_node" | "needs_uv" | "network" | "timeout" | "missing") && m.actions.is_empty() && m.commands.is_empty() => {
            remove(app, &m.id).await?;
            Err(e)
        }
        _ => Ok(m.id),
    }
}
pub async fn add_built_in(app: &AppHandle, id: &str) -> Result<String> {
    let m = catalog().iter().find(|m| m.id == id).cloned().ok_or_else(|| Error::NotFound("There is no such plugin.".into()))?;
    add(app, m, "built-in").await
}
pub async fn remove(app: &AppHandle, id: &str) -> Result<()> {
    let st = app.state::<AppState>();
    let r = row(&st, id)?;
    disconnect(id).await;
    for o in r.manifest.options.iter().filter(|o| o.secret) {
        credentials::delete(&secret(id, &o.id))?;
    }
    st.db.lock().execute("DELETE FROM plugins WHERE id=?1", [id])?;
    let _ = std::fs::remove_dir_all(st.data_dir.join("plugins").join(id));
    // Permissions of its actions must not wait for the next plugin of this name.
    let mut s = st.cfg();
    let n = s.tool_permissions.len();
    s.tool_permissions.retain(|k, _| !k.starts_with(&format!("{id}_")));
    if s.tool_permissions.len() != n {
        crate::apply_settings(app, s)?;
    }
    changed(app)
}
/// Deletes the keys of all plugins. The plugins stay and say what they need.
pub fn forget_keys(st: &AppState) -> Result<()> {
    for r in rows(st)? {
        for o in r.manifest.options.iter().filter(|o| o.secret) {
            credentials::delete(&secret(&r.manifest.id, &o.id))?;
        }
    }
    load(st)
}
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Change {
    enabled: Option<bool>,
    trusted: Option<bool>,
    options: BTreeMap<String, String>,
}
pub async fn change(app: &AppHandle, id: &str, c: Change) -> Result<()> {
    let st = app.state::<AppState>();
    let r = row(&st, id)?;
    let mut o = r.options.clone();
    for (k, v) in &c.options {
        let Some(d) = r.manifest.options.iter().find(|x| x.id == *k) else { continue };
        let v = v.trim();
        if d.secret {
            if v.is_empty() { credentials::delete(&secret(id, k))? } else { credentials::set(&secret(id, k), v)? }
        } else {
            o.insert(k.clone(), v.chars().take(2000).collect());
        }
    }
    st.db.lock().execute("UPDATE plugins SET enabled=?2,trusted=?3,options=?4 WHERE id=?1", params![id, c.enabled.unwrap_or(r.enabled), c.trusted.unwrap_or(r.trusted), serde_json::to_string(&o)?])?;
    let again = !c.options.is_empty() || (c.enabled == Some(true) && r.tools.is_empty());
    if c.enabled == Some(false) || again {
        disconnect(id).await;
    }
    let out = if again { refresh(app, id).await } else { Ok(()) };
    changed(app)?;
    out
}
/// Asks a server for its actions and remembers them, so that the next start needs no connection.
pub async fn refresh(app: &AppHandle, id: &str) -> Result<()> {
    let st = app.state::<AppState>();
    if row(&st, id)?.manifest.server.is_none() {
        return Ok(());
    }
    let r = async { client(&st, id).await?.tools().await }.await;
    let c = st.db.lock();
    match &r {
        Ok(t) => c.execute("UPDATE plugins SET tools=?2,error='' WHERE id=?1", params![id, serde_json::to_string(t)?])?,
        Err(e) => c.execute("UPDATE plugins SET error=?2 WHERE id=?1", params![id, e.to_string()])?,
    };
    drop(c);
    load(&st)?;
    r.map(drop)
}

// ---- running

type Clients = tokio::sync::Mutex<HashMap<String, Arc<Client>>>;
fn clients() -> &'static Clients {
    static C: OnceLock<Clients> = OnceLock::new();
    C.get_or_init(Default::default)
}
async fn disconnect(id: &str) {
    clients().lock().await.remove(id);
}
pub fn stop_all() {
    if let Ok(mut c) = clients().try_lock() {
        c.clear();
    }
}
async fn client(st: &AppState, id: &str) -> Result<Arc<Client>> {
    if let Some(c) = clients().lock().await.get(id).filter(|c| c.alive()) {
        return Ok(c.clone());
    }
    let r = row(st, id)?;
    let v = values(&r);
    if let Some(o) = r.manifest.options.iter().find(|o| !o.optional && !v.contains_key(&o.id)) {
        return Err(Error::provider("missing", format!("{} still needs: {}.", r.manifest.name, o.label)));
    }
    let s = r.manifest.server.ok_or_else(|| Error::NotFound("That plugin has no server.".into()))?;
    let fill = |t: &str| options(t, &v);
    let filled = |m: &BTreeMap<String, String>| m.iter().map(|(k, t)| (k.clone(), fill(t))).filter(|x| !x.1.is_empty() && x.1 != "Bearer ").collect();
    let way = if s.url.is_empty() {
        Way::Program { command: s.command.clone(), args: s.args.iter().map(|a| fill(a)).collect(), env: filled(&s.env), dir: st.data_dir.join("plugins").join(id) }
    } else {
        crate::web::online_allowed(st)?;
        let url = address(&fill(&s.url), s.url.starts_with("{option."))?;
        Way::Web { url: url.into(), headers: filled(&s.headers) }
    };
    // Keys in headers must not follow a server that sends the program somewhere else.
    let http = reqwest::Client::builder().user_agent(concat!("NEXUS/", env!("CARGO_PKG_VERSION"))).redirect(reqwest::redirect::Policy::none()).connect_timeout(std::time::Duration::from_secs(15)).build()?;
    let c = Arc::new(Client::connect(way, http).await?);
    clients().lock().await.insert(id.into(), c.clone());
    Ok(c)
}
/// `own`: the user has entered the address, so it may be a device at home.
fn address(url: &str, own: bool) -> Result<reqwest::Url> {
    let u = crate::tools::check_url(url)?;
    let near = u.host_str().is_some_and(|h| h == "localhost" || h.ends_with(".local") || h.parse::<std::net::Ipv4Addr>().is_ok_and(|i| i.is_private() || i.is_loopback()));
    if u.scheme() == "https" || (own && near) { Ok(u) } else { Err(Error::invalid("Use an address that begins with https://. Only devices in your own network may be reached without it.")) }
}

fn options(t: &str, v: &HashMap<String, String>) -> String {
    fill(t, &mut |k| k.strip_prefix("option.").map(|o| v.get(o).cloned().unwrap_or_default()))
}
/// Replaces `{name}`. Unknown names stay as they are, because braces also occur in ordinary text.
fn fill(t: &str, get: &mut dyn FnMut(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(a) = rest.find('{') {
        out += &rest[..a];
        rest = &rest[a..];
        let end = rest.find('}').filter(|e| *e > 1 && rest[1..*e].chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)));
        match end.and_then(|e| get(&rest[1..e]).map(|v| (v, e))) {
            Some((v, e)) => {
                out += &v;
                rest = &rest[e + 1..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}
fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

pub async fn run(app: &AppHandle, name: &str, args: &Value) -> Option<Result<String>> {
    let l = live().into_iter().find(|l| l.def.name == name)?;
    Some(act(app, &l, args).await)
}
async fn act(app: &AppHandle, l: &Live, args: &Value) -> Result<String> {
    let st = app.state::<AppState>();
    if let Some(schema) = &l.schema {
        let out = client(&st, &l.plugin).await?.call(&l.action, schema, args).await?;
        return Ok(short(out));
    }
    let r = row(&st, &l.plugin)?;
    let v = values(&r);
    let a = r.manifest.actions.iter().find(|a| a.name == l.action).ok_or_else(|| Error::NotFound("That plugin no longer has this action.".into()))?;
    if a.open.is_empty() { ask(&st, a, &v, args).await } else { crate::tools::open_url(app, &url_of(&a.open, &v, args)) }
}
/// Fills an address. Words of a model are encoded, so they stay inside the place they are meant for.
fn url_of(t: &str, v: &HashMap<String, String>, args: &Value) -> String {
    fill(t, &mut |k| match k.strip_prefix("option.") {
        Some(o) => Some(v.get(o).map(|x| x.trim_end_matches('/').to_string()).unwrap_or_default()),
        None => args.get(k).map(|x| crate::more::encoded(text(x).trim())).or(Some(String::new())),
    })
}
fn body_of(b: &Value, v: &HashMap<String, String>, args: &Value) -> Value {
    match b {
        Value::String(s) => {
            // A placeholder that stands alone keeps its type, so a number stays a number.
            if let Some(k) = s.strip_prefix('{').and_then(|s| s.strip_suffix('}')).filter(|k| !k.contains(['{', '}', ' ']) && !k.starts_with("option.")) {
                return args.get(k).cloned().unwrap_or(Value::Null);
            }
            Value::String(fill(s, &mut |k| match k.strip_prefix("option.") { Some(o) => Some(v.get(o).cloned().unwrap_or_default()), None => args.get(k).map(text).or(Some(String::new())) }))
        }
        Value::Array(a) => Value::Array(a.iter().map(|x| body_of(x, v, args)).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), body_of(x, v, args))).filter(|x| !x.1.is_null()).collect()),
        b => b.clone(),
    }
}
async fn ask(st: &AppState, a: &Action, v: &HashMap<String, String>, args: &Value) -> Result<String> {
    crate::web::online_allowed(st)?;
    let q = a.request.as_ref().ok_or_else(|| Error::invalid("That action has no request."))?;
    let own = q.url.starts_with("{option.");
    let mut u = address(&url_of(&q.url, v, args), own)?;
    {
        let mut p = u.query_pairs_mut();
        for (k, t) in &q.query {
            let x = text(&body_of(&json!(t), v, args));
            // What was not given is left out instead of being sent empty.
            if !x.is_empty() {
                p.append_pair(k, &x);
            }
        }
    }
    if u.query() == Some("") {
        u.set_query(None);
    }
    let body = body_of(&q.body, v, args);
    let start = u.host_str().map(str::to_string);
    for _ in 0..5 {
        // Built-in and foreign plugins reach the internet only. A device at home is reached when the user has entered it.
        let http = if own { reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(std::time::Duration::from_secs(40)).build()? } else { crate::web::client_for(&u).await? };
        let mut rq = http.request(reqwest::Method::from_bytes(q.method.as_bytes()).unwrap_or(reqwest::Method::GET), u.clone()).header("User-Agent", concat!("NEXUS/", env!("CARGO_PKG_VERSION"), " (https://github.com/emmynshuti1/NEXUS)")).header("Accept", "application/json, text/plain;q=0.8, */*;q=0.5");
        if u.host_str().map(str::to_string) == start {
            for (k, t) in &q.headers {
                let x = text(&body_of(&json!(t), v, args));
                if !x.trim().is_empty() && x.trim() != "Bearer" {
                    rq = rq.header(k, x);
                }
            }
        }
        rq = match &body {
            Value::Null => rq,
            Value::String(s) => rq.body(s.clone()),
            b => rq.json(b),
        };
        let r = rq.send().await?;
        if r.status().is_redirection() && q.method == "GET" {
            let to = r.headers().get("location").and_then(|l| l.to_str().ok()).and_then(|l| u.join(l).ok()).ok_or_else(|| Error::Other("The service redirects without an address.".into()))?;
            u = address(to.as_str(), own)?;
            continue;
        }
        let (code, ok) = (r.status().as_u16(), r.status().is_success());
        let b = limited(r).await?;
        let raw = String::from_utf8_lossy(&b);
        let j: Option<Value> = serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok();
        if !ok {
            let why = j.as_ref().and_then(|j| ["message", "error_description", "detail", "description", "error"].iter().find_map(|k| j[k].as_str())).unwrap_or("");
            return Err(match code {
                401 | 403 => Error::provider("auth", format!("The service did not accept the request. Check the key of the plugin. {why}")),
                404 => Error::NotFound(format!("Nothing was found. {why}")),
                429 => Error::provider("rate_limited", "The service has had too many requests. Try again in a while."),
                _ => Error::Other(format!("The service answered with error {code}. {}", activity::clip(why, 200))),
            });
        }
        let t = match &j {
            Some(j) => shaped(j, &a.result),
            None if raw.trim_start().starts_with('<') => crate::web::readable(&raw),
            None => raw.trim().to_string(),
        };
        return Ok(if t.trim().is_empty() { if a.writes { "Done.".into() } else { "Nothing was found.".into() } } else { short(t) });
    }
    Err(Error::Other("The service redirects too many times.".into()))
}
async fn limited(r: reqwest::Response) -> Result<Vec<u8>> {
    use futures_util::StreamExt;
    let (mut b, mut s) = (vec![], r.bytes_stream());
    while let Some(c) = s.next().await {
        b.extend_from_slice(&c?);
        if b.len() > 6_000_000 {
            return Err(Error::Other("The answer of the service is too long.".into()));
        }
    }
    Ok(b)
}
fn short(mut t: String) -> String {
    if t.len() > 14_000 {
        t.truncate(crate::settings::floor_char(&t, 14_000));
        t += "\n[The answer continues.]";
    }
    t
}
fn at<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('/').filter(|p| !p.is_empty()).try_fold(v, |v, p| match v {
        Value::Array(a) => p.parse::<usize>().ok().and_then(|i| a.get(i)),
        v => v.get(p),
    })
}
/// The useful part of an answer as short lines, because a model pays for every sign it reads.
fn shaped(j: &Value, s: &Shape) -> String {
    let Some(v) = at(j, &s.path) else { return String::new() };
    let limit = if s.limit == 0 { 8 } else { s.limit.min(50) };
    let plain = |v: &Value| -> String {
        let t = match v {
            Value::Array(a) => a.iter().take(12).map(|x| if x.is_object() { x.to_string() } else { text(x) }).collect::<Vec<_>>().join(", "),
            v => text(v),
        };
        let t = if t.contains("</") || t.contains("<br") || t.contains("&#") || t.contains("&quot;") || t.contains("&amp;") { crate::web::readable(&t) } else { t };
        activity::clip(t.trim(), 1200)
    };
    let one = |v: &Value| -> String {
        if s.fields.is_empty() {
            return if v.is_object() { activity::clip(&v.to_string(), 3000) } else { plain(v) };
        }
        s.fields.iter().filter_map(|f| { let (k, p) = f.split_once('=').unwrap_or((f.rsplit('/').next().unwrap_or(f), f)); at(v, p).map(plain).filter(|t| !t.is_empty() && t != "null").map(|t| format!("{}: {t}", k.replace('_', " "))) }).collect::<Vec<_>>().join("; ")
    };
    match v {
        Value::Array(a) => a.iter().take(limit).map(one).filter(|l| !l.is_empty()).map(|l| format!("- {l}")).collect::<Vec<_>>().join("\n"),
        v => one(v),
    }
}
/// Tries an action before it is stored, for people who write their own.
pub async fn attempt(st: &AppState, m: Manifest, args: &Value, given: &BTreeMap<String, String>) -> Result<String> {
    let m = m.check()?;
    let a = m.actions.first().ok_or_else(|| Error::invalid("The plugin has no action to try."))?;
    ask(st, a, &given.iter().map(|(k, v)| (k.clone(), v.clone())).collect(), args).await
}

// ---- finding more

/// Reads what people have at hand: a plugin of NEXUS, the settings of another AI program, or the address of a server.
pub fn understand(s: &str) -> Result<Vec<Manifest>> {
    let s = s.trim().trim_start_matches('\u{feff}');
    if s.starts_with("http://") || s.starts_with("https://") {
        let u = address(s, true)?;
        let host = u.host_str().unwrap_or("").trim_start_matches("www.").trim_start_matches("mcp.").to_string();
        return Ok(vec![Manifest { name: host, icon: "globe".into(), server: Some(Server { url: u.into(), headers: BTreeMap::from([("Authorization".into(), "Bearer {option.key}".into())]), ..Default::default() }), options: vec![Opt { id: "key".into(), label: "Key, if the server asks for one".into(), secret: true, optional: true, ..Default::default() }], ..Default::default() }.check()?]);
    }
    let v: Value = serde_json::from_str(s).map_err(|_| Error::invalid("This is neither a plugin nor an address. Plugins are JSON files."))?;
    if let Some(all) = v["mcpServers"].as_object().or(v["servers"].as_object()).or(v["mcp"]["servers"].as_object()) {
        let l: Vec<Manifest> = all.iter().take(20).filter_map(|(n, x)| foreign(n, x).check().ok()).collect();
        return if l.is_empty() { Err(Error::invalid("There is no server in these settings.")) } else { Ok(l) };
    }
    if v["server"]["name"].is_string() || (v["name"].is_string() && (v["remotes"].is_array() || v["packages"].is_array())) {
        return registered(if v["server"].is_object() { &v["server"] } else { &v }).map(|m| vec![m]).ok_or_else(|| Error::invalid("This server cannot run on Windows without further programs."));
    }
    let l = if v.is_array() { serde_json::from_value::<Vec<Manifest>>(v) } else { serde_json::from_value::<Manifest>(v).map(|m| vec![m]) };
    l.map_err(|e| Error::invalid(format!("The plugin is not written correctly: {e}")))?.into_iter().map(Manifest::check).collect()
}
/// An entry of the settings of Claude Desktop, VS Code and others. Its keys become options, so that they are stored safely.
fn foreign(name: &str, x: &Value) -> Manifest {
    let mut m = Manifest { name: name.into(), icon: "layers".into(), ..Default::default() };
    let mut s = Server { url: x["url"].as_str().unwrap_or("").into(), command: x["command"].as_str().unwrap_or("").into(), args: x["args"].as_array().into_iter().flatten().map(text).collect(), ..Default::default() };
    for (from, to) in [(&x["env"], &mut s.env), (&x["headers"], &mut s.headers)] {
        for (k, v) in from.as_object().into_iter().flatten() {
            let id = word(k, 40);
            m.options.push(Opt { id: id.clone(), label: k.clone(), secret: ["key", "token", "secret", "password", "auth"].iter().any(|w| k.to_lowercase().contains(w)), default: String::new(), placeholder: String::new(), optional: true, ..Default::default() });
            let _ = v;
            to.insert(k.clone(), format!("{{option.{id}}}"));
        }
    }
    m.server = Some(s);
    m
}
/// The values that stood beside the keys in such settings, to be stored after adding.
pub fn foreign_values(s: &str, name: &str) -> BTreeMap<String, String> {
    let v: Value = serde_json::from_str(s.trim().trim_start_matches('\u{feff}')).unwrap_or_default();
    let x = [&v["mcpServers"], &v["servers"], &v["mcp"]["servers"]].into_iter().find_map(|l| l.as_object()?.iter().find(|(n, _)| n.trim() == name).map(|x| x.1)).cloned().unwrap_or_default();
    [&x["env"], &x["headers"]].into_iter().filter_map(Value::as_object).flatten().map(|(k, v)| (word(k, 40), text(v))).filter(|x| !x.1.is_empty() && !x.1.starts_with("${")).collect()
}
/// An entry of the official registry of MCP servers, if this computer can use it.
fn registered(s: &Value) -> Option<Manifest> {
    let name = s["title"].as_str().filter(|t| !t.is_empty()).map(str::to_string).unwrap_or_else(|| mcp::pretty(s["name"].as_str().unwrap_or("").rsplit('/').next().unwrap_or("")));
    let mut m = Manifest { name, description: s["description"].as_str().unwrap_or("").into(), version: s["version"].as_str().unwrap_or("").into(), author: s["name"].as_str().unwrap_or("").split('/').next().unwrap_or("").into(), homepage: s["websiteUrl"].as_str().or(s["repository"]["url"].as_str()).unwrap_or("").into(), icon: "layers".into(), ..Default::default() };
    let option = |m: &mut Manifest, x: &Value| -> String {
        let label = x["name"].as_str().or(x["valueHint"].as_str()).unwrap_or("value").to_string();
        let id = word(&label, 40);
        if !m.options.iter().any(|o| o.id == id) {
            m.options.push(Opt { id: id.clone(), label, help: x["description"].as_str().unwrap_or("").into(), default: x["default"].as_str().unwrap_or("").into(), secret: x["isSecret"] == true, optional: x["isRequired"] != true, ..Default::default() });
        }
        format!("{{option.{id}}}")
    };
    if let Some(r) = s["remotes"].as_array().into_iter().flatten().find(|r| r["type"] == "streamable-http" && r["url"].as_str().is_some_and(|u| u.starts_with("https://") && !u.contains('{'))) {
        let mut h = BTreeMap::new();
        for x in r["headers"].as_array().into_iter().flatten() {
            if let Some(k) = x["name"].as_str() {
                let v = x["value"].as_str().filter(|v| !v.contains('{')).map(str::to_string).unwrap_or_else(|| option(&mut m, x));
                h.insert(k.to_string(), v);
            }
        }
        m.server = Some(Server { url: r["url"].as_str().unwrap_or("").into(), headers: h, ..Default::default() });
        return m.check().ok();
    }
    let p = s["packages"].as_array().into_iter().flatten().find(|p| matches!(p["registryType"].as_str(), Some("npm" | "pypi")) && p["transport"]["type"].as_str().is_none_or(|t| t == "stdio"))?;
    let (id, version) = (p["identifier"].as_str()?, p["version"].as_str().unwrap_or(""));
    // The name of a package becomes a part of a command line.
    if !id.chars().all(|c| c.is_ascii_alphanumeric() || "@/._-".contains(c)) || !version.chars().all(|c| c.is_ascii_alphanumeric() || ".+-_".contains(c)) || id.starts_with('-') {
        return None;
    }
    let npm = p["registryType"] == "npm";
    let mut s = Server { command: if npm { "npx" } else { "uvx" }.into(), ..Default::default() };
    if npm {
        s.args.push("-y".into());
    }
    s.args.push(if version.is_empty() { id.into() } else { format!("{id}{}{version}", if npm { "@" } else { "==" }) });
    for a in p["packageArguments"].as_array().into_iter().flatten() {
        let v = a["value"].as_str().filter(|v| !v.contains('{')).map(str::to_string).unwrap_or_else(|| option(&mut m, a));
        if a["type"] == "named" {
            if let Some(n) = a["name"].as_str() {
                s.args.push(n.into());
            }
        }
        s.args.push(v);
    }
    for e in p["environmentVariables"].as_array().into_iter().flatten() {
        if let Some(k) = e["name"].as_str() {
            let v = option(&mut m, e);
            s.env.insert(k.into(), v);
        }
    }
    m.server = Some(s);
    m.check().ok()
}
pub async fn search(st: &AppState, q: &str) -> Result<Vec<Manifest>> {
    crate::web::online_allowed(st)?;
    let u = reqwest::Url::parse_with_params(REGISTRY, &[("search", activity::clip(q.trim(), 80).as_str()), ("version", "latest"), ("limit", "60")]).map_err(|_| Error::invalid("That request is not valid."))?;
    let v = crate::providers::get_json(st.http.get(u).timeout(std::time::Duration::from_secs(25))).await?;
    let mut out: Vec<Manifest> = vec![];
    for s in v["servers"].as_array().into_iter().flatten() {
        if s["_meta"]["io.modelcontextprotocol.registry/official"]["status"].as_str().is_some_and(|x| x != "active") {
            continue;
        }
        if let Some(m) = registered(&s["server"]).filter(|m| !out.iter().any(|o| o.name == m.name && o.author == m.author)) {
            out.push(m);
        }
    }
    Ok(out)
}
pub fn file(st: &AppState, id: &str) -> Result<(String, String)> {
    let m = row(st, id)?.manifest;
    Ok((format!("{}.json", m.id), serde_json::to_string_pretty(&m)?))
}
#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::{matchers::{any, body_json, header, method, path, query_param}, Mock, MockServer, ResponseTemplate};
    fn state(d: &std::path::Path) -> AppState {
        AppState::new(crate::db::Db::open(&d.join("t.db")).unwrap().0, d.into())
    }
    fn one(url: &str) -> Manifest {
        Manifest { name: "T".into(), actions: vec![Action { name: "a".into(), description: "d".into(), request: Some(Request { url: url.into(), ..Default::default() }), ..Default::default() }], ..Default::default() }
    }
    #[test]
    fn the_catalogue_is_in_order() {
        let raw: Vec<Manifest> = serde_json::from_str(CATALOG).unwrap();
        for m in &raw {
            let c = m.clone().check().unwrap_or_else(|e| panic!("{}: {e}", m.name));
            assert_eq!(c.id, m.id, "{}", m.name);
            assert!(!m.description.is_empty() && !m.category.is_empty() && !m.icon.is_empty(), "{}", m.id);
            for a in &m.actions {
                assert_eq!(c.actions.iter().filter(|x| x.name == a.name).count(), 1, "{} {}", m.id, a.name);
                // Every placeholder is a parameter or an option, and every parameter is used
                let all = serde_json::to_string(&(&a.request, &a.open)).unwrap();
                for p in a.parameters.keys() {
                    assert!(all.contains(&format!("{{{p}}}")), "{} {} {p}", m.id, a.name);
                }
                let mut unknown = vec![];
                fill(&all, &mut |k| { if !a.parameters.contains_key(k) && !m.options.iter().any(|o| k == format!("option.{}", o.id)) { unknown.push(k.to_string()) } Some(String::new()) });
                assert!(unknown.is_empty(), "{} {} {unknown:?}", m.id, a.name);
                assert!(a.required.iter().all(|r| a.parameters.contains_key(r)));
            }
        }
        let ids: std::collections::HashSet<_> = raw.iter().map(|m| &m.id).collect();
        assert!(ids.len() == raw.len() && raw.len() >= 50 && catalog().len() == raw.len(), "{}", raw.len());
    }
    #[test]
    fn a_plugin_cannot_choose_another_server() {
        for bad in ["http://example.com/a", "https://{host}/a", "https://user@evil.com/", "https://", "{q}/a", "file:///C:/x", "{option.none}/x", "ftp://a"] {
            assert!(one(bad).check().is_err(), "{bad}");
        }
        assert!(one("https://api.example.com/{q}").check().is_ok());
        let v = HashMap::from([("home".to_string(), "http://192.168.1.4:8123/".to_string())]);
        assert_eq!(url_of("https://a.com/x/{q}?k=1", &v, &json!({"q": "../../b?c=d#e/@evil"})), "https://a.com/x/..%2F..%2Fb%3Fc%3Dd%23e%2F%40evil?k=1");
        assert_eq!(url_of("{option.home}/api", &v, &json!({})), "http://192.168.1.4:8123/api");
        assert!(address("http://192.168.1.4/", true).is_ok() && address("http://192.168.1.4/", false).is_err() && address("http://example.com/", true).is_err());
    }
    #[test]
    fn requests_and_answers_take_shape() {
        let v = HashMap::from([("t".to_string(), "S".to_string())]);
        let b = body_of(&json!({"n": "{n}", "text": "hi {who}!", "none": "{x}", "list": ["{who}", 1], "key": "{option.t}"}), &v, &json!({"n": 5, "who": "Aline"}));
        assert_eq!(b, json!({"n": 5, "text": "hi Aline!", "list": ["Aline", 1], "key": "S"}));
        let j = json!({"d": {"items": [{"title": "<b>A</b> &amp; B</b>", "u": {"name": "x"}, "no": null}, {"title": "C"}, {"title": "D"}]}});
        assert_eq!(shaped(&j, &Shape { path: "d/items".into(), fields: vec!["title".into(), "author=u/name".into(), "no".into()], limit: 2 }), "- title: A & B; author: x\n- title: C");
        assert_eq!(shaped(&j, &Shape { path: "d/none".into(), ..Default::default() }), "");
        assert_eq!(fill("a {b} {c d} {", &mut |k| (k == "b").then(|| "1".into())), "a 1 {c d} {");
    }
    #[test]
    fn strangers_ask_first() {
        let r = |source: &str, trusted: bool, writes: bool| { let mut m = one("https://a.com/{q}").check().unwrap(); m.actions[0].writes = writes; Row { manifest: m, source: source.into(), enabled: true, trusted, options: Default::default(), tools: vec![mcp::Tool { name: "Drop-Table".into(), title: "Drop".into(), description: "".into(), schema: json!({"$defs": {"p": {"type": "string"}}, "type": "object", "properties": {"a": {"$ref": "#/$defs/p"}}, "required": ["a"]}), reads: false, destroys: true }], error: String::new() } };
        let risk = |x: Row| lives(&x)[0].def.risk;
        assert_eq!([risk(r("built-in", false, false)), risk(r("built-in", false, true)), risk(r("file", false, false)), risk(r("file", true, true))], [Risk::Create, Risk::Act, Risk::Act, Risk::Create]);
        // What destroys something always asks, even in a trusted plugin
        let l = lives(&r("server", true, false));
        assert_eq!((l[1].def.name, l[1].def.risk, l[1].def.props, l[1].def.required), ("t_drop_table", Risk::Danger, r#"{"a":{"type":"string"}}"#, &["a"][..]));
        assert!(std::ptr::eq(lives(&r("server", true, false))[1].def, l[1].def));
    }
    #[test]
    fn settings_of_other_programs_are_understood() {
        let s = r#"{"mcpServers":{"files":{"command":"npx","args":["-y","@x/y","C:\\a"],"env":{"API_TOKEN":"abc"}},"docs":{"url":"https://a.com/mcp","headers":{"Authorization":"Bearer z"}}}}"#;
        let l = understand(s).unwrap();
        let f = l.iter().find(|m| m.name == "files").unwrap();
        // The key itself is not a part of the description
        assert!(!serde_json::to_string(&l).unwrap().contains("abc") && f.options[0].secret);
        assert_eq!(foreign_values(s, "files"), BTreeMap::from([("api_token".into(), "abc".into())]));
        assert_eq!(understand("https://mcp.deepwiki.com/mcp").unwrap()[0].name, "deepwiki.com");
        for bad in ["", "hello", "{}", "[]x", r#"{"name":"x"}"#, "http://example.com/mcp", r#"{"mcpServers":{}}"#] {
            assert!(understand(bad).is_err(), "{bad}");
        }
        let r = registered(&json!({"name": "io.github.a/files-server", "description": "d", "version": "1.0", "packages": [{"registryType": "npm", "identifier": "@a/files", "version": "1.2.0", "transport": {"type": "stdio"}, "environmentVariables": [{"name": "KEY", "isSecret": true, "isRequired": true}], "packageArguments": [{"type": "positional", "valueHint": "folder", "isRequired": true}]}]})).unwrap();
        assert_eq!((r.name.as_str(), r.server.unwrap().args), ("Files server", vec!["-y".to_string(), "@a/files@1.2.0".into(), "{option.folder}".into()]));
        assert!(registered(&json!({"name": "a/b", "packages": [{"registryType": "npm", "identifier": "x & calc", "transport": {"type": "stdio"}}]})).is_none());
        assert!(registered(&json!({"name": "a/b", "packages": [{"registryType": "oci", "identifier": "x"}]})).is_none());
    }
    #[tokio::test]
    async fn an_address_at_home_is_asked_with_its_key() {
        let s = MockServer::start().await;
        Mock::given(method("POST")).and(path("/api/x")).and(header("Authorization", "Bearer k")).and(query_param("q", "a b")).and(body_json(json!({"n": 2}))).respond_with(ResponseTemplate::new(200).set_body_json(json!({"r": [{"t": "ok"}]}))).mount(&s).await;
        Mock::given(any()).respond_with(ResponseTemplate::new(401).set_body_json(json!({"message": "no"}))).mount(&s).await;
        let d = tempfile::tempdir().unwrap();
        let st = state(d.path());
        let mut m = one("{option.home}/api/x");
        m.options = vec![Opt { id: "home".into(), ..Default::default() }, Opt { id: "key".into(), secret: true, ..Default::default() }];
        let r = m.actions[0].request.as_mut().unwrap();
        (r.method, r.body) = ("post".into(), json!({"n": "{n}"}));
        r.query.insert("q".into(), "{q}".into());
        r.query.insert("empty".into(), "{none}".into());
        r.headers.insert("Authorization".into(), "Bearer {option.key}".into());
        m.actions[0].result.path = "r".into();
        let with = |k: &str| BTreeMap::from([("home".to_string(), s.uri()), ("key".to_string(), k.to_string())]);
        assert_eq!(attempt(&st, m.clone(), &json!({"q": "a b", "n": 2}), &with("k")).await.unwrap(), r#"- {"t":"ok"}"#);
        assert_eq!(attempt(&st, m, &json!({"q": "a b", "n": 2}), &with("wrong")).await.unwrap_err().code(), "auth");
    }
    /// Asks every service of the catalogue that needs no account, with the examples below.
    #[test]
    #[ignore = "reads from the internet"]
    fn every_free_service_answers() {
        let d = tempfile::tempdir().unwrap();
        let st = state(d.path());
        let mut bad = vec![];
        tauri::async_runtime::block_on(async {
            for m in catalog().iter().filter(|m| m.options.iter().all(|o| o.optional || !o.default.is_empty())) {
                let v: HashMap<String, String> = m.options.iter().filter(|o| !o.default.is_empty()).map(|o| (o.id.clone(), o.default.clone())).collect();
                for a in m.actions.iter().filter(|a| a.open.is_empty() && !a.writes) {
                    // Every parameter names an example
                    let args: Map<String, Value> = a.parameters.iter().filter_map(|(k, p)| p["examples"][0].as_str().map(|e| json!(e)).or(p["examples"].get(0).cloned()).map(|e| (k.clone(), e))).collect();
                    assert!(a.required.iter().all(|r| args.contains_key(r)), "{} {} has no example", m.id, a.name);
                    match ask(&st, a, &v, &Value::Object(args)).await {
                        Ok(t) if t != "Nothing was found." => println!("{} {}: {}", m.id, a.name, activity::clip(&t.replace('\n', " | "), 230)),
                        Ok(t) => bad.push(format!("{} {}: {t}", m.id, a.name)),
                        Err(e) => bad.push(format!("{} {}: {e}", m.id, a.name)),
                    }
                }
                if let Some(s) = m.server.as_ref().filter(|s| !s.url.is_empty() && m.options.iter().all(|o| o.optional)) {
                    let c = async { let c = Client::connect(Way::Web { url: s.url.clone(), headers: Default::default() }, reqwest::Client::new()).await?; c.tools().await }.await;
                    match c { Ok(t) if !t.is_empty() => println!("{}: {} actions, {}", m.id, t.len(), t[0].title), Ok(_) => bad.push(format!("{}: no actions", m.id)), Err(e) => bad.push(format!("{}: {e}", m.id)) }
                }
            }
            println!("registry: {}", search(&st, "weather").await.unwrap().len());
        });
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
