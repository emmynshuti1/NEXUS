mod actions;
mod activity;
mod automation;
mod calc;
mod calendar;
mod chat;
mod control;
mod conversations;
mod credentials;
mod daily;
mod db;
mod desktop;
mod documents;
mod download;
mod ear;
mod engine;
mod error;
mod extra;
mod formats;
mod hardware;
mod helper;
mod here;
mod hotkeys;
mod ics;
mod knowledge;
mod languages;
mod local;
mod logging;
mod mcp;
mod media;
mod meeting;
mod mic;
mod monitor;
mod more;
mod natural;
mod office;
mod overlay;
mod package;
mod pdf_text;
mod pictures;
mod plugins;
mod preview;
mod providers;
mod settings;
mod setup;
mod shell;
mod speech;
mod state;
mod switch;
mod texts;
mod tools;
mod updates;
mod voice;
mod web;
mod wish;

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
    let st = app.state::<AppState>();
    // During a focus session only reminders come through.
    if !st.cfg().notifications || (st.focus_until.load(Ordering::Relaxed) > db::now() && title != "Reminder") {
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
    if global_keys(&new) != global_keys(&old) {
        if let Err(e) = apply_global_keys(&new) {
            // The earlier shortcuts keep working.
            let _ = apply_global_keys(&old);
            return Err(e);
        }
    }
    if (&new.default_provider, &new.default_model, new.local_only) != (&old.default_provider, &old.default_model, old.local_only) {
        switch::forget(&st);
    }
    new.save(&st.db)?;
    *st.settings.write().unwrap_or_else(|p| p.into_inner()) = new.clone();
    app.emit("settings", &new)?;
    Ok(new)
}

/// A value name of its own, so another application called NEXUS keeps its entry.
pub const RUN_NAME: &str = "NEXUS Command Center";
fn set_autostart(on: bool, minimized: bool) -> Result<()> {
    if package::from_store() {
        return package::set_startup(package::START, on);
    }
    let (k, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")?;
    if on {
        let exe = std::env::current_exe()?;
        k.set_value(RUN_NAME, &format!("\"{}\"{}", exe.display(), if minimized { " --minimized" } else { "" }))?;
    } else if k.get_raw_value(RUN_NAME).is_ok() {
        k.delete_value(RUN_NAME)?;
    }
    Ok(())
}

fn global_keys(c: &Settings) -> (Vec<String>, bool) {
    (hotkeys::GLOBAL.iter().map(|n| c.shortcuts.get(*n).cloned().unwrap_or_default()).collect(), c.background_shortcuts)
}
fn apply_global_keys(c: &Settings) -> Result<()> {
    let (keys, background) = global_keys(c);
    // The portable edition leaves nothing behind in Windows. Tests ask for the listener explicitly.
    let may_stay = separate_dir().is_none() || std::env::var_os("NEXUS_TEST_LISTENER").is_some();
    hotkeys::sync(&keys, background && may_stay)
}

fn browser_args(gpu: bool) -> String {
    // The first part repeats the defaults that setting any argument would otherwise drop.
    let mut a = String::from("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required");
    if !gpu {
        a += " --disable-gpu";
    }
    // Automated tests, which always use a data folder of their own, look into the interface through this port.
    if let (Some(_), Some(p)) = (std::env::var_os("NEXUS_DATA_DIR"), std::env::var("NEXUS_TEST_PORT").ok().and_then(|p| p.parse::<u16>().ok())) {
        a += &format!(" --remote-debugging-port={p}");
    }
    a
}

fn toggle_quick(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("quick") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
            mic::leave(app, "quick");
        } else {
            let _ = w.center();
            let _ = w.show();
            let _ = w.set_focus();
            let _ = w.emit_to("quick", "quick-shown", ());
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

/// Carries out a shortcut that was pressed in another application, once the right window is there.
fn outside(app: &AppHandle, id: &'static str) {
    match id {
        "openApp" => show_main(app),
        "quickAssistant" => toggle_quick(app),
        "stopVoice" => { let _ = app.emit("run-command", id); }
        // In front of NEXUS the large view opens, over other programs the small one.
        "conversationMode" => match app.get_webview_window("main") {
            Some(w) if w.is_focused().unwrap_or(false) => { let _ = app.emit_to("main", "run-command", id); }
            _ => open_talk(app),
        },
        "dictateAnywhere" => open_small(app, id),
        // The marked text is read before the small window appears, while the other program still has the keyboard.
        "writeTools" => {
            let app = app.clone();
            std::thread::spawn(move || {
                helper::remember();
                let to = app.clone();
                let _ = app.run_on_main_thread(move || open_small(&to, "writeTools"));
            });
        }
        "askScreen" | "askClipboard" => {
            match app.get_webview_window("quick") {
                Some(w) => {
                    if !w.is_visible().unwrap_or(false) { toggle_quick(app) }
                    let _ = app.emit_to("quick", "run-command", id);
                }
                None => { later(app, "quick", id); toggle_quick(app) }
            }
        }
        _ => {
            show_main(app);
            let _ = app.emit_to("main", "run-command", id);
        }
    }
}
fn later(app: &AppHandle, window: &str, id: &str) {
    app.state::<AppState>().pending.lock().unwrap_or_else(|p| p.into_inner()).insert(window.into(), id.into());
}
/// What this window was opened for. Asked once, after it has loaded.
#[tauri::command]
fn pending_command(window: WebviewWindow) -> Option<String> {
    window.app_handle().state::<AppState>().pending.lock().unwrap_or_else(|p| p.into_inner()).remove(window.label())
}
/// The shortcuts without a window, started from inside NEXUS.
#[tauri::command]
async fn desktop_shortcut(id: String) -> R<()> {
    tauri::async_runtime::spawn_blocking(move || hotkeys::native(&id)).await??;
    Ok(())
}

/// Reads a text aloud in one window: the one in which the user talks with NEXUS.
pub fn say_in_one(app: &AppHandle, text: String) -> Result<()> {
    let to = ["talk", "quick"].into_iter().find(|l| app.get_webview_window(l).is_some_and(|w| shown(&w))).unwrap_or("main");
    Ok(app.emit_to(to, "speak", text)?)
}
/// The small window for speaking, above whatever program is open. It does not take the keyboard away from that program.
pub fn open_talk(app: &AppHandle) {
    open_small(app, "conversationMode");
}
/// The same window helps with dictating and with marked text. `id` says what it is opened for.
fn open_small(app: &AppHandle, id: &'static str) {
    keep_front();
    control::watch(3600);
    if let Some(w) = app.get_webview_window("talk") {
        if !shown(&w) {
            place_talk(&w);
        }
        show_quietly(&w);
        update_visibility(app);
        let _ = app.emit_to("talk", "run-command", id);
        return;
    }
    later(app, "talk", id);
    let app = app.clone();
    // Windows must be created off the event-loop callback, otherwise WebView2 deadlocks.
    tauri::async_runtime::spawn(async move {
        let st = app.state::<AppState>();
        let r = WebviewWindowBuilder::new(&app, "talk", WebviewUrl::App("index.html?view=talk".into()))
            .title("NEXUS")
            .inner_size(TALK.0, TALK.1)
            .min_inner_size(TALK_BUTTON.0, TALK_BUTTON.1)
            .decorations(false)
            .resizable(true)
            .maximizable(false)
            .minimizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .visible(false)
            // The page draws its own round corners.
            .transparent(true)
            .shadow(false)
            .data_directory(st.data_dir.join("webview"))
            .additional_browser_args(&browser_args(st.cfg().hardware_acceleration))
            .build();
        match r {
            Ok(w) => place_talk(&w),
            Err(e) => tracing::error!("talk window: {e}"),
        }
    });
}
/// The program the user is working in keeps the keyboard. Some parts of a new window take it all the same, at moments
/// nobody can foresee, so NEXUS watches for a while and gives it back. A click of the user into NEXUS is respected.
fn keep_front() {
    use windows::Win32::{
        Foundation::{HWND, POINT},
        System::SystemInformation::GetTickCount,
        UI::{Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO}, WindowsAndMessaging::{GetAncestor, GetCursorPos, GetForegroundWindow, GA_ROOT, GetWindowThreadProcessId, SetForegroundWindow, WindowFromPoint}},
    };
    let mine = |h: HWND| { let mut p = 0; unsafe { GetWindowThreadProcessId(h, Some(&mut p)) }; p == std::process::id() };
    // The pointer lies on a window of NEXUS and something was pressed just now.
    let clicked = move || unsafe {
        let mut l = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        let mut p = POINT::default();
        GetLastInputInfo(&mut l).as_bool()
            && GetCursorPos(&mut p).is_ok()
            && GetTickCount().wrapping_sub(l.dwTime) < 400
            // What lies under the pointer is a part of the browser, which is another process. Its outermost window is ours.
            && mine(GetAncestor(WindowFromPoint(p), GA_ROOT))
    };
    let user = unsafe { GetForegroundWindow() };
    if user.is_invalid() || mine(user) {
        return;
    }
    let user = user.0 as isize;
    std::thread::spawn(move || {
        for _ in 0..160 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            let now = unsafe { GetForegroundWindow() };
            if mine(now) {
                if clicked() {
                    return;
                }
                let _ = unsafe { SetForegroundWindow(HWND(user as *mut _)) };
            }
        }
    });
}
/// Small at first sight. It grows with the answer, and the user can give it any size and place.
const TALK: (f64, f64) = (330.0, 150.0);
/// Shrunk to the round button.
const TALK_BUTTON: (f64, f64) = (64.0, 64.0);

/// The place and size the user has chosen, in pixels of the screen: x, y, width, height. Width 0 means the usual size.
type Spot = [i32; 4];
fn remembered(app: &AppHandle) -> Option<Spot> {
    serde_json::from_str(&app.state::<AppState>().db.get_setting("talkSpot").ok()??).ok()
}
fn work_areas(w: &WebviewWindow) -> Vec<[i32; 4]> {
    let area = |m: tauri::Monitor| { let a = m.work_area(); [a.position.x, a.position.y, a.position.x + a.size.width as i32, a.position.y + a.size.height as i32] };
    let mut v: Vec<_> = w.available_monitors().unwrap_or_default().into_iter().map(area).collect();
    // The main screen first.
    if let Some(p) = w.primary_monitor().ok().flatten().map(area) {
        v.retain(|x| *x != p);
        v.insert(0, p);
    }
    v
}
/// Moves a window so that all of it can be reached, on the screen it is mostly on.
pub fn inside(areas: &[[i32; 4]], [x, y, w, h]: Spot) -> (i32, i32) {
    let common = |a: &[i32; 4]| i64::from((a[2].min(x + w) - a[0].max(x)).max(0)) * i64::from((a[3].min(y + h) - a[1].max(y)).max(0));
    let Some(a) = areas.iter().rev().max_by_key(|a| common(a)) else { return (x, y) };
    let a = if common(a) == 0 { &areas[0] } else { a };
    (x.min(a[2] - w).max(a[0]), y.min(a[3] - h).max(a[1]))
}
fn place_talk(w: &WebviewWindow) {
    let areas = work_areas(w);
    let f = w.scale_factor().unwrap_or(1.0);
    let size = w.outer_size().map(|s| (s.width as i32, s.height as i32)).unwrap_or(((TALK.0 * f) as i32, (TALK.1 * f) as i32));
    let spot = match remembered(w.app_handle()) {
        Some([x, y, sw, sh]) => {
            let (sw, sh) = if sw > 0 { (sw, sh) } else { size };
            let _ = w.set_size(tauri::PhysicalSize::new(sw as u32, sh as u32));
            [x, y, sw, sh]
        }
        None => {
            let Some(a) = areas.first() else { return };
            let gap = (18.0 * f) as i32;
            [a[2] - size.0 - gap, a[3] - size.1 - gap, size.0, size.1]
        }
    };
    let (x, y) = inside(&areas, spot);
    let _ = w.set_position(PhysicalPosition::new(x, y));
}
/// Changes the size of the small window. The corner nearest to the edge of the screen stays where it is, so that a
/// window at the bottom grows upwards.
#[tauri::command]
fn talk_size(window: WebviewWindow, width: f64, height: f64) -> R<()> {
    if window.label() != "talk" || !(40.0..=1600.0).contains(&width) || !(40.0..=1400.0).contains(&height) {
        return Err(Error::invalid("Unknown window action."));
    }
    let f = window.scale_factor()?;
    let (p, old) = (window.outer_position()?, window.outer_size()?);
    let (w, h) = ((width * f).round() as i32, (height * f).round() as i32);
    let areas = work_areas(&window);
    let (cx, cy) = (p.x + old.width as i32 / 2, p.y + old.height as i32 / 2);
    let a = areas.iter().find(|a| (a[0]..a[2]).contains(&cx) && (a[1]..a[3]).contains(&cy)).or(areas.first()).copied().unwrap_or([0, 0, 1920, 1080]);
    let x = if cx > (a[0] + a[2]) / 2 { p.x + old.width as i32 - w } else { p.x };
    let y = if cy > (a[1] + a[3]) / 2 { p.y + old.height as i32 - h } else { p.y };
    let (x, y) = inside(&areas, [x, y, w, h]);
    window.set_position(PhysicalPosition::new(x, y))?;
    window.set_size(tauri::PhysicalSize::new(w as u32, h as u32))?;
    Ok(())
}
/// Remembers where the user has put the small window. `own_size` says that its size was chosen by hand.
#[tauri::command]
fn talk_keep(app: AppHandle, window: WebviewWindow, own_size: bool) -> R<()> {
    let (p, s) = (window.outer_position()?, window.outer_size()?);
    if window.label() == "talk" && p.x > -30_000 {
        let spot: Spot = [p.x, p.y, if own_size { s.width as i32 } else { 0 }, if own_size { s.height as i32 } else { 0 }];
        app.state::<AppState>().db.set_setting("talkSpot", &serde_json::to_string(&spot)?)?;
    }
    Ok(())
}
fn native(w: &WebviewWindow, how: windows::Win32::UI::WindowsAndMessaging::SHOW_WINDOW_CMD) -> bool {
    use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::ShowWindow};
    w.hwnd().map(|h| { let _ = unsafe { ShowWindow(HWND(h.0), how) }; }).is_ok()
}
fn shown(w: &WebviewWindow) -> bool {
    w.is_visible().unwrap_or(false)
}
fn show_quietly(w: &WebviewWindow) {
    // `show` would activate the window and take the cursor out of the program the user is working in.
    if !native(w, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE) {
        let _ = w.show();
    }
}
/// The counterpart of `show_quietly`. The window library does not know of windows that were shown that way, takes them
/// for hidden and would do nothing.
fn hide_window(w: &WebviewWindow) {
    let _ = w.hide();
    native(w, windows::Win32::UI::WindowsAndMessaging::SW_HIDE);
    mic::leave(w.app_handle(), w.label());
    if w.label() == "talk" {
        control::rest();
    }
}

fn show_main(app: &AppHandle) {
    app.state::<AppState>().quick_only.store(false, Ordering::Relaxed);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
    update_visibility(app);
}

fn update_visibility(app: &AppHandle) {
    let vis = |l: &str| app.get_webview_window(l).is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false));
    let now = vis("main") || vis("quick") || vis("talk");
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
    let main = window.label() == "main";
    let arg = |x: &str| std::env::args().any(|a| a == x);
    // Only the first load may stay hidden. A reload happens in a window the user is looking at.
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    let hidden = main && FIRST.swap(false, Ordering::Relaxed) && (arg("--minimized") || arg("--quick") || arg(package::STARTUP) && app.state::<AppState>().cfg().start_minimized);
    if hidden && arg("--quick") {
        let st = app.state::<AppState>();
        st.quick_only.store(true, Ordering::Relaxed);
        let talk = st.pending.lock().unwrap_or_else(|p| p.into_inner()).contains_key("talk");
        if talk {
            let id = st.pending.lock().unwrap_or_else(|p| p.into_inner()).get("talk").cloned().unwrap_or_default();
            outside(&app, hotkeys::GLOBAL.iter().find(|g| **g == id).copied().unwrap_or("conversationMode"));
        } else {
            toggle_quick(&app)
        }
    }
    if window.label() == "talk" {
        show_quietly(&window);
    } else if !hidden && !window.is_visible().unwrap_or(false) {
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
        "hide" => hide_window(&window),
        "main" => show_main(&app),
        // The conversation of the small window goes on in the large one.
        a if a.strip_prefix("main/").is_some_and(|n| n.parse::<i64>().is_ok()) => {
            show_main(&app);
            app.emit_to("main", "navigate", format!("chat/{}", &a[5..]))?;
        }
        "quick" => toggle_quick(&app),
        "quit" => app.exit(0),
        "fullscreen" => {
            let on = window.is_fullscreen()?;
            window.set_fullscreen(!on)?;
        }
        _ => return Err(Error::invalid("Unknown window action.")),
    }
    update_visibility(&app);
    Ok(())
}
#[tauri::command]
fn app_info() -> Value {
    json!({"version": env!("CARGO_PKG_VERSION"), "repo": format!("https://github.com/{}", updates::REPO), "installed": updates::installable(), "store": package::from_store()})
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
    // Choosing a model, also the same one again, is a wish to hear from it.
    if p.contains_key("defaultModel") {
        switch::forget(&app.state::<AppState>());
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
        .map(|p| {
            // The speech in recordings is written down first. This already runs on a thread that may wait.
            let r = if documents::MEDIA.contains(&documents::ext(&p).as_str()) {
                let _ = app.emit("reading", p.file_name().map(|n| n.to_string_lossy().to_string()));
                let r = tauri::async_runtime::block_on(voice::transcribe_file(app, &p)).map(|t| documents::recording(&p, t));
                let _ = app.emit("reading", None::<String>);
                r
            } else {
                documents::attach(&p)
            };
            let r = r.map(|a| conversations::Attachment { path: Some(p.display().to_string()), ..a });
            (p, r)
        })
        .map(|(p, r)| match r {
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
// help in other programs
#[tauri::command]
fn helper_marked() -> helper::Marked {
    helper::marked()
}
#[tauri::command]
async fn helper_work(app: AppHandle, wish: String, text: String) -> R<String> {
    helper::work(&app, &wish, &text).await
}
/// Puts the finished text in place of the marked one, or at the cursor.
#[tauri::command]
async fn helper_put(text: String, window: isize) -> R<String> {
    if text.trim().is_empty() || text.len() > 200_000 {
        return Err(Error::invalid("There is nothing to insert."));
    }
    tauri::async_runtime::spawn_blocking(move || control::put(&text, window)).await?
}
#[tauri::command]
async fn dictated(app: AppHandle, text: String) -> R<String> {
    helper::dictated(&app, &text).await
}
#[tauri::command]
fn meeting_state() -> meeting::State {
    meeting::state()
}
#[tauri::command]
fn meeting_do(app: AppHandle, what: String) -> R<()> {
    match what.as_str() {
        "start" => meeting::start(&app)?,
        "stop" => meeting::stop(&app),
        "discard" => meeting::discard(&app),
        _ => return Err(Error::invalid("Unknown window action.")),
    }
    Ok(())
}

// preview
async fn attached<T: Send + 'static>(app: AppHandle, source: preview::Source, f: impl FnOnce(conversations::Attachment) -> R<T> + Send + 'static) -> R<T> {
    let a = source.load(&app.state::<AppState>(), |id| app.state::<Stash>().0.lock().unwrap_or_else(|p| p.into_inner()).get(&id).cloned())?;
    tauri::async_runtime::spawn_blocking(move || f(a)).await?
}
#[tauri::command]
async fn preview_open(app: AppHandle, source: preview::Source) -> R<Value> {
    attached(app, source, |a| preview::open(&a)).await
}
#[tauri::command]
async fn preview_bytes(app: AppHandle, source: preview::Source, entry: Option<String>) -> R<tauri::ipc::Response> {
    attached(app, source, move |a| preview::bytes(&a, entry.as_deref())).await.map(tauri::ipc::Response::new)
}
#[tauri::command]
async fn preview_entry(app: AppHandle, source: preview::Source, entry: String) -> R<String> {
    attached(app, source, move |a| preview::inner_text(&a, &entry)).await
}
#[tauri::command]
async fn preview_page(app: AppHandle, source: preview::Source, page: u32, width: u32) -> R<tauri::ipc::Response> {
    attached(app, source, move |a| preview::page(&a, page, width)).await.map(tauri::ipc::Response::new)
}
#[tauri::command]
async fn preview_words(app: AppHandle, source: preview::Source, page: Option<u32>) -> R<Value> {
    attached(app, source, move |a| preview::words(&a, page)).await
}
/// Opens the file in the program Windows uses for it.
#[tauri::command]
async fn preview_outside(app: AppHandle, source: preview::Source) -> R<()> {
    attached(app, source, |a| tools::open_known(std::path::Path::new(a.path.as_deref().filter(|p| std::path::Path::new(p).is_file()).ok_or_else(|| Error::NotFound("The file has been moved or deleted. NEXUS still has the text it read from it.".into()))?)).map(drop)).await
}
/// A part the user has cut out of a page or a picture, ready to be sent with the next message.
#[tauri::command]
async fn preview_cut(app: AppHandle, request: tauri::ipc::Request<'_>) -> R<Vec<Value>> {
    let tauri::ipc::InvokeBody::Raw(b) = request.body() else { return Err(Error::invalid("Expected a picture.")) };
    if b.len() > 20_000_000 || !b.starts_with(b"\x89PNG") {
        return Err(Error::invalid("Expected a picture."));
    }
    let (a, b) = (app.clone(), b.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let p = a.state::<AppState>().data_dir.join(format!("Part {}.png", chrono::Local::now().format("%H-%M-%S")));
        std::fs::write(&p, b)?;
        let v = stash(&a, vec![p.clone()]);
        let _ = std::fs::remove_file(p);
        Ok(v)
    })
    .await?
}

/// A picture of the screen without NEXUS on it, ready to be sent with the next message.
#[tauri::command]
async fn screen_attach(app: AppHandle) -> R<Vec<Value>> {
    let own: Vec<_> = ["main", "quick", "talk"].iter().filter_map(|l| app.get_webview_window(l)).filter(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false)).collect();
    own.iter().for_each(|w| drop(w.hide()));
    tokio::time::sleep(std::time::Duration::from_millis(350)).await;
    let shot = tauri::async_runtime::spawn_blocking(desktop::capture).await;
    for w in &own {
        let _ = w.show();
        let _ = w.set_focus();
    }
    let png = shot??;
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = a.state::<AppState>();
        let p = st.data_dir.join(format!("Screen {}.png", chrono::Local::now().format("%H-%M-%S")));
        std::fs::write(&p, png)?;
        let v = stash(&a, vec![p.clone()]);
        let _ = std::fs::remove_file(p);
        Ok(v)
    })
    .await?
}
#[tauri::command]
async fn clipboard_text() -> R<String> {
    tauri::async_runtime::spawn_blocking(desktop::clipboard).await?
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
fn approval_answer(st: State<AppState>, id: u64, allow: bool, remember: Option<bool>) {
    if let Some((tx, grant)) = st.approvals.lock().unwrap_or_else(|p| p.into_inner()).remove(&id) {
        if let (true, Some(g)) = (allow && remember == Some(true), grant) {
            st.grants.lock().unwrap_or_else(|p| p.into_inner()).insert(g);
        }
        let _ = tx.send(allow);
    }
}
#[tauri::command]
fn tools_list(st: State<AppState>) -> Vec<Value> {
    let c = st.cfg();
    tools::all()
        .map(|d| {
            let p = match tools::permission(d, c.tool_permissions.get(d.name).map(String::as_str), false) {
                tools::Permission::Allow => "allow",
                tools::Permission::Ask => "ask",
                tools::Permission::Deny => "deny",
            };
            json!({"name": d.name, "title": d.title, "description": d.description, "risk": d.risk, "group": d.group, "permission": p})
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
    st.speech_models.lock().unwrap_or_else(|p| p.into_inner()).clear();
    st.model_lists.lock().unwrap_or_else(|p| p.into_inner()).clear();
    switch::forget(&st);
    speech::forget(&st);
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
/// What the last contact says about a provider. A local program that did not answer is off. An online service that
/// failed is overloaded for a moment, which says nothing about it a few minutes later.
fn ai_state(local: bool, last: Option<(bool, i64)>) -> &'static str {
    match last {
        Some((true, _)) => "online",
        Some((false, _)) if local => "offline",
        Some((false, age)) if age < 180_000 => "busy",
        _ => "unknown",
    }
}
#[tauri::command]
async fn ai_status(app: AppHandle, provider: Option<String>, model: Option<String>) -> R<Value> {
    let st = app.state::<AppState>();
    let s = st.cfg();
    let (Some(p), Some(m)) = (provider.or(s.default_provider), model.or(s.default_model)) else { return Ok(json!({"state": "none"})) };
    let Ok(cfg) = chat::provider_config(&st, &p) else { return Ok(json!({"state": "none"})) };
    let caps = st.model_cache.lock().unwrap_or_else(|p| p.into_inner()).get(&format!("{p}/{m}")).cloned();
    let last: Option<(bool, i64)> = {
        use rusqlite::OptionalExtension;
        st.db.lock().query_row("SELECT ok,ts FROM health WHERE provider=?1 ORDER BY ts DESC LIMIT 1", [&p], |r| Ok((r.get(0)?, r.get(1)?))).optional()?
    };
    let blocked = s.local_only && !cfg.is_local();
    // While another model helps out, NEXUS works. The chosen model is named together with the one that answers.
    let helper = switch::stand_in(&st, &format!("{p}/{m}")).filter(|_| s.auto_switch);
    let state = if helper.is_some() { "online" } else if blocked { "blocked" } else { ai_state(cfg.is_local(), last.map(|l| (l.0, db::now() - l.1))) };
    Ok(json!({"state": state, "checkedAt": last.map(|l| l.1), "provider": p, "providerName": cfg.name, "kind": cfg.kind, "model": m, "local": cfg.is_local(), "caps": caps, "contextTokens": s.context_tokens, "standIn": helper.map(|h| json!({"model": h.model, "provider": h.service, "local": h.local}))}))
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
async fn setup_check(app: AppHandle) -> R<setup::Setup> {
    setup::check(&app).await
}
#[tauri::command]
async fn setup_find(app: AppHandle) -> R<Option<switch::Choice>> {
    setup::find(&app).await
}
#[tauri::command]
async fn setup_connect(app: AppHandle, key: String) -> R<switch::Choice> {
    setup::connect(&app, &key).await
}
#[tauri::command]
async fn engine_install(app: AppHandle, model: String) -> R<()> {
    engine::install(app, model).await
}
#[tauri::command]
fn engine_choose(app: AppHandle, model: String) -> R<()> {
    engine::choose(&app, &model)
}
#[tauri::command]
async fn engine_remove(app: AppHandle, model: String) -> R<()> {
    tauri::async_runtime::spawn_blocking(move || engine::remove(&app, &model)).await?
}
#[tauri::command]
fn job_cancel(st: State<AppState>, name: String) -> bool {
    if engine::wish(&st).is_some_and(|w| name == format!("install-{w}")) {
        engine::forget(&st);
    }
    st.cancel_job(&name)
}

#[tauri::command]
fn message_star(app: AppHandle, id: i64, on: bool) -> R<()> {
    conversations::star(&app.state::<AppState>(), id, on)?;
    app.emit("changed", "starred")?;
    Ok(())
}
#[tauri::command]
fn starred_list(st: State<AppState>) -> R<Vec<conversations::Starred>> {
    conversations::starred(&st)
}
#[tauri::command]
fn insights(st: State<AppState>) -> R<conversations::Insights> {
    conversations::insights(&st)
}
#[tauri::command]
async fn briefing(app: AppHandle) -> R<daily::Briefing> {
    let st = app.state::<AppState>();
    let p = st.cfg().weather_place;
    let w = if p.is_empty() { None } else { web::weather(&st, &p).await.ok() };
    daily::briefing(&st, w)
}
#[tauri::command]
async fn weather(app: AppHandle, place: String) -> R<web::Weather> {
    web::weather(&app.state::<AppState>(), &place).await
}
#[tauri::command]
fn health(st: State<AppState>) -> Value {
    let f = daily::health(st.snap().as_ref(), desktop::recycle_bin().map_or(0, |b| b.1));
    json!({"score": daily::score(&f), "findings": f})
}
#[tauri::command]
async fn recycle_bin_empty() -> R<()> {
    tauri::async_runtime::spawn_blocking(desktop::empty_recycle_bin).await?
}
#[tauri::command]
fn windows_settings(page: String) -> R<()> {
    actions::open_settings(&page)
}
#[tauri::command]
fn focus_start(app: AppHandle, minutes: i64, label: String) -> R<i64> {
    actions::start_focus(&app, minutes, &label)
}
#[tauri::command]
fn focus_end(app: AppHandle, minutes: i64, label: String, finished: bool) -> R<()> {
    actions::end_focus(&app, minutes, &label, finished)
}

// profile picture: a small square image, kept in the database with the settings
#[tauri::command]
fn avatar_get(st: State<AppState>) -> R<Option<String>> {
    st.db.get_setting("avatar")
}
#[tauri::command]
async fn avatar_choose(app: AppHandle) -> R<Option<String>> {
    let d = app.dialog().clone();
    let p = tauri::async_runtime::spawn_blocking(move || d.file().add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif", "bmp"]).blocking_pick_file()).await?;
    let Some(p) = p.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    if std::fs::metadata(&p)?.len() > 25_000_000 {
        return Err(Error::invalid("Choose a picture smaller than 25 MB."));
    }
    let b = std::fs::read(&p)?;
    let mime = picture(&b).ok_or_else(|| Error::invalid("That file is not a picture NEXUS can read."))?;
    use base64::{prelude::BASE64_STANDARD, Engine};
    Ok(Some(format!("data:{mime};base64,{}", BASE64_STANDARD.encode(b))))
}
fn picture(b: &[u8]) -> Option<&'static str> {
    match b {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'B', b'M', ..] => Some("image/bmp"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}
fn valid_avatar(data: &str) -> bool {
    use base64::{prelude::BASE64_STANDARD, Engine};
    data.len() < 600_000
        && data.strip_prefix("data:").and_then(|d| d.split_once(";base64,")).is_some_and(|(mime, b)| BASE64_STANDARD.decode(b).is_ok_and(|b| picture(&b) == Some(mime)))
}
/// An empty text removes the picture.
#[tauri::command]
fn avatar_set(app: AppHandle, data: String) -> R<()> {
    let st = app.state::<AppState>();
    if data.is_empty() {
        st.db.lock().execute("DELETE FROM settings WHERE key='avatar'", [])?;
        app.emit("avatar", Value::Null)?;
        return Ok(());
    }
    if !valid_avatar(&data) {
        return Err(Error::invalid("That picture cannot be used."));
    }
    st.db.set_setting("avatar", &data)?;
    app.emit("avatar", data)?;
    Ok(())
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
/// Opens the one microphone of the program for this window. Whoever had it before is told to let go.
#[tauri::command(async)]
fn mic_open(app: AppHandle, window: WebviewWindow, kind: mic::Kind) -> R<u64> {
    mic::open(&app, window.label(), kind)
}
/// A piece of sound: 16-bit mono, 16 000 samples a second. The header says which microphone it is from.
#[tauri::command(async)]
fn mic_feed(app: AppHandle, request: tauri::ipc::Request<'_>) -> R<mic::Heard> {
    let tauri::ipc::InvokeBody::Raw(b) = request.body() else { return Err(Error::invalid("Expected audio.")) };
    let id = request.headers().get("mic").and_then(|h| h.to_str().ok()).and_then(|h| h.parse().ok()).unwrap_or(0);
    if b.len() > 32_000 * 30 {
        return Err(Error::invalid("Expected audio."));
    }
    Ok(mic::feed(&app, id, &ear::samples(b)))
}
#[tauri::command(async)]
fn mic_close(app: AppHandle, id: u64, finish: bool) -> Option<u64> {
    mic::close(&app, id, finish)
}
#[tauri::command]
async fn mic_words(app: AppHandle, part: u64) -> R<String> {
    mic::words(&app, part).await
}
/// The turn to speak. There is one voice at a time in the whole program.
#[tauri::command(async)]
fn mouth_take(app: AppHandle, window: WebviewWindow) -> Option<u64> {
    mic::speak(&app, window.label())
}
#[tauri::command(async)]
fn mouth_done(id: u64) {
    mic::spoken(id);
}
#[tauri::command]
fn speech_options(st: State<AppState>) -> R<speech::Options> {
    speech::options(&st)
}
/// Who reads aloud, best voice first.
#[tauri::command]
fn speech_order(st: State<AppState>) -> Vec<speech::Speaker> {
    speech::order(&st)
}
/// WAV bytes from the voice of a connected service.
#[tauri::command]
async fn speech_say(app: AppHandle, text: String, engine: String, lang: String) -> R<tauri::ipc::Response> {
    if engine == "here" {
        return Ok(tauri::ipc::Response::new(here::speak(&app.state::<AppState>(), &text, &lang).await?));
    }
    Ok(tauri::ipc::Response::new(speech::speak(&app.state::<AppState>(), &text, &engine).await?))
}
/// Natural voices that can be downloaded for this computer.
#[tauri::command]
fn voice_packs(st: State<AppState>) -> Vec<here::Voice> {
    here::list(&st)
}
#[tauri::command]
async fn voice_pack_install(app: AppHandle, lang: String) -> R<()> {
    here::install(app, lang).await
}
#[tauri::command]
fn voice_pack_remove(st: State<AppState>, lang: String) -> R<()> {
    here::remove(&st, &lang)
}
#[tauri::command]
fn speech_slow(st: State<AppState>, engine: String) {
    speech::slow(&st, &engine);
}
/// Starts the natural voices, so that the first word comes without delay.
#[tauri::command]
async fn natural_voices(app: AppHandle) -> R<Vec<natural::Voice>> {
    natural::voices(&app.state::<AppState>()).await
}
/// Speaks with a natural online voice. The window hears "voice" events meanwhile. Returns when the voice has finished.
#[tauri::command]
async fn natural_say(app: AppHandle, window: WebviewWindow, turn: u64, part: u32, text: String, lang: String) -> R<()> {
    if text.trim().is_empty() || text.len() > 6000 || lang.len() > 12 {
        return Err(Error::invalid("That text cannot be read aloud in one piece."));
    }
    if !mic::may_speak(turn) {
        return Ok(());
    }
    let st = app.state::<AppState>();
    let r = natural::say(&st, turn, st.id(), text, &lang, |x| { let _ = window.emit_to(window.label(), "voice", json!({"part": part, "k": x.k, "i": x.i, "n": x.n})); }).await;
    if let Err(e) = &r {
        tracing::warn!("natural voice: {}", e.code());
    }
    r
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
    plugins::load(&st)?;
    let s = Settings::load(&st.db);
    *st.settings.write().unwrap_or_else(|p| p.into_inner()) = s.clone();
    app.emit("settings", &s)?;
    for w in ["conversations", "tasks", "notes", "models", "activity", "workflows", "reminders", "folders", "calendar", "plugins"] {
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
        "workflows": automation::workflows(&st)?, "calendars": calendar::list(&st)?.into_iter().map(|c| { let t = calendar::export(&st, c.id).map(|x| x.1).unwrap_or_default(); json!({"name": c.name, "ics": t}) }).collect::<Vec<_>>(), "settings": st.cfg(),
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
            "calendars" => {
                for c in calendar::list(&st)? {
                    calendar::remove(&st, c.id)?;
                }
                app.emit("changed", "calendar")?;
                continue;
            }
            "metrics" => "DELETE FROM metrics; DELETE FROM health",
            "workflows" => "DELETE FROM workflows",
            "folders" => "DELETE FROM kb_folders",
            "credentials" => {
                for c in chat::provider_configs(&st)? {
                    credentials::delete(&c.id)?;
                }
                plugins::forget_keys(&st)?;
                app.emit("changed", "plugins")?;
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
    updates::check(&app.state::<AppState>()).await
}
#[tauri::command]
async fn update_prepare(app: AppHandle) -> R<String> {
    Ok(updates::prepare(&app).await?.version)
}
#[tauri::command]
fn update_ready(st: State<AppState>) -> Option<String> {
    updates::ready(&st).map(|r| r.version)
}
#[tauri::command]
async fn update_install(app: AppHandle) -> R<()> {
    updates::install(app).await
}
/// The page of the Microsoft Store that brings new versions.
#[tauri::command]
fn store_updates() -> R<()> {
    tools::shell_open("ms-windows-store://downloadsandupdates")
}
#[tauri::command]
fn link_open(app: AppHandle, url: String) -> R<()> {
    tools::open_url(&app, &url).map(|_| ())
}

// languages
#[tauri::command]
async fn language_pack(app: AppHandle, code: String) -> R<String> {
    Ok(languages::pack(&app.state::<AppState>(), &code))
}
#[tauri::command]
async fn language_info(app: AppHandle) -> R<Vec<languages::Info>> {
    Ok(languages::info(&app.state::<AppState>()))
}
#[tauri::command]
async fn language_texts(app: AppHandle, code: String, find: String) -> R<Vec<languages::Text>> {
    Ok(languages::texts(&app.state::<AppState>(), &code, &find))
}
#[tauri::command]
fn language_correct(app: AppHandle, code: String, key: String, text: String) -> R<()> {
    languages::correct(&app, &code, &key, &text)
}
#[tauri::command]
async fn language_improve(app: AppHandle, code: String, everything: bool) -> R<usize> {
    languages::improve(app, code, everything).await
}
#[tauri::command]
fn language_reset(app: AppHandle, code: String) -> R<()> {
    languages::reset(&app, &code)
}
#[tauri::command]
async fn language_save(app: AppHandle, code: String) -> R<bool> {
    let text = languages::file(&app.state::<AppState>(), &code);
    let Some(p) = save_dialog(&app, &format!("nexus-{code}.json"), ("Language", &["json"])).await? else { return Ok(false) };
    std::fs::write(p, text)?;
    Ok(true)
}
#[tauri::command]
async fn language_read(app: AppHandle) -> R<Option<(String, usize)>> {
    let Some(p) = pick(&app, "Language", &["json"]).await?.into_iter().next() else { return Ok(None) };
    if std::fs::metadata(&p)?.len() > 5_000_000 {
        return Err(Error::invalid("That is not a language file of NEXUS."));
    }
    languages::read(&app, &ics::decode(&std::fs::read(p)?)).map(Some)
}

// calendars
#[tauri::command]
fn calendar_list(st: State<AppState>) -> R<Value> {
    Ok(json!({"calendars": calendar::list(&st)?, "countries": calendar::COUNTRIES.split(' ').collect::<Vec<_>>(), "country": calendar::country()}))
}
#[tauri::command]
async fn calendar_events(app: AppHandle, from: i64, to: i64) -> R<Vec<calendar::Shown>> {
    tauri::async_runtime::spawn_blocking(move || calendar::between(&app.state::<AppState>(), from, to, false)).await?
}
#[tauri::command]
async fn calendar_search(app: AppHandle, text: String) -> R<Vec<calendar::Shown>> {
    tauri::async_runtime::spawn_blocking(move || calendar::search(&app.state::<AppState>(), &text)).await?
}
fn calendar_changed<T>(app: &AppHandle, r: R<T>) -> R<T> {
    if r.is_ok() {
        app.emit("changed", "calendar")?;
    }
    r
}
#[tauri::command]
fn calendar_new(app: AppHandle, name: String) -> R<i64> {
    calendar_changed(&app, calendar::new(&app.state::<AppState>(), &name))
}
#[tauri::command]
fn calendar_change(app: AppHandle, id: i64, patch: calendar::Change) -> R<()> {
    calendar_changed(&app, calendar::change(&app.state::<AppState>(), id, &patch))
}
#[tauri::command]
fn calendar_remove(app: AppHandle, id: i64) -> R<()> {
    calendar_changed(&app, calendar::remove(&app.state::<AppState>(), id))
}
#[tauri::command]
fn event_save(app: AppHandle, event: calendar::Draft) -> R<i64> {
    calendar_changed(&app, calendar::save(&app.state::<AppState>(), &event))
}
#[tauri::command]
fn event_delete(app: AppHandle, id: i64, key: Option<i64>) -> R<String> {
    calendar_changed(&app, calendar::delete(&app.state::<AppState>(), id, key))
}
#[tauri::command]
fn event_copy(app: AppHandle, id: i64) -> R<i64> {
    calendar_changed(&app, calendar::copy(&app.state::<AppState>(), id))
}
async fn pick(app: &AppHandle, name: &'static str, kinds: &'static [&'static str]) -> R<Vec<PathBuf>> {
    let d = app.dialog().clone();
    let files = tauri::async_runtime::spawn_blocking(move || d.file().add_filter(name, kinds).blocking_pick_files()).await?.unwrap_or_default();
    Ok(files.into_iter().filter_map(|f| f.into_path().ok()).collect())
}
#[tauri::command]
async fn calendar_pick(app: AppHandle) -> R<Vec<calendar::Found>> {
    let paths = pick(&app, "Calendar", &["ics", "ical", "ifb", "icalendar", "zip"]).await?;
    if paths.is_empty() {
        return Ok(vec![]);
    }
    tauri::async_runtime::spawn_blocking(move || calendar::read(&app.state::<AppState>(), paths)).await?
}
#[tauri::command]
async fn calendar_import(app: AppHandle, token: u64, name: String, target: Option<i64>) -> R<Value> {
    let a = app.clone();
    let r = tauri::async_runtime::spawn_blocking(move || calendar::import(&a.state::<AppState>(), token, &name, target)).await?;
    let (id, new, renewed) = calendar_changed(&app, r)?;
    activity::info(&app, "user", "task", "calendar", "Calendar imported", format!("{} events", new + renewed));
    Ok(json!({"id": id, "new": new, "renewed": renewed}))
}
#[tauri::command]
async fn calendar_subscribe(app: AppHandle, url: String, name: String) -> R<i64> {
    let r = calendar::subscribe(&app.state::<AppState>(), &url, &name).await;
    calendar_changed(&app, r)
}
#[tauri::command]
async fn calendar_holidays(app: AppHandle, country: String, name: String) -> R<i64> {
    let r = calendar::add_holidays(&app.state::<AppState>(), &country, &name).await;
    calendar_changed(&app, r)
}
#[tauri::command]
async fn calendar_sync(app: AppHandle, id: Option<i64>) -> R<usize> {
    calendar::sync(&app, id, 0).await
}
#[tauri::command]
async fn calendar_export(app: AppHandle, id: i64) -> R<bool> {
    let (name, text) = calendar::export(&app.state::<AppState>(), id)?;
    let name: String = name.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect();
    let Some(p) = save_dialog(&app, &format!("{}.ics", if name.trim().is_empty() { "calendar" } else { name.trim() }), ("Calendar", &["ics"])).await? else { return Ok(false) };
    std::fs::write(p, text)?;
    Ok(true)
}

// plugins
#[tauri::command]
async fn plugins_list(app: AppHandle) -> R<Value> {
    // Looking into the store of keys takes a moment for each plugin.
    tauri::async_runtime::spawn_blocking(move || Ok(json!({"installed": plugins::list(&app.state::<AppState>())?, "catalog": plugins::catalog()}))).await?
}
#[tauri::command]
async fn plugin_add(app: AppHandle, id: String) -> R<String> {
    plugins::add_built_in(&app, &id).await
}
/// What a file, a text or an address contains. Nothing is added before the user has seen it.
#[tauri::command]
fn plugin_read(text: String) -> R<Vec<plugins::Manifest>> {
    plugins::understand(&text)
}
#[tauri::command]
async fn plugin_pick(app: AppHandle) -> R<Option<String>> {
    let Some(p) = pick(&app, "Plugin", &["json", "nexusplugin", "txt"]).await?.into_iter().next() else { return Ok(None) };
    if std::fs::metadata(&p)?.len() > 2_000_000 {
        return Err(Error::invalid("That file is too large for a plugin."));
    }
    Ok(Some(ics::decode(&std::fs::read(p)?)))
}
#[tauri::command]
async fn plugin_install(app: AppHandle, manifest: plugins::Manifest, source: String, text: Option<String>) -> R<String> {
    let source = if source == "own" { "own" } else if manifest.server.is_some() { "server" } else { "file" };
    let values = text.map(|t| plugins::foreign_values(&t, &manifest.name)).unwrap_or_default();
    let id = plugins::add(&app, manifest, source).await?;
    if !values.is_empty() {
        let c = serde_json::from_value(json!({"options": values}))?;
        // The plugin is there. Whether its server answers is shown beside it.
        let _ = plugins::change(&app, &id, c).await;
    }
    Ok(id)
}
#[tauri::command]
async fn plugin_change(app: AppHandle, id: String, patch: plugins::Change) -> R<()> {
    plugins::change(&app, &id, patch).await
}
#[tauri::command]
async fn plugin_remove(app: AppHandle, id: String) -> R<()> {
    plugins::remove(&app, &id).await
}
#[tauri::command]
async fn plugin_refresh(app: AppHandle, id: String) -> R<()> {
    let r = plugins::refresh(&app, &id).await;
    app.emit("changed", "plugins")?;
    r
}
#[tauri::command]
async fn plugin_search(app: AppHandle, text: String) -> R<Vec<plugins::Manifest>> {
    plugins::search(&app.state::<AppState>(), &text).await
}
#[tauri::command]
async fn plugin_try(app: AppHandle, manifest: plugins::Manifest, args: Value, options: std::collections::BTreeMap<String, String>) -> R<String> {
    plugins::attempt(&app.state::<AppState>(), manifest, &args, &options).await
}
#[tauri::command]
async fn plugin_save(app: AppHandle, id: String) -> R<bool> {
    let (name, text) = plugins::file(&app.state::<AppState>(), &id)?;
    let Some(p) = save_dialog(&app, &name, ("Plugin", &["json"])).await? else { return Ok(false) };
    std::fs::write(p, text)?;
    Ok(true)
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

/// The command in `--do=name`, if it is one of the known ones.
fn asked_for(args: impl IntoIterator<Item = String>) -> Option<&'static str> {
    let a = args.into_iter().find_map(|a| a.strip_prefix("--do=").map(str::to_string))?;
    hotkeys::GLOBAL.iter().find(|g| **g == a).copied()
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
        None => match package::data_dir() {
            Some(d) => d,
            None => h.path().app_local_data_dir()?,
        },
    };
    std::fs::create_dir_all(&dir)?;
    app.manage(lock_folder(&dir)?);
    let (db, quarantined) = db::Db::open(&dir.join("nexus.db"))?;
    let st = AppState::new(db, dir.clone());
    let cfg = st.cfg();
    logging::init(dir.join("nexus.log"), cfg.diagnostics);
    conversations::purge(&st)?;
    // Version 1.0 had no automatic choice. Its offline engine is replaced by it only where it was never installed.
    if st.db.get_setting("since")?.is_none() {
        if !quarantined.is_some() && cfg.first_run_done && cfg.stt_engine == "local" && !voice::status(&st).ready {
            let s = Settings { stt_engine: "auto".into(), ..cfg.clone() };
            s.save(&st.db)?;
            *st.settings.write().unwrap_or_else(|p| p.into_inner()) = s;
        }
        st.db.set_setting("since", env!("CARGO_PKG_VERSION"))?;
    }
    updates::tidy(&st);
    if let Some(id) = asked_for(std::env::args()) {
        if !matches!(id, "openApp" | "quickAssistant") {
            let window = match id { "askScreen" | "askClipboard" => "quick", "conversationMode" | "dictateAnywhere" | "writeTools" => "talk", _ => "main" };
            st.pending.lock().unwrap_or_else(|p| p.into_inner()).insert(window.into(), id.into());
        }
    }
    speech::recall(&st);
    if let Err(e) = plugins::load(&st) {
        tracing::warn!("plugins: {}", e.code());
    }
    app.manage(st);
    app.manage(Stash::default());

    // Started for the small window or for the tray, the hidden main window must not ask for the keyboard.
    let quiet = std::env::args().any(|a| a == "--quick" || a == "--minimized" || a == package::STARTUP && cfg.start_minimized);
    if std::env::args().any(|a| matches!(a.as_str(), "--do=conversationMode" | "--do=dictateAnywhere" | "--do=writeTools")) {
        keep_front();
    }
    let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .focused(!quiet)
        .title("NEXUS")
        .inner_size(1678.0, 937.0)
        .min_inner_size(420.0, 420.0)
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
            let _ = app.emit_to("main", "navigate", "new");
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

    let to = h.clone();
    hotkeys::start(move |d| {
        let app = to.clone();
        // Windows are touched only from the thread that owns them.
        let _ = to.run_on_main_thread(move || match d {
            hotkeys::Do::Command(i) => match hotkeys::native(hotkeys::GLOBAL[i]) {
                Ok(false) => outside(&app, hotkeys::GLOBAL[i]),
                Ok(true) => {}
                Err(_) => desktop::beep(false),
            },
            hotkeys::Do::Quit => app.exit(0),
        });
    });
    let keys = h.clone();
    std::thread::spawn(move || {
        if let Err(e) = apply_global_keys(&keys.state::<AppState>().cfg()) {
            activity::warn(&keys, "system", "warning", "alert", "Global shortcut unavailable", e.to_string());
        }
    });
    if let Some(p) = quarantined {
        activity::warn(&h, "system", "warning", "alert", "Damaged data was set aside", format!("A new database was started. The old file is {}", p.display()));
    }
    let to = h.clone();
    control::on_halt(move || {
        for (_, t) in to.state::<AppState>().jobs.lock().unwrap_or_else(|p| p.into_inner()).extract_if(|k, _| k.starts_with("chat-")) {
            t.cancel();
        }
        overlay::clear();
        mic::hush(&to);
        let _ = to.emit("halt", ());
    });
    monitor::start(h.clone());
    automation::start_clock(h.clone());
    calendar::start(h.clone());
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
        let mut minutes = 0u32;
        let mut unseen = 0;
        loop {
            if let Some(c) = st.cfg().default_provider.and_then(|p| chat::provider_config(&st, &p).ok()).filter(|c| c.is_local()) {
                let url = if c.kind == "ollama" { format!("{}/api/version", c.base_url) } else { format!("{}/v1/models", c.base_url.trim_end_matches("/v1")) };
                let ok = if c.kind == engine::ID { !engine::installed(&st).is_empty() } else { st.http.get(url).timeout(std::time::Duration::from_secs(4)).send().await.is_ok() };
                chat::record_health(&st, &c.id, ok);
                let _ = app.emit("changed", "health");
            }
            if minutes.is_multiple_of(360) {
                let a = app.clone();
                tauri::async_runtime::spawn(async move { updates::background(&a).await });
            }
            minutes = minutes.wrapping_add(1);
            // Started for one question by the quick assistant and no longer looked at: do not keep the memory.
            let idle = st.quick_only.load(Ordering::Relaxed) && !st.cfg().close_to_tray && !st.visible.load(Ordering::Relaxed);
            unseen = if idle { unseen + 1 } else { 0 };
            if unseen >= 10 && !meeting::active() && st.jobs.lock().unwrap_or_else(|p| p.into_inner()).is_empty() {
                app.exit(0);
            }
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        }
    });
}

pub fn run() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    match arg.as_str() {
        "--shortcuts" => return hotkeys::listen(),
        "--stop" => return hotkeys::stop_all(),
        "--uninstall" => return hotkeys::uninstall(),
        _ => {}
    }
    let mut builder = tauri::Builder::default();
    // The installed application brings its window forward when it is started twice. Copies with their own data folder
    // (portable, tests) run independently of it.
    if separate_dir().is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if let Some(id) = asked_for(args.iter().cloned()) {
                outside(app, id);
            } else if args.iter().any(|a| a == "--quick") {
                toggle_quick(app);
            } else if !args.iter().any(|a| a == "--minimized" || a == package::STARTUP) {
                show_main(app);
            }
        }));
    }
    let r = builder
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| build(app).map_err(|e| Box::<dyn std::error::Error>::from(e.to_string())))
        .on_window_event(|w, e| {
            let app = w.app_handle();
            match e {
                WindowEvent::CloseRequested { api, .. } => {
                    if w.label() != "main" {
                        api.prevent_close();
                        if let Some(w) = app.get_webview_window(w.label()) {
                            hide_window(&w);
                        }
                    } else {
                        if let Some(m) = app.get_webview_window("main") {
                            save_placement(&m);
                        }
                        if app.state::<AppState>().cfg().close_to_tray {
                            api.prevent_close();
                            let _ = w.hide();
                            mic::leave(app, "main");
                        } else {
                            app.exit(0);
                        }
                    }
                    update_visibility(app);
                }
                WindowEvent::Resized(_) | WindowEvent::Focused(_) => update_visibility(app),
                WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
                    let (app, paths, label) = (app.clone(), paths.clone(), w.label().to_string());
                    // Calendar files are meant for the calendar and not for a question.
                    if label == "main" && !paths.is_empty() && paths.iter().all(|p| calendar::is_file(p)) {
                        tauri::async_runtime::spawn_blocking(move || {
                            let _ = match calendar::read(&app.state::<AppState>(), paths) {
                                Ok(f) => app.emit_to(label, "calendar-files", f),
                                Err(e) => app.emit_to(label, "calendar-files", json!({"error": e.to_string()})),
                            };
                        });
                        return;
                    }
                    tauri::async_runtime::spawn_blocking(move || {
                        let v = stash(&app, paths);
                        let _ = app.emit_to(label, "dropped", v);
                    });
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            pending_command, desktop_shortcut, talk_size, talk_keep, ready, window_action, app_info, settings_get, settings_set, metrics_now, metrics_history, hardware_info, processes, volumes, system_check,
            activity_list, activity_clear, activity_export, conversations_list, conversation_update, conversation_delete, conversation_clear,
            conversation_branch, conversation_export, messages_list, chat_stats, attachments_pick, attachment_drop, chat_send, chat_cancel,
            chat_regenerate, chat_edit, chat_compare, approval_answer, tools_list, providers_list, provider_kinds, provider_save, provider_delete,
            provider_models, ai_status, local_discover, local_recommend, local_install, local_remove, local_import, runtime_install, job_cancel,
            language_pack, language_info, language_texts, language_correct, language_improve, language_reset, language_save, language_read,
            calendar_list, calendar_events, calendar_search, calendar_new, calendar_change, calendar_remove, event_save, event_delete, event_copy, calendar_pick, calendar_import, calendar_subscribe, calendar_holidays, calendar_sync, calendar_export,
            plugins_list, plugin_add, plugin_read, plugin_pick, plugin_install, plugin_change, plugin_remove, plugin_refresh, plugin_search, plugin_try, plugin_save,
            setup_check, setup_find, setup_connect, engine_install, engine_choose, engine_remove,
            tasks_list, task_add, task_set, reminders_list, reminder_add, items_list, item_save, item_delete, workflows_list, workflow_save,
            workflow_run, apps_list, folders_list, folder_add, folder_remove, index, knowledge_search, document_open, model_dir_add, voice_status,
            voice_install, mic_open, mic_feed, mic_close, mic_words, mouth_take, mouth_done, data_backup, data_restore, data_export, data_clear, updates_check, update_install, store_updates, link_open, calendar_open,
            update_prepare, update_ready, speech_options, speech_order, speech_say, speech_slow, voice_packs, voice_pack_install, voice_pack_remove, natural_voices, natural_say, avatar_get, avatar_choose, avatar_set, message_star, starred_list, insights,
            briefing, weather, health, recycle_bin_empty, windows_settings, focus_start, focus_end, screen_attach, clipboard_text, helper_marked, helper_work, helper_put, dictated, meeting_state, meeting_do, preview_open, preview_bytes, preview_entry, preview_page, preview_words, preview_outside, preview_cut
        ])
        .build(tauri::generate_context!());
    match r {
        Ok(app) => app.run(|app, e| {
            if let tauri::RunEvent::Exit = e {
                if let Some(st) = app.try_state::<AppState>() {
                    for (_, t) in st.jobs.lock().unwrap_or_else(|p| p.into_inner()).drain() {
                        t.cancel();
                    }
                    natural::close();
                    engine::stop();
                    plugins::stop_all();
                    updates::install_on_exit(&st);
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
    /// The small window of 1.3 could neither be moved nor closed and heard no answer, because this list did not name it.
    #[test]
    fn every_window_has_its_rights() {
        let c: serde_json::Value = serde_json::from_str(include_str!("../capabilities/main.json")).unwrap();
        let named: Vec<&str> = c["windows"].as_array().unwrap().iter().filter_map(|w| w.as_str()).collect();
        let code = concat!(include_str!("lib.rs"), "");
        let made: Vec<&str> = code.split("WebviewWindowBuilder::new(").skip(1).filter_map(|x| x.split('"').nth(1)).filter(|n| n.chars().all(|c| c.is_ascii_lowercase())).collect();
        assert!(made.len() >= 3, "{made:?}");
        assert!(made.iter().all(|m| named.contains(m)), "{made:?} {named:?}");
        for right in ["core:event:allow-listen", "core:window:allow-start-dragging"] {
            assert!(c["permissions"].as_array().unwrap().iter().any(|p| p == right));
        }
    }
    #[test]
    fn the_small_window_can_always_be_reached() {
        let two = [[0, 0, 1920, 1040], [1920, 0, 3840, 1040]];
        assert_eq!(super::inside(&two, [100, 100, 330, 150]), (100, 100));
        assert_eq!(super::inside(&two, [1800, 1000, 330, 150]), (1920, 890));
        // The second screen was unplugged
        assert_eq!(super::inside(&two[..1], [3000, 500, 330, 150]), (1590, 500));
        assert_eq!(super::inside(&two, [-500, -80, 330, 150]), (0, 0));
    }
    #[test]
    fn a_busy_service_is_not_offline() {
        use super::ai_state as s;
        assert_eq!([s(false, Some((true, 9_999_999))), s(false, Some((false, 5_000))), s(false, Some((false, 200_000))), s(true, Some((false, 5_000))), s(true, None)], ["online", "busy", "unknown", "offline", "unknown"]);
    }
    #[test]
    fn only_real_pictures_become_a_profile_picture() {
        use base64::{prelude::BASE64_STANDARD, Engine};
        let d = |mime: &str, b: &[u8]| format!("data:{mime};base64,{}", BASE64_STANDARD.encode(b));
        assert!(super::valid_avatar(&d("image/png", b"\x89PNG....")) && super::valid_avatar(&d("image/jpeg", b"\xFF\xD8\xFF....")));
        assert!(!super::valid_avatar(&d("image/svg+xml", b"<svg/>")) && !super::valid_avatar(&d("image/png", b"<html>")) && !super::valid_avatar("https://x"));
    }
}
