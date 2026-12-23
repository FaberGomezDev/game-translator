//! Los indicadores de entrada permanecen visibles, incluso en las frases que sí se traducen.
use crate::config::Region;

fn shortcut(s: &str) -> bool {
    let u = s.trim().to_ascii_uppercase();
    let key = |t: &str| {
        matches!(
            t,
            "ALT"
                | "CTRL"
                | "CONTROL"
                | "SHIFT"
                | "SPACE"
                | "SPACEBAR"
                | "TAB"
                | "ESC"
                | "ESCAPE"
                | "ENTER"
                | "RETURN"
                | "CAPS LOCK"
                | "CAPSLOCK"
                | "BACKSPACE"
                | "DEL"
                | "INS"
                | "PGUP"
                | "PGDN"
                | "LMB"
                | "RMB"
                | "MMB"
                | "LB"
                | "RB"
                | "LT"
                | "RT"
                | "L1"
                | "L2"
                | "R1"
                | "R2"
                | "R3"
                | "L3"
                | "NUMPAD"
                | "MOUSE1"
                | "MOUSE2"
                | "MOUSE3"
        ) || t
            .strip_prefix('F')
            .and_then(|v| v.parse::<u8>().ok())
            .is_some_and(|n| (1..=24).contains(&n))
    };
    key(&u) || (u.contains('+') && u.split('+').map(str::trim).all(|v| key(v) || v.len() == 1))
}

pub fn ignore_line(s: &str) -> bool {
    shortcut(s)
        || s.split_whitespace().all(|s| {
            shortcut(s)
                || s.trim_matches(|c: char| !c.is_alphanumeric())
                    .chars()
                    .count()
                    <= 1
        })
}

fn luma(px: &[u8], w: i32, x: i32, y: i32) -> i32 {
    let i = ((y * w + x) * 4) as usize;
    (px[i] as i32 + 2 * px[i + 1] as i32 + px[i + 2] as i32) / 4
}
/// Cuatro bordes continuos contrastados, cerca del glifo. Limitar el tamaño
/// evita confundir los paneles de diálogo con las teclas.
fn boxed(px: &[u8], w: i32, h: i32, r: Region) -> bool {
    if r.h < 5 || r.w < 2 || r.w > 6 * r.h {
        return false;
    }
    let edge = |horizontal: bool, before: bool| {
        let (start, len, base, extent, max, along) = if horizontal {
            (r.x, r.w, r.y, r.h, h, w)
        } else {
            (r.y, r.h, r.x, r.w, w, h)
        };
        let from = (start - 1).max(0);
        let to = (start + len + 1).min(along);
        (0..=if horizontal {
            r.h * 4 / 5 + 2
        } else {
            r.h * 4 / 3 + 2
        })
            .any(|d| {
                let b = if before {
                    base - d
                } else {
                    base + extent - 1 + d
                };
                if b < 2 || b + 2 >= max {
                    return false;
                }
                let mut up = 0;
                let mut down = 0;
                for a in from..to {
                    let sample = |k| {
                        if horizontal {
                            luma(px, w, a, k)
                        } else {
                            luma(px, w, k, a)
                        }
                    };
                    let diff = sample(b) - sample(if before { b - 2 } else { b + 2 });
                    up += i32::from(diff > 36);
                    down += i32::from(diff < -36);
                }
                up.max(down) * 5 >= (to - from) * 4
            })
    };
    edge(true, true) && edge(true, false) && edge(false, true) && edge(false, false)
}

pub fn skip_word(text: &str, px: &[u8], w: i32, h: i32, r: Region) -> bool {
    let t = text.trim();
    let inner = t.trim_matches(['[', ']', '(', ')', '{', '}', '<', '>', '【', '】']);
    let marked = inner != t;
    let n = inner.chars().count();
    if (shortcut(inner)
        && (marked
            || inner == inner.to_ascii_uppercase()
            || !matches!(
                inner.to_lowercase().as_str(),
                "enter" | "return" | "shift" | "control" | "space" | "escape"
            )))
        || (marked && (n <= 3 || inner.split('+').all(|x| shortcut(x) || x.len() == 1)))
    {
        return true;
    }
    n <= 10 && boxed(px, w, h, r)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_are_not_dialogue() {
        for k in ["Shift", "F12", "Ctrl + Alt + G", "LB", "E Q R"] {
            assert!(ignore_line(k), "{k}");
        }
        assert!(!ignore_line("Hold the line"));
        let mut px = vec![0; 4 * 100 * 50];
        let r = Region {
            x: 15,
            y: 15,
            w: 30,
            h: 12,
        };
        assert!(skip_word("[E]", &px, 100, 50, r));
        assert!(!skip_word("Jump", &px, 100, 50, r));
        for y in 10..=31 {
            for x in 10..=49 {
                if [10, 49].contains(&x) || [10, 31].contains(&y) {
                    px[(y * 100 + x) * 4..(y * 100 + x) * 4 + 3].fill(220);
                }
            }
        }
        assert!(skip_word("Jump", &px, 100, 50, r));
        assert!(!skip_word("Quest", &px, 100, 50, r.shift(42, 0)));
    }
}
