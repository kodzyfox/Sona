// One state per recording, after resampling to mono 16 kHz.
#[derive(Default)]
pub(super) struct Filter {
    previous: f32,
    output: f32,
    gain: Option<f32>,
}
impl Filter {
    pub fn high_pass(&mut self, frame: &mut [f32]) {
        for x in frame {
            // Single-pole DC/rumble filter, cutoff near 80 Hz.
            self.output = 0.969 * (self.output + *x - self.previous);
            self.previous = *x;
            *x = self.output;
        }
    }

    pub fn attenuate(&mut self, frame: &mut [f32], probability: f32) {
        // Fast attack, slower decay. Never hard-mute consonants.
        let gain = self.gain.get_or_insert(1.);
        let target = 0.35 + 0.65 * (probability * 5.).clamp(0., 1.);
        for x in frame {
            *gain += (target - *gain) * if target > *gain { 0.02 } else { 0.00055 };
            *x *= *gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_dc_and_recovers_gain() {
        let mut f = Filter::default();
        let mut signal = [0.1; 512];
        f.high_pass(&mut signal);
        assert!(signal[511].abs() < 0.001);
        let mut signal = [1.; 8192];
        f.attenuate(&mut signal, 0.);
        assert!(signal[8191] < 0.37);
        let mut voice = [1.; 512];
        f.attenuate(&mut voice, 0.9);
        assert!(voice[511] > 0.99);
    }
}
