// 48 kHz mono f32le input, chunked like a microphone.
use sona::Engine;
use std::{path::Path, time::Instant};

fn main() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("models");
    let extra = std::env::var_os("SONA_PACKS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| dir.clone());
    let engine = Engine::with_packs(&dir, &extra)?;
    let mode = std::env::var("SONA_LANG").unwrap_or_else(|_| "auto".into());
    let pause: u8 = std::env::var("SONA_AUTO_STOP")
        .unwrap_or_else(|_| "0".into())
        .parse()
        .map_err(|_| "SONA_AUTO_STOP must be a number of seconds")?;
    for arg in std::env::args().skip(1) {
        let bytes = std::fs::read(arg).map_err(|e| e.to_string())?;
        let samples: Vec<_> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        let started = Instant::now();
        let candidates = std::env::var("SONA_CANDIDATES").unwrap_or_else(|_| {
            if mode == "mixed" {
                "ru,en".into()
            } else {
                "ru,en,uk".into()
            }
        });
        let mut d = engine.begin_processed(
            48000,
            &mode,
            vec![],
            candidates.split(',').map(String::from).collect(),
            sona::Processing {
                denoise: std::env::var_os("SONA_DENOISE").is_some(),
                smart_numbers: true,
                tech_terms: true,
                second_pass: false,
            },
        )?;
        let mut partial = false;
        for (i, chunk) in samples.chunks(960).enumerate() {
            partial |= !d.push(chunk)?.is_empty();
            if d.should_stop(pause) {
                println!("Auto-stop: {:.2}s", (i + 1) as f32 * 0.02);
                break;
            }
        }
        let before = Instant::now();
        let result = d.finish_with(true, true)?;
        if let Some(original) = result.original {
            println!("Original: {original}");
        }
        let (text, lang) = (result.text, result.language);
        println!(
            "{lang} ({:.1}s, partial={partial}, total={:?}, finish={:?}) {text}",
            samples.len() as f32 / 48000.,
            started.elapsed(),
            before.elapsed()
        );
        if text.is_empty() {
            return Err("No speech".into());
        }
    }
    Ok(())
}
