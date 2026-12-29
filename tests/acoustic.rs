use edo::{
    acoustic, bank, demo, edit, export,
    music::*,
    synth::{Cache, Region, Render},
    wav,
    workspace::{Workspace, unique},
};
use serde_json::{from_value, json};
use std::collections::HashSet;

#[test]
fn factory_recordings_are_ordered_complete_and_audible() {
    assert_eq!(acoustic::catalog().len(), 24);
    let mut keys = HashSet::new();
    let mut signatures = HashSet::new();
    let mut offset = 0;
    let mut quietest = 1.;
    let mut weakest = 1.;
    let mut max_gap = 0f64;
    for (i, p) in acoustic::catalog().iter().enumerate() {
        assert_eq!(p.id as usize, bank::SYNTH_COUNT + 1 + i);
        assert!(p.gm < 112 && (4..=MAX_REGISTERS).contains(&p.zones.len()));
        let mut previous = 0.;
        let desc = bank::describe(p.id, Tone::default());
        assert_eq!(desc["registers"].as_array().unwrap().len(), p.zones.len());
        assert_eq!(desc["license"], "CC0-1.0");
        for z in &p.zones {
            let s = &z.sample;
            assert_eq!(z.offset, offset);
            assert!(s.root_hz > previous && (20.0..=5000.0).contains(&s.root_hz));
            if previous > 0. {
                max_gap = max_gap.max(12. * (s.root_hz / previous).log2());
            }
            previous = s.root_hz;
            offset += s.frames as u64 * 2;
            assert!(keys.insert(&s.key));
            assert!(
                z.quality > 0.60 && z.quality <= 1.0,
                "{} {}",
                s.name,
                z.quality
            );
            weakest = f64::min(weakest, z.quality);
            let audio = p.audio(s).unwrap();
            assert_eq!(audio.len(), s.frames as usize);
            assert!(
                audio.len() > 12000 && audio[0].abs() < 1e-6 && audio.last().unwrap().abs() < 1e-6
            );
            let peak = audio.iter().map(|x| x.abs()).fold(0., f32::max);
            assert!((0.08..0.905).contains(&peak), "{peak} {}", p.name);
            let power = audio.iter().map(|x| x * x).sum::<f32>() / audio.len() as f32;
            assert!(power.sqrt() > 0.012);
            quietest = f32::min(quietest, power.sqrt());
            let signature = audio
                .iter()
                .step_by(101)
                .map(|x| wav::pcm16(*x))
                .collect::<Vec<_>>();
            assert!(signatures.insert(signature));
        }
    }
    assert_eq!(keys.len(), 224);
    assert!(max_gap < 14.2);
    assert_eq!(
        std::fs::metadata(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/acoustic/bank.pcm"
        ))
        .unwrap()
        .len(),
        offset
    );
    println!(
        "Acoustic bank • {} unique registers • minimum RMS {:.5} • min periodicity {:.3} • widest spacing {:.2} semitones",
        keys.len(),
        quietest,
        weakest,
        max_gap
    );
}

fn render(p: &Project, n: usize) -> Vec<f32> {
    let mut r = Render::new(
        p,
        Region::default(),
        &mut Cache::default(),
        &|_| unreachable!(),
    )
    .unwrap();
    (0..n).map(|_| r.frame()[0]).collect()
}
#[test]
fn acoustic_tuning_at_onset_and_after_loop() {
    for edo in [17, 19, 31, 53, 159] {
        let mut p = Project::blank();
        p.bpm = 60.;
        p.bars = 8;
        p.edo = edo;
        p.space = 0.;
        p.echo = 0.;
        p.next_note = 2;
        p.tracks[0].instrument = 1022;
        p.tracks[0].notes.push(Note {
            modulation: Default::default(),
            id: 1,
            start: 0,
            duration: PPQ * 6,
            velocity: 118,
            step: edo / 3,
            fine: 3.85,
            bend: vec![],
        });
        let expected = p.frequency(&p.tracks[0].notes[0]);
        let audio = render(&p, 5 * bank::RATE as usize);
        for at in [0, 4 * bank::RATE as usize] {
            let (hz, q) = wav::pitch(&audio[at..]).unwrap();
            let error = 1200. * (hz / expected).log2();
            assert!(
                q > 0.90 && error.abs() < 8.,
                "{edo} EDO at {at}: {hz}Hz, {error} cents, {q}"
            );
            println!("Sampled flute {edo} EDO @ {at} • {error:.3} cents");
        }
    }
}
#[test]
fn portable_acoustic_quartet_needs_no_shared_workspace() {
    let dir = std::env::temp_dir().join(unique());
    let a = Workspace::open(dir.join("a")).unwrap();
    let b = Workspace::open(dir.join("b")).unwrap();
    let p = demo::chamber();
    let out = dir.join("quartet.lada");
    a.bundle(&p, &mut std::fs::File::create(&out).unwrap())
        .unwrap();
    assert!(std::fs::metadata(&out).unwrap().len() < 1024 * 100);
    let fresh = b.unbundle(&out).unwrap();
    assert_eq!(fresh, p);
    let audio = render(&p, 48000);
    assert_eq!(audio, render(&fresh, 48000));
    let midi = export::midi_tracks(&p, Region::default()).unwrap();
    let smf = midly::Smf::parse(&midi).unwrap();
    let patches = smf
        .tracks
        .iter()
        .flatten()
        .filter_map(|ev| match ev.kind {
            midly::TrackEventKind::Midi {
                message: midly::MidiMessage::ProgramChange { program },
                ..
            } => Some(program.as_int()),
            _ => None,
        })
        .collect::<HashSet<_>>();
    assert_eq!(patches, HashSet::from([71, 46, 41, 45]));
    let change = |e| edit::edited(&p, from_value(e).unwrap());
    for id in [0, 1025, 65535] {
        assert!(change(json!([{"op":"track","track":1,"instrument":id}])).is_err());
    }
    for e in [json!({"brightness":95,"attack":240}), json!({"pure":true})] {
        let after = change(json!([{"op":"track","track":1,"tone":e}])).unwrap();
        assert_ne!(audio, render(&after, 48000));
    }
    let synth = change(json!([{"op":"track","track":1,"instrument":1}])).unwrap();
    assert_ne!(audio, render(&synth, 48000));
    std::fs::remove_dir_all(dir).unwrap();
}
