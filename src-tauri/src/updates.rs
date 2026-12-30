use super::{AppState, Probe};
use std::{sync::Mutex, time::Duration};
use tauri::{Manager, WebviewWindow};
use tauri_plugin_updater::{Update, UpdaterExt};

#[derive(Default)]
pub struct Pending(Mutex<Option<Update>>);

fn allowed(url: &tauri::Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("github.com")
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.path().starts_with("/kodzyfox/Sona/releases/download/")
}

fn compatible(package: &str, filename: &str) -> bool {
    match package {
        "deb" => filename.ends_with(".deb"),
        "appimage" => filename.ends_with(".AppImage"),
        "app" => filename.ends_with(".app.tar.gz"),
        "nsis" => filename.ends_with(".exe"),
        _ => false,
    }
}

fn current_package() -> &'static str {
    #[cfg(target_os = "linux")]
    {
        use tauri::utils::{config::BundleType, platform::bundle_type};
        return match bundle_type() {
            Some(BundleType::Deb) => "deb",
            Some(BundleType::AppImage) => "appimage",
            _ => "unknown",
        };
    }
    #[cfg(target_os = "macos")]
    return "app";
    #[cfg(windows)]
    return "nsis";
}

fn no_releases_yet() -> bool {
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .https_only(true)
            .timeout_global(Some(Duration::from_secs(8)))
            .build(),
    );
    let Ok(mut response) = agent
        .get("https://api.github.com/repos/kodzyfox/Sona/releases?per_page=1")
        .header("User-Agent", "Sona-Updater")
        .call()
    else {
        return false;
    };
    response
        .body_mut()
        .with_config()
        .limit(1024)
        .read_to_string()
        .is_ok_and(|s| s.trim() == "[]")
}

#[tauri::command]
pub async fn check_update(window: WebviewWindow) -> Result<Option<String>, &'static str> {
    if window.label() != "main" || window.try_state::<Probe>().is_some() {
        return Err("disabled");
    }
    let updater = window
        .app_handle()
        .updater_builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|_| "config")?;
    let result = match updater.check().await {
        Ok(value) => value,
        // Missing latest.json is normal only before the first release.
        Err(tauri_plugin_updater::Error::ReleaseNotFound) => {
            if tauri::async_runtime::spawn_blocking(no_releases_yet)
                .await
                .unwrap_or(false)
            {
                None
            } else {
                return Err("unpublished");
            }
        }
        Err(
            tauri_plugin_updater::Error::TargetNotFound(_)
            | tauri_plugin_updater::Error::TargetsNotFound(_),
        ) => return Err("platform"),
        Err(_) => return Err("network"),
    };
    if let Some(update) = &result
        && (!allowed(&update.download_url) || update.signature.trim().is_empty())
    {
        return Err("invalid");
    }
    if let Some(update) = &result
        && !compatible(current_package(), update.download_url.path())
    {
        return Err("platform");
    }
    let version = result.as_ref().map(|u| u.version.clone());
    *window.state::<Pending>().0.lock().unwrap() = result;
    Ok(version)
}

#[tauri::command]
pub async fn install_update(
    window: WebviewWindow,
    version: String,
    progress: tauri::ipc::Channel<u8>,
) -> Result<(), &'static str> {
    if window.label() != "main" || window.try_state::<Probe>().is_some() {
        return Err("disabled");
    }
    let mut update = window
        .state::<Pending>()
        .0
        .lock()
        .unwrap()
        .as_ref()
        .filter(|u| u.version == version)
        .cloned()
        .ok_or("expired")?;
    update.timeout = Some(Duration::from_secs(240));
    let state = window.state::<AppState>();
    {
        let download = state.download.lock().unwrap();
        let mut c = state.control.lock().unwrap();
        if download.is_some()
            || c.updating
            || c.stop.is_some()
            || !matches!(c.live.phase, "idle" | "failed")
        {
            return Err("busy");
        }
        c.updating = true;
    }
    let mut received = 0u64;
    let mut last = 0;
    let result = update
        .download_and_install(
            |bytes, total| {
                received += bytes as u64;
                if let Some(size) = total.filter(|n| *n > 0) {
                    let percent = (received.saturating_mul(100) / size).min(99) as u8;
                    if percent > last {
                        last = percent;
                        let _ = progress.send(percent);
                    }
                }
            },
            || {
                let _ = progress.send(100);
            },
        )
        .await;
    if result.is_err() {
        state.control.lock().unwrap().updating = false;
        return Err("install");
    }
    window.app_handle().request_restart();
    Ok(())
}

#[test]
fn restrict_assets_to_release_repository() {
    let valid = "https://github.com/kodzyfox/Sona/releases/download/v1.1.0/Sona.tar.gz";
    for (url, expected) in [
        (valid.to_string(), true),
        (valid.replace("https:", "http:"), false),
        (valid.replace("github.com", "github.com.example.org"), false),
        (valid.replace("kodzyfox", "other"), false),
        (valid.replace("github.com", "github.com:9090"), false),
    ] {
        assert_eq!(allowed(&url.parse().unwrap()), expected);
    }
}

#[test]
fn match_installer_to_installed_package() {
    let formats = [
        ("app", "Sona.app.tar.gz"),
        ("nsis", "Sona.exe"),
        ("deb", "sona.deb"),
        ("appimage", "Sona.AppImage"),
    ];
    for (installed, _) in formats {
        for (target, name) in formats {
            assert_eq!(compatible(installed, name), installed == target);
        }
    }
    assert!(!compatible("unknown", "Sona.AppImage"));
}
