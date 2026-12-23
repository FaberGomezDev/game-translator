//! Distribución en píxeles físicos. Incluye el contorno al comprobar cada colisión.
use crate::{config::*, engine::Scene};
use std::collections::HashMap;

#[derive(Clone, PartialEq, Debug)]
pub struct Label {
    pub rect: Region,
    pub original: Region,
    pub text: String,
    pub size: i32,
    pub color: [u8; 3],
    pub cover: Option<[u8; 3]>,
    pub center: bool,
}
pub trait Measure {
    fn measure(&mut self, s: &str, size: i32, width: i32) -> (i32, i32);
}
fn fit(r: Region, b: Region) -> Option<Region> {
    if r.w > b.w || r.h > b.h {
        return None;
    }
    Some(Region {
        x: r.x.clamp(b.x, b.x + b.w - r.w),
        y: r.y.clamp(b.y, b.y + b.h - r.h),
        ..r
    })
}
#[cfg(test)]
pub fn arrange(scene: &Scene, cfg: &Config, font: &mut impl Measure) -> Vec<Label> {
    arrange_stable(scene, cfg, font, &[])
}
fn clear(scene: &Scene, r: Region, source: Region, cover: bool) -> bool {
    !scene.excluded.iter().any(|e| e.intersects(r))
        && !scene
            .obstacles
            .iter()
            .any(|o| r.intersects(*o) && !(cover && source.contains(*o)))
}
/// Reservar las posiciones de lecturas anteriores antes de colocar líneas nuevas.
pub fn arrange_stable(
    scene: &Scene,
    cfg: &Config,
    font: &mut impl Measure,
    previous: &[Label],
) -> Vec<Label> {
    let Some(area) = scene.area else {
        return vec![];
    };
    let p = cfg.profile();
    let mut lists: HashMap<u32, i32> = HashMap::new();
    let mut labels: Vec<Label> = vec![];
    let pad = cfg.outline;
    let sticky = p.mode == Mode::Full && p.full.placement == Placement::Auto;
    if sticky {
        for l in previous {
            if area.contains(l.rect)
                && !scene.excluded.iter().any(|r|l.rect.intersects(*r))
                // Ignorar obstáculos efímeros. Sólo otro texto confirmado y distinto
                // puede desplazar una etiqueta que ya está en pantalla.
                && !scene.items.iter().any(|a| a.translation.is_some() && !a.line.rect().intersects(l.original) && a.line.rect().intersects(l.rect))
                && scene.items.iter().any(|a| {
                    a.line.rect() == l.original
                        && a.translation.as_deref() == Some(l.text.as_str())
                        && !l.text.trim().eq_ignore_ascii_case(a.line.text.trim())
                })
            {
                labels.push(l.clone());
            }
        }
    }
    for item in &scene.items {
        let Some(s) = item.translation.as_deref() else {
            continue;
        };
        if s.trim().is_empty() || s.trim().eq_ignore_ascii_case(item.line.text.trim()) {
            continue;
        }
        let Some(z) = (if item.id == FULL_ID {
            Some(&p.full)
        } else {
            p.zones.iter().find(|z| z.id == item.id)
        }) else {
            continue;
        };
        let a = item.line.rect();
        if sticky
            && labels
                .iter()
                .any(|l| l.original.intersects(a) && l.text == s)
        {
            continue;
        }
        let b = if p.windowed() || p.mode == Mode::Full {
            area
        } else {
            crate::source::monitor_of(a)
        };
        let [dx, dy] = z.offset;
        let mut size = (z.size * cfg.scale / 100).max(8);
        if p.mode == Mode::Full && z.placement == Placement::Auto {
            size = size.min((a.h * 4 / 5).max(8) * cfg.scale / 100).max(8);
        }
        let center = matches!(z.placement, Placement::TopCenter | Placement::BottomCenter);
        let make = |rect, size, cover| Label {
            rect,
            original: a,
            text: s.into(),
            size,
            color: z.color,
            cover,
            center,
        };
        if !z.placement.follows_text() {
            let width = if center { b.w * 3 / 4 } else { b.w / 3 };
            let (w, h) = font.measure(s, size, (width - 2 * pad).max(1));
            let (w, h) = (w + 2 * pad, h + 2 * pad);
            let step = lists.entry(z.id).or_default();
            let (x, y) = match z.placement {
                Placement::TopCenter => ((b.w - w) / 2, 24 + *step),
                Placement::BottomCenter => ((b.w - w) / 2, b.h - h - 24 - *step),
                Placement::RightList => (b.w - 24 - w, b.h / 3 + *step),
                _ => (24, b.h / 3 + *step),
            };
            let Some(mut r) = fit(
                Region {
                    x: b.x + x + dx,
                    y: b.y + y + dy,
                    w,
                    h,
                },
                b,
            ) else {
                continue;
            };
            while let Some(other) = labels.iter().find(|l| r.intersects(l.rect)) {
                r.y = if z.placement == Placement::BottomCenter {
                    other.rect.y - h - 3
                } else {
                    other.rect.y + other.rect.h + 3
                };
            }
            if b.contains(r) {
                labels.push(make(r, size, None));
                *step += h + 3;
            }
            continue;
        }
        let auto = z.placement == Placement::Auto;
        let x = a.x + dx;
        let below = a.y + a.h + 2 + dy;
        let free = |r: Region, cover: bool| {
            b.contains(r)
                && !labels.iter().any(|l| r.intersects(l.rect))
                && (!auto || clear(scene, r, a, cover))
        };
        // Se intenta primero debajo. En una lista densa se reemplaza únicamente el original.
        let positions: &[u8] = match z.placement {
            Placement::Auto
                if sticky
                    && previous
                        .iter()
                        .any(|l| l.original == a && l.cover.is_some()) =>
            {
                &[1, 0]
            }
            Placement::Auto if sticky => &[0, 1],
            Placement::Auto => &[0, 1, 2],
            Placement::Over => &[1],
            _ => &[0],
        };
        'position: for &pos in positions {
            let max_width = (a.w * 3 / 2).max(b.w / 4).max(64).min(b.w);
            let y = if pos == 1 { a.y + dy } else { below };
            let right = scene
                .obstacles
                .iter()
                .chain(scene.excluded.iter())
                .filter(|o| o.x > x && o.y <= y + size && o.y + o.h > y)
                .map(|o| o.x - x - 2)
                .min()
                .unwrap_or(b.w);
            let width = if auto {
                max_width.min(right.max(a.w)).min((b.x + b.w - x).max(a.w))
            } else {
                b.w / 3
            };
            let min_size = if auto { 8 } else { size };
            for n in (min_size..=size).rev() {
                let (tw, th) = font.measure(s, n, (width - 2 * pad).max(1));
                let (w, h) = (tw + 2 * pad, th + 2 * pad);
                let r = match pos {
                    1 => Region {
                        x,
                        y: a.y + (a.h - h) / 2 + dy,
                        w,
                        h,
                    }
                    .union(a),
                    2 => Region {
                        x,
                        y: a.y - h - 2 + dy,
                        w,
                        h,
                    },
                    _ => Region { x, y: below, w, h },
                };
                let Some(r) = fit(r, b) else { continue };
                if auto && pos != 1 && r.intersects(a) {
                    continue;
                }
                if free(r, pos == 1) {
                    labels.push(make(r, n, (pos == 1).then_some(item.line.bg)));
                    break 'position;
                }
                // Un margen corto no justifica desplazar el texto a otro renglón.
                if sticky && pos == 0 && n == min_size && dy == 0 {
                    for up in 1..=2 {
                        let compact = r.shift(0, -up);
                        if compact.y >= a.y + a.h && free(compact, false) {
                            labels.push(make(compact, n, None));
                            break 'position;
                        }
                    }
                }
            }
        }
    }
    labels
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{capture::Line, engine::Item};
    struct Mock;
    impl Measure for Mock {
        fn measure(&mut self, s: &str, n: i32, w: i32) -> (i32, i32) {
            let len = s.len() as i32 * n / 2;
            (len.min(w), n * ((len + w - 1) / w))
        }
    }
    fn sample(gap: i32) -> (Config, Scene) {
        let mut c = Config::default();
        c.profile_mut().mode = Mode::Full;
        let mut scene = Scene {
            area: Some(Region {
                x: 0,
                y: 0,
                w: 600,
                h: 400,
            }),
            ..Default::default()
        };
        for y in [40, 60 + gap] {
            let line = Line {
                x: 20,
                y,
                w: 180,
                h: 20,
                text: "Choose your path".into(),
                ..Default::default()
            };
            scene.obstacles.push(line.rect());
            scene.items.push(Item {
                id: 0,
                line,
                translation: Some("Elige tu camino".into()),
            });
        }
        (c, scene)
    }
    #[test]
    fn fits_gap_before_covering() {
        let (c, s) = sample(15);
        let labels = arrange(&s, &c, &mut Mock);
        assert_eq!(labels.len(), 2);
        assert!(labels[0].size < 13 && labels[0].rect.y >= 40 && labels[0].cover.is_none());
        assert!(!labels[0].rect.intersects(s.obstacles[1]));
    }
    #[test]
    fn tight_gap_stays_under_source_and_recovers_without_jumping() {
        let (c, mut s) = sample(10);
        let labels = arrange(&s, &c, &mut Mock);
        assert!(labels[0].cover.is_none());
        assert_eq!(labels[0].rect.y, 40);
        s.obstacles.pop();
        s.items.pop();
        let next = arrange_stable(&s, &c, &mut Mock, &labels);
        assert_eq!(labels[0], next[0]);
    }
    #[test]
    fn dense_rows_and_unchanged() {
        let (c, mut s) = sample(2);
        s.items[1].translation = Some(s.items[1].line.text.clone());
        let l = arrange(&s, &c, &mut Mock);
        assert_eq!(l.len(), 1);
        assert!(l[0].cover.is_some());
        assert!(!l[0].rect.intersects(s.obstacles[1]));
    }
    #[test]
    fn never_draw_over_excluded_or_adjacent() {
        for gap in 0..80 {
            let (c, mut s) = sample(gap);
            s.excluded.push(Region {
                x: 160,
                y: 40,
                w: 400,
                h: 360,
            });
            let labels = arrange(&s, &c, &mut Mock);
            for (i, l) in labels.iter().enumerate() {
                assert!(s.area.unwrap().contains(l.rect));
                assert!(!s.excluded[0].intersects(l.rect));
                assert!(!labels[..i].iter().any(|a| a.rect.intersects(l.rect)));
                assert!(s
                    .obstacles
                    .iter()
                    .all(|a| !a.intersects(l.rect) || l.cover.is_some() && l.rect.contains(*a)));
            }
        }
    }
}
