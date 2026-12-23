//! Detección de tinta en la imagen original, antes de añadir frases a la cola.
use crate::config::Region;
pub const CHAT: [(&str, [u8; 3]); 6] = [
    ("Verde", [72, 226, 107]),
    ("Morado", [195, 116, 251]),
    ("Celeste", [85, 215, 255]),
    ("Azul", [55, 121, 255]),
    ("Azul oscuro", [44, 66, 155]),
    ("Rojo", [249, 74, 73]),
];
fn family([r, g, b]: [u8; 3]) -> Option<usize> {
    let (r, g, b) = (i32::from(r), i32::from(g), i32::from(b));
    let hi = r.max(g).max(b);
    let spread = hi - r.min(g).min(b);
    if hi < 54 || spread < 32 || spread * 5 < hi {
        return None;
    }
    let hue = if hi == r {
        60 * (g - b) / spread
    } else if hi == g {
        120 + 60 * (b - r) / spread
    } else {
        240 + 60 * (r - g) / spread
    };
    match hue.rem_euclid(360) {
        78..=167 => Some(0),
        253..=333 => Some(1),
        168..=201 if hi > 155 => Some(2),
        168..=252 if hi <= 165 => Some(4),
        168..=252 => Some(3),
        334..=359 | 0..=16 => Some(5),
        _ => None,
    }
}
/// Busca píxeles más luminosos que su entorno en al menos un canal.
/// No se usa el color medio del rectángulo, que suele ser el escenario.
pub fn blocked(px: &[u8], area: Region, line: Region, skip: [bool; 6]) -> bool {
    if !skip.contains(&true) {
        return false;
    }
    let w = area.w;
    let r = line.shift(-area.x, -area.y);
    let mut total = 0;
    let mut excluded = 0;
    for y in r.y.max(2)..(r.y + r.h).min(area.h - 2) {
        for x in r.x.max(2)..(r.x + r.w).min(w - 2) {
            let i = ((y * w + x) * 4) as usize;
            let rgb = [px[i + 2], px[i + 1], px[i]];
            let high = rgb[0].max(rgb[1]).max(rgb[2]);
            if high < 54 {
                continue;
            }
            let dy = w as usize * 8;
            let peaks = [i - 8, i + 8, i - dy, i + dy]
                .iter()
                .filter(|&&j| {
                    let v = px[j].max(px[j + 1]).max(px[j + 2]);
                    high.saturating_sub(v) >= 32
                })
                .count();
            if peaks < 2 {
                continue;
            }
            total += 1;
            if family(rgb).is_some_and(|i| skip[i]) {
                excluded += 1;
            }
        }
    }
    excluded >= 4 && excluded * 3 >= total
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn six_inks_and_coloured_scenery() {
        let area = Region {
            x: -200,
            y: 220,
            w: 130,
            h: 34,
        };
        let make = |ink: [u8; 3], bg: [u8; 3]| {
            let mut p = Vec::new();
            for y in 0..34 {
                for x in 0..130 {
                    let [r, g, b] = if (8..26).contains(&y) && x % 7 <= 1 {
                        ink
                    } else {
                        bg
                    };
                    p.extend_from_slice(&[b, g, r, 255]);
                }
            }
            p
        };
        for (idx, (_, rgb)) in CHAT.iter().enumerate() {
            assert_eq!(family(*rgb), Some(idx));
            let px = make(*rgb, [10; 3]);
            let mut flags = [false; 6];
            flags[idx] = true;
            assert!(blocked(&px, area, area, flags));
            assert!(!blocked(&px, area, area, flags.map(|v| !v)));
            assert!(!blocked(&make([255; 3], *rgb), area, area, [true; 6]));
        }
        assert!(!blocked(
            &make([245, 205, 85], [10; 3]),
            area,
            area,
            [true; 6]
        ));
    }
}
