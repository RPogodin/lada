//! Offline conversion of the pinned CC0 multisamples. The shipped bank is
//! already converted. Use --probe to inspect captures without replacing it.
use edo::{bank::RATE, music::Sample, wav};
use serde::Deserialize;
use serde_json::json;
use std::{fs, path::Path};

#[derive(Deserialize)]
struct Source {
    sha: String,
    path: String,
    number: i32,
}
#[derive(Deserialize)]
struct Program {
    id: u16,
    name: String,
    tags: String,
    gm: u8,
    looped: bool,
    files: Vec<Source>,
}
#[derive(Deserialize)]
struct Collection {
    commit: String,
    programs: Vec<Program>,
}
fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|&v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

fn trim(samples: &[f32], looped: bool) -> (Vec<f32>, usize, f32) {
    // Listen for the attack in 5 ms blocks, keeping a little air before it.
    let levels: Vec<f32> = samples.chunks(240).map(rms).collect();
    let top = levels.iter().copied().fold(0., f32::max);
    let at = levels
        .iter()
        .position(|&x| x > top * if looped { 0.075 } else { 0.025 })
        .unwrap();
    let tail = levels
        .iter()
        .rposition(|&x| x > top * if looped { 0.12 } else { 0.012 })
        .unwrap();
    let start = (at * 240).saturating_sub(168);
    let end = samples
        .len()
        .min((tail + 1) * 240 + 3600)
        .min(start + if looped { 132000 } else { 166080 });
    let mut x = samples[start..end].to_vec();
    let count = x.len();
    let peak = x.iter().map(|x| x.abs()).fold(0., f32::max);
    let mut blocks: Vec<f32> = x.chunks(4800).map(rms).collect();
    blocks.sort_by(f32::total_cmp);
    let body = blocks[if looped {
        blocks.len() * 3 / 4
    } else {
        blocks.len() - 1
    }];
    let gain = (if looped { 0.208 } else { 0.235 } / body).min(0.90 / peak);
    for (i, v) in x.iter_mut().enumerate() {
        let rise = (i as f32 / 96.).min(1.);
        let fall = ((count - i - 1) as f32 / 3360.).min(1.);
        *v *= gain * rise * fall * fall;
    }
    (x, start, gain)
}
fn hz_to_note(hz: f64) -> f64 {
    69. + 12. * (hz / 440.).log2()
}
// The recording sessions used different numbering conventions. These values
// constrain the search to the intended fundamental. They are never used as
// the measured frequencies for playback.
fn nominal(id: u16, n: i32) -> i32 {
    match id {
        1001 | 1005 | 1011 => n + 12,
        1002 => (n * 2 + 21).min(108),
        1003 => n - 86,
        1004 => n + 23,
        // Despite F#5 in this file's name, the recorded note is F (1397 Hz).
        1021 if n == 66 => 89,
        _ => n + 24,
    }
}
fn guided_peak(x: &[f32], note: i32) -> Option<(f64, f64)> {
    let hz = 440. * ((note - 69) as f64 / 12.).exp2();
    let period = RATE as f64 / hz;
    // At the treble end of a piano the partials diverge over a few cycles.
    let cycles = if period < 20. {
        1.
    } else {
        (155. / period).ceil().clamp(1., 6.)
    };
    let center = period * cycles;
    let start = (center * 0.958).floor() as usize;
    let end = (center * 1.042).ceil() as usize;
    let len = x.len().checked_sub(end + 1)?.min(8000);
    if len < 2000 {
        return None;
    }
    let nsdf = |delay: usize| {
        let mut energy = 0.;
        let mut prod = 0.;
        for i in 0..len {
            let a = x[i] as f64;
            let b = x[i + delay] as f64;
            prod += a * b;
            energy += a * a + b * b;
        }
        2. * prod / energy.max(1e-10)
    };
    let (peak, b) = (start..=end)
        .map(|d| (d, nsdf(d)))
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    if peak == start || peak == end || b < 0.54 {
        return None;
    }
    let (a, c) = (nsdf(peak - 1), nsdf(peak + 1));
    let offset = 0.5 * (a - c) / (a - 2. * b + c);
    let found = RATE as f64 * cycles / (peak as f64 + offset);
    Some((found, b))
}
fn measure(x: &[f32], looped: bool, note: i32) -> Option<(f64, f64, f64)> {
    let last = x.len().saturating_sub(19000);
    let span = if looped {
        (last * 3 / 4).min(92300)
    } else {
        last.min(22560)
    };
    let mut measurements = vec![];
    for i in 0..9 {
        let at = i * span / 8;
        let part = &x[at..(at + 19000).min(x.len())];
        if let Some((hz, q)) = guided_peak(&part[part.len().min(2880)..], note)
            && (20.0..=5000.0).contains(&hz)
        {
            measurements.push((hz, q));
        }
    }
    measurements.sort_by(|a, b| a.0.total_cmp(&b.0));
    let median = measurements.get(measurements.len() / 2)?.0;
    measurements.retain(|p| (p.0 / median).log2().abs() < 0.025);
    let avg = measurements.iter().map(|p| p.0.log2()).sum::<f64>() / measurements.len() as f64;
    let q = measurements.iter().map(|p| p.1).sum::<f64>() / measurements.len() as f64;
    let dev = measurements
        .iter()
        .map(|p| (p.0.log2() - avg).abs() * 1200.)
        .fold(0., f64::max);
    Some((avg.exp2(), q, dev))
}

fn main() {
    let probe = std::env::args().nth(1).as_deref() == Some("--probe");
    let place = Path::new("assets/acoustic");
    let manifest: Collection =
        serde_json::from_slice(&fs::read(place.join("sources.json")).unwrap()).unwrap();
    assert_eq!(manifest.commit, "52ceb8232052f43e60090dbdccc6eff7d0252ac2");
    let mut programs = vec![];
    let mut pcm = vec![];
    let mut count = 0;
    let mut failures = vec![];
    for program in manifest.programs {
        let mut zones = vec![];
        for src in program.files {
            assert_eq!(src.sha.len(), 40);
            assert!(src.sha.bytes().all(|c| c.is_ascii_hexdigit()));
            let file = format!(".research/vsco-cache/{}.wav", src.sha);
            if probe && !Path::new(&file).is_file() {
                continue;
            }
            let raw = fs::read(file).expect("Run python3 -I scripts/fetch-acoustic.py first");
            let mono = wav::decode(&raw).expect(&src.path);
            let (sound, start, gain) = trim(&mono, program.looped);
            let note = nominal(program.id, src.number);
            let Some((hz, q, dev)) = measure(&sound, program.looped, note) else {
                eprintln!(
                    "No stable pitch {}. Global estimates {:?}",
                    src.path,
                    [0, 4800, 9600, 19200].map(|i| wav::pitch(&sound[i.min(sound.len())..])
                        .map(|(h, q)| (h, hz_to_note(h), q)))
                );
                failures.push(src.path.clone());
                continue;
            };
            let n = hz_to_note(hz);
            println!(
                "{:4} {:3} {:7.2} {:7.3} {:+6.2} {:.3} {:5.1} {:5} {:5} {:.3} {}",
                program.id,
                src.number,
                hz,
                n,
                (n - note as f64) * 100.,
                q,
                dev,
                start / 48,
                sound.len() / 48,
                rms(&sound),
                src.path
            );
            let sample = Sample {
                key: format!("vsco1-{}", src.sha),
                name: program.name.clone(),
                root_hz: (hz * 1e6).round() / 1e6,
                looped: program.looped,
                frames: sound.len() as u32,
            };
            zones.push((
                hz,
                json!({
                    "sample":sample, "offset":pcm.len(), "quality":(q*1e4).round()/1e4,
                    "source_skip":start, "gain":gain,
                }),
            ));
            pcm.extend(sound.iter().flat_map(|&f| wav::pcm16(f)));
            count += 1;
        }
        zones.sort_by(|a, b| a.0.total_cmp(&b.0));
        programs.push(
            json!({"id":program.id,"name":program.name,"gm":program.gm,"tags":program.tags,
            "zones":zones.into_iter().map(|(_,z)|z).collect::<Vec<_>>()}),
        );
    }
    eprintln!(
        "{} instruments • {} registers • {} bytes PCM16 {} Hz",
        programs.len(),
        count,
        pcm.len(),
        RATE
    );
    if probe {
        return;
    }
    assert!(failures.is_empty(), "{failures:?}");
    assert_eq!(programs.len(), 24);
    fs::write(place.join("bank.pcm"), pcm).unwrap();
    let json = serde_json::to_string_pretty(&programs).unwrap() + "\n";
    fs::write(place.join("catalog.json"), json).unwrap();
}
