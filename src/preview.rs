//! Prueba de interfaz sin ventanas, sin registrar atajos y sin leer datos locales.
use super::*;
use egui::*;
fn app(ctx: &Context) -> App {
    let mut cfg = Config::default();
    for (z, (x, y, w, h)) in cfg.profile_mut().zones.iter_mut().zip([
        (260, 850, 1420, 210),
        (1280, 400, 620, 400),
        (110, 130, 480, 450),
    ]) {
        z.screen = Some(Region { x, y, w, h });
    }
    let (tx, events) = mpsc::channel();
    App {
        saved: cfg.clone(),
        cfg,
        dirty: None,
        shell: shell::Shell::test_stub(ctx.clone()),
        session: None,
        scene: Scene::default(),
        hidden: false,
        overlay: overlay::Overlay::test_stub(),
        windows: vec![],
        languages: ["en-US", "es-ES"].map(|t| (t.to_string(), t.to_string())).to_vec(),
        ocr_job: None,
        ocr_note: String::new(),
        sample: None,
        key: "simulada".into(),
        draft: "simulada".into(),
        notice: String::new(),
        usage: String::new(),
        checking: false,
        page: 0,
        zone: 1,
        confirm: None,
        quit: false,
        selecting: false,
        tray_start: false,
        startup: false,
        tx,
        events,
    }
}
#[test]
fn all_pages_without_window() {
    let ctx = Context::default();
    ui::theme(&ctx);
    let mut app = app(&ctx);
    for size in [vec2(780., 570.), vec2(960., 710.)] {
        for page in 0..7 {
            app.page = page;
            let output = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |c| app.view(c),
            );
            assert!(output.shapes.len() > 20);
        }
    }
}

// Rasterizador de prueba para inspeccionar el diseño sin capturar el escritorio.
#[test]
#[ignore]
fn export_preview() {
    use eframe::icon_data::IconDataExt;
    let dir = std::env::var("GT_PREVIEW_DIR").unwrap();
    for page in 0..14 {
        let ctx = Context::default();
        ui::theme(&ctx);
        let mut app = app(&ctx);
        app.page = [0, 1, 2, 3, 4, 5, 6, 0, 1, 3, 0, 3, 2, 2][page];
        if page >= 12 {
            app.zone = 3;
            let p = app.cfg.profile_mut();
            let z = &mut p.zones[2];
            (z.size, z.color) = (24, [255, 214, 92]);
            (z.look.weight, z.look.shadow, z.look.outline) = (Weight::Black, 3, 2);
            if page == 13 {
                (p.mode, p.zone_styles) = (Mode::Full, true);
                (p.zones[2].look.backdrop, p.zones[2].look.backdrop_color) = (80, [70, 20, 90]);
            }
        } else if page >= 9 {
            app.cfg.profile_mut().source_lang = "fr-FR".into();
            if page == 11 {
                let progress = Arc::new(ocr::Progress::new());
                progress.stage(ocr::Stage::Installing);
                progress.percent(46);
                let since = Instant::now() - std::time::Duration::from_secs(72);
                app.ocr_job = Some(OcrJob { tag: "fr-FR".into(), since, install: true, progress });
            }
        } else if page >= 7 {
            app.cfg.profile_mut().mode = Mode::Full;
        }
        let (w, h) = (960, 710);
        let output = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32))),
                ..Default::default()
            },
            |c| app.view(c),
        );
        let mut pixels = vec![0; w * h * 4];
        let textures: std::collections::HashMap<_, _> = output
            .textures_delta
            .set
            .iter()
            .map(|(id, delta)| {
                let px = match &delta.image {
                    ImageData::Font(f) => f.srgba_pixels(None).collect::<Vec<_>>(),
                    ImageData::Color(c) => c.pixels.clone(),
                };
                (*id, (delta.image.size(), px))
            })
            .collect();
        for primitive in ctx.tessellate(output.shapes, 1.) {
            let epaint::Primitive::Mesh(m) = primitive.primitive else {
                continue;
            };
            let ([tw, th], texture) = &textures[&m.texture_id];
            let (tw, th) = (*tw, *th);
            for idx in m.indices.as_chunks::<3>().0 {
                let [a, b, c] = [0, 1, 2].map(|i| m.vertices[idx[i] as usize]);
                let rect = Rect::from_two_pos(a.pos, b.pos)
                    .union(Rect::from_two_pos(a.pos, c.pos))
                    .intersect(primitive.clip_rect);
                let cross = |v: Vec2, t: Vec2| v.x * t.y - v.y * t.x;
                let area = cross(b.pos - a.pos, c.pos - a.pos);
                if area.abs() < 0.00001 {
                    continue;
                }
                for y in rect.top().floor() as usize..(rect.bottom().ceil() as usize).min(h) {
                    for x in rect.left().floor() as usize..(rect.right().ceil() as usize).min(w) {
                        let point = pos2(x as f32 + 0.5, y as f32 + 0.5);
                        let u = cross(b.pos - point, c.pos - point) / area;
                        let v = cross(c.pos - point, a.pos - point) / area;
                        let t = 1. - u - v;
                        if u < 0. || v < 0. || t < 0. {
                            continue;
                        }
                        let uv = a.uv.to_vec2() * u + b.uv.to_vec2() * v + c.uv.to_vec2() * t;
                        let texel = texture[((uv.y * th as f32) as usize).min(th - 1) * tw
                            + ((uv.x * tw as f32) as usize).min(tw - 1)]
                        .to_array();
                        let p = (y * w + x) * 4;
                        let color = |i: usize| {
                            (u * a.color[i] as f32 + v * b.color[i] as f32 + t * c.color[i] as f32)
                                * texel[i] as f32
                                / 255.
                        };
                        for k in 0..4 {
                            pixels[p + k] =
                                (color(k) + (1. - color(3) / 255.) * pixels[p + k] as f32) as u8;
                        }
                    }
                }
            }
        }
        let img = IconData {
            width: w as u32,
            height: h as u32,
            rgba: pixels,
        };
        std::fs::write(
            format!("{dir}/panel-{page}.png"),
            img.to_png_bytes().unwrap(),
        )
        .unwrap();
    }
}
