use super::*;
use crate::{rift, wave};

#[test]
fn insert_takes_only_its_own_timbre_and_starts_in_the_track_tuning() {
    let mut p = crate::music::Project::blank();
    p.edo = 7;
    p.temperament = Some(crate::temperament::Temperament::Just);
    p.reference_hz = 428.;
    for (kind, id, preset) in [
        (Kind::Wave, "v3-music.lada.wave.vst3/Company name", 14),
        (Kind::Rift, "v3-music.lada.rift.vst3/Other title", 99),
    ] {
        let mut source = Program::factory(kind, preset).unwrap();
        source.name = "Transfer · Тембр".into();
        source.apply(&mut p.tracks[0]).unwrap();
        let for_id = |id| Program::for_insert(&p, &p.tracks[0], id).unwrap();
        for other in [
            "v3-vendor/Lada Wave",
            "au-music.lada.rift.vst3/Lada Rift",
            "v3-music.lada.rift.vst3.mismatch/Lada Rift",
        ] {
            assert!(for_id(other).is_none());
        }
        let other = if kind == Kind::Wave {
            "v3-music.lada.rift.vst3/Lada Rift"
        } else {
            "v3-music.lada.wave.vst3/Lada Wave"
        };
        assert!(for_id(other).is_none());
        let seeded = for_id(id).unwrap();
        assert_eq!(seeded.edo, p.edo);
        assert_eq!(seeded.temperament, p.temperament);
        assert_eq!(seeded.reference_hz, 428.);
        assert_eq!(seeded.sound_bytes().unwrap(), source.sound_bytes().unwrap());
        let text = serde_json::to_string(&seeded).unwrap();
        let received = Program::dropped(&text, kind).unwrap();
        assert_eq!(received["name"], source.name);
        assert!(received.get("output").is_none());
        assert!(Program::dropped(&text, Kind::hosted(other).unwrap()).is_err());
    }
}

fn on(key: u32, id: i32, ch: u16, at: u32) -> Event {
    Event {
        key,
        id,
        kind: 1,
        offset: at,
        channel: ch,
        value: 0.87,
        ..Default::default()
    }
}
fn off(mut e: Event, at: u32) -> Event {
    e.kind = 2;
    e.offset = at;
    e
}
fn param(id: usize, value: f64, offset: u32) -> Event {
    Event {
        key: id as u32,
        value,
        offset,
        ..Default::default()
    }
}
fn run(a: &mut Audio, n: usize, events: &[Event]) -> Vec<f32> {
    let mut l = vec![0.; n];
    let mut r = vec![0.; n];
    a.process(48000., 126., false, events, &mut l, &mut r);
    assert!(
        l.iter()
            .chain(&r)
            .all(|x| x.is_finite() && x.abs() <= 0.956)
    );
    l
}
fn block(size: usize, kind: Kind) -> Vec<f32> {
    let (c, mut a) = pair(kind);
    let mut notes = Vec::new();
    let x = on(53, 1, 1, 63);
    let y = on(57, 2, 2, 112);
    let timeline = [
        x,
        y,
        param(MIDI + MIDI_STRIDE, 0.63, 419),
        param(10, 0.021, 987),
        param(MIDI + 2 * MIDI_STRIDE + 1, 0.69, 1450),
        param(OUTPUT, 0.601, 2001),
        off(y, 3392),
        off(x, 9801),
    ];
    for at in (0..22100).step_by(size) {
        let n = size.min(22100 - at);
        let seq: Vec<_> = timeline
            .iter()
            .filter(|e| (at..at + n).contains(&(e.offset as usize)))
            .map(|&e| Event {
                offset: e.offset - at as u32,
                ..e
            })
            .collect();
        notes.extend(run(&mut a, n, &seq));
    }
    assert!(notes.iter().skip(64).any(|x| x.abs() > 0.03));
    assert!(notes[..63].iter().all(|x| *x == 0.));
    assert!((c.snapshot().output - 60.1).abs() < 0.001);
    notes
}

#[test]
fn notes_and_automation_do_not_depend_on_host_block_boundaries() {
    for kind in [Kind::Rift, Kind::Wave] {
        let full = block(22100, kind);
        for n in [19, 127, 512, 1025] {
            assert_eq!(block(n, kind), full);
        }
    }
}

#[test]
fn an_unequal_keyboard_keeps_its_intervals_across_state_changes_and_auditions() {
    use crate::temperament::Temperament::*;
    for kind in [Kind::Rift, Kind::Wave] {
        let (mut c, mut a) = pair(kind);
        for tuning in [Just, Pythagorean, Pelog, Slendro, Meantone] {
            let mut p = c.snapshot();
            p.temperament = Some(tuning);
            p.edo = tuning.rows();
            p.reference_hz = 442.;
            let recalled = Program::decode(&serde_json::to_vec(&p).unwrap()).unwrap();
            c.load(recalled).unwrap();
            assert_eq!(c.snapshot(), p);
            assert_eq!(
                Program::decode(&p.sound_bytes().unwrap())
                    .unwrap()
                    .temperament,
                None
            );
            let notes = [on(64, 10, 0, 0), on(71, 11, 0, 7), on(73, 12, 1, 8)];
            run(&mut a, 512, &notes);
            for (k, key) in a.layer.keys.iter().zip(notes) {
                let expected = p.grid().cents(key.key as i32 - 69);
                assert!((1200. * (k.step * 48000. / 442.).log2() - expected).abs() < 0.00001);
            }
            if tuning == Just {
                assert!((a.layer.keys[1].step * 48000. - 552.5).abs() < 1e-8);
            }
            for song in [Pattern::Chords, Pattern::Riff, Pattern::Burst] {
                let g = p.grid();
                let clip = song.clip(g, -2, 0, 112., 48000.);
                let score = song.score(g, -2, 112.);
                for (n, e) in score
                    .iter()
                    .zip(clip.events().iter().filter(|e| e.kind == 1))
                {
                    assert!((g.cents(n.step) - g.cents(e.key as i32 - 69) - e.tuning).abs() < 1e-6);
                }
            }
            p.edo += 1;
            assert!(c.load(p).is_err());
        }
    }
}

#[test]
fn pitch_in_cents_wheel_and_sustain_are_per_note_or_channel() {
    for kind in [Kind::Rift, Kind::Wave] {
        let (mut c, mut a) = pair(kind);
        let mut p = c.snapshot();
        p.edo = 24;
        p.bend = 12;
        p.reference_hz = 438.;
        c.load(p).unwrap();
        let k = on(70, 101, 0, 1);
        let m = Event {
            tuning: 29.3,
            ..on(69, 102, 8, 2)
        };
        run(
            &mut a,
            800,
            &[param(MIDI, 0.625, 0), k, m, param(MIDI + 3, 1., 3)],
        );
        let cents = |k: &Key| 1200. * (k.step * 48000. / 438.).log2();
        assert!((cents(&a.layer.keys[0]) - 350.).abs() < 1e-5);
        assert!((cents(&a.layer.keys[1]) - 29.3).abs() < 1e-5);
        run(
            &mut a,
            100,
            &[
                Event {
                    kind: 4,
                    value: 0.501,
                    ..m
                },
                off(k, 10),
                off(m, 12),
            ],
        );
        assert!((cents(&a.layer.keys[1]) - 53.3).abs() < 1e-5);
        assert!(!a.layer.keys[0].off && a.layer.keys[1].off);
        run(&mut a, 400, &[param(MIDI + 3, 0., 0)]);
        assert!(a.layer.keys[0].off);
        run(&mut a, 184000, &[]);
        assert_eq!(a.layer.length, 0);
    }
}

#[test]
fn release_with_missing_id_is_fifo_and_editor_panic_leaves_host_keys_held() {
    let (mut c, mut a) = pair(Kind::Rift);
    let k = on(69, -1, 0, 0);
    c.monitor(69, 20, 0.87, 0.).unwrap();
    run(&mut a, 300, &[k, k, off(k, 280)]);
    assert_eq!(a.layer.length, 3);
    assert!(a.layer.keys[1].off && !a.layer.keys[2].off);
    c.quiet();
    run(&mut a, 80, &[]);
    assert!(a.layer.keys[0].off && !a.layer.keys[2].off);
    run(&mut a, 80, &[param(MIDI + 5, 1., 0)]);
    assert!(a.layer.keys[..3].iter().all(|k| k.off));
}

#[test]
fn last_suspended_update_wins_revoice_preserves_held_keys_and_reset_silences_tails() {
    for kind in [Kind::Rift, Kind::Wave] {
        let (mut c, mut a) = pair(kind);
        let x = on(69, 402, 1, 1);
        run(&mut a, 8192, &[x]);
        for i in 1..=64 {
            c.load(Program::factory(kind, i).unwrap()).unwrap();
        }
        let p = c.snapshot();
        assert_eq!(p, Program::factory(kind, 64).unwrap());
        run(&mut a, 1030, &[]);
        assert_eq!(a.layer.length, 1);
        assert_eq!(a.layer.keys[0].id, 402);
        assert!(a.layer.keys[0].down);
        assert_eq!(a.fade, 0);
        let mut l = [1.; 1024];
        let mut r = l;
        a.process(96000., 120., true, &[], &mut l, &mut r);
        assert_eq!(l, [0.; 1024]);
        assert_eq!(r, [0.; 1024]);
        let bad = Program::factory(
            if kind == Kind::Rift {
                Kind::Wave
            } else {
                Kind::Rift
            },
            1,
        )
        .unwrap();
        assert!(c.load(bad).is_err());
        assert_eq!(c.snapshot(), p);
    }
}

#[test]
fn independent_programs_roundtrip_and_validate_all_public_controls() {
    for (kind, max) in [(Kind::Wave, wave::COUNT), (Kind::Rift, rift::COUNT)] {
        let mut p = Program::factory(kind, 1).unwrap();
        for id in 1..=max {
            let program = Program::factory(kind, id).unwrap();
            let bytes = serde_json::to_vec(&program).unwrap();
            assert!(bytes.len() < 524288);
            let mut back: Program = serde_json::from_slice(&bytes).unwrap();
            back.merge(kind, &program.values(kind));
            assert_eq!(back, program);
            assert_eq!(back.check(), Ok(kind));
        }
        let mut values = [0.; N];
        for i in 0..=20 {
            values.fill(i as f32 * 0.05);
            p.merge(kind, &values);
            assert_eq!(p.check(), Ok(kind));
        }
        let (c, mut a) = pair(kind);
        assert!(!c.param(9000, 0.1));
        assert!(!c.param(1, f32::NAN));
        let bad = [
            param(20, f64::INFINITY, 0),
            param(usize::MAX, 0.01, 0),
            on(145, 1, 19, 0),
        ];
        assert_eq!(run(&mut a, 250, &bad), vec![0.; 250]);
    }
}

#[test]
fn high_polyphony_is_bounded_and_notes_survive_simultaneous_control_edits() {
    for kind in [Kind::Rift, Kind::Wave] {
        let (mut c, mut a) = pair(kind);
        let worker = std::thread::spawn(move || {
            for i in 0..72 {
                c.load(Program::factory(kind, (i * 7) % 64 + 1).unwrap())
                    .unwrap();
                assert!(c.param(11, (i % 7) as f32 / 6.));
            }
            c
        });
        let keys: Vec<_> = (0..96)
            .map(|id| on(34 + id as u32 % 45, id, (id % 16) as u16, id as u32))
            .collect();
        run(&mut a, 201, &keys);
        for _ in 0..47 {
            run(&mut a, 129, &[]);
        }
        let c = worker.join().unwrap();
        run(&mut a, 400, &[]);
        assert_eq!(a.layer.length, POLY);
        assert_eq!(c.snapshot().check(), Ok(kind));
        let all: Vec<_> = (0..16)
            .map(|ch| param(MIDI + ch * MIDI_STRIDE + 5, 1., 0))
            .collect();
        run(&mut a, 176000, &all);
        assert_eq!(a.layer.length, 0);
    }
}

#[test]
fn midi_channel_commands_accept_zero_and_do_not_cut_other_channels() {
    let (_, mut a) = pair(Kind::Rift);
    let first = on(58, 1, 0, 0);
    run(
        &mut a,
        510,
        &[
            first,
            on(64, 2, 1, 150),
            param(MIDI, 0.2, 300),
            param(MIDI + 3, 1., 301),
            off(first, 400),
        ],
    );
    assert!(!a.layer.keys[0].off && !a.layer.keys[0].down);
    run(&mut a, 4, &[param(MIDI + 8, 0., 0)]);
    assert!(a.layer.keys[0].off);
    assert_eq!(a.channels[0].bend, 0.);
    run(&mut a, 4, &[param(MIDI + 6, 0., 0)]);
    assert_eq!(a.layer.length, 1);
    assert_eq!(a.layer.keys[0].channel, 1);
    assert!(a.layer.keys[0].down);
    run(&mut a, 4, &[param(MIDI + MIDI_STRIDE + 5, 0., 0)]);
    assert!(a.layer.keys[0].off);
}

#[test]
fn repeated_transport_starts_match_after_interrupted_automation() {
    for kind in [Kind::Rift, Kind::Wave] {
        let (c, mut a) = pair(kind);
        run(&mut a, 115, &[on(44, 23, 0, 0), param(FIRST, 0.06, 110)]);
        assert!(c.param(FIRST, 0.84));
        let take = |a: &mut Audio| {
            let mut l = vec![0.; 6144];
            let mut r = vec![0.; 6144];
            a.process(
                48000.,
                136.,
                true,
                &[on(50, 9, 1, 5), on(55, 10, 3, 571)],
                &mut l,
                &mut r,
            );
            l.extend(r);
            l
        };
        let first = take(&mut a);
        assert!(first.iter().any(|x| x.abs() > 1e-3));
        assert_eq!(first, take(&mut a));
    }
}

#[test]
fn the_fit_button_uses_recent_played_notes_including_pitch_bend() {
    let (c, mut a) = pair(Kind::Rift);
    assert!(c.profile().is_err());
    let k = on(69, 12, 1, 16);
    run(
        &mut a,
        6000,
        &[param(MIDI + MIDI_STRIDE, 0.625, 0), k, off(k, 4816)],
    );
    let profile = c.profile().unwrap();
    assert_eq!(profile.notes, 1);
    assert_eq!(profile.duration_ms, 100);
    assert!((profile.centre_hz - 452.893).abs() < 0.1);
    assert_eq!(c.activity()["phrase"], 1);
    assert_eq!(pair(Kind::Rift).0.activity()["phrase"], 0);
}

#[test]
fn comparing_on_the_track_preserves_state_automation_and_offline_audio() {
    for kind in [Kind::Wave, Kind::Rift] {
        let (mut c, mut a) = pair(kind);
        let (reference, mut b) = pair(kind);
        let events = [on(48, 1, 1, 9), on(55, 2, 2, 106)];
        assert_eq!(run(&mut a, 2400, &events), run(&mut b, 2400, &events));
        let proposal = Program::factory(kind, 18).unwrap();
        c.try_sound(&proposal).unwrap();
        let edits = [
            param(10, 0.12, 181),
            param(12, 0.64, 681),
            param(MIDI + MIDI_STRIDE, 0.6, 921),
        ];
        let x = run(&mut a, 4800, &edits);
        let y = run(&mut b, 4800, &edits);
        assert!(x.iter().zip(&y).any(|(x, y)| (x - y).abs() > 0.01));
        assert_eq!(c.snapshot(), reference.snapshot());
        assert_eq!(c.activity()["trying"], true);
        a.offline = true;
        let change = [param(10, 0.93, 130), off(events[0], 280), on(72, 3, 1, 500)];
        assert_eq!(run(&mut a, 4800, &change), run(&mut b, 4800, &change));
        assert_eq!(c.snapshot(), reference.snapshot());
        // An offline pass changes neither the last performance nor Fit.
        assert_eq!(c.activity()["phrase"], 0);
        assert_eq!(
            reference.activity()["phrase"],
            usize::from(kind == Kind::Rift)
        );
        assert_eq!(c.activity()["canRecall"], false);
        assert_eq!(reference.activity()["canRecall"], true);
        a.offline = false;
        assert_ne!(run(&mut a, 2400, &[]), run(&mut b, 2400, &[]));
        c.end_trial();
        run(&mut a, 1200, &[]);
        run(&mut b, 1200, &[]);
        assert_eq!(run(&mut a, 2400, &[]), run(&mut b, 2400, &[]));
        assert!(a.trial.is_none());
        assert_eq!(c.snapshot(), reference.snapshot());
        assert_eq!(c.activity()["trying"], false);
    }
}

#[test]
fn cancelling_or_committing_during_a_trial_releases_the_shadow_voice() {
    for kind in [Kind::Rift, Kind::Wave] {
        let (mut c, mut a) = pair(kind);
        for id in 1..=16 {
            let trial = Program::factory(kind, id).unwrap();
            c.try_sound(&trial).unwrap();
            if id % 3 == 0 {
                c.end_trial();
            }
            run(&mut a, 480, &[on(44, 23, 1, 2)]);
        }
        let accepted = Program::factory(kind, 14).unwrap();
        c.load(accepted.clone()).unwrap();
        run(&mut a, 4000, &[off(on(44, 23, 1, 0), 256)]);
        run(&mut a, 512, &[]);
        assert_eq!(c.snapshot(), accepted);
        assert!(a.trial.is_none());
        assert!(a.layer.keys[..a.layer.length].iter().all(|k| k.off));
    }
}

#[test]
fn editing_one_knob_does_not_send_other_automation_back_to_the_host() {
    for kind in [Kind::Rift, Kind::Wave] {
        let (mut c, mut a) = pair(kind);
        let before = c.snapshot();
        let mut next = before.clone();
        let mut values = before.values(kind);
        values[FIRST] = 0.22;
        next.merge(kind, &values);
        // The DAW writes two unrelated lanes after the editor has read
        // its snapshot. The user then moves, holds and releases one knob.
        run(
            &mut a,
            96,
            &[param(OUTPUT, 0.31, 7), param(FIRST + 1, 0.425, 61)],
        );
        assert_eq!(c.edit(&before, next.clone()).unwrap(), 1 << FIRST);
        assert_eq!(c.get(OUTPUT), 0.31);
        assert_eq!(c.get(FIRST + 1), 0.425);
        run(&mut a, 96, &[param(FIRST + 1, 0.316, 5)]);
        assert_eq!(c.edit(&next, next.clone()).unwrap(), 0);
        assert_eq!(c.get(FIRST + 1), 0.316);
        assert_eq!(c.get(OUTPUT), 0.31);
        let mut tuning = next.clone();
        tuning.edo = 31;
        assert_eq!(c.edit(&next, tuning).unwrap(), 0);
        assert_eq!(c.get(FIRST + 1), 0.316);
        assert_eq!(c.snapshot().edo, 31);
        let recalled = Program::factory(kind, 2).unwrap();
        c.load(recalled.clone()).unwrap();
        assert!(c.edit(&next, before).is_err());
        assert_eq!(c.snapshot(), recalled);
    }
}

#[test]
fn the_rift_surface_monitors_its_own_note_without_writing_state_or_the_phrase() {
    let (mut c, mut a) = pair(Kind::Rift);
    let sound = c.snapshot();
    c.pad(Some([22., 44.]), Some(64), 0.85).unwrap();
    let part = on(53, 42, 2, 64);
    assert!(run(&mut a, 1024, &[part]).iter().any(|x| x.abs() > 1e-3));
    c.pad(Some([19., 77.]), None, 0.).unwrap();
    run(&mut a, 128, &[]);
    for key in &a.layer.keys[..a.layer.length] {
        let Voice::Rift(v) = &key.voice else { panic!() };
        assert_eq!(
            v.finger,
            if key.channel == MONITOR {
                Some([19., 77.])
            } else {
                None
            }
        );
    }
    assert!(c.pad(Some([101., 50.]), None, 0.).is_err());
    c.pad(None, Some(64), 0.).unwrap();
    run(&mut a, 512, &[]);
    assert_eq!(c.shared.phrase.count(), 0);
    run(&mut a, 2000, &[off(part, 0)]);
    assert_eq!(c.shared.phrase.count(), 1);
    let alternative = crate::rift::preset(22).unwrap().patch;
    c.replay(55, alternative).unwrap();
    run(&mut a, 250, &[]);
    assert!(
        a.layer.keys[..a.layer.length]
            .iter()
            .any(|k| k.channel == MONITOR && k.preview == Some(alternative))
    );
    assert_eq!(c.snapshot(), sound);
    a.offline = true;
    c.pad(Some([77., 5.]), Some(53), 0.96).unwrap();
    let mut left = [0.; 2048];
    let mut right = left;
    a.process(48000., 120., true, &[], &mut left, &mut right);
    assert_eq!(left, [0.; 2048]);
    assert_eq!(right, [0.; 2048]);
    let (mut wave, _) = pair(Kind::Wave);
    assert!(wave.pad(Some([66., 9.]), Some(51), 0.8).is_err());
}

#[test]
fn pressure_and_slide_move_one_timbre_without_rewriting_the_other_note_or_the_scene() {
    let (control, mut played) = pair(Kind::Rift);
    let (_ref, mut plain) = pair(Kind::Rift);
    let before = control.snapshot();
    let first = on(47, 42, 0, 0);
    let second = on(59, 43, 0, 0);
    let push = Event {
        kind: 3,
        value: 0.75,
        offset: 211,
        ..first
    };
    let brighten = Event {
        kind: 7,
        value: 0.95,
        offset: 123,
        ..first
    };
    let dry = run(&mut plain, 3500, &[first, second]);
    let wet = run(&mut played, 3500, &[first, second, brighten, push]);
    assert_eq!(dry[..123], wet[..123]);
    assert_ne!(dry, wet);
    assert_eq!(plain.layer.keys[1].last, played.layer.keys[1].last);
    let traces: Vec<[f32; 5]> =
        serde_json::from_value(control.activity()["cursors"].clone()).unwrap();
    assert!((traces[0][3] - 0.75).abs() < 0.0001);
    assert!((traces[0][4] - 0.9).abs() < 0.0001);
    assert_eq!(traces[1][3..], [0.; 2]);
    for (a, b) in plain.layer.keys[..2].iter().zip(&played.layer.keys[..2]) {
        assert_eq!(a.step, b.step);
    }
    run(
        &mut played,
        300,
        &[Event {
            value: 0.,
            offset: 0,
            ..brighten
        }],
    );
    assert_eq!(control.activity()["cursors"][0][4], -1.);
    assert_eq!(before, control.snapshot());
}

#[test]
fn editor_tracks_each_held_note_and_its_actual_fade() {
    let (c, mut a) = pair(Kind::Rift);
    let loud = on(48, 41, 1, 0);
    let soft = Event {
        value: 0.18,
        ..on(60, 42, 1, 1200)
    };
    run(&mut a, 2400, &[loud, soft]);
    let read = || serde_json::from_value::<Vec<[f32; 5]>>(c.activity()["cursors"].clone()).unwrap();
    let first = read();
    assert_eq!(first.len(), 2);
    assert_ne!(first[0][0], first[1][0]);
    assert!(first[0][1] > first[1][1] && first[0][2] > first[1][2]);
    run(&mut a, 3500, &[off(loud, 0)]);
    let after = read();
    assert_eq!(after.len(), 2);
    assert!(after[0][1] > first[0][1] && after[0][2] < first[0][2]);
    assert_eq!(after[1][2], first[1][2]);
    a.process(48000., 126., true, &[], &mut [], &mut []);
    assert!(read().is_empty());
}

#[test]
fn examples_follow_audio_time_and_never_enter_a_bounce_or_the_phrase_analysis() {
    fn listen(block: usize, which: Pattern, kind: Kind) -> Vec<f32> {
        let (mut c, mut a) = pair(kind);
        let mut p = c.snapshot();
        p.edo = 24;
        c.load(p).unwrap();
        let before = c.snapshot();
        c.pattern(Some(which), 47).unwrap();
        let mut played = Vec::new();
        const N: usize = 135_000;
        for at in (0..N).step_by(block) {
            played.extend(run(&mut a, block.min(N - at), &[]));
            if at == 0 {
                assert_eq!(c.activity()["playing"], true);
            }
        }
        assert_eq!(c.activity()["playing"], false);
        assert!(
            played
                .chunks(32_000)
                .take(4)
                .all(|part| part.iter().any(|x| x.abs() > 0.01))
        );
        assert_eq!(c.activity()["phrase"], 0);
        assert_eq!(c.snapshot(), before);
        // No release reflections from the private audition may leak into
        // a DAW export even if the host doesn't issue a transport reset.
        a.offline = true;
        c.pattern(Some(which), 49).unwrap();
        assert_eq!(run(&mut a, 4100, &[]), vec![0.; 4100]);
        a.offline = false;
        assert_eq!(run(&mut a, 1200, &[]), vec![0.; 1200]);
        c.pattern(Some(which), 50).unwrap();
        run(&mut a, 6200, &[]);
        a.offline = true;
        assert_eq!(run(&mut a, 500, &[]), vec![0.; 500]);
        assert_eq!(c.activity()["playing"], false);
        a.offline = false;
        c.pattern(Some(which), 50).unwrap();
        let note = on(73, 98, 1, 3200);
        run(&mut a, 5500, &[note]);
        assert_eq!(c.activity()["playing"], false);
        assert!(
            a.layer.keys[..a.layer.length]
                .iter()
                .all(|k| k.channel != MONITOR || k.off)
        );
        run(&mut a, 900, &[off(note, 400)]);
        // Both editors can replay recent keys. Only Rift analyses them for Fit.
        assert_eq!(c.activity()["canRecall"], true);
        let expected = usize::from(kind == Kind::Rift);
        assert_eq!(c.activity()["phrase"], expected);
        c.monitor(61, SINGLE_ID as u16, 0.8, 0.).unwrap();
        run(&mut a, 6000, &[]);
        c.monitor(61, SINGLE_ID as u16, 0., 0.).unwrap();
        run(&mut a, 128, &[]);
        assert_eq!(c.activity()["phrase"], expected);
        played
    }
    for kind in [Kind::Rift, Kind::Wave] {
        for which in [Pattern::Riff, Pattern::Chords, Pattern::Burst] {
            assert_eq!(listen(117, which, kind), listen(1024, which, kind));
        }
    }
}

#[test]
fn charge_cannot_cross_between_auditions_and_the_playing_part() {
    let (mut c, mut a) = pair(Kind::Rift);
    c.monitor(60, 0, 0.8, 0.).unwrap();
    run(&mut a, 6000, &[]);
    c.monitor(62, 1, 0.8, 0.).unwrap();
    run(&mut a, 10, &[on(69, 1, 1, 0)]);
    let heat = |a: &Audio, ch: usize, id: i32| {
        let k = a.layer.keys[..a.layer.length]
            .iter()
            .find(|k| k.channel == ch && k.id == id)
            .unwrap();
        let Voice::Rift(v) = &k.voice else {
            unreachable!()
        };
        v.charge
    };
    assert!(heat(&a, MONITOR, 1) > 0.26);
    assert_eq!(heat(&a, 1, 1), 0.);
    assert!(c.activity()["charge"].as_f64().unwrap() > 0.26);
    run(&mut a, 6000, &[on(68, 2, 1, 5999)]);
    assert!(heat(&a, 1, 2) > 0.26);
    c.pattern(Some(Pattern::Burst), 58).unwrap();
    run(&mut a, 128, &[]);
    assert_eq!(heat(&a, MONITOR, pattern::BASE), 0.);
    assert!(heat(&a, 1, 2) > 0.26);
    a.process(48000., 120., true, &[], &mut [0.; 32], &mut [0.; 32]);
    assert_eq!(c.activity()["charge"], 0.);
}

#[test]
fn track_input_takes_pitch_once_and_private_auditions_still_follow_the_keyboard() {
    for kind in [Kind::Rift, Kind::Wave] {
        let (mut c, mut a) = pair(kind);
        c.follow_track();
        let mut p = c.snapshot();
        p.edo = 24;
        p.bend = 3;
        p.reference_hz = 432.;
        p.transpose = -24;
        c.load(p.clone()).unwrap();
        c.monitor(71, 0, 0.87, 0.).unwrap();
        // The host encodes +50 and -150 cents with the negotiated fixed range.
        run(
            &mut a,
            128,
            &[
                param(MIDI, 0.5 + 50. / 4800., 0),
                param(MIDI + MIDI_STRIDE, 0.5 - 150. / 4800., 0),
                on(69, 1, 0, 0),
                on(72, 2, 1, 0),
            ],
        );
        let check = |layer: &Layer| {
            assert_eq!(layer.length, 3);
            let hz = |ch| {
                layer.keys[..3]
                    .iter()
                    .find(|k| k.channel == ch)
                    .unwrap()
                    .step
                    * 48000.
            };
            assert!((hz(MONITOR) - 216. * (1_f64 / 12.).exp2()).abs() < 0.0001);
            assert!((hz(0) - 440. * (0.5_f64 / 12.).exp2()).abs() < 0.0001);
            assert!((hz(1) - 440. * (1.5_f64 / 12.).exp2()).abs() < 0.0001);
        };
        check(&a.layer);
        let saved = c.snapshot();
        c.try_sound(&Program::factory(kind, 3).unwrap()).unwrap();
        run(&mut a, 128, &[]);
        check(a.trial.as_ref().unwrap());
        assert_eq!(saved, c.snapshot());
        let (mut free, mut da) = pair(kind);
        free.load(saved).unwrap();
        run(&mut da, 128, &[on(69, 1, 0, 0)]);
        assert!((da.layer.keys[0].step * 48000. - 216.).abs() < 1e-6);
    }
}

#[test]
fn keyboard_shift_follows_the_actual_scale_and_preserves_a_portable_sound() {
    for kind in [Kind::Rift, Kind::Wave] {
        let (mut c, mut a) = pair(kind);
        let mut p = c.snapshot();
        // A state from before keyboard transposition.
        let mut legacy = serde_json::to_value(&p).unwrap();
        legacy.as_object_mut().unwrap().remove("transpose");
        assert_eq!(
            Program::decode(&serde_json::to_vec(&legacy).unwrap()).unwrap(),
            p
        );
        p.edo = 24;
        p.transpose = -48;
        let preset = Program::factory(kind, 2).unwrap();
        let same_tuning = p.with_sound(&preset).unwrap();
        assert_eq!(same_tuning.transpose, -48);
        assert_eq!(
            Program::decode(&same_tuning.sound_bytes().unwrap())
                .unwrap()
                .transpose,
            0
        );
        c.load(p.clone()).unwrap();
        run(&mut a, 512, &[on(39, 3, 0, 0), on(69, 4, 0, 0)]);
        let measured = |i: usize, a: &Audio| a.layer.keys[i].step * 48000.;
        assert!((measured(0, &a) - 46.2493028389543).abs() < 1e-6);
        assert!((measured(1, &a) - 110.).abs() < 1e-6);
        p.transpose = 4 * p.edo + 1;
        assert!(c.load(p.clone()).is_err());
        p.edo = 7;
        p.temperament = Some(crate::temperament::Temperament::Just);
        p.transpose = 2;
        c.load(p.clone()).unwrap();
        run(&mut a, 128, &[]);
        assert!((measured(1, &a) - 550.).abs() < 1e-6);
        for song in [Pattern::Chords, Pattern::Riff, Pattern::Burst] {
            let grid = p.grid();
            let clip = song.clip(grid, 2, p.transpose, 120., 48000.);
            for (hit, e) in song
                .hits(grid, 2, 120.)
                .zip(clip.events().iter().filter(|e| e.kind == 1))
            {
                let actual = grid.cents(e.key as i32 - 69 + p.transpose) + e.tuning;
                assert!((actual - grid.cents(hit.step)).abs() < 1e-6);
            }
        }
    }
}

#[test]
fn recent_notes_keep_the_performed_pitch_touch_and_timing_in_both_editors() {
    for kind in [Kind::Rift, Kind::Wave] {
        let (mut c, mut a) = pair(kind);
        c.follow_track();
        assert!(c.recall().is_err());
        let mut preset = c.snapshot();
        preset.edo = 24;
        preset.reference_hz = 428.;
        preset.transpose = -48;
        c.load(preset).unwrap();
        let k1 = on(69, 4, 0, 120);
        let k2 = Event {
            tuning: -25.5,
            ..on(72, 8, 1, 1320)
        };
        let events = [
            param(MIDI, 0.5 + 50. / 4800., 0),
            k1,
            k2,
            param(MIDI, 0.5 - 50. / 4800., 2400),
            param(MIDI + 1, 0.752, 2410),
            param(MIDI + 2, 0., 2430),
            off(k2, 6120),
            off(k1, 7320),
        ];
        run(&mut a, 8500, &events);
        assert_eq!(c.activity()["canRecall"], true);
        let phrase = c.activity()["phrase"].clone();
        assert_eq!(phrase, if kind == Kind::Rift { 2 } else { 0 });
        let before = c.snapshot();
        c.recall().unwrap();
        run(&mut a, 480, &[]);
        let note = |a: &Audio, i: i32| {
            a.layer.keys[..a.layer.length]
                .iter()
                .find(|k| k.down && k.channel == MONITOR && k.id == recall::BASE + i)
                .copied()
        };
        let cents = |k: Key| 1200. * (k.step * 48000. / 440.).log2();
        assert!((cents(note(&a, 0).unwrap()) - 50.).abs() < 0.005);
        assert!(note(&a, 1).is_none());
        let heard = run(&mut a, 3600, &[]);
        assert!(heard.iter().any(|x| x.abs() > 0.002));
        let mut first = note(&a, 0).unwrap();
        let touch = first.params.frame();
        assert!((touch[0] - 0.752).abs() < 0.001 && touch[1] < -0.999);
        assert!((cents(first) + 50.).abs() < 0.005);
        let second = note(&a, 1).unwrap();
        assert!((cents(second) - 274.5).abs() < 0.005);
        assert_eq!(first.age - second.age, 1200);
        run(&mut a, 2000, &[]);
        assert!(note(&a, 0).is_some());
        assert!(note(&a, 1).is_none());
        run(&mut a, 1500, &[]);
        assert_eq!(c.activity()["playing"], false);
        assert_eq!(c.activity()["phrase"], phrase);
        assert_eq!(before, c.snapshot());
        c.recall().unwrap();
        run(&mut a, 900, &[on(67, 25, 3, 322)]);
        assert_eq!(c.activity()["playing"], false);
        assert!(note(&a, 0).is_none());
        a.offline = true;
        c.recall().unwrap();
        let mut l = vec![0.; 9000];
        let mut r = l.clone();
        a.process(48000., 120., true, &[], &mut l, &mut r);
        assert!(l.iter().chain(&r).all(|x| *x == 0.));
        assert_eq!(c.activity()["phrase"], phrase);
        assert!(pair(kind).0.recall().is_err());
    }
}
