use super::*;
use serde_json::{from_value, json};

#[test]
fn signed_degree_moves_against_absolute_key_lists() {
    let mut cases = 0;
    for edo in 2i32..=600 {
        let mut scale: Vec<_> = [0, 2, 3, 5, 7, 9, 10]
            .map(|s| ((s * edo + 6) / 12) % edo)
            .into();
        scale.sort_unstable();
        scale.dedup();
        let size = scale.len() as i32;
        let mut keys = vec![];
        for oct in -5..=5 {
            keys.extend(scale.iter().map(|pos| pos + edo * oct));
        }
        for step in -edo..2 * edo {
            let at = keys
                .iter()
                .enumerate()
                .min_by_key(|&(_, &k)| ((k - step).abs(), k))
                .unwrap()
                .0;
            for d in [-size * 2, -size - 1, -1, 0, 1, size + 1, size * 2] {
                let found = degree_delta(edo, &scale, step.rem_euclid(edo), d);
                assert_eq!(found, keys[(at as i32 + d) as usize] - keys[at]);
                cases += 1;
            }
        }
        assert_eq!(degree_delta(edo, &[], 1, -15), -15);
    }
    println!("Verified {cases} nearest-degree moves across 599 grids");
}

#[test]
fn combined_shift_keeps_performance_and_other_notes() {
    let mut p = crate::demo::study();
    p.tonic = 7;
    p.scale = vec![0, 4, 8, 11, 15];
    let ids: Vec<_> = p.tracks[0].notes.iter().take(4).map(|n| n.id).collect();
    p = edit::edited(
        &p,
        from_value(json!([
            {"op":"bend","track":1,"ids":ids,"points":[{"at":0.25,"cents":42.375}]},
            {"op":"modulate","track":1,"ids":ids,"pressure":[{"at":0.4,"value":87.3}]}
        ]))
        .unwrap(),
    )
    .unwrap();
    let shifted = edit::edited(
        &p,
        vec![edit::Edit::Shift(Shift {
            track: 1,
            ids: ids.clone(),
            degrees: Some(-2),
            steps: Some(1),
            cents: Some(-4.75),
            ticks: Some(27),
            velocity: Some(-7),
        })],
    )
    .unwrap();
    assert_eq!(shifted.tracks[1].notes, p.tracks[1].notes);
    for a in &p.tracks[0].notes {
        let b = shifted.tracks[0]
            .notes
            .iter()
            .find(|n| n.id == a.id)
            .unwrap();
        if !ids.contains(&a.id) {
            assert_eq!(a, b);
            continue;
        }
        assert_eq!(a.modulation, b.modulation);
        assert_eq!(a.bend, b.bend);
        assert_eq!(a.duration, b.duration);
        assert_eq!(b.fine, a.fine - 4.75);
        assert_eq!(b.velocity + 7, a.velocity);
        assert_eq!(b.start, a.start + 27);
        let relative = (a.step - p.tonic).rem_euclid(p.edo);
        assert_eq!(
            b.step,
            a.step + 1 + degree_delta(p.edo, &p.scale, relative, -2)
        );
    }
}

#[test]
fn out_of_range_never_clips_the_rest_of_a_group() {
    let p = crate::demo::study();
    let ids: Vec<_> = p.tracks[0].notes.iter().take(4).map(|n| n.id).collect();
    for invalid in [
        json!({"cents":100.1}),
        json!({"velocity":126}),
        json!({"ticks":-1}),
        json!({"ticks":i32::MAX}),
        json!({"steps":i32::MIN}),
        json!({"degrees":i32::MAX}),
        json!({"steps":19*5}),
        json!({"ids":[ids[0],ids[0]],"steps":2}),
        json!({"ticks":0}),
    ] {
        let mut op = json!({"op":"shift","track":1,"ids":ids});
        op.as_object_mut()
            .unwrap()
            .extend(invalid.as_object().unwrap().clone());
        let edits = from_value(json!([{"op":"settings","bpm":79},op])).unwrap();
        assert!(edit::edited(&p, edits).is_err());
        assert_ne!(p.bpm, 79.);
    }
}
