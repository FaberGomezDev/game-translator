//! DeepL: clave cifrada, memoria de traducciones y peticiones.
use crate::config;
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::Duration,
};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn crypt(data: &[u8], encrypt: bool) -> Res<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut out: CRYPT_INTEGER_BLOB = std::mem::zeroed();
        let (n, m) = (std::ptr::null(), std::ptr::null_mut());
        let ok = if encrypt {
            CryptProtectData(
                &input,
                n,
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                m,
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(bytes)
    }
}
pub fn load_key() -> Res<String> {
    Ok(String::from_utf8(crypt(
        &std::fs::read(config::dir().join(config::KEY_FILE))?,
        false,
    )?)?)
}
pub fn save_key(key: &str) -> Res<()> {
    Ok(config::write_atomic(
        config::KEY_FILE,
        &crypt(key.as_bytes(), true)?,
    )?)
}

// ---------------------------------------------------------------- memoria

/// Cambia cada número por una marca: "Ammo 24 / 120" -> ("Ammo # / #", ["24","120"]).
fn template(s: &str) -> (String, Vec<String>) {
    let (mut t, mut nums, mut in_num) = (String::new(), Vec::<String>::new(), false);
    for c in s.chars() {
        if c.is_ascii_digit() {
            if !in_num {
                t.push('#');
                nums.push(String::new());
            }
            nums.last_mut().unwrap().push(c);
            in_num = true;
        } else {
            t.push(c);
            in_num = false;
        }
    }
    (t, nums)
}

/// Traducciones ya pagadas. Un contador que cambia (munición, vida) no vuelve a gastar cuota.
#[derive(Default)]
pub struct Memory {
    exact: HashMap<String, String>,
    patterns: HashMap<String, String>,
    order: VecDeque<String>,
}
impl Memory {
    pub fn get(&self, s: &str) -> Option<String> {
        if let Some(t) = self.exact.get(s) {
            return Some(t.clone());
        }
        let (t, nums) = template(s);
        if nums.is_empty() {
            return None;
        }
        let mut nums = nums.iter();
        Some(
            self.patterns
                .get(&t)?
                .chars()
                .fold(String::new(), |mut o, c| {
                    if c == '#' {
                        o.push_str(nums.next().map_or("", |n| n))
                    } else {
                        o.push(c)
                    }
                    o
                }),
        )
    }
    pub fn put(&mut self, s: String, t: String) {
        if !self.exact.contains_key(&s) {
            if self.order.len() >= 4000 {
                if let Some(key) = self.order.pop_front() {
                    self.exact.remove(&key);
                    self.patterns.remove(&template(&key).0);
                }
            }
            self.order.push_back(s.clone());
        }
        let ((ks, ns), (kt, nt)) = (template(&s), template(&t));
        if !ns.is_empty() && ns == nt && !s.contains('#') && !t.contains('#') {
            self.patterns.insert(ks, kt);
        }
        self.exact.insert(s, t);
    }
}

// ---------------------------------------------------------------- red

pub struct Job {
    pub texts: Vec<String>,
    pub key: String,
    /// Código DeepL del idioma del juego, p. ej. "EN".
    pub source: String,
    pub target: String,
}
pub type Reply = Result<Vec<(String, String)>, (String, bool)>;
fn host(key: &str) -> String {
    // Solo en compilaciones de prueba: permite usar un DeepL simulado.
    #[cfg(test)]
    if let Ok(u) = std::env::var("GT_DEEPL_URL") {
        return u;
    }
    if key.ends_with(":fx") {
        "https://api-free.deepl.com".into()
    } else {
        "https://api.deepl.com".into()
    }
}
fn client() -> reqwest::Result<reqwest::blocking::Client> {
    let builder = reqwest::blocking::Client::builder();
    #[cfg(test)]
    let builder = builder.no_proxy();
    builder.timeout(Duration::from_secs(8)).build()
}

/// (mensaje para el usuario, ¿tiene sentido reintentar solo?)
fn explain(r: Result<u16, &reqwest::Error>) -> (String, bool) {
    match r {
        Ok(403) | Ok(401) => (
            "DeepL rechazó la clave. Revísala en «Idioma y DeepL».".into(),
            false,
        ),
        Ok(456) => ("Se agotó la cuota de DeepL de este mes.".into(), false),
        Ok(429) => ("DeepL pide ir más despacio. Reintentando…".into(), true),
        Ok(400) => ("DeepL no acepta esta combinación de idiomas.".into(), false),
        Ok(c) => (
            format!("DeepL no está disponible (código {c}). Reintentando…"),
            true,
        ),
        Err(e) if e.is_timeout() => (
            "DeepL tarda demasiado en responder. Reintentando…".into(),
            true,
        ),
        Err(_) => ("No hay conexión con DeepL. Reintentando…".into(), true),
    }
}

fn request(http: &reqwest::blocking::Client, job: &Job) -> Reply {
    let mut done = Vec::new();
    for part in job.texts.chunks(50) {
        let body =
            serde_json::json!({"text": part, "source_lang": job.source, "target_lang": job.target});
        let r = http
            .post(format!("{}/v2/translate", host(&job.key)))
            .header("Authorization", format!("DeepL-Auth-Key {}", job.key))
            .json(&body)
            .send()
            .map_err(|e| explain(Err(&e)))?;
        if !r.status().is_success() {
            return Err(explain(Ok(r.status().as_u16())));
        }
        let v: serde_json::Value = r.json().map_err(|e| explain(Err(&e)))?;
        let items = v["translations"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        if items.len() != part.len()
            || items
                .iter()
                .any(|t| t["text"].as_str().is_none_or(|s| s.trim().is_empty()))
        {
            return Err((
                "DeepL devolvió una respuesta incompleta. Reintentando…".into(),
                true,
            ));
        }
        done.extend(
            part.iter()
                .zip(items)
                .map(|(s, t)| (s.clone(), t["text"].as_str().unwrap_or("").to_owned())),
        );
    }
    Ok(done)
}

/// Una conexión por sesión. La consulta inicial de uso no consume caracteres.
pub fn worker(
    key: String,
    rx: mpsc::Receiver<Job>,
    cancelled: Arc<AtomicBool>,
    out: impl Fn(Reply) -> bool,
) {
    let Ok(http) = client() else {
        out(Err(("No se pudo iniciar la conexión.".into(), false)));
        return;
    };
    let warm = http.clone();
    std::thread::spawn(move || {
        let _ = warm
            .get(format!("{}/v2/usage", host(&key)))
            .header("Authorization", format!("DeepL-Auth-Key {key}"))
            .timeout(Duration::from_millis(1200))
            .send()
            .and_then(|v| v.bytes());
    });
    while let Ok(job) = rx.recv() {
        if cancelled.load(Ordering::Acquire) {
            break;
        }
        if !out(request(&http, &job)) {
            break;
        }
    }
}

/// Caracteres usados y límite del mes.
pub fn usage(key: &str) -> Result<(u64, u64), String> {
    let r = client()
        .and_then(|c| {
            c.get(format!("{}/v2/usage", host(key)))
                .header("Authorization", format!("DeepL-Auth-Key {key}"))
                .send()
        })
        .map_err(|_| "No hay conexión con DeepL.".to_owned())?;
    if !r.status().is_success() {
        return Err(explain(Ok(r.status().as_u16()))
            .0
            .replace(" Reintentando…", ""));
    }
    let v: serde_json::Value = r
        .json()
        .map_err(|_| "DeepL respondió algo inesperado.".to_owned())?;
    Ok((
        v["character_count"].as_u64().unwrap_or(0),
        v["character_limit"].as_u64().unwrap_or(0),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clear_errors_and_limits() {
        for code in [401, 403, 400, 456] {
            assert!(!explain(Ok(code)).1);
        }
        for code in [429, 500, 503] {
            assert!(explain(Ok(code)).1);
        }
        let mut m = Memory::default();
        for i in 0..4001 {
            m.put(format!("message {i}"), "texto".into());
        }
        assert_eq!(m.exact.len(), 4000);
        assert!(m.get("message 0").is_none());
        assert!(m.get("message 1").is_some() && m.get("message 4000").is_some());
    }
    #[test]
    fn numbers_reuse_translation() {
        let mut m = Memory::default();
        m.put("Ammo 24 / 120".into(), "Munición 24 / 120".into());
        assert_eq!(m.get("Ammo 7 / 98").unwrap(), "Munición 7 / 98");
        assert_eq!(m.get("Ammo"), None);
        // Si la traducción altera los números, no se generaliza.
        m.put("Wait 2 hours".into(), "Espera dos horas".into());
        assert_eq!(m.get("Wait 2 hours").unwrap(), "Espera dos horas");
        assert_eq!(m.get("Wait 3 hours"), None);
    }
}
