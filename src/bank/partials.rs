//! Optional additive oscillator. The spectrum changes with the project EDO,
//! while the fundamental and note events are untouched. Partial k and 2k
//! always share the same shift in cents. A single periodic table therefore
//! serves a whole family of octave-related partials, even at intermediate
//! settings. Up to eight tables per band, no allocation in playback.
use super::{PARTIALS, Patch, RATE, TAU, WAVE};

fn position(ratio: f64, edo: i32, amount: u8) -> (i32, f64, f64) {
    let n = edo as f64;
    let original = ratio.log2();
    let step = (n * original).round();
    let delta = (step / n - original) * amount as f64 * 0.01;
    (step as i32, 1200. * delta, ratio * delta.exp2())
}
pub(super) fn describe(edo: i32, amount: u8, resonance: f32) -> serde_json::Value {
    let rows: [_; PARTIALS] = std::array::from_fn(|i| position((i + 1) as f64, edo, amount));
    serde_json::json!({"edo":edo,"percent":amount,
        "columns":["nearest_step","shift_cents","ratio"],"partials":rows,
        "resonator":position(resonance as f64,edo,amount)})
}

struct Group {
    increments: [f64; 3],
    // Each entry contains both attack and sustain, sharing the same phase.
    samples: Box<[[f32; 2]; WAVE + 1]>,
}
impl Group {
    #[inline(always)]
    fn phase(x: f64) -> (usize, f32) {
        // x is nonnegative. One unwrapped cycle coordinate follows every
        // bend, with no reset when crossing the fundamental's period.
        // All valid notes are well within the signed range. This avoids
        // simulating unsigned 64-bit conversions on older x86 processors.
        let k = x as i64;
        (k as usize & (WAVE - 1), (x - k as f64) as f32)
    }
    #[inline(always)]
    fn pair(&self, x: f64) -> [f32; 2] {
        let (i, t) = Self::phase(x * self.increments[0]);
        let [a, b] = self.samples[i];
        let [c, d] = self.samples[i + 1];
        [a + (c - a) * t, b + (d - b) * t]
    }
    #[inline(always)]
    fn offset(&self, x: f64, side: usize) -> f32 {
        let (i, t) = Self::phase(x * self.increments[side]);
        let a = self.samples[i][1];
        a + (self.samples[i + 1][1] - a) * t
    }
}
pub(crate) struct Spectrum {
    stereo: bool,
    bands: [Vec<Group>; 5],
}

impl Spectrum {
    pub(super) fn new(patch: &mut Patch, edo: i32, amount: u8) -> Self {
        let spread = patch.detune as f64 * 0.00057762;
        let ratios: [f64; PARTIALS] =
            std::array::from_fn(|i| position((i + 1) as f64, edo, amount).2);
        patch.ratio = position(patch.ratio as f64, edo, amount).2 as f32;
        let phases: [f32; PARTIALS] = std::array::from_fn(|j| 0.46 * (j as f32 * 2.39).sin());
        let bands = [1000., 2000., 4000., 8000., 16000.].map(|top| {
            let count = ratios.partition_point(|r| r * top <= RATE as f64 * 0.45);
            // Normalize coherent coincidences too, important on coarse grids
            // where two harmonics can snap to exactly the same frequency.
            let norm = |a: &[f32; PARTIALS]| {
                let mut power = 0.0f32;
                for i in 0..count {
                    power += a[i] * a[i];
                    for j in 0..i {
                        if (ratios[i] - ratios[j]).abs() < 1e-10 {
                            power += 2. * a[i] * a[j] * (phases[i] - phases[j]).cos();
                        }
                    }
                }
                power.max(1e-10).sqrt().recip()
            };
            let gain = [norm(&patch.spectrum), norm(&patch.body)];
            let mut rows = Vec::new();
            for fundamental in (1..=count).step_by(2) {
                let mut samples = Box::new([[0.; 2]; WAVE + 1]);
                let mut multiple = 1;
                while fundamental * multiple <= count {
                    let i = fundamental * multiple - 1;
                    let a = patch.spectrum[i] * gain[0];
                    let b = patch.body[i] * gain[1];
                    for (n, x) in samples[..WAVE].iter_mut().enumerate() {
                        let wave =
                            (TAU * n as f32 / WAVE as f32 * multiple as f32 + phases[i]).sin();
                        x[0] += a * wave;
                        x[1] += b * wave;
                    }
                    multiple *= 2;
                }
                samples[WAVE] = samples[0];
                let base = ratios[fundamental - 1] * WAVE as f64;
                rows.push(Group {
                    increments: [base, base * (1. + spread), base * (1. - spread)],
                    samples,
                });
            }
            rows
        });
        Self {
            bands,
            stereo: patch.unison != 0.,
        }
    }
    #[inline]
    pub(crate) fn sample(&self, band: usize, cycles: f64) -> [f32; 4] {
        let mut result = [0.; 4];
        for g in &self.bands[band] {
            let [a, b] = g.pair(cycles);
            result[0] += a;
            result[1] += b;
            if self.stereo {
                result[2] += g.offset(cycles, 1);
                result[3] += g.offset(cycles, 2);
            }
        }
        result
    }
}

#[cfg(test)]
mod tests;
