use edo::{
    bank::RATE,
    edit, export, midi,
    music::*,
    synth::{Cache, Region, Render},
    tempo::{LIMIT, Point, Query},
};
use serde_json::{Value, from_value, json};

fn change(p: &Project, items: Value) -> edo::Result<Project> {
    edit::edited(p, from_value(items).unwrap())
}
fn source() -> Project {
    let mut p = Project::blank();
    p.bpm = 120.;
    p.bars = 4;
    p.loop_end = p.length();
    p.space = 0.;
    p.echo = 0.;
    p.tracks[0].tone.pure = true;
    change(&p,json!([{"op":"write","track":1,"notes":[{"start":0,"step":0,"duration":9600,"velocity":112}]}])).unwrap()
}
fn varied() -> Project {
    change(&source(),json!([{"op":"tempo","points":[{"tick":960,"bpm":60},{"tick":1920,"bpm":150},{"tick":4321,"bpm":103.2654},{"tick":7000,"bpm":300}]}])).unwrap()
}
fn player(p: &Project, from: u32, to: u32, looping: bool) -> Render {
    Render::new(
        p,
        Region {
            from,
            to: Some(to),
            looping,
            track: None,
        },
        &mut Cache::default(),
        &|_| unreachable!(),
    )
    .unwrap()
}
#[test]
fn absolute_and_relative_time_on_4096_changes() {
    let mut p = varied();
    assert_eq!(p.seconds(960), 0.5);
    assert_eq!(p.seconds(1920), 1.5);
    assert_eq!(p.seconds_between(960, 1920), 1.);
    assert_eq!(p.after(960, 1.4), 2880);
    assert_eq!(p.bpm_at(959), 120.);
    assert_eq!(p.bpm_at(960), 60.);
    let ask: Query = from_value(
        json!({"from":240,"to":1920,"offset":1,"ticks":[0,960,1920],"seconds":[0.5,1.5]}),
    )
    .unwrap();
    let m = ask.report(&p).unwrap();
    assert_eq!(m["seconds"][0]["bpm"], 60.);
    assert_eq!(m["matching_changes"], 2);
    assert_eq!(m["changes"][0]["tick"], 1920);
    assert_eq!(m["duration_seconds"], 1.375);
    p.bars = 512;
    p.beats_per_bar = 16;
    p.tempo = (1..=LIMIT)
        .map(|i| Point {
            tick: i as u32 * 1919,
            bpm: if i % 3 == 0 { 20.0 } else { 400. },
        })
        .collect();
    p.validate().unwrap();
    let c = p.clock();
    let mut max_err = 0f64;
    for tick in (0..p.length()).step_by(23) {
        let t = tick as f64 + 0.0625;
        let s = c.seconds_at(t);
        max_err = max_err.max((c.tick_at(s) - t).abs());
        let frame = (s * RATE as f64).round();
        assert_eq!(c.tick_at(frame / RATE as f64).round() as u32, tick);
    }
    eprintln!("tempo 4096 changes max inverse tick error {max_err}");
    assert!(max_err < 1e-6);
    assert!(p.validate().is_ok());
    p.tempo.push(Point {
        tick: p.length() - 1,
        bpm: 185.,
    });
    assert!(p.validate().is_err());
}
#[test]
fn ramps_edits_preserve_unrelated_positions() {
    let p = varied();
    let x = change(
        &p,
        json!([{"op":"tempo_ramp","from":960,"to":3000,"end_bpm":180,"every":480}]),
    )
    .unwrap();
    assert_eq!(x.bpm_at(959), 120.);
    assert_eq!(x.bpm_at(960), 60.);
    assert_eq!(x.bpm_at(3000), 180.);
    assert_eq!(x.bpm_at(4321), p.bpm_at(4321));
    assert_eq!(x.tempo.len(), 8);
    let z = change(
        &p,
        json!([{"op":"tempo","points":[{"tick":0,"bpm":212.5}]}]),
    )
    .unwrap();
    assert!(z.tempo.is_empty());
    assert_eq!(z.bpm, 212.5);
    for args in [
        json!({"op":"tempo","points":[{"tick":0,"bpm":0.0}]}),
        json!({"op":"tempo","points":[{"tick":3,"bpm":100},{"tick":3,"bpm":99}]}),
        json!({"op":"tempo","from":4,"points":[{"tick":3,"bpm":100}]}),
        json!({"op":"tempo","points":[{"tick":15360,"bpm":110}]}),
        json!({"op":"tempo_ramp","from":0,"to":6400,"end_bpm":130,"every":1}),
        json!({"op":"tempo_ramp","from":0,"to":960,"end_bpm":130,"every":0}),
        json!({"op":"tempo_ramp","from":100,"to":960,"end_bpm":401}),
    ] {
        assert!(change(&p, json!([args])).is_err(), "{args}");
    }
}
#[test]
fn each_bar_retains_its_local_time_when_moved_or_duplicated() {
    let p = varied();
    let unit = 4 * PPQ;
    for (op, order) in [
        (
            json!({"op":"section","action":"copy","first":2,"bars":1,"before":1,"copies":2}),
            vec![2, 2, 1, 2, 3, 4],
        ),
        (
            json!({"op":"section","action":"copy","first":1,"bars":1,"before":3}),
            vec![1, 2, 1, 3, 4],
        ),
        (
            json!({"op":"section","action":"delete","first":1,"bars":1}),
            vec![2, 3, 4],
        ),
        (
            json!({"op":"section","action":"delete","first":2,"bars":1}),
            vec![1, 3, 4],
        ),
        (
            json!({"op":"section","action":"delete","first":3,"bars":2}),
            vec![1, 2],
        ),
        (
            json!({"op":"section","action":"insert","first":1,"bars":1}),
            vec![0, 1, 2, 3, 4],
        ),
        (
            json!({"op":"section","action":"insert","first":3,"bars":1}),
            vec![1, 2, 0, 3, 4],
        ),
    ] {
        let q = change(&p, json!([op])).unwrap();
        let mut previous = p.bpm;
        for (i, bar) in order.into_iter().enumerate() {
            let dest = i as u32 * unit;
            for k in 0..unit {
                let expected = if bar == 0 {
                    previous
                } else {
                    p.bpm_at((bar - 1) * unit + k)
                };
                assert_eq!(expected, q.bpm_at(dest + k), "{op} {i} {k}");
            }
            previous = q.bpm_at(dest + unit - 1);
        }
    }
}
#[test]
fn held_bend_expression_pan_and_seek_follow_ticks_at_a_change() {
    // With the second quarter at half speed, its duration is exactly
    // two quarters on the reference. Its pitch/gain slope halves as well.
    let mut variable = source();
    variable.tempo = vec![Point {
        tick: 960,
        bpm: 60.,
    }];
    variable.tracks[0].notes[0].duration = 1920;
    variable.tracks[0].notes[0].bend = vec![Bend {
        at: 1.,
        cents: 300.,
    }];
    let mut reference = source();
    reference.tracks[0].notes[0].duration = 2880;
    reference.tracks[0].notes[0].bend = vec![
        Bend {
            at: 1. / 3.,
            cents: 150.,
        },
        Bend {
            at: 1.,
            cents: 300.,
        },
    ];
    let pt = |tick, value| edo::automation::Point { tick, value };
    variable.tracks[0].automation.expression = vec![pt(1920, 0.2)];
    variable.tracks[0].automation.pan = vec![pt(1920, 1.)];
    reference.tracks[0].automation.expression = vec![pt(960, 0.6), pt(2880, 0.2)];
    reference.tracks[0].automation.pan = vec![pt(960, 0.5), pt(2880, 1.)];
    for (start, reference_start) in [(0, 0), (480, 480), (960, 960), (1350, 1740)] {
        let mut r = player(&variable, start, 1920, false);
        let mut expected = player(&reference, reference_start, 2880, false);
        let frames = 72000 - reference_start * 25;
        assert_eq!(r.frames(), frames as u64 + 3 * 48000);
        assert_eq!(r.frames(), expected.frames());
        let mut max_delta = 0f32;
        for i in 0..frames + 512 {
            if i == frames {
                assert_eq!(r.tick(), 1920);
            }
            let a = r.frame();
            let b = expected.frame();
            max_delta = max_delta.max((a[0] - b[0]).abs()).max((a[1] - b[1]).abs());
        }
        eprintln!("tempo bend + expression + pan, start {start} max sample error {max_delta}");
        assert!(max_delta < 2e-6);
    }
    variable.loop_start = 480;
    variable.loop_end = 1920;
    let mut r = player(&variable, 480, 1920, true);
    for _ in 0..3 {
        for _ in 0..12000 {
            r.frame();
        }
        assert_eq!(r.tick(), 960);
        for _ in 0..48000 {
            r.frame();
        }
        assert_eq!(r.tick(), 1920);
        r.frame();
        assert_eq!(r.tick(), 480);
        for _ in 1..12000 {
            r.frame();
        }
        assert_eq!(r.tick(), 960);
        for _ in 0..48000 {
            r.frame();
        }
    }
}
#[test]
fn midi_conductor_crops_tempo_and_markers_without_reordering() {
    let p = change(
        &varied(),
        json!([{"op":"marker","bar":2,"name":"Выше"},{"op":"marker","bar":3,"name":"Снова"}]),
    )
    .unwrap();
    for split in [true, false] {
        for (from, to) in [
            (0, p.length()),
            (480, 9000),
            (960, 7680),
            (1488, 6087),
            (2153, 6720),
            (4100, 8200),
        ] {
            let range = Region {
                from,
                to: Some(to),
                ..Default::default()
            };
            let bytes = if split {
                export::midi_tracks(&p, range)
            } else {
                export::midi(&p, range)
            }
            .unwrap();
            let (q, report) = midi::import(&bytes, "Tempo", 19, 440., true).unwrap();
            assert_eq!(
                report.tempo_changes,
                p.tempo
                    .iter()
                    .filter(|pt| pt.tick > from && pt.tick < to)
                    .count()
            );
            for k in from..to {
                assert!((q.bpm_at(k - from) - p.bpm_at(k)).abs() < 0.001);
            }
            assert!((p.seconds_between(from, to) - q.seconds(to - from)).abs() < 0.00001);
            if from == 0 {
                assert_eq!(q.markers, p.markers);
            }
        }
    }
}
