use edo::{
    edit::{Edit, edited},
    music::*,
    rift::{self, Direction, Patch},
    synth::{Cache, Region, Render},
};
use serde_json::json;
use std::collections::HashSet;

fn score(id: u16) -> Project {
    let scene = rift::preset(id).unwrap();
    let mut p = Project::blank();
    p.edo = 24;
    p.bpm = 120.;
    p.space = 0.;
    p.echo = 0.;
    p.loop_on = false;
    p.tracks[0].notes.push(Note {
        id: 1,
        start: 0,
        step: (i32::from(scene.key) - 69) * 2,
        duration: 1920,
        velocity: 112,
        fine: 0.,
        bend: vec![],
        modulation: Default::default(),
    });
    p.next_note = 2;
    let op: Edit = serde_json::from_value(json!({"op":"rift","track":1,"preset":id})).unwrap();
    edited(&p, vec![op]).unwrap()
}

fn frames(p: &Project, n: usize) -> Vec<[f32; 2]> {
    let mut r = Render::new(
        p,
        Region::default(),
        &mut Cache::default(),
        &|_| unreachable!(),
    )
    .unwrap();
    (0..n).map(|_| r.frame()).collect()
}

#[test]
fn scenes_have_distinct_audio_and_preserve_headroom() {
    let mut names = HashSet::new();
    let mut timbres = HashSet::new();
    let mut quiet = (0., "");
    let mut loud = (-100., "");
    for item in rift::catalog() {
        let p = score(item.id);
        assert!(names.insert(item.name));
        assert_eq!(p.tracks[0].rift, Some(item.patch));
        let y = frames(&p, 59000);
        assert!(y.iter().flatten().all(|v| v.is_finite()));
        let mut meter = edo::meter::Meter::default();
        for f in &y {
            meter.push(*f);
        }
        let report = meter.finish(0);
        let db = report.momentary_max_lufs.unwrap();
        if db < quiet.0 {
            quiet = (db, item.name);
        }
        if db > loud.0 {
            loud = (db, item.name);
        }
        let mono = report.stereo_correlation.unwrap();
        let peak = report.true_peak_dbtp.unwrap();
        assert!(mono > 0.1, "{} {mono}", item.name);
        assert!(peak < -3., "{} {peak}", item.name);
        assert!(
            timbres.insert(
                y.iter()
                    .step_by(800)
                    .map(|v| (v[0] * 100000.) as i32)
                    .collect::<Vec<_>>()
            )
        );
    }
    assert_eq!(names.len(), usize::from(rift::COUNT));
    assert_eq!(timbres.len(), usize::from(rift::COUNT));
    eprintln!("Rift loudest 400ms {quiet:?} to {loud:?}");
    assert!(quiet.0 > -38. && loud.0 < -9.);
}

#[test]
fn choosing_an_instrument_replaces_the_old_source_and_round_trips() {
    let original = score(20);
    let convert = |p: &Project, op| {
        let e = serde_json::from_value::<Edit>(op).unwrap();
        edited(p, vec![e]).unwrap()
    };
    let wave = convert(&original, json!({"op":"wave","track":1,"preset":1}));
    assert!(wave.tracks[0].rift.is_none());
    let saved = convert(
        &wave,
        json!({"op":"rift","track":1,"name":"Wind","patch":original.tracks[0].rift}),
    );
    assert!(saved.tracks[0].wave.is_none());
    let decoded: Project = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
    decoded.validate().unwrap();
    assert_eq!(decoded, saved);
    assert_eq!(frames(&original, 12000), frames(&decoded, 12000));
    let bank = convert(&decoded, json!({"op":"track","track":1,"instrument":17}));
    assert!(!bank.tracks[0].has_synth());
    let mut bad = wave;
    bad.tracks[0].rift = Some(Patch::default());
    assert!(bad.validate().is_err());
    assert!(rift::preset(0).is_err());
    let last = rift::catalog().len() as u16;
    assert!(rift::preset(last).is_ok());
    assert!(rift::preset(last + 1).is_err());
}

#[test]
fn gesture_has_exact_landmarks_and_controlled_alternatives() {
    for s in rift::catalog() {
        let p = s.patch;
        for i in 0..5 {
            assert_eq!(p.at(i as f32 * 0.25), p.path[i]);
        }
        for d in [
            Direction::Warmer,
            Direction::Brighter,
            Direction::Closer,
            Direction::Wider,
            Direction::Tighter,
            Direction::Longer,
            Direction::Still,
            Direction::Pulse,
            Direction::Reverse,
        ] {
            assert_eq!(p.towards(d, 0.).unwrap(), p);
            let q = p.towards(d, 67.).unwrap();
            assert_eq!(q, p.towards(d, 67.).unwrap());
            assert_eq!(p.family, q.family);
            q.check().unwrap();
            if matches!(d, Direction::Still) && p.motion == 0. {
                assert_eq!(p, q);
            } else {
                assert_ne!(p, q);
            }
        }
        let rev = p.towards(Direction::Reverse, 100.).unwrap();
        assert_eq!(p, rev.towards(Direction::Reverse, 100.).unwrap());
    }
    let mut p = Patch::default();
    assert!(p.towards(Direction::Still, f32::NAN).is_err());
    p.path[3][0] = 101.;
    assert!(p.check().is_err());
    p.path[3][0] = f32::NAN;
    assert!(p.check().is_err());
}

#[test]
fn quarter_tone_stays_put_as_the_material_changes() {
    let mut p = score(49);
    let n = &mut p.tracks[0].notes[0];
    n.step = -47;
    n.fine = 0.75;
    let hz = p.frequency(&p.tracks[0].notes[0]);
    assert!((1200. * (hz / 110.).log2() - 50.75).abs() < 1e-6);
    let y = frames(&p, 48000);
    // Compare the phase of a windowed projection in the attack and the hold.
    let phase = |i: usize| {
        let (mut c, mut s) = (0., 0.);
        for (j, f) in y[i..i + 12000].iter().enumerate() {
            let angle = (i + j) as f64 * hz * std::f64::consts::TAU / 48000.;
            let w = (std::f64::consts::PI * j as f64 / 12000.).sin().powi(2);
            let v = w * f64::from(f[0] + f[1]);
            c += v * angle.cos();
            s += v * angle.sin();
        }
        assert!(c.hypot(s) > 50.);
        c.atan2(s)
    };
    let error = (phase(34000) - phase(2000)) / std::f64::consts::TAU * 1.5;
    let cents = 1200. * ((hz + error) / hz).log2();
    assert!(cents.abs() < 0.03, "{cents}");
}

#[test]
fn radio_shadow_is_editable_and_only_uses_rift() {
    let study = edo::demo::radio().unwrap();
    let encoded = serde_json::to_string(&study).unwrap();
    let unpacked: Project = serde_json::from_str(&encoded).unwrap();
    unpacked.validate().unwrap();
    assert_eq!(unpacked, study);
    assert_eq!(study.edo, 24);
    assert_eq!(study.tracks.len(), 6);
    assert!(study.tracks.iter().flat_map(|t| &t.notes).any(|n| {
        !n.bend.is_empty() && !n.modulation.pressure.is_empty() && !n.modulation.slide.is_empty()
    }));
    for t in &study.tracks {
        assert!(t.rift.is_some() && t.wave.is_none() && t.external.is_none());
        assert_eq!(t.recordings().count(), 0);
        assert!(!t.notes.is_empty());
    }
    assert!(
        study
            .tracks
            .iter()
            .flat_map(|t| &t.notes)
            .filter(|n| n.step % 2 != 0)
            .count()
            > 32
    );
    for t in &study.tracks {
        let start = t.notes[0].start;
        let mut r = Render::new(
            &unpacked,
            Region {
                from: start,
                to: None,
                track: Some(t.id),
                looping: false,
            },
            &mut Cache::default(),
            &|_| unreachable!(),
        )
        .unwrap();
        assert!((0..24000).flat_map(|_| r.frame()).any(|s| s.abs() > 0.01));
    }
}
