//! Composition limits should work together, including save, history and reload.
use edo::{
    automation,
    music::*,
    tempo,
    workspace::{Workspace, unique},
};
use std::fs;

fn large_score() -> Project {
    let mut p = Project::blank();
    p.edo = 600;
    p.bars = MAX_BARS;
    p.beats_per_bar = 16;
    p.next_note = 4_000_000_000;
    p.tracks.clear();
    p.next_track = MAX_TRACKS as u32 + 1;
    p.tempo = (1..=tempo::LIMIT)
        .map(|i| tempo::Point {
            tick: i as u32 * 1000,
            bpm: 121. + 0.5 * (i as f64).sin(),
        })
        .collect();
    p.markers = (1..=MAX_BARS)
        .map(|bar| Marker {
            bar,
            name: "Предельная длительность".to_owned(),
        })
        .collect();
    for tr in 0..MAX_TRACKS {
        let mut t = Track::new((tr + 1) as u32, "Партия".to_owned(), 1);
        for lane in [&mut t.automation.expression, &mut t.automation.pan] {
            for i in 0..automation::PROJECT_LIMIT / (MAX_TRACKS * 2) {
                lane.push(automation::Point {
                    tick: 7_000_000 + i as u32,
                    value: 1. / (i + 6) as f64,
                });
            }
        }
        p.tracks.push(t);
    }
    for i in 0..MAX_NOTES {
        let id = p.fresh_id().unwrap();
        let k = 1 + usize::from(i < TOTAL_POINTS - MAX_NOTES);
        let phase = (i as f64 + 0.125).sin();
        let bend = (0..k)
            .map(|j| Bend {
                at: (0.25 + 0.025 * phase) + 0.4 * j as f64,
                cents: -1010. + phase,
            })
            .collect();
        p.tracks[i % MAX_TRACKS].notes.push(Note {
            modulation: edo::modulation::Modulation {
                pressure: vec![edo::modulation::Control {
                    at: 0.25 + 0.025 * phase,
                    value: 15.81 + phase,
                }],
                slide: if k > 1 {
                    vec![edo::modulation::Control {
                        at: 0.76 + 0.08 * phase,
                        value: 65.072 + phase,
                    }]
                } else {
                    vec![]
                },
                ..Default::default()
            },
            id,
            start: 1_000_000 + i as u32 * 128,
            step: -3000 + (i % 1900) as i32,
            duration: 2000,
            velocity: 111,
            fine: -1. / (i + 3) as f64,
            bend,
        });
    }
    p.validate().unwrap();
    p
}

#[test]
fn desktop_reopens_the_largest_supported_score() {
    let root = std::env::temp_dir().join(unique());
    let w = Workspace::open(root.clone()).unwrap();
    let p = large_score();
    let data = serde_json::to_vec(&p).unwrap();
    let decoded: Project = serde_json::from_slice(&data).unwrap();
    let changed = p
        .tracks
        .iter()
        .zip(&decoded.tracks)
        .flat_map(|(a, b)| a.notes.iter().zip(&b.notes))
        .filter(|(a, b)| a != b)
        .count();
    println!(
        "full score: {} bytes, decimal roundtrip changed {changed} of {} note records",
        data.len(),
        p.count()
    );
    let result = w.update(1, "Test", "Полная сессия", false, |_| {
        Ok(p.clone())
    });
    let Ok(d) = result else {
        let message = result.err().unwrap();
        fs::remove_dir_all(&root).unwrap();
        panic!("{message}");
    };
    let restored = Workspace::open(root.clone()).unwrap().read().unwrap();
    assert!(restored.project == p);
    assert_eq!(changed, 0);
    let version = w.checkpoint(d.revision, "Все партии").unwrap();
    assert!(w.unbundle(&version).unwrap() == p);
    let old = w.undo(d.revision, "Test", false).unwrap();
    let redo = w.undo(old.revision, "Test", true).unwrap();
    assert!(redo.project == p);
    fs::remove_dir_all(&root).unwrap();
}
