//! Direct control of the Windows desktop: sound, brightness, clipboard, windows, power and screen capture.
//! Every function takes typed values. Nothing here builds a command line from text.
use crate::error::{Error, Result};
use std::path::PathBuf;
use windows::{
    core::{BOOL, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{CloseHandle, GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, WPARAM},
        Graphics::Gdi::{
            BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
            CAPTUREBLT, DIB_RGB_COLORS, SRCCOPY,
        },
        Media::Audio::{eConsole, eRender, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator},
        Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING},
        System::{
            Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED},
            DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData},
            Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE},
            Power::SetSuspendState,
            Shutdown::LockWorkStation,
            Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION},
            IO::DeviceIoControl,
        },
        UI::{
            Input::KeyboardAndMouse::{
                SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_D, VK_LWIN, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE,
                VK_MEDIA_PREV_TRACK, VK_MEDIA_STOP,
            },
            Shell::{SHEmptyRecycleBinW, SHQueryRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHQUERYRBINFO},
            WindowsAndMessaging::{
                EnumWindows, GetSystemMetrics, GetWindow, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, SetForegroundWindow, ShowWindow,
                GW_OWNER, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_RESTORE, WM_CLOSE,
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
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    e.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)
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

fn press(keys: &[VIRTUAL_KEY]) -> Result<()> {
    let key = |k: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } },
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

pub struct Window {
    hwnd: isize,
    pub title: String,
    pub program: String,
    pub minimized: bool,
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
            out.push(Window { hwnd: h.0 as isize, title, program: program(pid), minimized: IsIconic(h).as_bool() });
        }
    }
    true.into()
}
fn program(pid: u32) -> String {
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
fn find(want: &str) -> Result<Window> {
    let mut all = windows();
    let i = match_window(&all, want).map(|m| m.hwnd).ok_or_else(|| Error::NotFound(format!("No open window matches “{want}”.")))?;
    Ok(all.swap_remove(all.iter().position(|w| w.hwnd == i).unwrap_or(0)))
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
pub fn sleep() -> Result<()> {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(3));
        unsafe { SetSuspendState(0, 0, 0) };
    });
    Ok(())
}
/// A minute's notice, so a mistake can be taken back.
pub fn power_off(restart: bool) -> Result<()> {
    shutdown(&[if restart { "/r" } else { "/s" }, "/t", "60", "/c", "NEXUS"])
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
    let bad = || Error::Other("Windows did not allow a picture of the screen.".into());
    unsafe {
        let (x, y, w, h) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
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
fn png(rgb: &[u8], w: u32, h: u32) -> Result<Vec<u8>> {
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    e.write_header().and_then(|mut x| x.write_image_data(rgb)).map_err(|e| Error::Other(e.to_string()))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(title: &str, program: &str) -> Window {
        Window { hwnd: 1, title: title.into(), program: program.into(), minimized: false }
    }
    #[test]
    fn the_program_wins_over_a_word_in_another_title() {
        let all = [w("How to use notepad - Browser", "msedge"), w("Untitled", "Notepad")];
        assert_eq!(match_window(&all, "notepad").unwrap().program, "Notepad");
        assert_eq!(match_window(&all, "how to").unwrap().program, "msedge");
        assert!(match_window(&all, "x").is_none() && match_window(&all, "word").is_none());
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
