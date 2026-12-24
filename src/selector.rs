//! Selector temporal creado sólo al pulsar Marcar o Mover en pantalla.
use crate::{
    capture::{Dib, Res},
    config::*,
    overlay::Fonts,
    source::wide,
};
use std::{
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub enum Edit {
    Mark(u32),
    Exclude,
    Move(u32),
}
struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
fn rect(r: Region) -> RECT {
    RECT {
        left: r.x,
        top: r.y,
        right: r.x + r.w,
        bottom: r.y + r.h,
    }
}
unsafe fn draw(dc: HDC, s: &str, x: i32, y: i32, color: u32) {
    SetTextColor(dc, color);
    let text = wide(s);
    TextOutW(dc, x, y, text.as_ptr(), (text.len() - 1) as i32);
}
fn sample(z: &Zone, b: Region, windowed: bool) -> (i32, i32) {
    let r = z
        .region(windowed)
        .map(|v| if windowed { v } else { v.shift(-b.x, -b.y) });
    let (x, y) = match z.placement {
        Placement::TopCenter => (b.w / 2 - 100, 24),
        Placement::BottomCenter => (b.w / 2 - 100, b.h - 24 - z.size),
        Placement::LeftList => (24, b.h / 3),
        Placement::RightList => (b.w - 240, b.h / 3),
        Placement::Above => r.map(|v| (v.x, v.y - z.size - 2)).unwrap_or((b.w / 3, b.h / 2)),
        Placement::Over => r.map(|v| (v.x, v.y)).unwrap_or((b.w / 3, b.h / 2)),
        _ => r
            .map(|v| (v.x, v.y + z.size + 2))
            .unwrap_or((b.w / 3, b.h / 2)),
    };
    (x + z.offset[0], y + z.offset[1])
}
pub fn select(mut profile: Profile, b: Region, edit: Edit, scale: i32) -> Res<Option<Profile>> {
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = wide("GT11Selection");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(DefWindowProcW);
        wc.hInstance = instance;
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_CROSS);
        RegisterClassW(&wc);
        let buffer = Dib::new(b.w, b.h)?;
        let dc = buffer.dc();
        let h = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            b.x,
            b.y,
            b.w,
            b.h,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if h.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        let _guard = Window(h);
        SetLayeredWindowAttributes(h, 0, 142, LWA_ALPHA);
        SetWindowDisplayAffinity(h, 0x11);
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
        let mut fonts = Fonts::new();
        let mut start = None;
        let mut last = None;
        let mut armed = false;
        let mut anchor = [0, 0];
        let windowed = profile.windowed();
        let moving = matches!(edit, Edit::Move(_));
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_MOUSEWHEEL {
                    if let Edit::Move(id) = edit {
                        let z = profile.zone_mut(id).unwrap();
                        z.size =
                            (z.size + ((msg.wParam >> 16) as i16).signum() as i32).clamp(8, 60);
                        last = None;
                    }
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let key = |k: u16| GetAsyncKeyState(k as i32) < 0;
            if IsWindow(h) == 0 || key(VK_ESCAPE) || Instant::now() > deadline {
                return Ok(None);
            }
            let mut p: POINT = std::mem::zeroed();
            GetCursorPos(&mut p);
            let (x, y) = ((p.x - b.x).clamp(0, b.w), (p.y - b.y).clamp(0, b.h));
            let down = key(VK_LBUTTON);
            if !down {
                armed = true;
            }
            if down && armed && start.is_none() {
                start = Some((x, y));
                if let Edit::Move(id) = edit {
                    anchor = profile.zone_mut(id).unwrap().offset;
                }
            }
            let mut active = None;
            if let Some((sx, sy)) = start {
                if let Edit::Move(id) = edit {
                    profile.zone_mut(id).unwrap().offset = [anchor[0] + x - sx, anchor[1] + y - sy];
                    if !down {
                        start = None;
                    }
                } else {
                    let r = Region {
                        x: x.min(sx),
                        y: y.min(sy),
                        w: (x - sx).abs(),
                        h: (y - sy).abs(),
                    };
                    active = Some(r);
                    if !down {
                        if r.w >= 16 && r.h >= 12 {
                            let saved = if windowed { r } else { r.shift(b.x, b.y) };
                            match edit {
                                Edit::Mark(id) => profile
                                    .zone_mut(id)
                                    .unwrap()
                                    .set_region(windowed, Some(saved)),
                                Edit::Exclude => {
                                    profile.exclusions_active = true;
                                    profile.excluded_mut().push(saved);
                                }
                                _ => {}
                            }
                            return Ok(Some(profile));
                        }
                        start = None;
                    }
                }
            }
            if moving && key(VK_RETURN) {
                return Ok(Some(profile));
            }
            if last != Some((x, y, down)) {
                last = Some((x, y, down));
                PatBlt(dc, 0, 0, b.w, b.h, BLACKNESS);
                let normal = fonts.get(18, &Look::default());
                let old = SelectObject(dc, normal);
                SetBkMode(dc, TRANSPARENT as i32);
                let brush = CreateSolidBrush(0x6edaff);
                for z in &profile.zones {
                    if let Some(r) = z.region(windowed) {
                        let r = if windowed { r } else { r.shift(-b.x, -b.y) };
                        FrameRect(dc, &rect(r), brush);
                        draw(dc, &z.name, r.x + 6, r.y + 4, 0x6edaff);
                    }
                }
                for &r in profile.excluded() {
                    let r = if windowed { r } else { r.shift(-b.x, -b.y) };
                    FrameRect(dc, &rect(r), brush);
                    draw(dc, "Excluida", r.x + 5, r.y + 4, 0x8080ff);
                }
                if let Some(r) = active {
                    FrameRect(dc, &rect(r), brush);
                    draw(
                        dc,
                        &format!("{} × {} px", r.w, r.h),
                        r.x,
                        (r.y - 27).max(0),
                        0xffffff,
                    );
                }
                let help = if let Edit::Move(id) = edit {
                    let z = profile.zone_mut(id).unwrap();
                    let (tx, ty) = sample(z, b, windowed);
                    SelectObject(dc, fonts.get((scale * z.size / 100).max(8), &z.look));
                    let [r, g, bl] = z.color;
                    draw(
                        dc,
                        "Traducción de ejemplo",
                        tx,
                        ty,
                        u32::from_le_bytes([r, g, bl, 0]),
                    );
                    SelectObject(dc, normal);
                    format!("Arrastra para mover  ·  Rueda para ajustar ({} px)  ·  Intro guarda  ·  Esc cancela",z.size)
                } else {
                    "Arrastra sobre el texto y suelta para guardar  ·  Esc cancela".to_string()
                };
                draw(dc, &help, (b.w / 2 - 325).max(6), b.h - 42, 0xffffff);
                SelectObject(dc, old);
                DeleteObject(brush);
                let target = GetDC(h);
                BitBlt(target, 0, 0, b.w, b.h, dc, 0, 0, SRCCOPY);
                ReleaseDC(h, target);
            }
            std::thread::sleep(Duration::from_millis(16));
        }
    }
}
