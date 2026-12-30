use cpal::{
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use crossbeam_channel::{Receiver, Sender, bounded};

/// Listing devices never opens an audio input stream.
#[tauri::command]
pub async fn microphones() -> Result<Vec<String>, String> {
    let devices = cpal::default_host()
        .input_devices()
        .map_err(|e| e.to_string())?;
    let mut names: Vec<_> = devices
        .filter_map(|d| d.name().ok())
        .filter(|s| !s.trim().is_empty())
        .collect();
    names.sort();
    names.dedup();
    Ok(names)
}

pub struct Capture {
    pub rate: u32,
    pub frames: Receiver<Vec<f32>>,
    pub errors: Receiver<String>,
    stream: Stream,
}
impl Capture {
    pub fn open(preferred: &str) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = if preferred.is_empty() {
            host.default_input_device()
                .ok_or("Подключи микрофон и повтори запись.")?
        } else {
            host.input_devices()
                .map_err(|e| e.to_string())?
                .find(|d| d.name().is_ok_and(|name| name == preferred))
                .ok_or("Микрофон отключён. Выбери другой в меню микрофона.")?
        };
        let input = device
            .default_input_config()
            .map_err(|e| format!("Микрофон недоступен. {e}"))?;
        let rate = input.sample_rate().0;
        let (samples, frames) = bounded(256);
        let (error, errors) = bounded(1);
        let config = input.config();
        macro_rules! typed {
            ($t:ty) => {
                build::<$t>(&device, &config, samples, error)?
            };
        }
        let stream = match input.sample_format() {
            SampleFormat::F32 => typed!(f32),
            SampleFormat::I16 => typed!(i16),
            SampleFormat::U16 => typed!(u16),
            SampleFormat::I32 => typed!(i32),
            SampleFormat::U32 => typed!(u32),
            SampleFormat::F64 => typed!(f64),
            SampleFormat::I8 => typed!(i8),
            SampleFormat::U8 => typed!(u8),
            other => {
                return Err(format!(
                    "Микрофон использует неподдерживаемый формат {other}"
                ));
            }
        };
        Ok(Self {
            rate,
            frames,
            errors,
            stream,
        })
    }
    pub fn start(&self) -> Result<(), String> {
        self.stream.play().map_err(|e| e.to_string())
    }
    pub fn drain(self) -> Result<Vec<Vec<f32>>, String> {
        drop(self.stream);
        // A release can race with a disconnect or overflow. Never paste a
        // truncated result merely because the stop channel won selection.
        if let Ok(error) = self.errors.try_recv() {
            return Err(error);
        }
        Ok(self.frames.try_iter().collect())
    }
}

fn build<T>(
    device: &Device,
    config: &StreamConfig,
    tx: Sender<Vec<f32>>,
    error: Sender<String>,
) -> Result<Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let count = config.channels as usize;
    let overflow = error.clone();
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                let mono = data
                    .chunks_exact(count)
                    .map(|frame| {
                        frame.iter().map(|&s| s.to_sample::<f32>()).sum::<f32>() / count as f32
                    })
                    .collect();
                if tx.try_send(mono).is_err() {
                    let _ = overflow.try_send("Обработка не успевает за микрофоном".into());
                }
            },
            move |e| {
                let _ = error.try_send(format!("Микрофон отключён. {e}"));
            },
            None,
        )
        .map_err(|e| format!("Не удалось открыть микрофон. {e}"))
}

// A short, soft chirp with a rounded attack. Render on the output device
// separately so a muted or missing speaker can never stall recognition.
fn chirp(t: f32, start: bool) -> f32 {
    let x = t / 0.125;
    if !(0.0..1.0).contains(&x) {
        return 0.;
    }
    let frequency = if start {
        440. + x * 175.
    } else {
        715. - x * 158.
    };
    let phase = std::f32::consts::TAU * t * frequency;
    let envelope = (x * 20.).min(1.) * (1. - x).powi(3);
    (phase.sin() + 0.12 * (phase * 2.01).sin()) * 0.115 * envelope
}

pub fn cue(start: bool) {
    std::thread::spawn(move || {
        let Some(device) = cpal::default_host().default_output_device() else {
            return;
        };
        let Ok(cfg) = device.default_output_config() else {
            return;
        };
        match cfg.sample_format() {
            SampleFormat::F32 => play::<f32>(device, cfg.config(), start),
            SampleFormat::I16 => play::<i16>(device, cfg.config(), start),
            SampleFormat::U16 => play::<u16>(device, cfg.config(), start),
            SampleFormat::I32 => play::<i32>(device, cfg.config(), start),
            SampleFormat::F64 => play::<f64>(device, cfg.config(), start),
            _ => {}
        }
    });
}

fn play<T: SizedSample + FromSample<f32>>(device: Device, cfg: StreamConfig, start: bool) {
    let rate = cfg.sample_rate.0 as f32;
    let channels = cfg.channels as usize;
    let mut index = 0u32;
    let (sent, received) = bounded(1);
    let stream = device.build_output_stream(
        &cfg,
        move |buffer: &mut [T], _| {
            for frame in buffer.chunks_mut(channels) {
                frame.fill(T::from_sample(chirp(index as f32 / rate, start)));
                index += 1;
            }
            if index as f32 >= rate * 0.2 {
                let _ = sent.try_send(());
            }
        },
        |_| {},
        None,
    );
    if let Ok(stream) = stream
        && stream.play().is_ok()
    {
        let _ = received.recv_timeout(std::time::Duration::from_secs(1));
    }
}

#[test]
fn cues_are_distinct_bounded_and_fade_out() {
    for start in [false, true] {
        assert_eq!(chirp(0., start), 0.);
        assert_eq!(chirp(0.125, start), 0.);
        let peak = (0..6000)
            .map(|i| chirp(i as f32 / 48000., start).abs())
            .fold(0., f32::max);
        assert!(peak > 0.05 && peak < 0.14);
    }
    assert_ne!(chirp(0.01, true), chirp(0.01, false));
}

// Instant may stop while the computer sleeps. Wall time detects discontinuities
// even if the device resumes delivering samples before the next poll.
pub struct Continuity(std::time::SystemTime);
impl Continuity {
    pub fn new() -> Self {
        Self(std::time::SystemTime::now())
    }
    pub fn check(&mut self, now: std::time::SystemTime) -> Result<(), String> {
        let gap = now.duration_since(self.0);
        self.0 = now;
        if gap.is_ok_and(|d| d < std::time::Duration::from_secs(5)) {
            Ok(())
        } else {
            Err("Запись прервана после паузы системы. Начни заново.".into())
        }
    }
}

#[test]
fn sleep_or_clock_jump_interrupts_capture() {
    use std::time::{Duration, SystemTime};
    let t = SystemTime::now();
    let mut c = Continuity(t);
    assert!(c.check(t + Duration::from_millis(250)).is_ok());
    assert!(c.check(t + Duration::from_secs(15)).is_err());
    assert!(c.check(t).is_err());
}
