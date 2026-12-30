//! Capture only the steady parts of the two test tones. The editor owns
//! allocation, analysis and disposal. The audio thread only copies frames.
use crate::transcribe::measure::{Miss, estimate};

const MAX_RATE: usize = 192_000;
pub(super) const STEP_SECONDS: f64 = 0.45;
const OFFSET: f64 = 0.080;
const WINDOW: f64 = 0.240;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Reading {
    Cancelled,
    Busy,
    Quiet,
    Unstable,
    Unsupported,
    Notes([f64; 2]),
}

#[derive(Debug)]
pub(super) struct Probe {
    pub id: u32,
    rate: u32,
    frames: Vec<[f32; 2]>,
    width: usize,
    seen: usize,
    result: Option<Reading>,
}

impl Probe {
    pub fn new(id: u32) -> Self {
        Self {
            id,
            rate: 0,
            frames: vec![[0.; 2]; 2 * (WINDOW * MAX_RATE as f64) as usize],
            width: 0,
            seen: 0,
            result: None,
        }
    }

    /// The caller takes this probe off the audio thread on completion or
    /// interruption. A missed block invalidates both readings.
    pub fn copy(&mut self, offset: u64, rate: f64, l: &[f32], r: &[f32], exclusive: bool) -> bool {
        if self.result.is_some() {
            return true;
        }
        if !exclusive {
            self.result = Some(Reading::Busy);
            return true;
        }
        if !(24_000.0..=MAX_RATE as f64).contains(&rate) {
            self.result = Some(Reading::Unsupported);
            return true;
        }
        if self.seen as u64 != offset
            || l.len() != r.len()
            || self.rate != 0 && self.rate != rate.round() as u32
        {
            self.result = Some(Reading::Cancelled);
            return true;
        }
        self.rate = rate.round() as u32;
        let rate = f64::from(self.rate);
        let width = (WINDOW * rate).round() as usize;
        self.width = width;
        let end = self.seen.saturating_add(l.len());
        let mut done = false;
        for (i, t) in [OFFSET, STEP_SECONDS + OFFSET].into_iter().enumerate() {
            let from = (t * rate).round() as usize;
            let to = from + width;
            let start = from.max(self.seen);
            for k in start..to.min(end) {
                let j = k - self.seen;
                self.frames[i * width + (k - from)] = [l[j], r[j]];
            }
            done = end >= to;
        }
        self.seen = end;
        done
    }

    pub fn read(&self) -> Reading {
        if let Some(result) = self.result {
            return result;
        }
        if self.width == 0
            || self.seen
                < ((STEP_SECONDS + OFFSET) * self.rate as f64).round() as usize + self.width
        {
            return Reading::Cancelled;
        }
        let mut pair = [0.; 2];
        for (i, buf) in self.frames[..2 * self.width]
            .chunks_exact(self.width)
            .enumerate()
        {
            let energy = [0, 1].map(|c| buf.iter().map(|x| (x[c] as f64).powi(2)).sum::<f64>());
            if !energy.iter().all(|v| v.is_finite()) {
                return Reading::Unstable;
            }
            let main = usize::from(energy[1] > energy[0]);
            let detect = |c: usize| {
                let x: Vec<_> = buf.iter().map(|f| f[c]).collect();
                estimate(&x, self.rate)
            };
            let hz = match detect(main) {
                Ok(hz) => hz,
                Err(Miss::Quiet) => return Reading::Quiet,
                Err(Miss::Unstable) => return Reading::Unstable,
            };
            if energy[1 - main] > 0.1 * energy[main] {
                let Ok(other) = detect(1 - main) else {
                    return Reading::Unstable;
                };
                if (1200. * (other / hz).log2()).abs() > 8. {
                    return Reading::Unstable;
                }
                pair[i] = (hz * other).sqrt();
            } else {
                pair[i] = hz;
            }
        }
        Reading::Notes(pair)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn play(rate: usize, block: usize, hz: [f64; 2], right: f64, off: f64) -> Reading {
        let mut probe = Probe::new(1);
        let mut offset = 0;
        for _ in 0..(rate / block + 1) {
            let frame = |i: usize, channel: f64| {
                let mut t = (offset + i) as f64 / rate as f64;
                let second = t >= STEP_SECONDS;
                if second {
                    t -= STEP_SECONDS;
                }
                if !(0.07..0.34).contains(&t) {
                    return 0.;
                }
                ((t * TAU * (hz[usize::from(second)] + channel)).sin() * 0.32) as f32
            };
            let l: Vec<_> = (0..block).map(|i| frame(i, 0.)).collect();
            let r: Vec<_> = (0..block).map(|i| frame(i, off) * right as f32).collect();
            if probe.copy(offset as u64, rate as f64, &l, &r, true) {
                break;
            }
            offset += block;
        }
        probe.read()
    }
    #[test]
    fn sample_rate_block_boundaries_panning_and_phase() {
        for rate in [32000, 44100, 48000, 88200, 96000, 192000] {
            for (block, right) in [(63, 0.), (257, -1.), (8192, 0.5)] {
                let target = [440., 440. * (1.0_f64 / 24.).exp2()];
                let Reading::Notes(out) = play(rate, block, target, right, 0.) else {
                    panic!("no result for {rate} / {block}")
                };
                for (value, t) in out.into_iter().zip(target) {
                    assert!((1200. * (value / t).log2()).abs() < 0.05);
                }
            }
        }
    }

    #[test]
    fn measures_a_quarter_tone_in_the_bass_register() {
        for rate in [24000, 44100, 48000, 192000] {
            let pair = [27.5, 27.5 * (1.0_f64 / 24.).exp2()];
            let Reading::Notes([a, b]) = play(rate, 127, pair, -1., 0.) else {
                panic!("no result for {rate}")
            };
            assert!((1200. * (a / 27.5).log2()).abs() < 0.25);
            assert!((1200. * (b / a).log2() - 50.).abs() < 0.25);
        }
    }

    #[test]
    fn wrong_bend_range_is_measured_instead_of_snapped_to_the_target() {
        for cents in [-100., 0., 25., 50., 100., 200.] {
            let desired = [220., 220. * (cents / 1200.0_f64).exp2()];
            let Reading::Notes([a, b]) = play(48000, 257, desired, 1., 0.) else {
                panic!()
            };
            assert!((1200. * (b / a).log2() - cents).abs() < 0.02);
        }
    }

    #[test]
    fn rejects_silence_interrupted_tests_and_conflicting_channels() {
        assert_eq!(play(48000, 128, [0., 0.], 1., 0.), Reading::Quiet);
        assert_eq!(play(48000, 128, [440., 452.], 1., 20.), Reading::Unstable);
        for (rate, offset, exclusive, answer) in [
            (48000., 0, false, Reading::Busy),
            (48000., 1, true, Reading::Cancelled),
            (384000., 0, true, Reading::Unsupported),
        ] {
            let mut probe = Probe::new(3);
            assert!(probe.copy(offset, rate, &[0.; 64], &[0.; 64], exclusive));
            assert_eq!(probe.read(), answer);
        }
        let mut probe = Probe::new(4);
        assert!(!probe.copy(0, 48000., &[0.; 64], &[0.; 64], true));
        assert_eq!(probe.read(), Reading::Cancelled);
        assert!(probe.copy(64, 44100., &[0.; 64], &[0.; 64], true));
        assert_eq!(probe.read(), Reading::Cancelled);
    }
}
