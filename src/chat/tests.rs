use super::*;
use crate::{demo, workspace::unique};

fn setup(selected: bool) -> (Workspace, Review) {
    let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
    let p = demo::study();
    let n = &p.tracks[0].notes[2];
    let request = takes::Request {
        revision: 1,
        track: 1,
        selected: if selected { vec![n.id] } else { vec![] },
        from: n.start,
        to: n.start + PPQ * 3,
        request: "Ответ с двумя разными окончаниями".into(),
    };
    let r = takes::guarded_request(&w, request, Some("")).unwrap();
    (w, r)
}

fn response(r: &Review) -> Value {
    json!({"revision":r.revision,"id":r.id,"takes":[
        {"name":"Оборот","notes":[[0,360,0,96],[690,180,-2,89,-1.72]]},
        {"name":"Другая концовка","description":"Длиннее","notes":[[1920,960,2,83]]}]})
}

#[test]
fn text_contains_only_the_chosen_musical_context() {
    let (w, old) = setup(true);
    // Use unique sentinels. An ordinary track name such as "Ответ" can
    // legitimately appear in the user's own direction.
    let doc = w
        .update(1, "QA", "Private names", false, |p| {
            let mut p = p.clone();
            p.title = format!("Private project {}", unique());
            for t in &mut p.tracks {
                t.name = format!("Private track {}", unique());
            }
            Ok(p)
        })
        .unwrap();
    let r = takes::guarded_request(
        &w,
        takes::Request {
            revision: doc.revision,
            track: 1,
            selected: old.selected,
            from: old.from,
            to: old.to,
            request: old.request,
        },
        Some(&old.id),
    )
    .unwrap();
    let mut counts = vec![];
    for backing in [false, true] {
        let result = prompt(
            &w,
            Options {
                id: r.id.clone(),
                backing,
                separate: false,
            },
        )
        .unwrap();
        let text = result["text"].as_str().unwrap();
        assert!(text.contains(&r.request));
        assert!(!text.contains(&doc.project.title));
        assert!(!text.contains(w.root.to_str().unwrap()));
        assert!(text.len() < 65536);
        for t in &doc.project.tracks {
            assert!(!text.contains(&t.name));
        }
        let info: Vec<Value> = text
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        assert_eq!(info.len(), 2);
        let rows = info[0]["context"].as_array().unwrap();
        assert_eq!(rows[0][0], 0);
        assert_eq!(rows[0][2], 0);
        assert_eq!(info[0]["length_ticks"], PPQ * 3);
        assert_eq!(info[0]["edo"], 19);
        for row in rows {
            if !backing {
                assert_eq!(row[1], 1);
            }
            assert!(row[2].as_u64().unwrap() + row[3].as_u64().unwrap() <= u64::from(PPQ * 3));
        }
        assert_eq!(info[1]["id"], r.id);
        counts.push(rows.len());
    }
    assert!(counts[1] > counts[0]);
    std::fs::remove_dir_all(&w.root).unwrap();
}

#[test]
fn either_destination_opens_only_proposals() {
    for separate in [false, true] {
        for selected in [true, false] {
            let (w, r) = setup(selected);
            let d = w.read().unwrap();
            let text = format!(" \n```json\n{}\n```\n", response(&r));
            let submit = || {
                propose(
                    &w,
                    Submission {
                        id: r.id.clone(),
                        text: text.clone(),
                        separate,
                    },
                )
            };
            let result = submit().unwrap();
            assert_eq!(result["count"], 2);
            assert!(submit().is_err());
            assert_eq!(w.read().unwrap().project, d.project);
            let review = takes::read(&w).unwrap();
            assert_eq!(review.status, "proposed");
            let (p, from, to) = takes::take(&w, &review.id, Some(0)).unwrap();
            assert_eq!((from, to), (r.from, r.to));
            let target = if separate { d.project.next_track } else { 1 };
            let t = p.track(target).unwrap();
            assert_eq!(t.instrument, d.project.track(1).unwrap().instrument);
            let n = t
                .notes
                .iter()
                .find(|n| n.id == d.project.next_note + 1)
                .unwrap();
            assert_eq!(n.start, r.from + 690);
            assert_eq!(n.fine, -1.72);
            let deleted = usize::from(selected && !separate);
            assert_eq!(p.count(), d.project.count() + 2 - deleted);
            assert_eq!(
                p.tracks.len(),
                d.project.tracks.len() + usize::from(separate)
            );
            for old in &d.project.tracks {
                for n in &old.notes {
                    let present = p.track(old.id).unwrap().notes.contains(n);
                    assert_eq!(present, separate || !r.selected.contains(&n.id));
                }
            }
            takes::decide(
                &w,
                takes::Decision {
                    revision: 1,
                    id: review.id,
                    accepted: Some(0),
                    feedback: String::new(),
                },
            )
            .unwrap();
            assert_eq!(w.read().unwrap().project, p);
            assert_eq!(w.undo(2, "A", false).unwrap().project, d.project);
            std::fs::remove_dir_all(&w.root).unwrap();
        }
    }
}

#[test]
fn malformed_or_stale_text_cannot_issue_commands_or_replace_a_pending_request() {
    let (w, r) = setup(true);
    let submit = |text| {
        propose(
            &w,
            Submission {
                id: r.id.clone(),
                text,
                separate: false,
            },
        )
    };
    for row in [
        json!([-1, 1, 1, 99]),
        json!([0, 0, 0, 64]),
        json!([0, 1.5, 0, 99]),
        json!([0, 1, 99, 70]),
        json!([2, 4, 0, 128]),
        json!([0, 1, 0, 75, 100.1]),
        json!([0, 1, 0, 75, 0, 5]),
        json!([2, 2880, 0, 63]),
        json!([0, i64::MAX, 0, 99]),
        json!({"op":"delete","track":1,"ids":[1]}),
    ] {
        let mut bad = response(&r);
        bad["takes"][1]["notes"][0] = row;
        assert!(submit(bad.to_string()).is_err());
    }
    for k in ["edits", "draft_id", "wav", "file", "target", "separate"] {
        let mut bad = response(&r);
        bad["takes"][0][k] = json!([]);
        assert!(submit(bad.to_string()).is_err());
    }
    for raw in [
        "[]".into(),
        "X".repeat(SIZE + 1),
        format!("{} end", response(&r)),
        format!("```sh\n{}\n```", response(&r)),
    ] {
        assert!(submit(raw).is_err());
    }
    let mut bad = response(&r);
    bad["id"] = json!("another request");
    assert!(submit(bad.to_string()).is_err());
    assert_eq!(takes::read(&w).unwrap().id, r.id);
    assert_eq!(w.read().unwrap().revision, 1);
    assert!(!std::fs::read_dir(&w.root).unwrap().any(|e| {
        e.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("take-")
    }));
    takes::decide(
        &w,
        takes::Decision {
            revision: 1,
            id: r.id.clone(),
            accepted: None,
            feedback: "Не сейчас".into(),
        },
    )
    .unwrap();
    assert!(submit(response(&r).to_string()).is_err());
    assert_eq!(takes::read(&w).unwrap().status, "declined");
    std::fs::remove_dir_all(&w.root).unwrap();
}
