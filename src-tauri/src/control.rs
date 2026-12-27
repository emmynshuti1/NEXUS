//! Reading and operating other programs, the way a person does it: with the names of buttons and fields, the mouse and
//! the keyboard.
//!
//! - The user always wins. A real movement of the mouse or a real key pauses NEXUS until it is quiet again, and pressing
//!   Esc twice stops everything.
//! - Password fields, command windows, the registry, password managers and NEXUS itself are never operated.
//! - Buttons that send, buy, delete or publish are asked about every time, see `needs_yes`.
use crate::{
    desktop::{self, Window},
    error::{Error, Result},
    overlay::{self, Kind},
    pictures::{self, Word},
};
use serde_json::Value;
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        mpsc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use windows::{
    core::{Interface, BSTR},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        System::{
            Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED},
            SystemInformation::GetTickCount64,
            Threading::{AttachThreadInput, GetCurrentThreadId},
        },
        UI::{
            Accessibility::*,
            Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
};

// ---------------------------------------------------------------- the user has priority

static LAST_USER: AtomicU64 = AtomicU64::new(0);
static LAST_ESC: AtomicU64 = AtomicU64::new(0);
static ESC_DOWN: AtomicBool = AtomicBool::new(false);
static WATCH_UNTIL: AtomicU64 = AtomicU64::new(0);
static WATCHING: AtomicBool = AtomicBool::new(false);
static HALT: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// What happens when Esc is pressed twice.
pub fn on_halt(f: impl Fn() + Send + Sync + 'static) {
    let _ = HALT.set(Box::new(f));
}
fn now() -> u64 {
    unsafe { GetTickCount64() }
}
/// Notices input that does not come from NEXUS for the next seconds, also from a remote desktop or an aid for typing. Only the time of it is kept, never which keys were pressed.
pub fn watch(seconds: u64) {
    WATCH_UNTIL.fetch_max(now() + seconds * 1000, Relaxed);
    if WATCHING.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(|| unsafe {
        let k = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_hook), None, 0);
        let m = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), None, 0);
        while now() < WATCH_UNTIL.load(Relaxed) {
            MsgWaitForMultipleObjects(None, false, 200, QS_ALLINPUT);
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
        for h in [k, m].into_iter().flatten() {
            let _ = UnhookWindowsHookEx(h);
        }
        WATCHING.store(false, Relaxed);
    });
}
/// The small window is closed. Nothing has to be noticed any more.
pub fn rest() {
    WATCH_UNTIL.store(now() + 1500, Relaxed);
}
unsafe extern "system" fn key_hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
        if k.dwExtraInfo != desktop::MINE {
            let t = now();
            let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            if k.vkCode == u32::from(VK_ESCAPE.0) {
                if down && !ESC_DOWN.swap(true, Relaxed) && t - LAST_ESC.swap(t, Relaxed) < 1000 {
                    LAST_ESC.store(0, Relaxed);
                    if let Some(f) = HALT.get() {
                        // A hook has to answer at once.
                        std::thread::spawn(f);
                    }
                } else if !down {
                    ESC_DOWN.store(false, Relaxed);
                }
            }
            LAST_USER.store(t, Relaxed);
        }
    }
    CallNextHookEx(None, code, w, l)
}
unsafe extern "system" fn mouse_hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 && (*(l.0 as *const MSLLHOOKSTRUCT)).dwExtraInfo != desktop::MINE {
        LAST_USER.store(now(), Relaxed);
    }
    CallNextHookEx(None, code, w, l)
}
fn user_since(t: u64) -> bool {
    LAST_USER.load(Relaxed) > t
}
/// Waits until the user has let go of the mouse and the keyboard for a moment.
fn my_turn() -> Result<()> {
    watch(30);
    let begin = Instant::now();
    while now().saturating_sub(LAST_USER.load(Relaxed)) < 900 && LAST_USER.load(Relaxed) != 0 {
        if begin.elapsed() > Duration::from_secs(45) {
            return Err(Error::Denied("The user is using the mouse or the keyboard, so NEXUS did not interfere. Ask before you go on.".into()));
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    Ok(())
}
fn sign() {
    let x = unsafe { GetSystemMetrics(SM_CXSCREEN) } / 2;
    overlay::show(Kind::Sign, [x, 14, 0, 0], "NEXUS is working here. Press Esc twice to stop.", 5.0);
}

// ---------------------------------------------------------------- one thread that speaks with the programs

#[derive(Clone)]
struct Item {
    el: IUIAutomationElement,
    name: String,
    kind: UIA_CONTROLTYPE_ID,
    rect: RECT,
    value: String,
    password: bool,
    enabled: bool,
    on: Option<bool>,
}
struct Ctx {
    auto: IUIAutomation,
    items: Vec<Item>,
}
type Job = Box<dyn FnOnce(&mut Ctx) + Send>;
static WORKER: Mutex<Option<mpsc::Sender<Job>>> = Mutex::new(None);

fn worker() -> Result<mpsc::Sender<Job>> {
    let mut w = WORKER.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(s) = w.as_ref() {
        return Ok(s.clone());
    }
    let (tx, rx) = mpsc::channel::<Job>();
    let (ok, made) = mpsc::channel();
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let auto: windows::core::Result<IUIAutomation> = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER);
        let auto = match auto {
            Ok(a) => { let _ = ok.send(true); a }
            Err(_) => { let _ = ok.send(false); return }
        };
        // A program that hangs must not hold up NEXUS for long.
        if let Ok(a) = auto.cast::<IUIAutomation2>() {
            let _ = a.SetConnectionTimeout(3000);
            let _ = a.SetTransactionTimeout(6000);
        }
        let mut c = Ctx { auto, items: vec![] };
        while let Ok(j) = rx.recv() {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| j(&mut c)));
        }
    });
    if !made.recv_timeout(Duration::from_secs(10)).unwrap_or(false) {
        return Err(Error::Other("Windows does not allow NEXUS to read other programs.".into()));
    }
    *w = Some(tx.clone());
    Ok(tx)
}
fn on_worker<T: Send + 'static>(f: impl FnOnce(&mut Ctx) -> Result<T> + Send + 'static) -> Result<T> {
    let (tx, rx) = mpsc::channel();
    worker()?.send(Box::new(move |c| { let _ = tx.send(f(c)); })).map_err(|_| Error::Other("Windows did not answer.".into()))?;
    rx.recv_timeout(Duration::from_secs(120)).unwrap_or_else(|_| {
        // Whatever it waits for, the next request gets a fresh thread.
        *WORKER.lock().unwrap_or_else(|p| p.into_inner()) = None;
        Err(Error::Other("That program does not answer.".into()))
    })
}

// ---------------------------------------------------------------- which window

fn mine(w: &Window) -> bool {
    w.pid == std::process::id() || w.program.to_lowercase().starts_with("nexus")
}
/// The window the user works with: the named one, or the one in front that does not belong to NEXUS.
fn target(name: &str) -> Result<Window> {
    if name.trim().is_empty() {
        return desktop::windows().into_iter().find(|w| !mine(w) && !w.minimized).ok_or_else(|| Error::NotFound("No other program is open.".into()));
    }
    let w = desktop::find(name)?;
    if mine(&w) { Err(Error::Denied("NEXUS does not operate itself this way.".into())) } else { Ok(w) }
}
/// Programs that could be used to do anything at all, or that hold secrets.
const NEVER: &[&str] = &[
    "cmd", "powershell", "pwsh", "powershell_ise", "windowsterminal", "wt", "conhost", "openconsole", "wsl", "bash", "mintty", "putty", "regedit", "mmc", "taskschd", "consent", "credentialuibroker", "logonui", "lockapp",
    "keepass", "keepassxc", "1password", "bitwarden", "lastpass", "dashlane", "protonpass", "nordpass", "searchhost", "searchapp", "startmenuexperiencehost",
];
fn allowed(w: &Window) -> Result<()> {
    let p = w.program.to_lowercase();
    if NEVER.contains(&p.as_str()) || (p == "explorer" && matches!(w.title.to_lowercase().as_str(), "run" | "exécuter")) {
        return Err(Error::Denied(format!("NEXUS never operates {}, because commands or secrets could be entered there.", if w.program.is_empty() { &w.title } else { &w.program })));
    }
    Ok(())
}
fn hwnd(w: &Window) -> HWND {
    HWND(w.hwnd as *mut _)
}
/// Brings a window to the front. Windows allows that only to the program that had the last input, so NEXUS makes one
/// that does nothing.
fn front(w: &Window) -> Result<()> {
    let h = hwnd(w);
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        for i in 0..4 {
            let f = GetForegroundWindow();
            let same = |a: HWND, b: HWND| { let (mut p, mut q) = (0, 0); GetWindowThreadProcessId(a, Some(&mut p)); GetWindowThreadProcessId(b, Some(&mut q)); p == q && p != 0 };
            // A menu or a question of the same program is in front of its window, and that is right.
            if f == h || (i > 0 && same(f, h)) {
                return Ok(());
            }
            if i == 0 && same(f, h) && GetWindow(f, GW_OWNER).is_ok_and(|o| o == h) {
                return Ok(());
            }
            send(&[mouse(0, 0, 0, MOUSEEVENTF_MOVE)])?;
            if i < 2 {
                let _ = SetForegroundWindow(h);
            } else {
                let (t, me) = (GetWindowThreadProcessId(f, None), GetCurrentThreadId());
                let _ = AttachThreadInput(me, t, true);
                let _ = BringWindowToTop(h);
                let _ = SetForegroundWindow(h);
                let _ = AttachThreadInput(me, t, false);
            }
            std::thread::sleep(Duration::from_millis(140));
        }
        if GetForegroundWindow() == h { Ok(()) } else { Err(Error::Denied(format!("Windows did not let {} come to the front. It may run as administrator.", w.title))) }
    }
}
/// Everything that must be true before a program is operated.
fn take(name: &str) -> Result<Window> {
    let w = target(name)?;
    allowed(&w)?;
    my_turn()?;
    sign();
    front(&w)?;
    Ok(w)
}

// ---------------------------------------------------------------- mouse and keyboard

fn mouse(x: i32, y: i32, data: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: x, dy: y, mouseData: data as u32, dwFlags: flags, dwExtraInfo: desktop::MINE, ..Default::default() } } }
}
fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    // Arrows and their neighbours are extended keys. Without this flag some programs see the number pad.
    let far = matches!(vk, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT | VK_INSERT | VK_DELETE);
    let mut f = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    if far {
        f |= KEYEVENTF_EXTENDEDKEY;
    }
    let scan = unsafe { MapVirtualKeyW(u32::from(vk.0), MAPVK_VK_TO_VSC) } as u16;
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: f, dwExtraInfo: desktop::MINE, ..Default::default() } } }
}
fn send(all: &[INPUT]) -> Result<()> {
    let n = unsafe { SendInput(all, std::mem::size_of::<INPUT>() as i32) };
    if n as usize == all.len() { Ok(()) } else { Err(Error::Denied("Windows did not accept the input. The program may run as administrator.".into())) }
}
fn chord(keys: &[VIRTUAL_KEY]) -> Result<()> {
    let all: Vec<INPUT> = keys.iter().map(|k| key(*k, false)).chain(keys.iter().rev().map(|k| key(*k, true))).collect();
    send(&all)?;
    std::thread::sleep(Duration::from_millis(60));
    Ok(())
}
fn letter(c: char) -> VIRTUAL_KEY {
    VIRTUAL_KEY(c.to_ascii_uppercase() as u16)
}
fn pointer() -> (i32, i32) {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}
fn jump(x: i32, y: i32) -> Result<()> {
    let (l, t, w, h) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) };
    let n = |v: i32, from: i32, len: i32| (((f64::from(v - from) + 0.5) * 65536.0) / f64::from(len.max(1))) as i32;
    send(&[mouse(n(x, l, w), n(y, t, h), 0, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK)])
}
/// Moves the pointer so that it can be followed with the eyes.
fn glide(x: i32, y: i32) -> Result<()> {
    let (a, b) = pointer();
    let far = f64::from((x - a).pow(2) + (y - b).pow(2)).sqrt();
    let n = (far / 45.0).clamp(1.0, 18.0) as i32;
    let begin = now();
    for i in 1..=n {
        let k = f64::from(i) / f64::from(n);
        let k = k * k * (3.0 - 2.0 * k);
        jump(a + (f64::from(x - a) * k) as i32, b + (f64::from(y - b) * k) as i32)?;
        std::thread::sleep(Duration::from_millis(11));
        if user_since(begin) {
            return Err(taken_over());
        }
    }
    jump(x, y)
}
fn taken_over() -> Error {
    Error::Denied("The user took over the mouse or the keyboard, so NEXUS stopped here. Ask whether to go on.".into())
}
#[derive(Clone, Copy, PartialEq)]
pub enum Click {
    Left,
    Double,
    Right,
    Middle,
}
fn press_at(x: i32, y: i32, how: Click) -> Result<()> {
    glide(x, y)?;
    std::thread::sleep(Duration::from_millis(40));
    let (d, u) = match how { Click::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP), Click::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP), _ => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP) };
    for _ in 0..if how == Click::Double { 2 } else { 1 } {
        send(&[mouse(0, 0, 0, d), mouse(0, 0, 0, u)])?;
        std::thread::sleep(Duration::from_millis(45));
    }
    std::thread::sleep(Duration::from_millis(180));
    Ok(())
}
/// The small window for speaking goes to the other side of the screen when it is in the way.
fn step_aside(w: Option<&Window>) {
    let Some(w) = w else { return };
    let (h, mut r) = (hwnd(w), RECT::default());
    unsafe {
        let floats = GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_TOPMOST.0 as isize != 0;
        if let (true, Ok(()), Ok(a)) = (floats, GetWindowRect(h, &mut r), desktop::main_area()) {
            let x = (a.left + a.right - r.right).clamp(a.left, a.right);
            let _ = SetWindowPos(h, None, x, r.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            std::thread::sleep(Duration::from_millis(120));
        }
    }
}
/// Refuses to press where a program must not be operated, whatever lies on top there.
fn press_safely(x: i32, y: i32, how: Click) -> Result<()> {
    let there = || desktop::window_of(unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) });
    let mut w = there();
    if w.as_ref().is_some_and(mine) {
        step_aside(w.as_ref());
        w = there();
    }
    if let Some(w) = w {
        if mine(&w) {
            return Err(Error::Denied("NEXUS lies on top of that place. It does not operate itself.".into()));
        }
        allowed(&w)?;
    }
    press_at(x, y, how)
}

/// "Ctrl+Shift+S", "Enter", "Alt+Left". The Windows key is not offered, because it opens places where commands run.
pub fn keys(s: &str) -> Result<Vec<VIRTUAL_KEY>> {
    let bad = || Error::invalid(format!("“{s}” is not a key NEXUS presses. Use names such as Enter, Tab, Escape, Down, F5, Ctrl+S or Ctrl+Shift+T."));
    let mut v = vec![];
    let t = s.trim();
    let parts: Vec<&str> = match t.strip_suffix("++") { Some(r) => r.split('+').chain(["+"]).collect(), None => t.split('+').collect() };
    let n = parts.len();
    for (i, p) in parts.iter().enumerate() {
        let k = p.trim().to_lowercase();
        v.push(match k.as_str() {
            "ctrl" | "control" | "strg" if i + 1 < n => VK_CONTROL,
            "alt" if i + 1 < n => VK_MENU,
            "shift" | "maj" if i + 1 < n => VK_SHIFT,
            _ if i + 1 < n => return Err(bad()),
            "enter" | "return" => VK_RETURN, "tab" => VK_TAB, "escape" | "esc" => VK_ESCAPE, "space" => VK_SPACE, "backspace" => VK_BACK, "delete" | "del" => VK_DELETE, "insert" => VK_INSERT,
            "home" => VK_HOME, "end" => VK_END, "pageup" | "page up" => VK_PRIOR, "pagedown" | "page down" => VK_NEXT,
            "up" | "arrowup" => VK_UP, "down" | "arrowdown" => VK_DOWN, "left" | "arrowleft" => VK_LEFT, "right" | "arrowright" => VK_RIGHT, "apps" | "menu" => VK_APPS,
            "+" | "plus" => VK_OEM_PLUS, "-" | "minus" => VK_OEM_MINUS, "," => VK_OEM_COMMA, "." => VK_OEM_PERIOD, "/" => VK_OEM_2,
            k if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() => letter(k.as_bytes()[0] as char),
            k => match k.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=12).contains(n)) { Some(n) => VIRTUAL_KEY(VK_F1.0 + n - 1), None => return Err(bad()) },
        });
    }
    let has = |k| v.contains(&k);
    if has(VK_MENU) && (has(VK_F4) || has(VK_TAB) || has(VK_ESCAPE)) || has(VK_CONTROL) && has(VK_ESCAPE) || has(VK_CONTROL) && has(VK_MENU) && has(VK_DELETE) {
        return Err(Error::Denied("NEXUS closes and changes windows with its own actions, not with these keys.".into()));
    }
    Ok(v)
}
/// Types like a person, only faster. It ends when another window comes to the front or the user takes over.
fn write(text: &str) -> Result<()> {
    let (begin, h) = (now(), unsafe { GetForegroundWindow() });
    let units: Vec<char> = text.replace("\r\n", "\n").chars().collect();
    for (i, part) in units.chunks(24).enumerate() {
        let mut v = vec![];
        for c in part {
            match c {
                '\n' => v.extend([key(VK_RETURN, false), key(VK_RETURN, true)]),
                '\t' => v.extend([key(VK_TAB, false), key(VK_TAB, true)]),
                c => for u in c.encode_utf16(&mut [0; 2]) {
                    for up in [false, true] {
                        v.push(INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wScan: *u, dwFlags: if up { KEYEVENTF_UNICODE | KEYEVENTF_KEYUP } else { KEYEVENTF_UNICODE }, dwExtraInfo: desktop::MINE, ..Default::default() } } });
                    }
                },
            }
        }
        send(&v)?;
        std::thread::sleep(Duration::from_millis(14));
        if user_since(begin) || unsafe { GetForegroundWindow() } != h {
            return if (i + 1) * 24 >= units.len() { Ok(()) } else { Err(Error::Denied(format!("Typing stopped after {} of {} characters, because the user took over or another window came to the front.", (i + 1) * 24, units.len()))) };
        }
    }
    std::thread::sleep(Duration::from_millis(80));
    Ok(())
}

// ---------------------------------------------------------------- what is in a window

fn wide(b: BSTR) -> String {
    String::from_utf16_lossy(&b)
}
fn word(k: UIA_CONTROLTYPE_ID) -> Option<&'static str> {
    #[allow(non_upper_case_globals)]
    Some(match k {
        UIA_ButtonControlTypeId | UIA_SplitButtonControlTypeId => "button",
        UIA_CheckBoxControlTypeId => "checkbox",
        UIA_RadioButtonControlTypeId => "option",
        UIA_ComboBoxControlTypeId => "drop-down list",
        UIA_EditControlTypeId => "field",
        UIA_DocumentControlTypeId => "document",
        UIA_HyperlinkControlTypeId => "link",
        UIA_ListItemControlTypeId | UIA_DataItemControlTypeId => "list entry",
        UIA_MenuItemControlTypeId => "menu entry",
        UIA_TabItemControlTypeId => "tab",
        UIA_TreeItemControlTypeId => "tree entry",
        UIA_SliderControlTypeId => "slider",
        UIA_SpinnerControlTypeId => "number field",
        _ => return None,
    })
}
fn field(k: UIA_CONTROLTYPE_ID) -> bool {
    [UIA_EditControlTypeId, UIA_DocumentControlTypeId, UIA_ComboBoxControlTypeId, UIA_SpinnerControlTypeId].contains(&k)
}
const MOST: usize = 600;

impl Ctx {
    unsafe fn cache(&self) -> Result<IUIAutomationCacheRequest> {
        let c = self.auto.CreateCacheRequest()?;
        for p in [UIA_NamePropertyId, UIA_ControlTypePropertyId, UIA_BoundingRectanglePropertyId, UIA_IsPasswordPropertyId, UIA_IsEnabledPropertyId, UIA_IsOffscreenPropertyId, UIA_ValueValuePropertyId, UIA_ToggleToggleStatePropertyId, UIA_IsTogglePatternAvailablePropertyId] {
            c.AddProperty(p)?;
        }
        Ok(c)
    }
    unsafe fn below(&self, h: HWND, out: &mut Vec<Item>) -> Result<()> {
        let gone = |_| Error::Denied("That program does not show its contents to other programs. Try find_on_screen or read_screen instead.".into());
        let root = self.auto.ElementFromHandle(h).map_err(gone)?;
        let all = root.FindAllBuildCache(TreeScope_Descendants, &self.auto.ControlViewCondition()?, &self.cache()?).map_err(gone)?;
        for i in 0..all.Length()?.min(6000) {
            let e = all.GetElement(i)?;
            let kind = e.CachedControlType().unwrap_or_default();
            let name = e.CachedName().map(wide).unwrap_or_default();
            if e.CachedIsOffscreen().is_ok_and(|x| x.as_bool()) && kind != UIA_ListItemControlTypeId {
                continue;
            }
            let password = e.CachedIsPassword().is_ok_and(|x| x.as_bool());
            let value = if password { String::new() } else { e.GetCachedPropertyValue(UIA_ValueValuePropertyId).ok().and_then(|v| BSTR::try_from(&v).ok()).map(wide).unwrap_or_default() };
            if name.trim().is_empty() && value.trim().is_empty() && !field(kind) {
                continue;
            }
            let on = if kind == UIA_CheckBoxControlTypeId || kind == UIA_ButtonControlTypeId && e.GetCachedPropertyValue(UIA_IsTogglePatternAvailablePropertyId).is_ok_and(|v| bool::try_from(&v).unwrap_or(false)) {
                e.GetCachedPropertyValue(UIA_ToggleToggleStatePropertyId).ok().and_then(|v| i32::try_from(&v).ok()).map(|v| v == 1)
            } else {
                None
            };
            out.push(Item { name, kind, rect: e.CachedBoundingRectangle().unwrap_or_default(), value, password, enabled: e.CachedIsEnabled().map_or(true, |x| x.as_bool()), on, el: e });
            if out.len() >= MOST {
                break;
            }
        }
        Ok(())
    }
    /// The controls of a window, and those of its open menus and questions, which are windows of their own.
    unsafe fn look(&mut self, w: &Window) -> Result<()> {
        let mut out = vec![];
        for h in desktop::popups(w.pid, w.hwnd) {
            let _ = self.below(HWND(h as *mut _), &mut out);
        }
        self.below(hwnd(w), &mut out)?;
        // Browsers and similar programs build this list only after somebody has asked for it once.
        if out.len() < 12 {
            std::thread::sleep(Duration::from_millis(700));
            out.clear();
            self.below(hwnd(w), &mut out)?;
        }
        self.items = out;
        Ok(())
    }
    /// A number from the last reading, or a name. Something that can be pressed wins over a mere text.
    fn pick(&self, want: &str, ok: impl Fn(&Item) -> bool) -> Option<&Item> {
        if let Ok(n) = want.trim().trim_start_matches('#').parse::<usize>() {
            return self.items.get(n.wrapping_sub(1)).filter(|i| ok(i));
        }
        let norm = |s: &str| s.to_lowercase().replace(['…', '&', '\u{200e}', '\u{200f}'], "").replace("...", "").trim().to_string();
        let w = norm(want);
        if w.is_empty() {
            return None;
        }
        let rank = |i: &Item| {
            let n = norm(&i.name);
            let r = if n == w { 0 } else if n.starts_with(&w) { 1 } else if n.contains(&w) { 2 } else { return None };
            Some((r, !i.enabled, word(i.kind).is_none(), n.len()))
        };
        self.items.iter().filter(|i| ok(i)).filter_map(|i| rank(i).map(|r| (r, i))).min_by_key(|x| x.0).map(|x| x.1)
    }
    fn missing(&self, want: &str, ok: impl Fn(&Item) -> bool) -> Error {
        let l: Vec<String> = self.items.iter().filter(|i| ok(i) && word(i.kind).is_some() && !i.name.is_empty()).map(|i| i.name.chars().take(40).collect()).take(25).collect();
        Error::NotFound(if l.is_empty() { format!("There is no “{want}” in that window. Read the window first.") } else { format!("There is no “{want}” in that window. There is: {}.", l.join(", ")) })
    }
    unsafe fn use_item(&self, i: &Item, how: Click) -> Result<()> {
        if !i.enabled {
            return Err(Error::invalid(format!("“{}” is greyed out at the moment.", i.name)));
        }
        let _ = i.el.GetCurrentPatternAs::<IUIAutomationScrollItemPattern>(UIA_ScrollItemPatternId).and_then(|p| p.ScrollIntoView());
        let r = i.el.CurrentBoundingRectangle().unwrap_or(i.rect);
        let seen = r.right > r.left && r.bottom > r.top && !i.el.CurrentIsOffscreen().is_ok_and(|x| x.as_bool());
        if seen {
            let mut p = POINT::default();
            let (x, y) = if i.el.GetClickablePoint(&mut p).is_ok_and(|b| b.as_bool()) { (p.x, p.y) } else { ((r.left + r.right) / 2, (r.top + r.bottom) / 2) };
            return press_safely(x, y, how);
        }
        let invoke = || i.el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|p| p.Invoke()).is_ok();
        let select = || i.el.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).and_then(|p| p.Select()).is_ok();
        if how == Click::Left && (invoke() || select()) {
            std::thread::sleep(Duration::from_millis(200));
            return Ok(());
        }
        Err(Error::invalid(format!("“{}” is not visible, so it cannot be pressed. Scroll to it first.", i.name)))
    }
    unsafe fn focused(&self) -> Option<IUIAutomationElement> {
        self.auto.GetFocusedElement().ok()
    }
    /// Typing is refused in password fields and in the command windows inside of editors.
    unsafe fn may_type(&self) -> Result<()> {
        let Some(e) = self.focused() else { return Ok(()) };
        if e.CurrentIsPassword().is_ok_and(|x| x.as_bool()) {
            return Err(Error::Denied("That is a password field. NEXUS never types into those. The user has to do it.".into()));
        }
        let n = e.CurrentName().map(|s| wide(s).to_lowercase()).unwrap_or_default();
        if n.starts_with("terminal") || n.contains("terminal input") || n.contains("command prompt") || n.contains("powershell") {
            return Err(Error::Denied("That is a command window. NEXUS never types commands.".into()));
        }
        Ok(())
    }
    unsafe fn selected(&self) -> Option<String> {
        let mut e = self.focused()?;
        let walk = self.auto.ControlViewWalker().ok()?;
        for _ in 0..4 {
            if e.CurrentIsPassword().is_ok_and(|x| x.as_bool()) {
                return None;
            }
            if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) {
                let r = p.GetSelection().ok()?;
                let t: Vec<String> = (0..r.Length().ok()?).filter_map(|i| r.GetElement(i).ok()?.GetText(40_000).ok()).map(wide).collect();
                let t = t.join("\n");
                return (!t.trim().is_empty()).then(|| t.replace('\r', "\n"));
            }
            e = walk.GetParentElement(&e).ok()?;
        }
        None
    }
}

/// What a person sees in a window, as a list. Numbers can be used to press something.
pub fn read_window(name: &str) -> Result<String> {
    let w = target(name)?;
    watch(20);
    on_worker(move |c| unsafe {
        c.look(&w)?;
        let mut out = format!("Window: {} ({})\n", w.title, w.program);
        let mut last = String::new();
        for (n, i) in c.items.iter().enumerate() {
            let clip = |s: &str, n: usize| crate::activity::clip(&s.replace(['\r', '\n'], " "), n);
            let mut l = match word(i.kind) {
                Some(k) => format!("{} {k} “{}”", n + 1, clip(&i.name, 160)),
                None if i.name.trim() != last.trim() => clip(&i.name, 400),
                None => continue,
            };
            last = i.name.clone();
            if i.kind == UIA_DocumentControlTypeId || i.kind == UIA_EditControlTypeId && i.value.is_empty() && !i.password {
                if let Ok(t) = i.el.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId).and_then(|p| p.DocumentRange()).and_then(|r| r.GetText(9000)) {
                    let t = wide(t).replace('\r', "\n");
                    if !t.trim().is_empty() { l += &format!(" contains:\n{}\n", t.trim()) }
                }
            } else if !i.value.trim().is_empty() && i.value != i.name {
                l += &format!(" = “{}”", clip(&i.value, 1500));
            }
            if i.password { l += " (password, hidden)" }
            if let Some(on) = i.on { l += if on { " (on)" } else { " (off)" } }
            if !i.enabled { l += " (greyed out)" }
            out += &l;
            out.push('\n');
            if out.len() > 24_000 {
                out += "[There is more. Scroll or name what you look for.]";
                break;
            }
        }
        Ok(out)
    })
}
pub fn front_window() -> Result<String> {
    let w = target("")?;
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd(&w), &mut r) }?;
    Ok(format!("{} ({}), {} x {} pixels at {}, {}", w.title, w.program, r.right - r.left, r.bottom - r.top, r.left, r.top))
}

fn how(a: &Value) -> Click {
    match a["how"].as_str() { Some("double") => Click::Double, Some("right") => Click::Right, Some("middle") => Click::Middle, _ => Click::Left }
}
fn text<'a>(a: &'a Value, k: &str) -> &'a str {
    a[k].as_str().unwrap_or("")
}

pub fn click(a: &Value) -> Result<String> {
    let (want, how) = (text(a, "control").to_string(), how(a));
    let w = take(text(a, "window"))?;
    on_worker(move |c| unsafe {
        // Numbers belong to the last reading. A name is looked for in the window as it is now.
        if want.trim().parse::<usize>().is_err() || c.items.is_empty() {
            c.look(&w)?;
        }
        let i = c.pick(&want, |_| true).ok_or_else(|| c.missing(&want, |_| true))?.clone();
        c.use_item(&i, how)?;
        Ok(format!("Pressed “{}” in {}.", if i.name.is_empty() { &want } else { &i.name }, w.title))
    })
}
/// Text and labels to be entered. One field, or several as lines "Name: value".
pub fn fill(a: &Value) -> Result<String> {
    let list: Vec<(String, String)> = match a["fields"].as_str() {
        Some(t) => t.lines().filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().into(), v.trim().into())).collect(),
        None => vec![(text(a, "field").into(), text(a, "text").into())],
    };
    if list.is_empty() {
        return Err(Error::invalid("Write one line for every field, such as Name: Ann."));
    }
    let w = take(text(a, "window"))?;
    on_worker(move |c| unsafe {
        let mut done = vec![];
        for (f, v) in list {
            if f.parse::<usize>().is_err() || c.items.is_empty() {
                c.look(&w)?;
            }
            let i = c.pick(&f, |i| field(i.kind)).ok_or_else(|| c.missing(&f, |i| field(i.kind)))?.clone();
            if i.password {
                return Err(Error::Denied("That is a password field. NEXUS never types into those. The user has to do it.".into()));
            }
            if i.el.SetFocus().is_err() || !c.focused().is_some_and(|e| c.auto.CompareElements(&e, &i.el).is_ok_and(|b| b.as_bool())) {
                c.use_item(&i, Click::Left)?;
            }
            std::thread::sleep(Duration::from_millis(90));
            c.may_type()?;
            chord(&[VK_CONTROL, letter('A')])?;
            if v.is_empty() { chord(&[VK_DELETE])? } else { write(&v)? }
            done.push(if f.parse::<usize>().is_ok() { i.name } else { f });
        }
        Ok(format!("Filled in: {}.", done.join(", ")))
    })
}
pub fn type_text(a: &Value) -> Result<String> {
    let (t, w) = (text(a, "text").to_string(), take(text(a, "window"))?);
    on_worker(move |c| unsafe {
        c.may_type()?;
        write(&t)?;
        Ok(format!("Typed {} characters into {}.", t.chars().count(), w.title))
    })
}
pub fn press(a: &Value) -> Result<String> {
    let k = keys(text(a, "keys"))?;
    let n = a["times"].as_i64().unwrap_or(1).clamp(1, 50);
    let w = take(text(a, "window"))?;
    let begin = now();
    for _ in 0..n {
        chord(&k)?;
        if user_since(begin) {
            return Err(taken_over());
        }
    }
    Ok(format!("Pressed {} in {}.", text(a, "keys"), w.title))
}
/// Fixed key combinations by the name of what they do, so that a model needs to know no keys.
const COMMANDS: &[(&str, &str)] = &[
    ("select_all", "Ctrl+A"), ("copy", "Ctrl+C"), ("cut", "Ctrl+X"), ("paste", "Ctrl+V"), ("undo", "Ctrl+Z"), ("redo", "Ctrl+Y"), ("save", "Ctrl+S"), ("save_as", "F12"), ("print", "Ctrl+P"), ("find", "Ctrl+F"), ("replace", "Ctrl+H"),
    ("new", "Ctrl+N"), ("open", "Ctrl+O"), ("bold", "Ctrl+B"), ("italic", "Ctrl+I"), ("underline", "Ctrl+U"), ("start_of_document", "Ctrl+Home"), ("end_of_document", "Ctrl+End"), ("delete", "Delete"),
    ("new_tab", "Ctrl+T"), ("close_tab", "Ctrl+W"), ("reopen_tab", "Ctrl+Shift+T"), ("next_tab", "Ctrl+Tab"), ("previous_tab", "Ctrl+Shift+Tab"), ("refresh", "F5"), ("back", "Alt+Left"), ("forward", "Alt+Right"),
    ("bookmark", "Ctrl+D"), ("downloads", "Ctrl+J"), ("history", "Ctrl+H"), ("address_bar", "Ctrl+L"), ("private_window", "Ctrl+Shift+N"), ("zoom_in", "Ctrl+Plus"), ("zoom_out", "Ctrl+-"), ("zoom_normal", "Ctrl+0"), ("full_screen", "F11"),
];
pub fn command(a: &Value) -> Result<String> {
    let c = text(a, "command");
    let k = COMMANDS.iter().find(|x| x.0 == c).ok_or_else(|| Error::invalid("Unknown command."))?.1;
    let mut k = keys(k)?;
    if k.first() == Some(&VK_CONTROL) && c == "zoom_in" { k = vec![VK_CONTROL, VK_ADD] }
    let w = take(text(a, "window"))?;
    if c == "paste" { on_worker(|c| unsafe { c.may_type() })? }
    chord(&k)?;
    std::thread::sleep(Duration::from_millis(150));
    Ok(format!("Done: {} in {}.", c.replace('_', " "), w.title))
}
pub fn choose(a: &Value) -> Result<String> {
    let (f, o) = (text(a, "field").to_string(), text(a, "option").to_string());
    let w = take(text(a, "window"))?;
    on_worker(move |c| unsafe {
        if f.parse::<usize>().is_err() || c.items.is_empty() { c.look(&w)? }
        let list = |i: &Item| i.kind == UIA_ComboBoxControlTypeId;
        let i = c.pick(&f, list).ok_or_else(|| c.missing(&f, list))?.clone();
        let open = i.el.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId);
        if open.as_ref().map_or(true, |p| p.Expand().is_err()) { c.use_item(&i, Click::Left)? }
        std::thread::sleep(Duration::from_millis(350));
        c.look(&w)?;
        let entry = |i: &Item| [UIA_ListItemControlTypeId, UIA_MenuItemControlTypeId, UIA_DataItemControlTypeId].contains(&i.kind);
        let Some(e) = c.pick(&o, entry).cloned() else {
            let e = c.missing(&o, entry);
            if let Ok(p) = open { let _ = p.Collapse(); }
            return Err(e);
        };
        // A real press is what every program understands. Entries that cannot be seen are selected and confirmed by Enter.
        if c.use_item(&e, Click::Left).is_err() {
            e.el.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).and_then(|p| p.Select())?;
            chord(&[VK_RETURN])?;
        }
        std::thread::sleep(Duration::from_millis(150));
        if let Ok(p) = open {
            if p.CurrentExpandCollapseState().is_ok_and(|s| s == ExpandCollapseState_Expanded) {
                chord(&[VK_RETURN])?;
                let _ = p.Collapse();
            }
        }
        Ok(format!("Chose “{}” for “{}”.", e.name, i.name))
    })
}
pub fn check(a: &Value) -> Result<String> {
    let (n, on) = (text(a, "control").to_string(), a["on"] == true);
    let w = take(text(a, "window"))?;
    on_worker(move |c| unsafe {
        if n.parse::<usize>().is_err() || c.items.is_empty() { c.look(&w)? }
        let i = c.pick(&n, |i| i.on.is_some()).ok_or_else(|| c.missing(&n, |i| i.on.is_some()))?.clone();
        let p = i.el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)?;
        for _ in 0..3 {
            if (p.CurrentToggleState()? == ToggleState_On) == on { break }
            p.Toggle()?;
            std::thread::sleep(Duration::from_millis(120));
        }
        Ok(format!("“{}” is {}.", i.name, if on { "on" } else { "off" }))
    })
}
pub fn menu(a: &Value) -> Result<String> {
    let path: Vec<String> = text(a, "path").split(['>', '|', '→']).map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
    if path.is_empty() || path.len() > 6 {
        return Err(Error::invalid("Give the way through the menu, such as File > Save as."));
    }
    let w = take(text(a, "window"))?;
    on_worker(move |c| unsafe {
        for p in &path {
            c.look(&w)?;
            let press = |i: &Item| [UIA_MenuItemControlTypeId, UIA_ButtonControlTypeId, UIA_SplitButtonControlTypeId, UIA_TabItemControlTypeId, UIA_ListItemControlTypeId].contains(&i.kind);
            let i = c.pick(p, press).ok_or_else(|| c.missing(p, press))?.clone();
            c.use_item(&i, Click::Left)?;
            std::thread::sleep(Duration::from_millis(320));
        }
        Ok(format!("Chose {} in {}.", path.join(" > "), w.title))
    })
}
pub fn scroll(a: &Value) -> Result<String> {
    let w = take(text(a, "window"))?;
    let n = a["steps"].as_i64().unwrap_or(5).clamp(1, 60) as i32;
    match text(a, "direction") {
        "top" => chord(&[VK_CONTROL, VK_HOME])?,
        "bottom" => chord(&[VK_CONTROL, VK_END])?,
        d => {
            let mut r = RECT::default();
            unsafe { GetWindowRect(hwnd(&w), &mut r) }?;
            glide((r.left + r.right) / 2, (r.top + r.bottom) / 2)?;
            let (f, s) = match d { "up" => (MOUSEEVENTF_WHEEL, 120), "left" => (MOUSEEVENTF_HWHEEL, -120), "right" => (MOUSEEVENTF_HWHEEL, 120), _ => (MOUSEEVENTF_WHEEL, -120) };
            for _ in 0..n {
                send(&[mouse(0, 0, s, f)])?;
                std::thread::sleep(Duration::from_millis(25));
            }
        }
    }
    std::thread::sleep(Duration::from_millis(200));
    Ok(format!("Scrolled {} in {}.", text(a, "direction"), w.title))
}
/// The text the user has marked in whatever program is in front.
pub fn selected() -> Result<String> {
    let w = target("")?;
    if let Some(t) = on_worker(|c| Ok(unsafe { c.selected() }))? {
        return Ok(t);
    }
    // Programs that do not tell are asked to copy it. What was on the clipboard returns afterwards.
    take("")?;
    let t = copied()?;
    if t.trim().is_empty() { Err(Error::NotFound(format!("No text is selected in {}.", w.title))) } else { Ok(t) }
}
/// What the program in front copies when it is asked to. Empty if nothing is marked.
///
/// Only one program can have the clipboard open, and many give up at the first try. So nothing is emptied beforehand,
/// which would bring the clipboard history of Windows to it at that very moment, and nobody looks into it before it has
/// changed. A program that was in the way is asked again.
fn copied() -> Result<String> {
    let old = desktop::clipboard().unwrap_or_default();
    for _ in 0..2 {
        let before = desktop::clipboard_turn();
        chord(&[VK_CONTROL, letter('C')])?;
        let end = Instant::now() + Duration::from_millis(300);
        while Instant::now() < end {
            if desktop::clipboard_turn() != before {
                // The text follows a moment after the clipboard was emptied for it.
                std::thread::sleep(Duration::from_millis(40));
                let t = desktop::clipboard().unwrap_or_default();
                if !t.is_empty() {
                    let _ = desktop::set_clipboard(&old);
                    return Ok(t);
                }
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }
    Ok(String::new())
}
/// Waits until the keys of a shortcut are up again. Otherwise Ctrl+C would arrive as Ctrl+Alt+C.
fn hands_off() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT};
    let end = Instant::now() + Duration::from_secs(3);
    while Instant::now() < end && [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].iter().any(|k| unsafe { GetAsyncKeyState(i32::from(k.0)) } < 0) {
        std::thread::sleep(Duration::from_millis(15));
    }
}
/// The marked text and the window it is in, asked for by the user with a shortcut. The text is empty if nothing is marked.
pub fn marked() -> Result<(String, Window)> {
    let w = target("")?;
    hands_off();
    if let Ok(Some(t)) = on_worker(|c| Ok(unsafe { c.selected() })) {
        return Ok((t, w));
    }
    if allowed(&w).is_err() || front(&w).is_err() || on_worker(|c| unsafe { c.may_type() }).is_err() {
        return Ok((String::new(), w));
    }
    Ok((copied()?, w))
}
/// Puts words of the user into the program the user works in, at the cursor or in place of the marked text.
/// `window` is 0 for the program in front.
pub fn put(text: &str, window: isize) -> Result<String> {
    let w = match window {
        0 => target("")?,
        h => desktop::windows().into_iter().find(|w| w.hwnd == h).ok_or_else(|| Error::NotFound("That program has been closed.".into()))?,
    };
    allowed(&w)?;
    hands_off();
    front(&w)?;
    on_worker(|c| unsafe { c.may_type() })?;
    // Short texts are typed, so that a picture or anything else the user has copied stays on the clipboard.
    if text.chars().count() <= 400 && !text.contains('\n') {
        write(text)?;
        return Ok(w.title);
    }
    let old = desktop::clipboard().unwrap_or_default();
    desktop::set_clipboard(text)?;
    chord(&[VK_CONTROL, letter('V')])?;
    std::thread::sleep(Duration::from_millis(350));
    let _ = desktop::set_clipboard(&old);
    Ok(w.title)
}
/// Large texts go through the clipboard, because typing them would take long.
pub fn insert(a: &Value) -> Result<String> {
    let t = text(a, "text").to_string();
    let w = take(text(a, "window"))?;
    on_worker(|c| unsafe { c.may_type() })?;
    let old = desktop::clipboard().unwrap_or_default();
    desktop::set_clipboard(&t)?;
    chord(&[VK_CONTROL, letter('V')])?;
    std::thread::sleep(Duration::from_millis(400));
    let _ = desktop::set_clipboard(&old);
    Ok(format!("Inserted {} characters into {}.", t.chars().count(), w.title))
}
pub fn drag(a: &Value) -> Result<String> {
    let g = |k: &str| a[k].as_i64().unwrap_or(0) as i32;
    take("")?;
    let (x, y, u, v) = (g("from_x"), g("from_y"), g("to_x"), g("to_y"));
    if [(x, y), (u, v)].iter().any(|p| { let h = unsafe { GetAncestor(WindowFromPoint(POINT { x: p.0, y: p.1 }), GA_ROOT) }; desktop::window_of(h).is_some_and(|w| mine(&w) || allowed(&w).is_err()) }) {
        return Err(Error::Denied("NEXUS does not drag anything there.".into()));
    }
    glide(x, y)?;
    send(&[mouse(0, 0, 0, MOUSEEVENTF_LEFTDOWN)])?;
    std::thread::sleep(Duration::from_millis(120));
    let r = glide(u, v);
    std::thread::sleep(Duration::from_millis(120));
    // The button is let go in any case.
    send(&[mouse(0, 0, 0, MOUSEEVENTF_LEFTUP)])?;
    r?;
    Ok(format!("Dragged from {x}, {y} to {u}, {v}."))
}
pub fn move_to(a: &Value) -> Result<String> {
    my_turn()?;
    let (x, y) = (a["x"].as_i64().unwrap_or(0) as i32, a["y"].as_i64().unwrap_or(0) as i32);
    glide(x, y)?;
    Ok(format!("The pointer is at {x}, {y}."))
}
pub fn click_at(a: &Value) -> Result<String> {
    let (x, y) = (a["x"].as_i64().unwrap_or(0) as i32, a["y"].as_i64().unwrap_or(0) as i32);
    my_turn()?;
    sign();
    press_safely(x, y, how(a))?;
    Ok(format!("Pressed at {x}, {y}."))
}

// ---------------------------------------------------------------- by looking

/// Words on the screen with their places, read from a picture. Works in every program, games and videos included.
fn seen(w: Option<&Window>) -> Result<Vec<Vec<Word>>> {
    let (mut x, mut y, mut r) = (unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) }, unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) }, None);
    if let Some(w) = w {
        let mut q = RECT::default();
        unsafe { GetWindowRect(hwnd(w), &mut q) }?;
        (x, y, r) = (q.left, q.top, Some(q));
    }
    // The windows of NEXUS lie above the program and would be read as a part of it.
    let own: Vec<HWND> = desktop::windows().iter().filter(|w| w.pid == std::process::id() && !w.minimized).map(hwnd).collect();
    let hide = |how| own.iter().for_each(|h| { let _ = unsafe { SetWindowDisplayAffinity(*h, how) }; });
    hide(WDA_EXCLUDEFROMCAPTURE);
    std::thread::sleep(Duration::from_millis(90));
    let picture = desktop::capture_part(r);
    hide(WDA_NONE);
    let mut l = pictures::read(picture?)?;
    l.iter_mut().flatten().for_each(|w| { w.x += x as f32; w.y += y as f32 });
    Ok(l)
}
pub fn read_screen() -> Result<String> {
    let t = pictures::lines(&seen(None)?);
    if t.trim().is_empty() { Err(Error::NotFound("No text can be seen on the screen.".into())) } else { Ok(crate::actions::clip_long(&t)) }
}
fn same(a: &str, b: &str) -> bool {
    let n = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let (a, b) = (n(a), n(b));
    !b.is_empty() && (a == b || b.chars().count() >= 4 && a.contains(&b))
}
/// Places where some words stand, as rectangles.
fn places(l: &[Vec<Word>], want: &str) -> Vec<RECT> {
    let want: Vec<&str> = want.split_whitespace().collect();
    let mut out = vec![];
    for line in l {
        for i in 0..line.len() {
            if !want.is_empty() && i + want.len() <= line.len() && want.iter().zip(&line[i..]).all(|(a, w)| same(&w.text, a)) {
                let p = &line[i..i + want.len()];
                let f = |g: fn(&Word) -> f32, m: fn(f32, f32) -> f32| p.iter().map(g).reduce(m).unwrap_or(0.0) as i32;
                out.push(RECT { left: f(|w| w.x, f32::min), top: f(|w| w.y, f32::min), right: f(|w| w.x + w.w, f32::max), bottom: f(|w| w.y + w.h, f32::max) });
            }
        }
    }
    out
}
fn locate(want: &str, window: &str) -> Result<Vec<(String, RECT)>> {
    let w = target(window)?;
    let (t, n) = (want.to_string(), Window { ..w.clone() });
    let by_name = on_worker(move |c| unsafe {
        c.look(&n)?;
        Ok(c.pick(&t, |i| i.rect.right > i.rect.left).map(|i| (i.name.clone(), i.rect)))
    });
    if let Ok(Some(x)) = by_name {
        return Ok(vec![x]);
    }
    let l: Vec<_> = places(&seen(Some(&w))?, want).into_iter().map(|r| (want.to_string(), r)).collect();
    if l.is_empty() { Err(Error::NotFound(format!("“{want}” cannot be seen in {}.", w.title))) } else { Ok(l) }
}
pub fn find(a: &Value) -> Result<String> {
    let l = locate(text(a, "text"), text(a, "window"))?;
    Ok(l.iter().take(10).map(|(n, r)| format!("“{n}” at {}, {} ({} x {})", (r.left + r.right) / 2, (r.top + r.bottom) / 2, r.right - r.left, r.bottom - r.top)).collect::<Vec<_>>().join("\n"))
}
pub fn click_text(a: &Value) -> Result<String> {
    let w = take(text(a, "window"))?;
    let l = places(&seen(Some(&w))?, text(a, "text"));
    let i = a["which"].as_i64().unwrap_or(1).max(1) as usize;
    let r = l.get(i - 1).ok_or_else(|| Error::NotFound(format!("“{}” cannot be seen in {}.", text(a, "text"), w.title)))?;
    press_safely((r.left + r.right) / 2, (r.top + r.bottom) / 2, how(a))?;
    Ok(format!("Pressed “{}” in {}.", text(a, "text"), w.title))
}
pub fn wait_for(a: &Value) -> Result<String> {
    let end = Instant::now() + Duration::from_secs(a["seconds"].as_i64().unwrap_or(15).clamp(1, 90) as u64);
    loop {
        if locate(text(a, "text"), text(a, "window")).is_ok() {
            return Ok(format!("“{}” is there.", text(a, "text")));
        }
        if Instant::now() > end {
            return Err(Error::NotFound(format!("“{}” did not appear in time.", text(a, "text"))));
        }
        std::thread::sleep(Duration::from_millis(600));
    }
}
pub fn under_pointer() -> Result<String> {
    let (x, y) = pointer();
    on_worker(move |c| unsafe {
        let e = c.auto.ElementFromPoint(POINT { x, y }).map_err(|_| Error::NotFound("Nothing is known about that place.".into()))?;
        let s = |r: windows::core::Result<BSTR>| r.map(wide).unwrap_or_default();
        let (n, k, h) = (s(e.CurrentName()), s(e.CurrentLocalizedControlType()), s(e.CurrentHelpText()));
        let w = desktop::window_of(GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT)).map(|w| format!(" in {} ({})", w.title, w.program)).unwrap_or_default();
        Ok(format!("At {x}, {y}: {k} “{}”{w}{}", crate::activity::clip(&n, 500), if h.is_empty() { h } else { format!(". {h}") }))
    })
}
pub fn point_at(a: &Value) -> Result<String> {
    let l = locate(text(a, "text"), text(a, "window"))?;
    let r = l[0].1;
    overlay::show(Kind::Frame, [r.left, r.top, r.right, r.bottom], text(a, "note"), a["seconds"].as_f64().unwrap_or(8.0) as f32);
    Ok(format!("Marked “{}” on the screen.", text(a, "text")))
}
pub fn draw(a: &Value) -> Result<String> {
    let g = |k: &str| a[k].as_i64().unwrap_or(0) as i32;
    let kind = match text(a, "shape") { "circle" => Kind::Circle, "arrow" => Kind::Arrow, "line" => Kind::Line, "text" => Kind::Text, _ => Kind::Frame };
    let (x, y, u, v) = (g("x"), g("y"), g("to_x"), g("to_y"));
    let at = if matches!(kind, Kind::Frame | Kind::Circle) { [x.min(u), y.min(v), x.max(u), y.max(v)] } else { [x, y, u, v] };
    if kind == Kind::Text && text(a, "text").trim().is_empty() {
        return Err(Error::invalid("Say which words should appear."));
    }
    overlay::show(kind, at, text(a, "text"), a["seconds"].as_f64().unwrap_or(8.0) as f32);
    Ok("It is drawn on the screen.".into())
}

// ---------------------------------------------------------------- what is always asked about

/// Words on buttons after which something cannot be taken back.
const WEIGHTY: &[&str] = &[
    "send", "pay", "buy", "purchase", "order", "checkout", "transfer", "donate", "subscribe", "delete", "remove", "erase", "discard", "publish", "post", "tweet", "share", "submit", "confirm", "uninstall", "format", "reset", "unsubscribe", "sign",
    "envoyer", "payer", "acheter", "commander", "virement", "supprimer", "effacer", "publier", "partager", "confirmer", "désinstaller", "valider",
];
pub fn weighty(label: &str) -> bool {
    label.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| WEIGHTY.contains(&w))
}
const LETTERS: &[&str] = &["outlook", "olk", "hxoutlook", "thunderbird", "whatsapp", "telegram", "teams", "ms-teams", "slack", "discord", "signal", "messenger", "skype", "viber", "wechat", "zoom", "phoneexperiencehost"];
/// Whether this call may send, buy or delete something. It is then asked about even if the user has allowed NEXUS to go
/// on by itself.
pub fn needs_yes(name: &str, a: &Value) -> bool {
    let letters = || target(text(a, "window")).is_ok_and(|w| LETTERS.contains(&w.program.to_lowercase().trim_end_matches(".root")));
    match name {
        "click_control" => {
            let n = text(a, "control").to_string();
            let label = if n.trim().parse::<usize>().is_ok() { on_worker(move |c| Ok(c.pick(&n, |_| true).map(|i| i.name.clone()).unwrap_or_default())).unwrap_or_default() } else { n };
            weighty(&label)
        }
        "click_text" => weighty(text(a, "text")),
        "open_menu" => weighty(text(a, "path")),
        "click_at" => {
            let (x, y) = (a["x"].as_i64().unwrap_or(0) as i32, a["y"].as_i64().unwrap_or(0) as i32);
            weighty(&on_worker(move |c| Ok(unsafe { c.auto.ElementFromPoint(POINT { x, y }).and_then(|e| e.CurrentName()) }.map(wide).unwrap_or_default())).unwrap_or_default())
        }
        // In these programs the Enter key sends.
        "press_keys" => { let k = text(a, "keys").to_lowercase(); (k.ends_with("enter") || k.ends_with("return")) && letters() }
        "type_text" => text(a, "text").contains('\n') && letters(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn key_names() {
        assert_eq!(keys("Ctrl+Shift+S").unwrap(), [VK_CONTROL, VK_SHIFT, letter('S')]);
        assert_eq!((keys("enter").unwrap(), keys("F5").unwrap(), keys("Ctrl++").unwrap()), (vec![VK_RETURN], vec![VK_F5], vec![VK_CONTROL, VK_OEM_PLUS]));
        for bad in ["Win+R", "Meta+X", "Ctrl+Alt+Delete", "Alt+F4", "Ctrl+Escape", "", "Ctrl", "F13", "S+Ctrl"] { assert!(keys(bad).is_err(), "{bad}") }
        for (n, k) in COMMANDS { assert!(keys(k).is_ok(), "{n}") }
    }
    #[test]
    fn weighty_buttons_are_recognised() {
        for w in ["Send", "Place order", "Delete permanently", "Envoyer", "Pay $5", "Move to trash and delete"] { assert!(weighty(w), "{w}") }
        for w in ["Save", "Next", "Sender", "File", "Posture", ""] { assert!(!weighty(w), "{w}") }
        assert!(needs_yes("click_text", &json!({"text": "Buy now"})) && needs_yes("open_menu", &json!({"path": "File > Delete"})) && !needs_yes("scroll_window", &json!({})));
    }
    #[test]
    fn dangerous_programs_are_refused() {
        let w = |program: &str, title: &str| Window { hwnd: 0, title: title.into(), program: program.into(), minimized: false, pid: 1 };
        for (p, t) in [("WindowsTerminal", "x"), ("cmd", "x"), ("regedit", "x"), ("KeePassXC", "x"), ("explorer", "Run"), ("SearchHost", "Search")] { assert!(allowed(&w(p, t)).is_err(), "{p}") }
        assert!(allowed(&w("notepad", "x")).is_ok() && allowed(&w("explorer", "Documents")).is_ok());
        assert!(mine(&w("NEXUS", "NEXUS")) && !mine(&w("notepad", "NEXUS notes")));
    }
    #[test]
    fn words_are_found_in_a_picture() {
        let w = |t: &str, x: f32| Word { text: t.into(), x, y: 10.0, w: 30.0, h: 12.0 };
        let l = vec![vec![w("Save", 0.0), w("as…", 40.0), w("Save", 200.0)]];
        assert_eq!(places(&l, "save as"), [RECT { left: 0, top: 10, right: 70, bottom: 22 }]);
        assert_eq!((places(&l, "SAVE").len(), places(&l, "").len(), places(&l, "sav as").len()), (2, 0, 0));
    }
}
