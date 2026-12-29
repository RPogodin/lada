//! Offline rate conversion for incoming WAVs and MCP listening copies.
//! Kernels are centered on source sample positions to preserve attack timing.
//! These paths never execute on the audio thread.
use std::f64::consts::PI;

fn kernel(coeffs: &mut [f32], phase: f64, ratio: f64) {
    let radius = (coeffs.len() / 2) as f64;
    let cutoff = 0.91 / ratio.max(1.);
    let mut dc = 0.;
    for (i, c) in coeffs.iter_mut().enumerate() {
        let x = (i as f64 + 1. - radius - phase) * PI;
        let sinc = if x.abs() < 1e-12 {
            cutoff
        } else {
            (x * cutoff).sin() / x
        };
        let w = 0.42 + 0.50 * (x / radius).cos() + 0.08 * (2. * x / radius).cos();
        *c = (sinc * w) as f32;
        dc += sinc * w;
    }
    for c in coeffs {
        *c /= dc as f32;
    }
}
#[inline]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    debug_assert_eq!(a.len(), b.len());
    debug_assert!(a.len().is_multiple_of(8));
    let mut sums = [0f32; 8];
    for (x, y) in a.as_chunks::<8>().0.iter().zip(b.as_chunks::<8>().0) {
        for j in 0..8 {
            sums[j] += x[j] * y[j];
        }
    }
    sums.iter().sum()
}
fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Rate validation and the three minute length bound live in wav::decode.
/// Most common rates have a tiny exact set of fractional positions (e.g.
/// 160 for 44100→48000). Cap the table even for nonstandard source rates.
pub(crate) fn convert(mut input: Vec<f32>, source: u32, destination: u32) -> Vec<f32> {
    if source == destination || input.is_empty() {
        return input;
    }
    let ratio = source as f64 / destination as f64;
    let phases = (destination / gcd(source, destination)).min(2048) as usize;
    let taps = 64 * ratio.ceil().max(1.) as usize;
    let mut table = vec![0f32; taps * phases];
    for (i, k) in table.chunks_exact_mut(taps).enumerate() {
        kernel(k, i as f64 / phases as f64, ratio);
    }
    let source = source as u64;
    let dest = destination as u64;
    let len = ((input.len() as u64 * dest + source / 2) / source) as usize;
    let offset = taps / 2 - 1;
    let first = input[0];
    let last = *input.last().unwrap();
    let n = input.len();
    input.reserve_exact(taps + 1);
    input.resize(n + taps + 1, last);
    input.copy_within(..n, offset);
    input[..offset].fill(first);
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let pos = i as u64 * source;
        let mut start = (pos / dest) as usize;
        let mut phase = (((pos % dest) * phases as u64 + dest / 2) / dest) as usize;
        if phase == phases {
            start += 1;
            phase = 0;
        }
        let k = phase * taps;
        out.push(dot(&input[start..start + taps], &table[k..k + taps]));
    }
    out
}

const LENGTH: usize = 128;
pub(crate) struct HalfRate {
    taps: [f32; LENGTH],
    ring: [f32; LENGTH * 2],
    cursor: usize,
}
impl HalfRate {
    pub fn new() -> Self {
        let mut taps = [0f32; LENGTH];
        kernel(&mut taps, 0., 2.);
        Self {
            taps,
            ring: [0.; LENGTH * 2],
            cursor: 0,
        }
    }
    pub const LOOKAHEAD: usize = LENGTH / 2 + 1;
    pub fn push(&mut self, mono: f32) {
        self.ring[self.cursor] = mono;
        self.ring[self.cursor + LENGTH] = mono;
        self.cursor = (self.cursor + 1) % LENGTH;
    }
    pub fn read(&self) -> f32 {
        dot(&self.ring[self.cursor..self.cursor + LENGTH], &self.taps)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn tone(hz: f64, rate: u32) -> Vec<f32> {
        (0..rate / 4)
            .map(|i| (2. * PI * hz * i as f64 / rate as f64).sin() as f32)
            .collect()
    }
    #[test]
    fn exact_timing_and_passband() {
        for rate in [
            8000, 16000, 22050, 23999, 32000, 44100, 48000, 88200, 96000, 192000,
        ] {
            let frequency = 0.38 * rate.min(48000) as f64;
            let source = tone(frequency, rate);
            let dst = convert(source, rate, 48000);
            let expected = tone(frequency, 48000);
            assert!(dst.len().abs_diff(expected.len()) <= 2);
            let peak = dst
                .iter()
                .zip(&expected)
                .take(11700)
                .skip(300)
                .map(|(x, y)| (x - y).abs())
                .fold(0., f32::max);
            assert!(peak < 0.003, "rate {rate} error {peak}");
            let constant = convert(vec![0.4; rate as usize / 100], rate, 48000);
            assert!(constant.iter().all(|v| (*v - 0.4).abs() < 2e-6));
        }
    }
    #[test]
    fn suppresses_high_frequency_aliases() {
        for hz in [26000., 36000., 41000.] {
            let dst = convert(tone(hz, 96000), 96000, 48000);
            assert!(dst[120..dst.len() - 120].iter().all(|v| v.abs() < 0.0004));
        }
        for hz in [440., 7812., 9500., 12500., 15000., 21000.] {
            let mut half = HalfRate::new();
            let input = tone(hz, 48000);
            let expected = convert(input.clone(), 48000, 24000);
            let mut peak = 0f32;
            for (i, v) in input.into_iter().enumerate() {
                half.push(v);
                if i >= 256 && i % 2 == 0 {
                    let position = (i + 1 - HalfRate::LOOKAHEAD) / 2;
                    let level = half.read();
                    assert!((level - expected[position]).abs() < 1e-6);
                    peak = peak.max(level.abs());
                }
            }
            eprintln!("MCP preview {hz} Hz, peak {peak:.7}");
            if hz > 12000. {
                assert!(peak < 0.0003)
            } else {
                assert!(peak > 0.999)
            }
        }
    }
}
