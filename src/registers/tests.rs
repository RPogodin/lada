use super::*;
use crate::{
    analysis::{self, Target},
    bridge,
};
use std::fs;

fn input(hz: &[f64], gap: u32, rate: u32) -> Vec<u8> {
    let mut raw = Vec::new();
    let length = rate + gap * rate / 1000;
    wav::header(&mut raw, length * hz.len() as u32, 1, 16, rate).unwrap();
    for (n, &frequency) in hz.iter().enumerate() {
        for i in 0..length {
            let t = i as f64 / rate as f64;
            let f = if frequency < 0. && t > 0.42 {
                1.1 * frequency.abs()
            } else {
                frequency.abs()
            };
            let a = std::f64::consts::TAU * f * t;
            let volume = 0.82 / (n % 8 + 1) as f64;
            let v = if i < rate {
                (a.sin() + 0.2 * (2. * a).sin()) * volume
            } else {
                0.
            };
            raw.extend(wav::pcm16(v as f32));
        }
    }
    raw
}

fn slices(report: &Value) -> Vec<Cut> {
    serde_json::from_value(report["slices"].clone()).unwrap()
}
struct TestDir(Workspace);
impl TestDir {
    fn new() -> Self {
        Self(Workspace::open(std::env::temp_dir().join(workspace::unique())).unwrap())
    }
}
impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0.root);
    }
}
#[test]
fn separates_levels_and_measurements_on_resampled_recording() {
    let mut worst = 0f64;
    let roots: Vec<_> = (0..16).map(|i| 82.41 * 2_f64.powf(i as f64 / 4.)).collect();
    for rate in [24000, 44100, 48000] {
        let mut sheet = Sheet::from_bytes(&input(&roots, 175, rate)).unwrap();
        let data = sheet.scan(None, None, &|| false).unwrap();
        assert_eq!(data["rate"], 48000);
        assert_eq!(data["check_indices"], json!([]));
        assert_eq!(data["detected"], 16);
        let cuts = slices(&data);
        assert_eq!(cuts.len(), 16);
        for (i, &(l, r, frequency)) in cuts.iter().enumerate() {
            let cents = 1200. * (frequency.unwrap() / roots[i]).log2().abs();
            worst = worst.max(cents);
            assert!(
                cents < 0.5,
                "{frequency:?} vs {} Hz, {cents} cents",
                roots[i]
            );
            let ideal = i as u32 * 1175 * 48;
            assert!(l <= ideal + 240 && l + 15 * 48 >= ideal);
            assert!(r >= ideal + 48000 - 240 && r <= ideal + 1060 * 48);
        }
        let sounds = sheet.prepare(&cuts, "Флейта", true).unwrap();
        assert_eq!(sounds.len(), 16);
        for sound in &sounds {
            assert!(sound.sample.looped);
            assert_eq!(sound.sample.frames as usize * 2, sound.pcm.len());
            assert_eq!(&sound.pcm[sound.pcm.len() - 2..], &[0, 0]);
        }
        assert!(sheet.waveform().len() <= 1280);
    }
    eprintln!("48 registers at 3 sample rates. Worst pitch error {worst:.6} cents");
}
#[test]
fn drift_and_duplicates_are_marked_for_review() {
    let mut sheet = Sheet::from_bytes(&input(&[330., 330.1, -550.], 150, 48000)).unwrap();
    let report = sheet.scan(None, None, &|| false).unwrap();
    assert_eq!(report["check_indices"], json!([1, 2]));
    assert!(report["registers"][2]["drift_cents"].as_f64().unwrap() > 120.);
    let mut cuts = slices(&report);
    cuts[0].2 = Some(330.);
    cuts[1].2 = Some(330.);
    assert!(sheet.prepare(&cuts, "Flute", false).is_err());
    cuts[0].2 = None;
    cuts[1].2 = Some(328.);
    cuts[2].2 = Some(560.);
    let sounds = sheet.prepare(&cuts, "Flute", false).unwrap();
    assert_eq!(sounds[1].sample.root_hz, 328.);
    assert_eq!(sounds[2].sample.root_hz, 560.);
    assert!((sounds[1].estimate.unwrap().0 - 330.1).abs() < 0.01);
}
#[test]
fn tuned_gap_manual_cuts_cancellation_and_caps() {
    let mut sheet = Sheet::from_bytes(&input(&[440.; 17], 60, 48000)).unwrap();
    assert!(sheet.scan(None, None, &|| true).is_err());
    assert!(sheet.scan(Some(-9.), None, &|| false).is_err());
    assert!(sheet.scan(None, Some(12), &|| false).is_err());
    assert_eq!(sheet.scan(None, None, &|| false).unwrap()["detected"], 1);
    let all = sheet.scan(None, Some(50), &|| false).unwrap();
    assert_eq!(all["detected"], 17);
    assert_eq!(slices(&all).len(), 16);
    let invalid = [
        vec![],
        vec![(0, 1800, None); 17],
        vec![(0, 2500, None), (2499, 8181, None)],
        vec![(48000, 50880, Some(440.))],
        vec![(1000, 250, None)],
        vec![(24, 100, None)],
        vec![(0, 2400, Some(5001.))],
        vec![(0, 3500, Some(f64::NAN))],
        vec![(0, u32::MAX, None)],
    ];
    for cuts in invalid {
        assert!(sheet.prepare(&cuts, "Test", false).is_err(), "{cuts:?}");
    }
    assert!(sheet.prepare(&[(330, 8000, None)], "  ", false).is_err());
    assert!(Sheet::from_bytes(&input(&[0.], 100, 48000)).is_err());
}
#[test]
fn audition_commit_and_portable_roundtrip() {
    let g = TestDir::new();
    let w = &g.0;
    let bytes = input(&[220., 440., 880.], 200, 48000);
    fs::write(w.child("inbox", "Pipe", "wav").unwrap(), bytes).unwrap();
    let mut sheet = Sheet::inbox(w, "Pipe").unwrap();
    let report = sheet.scan(None, None, &|| false).unwrap();
    let a = json!({"revision":1,"wav":{"track":1,"file":"Pipe","looped":true,"slices":report["slices"]}});
    let (mut preview, stats) =
        bridge::audition(w, serde_json::from_value(a.clone()).unwrap()).unwrap();
    let mut clip = vec![];
    preview.write_wav(&mut clip, true).unwrap();
    assert!(wav::decode(&clip).unwrap().len() > 48000);
    assert_eq!(stats["register_count"], 3);
    assert_eq!(w.read().unwrap().revision, 1);
    assert_eq!(fs::read_dir(w.root.join("samples")).unwrap().count(), 0);
    let mut commit = a["wav"].clone();
    commit["revision"] = json!(1);
    let mut bad = commit.clone();
    bad["root_hz"] = json!(440.);
    assert!(bridge::import(w, serde_json::from_value(bad).unwrap(), "test").is_err());
    let (doc, _) =
        bridge::import(w, serde_json::from_value(commit.clone()).unwrap(), "test").unwrap();
    assert!(bridge::import(w, serde_json::from_value(commit).unwrap(), "test").is_err());
    assert_eq!(fs::read_dir(w.root.join("samples")).unwrap().count(), 3);
    let path = w.root.join("export.lada");
    w.bundle(&doc.project, &mut fs::File::create(&path).unwrap())
        .unwrap();
    let another = TestDir::new();
    let p = another.0.unbundle(&path).unwrap();
    assert_eq!(p.tracks[0].recordings().count(), 3);
    for (a, b) in doc.project.tracks[0]
        .recordings()
        .zip(p.tracks[0].recordings())
    {
        assert_eq!(a.root_hz, b.root_hz);
        assert_eq!(w.audio(a).unwrap(), another.0.audio(b).unwrap());
    }
    assert_eq!(
        w.undo(doc.revision, "test", false).unwrap().project.tracks[0]
            .recordings()
            .count(),
        0
    );
}
#[test]
fn prompt_does_not_send_or_persist_or_contradict_timbre() {
    let tmp = TestDir::new();
    let w = &tmp.0;
    for target in [Target::Tone, Target::Registers, Target::Melody] {
        let data = bridge::build_request(
            w,
            bridge::SoundRequest {
                revision: 1,
                track: 1,
                step: 0,
                target,
                description: "alto recorder".into(),
                from: None,
                to: None,
            },
        )
        .unwrap();
        let text = data["brief"]["request"]["caption"]["description"]
            .as_str()
            .unwrap();
        assert!(text.contains("alto recorder"));
        assert!(!text.contains("piano"));
        if target == Target::Registers {
            assert_eq!(
                data["brief"]["register_hz_hints"],
                json!([110., 220., 440., 880., 1760.])
            );
            assert_eq!(data["brief"]["request"]["seconds"], 15);
        }
    }
    assert!(!w.root.join("sound-request.json").exists());
    let mut d = w.read().unwrap();
    for ins in 1..=1024 {
        d.project.tracks[0].instrument = ins;
        let info = analysis::sound_brief(&d, 1, 0, None, None, Target::Registers).unwrap();
        assert!(
            info["request"]["caption"]["description"]
                .as_str()
                .unwrap()
                .contains("440.00 Hz")
        );
    }
}
