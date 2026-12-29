use edo::{
    analysis::{Query, analyze, score},
    demo,
    music::{Bend, MAX_NOTES},
    workspace::Document,
};
use serde_json::{Value, json};
fn request(input: Value) -> Query {
    serde_json::from_value(input).unwrap()
}
fn document() -> Document {
    let mut project = demo::study();
    project.tracks[0].notes[0].bend = vec![
        Bend {
            at: 0.19,
            cents: 1.75,
        },
        Bend {
            at: 1.0,
            cents: -50.,
        },
    ];
    project.validate().unwrap();
    Document {
        revision: 2,
        author: "author".into(),
        label: "note paging".into(),
        project,
        undo: vec![],
        redo: vec![],
    }
}
#[test]
fn compact_is_lossless_paged_and_smaller() {
    let d = document();
    let full = score(&d, request(json!({"limit":500}))).unwrap();
    let count = d.project.count();
    let mut compact = vec![];
    while compact.len() < count {
        let reply = score(
            &d,
            request(json!({"revision":2,"limit":17,"offset":compact.len(),"compact":true})),
        )
        .unwrap();
        assert_eq!(reply["matching_notes"], count);
        compact.extend_from_slice(reply["notes"].as_array().unwrap());
        if reply["next_offset"].is_null() {
            break;
        }
        assert_eq!(reply["next_offset"], compact.len());
    }
    assert_eq!(compact.len(), count);
    for (row, n) in compact.iter().zip(full["notes"].as_array().unwrap()) {
        let note = &n["note"];
        let bend: Vec<_> = note["bend"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|pt| json!([pt["at"], pt["cents"]]))
            .collect();
        assert_eq!(
            *row,
            json!([
                note["id"],
                n["track"],
                note["start"],
                note["duration"],
                note["step"],
                note["velocity"],
                note["fine"],
                bend
            ])
        );
    }
    let bytes = serde_json::to_vec(&compact).unwrap().len();
    let regular = serde_json::to_vec(&full["notes"]).unwrap().len();
    eprintln!(
        "{} notes, compact rows {} bytes vs {} bytes",
        count, bytes, regular
    );
    assert!(bytes * 3 < regular);
}
#[test]
fn selection_intersects_tracks_ranges_and_versions() {
    let d = document();
    let t = &d.project.tracks[0];
    let a = &t.notes[0];
    let b = &t.notes[1];
    let c = &d.project.tracks[1].notes[0];
    let q = json!({"revision":2,"ids":[a.id,a.id,b.id,c.id],"track":t.id,"from":a.start+1,"to":a.end()});
    let hit = score(&d, request(q.clone())).unwrap();
    assert_eq!(hit["matching_notes"], 1);
    assert_eq!(hit["notes"][0]["note"]["id"], a.id);
    assert_eq!(analyze(&d, request(q)).unwrap()["notes"], 1);
    for invalid in [json!({"revision":1}), json!({"ids":vec![1u32;MAX_NOTES+1]})] {
        assert!(score(&d, request(invalid.clone())).is_err());
        assert!(analyze(&d, request(invalid)).is_err());
    }
    let none = score(&d, request(json!({"ids":[]}))).unwrap();
    assert_eq!(none["matching_notes"], 0);
    assert!(none["next_offset"].is_null());
}
