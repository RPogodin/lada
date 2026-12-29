use edo::{
    automation::{Lane, Query},
    edit,
    music::*,
    synth::{Cache, Region, Render},
};
use serde_json::{Value, from_value, json};
fn apply(p: &Project, items: Value) -> edo::Result<Project> {
    edit::edited(p, from_value(items).unwrap())
}
fn source() -> Project {
    let mut p = Project::blank();
    p.bpm = 120.;
    p.echo = 0.;
    p.space = 0.;
    p.loop_on = false;
    p.tracks[0].tone.pure = true;
    apply(&p,json!([{"op":"write","track":1,"notes":[{"start":0,"step":0,"duration":15000,"velocity":101}]}])).unwrap()
}
fn automated() -> Project {
    apply(&source(),json!([
        {"op":"automation","track":1,"lane":"expression","points":[{"tick":960,"value":0.1},{"tick":1920,"value":0.75},{"tick":2400,"value":0.0},{"tick":3410,"value":0.73},{"tick":8320,"value":0.2},{"tick":12345,"value":0.8}]},
        {"op":"automation","track":1,"lane":"pan","points":[{"tick":0,"value":-1.0},{"tick":960,"value":1.0},{"tick":1210,"value":0.0},{"tick":2854,"value":-0.8},{"tick":12073,"value":0.76}]}
    ])).unwrap()
}
fn render(p: &Project, from: u32) -> Render {
    Render::new(
        p,
        Region {
            from,
            ..Region::default()
        },
        &mut Cache::default(),
        &|_| unreachable!(),
    )
    .unwrap()
}
#[test]
fn continuous_and_equal_power_when_seeking_and_during_playback() {
    let a = source();
    let b = automated();
    let ctrl = &b.tracks[0].automation;
    for from in [0, 793, 1800, 2511, 7200] {
        let mut orig = render(&a, from);
        let mut changed = render(&b, from);
        let mut max_error = 0f32;
        for i in 0..110000 {
            let signal = orig.frame()[0] * std::f32::consts::SQRT_2;
            let sample = changed.frame();
            let tick = from + i / 25;
            let mix = |lane| {
                let now = ctrl.at(lane, tick);
                (now + (ctrl.at(lane, tick + 1) - now) * (i % 25) as f64 / 25.) as f32
            };
            let gain = mix(Lane::Expression);
            let theta = (1. + mix(Lane::Pan)) * std::f32::consts::FRAC_PI_4;
            for (k, v) in [theta.cos(), theta.sin()].iter().enumerate() {
                max_error = max_error.max((sample[k] - signal * v * gain).abs());
            }
        }
        assert!(max_error < 1e-6, "from {from}, sample error {max_error}");
    }
}
#[test]
fn editing_points_is_scoped_and_queryable() {
    let p = automated();
    let q: Query =
        from_value(json!({"track":1,"lane":"expression","from":480,"to":960,"revision":88}))
            .unwrap();
    let answer = q.read(&p).unwrap();
    assert!((answer["value_from"].as_f64().unwrap() - 0.55).abs() < 1e-9);
    assert_eq!(answer["matching_points"], 1);
    let b=apply(&p,json!([{"op":"automation","track":1,"lane":"expression","from":960,"to":1920,"points":[{"tick":1200,"value":0.61}]}])).unwrap();
    assert_eq!(b.tracks[0].automation.expression[0].tick, 1200);
    assert_eq!(b.tracks[0].automation.expression.len(), 5);
    assert_eq!(b.tracks[0].automation.pan, p.tracks[0].automation.pan);
    let copy = apply(
        &p,
        json!([{"op":"clone_track","track":1},{"op":"clone_track","track":1,"empty":true}]),
    )
    .unwrap();
    assert_eq!(copy.tracks[0].automation, copy.tracks[1].automation);
    assert!(copy.tracks[2].automation.is_empty());
    let cleared = apply(
        &p,
        json!([{"op":"automation","track":1,"lane":"expression","points":[]}]),
    )
    .unwrap();
    assert_eq!(cleared.tracks[0].automation.at(Lane::Expression, 1200), 1.);
    for points in [
        json!([{"tick":0,"value":1.1}]),
        json!([{"tick":0,"value":-0.1}]),
        json!([{"tick":10,"value":0.1},{"tick":10,"value":0.1}]),
        json!([{"tick":u32::MAX,"value":0.1}]),
    ] {
        assert!(
            apply(
                &p,
                json!([{"op":"automation","track":1,"lane":"expression","points":points}])
            )
            .is_err()
        );
    }
}
#[test]
fn sections_follow_source_automation_at_every_tick() {
    let p = automated();
    let bar = 4 * PPQ;
    for (action, first, size, before, copies) in [
        ("insert", 1, 2, None, None),
        ("insert", 4, 1, None, None),
        ("insert", 9, 2, None, None),
        ("delete", 3, 1, None, None),
        ("delete", 1, 5, None, None),
        ("delete", 5, 4, None, None),
        ("copy", 1, 3, Some(9), Some(2)),
        ("copy", 3, 3, Some(1), None),
        ("copy", 1, 3, Some(3), Some(3)),
    ] {
        let result=apply(&p,json!([{"op":"section","action":action,"first":first,"bars":size,"before":before,"copies":copies}])).unwrap();
        let from = (first - 1) * bar;
        let width = size * bar;
        let amount = width * copies.unwrap_or(1);
        let where_ = (before.unwrap_or(first) - 1) * bar;
        for t in 0..result.length() {
            let src = if t < where_ {
                t
            } else if action == "delete" {
                t + amount
            } else if t < where_ + amount {
                if action == "copy" {
                    from + (t - where_) % width
                } else {
                    where_.saturating_sub(1)
                }
            } else {
                t - amount
            };
            for lane in [Lane::Expression, Lane::Pan] {
                let a = p.tracks[0].automation.at(lane, src);
                let b = result.tracks[0].automation.at(lane, t);
                assert!(
                    (a - b).abs() < 1e-10,
                    "{action} at {where_} tick {t} was {src} got {b}, expected {a}"
                );
            }
        }
    }
}

#[test]
fn controllers_preserve_sounding_values_in_both_midi_formats() {
    use edo::{export, midi};
    let mut p = automated();
    p.tracks[0].pan = 0.16;
    p.tracks[0].notes[0].bend = vec![
        Bend {
            at: 0.51,
            cents: 25.75,
        },
        Bend {
            at: 0.71,
            cents: -89.8,
        },
    ];
    let mut other = p.tracks[0].notes[0].clone();
    other.step = 7;
    other.id = 2;
    other.start = 220;
    other.duration = 14000;
    p.next_note = 3;
    p.tracks[0].notes.push(other);
    let mut worst = [0f64; 2];
    for start in [0, 150, 991, 2601, 8021] {
        let region = Region {
            from: start,
            to: Some(14400),
            ..Region::default()
        };
        for bytes in [
            export::midi_tracks(&p, region).unwrap(),
            export::midi(&p, region).unwrap(),
        ] {
            let (q, report) = midi::import(&bytes, "Automation", p.edo, 440., true).unwrap();
            assert_eq!(report.tracks, 1);
            assert_eq!(report.automated_tracks, 1);
            assert_eq!(report.mixed_controllers, 0);
            let input = &p.tracks[0];
            let output = &q.tracks[0];
            for time in start..14400 {
                for (i, lane) in [Lane::Expression, Lane::Pan].into_iter().enumerate() {
                    let actual = |t: &Track, at| {
                        let v = t.automation.at(lane, at);
                        if lane == Lane::Pan {
                            (t.pan as f64 + v).clamp(-1., 1.)
                        } else {
                            v
                        }
                    };
                    let error = (actual(input, time) - actual(output, time - start)).abs();
                    worst[i] = worst[i].max(error);
                }
            }
        }
    }
    eprintln!(
        "MIDI control roundtrip, maximum error: expression {:.6}, pan {:.6}",
        worst[0], worst[1]
    );
    assert!(worst[0] < 0.013);
    assert!(worst[1] < 0.022);
}
