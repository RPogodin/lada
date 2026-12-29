use super::*;
use crate::{edit, tuning::POPULAR};
use serde_json::{from_value, json};

fn request(points: Vec<Point>) -> Contour {
    Contour {
        track: 1,
        points,
        unit: None,
        gate: None,
        velocity: None,
        scale: None,
        tolerance: None,
    }
}

#[test]
fn continuous_bound_at_every_tick_and_both_sides_of_each_split() {
    let mut max = 0f64;
    let mut total = 0;
    for n in POPULAR.into_iter().chain([2, 4, 12, 600]) {
        let mut p = Project::blank();
        p.edo = n;
        let points = (0..901)
            .map(|i| {
                let x = i as f64;
                (
                    34 + i * 7,
                    n as f64
                        * ((x / 74.).sin() * 2.13
                            + (x / 15.5).cos() * 0.43
                            + (x / 6.1).sin() * 0.008),
                )
            })
            .collect();
        let mut q = request(points);
        for tolerance in [0., 1.5, 9.] {
            q.tolerance = Some(tolerance);
            let d = q.draw(&p).unwrap();
            assert!(d.notes.len() > 1);
            assert!(d.max_error_cents <= tolerance + 1e-8);
            let mut j = 1;
            let mut cursor = q.points[0].0;
            let mut worst = 0f64;
            for note in &d.notes {
                assert_eq!(note.start, cursor);
                assert!(fits_bend(&note.bend));
                for tick in note.start..=note.end() {
                    while q.points[j].0 < tick {
                        j += 1;
                    }
                    let ideal = linear(q.points[j - 1], q.points[j], tick) * 1200. / n as f64;
                    let actual =
                        note.step as f64 * 1200. / n as f64 + note.fine + note.bend_at_tick(tick);
                    worst = worst.max((actual - ideal).abs());
                    total += 1;
                }
                cursor = note.end();
            }
            assert_eq!(cursor, q.points.last().unwrap().0);
            assert!(
                (worst - d.max_error_cents).abs() < 1e-7,
                "{n} EDO at {tolerance}, {worst}"
            );
            max = max.max(worst - tolerance);
        }
    }
    println!("Contoured pitch: {total} tick checks, maximum over tolerance {max:e} cents");
}
#[test]
fn sampling_density_does_not_change_quantized_melody() {
    let mut p = Project::blank();
    p.edo = 19;
    p.tonic = 3;
    p.scale = vec![0, 3, 5, 8, 11, 13, 16];
    let sparse = vec![(0, -8.), (960, 4.), (1920, 7.), (3060, 7.), (3840, 13.)];
    let mut dense = vec![sparse[0]];
    for window in sparse.windows(2) {
        let t = window[0].0;
        for i in t + 1..=(t + 90) {
            dense.push((i, linear(window[0], window[1], i)));
        }
        dense.push(window[1]);
    }
    for scale in [false, true] {
        let opts = |points| Contour {
            unit: Some(480),
            gate: Some(0.9),
            scale: Some(scale),
            ..request(points)
        };
        let a = opts(sparse.clone()).draw(&p).unwrap();
        let b = opts(dense.clone()).draw(&p).unwrap();
        assert_eq!(a.notes, b.notes);
        assert!(a.notes.iter().any(|n| n.duration > 480));
        if scale {
            assert!(
                a.notes
                    .iter()
                    .all(|n| p.scale.contains(&(n.step - 3).rem_euclid(19)))
            );
        } else {
            assert_eq!(a.notes[0].step, -5);
            assert_eq!(a.notes[1].step, 1);
        }
    }
}
#[test]
fn a_large_interval_is_split_only_when_needed() {
    for n in [2, 13, 31, 159, 600] {
        let mut p = Project::blank();
        p.edo = n;
        let test = |steps, ticks| request(vec![(0, 0.), (ticks, steps as f64)]).draw(&p);
        assert_eq!(test(2 * n, 900).unwrap().notes.len(), 1);
        assert!(test(4 * n, 960).unwrap().notes.len() >= 2);
        assert!(test(4 * n, 1).is_err());
    }
}
#[test]
fn contour_edits_use_current_settings_and_are_atomic() {
    let p = Project::blank();
    let contour = json!({"op":"contour","track":1,"points":[[12,0],[960,28.5],[1440,33.25]]});
    let q = edit::edited(
        &p,
        from_value(json!([{"op":"settings","edo":31},contour])).unwrap(),
    )
    .unwrap();
    let n = &q.tracks[0].notes[0];
    assert_eq!(n.id, 1);
    assert_eq!(n.duration, 1428);
    assert!((q.frequency_at(n, 960) / 440. - 2f64.powf(28.5 / 31.)).abs() < 1e-9);
    for invalid in [
        json!({"points":[[0,0]]}),
        json!({"points":[[960,1],[960,4]]}),
        json!({"unit":0}),
        json!({"scale":true,"unit":240}),
        json!({"unit":1,"points":[[0,0],[4097,0]]}),
        json!({"tolerance":26}),
        json!({"points":[[0,0],[12,125]]}),
        json!({"points":[[0,0],[30721,4]]}),
    ] {
        let mut edit = contour.clone();
        edit.as_object_mut()
            .unwrap()
            .extend(invalid.as_object().unwrap().clone());
        assert!(
            edit::edited(
                &q,
                from_value(json!([{"op":"settings","title":"wrong"},edit])).unwrap()
            )
            .is_err()
        );
    }
    assert_eq!(q.title, p.title);
}
#[test]
fn constant_note_becomes_a_clean_fine_without_extra_bends() {
    let mut p = Project::blank();
    p.edo = 31;
    let d = request(vec![(0, 3.3), (240, 3.3), (480, 3.3)])
        .draw(&p)
        .unwrap();
    assert_eq!(d.notes.len(), 1);
    assert_eq!(d.notes[0].step, 3);
    assert!(d.notes[0].bend.is_empty());
    assert!((d.notes[0].fine - 0.3 * 1200. / 31.).abs() < 1e-10);
}

#[test]
fn irregular_gestures_follow_key_centers_and_split_at_the_same_pitch() {
    use crate::temperament::Temperament::*;
    for t in [Just, Pythagorean, Meantone, Slendro, Pelog] {
        let mut p = Project::blank();
        p.edo = t.rows();
        p.temperament = Some(t);
        let mut points = vec![(0, -1.5), (120, -1.), (240, 1.), (480, 2.), (600, 2.5)];
        let line = Contour {
            tolerance: Some(0.),
            ..request(points.clone())
        }
        .draw(&p)
        .unwrap();
        for &(tick, row) in &points {
            let item = line
                .notes
                .iter()
                .find(|n| n.start <= tick && tick <= n.end())
                .unwrap();
            let lower = row.floor() as i32;
            let f = row - lower as f64;
            let ideal = p.cents(lower) * (1. - f) + p.cents(lower + 1) * f;
            let actual = p.cents(item.step) + item.fine + item.bend_at_tick(tick);
            assert!((actual - ideal).abs() < 1e-6);
        }
        points.push((1200, 3.8 * p.edo as f64));
        let long = request(points).draw(&p).unwrap();
        assert!(long.notes.len() > 1);
        for pair in long.notes.windows(2) {
            let t = pair[0].end();
            assert_eq!(t, pair[1].start);
            assert!((p.frequency_at(&pair[0], t) - p.frequency_at(&pair[1], t)).abs() < 1e-6);
        }
        let flat = Contour {
            unit: Some(120),
            ..request(vec![(0, 2.), (480, 2.)])
        }
        .draw(&p)
        .unwrap();
        assert_eq!(flat.notes[0].step, 2);
        assert!(flat.max_error_cents < 1e-6);
    }
}
