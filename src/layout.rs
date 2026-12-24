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
    pub look: Look,
}
pub trait Measure {
    fn measure(&mut self, s: &str, size: i32, width: i32, look: &Look) -> (i32, i32);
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
    let sticky = p.mode == Mode::Full;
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
        // En pantalla completa, una zona marcada puede dar su estilo al texto que contiene.
        let styled = (p.mode == Mode::Full && p.zone_styles)
            .then(|| {
                p.zones.iter().find(|z| {
                    z.region(p.windowed()).is_some_and(|r| {
                        let r = if p.windowed() { r.shift(area.x, area.y) } else { r };
                        r.contains(Region { x: a.x + a.w / 2, y: a.y + a.h / 2, w: 1, h: 1 })
                    })
                })
            })
            .flatten();
        let skin = styled.unwrap_or(z);
        let look = skin.look;
        let (lead, trail) = look.margins();
        let pad = lead + trail;
        let mut size = (skin.size * cfg.scale / 100).max(8);
        if p.mode == Mode::Full && styled.is_none() && z.fit {
            size = size.min((a.h * 4 / 5).max(8) * cfg.scale / 100).max(8);
        }
        let center = matches!(z.placement, Placement::TopCenter | Placement::BottomCenter);
        let make = |rect, size, cover| Label {
            rect,
            original: a,
            text: s.into(),
            size,
            color: skin.color,
            cover,
            center,
            look,
        };
        if !z.placement.follows_text() {
            let width = if center { b.w * 3 / 4 } else { b.w / 3 };
            let (w, h) = font.measure(s, size, (width - pad).max(1), &look);
            let (w, h) = (w + pad, h + pad);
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
        let auto = sticky || z.placement == Placement::Auto;
        let x = a.x + dx;
        let below = a.y + a.h + 2 + dy;
        let free = |r: Region, cover: bool| {
            b.contains(r)
                && !labels.iter().any(|l| r.intersects(l.rect))
                && (!auto || clear(scene, r, a, cover))
        };
        let first = match z.placement {
            Placement::Above => 2,
            Placement::Over => 1,
            _ => 0,
        };
        let ordered = [first, 1];
        // Se intenta primero el lugar elegido. En una lista densa se reemplaza únicamente el original.
        let positions: &[u8] = match z.placement {
            Placement::Auto
                if sticky && previous
                    .iter()
                    .any(|l| l.original == a && l.cover.is_some()) =>
            {
                if first == 2 { &[1, 2] } else { &[1, 0] }
            }
            Placement::Below if sticky => &[0, 3],
            Placement::Above if sticky => &[2, 4],
            _ if sticky => &ordered,
            Placement::Auto => &[0, 1, 2],
            Placement::Over => &[1],
            Placement::Above => &[2],
            _ => &[0],
        };
        'position: for &pos in positions {
            let max_width = (a.w * 3 / 2).max(b.w / 4).max(64).min(b.w);
            let y = match pos {
                1 => a.y + dy,
                2 | 4 => a.y - size - 2 + dy,
                _ => below,
            };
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
            let forced = pos >= 3;
            let min_size = if forced { size.min((a.h * 4 / 5).max(9)) } else if auto { 8 } else { size };
            let size = if forced { min_size } else { size };
            for n in (min_size..=size).rev() {
                let (tw, th) = font.measure(s, n, (width - pad).max(1), &look);
                let (w, h) = (tw + pad, th + pad);
                let r = match pos {
                    1 => Region {
                        x,
                        y: a.y + (a.h - h) / 2 + dy,
                        w,
                        h,
                    }
                    .union(a),
                    2 | 4 => Region {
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
                // Sin hueco libre se respeta igual el lugar elegido: nunca se tapa el original.
                // Solo se evitan otras traducciones y las áreas excluidas.
                let allowed = if forced {
                    b.contains(r)
                        && !labels.iter().any(|l| r.intersects(l.rect))
                        && !scene.excluded.iter().any(|e| e.intersects(r))
                } else {
                    free(r, pos == 1)
                };
                if allowed {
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
        fn measure(&mut self, s: &str, n: i32, w: i32, _: &Look) -> (i32, i32) {
            let len = s.len() as i32 * n / 2;
            (len.min(w), n * ((len + w - 1) / w))
        }
    }
    fn sample(gap: i32) -> (Config, Scene) {
        let mut c = Config::default();
        c.profile_mut().mode = Mode::Full;
        c.profile_mut().full.placement = Placement::Auto;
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
    fn above_and_free_size_respect_the_original() {
        let (mut c, s) = sample(60);
        let z = &mut c.profile_mut().full;
        (z.placement, z.fit, z.size) = (Placement::Above, false, 24);
        let labels = arrange(&s, &c, &mut Mock);
        assert_eq!(labels.len(), 2);
        for l in &labels {
            assert!(l.cover.is_none() && l.rect.y + l.rect.h <= l.original.y);
        }
        // Con espacio suficiente, supera la altura del texto del juego.
        assert_eq!(labels[1].size, 24);
        // En una zona normal también queda arriba.
        let mut z = Zone { id: 1, placement: Placement::Above, offset: [0, 0], ..Zone::default() };
        z.look.shadow = 4;
        let mut s = s;
        s.items.iter_mut().for_each(|i| i.id = 1);
        c.profile_mut().mode = Mode::Zones;
        c.profile_mut().window = Some(WindowRef { title: "".into(), class: "".into() });
        c.profile_mut().zones = vec![z];
        let l = arrange(&s, &c, &mut Mock);
        assert!(l.len() == 2 && l.iter().all(|l| l.rect.y + l.rect.h <= l.original.y));
    }
    /// «Debajo» y «Arriba» nunca tapan el original, ni siquiera en listas apretadas.
    #[test]
    fn chosen_side_never_covers_the_original() {
        for placement in [Placement::Below, Placement::Above] {
            for gap in 0..40 {
                let (mut c, s) = sample(gap);
                c.profile_mut().full.placement = placement;
                let labels = arrange(&s, &c, &mut Mock);
                assert!(!labels.is_empty());
                for (i, l) in labels.iter().enumerate() {
                    assert!(l.cover.is_none() && !l.rect.intersects(l.original), "{gap}");
                    assert!(!labels[..i].iter().any(|a| a.rect.intersects(l.rect)));
                }
            }
        }
        let (mut c, s) = sample(20);
        c.profile_mut().full.placement = Placement::Over;
        let labels = arrange(&s, &c, &mut Mock);
        assert!(labels.len() == 2 && labels.iter().all(|l| l.cover.is_some()));
    }
    #[test]
    fn marked_zones_lend_their_style_in_full_mode() {
        let (mut c, s) = sample(60);
        let p = c.profile_mut();
        p.zones[2].screen = Some(Region { x: 0, y: 100, w: 300, h: 60 });
        p.zones[2].size = 26;
        p.zones[2].color = [1, 2, 3];
        p.zones[2].look.weight = Weight::Black;
        assert!(arrange(&s, &c, &mut Mock).iter().all(|l| l.color != [1, 2, 3]));
        c.profile_mut().zone_styles = true;
        let l = arrange(&s, &c, &mut Mock);
        assert_eq!((l[0].color, l[0].size), ([255, 224, 112], 13));
        assert_eq!((l[1].color, l[1].size, l[1].look.weight), ([1, 2, 3], 26, Weight::Black));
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
