//! Una sesión tiene su propia cola y memoria. Una respuesta tardía nunca pasa a otra ventana.
use crate::{
    capture::{self, Capturer, Input, Line},
    config::*,
    source,
    translate::{self, Memory},
};
use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Scene {
    pub revision: usize,
    pub area: Option<Region>,
    pub items: Vec<Item>,
    pub obstacles: Vec<Region>,
    pub excluded: Vec<Region>,
    pub status: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: u32,
    pub line: Line,
    pub translation: Option<String>,
}

enum Signal {
    Masks(usize, Vec<Region>, [bool; 6], bool),
    Stop,
    Response(translate::Reply),
}
pub struct Session {
    revision: Arc<AtomicUsize>,
    cancelled: Arc<AtomicBool>,
    tx: mpsc::Sender<Signal>,
    pub rx: mpsc::Receiver<Scene>,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
        let _ = self.tx.send(Signal::Stop);
    }
}
impl Session {
    pub fn current(&self, s: &Scene) -> bool {
        self.revision.load(Ordering::Acquire) == s.revision
    }
    pub fn mask(&self, p: &Profile, pause: bool) {
        let rev = self.revision.fetch_add(1, Ordering::AcqRel) + 1;
        let _ = self.tx.send(Signal::Masks(
            rev,
            p.active_masks().to_vec(),
            p.excluded_colors,
            pause,
        ));
    }
    pub fn start(
        profile: Profile,
        target: String,
        key: String,
        window: Option<usize>,
        foreground: bool,
        ctx: eframe::egui::Context,
    ) -> Self {
        let (tx, cmd) = mpsc::channel();
        let (show, rx) = mpsc::channel();
        let wake = tx.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let revision = Arc::new(AtomicUsize::new(0));
        let requested = revision.clone();
        thread::spawn(move || {
            let send = |scene| {
                let _ = show.send(scene);
                ctx.request_repaint();
            };
            let mut run = Runner {
                profile,
                requested,
                target,
                key,
                window,
                foreground,
                cmd,
            };
            if let Err(e) = run.run(wake, stop, &send) {
                send(Scene {
                    status: e.to_string(),
                    ..Default::default()
                });
            }
        });
        Self {
            tx,
            rx,
            cancelled,
            revision,
        }
    }
}

#[derive(Clone)]
struct Track {
    line: Line,
    confirmed: bool,
    shape: Option<crate::outline::Outline>,
    misses: u8,
    last_seen: Instant,
    candidate: Option<Line>,
    previous: Option<(Line, Instant)>,
}
impl Track {
    fn fresh(line: &Line, confirmed: bool, now: Instant) -> Self {
        Self {
            line: line.clone(),
            confirmed,
            shape: None,
            misses: 0,
            last_seen: now,
            candidate: None,
            previous: None,
        }
    }
    fn pending(&self) -> bool {
        !self.confirmed || self.misses > 0 || self.candidate.is_some() || self.previous.is_some()
    }
}
#[derive(Default)]
struct Reader {
    last_image: Vec<u8>,
    raw: Vec<Line>,
    plain: Vec<Line>,
    tracks: Vec<Track>,
    obstacles: Vec<Region>,
    at: Option<Region>,
    error: String,
    used_motion: bool,
}
struct Filters<'a> {
    colors: [bool; 6],
    excluded: &'a [Region],
    ignored: &'a [String],
}

// Compara la línea de base y la intersección horizontal, sin confundir renglones contiguos.
fn same_slot(a: &Line, b: &Line) -> bool {
    let overlap = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
    let mid = (a.y * 2 - a.h) - (b.y * 2 - b.h);
    mid.abs() <= a.h.max(b.h).max(10) && overlap * 2 >= a.w.min(b.w)
}
fn same_text(a: &str, b: &str) -> bool {
    a == b || a.split_whitespace().eq(b.split_whitespace())
}
fn anchor(a: &Line, b: &Line) -> bool {
    let slack = (a.h / 3).clamp(4, 9);
    (a.x - b.x).abs() <= slack
        && (a.y - b.y).abs() <= slack
        && (a.h - b.h).abs() <= slack
        && (a.w - b.w).abs() <= slack.max(a.w / 12)
}
fn related(a: &str, b: &str) -> bool {
    if a.chars()
        .filter(char::is_ascii_digit)
        .ne(b.chars().filter(char::is_ascii_digit))
    {
        return false;
    }
    let norm = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .take(256)
            .collect::<Vec<_>>()
    };
    let (a, b) = (norm(a), norm(b));
    if a == b {
        return true;
    }
    let n = a.len().min(b.len());
    if n < 7 || a.len().abs_diff(b.len()) > n / 4 {
        return false;
    }
    // Bigramos adyacentes coincidentes. Evita mezclar una frase nueva con una lectura parcial.
    let shared = a
        .windows(2)
        .filter(|pair| b.windows(2).any(|v| v == *pair))
        .count();
    shared * 3 >= (a.len().max(b.len()) - 1) * 2
}
impl Reader {
    fn update(&mut self, wait: bool, memory: &Memory) -> bool {
        self.update_at(wait, memory, Instant::now())
    }
    fn update_at(&mut self, wait: bool, memory: &Memory, now: Instant) -> bool {
        let mut old = std::mem::take(&mut self.tracks);
        let mut confirm = false;
        for l in &self.raw {
            let prior = old
                .iter()
                .enumerate()
                .filter(|(_, t)| same_slot(&t.line, l))
                .min_by_key(|(_, t)| {
                    (
                        !same_text(&t.line.text, &l.text),
                        t.line.y.abs_diff(l.y),
                        t.line.x.abs_diff(l.x),
                    )
                })
                .map(|(i, _)| i);
            let cached = memory.get(&l.text).is_some();
            let mut next = Track::fresh(l, !wait || cached, now);
            if let Some(i) = prior {
                let mut t = old.swap_remove(i);
                let original = t.line.clone();
                let shown = if memory.get(&original.text).is_some() {
                    Some((original.clone(), now + Duration::from_millis(1500)))
                } else {
                    t.previous.clone().filter(|(_, until)| now < *until)
                };
                let exact = same_text(&t.line.text, &l.text);
                let repeat = t
                    .candidate
                    .as_ref()
                    .is_some_and(|c| same_text(&c.text, &l.text));
                let similar = !exact && related(&t.line.text, &l.text);
                let age = now.saturating_duration_since(t.last_seen);
                if exact {
                    if original.rect() == l.rect() {
                        next.shape = t.shape.take();
                    }
                    next.confirmed = true;
                    next.line.text.clone_from(&t.line.text);
                    next.previous = t
                        .previous
                        .take()
                        .filter(|(_, until)| !cached && now < *until);
                } else if t.confirmed
                    && wait
                    && !cached
                    && !repeat
                    && age < Duration::from_millis(1150)
                    && (t.candidate.is_none() || similar)
                {
                    // No retirar la traducción visible por un único resultado contradictorio.
                    t.candidate = Some(l.clone());
                    t.misses = 0;
                    confirm = true;
                    next = t;
                } else if repeat
                    || (!t.confirmed && similar && t.line.text.eq_ignore_ascii_case(&l.text))
                {
                    next.confirmed = true;
                }
                if !exact && !cached && next.candidate.is_none() {
                    next.previous = shown;
                }
                if (exact
                    && original.x.abs_diff(l.x) <= original.h.max(8) as u32
                    && original.y.abs_diff(l.y) <= original.h.max(8) as u32 / 2)
                    || (next.candidate.is_some() || similar) && anchor(&original, l)
                {
                    let text = next.line.text;
                    next.line = original;
                    next.line.text = text;
                    if let Some(o) = self.obstacles.iter_mut().find(|o| **o == l.rect()) {
                        *o = next.line.rect();
                    }
                }
            }
            confirm |= !next.confirmed;
            self.tracks.push(next);
        }
        for mut t in old {
            if !t.confirmed
                || t.misses >= 2
                || now.saturating_duration_since(t.last_seen) > Duration::from_millis(1100)
            {
                continue;
            }
            if self
                .tracks
                .iter()
                .any(|other| same_slot(&other.line, &t.line) || other.line.text == t.line.text)
            {
                continue;
            }
            t.misses += 1;
            t.candidate = None;
            self.tracks.push(t);
        }
        self.tracks.sort_by_key(|t| (t.line.y, t.line.x));
        confirm
    }

    /// La posición sigue siendo válida aunque Windows omita o fragmente una línea.
    fn keep_visible(&mut self, px: &[u8], at: Region) {
        for t in &mut self.tracks {
            let Some(ref shape) = t.shape else { continue };
            if !shape.visible(px) {
                t.shape = None;
                continue;
            }
            let a = &t.line;
            let conflict = self.raw.iter().filter(|b| same_slot(a, b)).any(|b| {
                let extends = b.x + b.w > a.x + a.w + a.h || b.x < a.x - a.h;
                let changed_number = anchor(a, b)
                    && b.text.chars().any(|c| c.is_ascii_digit())
                    && a.text.chars().any(|c| c.is_ascii_digit())
                    && a.text
                        .chars()
                        .filter(char::is_ascii_digit)
                        .ne(b.text.chars().filter(char::is_ascii_digit));
                (extends && b.text.to_lowercase().contains(&a.text.to_lowercase()))
                    || changed_number
            });
            if conflict {
                continue;
            }
            let rect = a.rect();
            if !at.contains(rect) {
                continue;
            }
            self.raw.retain(|b| !same_slot(a, b));
            self.obstacles.retain(|r| {
                !rect.contains(*r)
                    && !(r.intersects(rect)
                        && (r.y - rect.y).abs() <= a.h / 2
                        && r.x >= a.x - a.h
                        && r.x + r.w <= a.x + a.w + a.h)
            });
            self.obstacles.push(rect);
            self.raw.push(a.clone());
        }
        self.raw.sort_by_key(|l| (l.y, l.x));
        let mut unique: Vec<Line> = Vec::new();
        for line in self.raw.drain(..) {
            if !unique
                .iter()
                .any(|a| a.text == line.text && a.rect().intersects(line.rect()))
            {
                unique.push(line);
            }
        }
        self.raw = unique;
    }

    /// El OCR normal conserva los menús. La lectura por movimiento completa el
    /// HUD cuando el fondo hace que el lector cambie o pierda palabras.
    fn read_frame(
        &mut self,
        ocr: &windows::Media::Ocr::OcrEngine,
        input: Input<'_>,
        filters: &Filters<'_>,
        motion: bool,
    ) -> capture::Res<()> {
        let mut obstacles = vec![];
        let mut lines = capture::read(ocr, &input, filters.ignored, &mut obstacles)?;
        self.used_motion = false;
        let original = lines.clone();
        if motion {
            let repeats = lines
                .iter()
                .filter(|l| {
                    self.plain
                        .iter()
                        .any(|p| p.text == l.text && same_slot(l, p))
                })
                .count();
            let menu = repeats >= 6 && repeats * 2 >= lines.len();
            if !menu {
                if let Some(mask) = capture::stationary_text(input.raw, &self.last_image) {
                    let mut extra = Vec::new();
                    let clean = capture::read(
                        ocr,
                        &Input {
                            clean: Some(&mask),
                            ..input
                        },
                        filters.ignored,
                        &mut extra,
                    )?;
                    self.used_motion = true;

                    for l in clean {
                        // En zonas de menú estables gana el original. Si la lectura fluctúa,
                        // se usa la frase aislada con el fondo atenuado.
                        if lines.iter().any(|a| {
                            same_slot(a, &l)
                                && (self
                                    .plain
                                    .iter()
                                    .any(|p| p.text == a.text && same_slot(p, a))
                                    || a.text.len() > l.text.len() + 6 && a.text.contains(&l.text))
                        }) {
                            continue;
                        }
                        lines.retain(|a| !same_slot(&l, a));
                        obstacles.retain(|r| {
                            !l.rect().intersects(*r) || (l.y - r.y - r.h).abs() > l.h / 2
                        });
                        obstacles.push(l.rect());
                        lines.push(l);
                    }
                }
            }
        }
        self.plain = original;
        lines.sort_by_key(|l| (l.y, l.x));
        if filters.colors.contains(&true) {
            lines
                .retain(|l| !crate::colors::blocked(input.raw, input.at, l.rect(), filters.colors));
            self.tracks.retain(|t| {
                !crate::colors::blocked(input.raw, input.at, t.line.rect(), filters.colors)
            });
        }
        self.raw = lines;
        self.obstacles = obstacles;
        Ok(())
    }
    fn process(
        &mut self,
        ocr: &windows::Media::Ocr::OcrEngine,
        mut px: Vec<u8>,
        at: Region,
        zone: &Zone,
        filters: Filters,
        memory: &Memory,
    ) -> capture::Res<bool> {
        for r in filters.excluded {
            capture::blank(&mut px, at.w, at.h, r.shift(-at.x, -at.y));
        }
        let motion = zone.id == FULL_ID
            && zone.clean
            && zone.filter == ColorFilter::Any
            && self.at == Some(at);
        let clean = if zone.clean {
            capture::clean(&px, zone.filter)
        } else {
            None
        };
        let unchanged = self.at == Some(at)
            && capture::same_picture(&self.last_image, clean.as_deref().unwrap_or(&px));
        if !unchanged || self.used_motion {
            self.read_frame(
                ocr,
                Input {
                    raw: &px,
                    clean: clean.as_deref(),
                    at,
                    filter: zone.filter,
                },
                &filters,
                motion && !unchanged,
            )?;
            if zone.merge {
                self.raw = capture::merge(std::mem::take(&mut self.raw));
            }
            if motion {
                self.keep_visible(&px, at);
            }
            self.at = Some(at);
        } else if !self.tracks.iter().any(Track::pending) {
            self.error.clear();
            return Ok(false);
        }
        self.error.clear();
        let again = self.update(zone.wait_stable, memory);
        if motion {
            for t in &mut self.tracks {
                if t.confirmed && t.misses == 0 && t.candidate.is_none() && t.shape.is_none() {
                    t.shape =
                        crate::outline::Outline::learn(&px, &self.last_image, at, t.line.rect());
                }
            }
        }
        if !unchanged {
            self.last_image = clean.unwrap_or(px);
        }
        Ok(again)
    }
}
struct Runner {
    requested: Arc<AtomicUsize>,
    profile: Profile,
    target: String,
    key: String,
    window: Option<usize>,
    foreground: bool,
    cmd: mpsc::Receiver<Signal>,
}
fn scene_and_jobs(
    readers: &[Reader],
    zones: &[&Zone],
    memory: &Memory,
    mut scene: Scene,
) -> (Scene, Vec<String>) {
    let mut seen = HashSet::new();
    let mut todo = Vec::new();
    let mut bytes = 0;
    for (reader, z) in readers.iter().zip(zones) {
        if !reader.error.is_empty() {
            scene
                .status
                .push_str(&format!("{} · {}  ", z.name, reader.error));
        }
        scene.obstacles.extend_from_slice(&reader.obstacles);
        for t in &reader.tracks {
            let s = &t.line.text;
            let translation = memory.get(s);
            // Una sola petición simultánea, hasta 50 frases, sin repetir zonas solapadas.
            if t.confirmed
                && t.misses == 0
                && t.candidate.is_none()
                && translation.is_none()
                && todo.len() < 50
                && bytes + s.len() * 2 < 120000
                && seen.insert(s)
            {
                bytes += s.len() * 2;
                todo.push(s.clone());
            }
            // Como en 0.10.1, lo mostrado no se sustituye por una petición sin respuesta.
            let (line, translation) = match (&t.previous, translation) {
                (Some((line, until)), None) if Instant::now() < *until => {
                    (line, memory.get(&line.text))
                }
                (_, value) => (&t.line, value),
            };
            scene.items.push(Item {
                id: z.id,
                line: line.clone(),
                translation,
            });
        }
    }
    (scene, todo)
}

impl Runner {
    fn run(
        &mut self,
        wake: mpsc::Sender<Signal>,
        cancelled: Arc<AtomicBool>,
        send: &impl Fn(Scene),
    ) -> capture::Res<()> {
        let p = &self.profile;
        let ocr = capture::engine(&p.source_lang)?;
        let source = p
            .source_lang
            .split('-')
            .next()
            .unwrap_or("en")
            .to_uppercase();
        let ignored = capture::parse_ignored(&p.ignored);
        let zones: Vec<_> = match p.mode {
            Mode::Zones => p
                .zones
                .iter()
                .filter(|z| z.enabled && z.region(p.windowed()).is_some())
                .collect(),
            Mode::Full => vec![&p.full],
        };
        if zones.is_empty() || p.windowed() != self.window.is_some() {
            return Err("Revisa las zonas y la fuente.".into());
        }
        let mut revision = 0;
        let mut masks = p.active_masks().to_vec();
        let mut colors = p.excluded_colors;
        let mut paused = false;
        let mut readers: Vec<_> = zones.iter().map(|_| Reader::default()).collect();
        let mut next = vec![Instant::now(); zones.len()];
        let mut capture = Capturer::default();
        let mut memory = Memory::default();
        let (jobs, rx) = mpsc::channel();
        let k = self.key.clone();
        thread::spawn(move || {
            translate::worker(k, rx, cancelled, |r| wake.send(Signal::Response(r)).is_ok())
        });
        let mut pending = false;
        let mut retry = Some(Instant::now());
        let mut delay = 2;
        let mut error = String::new();
        let mut previous = None;
        let mut last_bounds = None;
        let mut signal = None;
        loop {
            match signal.take().or_else(|| self.cmd.try_recv().ok()) {
                Some(Signal::Stop) => return Ok(()),
                Some(Signal::Masks(v, regions, palette, pause)) => {
                    revision = v;
                    masks = regions;
                    colors = palette;
                    paused = pause;
                    last_bounds = None;
                }
                Some(Signal::Response(reply)) => {
                    pending = false;
                    match reply {
                        Ok(pairs) => {
                            for (s, t) in pairs {
                                memory.put(s, t);
                            }
                            error.clear();
                            delay = 2;
                            retry = Some(Instant::now());
                        }
                        Err((why, again)) => {
                            error = why;
                            retry = again.then(|| Instant::now() + Duration::from_secs(delay));
                            delay = (delay * 2).min(60);
                        }
                    }
                }
                None => {}
            }
            let now = Instant::now();
            if paused || self.requested.load(Ordering::Acquire) != revision {
                signal = self.cmd.recv().ok();
                if signal.is_none() {
                    return Ok(());
                }
                continue;
            }
            let bounds = match self.window {
                Some(id) => source::bounds(id).filter(|_| !self.foreground || source::in_front(id)),
                None => Some(source::primary()),
            };
            let mut deadline =
                now + Duration::from_millis(if self.window.is_some() { 180 } else { 5000 });
            let scene = if let Some(b) = bounds {
                if last_bounds != Some(b) {
                    next.fill(now);
                    for r in &mut readers {
                        *r = Reader::default();
                    }
                }
                let full = p.mode == Mode::Full;
                let excluded = if full {
                    masks
                        .iter()
                        .map(|r| if p.windowed() { r.shift(b.x, b.y) } else { *r })
                        .collect()
                } else {
                    Vec::new()
                };
                let scene = Scene {
                    area: Some(b),
                    revision,
                    excluded,
                    ..Default::default()
                };
                // Agrupa las lecturas con vencimientos próximos en una única captura de ventana.
                let due: Vec<_> = next
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| **t <= now + Duration::from_millis(6))
                    .map(|(i, _)| i)
                    .collect();
                if !due.is_empty() {
                    let regions: Vec<_> = due
                        .iter()
                        .map(|&i| {
                            zones[i]
                                .region(p.windowed())
                                .filter(|_| !full)
                                .unwrap_or(if p.windowed() { b.shift(-b.x, -b.y) } else { b })
                        })
                        .collect();
                    let images = if let Some(id) = self.window {
                        capture.window(id, b, &regions).unwrap_or_else(|e| {
                            regions.iter().map(|_| Err(e.to_string().into())).collect()
                        })
                    } else {
                        regions
                            .iter()
                            .map(|&r| {
                                if source::desktop().contains(r) {
                                    capture.screen(r)
                                } else {
                                    Err("Zona fuera de la pantalla. Vuelve a marcarla.".into())
                                }
                            })
                            .collect()
                    };
                    for ((i, r), px) in due.into_iter().zip(regions).zip(images) {
                        let at = if p.windowed() { r.shift(b.x, b.y) } else { r };
                        let reader = &mut readers[i];
                        let z = zones[i];
                        let confirm = match px.and_then(|pixels| {
                            reader.process(
                                &ocr,
                                pixels,
                                at,
                                z,
                                Filters {
                                    excluded: &scene.excluded,
                                    colors: if full { colors } else { [false; 6] },
                                    ignored: &ignored,
                                },
                                &memory,
                            )
                        }) {
                            Ok(confirm) => confirm,
                            Err(e) => {
                                if reader.error.is_empty() && !reader.tracks.is_empty() {
                                    reader.error = e.to_string();
                                    true
                                } else {
                                    *reader = Reader {
                                        error: e.to_string(),
                                        ..Default::default()
                                    };
                                    false
                                }
                            }
                        };
                        next[i] = now
                            + Duration::from_millis(if confirm {
                                150
                            } else {
                                z.interval_ms as u64
                            });
                    }
                }
                let (mut scene, todo) = scene_and_jobs(&readers, &zones, &memory, scene);
                if self.requested.load(Ordering::Acquire) != revision {
                    continue;
                }
                if !pending && !todo.is_empty() {
                    if let Some(when) = retry {
                        if when <= Instant::now() {
                            jobs.send(translate::Job {
                                texts: todo,
                                key: self.key.clone(),
                                source: source.clone(),
                                target: self.target.clone(),
                            })
                            .map_err(|_| "Se interrumpió la conexión. Vuelve a iniciar.")?;
                            pending = true;
                        } else {
                            deadline = deadline.min(when);
                        }
                    }
                }
                scene.status.push_str(&error);
                deadline = deadline.min(*next.iter().min().unwrap());
                scene
            } else {
                Scene{revision,status:"En pausa · Activa la ventana del juego. Si la cerraste, vuelve a iniciar la traducción.".into(),..Default::default()}
            };
            last_bounds = bounds;
            if previous.as_ref() != Some(&scene) {
                send(scene.clone());
                previous = Some(scene);
            }
            match self.cmd.recv_timeout(
                deadline
                    .saturating_duration_since(Instant::now())
                    .max(Duration::from_millis(1)),
            ) {
                Ok(s) => signal = Some(s),
                Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(s: &str) -> Line {
        Line {
            text: s.into(),
            x: 10,
            y: 30,
            w: 100,
            h: 15,
            ..Default::default()
        }
    }
    #[test]
    fn stable_per_line_and_no_flicker() {
        let m = Memory::default();
        let mut r = Reader {
            raw: vec![line("Talk to the guard")],
            ..Default::default()
        };
        assert!(r.update(true, &m));
        assert!(!r.update(true, &m));
        r.raw.clear();
        r.update(true, &m);
        assert_eq!(r.tracks.len(), 1);
        r.update(true, &m);
        assert_eq!(r.tracks.len(), 1);
        r.update(true, &m);
        assert!(r.tracks.is_empty());
    }
    #[test]
    fn last_completed_translation_stays_until_replacement() {
        let mut m = Memory::default();
        let z = Zone::full_screen();
        m.put("Take the sword".into(), "Toma la espada".into());
        let mut r = Reader {
            raw: vec![line("Take the sword")],
            ..Default::default()
        };
        r.update(true, &m);
        let original = r.tracks[0].line.clone();
        r.raw[0].text = "Take the sworcl".into();
        r.raw[0].x += 3;
        r.update(true, &m);
        assert_eq!(r.tracks[0].line, original);
        r.raw[0].text = "Take the sword".into();
        r.update(true, &m);
        assert_eq!(r.tracks[0].line, original);
        r.raw = vec![line("Cross the bridge")];
        for _ in 0..2 {
            r.update(true, &m);
        }
        let show =
            |mem: &Memory| scene_and_jobs(std::slice::from_ref(&r), &[&z], mem, Scene::default());
        let (visible, jobs) = show(&m);
        assert_eq!(jobs, ["Cross the bridge"]);
        assert_eq!(
            visible.items[0].translation.as_deref(),
            Some("Toma la espada")
        );
        m.put("Cross the bridge".into(), "Cruza el puente".into());
        assert_eq!(
            show(&m).0.items[0].translation.as_deref(),
            Some("Cruza el puente")
        );
    }

    #[test]
    fn moving_background_and_unreadable_frames_keep_one_position() {
        use crate::layout::{arrange_stable, Measure};
        struct Font;
        impl Measure for Font {
            fn measure(&mut self, _: &str, n: i32, _: i32, _: &Look) -> (i32, i32) {
                (90, n)
            }
        }
        let mut c = Config::default();
        c.profile_mut().mode = Mode::Full;
        let z = Zone::full_screen();
        let mut m = Memory::default();
        m.put("Open the door".into(), "Abre la puerta".into());
        let mut r = Reader {
            raw: vec![line("Open the door")],
            ..Default::default()
        };
        r.update(true, &m);
        let area = Region {
            x: 0,
            y: 0,
            w: 320,
            h: 128,
        };
        let frame = |step: usize| {
            let mut px = vec![0; 320 * 128 * 4];
            for y in 0..128 {
                for x in 0..320 {
                    let v = if (15..30).contains(&y) && (10..110).contains(&x) && x % 6 < 4 {
                        if x % 6 == 1 || x % 6 == 2 {
                            232
                        } else {
                            10
                        }
                    } else {
                        ((x * 13 + y * 3 + step * 23) % 160) as u8
                    };
                    let pos = 4 * (y * 320 + x);
                    px[pos..pos + 3].fill(v);
                }
            }
            px
        };
        let orig = r.raw[0].rect();
        r.tracks[0].shape = crate::outline::Outline::learn(&frame(0), &frame(1), area, orig);
        assert!(r.tracks[0].shape.is_some());
        let mut last = vec![];
        for i in 0..80 {
            r.raw.clear();
            r.obstacles.clear();
            if i % 3 == 1 {
                r.raw.push(line("Op3n the doo"));
            }
            if i % 2 == 1 {
                r.obstacles.push(Region {
                    x: 20,
                    y: 35,
                    w: 120,
                    h: 18,
                });
            }
            r.keep_visible(&frame(i), area);
            r.update(true, &m);
            let (scene, jobs) = scene_and_jobs(
                std::slice::from_ref(&r),
                &[&z],
                &m,
                Scene {
                    area: Some(area),
                    ..Default::default()
                },
            );
            assert!(jobs.is_empty());
            let shown = arrange_stable(&scene, &c, &mut Font, &last);
            assert_eq!(shown.len(), 1);
            assert!(shown[0].rect.y >= 30);
            if i > 0 {
                assert_eq!(last, shown);
            }
            last = shown;
        }
        for _ in 0..3 {
            r.raw.clear();
            r.keep_visible(&vec![0; 320 * 128 * 4], area);
            r.update(true, &m);
        }
        assert!(r.tracks.is_empty());
    }
    #[test]
    fn color_and_region_settings_survive_reload() {
        let mut p = Profile {
            mode: Mode::Full,
            ..Default::default()
        };
        p.excluded_colors = [true; 6];
        p.exclude_screen.push(Region {
            x: 20,
            y: 100,
            w: 420,
            h: 128,
        });
        let mut copy: Profile = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(copy.active_masks().len(), 1);
        copy.exclusions_active = false;
        assert!(copy.active_masks().is_empty());
        assert_eq!(copy.excluded_colors, [true; 6]);
        copy.exclusions_active = true;
        assert_eq!(copy, p);
    }

    #[test]
    fn batch_deduplicates_and_caches() {
        let mut m = Memory::default();
        let mut a = Reader {
            raw: vec![line("Take sword"), line("Open chest")],
            ..Default::default()
        };
        a.update(false, &m);
        let mut b = Reader {
            raw: vec![line("Take sword")],
            ..Default::default()
        };
        b.update(false, &m);
        let rs = [a, b];
        let z = Zone::default();
        let batch = || [&z, &z];
        assert_eq!(
            scene_and_jobs(&rs, &batch(), &m, Scene::default()).1.len(),
            2
        );
        m.put("Take sword".into(), "Tomar espada".into());
        let (scene, jobs) = scene_and_jobs(&rs, &batch(), &m, Scene::default());
        assert_eq!(jobs, ["Open chest"]);
        assert_eq!(scene.items[2].translation.as_deref(), Some("Tomar espada"));
    }
}
#[cfg(test)]
mod integration {
    use super::*;
    use crate::{capture::Dib, overlay::Fonts, source::wide};
    use windows_sys::Win32::Graphics::Gdi::*;
    #[test]
    fn simulated_game_ocr() {
        let engine = capture::engine("en-US").unwrap();
        let r = Region {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        };
        let mut d = Dib::new(r.w, r.h).unwrap();
        d.bytes().fill(30);
        let mut f = Fonts::new();
        unsafe {
            let dc = d.dc();
            let old = SelectObject(dc, f.get(26, &Look::default()));
            SetTextColor(dc, 0xffffff);
            SetBkMode(dc, TRANSPARENT as i32);
            for (x, y, s) in [
                (80, 80, "Open the door"),
                (80, 140, "Find the captain"),
                (80, 240, "12345"),
                (80, 300, "SHIFT"),
                (80, 380, "[E]  Take the sword"),
                (80, 460, "Secret chat"),
                (80, 530, "Jump"),
                (80, 600, "Ammo 24 / 120"),
            ] {
                let v = wide(s);
                TextOutW(dc, x, y, v.as_ptr(), (v.len() - 1) as i32);
            }
            let brush = CreateSolidBrush(0xffffff);
            FrameRect(
                dc,
                &windows_sys::Win32::Foundation::RECT {
                    left: 75,
                    top: 529,
                    right: 149,
                    bottom: 563,
                },
                brush,
            );
            DeleteObject(brush);
            SelectObject(dc, old);
        }
        let mut px = d.bytes().to_vec();
        for c in px.as_chunks_mut::<4>().0 {
            c[3] = 255;
        }
        let mut reader = Reader::default();
        let m = Memory::default();
        let ignore = [Region {
            x: 40,
            y: 450,
            w: 360,
            h: 60,
        }];
        let run = |reader: &mut Reader| {
            let start = Instant::now();
            let wait = reader
                .process(
                    &engine,
                    px.clone(),
                    r,
                    &Zone::full_screen(),
                    Filters {
                        excluded: &ignore,
                        colors: [false; 6],
                        ignored: &[],
                    },
                    &m,
                )
                .unwrap();
            println!(
                "OCR 1080p {:?} {:?}",
                start.elapsed(),
                reader.raw.iter().map(|l| &l.text).collect::<Vec<_>>()
            );
            wait
        };
        assert!(run(&mut reader));
        assert!(!run(&mut reader));
        let words: Vec<_> = reader.raw.iter().map(|l| l.text.as_str()).collect();
        assert!(words.contains(&"Open the door") && words.contains(&"Find the captain"));
        assert!(words.contains(&"Take the sword"));
        assert!(!words.iter().any(|w| w.contains("Secret")
            || w.contains("12345")
            || w.contains("SHIFT")
            || w.contains("Jum")));

        let z = Zone::full_screen();
        let (scene, todo) = scene_and_jobs(
            &[reader],
            &[&z],
            &m,
            Scene {
                area: Some(r),
                ..Default::default()
            },
        );
        assert_eq!(
            todo,
            [
                "Open the door",
                "Find the captain",
                "Take the sword",
                "Ammo 24 / 120"
            ]
        );
        let mut scene = scene;
        let mut memory = Memory::default();
        let replies = mock_translate(todo);
        for (s, t) in replies {
            memory.put(s, t);
        }
        for item in &mut scene.items {
            item.translation = memory.get(&item.line.text);
        }
        let mut c = Config::default();
        c.profile_mut().mode = Mode::Full;
        let labels = crate::layout::arrange(&scene, &c, &mut f);
        assert_eq!(labels.len(), 4);
        for (label, item) in labels.iter().zip(&scene.items) {
            assert!(label.rect.y >= item.line.y);
            assert!(label.size < item.line.h);
            assert!(scene.obstacles.iter().all(|a| !a.intersects(label.rect)));
        }
        assert_eq!(memory.get("Ammo 17 / 120").unwrap(), "Munición 17 / 120");
    }

    fn mock_translate(texts: Vec<String>) -> Vec<(String, String)> {
        use std::{
            io::{BufRead, BufReader, Read, Write},
            net::TcpListener,
        };
        let server = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());
        std::env::set_var("GT_DEEPL_URL", url);
        let expected = texts.clone();
        let stub = thread::spawn(move || {
            let mut seen = [false; 2];
            for _ in 0..2 {
                let (mut conn, _) = server.accept().unwrap();
                conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                let mut reader = BufReader::new(&conn);
                let mut header = String::new();
                while !header.ends_with("\r\n\r\n") {
                    assert!(reader.read_line(&mut header).unwrap() > 0);
                }
                let json=if header.starts_with("GET /v2/usage"){
                    seen[0]=true;
                    serde_json::json!({"character_count":42,"character_limit":500000})
                }else{
                    assert!(header.starts_with("POST /v2/translate"));
                    let length:usize=header.lines().find_map(|s|s.to_lowercase().strip_prefix("content-length: ").and_then(|k|k.parse().ok())).unwrap();
                    let mut body=vec![0;length]; reader.read_exact(&mut body).unwrap();
                    let v:serde_json::Value=serde_json::from_slice(&body).unwrap();
                    assert_eq!(v["text"],serde_json::json!(expected));assert_eq!(v["target_lang"],"ES");
                    seen[1]=true;
                    serde_json::json!({"translations":[{"text":"Abre la puerta"},{"text":"Busca al capitán"},{"text":"Toma la espada"},{"text":"Munición 24 / 120"}]})
                }.to_string();
                write!(conn,"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{json}",json.len()).unwrap();
            }
            assert_eq!(seen, [true, true]);
        });
        let (tx, rx) = mpsc::channel();
        let (out, result) = mpsc::channel();
        let worker = thread::spawn(move || {
            translate::worker("test".into(), rx, Arc::new(AtomicBool::new(false)), |r| {
                out.send(r).is_ok()
            })
        });
        tx.send(translate::Job {
            texts,
            key: "test".into(),
            source: "EN".into(),
            target: "ES".into(),
        })
        .unwrap();
        drop(tx);
        let reply = result
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap();
        worker.join().unwrap();
        stub.join().unwrap();
        std::env::remove_var("GT_DEEPL_URL");
        reply
    }
}
