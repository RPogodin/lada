use edo::{
    bank::RATE,
    edit,
    music::*,
    synth::{Cache, Region, Render},
    tempo, tuning,
};
use serde_json::{Value, from_value, json};

fn apply(p: &Project, op: Value) -> edo::Result<Project> {
    edit::edited(p, vec![from_value(op).unwrap()])
}
fn one(edo: i32, step: i32) -> Project {
    let mut p = Project::blank();
    p.edo = edo;
    p.space = 0.;
    p.echo = 0.;
    p.bpm = 60.;
    p.reference_hz = 442.;
    p.next_note = 2;
    p.tracks[0].tone.pure = true;
    p.tracks[0].notes.push(Note {
        modulation: Default::default(),
        id: 1,
        start: 0,
        duration: 3840,
        step,
        fine: 0.,
        velocity: 100,
        bend: vec![],
    });
    p
}

#[test]
fn continuous_every_tick_over_400_grid_pairs() {
    let mut worst = 0f64;
    let mut checks = 0;
    for edo in tuning::POPULAR {
        let mut p = one(edo, -edo / 3);
        p.tonic = 3;
        let n = &mut p.tracks[0].notes[0];
        n.start = 149;
        n.fine = 1.38282562;
        n.bend = vec![
            Bend {
                at: 0.03,
                cents: 3.,
            },
            Bend {
                at: 0.2,
                cents: 90.,
            },
            Bend {
                at: 0.9,
                cents: -50.,
            },
        ];
        p.tempo = vec![
            tempo::Point {
                tick: 800,
                bpm: 45.,
            },
            tempo::Point {
                tick: 2842,
                bpm: 312.,
            },
        ];
        let n = &p.tracks[0].notes[0];
        let rel = (p.frequency(n) / tuning::hz(edo, p.reference_hz, p.tonic, 0.)).log2();
        for grid in tuning::POPULAR {
            let v = apply(
                &p,
                json!({"op":"morph","tracks":[1],"target_edo":grid,
              "points":[{"tick":400,"value":0.2},{"tick":1552,"value":1},{"tick":2941,"value":0}]}),
            )
            .unwrap();
            assert_eq!(v.edo, p.edo);
            assert_eq!(v.tempo, p.tempo);
            assert_eq!(v.reference_hz, p.reference_hz);
            let out = &v.tracks[0].notes[0];
            assert_eq!(
                (out.id, out.duration, out.velocity, out.start),
                (n.id, n.duration, n.velocity, n.start)
            );
            let correction = 1200. * ((rel * grid as f64).round() / grid as f64 - rel);
            for tick in n.start..=n.end() {
                let weight = if tick < 400 {
                    0.2
                } else if tick < 1552 {
                    0.2 + 0.8 * (tick - 400) as f64 / 1152.
                } else if tick < 2941 {
                    (2941 - tick) as f64 / 1389.
                } else {
                    0.
                };
                let measured = 1200. * (v.frequency_at(out, tick) / p.frequency_at(n, tick)).log2();
                worst = worst.max((measured - correction * weight).abs());
                checks += 1;
            }
        }
    }
    println!("morph 400 EDO pairs, {checks} ticks max error {worst:.12} cents");
    assert!(worst < 0.0000001);
}

#[test]
fn audio_follows_the_curve_during_a_sustain() {
    let mut p = one(19, 4);
    p.tempo = vec![
        tempo::Point {
            tick: 1200,
            bpm: 120.,
        },
        tempo::Point {
            tick: 2160,
            bpm: 60.,
        },
    ];
    let v = apply(
        &p,
        json!({"op":"morph","tracks":[1],"target_edo":12,
        "points":[{"tick":960,"value":1},{"tick":2880,"value":0}]}),
    )
    .unwrap();
    let mut r = Render::new(
        &v,
        Region {
            from: 0,
            to: Some(3840),
            ..Default::default()
        },
        &mut Cache::default(),
        &|_| unreachable!(),
    )
    .unwrap();
    let mut zeros = vec![];
    let mut prior = 0.;
    for f in 0..(RATE * 3) {
        let now = r.frame()[0] as f64;
        if prior <= 0. && now > 0. {
            zeros.push(f as f64 - now / (now - prior));
        }
        prior = now;
    }
    let mut worst = 0f64;
    for pair in zeros.windows(2).skip(30) {
        let hz = RATE as f64 / (pair[1] - pair[0]);
        let tick = p.clock().tick_at((pair[1] + pair[0]) * 0.5 / RATE as f64);
        let x = ((tick - 960.) / 1920.).clamp(0., 1.);
        let expected = 442. * (0.25 * (1. - x) + 4. / 19. * x).exp2();
        worst = worst.max((1200. * (hz / expected).log2()).abs());
    }
    println!(
        "morph measured max single-cycle error {worst:.5} cents at {} wave crossings",
        zeros.len()
    );
    assert!(zeros.len() > 1440 && worst < 0.035);
}

#[test]
fn held_values_and_multitrack_selection_are_exact() {
    let mut p = one(19, 1);
    let mut t = p.tracks[0].clone();
    t.id = 2;
    t.notes[0].id = 2;
    t.notes[0].step = -1;
    let mut copy = t.notes[0].clone();
    copy.id = 3;
    copy.start = 1234;
    copy.step = 4;
    t.notes.push(copy.clone());
    p.tracks.push(t);
    p.next_track = 3;
    p.next_note = 4;
    let v = apply(
        &p,
        json!({"op":"morph","tracks":[1,2],"ids":[2,1],"target_edo":12,"anchor":0,
        "points":[{"tick":8790,"value":1}]}),
    )
    .unwrap();
    for (t, step) in [1., -1.].into_iter().enumerate() {
        let n = &v.tracks[t].notes[0];
        assert!((v.frequency(n) - 442. * (step / 12f64).exp2()).abs() < 1e-8);
        assert!(n.bend.is_empty());
    }
    assert_eq!(v.tracks[1].notes[1], copy);
    let p = one(2, 1);
    let v = apply(
        &p,
        json!({"op":"morph","tracks":[1],"target_edo":3,
        "points":[{"tick":0,"value":1}]}),
    )
    .unwrap();
    let n = &v.tracks[0].notes[0];
    assert!(!n.bend.is_empty() && n.fine.abs() <= 100.);
    assert!((v.frequency_at(n, 10) - 442. * (2. / 3f64).exp2()).abs() < 1e-8);
}
#[test]
fn rejects_unrepresentable_extremes_and_invalid_inputs_atomically() {
    let mut p = one(19, 1);
    let op = json!({"op":"morph","tracks":[1],"target_edo":12,
        "points":[{"tick":0,"value":0},{"tick":3840,"value":1}]});
    for (field, v) in [
        ("points", json!([])),
        ("points", json!([{"tick":0,"value":1.01}])),
        ("points", json!([{"tick":3,"value":0},{"tick":3,"value":1}])),
        ("tracks", json!([1, 1])),
        ("tracks", json!([])),
        ("ids", json!([2])),
        ("anchor", json!(1000)),
        ("target_edo", json!(601)),
    ] {
        let mut bad = op.clone();
        bad[field] = v;
        assert!(apply(&p, bad).is_err());
    }
    p.tracks[0].notes[0].bend = vec![
        Bend {
            at: 0.,
            cents: -1200.,
        },
        Bend {
            at: 1.,
            cents: 1200.,
        },
    ];
    let original = p.clone();
    assert!(apply(&p, op).is_err());
    assert_eq!(p, original);
}
