//! Look for a stable fundamental in a short section of a single test note.
//! The target frequency never enters the search.
use super::{N, SR, dot, period};
use std::f64::consts::TAU;

#[derive(Debug, PartialEq, Eq)]
pub enum Miss {
    Quiet,
    Unstable,
}

/// Goertzel power for one windowed frequency, relative to a sinusoid
/// with the same RMS.
fn strength(samples: &[f64], hz: f64, normalization: f64) -> f64 {
    let c = 2. * (TAU * hz / SR as f64).cos();
    let (mut a, mut b) = (0., 0.);
    for &v in samples {
        (a, b) = (c * a - b + v, a);
    }
    (a * a + b * b - c * a * b) * normalization
}

fn consensus(x: &[f32], energy: f64) -> Option<f64> {
    // Consensus on short windows distinguishes a stable note from vibrato,
    // a noisy attack or a tail that crosses into a second pitch.
    let mut readings = Vec::with_capacity(9);
    for i in 0..9 {
        let start = (x.len() - N) * i / 8;
        let f = &x[start..start + N];
        if f64::from(dot(f, f)) > energy * 0.0002
            && let Some((hz, quality)) = period(f)
            && quality >= 0.9
        {
            readings.push(hz);
        }
    }
    if readings.len() < 7 {
        return None;
    }
    readings.sort_by(f64::total_cmp);
    let mid = readings[readings.len() / 2];
    let last = readings.len() - 1;
    if 1200. * (readings[last - 1] / readings[1]).log2() > 12. {
        return None;
    }
    Some(mid)
}

pub fn estimate(input: &[f32], rate: u32) -> Result<f64, Miss> {
    let mut x = crate::resample::convert(input.to_vec(), rate, SR as u32);
    if x.len() < 4 * N || x.iter().any(|v| !v.is_finite()) {
        return Err(Miss::Unstable);
    }
    let count = x.len() as f64;
    let dc = x.iter().map(|&v| v as f64).sum::<f64>() / count;
    for s in &mut x {
        *s -= dc as f32;
    }
    let energy = f64::from(dot(&x, &x));
    if energy < count * 1e-8 {
        return Err(Miss::Quiet);
    }
    if !energy.is_finite() {
        return Err(Miss::Unstable);
    }

    // At 12 kHz each frame contains only 1.3 cycles of A0. When the
    // normal pass finds no stable pitch, try 96 ms windows for sub-bass.
    let mid = consensus(&x, energy)
        .or_else(|| {
            let low = crate::resample::convert(x.clone(), SR as u32, SR as u32 / 2);
            consensus(&low, energy * 0.5)
                .map(|hz| hz / 2.)
                .filter(|hz| *hz < 50.)
        })
        .ok_or(Miss::Unstable)?;
    // With few cycles in a window, nearby harmonics can pull a peak off
    // centre. Prefer Blackman there and Hann's narrower peak elsewhere.
    let bass = mid * count / (SR as f64) < 24.;
    let gain = if bass { 0.42 } else { 0.5 };
    let normalization = 2. / (gain * gain * count * energy);
    let weighted: Vec<_> = x
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let c = (TAU * i as f64 / count).cos();
            s as f64
                * if bass {
                    0.34 - 0.5 * c + 0.16 * c * c
                } else {
                    0.5 - 0.5 * c
                }
        })
        .collect();
    let power = |f| strength(&weighted, f, normalization);
    let step = SR as f64 / count * 0.5;
    let mut f = mid;
    let mut peak = power(f);
    for i in [-2, -1, 1, 2] {
        let hz = mid + step * i as f64;
        let p = power(hz);
        if p > peak {
            peak = p;
            f = hz;
        }
    }
    // Reject a missing fundamental or a candidate whose lower octave
    // carries significant energy. Both can cause plausible octave errors.
    if peak < 0.08 || power(f * 0.5) > peak * 0.01 {
        return Err(Miss::Unstable);
    }
    for dx in [step, step / 4.] {
        let [a, b, c] = [f - dx, f, f + dx].map(power);
        if b < a || b < c || (2. * b - a - c) < 1e-12 {
            return Err(Miss::Unstable);
        }
        f += dx * 0.5 * (c - a) / (2. * b - a - c);
    }
    if (1200. * (f / mid).log2()).abs() > 16. {
        return Err(Miss::Unstable);
    }
    Ok(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(f: impl Fn(f64, f64) -> f64) -> Vec<f32> {
        (0..11_520)
            .map(|i| {
                let t = i as f64 / 48000.;
                f(t, TAU * 440. * t) as f32
            })
            .collect()
    }

    #[test]
    fn rejects_octave_ambiguity_vibrato_chords_and_slides() {
        for wave in [
            sample(|_, a| 0.13 * a.sin() + (2. * a).sin()),
            sample(|t, a| (a + 1.32 * (TAU * t * 5.).sin()).sin()),
            sample(|_, a| a.sin() + (1.5 * a).sin()),
            sample(|t, a| (a * (1. + 0.08 * t)).sin()),
        ] {
            assert_eq!(estimate(&wave, 48000), Err(Miss::Unstable));
        }
    }
    #[test]
    fn resolves_sub_bass_without_doubling_an_octave() {
        for hz in [25., 27.5, 32.7, 41.2, 48.5, 49.5] {
            for phase in [0., 0.125, 0.25, 0.75] {
                let wave = sample(|t, _| {
                    let a = TAU * (hz * t + phase);
                    0.008 + 0.003 * (a.sin() + 0.21 * (2. * a).sin() + 0.022 * (4. * a).sin())
                });
                let measured = estimate(&wave, 48000).unwrap();
                assert!((1200. * (measured / hz).log2()).abs() < 0.25);
            }
        }
    }

    #[test]
    fn resolves_quiet_detuned_notes_with_dc_and_overtones() {
        for hz in [50., 110., 414.8, 442., 452.893, 1600.] {
            let wave = sample(|t, _| {
                let a = TAU * hz * t;
                0.008 + 0.003 * (a.sin() + 0.21 * (2. * a).sin() + 0.022 * (4. * a).sin())
            });
            let measured = estimate(&wave, 48000).unwrap();
            assert!((1200. * (measured / hz).log2()).abs() < 0.02);
        }
    }
}
