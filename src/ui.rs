use super::*;
use egui::{Frame as Card, *};
const BG: Color32 = Color32::from_rgb(16, 19, 25);
const PANEL: Color32 = Color32::from_rgb(25, 30, 39);
const EDGE: Color32 = Color32::from_rgb(51, 59, 73);
const TEXT: Color32 = Color32::from_rgb(239, 242, 248);
const MUTED: Color32 = Color32::from_rgb(164, 176, 195);
const GOLD: Color32 = Color32::from_rgb(255, 209, 93);
const GREEN: Color32 = Color32::from_rgb(105, 222, 174);
const PAGES: [&str; 7] = [
    "Inicio",
    "Zonas",
    "Apariencia",
    "Idioma y DeepL",
    "Atajos",
    "General",
    "Datos",
];
pub fn theme(ctx: &Context) {
    if let Ok(f) = std::fs::read("C:/Windows/Fonts/segoeui.ttf") {
        let mut fonts = FontDefinitions::default();
        fonts
            .font_data
            .insert("Segoe".into(), FontData::from_owned(f));
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .insert(0, "Segoe".into());
        ctx.set_fonts(fonts);
    }
    let mut style = Style::default();
    style.spacing.item_spacing = vec2(10., 9.);
    style.spacing.button_padding = vec2(12., 7.);
    style.spacing.interact_size.y = 29.;
    style.spacing.combo_width = 195.;
    style.spacing.slider_width = 180.;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(15.));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(15.));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(25.));
    let v = &mut style.visuals;
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = BG;
    v.widgets.inactive.weak_bg_fill = EDGE;
    v.widgets.inactive.bg_fill = EDGE;
    v.widgets.inactive.fg_stroke.color = TEXT;
    v.widgets.noninteractive.fg_stroke.color = TEXT;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, EDGE);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(64, 73, 90);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, GOLD);
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, GOLD);
    v.selection.bg_fill = Color32::from_rgb(92, 75, 35);
    v.selection.stroke = Stroke::new(1.5_f32, GOLD);
    v.hyperlink_color = GOLD;
    ctx.set_style(style);
}
fn panel() -> Card {
    Card::none()
        .fill(PANEL)
        .rounding(12.)
        .stroke(Stroke::new(1.0_f32, EDGE))
        .inner_margin(16.)
}
fn muted(ui: &mut Ui, s: impl Into<String>) {
    ui.label(RichText::new(s.into()).size(14.).color(MUTED));
}
fn title(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).size(18.).strong());
}
fn cta(ui: &mut Ui, s: &str) -> bool {
    ui.add(
        Button::new(RichText::new(s).strong().color(BG))
            .fill(GOLD)
            .rounding(8.)
            .min_size(vec2(144., 38.)),
    )
    .clicked()
}
fn section(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).color(MUTED).size(12.).strong());
}

fn glyph(p: &Painter, k: usize, c: Pos2, color: Color32) {
    let st = Stroke::new(1.6_f32, color);
    let line = |a: f32, b: f32, x: f32, y: f32| {
        p.line_segment([c + vec2(a, b), c + vec2(x, y)], st);
    };
    let box_at = |x, y, w, h| {
        p.rect_stroke(Rect::from_center_size(c + vec2(x, y), vec2(w, h)), 2., st);
    };
    match k {
        0 => {
            for x in [-5., 5.] {
                for y in [-5., 5.] {
                    box_at(x, y, 6.5, 6.5);
                }
            }
        }
        1 => {
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    line(8. * x, 8. * y, 3. * x, 8. * y);
                    line(8. * x, 8. * y, 8. * x, 3. * y);
                }
            }
        }
        2 => {
            line(-8., -7., 8., -7.);
            line(0., -7., 0., 7.);
            line(-4., 7., 4., 7.);
        }
        3 => {
            p.circle_stroke(c, 9., st);
            line(-9., 0., 9., 0.);
            p.add(Shape::ellipse_stroke(c, vec2(4., 9.), st));
        }
        4 => {
            box_at(0., 0., 19., 13.);
            line(-4., 3., 4., 3.);
            for x in [-6., -2., 2., 6.] {
                line(x, -2., x + 1., -2.);
            }
        }
        5 => {
            for (y, x) in [(-5., -3.), (5., 4.)] {
                line(-9., y, x - 3., y);
                line(x + 3., y, 9., y);
                p.circle_stroke(c + vec2(x, y), 3., st);
            }
        }
        _ => {
            box_at(0., 1., 18., 12.);
            line(-8., -5., -8., -8.);
            line(-8., -8., -2., -8.);
            line(-2., -8., 1., -5.);
        }
    }
}
fn nav(ui: &mut Ui, page: &mut usize) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.), Sense::hover());
    let p = ui.painter();
    let c = r.left_center() + vec2(21., 0.);
    p.rect_filled(Rect::from_center_size(c, vec2(40., 40.)), 10., BG);
    glyph(p, 1, c, GOLD);
    for (y, w, col) in [(-2., 10., TEXT), (2., 7., GOLD)] {
        p.line_segment(
            [c + vec2(-5., y), c + vec2(w - 5., y)],
            Stroke::new(2.0_f32, col),
        );
    }
    p.text(
        c + vec2(31., -9.),
        Align2::LEFT_CENTER,
        "Game",
        FontId::proportional(18.),
        TEXT,
    );
    p.text(
        c + vec2(31., 10.),
        Align2::LEFT_CENTER,
        "Translator",
        FontId::proportional(18.),
        TEXT,
    );
    ui.add_space(16.);
    for (i, name) in PAGES.iter().enumerate() {
        if i == 3 {
            ui.add_space(6.);
            ui.separator();
            ui.add_space(6.);
        }
        let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::click());
        if res.clicked() {
            *page = i;
        }
        let active = *page == i;
        if res.hovered() || active {
            ui.painter().rect_filled(
                r,
                8.,
                if active {
                    Color32::from_rgb(61, 53, 35)
                } else {
                    EDGE
                },
            );
        }
        let col = if active { GOLD } else { MUTED };
        glyph(ui.painter(), i, r.left_center() + vec2(19., 0.), col);
        ui.painter().text(
            r.left_center() + vec2(40., 0.),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(15.),
            col,
        );
        res.on_hover_cursor(CursorIcon::PointingHand);
    }
    ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
        muted(ui, "Windows   /   v0.12.0");
    });
}
fn mode_card(ui: &mut Ui, mode: Mode, current: &mut Mode) {
    let active = *current == mode;
    let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 143.), Sense::click());
    if res.clicked() {
        *current = mode;
    }
    let p = ui.painter();
    let stroke = if active {
        GOLD
    } else if res.hovered() {
        MUTED
    } else {
        EDGE
    };
    p.rect(
        r,
        12.,
        if active {
            Color32::from_rgb(39, 37, 31)
        } else {
            PANEL
        },
        Stroke::new(if active { 1.5_f32 } else { 1.0_f32 }, stroke),
    );
    let c = r.min + vec2(20., 22.);
    p.circle_stroke(c, 7., Stroke::new(1.5_f32, stroke));
    if active {
        p.circle_filled(c, 3.8, GOLD);
    }
    let full = mode == Mode::Full;
    p.text(
        c + vec2(16., 0.),
        Align2::LEFT_CENTER,
        if full {
            "Toda la pantalla"
        } else {
            "Por zonas"
        },
        FontId::proportional(18.),
        TEXT,
    );
    let inner = Rect::from_min_max(r.min + vec2(13., 43.), r.max - vec2(13., 36.));
    p.rect_filled(inner, 6., BG);
    if full {
        let origin = inner.left_top() + vec2(12., 5.);
        for (y, t, sz, col) in [
            (0., "Find the captain", 14., TEXT),
            (17., "Busca al capitán", 12., GOLD),
            (36., "Talk to the guard", 14., TEXT),
            (52., "Habla con el guardia", 12., GOLD),
        ] {
            p.text(
                origin
                    + vec2(
                        if y >= 36. { inner.width() * 0.5 } else { 0. },
                        y % 36. + 9.,
                    ),
                Align2::LEFT_TOP,
                t,
                FontId::proportional(sz),
                col,
            );
        }
    } else {
        for (x, y, w, h) in [
            (0.05, 0.12, 0.28, 0.44),
            (0.63, 0.22, 0.32, 0.40),
            (0.19, 0.69, 0.62, 0.21),
        ] {
            let a = Rect::from_min_size(
                inner.min + vec2(x * inner.width(), y * inner.height()),
                vec2(w * inner.width(), h * inner.height()),
            );
            p.rect(a, 3., GOLD.gamma_multiply(0.09), Stroke::new(1.0_f32, GOLD));
            p.line_segment(
                [
                    a.left_center() + vec2(6., 0.),
                    a.right_center() - vec2(12., 0.),
                ],
                Stroke::new(2.0_f32, MUTED),
            );
        }
    }
    p.text(
        r.left_bottom() + vec2(14., -19.),
        Align2::LEFT_CENTER,
        if full {
            "Subtítulos bajo cada línea"
        } else {
            "Narración, decisiones y misiones"
        },
        FontId::proportional(13.),
        MUTED,
    );
    res.on_hover_cursor(CursorIcon::PointingHand);
}
fn map(ui: &mut Ui, p: &Profile, b: Region, id: u32) {
    let width = ui.available_width();
    let (outer, _) = ui.allocate_exact_size(vec2(width, 122.), Sense::hover());
    let scale = (width / b.w as f32).min(118. / b.h as f32);
    let area = Rect::from_center_size(outer.center(), vec2(b.w as f32, b.h as f32) * scale);
    let draw = ui.painter().with_clip_rect(area);
    draw.rect_filled(area, 4., BG);
    let region = |r: Region, color: Color32| {
        let r = if p.windowed() { r } else { r.shift(-b.x, -b.y) };
        let rect = Rect::from_min_size(
            area.min + vec2(r.x as f32, r.y as f32) * scale,
            vec2(r.w as f32, r.h as f32) * scale,
        );
        draw.rect(
            rect,
            1.,
            color.gamma_multiply(0.18),
            Stroke::new(1.0_f32, color),
        );
    };
    if p.mode == Mode::Full {
        draw.rect_stroke(area, 4., Stroke::new(1.0_f32, GOLD));
        for r in p.active_masks() {
            region(*r, Color32::LIGHT_RED);
        }
    } else {
        for z in &p.zones {
            if let Some(r) = z.region(p.windowed()) {
                region(r, if id == z.id { GOLD } else { MUTED });
            }
        }
    }
}
impl App {
    pub(super) fn view(&mut self, ctx: &Context) {
        let running = self.session.is_some();
        let enabled = self.confirm.is_none() && !self.selecting;
        SidePanel::left("navigation")
            .exact_width(195.)
            .resizable(false)
            .frame(
                Card::none()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(14., 20.)),
            )
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable();
                }
                nav(ui, &mut self.page);
            });
        TopBottomPanel::bottom("actions")
            .frame(
                Card::none()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(22., 13.)),
            )
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable();
                }
                if !self.notice.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(GOLD, &self.notice);
                        if ui.small_button("Cerrar").clicked() {
                            self.notice.clear();
                        }
                    });
                }
                if !self.scene.status.is_empty() {
                    ui.colored_label(GOLD, &self.scene.status);
                }
                ui.horizontal(|ui| {
                    ui.colored_label(
                        if running { GREEN } else { MUTED },
                        if running {
                            if self.hidden {
                                "●  Traducciones ocultas"
                            } else {
                                "●  En ejecución"
                            }
                        } else {
                            "●  Detenido"
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if cta(
                            ui,
                            if running {
                                "Detener"
                            } else {
                                "Iniciar traducción"
                            },
                        ) {
                            self.action(Action::Toggle, ctx);
                        }
                        if running
                            && ui
                                .button(if self.hidden { "Mostrar" } else { "Ocultar" })
                                .clicked()
                        {
                            self.action(Action::Hide, ctx);
                        }
                    });
                });
            });
        CentralPanel::default()
            .frame(
                Card::none()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(24., 21.)),
            )
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable();
                }
                ScrollArea::vertical()
                    .id_salt(self.page)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.heading(if self.page == 0 {
                            "Traducción en vivo"
                        } else {
                            PAGES[self.page]
                        });
                        ui.add_space(5.);
                        match self.page {
                            0 => self.home(ui),
                            1 => self.zones(ui),
                            2 => self.appearance(ui),
                            3 => self.language(ui),
                            4 => self.hotkeys(ui),
                            5 => self.general(ui),
                            _ => self.data(ui),
                        }
                    });
            });
        if let Some(q) = self.confirm {
            Window::new(if q==Confirm::Exit{"Al cerrar Game Translator"}else{"Confirmar cambio"}).anchor(Align2::CENTER_CENTER,Vec2::ZERO).collapsible(false).resizable(false).show(ctx,|ui|{
                ui.set_width(390.);
                ui.label(match q{
                    Confirm::Exit=>"¿Quieres dejarlo junto al reloj o salir del programa? Podrás cambiarlo en General.",
                    Confirm::Reset=>"Se restablecerán todos los perfiles, zonas y opciones. Se conservará tu clave.",
                    Confirm::Key=>"Se eliminará la clave guardada y se detendrá la traducción.",
                    Confirm::All=>"Se eliminarán la clave, las opciones, los perfiles y las zonas, incluso los de la versión anterior. Se detendrá la traducción.",
                    Confirm::Profile=>"Se eliminará este perfil con todas sus zonas.",
                    Confirm::Zone=>"Se eliminará la zona para pantalla y ventana.",
                });
                ui.horizontal_wrapped(|ui|{
                    if q==Confirm::Exit && ui.button("Junto al reloj").clicked(){
                        self.cfg.on_close=OnClose::Tray;self.shell.hide();self.confirm=None;
                    }
                    if ui.button(if q==Confirm::Exit{"Salir"}else{"Confirmar"}).clicked(){
                        if q==Confirm::Exit{self.cfg.on_close=OnClose::Exit;self.dirty=Some(Instant::now());}
                        if let Err(e)=self.confirm_action(q,ctx){self.notice=e.to_string();}
                        self.confirm=None;
                    }
                    if ui.button("Cancelar").clicked(){self.confirm=None;}
                });
            });
        }
    }

    fn home(&mut self, ui: &mut Ui) {
        let idle = self.session.is_none();
        ui.add_enabled_ui(idle, |ui| {
            ui.horizontal_wrapped(|ui| {
                section(ui, "PERFIL");
                ComboBox::from_id_salt("profile")
                    .selected_text(&self.cfg.profile().name)
                    .show_ui(ui, |ui| {
                        for (i, p) in self.cfg.profiles.iter().enumerate() {
                            if ui
                                .selectable_value(&mut self.cfg.active, i, &p.name)
                                .changed()
                            {
                                self.zone = 1;
                            }
                        }
                    });
                if ui.button("Gestionar perfiles").clicked() {
                    self.page = 5;
                }
            });
            ui.add_space(4.);
            ui.columns(2, |cols| {
                mode_card(&mut cols[0], Mode::Zones, &mut self.cfg.profile_mut().mode);
                mode_card(&mut cols[1], Mode::Full, &mut self.cfg.profile_mut().mode);
            });
        });
        let p = self.cfg.profile_mut();
        let full = p.mode == Mode::Full;
        let mut pick = false;
        panel().show(ui,|ui|{
            ui.set_width(ui.available_width());
            section(ui,"FUENTE DE CAPTURA");
            ui.add_enabled_ui(idle,|ui|{
                ui.horizontal_wrapped(|ui|{
                    ComboBox::from_id_salt("source").width((ui.available_width()-125.).max(180.)).truncate().selected_text(p.window.as_ref().map_or("Pantalla principal",|w|w.title.as_str())).show_ui(ui,|ui|{
                        ui.selectable_value(&mut p.window,None,"Pantalla principal");
                        for w in &self.windows{ui.selectable_value(&mut p.window,Some(w.info.clone()),&w.info.title);}
                    });
                    if ui.button("Actualizar").clicked(){self.windows=source::list();}
                });
            });
            ui.horizontal_wrapped(|ui|{
                let count=p.zones.iter().filter(|z|z.enabled && z.region(p.windowed()).is_some()).count();
                if full{muted(ui,format!("{} zonas excluidas   ·   {} colores",p.active_masks().len(),p.excluded_colors.iter().filter(|v|**v).count()));if ui.button("Excluir chat").clicked(){pick=true;}}
                else{muted(ui,format!("{count} de {} zonas activas y marcadas",p.zones.len()));}
                if ui.button(if full{"Editar exclusiones"}else{"Configurar zonas"}).clicked(){self.page=1;}
            });
            if p.window.is_none() && full{muted(ui,"DeepL recibirá el texto visible del monitor. Elige la ventana del juego para limitar la lectura.");}
        });
        ui.horizontal_wrapped(|ui| {
            self.direction(ui, idle);
            if ui
                .link(if self.key.is_empty() {
                    "Añadir clave de DeepL"
                } else {
                    "DeepL · Clave guardada"
                })
                .clicked()
            {
                self.page = 3;
            }
        });
        if ocr::resolve(&self.cfg.profile().source_lang, &self.languages).is_none() {
            self.reader(ui, idle);
        }
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section(ui, "ÚLTIMA LECTURA");
            if self.scene.items.is_empty() {
                muted(
                    ui,
                    if !idle {
                        "Buscando texto…"
                    } else if self.key.is_empty() {
                        "Guarda tu clave en Idioma y DeepL para empezar."
                    } else if !self.cfg.profile().ready() {
                        "Marca las zonas de ArcheAge o elige Toda la pantalla."
                    } else {
                        "Aquí aparecerán el original y la traducción al iniciar."
                    },
                );
            }
            for item in self.scene.items.iter().take(12) {
                muted(ui, &item.line.text);
                if let Some(t) = &item.translation {
                    if t != &item.line.text {
                        ui.colored_label(GOLD, t);
                    }
                }
            }
        });
        if !idle {
            muted(
                ui,
                "Detén la traducción para cambiar de modo, perfil o fuente.",
            );
        }
        if pick {
            self.select(Edit::Exclude, ui.ctx());
        }
    }

    fn zones(&mut self, ui: &mut Ui) {
        let idle = self.session.is_none();
        let p = self.cfg.profile_mut();
        let win = p.windowed();
        let full = p.mode == Mode::Full;
        let mut edit = None;
        let b = p
            .window
            .as_ref()
            .and_then(|w| self.windows.iter().find(|v| v.info == *w))
            .and_then(|v| source::bounds(v.id))
            .unwrap_or_else(|| {
                if full {
                    source::primary()
                } else {
                    source::desktop()
                }
            });
        let id = if full {
            0
        } else {
            if !p.zones.iter().any(|z| z.id == self.zone) {
                self.zone = p.zones.first().map_or(1, |z| z.id);
            }
            self.zone
        };
        ui.horizontal_wrapped(|ui| {
            ui.strong(&p.name);
            muted(
                ui,
                if win {
                    "Coordenadas de ventana"
                } else {
                    "Coordenadas de pantalla"
                },
            );
            if ui.link("Cambiar modo").clicked() {
                self.page = 0;
            }
        });
        if !idle {
            muted(
                ui,
                if full {
                    "Las exclusiones y los ajustes visuales se aplican al instante."
                } else {
                    "Para modificar la lectura, detén la traducción. Los ajustes visuales se aplican al instante."
                },
            );
        }
        panel().show(ui, |ui| {
            ui.columns(2, |cols| {
                map(&mut cols[0], p, b, id);
                let ui = &mut cols[1];
                if full {
                    title(ui, "Toda la pantalla");
                    muted(
                        ui,
                        "Excluye el chat, el minimapa u otras áreas que no quieras enviar.",
                    );
                    ui.vertical(|ui| {
                        if !p.excluded().is_empty() {
                            ui.checkbox(&mut p.exclusions_active, "Activar áreas excluidas");
                        }
                        if ui.button("+  Excluir región").clicked() {
                            edit = Some(Edit::Exclude);
                        }
                        let mut remove = None;
                        for (i, r) in p.excluded().iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(format!("{}   ·   {} × {}", i + 1, r.w, r.h));
                                if ui.small_button("Quitar").clicked() {
                                    remove = Some(i);
                                }
                            });
                        }
                        if let Some(i) = remove {
                            p.excluded_mut().remove(i);
                        }
                    });
                } else {
                    section(ui, "ZONAS DEL PERFIL");
                    for z in &mut p.zones {
                        ui.horizontal(|ui| {
                            ui.add_enabled(idle, Checkbox::without_text(&mut z.enabled))
                                .on_hover_text("Activar zona");
                            ui.selectable_value(&mut self.zone, z.id, &z.name);
                            ui.colored_label(
                                if z.region(win).is_some() {
                                    GREEN
                                } else {
                                    MUTED
                                },
                                if z.region(win).is_some() {
                                    "Marcada"
                                } else {
                                    "Sin marcar"
                                },
                            );
                        });
                    }
                    if ui
                        .add_enabled(idle, Button::new("+  Añadir zona"))
                        .clicked()
                    {
                        self.zone = p.add_zone(Zone::default());
                    }
                }
            });
        });
        if full {
            panel().show(ui,|ui|{
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui|{
                    title(ui,"Ignorar colores de chat");
                    if ui.button("Los seis colores").clicked(){p.excluded_colors.fill(true);}
                    if ui.button("Ninguno").clicked(){p.excluded_colors.fill(false);}
                });
                ui.columns(3,|cols|{
                    for (i,(name,[r,g,b])) in crate::colors::CHAT.into_iter().enumerate(){
                        cols[i%3].horizontal(|ui|{
                            let (rect,_)=ui.allocate_exact_size(vec2(13.,13.),Sense::hover());
                            ui.painter().circle_filled(rect.center(),6.,Color32::from_rgb(r,g,b));
                            ui.checkbox(&mut p.excluded_colors[i],name);
                        });
                    }
                });
                muted(ui,"El rectángulo excluye todo lo que contiene. Estos colores se ignoran también fuera de él, incluso en misiones.");
            });
        }
        let id = if full { 0 } else { self.zone };
        if let Some(z) = p.zone_mut(id) {
            panel().show(ui,|ui|{
                ui.set_width(ui.available_width());
                if !full{
                    ui.add_enabled_ui(idle,|ui|{ui.horizontal_wrapped(|ui|{
                        ui.add(TextEdit::singleline(&mut z.name).desired_width(160.));
                        if ui.button(if z.region(win).is_some(){"Volver a marcar"}else{"Marcar zona"}).clicked(){edit=Some(Edit::Mark(id));}
                        if ui.button("Borrar zona").clicked(){self.confirm=Some(Confirm::Zone);}
                    });});
                }
                ui.horizontal_wrapped(|ui|{
                    if full{title(ui,"Subtítulos adaptativos");}
                    else{
                        ComboBox::from_id_salt("placement").selected_text(z.placement.label()).show_ui(ui,|ui|{
                            for opt in Placement::ALL{if ui.selectable_value(&mut z.placement,opt,opt.label()).changed(){z.offset=opt.default_offset();}}
                        });
                    }
                    if ui.button("Mover en pantalla").clicked(){edit=Some(Edit::Move(id));}
                });
                if full{muted(ui,"La letra se reduce según el espacio. Si no cabe debajo, se cubre el original sin invadir la línea siguiente.");}
                ui.horizontal_wrapped(|ui|{
                    ui.add(Slider::new(&mut z.size,8..=60).suffix(" px").text(if full{"Máximo"}else{"Tamaño"}));
                    ui.color_edit_button_srgb(&mut z.color);ui.label("Color");
                });
                ui.horizontal_wrapped(|ui|{
                    for (i,axis) in ["Horizontal","Vertical"].iter().enumerate(){
                        ui.label(*axis);ui.add(DragValue::new(&mut z.offset[i]).range(-32000..=32000).suffix(" px"));
                    }
                    if ui.button("Restaurar").clicked(){
                        let default=if full{Zone::full_screen()}else{match z.name.as_str(){"Narración"=>Zone::narration(),"Decisiones"=>Zone::decisions(),"Misiones"=>Zone::missions(),_=>Zone::default()}};
                        z.placement=default.placement;z.size=default.size;z.offset=default.offset;z.color=default.color;
                        if idle{z.filter=default.filter;z.interval_ms=default.interval_ms;z.wait_stable=default.wait_stable;z.clean=default.clean;z.merge=default.merge;}
                    }
                });
            });
            panel().show(ui,|ui|{
                ui.set_width(ui.available_width());section(ui,"LECTURA Y AHORRO DE CUOTA");
                ui.add_enabled_ui(idle,|ui|{
                    ui.horizontal_wrapped(|ui|{
                        ComboBox::from_id_salt("filter").selected_text(z.filter.label()).show_ui(ui,|ui|{
                            for f in ColorFilter::ALL{ui.selectable_value(&mut z.filter,f,f.label());}
                        });
                        ui.label("Cada");ui.add(DragValue::new(&mut z.interval_ms).range(200..=5000).speed(10).suffix(" ms"));
                    });
                    ui.checkbox(&mut z.wait_stable,"Confirmar el texto antes de traducir");
                    ui.checkbox(&mut z.merge,"Unir renglones de una misma frase");
                    if full && z.filter==ColorFilter::Any {
                    ui.checkbox(&mut z.clean,"Estabilizar las letras sobre fondos en movimiento").on_hover_text("Compara dos lecturas para aislar el texto fijo. Desactívalo si el propio texto se desplaza continuamente.");
                    } else {ui.add_enabled(z.filter!=ColorFilter::Any,Checkbox::new(&mut z.clean,"Aislar las letras claras del fondo"));}
                    muted(ui,"Las teclas enmarcadas, los atajos y las cifras aisladas se filtran automáticamente.");
                });
            });
        }
        if let Some(edit) = edit {
            self.select(edit, ui.ctx());
        }
    }
    fn appearance(&mut self, ui: &mut Ui) {
        let c = &mut self.cfg;
        let p = c.profile();
        let z = if p.mode == Mode::Full {
            &p.full
        } else {
            p.zones
                .iter()
                .find(|z| z.id == self.zone)
                .or(p.zones.first())
                .unwrap_or(&p.full)
        };
        let size = z.size;
        let [r, g, b] = z.color;
        let name = z.name.clone();
        let frame = panel().fill(Color32::from_rgb(33, 43, 58));
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            section(ui, &format!("VISTA PREVIA    /    {}", name.to_uppercase()));
            ui.add_space(12.);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Find the captain at the harbor").size(19.));
                let sz = (size * c.scale / 100).max(8) as f32;
                let galley = ui.painter().layout(
                    "Busca al capitán en el puerto".into(),
                    FontId::proportional(sz),
                    Color32::from_rgb(r, g, b),
                    ui.available_width() - 10.,
                );
                let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
                let paint = ui.painter();
                paint.rect_filled(
                    rect.expand(3.),
                    3.,
                    Color32::from_black_alpha((c.backdrop * 255 / 100) as u8),
                );
                let d = c.outline as f32;
                if d > 0. {
                    for v in [vec2(d, 0.), vec2(-d, 0.), vec2(0., d), vec2(0., -d)] {
                        paint.galley_with_override_text_color(
                            rect.min + v,
                            galley.clone(),
                            Color32::BLACK,
                        );
                    }
                }
                paint.galley(rect.min, galley, TEXT);
            });
            ui.add_space(17.);
        });
        panel().show(ui,|ui|{
            ui.set_width(ui.available_width());
            ui.add(Slider::new(&mut c.scale,50..=200).suffix(" %").text("Tamaño general"));
            ui.add(Slider::new(&mut c.outline,0..=3).suffix(" px").text("Contorno"));
            ui.add(Slider::new(&mut c.backdrop,0..=100).suffix(" %").text("Opacidad del fondo"));
            muted(ui,"Los cambios se ven al instante. En pantalla completa, la letra respeta el espacio disponible.");
            if ui.button("Ajustar color, tamaño y posición por zona").clicked(){self.page=1;}
        });
    }
    /// «Inglés → Español» con el botón para invertirlos.
    fn direction(&mut self, ui: &mut Ui, idle: bool) {
        let target = LANGS
            .iter()
            .find(|l| l.0 == self.cfg.target_lang)
            .map_or("Destino", |l| l.1);
        let source = &self.cfg.profile().source_lang;
        ui.label(format!("{}   →   {target}", ocr::name(source, &self.languages)));
        let can = ocr::swap(source, &self.cfg.target_lang, &self.languages).is_some();
        if ui
            .add_enabled(idle && can, Button::new("Invertir idiomas"))
            .on_disabled_hover_text(if can {
                "Detén la traducción para cambiar los idiomas."
            } else {
                "Windows no puede leer textos en el idioma de destino."
            })
            .clicked()
        {
            self.swap_languages();
        }
    }
    /// Estado del lector de Windows, con instalación y comprobación.
    fn reader(&mut self, ui: &mut Ui, idle: bool) {
        let tag = self.cfg.profile().source_lang.clone();
        let ready = ocr::resolve(&tag, &self.languages).is_some();
        let mut run = None;
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section(ui, "LECTOR DE TEXTO DE WINDOWS (OCR)");
            let name = ocr::name(&tag, &self.languages);
            if let Some((job, since, install)) = &self.ocr_job {
                ui.horizontal_wrapped(|ui| {
                    ui.spinner();
                    let name = ocr::name(job, &self.languages);
                    let s = since.elapsed().as_secs();
                    ui.label(if *install {
                        format!("Instalando {name}…   {}:{:02}", s / 60, s % 60)
                    } else {
                        format!("Comprobando {name}…")
                    });
                });
                if *install {
                    muted(ui, "Acepta el permiso de Windows. La descarga puede tardar varios minutos.");
                }
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
                return;
            }
            ui.colored_label(
                if ready { GREEN } else { GOLD },
                if ready {
                    format!("●  {name}: instalado")
                } else {
                    format!("●  {name}: falta instalarlo")
                },
            );
            if !ready {
                muted(ui, "Sin él, el programa no puede leer el juego. Es gratis, lo descarga Windows y te pedirá permiso.");
            }
            ui.horizontal_wrapped(|ui| {
                if !ready && ocr::installable(&tag) && cta(ui, "Instalar lector") {
                    run = Some(true);
                }
                if ui.add_enabled(idle, Button::new("Comprobar")).clicked() {
                    run = Some(false);
                }
                if !ready && ui.button("Abrir ajustes de Windows").clicked() {
                    ocr::open_settings();
                }
            });
            if !self.ocr_note.is_empty() {
                ui.label(&self.ocr_note);
            }
        });
        if let Some(install) = run {
            self.ocr(install, ui.ctx());
        }
    }
    fn language(&mut self, ui: &mut Ui) {
        let idle = self.session.is_none();
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section(ui, "IDIOMAS");
            ui.add_enabled_ui(idle, |ui| {
                let installed = &self.languages;
                let p = self.cfg.profile_mut();
                let before = p.source_lang.clone();
                ComboBox::from_label("Idioma del juego")
                    .width(250.)
                    .selected_text(ocr::name(&p.source_lang, installed))
                    .show_ui(ui, |ui| {
                        for (tag, name, _) in ocr::PACKS {
                            let label = if ocr::resolve(tag, installed).is_some() {
                                name.to_string()
                            } else {
                                format!("{name}  ·  por instalar")
                            };
                            ui.selectable_value(&mut p.source_lang, tag.into(), label);
                        }
                        // Otros lectores que ya tenga Windows.
                        for (tag, name) in installed {
                            if !ocr::PACKS.iter().any(|k| ocr::resolve(k.0, std::slice::from_ref(&(tag.clone(), name.clone()))).is_some()) {
                                ui.selectable_value(&mut p.source_lang, tag.clone(), name);
                            }
                        }
                    });
                if before != p.source_lang {
                    self.ocr_note.clear();
                }
                ComboBox::from_label("Traducir a")
                    .width(250.)
                    .selected_text(
                        LANGS
                            .iter()
                            .find(|l| l.0 == self.cfg.target_lang)
                            .map_or("Elegir", |l| l.1),
                    )
                    .show_ui(ui, |ui| {
                        for (tag, name) in LANGS {
                            ui.selectable_value(&mut self.cfg.target_lang, tag.into(), name);
                        }
                    });
            });
            ui.horizontal_wrapped(|ui| self.direction(ui, idle));
            if ocr::same_language(&self.cfg.profile().source_lang, &self.cfg.target_lang) {
                ui.colored_label(GOLD, "Los dos idiomas son iguales. Cambia uno para traducir.");
            }
            if !idle {
                muted(
                    ui,
                    "Detén la traducción para cambiar los idiomas y las frases ignoradas.",
                );
            }
        });
        self.reader(ui, idle);
        panel().show(ui,|ui|{
            ui.set_width(ui.available_width());title(ui,"DeepL API");
            if ui.add(TextEdit::singleline(&mut self.draft).password(true).hint_text("Pega la clave de la API").desired_width(f32::INFINITY)).changed(){self.usage.clear();}
            ui.add_enabled_ui(!self.draft.trim().is_empty(),|ui|{
                ui.horizontal_wrapped(|ui|{
                    if cta(ui,"Guardar clave"){
                        match translate::save_key(self.draft.trim()){
                            Ok(())=>{
                                self.key=self.draft.trim().into();self.draft=self.key.clone();
                                if !idle{self.stop();self.start(ui.ctx());}
                                self.notice="Clave guardada y cifrada por Windows.".into();
                            }
                            Err(e)=>self.notice=e.to_string()
                        }
                    }
                    if ui.add_enabled(!self.checking,Button::new("Probar y consultar consumo")).clicked(){self.check(ui.ctx());}
                });
            });
            if !self.usage.is_empty(){ui.label(&self.usage);}
            muted(ui,"Se envía a DeepL el texto detectado. Las imágenes permanecen en la memoria del equipo.");
        });
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section(ui, "FRASES QUE SE IGNORAN EN ESTE PERFIL");
            ui.add_enabled(
                idle,
                TextEdit::multiline(&mut self.cfg.profile_mut().ignored)
                    .hint_text("Una frase por línea")
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
        });
    }
    fn hotkeys(&mut self, ui: &mut Ui) {
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            title(ui, "Atajos globales");
            muted(
                ui,
                "Funcionan dentro del juego. Deja un campo vacío para desactivarlo.",
            );
            let c = &mut self.cfg;
            for (name, val) in [
                ("Iniciar o detener", &mut c.hotkey_toggle),
                ("Mostrar u ocultar", &mut c.hotkey_hide),
                ("Abrir el programa", &mut c.hotkey_open),
            ] {
                ui.horizontal_wrapped(|ui| {
                    ui.add(TextEdit::singleline(val).desired_width(190.));
                    ui.label(name);
                });
            }
            muted(
                ui,
                "Usa Ctrl, Alt, Shift o Win con letras o números. También puedes elegir F1 a F24.",
            );
            ui.horizontal_wrapped(|ui| {
                let apply = cta(ui, "Aplicar atajos");
                let reset = ui.button("Restaurar").clicked();
                if reset {
                    let d = Config::default();
                    c.hotkey_toggle = d.hotkey_toggle;
                    c.hotkey_hide = d.hotkey_hide;
                    c.hotkey_open = d.hotkey_open;
                }
                if apply || reset {
                    self.notice = self.shell.keys(c);
                    if self.notice.is_empty() {
                        self.notice = "Atajos activos".into();
                    }
                }
            });
        });
    }
    fn general(&mut self, ui: &mut Ui) {
        let idle = self.session.is_none();
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            title(ui, "Perfiles de juego");
            ui.add_enabled_ui(idle, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Nombre");
                    ui.text_edit_singleline(&mut self.cfg.profile_mut().name);
                });
                ui.horizontal_wrapped(|ui| {
                    let new = ui.button("Nuevo").clicked();
                    let duplicate = ui.button("Duplicar").clicked();
                    if new || duplicate {
                        let mut p = if new {
                            Profile {
                                name: "Mi juego".into(),
                                ..Default::default()
                            }
                        } else {
                            self.cfg.profile().clone()
                        };
                        p.name = unique(&p.name, |n| self.cfg.profiles.iter().any(|p| p.name == n));
                        self.cfg.active = self.cfg.profiles.len();
                        self.cfg.profiles.push(p);
                        self.zone = 1;
                        self.page = 0;
                    }
                    if ui
                        .add_enabled(self.cfg.profiles.len() > 1, Button::new("Eliminar perfil"))
                        .clicked()
                    {
                        self.confirm = Some(Confirm::Profile);
                    }
                });
            });
            muted(
                ui,
                "Cada perfil conserva modo, fuente, zonas, idioma de lectura y exclusiones.",
            );
        });
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            title(ui, "Windows");
            let c = &mut self.cfg;
            ComboBox::from_label("Al cerrar")
                .selected_text(match c.on_close {
                    OnClose::Ask => "Preguntar",
                    OnClose::Tray => "Junto al reloj",
                    OnClose::Exit => "Salir",
                })
                .show_ui(ui, |ui| {
                    for (k, n) in [
                        (OnClose::Ask, "Preguntar"),
                        (OnClose::Tray, "Junto al reloj"),
                        (OnClose::Exit, "Salir"),
                    ] {
                        ui.selectable_value(&mut c.on_close, k, n);
                    }
                });
            if ui
                .checkbox(&mut self.startup, "Iniciar con Windows junto al reloj")
                .changed()
            {
                if let Err(e) = shell::startup(Some(self.startup)) {
                    self.startup = !self.startup;
                    self.notice = e.to_string();
                }
            }
            ui.checkbox(&mut c.always_on_top, "Mantener este panel siempre visible");
            ui.add_enabled(
                idle,
                Checkbox::new(
                    &mut c.only_foreground,
                    "Pausar cuando la ventana del juego esté en segundo plano",
                ),
            );
            muted(
                ui,
                "La pausa automática requiere seleccionar una ventana como fuente.",
            );
        });
        if ui.button("Salir de Game Translator").clicked() {
            self.action(Action::Quit, ui.ctx());
        }
    }
    fn data(&mut self, ui: &mut Ui) {
        let dir = config::dir();
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section(ui, "CARPETA LOCAL");
            ui.label(dir.display().to_string());
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copiar ruta").clicked() {
                    ui.ctx().copy_text(dir.display().to_string());
                }
                if ui.button("Abrir carpeta").clicked() {
                    if let Err(e) = std::fs::create_dir_all(&dir)
                        .and_then(|_| std::process::Command::new("explorer.exe").arg(&dir).spawn())
                    {
                        self.notice = e.to_string();
                    }
                }
            });
            for (file, explanation) in FILES {
                ui.separator();
                let size = std::fs::metadata(dir.join(file))
                    .map_or("Sin archivo".into(), |m| format!("{} bytes", m.len()));
                ui.label(format!("{file}    ·    {size}"));
                muted(ui, explanation);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (name, q) in [
                ("Borrar clave", Confirm::Key),
                ("Restablecer opciones", Confirm::Reset),
                ("Borrar todo", Confirm::All),
            ] {
                if ui.button(name).clicked() {
                    self.confirm = Some(q);
                }
            }
        });
    }
}
