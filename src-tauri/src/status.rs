use tauri::{
    AppHandle, Manager,
    menu::{MenuBuilder, MenuItem},
    tray::TrayIconBuilder,
};

use std::sync::atomic::{AtomicBool, Ordering};
struct Toggle(
    MenuItem<tauri::Wry>,
    tauri::menu::Menu<tauri::Wry>,
    AtomicBool,
);

#[tauri::command]
pub fn set_ui_language(app: AppHandle, english: bool) -> tauri::Result<()> {
    let Some(tray) = app.try_state::<Toggle>() else {
        return Ok(());
    };
    tray.2.store(english, Ordering::Relaxed);
    for (id, ru, en) in [
        ("open", "Открыть Sona", "Open Sona"),
        ("preferences", "Настройки…", "Settings…"),
        ("updates", "Проверить обновления…", "Check for Updates…"),
        ("quit", "Выйти из Sona", "Quit Sona"),
    ] {
        if let Some(tauri::menu::MenuItemKind::MenuItem(item)) = tray.1.get(id) {
            item.set_text(if english { en } else { ru })?;
        }
    }
    let phase = app
        .state::<super::AppState>()
        .control
        .lock()
        .unwrap()
        .live
        .phase;
    update(&app, phase);
    Ok(())
}

// Transparent, antialiased 2× mask matching the five slanted strokes of Sona.
// AppKit chooses white or dark ink to match the menu bar and its selection.
#[cfg(target_os = "macos")]
fn template() -> tauri::image::Image<'static> {
    const N: u32 = 36;
    let mut pixels = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let dy = y as f32 + 0.5 - 18.;
            let dx = x as f32 + 0.5 - 18. + dy * 0.14;
            let mut coverage = 0f32;
            for (i, (center, half)) in [(1., 3.), (1., 9.), (0., 14.), (-1., 9.), (-1., 3.)]
                .into_iter()
                .enumerate()
            {
                let d = (dx - (i as f32 - 2.) * 7.).hypot(((dy - center).abs() - half).max(0.));
                coverage = coverage.max((2.8 - d).clamp(0., 1.));
            }
            pixels.extend_from_slice(&[255, 255, 255, (coverage * 255.) as u8]);
        }
    }
    tauri::image::Image::new_owned(pixels, N, N)
}

pub fn setup(app: &tauri::App) -> tauri::Result<()> {
    let toggle = MenuItem::with_id(app, "toggle", "Preparing…", false, None::<&str>)?;
    let menu = MenuBuilder::new(app)
        .item(&toggle)
        .separator()
        .text("open", "Open Sona")
        .text("preferences", "Settings…")
        .text("updates", "Check for Updates…")
        .separator()
        .text("quit", "Quit Sona")
        .build()?;
    let tray = TrayIconBuilder::with_id("sona");
    #[cfg(target_os = "macos")]
    let tray = tray.icon_templated(template());
    #[cfg(not(target_os = "macos"))]
    let tray = tray.icon(app.default_window_icon().unwrap().clone());
    tray.tooltip("Sona")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => super::show_main(app),
            "preferences" => {
                super::show_main(app);
                use tauri::Emitter;
                let _ = app.emit_to("main", "show-settings", ());
            }
            "updates" => {
                super::show_main(app);
                use tauri::Emitter;
                let _ = app.emit_to("main", "check-updates", ());
            }
            "toggle" => {
                if super::action(app, "toggle").is_err() {
                    super::show_main(app)
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    app.manage(Toggle(toggle, menu, AtomicBool::new(true)));
    Ok(())
}

pub fn update(app: &AppHandle, phase: &str) {
    let (label, enabled) = match phase {
        "idle" => ("Начать диктовку", true),
        "starting" | "recording" => ("Завершить диктовку", true),
        "importing" | "finishing" => ("Распознавание…", false),
        "failed" => ("Диктовка недоступна", false),
        _ => ("Подготовка…", false),
    };
    let Some(tray) = app.try_state::<Toggle>() else {
        return;
    };
    let item = &tray.0;
    let label = if tray.2.load(Ordering::Relaxed) {
        match phase {
            "idle" => "Start dictation",
            "starting" | "recording" => "Stop dictation",
            "importing" | "finishing" => "Transcribing…",
            "failed" => "Dictation unavailable",
            _ => "Preparing…",
        }
    } else {
        label
    };
    let _ = item.set_text(label);
    let _ = item.set_enabled(enabled);
}
