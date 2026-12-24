//! Captura GDI con búfer reutilizable y lectura OCR de Windows.
use crate::config::{ColorFilter, Region};
use windows::{
    core::HSTRING,
    Globalization::Language,
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
};
use windows_sys::Win32::{Graphics::Gdi::*, Storage::Xps::PrintWindow};

pub type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// Texto leído. `y` es el borde inferior, donde se cuelga la traducción.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Line {
    pub text: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Color medio alrededor del texto, para taparlo sin que desentone.
    pub bg: [u8; 3],
}
impl Line {
    pub fn rect(&self) -> Region {
        Region {
            x: self.x,
            y: self.y - self.h,
            w: self.w,
            h: self.h,
        }
    }
}

/// Mapa de bits de 32 bits en memoria compartida con GDI: se lee sin copias intermedias.
pub struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    pub w: i32,
    pub h: i32,
}
impl Dib {
    pub fn new(w: i32, h: i32) -> Res<Self> {
        unsafe {
            if w <= 0 || h <= 0 || i64::from(w) * i64::from(h) > 67_108_864 {
                return Err("Imagen demasiado grande".into());
            }
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() {
                return Err("Windows no pudo crear el búfer de imagen".into());
            }
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB;
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(
                dc,
                &info,
                DIB_RGB_COLORS,
                &mut bits,
                std::ptr::null_mut(),
                0,
            );
            if bmp.is_null() || bits.is_null() {
                DeleteDC(dc);
                return Err("Windows no pudo reservar memoria para la imagen".into());
            }
            let old = SelectObject(dc, bmp);
            Ok(Self {
                dc,
                bmp,
                old,
                bits: bits.cast(),
                w,
                h,
            })
        }
    }
    pub fn dc(&self) -> HDC {
        self.dc
    }
    pub fn bytes(&mut self) -> &mut [u8] {
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize)
        }
    }
}
impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

fn is_black(px: &[u8]) -> bool {
    !px.as_chunks::<4>()
        .0
        .iter()
        .any(|p| p[0] > 8 || p[1] > 8 || p[2] > 8)
}

#[derive(Default)]
pub struct Capturer {
    dib: Option<Dib>,
}
impl Capturer {
    fn fit(&mut self, w: i32, h: i32) -> Res<&mut Dib> {
        if w <= 0 || h <= 0 || w > 8192 || h > 8192 {
            return Err("Tamaño de captura no válido".into());
        }
        if !self.dib.as_ref().is_some_and(|d| d.w >= w && d.h >= h) {
            let (ow, oh) = self.dib.as_ref().map_or((0, 0), |d| (d.w, d.h));
            self.dib = Some(Dib::new(w.max(ow), h.max(oh))?);
        }
        Ok(self.dib.as_mut().unwrap())
    }

    fn crop(dib: &mut Dib, x: i32, y: i32, w: i32, h: i32) -> Vec<u8> {
        let stride = dib.w as usize * 4;
        let (x, y, w, h) = (x as usize * 4, y as usize, w as usize * 4, h as usize);
        let all = dib.bytes();
        let mut out = Vec::with_capacity(w * h);
        for row in y..y + h {
            out.extend_from_slice(&all[row * stride + x..row * stride + x + w]);
        }
        for p in out.as_chunks_mut::<4>().0 {
            p[3] = 255;
        }
        out
    }

    pub fn screen(&mut self, r: Region) -> Res<Vec<u8>> {
        let dib = self.fit(r.w, r.h)?;
        unsafe {
            let dc = GetDC(std::ptr::null_mut());
            let ok = BitBlt(dib.dc(), 0, 0, r.w, r.h, dc, r.x, r.y, SRCCOPY);
            ReleaseDC(std::ptr::null_mut(), dc);
            if ok == 0 {
                return Err("No se pudo capturar la pantalla".into());
            }
        }
        let px = Self::crop(dib, 0, 0, r.w, r.h);
        if is_black(&px) {
            return Err("La imagen llega en negro. Pon el juego en «ventana sin bordes».".into());
        }
        Ok(px)
    }

    /// Captura la ventana una sola vez y recorta todas las zonas pedidas (relativas a ella).
    pub fn window(&mut self, id: usize, b: Region, zones: &[Region]) -> Res<Vec<Res<Vec<u8>>>> {
        let dib = self.fit(b.w, b.h)?;
        let ok = unsafe {
            PatBlt(dib.dc(), 0, 0, dib.w, dib.h, BLACKNESS);
            PrintWindow(id as _, dib.dc(), 2)
        };
        if ok == 0 || is_black(dib.bytes()) {
            return Err(
                "Esta ventana no se deja capturar. Elige «Pantalla principal» como fuente.".into(),
            );
        }
        Ok(zones
            .iter()
            .map(|r| {
                if r.x < 0 || r.y < 0 || r.w <= 0 || r.h <= 0 || r.x + r.w > b.w || r.y + r.h > b.h
                {
                    return Err("La zona queda fuera de la ventana. Márcala de nuevo.".into());
                }
                Ok(Self::crop(dib, r.x, r.y, r.w, r.h))
            })
            .collect())
    }
}

pub fn engine(lang: &str) -> Res<OcrEngine> {
    Language::CreateLanguage(&HSTRING::from(lang))
        .and_then(|l| OcrEngine::TryCreateFromLanguage(&l))
        .map_err(|_| format!("Windows no tiene instalado el lector de texto para «{lang}». Añade ese idioma en Configuración › Hora e idioma.").into())
}

/// Idiomas que Windows puede leer en este equipo: (código, nombre).
pub fn languages() -> Vec<(String, String)> {
    let get = || -> windows::core::Result<Vec<(String, String)>> {
        let mut v = Vec::new();
        for l in OcrEngine::AvailableRecognizerLanguages()? {
            v.push((l.LanguageTag()?.to_string(), l.DisplayName()?.to_string()));
        }
        Ok(v)
    };
    get().unwrap_or_default()
}

fn noise(s: &str, ignored: &[String]) -> bool {
    let n = s.to_lowercase();
    let n = n.trim_matches(|c: char| !c.is_alphanumeric());
    crate::hud::ignore_line(n)
        || matches!(
            n,
            "enter"
                | "escape"
                | "esc"
                | "report"
                | "send"
                | "close"
                | "tab"
                | "shift"
                | "ctrl"
                | "alt"
                | "h"
                | "h option"
                | "press h"
                | "enter send"
                | "esc close"
        )
        || [
            "activar windows",
            "activate windows",
            "go to settings",
            "ve a configuraci",
        ]
        .iter()
        .any(|x| n.contains(x))
        || ignored.iter().any(|x| x == n)
        || n.chars().filter(|c| c.is_alphabetic()).count() < 2
}

/// Frases a ignorar escritas por el usuario, una por línea.
pub fn parse_ignored(s: &str) -> Vec<String> {
    s.lines()
        .map(|l| {
            l.to_lowercase()
                .trim_matches(|c: char| !c.is_alphanumeric())
                .to_owned()
        })
        .filter(|l| !l.is_empty())
        .collect()
}

/// Aísla el texto claro: lo deja negro sobre blanco. Devuelve `None` si el fondo es claro,
/// porque ahí la limpieza estropea la lectura en vez de mejorarla.
pub fn clean(px: &[u8], filter: ColorFilter) -> Option<Vec<u8>> {
    if filter == ColorFilter::Any {
        return None;
    }
    let mut bright = 0usize;
    let mut out = Vec::with_capacity(px.len());
    for p in px.as_chunks::<4>().0 {
        // El dorado tiene poco azul: para admitirlo se miran solo rojo y verde.
        let lo = if filter == ColorFilter::WhiteGold {
            p[1].min(p[2])
        } else {
            p[0].min(p[1]).min(p[2])
        };
        bright += (lo > 150) as usize;
        let v = 255 - ((lo as i32 - 150) * 3).clamp(0, 255) as u8;
        out.extend_from_slice(&[v, v, v, 255]);
    }
    (bright * 4 < px.len() / 4).then_some(out)
}

/// Dos imágenes muestran lo mismo salvo variaciones mínimas de color.
pub fn same_picture(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && (a == b || a.iter().zip(b).all(|(x, y)| x.abs_diff(*y) <= 24))
}

/// Pinta de negro las partes que no se quieren leer (coordenadas relativas a la imagen).
pub fn blank(px: &mut [u8], w: i32, h: i32, r: Region) {
    let (x0, x1) = (r.x.clamp(0, w), (r.x + r.w).clamp(0, w));
    for y in r.y.clamp(0, h)..(r.y + r.h).clamp(0, h) {
        let row = (y * w) as usize * 4;
        for p in px[row + x0 as usize * 4..row + x1 as usize * 4]
            .as_chunks_mut::<4>()
            .0
        {
            p[..3].fill(0);
        }
    }
}

/// Color medio del marco que rodea al texto.
fn around(px: &[u8], w: i32, h: i32, r: Region) -> [u8; 3] {
    let (mut sum, mut n) = ([0u32; 3], 0u32);
    let mut add = |x: i32, y: i32| {
        if x >= 0 && y >= 0 && x < w && y < h {
            let p = ((y * w + x) * 4) as usize;
            for c in 0..3 {
                sum[c] += px[p + 2 - c] as u32;
            }
            n += 1;
        }
    };
    for x in (r.x - 3..r.x + r.w + 3).step_by(3) {
        add(x, r.y - 3);
        add(x, r.y + r.h + 2);
    }
    for y in (r.y - 3..r.y + r.h + 3).step_by(3) {
        add(r.x - 3, y);
        add(r.x + r.w + 2, y);
    }
    sum.map(|s| (s / n.max(1)) as u8)
}

/// Windows a veces cree que la imagen está inclinada (hierba, tejados, cuerdas) y da las
/// posiciones sobre una copia girada desde el centro. Las devuelve a la imagen real.
fn straighten(r: Region, degrees: f64, w: i32, h: i32) -> Region {
    if degrees.abs() < 0.01 {
        return r;
    }
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (cx, cy) = (w as f64 / 2., h as f64 / 2.);
    let x = r.x as f64 + r.w as f64 / 2. - cx;
    let y = r.y as f64 + r.h as f64 / 2. - cy;
    Region {
        x: (cx + x * cos - y * sin - r.w as f64 / 2.).round() as i32,
        y: (cy + x * sin + y * cos - r.h as f64 / 2.).round() as i32,
        ..r
    }
}

pub struct Input<'a> {
    /// Imagen tal como se ve.
    pub raw: &'a [u8],
    /// Imagen ya limpia, si el fondo lo permitía.
    pub clean: Option<&'a [u8]>,
    /// Posición absoluta en pantalla.
    pub at: Region,
    pub filter: ColorFilter,
}

pub fn read(
    engine: &OcrEngine,
    input: &Input,
    ignored: &[String],
    obstacles: &mut Vec<Region>,
) -> Res<Vec<Line>> {
    let (px, at, filter) = (input.raw, input.at, input.filter);
    if at.w.max(at.h) as u32 > OcrEngine::MaxImageDimension()? {
        return Err("La zona es demasiado grande para el lector. Márcala más pequeña.".into());
    }
    let writer = DataWriter::new()?;
    writer.WriteBytes(input.clean.unwrap_or(px))?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Bgra8,
        at.w,
        at.h,
    )?;
    let result = engine.RecognizeAsync(&bitmap)?.get()?;
    // Sin ángulo detectado, Windows devuelve una referencia vacía.
    let angle = result.TextAngle().and_then(|a| a.Value()).unwrap_or(0.);
    let mut lines = Vec::new();
    for line in result.Lines()? {
        let mut groups = vec![Vec::new()];
        let mut end = 0;
        let mut split = false;
        for word in line.Words()? {
            let b = word.BoundingRect()?;
            let r = Region {
                x: b.X as i32,
                y: b.Y as i32,
                w: b.Width.ceil() as i32,
                h: b.Height.ceil() as i32,
            };
            let r = straighten(r, angle, at.w, at.h);
            let t = word.Text()?.to_string();
            if crate::hud::skip_word(&t, px, at.w, at.h, r) {
                obstacles.push(r.shift(at.x, at.y));
                groups.push(Vec::new());
                split = true;
                continue;
            }
            if end > 0 && r.x - end > r.h.max(10) * 3 {
                groups.push(Vec::new());
                split = true;
            }
            end = r.x + r.w;
            groups.last_mut().unwrap().push((t, r));
        }
        for group in groups.into_iter().filter(|v| !v.is_empty()) {
            let text = if split {
                group
                    .iter()
                    .map(|(t, _)| t.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                line.Text()?.to_string()
            };
            let (mut x, mut top, mut right, mut y) = (at.w, at.h, 0, 0);
            let (mut white, mut gold, mut colored) = (0, 0, 0);
            for (_, r) in group {
                let (x0, y0, x1, y1) = (r.x, r.y, r.x + r.w, r.y + r.h);
                (x, top, right, y) = (x.min(x0), top.min(y0), right.max(x1), y.max(y1));
                // Con la imagen limpia el color ya está filtrado.
                if filter == ColorFilter::Any || input.clean.is_some() {
                    continue;
                }
                for yy in (y0.max(0)..y1.min(at.h)).step_by(2) {
                    for xx in (x0.max(0)..x1.min(at.w)).step_by(2) {
                        let p = ((yy * at.w + xx) * 4) as usize;
                        let (b, g, r) = (px[p], px[p + 1], px[p + 2]);
                        let (hi, lo) = (b.max(g).max(r), b.min(g).min(r));
                        if lo >= 175 && hi - lo <= 25 {
                            white += 1
                        } else if r >= 150 && g >= 105 && r >= g && g > b.saturating_add(25) {
                            gold += 1
                        } else if hi >= 170 && hi - lo >= 45 {
                            colored += 1
                        }
                    }
                }
            }
            if x >= right || top >= y {
                continue;
            }
            obstacles.push(Region {
                x: at.x + x,
                y: at.y + top,
                w: right - x,
                h: y - top,
            });
            if noise(&text, ignored) {
                continue;
            }
            let hits = white
                + if filter == ColorFilter::WhiteGold {
                    gold
                } else {
                    0
                };
            if filter == ColorFilter::Any
                || input.clean.is_some()
                || (hits >= 3 && hits >= colored / 2)
            {
                let r = Region {
                    x,
                    y: top,
                    w: right - x,
                    h: y - top,
                };
                lines.push(Line {
                    text,
                    x: at.x + x,
                    y: at.y + y,
                    w: r.w,
                    h: r.h,
                    bg: around(px, at.w, at.h, r),
                });
            }
        }
    }
    lines.sort_by_key(|l| (l.y, l.x));
    Ok(lines)
}

/// Une renglones consecutivos de una misma frase. Es conservador: solo si el siguiente
/// empieza en minúscula, está alineado, pegado y tiene la misma altura. Así una lista
/// de opciones nunca se convierte en un párrafo.
pub fn merge(lines: Vec<Line>) -> Vec<Line> {
    let mut out: Vec<(Line, Line)> = Vec::new(); // (bloque, último renglón)
    for l in lines {
        let starts_lower = l.text.chars().next().is_some_and(char::is_lowercase);
        let fits = |last: &Line| {
            let (a, b) = (last.rect(), l.rect());
            let gap = b.y - (a.y + a.h);
            let left = (a.x - b.x).abs() <= a.h;
            let centered = ((a.x * 2 + a.w) - (b.x * 2 + b.w)).abs() <= a.h * 2;
            starts_lower
                && gap >= -a.h / 3
                && gap <= a.h
                && (a.h - b.h).abs() <= a.h / 2
                && (left || centered)
                && !last.text.ends_with(['.', '!', '?', ':'])
        };
        if let Some((block, last)) = out.iter_mut().rev().find(|(_, last)| fits(last)) {
            let top = (block.y - block.h).min(l.y - l.h);
            let right = (block.x + block.w).max(l.x + l.w);
            block.text = format!("{} {}", block.text, l.text);
            block.x = block.x.min(l.x);
            block.w = right - block.x;
            block.y = block.y.max(l.y);
            block.h = block.y - top;
            *last = l;
        } else {
            out.push((l.clone(), l));
        }
    }
    out.into_iter().map(|(b, _)| b).collect()
}

/// Aísla letras fijas usando el movimiento del fondo. Se aplica sólo al modo
/// de pantalla completa y se omite si el fondo es estático o muy claro.
pub fn stationary_text(px: &[u8], prev: &[u8]) -> Option<Vec<u8>> {
    if px.len() != prev.len() || px.is_empty() {
        return None;
    }
    let pairs = || px.as_chunks::<4>().0.iter().zip(prev.as_chunks::<4>().0);
    let diff = |a: &[u8; 4], b: &[u8; 4]| {
        a[0].abs_diff(b[0])
            .max(a[1].abs_diff(b[1]))
            .max(a[2].abs_diff(b[2]))
    };
    let (mut moving, mut bright, mut n) = (0, 0, 0);
    for (a, b) in pairs().step_by(61) {
        moving += usize::from(diff(a, b) > 22);
        bright += usize::from(a[1] > 165);
        n += 1;
    }
    if moving * 100 < n * 3 || bright * 2 > n {
        return None;
    }
    let mut out = Vec::with_capacity(px.len());
    for (a, b) in pairs() {
        let l = (a[1] as i32 * 2 + a[2] as i32 + a[0] as i32) / 4;
        let v = 255 - ((l - 105) * 2 - i32::from(diff(a, b)) * 5).clamp(0, 255) as u8;
        out.extend_from_slice(&[v, v, v, 255]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Caso real: hierba al sol. Windows midió -4,6° y desplazó la línea 50 píxeles.
    #[test]
    fn tilted_readings_return_to_their_place() {
        let real = Region { x: 1324, y: 740, w: 292, h: 24 };
        for angle in [-27.2_f64, -7., -4.6, 0., 3.5] {
            // Como la da Windows: girada al revés desde el centro de la imagen.
            let seen = straighten(real, -angle, 1920, 1080);
            assert_eq!(seen != real, angle != 0.);
            let back = straighten(seen, angle, 1920, 1080);
            assert!((back.x - real.x).abs() <= 1 && (back.y - real.y).abs() <= 1, "{angle}: {back:?}");
            assert_eq!((back.w, back.h), (real.w, real.h));
        }
    }
    #[test]
    fn noise_rules() {
        let ig = parse_ignored("Press F\n\n  Buy now! ");
        assert_eq!(ig, ["press f", "buy now"]);
        assert!(noise("[Press F]", &ig));
        assert!(noise("ESC", &ig));
        assert!(noise("12 -", &ig));
        assert!(!noise("Press F to open the door", &ig));
    }

    fn l(text: &str, x: i32, y: i32, w: i32) -> Line {
        Line {
            text: text.into(),
            x,
            y,
            w,
            h: 20,
            bg: [0; 3],
        }
    }
    #[test]
    fn merges_sentences_but_not_lists() {
        let m = merge(vec![
            l("You should have never", 100, 50, 300),
            l("come back here.", 100, 76, 200),
            l("Talk to him", 100, 110, 150),
        ]);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].text, "You should have never come back here.");
        assert_eq!((m[0].y, m[0].h, m[0].w), (76, 46, 300));
        assert_eq!(
            merge(vec![
                l("Tell the truth", 10, 50, 100),
                l("Lie about it", 10, 76, 100)
            ])
            .len(),
            2
        );
        // Columnas distintas no se mezclan.
        assert_eq!(
            merge(vec![
                l("Left column", 10, 50, 100),
                l("right side", 900, 52, 100)
            ])
            .len(),
            2
        );
    }
    #[test]
    fn clean_only_on_dark_backgrounds() {
        let dark: Vec<u8> = (0..400)
            .flat_map(|i| {
                if i % 10 == 0 {
                    [255, 255, 255, 255]
                } else {
                    [30, 30, 30, 255]
                }
            })
            .collect();
        let c = clean(&dark, ColorFilter::White).unwrap();
        assert_eq!((c[0], c[4]), (0, 255));
        let sky: Vec<u8> = (0..400).flat_map(|_| [230, 190, 170, 255]).collect();
        assert!(clean(&sky, ColorFilter::White).is_none());
        assert!(clean(&dark, ColorFilter::Any).is_none());
        // Dorado (BGR 90,200,235) solo cuenta si se pide.
        let gold: Vec<u8> = (0..400)
            .flat_map(|i| {
                if i % 10 == 0 {
                    [90, 200, 235, 255]
                } else {
                    [30, 30, 30, 255]
                }
            })
            .collect();
        assert!(clean(&gold, ColorFilter::WhiteGold).unwrap()[0] < 120);
        assert_eq!(clean(&gold, ColorFilter::White).unwrap()[0], 255);
    }
    #[test]
    fn blank_clips_to_image() {
        let mut px = vec![9u8; 4 * 4 * 4];
        blank(
            &mut px,
            4,
            4,
            Region {
                x: 2,
                y: 2,
                w: 50,
                h: 50,
            },
        );
        assert_eq!((px[0], px[(2 * 4 + 2) * 4], px[(2 * 4 + 1) * 4]), (9, 0, 9));
        blank(
            &mut px,
            4,
            4,
            Region {
                x: -50,
                y: -50,
                w: 10,
                h: 10,
            },
        );
    }
}
