use arboard::Clipboard;
use std::sync::Mutex;

// On X11 the clipboard owner must remain alive to serve paste requests.
#[derive(Default)]
pub struct ClipboardState(std::sync::Arc<Mutex<Option<Clipboard>>>);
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
    paste: impl FnOnce() -> Result<Option<&'static str>, String>,
) -> Result<Option<&'static str>, String> {
    match route {
        Delivery::Inserted => Ok(None),
        Delivery::Copy(note) => copy().map(|_| Some(note)),
        Delivery::Shortcut => paste(),
    }
}

#[cfg(not(target_os = "macos"))]
impl ClipboardState {
    fn copy_paste(&self, target: &Target, text: &str) -> Result<Option<&'static str>, String> {
        let mut guard = self.0.lock().unwrap();
        if guard.is_none() {
            *guard = Some(Clipboard::new().map_err(|e| e.to_string())?);
        }
        let board = guard.as_mut().unwrap();
        let previous = board.get_text().ok().filter(|s| s.len() <= 4 * 1024 * 1024);
        board.set_text(text).map_err(|e| e.to_string())?;
        let revision = clipboard_revision();
        if !paste(*target, || unchanged(board, revision, text)) {
            return Ok(Some(if unchanged(board, revision, text) {
                "Вставка недоступна. Текст скопирован"
            } else {
                "Буфер изменился. Открой результат в Sona"
            }));
        }
        if let Some(previous) = previous {
            let state = self.0.clone();
            let sent = text.to_owned();
            let _ = std::thread::Builder::new().spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(650));
                if let Some(board) = state.lock().unwrap().as_mut()
                    && unchanged(board, revision, &sent)
                {
                    let _ = board.set_text(previous);
                }
            });
        }
        Ok(None)
    }
}
#[cfg(not(target_os = "macos"))]
fn unchanged(board: &mut Clipboard, revision: u32, text: &str) -> bool {
    clipboard_revision() == revision
        && board.get_text().is_ok_and(|s| s == text)
        && clipboard_revision() == revision
}

pub fn deliver(
    clipboard: &ClipboardState,
    target: Option<&Target>,
    enabled: bool,
    text: &str,
) -> Result<Option<&'static str>, String> {
    let route = if !enabled || wayland() {
        Delivery::Copy("Текст скопирован")
    } else if !access() && !scoped() {
        Delivery::Copy("Скопировано. Разреши вставку в настройках Sona")
    } else if let Some(target) = target {
        insert(target, text)
    } else {
        Delivery::Copy("Нет активного поля. Текст скопирован")
    };
    finish_delivery(
        route,
        || clipboard.write(text),
        || {
            let target = target.expect("shortcut requires an active target");
            #[cfg(target_os = "macos")]
            return copy_paste(target, text);
            #[cfg(not(target_os = "macos"))]
            return clipboard.copy_paste(target, text);
        },
    )
}

#[cfg(target_os = "linux")]
pub type Target = usize;
#[cfg(not(target_os = "macos"))]
fn insert(_: &Target, _: &str) -> Delivery {
    Delivery::Shortcut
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
        fn sona_finish_test_paste();
        fn sona_microphone() -> bool;
        fn sona_microphone_status() -> i32;
        fn sona_editor_status(identifier: *const std::ffi::c_char) -> i32;
        fn sona_target() -> i32;
        fn sona_access() -> bool;
        fn sona_brave_test_window(pid: i32, token: *const std::ffi::c_char) -> bool;
        fn sona_scoped() -> bool;
        fn sona_full_access() -> bool;
        fn sona_target_access(pid: i32) -> bool;
        fn sona_request_access(all: bool, english: bool) -> i32;
        fn sona_capture_field(pid: i32, failure: *mut i32) -> *mut c_void;
        fn sona_release_field(field: *mut c_void);
        fn sona_insert(pid: i32, field: *mut c_void, bytes: *const u8, length: usize) -> i32;
        fn sona_copy_paste(pid: i32, field: *mut c_void, bytes: *const u8, length: usize) -> i32;
        fn sona_show_overlay(window: *mut c_void);
    }
    pub fn editor_status() -> Vec<(&'static str, bool)> {
        [
            ("Brave", c"com.brave.Browser"),
            ("Chrome", c"com.google.Chrome"),
            ("Safari", c"com.apple.Safari"),
            ("Telegram", c"ru.keepcoder.Telegram"),
            ("Telegram Desktop", c"org.telegram.desktop"),
            ("Telegram", c"com.tdesktop.Telegram"),
            ("Discord", c"com.hnc.Discord"),
            ("VS Code", c"com.microsoft.VSCode"),
            ("Edge", c"com.microsoft.edgemac"),
            ("Arc", c"company.thebrowser.Browser"),
            ("Firefox", c"org.mozilla.firefox"),
            ("Slack", c"com.tinyspeck.slackmacgap"),
            ("Notion", c"notion.id"),
            ("Teams", c"com.microsoft.teams2"),
            ("Vesktop", c"dev.vencord.vesktop"),
            ("Antigravity IDE", c"com.google.antigravity-ide"),
            ("Word", c"com.microsoft.Word"),
            ("Notes", c"com.apple.Notes"),
            ("Mail", c"com.apple.mail"),
            ("Messages", c"com.apple.MobileSMS"),
            ("Pages", c"com.apple.iWork.Pages"),
            ("TextEdit", c"com.apple.TextEdit"),
        ]
        .into_iter()
        .filter_map(|(name, id)| {
            let status = unsafe { sona_editor_status(id.as_ptr()) };
            (status >= 0).then_some((name, status == 1))
        })
        .collect()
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
        let board = super::ClipboardState::default();
        let result = super::deliver(&board, Some(&target), true, "Проверка Sona")?;
        // This standalone probe exits without entering the Tauri event loop.
        unsafe { sona_finish_test_paste() };
        match result {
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
    pub fn request_access(all: bool, english: bool) -> Result<i32, String> {
        match unsafe { sona_request_access(all, english) } {
            -2 => Err("Выбери приложение для диктовки, например «Заметки».".into()),
            -1 => Err("Открой настройки доступа в macOS.".into()),
            state => Ok(state),
        }
    }
    pub fn target() -> Option<Target> {
        capture(unsafe { sona_target() })
    }

    // Bind to the front process immediately. AX calls can take several hundred
    // ms in a cold browser. Never re-target a different app on that thread.
    pub fn prepare_target() -> crossbeam_channel::Receiver<Target> {
        let (send, recv) = crossbeam_channel::bounded(1);
        let pid = unsafe { sona_target() };
        let _ = std::thread::Builder::new()
            .name("sona-focus".to_owned())
            .spawn(move || {
                if let Some(target) = capture(pid) {
                    let _ = send.send(target);
                }
            });
        recv
    }
    fn capture(pid: i32) -> Option<Target> {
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
    pub fn copy_paste(t: &Target, text: &str) -> Result<Option<&'static str>, String> {
        match unsafe { sona_copy_paste(t.pid, t.field, text.as_ptr(), text.len()) } {
            0 => Ok(None),
            1 => Ok(Some("Вставка недоступна. Текст скопирован")),
            3 => Ok(Some("Буфер изменился. Открой результат в Sona")),
            _ => Err("Буфер обмена недоступен".into()),
        }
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
    // Child controls can change focus without changing the foreground window.
    // These are comparison tokens only, never dereferenced or used to set focus.
    #[derive(Clone, Copy, PartialEq)]
    pub struct Target {
        pid: u32,
        window: usize,
        focus: usize,
    }
    pub fn target() -> Option<Target> {
        unsafe {
            let hwnd = GetForegroundWindow();
            let mut pid = 0;
            let thread = GetWindowThreadProcessId(hwnd, &mut pid);
            if thread == 0 || pid == 0 || pid == std::process::id() {
                return None;
            }
            let mut info = GUITHREADINFO {
                cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
                ..Default::default()
            };
            if GetGUIThreadInfo(thread, &mut info) == 0
                || info.hwndFocus.is_null()
                || !info.hwndMenuOwner.is_null()
                || GetForegroundWindow() != hwnd
            {
                return None;
            }
            Some(Target {
                pid,
                window: hwnd as usize,
                focus: info.hwndFocus as usize,
            })
        }
    }
    pub fn clipboard_revision() -> u32 {
        unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() }
    }
    pub fn paste(destination: Target, mut ready: impl FnMut() -> bool) -> bool {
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
            if [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
                .iter()
                .all(|vk| unsafe { GetAsyncKeyState(*vk as i32) } >= 0)
            {
                return ready()
                    && target() == Some(destination)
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
    // X11 has no Windows-style change counter. Compare the selection text.
    pub fn clipboard_revision() -> u32 {
        0
    }
    pub fn paste(window: usize, mut ready: impl FnMut() -> bool) -> bool {
        ready()
            && target() == Some(window)
            && Command::new("xdotool")
                .args(["key", "--clearmodifiers", "ctrl+v"])
                .status()
                .is_ok_and(|s| s.success())
    }
}

pub use imp::*;
#[cfg(not(target_os = "macos"))]
pub fn prepare_target() -> crossbeam_channel::Receiver<Target> {
    let (send, recv) = crossbeam_channel::bounded(1);
    if let Some(target) = target() {
        let _ = send.send(target);
    }
    recv
}
#[cfg(not(target_os = "macos"))]
pub fn microphone_status() -> &'static str {
    "unknown"
}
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
            finish_delivery(Delivery::Shortcut, || panic!(), || Err("blocked".into())).is_err()
        );
        assert_eq!(
            finish_delivery(Delivery::Shortcut, || panic!(), || Ok(None)),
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

// Store only the application's display name, never a document title or URL.
pub fn source_name() -> String {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn sona_source(out: *mut u8, cap: usize) -> bool;
        }
        let mut buf = [0; 512];
        if unsafe { sona_source(buf.as_mut_ptr(), buf.len()) } {
            return String::from_utf8_lossy(&buf)
                .trim_end_matches('\0')
                .to_owned();
        }
    }
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::{
            Foundation::CloseHandle, System::Threading::*, UI::WindowsAndMessaging::*,
        };
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if !h.is_null() {
            let mut buf = [0; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
            CloseHandle(h);
            if ok != 0 {
                let path = String::from_utf16_lossy(&buf[..len as usize]);
                return std::path::Path::new(&path)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
            }
        }
    }
    #[cfg(target_os = "linux")]
    if let Some(window) = target()
        && let Ok(out) = std::process::Command::new("xprop")
            .args(["-id", &window.to_string(), "WM_CLASS"])
            .output()
    {
        return String::from_utf8_lossy(&out.stdout)
            .split('"')
            .nth(3)
            .unwrap_or_default()
            .to_owned();
    }
    String::new()
}
pub fn ram_mb() -> u64 {
    #[cfg(target_os = "macos")]
    if let Ok(m) = std::process::Command::new("sysctl")
        .args(["-n", "hw.memsize"])
        .output()
    {
        return String::from_utf8_lossy(&m.stdout)
            .trim()
            .parse::<u64>()
            .unwrap_or_default()
            / 1048576;
    }
    #[cfg(target_os = "linux")]
    if let Ok(m) = std::fs::read_to_string("/proc/meminfo") {
        return m
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or_default()
            / 1024;
    }
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::SystemInformation::*;
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = std::mem::size_of_val(&m) as u32;
        if GlobalMemoryStatusEx(&mut m) != 0 {
            return m.ullTotalPhys / 1048576;
        }
    }
    0
}
