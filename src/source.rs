//! Ventanas y monitores.
use crate::config::{Region, WindowRef};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::Threading::GetCurrentProcessId,
    UI::WindowsAndMessaging::*,
};

#[derive(Clone, Debug)]
pub struct Window {
    pub id: usize,
    pub info: WindowRef,
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn is_ours(h: HWND) -> bool {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        pid == GetCurrentProcessId()
    }
}

unsafe extern "system" fn collect(h: HWND, l: LPARAM) -> BOOL {
    if IsWindowVisible(h) == 0 || IsIconic(h) != 0 || is_ours(h) {
        return 1;
    }
    if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0 {
        return 1;
    }
    // Windows mantiene "fantasmas" de apps de la Tienda: visibles pero ocultos.
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(
        h,
        DWMWA_CLOAKED as u32,
        (&mut cloaked as *mut u32).cast(),
        4,
    );
    if cloaked != 0 {
        return 1;
    }
    let mut buf = [0u16; 512];
    let n = GetWindowTextW(h, buf.as_mut_ptr(), 512);
    let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    let n = GetClassNameW(h, buf.as_mut_ptr(), 512);
    let class = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    if !title.trim().is_empty() && class != "Progman" {
        (*(l as *mut Vec<Window>)).push(Window {
            id: h as usize,
            info: WindowRef { title, class },
        });
    }
    1
}

pub fn list() -> Vec<Window> {
    let mut v: Vec<Window> = Vec::new();
    unsafe {
        EnumWindows(Some(collect), (&mut v as *mut Vec<Window>) as LPARAM);
    }
    v.sort_by_key(|w| w.info.title.to_lowercase());
    v
}

/// Título exacto o, si el juego lo cambió, la única ventana de la misma clase.
pub fn find(want: &WindowRef) -> Option<usize> {
    let all = list();
    if let Some(w) = all
        .iter()
        .find(|w| w.info == *want)
        .or_else(|| all.iter().find(|w| w.info.title == want.title))
    {
        return Some(w.id);
    }
    if !want.title.to_lowercase().contains("archeage") {
        return None;
    }
    let mut same = all
        .iter()
        .filter(|w| w.info.title.to_lowercase().contains("archeage"))
        .filter(|w| w.info.class == want.class);
    match (same.next(), same.next()) {
        (Some(w), None) => Some(w.id),
        _ => None,
    }
}

pub fn bounds(id: usize) -> Option<Region> {
    unsafe {
        let h = id as HWND;
        if IsWindow(h) == 0 || IsIconic(h) != 0 || IsWindowVisible(h) == 0 {
            return None;
        }
        let mut r: RECT = std::mem::zeroed();
        if GetWindowRect(h, &mut r) == 0 {
            return None;
        }
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        (w > 0 && h > 0 && w <= 8192 && h <= 8192).then_some(Region {
            x: r.left,
            y: r.top,
            w,
            h,
        })
    }
}

/// El juego está delante, o lo está este programa (para ajustar viendo el resultado).
pub fn in_front(id: usize) -> bool {
    let fg = unsafe { GetForegroundWindow() };
    fg as usize == id || (!fg.is_null() && is_ours(fg))
}

/// Monitor donde cae la mayor parte de la región.
pub fn monitor_of(r: Region) -> Region {
    unsafe {
        let rect = RECT {
            left: r.x,
            top: r.y,
            right: r.x + r.w,
            bottom: r.y + r.h,
        };
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
            return Region {
                x: 0,
                y: 0,
                w: GetSystemMetrics(SM_CXSCREEN),
                h: GetSystemMetrics(SM_CYSCREEN),
            };
        }
        let m = info.rcMonitor;
        Region {
            x: m.left,
            y: m.top,
            w: m.right - m.left,
            h: m.bottom - m.top,
        }
    }
}

/// Rectángulo que abarca todos los monitores.
pub fn desktop() -> Region {
    unsafe {
        Region {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN),
            y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            w: GetSystemMetrics(SM_CXVIRTUALSCREEN),
            h: GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}

pub fn primary() -> Region {
    unsafe {
        Region {
            x: 0,
            y: 0,
            w: GetSystemMetrics(SM_CXSCREEN),
            h: GetSystemMetrics(SM_CYSCREEN),
        }
    }
}
