use edo::{
    bank::RATE,
    edit,
    music::*,
    transcribe::{self, Options, PitchMode},
    tuning,
};
use serde_json::from_value;
const MS: usize = RATE as usize / 1000;
fn voiced(f: f64, ms: usize, bend: f64) -> Vec<f32> {
    let mut time = 0f64;
    let count = ms * MS;
    (0..count)
        .map(|i| {
            time += f * (bend * i as f64 / count as f64 / 1200.).exp2() * std::f64::consts::TAU
                / RATE as f64;
            let env = 1f64.min(i.min(count - i) as f64 / 360.);
            ((time.sin() * 0.43 + (time * 2.).sin() * 0.23 + (time * 3.).sin() * 0.16) * env) as f32
        })
        .collect()
}
#[test]
fn notes_on_all_twenty_grids() {
    let mut max_error = 0f64;
    for edo in tuning::POPULAR {
        let mut p = Project::blank();
        p.edo = edo;
        p.bpm = 120.;
        let mut signal = vec![0.; MS * 120];
        let steps = [-edo, 0, 1, edo / 2, edo, edo + 1];
        for &step in &steps {
            signal.extend(voiced(tuning::hz(edo, p.reference_hz, step, 0.), 200, 0.));
            signal.extend(vec![0.; 50 * MS]);
        }
        let scan = transcribe::scan(&signal, 0., 30., &|| false).unwrap();
        let data = scan
            .project(
                &p,
                &Options {
                    grid: Some(120),
                    mode: Some(PitchMode::Pitch),
                    ..Default::default()
                },
            )
            .unwrap();
        let result = edit::edited(&p, from_value(data["edits"].clone()).unwrap()).unwrap();
        let notes = &result.tracks[1].notes;
        assert_eq!(notes.len(), steps.len(), "{edo} {notes:?}");
        for (i, n) in notes.iter().enumerate() {
            assert_eq!(n.step, steps[i], "{edo}edo {i}: {n:?}");
            assert_eq!(n.start, 480 * i as u32, "{edo}edo {i}: {n:?}");
            max_error = max_error.max(n.fine.abs());
            assert!(n.fine.abs() < 0.8, "{edo}edo {i}: {n:?}");
        }
        assert_eq!(result.tracks[0], p.tracks[0]);
    }
    println!("WAV to notes, 20 grids / 120 measured pitches, worst error {max_error:.2} cents");
}
#[test]
fn sustained_slide_and_automatic_extension() {
    let mut p = Project::blank();
    p.bpm = 120.;
    p.edo = 31;
    let mut signal = vec![0.; MS * 160];
    signal.extend(voiced(370., 1200, 110.));
    signal.push(0.);
    let scan = transcribe::scan(&signal, 0., 30., &|| false).unwrap();
    let options = Options {
        at: Some(p.length()),
        mode: Some(PitchMode::Curve),
        keep_silence: Some(true),
        threshold_cents: Some(90.),
        ..Default::default()
    };
    let data = scan.project(&p, &options).unwrap();
    assert_eq!(data["notes"], 1);
    let result = edit::edited(&p, from_value(data["edits"].clone()).unwrap()).unwrap();
    assert_eq!(result.bars, p.bars + 1);
    let note = &result.tracks[1].notes[0];
    assert!(note.start - p.length() >= 250);
    assert!(!note.bend.is_empty());
    let difference = note.bend.last().unwrap().cents - note.bend[0].cents;
    assert!((difference - 110.).abs() < 7., "{note:?}");
    assert!(
        scan.project(
            &p,
            &Options {
                track: Some(2),
                ..options
            }
        )
        .is_err()
    );
}
#[test]
fn one_take_with_no_gaps() {
    let mut p = Project::blank();
    p.edo = 31;
    let steps = [0, 1, 2, -3, 7];
    let mut input = vec![];
    for s in steps {
        input.extend(voiced(tuning::hz(31, 440., s, 0.), 260, 0.));
    }
    let scan = transcribe::scan(&input, 0., 30., &|| false).unwrap();
    let data = scan
        .project(
            &p,
            &Options {
                track: Some(1),
                ..Default::default()
            },
        )
        .unwrap();
    let result = edit::edited(&p, from_value(data["edits"].clone()).unwrap()).unwrap();
    assert_eq!(result.tracks.len(), 1);
    assert_eq!(
        result.tracks[0]
            .notes
            .iter()
            .map(|n| n.step)
            .collect::<Vec<_>>(),
        steps
    );
}
#[test]
fn reject_noise_silence_and_bad_offsets() {
    let mut noise = 1u32;
    let signal: Vec<_> = (0..48001)
        .map(|_| {
            noise = noise.wrapping_mul(1664525).wrapping_add(1013904223);
            noise as i32 as f32 / i32::MAX as f32
        })
        .collect();
    let analysis = transcribe::scan(&signal, 0., 1., &|| false).unwrap();
    assert!(
        analysis
            .project(&Project::blank(), &Options::default())
            .is_err()
    );
    assert!(transcribe::scan(&vec![0.; MS * 200], 0., 1., &|| false).is_err());
    assert!(transcribe::scan(&signal, 0., 1., &|| true).is_err());
    assert!(transcribe::scan(&signal, 0., 31., &|| false).is_err());
    assert!(transcribe::scan(&signal, 1., 1., &|| false).is_err());
}

#[test]
fn notes_are_aligned_in_seconds_when_the_tempo_changes_halfway() {
    let mut p = Project::blank();
    p.bpm = 120.;
    p.tempo = vec![
        edo::tempo::Point {
            tick: 1920,
            bpm: 60.,
        },
        edo::tempo::Point {
            tick: 2880,
            bpm: 180.,
        },
    ];
    let mut signal = vec![0.; MS * 120];
    for step in [0, 2, 4, 8, 11, 8, 2, 5] {
        signal.extend(voiced(tuning::hz(p.edo, 440., step, 0.), 200, 0.));
        signal.extend(vec![0.; 50 * MS]);
    }
    let scan = transcribe::scan(&signal, 0., 30., &|| false).unwrap();
    let data = scan
        .project(
            &p,
            &Options {
                at: Some(960),
                grid: Some(120),
                mode: Some(PitchMode::Pitch),
                ..Default::default()
            },
        )
        .unwrap();
    let result = edit::edited(&p, from_value(data["edits"].clone()).unwrap()).unwrap();
    let notes = &result.tracks[1].notes;
    assert_eq!(notes.len(), 8);
    for (i, n) in notes.iter().enumerate() {
        let seconds = result.seconds_between(960, n.start);
        assert!(
            (seconds - 0.25 * i as f64).abs() < 1e-8,
            "{i} {n:?} {seconds}"
        );
    }
    assert_eq!(result.tempo, p.tempo);
    let sweep = voiced(370., 1500, 120.);
    let scan = transcribe::scan(&sweep, 0., 30., &|| false).unwrap();
    let data = scan
        .project(
            &p,
            &Options {
                at: Some(960),
                mode: Some(PitchMode::Curve),
                threshold_cents: Some(110.),
                ..Default::default()
            },
        )
        .unwrap();
    let result = edit::edited(&p, from_value(data["edits"].clone()).unwrap()).unwrap();
    let n = &result.tracks[1].notes[0];
    assert_eq!(result.tracks[1].notes.len(), 1);
    let change = 1200. * (result.frequency_at(n, 1920) / result.frequency_at(n, n.start)).log2();
    assert!((change - 40.).abs() < 6., "{change} {n:?}");
}
