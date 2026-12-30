use arboard::Clipboard;
use std::sync::Mutex;

// On X11 the clipboard owner must remain alive to serve paste requests.
pub struct ClipboardState(pub Mutex<Option<Clipboard>>);
impl ClipboardState {
    pub fn write(&self, text: &str) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        if wayland() {
            use std::{
                io::Write,
                process::{Command, Stdio},
            };
            if let Ok(mut child) = Command::new("wl-copy").stdin(Stdio::piped()).spawn() {
                let sent = child
                    .stdin
                    .take()
                    .is_some_and(|mut s| s.write_all(text.as_bytes()).is_ok());
                if child.wait().is_ok_and(|s| s.success()) && sent {
                    return Ok(());
                }
            }
        }
        let mut clip = self.0.lock().unwrap();
        if clip.is_none() {
            *clip = Some(Clipboard::new().map_err(|e| e.to_string())?);
        }
        clip.as_mut()
            .unwrap()
            .set_text(text.to_owned())
            .map_err(|e| e.to_string())
    }
}
pub fn wayland() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var("XDG_SESSION_TYPE").is_ok_and(|s| s == "wayland"))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Delivery {
    Inserted,
    Shortcut,
    Copy(&'static str),
}

// Only the shortcut and manual fallback need the clipboard. The field may
// change between recognition and paste, so the final check belongs in paste().
fn finish_delivery(
    route: Delivery,
    copy: impl FnOnce() -> Result<(), String>,
    paste: impl FnOnce() -> bool,
) -> Result<Option<&'static str>, String> {
    match route {
        Delivery::Inserted => Ok(None),
        Delivery::Copy(note) => {
            copy()?;
            Ok(Some(note))
        }
        Delivery::Shortcut => {
            copy()?;
            Ok((!paste()).then_some("Вставка недоступна. Текст скопирован"))
        }
    }
}

pub fn deliver(
    clipboard: &ClipboardState,
    target: Option<&Target>,
    enabled: bool,
    text: &str,
) -> Result<Option<&'static str>, String> {
    let route = if !enabled || wayland() {
        Delivery::Copy("Текст скопирован")
    } else if !access() {
        Delivery::Copy("Скопировано. Разреши вставку в настройках Sona")
    } else if let Some(target) = target {
        insert(target, text)
    } else {
        Delivery::Copy("Нет активного поля. Текст скопирован")
    };
    finish_delivery(
        route,
        || clipboard.write(text),
        || target.is_some_and(paste_into),
    )
}

#[cfg(not(target_os = "macos"))]
pub type Target = usize;
#[cfg(not(target_os = "macos"))]
fn insert(_: &Target, _: &str) -> Delivery {
    Delivery::Shortcut
}
#[cfg(not(target_os = "macos"))]
fn paste_into(t: &Target) -> bool {
    paste(*t)
}

#[cfg(target_os = "macos")]
mod imp {
    use super::Delivery;
    use std::ffi::c_void;

    // Retained AXUIElement, owned by a single dictation job. No AppKit view
    // is passed across threads. The field is released even on cancellation.
    pub struct Target {
        pid: i32,
        field: *mut c_void,
        failure: i32,
    }
    // SAFETY: AXUIElement is a CF object used serially by the recording worker.
    unsafe impl Send for Target {}
    impl Drop for Target {
        fn drop(&mut self) {
            unsafe { sona_release_field(self.field) }
        }
    }
    unsafe extern "C" {
        fn sona_microphone() -> bool;
        fn sona_microphone_status() -> i32;
        fn sona_target() -> i32;
        fn sona_access() -> bool;
        fn sona_brave_test_window(pid: i32, token: *const std::ffi::c_char) -> bool;
        fn sona_scoped() -> bool;
        fn sona_full_access() -> bool;
        fn sona_target_access(pid: i32) -> bool;
        fn sona_request_access(all: bool) -> i32;
        fn sona_capture_field(pid: i32, failure: *mut i32) -> *mut c_void;
        fn sona_release_field(field: *mut c_void);
        fn sona_insert(pid: i32, field: *mut c_void, bytes: *const u8, length: usize) -> i32;
        fn sona_paste(pid: i32, field: *mut c_void) -> bool;
        fn sona_show_overlay(window: *mut c_void);
    }
    pub fn test_brave_paste(pid: i32, token: &str) -> Result<(), String> {
        if pid <= 0 || token.len() != 32 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Invalid test arguments".into());
        }
        let token = std::ffi::CString::new(token).unwrap();
        let verify = || unsafe { sona_brave_test_window(pid, token.as_ptr()) };
        if !verify() {
            return Err(format!(
                "Test window not verified (front={}, allowed={})",
                unsafe { sona_target() == pid },
                unsafe { sona_target_access(pid) }
            ));
        }
        let target = target().filter(|t| t.pid == pid).ok_or("Focus changed")?;
        if target.field.is_null() {
            return Err(format!("No test field, AX status {}", target.failure));
        }
        if !verify() {
            return Err("Test window changed".into());
        }
        let board = super::ClipboardState(std::sync::Mutex::new(None));
        match super::deliver(&board, Some(&target), true, "Проверка Sona")? {
            None => Ok(()),
            Some(reason) => Err(reason.into()),
        }
    }
    pub fn microphone() -> bool {
        unsafe { sona_microphone() }
    }
    pub fn microphone_status() -> &'static str {
        // AVAuthorizationStatus from AVFoundation.
        match unsafe { sona_microphone_status() } {
            0 => "not-determined",
            1 => "restricted",
            2 => "denied",
            3 => "authorized",
            _ => "unknown",
        }
    }
    pub fn access() -> bool {
        unsafe { sona_access() }
    }
    pub fn scoped() -> bool {
        unsafe { sona_scoped() }
    }
    pub fn full_access() -> bool {
        unsafe { sona_full_access() }
    }
    pub fn request_access(all: bool) -> Result<i32, String> {
        match unsafe { sona_request_access(all) } {
            -2 => Err("Выбери приложение для диктовки, например «Заметки».".into()),
            -1 => Err("Открой настройки доступа в macOS.".into()),
            state => Ok(state),
        }
    }
    pub fn target() -> Option<Target> {
        let pid = unsafe { sona_target() };
        if pid <= 0 || pid as u32 == std::process::id() {
            return None;
        }
        let mut failure = 0;
        Some(Target {
            pid,
            field: unsafe { sona_capture_field(pid, &mut failure) },
            failure,
        })
    }
    pub fn insert(t: &Target, text: &str) -> Delivery {
        if !unsafe { sona_target_access(t.pid) } {
            return Delivery::Copy("Нет доступа к приложению. Текст скопирован");
        }
        match unsafe { sona_insert(t.pid, t.field, text.as_ptr(), text.len()) } {
            0 => Delivery::Inserted,
            1 | 9 => Delivery::Shortcut,
            2 => Delivery::Copy("Фокус изменился. Текст скопирован"),
            3 => Delivery::Copy("Поле недоступно. Текст скопирован"),
            5 => Delivery::Copy(match t.failure {
                -25211 => "macOS блокирует доступ. Выбери «Всегда» для приложения",
                -25204 => "Редактор не ответил. Текст скопирован",
                -25205 => "Редактор не передал фокус. Текст скопирован",
                _ => "Поле не найдено. Вставь текст через ⌘V",
            }),
            6 => Delivery::Copy("Защищённое поле. Текст скопирован"),
            7 => Delivery::Copy("Нет текстового поля. Текст скопирован"),
            8 => Delivery::Copy("macOS запретила вставку. Текст скопирован"),
            _ => Delivery::Copy("Проверь вставку. Копия в буфере"),
        }
    }
    pub fn paste_into(t: &Target) -> bool {
        unsafe { sona_paste(t.pid, t.field) }
    }
    pub fn show_overlay(w: tauri::WebviewWindow) {
        let hud = w.clone();
        let _ = w.run_on_main_thread(move || {
            if let Ok(window) = hud.ns_window() {
                unsafe { sona_show_overlay(window) }
            }
        });
    }
}

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
    pub fn target() -> Option<usize> {
        unsafe {
            let hwnd = GetForegroundWindow();
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            (pid != 0 && pid != std::process::id()).then_some(hwnd as usize)
        }
    }
    pub fn paste(hwnd: usize) -> bool {
        let key = |vk, flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: flags,
                    wScan: 0,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let keys = [
            key(VK_CONTROL, 0),
            key(VK_V, 0),
            key(VK_V, KEYEVENTF_KEYUP),
            key(VK_CONTROL, KEYEVENTF_KEYUP),
        ];
        for _ in 0..40 {
            if [VK_SHIFT, VK_CONTROL, VK_MENU]
                .iter()
                .all(|vk| unsafe { GetAsyncKeyState(*vk as i32) } >= 0)
            {
                return target() == Some(hwnd)
                    && unsafe { SendInput(4, keys.as_ptr(), std::mem::size_of::<INPUT>() as i32) }
                        == 4;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        false
    }
}
#[cfg(target_os = "linux")]
mod imp {
    use std::process::Command;
    pub fn target() -> Option<usize> {
        if super::wayland() {
            return None;
        }
        let result = Command::new("xdotool")
            .arg("getactivewindow")
            .output()
            .ok()?;
        if !result.status.success() {
            return None;
        }
        std::str::from_utf8(&result.stdout)
            .ok()?
            .trim()
            .parse()
            .ok()
    }
    pub fn paste(window: usize) -> bool {
        target() == Some(window)
            && Command::new("xdotool")
                .args(["key", "--clearmodifiers", "ctrl+v"])
                .status()
                .is_ok_and(|s| s.success())
    }
}

pub use imp::*;
#[cfg(not(target_os = "macos"))]
pub fn microphone() -> bool {
    true
}
#[cfg(not(target_os = "macos"))]
pub fn access() -> bool {
    !wayland()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_input_skips_clipboard_and_shortcut() {
        assert_eq!(
            finish_delivery(Delivery::Inserted, || panic!(), || panic!()),
            Ok(None)
        );
    }
    #[test]
    fn fallback_never_pastes_after_an_uncertain_write_or_failure() {
        assert_eq!(
            finish_delivery(Delivery::Copy("changed"), || Ok(()), || panic!()),
            Ok(Some("changed"))
        );
        assert!(
            finish_delivery(Delivery::Shortcut, || Err("blocked".into()), || panic!()).is_err()
        );
        assert!(
            finish_delivery(Delivery::Shortcut, || Ok(()), || false)
                .unwrap()
                .is_some()
        );
        assert_eq!(
            finish_delivery(Delivery::Shortcut, || Ok(()), || true),
            Ok(None)
        );
    }
}

#[cfg(not(target_os = "macos"))]
pub fn scoped() -> bool {
    false
}
#[cfg(not(target_os = "macos"))]
pub fn full_access() -> bool {
    access()
}
