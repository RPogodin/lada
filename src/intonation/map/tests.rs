use super::*;
use crate::{edit, tuning};

fn source() -> Project {
    let mut p = Project::blank();
    p.edo = 31;
    p.scale.clear();
    p.tracks.push(Track::new(2, "Guide".into(), 55));
    p.next_track = 3;
    edit::edited(
        &p,
        serde_json::from_value(json!([
            {"op":"write","track":1,"notes":[{"start":0,"duration":6000,"step":5}]},
            {"op":"write","track":2,"notes":[{"start":229,"duration":1000,"step":0,"fine":-3.5,
                "bend":[{"at":0.0,"cents":0.},{"at":1.0,"cents":20.}]},
                {"start":1777,"duration":283,"step":-31}]}
        ]))
        .unwrap(),
    )
    .unwrap()
}
fn query() -> Query {
    Query {
        revision: 1,
        track: Some(1),
        steps: Some(vec![0, 31, -31, 18, 1, 7, -13]),
        at: 729,
        ..Default::default()
    }
}
fn row(result: &Value, index: usize, step: i32) -> &Value {
    result["columns"][index]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r[0] == step)
        .unwrap()
}

#[test]
fn matching_rows_preserve_exact_note_and_bend_at_half_open_tick() {
    let mut p = source();
    let mut q = query();
    let report = read(&p, &q, false).unwrap();
    let r = row(&report, 0, 18);
    assert_eq!(r[2], 2);
    assert_eq!(r[3], 3);
    assert_eq!(r[4], 2);
    let error = 1200. * 18. / 31. - 6.5 - 1200. * 1.5f64.log2();
    assert!((r[5].as_f64().unwrap() - error).abs() < 0.00051);
    assert_eq!(row(&report, 0, 0)[6], 2);
    assert_eq!(row(&report, 0, 1)[6], 2);
    assert_eq!(row(&report, 0, -13)[3], 3);
    assert_eq!(row(&report, 0, -13)[4], 4);
    let all = report["columns"][0]["rows"].as_array().unwrap();
    assert!(all.windows(2).all(|w| w[0][1].as_u64() >= w[1][1].as_u64()));
    let ui = read(&p, &q, true).unwrap();
    for step in q.steps.as_ref().unwrap() {
        assert_eq!(row(&report, 0, *step), row(&ui, 0, *step));
    }
    q.at = 1229;
    assert_eq!(
        read(&p, &q, false).unwrap()["columns"][0]["rows"],
        json!([])
    );
    q.at = 1777;
    p.tracks[0].solo = true;
    assert_eq!(
        read(&p, &q, false).unwrap()["columns"][0]["rows"],
        json!([])
    );
    q.include_muted = Some(true);
    let r = read(&p, &q, false).unwrap();
    assert_eq!(row(&r, 0, 0), &json!([0, 100, 3, 2, 1, 0., null]));
    q.anchor_track = Some(1);
    let r = read(&p, &q, false).unwrap();
    assert_eq!(row(&r, 0, 0)[2], 1);
}
#[test]
fn grid_has_real_boundaries_fallback_and_bounded_answers() {
    let mut p = source();
    let mut q = Query {
        at: 0,
        to: Some(3500),
        unit: Some(480),
        ..query()
    };
    let r = read(&p, &q, true).unwrap();
    let ticks = r["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["tick"].as_u64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        ticks,
        [
            0, 229, 480, 960, 1229, 1440, 1777, 1920, 2060, 2400, 2880, 3360
        ]
    );
    assert_eq!(r["sampled"], false);
    assert_eq!(
        read(&p, &q, false).unwrap()["columns"]
            .as_array()
            .unwrap()
            .len(),
        8
    );
    q.unit = Some(0);
    assert!(read(&p, &q, true).is_err());
    q.unit = Some(1);
    assert!(read(&p, &q, false).is_err());
    p.tracks[1].notes.clear();
    for i in 0..500 {
        let mut n = p.tracks[0].notes[0].clone();
        n.id = 5 + i;
        n.start = i * 5;
        n.duration = 3;
        p.tracks[1].notes.push(n);
    }
    p.next_note = 505;
    p.validate().unwrap();
    let r = read(&p, &q, true).unwrap();
    assert_eq!(r["sampled"], true);
    assert!(r["columns"].as_array().unwrap().len() <= 176);
    q.steps = Some(vec![-5 * p.edo - 1]);
    assert!(read(&p, &q, true).is_err());
    q.steps = Some(vec![0, 1, 1]);
    assert!(read(&p, &q, true).is_err());
    q.steps = Some(vec![1]);
    q.max_cents = Some(2.);
    assert!(read(&p, &q, true).is_err());
    q.max_cents = None;
    q.reference_step = Some(-6 * p.edo);
    assert!(read(&p, &q, true).is_err());
}
#[test]
fn independent_grid_accuracy_and_inversions() {
    let mut cases = 0;
    let mut worst = 0f64;
    let mut p = source();
    let mut q = query();
    q.reference_step = Some(0);
    for edo in tuning::MIN_EDO..=tuning::MAX_EDO {
        p.edo = edo;
        let mut steps = vec![-5 * edo, -edo, -1, 0, 1, edo, 4 * edo];
        for i in 0..12 {
            steps.push((i * 431 + edo * 2) % (9 * edo) - 5 * edo);
        }
        steps.sort_unstable();
        steps.dedup();
        q.steps = Some(steps.clone());
        for prime in [3, 5, 7, 11, 13] {
            q.prime = Some(prime);
            let d = read(&p, &q, false).unwrap();
            let candidates = palette(prime);
            for s in &steps {
                let r = row(&d, 0, *s);
                let freq_ratio = (*s as f64 / edo as f64).exp2();
                let a = r[3].as_f64().unwrap();
                let b = r[4].as_f64().unwrap();
                assert_eq!(gcd(a as i32, b as i32), 1);
                let diff = 1200. * (freq_ratio * b / a).log2();
                let nearest = candidates
                    .iter()
                    .map(|v| {
                        let x = 1200. * freq_ratio.log2() - v.cents;
                        (x - (x / 1200.).round() * 1200.).abs()
                    })
                    .fold(f64::INFINITY, f64::min);
                assert!((diff.abs() - nearest).abs() < 1e-8);
                worst = worst.max((diff - r[5].as_f64().unwrap()).abs());
                cases += 1;
            }
        }
    }
    eprintln!(
        "Interval guide {cases} pairs across 599 EDO and 5 palettes. Maximum rounded error {worst:.9} cents"
    );
    assert!(worst < 0.000501);
}

#[test]
fn audition_holds_controllers_and_never_touches_source() {
    use crate::{automation::Point, modulation::Control};
    let mut p = source();
    p.tracks[1].automation.expression = vec![Point {
        tick: 729,
        value: 0.6,
    }];
    p.tracks[1].automation.pan = vec![Point {
        tick: 729,
        value: 0.7,
    }];
    p.tracks[1].notes[0].modulation.pressure = vec![Control {
        at: 1.,
        value: 110.,
    }];
    p.tracks[1].notes[0].modulation.slide = vec![Control { at: 1., value: 4. }];
    let original = serde_json::to_string(&p).unwrap();
    let mut q = query();
    q.steps = Some(vec![18]);
    let preview = audition(&p, &q).unwrap();
    assert_eq!(preview.count(), 2);
    let voice = &preview.tracks[1];
    let n = &voice.notes[0];
    assert_eq!(n.modulation.at(0.), [55., 34.]);
    assert_eq!(n.modulation.at(1.), [55., 34.]);
    assert_eq!(voice.gain, p.tracks[1].gain * 0.6);
    assert_eq!(voice.pan, 0.7);
    assert_eq!(n.bend_at_tick(0), 10.);
    assert_eq!(n.bend_at_tick(PPQ * 2), 10.);
    assert_eq!(preview.tracks[0].notes[0].step, 18);
    assert_eq!(preview.tracks[0].notes[0].duration, 2 * PPQ);
    q.reference_step = Some(-5);
    let fixed = audition(&p, &q).unwrap();
    assert_eq!(fixed.tracks[0].notes.len(), 2);
    assert!(fixed.tracks[1].notes.is_empty());
    assert_eq!(serde_json::to_string(&p).unwrap(), original);
}
