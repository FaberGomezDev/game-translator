//! Lector de texto de Windows: qué idiomas hay, cómo instalar los que faltan y si funcionan.
use crate::{
    capture::{self, Dib},
    config::{ColorFilter, Region},
};
use std::{
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{SystemInformation::GetSystemDirectoryW, Threading::*},
    UI::{Shell::*, WindowsAndMessaging::SW_HIDE},
};

/// Idiomas de lectura que Windows puede instalar: (código, nombre, destino equivalente en DeepL).
pub const PACKS: [(&str, &str, &str); 15] = [
    ("en-US", "Inglés", "EN-US"),
    ("es-ES", "Español (España)", "ES"),
    ("es-MX", "Español (Latinoamérica)", "ES-419"),
    ("pt-BR", "Portugués (Brasil)", "PT-BR"),
    ("pt-PT", "Portugués (Portugal)", "PT-PT"),
    ("fr-FR", "Francés", "FR"),
    ("de-DE", "Alemán", "DE"),
    ("it-IT", "Italiano", "IT"),
    ("nl-NL", "Neerlandés", "NL"),
    ("pl-PL", "Polaco", "PL"),
    ("ru-RU", "Ruso", "RU"),
    ("tr-TR", "Turco", "TR"),
    ("ja-JP", "Japonés", "JA"),
    ("ko-KR", "Coreano", "KO"),
    ("zh-CN", "Chino simplificado", "ZH-HANS"),
];
type Langs = [(String, String)];

fn base(tag: &str) -> String {
    tag.split('-').next().unwrap_or("").to_lowercase()
}

/// Lector instalado que sirve para `tag`: el exacto o una variante del mismo idioma.
pub fn resolve(tag: &str, installed: &Langs) -> Option<String> {
    let exact = installed.iter().find(|l| l.0.eq_ignore_ascii_case(tag));
    let variant = || {
        installed.iter().find(|l| {
            // El chino simplificado y el tradicional no son intercambiables.
            base(&l.0) == base(tag)
                && (base(tag) != "zh" || l.0.to_lowercase().contains("hans") == tag.eq_ignore_ascii_case("zh-CN"))
        })
    };
    exact.or_else(variant).map(|l| l.0.clone())
}

pub fn name<'a>(tag: &'a str, installed: &'a Langs) -> &'a str {
    PACKS
        .iter()
        .find(|p| p.0.eq_ignore_ascii_case(tag))
        .map(|p| p.1)
        .or_else(|| installed.iter().find(|l| l.0 == tag).map(|l| l.1.as_str()))
        .unwrap_or(tag)
}

pub fn installable(tag: &str) -> bool {
    PACKS.iter().any(|p| p.0 == tag)
}

/// Intercambia idioma del juego y destino. `None` si Windows no sabe leer el destino.
pub fn swap(source: &str, target: &str, installed: &Langs) -> Option<(String, String)> {
    let new_source = PACKS.iter().find(|p| p.2 == target)?.0;
    let new_target = PACKS
        .iter()
        .find(|p| p.0.eq_ignore_ascii_case(source))
        .or_else(|| PACKS.iter().find(|p| base(p.0) == base(source)))?
        .2;
    // Si ya hay una variante instalada, no obliga a descargar otra.
    Some((resolve(new_source, installed).unwrap_or(new_source.into()), new_target.into()))
}

pub fn same_language(source: &str, target: &str) -> bool {
    base(source) == base(target)
}

/// Dibuja una frase y la lee: comprueba que el lector funciona, no solo que está instalado.
pub fn validate(tag: &str) -> Result<(), String> {
    let run = || -> capture::Res<bool> {
        let engine = capture::engine(tag)?;
        let (w, h) = (420, 80);
        let mut dib = Dib::new(w, h)?;
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        unsafe {
            let font = CreateFontW(-34, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 4, 0, wide("Segoe UI").as_ptr());
            let old = SelectObject(dib.dc(), font);
            SetBkMode(dib.dc(), TRANSPARENT as i32);
            SetTextColor(dib.dc(), 0x00ff_ffff);
            let text = wide("Demo 2468 Demo");
            TextOutW(dib.dc(), 24, 16, text.as_ptr(), text.len() as i32 - 1);
            SelectObject(dib.dc(), old);
            DeleteObject(font);
        }
        let mut px = dib.bytes().to_vec();
        px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        let input = capture::Input { raw: &px, clean: None, at: Region { x: 0, y: 0, w, h }, filter: ColorFilter::Any };
        Ok(capture::read(&engine, &input, &[], &mut Vec::new())?.iter().any(|l| l.text.replace(' ', "").contains("2468")))
    };
    match run() {
        Ok(true) => Ok(()),
        Ok(false) => Err("El lector está instalado, pero no leyó bien el texto de prueba. Reinicia Windows e inténtalo de nuevo.".into()),
        Err(e) => Err(e.to_string()),
    }
}

fn explain(code: u32) -> String {
    match code {
        0x800F_0954 | 0x800F_0950 => "La descarga está bloqueada por la configuración de Windows Update de este equipo.".into(),
        0x8024_402C | 0x8024_401C | 0x8007_2EE7 | 0x8007_2EFD | 0x8007_2EE2 => "Windows no pudo conectarse para descargarlo. Revisa tu internet.".into(),
        0x8007_0070 => "No hay espacio suficiente en el disco.".into(),
        c => format!("Windows no pudo instalarlo (código 0x{c:08X}). Prueba desde los ajustes de Windows."),
    }
}

/// Descarga e instala el lector con el instalador de Windows. Windows pide permiso de
/// administrador. Bloquea: hay que llamarlo desde otro hilo.
pub fn install(tag: &str) -> Result<(), String> {
    // Solo códigos de la lista propia: nada externo llega a la orden con permisos.
    let tag = PACKS.iter().find(|p| p.0 == tag).ok_or("Ese idioma no se puede instalar desde aquí.")?.0;
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let mut buf = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), 260) } as usize;
    let exe = wide(&format!("{}\\WindowsPowerShell\\v1.0\\powershell.exe", String::from_utf16_lossy(&buf[..n.min(260)])));
    let args = wide(&format!(
        "-NoProfile -NonInteractive -WindowStyle Hidden -Command \"try {{ $r = Add-WindowsCapability -Online -Name 'Language.OCR~~~{tag}~0.0.1.0' -ErrorAction Stop; if ($r.RestartNeeded) {{ exit 3010 }}; exit 0 }} catch {{ exit $_.Exception.HResult }}\""
    ));
    let verb = wide("runas");
    let code = unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb.as_ptr();
        info.lpFile = exe.as_ptr();
        info.lpParameters = args.as_ptr();
        info.nShow = SW_HIDE;
        if ShellExecuteExW(&mut info) == 0 {
            return Err(if GetLastError() == ERROR_CANCELLED {
                "Instalación cancelada. Windows necesita tu permiso para continuar.".into()
            } else {
                "No se pudo abrir el instalador de Windows.".into()
            });
        }
        if info.hProcess.is_null() {
            return Err("No se pudo seguir la instalación. Pulsa «Comprobar» en unos minutos.".into());
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 1;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        code
    };
    match code {
        0 => {}
        3010 => return Err("Instalado. Reinicia Windows para terminar.".into()),
        c => return Err(explain(c)),
    }
    // Windows puede tardar unos segundos en ofrecer el lector nuevo.
    let limit = Instant::now() + Duration::from_secs(12);
    loop {
        if let Some(found) = resolve(tag, &capture::languages()) {
            return validate(&found);
        }
        if Instant::now() > limit {
            return Err("Instalado, pero Windows aún no lo ofrece. Cierra y abre el programa.".into());
        }
        thread::sleep(Duration::from_millis(500));
    }
}

/// Página de idiomas de Windows, por si la instalación directa no es posible.
pub fn open_settings() {
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    unsafe {
        ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), wide("ms-settings:regionlanguage").as_ptr(), std::ptr::null(), std::ptr::null(), 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn have(tags: &[&str]) -> Vec<(String, String)> {
        tags.iter().map(|t| (t.to_string(), t.to_string())).collect()
    }
    #[test]
    fn finds_variants() {
        assert_eq!(resolve("en-US", &have(&["es-ES", "en-GB"])).as_deref(), Some("en-GB"));
        assert_eq!(resolve("es-MX", &have(&["es-ES", "es-MX"])).as_deref(), Some("es-MX"));
        assert_eq!(resolve("fr-FR", &have(&["en-US"])), None);
        assert_eq!(resolve("zh-CN", &have(&["zh-Hant-TW"])), None);
        assert_eq!(resolve("zh-CN", &have(&["zh-Hant-TW", "zh-Hans-CN"])).as_deref(), Some("zh-Hans-CN"));
    }
    #[test]
    fn swaps_both_ways() {
        let i = have(&["en-US", "es-ES", "es-MX"]);
        let there = swap("en-US", "ES", &i).unwrap();
        assert_eq!(there, ("es-ES".into(), "EN-US".into()));
        assert_eq!(swap(&there.0, &there.1, &i).unwrap(), ("en-US".into(), "ES".into()));
        assert_eq!(swap("en-US", "ES-419", &i).unwrap().0, "es-MX");
        // Aprovecha la variante instalada; si no hay ninguna, pide la estándar.
        assert_eq!(swap("en-US", "ES", &have(&["es-MX"])).unwrap().0, "es-MX");
        assert_eq!(swap("en-US", "FR", &i).unwrap().0, "fr-FR");
        assert!(swap("en-US", "UK", &i).is_none());
        assert!(same_language("es-MX", "ES") && !same_language("en-US", "ES"));
    }
    #[test]
    fn packs_match_targets() {
        for p in PACKS {
            assert!(crate::config::LANGS.iter().any(|l| l.0 == p.2), "{}", p.2);
        }
    }
    #[test]
    fn refuses_unknown_language() {
        assert!(install("en-US'; calc; '").is_err());
        assert!(explain(0x8007_2EE7).contains("internet"));
    }
    #[test]
    fn validates_real_readers() {
        let all = capture::languages();
        assert!(!all.is_empty());
        for (tag, _) in all {
            assert_eq!(validate(&tag), Ok(()), "{tag}");
        }
        assert!(validate("xx-XX").is_err());
    }
}
