use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

pub fn validate(s: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if s == "Fn" {
        return Ok(());
    }
    let mut parts = s.split('+');
    let key = parts.next_back().unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    for modifier in parts {
        if !matches!(modifier, "Ctrl" | "Shift" | "Alt" | "Super") || !seen.insert(modifier) {
            return Err("Проверь сочетание клавиш.".into());
        }
    }
    let function_key = key
        .strip_prefix('F')
        .and_then(|v| v.parse::<u8>().ok())
        .is_some_and(|n| (1..=19).contains(&n));
    if !function_key && !seen.iter().any(|m| matches!(*m, "Ctrl" | "Alt" | "Super")) {
        return Err("Добавь Ctrl, Alt или системную клавишу.".into());
    }
    if matches!(
        s,
        "Super+V" | "Ctrl+V" | "Super+C" | "Ctrl+C" | "Super+X" | "Ctrl+X" | "Super+Q" | "Alt+F4"
    ) {
        return Err("Это сочетание нужно для системных команд. Выбери другое.".into());
    }
    s.parse::<Shortcut>()
        .map(|_| ())
        .map_err(|_| "Эта клавиша не поддерживается.".to_owned())
}

#[cfg(target_os = "macos")]
mod mac {
    use std::sync::OnceLock;
    use tauri::AppHandle;
    static APP: OnceLock<AppHandle> = OnceLock::new();
    unsafe extern "C" {
        fn sona_fn_monitor(enabled: bool, cb: extern "C" fn(bool)) -> bool;
    }
    extern "C" fn changed(pressed: bool) {
        if let Some(app) = APP.get() {
            let _ = super::super::action(app, if pressed { "press" } else { "release" });
        }
    }
    pub fn monitor(app: &AppHandle, enabled: bool) -> Result<(), String> {
        APP.get_or_init(|| app.clone());
        if unsafe { sona_fn_monitor(enabled, changed) } {
            Ok(())
        } else {
            Err("Не удалось подключить Fn. Выбери другое сочетание.".into())
        }
    }
}

pub fn register(app: &AppHandle, s: &str) -> Result<(), String> {
    validate(s)?;
    #[cfg(target_os = "macos")]
    if s == "Fn" {
        return mac::monitor(app, true);
    }
    app.global_shortcut()
        .register(s)
        .map_err(|_| "Сочетание занято или недоступно. Выбери другое.".into())
}
pub fn unregister(app: &AppHandle, s: &str) {
    #[cfg(target_os = "macos")]
    if s == "Fn" {
        let _ = mac::monitor(app, false);
        return;
    }
    let _ = app.global_shortcut().unregister(s);
}

#[test]
fn validate_custom_shortcuts() {
    for s in [
        "Alt+Shift+K",
        "Super+Shift+Space",
        "Ctrl+7",
        "Ctrl+Shift+F9",
        "F8",
    ] {
        validate(s).unwrap();
    }
    for s in [
        "",
        "Ctrl",
        "A",
        "Shift+A",
        "Ctrl+Ctrl+T",
        "Ctrl+V",
        "Super+V",
        "Alt+F4",
        "Ctrl+Foo",
    ] {
        assert!(validate(s).is_err(), "{s}");
    }
    assert_eq!(validate("Fn").is_ok(), cfg!(target_os = "macos"));
}

// A system-registered combination still works when macOS does not deliver
// global Fn events. Do not overwrite the user's saved Fn preference.
pub const BACKUP: &str = "Ctrl+Shift+Space";
pub fn sync_backup(app: &AppHandle, selected: &str) -> bool {
    if !cfg!(target_os = "macos") || selected != "Fn" {
        return false;
    }
    let keys = app.global_shortcut();
    let registered = keys.is_registered(BACKUP);
    if super::platform::full_access() {
        if registered {
            let _ = keys.unregister(BACKUP);
        }
        false
    } else {
        registered || keys.register(BACKUP).is_ok()
    }
}
