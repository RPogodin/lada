use edo::{
    demo,
    export::{self, Format},
    midi,
    music::*,
    synth::Region,
    workspace::{Workspace, unique},
};
use midly::{MidiMessage, Smf, TrackEventKind};
use std::fs;

fn clip(events: &[[u8; 4]]) -> Vec<u8> {
    let mut bytes = b"MThd\x00\x00\x00\x06\x00\x00\x00\x01\x03\xc0MTrk".to_vec();
    bytes.extend(((events.len() as u32 + 1) * 4).to_be_bytes());
    bytes.extend_from_slice(events.as_flattened());
    bytes.extend([0, 255, 47, 0]);
    bytes
}
fn hz_offset(p: &Project, n: &Note, tick: u32) -> f64 {
    (p.frequency_at(n, tick) / 440.).log2() * 1200.
}
#[test]
fn sustain_freezes_member_bend_but_keeps_following_the_manager() {
    for (manager, member) in [(0, 1), (15, 14), (0, 9)] {
        let bytes = clip(&[
            [0, 0xb0 | manager, 101, 0],
            [0, 0xb0 | manager, 100, 6],
            [0, 0xb0 | manager, 6, 15],
            [0, 0xb0 | manager, 64, 127],
            [0, 0xe0 | member, 0, 65], // +75 cents on the lower or upper member
            [0, 0x90 | member, 69, 101],
            [24, 0x80 | member, 69, 0],
            [0, 0xe0 | member, 0, 63], // -75 cents applies only to the new key
            [0, 0x90 | member, 72, 110],
            [12, 0xe0 | manager, 0, 96], // +100 cents on both
            [12, 0x80 | member, 72, 0],
            [12, 0xb0 | manager, 64, 0],
        ]);
        let (p, r) = midi::import(&bytes, "MPE", 31, 440., true).unwrap();
        assert_eq!(
            (
                r.mpe_configurations,
                r.notes,
                r.sustained_notes,
                r.skipped_drums
            ),
            (1, 2, 2, 0)
        );
        let ns = &p.tracks[0].notes;
        assert_eq!((ns[0].end(), ns[1].end()), (60, 60));
        for (i, t, expected) in [(0, 0, 75.), (1, 24, 225.), (0, 59, 175.), (1, 59, 325.)] {
            let cents = hz_offset(&p, &ns[i], t);
            assert!(
                (cents - expected).abs() < 0.0001,
                "{i} at {t} expected {expected}, heard {cents}"
            );
        }
    }
}
#[test]
fn implicit_mpe_is_opt_in_for_files_without_an_mcm() {
    let bytes = clip(&[
        [0, 0xe1, 0, 65],
        [0, 0x91, 69, 100],
        [0, 0x99, 72, 94],
        [60, 0x81, 69, 0],
        [0, 0x89, 72, 0],
    ]);
    let (a, r) = midi::import(&bytes, "plain", 31, 440., true).unwrap();
    assert_eq!(r.notes, 1);
    assert_eq!(r.skipped_drums, 1);
    assert!((hz_offset(&a, &a.tracks[0].notes[0], 0) - 3.125).abs() < 1e-6);
    let (b, r) = midi::import_with_mode(&bytes, "zone", 31, 440., true, true).unwrap();
    assert_eq!(r.notes, 2);
    assert_eq!(r.skipped_drums, 0);
    assert!((hz_offset(&b, &b.tracks[0].notes[0], 0) - 75.).abs() < 1e-6);
}
#[test]
fn each_note_gets_initial_pitch_and_an_independent_channel() {
    let mut p = Project::blank();
    p.edo = 159;
    p.reference_hz = 448.1;
    for i in 0..14 {
        let id = p.fresh_id().unwrap();
        p.tracks[0].notes.push(Note {
            modulation: Default::default(),
            id,
            start: 0,
            duration: 1851,
            velocity: 75 + i,
            step: i as i32 - 7,
            fine: 1.75 * i as f64,
            bend: vec![
                Bend {
                    at: 0.25,
                    cents: -133. + i as f64 * 20.,
                },
                Bend {
                    at: 0.85,
                    cents: 187.,
                },
            ],
        });
    }
    let reg = Region {
        track: Some(1),
        ..Default::default()
    };
    let data = export::mpe(&p, reg).unwrap();
    let smf = Smf::parse(&data).unwrap();
    assert_eq!(smf.tracks.len(), 1);
    let mut rpn = [[127, 127]; 16];
    let mut width = [0; 16];
    let mut count = 0;
    let mut sounding = [false; 16];
    let mut wheel = [None; 16];
    let mut attacks = 0;
    let mut worst = 0f64;
    for item in &smf.tracks[0] {
        let TrackEventKind::Midi { channel, message } = item.kind else {
            continue;
        };
        let c = channel.as_int() as usize;
        match message {
            MidiMessage::Controller { controller, value } => {
                let v = value.as_int();
                match controller.as_int() {
                    101 => rpn[c][0] = v,
                    100 => rpn[c][1] = v,
                    6 if rpn[c] == [0, 6] => {
                        assert_eq!(c, 0);
                        count = v;
                    }
                    6 if rpn[c] == [0, 0] => width[c] = v,
                    _ => {}
                }
            }
            MidiMessage::ProgramChange { .. } => {
                panic!("MPE must not change the receiving synthesizer patch")
            }
            MidiMessage::PitchBend { bend } => wheel[c] = Some(bend.as_int()),
            MidiMessage::NoteOn { key, vel } => {
                assert_eq!(count, 15);
                assert!(!sounding[c] && c != 0 && c != 9);
                sounding[c] = true;
                let n = &p.tracks[0].notes[usize::from(vel.as_int() - 75)];
                assert_eq!(width[c], 48);
                let actual =
                    (key.as_int() as f64 - 69.) * 100. + wheel[c].unwrap() as f64 / 8192. * 4800.;
                worst = worst.max((actual - hz_offset(&p, n, 0)).abs());
                attacks += 1;
            }
            MidiMessage::NoteOff { .. } => {
                assert!(sounding[c]);
                sounding[c] = false;
            }
            _ => {}
        }
    }
    assert!(sounding.iter().all(|v| !*v));
    assert_eq!(attacks, 14);
    assert_eq!(width[0], 2);
    assert!(worst < 0.293);
    let (restored, r) = midi::import(&data, "Bend", p.edo, p.reference_hz, true).unwrap();
    assert_eq!(r.notes, 14);
    assert_eq!(r.curved_notes, 14);
    let mut largest = 0f64;
    for n in &p.tracks[0].notes {
        let found = restored.tracks[0]
            .notes
            .iter()
            .find(|note| note.velocity == n.velocity)
            .unwrap();
        for tick in n.start..n.end() {
            largest =
                largest.max((hz_offset(&p, n, tick) - hz_offset(&restored, found, tick)).abs());
        }
    }
    eprintln!("MPE 14 voices: onset error {worst:.6} cents, maximum tick error {largest:.6} cents");
    assert!(largest < 0.8);
    let mut extra = p.tracks[0].notes[0].clone();
    extra.id = p.fresh_id().unwrap();
    p.tracks[0].notes.push(extra);
    assert!(export::mpe(&p, reg).unwrap_err().contains("14"));
}
#[test]
fn a_package_uses_one_zone_per_track_with_controller_data() {
    let path = std::env::temp_dir().join(unique());
    let w = Workspace::open(path.clone()).unwrap();
    let mut p = demo::study();
    p.tracks[0].mute = true;
    p.tracks[0].automation.expression =
        serde_json::from_str(r#"[{"tick":0,"value":0.2},{"tick":2400,"value":1}]"#).unwrap();
    let out = path.join("stems.mpe");
    export::export(&w, &p, &out, Format::Mpe, Region::default()).unwrap();
    assert_eq!(fs::read_dir(&out).unwrap().count(), p.tracks.len());
    for (i, t) in p.tracks.iter().enumerate() {
        let data = fs::read(out.join(format!("{:02} {}.mid", i + 1, t.name))).unwrap();
        let (restored, r) = midi::import(&data, "Part", p.edo, p.reference_hz, true).unwrap();
        assert_eq!(
            (r.tracks, r.notes, r.mpe_configurations),
            (1, t.notes.len(), 1)
        );
        assert_eq!(restored.tracks[0].name, t.name);
        if i == 0 {
            assert!(restored.tracks[0].automation.expression.len() > 2);
        }
        assert_eq!(restored.length(), p.length());
    }
    let one = path.join("one.mpe");
    export::export(
        &w,
        &p,
        &one,
        Format::Mpe,
        Region {
            track: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(fs::read_dir(&one).unwrap().count(), 1);
    fs::remove_dir_all(path).unwrap();
}
