//! Opciones del usuario, dónde se guardan y cómo se recuperan las de versiones anteriores.
use serde::{Deserialize, Serialize};
use std::{io, path::PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Region {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Region {
    pub fn valid(self) -> bool {
        self.x.unsigned_abs() <= 65536
            && self.y.unsigned_abs() <= 65536
            && (1..=8192).contains(&self.w)
            && (1..=8192).contains(&self.h)
    }
    pub fn shift(mut self, x: i32, y: i32) -> Self {
        self.x += x;
        self.y += y;
        self
    }
    pub fn intersects(self, b: Self) -> bool {
        self.x < b.x + b.w && self.x + self.w > b.x && self.y < b.y + b.h && self.y + self.h > b.y
    }
    pub fn contains(self, b: Self) -> bool {
        b.x >= self.x
            && b.y >= self.y
            && b.x + b.w <= self.x + self.w
            && b.y + b.h <= self.y + self.h
    }
    pub fn union(self, b: Self) -> Self {
        let x = self.x.min(b.x);
        let y = self.y.min(b.y);
        Self {
            x,
            y,
            w: (self.x + self.w).max(b.x + b.w) - x,
            h: (self.y + self.h).max(b.y + b.h) - y,
        }
    }
}
/// Dónde se dibuja la traducción de una zona.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Placement {
    Below,
    /// Debajo; si ahí taparía otro texto, encima del original.
    Auto,
    Above,
    Over,
    TopCenter,
    BottomCenter,
    LeftList,
    RightList,
}
impl Placement {
    pub const ALL: [Self; 8] = [
        Self::Below,
        Self::Above,
        Self::Auto,
        Self::Over,
        Self::TopCenter,
        Self::BottomCenter,
        Self::LeftList,
        Self::RightList,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Below => "Debajo del texto original",
            Self::Above => "Arriba del texto original",
            Self::Auto => "Debajo, o tapándolo si no cabe",
            Self::Over => "Tapando el texto original",
            Self::TopCenter => "Arriba de la pantalla, centrada",
            Self::BottomCenter => "Abajo de la pantalla, centrada",
            Self::LeftList => "Lista a la izquierda",
            Self::RightList => "Lista a la derecha",
        }
    }
    /// -8 pega la traducción justo bajo la línea original.
    pub fn default_offset(self) -> [i32; 2] {
        if matches!(self, Self::Below | Self::Auto) {
            [0, -8]
        } else if self == Self::Above {
            [0, 4]
        } else {
            [0, 0]
        }
    }
    /// La traducción acompaña a cada línea, en vez de ir a un sitio fijo.
    pub fn follows_text(self) -> bool {
        matches!(self, Self::Below | Self::Auto | Self::Above | Self::Over)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Weight {
    Normal,
    Semi,
    Bold,
    Black,
}
impl Weight {
    pub const ALL: [Self; 4] = [Self::Normal, Self::Semi, Self::Bold, Self::Black];
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Semi => "Seminegrita",
            Self::Bold => "Negrita",
            Self::Black => "Extra negrita",
        }
    }
    /// GDI solo agrupa normal y negrita en «Segoe UI»; las demás son familias aparte.
    pub fn font(self) -> (&'static str, i32) {
        match self {
            Self::Normal => ("Segoe UI", 400),
            Self::Semi => ("Segoe UI Semibold", 600),
            Self::Bold => ("Segoe UI", 700),
            Self::Black => ("Segoe UI Black", 900),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    Auto,
    Left,
    Center,
    Right,
}
impl Align {
    pub const ALL: [Self; 4] = [Self::Auto, Self::Left, Self::Center, Self::Right];
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Según la posición",
            Self::Left => "A la izquierda",
            Self::Center => "Al centro",
            Self::Right => "A la derecha",
        }
    }
}
/// Aspecto de las letras de una zona, aparte de su tamaño y color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub weight: Weight,
    pub italic: bool,
    pub align: Align,
    pub outline: i32,
    pub outline_color: [u8; 3],
    /// Distancia de la sombra, en píxeles. 0 la quita.
    pub shadow: i32,
    /// Opacidad del fondo, en porcentaje. 0 lo quita.
    pub backdrop: i32,
    pub backdrop_color: [u8; 3],
}
impl Default for Look {
    fn default() -> Self {
        Self {
            weight: Weight::Semi,
            italic: false,
            align: Align::Auto,
            outline: 1,
            outline_color: [0; 3],
            shadow: 0,
            backdrop: 0,
            backdrop_color: [0; 3],
        }
    }
}
impl Look {
    pub const OUTLINE: i32 = 5;
    pub const SHADOW: i32 = 8;
    /// Margen antes y después del texto para que quepan contorno, sombra y fondo.
    pub fn margins(&self) -> (i32, i32) {
        let lead = self.outline + if self.backdrop > 0 { 4 } else { 0 };
        (lead, lead + self.shadow)
    }
    fn repair(&mut self) {
        self.outline = self.outline.clamp(0, Self::OUTLINE);
        self.shadow = self.shadow.clamp(0, Self::SHADOW);
        self.backdrop = self.backdrop.clamp(0, 100);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorFilter {
    Any,
    White,
    WhiteGold,
}
impl ColorFilter {
    pub const ALL: [Self; 3] = [Self::Any, Self::White, Self::WhiteGold];
    pub fn label(self) -> &'static str {
        match self {
            Self::Any => "Cualquier color",
            Self::White => "Solo texto blanco",
            Self::WhiteGold => "Texto blanco o dorado",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Zone {
    pub id: u32,
    pub name: String,
    pub enabled: bool,
    pub placement: Placement,
    pub offset: [i32; 2],
    pub size: i32,
    pub color: [u8; 3],
    pub look: Look,
    /// En pantalla completa, limita la letra al tamaño del texto del juego.
    pub fit: bool,
    pub filter: ColorFilter,
    pub interval_ms: u32,
    /// Exige dos lecturas iguales antes de traducir: gasta menos cuota de DeepL.
    pub wait_stable: bool,
    /// Aísla el texto claro antes de leer, salvo con fondos claros.
    pub clean: bool,
    /// Une las líneas de una misma frase antes de traducir.
    pub merge: bool,
    /// Coordenadas absolutas (fuente: pantalla completa).
    pub screen: Option<Region>,
    /// Coordenadas relativas a la ventana del juego (fuente: ventana).
    pub window: Option<Region>,
}
impl Default for Zone {
    fn default() -> Self {
        Self {
            id: 0,
            name: "Zona".into(),
            enabled: true,
            placement: Placement::Below,
            offset: Placement::Below.default_offset(),
            size: 14,
            color: [255, 255, 255],
            look: Look::default(),
            fit: true,
            filter: ColorFilter::Any,
            interval_ms: 300,
            wait_stable: true,
            clean: true,
            merge: false,
            screen: None,
            window: None,
        }
    }
}
impl Zone {
    pub fn narration() -> Self {
        Self {
            name: "Narración".into(),
            placement: Placement::TopCenter,
            offset: [0, 0],
            size: 21,
            filter: ColorFilter::WhiteGold,
            wait_stable: false,
            ..Self::default()
        }
    }
    pub fn decisions() -> Self {
        Self {
            name: "Decisiones".into(),
            placement: Placement::LeftList,
            offset: [0, 0],
            size: 18,
            ..Self::default()
        }
    }
    pub fn missions() -> Self {
        Self {
            name: "Misiones".into(),
            filter: ColorFilter::White,
            ..Self::default()
        }
    }
    pub fn full_screen() -> Self {
        Self {
            id: FULL_ID,
            name: "Toda la pantalla".into(),
            placement: Placement::Below,
            offset: [0, 0],
            size: 13,
            color: [255, 224, 112],
            filter: ColorFilter::Any,
            interval_ms: 400,
            merge: false,
            ..Self::default()
        }
    }
    /// Valores de fábrica que corresponden a esta zona.
    pub fn factory(&self) -> Self {
        match self.name.as_str() {
            _ if self.id == FULL_ID => Self::full_screen(),
            "Narración" => Self::narration(),
            "Decisiones" => Self::decisions(),
            "Misiones" => Self::missions(),
            _ => Self::default(),
        }
    }
    pub fn region(&self, windowed: bool) -> Option<Region> {
        if windowed {
            self.window
        } else {
            self.screen
        }
    }
    pub fn set_region(&mut self, windowed: bool, r: Option<Region>) {
        if windowed {
            self.window = r
        } else {
            self.screen = r
        }
    }
}

/// Ventana del juego. Se reconoce entre sesiones por título o, si cambió, por clase.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowRef {
    pub title: String,
    pub class: String,
}

/// Identificador reservado para el modo de pantalla completa.
pub const FULL_ID: u32 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Zones,
    Full,
}

/// Todo lo que depende del juego.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub mode: Mode,
    pub window: Option<WindowRef>,
    pub zones: Vec<Zone>,
    pub full: Zone,
    /// En pantalla completa, el texto dentro de una zona marcada usa el estilo de esa zona.
    pub zone_styles: bool,
    pub exclude_screen: Vec<Region>,
    pub exclude_window: Vec<Region>,
    pub exclusions_active: bool,
    pub excluded_colors: [bool; 6],
    pub source_lang: String,
    pub ignored: String,
}
impl Default for Profile {
    fn default() -> Self {
        let mut zones = vec![Zone::narration(), Zone::decisions(), Zone::missions()];
        for (i, z) in zones.iter_mut().enumerate() {
            z.id = i as u32 + 1;
        }
        Self {
            name: "ArcheAge Chronicles".into(),
            mode: Mode::Zones,
            window: None,
            zones,
            full: Zone::full_screen(),
            zone_styles: false,
            exclude_screen: Vec::new(),
            exclude_window: Vec::new(),
            exclusions_active: true,
            excluded_colors: [false; 6],
            source_lang: "en-US".into(),
            ignored: String::new(),
        }
    }
}
impl Profile {
    pub fn windowed(&self) -> bool {
        self.window.is_some()
    }
    pub fn active_masks(&self) -> &[Region] {
        if self.exclusions_active {
            self.excluded()
        } else {
            &[]
        }
    }
    pub fn excluded(&self) -> &Vec<Region> {
        if self.windowed() {
            &self.exclude_window
        } else {
            &self.exclude_screen
        }
    }
    pub fn excluded_mut(&mut self) -> &mut Vec<Region> {
        if self.windowed() {
            &mut self.exclude_window
        } else {
            &mut self.exclude_screen
        }
    }
    pub fn add_zone(&mut self, mut z: Zone) -> u32 {
        z.id = self.zones.iter().map(|z| z.id).max().unwrap_or(0) + 1;
        z.name = unique(&z.name, |n| self.zones.iter().any(|o| o.name == n));
        let id = z.id;
        self.zones.push(z);
        id
    }
    pub fn zone_mut(&mut self, id: u32) -> Option<&mut Zone> {
        if id == FULL_ID {
            Some(&mut self.full)
        } else {
            self.zones.iter_mut().find(|z| z.id == id)
        }
    }
    /// Hay algo que leer con el modo y la fuente actuales.
    pub fn ready(&self) -> bool {
        self.mode == Mode::Full
            || self
                .zones
                .iter()
                .any(|z| z.enabled && z.region(self.windowed()).is_some())
    }
}

pub fn unique(base: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_owned();
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|n| !taken(n))
        .unwrap()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnClose {
    Ask,
    Tray,
    Exit,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub profiles: Vec<Profile>,
    pub active: usize,
    pub target_lang: String,
    /// Tamaño general de las traducciones, en porcentaje sobre el de cada zona.
    pub scale: i32,
    /// Hasta la 0.12.0 eran comunes a todas las zonas. Solo se leen para copiarlos a cada una.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outline: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backdrop: Option<i32>,
    pub only_foreground: bool,
    pub always_on_top: bool,
    /// La traducción sale en capturas y videos. Solo si se lee la ventana del juego:
    /// al leer la pantalla, el programa se leería a sí mismo.
    pub capturable: bool,
    pub on_close: OnClose,
    pub hotkey_toggle: String,
    pub hotkey_hide: String,
    pub hotkey_open: String,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            profiles: vec![Profile::default()],
            active: 0,
            target_lang: "ES".into(),
            scale: 100,
            outline: None,
            backdrop: None,
            only_foreground: true,
            always_on_top: false,
            capturable: false,
            on_close: OnClose::Ask,
            hotkey_toggle: "Ctrl + Alt + T".into(),
            hotkey_hide: "Ctrl + Alt + H".into(),
            hotkey_open: "Ctrl + Alt + G".into(),
        }
    }
}
impl Config {
    pub fn profile(&self) -> &Profile {
        &self.profiles[self.active]
    }
    pub fn shows_in_captures(&self) -> bool {
        self.capturable && self.profile().windowed()
    }
    pub fn profile_mut(&mut self) -> &mut Profile {
        &mut self.profiles[self.active]
    }
    /// Corrige valores imposibles si alguien editó el archivo a mano.
    fn repair(&mut self) {
        if self.profiles.is_empty() {
            self.profiles.push(Profile::default());
        }
        self.active = self.active.min(self.profiles.len() - 1);
        self.scale = self.scale.clamp(50, 200);
        let (outline, backdrop) = (self.outline.take(), self.backdrop.take());
        for p in &mut self.profiles {
            p.full.id = FULL_ID;
            // Hasta la 0.12.0 el programa decidía cuándo tapar; ahora lo elige la persona.
            if !p.full.placement.follows_text() || p.full.placement == Placement::Auto {
                p.full.placement = Placement::Below;
            }
            for (idx, z) in p.zones.iter_mut().enumerate() {
                z.id = idx as u32 + 1;
            }
            for list in [&mut p.exclude_screen, &mut p.exclude_window] {
                list.retain(|r| r.valid());
            }
            for z in p.zones.iter_mut().chain(Some(&mut p.full)) {
                z.screen = z.screen.filter(|r| r.valid());
                z.window = z.window.filter(|r| r.valid());
                z.offset = z.offset.map(|x| x.clamp(-32000, 32000));
                z.look.outline = outline.unwrap_or(z.look.outline);
                z.look.backdrop = backdrop.unwrap_or(z.look.backdrop);
                z.look.repair();
                z.size = z.size.clamp(SIZE.0, SIZE.1);
                z.interval_ms = z.interval_ms.clamp(200, 5000);
            }
        }
    }
}
pub const SIZE: (i32, i32) = (8, 60);

pub const LANGS: [(&str, &str); 16] = [
    ("ES", "Español (España)"),
    ("ES-419", "Español (Latinoamérica)"),
    ("PT-BR", "Portugués (Brasil)"),
    ("PT-PT", "Portugués (Portugal)"),
    ("EN-US", "Inglés"),
    ("FR", "Francés"),
    ("DE", "Alemán"),
    ("IT", "Italiano"),
    ("NL", "Neerlandés"),
    ("PL", "Polaco"),
    ("RU", "Ruso"),
    ("UK", "Ucraniano"),
    ("TR", "Turco"),
    ("JA", "Japonés"),
    ("KO", "Coreano"),
    ("ZH-HANS", "Chino simplificado"),
];

// ---------------------------------------------------------------- disco

pub const CONFIG_FILE: &str = "config.json";
pub const KEY_FILE: &str = "deepl.dpapi";
/// Todo lo que el programa ha escrito alguna vez, con su explicación.
pub const FILES: [(&str, &str); 6] = [
    (
        KEY_FILE,
        "Tu clave de DeepL, cifrada por Windows. Solo la abre tu usuario en este equipo.",
    ),
    (
        CONFIG_FILE,
        "Zonas, posiciones, idiomas y el resto de opciones.",
    ),
    (
        "config.dañado.json",
        "Copia de unas opciones que no se pudieron leer.",
    ),
    (
        "offsets.json",
        "Posiciones de la versión 0.10. Ya están copiadas en config.json.",
    ),
    (
        "regions-v08.json",
        "Zonas de pantalla de la versión 0.10. Ya están copiadas en config.json.",
    ),
    (
        "window-regions.json",
        "Zonas de ventana de la versión 0.10. Ya están copiadas en config.json.",
    ),
];

pub fn dir() -> PathBuf {
    // GT_DATA_DIR permite probar el programa sin tocar los datos reales.
    if let Some(d) = std::env::var_os("GT_DATA_DIR") {
        return PathBuf::from(d);
    }
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("GameTranslator")
}

pub fn write_atomic(name: &str, data: &[u8]) -> io::Result<()> {
    let d = dir();
    std::fs::create_dir_all(&d)?;
    let tmp = d.join(format!("{name}.tmp"));
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, d.join(name))
}

pub fn save(cfg: &Config) -> io::Result<()> {
    write_atomic(CONFIG_FILE, &serde_json::to_vec_pretty(cfg)?)
}

/// Devuelve las opciones y, si hubo algo que contar al usuario, un aviso.
pub fn load() -> (Config, Option<String>) {
    let path = dir().join(CONFIG_FILE);
    match std::fs::read(&path) {
        Ok(bytes) => match serde_json::from_slice::<Config>(&bytes) {
            Ok(mut c) => {
                c.repair();
                (c, None)
            }
            Err(_) => {
                let _ = std::fs::rename(&path, dir().join("config.dañado.json"));
                (
                    Config::default(),
                    Some(
                        "No se pudieron leer las opciones guardadas. Se usan las de fábrica."
                            .into(),
                    ),
                )
            }
        },
        Err(_) => migrate(),
    }
}

/// Recupera zonas y posiciones de la 0.10. No toca los archivos antiguos.
fn migrate() -> (Config, Option<String>) {
    fn read<T: serde::de::DeserializeOwned>(name: &str) -> Option<T> {
        serde_json::from_slice(&std::fs::read(dir().join(name)).ok()?).ok()
    }
    let mut cfg = Config::default();
    let screen: Option<[Option<Region>; 3]> = read("regions-v08.json");
    let window: Option<[Option<Region>; 3]> = read("window-regions.json");
    let offsets: Option<[[i32; 2]; 3]> = read("offsets.json");
    let found = screen.is_some() || window.is_some();
    let zones = &mut cfg.profile_mut().zones;
    for (i, z) in zones.iter_mut().enumerate() {
        z.screen = screen.and_then(|r| r[i]);
        z.window = window.and_then(|r| r[i]);
        if let Some(o) = offsets {
            z.offset = o[i];
        }
    }
    // -5 era el valor de fábrica anterior, no una elección del usuario.
    if zones[2].offset == [0, -5] {
        zones[2].offset = Placement::Below.default_offset();
    }
    cfg.repair();
    (
        cfg,
        found.then(|| "Se recuperaron tus zonas de la versión anterior.".into()),
    )
}

/// Borra solo los archivos conocidos; la carpeta, únicamente si queda vacía.
pub fn delete_all() -> io::Result<()> {
    for (name, _) in FILES {
        match std::fs::remove_file(dir().join(name)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    let _ = std::fs::remove_dir(dir());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Una sola prueba: todas comparten la variable de entorno GT_DATA_DIR.
    #[test]
    fn storage_roundtrip() {
        let d = std::env::temp_dir().join(format!("gt-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::env::set_var("GT_DATA_DIR", &d);

        // Instalación limpia: misiones en -8.
        let (c, note) = load();
        assert_eq!(c.profile().zones[2].offset, [0, -8]);
        assert!(note.is_none());

        // Migración: conserva lo elegido, actualiza el -5 de fábrica.
        std::fs::write(
            d.join("regions-v08.json"),
            r#"[null,null,{"x":1,"y":2,"w":30,"h":40}]"#,
        )
        .unwrap();
        std::fs::write(d.join("offsets.json"), "[[3,4],[0,0],[0,-5]]").unwrap();
        let (c, note) = load();
        assert!(note.is_some());
        assert_eq!(c.profile().zones[0].offset, [3, 4]);
        assert_eq!(c.profile().zones[2].offset, [0, -8]);
        assert_eq!(
            c.profile().zones[2].screen,
            Some(Region {
                x: 1,
                y: 2,
                w: 30,
                h: 40
            })
        );
        std::fs::write(d.join("offsets.json"), "[[0,0],[0,0],[0,-12]]").unwrap();
        assert_eq!(load().0.profile().zones[2].offset, [0, -12]);

        // Guardar y volver a leer; campos ausentes toman el valor de fábrica.
        save(&c).unwrap();
        assert_eq!(load().0, c);
        std::fs::write(d.join(CONFIG_FILE), r#"{"target_lang":"FR"}"#).unwrap();
        let c = load().0;
        assert_eq!((c.target_lang.as_str(), c.profile().zones.len()), ("FR", 3));

        // El contorno y el fondo comunes de la 0.12.0 pasan a cada zona, una sola vez.
        std::fs::write(d.join(CONFIG_FILE), r#"{"outline":3,"backdrop":40}"#).unwrap();
        let mut c = load().0;
        assert!(c.profile().zones.iter().all(|z| (z.look.outline, z.look.backdrop) == (3, 40)));
        c.profile_mut().zones[1].look.outline = 0;
        c.profile_mut().zones[1].look.weight = Weight::Black;
        save(&c).unwrap();
        assert_eq!(load().0, c);

        // Archivo dañado: se aparta y se avisa.
        std::fs::write(d.join(CONFIG_FILE), "{{{").unwrap();
        assert!(load().1.is_some());
        assert!(d.join("config.dañado.json").exists());

        // La clave va cifrada y se recupera.
        crate::translate::save_key("secreta:fx").unwrap();
        assert!(!std::fs::read(d.join(KEY_FILE))
            .unwrap()
            .windows(7)
            .any(|w| w == b"secreta"));
        assert_eq!(crate::translate::load_key().unwrap(), "secreta:fx");

        // Borrar todo respeta archivos ajenos.
        std::fs::write(d.join("ajeno.txt"), "x").unwrap();
        delete_all().unwrap();
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn zones_get_unique_names_and_ids() {
        let mut p = Profile::default();
        let id = p.add_zone(Zone::missions());
        assert_eq!(id, 4);
        assert_eq!(p.zones[3].name, "Misiones 2");
    }
}
