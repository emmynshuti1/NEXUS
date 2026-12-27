//! The light engine: llama.cpp and one language model, for people who have no other program for local AI. Everything
//! together is smaller than the installer of such a program alone. It lies in the data folder of NEXUS, changes nothing
//! else on the computer, and can be removed again. Nothing is downloaded before the user asks for it.
use crate::{
    activity,
    db::now,
    download,
    error::{Error, Result},
    hardware::Hardware,
    local::{self, OwnedRuntime},
    providers::{compat::Compat, Caps, ModelInfo, Provider, Request, Session},
    state::AppState,
};
use async_trait::async_trait;
use serde::Serialize;
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};
use tokio_util::sync::CancellationToken;

/// The id and the kind of its entry among the AI providers.
pub const ID: &str = "engine";
const NAME: &str = "This computer";
const RELEASE: &str = "https://github.com/ggml-org/llama.cpp/releases/download/b13722";

struct Build {
    file: &'static str,
    size: u64,
    sha: &'static str,
}
const CPU: Build = Build { file: "llama-b13722-bin-win-cpu-x64.zip", size: 27_791_813, sha: "e0b025142983502f30f3622ba1af6ec7a1488af29b695a440662b4df37d74677" };
const GPU: Build = Build { file: "llama-b13722-bin-win-vulkan-x64.zip", size: 31_191_856, sha: "03eadf1a6bc1f74342bed0d1d02b91332917dd6b9ce863d899d167d8ce8aa264" };
const ARM: Build = Build { file: "llama-b13722-bin-win-cpu-arm64.zip", size: 15_610_672, sha: "4836a8c7dc638dd1b53d14e32a728d7259a9a1543bb1be2f82288c4247b632c1" };

pub struct Model {
    pub id: &'static str,
    pub name: &'static str,
    params: &'static str,
    url: &'static str,
    pub size: u64,
    sha: &'static str,
    note: &'static str,
}
/// Fixed files with fixed checksums, from the smallest to the largest.
pub const MODELS: &[Model] = &[
    Model { id: "qwen3.5-0.8b", name: "Qwen 3.5 0.8B", params: "0.8B", size: 532_517_120, note: "Very small and often mistaken. Only for computers with little memory.",
        url: "https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF/resolve/6ab461498e2023f6e3c1baea90a8f0fe38ab64d0/Qwen3.5-0.8B-Q4_K_M.gguf", sha: "bd258782e35f7f458f8aced1adc053e6e92e89bc735ba3be89d38a06121dc517" },
    Model { id: "qwen3.5-2b", name: "Qwen 3.5 2B", params: "2B", size: 1_280_835_840, note: "Quick answers in many languages on an ordinary laptop.",
        url: "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/f6d5376be1edb4d416d56da11e5397a961aca8ae/Qwen3.5-2B-Q4_K_M.gguf", sha: "aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223" },
    Model { id: "qwen3.5-4b", name: "Qwen 3.5 4B", params: "4B", size: 2_740_937_888, note: "Better answers and better use of actions. For computers with 16 GB of memory or a graphics card.",
        url: "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/e87f176479d0855a907a41277aca2f8ee7a09523/Qwen3.5-4B-Q4_K_M.gguf", sha: "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4" },
];
fn model(id: &str) -> Result<&'static Model> {
    MODELS.iter().find(|m| m.id == id).ok_or_else(|| Error::invalid("The light engine does not know that model."))
}

#[derive(Debug, Clone, Serialize)]
pub struct Offer {
    pub id: &'static str,
    pub name: &'static str,
    pub params: &'static str,
    pub note: &'static str,
    /// What still has to be downloaded, the engine included.
    pub size: u64,
    pub ready: bool,
    pub recommended: bool,
    /// Enough memory and enough room on the disk.
    pub fits: bool,
}

fn root(st: &AppState) -> PathBuf {
    st.data_dir.join("engine")
}
fn exe(st: &AppState) -> Option<PathBuf> {
    Some(root(st).join("bin").join("llama-server.exe")).filter(|p| p.is_file())
}
fn file(st: &AppState, m: &Model) -> PathBuf {
    root(st).join("models").join(format!("{}.gguf", m.id))
}
fn has(st: &AppState, m: &Model) -> bool {
    std::fs::metadata(file(st, m)).is_ok_and(|f| f.len() == m.size)
}
pub fn installed(st: &AppState) -> Vec<&'static Model> {
    if exe(st).is_none() { vec![] } else { MODELS.iter().filter(|m| has(st, m)).collect() }
}

/// A graphics card with memory of its own is much faster. Graphics inside the processor share its memory and gain little.
fn build(h: &Hardware) -> &'static Build {
    if h.arch == "aarch64" {
        &ARM
    } else if h.gpus.iter().any(|g| g.vram >= 3_500_000_000) {
        &GPU
    } else {
        &CPU
    }
}
/// The largest model that answers at a pleasant speed.
fn suited(h: &Hardware) -> &'static str {
    let (gb, vram) = (h.ram_total as f64 / 1e9, h.gpus.iter().map(|g| g.vram).max().unwrap_or(0));
    if gb >= 15.0 || (vram >= 3_500_000_000 && gb >= 7.0) {
        "qwen3.5-4b"
    } else if gb >= 5.5 {
        "qwen3.5-2b"
    } else {
        "qwen3.5-0.8b"
    }
}
pub fn offers(st: &AppState, h: &Hardware) -> Vec<Offer> {
    let more = if exe(st).is_some() { 0 } else { build(h).size };
    let free = download::free_space(&root(st));
    let mut v: Vec<Offer> = MODELS
        .iter()
        .map(|m| {
            let ready = exe(st).is_some() && has(st, m);
            let size = if ready { 0 } else { more + if has(st, m) { 0 } else { m.size } };
            Offer { id: m.id, name: m.name, params: m.params, note: m.note, size, ready, recommended: false, fits: ready || (size + 2_000_000_000 <= free && m.size as f64 * 1.12 + 9e8 <= h.ram_total as f64 * 0.7) }
        })
        .collect();
    // The suited one, or the next smaller one when the disk is nearly full.
    let best = MODELS.iter().position(|m| m.id == suited(h)).unwrap_or(0);
    if let Some(i) = (0..=best).rev().find(|i| v[*i].fits) {
        v[i].recommended = true;
    }
    v
}

struct Running {
    model: &'static str,
    context: u32,
    keep: String,
    layers: Option<i32>,
    port: u16,
    key: String,
    program: OwnedRuntime,
}
static RUNNING: std::sync::Mutex<Option<Running>> = std::sync::Mutex::new(None);
/// Two questions at the same moment must not start two engines.
static STARTING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
fn running() -> std::sync::MutexGuard<'static, Option<Running>> {
    RUNNING.lock().unwrap_or_else(|p| p.into_inner())
}
pub fn stop() {
    *running() = None;
}

/// Websites and other programs cannot use the engine without this word, which is new at every start.
fn secret() -> Result<String> {
    use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
    let mut b = [0u8; 24];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG).ok()? };
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}
fn rest(keep: &str) -> &'static str {
    match keep {
        "0" => "20",
        "30m" => "1800",
        "2h" => "7200",
        "-1" => "-1",
        _ => "300",
    }
}

/// Starts the engine with a model, or does nothing when it already runs with it.
pub async fn start(app: &AppHandle, id: &str) -> Result<()> {
    let st = app.state::<AppState>();
    let m = model(id)?;
    let (Some(exe), true) = (exe(&st), has(&st, m)) else { return Err(Error::provider("runtime_missing", "That model is not on this computer. You can install it from Settings, Local Models.")) };
    let c = st.cfg();
    let _one = STARTING.lock().await;
    let same = |r: &Running| r.model == m.id && r.context == c.context_tokens && r.keep == c.keep_alive && r.layers == c.gpu_layers;
    if running().as_mut().is_some_and(|r| same(r) && r.program.alive()) {
        return Ok(());
    }
    // Only one model at a time, because each of them needs a good part of the memory.
    stop();
    let port = std::net::TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port();
    let key = secret()?;
    let (p, ctx, path) = (port.to_string(), c.context_tokens.min(32_768).to_string(), file(&st, m).to_string_lossy().to_string());
    // Reading gains from every thread, writing only from the real cores.
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).to_string();
    let mut args = vec!["-m", &path, "--alias", m.id, "--host", "127.0.0.1", "--port", &p, "-c", &ctx, "-np", "1", "--jinja", "--reasoning", "off", "--no-ui", "--offline", "--cors-origins", "localhost", "--cache-ram", "512", "-tb", &threads, "--sleep-idle-seconds", rest(&c.keep_alive)];
    if c.gpu_layers == Some(0) {
        args.extend(["-ngl", "0"]);
    }
    let program = local::spawn_owned(&exe, &args, &[("LLAMA_API_KEY", key.clone())])?;
    *running() = Some(Running { model: m.id, context: c.context_tokens, keep: c.keep_alive.clone(), layers: c.gpu_layers, port, key, program });
    let end = Instant::now() + Duration::from_secs(150);
    loop {
        let ok = st.http.get(format!("http://127.0.0.1:{port}/health")).timeout(Duration::from_secs(2)).send().await.is_ok_and(|r| r.status().is_success());
        if ok {
            return Ok(());
        }
        let alive = running().as_mut().is_some_and(|r| r.program.alive());
        if !alive || Instant::now() > end {
            stop();
            return Err(Error::provider("unavailable", "The AI engine on this computer could not start. Close some programs to free memory, then try again."));
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

struct Engine {
    http: reqwest::Client,
    models: Vec<ModelInfo>,
}
pub fn provider(st: &AppState) -> Box<dyn Provider> {
    let now = running().as_ref().map(|r| r.model);
    let models = installed(st)
        .into_iter()
        .map(|m| ModelInfo {
            id: m.id.into(),
            name: m.name.into(),
            size: Some(m.size),
            params: Some(m.params.into()),
            quant: Some("Q4_K_M".into()),
            family: Some("qwen".into()),
            loaded: now == Some(m.id),
            local: true,
            caps: Caps { streaming: true, tools: true, structured: true, sampling: true, context: Some(32_768), ..Default::default() },
        })
        .collect();
    Box::new(Engine { http: st.http.clone(), models })
}
#[async_trait]
impl Provider for Engine {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(self.models.clone())
    }
    fn open(&self, r: Request) -> Result<Box<dyn Session>> {
        let (port, key) = running().as_ref().filter(|x| x.model == r.model).map(|x| (x.port, x.key.clone())).ok_or_else(|| Error::provider("unavailable", "The AI engine on this computer is not running."))?;
        Compat { base: format!("http://127.0.0.1:{port}/v1"), http: self.http.clone(), key: Some(key), lmstudio: false, local: true }.open(r)
    }
}

fn register(st: &AppState) -> Result<()> {
    // The address says only that nothing leaves this computer. The real port is new at every start.
    st.db.lock().execute("INSERT OR IGNORE INTO providers(id,kind,name,base_url,created_at) VALUES(?1,?1,?2,'http://127.0.0.1/v1',?3)", (ID, NAME, now()))?;
    Ok(())
}

fn unpack(zip: &Path, to: &Path) -> Result<()> {
    let new = to.with_extension("new");
    let _ = std::fs::remove_dir_all(&new);
    let broken = |e: zip::result::ZipError| Error::Other(format!("The engine could not be unpacked: {e}"));
    zip::ZipArchive::new(std::fs::File::open(zip)?).map_err(broken)?.extract(&new).map_err(broken)?;
    let _ = std::fs::remove_dir_all(to);
    std::fs::rename(&new, to)?;
    Ok(())
}

/// Downloads what is missing, asks the model a question, and makes it the active one. An interrupted download goes on
/// where it stopped, also after a restart: the wish is kept until it is fulfilled or withdrawn.
pub async fn install(app: AppHandle, id: String) -> Result<()> {
    let m = model(&id)?;
    let st = app.state::<AppState>();
    let job = format!("install-{id}");
    if st.jobs.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&job) {
        return Err(Error::invalid("That model is already being installed."));
    }
    let cancel = st.begin_job(&job);
    st.db.set_setting(WISH, &id)?;
    let task = crate::automation::add_task(&st, &format!("Install {}", m.name), "Model download", "system", None, "running")?;
    let _ = app.emit("changed", "tasks");
    let r = fetch(&app, m, &cancel).await;
    st.end_job(&job);
    // Without internet, or when NEXUS is closed in the middle, the wish stays, and the next start goes on with it.
    // Somebody who presses Cancel withdraws it, see `forget`.
    if !matches!(&r, Err(e) if matches!(e.code(), "network" | "timeout" | "cancelled")) {
        forget(&st);
    }
    crate::automation::set_task(&st, task.id, match &r { Ok(_) => "completed", Err(Error::Cancelled) => "cancelled", Err(_) => "failed" })?;
    let _ = app.emit("changed", "tasks");
    match &r {
        Ok(()) => {
            activity::info(&app, "nexus", "model", "chip", "Model installed", m.name);
            crate::notify(&app, "NEXUS is ready", &format!("{} is installed and answered a test question.", m.name));
            let _ = app.emit("changed", "models");
        }
        Err(Error::Cancelled) => activity::info(&app, "user", "model", "stop", "Model download stopped", format!("{}. Downloaded parts are kept and will be reused.", m.name)),
        Err(e) => activity::error(&app, "nexus", "model", "Model installation failed", format!("{}: {e}", m.name)),
    }
    let _ = app.emit("install", json!({"model": id, "phase": if r.is_ok() { "done" } else { "ended" }, "error": r.as_ref().err().map(|e| e.to_string())}));
    r
}
const WISH: &str = "setup_wish";
/// A model whose download was interrupted by closing NEXUS or by a lost connection.
pub fn wish(st: &AppState) -> Option<String> {
    st.db.get_setting(WISH).ok().flatten().filter(|w| model(w).is_ok())
}

pub fn forget(st: &AppState) {
    let _ = st.db.set_setting(WISH, "");
}

async fn fetch(app: &AppHandle, m: &'static Model, cancel: &CancellationToken) -> Result<()> {
    let st = app.state::<AppState>();
    let h = tauri::async_runtime::spawn_blocking(crate::hardware::read).await??;
    let dir = root(&st);
    std::fs::create_dir_all(dir.join("models"))?;
    let mut b = build(&h);
    let to = file(&st, m);
    let mut total = if exe(&st).is_some() { 0 } else { b.size };
    if !has(&st, m) {
        total += m.size;
    }
    let part = std::fs::metadata(download::part(&to)).map_or(0, |f| f.len());
    download::require_space(&dir, total.saturating_sub(part))?;
    let mut base = 0;
    if exe(&st).is_none() {
        engine(app, m.id, b, (0, total), cancel).await?;
        base = b.size;
    }
    if !has(&st, m) {
        let mut meter = local::Meter::new();
        let r = download::fetch(&st.http, m.url, &to, m.sha, cancel, |n, all| {
            if all > 0 && n >= all {
                local::progress(app, m.id, "verifying", 0, 0, 0.0);
            } else if let Some(s) = meter.tick(n) {
                local::progress(app, m.id, "downloading", base + n, total, s);
            }
        });
        r.await?;
    }
    register(&st)?;
    local::progress(app, m.id, "testing", 0, 0, 0.0);
    let ask = || crate::chat::ask_with(app, ID, m.id, "Reply with one short friendly sentence confirming that you are working.", 200, cancel);
    if let Err(e) = ask().await {
        // Some graphics drivers cannot run it. The processor always can.
        if matches!(e, Error::Cancelled) || std::ptr::eq(b, &CPU) || b.file == ARM.file {
            return Err(e);
        }
        tracing::warn!("the graphics card cannot run the engine: {}", e.code());
        stop();
        b = &CPU;
        engine(app, m.id, b, (0, b.size), cancel).await?;
        local::progress(app, m.id, "testing", 0, 0, 0.0);
        ask().await?;
    }
    let mut s = st.cfg();
    s.default_provider = Some(ID.into());
    s.default_model = Some(m.id.into());
    crate::apply_settings(app, s)?;
    Ok(())
}
async fn engine(app: &AppHandle, id: &str, b: &'static Build, (base, total): (u64, u64), cancel: &CancellationToken) -> Result<()> {
    let st = app.state::<AppState>();
    let dir = root(&st);
    let z = dir.join(b.file);
    let mut meter = local::Meter::new();
    local::progress(app, id, "downloading", base, total, 0.0);
    download::fetch(&st.http, &format!("{RELEASE}/{}", b.file), &z, b.sha, cancel, |n, _| {
        if let Some(s) = meter.tick(n) {
            local::progress(app, id, "downloading", base + n, total, s);
        }
    })
    .await?;
    let (from, to) = (z.clone(), dir.join("bin"));
    tauri::async_runtime::spawn_blocking(move || unpack(&from, &to)).await??;
    let _ = std::fs::remove_file(&z);
    if exe(&st).is_none() { Err(Error::Other("The engine is incomplete.".into())) } else { Ok(()) }
}

/// Makes an installed model the active one.
pub fn choose(app: &AppHandle, id: &str) -> Result<()> {
    let st = app.state::<AppState>();
    if !installed(&st).iter().any(|m| m.id == id) {
        return Err(Error::NotFound("That model is not on this computer.".into()));
    }
    register(&st)?;
    let mut s = st.cfg();
    (s.default_provider, s.default_model) = (Some(ID.into()), Some(id.into()));
    crate::apply_settings(app, s)?;
    let _ = app.emit("changed", "models");
    Ok(())
}

/// Windows lets go of files a moment after the program that used them has ended.
fn gone(remove: impl Fn() -> std::io::Result<()>) -> Result<()> {
    for _ in 0..40 {
        match remove() {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(150)),
            _ => return Ok(()),
        }
    }
    Err(Error::Other("Windows still uses a file of the engine. Try again in a moment.".into()))
}
pub fn remove(app: &AppHandle, id: &str) -> Result<()> {
    let st = app.state::<AppState>();
    let m = model(id)?;
    stop();
    gone(|| std::fs::remove_file(file(&st, m)))?;
    let _ = std::fs::remove_file(download::part(&file(&st, m)));
    let left = installed(&st);
    let mut s = st.cfg();
    if s.default_provider.as_deref() == Some(ID) && s.default_model.as_deref() == Some(id) {
        s.default_model = left.first().map(|m| m.id.to_string());
        if left.is_empty() {
            s.default_provider = None;
        }
        crate::apply_settings(app, s)?;
    }
    if left.is_empty() {
        st.db.lock().execute("DELETE FROM providers WHERE id=?1", [ID])?;
        gone(|| std::fs::remove_dir_all(root(&st)))?;
    }
    activity::info(app, "user", "model", "trash", "Model removed", m.name);
    let _ = app.emit("changed", "models");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::Gpu;
    fn hw(ram: u64, vram: u64) -> Hardware {
        Hardware { os: "".into(), os_build: "".into(), cpu: "".into(), arch: "x86_64".into(), cores: 4, threads: 8, ram_total: ram * 1_000_000_000, ram_available: 0, ram_type: None,
            gpus: vec![Gpu { name: "g".into(), vram: vram * 1_000_000_000, shared: 0 }], storage_total: 0, storage_free: 0, storage_type: None, hostname: "".into(), ip: None }
    }
    #[test]
    fn the_model_fits_the_computer() {
        assert_eq!([suited(&hw(4, 0)), suited(&hw(8, 0)), suited(&hw(8, 6)), suited(&hw(16, 0))], ["qwen3.5-0.8b", "qwen3.5-2b", "qwen3.5-4b", "qwen3.5-4b"]);
        assert!(build(&hw(8, 0)).file.contains("cpu-x64") && build(&hw(16, 8)).file.contains("vulkan"));
        assert!(build(&Hardware { arch: "aarch64".into(), ..hw(16, 8) }).file.contains("arm64"));
        let d = tempfile::tempdir().unwrap();
        let st = AppState::new(crate::db::Db::open(&d.path().join("t.db")).unwrap().0, d.path().into());
        let v = offers(&st, &hw(8, 0));
        assert_eq!(v.iter().filter(|o| o.recommended).count(), 1);
        assert!(v.iter().all(|o| !o.ready && o.size > CPU.size) && installed(&st).is_empty() && wish(&st).is_none());
        st.db.set_setting(WISH, "../x").unwrap();
        assert!(wish(&st).is_none());
    }
    #[test]
    fn files_come_from_fixed_places() {
        for m in MODELS {
            assert!(m.url.starts_with("https://huggingface.co/") && m.sha.len() == 64 && !m.url.contains("/main/"), "{}", m.id);
        }
        assert_ne!(secret().unwrap(), secret().unwrap());
    }
}
