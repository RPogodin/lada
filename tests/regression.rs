use edo::{
    bank::RATE,
    bridge, demo, edit, export,
    music::*,
    synth::{Cache, Region, Render},
    tuning, wav,
    workspace::{Workspace, unique},
};
use serde_json::json;
use std::time::Instant;

#[test]
fn all_presets_in_tune_and_audible() {
    let mut cache = Cache::default();
    for edo in tuning::POPULAR {
        let p = edit::edited(
            &demo::study(),
            serde_json::from_value(json!([{"op":"settings","edo":edo}])).unwrap(),
        )
        .unwrap();
        let mut r = Render::new(
            &p,
            Region {
                to: Some(2 * PPQ),
                ..Default::default()
            },
            &mut cache,
            &|_| unreachable!(),
        )
        .unwrap();
        let mut total = 0.;
        for _ in 0..RATE {
            let [l, r] = r.frame();
            assert!(l.abs() < 1. && r.abs() < 1.);
            total += l * l + r * r;
        }
        assert!(total > 12.);
        assert!(export::midi(&p, Region::default()).is_ok());
        assert_eq!(
            export::scala(&p)
                .lines()
                .filter(|l| !l.starts_with('!'))
                .count(),
            (edo + 2) as usize
        );
    }
}
#[test]
fn portable_sampler_and_stale_take() {
    let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
    let mut data = vec![];
    wav::header(&mut data, RATE, 1, 16, RATE).unwrap();
    for i in 0..RATE {
        data.extend(wav::pcm16(
            (i as f32 * std::f32::consts::TAU * 330. / RATE as f32).sin() * 0.5,
        ));
    }
    bridge::request(
        &w,
        bridge::SoundRequest {
            revision: 1,
            track: 1,
            step: 0,
            description: "warm".into(),
            target: Default::default(),
            from: None,
            to: None,
        },
    )
    .unwrap();
    let (d, report) = bridge::attach(&w, 1, 1, &data, "A", None, true, "test").unwrap();
    assert!((report["root_hz"].as_f64().unwrap() - 330.).abs() < 0.1);
    assert!(bridge::inbox(&w).unwrap()["request"].is_null());
    let path = w.checkpoint(d.revision, "bundle").unwrap();
    let other = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
    let loaded = other.unbundle(&path).unwrap();
    let t = loaded.track(1).unwrap();
    let a = other.audio(t.sample.as_ref().unwrap()).unwrap();
    assert_eq!(a.len(), RATE as usize);
    let mut r = Render::new(
        &loaded,
        Region {
            track: Some(1),
            ..Default::default()
        },
        &mut Cache::default(),
        &|s| other.audio(s),
    )
    .unwrap();
    let rendered: Vec<_> = (0..18000).map(|_| r.frame()[0]).collect();
    let measured = wav::pitch(&rendered).unwrap().0;
    assert!((measured - 440.).abs() < 0.8, "measured {measured}");
    let review=edo::takes::propose(&other,serde_json::from_value(json!({
        "revision":1,"review_id":"","takes":[{"name":"test","description":"Draft","edits":[{"op":"settings","bpm":92}]}]
    })).unwrap()).unwrap();
    other
        .update(1, "test", "blank", false, |_| Ok(Project::blank()))
        .unwrap();
    assert!(
        edo::takes::decide(
            &other,
            edo::takes::Decision {
                id: review.id,
                revision: 1,
                accepted: Some(0),
                feedback: String::new()
            }
        )
        .is_err()
    );
    assert_eq!(other.read().unwrap().project, Project::blank());
    std::fs::remove_dir_all(&w.root).unwrap();
    std::fs::remove_dir_all(&other.root).unwrap();
}
#[test]
fn history_bound_and_dry_run() {
    let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
    for i in 1..=90 {
        w.update(i, "test", "change", false, |p| {
            let mut p = p.clone();
            p.title = i.to_string();
            Ok(p)
        })
        .unwrap();
    }
    let count = || std::fs::read_dir(w.root.join("history")).unwrap().count();
    let d = w.read().unwrap();
    assert_eq!(count(), 80);
    assert_eq!(d.undo.len(), 80);
    for rev in 91..=170 {
        w.undo(rev, "test", false).unwrap();
    }
    let d = w.read().unwrap();
    assert_eq!(d.project.title, "10");
    assert_eq!(d.redo.len(), 80);
    assert_eq!(count(), 80);
    w.update(171, "test", "check", true, |_| Ok(Project::blank()))
        .unwrap();
    assert_eq!(w.read().unwrap().project, d.project);
    w.update(171, "test", "branch", false, |_| Ok(Project::blank()))
        .unwrap();
    assert_eq!(count(), 1);
    assert!(w.undo(172, "test", true).is_err());
    std::fs::remove_dir_all(w.root).unwrap();
}
#[test]
#[ignore = "manual throughput check, use release profile"]
fn throughput() {
    let mut p = Project::blank();
    p.bpm = 120.;
    p.loop_on = false;
    p.edo = 159;
    for id in 1..=128 {
        p.tracks[0].notes.push(Note {
            modulation: Default::default(),
            bend: vec![],
            id,
            start: 0,
            step: (id as i32 - 64) * 3,
            duration: PPQ * 6,
            velocity: 54,
            fine: 0.,
        });
    }
    p.next_note = 129;
    for voices in [128, 64, 32, 12] {
        p.tracks[0].notes.truncate(voices);
        let mut r = Render::new(
            &p,
            Region::default(),
            &mut Cache::default(),
            &|_| unreachable!(),
        )
        .unwrap();
        let now = Instant::now();
        let mut peak = 0f32;
        for _ in 0..RATE * 3 {
            let f = r.frame();
            peak = peak.max(f[0].abs());
        }
        println!(
            "{voices} voices at 48000 Hz, peak {peak:.3}, real time factor {:.2}x",
            3. / now.elapsed().as_secs_f64()
        );
        assert!(peak < 1. && peak > 0.);
    }
}

#[test]
fn recover_broken_session_and_preserve_original() {
    let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
    let rename = |p: &Project| {
        let mut p = p.clone();
        p.title = "Проект до сбоя".into();
        Ok(p)
    };
    w.update(1, "test", "first", false, rename).unwrap();
    w.update(2, "test", "second", false, |_| Ok(Project::blank()))
        .unwrap();
    std::fs::write(w.root.join("active.json"), b"unexpected eof").unwrap();
    std::fs::write(w.root.join("history/99.json"), b"{").unwrap();
    let reopened = Workspace::open(w.root.clone()).unwrap();
    let d = reopened.read().unwrap();
    assert_eq!(d.project.title, "Проект до сбоя");
    assert!(d.revision > 3);
    assert_eq!(d.label, "Восстановлено из истории");
    assert!(d.undo.is_empty() && d.redo.is_empty());
    assert!(
        reopened
            .update(3, "stale client", "old revision", false, rename)
            .is_err()
    );
    let saved = std::fs::read_dir(&w.root)
        .unwrap()
        .filter_map(|e| e.ok())
        .find(|e| e.file_name().to_string_lossy().starts_with("damaged-"))
        .unwrap();
    assert_eq!(std::fs::read(saved.path()).unwrap(), b"unexpected eof");
    std::fs::remove_file(w.root.join("active.json")).unwrap();
    assert_eq!(
        Workspace::open(w.root.clone())
            .unwrap()
            .read()
            .unwrap()
            .project,
        d.project
    );
    std::fs::remove_dir_all(w.root).unwrap();
}

#[test]
fn concurrent_exports_preserve_the_winner() {
    use std::{
        io::Write,
        sync::{Arc, Barrier},
    };
    let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
    let path = w.child("exports", "test", "wav").unwrap();
    let ready = Arc::new(Barrier::new(2));
    let jobs = [0u8, 1].map(|i| {
        let ready = Arc::clone(&ready);
        let path = path.clone();
        std::thread::spawn(move || {
            edo::workspace::atomic_output(&path, false, |f| {
                f.write_all(&[i; 1024]).unwrap();
                ready.wait();
                Ok(())
            })
            .map(|_| i)
        })
    });
    let accepted: Vec<_> = jobs
        .into_iter()
        .filter_map(|j| j.join().unwrap().ok())
        .collect();
    assert_eq!(accepted.len(), 1);
    assert_eq!(std::fs::read(&path).unwrap(), vec![accepted[0]; 1024]);
    assert!(
        edo::workspace::atomic_output(&path, true, |f| {
            f.write_all(b"partial").unwrap();
            Err("cancelled".into())
        })
        .is_err()
    );
    assert_eq!(std::fs::read(&path).unwrap(), vec![accepted[0]; 1024]);
    assert_eq!(
        std::fs::read_dir(w.root.join("exports")).unwrap().count(),
        1
    );
    std::fs::remove_dir_all(w.root).unwrap();
}
