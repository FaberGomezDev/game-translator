//! Integración con Windows. La ventana de eframe sigue siendo la dueña del bucle de mensajes.
use crate::{config::Config, source::wide};
use std::{
    cell::Cell,
    ptr::{null, null_mut},
    sync::mpsc,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK},
    System::{Registry::*, Threading::*},
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
const TRAY: u32 = WM_APP + 341;
const OPEN: u32 = WM_APP + 342;
const PROP: &str = "GameTranslator.011.Root";
pub enum Action {
    Open,
    Toggle,
    Hide,
    Quit,
}
struct State {
    tx: mpsc::Sender<Action>,
    ctx: eframe::egui::Context,
    running: Cell<bool>,
    hidden: Cell<bool>,
    restart: u32,
}
pub struct Shell {
    pub hwnd: HWND,
    state: Box<State>,
    pub rx: mpsc::Receiver<Action>,
    pub tray: bool,
}

pub fn first_instance() -> bool {
    unsafe {
        let lock = CreateMutexW(null(), 0, wide("Local\\GameTranslator.011").as_ptr());
        if lock.is_null() || GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        unsafe extern "system" fn find(h: HWND, _: LPARAM) -> BOOL {
            if !GetPropW(h, wide(PROP).as_ptr()).is_null() {
                PostMessageW(h, OPEN, 0, 0);
                return 0;
            }
            1
        }
        EnumWindows(Some(find), 0);
        CloseHandle(lock);
        false
    }
}
unsafe fn notify(h: HWND, what: u32, running: bool) -> bool {
    let mut data: NOTIFYICONDATAW = std::mem::zeroed();
    data.cbSize = std::mem::size_of_val(&data) as u32;
    data.hWnd = h;
    data.uID = 1;
    data.uFlags = NIF_MESSAGE | NIF_TIP | NIF_ICON;
    data.uCallbackMessage = TRAY;
    data.hIcon = SendMessageW(h, WM_GETICON, ICON_SMALL as usize, 0) as HICON;
    if data.hIcon.is_null() {
        data.hIcon = GetClassLongPtrW(h, GCLP_HICON) as HICON;
    }
    if data.hIcon.is_null() {
        data.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
    }
    let t = wide(if running {
        "Game Translator · Traduciendo"
    } else {
        "Game Translator · Detenido"
    });
    data.szTip[..t.len()].copy_from_slice(&t);
    Shell_NotifyIconW(what, &data) != 0
}
unsafe extern "system" fn callback(
    h: HWND,
    m: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    data: usize,
) -> LRESULT {
    let state = &*(data as *const State);
    if m == state.restart && m != 0 {
        notify(h, NIM_ADD, state.running.get());
        return 0;
    }
    let action = match m {
        OPEN => Action::Open,
        WM_HOTKEY => match w {
            101 => Action::Toggle,
            102 => Action::Hide,
            103 => Action::Open,
            _ => return DefSubclassProc(h, m, w, l),
        },
        TRAY => match l as u32 {
            WM_LBUTTONDBLCLK => Action::Open,
            WM_RBUTTONUP => {
                let menu = CreatePopupMenu();
                let entries = [
                    "Abrir",
                    if state.running.get() {
                        "Detener"
                    } else {
                        "Iniciar"
                    },
                    if state.hidden.get() {
                        "Mostrar traducciones"
                    } else {
                        "Ocultar traducciones"
                    },
                    "Salir",
                ];
                for (i, title) in entries.iter().enumerate() {
                    AppendMenuW(menu, MF_STRING, i + 1, wide(title).as_ptr());
                }
                let mut p: POINT = std::mem::zeroed();
                GetCursorPos(&mut p);
                SetForegroundWindow(h);
                let choice = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_RIGHTBUTTON,
                    p.x,
                    p.y,
                    0,
                    h,
                    null(),
                );
                DestroyMenu(menu);
                PostMessageW(h, WM_NULL, 0, 0);
                match choice {
                    1 => Action::Open,
                    2 => Action::Toggle,
                    3 => Action::Hide,
                    4 => Action::Quit,
                    _ => return 0,
                }
            }
            _ => return 0,
        },
        _ => return DefSubclassProc(h, m, w, l),
    };
    if matches!(action, Action::Open) {
        restore(h);
    }
    let _ = state.tx.send(action);
    state.ctx.request_repaint();
    0
}
/// Esconde o muestra la ventana sin dormirla. Una ventana oculta con SW_HIDE deja de recibir
/// avisos de dibujo, y con ellos se detendrían los atajos y las traducciones: aquí sigue
/// activa para Windows, pero no se ve ni ocupa sitio en la barra de tareas.
unsafe fn cloak(h: HWND, yes: bool) {
    let value = yes as BOOL;
    let style = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
    if yes == (style & WS_EX_TOOLWINDOW != 0) {
        return;
    }
    ShowWindow(h, SW_HIDE);
    let style = if yes { style | WS_EX_TOOLWINDOW } else { style & !WS_EX_TOOLWINDOW };
    SetWindowLongPtrW(h, GWL_EXSTYLE, style as isize);
    DwmSetWindowAttribute(h, DWMWA_CLOAK as u32, (&value as *const BOOL).cast(), 4);
    ShowWindow(h, SW_SHOWNOACTIVATE);
}
pub fn restore(h: HWND) {
    unsafe {
        cloak(h, false);
        ShowWindow(h, SW_RESTORE);
        SetForegroundWindow(h);
    }
}
fn parse(s: &str) -> Option<(u32, u32)> {
    let mut mods = MOD_NOREPEAT;
    let mut vk = None;
    for part in s.split('+').map(|s| s.trim().to_ascii_uppercase()) {
        match part.as_str() {
            "CTRL" => mods |= MOD_CONTROL,
            "ALT" => mods |= MOD_ALT,
            "SHIFT" => mods |= MOD_SHIFT,
            "WIN" => mods |= MOD_WIN,
            k if vk.is_none() && k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() => {
                vk = Some(k.as_bytes()[0] as u32)
            }
            k if vk.is_none() && k.starts_with('F') => {
                vk = Some(
                    VK_F1 as u32
                        + k[1..]
                            .parse::<u32>()
                            .ok()
                            .filter(|n| (1..=24).contains(n))?
                        - 1,
                )
            }
            _ => return None,
        }
    }
    let key = vk?;
    (mods != MOD_NOREPEAT || key >= VK_F1 as u32).then_some((mods, key))
}
impl Shell {
    pub fn new(hwnd: HWND, ctx: eframe::egui::Context) -> Self {
        unsafe {
            let (tx, rx) = mpsc::channel();
            let state = Box::new(State {
                ctx,
                tx,
                running: Cell::new(false),
                hidden: Cell::new(false),
                restart: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            });
            let ok =
                SetWindowSubclass(hwnd, Some(callback), 1, (&*state as *const State) as usize) != 0;
            SetPropW(hwnd, wide(PROP).as_ptr(), hwnd);
            let tray = ok && notify(hwnd, NIM_ADD, false);
            Self {
                hwnd,
                state,
                rx,
                tray,
            }
        }
    }
    pub fn update(&self, running: bool, hidden: bool) {
        self.state.hidden.set(hidden);
        if self.state.running.replace(running) != running {
            unsafe {
                notify(self.hwnd, NIM_MODIFY, running);
            }
        }
    }
    pub fn keys(&self, c: &Config) -> String {
        let mut errors = vec![];
        unsafe {
            for id in 101..=103 {
                UnregisterHotKey(self.hwnd, id);
            }
            for (i, s) in [&c.hotkey_toggle, &c.hotkey_hide, &c.hotkey_open]
                .iter()
                .enumerate()
            {
                if s.trim().is_empty() {
                    continue;
                }
                match parse(s) {
                    Some((mods, key)) => {
                        if RegisterHotKey(self.hwnd, i as i32 + 101, mods, key) == 0 {
                            errors.push(format!("Atajo ocupado: {s}"));
                        }
                    }
                    None => errors.push(format!("Atajo no válido: {s}")),
                }
            }
        }
        errors.join(" · ")
    }
    pub fn hide(&self) {
        unsafe {
            cloak(self.hwnd, true);
        }
    }
}
impl Drop for Shell {
    fn drop(&mut self) {
        if self.hwnd.is_null() {
            return;
        }
        unsafe {
            RemoveWindowSubclass(self.hwnd, Some(callback), 1);
            RemovePropW(self.hwnd, wide(PROP).as_ptr());
            for id in 101..=103 {
                UnregisterHotKey(self.hwnd, id);
            }
            notify(self.hwnd, NIM_DELETE, false);
        }
    }
}

pub fn startup(change: Option<bool>) -> std::io::Result<bool> {
    unsafe {
        let mut k = null_mut();
        let sub = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
        let access = if change.is_some() {
            KEY_SET_VALUE
        } else {
            KEY_QUERY_VALUE
        };
        let status = RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, access, &mut k);
        if status != 0 {
            return Err(std::io::Error::from_raw_os_error(status as i32));
        }
        let name = wide("GameTranslator011");
        let result = match change {
            Some(true) => {
                let path = wide(&format!(
                    "\"{}\" --tray",
                    std::env::current_exe()?.display()
                ));
                RegSetValueExW(
                    k,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    path.as_ptr().cast(),
                    (path.len() * 2) as u32,
                )
            }
            Some(false) => RegDeleteValueW(k, name.as_ptr()),
            None => RegQueryValueExW(k, name.as_ptr(), null(), null_mut(), null_mut(), null_mut()),
        };
        RegCloseKey(k);
        match result {
            0 => Ok(change.unwrap_or(true)),
            ERROR_FILE_NOT_FOUND => Ok(false),
            _ => Err(std::io::Error::from_raw_os_error(result as i32)),
        }
    }
}

#[cfg(test)]
impl Shell {
    pub fn test_stub(ctx: eframe::egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            hwnd: null_mut(),
            rx,
            tray: false,
            state: Box::new(State {
                tx,
                ctx,
                running: Cell::new(false),
                hidden: Cell::new(false),
                restart: 0,
            }),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hotkeys() {
        assert!(parse("Ctrl + Alt + T").is_some());
        assert!(parse("F7").is_some());
        assert!(parse("S").is_none());
        assert!(parse("Alt + A + B").is_none());
    }
}
