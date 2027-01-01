mod dialogs;
mod routing;
mod studio;
mod voicing;
use super::*;
use crate::{temperament::Temperament, tuning};
type Event = (usize, u8, u8, u8);

fn note(id: u32, step: i32, start: u32, duration: u32) -> Note {
    Note {
        id,
        step,
        start,
        duration,
        velocity: 100,
        fine: 0.,
        bend: vec![],
        modulation: Default::default(),
    }
}
fn project(notes: Vec<Note>) -> Project {
    let mut p = Project::blank();
    p.edo = 24;
    p.loop_on = false;
    p.next_note = notes.len() as u32 + 1;
    p.tracks[0].notes = notes;
    p.validate().unwrap();
    p
}
fn block(
    e: &mut Engine,
    ppq: f64,
    n: usize,
    playing: bool,
    bpm: f64,
    input: &[Input],
) -> Vec<Event> {
    let mut msgs = Vec::new();
    let mut left = vec![0.; n];
    let mut right = left.clone();
    e.process(
        Clock {
            rate: 48000.,
            bpm,
            ppq,
            playing: playing as i32,
            reset: 0,
            tone: 0,
            bypass: 0,
            offline: 0,
        },
        &mut left,
        &mut right,
        input,
        &mut |i, status, x, y, _| msgs.push((i as usize, status, x, y)),
    );
    assert!(msgs.iter().all(|m| m.0 < n && m.2 < 128 && m.3 < 128));
    msgs
}
fn input(offset: i32, key: i32, velocity: i32) -> Input {
    Input {
        offset,
        key,
        id: key,
        velocity,
    }
}
fn messages(events: &[Event], kind: u8) -> Vec<(usize, u8, u8)> {
    events
        .iter()
        .filter(|m| m.1 & 240 == kind)
        .map(|m| (m.0, m.1 & 15, m.2))
        .collect()
}
#[test]
fn every_row_of_every_edo_and_named_temperament() {
    let equal = (2..=600).map(|n| Grid::new(n, None).unwrap());
    let unequal = [
        Temperament::Slendro,
        Temperament::Pelog,
        Temperament::Meantone,
        Temperament::Pythagorean,
        Temperament::Just,
    ]
    .map(|t| Grid::new(t.rows(), Some(t)).unwrap());
    for grid in equal.chain(unequal) {
        for s in -5 * grid.rows..=4 * grid.rows {
            let pitch = midi(grid, 440., s, 0.);
            let (k, clip) = key(pitch, &[], 2);
            assert!(!clip);
            let cents =
                (f64::from(k) - 69. + 2. * (f64::from(wheel(pitch, k, 2)) - 8192.) / 8192.) * 100.;
            assert!((cents - grid.cents(s)).abs() <= 0.01221);
        }
    }
    assert!(tuning::POPULAR.contains(&159))
}
#[test]
fn offsets_wheel_before_on_and_off_before_retuning() {
    let p = project(vec![note(1, 1, 1, 2), note(2, 0, 3, 7)]);
    let (_, mut e) = pair(p, Options::default());
    let m = block(&mut e, 0., 300, true, 120., &[]);
    assert_eq!(
        m,
        [
            (25, 224, 0, 48),
            (25, 144, 70, 100),
            (75, 128, 70, 0),
            (75, 224, 0, 64),
            (75, 144, 69, 100),
            (250, 128, 69, 0)
        ]
    );
}
#[test]
fn continuous_host_loop_and_chase_at_arbitrary_buffers() {
    let mut p = project(vec![note(1, 1, 0, 100), note(2, 0, 180, 120)]);
    p.loop_on = true;
    p.loop_start = 60;
    p.loop_end = 240;
    let (_, mut e) = pair(p, Options::default());
    let mut events = vec![];
    let mut frame = 0;
    for n in [19, 491, 1, 177, 500, 2377, 385, 333, 1717, 3000, 1192, 1400] {
        let m = block(&mut e, frame as f64 / 24000., n, true, 120., &[]);
        events.extend(m.into_iter().map(|(i, a, b, c)| (i + frame, a, b, c)));
        frame += n
    }
    assert_eq!(
        messages(&events, 144),
        [
            (0, 0, 70),
            (4500, 0, 69),
            (6000, 0, 70),
            (9000, 0, 69),
            (10500, 0, 70)
        ]
    );
    assert_eq!(
        messages(&events, 128),
        [
            (2500, 0, 70),
            (6000, 0, 69),
            (7000, 0, 70),
            (10500, 0, 69),
            (11500, 0, 70)
        ]
    );
    let jump = block(&mut e, 0.2, 80, true, 120., &[]);
    assert_eq!(messages(&jump, 144), [(0, 0, 69)]);
    let stop = block(&mut e, 0., 128, false, 120., &[]);
    assert_eq!(messages(&stop, 128), [(0, 0, 69)]);
}
#[test]
fn host_tempo_change_and_bar_offset() {
    let p = project(vec![note(1, 0, 2, 6)]);
    let (_, mut e) = pair(
        p,
        Options {
            bar: 2,
            ..Default::default()
        },
    );
    let a = block(&mut e, 4. - 1. / 960., 100, true, 120., &[]);
    let b = block(&mut e, 4. + 3. / 960., 300, true, 60., &[]);
    assert_eq!(messages(&a, 144), [(75, 0, 69)]);
    assert_eq!(messages(&b, 128), [(250, 0, 69)]);
    assert!(messages(&b, 144).is_empty());
}
#[test]
fn gate_and_live_input_dont_double_trigger_the_roll() {
    let p = project(vec![note(1, 3, 0, 400)]);
    for run in [Run::Gate, Run::Keys] {
        let (_, mut e) = pair(
            p.clone(),
            Options {
                run,
                ..Default::default()
            },
        );
        let m = block(
            &mut e,
            6.,
            512,
            true,
            128.,
            &[input(9, 69, 97), input(507, 69, 0)],
        );
        let k = if run == Run::Gate { 71 } else { 69 };
        assert_eq!(messages(&m, 144), [(9, 0, k)]);
        assert_eq!(messages(&m, 128), [(507, 0, k)]);
    }
}
#[test]
fn independent_bends_for_chords_and_shared_channels() {
    let mut p = project(vec![note(1, 0, 0, 960), note(2, 1, 0, 480)]);
    let (a, mut e) = pair(p.clone(), Options::default());
    let m = block(&mut e, 0., 128, true, 120., &[]);
    assert_eq!(messages(&m, 128), [(0, 0, 69)]);
    assert_eq!(a.status.steals.load(Relaxed), 1);
    let mut t = Track::new(2, "Второй".into(), 2);
    t.notes.push(p.tracks[0].notes.pop().unwrap());
    p.tracks.push(t);
    p.next_track = 3;
    for routing in [Routing::Voices, Routing::Tracks] {
        let (a, mut e) = pair(
            p.clone(),
            Options {
                routing,
                first: 2,
                ..Default::default()
            },
        );
        let m = block(&mut e, 0., 13000, true, 120., &[]);
        assert_eq!(messages(&m, 144), [(0, 1, 69), (0, 2, 70)]);
        assert_eq!(messages(&m, 128), [(12000, 2, 70)]);
        assert_eq!(a.status.steals.load(Relaxed), 0);
    }
}
#[test]
fn slide_uses_key_with_headroom_and_marks_impossible_curves() {
    let mut p = project(vec![note(1, 1, 0, 960)]);
    p.tracks[0].notes[0].bend = vec![Bend {
        at: 0.5,
        cents: 350.,
    }];
    let (a, mut e) = pair(p.clone(), Options::default());
    assert_eq!(a.clipped, 0);
    let m = block(&mut e, 0., 13000, true, 120., &[]);
    assert_eq!(messages(&m, 144), [(0, 0, 71)]);
    let values: Vec<_> = m
        .iter()
        .filter(|m| m.1 == 224)
        .map(|m| u16::from(m.2) + 128 * u16::from(m.3))
        .collect();
    assert!(values.windows(2).all(|a| a[0] < a[1]));
    assert_eq!(values.first(), Some(&2048));
    assert_eq!(values.last(), Some(&16383));
    p.tracks[0].notes[0].bend[0].cents = 405.;
    assert_eq!(pair(p, Options::default()).0.clipped, 1);
}
#[test]
fn edit_storm_panic_seek_and_bypass_do_not_leave_notes() {
    let mut p = project(vec![note(1, 0, 0, 1200)]);
    let (mut a, mut e) = pair(p.clone(), Options::default());
    a.command(Command::Start(0)).unwrap();
    let old = block(&mut e, 0., 256, false, 120., &[]);
    assert_eq!(messages(&old, 144), [(0, 0, 69)]);
    for i in 1..=1000 {
        p.tracks[0].notes[0].step = i % 11;
        a.publish(&p, Options::default());
    }
    let m = block(&mut e, 0., 256, false, 120., &[]);
    assert_eq!(messages(&m, 128), [(0, 0, 69)]);
    assert_eq!(messages(&m, 144), [(0, 0, 74)]);
    a.status.panic.store(true, Release);
    let m = block(&mut e, 0., 256, false, 120., &[]);
    assert_eq!(messages(&m, 128), [(0, 0, 74)]);
    let again = block(&mut e, 0., 256, true, 120., &[]);
    assert_eq!(messages(&again, 144), [(0, 0, 74)]);
    a.command(Command::Seek(987)).unwrap();
    assert_eq!(a.position(), 987);
    let mut events = vec![];
    e.process(
        Clock {
            rate: 48000.,
            bpm: 120.,
            ppq: 0.,
            playing: 1,
            reset: 0,
            tone: 1,
            bypass: 1,
            offline: 0,
        },
        &mut [0.; 512],
        &mut [0.; 512],
        &[],
        &mut |i, s, a, b, _| events.push((i as usize, s, a, b)),
    );
    assert_eq!(messages(&events, 128), [(0, 0, 74)]);
    assert!(messages(&events, 144).is_empty());
    assert_eq!(a.position(), e.time as u32);
    assert_ne!(a.position(), 987);
    // A failed post provokes panic. Do not retain the rejected position
    // or an earlier request discarded when the host resumes.
    let space = a.send.slots() as u32;
    for at in 1..=space {
        a.command(Command::Seek(at)).unwrap();
    }
    assert!(a.command(Command::Seek(1000)).is_err());
    assert_eq!(a.position(), space);
    block(&mut e, 0., 64, false, 120., &[]);
    assert_eq!(a.position(), 0);
    a.command(Command::Seek(480)).unwrap();
    block(&mut e, 0., 64, false, 120., &[]);
    assert_eq!(a.position(), 480);
}

#[test]
fn preview_moves_like_the_score_even_while_the_host_is_stopped() {
    let mut n = note(1, 1, 0, 480);
    n.bend = vec![
        Bend {
            at: 0.,
            cents: -50.,
        },
        Bend {
            at: 1.,
            cents: 100.,
        },
    ];
    n.modulation = serde_json::from_value(serde_json::json!({
        "slide":[{"at":1.0,"value":28.0}],
        "pressure":[{"at":0.5,"value":94.0}]
    }))
    .unwrap();
    let p = project(vec![n.clone()]);
    let (_, mut playback) = pair(p.clone(), Options::default());
    let expected = block(&mut playback, 0., 12500, true, 120., &[]);
    let (mut editor, mut e) = pair(p.clone(), Options::default());
    let gesture = || crate::synth::Audition {
        step: 1,
        fine: None,
        velocity: Some(100),
        seconds: Some(0.25),
        bend: n.bend.clone(),
        modulation: n.modulation.clone(),
    };
    editor.tap(p.grid(), 440., gesture(), 0, 1, 0.).unwrap();
    let actual = block(&mut e, 0., 12500, false, 120., &[]);
    assert_eq!(messages(&actual, 0x90), [(0, 0, 70)]);
    assert!(messages(&actual, 0xe0).len() > 200);
    assert_eq!(expected, actual);
    for _ in 0..4 {
        for _ in 0..PREVIEWS {
            editor.tap(p.grid(), 440., gesture(), 0, 1, 0.).unwrap();
        }
        assert!(editor.tap(p.grid(), 440., gesture(), 0, 1, 0.).is_err());
        editor.status.panic.store(true, Release);
        let all = block(&mut e, 0., 64, false, 120., &[]);
        assert!(all.contains(&(0, 0xb0, 120, 0)));
        assert!(messages(&all, 0x90).is_empty());
    }
}

#[test]
fn test_meter_reports_only_the_last_request_and_never_touches_host_state() {
    let (mut c, mut audio) = super::super::Control::create().unwrap();
    let before = c.encode().unwrap();
    let rev = c.desk.doc.revision;
    let play = |step| {
        serde_json::json!({"method":"vstTest","args":{
            "revision":rev,"track":1,"step":step,"measure":true
        }})
    };
    let poll = serde_json::json!({"method":"poll","args":{"revision":rev,"view":{"track":1}}});
    let run = |e: &mut Engine, blocks, exclusive| {
        let mut left = [0.; 257];
        let mut right = [0.; 257];
        for _ in 0..blocks {
            e.process(
                Clock {
                    rate: 48000.,
                    bpm: 180.,
                    ppq: 0.,
                    playing: 0,
                    reset: 0,
                    tone: 1,
                    bypass: 0,
                    offline: 0,
                },
                &mut left,
                &mut right,
                &[],
                &mut |_, _, _, _, _| {},
            );
            e.measure(&left, &right, 48000., exclusive);
        }
    };
    let first = c.request(&play(-24)).unwrap();
    run(&mut audio.engine, 50, true);
    assert!(c.request(&poll).unwrap().get("tuning_test").is_none());
    let next = c.request(&play(0)).unwrap();
    assert_ne!(first["ticket"], next["ticket"]);
    run(&mut audio.engine, 130, true);
    assert!(c.request(&poll).unwrap().get("tuning_test").is_none());
    run(&mut audio.engine, 100, true);
    let observed = c.request(&poll).unwrap()["tuning_test"].clone();
    assert_eq!(observed["ticket"], next["ticket"]);
    assert_eq!(observed["state"], "measured");
    for key in ["from", "to"] {
        let cents = 1200. * (observed[key].as_f64().unwrap() / next[key].as_f64().unwrap()).log2();
        assert!(cents.abs() < 0.05);
    }
    assert!(c.request(&poll).unwrap().get("tuning_test").is_none());
    c.request(&play(0)).unwrap();
    run(&mut audio.engine, 225, false);
    assert_eq!(c.request(&poll).unwrap()["tuning_test"]["state"], "busy");
    c.request(&play(0)).unwrap();
    run(&mut audio.engine, 30, true);
    c.request(&serde_json::json!({"method":"vstPanic"}))
        .unwrap();
    run(&mut audio.engine, 250, true);
    assert_eq!(
        c.request(&poll).unwrap()["tuning_test"]["state"],
        "cancelled"
    );
    assert_eq!(c.encode().unwrap(), before);
    assert_eq!(c.changed, 0);
    assert_eq!(c.editor.in_flight, 0);
}

#[test]
fn tuning_test_follows_the_audio_clock_and_panic_can_cancel_both_notes() {
    let p = project(vec![]);
    let (mut ed, mut e) = pair(p.clone(), Options::default());
    assert!(ed.test_tuning(&p, i32::MAX, 0, true).is_err());
    assert!(ed.test_tuning(&p, -121, 0, true).is_err());
    ed.test_tuning(&p, 0, 0, false).unwrap();
    let heard = block(&mut e, 0., 56000, false, 40., &[]);
    let ons = messages(&heard, 0x90);
    let offs = messages(&heard, 0x80);
    assert_eq!(ons.len(), 2);
    assert_eq!(offs.len(), 2);
    assert_eq!((ons[0].0, offs[0].0), (0, 17280));
    assert_eq!((ons[1].0, offs[1].0), (21600, 55200));
    for (i, (frame, ch, k)) in ons.into_iter().enumerate() {
        assert_eq!((offs[i].1, offs[i].2), (ch, k));
        let (_, _, lsb, msb) = *heard
            .iter()
            .find(|m| m.0 == frame && m.1 == 0xe0 + ch)
            .unwrap();
        let pitch = f64::from(k) + (f64::from(msb) * 128. + f64::from(lsb) - 8192.) / 4096.;
        assert_eq!(pitch, 69. + i as f64 / 2.);
    }

    for delay in [0, 5000, 18000] {
        ed.test_tuning(&p, 0, 0, true).unwrap();
        if delay != 0 {
            assert_eq!(
                messages(&block(&mut e, 0., delay, false, 144., &[]), 0x90).len(),
                1
            );
        }
        ed.status.panic.store(true, Release);
        let silent = block(&mut e, 0., 60000, false, 144., &[]);
        assert!(messages(&silent, 0x90).is_empty());
        assert!(e.scale.is_none());
    }
}

#[test]
fn five_notes_go_to_the_selected_synth_with_sample_accurate_bends() {
    let mut p = project(vec![]);
    let mut second = p.tracks[0].clone();
    second.id = 2;
    p.tracks.push(second);
    p.next_track = 3;
    p.validate().unwrap();
    let (preview, ticks) = crate::desktop::scale::preview(
        &p,
        &serde_json::json!({"track":2,"scale":[0,7,10,14,20],"tonic":0}),
    )
    .unwrap();
    let (mut ed, mut e) = pair(
        p,
        Options {
            routing: Routing::Tracks,
            first: 3,
            ..Default::default()
        },
    );
    ed.scale(&preview, ticks, 1).unwrap();
    // Blocks deliberately straddle every onset and the host tempo differs.
    let mut events = Vec::new();
    for i in 0..250 {
        events.extend(
            block(&mut e, 0., 257, false, 143., &[])
                .into_iter()
                .map(|(f, s, a, b)| (f + 257 * i, s, a, b)),
        );
    }
    let ons = messages(&events, 0x90);
    let offs = messages(&events, 0x80);
    assert_eq!(ons.len(), 6);
    assert_eq!(offs.len(), 6);
    for (i, cents) in [0., 350., 500., 700., 1000., 1200.].into_iter().enumerate() {
        let (frame, ch, k) = ons[i];
        assert_eq!((frame, ch), (i * 10250, 3));
        assert_eq!(offs[i], (frame + 9225, ch, k));
        let (_, _, lsb, msb) = *events.iter().find(|m| m.0 == frame && m.1 == 0xe3).unwrap();
        let bend = (f64::from(msb) * 128. + f64::from(lsb) - 8192.) / 8192.;
        let actual = (f64::from(k) - 69. + 2. * bend) * 100.;
        assert!((actual - cents).abs() < 0.013);
    }
    assert!(e.scale.is_none());
    assert!(!e.running());
}

#[test]
fn scala_audition_keeps_the_file_intervals_above_an_unequal_root() {
    let mut p = project(vec![]);
    p.edo = 12;
    p.temperament = Some(Temperament::Meantone);
    p.reference_hz = 432.;
    p.validate().unwrap();
    let request = serde_json::json!({
        "track":1, "tonic":9, "scale":[0,3,7],
        "scl":"Intervals\n3\n7/6\n701.125\n2/1\n"
    });
    let (preview, ticks) = crate::desktop::scale::preview(&p, &request).unwrap();
    let root = 1200. * (432_f64 / 440.).log2() + p.cents(-3);
    let (mut ed, mut e) = pair(p, Options::default());
    ed.scale(&preview, ticks, 0).unwrap();
    let events = block(&mut e, 0., 43000, false, 85., &[]);
    let ons = messages(&events, 0x90);
    assert_eq!(ons.len(), 4);
    assert_eq!(messages(&events, 0x80).len(), 4);
    let targets = [0., 1200. * (7_f64 / 6.).log2(), 701.125, 1200.];
    for ((frame, channel, key), interval) in ons.into_iter().zip(targets) {
        let (_, _, lsb, msb) = *events
            .iter()
            .find(|m| m.0 == frame && m.1 == 0xe0 | channel)
            .unwrap();
        let bend = (f64::from(msb) * 128. + f64::from(lsb) - 8192.) / 8192.;
        let actual = (f64::from(key) - 69. + 2. * bend) * 100.;
        assert!((actual - root - interval).abs() < 0.013);
    }
}

#[test]
fn scale_replacement_stop_and_panic_cancel_scheduled_notes() {
    let p = project(vec![]);
    let (preview, ticks) = crate::desktop::scale::preview(
        &p,
        &serde_json::json!({"track":1,"scale":[],"tonic":0,"edo":600}),
    )
    .unwrap();
    let (mut ed, mut e) = pair(p, Options::default());
    for _ in 0..4 {
        for _ in 0..PREVIEWS {
            ed.scale(&preview, ticks, 0).unwrap();
        }
        assert!(ed.scale(&preview, ticks, 0).is_err());
        let bursts = block(&mut e, 0., 5000, false, 96., &[]);
        assert_eq!(messages(&bursts, 0x90).len(), 2);
        ed.command(Command::Off(SCALE_TOKEN)).unwrap();
        let stop = block(&mut e, 0., 32768, false, 96., &[]);
        assert!(messages(&stop, 0x90).is_empty());
        assert_eq!(messages(&stop, 0x80).len(), 1);
        ed.scale(&preview, ticks, 0).unwrap();
        ed.status.panic.store(true, Release);
        let muted = block(&mut e, 0., 32768, false, 96., &[]);
        assert!(messages(&muted, 0x90).is_empty());
        ed.command(Command::Stop(0)).unwrap();
        assert_eq!(ed.in_flight, 0);
    }
}

#[test]
fn ordinary_edits_do_not_interrupt_a_held_external_key() {
    let mut p = project(vec![]);
    let (mut editor, mut e) = pair(p.clone(), Options::default());
    let mut input = Input {
        key: 70,
        velocity: 109,
        id: 8,
        offset: 8,
    };
    block(&mut e, 0., 64, false, 120., &[input]);
    p.title = "Новый заголовок".into();
    editor.publish(&p, Options::default());
    assert!(block(&mut e, 0., 64, false, 120., &[]).is_empty());
    input.velocity = 0;
    let v = block(&mut e, 0., 64, false, 120., &[input]);
    assert_eq!(messages(&v, 0x80), [(8, 0, 70)]);
}

#[test]
fn host_step_entry_routes_the_active_monitor_track_and_cancels_stale_notes() {
    let mut p = project(vec![]);
    p.tracks.push(Track::new(8, "Part 2".into(), 2));
    p.next_track = 9;
    let (mut ed, mut e) = pair(
        p,
        Options {
            run: Run::Keys,
            routing: Routing::Tracks,
            first: 15,
            ..Options::default()
        },
    );
    ed.entry.listen_on(11, 1);
    let a = block(&mut e, 0., 64, false, 120., &[input(3, 76, 108)]);
    assert_eq!(messages(&a, 0x90), [(3, 15, 73)]);
    assert!(ed.entry.drain().is_none());
    assert_eq!(ed.entry.held_steps().collect::<Vec<_>>(), [7]);
    ed.entry.listen_on(12, 0);
    let b = block(
        &mut e,
        0.,
        64,
        false,
        120.,
        &[input(1, 76, 0), input(16, 69, 106), input(52, 69, 0)],
    );
    assert_eq!(messages(&b, 0x80), [(1, 15, 73), (52, 14, 69)]);
    assert_eq!(messages(&b, 0x90), [(16, 14, 69)]);
    assert_eq!(
        serde_json::json!(ed.entry.drain())["chords"],
        serde_json::json!([[[0, 106]]])
    );
    assert!(ed.entry.held_steps().next().is_none());
}

#[test]
fn host_step_entry_listens_only_to_stopped_live_input() {
    for mode in [Run::Song, Run::Gate, Run::Keys, Run::Octave] {
        let mut p = project(vec![]);
        p.scale = vec![0, 7, 10, 14, 20];
        let (mut editor, mut e) = pair(
            p,
            Options {
                run: mode,
                ..Options::default()
            },
        );
        let events = [input(1, 62, 96), input(9, 62, 0)];
        block(&mut e, 0., 64, false, 120., &events);
        editor.entry.listen(42);
        block(&mut e, 0., 64, true, 120., &events);
        assert!(editor.entry.drain().is_none());
        editor.command(Command::Start(0)).unwrap();
        block(&mut e, 0., 64, false, 120., &events);
        assert!(editor.entry.drain().is_none());
        editor.command(Command::Stop(0)).unwrap();
        block(&mut e, 0., 64, false, 120., &events);
        let batch = serde_json::json!(editor.entry.drain());
        if matches!(mode, Run::Song | Run::Gate) {
            assert!(batch.is_null());
        } else {
            assert_eq!(batch["target"], 42);
            let expected = if mode == Run::Octave { -17 } else { -7 };
            assert_eq!(batch["chords"], serde_json::json!([[[expected, 96]]]));
        }
    }
}

#[test]
fn repeated_approach_keeps_the_offered_bend_and_restores_the_original_host_part() {
    let (mut c, mut audio) = super::super::Control::create().unwrap();
    let mut p = project(vec![note(1, 0, 0, 720), note(2, 6, 960, 480)]);
    p.loop_on = true;
    p.bpm = 140.;
    c.desk.doc.project = p;
    c.publish();
    block(&mut audio.engine, 0., 128, false, 180., &[]);
    let state = c.encode().unwrap();
    let mut args = serde_json::json!({
        "revision":c.desk.doc.revision,"tonic":0,"selection":{"track":1,"ids":[2]}
    });
    let offer = c
        .request(&serde_json::json!({"method":"fiveNotes","args":args}))
        .unwrap();
    assert_eq!(offer["host_bpm"], 180.);
    assert!((offer["approach"]["arrival_ms"].as_f64().unwrap() - 1000. / 24.).abs() < 1e-8);

    // The host changed tempo after the panel opened. It should play the
    // offered curve in beats, for every pass through the temporary loop.
    block(&mut audio.engine, 0., 128, false, 120., &[]);
    args["host_bpm"] = offer["host_bpm"].clone();
    args["mix"] = false.into();
    args["repeat"] = true.into();
    args["choice"] = "approach".into();
    let played = c
        .request(&serde_json::json!({"method":"fivePlay","args":args}))
        .unwrap();
    assert_eq!(played["audition"]["repeat"], true);
    let poll =
        serde_json::json!({"method":"poll","args":{"revision":c.desk.doc.revision,"view":{}}});
    let waiting = c.request(&poll).unwrap();
    assert_eq!(waiting["playing"], true);
    assert_eq!(waiting["audition"]["key"], played["audition"]["key"]);
    assert_eq!(waiting["at"], 960);
    let heard = block(&mut audio.engine, 0., 37000, false, 120., &[]);
    let running = c.request(&poll).unwrap();
    assert_eq!(running["audition"]["key"], played["audition"]["key"]);
    assert!(running["at"].as_u64().unwrap() > 960);
    let ons = messages(&heard, 0x90);
    assert_eq!(ons.len(), 4);
    assert_eq!(messages(&heard, 0x80).len(), 3);
    for (i, (frame, _, _)) in ons.into_iter().enumerate() {
        assert_eq!(frame, i * 12000);
        assert!(
            heard.iter().any(|&(f, status, lsb, msb)| f == frame
                && status == 0xe0
                && lsb == 0
                && msb == 48)
        );
    }
    let actual = &audio.engine.plan.p.tracks[0].notes[0].bend;
    assert_eq!(
        serde_json::json!(actual),
        offer["approach"]["edits"][0]["points"]
    );
    assert_eq!(c.encode().unwrap(), state);
    c.request(
        &serde_json::json!({"method":"finishExcerpt","args":{"key":played["audition"]["key"]}}),
    )
    .unwrap();
    let ended = block(&mut audio.engine, 0., 25000, false, 120., &[]);
    assert_eq!(c.request(&poll).unwrap()["playing"], false);
    assert!(messages(&ended, 0x90).is_empty());
    assert_eq!(messages(&ended, 0x80).len(), 1);
    assert_eq!(audio.engine.plan.p, c.desk.doc.project);
}

#[test]
fn a_stopped_host_does_not_move_the_step_cursor_back_between_blocks() {
    let (mut c, mut audio) = super::super::Control::create().unwrap();
    let revision = c.desk.doc.revision;
    let poll = serde_json::json!({"method":"poll","args":{"revision":revision,"view":{}}});
    let seek = |at| {
        serde_json::json!({"method":"transport","args":{
            "revision":revision, "action":"seek","at":at
        }})
    };
    block(&mut audio.engine, 0., 64, false, 120., &[]);
    for next in [240, 480, 720] {
        let result = c.request(&seek(next)).unwrap();
        assert_eq!(result["at"], next);
        for _ in 0..3 {
            let view = c.request(&poll).unwrap();
            assert_eq!(view["at"], next);
            assert_eq!(view["playing"], false);
        }
    }
    let out = block(&mut audio.engine, 0., 64, false, 120., &[]);
    assert!(messages(&out, 0x90).is_empty());
    assert_eq!(c.request(&poll).unwrap()["at"], 720);
    // Once host playback resumes, it owns the position again.
    block(&mut audio.engine, 2., 64, true, 120., &[]);
    assert_eq!(c.request(&poll).unwrap()["at"], 1922);
}

#[test]
fn alternating_previews_keep_the_host_clock_and_restore_the_written_pitch() {
    let (mut c, mut audio) = super::super::Control::create().unwrap();
    c.desk.doc.project = project(vec![note(1, 6, 0, 480)]);
    c.publish();
    block(&mut audio.engine, 0., 128, false, 120., &[]);
    let state = c.encode().unwrap();
    let rev = c.desk.doc.revision;
    let play = serde_json::json!({"method":"fivePlay","args":{
        "revision":rev,"tonic":0,"selection":{"track":1,"ids":[1]},
        "host_bpm":120., "mix":false, "repeat":true, "choice":"lift", "alternate":true
    }});
    let poll = serde_json::json!({"method":"poll","args":{"revision":rev,"view":{}}});
    let ack = c.request(&play).unwrap();
    let key = &ack["audition"]["key"];
    assert_eq!(ack["audition"]["variant"], false);
    assert_eq!(c.request(&poll).unwrap()["audition"]["variant"], false);
    // Four passes in a single buffer. A UI round trip would miss the
    // boundary, the new part has to begin on that very sample.
    let heard = block(&mut audio.engine, 0., 37000, false, 120., &[]);
    assert_eq!(messages(&heard, 0x80).len(), 3);
    let ons = messages(&heard, 0x90);
    assert_eq!(ons.len(), 4);
    let mut bend = 8192u16;
    let mut pitches = vec![];
    for (frame, status, a, b) in heard {
        match status {
            0xe0 => bend = u16::from(a) | (u16::from(b) << 7),
            0x90 => pitches.push((frame, f64::from(a) + (f64::from(bend) - 8192.) / 4096.)),
            _ => {}
        }
    }
    assert_eq!(
        pitches,
        [(0, 72.), (12000, 72.5), (24000, 72.), (36000, 72.5)]
    );
    let running = c.request(&poll).unwrap();
    assert_eq!(running["audition"]["variant"], true);
    assert_eq!(running["audition"]["key"], *key);
    assert_eq!(c.encode().unwrap(), state);
    c.request(&serde_json::json!({"method":"finishExcerpt","args":{"key":key}}))
        .unwrap();
    let end = block(&mut audio.engine, 0., 48000, false, 120., &[]);
    assert_eq!(messages(&end, 0x80).len(), 1);
    assert!(messages(&end, 0x90).is_empty());
    assert_eq!(audio.engine.plan.p, c.desk.doc.project);
    let restart = block(&mut audio.engine, 0., 128, true, 120., &[]);
    assert_eq!(messages(&restart, 0x90), [(0, 0, 72)]);
    assert!(c.request(&poll).unwrap()["audition"].is_null());
}

#[test]
fn a_cancelled_comparison_cannot_start_after_the_host_resumes() {
    let p = project(vec![note(1, 0, 0, 1920)]);
    let (mut ed, mut e) = pair(p.clone(), Options::default());
    ed.audition(&p, p.clone(), Options::default(), 0, 1920)
        .unwrap();
    assert!(ed.awaiting_excerpt());
    ed.finish_excerpt();
    let events = block(&mut e, 0., 128, false, 120., &[]);
    assert!(messages(&events, 0x90).is_empty());
    assert!(!ed.awaiting_excerpt());
    assert!(!ed.status.excerpt.load(Acquire));
    assert!(!e.running());
    ed.audition(&p, p.clone(), Options::default(), 0, 1)
        .unwrap();
    let next = block(&mut e, 0., 128, false, 120., &[]);
    assert_eq!(messages(&next, 0x90).len(), 1);
    assert!(!ed.awaiting_excerpt());
    assert!(!ed.status.excerpt.load(Acquire));
}

#[test]
fn closing_a_phrase_only_stops_that_version_even_between_audio_blocks() {
    let p = project(vec![note(1, 0, 0, 1920)]);
    let mut alt = p.clone();
    alt.tracks[0].notes[0].step = 7;
    let (mut ed, mut e) = pair(p.clone(), Options::default());
    ed.audition(&p, p.clone(), Options::default(), 0, 1920)
        .unwrap();
    block(&mut e, 0., 128, false, 120., &[]);
    ed.finish_excerpt();
    ed.audition(&p, alt.clone(), Options::default(), 0, 1920)
        .unwrap();
    let second = block(&mut e, 0., 128, false, 120., &[]);
    assert_eq!(messages(&second, 0x90).len(), 1);
    assert!(e.running());
    assert_eq!(e.plan.p, alt);
    ed.finish_excerpt();
    let closed = block(&mut e, 0., 64, false, 120., &[]);
    assert_eq!(messages(&closed, 0x80).len(), 1);
    assert!(!e.running());
    assert_eq!(e.plan.p, p);

    ed.audition(&p, alt, Options::default(), 0, 1920).unwrap();
    block(&mut e, 0., 128, false, 120., &[]);
    ed.finish_excerpt();
    let host = block(&mut e, 0., 128, true, 120., &[]);
    assert_eq!(messages(&host, 0x90), [(0, 0, 69)]);
    assert_eq!(e.plan.p, p);
    assert!(e.running());
}

#[test]
fn comparing_tunings_never_replaces_the_host_score() {
    let p = project(vec![note(1, 0, 0, 960), note(2, 1, 960, 960)]);
    let mut q = p.clone();
    q.edo = 12;
    q.tracks[0].notes[1].step = 7;
    let (mut ed, mut eng) = pair(p.clone(), Options::default());
    ed.audition(&p, q.clone(), Options::default(), 960, 1200)
        .unwrap();
    let local = block(&mut eng, 0., 6400, false, 120., &[]);
    assert_eq!(messages(&local, 144), [(0, 0, 76)]);
    assert_eq!(messages(&local, 128), [(6000, 0, 76)]);
    assert!(!ed.status.running.load(Acquire));
    assert_eq!(eng.plan.p.edo, 24);
    q.loop_on = true;
    q.loop_start = 960;
    q.loop_end = 1200;
    ed.audition(&p, q.clone(), Options::default(), 960, 1200)
        .unwrap();
    let looped = block(&mut eng, 0., 6400, false, 120., &[]);
    assert_eq!(messages(&looped, 144), [(0, 0, 76), (6000, 0, 76)]);
    assert!(ed.status.excerpt.load(Acquire));
    let host = block(&mut eng, 0., 300, true, 120., &[]);
    assert_eq!(messages(&host, 128), [(0, 0, 76)]);
    assert_eq!(messages(&host, 144), [(0, 0, 69)]);
    assert!(ed.audition(&p, q, Options::default(), 960, 1200).is_err());
    assert_eq!(eng.plan.p.edo, 24);
}

#[test]
fn live_octaves_ignore_host_position_and_pair_equal_pitches_by_note_id() {
    let mut p = project(vec![note(1, 0, 0, 960)]);
    p.scale = vec![0, 7, 10, 14, 20];
    let o = Options {
        run: Run::Octave,
        routing: Routing::Voices,
        ..Options::default()
    };
    let (mut ed, mut e) = pair(p.clone(), o);
    let events = [
        input(1, 60, 106),
        input(3, 61, 78),
        input(4, 62, 81),
        input(9, 72, 112),
        input(25, 61, 0),
        input(51, 60, 0),
    ];
    let msgs = block(&mut e, 0., 64, true, 120., &events);
    assert_eq!(
        messages(&msgs, 0x90),
        [(1, 0, 57), (3, 1, 57), (4, 2, 61), (9, 3, 69)]
    );
    assert_eq!(messages(&msgs, 0x80), [(25, 1, 57), (51, 0, 57)]);
    // D is a neutral third (60.5) on its own independent pitch wheel.
    assert!(msgs.contains(&(4, 0xe2, 0, 48)));
    p.tonic = 6;
    ed.publish(&p, o);
    let events = [
        input(1, 60, 106),
        input(5, 62, 0),
        input(7, 72, 0),
        input(19, 60, 0),
    ];
    let msgs = block(&mut e, 1., 64, true, 120., &events);
    assert_eq!(messages(&msgs, 0x90), [(1, 0, 60)]);
    // The held pitches follow the original keys until they are released.
    assert_eq!(messages(&msgs, 0x80), [(5, 2, 61), (7, 3, 69), (19, 0, 60)]);
    assert!(block(&mut e, 0., 64, false, 120., &[]).is_empty());
}

#[test]
fn octave_layout_clips_to_the_editor_and_switching_to_steps_releases_a_held_key() {
    let p = project(vec![]);
    let o = Options {
        run: Run::Octave,
        ..Options::default()
    };
    let (mut ed, mut e) = pair(p.clone(), o);
    let result = block(
        &mut e,
        0.,
        128,
        false,
        120.,
        &[
            input(0, 0, 1),
            input(1, 11, 1),
            input(2, 12, 120),
            input(3, 12, 0),
            input(5, 121, 40),
            input(6, 127, 40),
            input(8, 120, 112),
        ],
    );
    assert_eq!(messages(&result, 0x90), [(2, 0, 9), (8, 0, 117)]);
    assert_eq!(messages(&result, 0x80), [(3, 0, 9)]);
    ed.publish(
        &p,
        Options {
            run: Run::Keys,
            ..o
        },
    );
    let changed = block(
        &mut e,
        0.,
        128,
        false,
        120.,
        &[input(1, 120, 0), input(2, 71, 112), input(5, 71, 0)],
    );
    assert_eq!(messages(&changed, 0x90), [(2, 0, 70)]);
    assert_eq!(messages(&changed, 0x80), [(0, 0, 117), (5, 0, 70)]);
}
