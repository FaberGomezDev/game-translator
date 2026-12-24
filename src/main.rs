#![windows_subsystem = "windows"]
mod capture;
mod colors;
mod config;
mod engine;
mod hud;
mod layout;
mod ocr;
mod outline;
mod overlay;
mod selector;
mod shell;
mod source;
mod translate;
mod ui;
use config::*;
use eframe::egui::{self, ViewportCommand};
use engine::{Scene, Session};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use selector::Edit;
use shell::Action;
use std::{
    sync::{mpsc, Arc},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq)]
enum Confirm {
    Exit,
    Key,
    Reset,
    All,
    Profile,
    Zone,
}
enum Event {
    Usage(String, Result<(u64, u64), String>),
    /// Resultado de instalar (true) o comprobar (false) un lector.
    Ocr(bool, Result<(), String>, Vec<(String, String)>),
    Selected(Box<Result<Option<Profile>, String>>),
}
/// Instalación (`install`) o comprobación de un lector en curso.
struct OcrJob {
    tag: String,
    since: Instant,
    install: bool,
    progress: Arc<ocr::Progress>,
}
struct App {
    cfg: Config,
    saved: Config,
    dirty: Option<Instant>,
    shell: shell::Shell,
    overlay: overlay::Overlay,
    session: Option<Session>,
    scene: Scene,
    hidden: bool,
    windows: Vec<source::Window>,
    languages: Vec<(String, String)>,
    /// Idioma que se está instalando o comprobando y desde cuándo.
    ocr_job: Option<OcrJob>,
    ocr_note: String,
    /// Última vista previa dibujada y el estilo al que corresponde.
    sample: Option<((Zone, i32, i32), egui::TextureHandle)>,
    key: String,
    draft: String,
    notice: String,
    usage: String,
    checking: bool,
    page: usize,
    zone: u32,
    confirm: Option<Confirm>,
    quit: bool,
    selecting: bool,
    tray_start: bool,
    startup: bool,
    tx: mpsc::Sender<Event>,
    events: mpsc::Receiver<Event>,
}
impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let ctx = &cc.egui_ctx;
        ui::theme(ctx);
        let RawWindowHandle::Win32(h) = cc.window_handle()?.as_raw() else {
            return Err("Se necesita Windows".into());
        };
        let shell = shell::Shell::new(h.hwnd.get() as _, ctx.clone());
        let (cfg, info) = config::load();
        let mut notice = info.unwrap_or_default();
        let key = translate::load_key().unwrap_or_else(|_| {
            if config::dir().join(KEY_FILE).exists() {
                notice = "No se pudo leer la clave guardada. Revisa Idioma y DeepL.".into();
            }
            String::new()
        });
        let warnings = shell.keys(&cfg);
        if !warnings.is_empty() {
            notice = warnings;
        }
        if !shell.tray {
            notice = "No se pudo activar la bandeja de Windows.".into();
        }
        let (tx, events) = mpsc::channel();
        let dirty = (!config::dir().join(CONFIG_FILE).exists() && (cfg != Config::default()))
            .then(Instant::now);
        let tray_start = shell.tray && std::env::args().any(|a| a == "--tray");
        if cfg.always_on_top {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        }
        let app = Self {
            saved: cfg.clone(),
            cfg,
            dirty,
            shell,
            session: None,
            scene: Scene::default(),
            hidden: false,
            overlay: overlay::Overlay::new().map_err(|e| e.to_string())?,
            windows: source::list(),
            languages: capture::languages(),
            ocr_job: None,
            ocr_note: String::new(),
            sample: None,
            draft: key.clone(),
            key,
            notice,
            usage: String::new(),
            checking: false,
            page: 0,
            zone: 1,
            confirm: None,
            quit: false,
            selecting: false,
            tray_start,
            startup: shell::startup(None).unwrap_or(false),
            tx,
            events,
        };
        app.update_capturable();
        Ok(app)
    }
    fn save(&mut self) {
        if self.dirty.take().is_some() {
            if let Err(e) = config::save(&self.cfg) {
                self.notice = format!("No se pudo guardar la configuración. {e}");
            }
        }
    }
    fn stop(&mut self) {
        self.session = None;
        self.overlay.hide();
        self.scene = Scene::default();
        self.hidden = false;
        self.shell.update(false, false);
    }
    fn start(&mut self, ctx: &egui::Context) {
        let p = self.cfg.profile();
        if self.key.is_empty() {
            self.page = 3;
            self.notice = "Guarda una clave de DeepL para traducir.".into();
            return;
        }
        if !p.ready() {
            self.page = 1;
            self.notice = "Marca al menos una zona activa.".into();
            return;
        }
        let window = p.window.as_ref().and_then(source::find);
        if p.windowed() && window.is_none() {
            self.notice = "Abre la ventana elegida o actualiza la lista de fuentes.".into();
            return;
        }
        let Some(reader) = ocr::resolve(&p.source_lang, &self.languages) else {
            self.page = 3;
            self.notice = format!(
                "Falta el lector de texto para {}. Instálalo para continuar.",
                ocr::name(&p.source_lang, &self.languages)
            );
            return;
        };
        if ocr::same_language(&p.source_lang, &self.cfg.target_lang) {
            self.page = 3;
            self.notice = "El juego y la traducción están en el mismo idioma. Cambia uno.".into();
            return;
        }
        let mut p = p.clone();
        p.source_lang = reader;
        self.notice.clear();
        self.session = Some(Session::start(
            p,
            self.cfg.target_lang.clone(),
            self.key.clone(),
            window,
            self.cfg.only_foreground,
            ctx.clone(),
        ));
        self.shell.update(true, self.hidden);
    }
    fn action(&mut self, a: Action, ctx: &egui::Context) {
        if self.selecting {
            return;
        }
        match a {
            Action::Open => {
                shell::restore(self.shell.hwnd);
            }
            Action::Toggle => {
                if self.session.is_some() {
                    self.stop();
                } else {
                    self.start(ctx);
                    if self.session.is_none() {
                        shell::restore(self.shell.hwnd);
                    }
                }
            }
            Action::Hide => {
                if self.session.is_some() {
                    self.hidden = !self.hidden;
                    self.shell.update(true, self.hidden);
                    self.redraw();
                }
            }
            Action::Quit => {
                self.quit = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
    /// La capa y este panel salen en capturas solo si no pueden leerse a sí mismos.
    fn update_capturable(&self) {
        let yes = self.cfg.shows_in_captures();
        self.overlay.capturable(yes);
        if !self.shell.hwnd.is_null() {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::SetWindowDisplayAffinity(self.shell.hwnd, if yes { 0 } else { 0x11 });
            }
        }
    }
    fn redraw(&mut self) {
        if self.hidden || self.selecting {
            self.overlay.hide();
        } else if let Err(e) = self.overlay.draw(&self.scene, &self.cfg) {
            self.notice = format!("No se pudo mostrar la traducción. {e}");
        }
    }
    fn select(&mut self, edit: Edit, ctx: &egui::Context) {
        let p = self.cfg.profile().clone();
        let area = if let Some(w) = &p.window {
            let Some(b) = source::find(w).and_then(source::bounds) else {
                self.notice = "Abre la ventana del juego antes de marcar.".into();
                return;
            };
            b
        } else if p.mode == Mode::Full {
            source::primary()
        } else {
            source::desktop()
        };
        let (tx, ctx, scale) = (self.tx.clone(), ctx.clone(), self.cfg.scale);
        self.selecting = true;
        if p.mode == Mode::Full {
            if let Some(run) = &self.session {
                run.mask(&p, true);
            }
        }
        self.overlay.hide();
        self.shell.hide();
        thread::spawn(move || {
            let r = selector::select(p, area, edit, scale).map_err(|e| e.to_string());
            let _ = tx.send(Event::Selected(Box::new(r)));
            ctx.request_repaint();
        });
    }
    fn check(&mut self, ctx: &egui::Context) {
        let (tx, ctx, k) = (self.tx.clone(), ctx.clone(), self.draft.trim().to_string());
        self.checking = true;
        self.usage = "Consultando DeepL…".into();
        thread::spawn(move || {
            let result = translate::usage(&k);
            let _ = tx.send(Event::Usage(k, result));
            ctx.request_repaint();
        });
    }
    /// Instala o comprueba el lector del idioma elegido, sin bloquear la ventana.
    fn ocr(&mut self, install: bool, ctx: &egui::Context) {
        if self.ocr_job.is_some() {
            return;
        }
        let tag = self.cfg.profile().source_lang.clone();
        let progress = Arc::new(ocr::Progress::new());
        self.ocr_job = Some(OcrJob { tag: tag.clone(), since: Instant::now(), install, progress: progress.clone() });
        self.ocr_note.clear();
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        thread::spawn(move || {
            let result = if install {
                ocr::install(&tag, &progress)
            } else {
                match ocr::resolve(&tag, &capture::languages()) {
                    Some(found) => ocr::validate(&found),
                    None => Err("Todavía no está instalado.".into()),
                }
            };
            let _ = tx.send(Event::Ocr(install, result, capture::languages()));
            ctx.request_repaint();
        });
    }
    fn swap_languages(&mut self) {
        let source = self.cfg.profile().source_lang.clone();
        if let Some((s, t)) = ocr::swap(&source, &self.cfg.target_lang, &self.languages) {
            self.cfg.profile_mut().source_lang = s;
            self.cfg.target_lang = t;
            self.ocr_note.clear();
        }
    }
    fn receive(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Selected(result) => {
                    shell::restore(self.shell.hwnd);
                    self.selecting = false;
                    self.notice = match *result {
                        Ok(Some(p)) => {
                            *self.cfg.profile_mut() = p;
                            "Ajustes actualizados".into()
                        }
                        Ok(None) => "Selección cancelada".into(),
                        Err(e) => e,
                    };
                    if let Some(run) = &self.session {
                        let p = self.cfg.profile();
                        if p.mode == Mode::Full {
                            run.mask(p, false);
                            self.scene = Scene::default();
                        }
                    }
                    self.redraw();
                }
                Event::Ocr(installed, result, languages) => {
                    let tag = self.ocr_job.take().map_or(String::new(), |j| j.tag);
                    self.languages = languages;
                    let name = ocr::name(&tag, &self.languages);
                    self.ocr_note = match result {
                        Ok(()) if installed => format!("{name}: instalado y comprobado."),
                        Ok(()) => format!("{name}: funciona correctamente."),
                        Err(e) => e,
                    };
                }
                Event::Usage(k, result) => {
                    self.checking = false;
                    self.usage = if k != self.draft.trim() {
                        String::new()
                    } else {
                        match result {
                            Ok((used, limit)) => format!(
                                "Conexión correcta   ·   {used} de {limit} caracteres usados"
                            ),
                            Err(e) => e,
                        }
                    };
                }
            }
        }
        let mut changed = false;
        if let Some(run) = &self.session {
            loop {
                match run.rx.try_recv() {
                    Ok(s) => {
                        if !run.current(&s) {
                            continue;
                        }
                        self.scene = s;
                        changed = true;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(_) => {
                        self.notice = if self.scene.status.is_empty() {
                            "La sesión se interrumpió.".into()
                        } else {
                            self.scene.status.clone()
                        };
                        self.stop();
                        break;
                    }
                }
            }
        }
        if changed {
            self.redraw();
        }
    }
    fn confirm_action(&mut self, q: Confirm, ctx: &egui::Context) -> std::io::Result<()> {
        match q {
            Confirm::Profile => {
                self.cfg.profiles.remove(self.cfg.active);
                self.cfg.active = 0;
                self.zone = 1;
            }
            Confirm::Zone => {
                self.cfg.profile_mut().zones.retain(|z| z.id != self.zone);
                self.zone = 1;
            }
            Confirm::Exit => self.action(Action::Quit, ctx),
            Confirm::Key | Confirm::Reset | Confirm::All => {
                self.stop();
                if q != Confirm::Reset {
                    if q == Confirm::All {
                        config::delete_all()?;
                    } else if config::dir().join(KEY_FILE).exists() {
                        std::fs::remove_file(config::dir().join(KEY_FILE))?;
                    }
                    self.key.clear();
                    self.draft.clear();
                    self.usage.clear();
                }
                if q != Confirm::Key {
                    self.cfg = Config::default();
                    self.zone = 1;
                    if q == Confirm::All {
                        self.dirty = None;
                        self.saved = self.cfg.clone();
                    } else {
                        config::save(&self.cfg)?;
                    }
                    self.notice = self.shell.keys(&self.cfg);
                    if self.startup {
                        self.startup = shell::startup(Some(false))?;
                    }
                    ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
                }
                self.notice = "Datos actualizados".into();
            }
        }
        Ok(())
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.receive();
        while let Ok(a) = self.shell.rx.try_recv() {
            self.action(a, ctx);
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.quit && self.shell.tray {
            match self.cfg.on_close {
                OnClose::Exit => {}
                how => {
                    ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                    if how == OnClose::Ask {
                        self.confirm = Some(Confirm::Exit);
                    } else {
                        self.shell.hide();
                    }
                }
            }
        }
        self.view(ctx);
        if self.saved != self.cfg {
            if self.cfg.always_on_top != self.saved.always_on_top {
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.cfg.always_on_top {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                }));
            }
            if self.cfg.shows_in_captures() != self.saved.shows_in_captures() {
                self.update_capturable();
            }
            let (p, old) = (self.cfg.profile(), self.saved.profile());
            if p.mode == Mode::Full
                && (p.active_masks() != old.active_masks()
                    || p.excluded_colors != old.excluded_colors)
            {
                if let Some(run) = &self.session {
                    run.mask(p, self.selecting);
                    self.scene = Scene::default();
                    self.overlay.hide();
                }
            }
            self.saved = self.cfg.clone();
            self.dirty = Some(Instant::now());
            if self.session.is_some() {
                self.overlay.reset_layout();
                self.redraw();
            }
        }
        if let Some(t) = self.dirty {
            let wait = Duration::from_millis(350).saturating_sub(t.elapsed());
            if wait.is_zero() {
                self.save();
            } else {
                ctx.request_repaint_after(wait);
            }
        }
        if self.tray_start {
            if ctx.cumulative_pass_nr() > 1 {
                self.tray_start = false;
                self.shell.hide();
            } else {
                ctx.request_repaint();
            }
        }
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.stop();
        self.save();
    }
}
fn main() -> eframe::Result<()> {
    if !shell::first_instance() {
        return Ok(());
    }
    let viewport = egui::ViewportBuilder::default()
        .with_inner_size([960., 710.])
        .with_min_inner_size([780., 570.])
        .with_icon(
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap(),
        );
    eframe::run_native(
        concat!("Game Translator  ·  ", env!("CARGO_PKG_VERSION")),
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(App::new(cc)?))),
    )
}
#[cfg(test)]
mod preview;
