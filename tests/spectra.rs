use edo::{
    bank::RATE,
    edit,
    music::*,
    synth::{Cache, Region, Render},
};
use serde_json::{from_value, json};
use std::f64::consts::TAU;

fn chord(edo: i32, voices: usize, amount: u8) -> Project {
    let mut p = Project::blank();
    p.edo = edo;
    p.bpm = 60.;
    p.space = 0.;
    p.echo = 0.;
    let t = &mut p.tracks[0];
    t.instrument = 601;
    t.tone = Tone {
        vibrato: 0,
        width: 0,
        partial_tuning: amount,
        ..Tone::default()
    };
    t.notes = (0..voices)
        .map(|i| Note {
            id: i as u32 + 1,
            step: -edo + (i as i32 * 7 % (edo * 2)) - if i == 0 { 0 } else { edo / 2 },
            duration: PPQ * 2,
            start: 0,
            velocity: 90,
            fine: 0.,
            bend: vec![],
            modulation: Default::default(),
        })
        .collect();
    p.next_note = voices as u32 + 1;
    p.sort();
    p.validate().unwrap();
    p
}

fn one_second(cache: &mut Cache, edo: i32, amount: u8) -> Vec<f32> {
    let p = chord(edo, 1, amount);
    let mut render = Render::new(&p, Region::default(), cache, &|_| unreachable!()).unwrap();
    for _ in 0..RATE / 2 {
        render.frame();
    }
    (0..RATE).map(|_| render.frame()[0]).collect()
}

fn amplitude(x: &[f32], hz: f64) -> f64 {
    let mut z = [0., 0.];
    for (i, &sample) in x.iter().enumerate() {
        let t = TAU * i as f64 / RATE as f64;
        let w = sample as f64 * (1. - t.cos());
        z[0] += w * (hz * t).cos();
        z[1] += w * (hz * t).sin();
    }
    z[0].hypot(z[1]) * 2. / x.len() as f64
}

#[test]
fn actual_organ_in_thirteen_edo_matches_second_harmonic_of_tempered_fifth() {
    let mut cache = Cache::default();
    let fifth = 220. * 2f64.powf(8. / 13.);
    let targets = [660., (660. * fifth * 2.).sqrt(), fifth * 2.];
    let natural = one_second(&mut cache, 13, 0);
    for (i, amount) in [0, 50, 100].into_iter().enumerate() {
        let x = one_second(&mut cache, 13, amount);
        let fundamental = amplitude(&x, 220.);
        let harmonics = targets.map(|hz| amplitude(&x, hz));
        println!(
            "Organ 13 EDO {amount}%: A3 {fundamental:.6} partials at {targets:.4?} Hz = {harmonics:.6?}"
        );
        assert!(fundamental > 0.01 && harmonics[i] > fundamental * 0.1);
        assert!(
            harmonics
                .iter()
                .enumerate()
                .all(|(j, &amp)| j == i || amp < harmonics[i] / 100.)
        );
    }
    let old = one_second(&mut cache, 13, 100);
    let new = one_second(&mut cache, 19, 100);
    assert_ne!(old, new);
    assert_eq!(new, one_second(&mut Cache::default(), 19, 100));
    assert_eq!(old, one_second(&mut cache, 13, 100));
    assert_eq!(natural, one_second(&mut cache, 13, 0));
    assert_eq!(natural, one_second(&mut cache, 19, 0));
}

#[test]
fn tuning_is_only_a_synthesis_change() {
    let mut p = chord(19, 3, 0);
    let n = &mut p.tracks[0].notes[1];
    n.fine = 2.5;
    n.bend = vec![Bend {
        at: 0.5,
        cents: 16.5,
    }];
    let q = |a| {
        edit::edited(
            &p,
            from_value(json!([{"op":"track","track":1,"tone":{
                "partial_tuning":a,"vibrato":0,"width":0
            }}]))
            .unwrap(),
        )
    };
    assert!(q(101).is_err());
    let mut after = q(75).unwrap();
    assert_eq!(after.tracks[0].tone.partial_tuning, 75);
    after.tracks[0].tone.partial_tuning = 0;
    assert_eq!(p, after);
    let old: Tone = from_value(json!({"attack":150,"pure":false})).unwrap();
    assert_eq!(old.partial_tuning, 0);
}

#[test]
#[ignore = "timing diagnostic on a release build, no hardware threshold"]
fn polyphony_cost_with_full_stereo_unison() {
    for voices in [16, 32, 64, 128] {
        for amount in [0, 100] {
            let mut p = chord(31, voices, amount);
            p.tracks[0].tone.width = 100;
            let mut cache = Cache::default();
            let mut r =
                Render::new(&p, Region::default(), &mut cache, &|_| unreachable!()).unwrap();
            let before = std::time::Instant::now();
            let mut energy = 0.;
            for _ in 0..RATE {
                let [a, b] = std::hint::black_box(r.frame());
                energy += a * a + b * b;
            }
            println!(
                "Stereo organ {voices} voices {amount}% over one second took {:.3}ms",
                before.elapsed().as_secs_f64() * 1000.
            );
            assert!(energy > 0. && energy.is_finite());
        }
    }
}
