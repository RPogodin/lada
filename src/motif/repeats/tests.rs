use super::*;
use std::time::Instant;

fn line(p: &Project, n: usize) -> Plan {
    let id = p.tracks[0].id;
    let ids = p.tracks[0]
        .notes
        .iter()
        .take(n)
        .map(|n| n.id)
        .collect::<Vec<_>>();
    serde_json::from_value(json!({"track":id,"ids":ids})).unwrap()
}
fn sample() -> Project {
    let mut p = Project::blank();
    p.edo = 19;
    p.next_track = 4;
    p.tracks.push(Track::new(2, "Canon".into(), 11));
    p.tracks.push(Track::new(3, "Reflection".into(), 42));
    let edits = json!([
        {"op":"phrase","track":1,"steps":"0 4 2 7:2 . 0 4 2 7:2 . 5 9 7 12:2 . 0 4 2 8:2","at":0,"unit":240},
        {"op":"phrase","track":2,"steps":"-19 -15 -17 -12:2","at":750,"unit":120},
        {"op":"phrase","track":2,"steps":"12 12 12 12:2","at":750,"unit":120},
        {"op":"phrase","track":3,"steps":"13 9 11 6:2","at":1079,"unit":480},
    ]);
    edit::edited(&p, serde_json::from_value(edits).unwrap()).unwrap()
}
fn find(mode: Mode) -> Find {
    Find {
        mode: Some(mode),
        ..Default::default()
    }
}
#[test]
fn exact_transposed_mirror_and_similar_are_different() {
    let p = sample();
    let plan = line(&p, 4);
    let exact = find(Mode::Exact).search(&p, &plan).unwrap();
    assert_eq!(exact.found.len(), 1);
    assert_eq!(exact.found[0].phrase.ids, [5, 6, 7, 8]);
    let mut q = find(Mode::Transposed);
    let r = q.search(&p, &plan).unwrap();
    assert_eq!(r.found.len(), 3);
    let bass = r.found.iter().find(|h| h.lower).unwrap();
    assert_eq!(bass.phrase.track, 2);
    assert_eq!(bass.phrase.ids, [17, 18, 19, 20]);
    assert_eq!(bass.fit.stretch, 0.5);
    assert_eq!(bass.fit.shift_cents, -1200.);
    assert_eq!(bass.fit.score, 100.);
    q.stretch = Some(false);
    assert_eq!(q.search(&p, &plan).unwrap().found.len(), 2);
    let mut near = find(Mode::Similar);
    near.track = Some(1);
    let r = near.search(&p, &plan).unwrap();
    assert_eq!(r.found.len(), 3);
    assert_eq!(r.found[2].phrase.ids, [13, 14, 15, 16]);
    assert!(r.found[2].fit.score < 100. && r.found[2].fit.score > 90.);
    let mirror = find(Mode::Mirror).search(&p, &plan).unwrap();
    let m = &mirror.found[0];
    assert_eq!(m.phrase.track, 3);
    assert_eq!(m.fit.stretch, 2.);
    assert_eq!(m.fit.score, 100.);
}
#[test]
fn transposition_uses_onset_bend_and_fine_and_excludes_selected_ids() {
    let mut p = sample();
    let plan = line(&p, 4);
    let before = serde_json::to_string(&p).unwrap();
    let mut q = find(Mode::Transposed);
    q.track = Some(1);
    let all = q.search(&p, &plan).unwrap();
    assert_eq!(serde_json::to_string(&p).unwrap(), before);
    assert_eq!(all.found.len(), 2);
    p.tracks[0].notes[4].fine = 33.;
    assert_eq!(q.search(&p, &plan).unwrap().found.len(), 1);
    p.tracks[0].notes[4].bend.push(Bend {
        at: 0.,
        cents: -33.,
    });
    assert_eq!(q.search(&p, &plan).unwrap().found.len(), 2);
    let mut used = HashSet::from([1, 2, 3, 4]);
    for hit in q.search(&p, &plan).unwrap().found {
        for id in hit.phrase.ids {
            assert!(used.insert(id));
        }
    }
    assert!(q.search(&p, &line(&p, 1)).is_err());
    let mut other = line(&p, 4);
    other.at = Some(4000);
    assert!(q.search(&p, &other).is_err());
    other.at = None;
    other.track = 2;
    other.ids = None;
    assert!(q.search(&p, &other).is_err());
}
#[test]
fn dense_repeats_are_disjoint_paged_and_bounded() {
    let mut p = Project::blank();
    p.edo = 600;
    p.scale.clear();
    p.bars = 512;
    let mut n = sample().tracks[0].notes[0].clone();
    n.duration = 29;
    p.tracks[0].notes = (0..50000u32)
        .map(|i| {
            n.id = i + 1;
            n.start = i * 30;
            n.clone()
        })
        .collect();
    p.next_note = 50001;
    p.validate().unwrap();
    let start = Instant::now();
    for width in [2, 128] {
        let q = Find {
            limit: Some(32),
            offset: Some(31),
            ..find(Mode::Similar)
        };
        let r = q.search(&p, &line(&p, width)).unwrap();
        assert_eq!(r.found.len(), 50000 / width - 1);
        let page = r.page(&q);
        assert_eq!(page["next_offset"], 63);
        assert_eq!(page["matches"][0]["ids"][0], (32 * width + 1) as u32);
        assert_eq!(page["matches"].as_array().unwrap().len(), 32);
        assert!(serde_json::to_vec(&page).unwrap().len() < 40000);
    }
    eprintln!("50k attacks, 2 and 128 note queries: {:?}", start.elapsed());
}
#[test]
fn real_pieces_find_again() {
    for p in [crate::demo::study(), crate::showpiece::score().unwrap()] {
        let mut count = 0;
        for width in [4, 6, 8, 12] {
            let r = Find::default().search(&p, &line(&p, width)).unwrap();
            eprintln!(
                "{} EDO, first {width} attacks: {} hits, first (track,tick,score) {:?}",
                p.edo,
                r.found.len(),
                r.found
                    .first()
                    .map(|h| (h.phrase.track, h.phrase.from, h.fit.score))
            );
            count += r.found.len();
        }
        assert!(count > 0);
    }
}
