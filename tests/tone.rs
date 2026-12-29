use edo::{
    bank, edit,
    music::*,
    synth::{Cache, Region, Render},
    tuning,
    workspace::{Workspace, unique},
};
use serde_json::{from_value, json};

#[test]
fn editable_voice_survives_portable_roundtrip() {
    let dir = std::env::temp_dir().join(unique());
    let w = Workspace::open(dir.clone()).unwrap();
    let before = w.read().unwrap().project;
    let mut json = serde_json::to_value(&before).unwrap();
    for t in json["tracks"].as_array_mut().unwrap() {
        t.as_object_mut().unwrap().remove("tone");
    }
    assert_eq!(from_value::<Project>(json).unwrap(), before);
    let p = edit::edited(
        &before,
        from_value(json!([{"op":"track","track":1,"tone":{
            "brightness":52,"vibrato":0,"attack":170,"width":0
        }}]))
        .unwrap(),
    )
    .unwrap();
    let t = p.track(1).unwrap();
    assert_eq!(t.tone.release, 100);
    let v = bank::voiced_patch(t.instrument, t.tone);
    assert_eq!(v.unison, 0.);
    assert_eq!(v.vibrato, 0.);
    assert!(v.attack > bank::patch(t.instrument).attack);
    let path = dir.join("editable.lada");
    w.bundle(&p, &mut std::fs::File::create(&path).unwrap())
        .unwrap();
    let copy = w.unbundle(&path).unwrap();
    assert_eq!(p, copy);
    let normal = edit::edited(
        &p,
        from_value(json!([{"op":"track","track":1,"instrument":17}])).unwrap(),
    )
    .unwrap();
    assert_eq!(normal.track(1).unwrap().tone, Tone::default());
    let invalid = from_value(json!([{"op":"track","track":1,"tone":{"width":201}}])).unwrap();
    assert!(edit::edited(&p, invalid).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sine_reference_measured_on_twenty_grids() {
    let mut cache = Cache::default();
    let mut worst = 0f64;
    for (i, edo) in tuning::POPULAR.into_iter().enumerate() {
        let mut p = Project::blank();
        p.edo = edo;
        p.bpm = 60.;
        p.space = 0.;
        p.echo = 0.;
        p.reference_hz = 442.;
        let t = &mut p.tracks[0];
        t.instrument = 1 + i as u16 * 50;
        t.tone.pure = true;
        t.notes.push(Note {
            modulation: Default::default(),
            id: 1,
            step: edo / 4 + 1,
            start: 0,
            duration: PPQ,
            velocity: 100,
            fine: 1.75,
            bend: vec![],
        });
        p.next_note = 2;
        let expected = p.frequency(&p.tracks[0].notes[0]);
        let mut render =
            Render::new(&p, Region::default(), &mut cache, &|_| unreachable!()).unwrap();
        let mut previous = 0.;
        let mut crossings = Vec::new();
        for f in 0..bank::RATE {
            let [l, r] = render.frame();
            assert!((l - r).abs() < 0.000001);
            if f > 2400 && l > 0. && previous <= 0. {
                crossings.push(f as f64 - l as f64 / (l - previous) as f64);
            }
            previous = l;
        }
        let cycles = crossings.len() - 1;
        let measured = bank::RATE as f64 * cycles as f64 / (crossings[cycles] - crossings[0]);
        let cents = 1200. * (measured / expected).log2();
        worst = worst.max(cents.abs());
        assert!(
            cents.abs() < 0.001,
            "{edo} EDO: {measured} Hz vs {expected} Hz, error {cents} cents"
        );
    }
    println!("20 EDO sine reference max measured error {worst:.7} cents");
}

#[test]
fn contrasting_tracks_and_extreme_registers_are_finite() {
    let mut p = Project::blank();
    p.edo = 53;
    p.bpm = 230.;
    p.next_track = 21;
    p.tracks.clear();
    for i in 0..20 {
        let mut t = Track::new(i + 1, format!("Family {i}"), 50 * i as u16 + 48);
        t.tone = Tone {
            attack: 10,
            release: 400,
            brightness: 100,
            vibrato: 200,
            width: 200,
            partial_tuning: 0,
            pure: false,
        };
        for k in 0..3 {
            t.notes.push(Note {
                modulation: Default::default(),
                id: p.fresh_id().unwrap(),
                step: [-265, 1, 212][k],
                fine: 100.,
                duration: PPQ / 2,
                start: k as u32 * PPQ,
                velocity: 127,
                bend: vec![
                    Bend {
                        at: 0.1,
                        cents: -1200.,
                    },
                    Bend {
                        at: 0.85,
                        cents: 1200.,
                    },
                ],
            });
        }
        p.tracks.push(t);
    }
    let mut render = Render::new(
        &p,
        Region {
            to: Some(3 * PPQ),
            ..Default::default()
        },
        &mut Cache::default(),
        &|_| unreachable!(),
    )
    .unwrap();
    let mut last = 0.;
    for _ in 0..render.frames() {
        let [l, r] = render.frame();
        assert!(l.is_finite() && r.is_finite() && l.abs() <= 0.981 && r.abs() <= 0.981);
        last = l.abs() + r.abs();
    }
    assert!(last < 0.0001);
}
