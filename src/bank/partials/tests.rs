use super::*;
use crate::{bank::patch, tuning::POPULAR};
use std::f64::consts::TAU;

#[test]
fn cent_interpolation_and_octaves_on_every_grid() {
    for edo in 2..=600 {
        for k in 1..=16 {
            let r = k as f64;
            let (step, delta, ratio) = position(r, edo, 100);
            let half = position(r, edo, 50).2;
            assert!(delta.abs() <= 600. / edo as f64 + 1e-10);
            assert!((ratio.log2() * edo as f64 - step as f64).abs() < 1e-10);
            assert!((half * half / r - ratio).abs() < 1e-10);
            assert!((position(2. * r, edo, 37).2 - position(r, edo, 37).2 * 2.).abs() < 1e-10);
            assert_eq!(position(r, edo, 0).2, r);
            if matches!(k, 1 | 2 | 4 | 8 | 16) {
                assert_eq!((delta, ratio), (0., r));
            }
        }
    }
}

// Directly sum all the shifted sine waves without octave grouping or
// wavetables. Combine duplicate frequencies as vectors, even on 2 EDO.
fn reference(p: &Patch, edo: i32, percent: u8, top: f64, cycles: f64) -> [f64; 4] {
    let n = edo as f64;
    let spread = p.detune as f64 * 0.00057762;
    let mut result = [0.; 4];
    let mut power = [0.; 4];
    let mut row = [[0.; 2]; 4];
    let mut last = 0.;
    for i in 0..=PARTIALS {
        let harmonic = (i + 1) as f64;
        let x = n * harmonic.log2();
        let hz = 2f64.powf((x + (x.round() - x) * percent as f64 / 100.) / n);
        if (hz - last).abs() > 1e-10 || i == PARTIALS {
            for j in 0..4 {
                power[j] += row[j][0] * row[j][0] + row[j][1] * row[j][1];
            }
            row = [[0.; 2]; 4];
        }
        if i == PARTIALS || top * hz > RATE as f64 * 0.45 {
            break;
        }
        last = hz;
        let angle = 0.46 * (i as f64 * 2.39).sin();
        for (j, mult) in [1., 1., 1. + spread, 1. - spread].into_iter().enumerate() {
            let gain = if j == 0 { p.spectrum[i] } else { p.body[i] } as f64;
            row[j][0] += gain * angle.cos();
            row[j][1] += gain * angle.sin();
            result[j] += gain * (TAU * cycles * hz * mult + angle).sin();
        }
    }
    std::array::from_fn(|j| result[j] / f64::sqrt(power[j]))
}

#[test]
fn grouped_tables_match_independent_sines_at_transients_and_long_sustains() {
    let mut worst = 0f64;
    let mut comparisons = 0;
    for edo in POPULAR.into_iter().chain([2, 3, 7, 12, 600]) {
        for amount in [1, 37, 100] {
            let mut p = patch(619);
            assert_ne!(p.unison, 0.);
            let spectrum = Spectrum::new(&mut p, edo, amount);
            for (band, top) in [1000., 2000., 4000., 8000., 16000.].into_iter().enumerate() {
                for i in 0..29 {
                    let cycles = if i < 14 {
                        i as f64 * 0.1473935
                    } else {
                        i as f64 * 138143.8127839
                    };
                    let r = reference(&p, edo, amount, top, cycles);
                    let a = spectrum.sample(band, cycles);
                    for j in 0..4 {
                        let e = (a[j] as f64 - r[j]).abs();
                        assert!(
                            e < 0.00065,
                            "{edo} EDO at {amount}% band {band} age {cycles} output {j} error {e}"
                        );
                        worst = worst.max(e);
                        comparisons += 1;
                    }
                }
            }
        }
    }
    println!("Shifted partials: {comparisons} direct-sine comparisons, max error {worst:.8}");
}
