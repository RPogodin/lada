use edo::{bank, music::Track, synth, wav};
use std::collections::HashSet;

// 1,200 samples contain exactly 11 cycles at 440 Hz / 48 kHz. Compare the
// time-varying harmonic envelopes with loudness normalized out, in addition
// to testing the raw PCM data. This is diagnostic, not a listening test.
const SIZE: usize = 1200;
const WINDOWS: [usize; 5] = [0, 2400, 7200, 15360, 28800];
fn features(mono: &[f32], kernels: &[Vec<(f32, f32)>]) -> Vec<f32> {
    let mut f = Vec::new();
    for start in WINDOWS {
        let frame = &mono[start..start + SIZE];
        for kernel in kernels {
            let (mut a, mut b) = (0., 0.);
            for (&x, &(c, s)) in frame.iter().zip(kernel) {
                a += c * x;
                b += s * x;
            }
            f.push((a * a + b * b).sqrt());
        }
    }
    let norm = f.iter().map(|x| x * x).sum::<f32>().sqrt();
    f.iter_mut().for_each(|x| *x /= norm);
    f
}

#[test]
#[ignore = "renders 1024 notes; run with cargo test --release --test bank -- --ignored --nocapture"]
fn full_bank_audio_check() {
    let mut signatures = HashSet::new();
    let mut quietest = (1f32, 0);
    let mut loudest = (0f32, 0);
    let mut cache = synth::Cache::default();
    let mut traces = Vec::new();
    let kernels: Vec<Vec<_>> = (1..=16)
        .map(|h| {
            (0..SIZE)
                .map(|i| {
                    (std::f32::consts::TAU * (11 * h * i % SIZE) as f32 / SIZE as f32).sin_cos()
                })
                .collect()
        })
        .collect();
    for ins in bank::catalog() {
        let t = Track::new(1, "A".into(), ins.id);
        let note = synth::Audition {
            modulation: Default::default(),
            bend: vec![],
            step: 0,
            fine: None,
            velocity: Some(115),
            seconds: Some(0.68),
        };
        let mut r = synth::audition(&t, 19, 440., note, &mut cache, &|_| unreachable!()).unwrap();
        let mut peak = 0f32;
        let mut energy = 0.;
        let mut signature = Vec::new();
        let mut mono = Vec::with_capacity(36000);
        for i in 0..36000 {
            let [l, r] = r.frame();
            assert!(
                l.is_finite() && r.is_finite(),
                "non-finite sample in {}",
                ins.id
            );
            energy += l * l + r * r;
            mono.push(l + r);
            peak = peak.max(l.abs()).max(r.abs());
            if i % 31 == 0 {
                signature.extend(wav::pcm16(l));
            }
        }
        let rms = (energy / 72000.).sqrt();
        traces.push(features(&mono, &kernels));
        if rms < quietest.0 {
            quietest = (rms, ins.id);
        }
        if peak > loudest.0 {
            loudest = (peak, ins.id);
        }
        assert!(
            rms > 0.001 && peak < 0.981,
            "{} RMS {rms} peak {peak}",
            ins.id
        );
        assert!(
            signatures.insert(signature),
            "duplicate waveform {}",
            ins.name
        );
    }
    assert_eq!(signatures.len(), bank::SIZE);
    let mut closest = (f32::INFINITY, 0, 0);
    let mut nearest = vec![f32::INFINITY; traces.len()];
    for (i, f) in traces.iter().enumerate() {
        for (j, g) in traces.iter().take(i).enumerate() {
            let d = f
                .iter()
                .zip(g)
                .map(|(x, y)| (x - y) * (x - y))
                .sum::<f32>()
                .sqrt();
            if d < closest.0 {
                closest = (d, i + 1, j + 1);
            }
            nearest[i] = nearest[i].min(d);
            nearest[j] = nearest[j].min(d);
        }
    }
    nearest.sort_by(f32::total_cmp);
    println!(
        "Harmonic envelope distance: closest {:?}, p10 {:.4}, median {:.4}, p90 {:.4}",
        closest, nearest[100], nearest[500], nearest[900]
    );
    assert!(closest.0 > 0.0001);
    println!(
        "{} distinct sampled PCM signatures, minimum RMS {:?}, maximum absolute peak {:?}",
        signatures.len(),
        quietest,
        loudest
    );
}
