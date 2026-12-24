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
    fonts: HashMap<(i32, Weight, bool), HFONT>,
}
impl Fonts {
    pub fn new() -> Self {
        Self {
            dc: unsafe { CreateCompatibleDC(null_mut()) },
            fonts: HashMap::new(),
        }
    }
    pub fn get(&mut self, size: i32, look: &Look) -> HFONT {
        let key = (size, look.weight, look.italic);
        *self.fonts.entry(key).or_insert_with(|| unsafe {
            let (family, weight) = look.weight.font();
            CreateFontW(
                -size,
                0,
                0,
                0,
                weight,
                look.italic as u32,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                ANTIALIASED_QUALITY as u32,
                0,
                wide(family).as_ptr(),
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
    fn measure(&mut self, s: &str, size: i32, width: i32, look: &Look) -> (i32, i32) {
        unsafe {
            let f = self.get(size, look);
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
            // La última letra en cursiva sobresale de su ancho.
            (r.right.max(1) + if look.italic { size / 6 + 1 } else { 0 }, r.bottom.max(1))
        }
    }
}

fn paint(dib: &mut Dib, origin: Region, labels: &[Label], fonts: &mut Fonts) {
    dib.bytes().fill(0);
    let dc = dib.dc();
    unsafe {
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0xffffff);
        for label in labels {
            let r = label.rect.shift(-origin.x, -origin.y);
            let old = SelectObject(dc, fonts.get(label.size, &label.look));
            let (lead, trail) = label.look.margins();
            let mut rect = RECT {
                left: r.x + lead,
                top: r.y + lead,
                right: r.x + r.w - trail,
                bottom: r.y + r.h - trail,
            };
            let align = match label.look.align {
                Align::Auto if label.center => DT_CENTER,
                Align::Center => DT_CENTER,
                Align::Right => DT_RIGHT,
                _ => 0,
            };
            let flags = DT_WORDBREAK | DT_NOPREFIX | align;
            let mut measure = rect;
            let mut text = wide(&label.text);
            DrawTextW(dc, text.as_mut_ptr(), -1, &mut measure, flags | DT_CALCRECT);
            rect.top += ((rect.bottom - measure.bottom) / 2).max(0);
            // La cursiva puede salirse unos píxeles del rectángulo: el margen ya los incluye.
            DrawTextW(dc, text.as_mut_ptr(), -1, &mut rect, flags | DT_NOCLIP);
            SelectObject(dc, old);
        }
        GdiFlush();
    }
    let stride = dib.w;
    let px = dib.bytes();
    let bgr = |[r, g, b]: [u8; 3]| [b as i32, g as i32, r as i32];
    for label in labels {
        let r = label.rect.shift(-origin.x, -origin.y);
        let look = &label.look;
        let (w, h) = (r.w as usize, r.h as usize);
        let fg = bgr(label.color);
        let line = bgr(look.outline_color);
        let bg = bgr(label.cover.unwrap_or(look.backdrop_color));
        let opacity = if label.cover.is_some() { 255 } else { look.backdrop * 255 / 100 };
        let mut ink = Vec::with_capacity(w * h);
        for y in 0..r.h {
            let row = 4 * ((r.y + y) * stride + r.x) as usize;
            ink.extend(px[row..row + w * 4].as_chunks::<4>().0.iter().map(|v| v[1]));
        }
        let edge = grow(&ink, w, h, look.outline as usize);
        let d = look.shadow as usize;
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let p = 4 * ((r.y as usize + y) * stride as usize + r.x as usize + x);
                let (a, e) = (ink[i] as i32, edge[i] as i32);
                // De abajo arriba: fondo, sombra, contorno y letra.
                let dark = if d > 0 && x >= d && y >= d { edge[i - d * w - d] as i32 * 200 / 255 } else { 0 };
                let back = opacity * (255 - dark) / 255;
                let rest = 255 - e;
                for k in 0..3 {
                    px[p + k] = ((a * fg[k] + (e - a) * line[k] + rest * back / 255 * bg[k]) / 255) as u8;
                }
                px[p + 3] = (e + rest * (dark + back) / 255) as u8;
            }
        }
    }
}
/// Engorda la máscara `n` píxeles en todas direcciones, primero por filas y luego por columnas.
fn grow(mask: &[u8], w: usize, h: usize, n: usize) -> Vec<u8> {
    if n == 0 {
        return mask.to_vec();
    }
    let mut rows = vec![0; w * h];
    for (src, dst) in mask.chunks_exact(w).zip(rows.chunks_exact_mut(w)) {
        for (x, v) in dst.iter_mut().enumerate() {
            *v = *src[x.saturating_sub(n)..(x + n + 1).min(w)].iter().max().unwrap();
        }
    }
    let mut out = vec![0; w * h];
    for (y, dst) in out.chunks_exact_mut(w).enumerate() {
        for src in rows.chunks_exact(w).take(y + n + 1).skip(y.saturating_sub(n)) {
            dst.iter_mut().zip(src).for_each(|(d, s)| *d = (*d).max(*s));
        }
    }
    out
}
/// Dibuja un texto suelto igual que sobre el juego. Devuelve ancho, alto y RGBA premultiplicado.
pub fn sample(text: &str, z: &Zone, size: i32, width: i32) -> Res<(i32, i32, Vec<u8>)> {
    let mut fonts = Fonts::new();
    let (lead, trail) = z.look.margins();
    let pad = lead + trail;
    let (w, h) = fonts.measure(text, size, (width - pad).max(1), &z.look);
    let rect = Region { x: 0, y: 0, w: w + pad, h: h + pad };
    let label = Label {
        rect,
        original: rect,
        text: text.into(),
        size,
        color: z.color,
        cover: None,
        center: !z.placement.follows_text(),
        look: z.look,
    };
    let mut dib = Dib::new(rect.w, rect.h)?;
    paint(&mut dib, rect, &[label], &mut fonts);
    let mut px = dib.bytes().to_vec();
    px.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.swap(0, 2));
    Ok((rect.w, rect.h, px))
}
pub struct Overlay {
    hwnd: HWND,
    fonts: Fonts,
    last: Vec<Label>,
    stale: bool,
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
                stale: false,
                buffer: None,
            })
        }
    }
    /// Permite o impide que la capa salga en capturas de pantalla y videos.
    pub fn capturable(&self, yes: bool) {
        if !self.hwnd.is_null() {
            unsafe { SetWindowDisplayAffinity(self.hwnd, if yes { 0 } else { 0x11 }) };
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
        self.stale = true;
    }
    pub fn draw(&mut self, scene: &Scene, cfg: &Config) -> Res<()> {
        let labels = layout::arrange_stable(scene, cfg, &mut self.fonts, &self.last);
        if labels == self.last && !self.stale {
            return Ok(());
        }
        self.stale = false;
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
        paint(dib, r, &labels, &mut self.fonts);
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
            stale: false,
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
                look: Look::default(),
            }],
            &mut Fonts::new(),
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
    #[test]
    fn looks_change_the_pixels() {
        let render = |f: &dyn Fn(&mut Look)| {
            let mut z = Zone { size: 24, color: [255; 3], ..Zone::default() };
            f(&mut z.look);
            sample("Busca al capitán", &z, 24, 400).unwrap()
        };
        // Suma de blanco: cuánta tinta tiene el texto.
        let ink = |v: &(i32, i32, Vec<u8>)| v.2.as_chunks::<4>().0.iter().map(|p| p[0] as u64).sum::<u64>();
        let base = render(&|_| {});
        let weights = Weight::ALL.map(|w| ink(&render(&|l| l.weight = w)));
        assert!(weights.is_sorted_by(|a, b| a < b), "{weights:?}");
        assert_ne!(render(&|l| l.italic = true).2, base.2);
        let shadow = render(&|l| l.shadow = 4);
        assert_eq!((shadow.0, shadow.1), (base.0 + 4, base.1 + 4));
        let has = |v: &(i32, i32, Vec<u8>), c: [u8; 4]| v.2.as_chunks::<4>().0.contains(&c);
        assert!(has(&render(&|l| (l.outline, l.outline_color) = (3, [200, 0, 0])), [200, 0, 0, 255]));
        assert!(has(&render(&|l| (l.backdrop, l.backdrop_color) = (100, [0, 90, 0])), [0, 90, 0, 255]));
        for v in [&shadow, &render(&|l| (l.shadow, l.backdrop, l.outline) = (8, 55, 5))] {
            assert!(v.2.as_chunks::<4>().0.iter().all(|p| p[..3].iter().all(|c| *c <= p[3])));
        }
    }
}
