use super::*;
use crate::{modulation::Control, wave};
fn rendered(p: Project, rate: f64) -> (Vec<f32>, Vec<f32>, Vec<Event>) {
    let (_editor, mut engine) = pair(p, Options::default());
    let mut l = vec![0.; (rate * 0.7) as usize];
    let mut r = l.clone();
    let mut msgs = vec![];
    let mut at = 0;
    for (a, b) in l.chunks_mut(257).zip(r.chunks_mut(257)) {
        let c = Clock {
            rate,
            bpm: 120.,
            ppq: at as f64 * 2. / rate,
            playing: 1,
            reset: 0,
            tone: 0,
            bypass: 0,
            offline: 0,
        };
        engine.process(c, a, b, &[], &mut |i, status, x, y, _| {
            msgs.push((i as usize + at, status, x, y))
        });
        engine.finish_mix(a, b);
        at += a.len();
    }
    (l, r, msgs)
}
fn pure() -> Project {
    let mut p = project(vec![note(1, 1, 0, 960)]);
    p.tracks[0].wave = Some(wave::Patch {
        a: 0,
        mix: 0.,
        morph_a: 0.,
        sub: 0.,
        fm: 0.,
        attack: 3.,
        noise: 0.,
        phase: 0.,
        unison: 1,
        drive: 0.,
        filter: 4,
        vibrato: 0.,
        drift: 0.,
        scan: 0.,
        sustain: 100.,
        ..Default::default()
    });
    p
}
fn peak(x: &[f32]) -> f32 {
    x.iter().copied().map(f32::abs).fold(0., f32::max)
}
#[test]
fn offline_rift_uses_the_same_score_after_a_draft_and_a_seek() {
    let mut p = project(vec![note(1, -3, 0, 480), note(2, 15, 320, 420)]);
    let t = &mut p.tracks[0];
    t.rift = Some(crate::rift::Patch::default());
    t.fx.high = 2.;
    p.fx.width = 88.;
    t.notes[0].modulation.pan = vec![Control {
        at: 0.75,
        value: 91.,
    }];
    let (mut editor, mut e) = pair(p, Options::default());
    let mut clock = Clock {
        rate: 48000.,
        bpm: 120.,
        ppq: 0.,
        playing: 1,
        reset: 0,
        tone: 0,
        bypass: 0,
        offline: 0,
    };
    let mut run = |c: Clock, n: usize| {
        let mut l = vec![0.; n];
        let mut r = l.clone();
        e.process(c, &mut l, &mut r, &[], &mut |_, _, _, _, _| {
            panic!("dedicated track")
        });
        e.finish_mix(&mut l, &mut r);
        (l, r)
    };
    let expected = run(clock, 16951);
    assert!(peak(&expected.0) > 0.01);
    clock.playing = 0;
    run(clock, 719);
    editor
        .command(Command::Tap {
            step: 3,
            pitch: 70.5,
            velocity: 127,
            token: 7,
            seconds: 1.,
            track: 0,
            gesture: None,
        })
        .unwrap();
    clock.playing = 1;
    clock.offline = 1;
    let actual = run(clock, 16951);
    assert!(expected == actual, "a live preview changed the bounce");
    assert!(
        expected == run(clock, 16951),
        "repeated bounce must reset inserts"
    );
}

#[test]
fn dedicated_wave_stays_in_tune_and_does_not_double_midi() {
    let mut p = pure();
    p.tracks[0].notes[0].fine = 0.75;
    for rate in [44100., 48000., 96000.] {
        let (l, r, events) = rendered(p.clone(), rate);
        assert!(events.is_empty());
        assert!(peak(&l) > 0.01 && peak(&r) > 0.01);
        let edges = l[..(rate * 0.45) as usize]
            .windows(2)
            .enumerate()
            .skip(1000)
            .filter(|(_, f)| f[0] < 0. && f[1] >= 0.)
            .map(|(i, f)| i as f64 - f64::from(f[0] / (f[1] - f[0])))
            .collect::<Vec<_>>();
        let hz = rate * (edges.len() - 1) as f64 / (edges.last().unwrap() - edges[0]);
        assert!((1200. * (hz / 440.).log2() - 50.75).abs() < 0.01);
    }
}
#[test]
fn an_unassigned_track_still_uses_the_main_midi_output() {
    let mut p = pure();
    let mut t = p.tracks[0].clone();
    t.wave = None;
    t.id = 2;
    t.notes[0] = note(2, 7, 0, 480);
    p.tracks.push(t);
    p.next_track = 3;
    p.next_note = 3;
    let (l, _, events) = rendered(p, 48000.);
    assert!(peak(&l) > 0.01);
    assert_eq!(messages(&events, 0x90).len(), 1);
    assert_eq!(messages(&events, 0x80).len(), 1);
}
#[test]
fn return_gestures_keep_compatible_held_notes_on_one_external_channel() {
    for midi in [false, true] {
        let mut p = project(vec![note(1, 0, 0, 960), note(2, 14, 2, 480)]);
        let t = &mut p.tracks[0];
        let curve = vec![Control {
            at: 0.5,
            value: 100.,
        }];
        if midi {
            t.notes[1].modulation.slide = curve;
        } else {
            t.notes[1].modulation.pan = curve;
        }
        t.external = Some(
            serde_json::from_value(
                serde_json::json!({"id":"au-test","name":"Test","bend":2,"channels":1}),
            )
            .unwrap(),
        );
        p.validate().unwrap();
        let (a, mut engine) = pair(p, Options::default());
        let msgs = block(&mut engine, 0., 256, true, 120., &[]);
        assert!(msgs.is_empty());
        assert_eq!(a.status.steals.load(Relaxed), if midi { 1 } else { 0 });
        assert!(engine.voices.iter().any(|v| v.moving));
    }
}
#[test]
fn plugin_pan_note_track_and_master_inserts() {
    let mut p = pure();
    p.tracks[0].notes[0].modulation.pan = vec![Control {
        at: 0.,
        value: 127.,
    }];
    let (l, r, _) = rendered(p.clone(), 48000.);
    assert!(peak(&l) < 1e-6);
    let initial = peak(&r);
    assert!(initial > 0.01);
    p.tracks[0].notes[0].modulation.fx.trim = -3.;
    p.tracks[0].fx.trim = -2.;
    p.fx.trim = -1.;
    let (_, r, _) = rendered(p, 48000.);
    assert!((peak(&r) / initial - 0.501187).abs() < 0.00005);
}

#[test]
fn unequal_wave_intervals_use_the_score_step_before_bend_and_fine() {
    let mut p = pure();
    p.temperament = Some(crate::temperament::Temperament::Just);
    p.edo = 7;
    p.reference_hz = 432.;
    let t = &mut p.tracks[0];
    let b = t.wave.as_mut().unwrap();
    b.mix = 100.;
    b.b = 0;
    b.morph_b = 0.;
    b.tune = 701.955;
    b.snap_b = true;
    t.notes[0].step = -6;
    t.notes[0].fine = -1.25;
    t.notes[0].bend = vec![
        Bend {
            at: 0.,
            cents: 320.,
        },
        Bend {
            at: 1.,
            cents: 320.,
        },
    ];
    // In just tuning the fifth from degree 1 lands on 5/3 above the
    // reference, one octave down, before applying this note's bend.
    let target = 432. * (5. / 6.) * (318.75_f64 / 1200.).exp2();
    for rate in [44100., 48000., 96000.] {
        let (l, _, midi) = rendered(p.clone(), rate);
        assert!(midi.is_empty());
        let edges = l[..(rate * 0.45) as usize]
            .windows(2)
            .enumerate()
            .skip(1000)
            .filter(|(_, s)| s[0] < 0. && s[1] >= 0.)
            .map(|(i, s)| i as f64 - f64::from(s[0] / (s[1] - s[0])))
            .collect::<Vec<_>>();
        let hz = rate * (edges.len() - 1) as f64 / (edges.last().unwrap() - edges[0]);
        assert!(
            (1200. * (hz / target).log2()).abs() < 0.01,
            "{hz} vs {target}"
        );
    }
}
