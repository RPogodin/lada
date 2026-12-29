//! Pitched samples. Precompute octave levels and a windowed-sinc lookup table
//! outside the audio callback. The playback position, envelope and loop always
//! live on the original timeline, even when a bend changes resampling speed.
use crate::synth::Audio;
use std::{f64::consts::PI, sync::OnceLock};

const TAPS: usize = 20;
const PHASES: usize = 512;
const RATES: usize = 32;
type Kernel = [f32; TAPS];
static COEFFICIENTS: OnceLock<Vec<Kernel>> = OnceLock::new();

fn sinc(x: f64, cutoff: f64) -> f64 {
    if x.abs() < 1e-10 {
        cutoff
    } else {
        (x * PI * cutoff).sin() / (PI * x)
    }
}
fn kernels() -> Vec<Kernel> {
    let mut out = Vec::with_capacity((RATES + 1) * (PHASES + 1));
    for r in 0..=RATES {
        // Smooth changes within each octave. Reserve a transition band.
        let cutoff = 0.91 / (1. + r as f64 / RATES as f64);
        for phase in 0..=PHASES {
            let mut k = [0.; TAPS];
            for (i, c) in k.iter_mut().enumerate() {
                let x = i as f64 - (TAPS / 2 - 1) as f64 - phase as f64 / PHASES as f64;
                let window = 0.5 + 0.5 * (2. * PI * x / TAPS as f64).cos();
                *c = (sinc(x, cutoff) * window) as f32;
            }
            let total: f32 = k.iter().sum();
            for c in &mut k {
                *c /= total;
            }
            out.push(k);
        }
    }
    out
}
fn half(data: &[f32]) -> Audio {
    // Symmetric 33-tap low-pass, normalized for DC.
    let mut kernel = [0f32; 17];
    for (i, k) in kernel.iter_mut().enumerate() {
        let x = i as f64;
        *k = (sinc(x, 0.455) * (0.5 + 0.5 * (PI * x / 17.).cos())) as f32;
    }
    let dc = kernel[0] + 2. * kernel[1..].iter().sum::<f32>();
    for k in &mut kernel {
        *k /= dc;
    }
    let mut out = Vec::with_capacity(data.len().div_ceil(2));
    for i in (0..data.len()).step_by(2) {
        let mut v = data[i] * kernel[0];
        for (j, &k) in kernel.iter().enumerate().skip(1) {
            v += (data[i.saturating_sub(j)] + data[(i + j).min(data.len() - 1)]) * k;
        }
        out.push(v);
    }
    out.into()
}
// A fixed fraction of a recording can put the two sides of the crossfade in
// opposite phase. Search near the nominal end for matching sound, then refine
// the minimum to a fraction of a sample. This runs only on the control thread.
fn loop_region(data: &[f32]) -> (f64, f64, f64) {
    let active = data
        .iter()
        .rposition(|v| v.abs() > 0.008)
        .map_or(data.len(), |i| i + 1);
    let len = active.min(data.len()).max(480);
    let start = len / 4;
    let nominal = 78 * len / 100;
    let fade = (6 * len / 100).min(2400);
    let radius = (len / 10).min(1440);
    let count = fade.min(139);
    let score = |end: usize| {
        let mut diff = 0.;
        let mut power = 0.;
        for i in 0..count {
            let offset = i * fade / count;
            let a = data[start + offset] as f64;
            let b = data[end - fade + offset] as f64;
            power += a * a + b * b;
            diff += (a - b) * (a - b);
        }
        let dist = nominal.abs_diff(end) as f64 / radius as f64;
        if power < 1e-10 {
            1. + dist
        } else {
            diff / power + 0.00001 * dist * dist
        }
    };
    let (lo, hi) = (nominal - radius, nominal + radius);
    let mut best = nominal;
    let mut cost = score(nominal);
    for candidate in lo..=hi {
        let next = score(candidate);
        if next < cost {
            cost = next;
            best = candidate;
        }
    }
    let mut end = best as f64;
    if best > lo && best < hi {
        let left = score(best - 1);
        let right = score(best + 1);
        let delta = 0.5 * (left - right) / (left + right - 2. * cost).max(1e-20);
        end += delta.clamp(-0.5, 0.5);
    }
    (start as f64, end, fade as f64)
}
pub(crate) struct Recording {
    levels: Vec<Audio>,
    kernels: &'static [Kernel],
    loop_start: f64,
    loop_end: f64,
    fade: f64,
}
impl Recording {
    pub fn new(data: Audio) -> Self {
        let (loop_start, loop_end, fade) = loop_region(&data);
        let mut levels = vec![data];
        while levels.last().unwrap().len() > 40 && levels.len() < 11 {
            levels.push(half(levels.last().unwrap()));
        }
        Self {
            levels,
            kernels: COEFFICIENTS.get_or_init(kernels),
            loop_start,
            loop_end,
            fade,
        }
    }
    pub fn len(&self) -> usize {
        self.levels[0].len()
    }
    #[inline]
    fn read(&self, pos: f64, speed: f64) -> f32 {
        if pos < 0. || pos >= self.len() as f64 {
            return 0.;
        }
        let octave = ((speed.to_bits() >> 52) as usize)
            .saturating_sub(1023)
            .min(self.levels.len() - 1);
        let factor = 1. / (1 << octave) as f64;
        let data = &self.levels[octave];
        let at = pos * factor;
        let center = at as usize;
        let phase = ((at - center as f64) * PHASES as f64 + 0.5) as usize;
        let index = ((speed * factor - 1.) * RATES as f64 + 0.5).clamp(0., RATES as f64) as usize;
        let k = &self.kernels[index * (PHASES + 1) + phase.min(PHASES)];
        if center >= TAPS / 2 - 1 && center + TAPS / 2 < data.len() {
            let start = center - (TAPS / 2 - 1);
            let block = &data[start..start + TAPS];
            block.iter().zip(k).map(|(x, w)| x * w).sum()
        } else {
            let mut out = 0.;
            for (i, &w) in k.iter().enumerate() {
                out += data[(center + i)
                    .saturating_sub(TAPS / 2 - 1)
                    .min(data.len() - 1)]
                    * w;
            }
            out
        }
    }
    pub fn sample(&self, mut pos: f64, speed: f64, looped: bool) -> f32 {
        if !looped {
            return self.read(pos, speed) * ((self.len() as f64 - pos) / 240.).clamp(0., 1.) as f32;
        }
        if pos >= self.loop_end {
            let first = self.loop_start + self.fade;
            pos = first + (pos - self.loop_end) % (self.loop_end - first);
        }
        let x = pos - self.loop_end + self.fade;
        let a = self.read(pos, speed);
        if x <= 0. {
            return a;
        }
        let t = (x / self.fade).clamp(0., 1.) as f32;
        // Smoothstep avoids a change of slope at either seam.
        let w = t * t * (3. - 2. * t);
        a + (self.read(self.loop_start + x, speed) - a) * w
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bank::RATE;
    #[test]
    fn normalized_and_safe_near_buffer_ends() {
        for n in [480, 2401, 12000] {
            let data = Recording::new(vec![0.75; n].into());
            for i in 0..100000 {
                let speed = [0.0001, 0.28, 1., 1.377, 2., 4., 8., 12., 32., 1024.][i % 10];
                assert!((data.sample(i as f64 * 1.377, speed, true) - 0.75).abs() < 0.00001);
            }
            assert_eq!(data.sample(1e9, 1., false), 0.);
        }
    }
    #[test]
    fn loop_phase_survives_trailing_silence() {
        for hz in [62.14, 220., 413.27, 440., 1234.56, 4333.3] {
            let step = 2. * PI * hz / RATE as f64;
            let mut segment: Vec<_> = (0..91913).map(|i| (step * i as f64).sin() as f32).collect();
            segment.resize(220000, 0.);
            let recording = Recording::new(segment.into());
            assert!(recording.loop_end < 91913.);
            let center = recording.loop_end as usize;
            let mut peak = 0f32;
            for i in center - 2400..center + 2400 {
                let expected = (step * i as f64).sin() as f32;
                let x = recording.sample(i as f64, 1., true);
                peak = peak.max((x - expected).abs());
            }
            println!("{hz:.2} Hz loop, peak absolute seam error {peak:.6}");
            assert!(peak < 0.008);
        }
    }
    #[test]
    fn attenuates_foldover_without_losing_the_fundamental() {
        let tone = |hz: f64| {
            Recording::new(
                (0..RATE)
                    .map(|i| (i as f64 * 2. * PI * hz / RATE as f64).sin() as f32)
                    .collect::<Vec<_>>()
                    .into(),
            )
        };
        let low = tone(440.);
        let high = tone(17_000.);
        for speed in [1.85, 2., 2.65, 4., 8.] {
            let rms = |a: &Recording| {
                let mut v = 0.;
                for i in 50..4050 {
                    v += a.sample(i as f64 * speed, speed, false).powi(2) as f64;
                }
                (v / 4000.).sqrt()
            };
            let (pass, stop) = (rms(&low), rms(&high));
            println!("WAV rate {speed:.2}, pass RMS {pass:.5}, folded RMS {stop:.7}");
            assert!(pass > 0.67 && pass < 0.74);
            assert!(stop < 0.009);
        }
    }
}
