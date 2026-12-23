//! Capa Win32 por píxel. Sólo se vuelve a componer cuando cambia una etiqueta visible.
use crate::{
    capture::{Dib, Res},
    config::*,
    engine::Scene,
    layout::{self, Label, Measure},
    source::wide,
};
use std::{collections::HashMap, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

pub struct Fonts {
    dc: HDC,
    fonts: HashMap<i32, HFONT>,
}
impl Fonts {
    pub fn new() -> Self {
        Self {
            dc: unsafe { CreateCompatibleDC(null_mut()) },
            fonts: HashMap::new(),
        }
    }
    pub fn get(&mut self, size: i32) -> HFONT {
        *self.fonts.entry(size).or_insert_with(|| unsafe {
            CreateFontW(
                -size,
                0,
                0,
                0,
                600,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                ANTIALIASED_QUALITY as u32,
                0,
                wide("Segoe UI").as_ptr(),
            )
        })
    }
}
impl Drop for Fonts {
    fn drop(&mut self) {
        unsafe {
            DeleteDC(self.dc);
            for f in self.fonts.values() {
                DeleteObject(*f);
            }
        }
    }
}
impl Measure for Fonts {
    fn measure(&mut self, s: &str, size: i32, width: i32) -> (i32, i32) {
        unsafe {
            let f = self.get(size);
            let old = SelectObject(self.dc, f);
            let mut r = RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: 0,
            };
            DrawTextW(
                self.dc,
                wide(s).as_mut_ptr(),
                -1,
                &mut r,
                DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX,
            );
            SelectObject(self.dc, old);
            (r.right.max(1), r.bottom.max(1))
        }
    }
}

fn paint(
    dib: &mut Dib,
    origin: Region,
    labels: &[Label],
    fonts: &mut Fonts,
    outline: i32,
    backdrop: i32,
) {
    dib.bytes().fill(0);
    let dc = dib.dc();
    unsafe {
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0xffffff);
        for label in labels {
            let r = label.rect.shift(-origin.x, -origin.y);
            let old = SelectObject(dc, fonts.get(label.size));
            let mut rect = RECT {
                left: r.x + outline,
                top: r.y + outline,
                right: r.x + r.w - outline,
                bottom: r.y + r.h - outline,
            };
            let flags = DT_WORDBREAK | DT_NOPREFIX | if label.center { DT_CENTER } else { 0 };
            let mut measure = rect;
            let mut text = wide(&label.text);
            DrawTextW(dc, text.as_mut_ptr(), -1, &mut measure, flags | DT_CALCRECT);
            rect.top += ((rect.bottom - measure.bottom) / 2).max(0);
            DrawTextW(dc, text.as_mut_ptr(), -1, &mut rect, flags);
            SelectObject(dc, old);
        }
    }
    let stride = dib.w;
    let px = dib.bytes();
    let mut mask = Vec::new();
    for label in labels {
        let r = label.rect.shift(-origin.x, -origin.y);
        let [red, green, blue] = label.color;
        let fg = [blue, green, red];
        let [red, green, blue] = label.cover.unwrap_or([0; 3]);
        let bg = [blue, green, red];
        let opacity = if label.cover.is_some() {
            255
        } else {
            backdrop * 255 / 100
        };
        mask.clear();
        for y in 0..r.h {
            let row = 4 * ((r.y + y) * stride + r.x) as usize;
            mask.extend(
                px[row..row + r.w as usize * 4]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|v| v[1]),
            );
        }
        for y in 0..r.h {
            for x in 0..r.w {
                let index = 4 * ((r.y + y) * stride + r.x + x) as usize;
                let ink = mask[(y * r.w + x) as usize] as i32;
                let mut edge = ink;
                if ink < 255 && outline > 0 {
                    for yy in (y - outline).max(0)..=(y + outline).min(r.h - 1) {
                        for xx in (x - outline).max(0)..=(x + outline).min(r.w - 1) {
                            edge = edge.max(mask[(yy * r.w + xx) as usize] as i32);
                        }
                    }
                }
                let base = (255 - edge) * opacity / 255;
                for k in 0..3 {
                    px[index + k] = ((ink * fg[k] as i32 + base * bg[k] as i32) / 255) as u8;
                }
                px[index + 3] = (edge + base) as u8;
            }
        }
    }
}
pub struct Overlay {
    hwnd: HWND,
    fonts: Fonts,
    last: Vec<Label>,
    style: (i32, i32),
    buffer: Option<Dib>,
}
impl Overlay {
    pub fn new() -> Res<Self> {
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let class = wide("GT11Subtitles");
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(DefWindowProcW);
            wc.hInstance = instance;
            wc.lpszClassName = class.as_ptr();
            RegisterClassW(&wc);
            let h = CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOPMOST
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW,
                class.as_ptr(),
                class.as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                instance,
                std::ptr::null(),
            );
            if h.is_null() {
                return Err(std::io::Error::last_os_error().into());
            }
            SetWindowDisplayAffinity(h, 0x11);
            Ok(Self {
                hwnd: h,
                fonts: Fonts::new(),
                last: vec![],
                style: (0, 0),
                buffer: None,
            })
        }
    }
    pub fn hide(&mut self) {
        if self.hwnd.is_null() {
            return;
        }
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
        }
        self.last.clear();
        self.buffer = None;
    }
    pub fn reset_layout(&mut self) {
        self.last.clear();
        self.style = (-1, -1);
    }
    pub fn draw(&mut self, scene: &Scene, cfg: &Config) -> Res<()> {
        let labels = layout::arrange_stable(scene, cfg, &mut self.fonts, &self.last);
        let style = (cfg.outline, cfg.backdrop);
        if labels == self.last && style == self.style {
            return Ok(());
        }
        let Some(r) = labels.iter().map(|l| l.rect).reduce(Region::union) else {
            self.hide();
            return Ok(());
        };
        if !self
            .buffer
            .as_ref()
            .is_some_and(|d| d.w == r.w && d.h == r.h)
        {
            self.buffer = Some(Dib::new(r.w, r.h)?);
        }
        let dib = self.buffer.as_mut().unwrap();
        paint(dib, r, &labels, &mut self.fonts, cfg.outline, cfg.backdrop);
        unsafe {
            let pos = POINT { x: r.x, y: r.y };
            let size = SIZE { cx: r.w, cy: r.h };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            if UpdateLayeredWindow(
                self.hwnd,
                null_mut(),
                &pos,
                &size,
                dib.dc(),
                &POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                return Err(std::io::Error::last_os_error().into());
            }
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        self.last = labels;
        self.style = style;
        Ok(())
    }
}
impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_null() {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

#[cfg(test)]
impl Overlay {
    pub fn test_stub() -> Self {
        Self {
            hwnd: null_mut(),
            fonts: Fonts::new(),
            last: vec![],
            style: (0, 0),
            buffer: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_is_antialiased_and_premultiplied() {
        let mut d = Dib::new(200, 40).unwrap();
        let rect = Region {
            x: 100,
            y: 100,
            w: 200,
            h: 40,
        };
        paint(
            &mut d,
            rect,
            &[Label {
                original: rect,
                rect,
                text: "Misión de prueba".into(),
                color: [255, 225, 84],
                size: 18,
                center: false,
                cover: None,
            }],
            &mut Fonts::new(),
            1,
            0,
        );
        let px = d.bytes();
        assert!(px.as_chunks::<4>().0.iter().any(|p| p[3] > 0 && p[3] < 255));
        assert!(px.as_chunks::<4>().0.iter().any(|p| p[2] > 220));
        assert!(px
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[..3].iter().all(|v| *v <= p[3])));
    }
}
