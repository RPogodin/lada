use super::*;
use crate::desktop::chord::TOKEN;

#[test]
fn chord_preview_starts_together_and_releases_every_pitch() {
    let mut notes = [note(1, 0, 0, 360), note(2, 7, 0, 360), note(3, 14, 0, 360)];
    notes[0].velocity = 77;
    notes[2].fine = 12.5;
    let p = project(vec![]);
    let (mut ed, mut e) = pair(
        p.clone(),
        Options {
            routing: Routing::Voices,
            first: 3,
            ..Default::default()
        },
    );
    ed.chord(&p, &notes, 0).unwrap();
    let events = block(&mut e, 0., 18001, false, 120., &[]);
    assert_eq!(messages(&events, 144), [(0, 2, 69), (0, 3, 73), (0, 4, 76)]);
    assert!(events.contains(&(0, 0x92, 69, 77)));
    for (ch, target) in [(2, 8192), (3, 6144), (4, 8704)] {
        assert!(events.iter().any(|&(i, status, l, h)| i == 0
            && status == 0xe0 + ch
            && l as i32 + 128 * h as i32 == target));
    }
    let mut offs = messages(&events, 128);
    offs.sort_unstable();
    assert_eq!(offs, [(18000, 2, 69), (18000, 3, 73), (18000, 4, 76)]);
    assert_eq!(ed.status.steals.load(Relaxed), 0);
    assert_eq!(ed.position(), 0);
}

#[test]
fn chord_preview_uses_compatible_wheels_or_the_first_attack_only() {
    let p = project(vec![]);
    for (routing, channels, steps, count) in [
        (Routing::Single, 1, [1, 5, 9], 3),
        (Routing::Single, 1, [1, 1, 9], 1),
        (Routing::Tracks, 1, [1, 5, 9], 3),
        (Routing::Tracks, 1, [1, 4, 9], 1),
        (Routing::Voices, 2, [1, 5, 9], 1),
        (Routing::Voices, 3, [1, 4, 9], 3),
    ] {
        let (mut ed, mut e) = pair(
            p.clone(),
            Options {
                routing,
                channels,
                ..Default::default()
            },
        );
        let chord = steps.map(|s| note(1, s, 0, 360));
        for pass in 0..2 {
            ed.chord(&p, &chord, 2).unwrap();
            let events = block(&mut e, 0., 128, false, 120., &[]);
            assert_eq!(messages(&events, 128).len(), count * pass);
            let ons = messages(&events, 144);
            assert_eq!(ons.len(), count);
            assert_eq!(
                ons[0],
                (0, if routing == Routing::Tracks { 2 } else { 0 }, 70)
            );
        }
        ed.command(Command::Off(TOKEN)).unwrap();
        let events = block(&mut e, 0., 128, false, 120., &[]);
        assert_eq!(messages(&events, 128).len(), count);
        assert!(e.voices.iter().all(|n| n.source == Source::Idle));
        assert_eq!(ed.status.steals.load(Relaxed), 0);
    }
}

#[test]
fn chord_preview_does_not_detune_or_cut_a_held_key() {
    let p = project(vec![]);
    for (routing, channels, count) in [
        (Routing::Single, 1, 0),
        (Routing::Voices, 1, 0),
        (Routing::Voices, 2, 1),
        (Routing::Voices, 3, 2),
    ] {
        let (mut ed, mut e) = pair(
            p.clone(),
            Options {
                routing,
                channels,
                run: Run::Keys,
                ..Default::default()
            },
        );
        let down = block(&mut e, 0., 128, false, 120., &[input(10, 69, 98)]);
        assert_eq!(messages(&down, 144), [(10, 0, 69)]);
        ed.chord(&p, &[note(1, 1, 0, 360), note(2, 4, 0, 360)], 0)
            .unwrap();
        let next = block(&mut e, 0., 128, false, 120., &[]);
        assert_eq!(messages(&next, 144).len(), count);
        assert!(messages(&next, 128).is_empty());
        assert!(!next.iter().any(|m| m.1 == 0xe0));
        let up = block(&mut e, 0., 128, false, 120., &[input(7, 69, 0)]);
        assert_eq!(messages(&up, 128), [(7, 0, 69)]);
        assert_eq!(ed.status.steals.load(Relaxed), 0);
    }
}
