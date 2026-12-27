//! The shortcuts that work in every application, such as open NEXUS, the quick assistant, or a screenshot.
//!
//! Windows delivers a global shortcut only to a running program. So that they also work while NEXUS is closed, a tiny
//! second copy of the program (`--shortcuts`, a few megabytes, no window, no web view, no network) waits for the keys
//! and starts NEXUS when they are pressed. While NEXUS runs, that copy only passes the key press on. A few of them, such
//! as muting the sound, need no window. The copy carries them out itself.
//! With the setting off, NEXUS listens itself and nothing stays behind when it closes.
use crate::error::{Error, Result};
use std::{
    cell::RefCell,
    os::windows::process::CommandExt,
    path::Path,
    sync::OnceLock,
    time::{Duration, Instant},
};
use windows::{
    core::{HSTRING, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{GetKeyboardLayout, MapVirtualKeyW, RegisterHotKey, ToUnicodeEx, UnregisterHotKey, MAPVK_VK_TO_VSC, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT},
            WindowsAndMessaging::{
                AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowW, GetMessageW, GetWindowThreadProcessId, PostMessageW, PostQuitMessage,
                RegisterClassW, SendMessageTimeoutW, MSG, SMTO_ABORTIFHUNG, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE, WM_DESTROY, WM_ENDSESSION, WM_HOTKEY, WNDCLASSW,
            },
        },
    },
};

const KEY: &str = r"Software\emmynshuti1\NEXUS Command Center";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "NEXUS Command Center Shortcuts";
/// Read by the installer, which has to stop the listener before it replaces the program.
const FLAG: &str = "ShortcutListener";
const LIST: &str = "Shortcuts";
const MSG_RELOAD: u32 = WM_APP + 1;
const MSG_DO: u32 = WM_APP + 2;

/// Shortcuts of this kind by the name of their command. The order is the number under which Windows reports them.
pub const GLOBAL: &[&str] = &["openApp", "quickAssistant", "talkAnywhere", "askScreen", "askClipboard", "quickNote", "quickTask", "briefingAnywhere", "focusAnywhere", "systemAnywhere", "saveScreenshot", "muteSound", "playPause", "keepOnTop", "stopVoice", "conversationMode", "dictateAnywhere", "writeTools"];
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Do {
    Command(usize),
    Quit,
}
impl Do {
    fn code(self) -> usize {
        match self { Do::Command(i) => i, Do::Quit => 1000 }
    }
    fn from(code: usize) -> Self {
        if code < GLOBAL.len() { Do::Command(code) } else { Do::Quit }
    }
}
/// Commands without a window. True when `id` was one of them.
pub fn native(id: &str) -> Result<bool> {
    use crate::desktop as d;
    match id {
        "saveScreenshot" => {
            crate::actions::save_screenshot_in(&d::pictures()?)?;
            d::beep(true);
        }
        "muteSound" => d::set_mute(!d::volume()?.1)?,
        "playPause" => d::media("play_pause")?,
        "keepOnTop" => {
            d::toggle_top()?;
            d::beep(true);
        }
        _ => return Ok(false),
    }
    Ok(true)
}
#[derive(Clone, Copy, PartialEq)]
enum Role {
    Listener,
    Main,
}
type Handler = Box<dyn Fn(Do)>;
thread_local! {
    static ROLE: RefCell<Option<(Role, Handler)>> = const { RefCell::new(None) };
    static STARTED: RefCell<Option<Instant>> = const { RefCell::new(None) };
}

/// Copies with their own data folder get their own names, so tests and the portable edition never meet the installed one.
fn suffix() -> &'static str {
    static S: OnceLock<String> = OnceLock::new();
    S.get_or_init(|| {
        crate::separate_dir().map_or(String::new(), |d| {
            use sha2::{Digest, Sha256};
            let h = Sha256::digest(d.to_string_lossy().to_lowercase().as_bytes());
            format!(" {:02x}{:02x}{:02x}{:02x}", h[0], h[1], h[2], h[3])
        })
    })
}
fn class(r: Role) -> HSTRING {
    HSTRING::from(format!("NexusCommandCenter{}{}", if r == Role::Main { "Main" } else { "Shortcuts" }, suffix()))
}
fn window(r: Role) -> Option<HWND> {
    unsafe { FindWindowW(&class(r), PCWSTR::null()) }.ok().filter(|h| !h.is_invalid())
}

/// "Ctrl+Alt+Space" as Windows wants it.
pub fn parse(keys: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut m = HOT_KEY_MODIFIERS(0);
    let mut parts: Vec<&str> = keys.split('+').collect();
    // "Ctrl++" ends in the plus key itself
    if keys.ends_with("++") {
        parts.truncate(parts.len() - 2);
        parts.push("+");
    }
    let key = parts.pop()?;
    for p in parts {
        m |= match p.to_ascii_lowercase().as_str() {
            "ctrl" => MOD_CONTROL,
            "alt" => MOD_ALT,
            "shift" => MOD_SHIFT,
            _ => return None,
        };
    }
    let k = key.to_ascii_uppercase();
    let c = k.chars().next()?;
    let f = k.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=24).contains(n));
    let vk = match (k.as_str(), k.chars().count()) {
        (_, 1) if c.is_ascii_alphanumeric() => c as u32,
        _ if f.is_some() => 0x6F + f?,
        ("SPACE", _) => 0x20, ("ENTER", _) => 0x0D, ("TAB", _) => 0x09, ("BACKSPACE", _) => 0x08, ("ESCAPE", _) => 0x1B,
        ("PAGEUP", _) => 0x21, ("PAGEDOWN", _) => 0x22, ("END", _) => 0x23, ("HOME", _) => 0x24,
        ("ARROWLEFT", _) => 0x25, ("ARROWUP", _) => 0x26, ("ARROWRIGHT", _) => 0x27, ("ARROWDOWN", _) => 0x28,
        ("INSERT", _) => 0x2D, ("DELETE", _) => 0x2E,
        (";", _) => 0xBA, ("=" | "+", _) => 0xBB, (",", _) => 0xBC, ("-", _) => 0xBD, (".", _) => 0xBE, ("/", _) => 0xBF, ("`", _) => 0xC0, ("[", _) => 0xDB, ("\\", _) => 0xDC, ("]", _) => 0xDD, ("'", _) => 0xDE,
        _ => return None,
    };
    // A bare letter would swallow normal typing everywhere.
    if m.0 & (MOD_CONTROL.0 | MOD_ALT.0) == 0 && f.is_none() { None } else { Some((m, vk)) }
}

/// Keys per entry of `GLOBAL`. Version 1.1 stored only the first two, each under its own name.
fn saved() -> Vec<String> {
    let k = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(format!("{KEY}{}", suffix()));
    let get = |n: &str| k.as_ref().ok().and_then(|k| k.get_value::<String, _>(n).ok());
    match get(LIST) {
        Some(l) => decode(&l),
        None => GLOBAL.iter().map(|g| match *g { "openApp" => get("OpenShortcut"), "quickAssistant" => get("QuickShortcut"), _ => None }.unwrap_or_default()).collect(),
    }
}
/// "openApp=Alt+N;muteSound=Ctrl+Alt+M", in any order. Unknown names are left out.
fn decode(list: &str) -> Vec<String> {
    GLOBAL.iter().map(|g| list.split(';').find_map(|x| x.split_once('=').filter(|p| p.0 == *g).map(|p| p.1.replace("%3B", ";"))).unwrap_or_default()).collect()
}
fn encode(keys: &[String]) -> String {
    GLOBAL.iter().zip(keys).filter(|x| !x.1.is_empty()).map(|(g, k)| format!("{g}={}", k.replace(';', "%3B"))).collect::<Vec<_>>().join(";")
}
/// On many keyboards AltGr, which Windows reports as Ctrl+Alt, types a character such as the euro sign. A shortcut on
/// such a key would make that character impossible to type.
fn types_a_character(m: HOT_KEY_MODIFIERS, vk: u32) -> bool {
    if m != MOD_CONTROL | MOD_ALT || vk == 0x20 {
        return false;
    }
    let mut state = [0u8; 256];
    for k in [0x11usize, 0x12, 0xA2, 0xA5] {
        state[k] = 0x80;
    }
    let mut out = [0u16; 8];
    // The flag 4 keeps the state of accent keys as it is.
    let n = unsafe { ToUnicodeEx(vk, MapVirtualKeyW(vk, MAPVK_VK_TO_VSC), &state, &mut out, 4, Some(GetKeyboardLayout(0))) };
    n != 0 && out[0] >= 0x20
}
/// Registers the shortcuts for this window. The result has one bit per shortcut that could not be registered.
fn register(h: HWND, on: bool) -> isize {
    let mut failed = 0;
    for (i, keys) in saved().iter().enumerate() {
        unsafe {
            let _ = UnregisterHotKey(Some(h), i as i32 + 1);
            if on && !keys.is_empty() {
                let ok = parse(keys).is_some_and(|(m, vk)| !types_a_character(m, vk) && RegisterHotKey(Some(h), i as i32 + 1, m | MOD_NOREPEAT, vk).is_ok());
                failed |= isize::from(!ok) << i;
            }
        }
    }
    failed
}

unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let act = |d: Do| ROLE.with(|r| if let Some((_, f)) = r.borrow().as_ref() { f(d) });
    match msg {
        WM_HOTKEY => act(Do::from(w.0.saturating_sub(1))),
        MSG_RELOAD => return LRESULT(register(h, w.0 == 1)),
        MSG_DO => act(Do::from(w.0)),
        // The installer or the end of the session. Only the listener may be closed like this.
        WM_CLOSE | WM_DESTROY => PostQuitMessage(0),
        WM_ENDSESSION if w.0 != 0 => PostQuitMessage(0),
        _ => return DefWindowProcW(h, msg, w, l),
    }
    LRESULT(0)
}

fn serve(role: Role, handler: Handler, ready: impl FnOnce()) -> Result<()> {
    unsafe {
        let name = class(role);
        let inst = GetModuleHandleW(PCWSTR::null())?;
        let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: PCWSTR(name.as_ptr()), ..Default::default() };
        RegisterClassW(&c);
        ROLE.with(|r| *r.borrow_mut() = Some((role, handler)));
        let h = CreateWindowExW(WINDOW_EX_STYLE(0), &name, &name, WINDOW_STYLE(0), 0, 0, 0, 0, None, None, Some(inst.into()), None)?;
        if role == Role::Listener {
            register(h, true);
        }
        ready();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            DispatchMessageW(&m);
        }
        register(h, false);
    }
    Ok(())
}

/// Hands a request to a running NEXUS and lets it come to the front. False when NEXUS is not running.
fn forward(d: Do) -> bool {
    let Some(h) = window(Role::Main) else { return false };
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        // The process that received the key press may pass on its right to the foreground.
        let _ = AllowSetForegroundWindow(pid);
        PostMessageW(Some(h), MSG_DO, WPARAM(d.code()), LPARAM(0)).is_ok()
    }
}

/// `NEXUS.exe --shortcuts`: the small background copy.
pub fn listen() {
    if window(Role::Listener).is_some() {
        return;
    }
    let act = |d: Do| {
        let Do::Command(i) = d else { return };
        // Sound, music and windows take a moment, and the next key press must not wait for them.
        if matches!(GLOBAL[i], "saveScreenshot" | "muteSound" | "playPause" | "keepOnTop") {
            std::thread::spawn(move || if native(GLOBAL[i]).is_err() { crate::desktop::beep(false) });
            return;
        }
        // Silencing something that does not run must not start it.
        if forward(d) || GLOBAL[i] == "stopVoice" {
            return;
        }
        // Starting takes a moment, and people press twice.
        let recent = STARTED.with(|s| s.replace(Some(Instant::now()))).is_some_and(|t| t.elapsed() < Duration::from_secs(4));
        if !recent {
            if let Ok(exe) = std::env::current_exe() {
                let quick = matches!(GLOBAL[i], "quickAssistant" | "askScreen" | "askClipboard" | "conversationMode");
                let _ = std::process::Command::new(exe).args([if quick { "--quick" } else { "--open" }, &format!("--do={}", GLOBAL[i])]).spawn();
            }
        }
    };
    let _ = serve(Role::Listener, Box::new(act), || {});
}
/// `NEXUS.exe --stop`: used by the installer before it replaces or removes the program.
pub fn stop_all() {
    forward(Do::Quit);
    close_listener();
    let end = Instant::now() + Duration::from_secs(8);
    while Instant::now() < end && (window(Role::Main).is_some() || window(Role::Listener).is_some()) {
        std::thread::sleep(Duration::from_millis(100));
    }
}
/// `NEXUS.exe --uninstall`: removes the start entries the application made.
pub fn uninstall() {
    stop_all();
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    if let Ok(k) = hkcu.open_subkey_with_flags(RUN, winreg::enums::KEY_SET_VALUE) {
        let _ = k.delete_value(RUN_NAME);
        let _ = k.delete_value(crate::RUN_NAME);
    }
    if let Ok(k) = hkcu.open_subkey_with_flags(KEY, winreg::enums::KEY_SET_VALUE) {
        for v in [FLAG, LIST, "OpenShortcut", "QuickShortcut"] {
            let _ = k.delete_value(v);
        }
    }
}
fn close_listener() {
    if let Some(h) = window(Role::Listener) {
        let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

/// Gives the running application its address for the listener.
pub fn start(handler: impl Fn(Do) + Send + 'static) {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        if let Err(e) = serve(Role::Main, Box::new(handler), move || { let _ = tx.send(()); }) {
            tracing::error!("shortcuts: {}", e.code());
        }
    });
    let _ = rx.recv_timeout(Duration::from_secs(3));
}

fn ask(h: HWND, on: bool) -> Option<isize> {
    let mut out = 0usize;
    let r = unsafe { SendMessageTimeoutW(h, MSG_RELOAD, WPARAM(usize::from(on)), LPARAM(0), SMTO_ABORTIFHUNG, 3000, Some(&mut out)) };
    (r.0 != 0).then_some(out as isize)
}

/// Applies the settings. `keys` belongs to `GLOBAL`. An error names the shortcuts another application already owns.
pub fn sync(keys: &[String], background: bool) -> Result<()> {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let (k, _) = hkcu.create_subkey(format!("{KEY}{}", suffix()))?;
    if let Some(v) = keys.iter().find(|v| !v.is_empty() && parse(v).is_none()) {
        return Err(Error::invalid(format!("{v} cannot be used in every application. Use Ctrl or Alt with another key.")));
    }
    k.set_value(LIST, &encode(keys))?;
    // Read by version 1.1, in case someone goes back to it.
    for (n, v) in [("OpenShortcut", 0), ("QuickShortcut", 1)] {
        k.set_value(n, keys.get(v).unwrap_or(&String::new()))?;
    }
    let exe = std::env::current_exe()?;
    let installed = suffix().is_empty();
    if background {
        if let Some(h) = window(Role::Main) {
            ask(h, false);
        }
        if installed {
            k.set_value(FLAG, &1u32)?;
            if crate::package::from_store() {
                // Whoever forbade it in Windows still has the shortcuts until the next restart.
                if let Err(e) = crate::package::set_startup(crate::package::SHORTCUTS, true) {
                    tracing::warn!("shortcuts: {}", e.code());
                }
            } else {
                hkcu.create_subkey(RUN)?.0.set_value(RUN_NAME, &format!("\"{}\" --shortcuts", exe.display()))?;
            }
        }
        if window(Role::Listener).is_none() {
            spawn_listener(&exe)?;
        }
    } else {
        close_listener();
        if installed {
            let _ = k.delete_value(FLAG);
            if crate::package::from_store() {
                let _ = crate::package::set_startup(crate::package::SHORTCUTS, false);
            } else {
                let _ = hkcu.create_subkey(RUN)?.0.delete_value(RUN_NAME);
            }
        }
        // Its registrations must be gone before this process asks for the same keys.
        for _ in 0..30 {
            if window(Role::Listener).is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    let h = window(if background { Role::Listener } else { Role::Main }).ok_or_else(|| Error::Other("The shortcut service did not start.".into()))?;
    let failed = ask(h, true).ok_or_else(|| Error::Other("The shortcut service did not answer.".into()))?;
    let bad: Vec<&str> = keys.iter().enumerate().filter(|(i, _)| failed & (1 << i) != 0).map(|x| x.1.as_str()).collect();
    if bad.is_empty() { Ok(()) } else { Err(Error::invalid(format!("{} cannot be used in every application. Another program may already have it, or your keyboard needs it to type a character. You can choose other keys in Settings, Keyboard Shortcuts.", bad.join(", ")))) }
}
fn spawn_listener(exe: &Path) -> Result<()> {
    const DETACHED: u32 = 0x0000_0008 | 0x0000_0200;
    std::process::Command::new(exe).arg("--shortcuts").creation_flags(DETACHED).spawn()?;
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(50));
        if window(Role::Listener).is_some() {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys() {
        assert_eq!(parse("Alt+N"), Some((MOD_ALT, 0x4E)));
        assert_eq!(parse("Ctrl+Alt+Space"), Some((MOD_CONTROL | MOD_ALT, 0x20)));
        assert_eq!(parse("F9"), Some((HOT_KEY_MODIFIERS(0), 0x78)));
        assert_eq!(parse("Ctrl++"), Some((MOD_CONTROL, 0xBB)));
        for bad in ["N", "Shift+N", "", "Alt+", "Win+N", "Ctrl+Foo", "Ctrl+F99"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
    #[test]
    fn the_list_survives_the_registry() {
        let mut k = vec![String::new(); GLOBAL.len()];
        (k[0], k[11], k[14]) = ("Alt+N".into(), "Ctrl+;".into(), "Ctrl+=".into());
        assert_eq!(decode(&encode(&k)), k);
        assert_eq!(decode("future=Alt+Z;openApp=F9")[0], "F9");
        assert_eq!([Do::from(3), Do::from(1000), Do::from(Do::Command(14).code())], [Do::Command(3), Do::Quit, Do::Command(14)]);
    }
    #[test]
    fn the_defaults_can_be_registered() {
        let d = crate::settings::default_shortcuts();
        for g in GLOBAL {
            assert!(parse(&d[*g]).is_some(), "{g}");
        }
        assert!(GLOBAL.len() < 31, "one bit each");
    }
}
