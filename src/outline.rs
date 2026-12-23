//! Comprueba si siguen en pantalla los trazos de una línea ya reconocida.
//! Las muestras son relativas a la captura y no se persisten.
use crate::config::Region;

#[derive(Clone, Copy)]
struct Stroke {
    ink: usize,
    edge: usize,
    level: u8,
    band: usize,
}
#[derive(Clone)]
pub struct Outline {
    samples: Vec<Stroke>,
    length: usize,
}
#[inline]
fn level(p: &[u8], i: usize) -> u8 {
    ((p[i] as u16 + 2 * p[i + 1] as u16 + p[i + 2] as u16) / 4) as u8
}
impl Outline {
    pub fn learn(px: &[u8], prev: &[u8], area: Region, rect: Region) -> Option<Self> {
        if !area.contains(rect)
            || rect.w < 10
            || rect.h < 6
            || rect.h > 180
            || px.len() != prev.len()
            || px.len() != (area.w * area.h * 4) as usize
        {
            return None;
        }
        let mut samples = Vec::new();
        let r = rect.shift(-area.x, -area.y);
        // Hasta doce bandas para detectar también los cambios de una sola palabra.
        let bands = (r.w / 16).clamp(2, 12) as usize;
        let mut counts = [0; 12];
        let step = (r.w / 220).max(1) as usize;
        for x in (r.x.max(2)..(r.x + r.w).min(area.w - 2)).step_by(step) {
            let band = ((x - r.x) * bands as i32 / r.w) as usize;
            for y in r.y.max(2)..(r.y + r.h).min(area.h - 2) {
                if counts[band] >= 32 {
                    break;
                }
                let i = ((y * area.w + x) * 4) as usize;
                let v = level(px, i);
                if v < 138 || v.abs_diff(level(prev, i)) > 38 {
                    continue;
                }
                let stride = area.w as usize * 4;
                let mut best = None;
                for off in [4, stride, 8, 2 * stride] {
                    for j in [i - off, i + off] {
                        let dark = level(px, j).max(level(prev, j));
                        if dark < 105
                            && v.saturating_sub(dark) >= 70
                            && best.is_none_or(|(_, d)| d > dark)
                        {
                            best = Some((j, dark));
                        }
                    }
                }
                if let Some((edge, _)) = best {
                    counts[band] += 1;
                    samples.push(Stroke {
                        ink: i,
                        edge,
                        level: v,
                        band,
                    });
                }
            }
        }
        let filled = counts.iter().filter(|&&n| n >= 3).count();
        (samples.len() >= 16 && filled * 2 >= bands).then_some(Self {
            samples,
            length: px.len(),
        })
    }
    pub fn visible(&self, px: &[u8]) -> bool {
        if px.len() != self.length {
            return false;
        }
        let mut hits = 0;
        let mut counts = [0; 12];
        let mut correct = [0; 12];
        for s in &self.samples {
            counts[s.band] += 1;
            let v = level(px, s.ink);
            if v.abs_diff(s.level) < 52 && v.saturating_sub(level(px, s.edge)) >= 48 {
                hits += 1;
                correct[s.band] += 1;
            }
        }
        hits * 100 >= self.samples.len() * 78
            && counts
                .iter()
                .zip(correct)
                .all(|(&n, h)| n < 6 || h * 2 >= n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn image(bg: u8) -> Vec<u8> {
        let mut p = vec![bg; 120 * 32 * 4];
        for x in (10..105).step_by(6) {
            for y in 8..24 {
                for off in 0..4 {
                    let i = (y * 120 + x + off) * 4;
                    p[i..i + 3].fill(if off == 1 || off == 2 { 235 } else { 15 });
                }
            }
        }
        p
    }
    #[test]
    fn persists_on_motion_but_not_erasure() {
        let a = Region {
            x: 40,
            y: 90,
            w: 120,
            h: 32,
        };
        let r = Region {
            x: 50,
            y: 98,
            w: 100,
            h: 16,
        };
        let o = Outline::learn(&image(50), &image(110), a, r).unwrap();
        assert!(o.visible(&image(200)));
        assert!(!o.visible(&vec![230; 120 * 32 * 4]));
        let mut changed = image(60);
        for y in 8..24 {
            changed[(120 * y + 50) * 4..(120 * y + 73) * 4].fill(60);
        }
        assert!(!o.visible(&changed));
        assert!(Outline::learn(&vec![40; 120 * 32 * 4], &image(100), a, r).is_none());
    }
}
