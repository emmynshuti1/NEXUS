//! Direct control of the Windows desktop: sound, brightness, clipboard, windows, power and screen capture.
//! Every function takes typed values. Nothing here builds a command line from text.
use crate::error::{Error, Result};
use std::path::PathBuf;
use windows::{
    core::{BOOL, GUID, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{CloseHandle, GlobalFree, LocalFree, HANDLE, HGLOBAL, HLOCAL, HWND, LPARAM, RECT, WPARAM},
        Graphics::Gdi::{
            BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC, GetDIBits, GetMonitorInfoW, MonitorFromWindow, ReleaseDC, SelectObject,
            BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, HDC, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, SRCCOPY,
        },
        Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS},
        Media::Audio::{eCapture, eConsole, eRender, EDataFlow, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator},
        Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING},
        System::{
            Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED},
            Diagnostics::Debug::MessageBeep,
            DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData},
            Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE},
            Power::{PowerGetActiveScheme, PowerSetActiveScheme, SetSuspendState, SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED},
            Shutdown::LockWorkStation,
            Threading::{OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE},
            IO::DeviceIoControl,
        },
        UI::{
            Input::KeyboardAndMouse::{
                SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_D, VK_F4, VK_LEFT, VK_LWIN, VK_RIGHT, VK_SHIFT, VK_TAB, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE,
                VK_MEDIA_PREV_TRACK, VK_MEDIA_STOP,
            },
            HiDpi::GetDpiForSystem,
            Shell::{FOLDERID_Pictures, SHEmptyRecycleBinW, SHGetKnownFolderPath, SHQueryRecycleBinW, KF_FLAG_DEFAULT, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHQUERYRBINFO},
            WindowsAndMessaging::{
                EnumWindows, GetClassNameW, GetForegroundWindow, GetSystemMetrics, GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, SendMessageTimeoutW, SetForegroundWindow, SetWindowPos,
                ShowWindow, SystemParametersInfoW, GWL_EXSTYLE, GW_OWNER, HWND_BROADCAST, HWND_NOTOPMOST, HWND_TOPMOST, MB_ICONHAND, MB_OK, SC_MONITORPOWER, SMTO_ABORTIFHUNG,
                SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_MAXIMIZE, SW_MINIMIZE, WM_SETTINGCHANGE,
                WM_SYSCOMMAND, WS_EX_TOPMOST, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_RESTORE, WM_CLOSE,
            },
        },
    },
};

/// Runs `f` with COM ready. A thread of its own keeps the caller's apartment untouched.
fn com<T: Send + 'static>(f: impl FnOnce() -> windows::core::Result<T> + Send + 'static) -> Result<T> {
    std::thread::spawn(move || unsafe {
        let ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let r = f();
        if ok {
            CoUninitialize();
        }
        r
    })
    .join()
    .map_err(|_| Error::Other("Windows did not answer.".into()))?
    .map_err(Into::into)
}
unsafe fn endpoint() -> windows::core::Result<IAudioEndpointVolume> {
    device(eRender)
}
unsafe fn device(flow: EDataFlow) -> windows::core::Result<IAudioEndpointVolume> {
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    e.GetDefaultAudioEndpoint(flow, eConsole)?.Activate(CLSCTX_ALL, None)
}
/// Level and mute state of the microphone.
pub fn microphone() -> Result<(u8, bool)> {
    com(|| unsafe {
        let v = device(eCapture)?;
        Ok(((v.GetMasterVolumeLevelScalar()? * 100.0).round() as u8, v.GetMute()?.as_bool()))
    })
    .map_err(|_| Error::NotFound("No microphone was found.".into()))
}
pub fn set_microphone(percent: Option<i64>, muted: Option<bool>) -> Result<()> {
    com(move || unsafe {
        let v = device(eCapture)?;
        if let Some(p) = percent {
            v.SetMasterVolumeLevelScalar(p.clamp(0, 100) as f32 / 100.0, std::ptr::null())?;
        }
        if let Some(m) = muted {
            v.SetMute(m, std::ptr::null())?;
        }
        Ok(())
    })
    .map_err(|_| Error::NotFound("No microphone was found.".into()))
}
/// Loudness in percent, and whether the sound is muted.
pub fn volume() -> Result<(u8, bool)> {
    com(|| unsafe {
        let v = endpoint()?;
        Ok(((v.GetMasterVolumeLevelScalar()? * 100.0).round() as u8, v.GetMute()?.as_bool()))
    })
}
pub fn set_volume(percent: i64) -> Result<()> {
    let p = percent.clamp(0, 100) as f32 / 100.0;
    com(move || unsafe {
        let v = endpoint()?;
        v.SetMasterVolumeLevelScalar(p, std::ptr::null())?;
        if p > 0.0 { v.SetMute(false, std::ptr::null()) } else { Ok(()) }
    })
}
pub fn set_mute(on: bool) -> Result<()> {
    com(move || unsafe { endpoint()?.SetMute(on, std::ptr::null()) })
}

/// Marks the key presses and clicks of NEXUS itself. All others are those of the user.
pub const MINE: usize = 0x4E58_5553;
fn press(keys: &[VIRTUAL_KEY]) -> Result<()> {
    let key = |k: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, dwExtraInfo: MINE, ..Default::default() } },
    };
    let all: Vec<INPUT> = keys.iter().map(|k| key(*k, false)).chain(keys.iter().rev().map(|k| key(*k, true))).collect();
    let n = unsafe { SendInput(&all, std::mem::size_of::<INPUT>() as i32) };
    if n as usize == all.len() { Ok(()) } else { Err(Error::Other("Windows did not accept the key press.".into())) }
}
pub fn media(action: &str) -> Result<()> {
    press(&[match action {
        "play_pause" => VK_MEDIA_PLAY_PAUSE,
        "next" => VK_MEDIA_NEXT_TRACK,
        "previous" => VK_MEDIA_PREV_TRACK,
        "stop" => VK_MEDIA_STOP,
        _ => return Err(Error::invalid("Unknown media action.")),
    }])
}
pub fn show_desktop() -> Result<()> {
    press(&[VK_LWIN, VK_D])
}

const QUERY_BRIGHTNESS: u32 = 0x0023_0498;
const SET_BRIGHTNESS: u32 = 0x0023_049C;
/// The built-in screen. External monitors have their own controls and are not reachable this way.
fn lcd(code: u32, input: Option<[u8; 3]>) -> Result<[u8; 3]> {
    let none = || Error::Other("This screen does not let applications change its brightness.".into());
    let mut out = [0u8; 3];
    unsafe {
        let h = CreateFileW(&HSTRING::from(r"\\.\LCD"), 0xC000_0000, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None).map_err(|_| none())?;
        let mut n = 0;
        let (ip, il) = input.as_ref().map_or((None, 0), |i| (Some(i.as_ptr().cast()), 3));
        let (op, ol) = if input.is_none() { (Some(out.as_mut_ptr().cast()), 3) } else { (None, 0) };
        let r = DeviceIoControl(h, code, ip, il, op, ol, Some(&mut n), None);
        let _ = CloseHandle(h);
        r.map_err(|_| none())?;
    }
    Ok(out)
}
pub fn brightness() -> Result<u8> {
    let b = lcd(QUERY_BRIGHTNESS, None)?;
    Ok(if b[0] == 2 { b[2] } else { b[1] })
}
pub fn set_brightness(percent: i64) -> Result<()> {
    let p = percent.clamp(5, 100) as u8;
    // 3 applies the level on mains power and on battery
    lcd(SET_BRIGHTNESS, Some([3, p, p])).map(|_| ())
}

const TEXT: u32 = 13;
struct Clipboard;
impl Clipboard {
    fn open() -> Result<Self> {
        for _ in 0..10 {
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Ok(Self);
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        Err(Error::Other("Another application is using the clipboard.".into()))
    }
}
impl Drop for Clipboard {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}
pub fn clipboard() -> Result<String> {
    let _c = Clipboard::open()?;
    unsafe {
        let Ok(h) = GetClipboardData(TEXT) else { return Ok(String::new()) };
        let g = HGLOBAL(h.0);
        let p = GlobalLock(g) as *const u16;
        if p.is_null() {
            return Ok(String::new());
        }
        let s = std::slice::from_raw_parts(p, GlobalSize(g) / 2);
        let t = String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())]);
        let _ = GlobalUnlock(g);
        Ok(t)
    }
}
/// Grows with every change of the clipboard. Asking for it does not open the clipboard.
pub fn clipboard_turn() -> u32 {
    unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}
pub fn set_clipboard(text: &str) -> Result<()> {
    let w: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let _c = Clipboard::open()?;
    unsafe {
        let g = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2)?;
        let p = GlobalLock(g) as *mut u16;
        if p.is_null() {
            let _ = GlobalFree(Some(g));
            return Err(Error::Other("The clipboard is not available.".into()));
        }
        std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
        let _ = GlobalUnlock(g);
        EmptyClipboard()?;
        // Windows owns the memory once this succeeds.
        if let Err(e) = SetClipboardData(TEXT, Some(HANDLE(g.0))) {
            let _ = GlobalFree(Some(g));
            return Err(e.into());
        }
    }
    Ok(())
}

#[derive(Clone)]
pub struct Window {
    pub hwnd: isize,
    pub title: String,
    pub program: String,
    pub minimized: bool,
    pub pid: u32,
}
unsafe extern "system" fn collect(h: HWND, l: LPARAM) -> BOOL {
    let out = &mut *(l.0 as *mut Vec<Window>);
    if IsWindowVisible(h).as_bool() && GetWindow(h, GW_OWNER).map_or(true, |o| o.is_invalid()) {
        let mut b = [0u16; 400];
        let n = GetWindowTextW(h, &mut b) as usize;
        let title = String::from_utf16_lossy(&b[..n]);
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if n > 0 && title != "Program Manager" {
            out.push(Window { hwnd: h.0 as isize, title, program: program(pid), minimized: IsIconic(h).as_bool(), pid });
        }
    }
    true.into()
}
pub fn program(pid: u32) -> String {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut b = [0u16; 600];
        let mut n = b.len() as u32;
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        if r.is_err() {
            return String::new();
        }
        PathBuf::from(String::from_utf16_lossy(&b[..n as usize])).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
    }
}
pub fn windows() -> Vec<Window> {
    let mut v: Vec<Window> = vec![];
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&mut v as *mut _ as isize)) };
    // Store applications keep an invisible frame under this name while they are suspended.
    v.retain(|w| w.program != "TextInputHost" && !(w.program == "ApplicationFrameHost" && w.minimized));
    v
}
/// The window whose program or title fits best. Its own program name wins over a word in some other title.
pub fn match_window<'a>(all: &'a [Window], want: &str) -> Option<&'a Window> {
    let w = want.trim().to_lowercase();
    if w.len() < 2 {
        return None;
    }
    let by = |f: &dyn Fn(&Window) -> bool| all.iter().find(|x| f(x));
    by(&|x| x.program.to_lowercase() == w).or_else(|| by(&|x| x.title.to_lowercase() == w)).or_else(|| by(&|x| x.program.to_lowercase().starts_with(&w))).or_else(|| by(&|x| x.title.to_lowercase().contains(&w)))
}
pub fn find(want: &str) -> Result<Window> {
    let mut all = windows();
    let i = match_window(&all, want).map(|m| m.hwnd).ok_or_else(|| Error::NotFound(format!("No open window matches “{want}”.")))?;
    Ok(all.swap_remove(all.iter().position(|w| w.hwnd == i).unwrap_or(0)))
}
/// The window with this handle, even if it has no title.
pub fn window_of(h: HWND) -> Option<Window> {
    if h.is_invalid() {
        return None;
    }
    unsafe {
        let mut b = [0u16; 400];
        let n = GetWindowTextW(h, &mut b) as usize;
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        (pid != 0).then(|| Window { hwnd: h.0 as isize, title: String::from_utf16_lossy(&b[..n]), program: program(pid), minimized: IsIconic(h).as_bool(), pid })
    }
}
/// Open menus, lists and questions of a program, other than its window `main`.
pub fn popups(pid: u32, main: isize) -> Vec<isize> {
    struct Look(u32, isize, Vec<isize>);
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let s = &mut *(l.0 as *mut Look);
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let mut r = RECT::default();
        if pid == s.0 && h.0 as isize != s.1 && IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() && r.right - r.left > 20 && r.bottom - r.top > 20 {
            let mut c = [0u16; 64];
            let n = GetClassNameW(h, &mut c) as usize;
            let c = String::from_utf16_lossy(&c[..n]).to_lowercase();
            if GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()) || c == "#32768" || c.contains("popup") || c.contains("dropdown") || c.contains("menu") {
                s.2.push(h.0 as isize);
            }
        }
        true.into()
    }
    let mut l = Look(pid, main, vec![]);
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut l as *mut _ as isize)) };
    l.2.truncate(4);
    l.2
}
pub fn focus(want: &str) -> Result<String> {
    let w = find(want)?;
    let h = HWND(w.hwnd as *mut _);
    unsafe {
        if w.minimized {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let _ = SetForegroundWindow(h);
    }
    Ok(w.title)
}
/// Asks the window to close, exactly like its close button. The program may still ask to save.
pub fn close(want: &str) -> Result<String> {
    let w = find(want)?;
    if w.program.eq_ignore_ascii_case("nexus") || w.program.eq_ignore_ascii_case("nexus-command-center") {
        return Err(Error::Denied("NEXUS does not close itself this way.".into()));
    }
    unsafe { PostMessageW(Some(HWND(w.hwnd as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) }?;
    Ok(w.title)
}

pub fn lock() -> Result<()> {
    unsafe { LockWorkStation() }.map_err(Into::into)
}
pub fn sleep(hibernate: bool) -> Result<()> {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        unsafe { SetSuspendState(u8::from(hibernate), 0, 0) };
    });
    Ok(())
}
/// A minute's notice, so a mistake can be taken back.
pub fn power_off(restart: bool) -> Result<()> {
    shutdown(&[if restart { "/r" } else { "/s" }, "/t", "60", "/c", "NEXUS"])
}
pub fn power_off_in(minutes: i64) -> Result<()> {
    shutdown(&["/s", "/t", &(minutes.clamp(1, 1440) * 60).to_string(), "/c", "NEXUS"])
}
pub fn cancel_power_off() -> Result<()> {
    shutdown(&["/a"]).map_err(|_| Error::invalid("No shutdown is planned."))
}
fn shutdown(args: &[&str]) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let exe = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32\\shutdown.exe");
    let s = std::process::Command::new(exe).args(args).creation_flags(crate::local::NO_WINDOW).status()?;
    if s.success() { Ok(()) } else { Err(Error::Other("Windows refused the request.".into())) }
}

/// Items and bytes in the Recycle Bin of every drive.
pub fn recycle_bin() -> Result<(i64, i64)> {
    let mut i = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut i) }?;
    Ok((i.i64NumItems, i.i64Size))
}
pub fn empty_recycle_bin() -> Result<()> {
    unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) }.map_err(Into::into)
}

/// Every monitor in one picture, as PNG.
pub fn capture() -> Result<Vec<u8>> {
    capture_part(None)
}
pub fn capture_part(part: Option<RECT>) -> Result<Vec<u8>> {
    let bad = || Error::Other("Windows did not allow a picture of the screen.".into());
    unsafe {
        let (x, y, w, h) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
        let (x, y, w, h) = match part {
            Some(r) => { let (a, b) = (r.left.max(x), r.top.max(y)); (a, b, r.right.min(x + w) - a, r.bottom.min(y + h) - b) }
            None => (x, y, w, h),
        };
        if w <= 0 || h <= 0 {
            return Err(bad());
        }
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp.into());
        let copied = BitBlt(mem, 0, 0, w, h, Some(screen), x, y, SRCCOPY | CAPTUREBLT);
        SelectObject(mem, old);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut px = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(mem, bmp, 0, h as u32, Some(px.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        if copied.is_err() || lines == 0 {
            return Err(bad());
        }
        let rgb: Vec<u8> = px.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0]]).collect();
        png(&rgb, w as u32, h as u32)
    }
}
pub fn png(rgb: &[u8], w: u32, h: u32) -> Result<Vec<u8>> {
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    e.write_header().and_then(|mut x| x.write_image_data(rgb)).map_err(|e| Error::Other(e.to_string()))?;
    Ok(out)
}

// ---------------------------------------------------------------- arranging windows

/// Finds a window that may be moved. NEXUS itself is included, because arranging it is harmless.
fn handle(want: &str) -> Result<(HWND, Window)> {
    let w = find(want)?;
    Ok((HWND(w.hwnd as *mut _), w))
}
pub fn show(want: &str, how: &str) -> Result<String> {
    let (h, w) = handle(want)?;
    let c = match how { "minimize" => SW_MINIMIZE, "maximize" => SW_MAXIMIZE, _ => SW_RESTORE };
    unsafe {
        let _ = ShowWindow(h, c);
        if how != "minimize" {
            let _ = SetForegroundWindow(h);
        }
    }
    Ok(w.title)
}
fn work_area(m: HMONITOR) -> Result<RECT> {
    let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if unsafe { GetMonitorInfoW(m, &mut i) }.as_bool() { Ok(i.rcWork) } else { Err(Error::Other("The monitor could not be read.".into())) }
}
/// The room for windows on the main screen.
pub fn main_area() -> Result<RECT> {
    work_area(unsafe { MonitorFromWindow(HWND::default(), MONITOR_DEFAULTTOPRIMARY) })
}
/// The part of a work area that a side stands for.
pub fn region(r: RECT, side: &str) -> Option<RECT> {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let (x, y) = (r.left + w / 2, r.top + h / 2);
    Some(match side {
        "left" => RECT { right: x, ..r },
        "right" => RECT { left: x, ..r },
        "top" => RECT { bottom: y, ..r },
        "bottom" => RECT { top: y, ..r },
        "top_left" => RECT { right: x, bottom: y, ..r },
        "top_right" => RECT { left: x, bottom: y, ..r },
        "bottom_left" => RECT { right: x, top: y, ..r },
        "bottom_right" => RECT { left: x, top: y, ..r },
        "center" => RECT { left: r.left + w / 6, top: r.top + h / 8, right: r.right - w / 6, bottom: r.bottom - h / 8 },
        _ => return None,
    })
}
pub fn put(h: HWND, r: RECT) -> Result<()> {
    unsafe {
        let _ = ShowWindow(h, SW_RESTORE);
        // Windows draws an invisible border around a window. Without this, two halves would leave a gap.
        let (mut out, mut seen) = (RECT::default(), RECT::default());
        let _ = GetWindowRect(h, &mut out);
        let shadow = DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, (&mut seen as *mut RECT).cast(), std::mem::size_of::<RECT>() as u32).is_ok();
        let e = if shadow { [seen.left - out.left, seen.top - out.top, out.right - seen.right, out.bottom - seen.bottom].map(|x| x.clamp(0, 20)) } else { [0; 4] };
        SetWindowPos(h, None, r.left - e[0], r.top - e[1], r.right - r.left + e[0] + e[2], r.bottom - r.top + e[1] + e[3], SWP_NOZORDER)
            .map_err(|_| Error::Denied("Windows does not allow this window to be moved. It may run as administrator.".into()))?;
        let _ = SetForegroundWindow(h);
    }
    Ok(())
}
pub fn snap(want: &str, side: &str) -> Result<String> {
    let (h, w) = handle(want)?;
    let a = work_area(unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) })?;
    put(h, region(a, side).ok_or_else(|| Error::invalid("Unknown side."))?)?;
    Ok(w.title)
}
pub fn resize(want: &str, width: i64, height: i64) -> Result<String> {
    let (h, w) = handle(want)?;
    let a = work_area(unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) })?;
    let (ww, hh) = ((width as i32).clamp(200, a.right - a.left), (height as i32).clamp(150, a.bottom - a.top));
    let (x, y) = (a.left + (a.right - a.left - ww) / 2, a.top + (a.bottom - a.top - hh) / 2);
    put(h, RECT { left: x, top: y, right: x + ww, bottom: y + hh })?;
    Ok(w.title)
}
unsafe extern "system" fn add_monitor(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
    (*(l.0 as *mut Vec<HMONITOR>)).push(m);
    true.into()
}
fn monitors() -> Vec<HMONITOR> {
    let mut v: Vec<HMONITOR> = vec![];
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(add_monitor), LPARAM(&mut v as *mut _ as isize)) };
    v
}
pub fn next_monitor(want: &str) -> Result<String> {
    let (h, w) = handle(want)?;
    let all = monitors();
    if all.len() < 2 {
        return Err(Error::invalid("Only one screen is connected."));
    }
    let now = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) };
    let i = all.iter().position(|m| *m == now).unwrap_or(0);
    put(h, region(work_area(all[(i + 1) % all.len()])?, "center").unwrap_or_default())?;
    Ok(w.title)
}
fn set_top(h: HWND, on: bool) -> Result<()> {
    unsafe { SetWindowPos(h, Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) }.map_err(|_| Error::Denied("Windows does not allow this window to be changed.".into()))
}
pub fn keep_on_top(want: &str, on: bool) -> Result<String> {
    let (h, w) = handle(want)?;
    set_top(h, on)?;
    Ok(w.title)
}
/// Turns "always on top" of the window in front on or off, and tells which.
pub fn toggle_top() -> Result<bool> {
    let h = unsafe { GetForegroundWindow() };
    if h.is_invalid() {
        return Err(Error::NotFound("No window is in front.".into()));
    }
    let on = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } & WS_EX_TOPMOST.0 as isize == 0;
    set_top(h, on)?;
    Ok(on)
}
pub fn screens() -> Vec<String> {
    let dpi = f64::from(unsafe { GetDpiForSystem() }) / 96.0;
    monitors().iter().enumerate().filter_map(|(i, m)| {
        let mut x = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe { GetMonitorInfoW(*m, &mut x) }.as_bool().then(|| { let r = x.rcMonitor; format!("Screen {}: {} x {}{}", i + 1, r.right - r.left, r.bottom - r.top, if x.dwFlags & 1 == 1 { format!(", main screen, scale {:.0}%", dpi * 100.0) } else { String::new() }) })
    }).collect()
}
/// Key combinations of Windows itself, by name.
pub fn windows_keys(what: &str) -> Result<()> {
    let k = |c: u8| VIRTUAL_KEY(u16::from(c));
    match what {
        "task_view" => press(&[VK_LWIN, VK_TAB]),
        "new_desktop" => press(&[VK_LWIN, VK_CONTROL, k(b'D')]),
        "next_desktop" => press(&[VK_LWIN, VK_CONTROL, VK_RIGHT]),
        "previous_desktop" => press(&[VK_LWIN, VK_CONTROL, VK_LEFT]),
        "close_desktop" => press(&[VK_LWIN, VK_CONTROL, VK_F4]),
        "quick_settings" => press(&[VK_LWIN, k(b'A')]),
        "notifications" => press(&[VK_LWIN, k(b'N')]),
        "clipboard_history" => press(&[VK_LWIN, k(b'V')]),
        "snip" => press(&[VK_LWIN, VK_SHIFT, k(b'S')]),
        "project" => press(&[VK_LWIN, k(b'P')]),
        "start" => press(&[VK_LWIN]),
        "emoji" => press(&[VK_LWIN, VIRTUAL_KEY(0xBE)]),
        "minimize_all" => press(&[VK_LWIN, k(b'M')]),
        _ => Err(Error::invalid("Unknown part of Windows.")),
    }
}
/// Ends a program that has a window, for example one that no longer reacts. Unsaved work in it is lost.
pub fn end_program(want: &str) -> Result<String> {
    let w = find(want)?;
    let p = w.program.to_lowercase();
    if p.starts_with("nexus") || ["explorer", "applicationframehost", "shellexperiencehost", "searchhost", "startmenuexperiencehost", "systemsettings", ""].contains(&p.as_str()) {
        return Err(Error::Denied("NEXUS does not end this program, because Windows needs it.".into()));
    }
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, false, w.pid).map_err(|_| Error::Denied("Windows does not allow this program to be ended.".into()))?;
        let r = TerminateProcess(h, 1);
        let _ = CloseHandle(h);
        r?;
    }
    Ok(w.program)
}

// ---------------------------------------------------------------- power, look and sounds of Windows

pub fn screen_off() -> Result<()> {
    std::thread::spawn(|| {
        // The click that allowed this would wake the screen at once.
        std::thread::sleep(std::time::Duration::from_secs(2));
        let _ = unsafe { PostMessageW(Some(HWND_BROADCAST), WM_SYSCOMMAND, WPARAM(SC_MONITORPOWER as usize), LPARAM(2)) };
    });
    Ok(())
}
static AWAKE: std::sync::Mutex<Option<std::sync::mpsc::Sender<()>>> = std::sync::Mutex::new(None);
/// Windows ties this wish to a thread, so one is kept for as long as it lasts.
pub fn keep_awake(on: bool) {
    let mut a = AWAKE.lock().unwrap_or_else(|p| p.into_inner());
    *a = None;
    if on {
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || unsafe {
            SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED);
            let _ = rx.recv();
            SetThreadExecutionState(ES_CONTINUOUS);
        });
        *a = Some(tx);
    }
}
const PLANS: [(&str, GUID); 3] = [("balanced", GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e)), ("high_performance", GUID::from_u128(0x8c5e7fda_e8bf_4a96_9a85_a6e23a8c635c)), ("power_saver", GUID::from_u128(0xa1841308_3541_4fab_bc81_f71556f20b4a))];
pub fn power_plan() -> Result<String> {
    unsafe {
        let mut p: *mut GUID = std::ptr::null_mut();
        PowerGetActiveScheme(None, &mut p).ok()?;
        let g = *p;
        let _ = LocalFree(Some(HLOCAL(p.cast())));
        Ok(PLANS.iter().find(|x| x.1 == g).map_or("a plan of its own", |x| x.0).replace('_', " "))
    }
}
pub fn set_power_plan(name: &str) -> Result<()> {
    let g = PLANS.iter().find(|x| x.0 == name).ok_or_else(|| Error::invalid("Unknown power plan."))?.1;
    unsafe { PowerSetActiveScheme(None, Some(&g)) }.ok().map_err(|_| Error::NotFound("This computer does not offer that power plan. Many laptops only have “balanced”.".into()))
}
const THEME: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
pub fn set_windows_theme(light: bool) -> Result<()> {
    let (k, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(THEME)?;
    for v in ["AppsUseLightTheme", "SystemUsesLightTheme"] {
        k.set_value(v, &u32::from(light))?;
    }
    let what = HSTRING::from("ImmersiveColorSet");
    unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(what.as_ptr() as isize), SMTO_ABORTIFHUNG, 200, None) };
    Ok(())
}
pub fn set_wallpaper(path: &std::path::Path) -> Result<()> {
    let p = HSTRING::from(crate::knowledge::plain(path));
    unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(p.as_ptr() as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) }.map_err(Into::into)
}
/// Names of what starts together with Windows, for this user and for everyone.
pub fn startup_programs() -> Vec<String> {
    use winreg::{enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE}, RegKey};
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    let read = |root, who: &str| RegKey::predef(root).open_subkey(RUN).map(|k| k.enum_values().flatten().map(|v| format!("{} ({who})", v.0)).collect::<Vec<_>>()).unwrap_or_default();
    [read(HKEY_CURRENT_USER, "this user"), read(HKEY_LOCAL_MACHINE, "all users")].concat()
}
pub fn beep(good: bool) {
    let _ = unsafe { MessageBeep(if good { MB_OK } else { MB_ICONHAND }) };
}
/// The user's Pictures folder, for the small background copy that has no application handle.
pub fn pictures() -> Result<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None)?;
        let s = p.to_string().map_err(|_| Error::Other("The Pictures folder could not be found.".into()));
        CoTaskMemFree(Some(p.0 as *const _));
        Ok(PathBuf::from(s?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(title: &str, program: &str) -> Window {
        Window { hwnd: 1, title: title.into(), program: program.into(), minimized: false, pid: 0 }
    }
    #[test]
    fn the_program_wins_over_a_word_in_another_title() {
        let all = [w("How to use notepad - Browser", "msedge"), w("Untitled", "Notepad")];
        assert_eq!(match_window(&all, "notepad").unwrap().program, "Notepad");
        assert_eq!(match_window(&all, "how to").unwrap().program, "msedge");
        assert!(match_window(&all, "x").is_none() && match_window(&all, "word").is_none());
    }
    #[test]
    fn halves_and_quarters_meet_without_gaps() {
        let r = RECT { left: 0, top: 0, right: 1921, bottom: 1040 };
        let g = |s: &str| region(r, s).unwrap();
        assert_eq!((g("left").right, g("left").right), (g("right").left, g("top_right").left));
        assert_eq!((g("top").bottom, g("bottom").bottom), (g("bottom_left").top, 1040));
        assert!(region(r, "middle").is_none());
    }
    #[test]
    fn pictures_are_valid_png() {
        let p = png(&[255, 0, 0, 0, 255, 0], 2, 1).unwrap();
        assert_eq!(&p[..4], b"\x89PNG");
    }
    #[test]
    fn reads_without_changing_anything() {
        assert!(!windows().is_empty() || std::env::var("CI").is_ok());
        if let Ok((v, _)) = volume() {
            assert!(v <= 100);
        }
        if let Ok(b) = brightness() {
            assert!(b <= 100);
        }
        let _ = recycle_bin();
    }
    /// Touches the real computer and puts everything back: `cargo test live_desktop -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_desktop() {
        let (v, m) = volume().unwrap();
        set_volume(i64::from(v)).unwrap();
        set_mute(m).unwrap();
        assert!(volume().unwrap().0.abs_diff(v) <= 1);
        println!("volume {v}% muted {m}");
        match brightness() {
            Ok(b) => {
                set_brightness(i64::from(b)).unwrap();
                println!("brightness {b}%");
            }
            Err(e) => println!("brightness: {e}"),
        }
        let old = clipboard().unwrap();
        set_clipboard("NEXUS é 你好").unwrap();
        assert_eq!(clipboard().unwrap(), "NEXUS é 你好");
        set_clipboard(&old).unwrap();
        let p = capture().unwrap();
        println!("screen {} KB, {} windows, bin {:?}", p.len() / 1024, windows().len(), recycle_bin());
        assert!(p.len() > 20_000);
    }
}
