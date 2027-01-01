//! Published TinyASR runtime packs. Only IDs in the embedded manifest can become paths or URLs.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        LazyLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

pub const BASE: &str = "en-ru-uk";
#[derive(Deserialize)]
pub struct Catalog {
    revision: String,
    pub packs: Vec<Pack>,
}
#[derive(Deserialize, Serialize)]
pub struct Pack {
    pub id: String,
    pub codes: Vec<String>,
    pub size: u64,
    sha256: String,
}
pub static CATALOG: LazyLock<Catalog> =
    LazyLock::new(|| serde_json::from_str(include_str!("catalog.json")).expect("pack manifest"));
pub fn known(code: &str) -> bool {
    CATALOG.packs.iter().any(|p| p.has(code))
}
pub fn optional(id: &str) -> Result<&'static Pack, String> {
    CATALOG
        .packs
        .iter()
        .find(|p| p.id == id && id != BASE)
        .ok_or_else(|| "Пакет недоступен для изменения.".into())
}
impl Pack {
    pub fn has(&self, code: &str) -> bool {
        self.codes.iter().any(|c| c == code)
    }
    pub fn file(&self, dir: &Path) -> PathBuf {
        dir.join(format!("{}.tzf", self.id))
    }
}
pub fn installed(dir: &Path) -> BTreeMap<String, u64> {
    CATALOG
        .packs
        .iter()
        .filter(|p| p.id != BASE)
        .filter_map(|p| {
            let m = fs::metadata(p.file(dir)).ok()?;
            (m.is_file() && m.len() > 0).then(|| (p.id.clone(), m.len()))
        })
        .collect()
}
pub fn available(ids: &BTreeMap<String, u64>) -> Vec<String> {
    let mut out = vec![];
    for pack in &CATALOG.packs {
        if pack.id == BASE || ids.contains_key(&pack.id) {
            for code in &pack.codes {
                if !out.contains(code) {
                    out.push(code.clone())
                }
            }
        }
    }
    out
}

// A spoken language does not identify its writing system. Keep model order.
// TinyLID has separate class labels for the two Kurdish varieties.
pub fn default_candidates(available: Vec<String>) -> Vec<String> {
    let mut families = std::collections::HashSet::new();
    available
        .into_iter()
        .filter(|c| {
            let family = if c.starts_with("ku-") {
                c.as_str()
            } else {
                c.split(['-', '_']).next().unwrap()
            };
            families.insert(family.to_owned())
        })
        .collect()
}

fn checksum(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn verify(archive: &[u8], pack: &Pack) -> Result<(), String> {
    if archive.len() as u64 != pack.size || checksum(archive) != pack.sha256 {
        return Err("Проверка целостности не пройдена. Скачай пакет ещё раз.".into());
    }
    Ok(())
}

pub fn install(
    dir: &Path,
    pack: &Pack,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u8),
) -> Result<(), String> {
    let check = || {
        if cancel.load(Ordering::Relaxed) {
            Err("Загрузка отменена.".to_string())
        } else {
            Ok(())
        }
    };
    check()?;
    let output = pack.file(dir);
    // A zero-byte file is absent from installed(). Allow a verified download
    // to replace it at rename time, without removing any data up front.
    if output.exists() && !fs::symlink_metadata(&output).is_ok_and(|m| m.is_file() && m.len() == 0)
    {
        return Err("Пакет уже установлен.".into());
    }
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let url = format!(
        "https://huggingface.co/TelegramMessenger/TinyASR/resolve/{}/models/{}.tzf.gz",
        CATALOG.revision, pack.id
    );
    let config = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(600)))
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_per_read(Some(Duration::from_secs(35)))
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let mut response = agent.get(&url).call().map_err(|e| {
        format!("Не удалось скачать пакет. Проверь подключение к Hugging Face. ({e})")
    })?;
    let mut source = response.body_mut().as_reader().take(pack.size + 1);
    let mut bytes = Vec::with_capacity(pack.size as usize);
    let mut buffer = [0; 64 * 1024];
    let mut last = 0;
    loop {
        check()?;
        let n = source
            .read(&mut buffer)
            .map_err(|_| "Загрузка прервалась. Попробуй ещё раз.")?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buffer[..n]);
        let percent = (bytes.len() as u64 * 97 / pack.size) as u8;
        if percent != last {
            progress(percent);
            last = percent;
        }
    }
    check()?;
    verify(&bytes, pack)?;
    progress(98);
    let tmp = output.with_extension("tzf.part");
    let mut write = || -> Result<(), String> {
        let mut dest = fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut decoder = flate2::read::GzDecoder::new(bytes.as_slice());
        let mut total = 0;
        loop {
            check()?;
            let n = decoder
                .read(&mut buffer)
                .map_err(|_| "Ошибка распаковки модели.")?;
            if n == 0 {
                break;
            }
            total += n;
            if total > 128 * 1024 * 1024 {
                return Err("Неожиданный размер модели.".into());
            }
            dest.write_all(&buffer[..n])
                .map_err(|e| format!("Ошибка записи пакета. {e}"))?;
        }
        dest.sync_all().map_err(|e| e.to_string())?;
        drop(dest);
        check()?;
        fs::rename(&tmp, &output).map_err(|e| e.to_string())
    };
    let result = write();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "downloads one TinyASR pack from Hugging Face"]
    fn install_over_empty_pack() {
        let dir = std::env::temp_dir().join(format!("sona-pack-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let pack = optional("fr-de").unwrap();
        fs::write(pack.file(&dir), []).unwrap();
        let mut steps = vec![];
        let result = install(&dir, pack, &AtomicBool::new(false), |n| steps.push(n));
        let languages = available(&installed(&dir));
        fs::remove_dir_all(&dir).unwrap();
        result.unwrap();
        assert!(languages.contains(&"fr".into()) && languages.contains(&"de".into()));
        assert_eq!(steps.last(), Some(&98));
    }
    #[test]
    fn catalog_and_integrity() {
        let mut ids = std::collections::BTreeSet::new();
        for p in &CATALOG.packs {
            assert!(
                ids.insert(p.id.clone())
                    && p.id.bytes().all(|c| c.is_ascii_lowercase() || c == b'-')
            );
            assert_eq!(p.sha256.len(), 64);
            assert!(!p.codes.is_empty());
        }
        assert_eq!(ids.len(), 38);
        let all = available(&ids.iter().map(|id| (id.clone(), 1)).collect());
        assert_eq!(all.len(), 94);
        let detected = default_candidates(all);
        assert!(detected.iter().any(|c| c == "uz-Latn"));
        assert!(!detected.iter().any(|c| c == "uz-Cyrl"));
        assert_eq!(detected.iter().filter(|c| c.starts_with("ku-")).count(), 2);
        assert!(optional(BASE).is_err() && optional("../escape").is_err());
        let mut packs = BTreeMap::new();
        packs.insert("fr-de".into(), 123);
        assert_eq!(available(&packs).len(), 5);
        let test = Pack {
            id: "test".into(),
            codes: vec![],
            size: 3,
            sha256: checksum(b"abc"),
        };
        assert!(verify(b"abc", &test).is_ok());
        assert!(verify(b"abd", &test).is_err());
        assert!(verify(b"ab", &test).is_err());
    }
}
