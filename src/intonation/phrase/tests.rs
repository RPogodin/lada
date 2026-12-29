use super::*;
use crate::{etudes, modulation::Control, showpiece, tempo::Point};
fn score(edo: i32, rows: &[(u32, u32, u32, i32)]) -> Project {
    let mut p = Project::blank();
    p.edo = edo;
    p.bpm = 120.;
    p.tracks.push(Track::new(2, "Верхний".into(), 10));
    p.next_track = 3;
    for &(track, start, duration, step) in rows {
        let id = p.fresh_id().unwrap();
        p.track_mut(track).unwrap().notes.push(Note {
            id,
            start,
            duration,
            step,
            velocity: 100,
            fine: 0.,
            bend: vec![],
            modulation: Default::default(),
        });
    }
    p.sort();
    p.validate().unwrap();
    p
}
fn fitted(p: &mut Project, opt: Options) -> Report {
    let len = p.length();
    balance(p, 0, len, opt, &|| false).unwrap()
}
fn default_plan() -> Options {
    Options {
        max_cents: Some(40.),
        prime: Some(5),
        ..Default::default()
    }
}
#[test]
fn simultaneous_pure_triad_resolves_all_three_pairs() {
    let mut p = score(12, &[(1, 0, 960, 0), (2, 0, 960, 4), (2, 0, 960, 7)]);
    let old = p.clone();
    let stats = fitted(&mut p, default_plan());
    assert_eq!((stats.pairs, stats.changed, stats.fixed), (3, 2, 1));
    assert!(stats.after_rms_cents.unwrap() < 1e-8, "{stats:?}");
    assert_eq!(old.tracks[0], p.tracks[0]);
    for (n, hz) in p.tracks[1].notes.iter().zip([550., 660.]) {
        assert!((p.frequency(n) - hz).abs() < 1e-8);
    }
    let mut half = old.clone();
    let opts = Options {
        strength: Some(0.5),
        ..default_plan()
    };
    let report = fitted(&mut half, opts);
    assert!((report.before_rms_cents.unwrap() / report.after_rms_cents.unwrap() - 2.).abs() < 1e-8);
    for (a, b) in p.tracks[1].notes.iter().zip(&half.tracks[1].notes) {
        assert_eq!(a.fine * 0.5, b.fine);
    }
}
#[test]
fn one_held_tone_two_basses_weighted_by_elapsed_seconds() {
    // Same root twice, second one 12 cents sharper and twice as long in seconds.
    let mut p = score(12, &[(1, 0, 960, 0), (1, 960, 960, 0), (2, 0, 1920, 4)]);
    p.tempo.push(Point {
        tick: 960,
        bpm: 60.,
    });
    p.tracks[0].notes[1].fine = 12.;
    let n = &mut p.tracks[1].notes[0];
    n.bend = vec![
        Bend {
            at: 0.25,
            cents: 3.,
        },
        Bend { at: 0.5, cents: 0. },
    ];
    n.modulation.pressure = vec![Control {
        at: 0.66,
        value: 92.,
    }];
    let mut original = p.clone();
    let info = fitted(
        &mut p,
        Options {
            anchor_track: Some(1),
            ..default_plan()
        },
    );
    assert_eq!(info.pairs, 2);
    assert_eq!(info.changed, 1);
    // Mean bend is 0.5c over the whole phrase.
    let expected = 1200. * 1.25f64.log2() - 400. + 8. - 0.5;
    let fine = p.tracks[1].notes[0].fine;
    assert!((fine - expected).abs() < 1e-9, "{fine} {expected}");
    original.tracks[1].notes[0].fine = fine;
    assert_eq!(p, original);
    println!(
        "held note correction {fine:.7} cents, weighted RMS {:?} -> {:?}",
        info.before_rms_cents, info.after_rms_cents
    );
}
#[test]
fn integral_matches_independent_quadrature_on_fractional_pitch_and_tempo_knots() {
    let mut p = score(22, &[(1, 0, 1890, -6), (2, 49, 2003, 7)]);
    p.tempo = vec![
        Point {
            tick: 310,
            bpm: 380.,
        },
        Point {
            tick: 376,
            bpm: 32.,
        },
        Point {
            tick: 1067,
            bpm: 95.,
        },
    ];
    let a = &mut p.tracks[0].notes[0];
    a.bend = vec![
        Bend {
            at: 0.0,
            cents: -1.,
        },
        Bend {
            at: 0.1391,
            cents: 7.,
        },
        Bend {
            at: 0.78,
            cents: -11.,
        },
    ];
    let b = &mut p.tracks[1].notes[0];
    b.bend = vec![
        Bend {
            at: 0.6666,
            cents: -4.,
        },
        Bend {
            at: 0.89,
            cents: 21.,
        },
    ];
    let (a, b) = (&p.tracks[0].notes[0], &p.tracks[1].notes[0]);
    let c = p.clock();
    let mut work = 0;
    let iv = interval(&c, a, b, 143, 1888, &mut work, &mut vec![]).unwrap();
    let mut average = 0.;
    let mut square = 0.;
    for i in 0..150_000 {
        let t = c.tick_at(c.seconds_at(143.) + (i as f64 + 0.5) * iv.seconds / 150_000.);
        let y = melody(b, t) - melody(a, t);
        average += y / 150_000.;
        square += y * y / 150_000.;
    }
    assert!(work >= 7);
    assert!((iv.mean - average).abs() < 1e-7);
    assert!((iv.variance + iv.mean.powi(2) - square).abs() < 1e-6);
}
#[test]
fn silences_boundaries_neighboring_steps_and_wide_bends_are_protected() {
    let mut p = score(
        12,
        &[
            (1, 0, 960, 0),
            (2, 0, 960, 4),
            (2, 960, 960, 4),
            (2, 960, 960, 11),
            (2, 300, 280, 7),
        ],
    );
    let old = p.clone();
    let r = balance(
        &mut p,
        100,
        1920,
        Options {
            anchor_track: Some(1),
            ..default_plan()
        },
        &|| false,
    )
    .unwrap();
    assert_eq!(r.crossing, 2);
    assert_eq!(r.changed, 1);
    assert_eq!(p.tracks[0], old.tracks[0]);
    for (a, b) in p.tracks[1].notes.iter().zip(&old.tracks[1].notes) {
        if a.start != 300 {
            assert_eq!(a, b)
        }
    }
    p.tracks[1].mute = true;
    assert_eq!(fitted(&mut p, default_plan()).changed, 0);
    for edo in [53, 72, 159, 600] {
        let mut p = score(edo, &[(1, 0, 960, 0), (2, 0, 960, edo + 1)]);
        assert_eq!(fitted(&mut p, default_plan()).changed, 0)
    }
    let mut p = score(12, &[(1, 0, 960, 0), (2, 0, 960, 4), (2, 120, 23, 7)]);
    p.tracks[1].notes[0].bend = vec![
        Bend {
            at: 0.,
            cents: -30.,
        },
        Bend { at: 1., cents: 30. },
    ];
    assert_eq!(fitted(&mut p, default_plan()).changed, 0);
    let mut p = score(12, &[(1, 0, 960, 0), (2, 0, 960, 5)]);
    p.tracks[1].notes[0].fine = -100.;
    assert_eq!(fitted(&mut p, default_plan()).changed, 0);
}
#[test]
fn bounded_nonincreasing_error_for_all_studies_and_performance() {
    let mut examples = tuning::POPULAR
        .into_iter()
        .map(|edo| etudes::project(edo).unwrap())
        .collect::<Vec<_>>();
    examples.push(showpiece::score().unwrap());
    let mut count = 0;
    let mut changed = 0;
    for p in &examples {
        for prime in [3, 5, 7, 11, 13] {
            let mut out = p.clone();
            let report = fitted(
                &mut out,
                Options {
                    prime: Some(prime),
                    ..Default::default()
                },
            );
            if let Some(after) = report.after_rms_cents {
                assert!(after <= report.before_rms_cents.unwrap() + 1e-9);
            }
            if prime == 7 && p.count() > 400 {
                println!("31 EDO phrase {report:?}")
            }
            count += report.pairs;
            changed += report.changed;
            for (ti, t) in p.tracks.iter().enumerate() {
                for (i, n) in t.notes.iter().enumerate() {
                    let new = &mut out.tracks[ti].notes[i];
                    assert!((n.fine - new.fine).abs() <= 12f64.min(540. / p.edo as f64) + 1e-8);
                    new.fine = n.fine;
                }
            }
            assert_eq!(p, &out);
        }
    }
    assert!(count > 5000 && changed > 1000);
    println!(
        "{} cases, {count} eligible pairs, {changed} adjusted notes",
        examples.len() * 5
    );
}
#[test]
fn limits_and_cancellation_leave_input_intact() {
    let mut p = score(12, &[(1, 0, 960, 0), (2, 0, 960, 4)]);
    let old = p.clone();
    for opt in [
        Options {
            track: Some(2),
            anchor_track: Some(2),
            ..default_plan()
        },
        Options {
            prime: Some(8),
            ..default_plan()
        },
        Options {
            strength: Some(2.),
            ..default_plan()
        },
        Options {
            max_cents: Some(f64::NAN),
            ..default_plan()
        },
    ] {
        assert!(balance(&mut p, 0, 960, opt, &|| false).is_err());
    }
    assert!(balance(&mut p, 0, 960, default_plan(), &|| true).is_err());
    assert_eq!(old, p);
}
