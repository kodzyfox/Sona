// Download only the platform-specific uv executable, using pinned PyPI hashes.
use sha2::{Digest, Sha256};
use std::{
    io::{Cursor, Read},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
pub fn bootstrap(root: &Path, cancel: &AtomicBool) -> Result<PathBuf, String> {
    let bin = if cfg!(windows) { "uv.exe" } else { "uv" };
    let path = root.join(format!("0.11.26-{bin}"));
    if path.is_file() {
        return Ok(path);
    }
    let manifest: std::collections::BTreeMap<String, [String; 2]> =
        serde_json::from_str(include_str!("uv.json")).unwrap();
    let [url, hash] = manifest
        .get(&format!(
            "{}-{}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ))
        .ok_or("Платформа не поддерживается.")?;
    let error = "Не удалось загрузить установщик. Проверь подключение к PyPI.";
    let mut res = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .https_only(true)
            .timeout_global(Some(std::time::Duration::from_secs(180)))
            .build(),
    )
    .get(url.as_str())
    .call()
    .map_err(|_| error)?;
    let mut bytes = Vec::new();
    let mut stream = res.body_mut().as_reader().take(64 * 1024 * 1024);
    let mut buf = [0; 65536];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Загрузка отменена".into());
        }
        let n = stream.read(&mut buf).map_err(|_| error)?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
    }
    if Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()
        != *hash
    {
        return Err("Ошибка проверки установщика.".into());
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| error)?;
    let name = zip
        .file_names()
        .find(|f| f.ends_with(&format!(".data/scripts/{bin}")))
        .ok_or(error)?
        .to_owned();
    let mut file = zip.by_name(&name).map_err(|_| error)?;
    let tmp = path.with_extension("part");
    let mut write = || -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        std::io::copy(&mut file, &mut f)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            f.set_permissions(std::fs::Permissions::from_mode(0o700))?;
        }
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, &path)
    };
    (write)().map_err(|e| e.to_string())?;
    Ok(path)
}
