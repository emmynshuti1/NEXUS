//! Local AI: finding runtimes and models, recommending models for this hardware, installing and removing them.
use crate::{
    activity, chat,
    download,
    error::{Error, Result},
    hardware::Hardware,
    knowledge,
    providers::{self, ModelInfo},
    state::AppState,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};
use tokio_util::sync::CancellationToken;
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    },
};

pub const NO_WINDOW: u32 = 0x0800_0000;

/// A group of programs that Windows ends together with NEXUS, whatever the reason.
pub struct Job(HANDLE);
unsafe impl std::marker::Send for Job {}
unsafe impl std::marker::Sync for Job {}
impl Job {
    pub fn new() -> Result<Self> {
        unsafe {
            let job = Self(CreateJobObjectW(None, None)?);
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(job.0, JobObjectExtendedLimitInformation, &info as *const _ as *const _, std::mem::size_of_val(&info) as u32)?;
            Ok(job)
        }
    }
    pub fn take(&self, process: std::os::windows::io::RawHandle) -> Result<()> {
        unsafe { AssignProcessToJobObject(self.0, HANDLE(process))? };
        Ok(())
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// A runtime NEXUS started, and its children.
pub struct OwnedRuntime {
    _job: Job,
    child: std::process::Child,
}
impl OwnedRuntime {
    pub fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

pub fn spawn_owned(exe: &Path, args: &[&str], envs: &[(&str, String)]) -> Result<OwnedRuntime> {
    use std::process::{Command, Stdio};
    let child = Command::new(exe)
        .args(args)
        .envs(envs.iter().map(|(k, v)| (*k, v.as_str())))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .spawn()?;
    let job = Job::new()?;
    job.take(child.as_raw_handle())?;
    Ok(OwnedRuntime { _job: job, child })
}

pub fn ollama_exe() -> Option<PathBuf> {
    let mut c = vec![];
    if let Ok(l) = std::env::var("LOCALAPPDATA") {
        c.push(PathBuf::from(l).join("Programs\\Ollama\\ollama.exe"));
    }
    if let Ok(p) = std::env::var("ProgramFiles") {
        c.push(PathBuf::from(p).join("Ollama\\ollama.exe"));
    }
    if let Some(p) = std::env::var_os("PATH") {
        // Only absolute entries, so a planted file in the working directory is never used.
        c.extend(std::env::split_paths(&p).filter(|p| p.is_absolute()).map(|p| p.join("ollama.exe")));
    }
    c.into_iter().find(|p| p.is_file())
}

fn lmstudio_dir() -> Option<PathBuf> {
    let h = PathBuf::from(std::env::var("USERPROFILE").ok()?);
    [h.join(".lmstudio"), h.join(".cache\\lm-studio")].into_iter().find(|p| p.is_dir())
}

async fn alive(http: &reqwest::Client, url: &str) -> Option<Value> {
    let r = http.get(url).timeout(Duration::from_millis(1500)).send().await.ok()?;
    if !r.status().is_success() {
        return None;
    }
    r.json().await.ok()
}

async fn wait_for(http: &reqwest::Client, url: &str, secs: u64) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if alive(http, url).await.is_some() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    false
}

/// Starts Ollama when the user's own installation is not running. Anything already listening is left alone.
pub async fn start_ollama(app: &AppHandle, base: &str) -> Result<bool> {
    let st = app.state::<AppState>();
    let url = format!("{base}/api/version");
    if alive(&st.http, &url).await.is_some() {
        return Ok(false);
    }
    let exe = ollama_exe().ok_or_else(|| Error::provider("runtime_missing", "Ollama is not installed. You can install it from Settings, Local Models."))?;
    let host = base.trim_start_matches("http://").to_string();
    // A previous one may have crashed. Dropping it cleans up what is left.
    *st.runtime.lock().unwrap_or_else(|p| p.into_inner()) = None;
    let rt = spawn_owned(&exe, &["serve"], &[("OLLAMA_HOST", host)])?;
    *st.runtime.lock().unwrap_or_else(|p| p.into_inner()) = Some(rt);
    // The first start after a reboot can take most of a minute on a slow disk.
    if !wait_for(&st.http, &url, 75).await {
        return Err(Error::provider("unavailable", "Ollama was started but did not become ready."));
    }
    activity::info(app, "system", "model", "chip", "Local AI runtime started", "Ollama is ready.");
    Ok(true)
}

/// Adds Ollama to the known providers when it is installed, so that its models can be found.
pub fn known(st: &AppState) {
    if ollama_exe().is_some() {
        let _ = ollama_config(st);
    }
}

pub async fn ensure_running(app: &AppHandle, provider: &str) -> Result<()> {
    let st = app.state::<AppState>();
    let cfg = chat::provider_config(&st, provider)?;
    if cfg.kind == crate::engine::ID && crate::engine::installed(&st).is_empty() {
        return Err(Error::provider("runtime_missing", "There is no model on this computer yet. You can install one from Settings, Local Models."));
    }
    if cfg.kind == "ollama" && cfg.is_local() && st.cfg().auto_start_runtime {
        start_ollama(app, &cfg.base_url).await?;
    }
    Ok(())
}

/// Before a question: the program of the provider runs, and the light engine has loaded this model.
pub async fn ensure_model(app: &AppHandle, provider: &str, model: &str) -> Result<()> {
    ensure_running(app, provider).await?;
    if chat::provider_config(&app.state::<AppState>(), provider)?.kind == crate::engine::ID {
        crate::engine::start(app, model).await?;
    }
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Runtime {
    pub kind: String,
    pub name: String,
    pub installed: bool,
    pub running: bool,
    pub version: Option<String>,
    pub base_url: String,
    pub models: Vec<ModelInfo>,
}
#[derive(Debug, Serialize)]
pub struct Gguf {
    pub name: String,
    pub path: String,
    pub size: u64,
}
#[derive(Debug, Serialize)]
pub struct Discovery {
    pub runtimes: Vec<Runtime>,
    pub files: Vec<Gguf>,
}

/// Looks only at documented locations and local ports. Nothing is started unless `start` is set.
pub async fn discover(app: &AppHandle, start: bool) -> Result<Discovery> {
    let st = app.state::<AppState>();
    let http = st.http.clone();
    let configs = chat::provider_configs(&st)?;
    let base = configs.iter().find(|c| c.kind == "ollama" && c.is_local()).map_or("http://127.0.0.1:11434".to_string(), |c| c.base_url.clone());
    if start && ollama_exe().is_some() {
        if let Err(e) = start_ollama(app, &base).await {
            tracing::warn!("ollama start: {}", e.code());
        }
    }
    let mut runtimes = vec![];
    let v = alive(&http, &format!("{base}/api/version")).await;
    let models = if v.is_some() { providers::Provider::models(&providers::ollama::Ollama { base: base.clone(), http: http.clone(), local: true }).await.unwrap_or_default() } else { vec![] };
    runtimes.push(Runtime {
        kind: "ollama".into(),
        name: "Ollama".into(),
        installed: ollama_exe().is_some() || v.is_some(),
        running: v.is_some(),
        version: v.and_then(|v| v["version"].as_str().map(Into::into)),
        base_url: base,
        models,
    });
    let lm = "http://127.0.0.1:1234";
    let lv = alive(&http, &format!("{lm}/v1/models")).await;
    let models = if lv.is_some() {
        providers::Provider::models(&providers::compat::Compat { base: format!("{lm}/v1"), http: http.clone(), key: None, lmstudio: true, local: true }).await.unwrap_or_default()
    } else {
        vec![]
    };
    runtimes.push(Runtime { kind: "lmstudio".into(), name: "LM Studio".into(), installed: lmstudio_dir().is_some() || lv.is_some(), running: lv.is_some(), version: None, base_url: lm.into(), models });
    for (port, name) in [(8080, "llama.cpp server"), (8000, "vLLM server")] {
        let b = format!("http://127.0.0.1:{port}/v1");
        // Other software uses these ports, so the reply must look like a model list.
        if alive(&http, &format!("{b}/models")).await.is_some_and(|v| v["data"].is_array()) {
            let models = providers::Provider::models(&providers::compat::Compat { base: b.clone(), http: http.clone(), key: None, lmstudio: false, local: true }).await.unwrap_or_default();
            runtimes.push(Runtime { kind: "compatible".into(), name: name.into(), installed: true, running: true, version: None, base_url: b, models });
        }
    }
    let mut dirs: Vec<PathBuf> = st.cfg().model_dirs.iter().map(PathBuf::from).collect();
    dirs.extend(lmstudio_dir().map(|d| d.join("models")));
    let files = tauri::async_runtime::spawn_blocking(move || {
        let mut out = vec![];
        for d in dirs {
            knowledge::walk(&d, &CancellationToken::new(), |p, m| {
                let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                if n.to_lowercase().ends_with(".gguf") && !n.to_lowercase().contains("mmproj") && m.len() > 10_000_000 {
                    out.push(Gguf { name: n, path: knowledge::plain(p), size: m.len() });
                }
                out.len() < 200
            });
        }
        out
    })
    .await?;
    Ok(Discovery { runtimes, files })
}

pub struct Entry {
    pub id: &'static str,
    pub name: &'static str,
    pub maker: &'static str,
    pub params: &'static str,
    pub size: u64,
    pub vision: bool,
    pub tools: bool,
    pub license: &'static str,
    pub note: &'static str,
}
/// Sizes and licences were read from the Ollama registry. The size is read again before every download.
pub const CATALOG: &[Entry] = &[
    Entry { id: "gemma3:1b", name: "Gemma 3 1B", maker: "Google", params: "1B", size: 806_067_267, vision: false, tools: false, license: "Gemma Terms of Use", note: "Very small and quick. Good for short questions." },
    Entry { id: "llama3.2:3b", name: "Llama 3.2 3B", maker: "Meta", params: "3B", size: 2_019_392_628, vision: false, tools: true, license: "Llama 3.2 Community License", note: "Fast general assistant that can use desktop tools." },
    Entry { id: "phi4-mini:3.8b", name: "Phi-4 Mini", maker: "Microsoft", params: "3.8B", size: 2_491_876_363, vision: false, tools: true, license: "MIT", note: "Strong reasoning and maths for its size." },
    Entry { id: "qwen3.5:2b", name: "Qwen 3.5 2B", maker: "Alibaba", params: "2B", size: 2_683_396_637, vision: true, tools: true, license: "Apache 2.0", note: "Small multilingual model that reads images." },
    Entry { id: "ministral-3:3b", name: "Ministral 3 3B", maker: "Mistral AI", params: "3B", size: 2_953_840_294, vision: true, tools: true, license: "Apache 2.0", note: "Compact assistant with image input and tools." },
    Entry { id: "qwen3.5:4b", name: "Qwen 3.5 4B", maker: "Alibaba", params: "4B", size: 3_324_173_757, vision: true, tools: true, license: "Apache 2.0", note: "Well balanced: tools, images, code and many languages." },
    Entry { id: "gemma3:4b", name: "Gemma 3 4B", maker: "Google", params: "4B", size: 3_350_272_259, vision: true, tools: false, license: "Gemma Terms of Use", note: "Pleasant writing and image input. Cannot use desktop tools." },
    Entry { id: "gemma4:e2b", name: "Gemma 4 E2B", maker: "Google", params: "E2B", size: 4_587_156_264, vision: true, tools: true, license: "Apache 2.0", note: "Efficient newer Gemma with images and tools." },
    Entry { id: "ministral-3:8b", name: "Ministral 3 8B", maker: "Mistral AI", params: "8B", size: 6_022_236_102, vision: true, tools: true, license: "Apache 2.0", note: "Higher quality answers. Needs a capable computer." },
    Entry { id: "qwen3.5:9b", name: "Qwen 3.5 9B", maker: "Alibaba", params: "9B", size: 6_550_825_373, vision: true, tools: true, license: "Apache 2.0", note: "Strong reasoning and coding." },
    Entry { id: "gemma4:e4b", name: "Gemma 4 E4B", maker: "Google", params: "E4B", size: 6_583_656_264, vision: true, tools: true, license: "Apache 2.0", note: "High quality writing and image understanding." },
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    pub id: String,
    pub name: String,
    pub maker: String,
    pub params: String,
    pub size: u64,
    pub memory: u64,
    pub vision: bool,
    pub tools: bool,
    pub license: String,
    pub note: String,
    /// lightweight, balanced, quality
    pub tier: String,
    /// great, good, slow, no
    pub fit: String,
    pub placement: String,
    /// Rough estimate from memory bandwidth, not a measurement.
    pub tokens_per_second: u32,
    pub recommended: bool,
}

pub fn recommend(h: &Hardware) -> Vec<Recommendation> {
    const GB: f64 = 1e9;
    let vram = h.gpus.iter().map(|g| g.vram).max().unwrap_or(0) as f64;
    let ram = h.ram_total as f64;
    let mut out: Vec<Recommendation> = CATALOG
        .iter()
        .map(|e| {
            let size = e.size as f64;
            // weights, plus context and compute buffers for an 8K context
            let mem = size * 1.12 + 0.9 * GB;
            let on_gpu = vram >= mem;
            let (fit, placement) = if on_gpu {
                ("great", "Runs fully on the graphics card")
            } else if mem <= ram * 0.35 {
                ("good", "Runs on the processor")
            } else if mem <= ram * 0.60 {
                ("slow", "Runs on the processor, using much of the memory")
            } else {
                ("no", "Needs more memory than this computer has")
            };
            // Sustained figures for laptops, measured with 3B to 4B models, not data-sheet peaks.
            let bandwidth = if on_gpu { 60.0 } else { 16.0 };
            Recommendation {
                id: e.id.into(),
                name: e.name.into(),
                maker: e.maker.into(),
                params: e.params.into(),
                size: e.size,
                memory: mem as u64,
                vision: e.vision,
                tools: e.tools,
                license: e.license.into(),
                note: e.note.into(),
                tier: if size < 2.6 * GB { "lightweight" } else if size < 4.8 * GB { "balanced" } else { "quality" }.into(),
                fit: fit.into(),
                placement: placement.into(),
                tokens_per_second: ((bandwidth / (size / GB)) * 0.75).clamp(1.0, 120.0) as u32,
                recommended: false,
            }
        })
        .collect();
    let rank = |f: &str| match f { "great" => 0, "good" => 1, "slow" => 2, _ => 3 };
    for tier in ["lightweight", "balanced", "quality"] {
        // Best fit first, then models that can use tools, then the larger one.
        let best = out
            .iter()
            .enumerate()
            .filter(|(_, r)| r.tier == tier && r.fit != "no")
            .min_by_key(|(_, r)| (rank(&r.fit), !r.tools, !r.vision && tier != "lightweight", std::cmp::Reverse(r.size)))
            .map(|(i, _)| i);
        if let Some(i) = best {
            out[i].recommended = true;
        }
    }
    out
}

pub fn valid_model(name: &str) -> bool {
    !name.is_empty() && name.len() <= 150 && !name.contains("..") && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-:/".contains(c)) && name.starts_with(|c: char| c.is_ascii_alphanumeric())
}

async fn registry_size(http: &reqwest::Client, model: &str) -> Option<u64> {
    let (n, t) = model.split_once(':').unwrap_or((model, "latest"));
    let n = if n.contains('/') { n.to_string() } else { format!("library/{n}") };
    let v = alive(http, &format!("https://registry.ollama.ai/v2/{n}/manifests/{t}")).await?;
    let s: u64 = v["layers"].as_array()?.iter().filter_map(|l| l["size"].as_u64()).sum();
    (s > 0).then_some(s)
}

fn models_dir() -> PathBuf {
    std::env::var_os("OLLAMA_MODELS").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".into())).join(".ollama\\models"))
}

fn ollama_config(st: &AppState) -> Result<providers::Config> {
    if let Some(c) = chat::provider_configs(st)?.into_iter().find(|c| c.kind == "ollama" && c.is_local()) {
        return Ok(c);
    }
    let c = providers::Config { id: "ollama".into(), kind: "ollama".into(), name: "Ollama".into(), base_url: "http://127.0.0.1:11434".into() };
    st.db.lock().execute("INSERT OR IGNORE INTO providers(id,kind,name,base_url,created_at) VALUES(?1,?2,?3,?4,?5)", (&c.id, &c.kind, &c.name, &c.base_url, crate::db::now()))?;
    Ok(c)
}

pub struct Meter {
    last: Instant,
    bytes: u64,
    speed: f64,
}
impl Meter {
    pub fn new() -> Self {
        Self { last: Instant::now(), bytes: 0, speed: 0.0 }
    }
    /// Returns smoothed bytes per second about three times a second, otherwise nothing.
    pub fn tick(&mut self, done: u64) -> Option<f64> {
        let dt = self.last.elapsed().as_secs_f64();
        if dt < 0.3 {
            return None;
        }
        let now = done.saturating_sub(self.bytes) as f64 / dt;
        self.speed = if self.speed == 0.0 { now } else { self.speed * 0.7 + now * 0.3 };
        self.last = Instant::now();
        self.bytes = done;
        Some(self.speed)
    }
}

pub fn progress(app: &AppHandle, model: &str, phase: &str, done: u64, total: u64, speed: f64) {
    let eta = if speed > 1.0 && total > done { Some(((total - done) as f64 / speed) as u64) } else { None };
    let _ = app.emit("install", json!({"model": model, "phase": phase, "done": done, "total": total, "speed": speed, "eta": eta}));
}

/// Download, verify, test with a real question, then make it the active model.
pub async fn install(app: AppHandle, model: String, activate: bool) -> Result<String> {
    if !valid_model(&model) {
        return Err(Error::invalid("That is not a valid model name."));
    }
    let st = app.state::<AppState>();
    let job = format!("install-{model}");
    if st.jobs.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&job) {
        return Err(Error::invalid("That model is already being installed."));
    }
    let cancel = st.begin_job(&job);
    let task = crate::automation::add_task(&st, &format!("Install {model}"), "Model download", "system", None, "running")?;
    let _ = app.emit("changed", "tasks");
    let r = install_inner(&app, &model, activate, &cancel).await;
    st.end_job(&job);
    let status = match &r {
        Ok(_) => "completed",
        Err(Error::Cancelled) => "cancelled",
        Err(_) => "failed",
    };
    crate::automation::set_task(&st, task.id, status)?;
    let _ = app.emit("changed", "tasks");
    match &r {
        Ok(_) => {
            activity::info(&app, "nexus", "model", "chip", "Model installed", model.clone());
            crate::notify(&app, "Model ready", &format!("{model} is installed and answered a test question."));
            let _ = app.emit("changed", "models");
        }
        Err(Error::Cancelled) => activity::info(&app, "user", "model", "stop", "Model download stopped", format!("{model}. Downloaded parts are kept and will be reused.")),
        Err(e) => activity::error(&app, "nexus", "model", "Model installation failed", format!("{model}: {e}")),
    }
    let _ = app.emit("install", json!({"model": model, "phase": if r.is_ok() { "done" } else { "ended" }, "error": r.as_ref().err().map(|e| e.to_string())}));
    r
}

async fn install_inner(app: &AppHandle, model: &str, activate: bool, cancel: &CancellationToken) -> Result<String> {
    let st = app.state::<AppState>();
    progress(app, model, "preparing", 0, 0, 0.0);
    if ollama_exe().is_none() {
        install_runtime(app.clone()).await?;
    }
    let cfg = ollama_config(&st)?;
    start_ollama(app, &cfg.base_url).await?;
    let size = registry_size(&st.http, model).await.or_else(|| CATALOG.iter().find(|c| c.id == model).map(|c| c.size));
    if let Some(s) = size {
        download::require_space(&models_dir(), s)?;
    }
    let body = json!({"model": model, "stream": true});
    let url = format!("{}/api/pull", cfg.base_url);
    let r = tokio::select! { r = providers::send(|| st.http.post(&url).json(&body)) => r?, _ = cancel.cancelled() => return Err(Error::Cancelled) };
    let mut lines = providers::sse::Lines::new(r);
    let mut layers: std::collections::HashMap<String, (u64, u64)> = Default::default();
    let mut meter = Meter::new();
    let mut ok = false;
    loop {
        // Dropping the response is how Ollama is told to stop. It keeps what it has.
        let l = tokio::select! { l = lines.next() => l?, _ = cancel.cancelled() => return Err(Error::Cancelled) };
        let Some(l) = l else { break };
        let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
        if let Some(e) = v["error"].as_str() {
            let missing = e.contains("not found") || e.contains("does not exist") || e.contains("file does not exist");
            return Err(providers::http_error(if missing { 404 } else { 500 }, &json!({"error": e}).to_string()));
        }
        let s = v["status"].as_str().unwrap_or("");
        if let (Some(d), Some(t)) = (v["digest"].as_str(), v["total"].as_u64()) {
            layers.insert(d.into(), (v["completed"].as_u64().unwrap_or(0), t));
            let done = layers.values().map(|l| l.0).sum();
            let total = layers.values().map(|l| l.1).sum::<u64>().max(size.unwrap_or(0));
            if let Some(sp) = meter.tick(done) {
                progress(app, model, "downloading", done, total, sp);
            }
        } else if s.starts_with("verifying") {
            progress(app, model, "verifying", 0, 0, 0.0);
        } else if s == "success" {
            ok = true;
        }
    }
    if !ok {
        return Err(Error::provider("network", "The download was interrupted. Start it again to continue where it stopped."));
    }
    let o = providers::ollama::Ollama { base: cfg.base_url.clone(), http: st.http.clone(), local: true };
    let caps = o.caps(model).await?;
    st.model_cache.lock().unwrap_or_else(|p| p.into_inner()).insert(format!("{}/{model}", cfg.id), caps);
    progress(app, model, "testing", 0, 0, 0.0);
    let (answer, _, _) = chat::ask_with(app, &cfg.id, model, "Reply with one short friendly sentence confirming that you are working.", 200, cancel).await?;
    if activate {
        let mut s = st.cfg();
        s.default_provider = Some(cfg.id.clone());
        s.default_model = Some(model.into());
        crate::apply_settings(app, s)?;
    }
    Ok(answer)
}

pub async fn remove(app: &AppHandle, model: &str) -> Result<()> {
    if !valid_model(model) {
        return Err(Error::invalid("That is not a valid model name."));
    }
    let st = app.state::<AppState>();
    let cfg = ollama_config(&st)?;
    start_ollama(app, &cfg.base_url).await?;
    let r = st.http.delete(format!("{}/api/delete", cfg.base_url)).json(&json!({"model": model})).timeout(Duration::from_secs(60)).send().await?;
    if !r.status().is_success() {
        return Err(providers::http_error(r.status().as_u16(), &r.text().await.unwrap_or_default()));
    }
    let mut s = st.cfg();
    if s.default_model.as_deref() == Some(model) && s.default_provider.as_deref() == Some(&cfg.id) {
        s.default_model = None;
        s.default_provider = None;
        crate::apply_settings(app, s)?;
    }
    activity::info(app, "user", "model", "trash", "Model removed", model.to_string());
    let _ = app.emit("changed", "models");
    Ok(())
}

/// Registers a GGUF file with Ollama. The path must be one that discovery found.
pub async fn import(app: &AppHandle, path: &str) -> Result<String> {
    let st = app.state::<AppState>();
    let found = discover(app, true).await?.files.into_iter().find(|f| f.path == path).ok_or_else(|| Error::Denied("That file is not in a model folder.".into()))?;
    let stem = found.name.trim_end_matches(".gguf").trim_end_matches(".GGUF").to_lowercase();
    let name: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '-' }).collect();
    let name = name.trim_matches(['-', '.']).to_string();
    if !valid_model(&name) {
        return Err(Error::invalid("That file name cannot be used as a model name."));
    }
    download::require_space(&models_dir(), found.size)?;
    let cfg = ollama_config(&st)?;
    progress(app, &name, "verifying", 0, 0, 0.0);
    let p = PathBuf::from(&found.path);
    let sha = tauri::async_runtime::spawn_blocking(move || download::sha256_file(&p)).await??;
    let f = tokio::fs::File::open(&found.path).await?;
    let r = st
        .http
        .post(format!("{}/api/blobs/sha256:{sha}", cfg.base_url))
        .header("Content-Length", found.size)
        .body(reqwest::Body::wrap_stream(tokio_util::io::ReaderStream::new(f)))
        .send()
        .await?;
    if !r.status().is_success() {
        return Err(providers::http_error(r.status().as_u16(), &r.text().await.unwrap_or_default()));
    }
    let r = st.http.post(format!("{}/api/create", cfg.base_url)).json(&json!({"model": name, "files": {found.name: format!("sha256:{sha}")}, "stream": false})).send().await?;
    let status = r.status().as_u16();
    let t = r.text().await.unwrap_or_default();
    if status >= 400 || t.contains("\"error\"") {
        return Err(providers::http_error(status.max(400), &t));
    }
    activity::info(app, "user", "model", "chip", "Model file added", name.clone());
    let _ = app.emit("install", json!({"model": name, "phase": "done"}));
    let _ = app.emit("changed", "models");
    Ok(name)
}

/// Downloads Ollama's installer from its GitHub release, checks the published hash and the signature, then runs it.
pub async fn install_runtime(app: AppHandle) -> Result<()> {
    let st = app.state::<AppState>();
    let cancel = st.begin_job("install-runtime");
    let r = async {
        let rel = providers::get_json(st.http.get("https://api.github.com/repos/ollama/ollama/releases/latest").header("Accept", "application/vnd.github+json")).await?;
        let a = rel["assets"].as_array().and_then(|a| a.iter().find(|a| a["name"] == "OllamaSetup.exe")).ok_or_else(|| Error::Other("The Ollama installer was not found in its latest release.".into()))?;
        let url = a["browser_download_url"].as_str().filter(|u| u.starts_with("https://github.com/ollama/ollama/releases/download/")).ok_or_else(|| Error::Other("Unexpected download address.".into()))?;
        let sha = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).ok_or_else(|| Error::provider("integrity", "The release does not publish a checksum, so it was not downloaded."))?;
        let dest = st.data_dir.join("downloads\\OllamaSetup.exe");
        let mut m = Meter::new();
        download::fetch(&st.http, url, &dest, sha, &cancel, |d, t| {
            if let Some(s) = m.tick(d) {
                progress(&app, "runtime", "downloading", d, t, s);
            }
        })
        .await?;
        progress(&app, "runtime", "verifying", 0, 0, 0.0);
        if !signed(&dest) {
            let _ = std::fs::remove_file(&dest);
            return Err(Error::provider("integrity", "The installer is not correctly signed, so it was discarded."));
        }
        progress(&app, "runtime", "installing", 0, 0, 0.0);
        let s = tokio::process::Command::new(&dest).args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]).status().await?;
        let _ = std::fs::remove_file(&dest);
        if !s.success() || ollama_exe().is_none() {
            return Err(Error::Other("The Ollama installer did not finish.".into()));
        }
        ollama_config(&st)?;
        start_ollama(&app, "http://127.0.0.1:11434").await?;
        Ok(())
    }
    .await;
    st.end_job("install-runtime");
    match &r {
        Ok(()) => activity::info(&app, "nexus", "model", "chip", "Local AI runtime installed", "Ollama"),
        Err(Error::Cancelled) => {}
        Err(e) => activity::error(&app, "nexus", "model", "Runtime installation failed", e.to_string()),
    }
    let _ = app.emit("install", json!({"model": "runtime", "phase": if r.is_ok() { "done" } else { "ended" }, "error": r.as_ref().err().map(|e| e.to_string())}));
    r
}

/// Authenticode check: a valid chain to a trusted root and an untouched file.
pub fn signed(p: &Path) -> bool {
    use windows::{
        core::{HSTRING, PCWSTR},
        Win32::{
            Foundation::HWND,
            Security::WinTrust::{
                WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CHOICE_FILE, WTD_REVOKE_NONE,
                WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
            },
        },
    };
    let path = HSTRING::from(p.as_os_str());
    let mut file = WINTRUST_FILE_INFO { cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: PCWSTR(path.as_ptr()), ..Default::default() };
    let mut data = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_VERIFY,
        ..Default::default()
    };
    let mut id = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    unsafe {
        let r = WinVerifyTrust(HWND(-1isize as *mut _), &mut id, &mut data as *mut _ as *mut _);
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(HWND(-1isize as *mut _), &mut id, &mut data as *mut _ as *mut _);
        r == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::Gpu;
    fn hw(ram_gb: u64, vram_gb: u64) -> Hardware {
        Hardware { os: "".into(), os_build: "".into(), cpu: "".into(), arch: "".into(), cores: 4, threads: 8, ram_total: ram_gb * 1_000_000_000, ram_available: 0, ram_type: None,
            gpus: vec![Gpu { name: "g".into(), vram: vram_gb * 1_000_000_000, shared: 0 }], storage_total: 0, storage_free: 0, storage_type: None, hostname: "".into(), ip: None }
    }
    #[test]
    fn recommendations_follow_the_hardware() {
        let small = recommend(&hw(8, 0));
        assert!(small.iter().filter(|r| r.recommended).all(|r| r.fit != "no"));
        assert_eq!(small.iter().find(|r| r.id == "qwen3.5:9b").unwrap().fit, "no");
        let big = recommend(&hw(32, 12));
        assert!(big.iter().all(|r| r.fit == "great"));
        assert_eq!(big.iter().filter(|r| r.recommended).count(), 3);
        assert!(recommend(&hw(2, 0)).iter().all(|r| !r.recommended || r.fit != "no"));
    }
    #[test]
    fn model_names() {
        assert!(valid_model("gemma3:4b") && valid_model("hf.co/org/model-GGUF:Q4_K_M"));
        for n in ["", "-x", "a b", "a;b", "../x", "a\"b", "a&b"] {
            assert!(!valid_model(n), "{n}");
        }
    }
    #[test]
    fn signature_check() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.exe");
        std::fs::write(&p, b"MZ fake").unwrap();
        assert!(!signed(&p));
        if let Some(o) = ollama_exe() {
            assert!(signed(&o));
        }
    }
}
