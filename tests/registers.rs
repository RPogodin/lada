use edo::{
    bank::RATE,
    bridge, edit,
    music::*,
    synth::{Cache, Region, Render},
    wav,
    workspace::{Workspace, unique},
};
use serde_json::json;
use std::cell::RefCell;

fn data(hz: f64) -> Vec<u8> {
    let mut out = vec![];
    wav::header(&mut out, RATE, 1, 16, RATE).unwrap();
    for i in 0..RATE {
        out.extend(wav::pcm16(
            (std::f64::consts::TAU * hz * i as f64 / RATE as f64).sin() as f32 * 0.6,
        ));
    }
    out
}
#[test]
fn pitched_zones_are_portable_and_keep_the_same_recording_across_a_bend() {
    let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
    let mut p = Project::blank();
    p.edo = 19;
    p.bpm = 120.;
    p.echo = 0.;
    p.space = 0.;
    let score=edit::edited(&p,serde_json::from_value(json!([{"op":"write","track":1,"notes":[
      {"step":-19,"start":0,"duration":1920,"bend":[{"at":0.0,"cents":0.},{"at":0.4,"cents":1200.}]},
      {"step":19,"start":1920,"duration":1920}
    ]}])).unwrap()).unwrap();
    let d = w
        .update(1, "test", "Registers", false, |_| Ok(score))
        .unwrap();
    for (name, hz) in [("low", 220.), ("mid", 440.), ("high", 880.)] {
        std::fs::write(w.child("inbox", name, "wav").unwrap(), data(hz)).unwrap();
    }
    let incoming = json!({"track":1,"file":"low","looped":true,
      "zones":[{"file":"high","looped":true},{"file":"mid","looped":true}]});
    let (_, report) = bridge::audition(
        &w,
        serde_json::from_value(json!({"revision":d.revision,"wav":incoming})).unwrap(),
    )
    .unwrap();
    assert_eq!(report["register_count"], 3);
    assert_eq!(
        std::fs::read_dir(w.root.join("samples")).unwrap().count(),
        0
    );
    let mut args = incoming;
    args["revision"] = json!(d.revision);
    let (d, report) = bridge::import(&w, serde_json::from_value(args).unwrap(), "test").unwrap();
    assert_eq!(report["incoming"].as_array().unwrap().len(), 3);
    let copied = w.checkpoint(d.revision, "zones").unwrap();
    let other = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
    let p = other.unbundle(&copied).unwrap();
    assert_eq!(p.tracks[0].recordings().count(), 3);
    for (from, root, result) in [
        (0, 220., None),
        (960, 220., Some(440.)),
        (1920, 880., Some(880.)),
    ] {
        let loaded = RefCell::new(Vec::new());
        let mut r = Render::new(
            &p,
            Region {
                from,
                to: Some(from + 920),
                ..Region::default()
            },
            &mut Cache::default(),
            &|s| {
                loaded.borrow_mut().push(s.root_hz);
                other.audio(s)
            },
        )
        .unwrap();
        let registers = loaded.into_inner();
        assert_eq!(registers.len(), 1);
        assert!((registers[0] - root).abs() < 0.1);
        if let Some(expected) = result {
            let signal: Vec<_> = (0..18000).map(|_| r.frame()[0]).collect();
            let measured = wav::pitch(&signal).unwrap().0;
            assert!(
                (measured - expected).abs() < 0.5,
                "measured {measured} at {from}"
            );
        }
    }
    let duplicate = json!({"file":"high","track":1,"append":true,"revision":d.revision});
    assert!(bridge::import(&w, serde_json::from_value(duplicate).unwrap(), "test").is_err());
    assert_eq!(d.revision, w.read().unwrap().revision);
    let switched = edit::edited(
        &p,
        serde_json::from_value(json!([{"op":"track","track":1,"instrument":6}])).unwrap(),
    )
    .unwrap();
    assert_eq!(switched.tracks[0].recordings().count(), 0);
    let restored = w.undo(d.revision, "test", false).unwrap();
    assert_eq!(restored.project.tracks[0].recordings().count(), 0);
    for home in [w.root, other.root] {
        std::fs::remove_dir_all(home).unwrap();
    }
}
