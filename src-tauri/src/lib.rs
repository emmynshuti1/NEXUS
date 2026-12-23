mod activity;
mod automation;
mod chat;
mod conversations;
mod credentials;
mod db;
mod documents;
mod download;
mod error;
mod hardware;
mod knowledge;
mod local;
mod logging;
mod monitor;
mod providers;
mod settings;
mod state;
mod tools;
mod updates;
mod voice;

use error::{Error, Result};
use serde::Serialize;
use serde_json::{json, Value};
use settings::Settings;
use state::AppState;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{atomic::Ordering, Mutex},
};
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, DragDropEvent, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_dialog::DialogExt;

/// Files the user picked, waiting to be sent. The interface only ever sees their number, name and size.
#[derive(Default)]
struct Stash(Mutex<HashMap<u64, conversations::Attachment>>);

type R<T> = std::result::Result<T, Error>;

pub fn notify(app: &AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    if !app.state::<AppState>().cfg().notifications {
        return;
    }
    if let Err(e) = app.notification().builder().title(title).body(activity::clip(body, 200)).show() {
        tracing::warn!("notification failed: {e}");
    }
}

pub fn apply_settings(app: &AppHandle, new: Settings) -> Result<Settings> {
    let st = app.state::<AppState>();
    let new = new.sanitize();
    let old = st.cfg();
    if new.autostart != old.autostart || new.start_minimized != old.start_minimized {
        set_autostart(new.autostart, new.start_minimized)?;
    }
    if new.shortcuts.get("quickAssistant") != old.shortcuts.get("quickAssistant") {
        register_shortcut(app, new.shortcuts.get("quickAssistant").map(String::as_str).unwrap_or(""))?;
    }
    new.save(&st.db)?;
    *st.settings.write().unwrap_or_else(|p| p.into_inner()) = new.clone();
    app.emit("settings", &new)?;
    Ok(new)
}

/// A value name of its own, so another application called NEXUS keeps its entry.
fn set_autostart(on: bool, minimized: bool) -> Result<()> {
    let (k, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")?;
    const NAME: &str = "NEXUS Command Center";
    if on {
        let exe = std::env::current_exe()?;
        k.set_value(NAME, &format!("\"{}\"{}", exe.display(), if minimized { " --minimized" } else { "" }))?;
    } else if k.get_raw_value(NAME).is_ok() {
        k.delete_value(NAME)?;
    }
    Ok(())
}

fn register_shortcut(app: &AppHandle, keys: &str) -> Result<()> {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
    let g = app.global_shortcut();
    let _ = g.unregister_all();
    if keys.trim().is_empty() {
        return Ok(());
    }
    g.on_shortcut(keys, |app, _, e| {
        if e.state == ShortcutState::Pressed {
            toggle_quick(app);
        }
    })
    .map_err(|_| Error::invalid(format!("{keys} cannot be used. Another application may already have it.")))
}

fn browser_args(gpu: bool) -> String {
    // The first part repeats the defaults that setting any argument would otherwise drop.
    let mut a = String::from("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required");
    if !gpu {
        a += " --disable-gpu";
    }
    a
}

fn toggle_quick(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("quick") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            let _ = w.center();
            let _ = w.show();
            let _ = w.set_focus();
            let _ = w.emit("quick-shown", ());
        }
        return;
    }
    let app = app.clone();
    // Windows must be created off the event-loop callback, otherwise WebView2 deadlocks.
    tauri::async_runtime::spawn(async move {
        let st = app.state::<AppState>();
        let gpu = st.cfg().hardware_acceleration;
        let r = WebviewWindowBuilder::new(&app, "quick", WebviewUrl::App("index.html?view=quick".into()))
            .title("NEXUS")
            .inner_size(680.0, 440.0)
            .min_inner_size(480.0, 300.0)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .center()
            // Same folder and arguments as the main window, so both share one browser process.
            .data_directory(st.data_dir.join("webview"))
            .additional_browser_args(&browser_args(gpu))
            .build();
        if let Err(e) = r {
            tracing::error!("quick window: {e}");
        }
    });
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
    update_visibility(app);
}

fn update_visibility(app: &AppHandle) {
    let vis = |l: &str| app.get_webview_window(l).is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false));
    let now = vis("main") || vis("quick");
    if app.state::<AppState>().visible.swap(now, Ordering::Relaxed) != now {
        let _ = app.emit("visible", now);
    }
}

#[derive(Serialize, serde::Deserialize)]
struct Placement {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    max: bool,
}
fn save_placement(w: &WebviewWindow) {
    let st = w.app_handle().state::<AppState>();
    let (Ok(p), Ok(s), Ok(max), Ok(min)) = (w.outer_position(), w.inner_size(), w.is_maximized(), w.is_minimized()) else { return };
    if min || s.width < 200 {
        return;
    }
    let mut v = Placement { x: p.x, y: p.y, w: s.width, h: s.height, max };
    if max {
        // keep the normal rectangle for when the window is restored
        if let Some(o) = st.db.get_setting("window").ok().flatten().and_then(|s| serde_json::from_str::<Placement>(&s).ok()) {
            v = Placement { max, ..o };
        }
    }
    let _ = st.db.set_setting("window", &serde_json::to_string(&v).unwrap_or_default());
}
fn restore_placement(w: &WebviewWindow) {
    let st = w.app_handle().state::<AppState>();
    let saved = st.db.get_setting("window").ok().flatten().and_then(|s| serde_json::from_str::<Placement>(&s).ok());
    let mons = w.available_monitors().unwrap_or_default();
    if let Some(p) = saved {
        // The monitor may be gone. Restore only if the title area would still be reachable.
        let on = mons.iter().any(|m| {
            let (a, s) = (m.position(), m.size());
            p.x + 100 >= a.x && p.x + 100 < a.x + s.width as i32 && p.y + 10 >= a.y && p.y + 40 < a.y + s.height as i32
        });
        if on {
            let _ = w.set_size(PhysicalSize::new(p.w, p.h));
            let _ = w.set_position(PhysicalPosition::new(p.x, p.y));
        }
        if p.max {
            let _ = w.maximize();
        }
        if on || p.max {
            return;
        }
    }
    if let Ok(Some(m)) = w.primary_monitor() {
        let (f, a) = (m.scale_factor(), m.work_area());
        let (aw, ah) = (f64::from(a.size.width) / f, f64::from(a.size.height) / f);
        if aw < 1700.0 || ah < 960.0 {
            let _ = w.set_size(LogicalSize::new((aw * 0.94).min(1678.0), (ah * 0.94).min(937.0)));
            let _ = w.center();
            if aw < 1500.0 {
                let _ = w.maximize();
            }
        }
    }
}

// ---------------------------------------------------------------- commands

#[tauri::command]
fn ready(app: AppHandle, window: WebviewWindow) {
    let hidden = window.label() == "main" && std::env::args().any(|a| a == "--minimized");
    if !hidden {
        let _ = window.show();
        let _ = window.set_focus();
    }
    update_visibility(&app);
}
#[tauri::command]
fn window_action(app: AppHandle, window: WebviewWindow, action: String) -> R<()> {
    match action.as_str() {
        "minimize" => window.minimize()?,
        "maximize" => {
            if window.is_maximized()? { window.unmaximize()? } else { window.maximize()? }
        }
        "close" => window.close()?,
        "hide" => window.hide()?,
        "main" => show_main(&app),
        "quick" => toggle_quick(&app),
        "quit" => app.exit(0),
        _ => return Err(Error::invalid("Unknown window action.")),
    }
    update_visibility(&app);
    Ok(())
}
#[tauri::command]
fn app_info() -> Value {
    json!({"version": env!("CARGO_PKG_VERSION"), "repo": format!("https://github.com/{}", updates::REPO)})
}
#[tauri::command]
fn settings_get(st: State<AppState>) -> Settings {
    st.cfg()
}
#[tauri::command]
fn settings_set(app: AppHandle, patch: Value) -> R<Settings> {
    let mut v = serde_json::to_value(app.state::<AppState>().cfg())?;
    let (Some(o), Some(p)) = (v.as_object_mut(), patch.as_object()) else { return Err(Error::invalid("Invalid settings.")) };
    for (k, x) in p {
        if !o.contains_key(k) {
            return Err(Error::invalid(format!("Unknown setting: {k}")));
        }
        o.insert(k.clone(), x.clone());
    }
    apply_settings(&app, serde_json::from_value(v)?)
}
#[tauri::command]
fn metrics_now(st: State<AppState>) -> Vec<monitor::Snapshot> {
    st.recent.read().unwrap_or_else(|p| p.into_inner()).iter().cloned().collect()
}
#[tauri::command]
fn metrics_history(st: State<AppState>, minutes: i64, buckets: i64) -> R<Vec<monitor::Point>> {
    monitor::history(&st, minutes, buckets)
}
#[tauri::command]
async fn hardware_info() -> R<hardware::Hardware> {
    tauri::async_runtime::spawn_blocking(hardware::read).await?
}
#[tauri::command]
async fn processes() -> R<Vec<monitor::Proc>> {
    tauri::async_runtime::spawn_blocking(monitor::processes).await?
}
#[tauri::command]
async fn volumes() -> R<Vec<monitor::Volume>> {
    Ok(tauri::async_runtime::spawn_blocking(monitor::volumes).await?)
}
#[tauri::command]
fn system_check(app: AppHandle) {
    monitor::system_check(&app, "nexus");
}
#[tauri::command]
fn activity_list(st: State<AppState>, query: activity::Query) -> R<Vec<activity::Event>> {
    activity::list(&st, &query)
}
#[tauri::command]
fn activity_clear(app: AppHandle, st: State<AppState>) -> R<()> {
    st.db.lock().execute("DELETE FROM activity", [])?;
    app.emit("changed", "activity")?;
    Ok(())
}

async fn save_dialog(app: &AppHandle, name: &str, kind: (&str, &[&str])) -> R<Option<PathBuf>> {
    let (d, name, k, e) = (app.dialog().clone(), name.to_string(), kind.0.to_string(), kind.1.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let p = tauri::async_runtime::spawn_blocking(move || {
        let e: Vec<&str> = e.iter().map(String::as_str).collect();
        d.file().set_file_name(name).add_filter(k, &e).blocking_save_file()
    })
    .await?;
    p.map(|p| p.into_path().map_err(|e| Error::Other(e.to_string()))).transpose()
}

#[tauri::command]
async fn activity_export(app: AppHandle, format: String, query: activity::Query) -> R<bool> {
    let st = app.state::<AppState>();
    let ev = activity::list(&st, &activity::Query { limit: Some(5000), ..query })?;
    let (body, kind): (String, (&str, &[&str])) =
        if format == "json" { (serde_json::to_string_pretty(&ev)?, ("JSON", &["json"])) } else { ("\u{feff}".to_string() + &activity::to_csv(&ev), ("CSV", &["csv"])) };
    let Some(p) = save_dialog(&app, &format!("nexus-activity.{}", kind.1[0]), kind).await? else { return Ok(false) };
    std::fs::write(p, body)?;
    Ok(true)
}
#[tauri::command]
fn conversations_list(st: State<AppState>, search: Option<String>) -> R<Vec<conversations::Conversation>> {
    conversations::list(&st, search.as_deref())
}
#[tauri::command]
fn conversation_update(app: AppHandle, id: i64, patch: conversations::Patch) -> R<conversations::Conversation> {
    let c = conversations::update(&app.state::<AppState>(), id, &patch)?;
    app.emit("changed", "conversations")?;
    Ok(c)
}
#[tauri::command]
fn conversation_delete(app: AppHandle, id: i64) -> R<()> {
    let st = app.state::<AppState>();
    st.cancel_job(&format!("chat-{id}"));
    conversations::delete(&st, id)?;
    app.emit("changed", "conversations")?;
    Ok(())
}
#[tauri::command]
fn conversation_clear(app: AppHandle, id: i64) -> R<()> {
    let st = app.state::<AppState>();
    st.cancel_job(&format!("chat-{id}"));
    conversations::clear(&st, id)?;
    app.emit("changed", "conversations")?;
    Ok(())
}
#[tauri::command]
fn conversation_branch(app: AppHandle, message: i64) -> R<conversations::Conversation> {
    let c = conversations::branch(&app.state::<AppState>(), message)?;
    app.emit("changed", "conversations")?;
    Ok(c)
}
#[tauri::command]
async fn conversation_export(app: AppHandle, id: i64) -> R<bool> {
    let st = app.state::<AppState>();
    let body = conversations::markdown(&st, id)?;
    let name = tools::safe_name(&format!("{}.md", conversations::get(&st, id)?.title)).unwrap_or_else(|_| "conversation.md".into());
    let Some(p) = save_dialog(&app, &name, ("Markdown", &["md"])).await? else { return Ok(false) };
    std::fs::write(p, body)?;
    Ok(true)
}
/// Attachments go to the interface without their contents.
#[tauri::command]
fn messages_list(st: State<AppState>, conversation: i64, before: Option<i64>, limit: u32) -> R<Vec<conversations::Message>> {
    let mut m = conversations::messages(&st, conversation, before, limit.min(200))?;
    m.iter_mut().flat_map(|m| m.attachments.iter_mut()).for_each(|a| a.text = None);
    Ok(m)
}
#[tauri::command]
fn chat_stats(st: State<AppState>, provider: Option<String>) -> R<conversations::Stats> {
    conversations::stats(&st, provider.as_deref())
}

fn stash(app: &AppHandle, paths: Vec<PathBuf>) -> Vec<Value> {
    let st = app.state::<AppState>();
    let s = app.state::<Stash>();
    paths
        .into_iter()
        .take(10)
        .map(|p| match documents::attach(&p) {
            Ok(a) => {
                let id = st.id();
                let v = json!({"id": id, "name": a.name, "kind": a.kind, "size": a.size, "truncated": a.truncated});
                s.0.lock().unwrap_or_else(|p| p.into_inner()).insert(id, a);
                v
            }
            Err(e) => json!({"name": p.file_name().map(|n| n.to_string_lossy().to_string()), "error": e.to_string()}),
        })
        .collect()
}
#[tauri::command]
async fn attachments_pick(app: AppHandle) -> R<Vec<Value>> {
    let d = app.dialog().clone();
    let files = tauri::async_runtime::spawn_blocking(move || d.file().blocking_pick_files()).await?.unwrap_or_default();
    let paths = files.into_iter().filter_map(|f| f.into_path().ok()).collect();
    let a = app.clone();
    Ok(tauri::async_runtime::spawn_blocking(move || stash(&a, paths)).await?)
}
#[tauri::command]
fn attachment_drop(s: State<Stash>, id: u64) {
    s.0.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
}
#[tauri::command]
fn chat_send(app: AppHandle, args: chat::Send) -> R<chat::Started> {
    let files: Vec<_> = {
        let s = app.state::<Stash>();
        let g = s.0.lock().unwrap_or_else(|p| p.into_inner());
        args.attachments.iter().filter_map(|i| g.get(i).cloned()).collect()
    };
    let ids = args.attachments.clone();
    let r = chat::send(&app, args, files)?;
    let s = app.state::<Stash>();
    let mut g = s.0.lock().unwrap_or_else(|p| p.into_inner());
    ids.iter().for_each(|i| {
        g.remove(i);
    });
    Ok(r)
}
#[tauri::command]
fn chat_cancel(st: State<AppState>, conversation: i64) -> bool {
    st.cancel_job(&format!("chat-{conversation}"))
}
#[tauri::command]
fn chat_regenerate(app: AppHandle, message: i64, provider: Option<String>, model: Option<String>) -> R<chat::Started> {
    chat::regenerate(&app, message, provider, model)
}
#[tauri::command]
fn chat_edit(app: AppHandle, message: i64, text: String) -> R<chat::Started> {
    chat::edit(&app, message, text)
}
#[tauri::command]
async fn chat_compare(app: AppHandle, prompt: String, provider: String, model: String) -> R<Value> {
    if prompt.trim().is_empty() || prompt.len() > 20_000 {
        return Err(Error::invalid("Write a prompt of up to 20,000 characters."));
    }
    let st = app.state::<AppState>();
    let job = format!("compare-{}", st.id());
    let c = st.begin_job(&job);
    let r = chat::ask_with(&app, &provider, &model, prompt.trim(), 2048, &c).await;
    st.end_job(&job);
    let (text, rep, ms) = r?;
    Ok(json!({"text": text, "ms": ms as u64, "tokens": rep.tokens_out}))
}
#[tauri::command]
fn approval_answer(st: State<AppState>, id: u64, allow: bool) {
    if let Some(tx) = st.approvals.lock().unwrap_or_else(|p| p.into_inner()).remove(&id) {
        let _ = tx.send(allow);
    }
}
#[tauri::command]
fn tools_list(st: State<AppState>) -> Vec<Value> {
    let c = st.cfg();
    tools::TOOLS
        .iter()
        .map(|d| {
            let p = match tools::permission(d, c.tool_permissions.get(d.name).map(String::as_str), false) {
                tools::Permission::Allow => "allow",
                tools::Permission::Ask => "ask",
                tools::Permission::Deny => "deny",
            };
            json!({"name": d.name, "title": d.title, "description": d.description, "risk": d.risk, "permission": p})
        })
        .collect()
}

// providers
#[tauri::command]
fn providers_list(st: State<AppState>) -> R<Vec<Value>> {
    chat::provider_configs(&st)?
        .into_iter()
        .map(|c| {
            let k = credentials::get(&c.id)?;
            Ok(json!({"id": c.id, "kind": c.kind, "name": c.name, "baseUrl": c.base_url, "local": c.is_local(), "needsKey": providers::needs_key(&c.kind), "key": k.as_deref().map(credentials::hint)}))
        })
        .collect()
}
#[tauri::command]
fn provider_kinds() -> Vec<Value> {
    providers::KINDS.iter().map(|k| json!({"kind": k.0, "name": k.1, "baseUrl": k.2, "needsKey": providers::needs_key(k.0)})).collect()
}
#[tauri::command]
fn provider_save(app: AppHandle, mut config: providers::Config, key: Option<String>) -> R<String> {
    config.validate()?;
    let st = app.state::<AppState>();
    if config.id.is_empty() {
        config.id = format!("{}-{}", config.kind, db::now());
    } else if chat::provider_config(&st, &config.id)?.base_url != config.base_url && key.is_none() {
        // A stored key must not follow an edited address to a different server.
        credentials::delete(&config.id)?;
    }
    if let Some(k) = key.filter(|k| !k.trim().is_empty()) {
        credentials::set(&config.id, &k)?;
    }
    st.db.lock().execute(
        "INSERT INTO providers(id,kind,name,base_url,created_at) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(id) DO UPDATE SET name=excluded.name, base_url=excluded.base_url",
        (&config.id, &config.kind, &config.name, &config.base_url, db::now()),
    )?;
    st.model_cache.lock().unwrap_or_else(|p| p.into_inner()).clear();
    app.emit("changed", "models")?;
    Ok(config.id)
}
#[tauri::command]
fn provider_delete(app: AppHandle, id: String, only_key: bool) -> R<()> {
    let st = app.state::<AppState>();
    credentials::delete(&id)?;
    if !only_key {
        st.db.lock().execute("DELETE FROM providers WHERE id=?1", [&id])?;
        let mut s = st.cfg();
        if s.default_provider.as_deref() == Some(&id) {
            (s.default_provider, s.default_model) = (None, None);
            apply_settings(&app, s)?;
        }
    }
    app.emit("changed", "models")?;
    Ok(())
}
#[tauri::command]
async fn provider_models(app: AppHandle, id: String) -> R<Vec<providers::ModelInfo>> {
    let st = app.state::<AppState>();
    let r = async {
        local::ensure_running(&app, &id).await?;
        let (cfg, p) = chat::connect(&st, &id)?;
        Ok::<_, Error>((cfg, p.models().await?))
    }
    .await;
    let (cfg, m) = r?;
    chat::cache_caps(&st, &cfg.id, &m);
    chat::record_health(&st, &cfg.id, true);
    Ok(m)
}
#[tauri::command]
async fn ai_status(app: AppHandle, provider: Option<String>, model: Option<String>) -> R<Value> {
    let st = app.state::<AppState>();
    let s = st.cfg();
    let (Some(p), Some(m)) = (provider.or(s.default_provider), model.or(s.default_model)) else { return Ok(json!({"state": "none"})) };
    let Ok(cfg) = chat::provider_config(&st, &p) else { return Ok(json!({"state": "none"})) };
    let caps = st.model_cache.lock().unwrap_or_else(|p| p.into_inner()).get(&format!("{p}/{m}")).cloned();
    let last: Option<bool> = {
        use rusqlite::OptionalExtension;
        st.db.lock().query_row("SELECT ok FROM health WHERE provider=?1 ORDER BY ts DESC LIMIT 1", [&p], |r| r.get(0)).optional()?
    };
    let blocked = s.local_only && !cfg.is_local();
    let state = if blocked { "blocked" } else { match last { Some(true) => "online", Some(false) => "offline", None => "unknown" } };
    Ok(json!({"state": state, "provider": p, "providerName": cfg.name, "kind": cfg.kind, "model": m, "local": cfg.is_local(), "caps": caps, "contextTokens": s.context_tokens}))
}

// local models
#[tauri::command]
async fn local_discover(app: AppHandle, start: bool) -> R<local::Discovery> {
    local::discover(&app, start).await
}
#[tauri::command]
async fn local_recommend() -> R<Value> {
    let h = tauri::async_runtime::spawn_blocking(hardware::read).await??;
    Ok(json!({"models": local::recommend(&h), "hardware": h}))
}
#[tauri::command]
async fn local_install(app: AppHandle, model: String, activate: bool) -> R<String> {
    local::install(app, model, activate).await
}
#[tauri::command]
async fn local_remove(app: AppHandle, model: String) -> R<()> {
    local::remove(&app, &model).await
}
#[tauri::command]
async fn local_import(app: AppHandle, path: String) -> R<String> {
    local::import(&app, &path).await
}
#[tauri::command]
async fn runtime_install(app: AppHandle) -> R<()> {
    local::install_runtime(app).await
}
#[tauri::command]
fn job_cancel(st: State<AppState>, name: String) -> bool {
    st.cancel_job(&name)
}

// tasks, notes, workflows
#[tauri::command]
fn tasks_list(st: State<AppState>, from: Option<i64>, to: Option<i64>) -> R<Vec<automation::Task>> {
    automation::tasks(&st, from, to)
}
#[tauri::command]
fn task_add(app: AppHandle, title: String, detail: String, due: Option<i64>) -> R<automation::Task> {
    let t = automation::add_task(&app.state::<AppState>(), &title, &detail, "user", due, "pending")?;
    activity::info(&app, "user", "task", "play", "Task created", t.title.clone());
    app.emit("changed", "tasks")?;
    Ok(t)
}
#[tauri::command]
fn task_set(app: AppHandle, id: i64, status: String) -> R<automation::Task> {
    automation::update_task(&app, id, &status)
}
#[tauri::command]
fn reminders_list(st: State<AppState>) -> R<Vec<automation::Reminder>> {
    automation::reminders(&st)
}
#[tauri::command]
fn reminder_add(app: AppHandle, text: String, due: i64, repeat: String) -> R<i64> {
    let id = automation::add_reminder(&app.state::<AppState>(), &text, due, &repeat)?;
    app.emit("changed", "reminders")?;
    Ok(id)
}
#[tauri::command]
fn items_list(st: State<AppState>, kind: String) -> R<Vec<automation::Item>> {
    automation::items(&st, &kind)
}
#[tauri::command]
fn item_save(app: AppHandle, kind: String, item: automation::Item) -> R<i64> {
    let id = automation::save_item(&app.state::<AppState>(), &kind, &item)?;
    app.emit("changed", &kind)?;
    Ok(id)
}
#[tauri::command]
fn item_delete(app: AppHandle, kind: String, id: i64) -> R<()> {
    automation::delete_item(&app.state::<AppState>(), &kind, id)?;
    app.emit("changed", &kind)?;
    Ok(())
}
#[tauri::command]
fn workflows_list(st: State<AppState>) -> R<Vec<automation::Workflow>> {
    automation::workflows(&st)
}
#[tauri::command]
fn workflow_save(app: AppHandle, workflow: automation::Workflow) -> R<i64> {
    let id = automation::save_workflow(&app.state::<AppState>(), &workflow)?;
    app.emit("changed", "workflows")?;
    Ok(id)
}
#[tauri::command]
async fn workflow_run(app: AppHandle, id: i64) -> R<String> {
    automation::run_workflow(app, id).await
}
#[tauri::command]
async fn apps_list() -> R<Vec<String>> {
    let mut a: Vec<String> = tauri::async_runtime::spawn_blocking(tools::installed_apps).await?.into_iter().map(|a| a.0).collect();
    a.sort_by_key(|a| a.to_lowercase());
    a.dedup();
    Ok(a)
}

// knowledge
#[tauri::command]
fn folders_list(st: State<AppState>) -> R<Vec<knowledge::Folder>> {
    knowledge::folders(&st)
}
async fn pick_folder(app: &AppHandle) -> R<Option<PathBuf>> {
    let d = app.dialog().clone();
    let p = tauri::async_runtime::spawn_blocking(move || d.file().blocking_pick_folder()).await?;
    Ok(p.and_then(|p| p.into_path().ok()))
}
#[tauri::command]
async fn folder_add(app: AppHandle) -> R<bool> {
    let Some(p) = pick_folder(&app).await? else { return Ok(false) };
    knowledge::add(&app.state::<AppState>(), &p)?;
    activity::info(&app, "user", "info", "folder", "Folder authorised", "NEXUS may read documents in it.");
    app.emit("changed", "folders")?;
    index(app).await?;
    Ok(true)
}
#[tauri::command]
fn folder_remove(app: AppHandle, id: i64) -> R<()> {
    knowledge::remove(&app.state::<AppState>(), id)?;
    app.emit("changed", "folders")?;
    Ok(())
}
#[tauri::command]
async fn index(app: AppHandle) -> R<Value> {
    let c = app.state::<AppState>().begin_job("index");
    let a = app.clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        knowledge::index(&a.state::<AppState>(), &c, |n| {
            if n % 10 == 0 {
                let _ = a.emit("indexing", n);
            }
        })
    })
    .await?;
    app.state::<AppState>().end_job("index");
    app.emit("changed", "folders")?;
    let (n, bad) = r?;
    Ok(json!({"documents": n, "unreadable": bad}))
}
#[tauri::command]
fn knowledge_search(st: State<AppState>, text: String) -> R<Vec<knowledge::Hit>> {
    knowledge::search(&st, &text, 20)
}
#[tauri::command]
fn document_open(st: State<AppState>, path: String) -> R<String> {
    tools::open_file(&st, &path)
}
#[tauri::command]
async fn model_dir_add(app: AppHandle) -> R<bool> {
    let Some(p) = pick_folder(&app).await? else { return Ok(false) };
    let mut s = app.state::<AppState>().cfg();
    let p = knowledge::plain(&p);
    if !s.model_dirs.contains(&p) {
        s.model_dirs.push(p);
    }
    apply_settings(&app, s)?;
    Ok(true)
}

// voice
#[tauri::command]
fn voice_status(st: State<AppState>) -> voice::Status {
    voice::status(&st)
}
#[tauri::command]
async fn voice_install(app: AppHandle) -> R<()> {
    voice::install(app).await
}
#[tauri::command]
async fn voice_transcribe(app: AppHandle, request: tauri::ipc::Request<'_>) -> R<String> {
    let tauri::ipc::InvokeBody::Raw(b) = request.body() else { return Err(Error::invalid("Expected audio.")) };
    voice::transcribe(&app, b.clone()).await
}

// data
#[tauri::command]
async fn data_backup(app: AppHandle) -> R<bool> {
    let name = format!("nexus-backup-{}.db", chrono::Local::now().format("%Y-%m-%d"));
    let Some(p) = save_dialog(&app, &name, ("NEXUS backup", &["db"])).await? else { return Ok(false) };
    app.state::<AppState>().db.backup_to(&p)?;
    activity::info(&app, "user", "info", "download", "Backup created", "API keys are not included.");
    Ok(true)
}
#[tauri::command]
async fn data_restore(app: AppHandle) -> R<bool> {
    let d = app.dialog().clone();
    let p = tauri::async_runtime::spawn_blocking(move || d.file().add_filter("NEXUS backup", &["db"]).blocking_pick_file()).await?;
    let Some(p) = p.and_then(|p| p.into_path().ok()) else { return Ok(false) };
    let st = app.state::<AppState>();
    st.db.restore_from(&p)?;
    let s = Settings::load(&st.db);
    *st.settings.write().unwrap_or_else(|p| p.into_inner()) = s.clone();
    app.emit("settings", &s)?;
    for w in ["conversations", "tasks", "notes", "models", "activity", "workflows", "reminders", "folders"] {
        app.emit("changed", w)?;
    }
    activity::info(&app, "user", "info", "refresh", "Backup restored", "");
    Ok(true)
}
#[tauri::command]
async fn data_export(app: AppHandle) -> R<bool> {
    let st = app.state::<AppState>();
    let mut conv = vec![];
    for c in conversations::list(&st, None)? {
        let m = conversations::messages(&st, c.id, None, 100_000)?;
        conv.push(json!({"conversation": c, "messages": m}));
    }
    let v = json!({
        "application": "NEXUS", "version": env!("CARGO_PKG_VERSION"), "exportedAt": chrono::Local::now().to_rfc3339(),
        "conversations": conv, "tasks": automation::tasks(&st, None, None)?, "reminders": automation::reminders(&st)?,
        "notes": automation::items(&st, "notes")?, "prompts": automation::items(&st, "prompts")?, "memories": automation::items(&st, "memories")?,
        "workflows": automation::workflows(&st)?, "settings": st.cfg(),
    });
    let Some(p) = save_dialog(&app, "nexus-export.json", ("JSON", &["json"])).await? else { return Ok(false) };
    std::fs::write(p, serde_json::to_string_pretty(&v)?)?;
    Ok(true)
}
#[tauri::command]
fn data_clear(app: AppHandle, kinds: Vec<String>) -> R<()> {
    let st = app.state::<AppState>();
    for k in &kinds {
        let sql = match k.as_str() {
            "conversations" => "DELETE FROM conversations",
            "activity" => "DELETE FROM activity",
            "tasks" => "DELETE FROM tasks; DELETE FROM reminders",
            "notes" => "DELETE FROM notes; DELETE FROM prompts",
            "memories" => "DELETE FROM memories",
            "metrics" => "DELETE FROM metrics; DELETE FROM health",
            "workflows" => "DELETE FROM workflows",
            "folders" => "DELETE FROM kb_folders",
            "credentials" => {
                for c in chat::provider_configs(&st)? {
                    credentials::delete(&c.id)?;
                }
                continue;
            }
            _ => return Err(Error::invalid("Unknown kind of data.")),
        };
        st.db.lock().execute_batch(sql)?;
        app.emit("changed", k)?;
    }
    // Deleted text would otherwise stay readable in unused pages of the file.
    st.db.lock().execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")?;
    activity::info(&app, "user", "info", "trash", "Data cleared", kinds.join(", "));
    app.emit("changed", "models")?;
    Ok(())
}

// updates and links
#[tauri::command]
async fn updates_check(app: AppHandle) -> R<updates::Updates> {
    let u = updates::check(&app.state::<AppState>()).await?;
    if let Some(a) = &u.available {
        activity::info(&app, "nexus", "update", "download", "Update available", format!("NEXUS {}", a.version));
    }
    Ok(u)
}
#[tauri::command]
async fn update_install(app: AppHandle) -> R<()> {
    updates::install(app).await
}
#[tauri::command]
fn link_open(app: AppHandle, url: String) -> R<()> {
    tools::open_url(&app, &url).map(|_| ())
}
#[tauri::command]
fn calendar_open(app: AppHandle) -> R<()> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url("outlookcal:", None::<&str>).map_err(|_| Error::Other("Windows has no calendar application installed.".into()))
}

// ---------------------------------------------------------------- start

/// A data folder other than the user's normal one. The variable exists for automated tests. The marker file makes the
/// portable edition keep its data beside itself.
fn separate_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("NEXUS_DATA_DIR") {
        return Some(d.into());
    }
    let exe = std::env::current_exe().ok()?;
    exe.parent().filter(|d| d.join("portable.txt").is_file()).map(|d| d.join("data"))
}

/// Two copies must never write to one data folder. The lock ends with the process, however that ends.
struct FolderLock(#[allow(dead_code)] std::fs::File);
fn lock_folder(dir: &std::path::Path) -> Result<FolderLock> {
    use std::os::windows::fs::OpenOptionsExt;
    let f = std::fs::File::options().create(true).truncate(false).write(true).share_mode(0).open(dir.join("nexus.lock"));
    f.map(FolderLock).map_err(|_| Error::Other("Another copy of NEXUS is already using this data folder.".into()))
}

fn build(app: &mut tauri::App) -> Result<()> {
    let h = app.handle().clone();
    let dir = match separate_dir() {
        Some(d) => d,
        None => h.path().app_local_data_dir()?,
    };
    std::fs::create_dir_all(&dir)?;
    app.manage(lock_folder(&dir)?);
    let (db, quarantined) = db::Db::open(&dir.join("nexus.db"))?;
    let st = AppState::new(db, dir.clone());
    let cfg = st.cfg();
    logging::init(dir.join("nexus.log"), cfg.diagnostics);
    conversations::purge(&st)?;
    app.manage(st);
    app.manage(Stash::default());

    let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title("NEXUS")
        .inner_size(1678.0, 937.0)
        .min_inner_size(900.0, 560.0)
        .decorations(false)
        .shadow(true)
        .visible(false)
        .center()
        .background_color(tauri::window::Color(1, 7, 23, 255))
        .data_directory(dir.join("webview"))
        .additional_browser_args(&browser_args(cfg.hardware_acceleration))
        .build()?;
    restore_placement(&w);

    let item = |id: &str, t: &str| MenuItem::with_id(app, id, t, true, None::<&str>);
    let menu = Menu::with_items(app, &[&item("show", "Open NEXUS")?, &item("new", "New conversation")?, &item("quick", "Quick assistant")?, &PredefinedMenuItem::separator(app)?, &item("quit", "Quit")?])?;
    let mut tray = TrayIconBuilder::with_id("nexus").tooltip("NEXUS").menu(&menu).show_menu_on_left_click(false);
    if let Some(i) = app.default_window_icon() {
        tray = tray.icon(i.clone());
    }
    tray.on_menu_event(|app, e| match e.id().as_ref() {
        "show" => show_main(app),
        "new" => {
            show_main(app);
            let _ = app.emit("navigate", "new");
        }
        "quick" => toggle_quick(app),
        "quit" => app.exit(0),
        _ => {}
    })
    .on_tray_icon_event(|t, e| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            show_main(t.app_handle());
        }
    })
    .build(app)?;

    if let Err(e) = register_shortcut(&h, cfg.shortcuts.get("quickAssistant").map(String::as_str).unwrap_or("")) {
        activity::warn(&h, "system", "warning", "alert", "Global shortcut unavailable", e.to_string());
    }
    if let Some(p) = quarantined {
        activity::warn(&h, "system", "warning", "alert", "Damaged data was set aside", format!("A new database was started. The old file is {}", p.display()));
    }
    monitor::start(h.clone());
    automation::start_clock(h.clone());
    background(h);
    Ok(())
}

/// Starts the user's local runtime if it is the active one, then watches its availability.
fn background(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let st = app.state::<AppState>();
        if let Some(p) = st.cfg().default_provider {
            if let Err(e) = local::ensure_running(&app, &p).await {
                tracing::warn!("runtime: {}", e.code());
            }
        }
        if st.cfg().update_check {
            if let Ok(u) = updates::check(&st).await {
                if let Some(a) = u.available {
                    activity::info(&app, "nexus", "update", "download", "Update available", format!("NEXUS {}", a.version));
                    let _ = app.emit("update-available", a);
                }
            }
        }
        loop {
            if let Some(c) = st.cfg().default_provider.and_then(|p| chat::provider_config(&st, &p).ok()).filter(|c| c.is_local()) {
                let url = if c.kind == "ollama" { format!("{}/api/version", c.base_url) } else { format!("{}/v1/models", c.base_url.trim_end_matches("/v1")) };
                let ok = st.http.get(url).timeout(std::time::Duration::from_secs(4)).send().await.is_ok();
                chat::record_health(&st, &c.id, ok);
                let _ = app.emit("changed", "health");
            }
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        }
    });
}

pub fn run() {
    let mut builder = tauri::Builder::default();
    // The installed application brings its window forward when it is started twice. Copies with their own data folder
    // (portable, tests) run independently of it.
    if separate_dir().is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| show_main(app)));
    }
    let r = builder
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| build(app).map_err(|e| Box::<dyn std::error::Error>::from(e.to_string())))
        .on_window_event(|w, e| {
            let app = w.app_handle();
            match e {
                WindowEvent::CloseRequested { api, .. } => {
                    if w.label() == "quick" {
                        api.prevent_close();
                        let _ = w.hide();
                    } else {
                        if let Some(m) = app.get_webview_window("main") {
                            save_placement(&m);
                        }
                        if app.state::<AppState>().cfg().close_to_tray {
                            api.prevent_close();
                            let _ = w.hide();
                        } else {
                            app.exit(0);
                        }
                    }
                    update_visibility(app);
                }
                WindowEvent::Resized(_) | WindowEvent::Focused(_) => update_visibility(app),
                WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
                    let (app, paths, label) = (app.clone(), paths.clone(), w.label().to_string());
                    tauri::async_runtime::spawn_blocking(move || {
                        let v = stash(&app, paths);
                        let _ = app.emit_to(label, "dropped", v);
                    });
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            ready, window_action, app_info, settings_get, settings_set, metrics_now, metrics_history, hardware_info, processes, volumes, system_check,
            activity_list, activity_clear, activity_export, conversations_list, conversation_update, conversation_delete, conversation_clear,
            conversation_branch, conversation_export, messages_list, chat_stats, attachments_pick, attachment_drop, chat_send, chat_cancel,
            chat_regenerate, chat_edit, chat_compare, approval_answer, tools_list, providers_list, provider_kinds, provider_save, provider_delete,
            provider_models, ai_status, local_discover, local_recommend, local_install, local_remove, local_import, runtime_install, job_cancel,
            tasks_list, task_add, task_set, reminders_list, reminder_add, items_list, item_save, item_delete, workflows_list, workflow_save,
            workflow_run, apps_list, folders_list, folder_add, folder_remove, index, knowledge_search, document_open, model_dir_add, voice_status,
            voice_install, voice_transcribe, data_backup, data_restore, data_export, data_clear, updates_check, update_install, link_open, calendar_open
        ])
        .build(tauri::generate_context!());
    match r {
        Ok(app) => app.run(|app, e| {
            if let tauri::RunEvent::Exit = e {
                if let Some(st) = app.try_state::<AppState>() {
                    for (_, t) in st.jobs.lock().unwrap_or_else(|p| p.into_inner()).drain() {
                        t.cancel();
                    }
                    let _ = conversations::purge(&st);
                    let _ = st.db.lock().execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
                    *st.runtime.lock().unwrap_or_else(|p| p.into_inner()) = None;
                }
            }
        }),
        Err(e) => {
            use windows::{core::HSTRING, Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR}};
            tracing::error!("startup: {e}");
            unsafe { MessageBoxW(None, &HSTRING::from(format!("NEXUS could not start.\n\n{e}")), &HSTRING::from("NEXUS"), MB_ICONERROR) };
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_data_folder_has_one_user() {
        let d = tempfile::tempdir().unwrap();
        let first = super::lock_folder(d.path()).unwrap();
        assert!(super::lock_folder(d.path()).is_err());
        drop(first);
        assert!(super::lock_folder(d.path()).is_ok());
    }
}
