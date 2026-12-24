//! Lector de texto de Windows: qué idiomas hay, cómo instalar los que faltan y si funcionan.
use crate::{
    capture::{self, Dib},
    config::{ColorFilter, Region},
};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    Storage::FileSystem::{ReadFile, FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND},
    System::{Pipes::*, SystemInformation::GetSystemDirectoryW, Threading::*},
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

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage {
    Permission,
    Installing,
    Verifying,
}
/// Avance de la instalación, compartido entre el hilo que espera a Windows y la interfaz.
pub struct Progress {
    state: Mutex<(Stage, Option<u8>, Instant)>,
    stop: AtomicBool,
}
impl Progress {
    pub fn new() -> Self {
        Self { state: Mutex::new((Stage::Permission, None, Instant::now())), stop: AtomicBool::new(false) }
    }
    /// Etapa, porcentaje informado por Windows (si lo hay) y tiempo sin novedades.
    pub fn get(&self) -> (Stage, Option<u8>, Duration) {
        let s = self.state.lock().unwrap();
        (s.0, s.1, s.2.elapsed())
    }
    pub fn stage(&self, stage: Stage) {
        let mut s = self.state.lock().unwrap();
        (s.0, s.2) = (stage, Instant::now());
    }
    pub fn percent(&self, value: u8) {
        let mut s = self.state.lock().unwrap();
        // Cada mensaje es una novedad, pero la barra nunca retrocede.
        (s.1, s.2) = (Some(value.min(100).max(s.1.unwrap_or(0))), Instant::now());
    }
    /// Deja de esperar. Windows sigue por su cuenta: no se interrumpe a medias.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Canal local por el que el instalador con permisos envía el porcentaje, un byte por cambio.
struct Pipe(HANDLE, String);
impl Pipe {
    fn new() -> Option<Self> {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_nanos();
        let name = format!("GameTranslator-{}-{stamp}", std::process::id());
        let path = wide(&format!("\\\\.\\pipe\\{name}"));
        let h = unsafe {
            CreateNamedPipeW(
                path.as_ptr(),
                PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                0,
                256,
                0,
                std::ptr::null(),
            )
        };
        (h != INVALID_HANDLE_VALUE).then_some(Self(h, name))
    }
    /// Último porcentaje recibido, sin bloquear.
    fn last(&self) -> Option<u8> {
        let (mut ready, mut buf, mut n) = (0, [0u8; 256], 0);
        unsafe {
            if PeekNamedPipe(self.0, std::ptr::null_mut(), 0, std::ptr::null_mut(), &mut ready, std::ptr::null_mut()) == 0 || ready == 0 {
                return None;
            }
            ReadFile(self.0, buf.as_mut_ptr(), ready.min(256), &mut n, std::ptr::null_mut());
        }
        buf[..n as usize].last().copied()
    }
}
impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Orden para PowerShell. `add` prepara `$ps`; el resto envía el avance y devuelve el código.
/// Si el canal falla, la instalación continúa sin porcentaje.
fn script(add: &str, pipe: &str) -> String {
    format!(
        "$c = $null; try {{ $c = New-Object IO.Pipes.NamedPipeClientStream('.', '{pipe}', 'Out'); $c.Connect(3000) }} catch {{ $c = $null }}; \
         $ps = [PowerShell]::Create(); {add}; \
         try {{ $h = $ps.BeginInvoke(); $old = -1; $p = $ps.Streams.Progress; \
         do {{ $end = $h.AsyncWaitHandle.WaitOne(300); \
         if ($p.Count) {{ $n = $p[$p.Count - 1].PercentComplete; \
         if ($n -ge 0 -and $n -ne $old) {{ $old = $n; if ($c) {{ try {{ $c.WriteByte([byte][Math]::Min($n, 100)); $c.Flush() }} catch {{ $c = $null }} }} }} }} \
         }} until ($end); \
         $r = $ps.EndInvoke($h); \
         if ($ps.Streams.Error.Count) {{ throw $ps.Streams.Error[0].Exception }}; \
         if ($r.Count -and $r[0].RestartNeeded) {{ exit 3010 }}; exit 0 }} \
         catch {{ $e = $_.Exception; while ($e.InnerException) {{ $e = $e.InnerException }}; exit $e.HResult }}"
    )
}

/// Ejecuta PowerShell oculto y sigue su avance. `None` si la persona dejó de esperar.
fn run(verb: &str, add: &str, progress: &Progress) -> Result<Option<u32>, String> {
    let pipe = Pipe::new();
    let mut buf = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), 260) } as usize;
    let exe = wide(&format!("{}\\WindowsPowerShell\\v1.0\\powershell.exe", String::from_utf16_lossy(&buf[..n.min(260)])));
    let args = wide(&format!(
        "-NoProfile -NonInteractive -WindowStyle Hidden -Command \"{}\"",
        script(add, pipe.as_ref().map_or("", |p| &p.1))
    ));
    let verb = wide(verb);
    unsafe {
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
        progress.stage(Stage::Installing);
        let code = loop {
            let wait = WaitForSingleObject(info.hProcess, 250);
            if let Some(v) = pipe.as_ref().and_then(Pipe::last) {
                progress.percent(v);
            }
            if wait != WAIT_TIMEOUT {
                let mut code = 1;
                GetExitCodeProcess(info.hProcess, &mut code);
                break Some(code);
            }
            if progress.stop.load(Ordering::Relaxed) {
                break None;
            }
        };
        CloseHandle(info.hProcess);
        Ok(code)
    }
}

/// Descarga e instala el lector con el instalador de Windows. Windows pide permiso de
/// administrador. Bloquea: hay que llamarlo desde otro hilo.
pub fn install(tag: &str, progress: &Progress) -> Result<(), String> {
    // Solo códigos de la lista propia: nada externo llega a la orden con permisos.
    let tag = PACKS.iter().find(|p| p.0 == tag).ok_or("Ese idioma no se puede instalar desde aquí.")?.0;
    let add = format!(
        "[void]$ps.AddCommand('Add-WindowsCapability').AddParameter('Online').AddParameter('Name', 'Language.OCR~~~{tag}~0.0.1.0')"
    );
    let Some(code) = run("runas", &add, progress)? else {
        return Err("Dejaste de esperar, pero Windows puede seguir instalándolo. Pulsa «Comprobar» en unos minutos.".into());
    };
    match code {
        0 => {}
        3010 => return Err("Instalado. Reinicia Windows para terminar.".into()),
        c => return Err(explain(c)),
    }
    progress.stage(Stage::Verifying);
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
        assert!(install("en-US'; calc; '", &Progress::new()).is_err());
        assert!(explain(0x8007_2EE7).contains("internet"));
    }
    /// PowerShell y canal reales, con una orden simulada: no instala nada ni pide permisos.
    #[test]
    fn follows_progress_and_exit_codes() {
        let demo = |body: &str| format!("[void]$ps.AddScript({{ {body} }})");
        let bar = "Write-Progress -Activity a -PercentComplete";
        thread::scope(|t| {
            t.spawn(|| {
                let p = Progress::new();
                assert_eq!(p.get().1, None);
                let add = demo(&format!("{bar} 35; Start-Sleep 2; {bar} 80; Start-Sleep 2"));
                let seen = Mutex::new(vec![]);
                thread::scope(|t| {
                    let job = t.spawn(|| run("open", &add, &p));
                    while !job.is_finished() {
                        if let (_, Some(v), _) = p.get() {
                            let mut s = seen.lock().unwrap();
                            if s.last() != Some(&v) {
                                s.push(v);
                            }
                        }
                        thread::sleep(Duration::from_millis(50));
                    }
                    assert_eq!(job.join().unwrap(), Ok(Some(0)));
                });
                assert_eq!(*seen.lock().unwrap(), [35, 80]);
                assert_eq!(p.get().0, Stage::Installing);
            });
            t.spawn(|| {
                let add = demo("throw (New-Object Runtime.InteropServices.COMException('x', -2147012889))");
                assert_eq!(run("open", &add, &Progress::new()), Ok(Some(0x8007_2EE7)));
            });
            t.spawn(|| {
                let add = demo("New-Object psobject -Property @{RestartNeeded=$true}");
                assert_eq!(run("open", &add, &Progress::new()), Ok(Some(3010)));
            });
            t.spawn(|| {
                let p = Progress::new();
                p.stop();
                assert_eq!(run("open", &demo("Start-Sleep 3"), &p), Ok(None));
            });
        });
    }
    #[test]
    fn progress_never_goes_back() {
        let p = Progress::new();
        p.percent(60);
        p.percent(20);
        assert_eq!(p.get().1, Some(60));
        p.percent(250);
        assert_eq!(p.get().1, Some(100));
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
