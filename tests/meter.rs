//! Synthetic calibration using EBU Tech 3341, Table 1 (stereo only).
use edo::{bank::RATE, meter::Meter};
use std::f64::consts::TAU;

fn tone(m: &mut Meter, ms: u32, peak: f64) {
    let amplitude = 10f64.powf(peak / 20.);
    for n in 0..ms * 48 {
        let v = amplitude * (TAU * f64::from(n % 48) / 48.).sin();
        m.push([v as f32; 2]);
    }
}
fn check(value: Option<f64>, target: f64) {
    assert!(
        (value.unwrap() - target).abs() <= 0.1,
        "{value:?} vs {target}"
    );
}

#[test]
fn absolute_and_relative_gates_and_steady_loudness() {
    for (i, (program, target)) in [
        (vec![(20_000, -23.)], -23.),
        (vec![(20_000, -33.)], -33.),
        (vec![(10_000, -36.), (60_000, -23.), (10_000, -36.)], -23.),
        (
            vec![
                (10_000, -72.),
                (10_000, -36.),
                (60_000, -23.),
                (10_000, -36.),
                (10_000, -72.),
            ],
            -23.,
        ),
        (vec![(20_000, -26.), (20_100, -20.), (20_000, -26.)], -23.),
    ]
    .into_iter()
    .enumerate()
    {
        let mut m = Meter::default();
        for (ms, db) in program {
            tone(&mut m, ms, db);
        }
        let r = m.finish(48);
        println!(
            "EBU 3341 #{} integrated {:?} LUFS",
            i + 1,
            r.integrated_lufs
        );
        check(r.integrated_lufs, target);
        if i < 2 {
            check(r.short_term_max_lufs, target);
            check(r.momentary_max_lufs, target);
            check(r.rms_dbfs, target - 3.0103);
            check(r.peak_dbfs, target);
            assert_eq!(r.stereo_correlation, Some(1.));
        }
        let trace = r.timeline.unwrap();
        assert_eq!(trace.peak_dbfs.len(), trace.momentary_max_lufs.len());
        assert!(trace.peak_dbfs.len() <= 48);
    }
}
#[test]
fn moving_windows_are_independent_of_integrated_gate_alignment() {
    for short in [false, true] {
        let mut m = Meter::default();
        let (times, loud, quiet) = if short {
            (5, 1340, 1660)
        } else {
            (25, 180, 220)
        };
        for _ in 0..times {
            tone(&mut m, loud, -20.);
            tone(&mut m, quiet, -30.);
        }
        let r = m.finish(0);
        check(
            if short {
                r.short_term_max_lufs
            } else {
                r.momentary_max_lufs
            },
            -23.,
        );
        for i in 0..20 {
            let mut m = Meter::default();
            let gap = i * if short { 150 } else { 20 };
            tone(&mut m, gap, f64::NEG_INFINITY);
            tone(&mut m, if short { 3000 } else { 400 }, -23.);
            tone(&mut m, 1000, f64::NEG_INFINITY);
            let r = m.finish(0);
            check(
                if short {
                    r.short_term_max_lufs
                } else {
                    r.momentary_max_lufs
                },
                -23.,
            );
        }
    }
}

#[test]
fn interpolated_inter_sample_peaks() {
    // Tech 3341 tests 15..19. For the last signal the PCM samples themselves
    // are below full scale but the interpolated waveform exceeds it by 3 dB.
    for (i, (period, phase, amplitude, goal)) in [
        (4., 0., 0.5, -6.),
        (4., 45., 0.5, -6.),
        (6., 60., 0.5, -6.),
        (8., 67.5, 0.5, -6.),
        (4., 45., 1.41, 3.),
    ]
    .into_iter()
    .enumerate()
    {
        let mut meter = Meter::default();
        for n in 0..RATE {
            let fade = (n.min(RATE - 1 - n) as f64 / 480.).min(1.);
            let s = fade * amplitude * (TAU * (n as f64 / period + phase / 360.)).sin();
            meter.push([s as f32, -(s as f32)]);
        }
        let r = meter.finish(0);
        assert!(r.timeline.is_none());
        let delta = r.true_peak_dbtp.unwrap() - goal;
        println!(
            "EBU 3341 #{} {:?} dBTP vs {:?} dBFS",
            i + 15,
            r.true_peak_dbtp,
            r.peak_dbfs
        );
        assert!((-0.4..=0.2).contains(&delta));
        assert_eq!(r.stereo_correlation, Some(-1.));
        assert!(r.peak_dbfs.unwrap() < 0.);
    }
}
#[test]
fn silence_and_trailing_partial_windows_have_no_phantom_loudness() {
    let mut m = Meter::default();
    tone(&mut m, 399, -20.);
    let r = m.finish(25);
    assert_eq!(r.integrated_lufs, None);
    assert_eq!(r.momentary_max_lufs, None);
    assert_eq!(r.short_term_max_lufs, None);
    assert_eq!(r.peak_dbfs, Some(-20.));
    for n in [0, 1, 400, 3210] {
        let mut m = Meter::default();
        tone(&mut m, n, f64::NEG_INFINITY);
        let r = m.finish(32);
        assert_eq!(r.integrated_lufs, None);
        assert_eq!(r.true_peak_dbtp, None);
        assert_eq!(r.peak_seconds, None);
        assert_eq!(r.stereo_correlation, None);
        assert_eq!(r.rms_lr_dbfs, [None, None]);
        assert!(serde_json::to_string(&r).is_ok());
    }
    let mut m = Meter::default();
    tone(&mut m, 2000, -80.);
    let r = m.finish(0);
    assert_eq!(r.integrated_lufs, None);
    check(r.momentary_max_lufs, -80.);
}
#[test]
fn cancelling_a_scan_is_bounded() {
    let p = edo::demo::study();
    let r = edo::synth::Render::new(
        &p,
        Default::default(),
        &mut Default::default(),
        &|_| unreachable!(),
    )
    .unwrap();
    let mut last = 0.;
    let res = edo::meter::scan(r, 128, &mut |progress| {
        assert!(progress > last);
        last = progress;
        if progress > 0.02 {
            Err("cancelled".into())
        } else {
            Ok(())
        }
    });
    assert!(last < 0.03);
    assert_eq!(res.unwrap_err(), "cancelled");
}
