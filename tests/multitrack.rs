use edo::{
    demo,
    export::{self, Format},
    midi,
    music::*,
    synth::Region,
    workspace::{Workspace, unique},
};
use midly::{MetaMessage, Smf, TrackEventKind};
use std::{collections::BTreeMap, fs};

#[test]
fn same_instrument_keeps_independent_named_parts_and_bends() {
    let mut p = demo::study();
    let long = "Реприза с нисходящим движением и вступлением скрипок".to_string();
    p.tracks[0].name = long.clone();
    p.tracks[1].name = format!("{long} II");
    for (i, t) in p.tracks.iter_mut().enumerate() {
        t.instrument = 401;
        t.notes[0].bend = vec![
            Bend {
                at: 0.25,
                cents: 100. + i as f64 * 110.,
            },
            Bend {
                at: 0.75,
                cents: -155.,
            },
        ];
    }
    let bytes = export::midi_tracks(&p, Region::default()).unwrap();
    assert_eq!(u16::from_be_bytes([bytes[8], bytes[9]]), 1);
    let parsed = Smf::parse(&bytes).unwrap();
    assert_eq!(parsed.tracks.len(), p.tracks.len() + 1);
    let mut channels = BTreeMap::new();
    for (i, events) in parsed.tracks.iter().enumerate() {
        let mut tick = 0;
        for e in events {
            tick += e.delta.as_int();
            match e.kind {
                TrackEventKind::Meta(MetaMessage::TrackName(bytes)) => {
                    assert_eq!(
                        bytes,
                        if i == 0 {
                            p.title.as_bytes()
                        } else {
                            p.tracks[i - 1].name.as_bytes()
                        }
                    );
                }
                TrackEventKind::Midi { channel, .. } => {
                    assert!(i > 0);
                    assert_ne!(channel.as_int(), 9);
                    assert_eq!(*channels.entry(channel.as_int()).or_insert(i), i);
                }
                _ => {}
            }
        }
        assert_eq!(tick, p.length());
    }
    let (b, report) = midi::import(&bytes, "Test", p.edo, 440., true).unwrap();
    assert_eq!(b.markers, p.markers);
    assert_eq!(report.tracks, p.tracks.len());
    assert_eq!(report.curved_notes, 4);
    assert_eq!(report.unclosed, 0);
    let mut worst = 0f64;
    for (a, btrack) in p.tracks.iter().zip(&b.tracks) {
        assert_eq!(a.name, btrack.name);
        assert_eq!(a.notes.len(), btrack.notes.len());
        for (u, v) in a.notes.iter().zip(&btrack.notes) {
            assert_eq!(
                (u.start, u.duration, u.velocity),
                (v.start, v.duration, v.velocity)
            );
            for tick in u.start..u.end() {
                let error =
                    (1200. * (p.frequency_at(u, tick) / b.frequency_at(v, tick)).log2()).abs();
                worst = worst.max(error);
                assert!(error < 0.26, "{tick} pitch error {error}");
            }
        }
    }
    eprintln!("4-track MIDI, fractional bends, worst pitch error {worst:.5} cents");
}

#[test]
fn a_fast_bend_after_a_hold_starts_on_its_actual_tick() {
    let mut p = Project::blank();
    p.next_note = 2;
    p.tracks[0].notes.push(Note {
        modulation: Default::default(),
        id: 1,
        start: 0,
        duration: 1900,
        step: 0,
        velocity: 80,
        fine: 0.,
        bend: vec![
            Bend {
                at: 0.80,
                cents: 0.,
            },
            Bend {
                at: 0.801,
                cents: 480.,
            },
            Bend {
                at: 0.90,
                cents: 480.,
            },
            Bend {
                at: 0.901,
                cents: 0.,
            },
        ],
    });
    let file = export::midi_tracks(&p, Region::default()).unwrap();
    let (b, _) = midi::import(&file, "Test", p.edo, 440., true).unwrap();
    for i in 0..1900 {
        assert!(
            (p.tracks[0].notes[0].bend_at_tick(i) - b.tracks[0].notes[0].bend_at_tick(i)).abs()
                < 0.1
        );
    }
}

#[test]
fn isolated_and_trimmed_tracks_ignore_solo() {
    let mut p = demo::study();
    p.tracks[1].solo = true;
    p.tracks[2].mute = true;
    let a = export::midi_tracks(&p, Region::default()).unwrap();
    assert_eq!(Smf::parse(&a).unwrap().tracks.len(), 2);
    let (q, _) = midi::import(&a, "Test", p.edo, 440., true).unwrap();
    assert_eq!(q.tracks[0].name, p.tracks[1].name);
    let sub = export::midi_tracks(
        &p,
        Region {
            from: 16 * PPQ,
            to: Some(24 * PPQ),
            track: Some(3),
            ..Region::default()
        },
    )
    .unwrap();
    let (q, _) = midi::import(&sub, "Test", p.edo, 440., true).unwrap();
    assert_eq!(q.bars, 2);
    assert_eq!(q.markers[0].bar, 1);
    assert_eq!(q.markers[0].name, p.markers[1].name);
    assert_eq!(q.tracks[0].name, p.tracks[2].name);
    assert_eq!(q.tracks[0].notes.len(), 6);
}

#[test]
fn independent_file_export_handles_all_32_tracks() {
    let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
    let mut p = Project::blank();
    p.tracks.clear();
    for i in 1..=32 {
        let mut t = Track::new(i, format!("Струны / № {i}"), 123);
        t.notes.push(Note {
            modulation: Default::default(),
            id: i,
            start: 3840,
            step: (i as i32) - 19,
            velocity: 87,
            duration: 40,
            bend: vec![],
            fine: 0.,
        });
        p.tracks.push(t);
    }
    p.next_track = 33;
    p.next_note = 33;
    p.validate().unwrap();
    assert!(export::midi_tracks(&p, Region::default()).is_err());
    p.tracks[0].mute = true;
    p.tracks[1].solo = true;
    let dest = w.root.join("parts.midstems");
    export::export(&w, &p, &dest, Format::Midstems, Region::default()).unwrap();
    let paths: Vec<_> = fs::read_dir(&dest)
        .unwrap()
        .map(|r| r.unwrap().path())
        .collect();
    assert_eq!(paths.len(), 32);
    for file in paths {
        assert_eq!(file.extension().unwrap(), "mid");
        let (part, info) =
            midi::import(&fs::read(file).unwrap(), "Test", p.edo, 440., true).unwrap();
        assert_eq!(part.length(), p.length());
        assert_eq!(info.tracks, 1);
        assert_eq!(info.notes, 1);
        assert!(p.tracks.iter().any(|t| t.name == part.tracks[0].name));
        assert_eq!(part.tracks[0].notes[0].start, 3840);
    }
    assert!(export::export(&w, &p, &dest, Format::Midstems, Region::default()).is_err());
    fs::remove_dir_all(w.root).unwrap();
}
