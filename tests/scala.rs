use edo::{
    export::{self, Format},
    music::*,
    synth::Region,
    workspace::{Workspace, unique},
};
use midly::{MetaMessage, MidiMessage, Smf, TrackEventKind};
use serde_json::Value;
use std::{collections::HashMap, fs};

fn part(edo: i32, steps: Vec<i32>) -> Project {
    let mut p = Project::blank();
    p.edo = edo;
    p.bars = 32;
    p.reference_hz = 433.127;
    p.loop_end = p.length();
    p.tracks[0].mute = true;
    p.tracks[0].notes = steps
        .iter()
        .enumerate()
        .map(|(i, &step)| Note {
            modulation: Default::default(),
            step,
            start: i as u32 * 200,
            duration: 184,
            id: i as u32 + 1,
            velocity: 101,
            fine: if i % 3 == 0 { 17.2 } else { 0. },
            bend: if i % 5 == 1 {
                vec![
                    Bend {
                        at: 0.5,
                        cents: 224.2,
                    },
                    Bend {
                        at: 1.,
                        cents: -30.,
                    },
                ]
            } else {
                vec![]
            },
        })
        .collect();
    p.next_note = steps.len() as u32 + 1;
    p.validate().unwrap();
    p
}

#[test]
fn tuning_is_applied_once_without_program_changes_or_note_loss() {
    let root = std::env::temp_dir().join(format!("lada-scala-{}", unique()));
    let w = Workspace::open(root.clone()).unwrap();
    for (edo, steps, kind) in [
        (19, (-88..=15).collect::<Vec<_>>(), "linear"),
        (
            159,
            vec![-672, -302, -111, -2, 0, 9, 83, 187, 438],
            "classes",
        ),
        (600, (-1700..1800).step_by(9).collect(), "absolute"),
    ] {
        let p = part(edo, steps);
        let path = root.join(format!("{edo}.scala"));
        export::export(&w, &p, &path, Format::Scala, Region::default()).unwrap();
        assert!(export::export(&w, &p, &path, Format::Scala, Region::default()).is_err());
        let meta: Value =
            serde_json::from_slice(&fs::read(path.join("mapping.json")).unwrap()).unwrap();
        let maps = meta["maps"].as_array().unwrap();
        let mut count = 0;
        let mut max_error = 0f64;
        for map in maps {
            assert_eq!(map["kind"], kind);
            assert!(path.join(map["kbm"].as_str().unwrap()).is_file());
            assert!(path.join(map["scl"].as_str().unwrap()).is_file());
            let keys: HashMap<_, _> = map["keys"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| (v["key"].as_u64().unwrap() as u8, v["hz"].as_f64().unwrap()))
                .collect();
            for track in map["parts"].as_array().unwrap() {
                let file = fs::read(path.join(track["file"].as_str().unwrap())).unwrap();
                let parsed = Smf::parse(&file).unwrap();
                let mut tick = 0u32;
                let mut ranges = [2.; 16];
                let mut wheel = [0.; 16];
                let mut active = [None; 16];
                for e in &parsed.tracks[0] {
                    tick += e.delta.as_int();
                    let TrackEventKind::Midi { channel, message } = e.kind else {
                        if matches!(e.kind, TrackEventKind::Meta(MetaMessage::EndOfTrack)) {
                            assert_eq!(tick, p.length())
                        }
                        continue;
                    };
                    let c = channel.as_int() as usize;
                    assert_ne!(c, 9);
                    match message {
                        MidiMessage::Controller { controller, value }
                            if controller.as_int() == 6 =>
                        {
                            ranges[c] = value.as_int() as f64
                        }
                        MidiMessage::PitchBend { bend } => {
                            wheel[c] = bend.as_int() as f64 / 8192. * ranges[c] * 100.
                        }
                        MidiMessage::ProgramChange { .. } => {
                            panic!("Do not change the selected Scala instrument")
                        }
                        MidiMessage::NoteOn { key, .. } => {
                            count += 1;
                            assert_eq!(tick % 200, 0);
                            active[c] = Some((key.as_int(), tick as usize / 200));
                        }
                        MidiMessage::NoteOff { key, .. } => {
                            assert_eq!(key.as_int(), active[c].take().unwrap().0);
                        }
                        _ => continue,
                    }
                    if let Some((key, index)) = active[c] {
                        let n = &p.tracks[0].notes[index];
                        let hz = keys[&key] * (wheel[c] / 1200.).exp2();
                        max_error =
                            max_error.max((1200. * (hz / p.frequency_at(n, tick)).log2()).abs());
                    }
                }
            }
        }
        assert_eq!(count, p.count());
        assert_eq!(maps.len(), p.count().div_ceil(128));
        assert!(max_error < 0.02, "{edo} {max_error}");
        eprintln!(
            "Scala {edo} EDO, {count} attacks, {kind} maps, max residual error {max_error:.6} cents"
        );
    }
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn sparse_partial_scala_package_filters_by_track_and_region() {
    let root = std::env::temp_dir().join(format!("lada-scala-{}", unique()));
    let w = Workspace::open(root.clone()).unwrap();
    let mut p = part(31, vec![0, 15, 20, 73, 4, 0]);
    p.tracks.push(Track::new(2, "Другая партия".to_string(), 1));
    p.next_track = 3;
    let path = root.join("subset");
    let mut region = Region {
        from: 257,
        to: Some(601),
        looping: false,
        track: Some(2),
    };
    assert!(export::export(&w, &p, &path, Format::Scala, region).is_err());
    assert!(!path.exists());
    region.track = Some(1);
    export::export(&w, &p, &path, Format::Scala, region).unwrap();
    let meta: Value =
        serde_json::from_slice(&fs::read(path.join("mapping.json")).unwrap()).unwrap();
    let keys = meta["maps"][0]["keys"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["step"].as_i64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(keys, [15, 20, 73]);
    let part = meta["maps"][0]["parts"][0]["file"].as_str().unwrap();
    let bytes = fs::read(path.join(part)).unwrap();
    let parsed = Smf::parse(&bytes).unwrap();
    let length = parsed.tracks[0]
        .iter()
        .map(|e| e.delta.as_int())
        .sum::<u32>();
    assert_eq!(length, 344);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn round_trip_full_grids_and_find_subsets() {
    use edo::scala::Scale;
    for edo in edo::tuning::POPULAR.into_iter().chain([2, 12, 120, 600]) {
        let mut p = Project::blank();
        p.edo = edo;
        let raw = export::scala(&p);
        let parsed = Scale::parse(raw.as_bytes()).unwrap();
        let data = parsed.report(&Project::blank(), None).unwrap();
        assert_eq!(data["equal_edo"], edo);
        assert_eq!(data["recommended_edo"], edo);
        assert_eq!(data["fit"]["settings"]["scale"], serde_json::json!([]));
        assert_eq!(data["fit"]["settings"]["edo"], edo);
        assert!(data["fit"]["max_cents"].as_f64().unwrap() < 1e-8);
    }
    let file = "\u{feff}! Example scale\r\n! note with cents or ratio\r\nЯнтарь\r\n 5 \r\n  9 / 8 second\r\n386.313714 cents\r\n 3/2\r\n7/4\r\n2 ! octave\r\n";
    let s = Scale::parse(file.as_bytes()).unwrap();
    assert_eq!(s.description, "Янтарь");
    assert_eq!(s.cents.len(), 5);
    let p = Project::blank();
    let data = s.report(&p, Some(31)).unwrap();
    assert_eq!(data["fit"]["steps"], serde_json::json!([0, 5, 10, 18, 25]));
    let settings = data["fit"]["settings"].clone();
    let tuned = edo::edit::edited(
        &p,
        serde_json::from_value(serde_json::json!([settings])).unwrap(),
    )
    .unwrap();
    assert_eq!(tuned.edo, 31);
    assert_eq!(tuned.scale, vec![0, 5, 10, 18, 25]);
    for (i, &step) in tuned.scale.iter().enumerate() {
        let cents =
            edo::tuning::cents(tuned.edo, step) + data["fit"]["fine_cents"][i].as_f64().unwrap();
        assert!((cents - s.cents[i]).abs() < 1e-9);
    }
    let decimal = Scale::parse(b"\n3\n102. cents\n2147483647/1700000000\n1200.00").unwrap();
    assert_eq!(decimal.description, "");
    let small = decimal.report(&p, Some(2)).unwrap();
    assert!(!small["fit"]["distinct"].as_bool().unwrap());
    assert!(small["fit"]["settings"].is_null());
    let impossible = Scale::parse(b"Very close\n3\n0.0001\n0.0002\n2/1").unwrap();
    let r = impossible.report(&p, None).unwrap();
    assert_eq!(r["eligible_edos"], 0);
    assert!(r["fit"]["settings"].is_null());
}
#[test]
fn reject_invalid_scl_and_non_octave_scales() {
    use edo::scala::Scale;
    for example in [
        "",
        "a\n2\n4/3",
        "a\n2\n4/0\n2",
        "a\n1\n3/1",
        "a\n2\n1/1\n2",
        "a\n1\n1200",
        "a\n1\n2/1/1",
        "a\n1\n2.\n",
        "a\n1\n2\n3",
        "a\n2\n-3/2\n2",
        "a\n2\n1200.01\n2",
        "a\n3\n4/3\n4/3\n2",
        "a\n2\n4.0.\n2",
        "a\n3\n3/2\n5/4\n2",
        "a\n601\n",
        "a\n1\n2\0",
    ] {
        assert!(
            Scale::parse(example.as_bytes()).is_err(),
            "accepted {example:?}"
        );
    }
    assert!(Scale::parse(&vec![b'!'; 128 * 1024 + 1]).is_err());
}
