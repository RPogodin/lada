use edo::{edit, motif::Plan, music::*, tuning};
use serde_json::{Value, json};

fn predict(p: &Project, query: Value) -> edo::Result<Value> {
    let plan: Plan = serde_json::from_value(query).unwrap();
    plan.compare(p)
}
fn run(p: &Project, items: Value) -> edo::Result<Project> {
    edit::edited(p, serde_json::from_value(items).unwrap())
}
fn make(edo: i32) -> Project {
    let mut p = Project::blank();
    p.edo = edo;
    p.scale = vec![
        0,
        edo / 6,
        edo / 4,
        edo * 5 / 12,
        edo * 7 / 12,
        edo * 2 / 3,
        edo * 5 / 6,
    ];
    p.scale.dedup();
    p.tonic = 0;
    let mut p=run(&p,json!([{"op":"phrase","track":1,"unit":240,"at":480,"steps":[0,1,2,null,4,3,2,1,-1,0,1,0],"degrees":true,"lengths":[1,1,2,1],"accents":[10,-5,2]}])).unwrap();
    p.tracks[0].notes[2].fine = 28.75;
    p.tracks[0].notes[2].bend = vec![
        Bend {
            at: 0.2,
            cents: 21.75,
        },
        Bend {
            at: 1.,
            cents: -46.,
        },
    ];
    p.validate().unwrap();
    p
}
#[test]
fn all_twenty_edos_keep_rhythm_expression_and_pinned_pitches() {
    let mut total = 0;
    let mut echo = 0.;
    let mut color = 0.;
    let mut paired = 0;
    for edo in tuning::POPULAR {
        for in_scale in [false, true] {
            let p = make(edo);
            for seed in 0..4 {
                let args = json!({"track":1,"pin":[1,6,11],"seed":seed,"in_scale":in_scale});
                let result = predict(&p, args.clone()).unwrap();
                assert_eq!(result, predict(&p, args).unwrap());
                assert_eq!(result["notes"], 11);
                let choices = result["variants"].as_array().unwrap();
                let metric = |style: &str| {
                    choices
                        .iter()
                        .find(|v| v["style"] == style)
                        .and_then(|v| v["mean_interval_distance_from_12edo_cents"].as_f64())
                };
                if !in_scale && let (Some(a), Some(b)) = (metric("echo"), metric("color")) {
                    echo += a;
                    color += b;
                    paired += 1;
                }
                for (i, v) in choices.iter().enumerate() {
                    total += 1;
                    assert!(
                        choices[..i]
                            .iter()
                            .all(|other| v["steps"] != other["steps"])
                    );
                    let candidate = run(&p, v["edits"].clone()).unwrap();
                    let mut changed = 0;
                    for (i, (a, b)) in p.tracks[0]
                        .notes
                        .iter()
                        .zip(&candidate.tracks[0].notes)
                        .enumerate()
                    {
                        assert_eq!(v["steps"][i], b.step);
                        let mut copy = a.clone();
                        copy.step = b.step;
                        assert_eq!(&copy, b);
                        if [1, 6, 11].contains(&a.id) {
                            assert_eq!(a, b);
                        }
                        if in_scale {
                            assert!(p.scale.contains(&b.step.rem_euclid(edo)))
                        }
                        changed += usize::from(a.step != b.step);
                    }
                    assert!(changed >= 1);
                    assert_eq!(v["changed"], changed);
                }
            }
        }
    }
    println!(
        "{total} variations, {paired} pairs: average interval departure from 12 EDO {:.3} vs {:.3} cents (echo vs color)",
        echo / (paired as f64),
        color / (paired as f64)
    );
    assert!(total >= 360 && paired >= 70 && color > echo);
}
#[test]
fn copy_to_a_new_bar_uses_the_future_accompaniment_without_overwriting() {
    let p = make(31);
    let at = p.length() + PPQ / 2;
    let expanded=run(&p,json!([{"op":"settings","bars":10},{"op":"add_track","instrument":101,"name":"Бас"},{"op":"phrase","track":2,"unit":960,"at":at,"steps":[-31,-31,-29,-29,-31]}])).unwrap();
    let spec = json!({"track":1,"at":at,"seed":67});
    let report = predict(&expanded, spec.clone()).unwrap();
    assert!(report["with_backing"].as_u64().unwrap() >= 8);
    let recipe = report["variants"][0]["edits"].clone();
    let new = run(&expanded, recipe.clone()).unwrap();
    assert_eq!(new.tracks[1], expanded.tracks[1]);
    assert_eq!(&new.tracks[0].notes[..11], &p.tracks[0].notes);
    assert_eq!(new.tracks[0].notes[11].start, at);
    assert_eq!(new.tracks[0].notes[13].bend, p.tracks[0].notes[2].bend);
    assert!(run(&new, recipe).is_err());
    let future = predict(&p, spec).unwrap();
    let new = run(&p, future["variants"][0]["edits"].clone()).unwrap();
    assert!(new.bars > p.bars);
    assert_eq!(new.bars, future["bars"]);
    assert_eq!(new.loop_end, new.length());
    assert_eq!(new.count(), 22);
}
#[test]
fn unsafe_targets_and_invalid_selections_leave_the_source_intact() {
    let p = make(19);
    for args in [
        json!({"track":1,"ids":[1]}),
        json!({"track":1,"pin":[1,1]}),
        json!({"track":1,"ids":[1,2,3],"pin":[4]}),
        json!({"track":1,"ids":[1,2],"pin":[1,2]}),
        json!({"track":1,"at":u32::MAX}),
        json!({"track":1,"at":p.tracks[0].notes[0].start+120}),
        json!({"track":1,"amount":101}),
        json!({"track":1,"amount":0}),
        json!({"track":2}),
        json!({"track":1,"ids":[1,1,2]}),
    ] {
        assert!(predict(&p, args.clone()).is_err());
        let mut op = args;
        op["op"] = json!("vary");
        assert!(run(&p, json!([op])).is_err());
    }
    let chord = run(
        &p,
        json!([{"op":"phrase","track":1,"unit":240,"at":480,"steps":[6]}]),
    )
    .unwrap();
    assert!(predict(&chord, json!({"track":1})).is_err());
    assert!(predict(&chord, json!({"track":1,"ids":[2,1,3]})).is_ok());
    assert_eq!(p, make(19));
}
#[test]
fn coarse_and_fine_grids_include_legal_extremes() {
    for edo in [2, 3, 5, 12, 53, 159, 600] {
        let mut p = make(edo);
        p.tracks[0].notes[2].step = 4 * edo;
        p.tracks[0].notes[4].step = -5 * edo;
        p.validate().unwrap();
        for amount in [1, 100] {
            let v = predict(&p, json!({"track":1,"seed":u32::MAX,"amount":amount})).unwrap();
            for choice in v["variants"].as_array().unwrap() {
                let candidate = run(&p, choice["edits"].clone()).unwrap();
                candidate.validate().unwrap();
            }
        }
    }
}
