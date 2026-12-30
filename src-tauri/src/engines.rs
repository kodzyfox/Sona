// Optional final passes use a private environment, never the system Python.
// No Python dependency, extra PCM buffer or network access on the TinyASR path.
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub const KINDS: [&str; 3] = ["whisper-small", "whisper-turbo", "parakeet"];
const SCRIPT: &str = include_str!("offline_asr.py");
pub fn valid(kind: &str) -> bool {
    KINDS.contains(&kind)
}
pub fn installed(root: &Path) -> Vec<&'static str> {
    KINDS
        .into_iter()
        .filter(|kind| python(root).is_file() && root.join(kind).join("ready").is_file())
        .collect()
}
fn python(root: &Path) -> PathBuf {
    root.join(if cfg!(windows) {
        "runtime/Scripts/python.exe"
    } else {
        "runtime/bin/python"
    })
}
fn command(path: &Path) -> Command {
    let mut cmd = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd
}
fn helper(root: &Path, kind: &str, mode: &str, lang: &str) -> Command {
    let mut cmd = command(&python(root));
    cmd.args(["-I", "-c", SCRIPT, kind, mode, lang])
        .env("HF_HOME", root.join(kind))
        .env("HF_HUB_DISABLE_TELEMETRY", "1")
        .env("HF_HUB_DISABLE_IMPLICIT_TOKEN", "1")
        .env("HF_HUB_DISABLE_XET", "1")
        .env_remove("HF_HUB_CACHE")
        .env_remove("HUGGINGFACE_HUB_CACHE");
    cmd
}
fn wait(child: &mut std::process::Child, cancel: &AtomicBool, seconds: u64) -> bool {
    let start = Instant::now();
    while !cancel.load(Ordering::Relaxed) && start.elapsed() < Duration::from_secs(seconds) {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}
pub fn install(root: &Path, kind: &str, cancel: &AtomicBool) -> Result<(), String> {
    if !valid(kind) {
        return Err("Неизвестная модель".into());
    }
    if installed(root).contains(&kind) {
        return Ok(());
    }
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let uv = crate::runtime::bootstrap(root, cancel)?;
    let run = |cmd: &mut Command| -> Result<(), String> {
        if cancel.load(Ordering::Relaxed) {
            return Err("Загрузка отменена".into());
        }
        let mut child = cmd
            .spawn()
            .map_err(|_| "Не удалось запустить установщик модели.")?;
        if wait(&mut child, cancel, 1800) {
            Ok(())
        } else if cancel.load(Ordering::Relaxed) {
            Err("Загрузка отменена".into())
        } else {
            Err("Не удалось установить модель. Проверь интернет и свободное место.".into())
        }
    };
    let folder = root.join(kind);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let new_runtime = !python(root).is_file();
    if new_runtime {
        run(command(&uv)
            .env("UV_PYTHON_INSTALL_DIR", root.join("python"))
            .args([
                "--no-config",
                "--managed-python",
                "venv",
                "--python",
                "3.11",
            ])
            .arg(root.join("runtime")))?;
    }
    if new_runtime || !root.join("dependencies-v1").is_file() {
        run(command(&uv)
            .args(["--no-config", "pip", "install", "--python"])
            .arg(python(root))
            .args([
                "--only-binary",
                ":all:",
                "faster-whisper==1.2.1",
                "onnx-asr[cpu,hub]==0.13.0",
            ]))?;
        std::fs::write(root.join("dependencies-v1"), b"1").map_err(|e| e.to_string())?;
    }
    run(&mut helper(root, kind, "setup", "ru"))?;
    run(&mut helper(root, kind, "verify", "ru"))?;
    std::fs::write(folder.join("ready"), b"1").map_err(|e| e.to_string())
}

pub fn recognize(root: &Path, kind: &str, lang: &str, pcm: &[f32]) -> Option<String> {
    if !installed(root).contains(&kind) || !matches!(lang, "ru" | "en" | "uk") || pcm.is_empty() {
        return None;
    }
    let mut child = helper(root, kind, "recognize", lang)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut input = child.stdin.take()?;
    let output = child.stdout.take()?;
    std::thread::scope(|s| {
        let writer = s.spawn(move || {
            for chunk in pcm.chunks(8192) {
                let bytes: Vec<_> = chunk.iter().flat_map(|x| x.to_le_bytes()).collect();
                input.write_all(&bytes)?;
            }
            Ok::<_, std::io::Error>(())
        });
        let reader = s.spawn(move || {
            let mut text = String::new();
            output.take(1024 * 1024).read_to_string(&mut text)?;
            Ok::<_, std::io::Error>(text)
        });
        if !wait(
            &mut child,
            &AtomicBool::new(false),
            30 + pcm.len() as u64 / 8000,
        ) {
            return None;
        }
        writer.join().ok()?.ok()?;
        reader.join().ok()?.ok().filter(|v| !v.trim().is_empty())
    })
}

#[test]
fn rejects_unknown_or_missing_engine() {
    assert!(!valid("../runtime"));
    assert!(recognize(Path::new("missing"), "whisper-small", "en", &[0.; 160]).is_none());
}

#[test]
#[ignore = "requires model caches and a synthetic 16 kHz PCM fixture"]
fn smoke_test() {
    let root = PathBuf::from(std::env::var_os("SONA_TEST_ENGINES").unwrap());
    let bytes = std::fs::read(root.join("en.f32")).unwrap();
    let pcm: Vec<_> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    for kind in KINDS {
        install(&root, kind, &AtomicBool::new(false)).unwrap();
        let text = recognize(&root, kind, "en", &pcm).expect(kind);
        println!("{kind}: {text}");
        assert!(text.contains("project notes"));
    }
}

pub fn size(path: &Path) -> u64 {
    let Ok(meta) = path.symlink_metadata() else {
        return 0;
    };
    if meta.is_symlink() {
        return 0;
    }
    if meta.is_file() {
        return meta.len();
    }
    std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| size(&e.path()))
        .sum()
}
#[test]
#[ignore = "uses the pinned bootstrap and a temporary runtime"]
fn installer_probe() {
    let root = PathBuf::from(std::env::var_os("SONA_INSTALL_TEST").unwrap());
    install(&root, "whisper-small", &AtomicBool::new(false)).unwrap();
    assert!(installed(&root).contains(&"whisper-small"));
}
