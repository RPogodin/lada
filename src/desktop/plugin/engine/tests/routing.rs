//! Cross-check the offline warning against actual releases in the MIDI engine.
use super::super::routing::Reason;
use super::*;

fn chord(tones: &[i32]) -> Project {
    project(
        tones
            .iter()
            .enumerate()
            .map(|(i, &s)| note(i as u32 + 1, s, 0, 960))
            .collect(),
    )
}

#[test]
fn the_rift_example_needs_no_external_midi_channels() {
    let study = crate::demo::radio().unwrap();
    let (ed, _) = pair(study, Options::default());
    assert!(ed.warning.is_none());
}

#[test]
fn matching_wheels_can_share_a_channel_but_duplicate_keys_and_expression_cannot() {
    let o = Options::default();
    let mut p = chord(&[1, 9, 15]);
    let (ed, _) = pair(p.clone(), o);
    assert!(ed.warning.is_none());
    p.tracks[0].notes[2].step = 9;
    let (ed, _) = pair(p.clone(), o);
    let issue = ed.warning.unwrap();
    assert_eq!(issue.reason, Reason::Key);
    assert_eq!(issue.suggestion, Some(Routing::Voices));
    assert_eq!(issue.count, 3);
    p.tracks[0].notes[2].step = 15;
    p.tracks[0].notes[0].bend = vec![Bend { at: 0.7, cents: 1. }];
    let (ed, _) = pair(p, o);
    assert_eq!(ed.warning.unwrap().reason, Reason::Gesture);
}

#[test]
fn a_new_channel_cannot_exceed_sixteen_and_the_last_release_is_exclusive() {
    let p = chord(&[0, 1]);
    let (ed, _) = pair(
        p,
        Options {
            first: 16,
            ..Default::default()
        },
    );
    assert_eq!(ed.warning.unwrap().suggestion, None);
    let p = project(vec![note(1, 0, 0, 960), note(2, 1, 960, 480)]);
    let (ed, _) = pair(
        p,
        Options {
            routing: Routing::Voices,
            channels: 1,
            ..Default::default()
        },
    );
    assert!(ed.warning.is_none());
}

#[test]
fn held_notes_in_an_excerpt_are_checked_but_earlier_and_later_passages_are_ignored() {
    let mut p = project(vec![note(1, 0, 0, 5760), note(2, 1, 4800, 480)]);
    p.bars = 4;
    let o = Options::default();
    let (mut ed, _) = pair(p.clone(), o);
    let w = ed.warning.unwrap();
    assert_eq!((w.bar, w.beat, w.at), (2, 2, 4800));
    ed.audition(&p, p.clone(), o, 0, 4800).unwrap();
    assert!(ed.preview_warning.is_none());
    ed.audition(&p, p.clone(), o, 5000, 5200).unwrap();
    assert_eq!(ed.preview_warning.unwrap().at, 5000);
    ed.audition(&p, p.clone(), o, 5280, 5760).unwrap();
    assert!(ed.preview_warning.is_none());
    assert_eq!(ed.warning.unwrap().at, 4800);
}

#[test]
fn a_track_per_channel_is_only_suggested_if_it_fixes_the_whole_part() {
    let mut p = chord(&[0, 1]);
    let mut bass = Track::new(2, "Bass".into(), 1);
    bass.notes.push(p.tracks[0].notes.pop().unwrap());
    p.tracks.push(bass);
    p.next_track = 3;
    let (mut ed, _) = pair(p.clone(), Options::default());
    let w = ed.warning.unwrap();
    assert_eq!(
        (w.reason, w.suggestion, w.count),
        (Reason::Bend, Some(Routing::Tracks), 2)
    );
    p.tracks[0].notes.push(note(3, 3, 480, 480));
    p.next_note = 4;
    ed.publish(&p, Options::default());
    let w = ed.warning.unwrap();
    assert_eq!(
        (w.reason, w.suggestion, w.count),
        (Reason::Bend, Some(Routing::Voices), 3)
    );
    p.tracks[0].mute = true;
    ed.publish(&p, Options::default());
    assert!(ed.warning.is_none());
}

#[test]
fn analysis_predicts_the_first_note_loss_and_every_suggested_route_prevents_it() {
    let run = |p: &Project, o| {
        let (mut ed, mut e) = pair(p.clone(), o);
        ed.command(Command::Start(0)).unwrap();
        let _events = block(&mut e, 0., 2000, false, 120., &[]);
        (ed.warning, ed.status.steals.load(Relaxed))
    };
    for seed in 0..96 {
        let mut p = project(
            (0..8)
                .map(|i| {
                    note(
                        i + 1,
                        ((seed * 7 + i * 5) % 27) as i32,
                        i * 4,
                        4 + ((seed + i * 3) % 25),
                    )
                })
                .collect(),
        );
        if seed % 3 == 0 {
            p.tracks[0].notes[0].bend = vec![Bend {
                at: 0.4,
                cents: 31.,
            }];
        }
        let mut bass = Track::new(2, "B".into(), 1);
        bass.notes = p.tracks[0].notes.split_off(4);
        p.tracks.push(bass);
        p.next_track = 3;
        for routing in [Routing::Single, Routing::Tracks, Routing::Voices] {
            let o = Options {
                routing,
                channels: 1 + (seed % 4) as u8,
                ..Default::default()
            };
            let (w, steals) = run(&p, o);
            assert_eq!(w.is_some(), steals > 0, "{seed} {routing:?}");
            if let Some(w) = w {
                let (after, lost) = run(
                    &p,
                    Options {
                        routing: w.suggestion.unwrap(),
                        channels: w.count as u8,
                        ..o
                    },
                );
                assert_eq!(lost, 0);
                assert!(after.is_none());
            }
        }
    }
}
