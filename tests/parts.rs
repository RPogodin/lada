use edo::{
    automation::{Lane, Point},
    modulation::{Control, Modulation},
    music::*,
    parts::Part,
};

fn source() -> Project {
    let mut p = Project::blank();
    p.edo = 31;
    p.reference_hz = 448.;
    p.bpm = 80.;
    p.next_note = 3;
    let t = &mut p.tracks[0];
    t.solo = true;
    t.mute = true;
    t.instrument = 1022;
    t.automation.expression = vec![
        Point {
            tick: 1500,
            value: 0.14,
        },
        Point {
            tick: 3000,
            value: 0.82,
        },
    ];
    t.automation.pan = vec![
        Point {
            tick: 1720,
            value: 0.93,
        },
        Point {
            tick: 2911,
            value: -0.23,
        },
    ];
    t.notes.push(Note {
        id: 1,
        start: 480,
        duration: 2000,
        velocity: 85,
        step: -7,
        fine: 14.25,
        bend: vec![
            Bend {
                at: 0.65,
                cents: 31.,
            },
            Bend {
                at: 0.9,
                cents: -22.,
            },
        ],
        modulation: Modulation {
            pressure: vec![Control {
                at: 0.61,
                value: 93.,
            }],
            slide: vec![Control { at: 1., value: 35. }],
            ..Default::default()
        },
    });
    let mut next = t.notes[0].clone();
    next.id = 2;
    next.start = 2480;
    next.step = 15;
    next.duration = 1500;
    t.notes.push(next);
    p.validate().unwrap();
    p
}
fn partial() -> Part {
    Part {
        track: 1,
        from: Some(971),
        to: Some(3105),
        at: Some(221),
        snap: false,
    }
}
#[test]
fn part_keeps_every_pitch_gesture_and_automation_tick_in_a_different_grid() {
    let source = source();
    let mut p = Project::blank();
    p.reference_hz = 432.;
    p.bpm = 124.;
    p.tracks[0].solo = true;
    let (new, report) = partial().add(&p, &source).unwrap();
    assert_eq!(report["clipped"], 2);
    assert_eq!(report["notes"], 2);
    assert_eq!(new.tracks.len(), 2);
    assert_eq!(new.tracks[0], p.tracks[0]);
    assert_eq!(new.bpm, p.bpm);
    assert_eq!(new.edo, p.edo);
    assert!(report["max_error_cents"].as_f64().unwrap() < 1e-10);
    assert!(report["seconds"].as_f64().unwrap() < report["source_seconds"].as_f64().unwrap());
    let a = &source.tracks[0];
    let b = &new.tracks[1];
    assert!(b.solo && !b.mute);
    assert_eq!(a.instrument, b.instrument);
    let mut peak = 0f64;
    for tick in 971..3105 {
        let shifted = tick - 971 + 221;
        for lane in [Lane::Expression, Lane::Pan] {
            let diff = (a.automation.at(lane, tick) - b.automation.at(lane, shifted)).abs();
            assert!(diff < 1e-12);
        }
        let i = usize::from(tick >= 2480);
        let x = &a.notes[i];
        let y = &b.notes[i];
        let f = source.frequency_at(x, tick);
        let g = new.frequency_at(y, shifted);
        peak = peak.max((f / g).log2().abs() * 1200.);
        let at = |n: &Note, t: u32| {
            n.modulation
                .at(f64::from(t - n.start) / f64::from(n.duration))
        };
        let c = at(x, tick);
        let d = at(y, shifted);
        assert!((c[0] - d[0]).abs() < 1e-10 && (c[1] - d[1]).abs() < 1e-10);
    }
    assert!(peak < 1e-8);
    println!(
        "cross-project 31 EDO 448Hz to 19 EDO 432Hz, 2134 ticks worst pitch deviation {peak:.3e} cents"
    );
}
#[test]
fn explicit_snap_rounds_bases_extends_meter_and_preserves_partial_loop() {
    let source = source();
    let mut p = Project::blank();
    p.beats_per_bar = 3;
    p.bars = 1;
    p.loop_end = p.length();
    let mut s = partial();
    s.at = Some(3 * PPQ);
    s.snap = true;
    let (new, report) = s.add(&p, &source).unwrap();
    assert_eq!(new.bars, 2);
    assert_eq!(new.loop_end, new.length());
    let e = report["max_error_cents"].as_f64().unwrap();
    assert!(e > 1. && e <= 600. / p.edo as f64);
    assert!(new.tracks[1].notes.iter().all(|n| n.fine == 0.));
    p.loop_end = PPQ;
    assert_eq!(s.add(&p, &source).unwrap().0.loop_end, PPQ);
    s.at = Some(u32::MAX);
    assert!(s.add(&p, &source).is_err());
    s.at = None;
    s.from = Some(0);
    s.to = Some(480);
    assert!(s.add(&p, &source).is_err());
    s.to = Some(0);
    assert!(s.add(&p, &source).is_err());
}
#[test]
fn exact_rejects_unrepresentable_base_and_same_grid_keeps_spelling() {
    let mut p = source();
    p.tracks[0].notes[0].fine = 77.;
    let s = Part {
        track: 1,
        at: None,
        from: None,
        to: None,
        snap: false,
    };
    let (next, _) = s.add(&p, &p).unwrap();
    assert_eq!(next.tracks[1].notes[0].step, -7);
    assert_eq!(next.tracks[1].notes[0].fine, 77.);
    assert_eq!(next.tracks[1].notes[0].id, 3);
    let mut tiny = Project::blank();
    tiny.edo = 2;
    tiny.scale.clear();
    tiny.tonic = 0;
    tiny.validate().unwrap();
    assert!(s.add(&tiny, &p).unwrap_err().contains("100"));
    assert!(Part { snap: true, ..s }.add(&tiny, &p).is_ok());
}
