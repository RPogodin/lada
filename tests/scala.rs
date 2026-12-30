use edo::{
    export::{self, Format},
    music::*,
    synth::Region,
    temperament::Temperament,
    workspace::{Workspace, unique},
};
use midly::{MetaMessage, MidiMessage, Smf, TrackEventKind};
use serde_json::Value;
use std::{collections::HashMap, fs};

/// Read both AnaMark tables as a consumer would. Legacy readers only
/// understand the integer-cent fallback with the fixed MIDI 0 reference.
fn tun_frequencies(path: &std::path::Path) -> Vec<f64> {
    let text = fs::read_to_string(path).unwrap();
    assert!(text.is_ascii() && text.ends_with("\r\n"));
    let mut lines = text.split_terminator("\r\n");
    assert!(lines.next().unwrap().starts_with(';'));
    assert_eq!(lines.next(), Some("[Tuning]"));
    let coarse: Vec<_> = (0..128)
        .map(|key| {
            lines
                .next()
                .unwrap()
                .strip_prefix(&format!("note {key} = "))
                .unwrap()
                .parse::<i32>()
                .unwrap()
        })
        .collect();
    assert_eq!(lines.next(), Some(""));
    assert_eq!(lines.next(), Some("[Exact Tuning]"));
    let base: f64 = lines
        .next()
        .unwrap()
        .strip_prefix("BaseFreq = ")
        .unwrap()
        .parse()
        .unwrap();
    let hz = coarse
        .into_iter()
        .enumerate()
        .map(|(key, rounded)| {
            let cents: f64 = lines
                .next()
                .unwrap()
                .strip_prefix(&format!("note {key} = "))
                .unwrap()
                .parse()
                .unwrap();
            let freq = base * (cents / 1200.).exp2();
            let approx = 440. * ((f64::from(rounded) - 6900.) / 1200.).exp2();
            assert!(freq.is_finite() && freq > 0.);
            assert!((1200. * (freq / approx).log2()).abs() <= 0.50000001);
            freq
        })
        .collect();
    assert!(lines.next().is_none());
    hz
}

#[test]
fn tun_keyboard_matches_fingering_before_and_after_the_root() {
    use Temperament::*;
    let root = std::env::temp_dir().join(format!("lada-tun-{}", unique()));
    let w = Workspace::open(root.clone()).unwrap();
    let keys = [0, 0, 1, 1, 2, 2, 2, 3, 3, 4, 4, 4];
    for (i, grid) in [
        None,
        Some(Just),
        Some(Pythagorean),
        Some(Meantone),
        Some(Slendro),
        Some(Pelog),
    ]
    .into_iter()
    .enumerate()
    {
        let mut p = Project::blank();
        p.temperament = grid;
        p.edo = grid.map_or(24, |t| t.rows());
        p.tonic = p.edo - 1;
        p.reference_hz = 432.125;
        p.scale = if grid.is_none() {
            vec![0, 7, 10, 14, 20]
        } else {
            vec![0, 1, 2, 3, 4]
        };
        p.title = "Пример [Exact Tuning]".into();
        let path = root.join(format!("keyboard-{i}.tun"));
        export::export(&w, &p, &path, Format::Tun, Region::default()).unwrap();
        assert!(export::export(&w, &p, &path, Format::Tun, Region::default()).is_err());
        let f = tun_frequencies(&path);
        for k in 0..128 {
            let step = p.tonic + p.scale[keys[k % 12]] + (k as i32 / 12 - 6) * p.edo;
            assert!((1200. * (f[k] / p.step_hz(step, 0.)).log2()).abs() < 1e-7);
        }
        assert!((f[72] / f[60] - 2.).abs() < 1e-9);
    }
    fs::remove_dir_all(root).unwrap();
}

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
fn readme_checks_only_used_keys_and_picks_a_microtonal_interval() {
    let root = std::env::temp_dir().join(format!("lada-tun-check-{}", unique()));
    let w = Workspace::open(root.clone()).unwrap();
    for (case, steps, expected) in [
        ("one", vec![0], "Map 01   MIDI 69 = 440.000 Hz"),
        (
            "three",
            vec![0, 4, 7],
            "Map 01   MIDI 69 = 440.000 Hz   MIDI 76 = 538.584 Hz",
        ),
    ] {
        let mut p = part(24, steps);
        p.reference_hz = 440.;
        let path = root.join(case);
        export::export(&w, &p, &path, Format::Scala, Region::default()).unwrap();
        let help = fs::read_to_string(path.join("README.txt")).unwrap();
        assert_eq!(help.lines().last(), Some(expected));
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn tuned_parts_keep_the_name_and_frequency_of_each_unequal_grid() {
    use Temperament::*;
    let root = std::env::temp_dir().join(format!("lada-grid-{}", unique()));
    let w = Workspace::open(root.clone()).unwrap();
    for (t, name) in [
        (Just, "Just major"),
        (Pythagorean, "Pythagorean"),
        (Meantone, "1/4-comma meantone"),
        (Slendro, "Slendro"),
        (Pelog, "Pelog"),
    ] {
        let rows = t.rows();
        let mut p = part(rows, (-5 * rows..=4 * rows).collect());
        p.temperament = Some(t);
        p.tonic = rows - 1;
        p.scale = vec![0, 3];
        let path = root.join(format!("grid-{t:?}.scala"));
        export::export(&w, &p, &path, Format::Scala, Region::default()).unwrap();
        let meta: Value =
            serde_json::from_slice(&fs::read(path.join("mapping.json")).unwrap()).unwrap();
        assert_eq!(meta["temperament"], serde_json::json!(t));
        let map = &meta["maps"][0];
        for kind in ["scl", "kbm", "tun"] {
            let text = fs::read_to_string(path.join(map[kind].as_str().unwrap())).unwrap();
            assert!(text.is_ascii() && text.contains(name) && !text.contains(" EDO"));
        }
        let help = fs::read_to_string(path.join("README.txt")).unwrap();
        assert!(help.contains(t.name()) && help.contains(edo::language::text(t.name(), true)));
        let tun = tun_frequencies(&path.join(map["tun"].as_str().unwrap()));
        for n in &p.tracks[0].notes {
            let expected = p.step_hz(n.step, 0.);
            assert!((1200. * (tun[(n.step + 69) as usize] / expected).log2()).abs() < 1e-7);
        }
    }
    fs::remove_dir_all(root).unwrap();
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
            let tun = tun_frequencies(&path.join(map["tun"].as_str().unwrap()));
            let keys: HashMap<_, _> = map["keys"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| (v["key"].as_u64().unwrap() as u8, v["hz"].as_f64().unwrap()))
                .collect();
            for (&key, &hz) in &keys {
                assert!((1200. * (tun[key as usize] / hz).log2()).abs() < 1e-7);
            }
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
