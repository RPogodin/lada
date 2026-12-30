use edo::{
    edit::{Edit, edited},
    music::*,
    synth::{Cache, Region, Render},
    wave,
};
use serde_json::json;
use std::collections::HashSet;

#[test]
fn import_single_cycles_and_tables_preserves_phase_and_position() {
    let wav = |size: usize, count: usize, silent: bool| {
        let mut bytes = Vec::new();
        edo::wav::header(&mut bytes, (size * count) as u32, 2, 24, 44100).unwrap();
        for i in 0..count {
            for j in 0..size {
                let angle = std::f32::consts::TAU * j as f32 / size as f32;
                let x = if silent {
                    0.
                } else if i + 1 == count {
                    angle.cos()
                } else {
                    angle.sin()
                };
                for v in [x * 0.7, x * 0.4] {
                    bytes.extend(edo::wav::pcm24(v + 0.125));
                }
            }
        }
        bytes
    };
    let cycle = wav(81, 1, false);
    // A single cycle can be shorter than the minimum duration for a sample.
    assert!(edo::wav::decode(&cycle).is_err());
    let one = wave::Table::read(&cycle, 0).unwrap();
    assert_eq!(one.frames(), 1);
    let data = wav(2048, 2, false);
    let mut patch = wave::Patch {
        a: 16,
        b: 16,
        table_a: Some(wave::Table::read(&data, 2048).unwrap()),
        table_b: Some(one),
        morph_a: 0.,
        scan: 0.,
        ..Default::default()
    };
    patch.check().unwrap();
    let [first, fixed] = patch.waveforms();
    assert!(first[0].abs() < 1e-4 && first[64] > 0.5);
    assert!(fixed[0] > 0.5 && fixed[64].abs() < 1e-4);
    patch.morph_a = 100.;
    let last = patch.waveforms()[0].clone();
    assert!((last[0] - fixed[0]).abs() < 1e-4);
    patch.morph_a = 50.;
    let mid = patch.waveforms()[0].clone();
    for i in 0..mid.len() {
        assert!((mid[i] - 0.5 * (last[i] + first[i])).abs() < 1e-5);
    }
    let [a, b] = patch.frame_previews();
    assert_eq!(a, [first, last]);
    assert_eq!(b, [fixed]);
    let mut p = new_score();
    p.tracks[0].wave = Some(patch);
    let encoded = serde_json::to_string(&p).unwrap();
    let back: Project = serde_json::from_str(&encoded).unwrap();
    back.validate().unwrap();
    assert_eq!(frames(&p, 4000), frames(&back, 4000));
    let wide = wave::Table::read(&wav(128, 256, false), 128).unwrap();
    assert_eq!(wide.frames(), 16);
    let text = serde_json::to_string(&wide).unwrap();
    assert!(text.len() < 5500);
    assert_eq!(wide, serde_json::from_str(&text).unwrap());
    for bad in ["", "AAAA", "AQ==", "AQAA", "%%%%", &"AQAA".repeat(2000)] {
        assert!(wave::Table::try_from(bad.to_owned()).is_err());
    }
    assert!(wave::Table::read(&wav(512, 1, true), 0).is_err());
    assert!(wave::Table::read(&data, 500).is_err());
    assert!(wave::Table::read(&data, usize::MAX).is_err());
    assert!(wave::Table::read(&wav(32, 257, false), 32).is_err());
    assert!(
        wave::Patch {
            a: 16,
            ..Default::default()
        }
        .check()
        .is_err()
    );
}

fn new_score() -> Project {
    let mut p = Project::blank();
    p.bpm = 120.;
    p.echo = 0.;
    p.space = 0.;
    p.edo = 24;
    let n =
        serde_json::from_value(json!({"id":1,"step":0,"start":0,"velocity":112,"duration":1920}))
            .unwrap();
    p.tracks[0].notes.push(n);
    p.next_note = 2;
    p
}
fn frames(p: &Project, len: usize) -> Vec<[f32; 2]> {
    let mut r = Render::new(
        p,
        Region::default(),
        &mut Cache::default(),
        &|_| unreachable!(),
    )
    .unwrap();
    (0..len).map(|_| r.frame()).collect()
}
fn rms(x: &[[f32; 2]], ch: usize) -> f32 {
    (x.iter().map(|s| s[ch].powi(2)).sum::<f32>() / x.len() as f32).sqrt()
}
fn apply(p: &Project, op: serde_json::Value) -> Project {
    let edit: Edit = serde_json::from_value(op).unwrap();
    edited(p, vec![edit]).unwrap()
}
#[test]
fn all_patches_are_playable_unique_and_repeatable() {
    let mut set = HashSet::new();
    let mut names = HashSet::new();
    let mut signatures = HashSet::new();
    let mut quiet = (1., String::new());
    let mut loud = (0., String::new());
    for x in wave::catalog() {
        let mut p = new_score();
        x.patch.check().unwrap();
        assert!(set.insert(serde_json::to_string(&x.patch).unwrap()));
        assert!(names.insert(x.name.clone()));
        p.tracks[0].wave = Some(x.patch);
        if x.group == "bass" {
            p.tracks[0].notes[0].step = -72;
        }
        let y = frames(&p, 18000);
        assert!(
            signatures.insert(
                y.iter()
                    .step_by(300)
                    .map(|s| (s[0] * 100000.) as i32)
                    .collect::<Vec<_>>()
            )
        );
        let mut peak = 0f32;
        let mut jump = 0f32;
        for w in y.windows(2) {
            for k in 0..2 {
                assert!(w[0][k].is_finite());
                peak = peak.max(w[0][k].abs());
                jump = jump.max((w[1][k] - w[0][k]).abs())
            }
        }
        let level = (rms(&y, 0) + rms(&y, 1)) * 0.5;
        if level < quiet.0 {
            quiet = (level, x.name.clone())
        }
        if level > loud.0 {
            loud = (level, x.name.clone())
        }
        println!(
            "{} {:.1} dB RMS  peak {:.3}  step {:.3}  {}",
            x.id,
            20. * level.log10(),
            peak,
            jump,
            x.name
        );
        assert!(level > 0.0007 && peak < 0.7 && jump < 0.28);
        if x.id % 21 == 1 {
            assert_eq!(y, frames(&p, 18000))
        }
    }
    println!("Range {:?} {:?}", quiet, loud);
    assert_eq!(names.len(), 208);
}

#[test]
fn pan_and_effects_are_independent_and_survive_project_roundtrip() {
    let p = apply(&new_score(), json!({"op":"wave","track":1,"preset":49}));
    let mono = frames(&p, 18000);
    let level = rms(&mono, 0);
    for (track, ids) in [(Some(1), None), (Some(1), Some([1])), (None, None)] {
        let cut = apply(
            &p,
            json!({"op":"effects","track":track,"ids":ids,"settings":{"trim":-6.0}}),
        );
        let y = frames(&cut, 18000);
        assert!((rms(&y, 0) / level - 0.501187).abs() < 0.0001);
        let bypass = apply(
            &p,
            json!({"op":"effects","track":track,"ids":ids,"settings":{"trim":-6.0,"bypass":true}}),
        );
        assert_eq!(mono, frames(&bypass, 18000));
        let eq = apply(
            &p,
            json!({"op":"effects","track":track,"ids":ids,"settings":{"mid":-15.0,"mid_hz":440.,"ratio":4.,"threshold":-26.}}),
        );
        assert!(rms(&frames(&eq, 18000), 0) < level * 0.8);
        let saved = serde_json::to_vec(&eq).unwrap();
        assert_eq!(serde_json::from_slice::<Project>(&saved).unwrap(), eq);
    }
    for (pan, silent) in [(0, 1), (127, 0)] {
        let q = apply(
            &p,
            json!({"op":"depth","track":1,"axis":"pan","ids":[1],"points":[[0,pan],[1920,pan]]}),
        );
        let f = frames(&q, 18000);
        assert!(rms(&f, silent) < 1e-6);
        assert!(rms(&f, 1 - silent) > level);
    }
    let loud = apply(
        &p,
        json!({"op":"depth","track":1,"axis":"level","ids":[1],"points":[[0,190.5],[1920,190.5]]}),
    );
    assert!((rms(&frames(&loud, 18000), 0) / level - 1.5).abs() < 0.0001);
}
#[test]
fn custom_partial_pitch_microsteps_and_fade() {
    let p = apply(
        &new_score(),
        json!({"op":"wave","track":1,"patch":{"a":15,"mix":0,"sub":0,"fm":0,"noise":0,"unison":1,"sustain":100,"attack":2,"filter":4,"draw":[100,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],"scan":0,"morph_a":0,"vibrato":0,"drift":0}}),
    );
    for fine in [0., 1.5, 50., -48.5] {
        let mut q = p.clone();
        q.tracks[0].notes[0].fine = fine;
        let y = frames(&q, 96000);
        let crossings = y[..48000]
            .windows(2)
            .enumerate()
            .skip(1000)
            .filter(|(_, w)| w[0][0] < 0. && w[1][0] >= 0.)
            .map(|(i, w)| i as f64 - f64::from(w[0][0] / (w[1][0] - w[0][0])))
            .collect::<Vec<_>>();
        let hz = (crossings.len() - 1) as f64 * 48000. / (crossings.last().unwrap() - crossings[0]);
        assert!((1200. * (hz / 440.).log2() - fine).abs() < 0.003);
        assert!(rms(&y[90000..], 0) < 0.0001);
    }
}

#[test]
fn morph_targets_cycle_and_pitch_attack_change_the_render() {
    let source = wave::Patch {
        a: 2,
        b: 0,
        mix: 0.,
        unison: 1,
        sub: 0.,
        noise: 0.,
        fm: 0.,
        phase: 0.,
        filter: 4,
        drive: 0.,
        sustain: 100.,
        attack: 1.,
        morph_a: 100.,
        scan: 0.,
        vibrato: 0.,
        drift: 0.,
        to_a: 0,
        ..Default::default()
    };
    let listen = |patch: wave::Patch| {
        let mut p = new_score();
        p.tracks[0].wave = Some(patch);
        p.validate().unwrap();
        frames(&p, 48000)
    };
    let base = listen(source.clone());
    let sine = listen(wave::Patch {
        a: 0,
        morph_a: 0.,
        ..source.clone()
    });
    assert!(
        sine.iter()
            .zip(&base)
            .all(|(a, b)| (a[0] - b[0]).abs() < 1e-6)
    );
    let sliding = listen(wave::Patch {
        punch: 1200.,
        punch_ms: 70.,
        ..source.clone()
    });
    let crossings = |y: &[[f32; 2]]| {
        y.windows(2)
            .filter(|pair| pair[0][0] < 0. && pair[1][0] >= 0.)
            .count()
    };
    assert!(crossings(&sliding[..960]) > crossings(&base[..960]) + 1);
    assert!(crossings(&sliding[24000..]).abs_diff(220) <= 1);
    let mut cycle = [100.; 16];
    cycle[..8].fill(-100.);
    let moving = wave::Patch {
        lfo: 5,
        cycle,
        auto_pan: 100.,
        sync: 4,
        ..source
    };
    let pan = listen(moving.clone());
    assert!(rms(&pan[3000..15000], 1) < 0.000001);
    assert!(rms(&pan[28000..42000], 0) < 0.000001);
    let amp = listen(wave::Patch {
        tremolo: 100.,
        ..moving.clone()
    });
    assert!(rms(&amp[3000..15000], 0) < 0.000001);
    assert!(rms(&amp[28000..42000], 1) > 0.01);
    let invalid = wave::Patch {
        cycle: [101.; 16],
        ..moving.clone()
    };
    assert!(invalid.check().is_err());
    assert!(
        wave::Patch {
            to_b: 17,
            ..moving.clone()
        }
        .check()
        .is_err()
    );
    assert!(
        wave::Patch {
            division: 6,
            ..moving
        }
        .check()
        .is_err()
    );
}

#[test]
fn the_interval_bank_covers_the_menu_without_changing_legacy_patches() {
    let offsets = wave::intervals();
    let mut found = HashSet::new();
    for item in wave::catalog() {
        let v = serde_json::to_value(&item.patch).unwrap();
        if item.id <= 192 {
            assert!(v.get("snap_b").is_none());
            assert!(!item.patch.snap_b);
            assert_eq!(
                item.patch.interval_cents(19.into(), 7),
                f64::from(item.patch.tune)
            );
        } else {
            assert_eq!(item.group, "interval");
            let ratio = &offsets.iter().find(|r| r.1 == item.patch.tune).unwrap().0;
            assert!(found.insert(ratio.clone()));
            assert_eq!(
                serde_json::from_value::<wave::Patch>(v).unwrap(),
                item.patch
            );
        }
    }
    assert_eq!(found.len(), offsets.len());
}

#[test]
fn b_intervals_resolve_per_degree_and_remain_stable_through_glides() {
    use edo::temperament::{Grid, Temperament};
    let mut voice = wave::preset(193).unwrap().patch;
    let fifth = voice.tune;
    assert!((fifth - 701.955).abs() < 0.001 && voice.snap_b);
    for step in [-19, -6, 0, 7, 76] {
        assert_eq!(voice.interval_cents(19.into(), step), 1200. * 11. / 19.);
        assert_eq!(voice.interval_cents(24.into(), step), 700.);
        voice.tune = -25.;
        assert_eq!(voice.interval_cents(24.into(), step), -50.);
        voice.tune = fifth;
    }
    for t in [
        Temperament::Pelog,
        Temperament::Slendro,
        Temperament::Just,
        Temperament::Meantone,
        Temperament::Pythagorean,
    ] {
        let grid = Grid::new(t.rows(), Some(t)).unwrap();
        for step in -t.rows()..=t.rows() {
            for target in [-2400., -701.955, 0., 386.314, 701.955, 2400.] {
                voice.tune = target;
                let got = voice.interval_cents(grid, step);
                let error = (got - f64::from(target)).abs();
                for n in -2 * grid.rows..=2 * grid.rows {
                    let distance = grid.cents(step + n) - grid.cents(step);
                    assert!(error <= (distance - f64::from(target)).abs() + 1e-8);
                }
                assert_eq!(got, voice.interval_cents(grid, step + t.rows()));
            }
        }
    }
    let mut p = new_score();
    p.edo = 7;
    p.temperament = Some(Temperament::Just);
    voice.tune = fifth;
    let ratio = |step| (voice.interval_cents(p.grid(), step) / 1200.).exp2();
    assert!((ratio(0) - 1.5).abs() < 1e-9);
    assert!((ratio(1) - 40. / 27.).abs() < 1e-9);
    // Compare the entire waveform with a pre-tuned instrument. Re-snapping B
    // mid-bend, or taking the row from the detuned pitch, would break this.
    p.tracks[0].notes[0].step = -6;
    p.tracks[0].notes[0].fine = 27.5;
    p.tracks[0].notes[0].bend = vec![
        Bend {
            at: 0.,
            cents: -290.,
        },
        Bend {
            at: 1.,
            cents: 1050.,
        },
    ];
    p.tracks[0].wave = Some(voice.clone());
    p.validate().unwrap();
    let y = frames(&p, 48000);
    voice.tune = voice.interval_cents(p.grid(), -6) as f32;
    voice.snap_b = false;
    p.tracks[0].wave = Some(voice.clone());
    let fixed = frames(&p, 48000);
    let error = y
        .iter()
        .zip(fixed)
        .map(|(a, b)| (a[0] - b[0]).abs())
        .fold(0., f32::max);
    assert!(error < 0.00005, "Peak difference {error}");
    voice.tune = fifth;
    p.tracks[0].wave = Some(voice);
    assert_ne!(y, frames(&p, 48000));
}
