//! Marks on top of the screen: frames, arrows and short texts that point at something. Clicks go through them, they
//! disappear by themselves, and pictures of the screen do not contain them.
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect, GetStockObject, InvalidateRect, LineTo, MoveToEx, RoundRect, SelectObject, SetBkMode, SetTextColor,
            CLEARTYPE_QUALITY, DEFAULT_CHARSET, DT_CALCRECT, DT_NOPREFIX, DT_WORDBREAK, HDC, HOLLOW_BRUSH, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, GetSystemMetrics, PostQuitMessage, RegisterClassW, SetLayeredWindowAttributes, SetTimer, SetWindowDisplayAffinity, SetWindowPos,
            ShowWindow, HWND_TOPMOST, LWA_COLORKEY, MSG, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_SHOWNOACTIVATE, WDA_EXCLUDEFROMCAPTURE,
            WM_DESTROY, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Frame,
    Circle,
    Arrow,
    Line,
    Text,
    /// A small sign at the top of the screen.
    Sign,
}
#[derive(Debug, Clone)]
pub struct Mark {
    pub kind: Kind,
    /// Screen coordinates. For arrows and lines the first point is the start and the second the end.
    pub at: [i32; 4],
    pub text: String,
    pub until: Instant,
}
struct Board {
    marks: Vec<Mark>,
    open: bool,
}
static BOARD: Mutex<Board> = Mutex::new(Board { marks: vec![], open: false });
/// This colour stands for nothing at all.
const NOTHING: COLORREF = COLORREF(0x0003_0201);
const fn rgb(r: u32, g: u32, b: u32) -> COLORREF {
    COLORREF(r | g << 8 | b << 16)
}
const ACCENT: COLORREF = rgb(40, 200, 255);

fn board() -> std::sync::MutexGuard<'static, Board> {
    BOARD.lock().unwrap_or_else(|p| p.into_inner())
}
pub fn show(kind: Kind, at: [i32; 4], text: &str, seconds: f32) {
    let mut b = board();
    if kind == Kind::Sign {
        b.marks.retain(|m| m.kind != Kind::Sign);
    }
    if b.marks.len() < 60 {
        b.marks.push(Mark { kind, at, text: text.chars().take(400).collect(), until: Instant::now() + Duration::from_secs_f32(seconds.clamp(0.3, 60.0)) });
    }
    if !b.open {
        b.open = true;
        std::thread::spawn(run);
    }
}
pub fn clear() {
    board().marks.clear();
}
#[cfg(test)]
pub fn count() -> usize {
    board().marks.iter().filter(|m| m.until > Instant::now() && m.kind != Kind::Sign).count()
}

fn origin() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN)) }
}
fn run() {
    unsafe {
        let made = (|| {
            let inst = GetModuleHandleW(PCWSTR::null())?;
            let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: w!("NexusMarks"), ..Default::default() };
            RegisterClassW(&c);
            let (x, y) = origin();
            let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("NexusMarks"), w!("NEXUS"), WS_POPUP, x, y, GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN), None, None, Some(inst.into()), None)?;
            SetLayeredWindowAttributes(h, NOTHING, 255, LWA_COLORKEY)?;
            // Automated tests, which use a data folder of their own, look at the marks in a picture of the screen.
            if std::env::var_os("NEXUS_DATA_DIR").is_none() {
                let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
            }
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            SetTimer(Some(h), 1, 120, None);
            windows::core::Result::Ok(())
        })();
        if made.is_err() {
            let mut b = board();
            b.open = false;
            b.marks.clear();
            return;
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            DispatchMessageW(&m);
        }
    }
}
unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    static DRAWN: Mutex<usize> = Mutex::new(0);
    match msg {
        WM_TIMER => {
            let mut b = board();
            b.marks.retain(|m| m.until > Instant::now());
            let n = b.marks.iter().map(|m| m.at.iter().map(|v| *v as usize).fold(m.text.len() + 7, |a, v| a.wrapping_mul(31).wrapping_add(v))).fold(1usize, |a, v| a.wrapping_mul(131).wrapping_add(v));
            if b.marks.is_empty() {
                b.open = false;
                drop(b);
                let _ = DestroyWindow(h);
            } else {
                let mut d = DRAWN.lock().unwrap_or_else(|p| p.into_inner());
                if *d != n {
                    *d = n;
                    let _ = InvalidateRect(Some(h), None, true);
                }
                drop(b);
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
        WM_PAINT => {
            let mut p = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut p);
            let back = CreateSolidBrush(NOTHING);
            FillRect(dc, &p.rcPaint, back);
            let _ = DeleteObject(back.into());
            let marks = board().marks.clone();
            marks.iter().for_each(|m| draw(dc, m));
            let _ = EndPaint(h, &p);
        }
        WM_DESTROY => {
            *DRAWN.lock().unwrap_or_else(|p| p.into_inner()) = 0;
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    LRESULT(0)
}
unsafe fn draw(dc: HDC, m: &Mark) {
    let (ox, oy) = origin();
    let [a, b, c, d] = [m.at[0] - ox, m.at[1] - oy, m.at[2] - ox, m.at[3] - oy];
    // A dark line below the bright one keeps the mark visible on every background.
    for (width, colour) in [(9, rgb(0, 24, 48)), (4, ACCENT)] {
        let pen = CreatePen(PS_SOLID, width, colour);
        let (old, brush) = (SelectObject(dc, pen.into()), SelectObject(dc, GetStockObject(HOLLOW_BRUSH)));
        match m.kind {
            Kind::Frame => { let _ = RoundRect(dc, a - 6, b - 6, c + 6, d + 6, 14, 14); }
            Kind::Circle => { let _ = Ellipse(dc, a - 8, b - 8, c + 8, d + 8); }
            Kind::Arrow | Kind::Line => {
                let _ = MoveToEx(dc, a, b, None);
                let _ = LineTo(dc, c, d);
                if m.kind == Kind::Arrow {
                    let angle = f64::from(d - b).atan2(f64::from(c - a));
                    for turn in [2.6, -2.6] {
                        let _ = MoveToEx(dc, c, d, None);
                        let _ = LineTo(dc, c + (22.0 * (angle + turn).cos()) as i32, d + (22.0 * (angle + turn).sin()) as i32);
                    }
                }
            }
            Kind::Text | Kind::Sign => {}
        }
        SelectObject(dc, brush);
        SelectObject(dc, old);
        let _ = DeleteObject(pen.into());
    }
    if m.text.is_empty() {
        return;
    }
    let sign = m.kind == Kind::Sign;
    let font = CreateFontW(if sign { -19 } else { -23 }, 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, Default::default(), Default::default(), CLEARTYPE_QUALITY, 0, &HSTRING::from("Segoe UI"));
    let old = SelectObject(dc, font.into());
    let mut t: Vec<u16> = m.text.encode_utf16().collect();
    let mut r = RECT { left: 0, top: 0, right: 520, bottom: 0 };
    DrawTextW(dc, &mut t, &mut r, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX);
    let (w, h) = (r.right, r.bottom);
    let (sw, sh) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
    let (x, y) = match m.kind {
        Kind::Sign => (a - w / 2, b),
        Kind::Text => (a, b),
        Kind::Arrow | Kind::Line => (a - w / 2, if b < d { b - h - 16 } else { b + 16 }),
        _ => (a, if b > h + 40 { b - h - 26 } else { d + 22 }),
    };
    let (x, y) = (x.clamp(14, (sw - w - 14).max(14)), y.clamp(10, (sh - h - 10).max(10)));
    let (brush, pen) = (CreateSolidBrush(rgb(2, 26, 52)), CreatePen(PS_SOLID, 2, ACCENT));
    let (ob, op) = (SelectObject(dc, brush.into()), SelectObject(dc, pen.into()));
    let _ = RoundRect(dc, x - 12, y - 7, x + w + 12, y + h + 8, 14, 14);
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, rgb(232, 246, 255));
    r = RECT { left: x, top: y, right: x + w + 2, bottom: y + h + 2 };
    DrawTextW(dc, &mut t, &mut r, DT_WORDBREAK | DT_NOPREFIX);
    for o in [ob, op, old] {
        SelectObject(dc, o);
    }
    let _ = DeleteObject(brush.into());
    let _ = DeleteObject(pen.into());
    let _ = DeleteObject(font.into());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn marks_come_and_go() {
        show(Kind::Frame, [10, 10, 60, 40], "Here", 0.5);
        show(Kind::Sign, [300, 8, 0, 0], "NEXUS", 0.5);
        assert_eq!(count(), 1);
        std::thread::sleep(Duration::from_millis(1100));
        assert_eq!(count(), 0);
        assert!(!board().open, "the window is gone");
    }
}
