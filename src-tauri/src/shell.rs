//! Smaller parts of Windows: the sound of single programs, what is playing, the taskbar, Explorer and the mouse.
use crate::{
    desktop,
    error::{Error, Result},
};
use windows::{
    core::{Interface, HSTRING, PWSTR},
    Media::Control::{GlobalSystemMediaTransportControlsSessionManager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Playing},
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, RECT, WPARAM},
        Media::Audio::{eMultimedia, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator},
        System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED},
        UI::{Input::KeyboardAndMouse::SwapMouseButton, WindowsAndMessaging::*},
    },
};

fn com<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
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
}

pub struct Sounding {
    pub program: String,
    pub percent: u8,
    pub muted: bool,
}
unsafe fn sessions() -> Result<Vec<(String, ISimpleAudioVolume)>> {
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let d = e.GetDefaultAudioEndpoint(eRender, eMultimedia).map_err(|_| Error::NotFound("No loudspeaker was found.".into()))?;
    let m: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None)?;
    let l = m.GetSessionEnumerator()?;
    let mut out = vec![];
    for i in 0..l.GetCount()? {
        let c: IAudioSessionControl2 = l.GetSession(i)?.cast()?;
        let pid = c.GetProcessId().unwrap_or(0);
        let mut name = desktop::program(pid);
        if name.is_empty() {
            let p: PWSTR = c.GetDisplayName()?;
            name = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            if pid == 0 || name.is_empty() { name = "System sounds".into() }
        }
        out.push((name, c.cast::<ISimpleAudioVolume>()?));
    }
    Ok(out)
}
pub fn sounding() -> Result<Vec<Sounding>> {
    com(|| unsafe {
        let mut v: Vec<Sounding> = vec![];
        for (program, s) in sessions()? {
            if !v.iter().any(|x| x.program == program) {
                v.push(Sounding { program, percent: (s.GetMasterVolume()? * 100.0).round() as u8, muted: s.GetMute()?.as_bool() });
            }
        }
        Ok(v)
    })
}
/// Changes one program and leaves all others as they are.
pub fn set_sound(want: &str, percent: Option<i64>, muted: Option<bool>) -> Result<String> {
    let want = want.trim().to_lowercase();
    com(move || unsafe {
        let mut found = None;
        for (program, s) in sessions()? {
            let p = program.to_lowercase();
            if want.len() >= 2 && (p == want || p.contains(&want) || want.contains(&p)) {
                if let Some(v) = percent {
                    s.SetMasterVolume(v.clamp(0, 100) as f32 / 100.0, std::ptr::null())?;
                }
                if let Some(m) = muted {
                    s.SetMute(m, std::ptr::null())?;
                }
                found = Some(program);
            }
        }
        found.ok_or_else(|| Error::NotFound("That program is not playing anything. It appears here once it has made a sound.".into()))
    })
}

pub fn now_playing() -> Result<String> {
    com(|| {
        let none = || Error::NotFound("Nothing is playing in a program that tells Windows about it.".into());
        let m = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()?;
        let s = m.GetCurrentSession().map_err(|_| none())?;
        let p = s.TryGetMediaPropertiesAsync()?.join()?;
        let t = s.GetTimelineProperties().ok();
        let sec = |d: windows::core::Result<windows::Foundation::TimeSpan>| d.map(|d| d.duration / 10_000_000).unwrap_or(0);
        let time = t.map(|t| (sec(t.Position()), sec(t.EndTime()))).filter(|x| x.1 > 0).map(|(a, b)| format!(", {}:{:02} of {}:{:02}", a / 60, a % 60, b / 60, b % 60)).unwrap_or_default();
        let state = match s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()) { Ok(Playing::Playing) => "Playing", Ok(Playing::Paused) => "Paused", _ => "Stopped" };
        let g = |h: windows::core::Result<HSTRING>| h.map(|h| h.to_string_lossy()).unwrap_or_default();
        let (title, by, album) = (g(p.Title()), g(p.Artist()), g(p.AlbumTitle()));
        if title.is_empty() { return Err(none()) }
        Ok(format!("{state}: {title}{}{}{time}", if by.is_empty() { by } else { format!(" by {by}") }, if album.is_empty() { album } else { format!(", from {album}") }))
    })
}

const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
fn advanced(name: &str, v: u32) -> Result<()> {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(ADVANCED)?.0.set_value(name, &v)?;
    let what = HSTRING::from("TraySettings");
    unsafe {
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(what.as_ptr() as isize), SMTO_ABORTIFHUNG, 200, None);
        // Open folders show the change after they are drawn again.
        windows::Win32::UI::Shell::SHChangeNotify(windows::Win32::UI::Shell::SHCNE_ASSOCCHANGED, windows::Win32::UI::Shell::SHCNF_IDLIST, None, None);
    }
    Ok(())
}
pub fn align_taskbar(centre: bool) -> Result<()> {
    advanced("TaskbarAl", u32::from(centre))
}
pub fn show_extensions(on: bool) -> Result<()> {
    advanced("HideFileExt", u32::from(!on))
}
pub fn show_hidden(on: bool) -> Result<()> {
    advanced("Hidden", if on { 1 } else { 2 })
}
/// 1 is the slowest, 20 the fastest, 10 what Windows starts with.
pub fn pointer_speed(v: Option<i64>) -> Result<i64> {
    let mut now = 0i32;
    unsafe {
        if let Some(v) = v {
            SystemParametersInfoW(SPI_SETMOUSESPEED, 0, Some(v.clamp(1, 20) as usize as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE)?;
        }
        SystemParametersInfoW(SPI_GETMOUSESPEED, 0, Some((&mut now as *mut i32).cast()), Default::default())?;
    }
    Ok(i64::from(now))
}
/// For left-handed people. It lasts until the user signs out, or longer if it is set in the settings of Windows.
pub fn swap_buttons(on: bool) {
    let _ = unsafe { SwapMouseButton(on) };
}

// ---------------------------------------------------------------- more about windows

pub fn move_window(want: &str, x: i64, y: i64) -> Result<String> {
    let w = desktop::find(want)?;
    unsafe {
        let h = HWND(w.hwnd as *mut _);
        let _ = ShowWindow(h, SW_RESTORE);
        SetWindowPos(h, None, x.clamp(-20_000, 20_000) as i32, y.clamp(-20_000, 20_000) as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER)?;
    }
    Ok(w.title)
}
pub fn transparency(want: &str, percent: i64) -> Result<String> {
    let w = desktop::find(want)?;
    unsafe {
        let h = HWND(w.hwnd as *mut _);
        let now = GetWindowLongPtrW(h, GWL_EXSTYLE);
        // Below this a window could hardly be found again.
        let see = 100 - percent.clamp(0, 80);
        SetWindowLongPtrW(h, GWL_EXSTYLE, now | WS_EX_LAYERED.0 as isize);
        SetLayeredWindowAttributes(h, COLORREF(0), (see * 255 / 100) as u8, LWA_ALPHA).map_err(|_| Error::Denied("Windows does not allow this window to be changed.".into()))?;
    }
    Ok(w.title)
}
/// All windows beside and below each other, the one used last first.
pub fn tile() -> Result<usize> {
    let l: Vec<_> = desktop::windows().into_iter().filter(|w| !w.minimized && !w.program.to_lowercase().starts_with("nexus")).take(9).collect();
    if l.is_empty() {
        return Err(Error::NotFound("No other program is open.".into()));
    }
    let area = desktop::main_area()?;
    for (w, r) in l.iter().zip(grid(area, l.len())).rev() {
        let _ = desktop::put(HWND(w.hwnd as *mut _), r);
    }
    Ok(l.len())
}
pub fn grid(a: RECT, n: usize) -> Vec<RECT> {
    let cols = (n as f64).sqrt().ceil() as usize;
    let rows = n.div_ceil(cols.max(1));
    let (w, h) = (a.right - a.left, a.bottom - a.top);
    (0..n).map(|i| {
        let (r, c) = (i / cols, i % cols);
        // The last row shares its whole width.
        let here = if r + 1 == rows { n - r * cols } else { cols } as i32;
        let (c, r, rows) = (c as i32, r as i32, rows as i32);
        RECT { left: a.left + w * c / here, right: a.left + w * (c + 1) / here, top: a.top + h * r / rows, bottom: a.top + h * (r + 1) / rows }
    }).collect()
}
pub fn minimize_others(want: &str) -> Result<usize> {
    let keep = if want.trim().is_empty() { desktop::windows().into_iter().find(|w| !w.minimized && !w.program.to_lowercase().starts_with("nexus")).ok_or_else(|| Error::NotFound("No other program is open.".into()))? } else { desktop::find(want)? };
    let l: Vec<_> = desktop::windows().into_iter().filter(|w| w.hwnd != keep.hwnd && !w.minimized).collect();
    for w in &l {
        let _ = unsafe { ShowWindow(HWND(w.hwnd as *mut _), SW_MINIMIZE) };
    }
    Ok(l.len())
}
/// Asks every window of a program to close. Each may still ask to save.
pub fn close_all(want: &str) -> Result<usize> {
    let first = desktop::find(want)?;
    if first.program.to_lowercase().starts_with("nexus") {
        return Err(Error::Denied("NEXUS does not close itself this way.".into()));
    }
    let l: Vec<_> = desktop::windows().into_iter().filter(|w| w.program == first.program).collect();
    for w in &l {
        unsafe { PostMessageW(Some(HWND(w.hwnd as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) }?;
    }
    Ok(l.len())
}
pub fn picture_of(want: &str) -> Result<(String, Vec<u8>)> {
    let title = desktop::focus(want)?;
    std::thread::sleep(std::time::Duration::from_millis(350));
    let w = desktop::find(want)?;
    let mut r = RECT::default();
    unsafe { GetWindowRect(HWND(w.hwnd as *mut _), &mut r) }?;
    Ok((title, desktop::capture_part(Some(r))?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_share_the_whole_screen() {
        let a = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        for n in 1..=9 {
            let g = grid(a, n);
            let area: i64 = g.iter().map(|r| i64::from(r.right - r.left) * i64::from(r.bottom - r.top)).sum();
            assert_eq!((g.len(), area), (n, 1920 * 1040), "{n}");
        }
    }
    #[test]
    fn reads_without_changing_anything() {
        assert!((1..=20).contains(&pointer_speed(None).unwrap()));
        let _ = (sounding().map(|l| l.len()), now_playing());
    }
}
