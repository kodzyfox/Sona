#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod audio;
mod engines;
mod platform;
mod recognizer;
mod runtime;
mod shortcut;
mod status;
mod storage;
mod updates;

use crossbeam_channel::{Receiver, Sender, bounded, select_biased};
use serde::Serialize;
use sona::{Engine, packs};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use storage::{Entry, Preferences, Store};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
struct Live {
    glow: bool,
    start_ms: u64,
    finish_ms: u64,
    used_model: String,
    palette: String,
    trial: bool,
    recovered: bool,
    failure: Option<String>,
    phase: &'static str,
    text: String,
    original: Option<String>,
    total: u64,
    note: String,
    seconds: u64,
    level: f32,
    external: bool,
    serial: u64,
}
struct Control {
    updating: bool,
    editing_shortcut: bool,
    live: Live,
    stop: Option<Sender<bool>>,
    hold: bool,
    shortcut_error: String,
}
struct Job {
    source: String,
    trial: bool,
    prefs: Preferences,
    file: Option<Vec<u8>>,
    hold: bool,
    target: Option<Receiver<platform::Target>>,
    requested: Instant,
    stop: Receiver<bool>,
    external: bool,
    serial: u64,
}
struct Probe(std::sync::atomic::AtomicU8);

fn dock_matches(visible: bool) -> bool {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn sona_dock_visible() -> bool;
        }
        for _ in 0..50 {
            if unsafe { sona_dock_visible() } == visible {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = visible;
        true
    }
}

#[tauri::command]
fn ui_ready(app: AppHandle, window: tauri::WebviewWindow, component: String) {
    let Some(probe) = app.try_state::<Probe>() else {
        return;
    };
    if component != window.label() {
        eprintln!("Wrong component {component} for {}", window.label());
        app.exit(2);
        return;
    }
    let bit = if component == "main" { 1 } else { 2 };
    let flags = probe.0.fetch_or(bit, std::sync::atomic::Ordering::AcqRel) | bit;
    println!("{component}: ready");
    if flags == 3
        && probe
            .0
            .compare_exchange(3, 7, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    {
        std::thread::spawn(move || {
            let window = app.get_webview_window("main").unwrap();
            window.close().unwrap();
            for _ in 0..50 {
                std::thread::sleep(Duration::from_millis(20));
                if !window.is_visible().unwrap() {
                    break;
                }
            }
            let state = app.state::<AppState>();
            let serial = state.control.lock().unwrap().live.serial;
            if window.is_visible().unwrap()
                || !dock_matches(false)
                || app.tray_by_id("sona").is_none()
                || dispatch(&app, "import", Some(vec![0; BYTES_PER_SECOND])).is_err()
            {
                eprintln!("Background close/tray test failed");
                app.exit(2);
                return;
            }
            for _ in 0..100 {
                std::thread::sleep(Duration::from_millis(20));
                let c = state.control.lock().unwrap();
                if c.live.serial > serial
                    && c.live.phase == "idle"
                    && c.live.note == "Речь не распознана"
                {
                    drop(c);
                    if std::env::args_os().skip(1).any(|a| a == "--measure-idle") {
                        println!("Background idle");
                        std::thread::sleep(Duration::from_secs(16));
                        // Exercise the same lazy reload path used by a cold dictation.
                        let before = state.control.lock().unwrap().live.serial;
                        if dispatch(&app, "import", Some(vec![0; BYTES_PER_SECOND])).is_err() {
                            app.exit(2);
                            return;
                        }
                        for _ in 0..150 {
                            std::thread::sleep(Duration::from_millis(20));
                            let c = state.control.lock().unwrap();
                            if c.live.serial > before && c.live.phase == "idle" {
                                break;
                            }
                        }
                        let c = state.control.lock().unwrap();
                        if c.live.serial <= before
                            || c.live.phase != "idle"
                            || c.live.note != "Речь не распознана"
                        {
                            eprintln!("Cold restart failed");
                            app.exit(2);
                            return;
                        }
                        println!("Cold restart passed");
                    }
                    show_main(&app);
                    if window.is_visible().unwrap() && dock_matches(true) {
                        println!(
                            "Background self-test passed: close, dock, tray, offline recognition, reopen."
                        );
                        app.exit(0);
                        return;
                    }
                    break;
                }
            }
            eprintln!("Background recognition/reopen failed");
            app.exit(2);
        });
    }
}
struct AppState {
    settings_recovered: bool,
    extras: PathBuf,
    download: Mutex<Option<Arc<AtomicBool>>>,
    store: Mutex<Store>,
    control: Mutex<Control>,
    queue: Sender<Job>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    settings_recovered: bool,
    installed: BTreeMap<String, u64>,
    engines: Vec<&'static str>,
    prefs: Preferences,
    self_test: bool,
    live: Live,
    autostart: bool,
    access: bool,
    full_access: bool,
    scoped: bool,
    microphone_status: &'static str,
    shortcut_error: String,
    backup: bool,
    platform: &'static str,
    wayland: bool,
    toggle_command: Option<String>,
}

fn publish(app: &AppHandle, live: Live) {
    let state = app.state::<AppState>();
    let mut c = state.control.lock().unwrap();
    let changed = c.live.phase != live.phase
        || matches!(live.phase, "starting" | "importing") && c.live.seconds == 0;
    c.live = live.clone();
    if matches!(live.phase, "idle" | "failed") {
        c.stop = None;
        c.hold = false;
    }
    drop(c);
    if changed {
        status::update(app, live.phase);
    }
    if changed
        || !live.external
        || app
            .get_webview_window("main")
            .is_some_and(|w| w.is_visible().unwrap_or(true))
    {
        let _ = app.emit_to("main", "session", &live);
    }
    if live.external && !changed && live.phase == "recording" {
        let _ = app.emit_to("overlay", "meter", (live.serial, live.seconds, live.level));
    } else if live.external || app.try_state::<Probe>().is_some() {
        let _ = app.emit_to("overlay", "session", &live);
    }
}

#[tauri::command]
fn snapshot(app: AppHandle, state: State<AppState>) -> Result<Snapshot, String> {
    let installed = packs::installed(&state.extras);
    let mut prefs = state.store.lock().unwrap().load()?;
    prefs.reconcile(&packs::available(&installed));
    let autostart = app.autolaunch().is_enabled().unwrap_or(false);
    let access = platform::access();
    let backup = app.try_state::<Probe>().is_none() && shortcut::sync_backup(&app, &prefs.shortcut);
    let engines = engines::installed(&state.extras.join("engines"));
    let full_access = platform::full_access();
    let scoped = platform::scoped();
    let microphone_status = platform::microphone_status();
    let c = state.control.lock().unwrap();
    Ok(Snapshot {
        settings_recovered: state.settings_recovered,
        engines,
        installed,
        backup,
        prefs,
        self_test: app.try_state::<Probe>().is_some(),
        live: c.live.clone(),
        autostart,
        access,
        full_access,
        scoped,
        microphone_status,
        shortcut_error: c.shortcut_error.clone(),
        platform: std::env::consts::OS,
        wayland: platform::wayland(),
        #[cfg(target_os = "linux")]
        toggle_command: app
            .env()
            .appimage
            .as_deref()
            .and_then(|path| path.to_str())
            .map(toggle_command),
        #[cfg(not(target_os = "linux"))]
        toggle_command: None,
    })
}

#[tauri::command]
async fn install_engine(window: tauri::WebviewWindow, id: String) -> Result<(), String> {
    if window.label() != "main" || window.try_state::<Probe>().is_some() || !engines::valid(&id) {
        return Err("Неизвестная модель".into());
    }
    let state = window.state::<AppState>();
    let root = state.extras.join("engines");
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut current = state.download.lock().unwrap();
        if current.is_some() || state.control.lock().unwrap().updating {
            return Err("Дождись завершения текущей загрузки.".into());
        }
        *current = Some(cancel.clone());
    }
    let result =
        tauri::async_runtime::spawn_blocking(move || engines::install(&root, &id, &cancel)).await;
    state.download.lock().unwrap().take();
    result.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn install_pack(
    app: AppHandle,
    id: String,
    progress: tauri::ipc::Channel<u8>,
) -> Result<BTreeMap<String, u64>, String> {
    let state = app.state::<AppState>();
    let pack = packs::optional(&id)?;
    let dir = state.extras.clone();
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut current = state.download.lock().unwrap();
        if current.is_some() || state.control.lock().unwrap().updating {
            return Err("Дождись завершения текущей загрузки.".into());
        }
        *current = Some(cancel.clone());
    }
    let result = tauri::async_runtime::spawn_blocking(move || {
        packs::install(&dir, pack, &cancel, |n| {
            let _ = progress.send(n);
        })
    })
    .await;
    state.download.lock().unwrap().take();
    result.map_err(|e| e.to_string())??;
    Ok(packs::installed(&state.extras))
}

#[tauri::command]
fn cancel_pack(state: State<AppState>) {
    if let Some(flag) = state.download.lock().unwrap().as_ref() {
        flag.store(true, Ordering::Relaxed)
    }
}

#[tauri::command]
fn remove_pack(state: State<AppState>, id: String) -> Result<(), String> {
    remove_from(&state, &id)
}
fn remove_from(state: &AppState, id: &str) -> Result<(), String> {
    let pack = packs::optional(id)?;
    let downloading = state.download.lock().unwrap();
    if downloading.is_some() {
        return Err("Дождись завершения загрузки.".into());
    }
    let store = state.store.lock().unwrap();
    let control = state.control.lock().unwrap();
    if control.stop.is_some() {
        return Err("Сначала заверши диктовку.".into());
    }
    let mut remaining = packs::installed(&state.extras);
    remaining.remove(id);
    let mut prefs = store.load()?;
    prefs.reconcile(&packs::available(&remaining));
    let file = pack.file(&state.extras);
    let trash = file.with_extension("tzf.removing");
    std::fs::rename(&file, &trash).map_err(|e| e.to_string())?;
    if let Err(e) = store.save(&prefs) {
        std::fs::rename(&trash, &file).map_err(|e| e.to_string())?;
        return Err(e);
    }
    std::fs::remove_file(trash).map_err(|e| e.to_string())
}

#[tauri::command]
fn mark_entry(state: State<AppState>, id: i64, pin: bool) -> Result<(), String> {
    state.store.lock().unwrap().mark(id, pin)
}
#[tauri::command]
fn restore_entry(state: State<AppState>, entry: Entry) -> Result<(), String> {
    state.store.lock().unwrap().restore(entry)
}
#[tauri::command]
async fn export_text(app: AppHandle, text: String, markdown: bool) -> Result<String, String> {
    use std::io::Write;
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let name = format!("Sona-{stamp}.{}", if markdown { "md" } else { "txt" });
    let path = dir.join(&name);
    let mut file = std::fs::File::create_new(&path).map_err(|e| e.to_string())?;
    if let Err(e) = file.write_all(text.as_bytes()) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(e.to_string());
    }
    Ok(name)
}
#[tauri::command]
async fn paste_again(
    window: tauri::WebviewWindow,
    text: String,
) -> Result<Option<&'static str>, String> {
    if window.label() != "main"
        || window.is_focused().unwrap_or(true)
        || window
            .state::<AppState>()
            .control
            .lock()
            .unwrap()
            .live
            .phase
            != "idle"
    {
        return Err("Переключись в другое приложение".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let target = platform::target();
        platform::deliver(
            &window.state::<platform::ClipboardState>(),
            target.as_ref(),
            true,
            &text,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn engine_sizes(state: State<'_, AppState>) -> Result<BTreeMap<String, u64>, String> {
    let root = state.extras.join("engines");
    tauri::async_runtime::spawn_blocking(move || {
        let mut sizes = BTreeMap::new();
        for id in engines::KINDS {
            sizes.insert(id.to_owned(), engines::size(&root.join(id)));
        }
        sizes.insert("ram".into(), platform::ram_mb());
        sizes
    })
    .await
    .map_err(|e| e.to_string())
}
#[tauri::command]
fn remove_engine(state: State<AppState>, id: String) -> Result<(), String> {
    if !engines::valid(&id) {
        return Err("Неизвестная модель".into());
    }
    let download = state.download.lock().unwrap();
    let store = state.store.lock().unwrap();
    if download.is_some()
        || store.load()?.engine == id
        || state.control.lock().unwrap().live.phase != "idle"
    {
        return Err("Сначала выбери другую модель.".into());
    }
    std::fs::remove_dir_all(state.extras.join("engines").join(id)).map_err(|e| e.to_string())
}
#[tauri::command]
fn reset_panel(state: State<AppState>) -> Result<(), String> {
    let path = state.extras.join("panel.json");
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}
#[tauri::command]
fn drag_panel(window: tauri::WebviewWindow) -> Result<(), String> {
    if window.label() != "overlay" {
        return Err("overlay".into());
    }
    window.start_dragging().map_err(|e| e.to_string())?;
    // Some window managers complete the move asynchronously.
    std::thread::spawn(move || {
        let mut last = None;
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(100));
            if !window.is_visible().unwrap_or(false) {
                break;
            }
            if let Ok(p) = window.outer_position()
                && last != Some(p)
            {
                let root = &window.state::<AppState>().extras;
                let _ = std::fs::create_dir_all(root);
                let _ = std::fs::write(root.join("panel.json"), format!("[{},{}]", p.x, p.y));
                last = Some(p);
            }
        }
    });
    Ok(())
}
#[tauri::command]
fn history(state: State<AppState>) -> Result<Vec<Entry>, String> {
    state.store.lock().unwrap().history()
}

#[tauri::command]
fn edit_entry(state: State<AppState>, id: i64, text: String) -> Result<(), String> {
    state.store.lock().unwrap().edit(id, &text)
}

#[tauri::command]
fn delete_entry(state: State<AppState>, id: Option<i64>) -> Result<(), String> {
    state.store.lock().unwrap().delete(id)?;
    let mut c = state.control.lock().unwrap();
    if c.live.phase == "idle" {
        c.live.text.clear();
    }
    Ok(())
}

#[tauri::command]
fn copy_text(state: State<platform::ClipboardState>, text: String) -> Result<(), String> {
    state.write(&text)
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    (if enabled {
        manager.enable()
    } else {
        manager.disable()
    })
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn shortcut_capture(state: State<AppState>, editing: bool) {
    state.control.lock().unwrap().editing_shortcut = editing;
}

#[tauri::command]
fn save_preferences(
    app: AppHandle,
    state: State<AppState>,
    prefs: Preferences,
) -> Result<(), String> {
    prefs.validate()?;
    let codes = packs::available(&packs::installed(&state.extras));
    if (!matches!(prefs.language.as_str(), "auto" | "mixed") && !codes.contains(&prefs.language))
        || prefs
            .auto_languages
            .iter()
            .chain(&prefs.mixed_languages)
            .chain(&prefs.favorites)
            .any(|c| !codes.contains(c))
    {
        return Err("Сначала установи языковой пакет.".into());
    }
    let old = state.store.lock().unwrap().load()?;
    let changed = old.shortcut != prefs.shortcut && !platform::wayland();
    let keep_backup = changed
        && old.shortcut == "Fn"
        && prefs.shortcut == shortcut::BACKUP
        && app.global_shortcut().is_registered(shortcut::BACKUP);
    if changed {
        if state.control.lock().unwrap().stop.is_some() {
            return Err("Сначала заверши диктовку".into());
        }
        if !keep_backup {
            shortcut::register(&app, &prefs.shortcut)?;
        }
    }
    if let Err(e) = state.store.lock().unwrap().save(&prefs) {
        if changed && !keep_backup {
            shortcut::unregister(&app, &prefs.shortcut);
        }
        return Err(e);
    }
    if changed {
        shortcut::unregister(&app, &old.shortcut);
        if old.shortcut == "Fn"
            && !keep_backup
            && app.global_shortcut().is_registered(shortcut::BACKUP)
        {
            shortcut::unregister(&app, shortcut::BACKUP);
        }
        shortcut::sync_backup(&app, &prefs.shortcut);
        state.control.lock().unwrap().shortcut_error.clear();
    }
    Ok(())
}

#[tauri::command]
fn request_access(window: tauri::WebviewWindow, all: bool, english: bool) -> Result<i32, String> {
    if window.label() != "main" || window.try_state::<Probe>().is_some() {
        return Err("Запрос доступен только в главном окне Sona.".into());
    }
    #[cfg(target_os = "macos")]
    return platform::request_access(all, english);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (all, english);
        Err("Только для macOS".into())
    }
}

#[tauri::command]
fn editor_status(window: tauri::WebviewWindow) -> Vec<(&'static str, bool)> {
    if window.label() != "main" {
        return vec![];
    }
    #[cfg(target_os = "macos")]
    return platform::editor_status();
    #[cfg(not(target_os = "macos"))]
    vec![]
}

#[tauri::command]
fn open_access(microphone: Option<bool>) -> Result<(), String> {
    #[cfg(not(target_os = "macos"))]
    let _ = microphone;
    #[cfg(target_os = "macos")]
    std::process::Command::new("/usr/bin/open")
        .arg(if microphone.unwrap_or(false) {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"
        } else {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        })
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        #[cfg(target_os = "macos")]
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        let _ = app.emit_to("main", "main-opened", ());
    }
}

fn show_overlay(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("overlay") {
        let monitor = app
            .cursor_position()
            .ok()
            .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
            .or_else(|| app.primary_monitor().ok().flatten());
        if let Some(m) = monitor {
            let work = m.work_area();
            let scale = m.scale_factor();
            let size = w.outer_size().unwrap_or(tauri::PhysicalSize::new(
                (320. * scale) as u32,
                (110. * scale) as u32,
            ));
            let x = work.position.x + (work.size.width as i32 - size.width as i32) / 2;
            let y = work.position.y + work.size.height as i32
                - size.height as i32
                - (5. * scale) as i32;
            let saved = std::fs::read(app.state::<AppState>().extras.join("panel.json"))
                .ok()
                .and_then(|b| serde_json::from_slice::<(i32, i32)>(&b).ok());
            let (x, y) = saved
                .filter(|&(a, b)| {
                    a >= work.position.x
                        && b >= work.position.y
                        && a.saturating_add(size.width as i32)
                            <= work.position.x + work.size.width as i32
                        && b.saturating_add(size.height as i32)
                            <= work.position.y + work.size.height as i32
                })
                .unwrap_or((x, y));
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
        }
        #[cfg(target_os = "macos")]
        platform::show_overlay(w);
        #[cfg(not(target_os = "macos"))]
        let _ = w.show();
    }
}

fn action(app: &AppHandle, cmd: &str) -> Result<(), String> {
    dispatch(app, cmd, None)
}

const BYTES_PER_SECOND: usize = 16000 * 2;

#[tauri::command]
fn import_audio(app: AppHandle, request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(data) = request.body() else {
        return Err("Не удалось прочитать аудиоданные.".into());
    };
    if data.is_empty() || data.len() % 2 != 0 || data.len() > 600 * BYTES_PER_SECOND {
        return Err("Выбери аудиофайл длительностью до 10 минут.".into());
    }
    dispatch(&app, "import", Some(data.clone()))
}

fn dispatch(app: &AppHandle, cmd: &str, file: Option<Vec<u8>>) -> Result<(), String> {
    if app.try_state::<Probe>().is_some() && file.is_none() {
        return Ok(());
    }
    let Some(state) = app.try_state::<AppState>() else {
        return Ok(());
    };
    let requested = Instant::now();
    // Stop signals must never wait behind SQLite or a pack scan. Start takes
    // the store lock first, consistently with preference/pack changes.
    let store = if matches!(cmd, "stop" | "release" | "cancel") {
        None
    } else {
        Some(state.store.lock().unwrap())
    };
    let mut c = state.control.lock().unwrap();
    if c.updating {
        return Err("Устанавливается обновление.".into());
    }
    if cmd == "press" && c.editing_shortcut {
        return Ok(());
    }
    if cmd == "release" && !c.hold {
        return Ok(());
    }
    if let Some(stop) = &c.stop {
        if file.is_some() {
            return Err("Сначала заверши текущую диктовку.".into());
        }
        if c.live.phase == "importing" && cmd != "cancel" {
            return Ok(());
        }
        if cmd == "press" && c.hold {
            return Ok(());
        }
        if c.live.phase != "finishing" {
            let _ = stop.try_send(cmd == "cancel");
        }
        return Ok(());
    }
    if matches!(cmd, "cancel" | "release" | "stop") {
        return Ok(());
    }
    if c.live.phase != "idle" {
        return Err("Распознавание пока недоступно".into());
    }
    let mut prefs = store.as_ref().ok_or("Неизвестная команда")?.load()?;
    if !matches!(prefs.language.as_str(), "ru" | "en" | "uk") {
        let codes = packs::available(&packs::installed(&state.extras));
        prefs.reconcile(&codes);
        if prefs.auto_languages.is_empty() {
            prefs.auto_languages = packs::default_candidates(codes);
        }
    }
    drop(store);
    let by_key = matches!(cmd, "press" | "toggle");
    let (end, stop) = bounded(1);
    c.stop = Some(end);
    let hold = cmd == "press" && (prefs.hold || shortcut::hold_only(&prefs.shortcut));
    let trial = cmd == "trial";
    c.hold = hold;
    let serial = c.live.serial + 1;
    let phase = if file.is_some() {
        "importing"
    } else {
        "starting"
    };
    let total = file
        .as_ref()
        .map_or(0, |b| b.len().div_ceil(BYTES_PER_SECOND) as u64);
    c.live = Live {
        trial,
        glow: prefs.glow,
        palette: prefs.palette.clone(),
        phase,
        total,
        serial,
        ..Live::default()
    };
    drop(c);
    let external = by_key
        && !app
            .get_webview_window("main")
            .is_some_and(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false));
    let target = (external && prefs.paste).then(platform::prepare_target);
    publish(
        app,
        Live {
            trial,
            glow: prefs.glow,
            palette: prefs.palette.clone(),
            phase,
            total,
            serial,
            external,
            ..Live::default()
        },
    );
    if external {
        let _ = app.emit_to(
            "overlay",
            "panel-style",
            (prefs.panel_size, prefs.panel_alpha),
        );
        show_overlay(app);
    }
    state
        .queue
        .try_send(Job {
            source: if !prefs.history {
                String::new()
            } else if file.is_some() {
                "Audio".into()
            } else if external {
                platform::source_name()
            } else {
                "Sona".into()
            },
            trial,
            prefs,
            hold,
            file,
            target,
            requested,
            stop,
            external,
            serial,
        })
        .map_err(|_| {
            publish(
                app,
                Live {
                    phase: "idle",
                    serial,
                    ..Live::default()
                },
            );
            "Ошибка запуска распознавания".into()
        })
}

#[tauri::command]
fn record(app: AppHandle, cmd: String) -> Result<(), String> {
    if !matches!(cmd.as_str(), "button" | "trial" | "stop" | "cancel") {
        return Err("Неизвестная команда".into());
    }
    action(&app, &cmd)
}

struct EndCue(bool);
impl Drop for EndCue {
    fn drop(&mut self) {
        if self.0 {
            audio::cue(false);
        }
    }
}

fn begin<'a>(
    engine: &'a Engine,
    rate: u32,
    prefs: &Preferences,
) -> Result<sona::Dictation<'a>, String> {
    let candidates = if prefs.language == "mixed" {
        &prefs.mixed_languages
    } else {
        &prefs.auto_languages
    };
    engine.begin_processed(
        rate,
        &prefs.language,
        prefs.terms.clone(),
        candidates.clone(),
        sona::Processing {
            smart_numbers: prefs.smart_numbers,
            tech_terms: prefs.tech_terms,
            denoise: prefs.denoise,
            second_pass: prefs.engine != "tinyasr"
                && matches!(prefs.language.as_str(), "ru" | "en" | "uk" | "auto"),
        },
    )
}
fn capture<'a>(
    app: &AppHandle,
    activate: impl FnOnce() -> Result<&'a mut recognizer::Worker, String>,
    job: &Job,
    live: &mut Live,
) -> Result<Option<recognizer::Session<'a>>, String> {
    if !platform::microphone() {
        return Err(
            "Разреши Sona доступ к микрофону в настройках конфиденциальности macOS.".into(),
        );
    }
    if job.stop.try_recv().is_ok() {
        return Ok(None);
    }
    let mic = audio::Capture::open(&job.prefs.microphone)?;
    // Buffer the first syllables in the bounded audio queue while waking TinyASR.
    mic.start()?;
    live.start_ms = job.requested.elapsed().as_millis() as u64;
    let end_cue = EndCue(job.prefs.sounds);
    if job.prefs.sounds {
        audio::cue(true);
    }
    live.phase = "recording";
    publish(app, live.clone());
    let start = Instant::now();
    let mut clock = audio::Continuity::new();
    let mut session = activate()?.start(mic.rate, &job.prefs)?;
    let mut updated = Instant::now();
    let mut last_audio = Instant::now();
    let mut energy = 0f32;
    let mut count = 0usize;
    loop {
        clock.check(std::time::SystemTime::now())?;
        select_biased! {
            recv(job.stop) -> cancel => {
                if cancel.unwrap_or(true) {return Ok(None);}
                clock.check(std::time::SystemTime::now())?;
                break;
            },
            recv(mic.errors) -> error => return Err(error.unwrap_or_else(|_|"Микрофон недоступен".into())),
            recv(mic.frames) -> chunk => {
                let samples=chunk.map_err(|_|"Потеряно соединение с микрофоном")?;
                last_audio=Instant::now();
                energy += samples.iter().map(|x|x*x).sum::<f32>();
                count += samples.len();
                session.push(&samples,&mut live.text)?;
                if updated.elapsed() >= Duration::from_millis(36) {
                    let rms = (energy / count.max(1) as f32).sqrt();
                    live.level=((rms - 0.002).max(0.) * 10.).min(1.);
                    energy=0.;
                    count=0;
                    live.seconds=start.elapsed().as_secs();
                    publish(app,live.clone());
                    updated=Instant::now();
                }
                if !job.hold && session.stop {
                    break;
                }
            },
            default(Duration::from_millis(250)) => {
                if last_audio.elapsed()>Duration::from_secs(5){return Err("От микрофона нет сигнала. Проверь устройство и разрешения.".into());}
            }
        }
        if start.elapsed() >= Duration::from_secs(if job.trial { 20 } else { 600 }) {
            break;
        }
    }
    let stopping = Instant::now();
    let tail_frames = mic.drain()?;
    live.phase = "finishing";
    live.seconds = start.elapsed().as_secs().max(1);
    publish(app, live.clone());
    drop(end_cue);
    for tail in tail_frames {
        session.push(&tail, &mut live.text)?;
    }
    live.finish_ms = stopping.elapsed().as_millis() as u64;
    Ok(Some(session))
}

fn import_file<'a>(
    app: &AppHandle,
    engine: &'a mut recognizer::Worker,
    job: &Job,
    live: &mut Live,
    bytes: &[u8],
) -> Result<Option<recognizer::Session<'a>>, String> {
    let mut session = engine.start(16000, &job.prefs)?;
    live.phase = "importing";
    live.total = bytes.len().div_ceil(BYTES_PER_SECOND) as u64;
    let mut processed = 0;
    let mut updated = Instant::now();
    for chunk in bytes.chunks(BYTES_PER_SECOND / 4) {
        if job.stop.try_recv().is_ok() {
            return Ok(None);
        }
        let samples: Vec<_> = chunk
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b) as f32 / 32768.)
            .collect();
        session.push(&samples, &mut live.text)?;
        processed += chunk.len();
        if updated.elapsed() >= Duration::from_millis(100) {
            live.seconds = (processed / BYTES_PER_SECOND) as u64;
            publish(app, live.clone());
            updated = Instant::now();
        }
    }
    if job.stop.try_recv().is_ok() {
        return Ok(None);
    }
    live.seconds = live.total;
    live.phase = "finishing";
    publish(app, live.clone());
    Ok(Some(session))
}

fn record_loop<'a>(
    app: &AppHandle,
    activate: impl FnOnce() -> Result<&'a mut recognizer::Worker, String>,
    job: &Job,
    live: &mut Live,
) -> Result<(), String> {
    let session = match &job.file {
        Some(bytes) => import_file(app, activate()?, job, live, bytes)?,
        None => capture(app, activate, job, live)?,
    };
    let Some(session) = session else {
        live.text.clear();
        return Ok(());
    };
    let finish_start = Instant::now();
    let recognizer::ResultText {
        transcript: result,
        used_model,
        fallback,
    } = session.finish()?;
    live.used_model = used_model;
    live.finish_ms += finish_start.elapsed().as_millis() as u64;
    if result.text.trim().is_empty() {
        recover(live, "Речь не распознана".into());
        return Ok(());
    }
    live.text = result.text;
    live.original = result.original;
    let mut warnings = Vec::new();
    if fallback {
        warnings.push("Модель недоступна. Использован TinyASR".to_owned());
    }
    if job.prefs.history
        && !job.trial
        && let Err(e) = app.state::<AppState>().store.lock().unwrap().record_from(
            &result.language,
            live.seconds,
            &live.text,
            live.original.as_deref(),
            &job.source,
        )
    {
        warnings.push(format!("Не удалось сохранить запись. {e}"));
    }
    if job.external {
        let target = job
            .target
            .as_ref()
            .and_then(|pending| pending.recv_timeout(Duration::from_millis(180)).ok());
        match platform::deliver(
            &app.state::<platform::ClipboardState>(),
            target.as_ref(),
            job.prefs.paste,
            &live.text,
        ) {
            Err(e) => warnings.push(format!("Не удалось скопировать. {e}")),
            Ok(Some(note)) => warnings.push(note.into()),
            Ok(None) => {}
        }
    }
    live.note = warnings.join(" ");
    Ok(())
}

// Do not insert, copy or persist unconfirmed text. The user can rescue
// the draft in the main window until the next dictation.
fn recover(live: &mut Live, error: String) {
    if live.trial || live.text.trim().is_empty() {
        live.text.clear();
        live.note = error;
    } else {
        live.recovered = true;
        live.note = "Запись прервана. Черновик в Sona".into();
        live.failure = Some(error);
    }
}

#[test]
fn recovery_preserves_only_non_trial_drafts() {
    for (trial, text, keep) in [
        (false, "words", true),
        (false, " ", false),
        (true, "words", false),
    ] {
        let mut live = Live {
            trial,
            text: text.into(),
            ..Live::default()
        };
        recover(&mut live, "error".into());
        assert_eq!(live.recovered, keep);
        assert_eq!(live.text, if keep { text } else { "" });
        assert_eq!(live.failure.is_some(), keep);
    }
}

fn worker(app: AppHandle, jobs: Receiver<Job>) {
    let directory = if cfg!(debug_assertions) {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models")
    } else {
        match app
            .path()
            .resolve("models", tauri::path::BaseDirectory::Resource)
        {
            Ok(p) => p,
            Err(e) => {
                publish(
                    &app,
                    Live {
                        phase: "failed",
                        note: e.to_string(),
                        ..Live::default()
                    },
                );
                return;
            }
        }
    };
    let load = || {
        let process = recognizer::Worker::spawn(&directory, &app.state::<AppState>().extras)?;
        if app.try_state::<Probe>().is_some() {
            println!("TinyASR worker {}", process.id());
        }
        Ok::<_, String>(process)
    };
    let hidden = std::env::args_os().skip(1).any(|a| a == "--hidden");
    let mut engine = if hidden {
        None
    } else {
        match load() {
            Ok(engine) => Some(engine),
            Err(e) => {
                publish(
                    &app,
                    Live {
                        phase: "failed",
                        note: e,
                        ..Live::default()
                    },
                );
                return;
            }
        }
    };
    publish(
        &app,
        Live {
            phase: "idle",
            ..Live::default()
        },
    );
    let mut last = Instant::now();
    loop {
        let job = match jobs.recv_timeout(Duration::from_secs(if engine.is_none() {
            3600
        } else if app.try_state::<Probe>().is_some() {
            2
        } else {
            10
        })) {
            Ok(job) => job,
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                if engine.is_some() {
                    let state = app.state::<AppState>();
                    let eco = state.store.lock().unwrap().load().is_ok_and(|p| p.eco);
                    let timeout = if app.try_state::<Probe>().is_some() {
                        2
                    } else if eco {
                        10
                    } else {
                        60
                    };
                    if last.elapsed() >= Duration::from_secs(timeout) {
                        engine.take();
                        if app.try_state::<Probe>().is_some() {
                            println!("TinyASR unloaded");
                        }
                        let _ = app.emit_to("main", "model-sleep", true);
                    }
                }
                continue;
            }
        };
        let mut live = Live {
            trial: job.trial,
            glow: job.prefs.glow,
            palette: job.prefs.palette.clone(),
            external: job.external,
            serial: job.serial,
            ..Live::default()
        };
        // An idle helper may have exited (e.g. system memory pressure).
        if engine.as_mut().is_some_and(|worker| !worker.running()) {
            engine.take();
        }
        let slot = &mut engine;
        let handle = &app;
        let factory = &load;
        let activate = move || {
            let slot = slot;
            if slot.is_none() {
                *slot = Some(factory()?);
                let _ = handle.emit_to("main", "model-sleep", false);
            }
            Ok(slot.as_mut().unwrap())
        };
        if let Err(e) = record_loop(&app, activate, &job, &mut live) {
            recover(&mut live, e);
        }
        if engine.as_ref().is_some_and(|e| !e.reusable()) {
            engine.take();
            let _ = app.emit_to("main", "model-sleep", true);
        }
        last = Instant::now();
        live.phase = "idle";
        live.level = 0.;
        let show_note = !live.note.is_empty();
        publish(&app, live);
        if job.external {
            let handle = app.clone();
            let serial = job.serial;
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(if show_note { 2800 } else { 720 }));
                let state = handle.state::<AppState>();
                let hide = {
                    let c = state.control.lock().unwrap();
                    c.live.serial == serial || !c.live.external
                };
                if hide && let Some(w) = handle.get_webview_window("overlay") {
                    let _ = w.hide();
                }
            });
        }
    }
}

#[test]
fn shortcuts_parse_and_repeat_terms_are_rejected() {
    let mut prefs = Preferences::default();
    for key in [
        "Ctrl+Shift+Space",
        "Alt+Shift+Space",
        "Ctrl+Alt+D",
        "Ctrl+Shift+F9",
    ] {
        prefs.shortcut = key.to_owned();
        prefs.validate().unwrap();
        key.parse::<tauri_plugin_global_shortcut::Shortcut>()
            .unwrap();
    }
    prefs.terms = ["ГИТ", "гит"]
        .map(|s| sona::Term {
            language: String::new(),
            spoken: s.into(),
            written: "Git".into(),
        })
        .to_vec();
    assert!(prefs.validate().is_err());
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() == Some(std::ffi::OsStr::new("--asr-worker")) {
        if let (Some(models), Some(extra)) = (args.next(), args.next()) {
            let _ = recognizer::serve(models.as_ref(), extra.as_ref());
        }
        return;
    }
    #[cfg(target_os = "macos")]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--test-brave-paste")) {
        let pid = args
            .next()
            .and_then(|v| v.into_string().ok())
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();
        let token = args
            .next()
            .and_then(|v| v.into_string().ok())
            .unwrap_or_default();
        match platform::test_brave_paste(pid, &token) {
            Ok(()) => println!("Paste command issued"),
            Err(reason) => {
                println!("Skipped: {reason}");
                std::process::exit(2);
            }
        }
        return;
    }
    #[cfg(target_os = "macos")]
    if std::env::args_os()
        .skip(1)
        .any(|a| a == "--microphone-status")
    {
        println!("microphone: {}", platform::microphone_status());
        return;
    }
    #[cfg(target_os = "macos")]
    if std::env::args_os()
        .skip(1)
        .any(|a| a == "--insertion-status")
    {
        println!(
            "accessibility: {}, scoped: {}, full: {}",
            platform::access(),
            platform::scoped(),
            platform::full_access()
        );
        for (name, allowed) in platform::editor_status() {
            println!("{name}: {allowed}");
        }
        return;
    }
    let probe = std::env::args_os().skip(1).any(|a| a == "--self-test");
    let mut builder = tauri::Builder::default();
    if !probe {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if args.iter().any(|a| a == "--toggle") {
                let _ = action(app, "toggle");
            } else {
                show_main(app);
            }
        }));
    }
    // Wayland uses the compositor's shortcut for --toggle, including without XWayland.
    if !platform::wayland() {
        builder = builder.plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    let _ = action(
                        app,
                        if event.state == ShortcutState::Pressed {
                            "press"
                        } else {
                            "release"
                        },
                    );
                })
                .build(),
        );
    }
    builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::Pending::default())
        .plugin(tauri_plugin_autostart::init(
            Default::default(),
            Some(vec!["--hidden"]),
        ))
        .setup(move |app| {
            let mut store = if probe {
                app.manage(Probe(std::sync::atomic::AtomicU8::new(0)));
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(
                        if std::env::args_os().skip(1).any(|a| a == "--measure-idle") {
                            40
                        } else {
                            14
                        },
                    ));
                    eprintln!("Sona self-test timed out");
                    handle.exit(2);
                });
                Store::open(std::path::Path::new(":memory:"))?
            } else {
                let dir = app.path().app_local_data_dir()?;
                std::fs::create_dir_all(&dir)?;
                Store::open(&dir.join("sona.sqlite"))?
            };
            let (prefs, settings_recovered) = store.load_at_startup()?;
            let shortcut_error = if !probe && !platform::wayland() {
                shortcut::register(app.handle(), &prefs.shortcut)
                    .err()
                    .unwrap_or_default()
            } else {
                String::new()
            };
            let (queue, jobs) = bounded(1);
            let extras = if probe {
                std::env::temp_dir().join(format!("sona-probe-{}", std::process::id()))
            } else {
                app.path().app_local_data_dir()?.join("packs")
            };
            app.manage(AppState {
                settings_recovered,
                extras,
                download: Mutex::new(None),
                store: Mutex::new(store),
                control: Mutex::new(Control {
                    updating: false,
                    editing_shortcut: false,
                    live: Live {
                        phase: "loading",
                        ..Live::default()
                    },
                    hold: false,
                    stop: None,
                    shortcut_error,
                }),
                queue,
            });
            app.manage(platform::ClipboardState::default());
            status::setup(app)?;
            if !probe {
                shortcut::sync_backup(app.handle(), &prefs.shortcut);
            }
            if std::env::args_os().skip(1).any(|a| a == "--hidden")
                && let Some(w) = app.get_webview_window("main")
            {
                w.hide()?;
                #[cfg(target_os = "macos")]
                app.handle()
                    .set_activation_policy(tauri::ActivationPolicy::Accessory)?;
            }
            if probe {
                show_overlay(app.handle());
            }
            let handle = app.handle().clone();
            std::thread::spawn(move || worker(handle, jobs));
            Ok(())
        })
        .on_window_event(|w, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if w.label() == "main" {
                    let state = w.state::<AppState>();
                    let local = {
                        let mut c = state.control.lock().unwrap();
                        c.editing_shortcut = false;
                        !c.live.external && !matches!(c.live.phase, "idle" | "failed" | "finishing")
                    };
                    // Do not leave an invisible local microphone recording.
                    // An external session remains controllable from the HUD.
                    if local {
                        let _ = action(w.app_handle(), "stop");
                    }
                }
                let _ = w.hide();
                #[cfg(target_os = "macos")]
                if w.label() == "main" && !w.is_visible().unwrap_or(true) {
                    let _ = w
                        .app_handle()
                        .set_activation_policy(tauri::ActivationPolicy::Accessory);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            mark_entry,
            restore_entry,
            export_text,
            paste_again,
            engine_sizes,
            remove_engine,
            reset_panel,
            drag_panel,
            install_engine,
            install_pack,
            cancel_pack,
            remove_pack,
            ui_ready,
            record,
            import_audio,
            save_preferences,
            shortcut_capture,
            status::set_ui_language,
            updates::check_update,
            updates::install_update,
            set_autostart,
            history,
            audio::microphones,
            edit_entry,
            delete_entry,
            copy_text,
            request_access,
            editor_status,
            open_access
        ])
        .build(tauri::generate_context!())
        .expect("Не удалось запустить Sona")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                show_main(app);
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}

#[test]
fn remove_shared_pack_keeps_data_and_resets_only_missing_languages() {
    let extras = std::env::temp_dir().join(format!(
        "sona-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&extras).unwrap();
    let store = Store::open(std::path::Path::new(":memory:")).unwrap();
    let mut prefs = store.load().unwrap();
    prefs.favorites = vec!["fr".into(), "ru".into()];
    prefs.auto_languages = vec!["de".into(), "uk".into()];
    prefs.mixed_languages = vec!["fr".into(), "de".into()];
    prefs.language = "de".into();
    prefs.terms.push(sona::Term {
        language: "de".into(),
        spoken: "Test".into(),
        written: "TEST".into(),
    });
    store.save(&prefs).unwrap();
    store.record("fr", 2, "Bonjour", None).unwrap();
    std::fs::write(packs::optional("fr-de").unwrap().file(&extras), b"test").unwrap();
    let state = AppState {
        settings_recovered: false,
        extras: extras.clone(),
        store: Mutex::new(store),
        download: Mutex::new(None),
        queue: bounded(1).0,
        control: Mutex::new(Control {
            updating: false,
            editing_shortcut: false,
            live: Live::default(),
            stop: Some(bounded(1).0),
            hold: false,
            shortcut_error: String::new(),
        }),
    };
    assert!(remove_from(&state, "fr-de").is_err());
    state.control.lock().unwrap().stop = None;
    assert!(remove_from(&state, packs::BASE).is_err());
    remove_from(&state, "fr-de").unwrap();
    let store = state.store.lock().unwrap();
    let prefs = store.load().unwrap();
    assert_eq!(prefs.language, "ru");
    assert_eq!(prefs.auto_languages, ["uk"]);
    assert_eq!(prefs.mixed_languages, ["ru", "en"]);
    assert_eq!(prefs.favorites, ["ru"]);
    assert_eq!(prefs.terms.len(), 1);
    assert_eq!(store.history().unwrap().len(), 1);
    std::fs::remove_dir(extras).unwrap();
}

#[cfg(any(target_os = "linux", test))]
fn toggle_command(path: &str) -> String {
    // Quote the portable executable as one argument in desktop shortcut editors.
    format!("'{}' --toggle", path.replace('\'', "'\\''"))
}

#[test]
fn portable_shortcut_quotes_path() {
    assert_eq!(
        toggle_command("/home/Jo's Apps/Sona.AppImage"),
        r"'/home/Jo'\''s Apps/Sona.AppImage' --toggle"
    );
}
