use edo::{
    counterline::{self, Plan},
    demo, edit,
    music::*,
    tuning,
};
use serde_json::{Value, json};

fn plan(v: Value) -> Plan {
    serde_json::from_value(v).unwrap()
}
fn run(p: &Project, edits: Value) -> edo::Result<Project> {
    edit::edited(p, serde_json::from_value(edits).unwrap())
}
fn line(edo: i32) -> Project {
    let mut p = Project::blank();
    p.edo = edo;
    p.scale = vec![0, edo / 5, edo / 3, edo / 2, edo * 4 / 5];
    p.tonic = edo - 2;
    let mut p=run(&p,json!([{"op":"phrase","track":1,"unit":480,"at":480,"steps":[0,1,2,null,5,4,0,-1,-3,3,2,4,1,2,0]}])).unwrap();
    p.tracks[0].notes[2].fine = 6.5;
    p.tracks[0].notes[2].bend = vec![
        Bend {
            at: 0.14,
            cents: 31.,
        },
        Bend {
            at: 0.89,
            cents: -26.25,
        },
    ];
    p.validate().unwrap();
    p
}

#[test]
fn plans_preserve_grid_or_exact_ratios_in_twenty_edos() {
    let mut max_error = 0f64;
    let mut distinct = 0;
    for edo in tuning::POPULAR {
        let p = line(edo);
        for exact in [false, true] {
            for side in ["below", "above"] {
                let spec = plan(json!({"track":1,"palette":"neutral","side":side,"exact":exact}));
                let options = counterline::compare(&p, &spec, true).unwrap();
                let variants = options["variants"].as_array().unwrap();
                assert!(!variants.is_empty());
                distinct += variants.len();
                for v in variants {
                    let result = run(&p, v["edits"].clone()).unwrap();
                    assert_eq!(p.tracks[0], result.tracks[0]);
                    assert_eq!(p.tracks[0].notes.len(), result.tracks[1].notes.len());
                    let sign = if side == "above" { 1. } else { -1. };
                    for (i, (a, b)) in p.tracks[0]
                        .notes
                        .iter()
                        .zip(&result.tracks[1].notes)
                        .enumerate()
                    {
                        assert_eq!(
                            (a.start, a.duration, &a.bend),
                            (b.start, b.duration, &b.bend)
                        );
                        assert!(!p.tracks[0].notes.iter().any(|n| n.id == b.id));
                        let target =
                            tuning::ratio_cents(v["intervals"][i][1].as_str().unwrap()).unwrap();
                        let stated = v["intervals"][i][2].as_f64().unwrap();
                        if !exact {
                            assert_eq!(b.fine, 0.)
                        }
                        for tick in (a.start..a.end()).step_by(13) {
                            let interval = sign
                                * 1200.
                                * (result.frequency_at(b, tick) / result.frequency_at(a, tick))
                                    .log2();
                            let error = (interval - target).abs();
                            assert!(interval > 0.);
                            assert!((interval - target - stated).abs() < 1e-8);
                            if exact {
                                max_error = max_error.max(error);
                            } else {
                                assert!(error < 600. / edo as f64 + 1e-7, "{edo} error {error}");
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(max_error < 1e-8);
    assert!(distinct > 170);
    eprintln!(
        "Second voice, {distinct} variants across 20 grids / 2 sides / 2 tunings. Max ratio error {max_error:.12} cents"
    );
}
#[test]
fn distinct_and_reproducible_with_existing_arrangement() {
    let p = demo::study();
    let spec = plan(json!({"track":1,"palette":"septimal","in_scale":true,"instrument":452}));
    let a = counterline::compare(&p, &spec, true).unwrap();
    let b = counterline::compare(&p, &spec, true).unwrap();
    assert_eq!(a, b);
    let list = a["variants"].as_array().unwrap();
    assert_eq!(list.len(), 3);
    for v in list {
        assert_eq!(v["outside_scale"], 0);
        let result = run(&p, v["edits"].clone()).unwrap();
        assert_eq!(&result.tracks[..4], p.tracks.as_slice());
        let reply = result.tracks.last().unwrap();
        assert_eq!(reply.instrument, 452);
        assert!(
            reply
                .notes
                .iter()
                .all(|n| p.scale.contains(&(n.step - p.tonic).rem_euclid(p.edo)))
        );
    }
    assert!(
        list[1]["contrary_moves"].as_u64().unwrap() > list[0]["contrary_moves"].as_u64().unwrap()
    );
}
#[test]
fn append_overlapping_notes_and_one_custom_ratio() {
    let mut p = line(31);
    p.tracks[0].notes[2].duration = 1740;
    p.tracks.push(Track::new(2, "Вторая".into(), 101));
    p.next_track = 3;
    let spec = plan(
        json!({"track":1,"ids":[3,4],"exact":true,"ratios":["11/9"],"destination":2,"velocity_delta":-126}),
    );
    let a = counterline::compare(&p, &spec, false).unwrap();
    assert_eq!(a["variants"].as_array().unwrap().len(), 1);
    let result = run(&p, a["variants"][0]["edits"].clone()).unwrap();
    assert_eq!(result.tracks.len(), 2);
    let first = &result.tracks[1].notes[0];
    assert_eq!(first.end(), result.tracks[1].notes[1].start);
    assert_eq!(first.velocity, 1);
    assert_eq!(result.tracks[0], p.tracks[0]);
    for tick in first.start..first.end() {
        let ratio =
            result.frequency_at(&p.tracks[0].notes[2], tick) / result.frequency_at(first, tick);
        assert!((ratio - 11. / 9.).abs() < 1e-10);
    }
}
#[test]
fn invalid_requests_are_atomic() {
    let p = demo::study();
    let acoustic = run(
        &p,
        json!([{"op":"counterline","track":1,"instrument":1001}]),
    )
    .unwrap();
    assert_eq!(acoustic.tracks.last().unwrap().instrument, 1001);
    for mut bad in [
        json!({"track":3}),
        json!({"track":1,"ids":[]}),
        json!({"track":1,"ratios":["x"]}),
        json!({"track":1,"ratios":["1/3"]}),
        json!({"track":1,"ids":[1,1]}),
        json!({"track":1,"destination":1}),
        json!({"track":1,"instrument":1025}),
        json!({"track":1,"velocity_delta":-128}),
    ] {
        assert!(counterline::compare(&p, &plan(bad.clone()), true).is_err());
        bad["op"] = json!("counterline");
        assert!(run(&p, json!([bad])).is_err());
    }
    assert_eq!(demo::study(), p);
}
