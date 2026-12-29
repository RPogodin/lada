use edo::{demo, edit, music::*};
use serde_json::{Value, from_value, json};

fn apply(p: &Project, items: Value) -> edo::Result<Project> {
    edit::edited(p, from_value(items).unwrap())
}
#[test]
fn copy_layers_and_preserve_markers() {
    let mut p = demo::study();
    p.tracks[0].mute = true;
    p.loop_start = 0;
    p.loop_end = p.length();
    let result=apply(&p,json!([{"op":"section","action":"copy","first":1,"bars":4,"before":9,"copies":2,"transpose":1},
          {"op":"marker","bar":9,"name":"Реприза"}])).unwrap();
    assert_eq!(result.bars, 16);
    assert_eq!(result.loop_end, result.length());
    assert_eq!(
        result
            .markers
            .iter()
            .map(|m| (m.bar, m.name.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (1, p.markers[0].name.as_str()),
            (5, p.markers[1].name.as_str()),
            (9, "Реприза"),
            (13, p.markers[0].name.as_str())
        ]
    );
    for t in &p.tracks {
        let after = result.track(t.id).unwrap();
        let added = after.notes.iter().filter(|n| n.id >= p.next_note).count();
        let first = t.notes.iter().filter(|n| n.start < 16 * PPQ).count();
        assert_eq!(added, first * 2);
        for n in t.notes.iter().filter(|n| n.start < 16 * PPQ) {
            assert!(
                after
                    .notes
                    .iter()
                    .any(|m| m.step == n.step + 1 && m.start == n.start + 32 * PPQ)
            );
        }
    }
    let short = apply(
        &result,
        json!([{"op":"section","action":"delete","first":9,"bars":8}]),
    )
    .unwrap();
    assert_eq!(short.tracks, p.tracks);
    assert_eq!(short.markers, p.markers);
    assert!(short.next_note > p.next_note);
}

#[test]
fn crossing_notes_preserve_motion_on_both_sides() {
    let u = 4 * PPQ;
    let base=apply(&Project::blank(),json!([{"op":"write","track":1,"notes":[
      {"step":3,"start":u/2,"duration":3*u,"fine":-1.25,"bend":[{"at":0.16,"cents":-11.},{"at":0.65,"cents":34.},{"at":1.0,"cents":9.}]}
    ]}])).unwrap();
    let original = &base.tracks[0].notes[0];
    let test = |p: &Project, segments: &[(u32, u32, u32)]| {
        assert_eq!(p.tracks[0].notes.len(), segments.len());
        for (n, &(start, end, source)) in p.tracks[0].notes.iter().zip(segments) {
            assert_eq!(n.start, start);
            assert_eq!(n.end(), end);
            assert_eq!(n.fine, original.fine);
            for k in (0..=n.duration).step_by(7) {
                let diff = n.bend_at_tick(start + k) - original.bend_at_tick(source + k);
                assert!(diff.abs() < 1e-8, "{k} {diff}");
            }
        }
    };
    let p = apply(
        &base,
        json!([{"op":"section","action":"insert","first":2,"bars":2}]),
    )
    .unwrap();
    test(&p, &[(u / 2, u, u / 2), (3 * u, 11 * u / 2, u)]);
    let p = apply(
        &base,
        json!([{"op":"section","action":"delete","first":2,"bars":2}]),
    )
    .unwrap();
    test(&p, &[(u / 2, u, u / 2), (u, 3 * u / 2, 3 * u)]);
    let p = apply(
        &base,
        json!([{"op":"section","action":"copy","first":2,"bars":1}]),
    )
    .unwrap();
    test(
        &p,
        &[
            (u / 2, 2 * u, u / 2),
            (2 * u, 3 * u, u),
            (3 * u, 9 * u / 2, 2 * u),
        ],
    );
}

#[test]
fn loop_follows_original_bars_and_limits_are_transactional() {
    let mut p = Project::blank();
    let u = p.beats_per_bar * PPQ;
    p.loop_start = u;
    p.loop_end = 3 * u;
    let after = apply(
        &p,
        json!([{"op":"section","action":"insert","first":2,"bars":2}]),
    )
    .unwrap();
    assert_eq!((after.loop_start, after.loop_end), (3 * u, 5 * u));
    let after = apply(
        &after,
        json!([{"op":"section","action":"delete","first":4,"bars":2}]),
    )
    .unwrap();
    assert_eq!((after.loop_start, after.loop_end), (0, p.length()));
    for e in [
        json!({"op":"section","action":"copy","first":0,"bars":2}),
        json!({"op":"section","action":"copy","first":1,"bars":2,"copies":4294967295u32}),
        json!({"op":"section","action":"insert","first":9,"bars":505}),
        json!({"op":"section","action":"delete","first":1,"bars":8}),
        json!({"op":"section","action":"delete","first":9,"bars":8}),
        json!({"op":"marker","bar":0,"name":"test"}),
        json!({"op":"marker","bar":1,"name":""}),
    ] {
        assert!(apply(&p, json!([{"op":"marker","bar":2,"name":"Вступление"},e])).is_err());
    }
    assert!(p.markers.is_empty());
}
