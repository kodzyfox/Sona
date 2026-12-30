// A Ctrl hold is observational. Windows still receives Ctrl and its shortcuts.
// A tap or additional input during the initial delay disarms it until key-up.
use std::time::{Duration, Instant};
#[derive(Default)]
enum Hold {
    #[default]
    Ready,
    Pending(Instant, u32),
    Ignored,
    Active,
}

impl Hold {
    fn sample(&mut self, now: Instant, down: bool, input: Option<u32>) -> Option<bool> {
        if !down {
            let release = matches!(self, Self::Active);
            *self = Self::Ready;
            return release.then_some(false);
        }
        match (&*self, input) {
            (Self::Ready, Some(stamp)) => *self = Self::Pending(now, stamp),
            (Self::Pending(start, first), Some(stamp)) if *first == stamp => {
                if now.duration_since(*start) >= Duration::from_millis(250) {
                    *self = Self::Active;
                    return Some(true);
                }
            }
            (Self::Active, _) => (),
            _ => *self = Self::Ignored,
        }
        None
    }
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    static LEFT: AtomicUsize = AtomicUsize::new(0);
    static RIGHT: AtomicUsize = AtomicUsize::new(0);

    pub fn monitor(app: &tauri::AppHandle, key: &str, enabled: bool) -> Result<(), String> {
        let (flag, code) = if key == "ControlRight" {
            (&RIGHT, VK_RCONTROL)
        } else {
            (&LEFT, VK_LCONTROL)
        };
        if !enabled {
            flag.fetch_add(1, Ordering::AcqRel);
            return Ok(());
        }
        let generation = flag.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        let app = app.clone();
        std::thread::Builder::new()
            .name("sona-ctrl".into())
            .spawn(move || {
                let mut hold = Hold::Ignored; // Wait for release if still held during setup.
                while flag.load(Ordering::Acquire) == generation {
                    let down = unsafe { GetAsyncKeyState(code.into()) } < 0;
                    let stamp = if down && matches!(hold, Hold::Ready | Hold::Pending(..)) {
                        let mut info = LASTINPUTINFO {
                            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
                            dwTime: 0,
                        };
                        (unsafe { GetLastInputInfo(&mut info) } != 0).then_some(info.dwTime)
                    } else {
                        None
                    };
                    if let Some(press) = hold.sample(Instant::now(), down, stamp) {
                        if flag.load(Ordering::Acquire) == generation {
                            let _ = crate::action(&app, if press { "press" } else { "release" });
                        }
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
            })
            .map_err(|_| {
                flag.fetch_add(1, Ordering::AcqRel);
                "Не удалось подключить Ctrl."
            })?;
        Ok(())
    }
}
#[cfg(windows)]
pub use native::monitor;

#[test]
fn only_uninterrupted_holds_trigger() {
    let start = Instant::now();
    let mut state = Hold::default();
    let mut sample = |ms, down, stamp| state.sample(start + Duration::from_millis(ms), down, stamp);
    assert_eq!(sample(0, true, Some(1)), None);
    assert_eq!(sample(100, false, None), None);
    assert_eq!(sample(200, true, Some(2)), None);
    assert_eq!(sample(300, true, Some(3)), None);
    assert_eq!(sample(500, true, Some(3)), None);
    assert_eq!(sample(550, false, None), None);
    assert_eq!(sample(600, true, Some(4)), None);
    assert_eq!(sample(850, true, Some(4)), Some(true));
    assert_eq!(sample(900, true, None), None);
    assert_eq!(sample(950, false, None), Some(false));
    assert_eq!(sample(1000, false, None), None);
}
