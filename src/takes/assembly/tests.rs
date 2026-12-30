use super::*;
use crate::{
    modulation::{Control, Modulation, value_at},
    takes,
};
fn melody() -> Project {
    let mut p = Project::blank();
    p.edo = 19;
    p.next_track = 3;
    p.next_note = 2;
    p.tracks.push(Track::new(2, "Второй голос".into(), 602));
    p.tracks[0].notes.push(Note {
        id: 1,
        start: 0,
        step: 1,
        fine: 3.75,
        velocity: 72,
        duration: PPQ * 4,
        bend: vec![
            Bend {
                at: 0.51,
                cents: -7.5,
            },
            Bend {
                at: 0.93,
                cents: 9.,
            },
        ],
        modulation: Modulation {
            pressure: vec![
                Control {
                    at: 0.4,
                    value: 75.5,
                },
                Control {
                    at: 1.,
                    value: 110.,
                },
            ],
            slide: vec![Control {
                at: 0.75,
                value: 119.,
            }],
            ..Default::default()
        },
    });
    p.validate().unwrap();
    p
}
fn span(i: usize, a: u32, b: u32) -> Span {
    Span {
        take_index: i,
        source_track: 1,
        from: a,
        to: b,
    }
}
fn original_track(spans: Vec<Span>) -> Plan {
    Plan {
        track: Some(1),
        snap: false,
        spans,
    }
}

#[test]
fn accurate_across_tunings_and_multiple_cuts() {
    let live = melody();
    let mut a = live.clone();
    a.edo = 31;
    a.reference_hz = 448.;
    a.tracks[0].notes[0].step = -11;
    a.tracks[1].gain = 0.;
    let mut b = live.clone();
    b.reference_hz = 432.;
    b.tracks[0].notes[0].step = 17;
    b.tracks[0].instrument = 1005;
    let sources = [a, b];
    let plan = original_track(vec![span(0, 231, 1735), span(1, 1735, 2872)]);
    let (result, report) = splice::build(&live, &sources, &plan, 0, PPQ * 4).unwrap();
    assert_eq!(report.clipped, 4);
    assert_eq!(report.source_notes, 2);
    assert_eq!(result.tracks[1], live.tracks[1]);
    assert_eq!(result.tracks[0].instrument, live.tracks[0].instrument);
    assert_eq!(result.tracks[0].notes[0].id, 1);
    let at = |n: &Note, t| {
        let q = (t - n.start) as f64 / n.duration as f64;
        [
            value_at(&n.modulation.pressure, 0., q),
            value_at(&n.modulation.slide, 64., q),
        ]
    };
    let mut err = 0f64;
    for tick in 0..PPQ * 4 {
        let p = match tick {
            231..1735 => &sources[0],
            1735..2872 => &sources[1],
            _ => &live,
        };
        let old = &p.tracks[0].notes[0];
        let n = result.tracks[0]
            .notes
            .iter()
            .find(|n| n.start <= tick && n.end() > tick)
            .unwrap();
        let delta = 1200. * (p.frequency_at(old, tick) / result.frequency_at(n, tick)).log2();
        err = err.max(delta.abs());
        for (x, y) in at(n, tick).into_iter().zip(at(old, tick)) {
            assert!((x - y).abs() < 1e-10);
        }
    }
    assert!(err < 1e-9);
    println!("MCP comp: {err:e} cents max over 3840 ticks with 3 pitch references");
    let snapped = Plan { snap: true, ..plan };
    let (q, s) = splice::build(&live, &sources, &snapped, 0, PPQ * 4).unwrap();
    assert!(s.max_error_cents > 0. && s.max_error_cents <= 600. / 19.);
    assert_eq!(q.tracks[0].notes[1].fine, 0.);
    assert_eq!(q.tracks[0].notes[0].fine, 3.75);
}
#[test]
fn held_notes_survive_adjacent_matching_proposals() {
    let p = melody();
    let q = original_track(vec![span(0, 60, 871), span(1, 871, 1742)]);
    let (r, report) = splice::build(&p, &[p.clone(), p.clone()], &q, 60, 1800).unwrap();
    assert_eq!(report.clipped, 0);
    assert_eq!(r, p);
}
#[test]
fn new_part_follows_first_chosen_voice_and_does_not_copy_global_settings() {
    let mut p = melody();
    p.tracks[1].solo = true;
    let mut a = p.clone();
    a.bpm = 120.;
    a.tracks[0].instrument = 238;
    a.tracks[0].tone.partial_tuning = 100;
    a.tracks[0].mute = true;
    let mut b = melody();
    b.tracks[0].notes[0].step = 7;
    let q = Plan {
        track: None,
        snap: false,
        spans: vec![span(0, 240, 600), span(1, 700, 1400)],
    };
    let (r, report) = splice::build(&p, &[a, b], &q, 60, 1800).unwrap();
    assert!(report.created);
    assert_eq!(r.tracks[..2], p.tracks);
    let t = r.track(report.track).unwrap();
    assert_eq!(t.instrument, 238);
    assert_eq!(t.tone.partial_tuning, 100);
    assert_eq!(t.notes.len(), 2);
    assert_ne!(t.notes[0].id, t.notes[1].id);
    assert!(r.audible(t));
    assert_eq!(r.bpm, p.bpm);
}
#[test]
fn no_overlap_out_of_bounds_or_unavailable_sources() {
    let p = melody();
    for spans in [
        vec![],
        vec![span(0, 0, 750)],
        vec![span(0, 240, 901)],
        vec![span(0, 320, 480), span(0, 470, 800)],
        vec![span(1, 240, 360)],
        vec![Span {
            source_track: 3,
            ..span(0, 240, 360)
        }],
    ] {
        assert!(
            splice::build(
                &p,
                std::slice::from_ref(&p),
                &original_track(spans),
                240,
                900
            )
            .is_err()
        );
    }
}

fn prepare_review() -> (Workspace, Document, Session) {
    let w = Workspace::open(std::env::temp_dir().join(workspace::unique())).unwrap();
    let doc = w
        .update(1, "Test", "base", false, |_| Ok(melody()))
        .unwrap();
    let take = |value| {
        json!({"name":format!("Move {value}"),"description":"An alternate melody",
        "edits":[{"op":"phrase","track":2,"at":0,"unit":960,"steps":[value,value+1,value+2,value+3]},
                 {"op":"settings","bpm":70.,"title":"Do not copy"}]})
    };
    let r = takes::propose(
        &w,
        serde_json::from_value(json!({"revision":doc.revision,"review_id":"",
        "takes":[take(4),take(12)],"from":0,"to":PPQ*4}))
        .unwrap(),
    )
    .unwrap();
    let session = Session::open(&w, &r.id, doc.revision).unwrap();
    (w, doc, session)
}
fn choose() -> Plan {
    Plan {
        track: Some(2),
        spans: vec![
            Span {
                source_track: 2,
                ..span(0, 0, 1920)
            },
            Span {
                source_track: 2,
                ..span(1, 1920, 3840)
            },
        ],
        snap: false,
    }
}

#[test]
fn candidate_is_frozen_until_an_explicit_human_decision() {
    let (w, doc, mut s) = prepare_review();
    assert_eq!(s.catalog()["versions"][0]["tracks"][1]["notes"], 4);
    let first = s.prepare(&doc.project, choose()).unwrap();
    let second = s.prepare(&doc.project, choose()).unwrap();
    assert!(
        s.commit(&w, first["token"].as_str().unwrap(), String::new())
            .is_err()
    );
    let token = second["token"].as_str().unwrap();
    let (p, r) = s.preview(&doc.project, token, false, true).unwrap();
    assert_eq!(r.track, Some(2));
    assert_eq!(
        p.tracks[1].notes.iter().map(|n| n.step).collect::<Vec<_>>(),
        [4, 5, 14, 15]
    );
    assert_eq!(p.tracks[0], doc.project.tracks[0]);
    assert_eq!(p.title, doc.project.title);
    assert_eq!(w.read().unwrap().project, doc.project);
    let applied = s.commit(&w, token, "Конец из второго".into()).unwrap();
    assert_eq!(applied.project, *p);
    assert!(s.commit(&w, token, String::new()).is_err());
    let review = takes::context(&w).unwrap();
    assert_eq!(review["review"]["status"], "assembled");
    assert_eq!(review["review"]["assembly"]["spans"][1]["take_index"], 1);
    assert_eq!(review["review"]["feedback"], "Конец из второго");
    assert_eq!(
        w.undo(applied.revision, "Test", false).unwrap().project,
        doc.project
    );
    std::fs::remove_dir_all(&w.root).unwrap();
}

#[test]
fn stale_review_or_revision_cannot_be_applied() {
    for replace_request in [false, true] {
        let (w, d, mut s) = prepare_review();
        let proof = s.prepare(&d.project, choose()).unwrap();
        if replace_request {
            takes::request(
                &w,
                takes::Request {
                    revision: d.revision,
                    request: "Новый план".into(),
                    track: 1,
                    selected: vec![],
                    from: 0,
                    to: PPQ,
                },
            )
            .unwrap();
        } else {
            w.update(d.revision, "Test", "Other edit", false, |p| {
                let mut p = p.clone();
                p.title = "Conflict".into();
                Ok(p)
            })
            .unwrap();
        }
        let current = w.read().unwrap();
        assert!(
            s.commit(&w, proof["token"].as_str().unwrap(), String::new())
                .is_err()
        );
        assert_eq!(w.read().unwrap().project, current.project);
        std::fs::remove_dir_all(&w.root).unwrap();
    }
}
