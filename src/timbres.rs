//! Search by sound. The factory index comes from the same dry renderer as an
//! edited instrument or a user's own multisample. No audio leaves the machine.
use crate::{
    Result, bank,
    music::*,
    synth::{Cache, Loader, Region, Render},
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

const PITCHES: [f64; 4] = [110., 220., 440., 880.];
const BINS: usize = 13;
pub(crate) const FFT: usize = 2048;
const MS: usize = bank::RATE as usize / 1000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Fingerprint {
    // All amplitudes refer to the loudest 20ms window of the sounding note.
    rise_ms: u16,
    held: u16,
    tail: u16,
    centroid: u16,
    front: [u16; BINS],
    body: [u16; BINS],
}
pub type Profile = [Fingerprint; 4];

fn index() -> &'static [Profile] {
    static DATA: OnceLock<Vec<Profile>> = OnceLock::new();
    DATA.get_or_init(|| {
        let v: Vec<Profile> = serde_json::from_str(include_str!("../assets/timbres.json"))
            .expect("factory timbre measurements");
        assert_eq!(v.len(), bank::SIZE);
        v
    })
}
fn preset(id: u16) -> Result<&'static Profile> {
    if !bank::valid(id) {
        return Err("Инструмент должен быть из банка 1–1024".into());
    }
    Ok(&index()[id as usize - 1])
}

// Shared with Rift's timbre reader. Use the same window and FFT as
// the offline instrument index, including its normalization convention.
pub(crate) fn window(signal: &[f64], data: &mut [(f64, f64); FFT]) {
    use std::f64::consts::TAU;
    for (i, &v) in signal[..FFT].iter().enumerate() {
        let at = i.reverse_bits() >> (usize::BITS - FFT.ilog2());
        data[at] = (v * (0.5 - 0.5 * (TAU * i as f64 / FFT as f64).cos()), 0.);
    }
    let mut size = 2;
    while size <= FFT {
        let (s, c) = (-TAU / size as f64).sin_cos();
        for block in data.chunks_exact_mut(size) {
            let (left, right) = block.split_at_mut(size / 2);
            let (mut x, mut y) = (1., 0.);
            for (u, v) in left.iter_mut().zip(right.iter_mut()) {
                let t = (v.0 * x - v.1 * y, v.0 * y + v.1 * x);
                *v = (u.0 - t.0, u.1 - t.1);
                *u = (u.0 + t.0, u.1 + t.1);
                (x, y) = (x * c - y * s, y * c + x * s);
            }
        }
        size *= 2;
    }
}

// Hann-windowed FFT on the mono sum. Spectrum frames with more energy
// contribute more within a section, so silence can't dominate at late times.
fn spectrum(signal: &[f64], hz: f64, starts: &[usize]) -> ([u16; BINS], f64) {
    let mut energy = [0.; BINS];
    let mut moment = 0.;
    let mut data = [(0., 0.); FFT];
    for start in starts {
        window(&signal[start * MS..], &mut data);
        for (k, &(re, im)) in data[..FFT / 2].iter().enumerate().skip(1) {
            let harmonic = k as f64 * bank::RATE as f64 / FFT as f64 / hz;
            let power = re * re + im * im;
            let bin = (harmonic.round() as usize).clamp(1, BINS) - 1;
            energy[bin] += power;
            moment += power * harmonic;
        }
    }
    let sum = energy.iter().sum::<f64>();
    if sum < 1e-14 {
        return ([0; BINS], 0.);
    }
    (
        energy.map(|v| ((v / sum).sqrt() * 1000.).round() as u16),
        moment / sum,
    )
}

fn analyze(signal: &[f64], hz: f64) -> Fingerprint {
    let power = |slice: &[f64]| slice.iter().map(|x| x * x).sum::<f64>() / slice.len() as f64;
    let envelope: Vec<f64> = signal[..MS * 1000]
        .windows(MS * 20)
        .step_by(MS * 2)
        .map(power)
        .collect();
    let peak = envelope.iter().copied().fold(0., f64::max);
    if peak < 1e-14 {
        return Fingerprint::default();
    }
    // Measure the rise in one fundamental period rather than clipping every
    // fast attack to the first 10 ms. Step in 1/4 ms increments and use the
    // centre of the first window at half the loudest 20 ms RMS.
    let period = (bank::RATE as f64 / hz).round() as usize;
    let hop = MS / 4;
    let half = signal[..MS * 1000]
        .windows(period)
        .step_by(hop)
        .position(|slice| power(slice) >= 0.25 * peak)
        .unwrap_or_default();
    let rise_ms = ((half * hop + period / 2 + MS / 2) / MS).max(1) as u16;
    let strength = |a: usize, b: usize| {
        ((power(&signal[a * MS..b * MS]) / peak).sqrt() * 1000.)
            .round()
            .min(1000.) as u16
    };
    let (front, attack) = spectrum(signal, hz, &[0, 40, 90]);
    let (body, sustain) = spectrum(signal, hz, &[180, 335, 550, 850]);
    let centroid = if attack == 0. || sustain == 0. {
        attack.max(sustain)
    } else {
        attack * 0.4 + sustain * 0.6
    };
    Fingerprint {
        rise_ms,
        held: strength(800, 1000),
        tail: strength(1000, 1400),
        centroid: (centroid * 1000.).round() as u16,
        front,
        body,
    }
}

/// Render at velocity 100, one second on and 400 ms off. Reset the mix, note
/// ID and automation for a fair comparison with every factory instrument.
pub fn measure(track: &Track, cache: &mut Cache, load: &Loader) -> Result<Profile> {
    measure_in(track, cache, load, 12)
}
fn measure_in(track: &Track, cache: &mut Cache, load: &Loader, edo: i32) -> Result<Profile> {
    let mut p = Project::blank();
    p.edo = edo;
    p.reference_hz = 440.;
    p.bpm = 60.;
    p.space = 0.;
    p.echo = 0.;
    p.next_note = 2;
    let t = &mut p.tracks[0];
    t.instrument = track.instrument;
    t.tone = track.tone;
    t.wave = track.wave.clone();
    t.rift = track.rift;
    t.external = track.external.clone();
    t.sample = track.sample.clone();
    t.zones = track.zones.clone();
    t.notes.push(Note {
        modulation: Default::default(),
        id: 1,
        step: 0,
        fine: 0.,
        start: 0,
        duration: PPQ,
        velocity: 100,
        bend: vec![],
    });
    let mut profile = Profile::default();
    for (i, &hz) in PITCHES.iter().enumerate() {
        p.tracks[0].notes[0].step = (i as i32 - 2) * edo;
        let mut r = Render::new(&p, Region::default(), cache, load)?;
        let signal: Vec<f64> = (0..MS * 1400)
            .map(|_| {
                let [l, r] = r.frame();
                (l as f64 + r as f64) * 0.5
            })
            .collect();
        profile[i] = analyze(&signal, hz);
    }
    Ok(profile)
}

impl Fingerprint {
    fn distance(self, other: Self) -> f64 {
        // Spectral shape ignores level. Include two time windows so, for
        // example, a pluck can differ from a swell with a similar sound.
        let spectral = |a: [u16; BINS], b: [u16; BINS]| {
            a.iter()
                .zip(b)
                .map(|(&x, y)| ((x as f64 - y as f64) * 0.001).powi(2))
                .sum::<f64>()
        };
        let attack = |x: u16| (x as f64 / 10.).ln_1p();
        let delta = |x: u16, y: u16| ((x as f64 - y as f64) * 0.001).powi(2);
        0.39 * spectral(self.front, other.front)
            + 0.55 * spectral(self.body, other.body)
            + 0.09 * (attack(self.rise_ms) - attack(other.rise_ms)).powi(2)
            + 0.74 * delta(self.held, other.held)
            + 0.30 * delta(self.tail, other.tail)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    #[default]
    Number,
    Similar,
    Contrast,
    Bright,
    Dark,
    Fast,
    Slow,
    Long,
    Short,
}

#[derive(Debug, Clone, Serialize)]
pub struct Metrics {
    pub rise_ms: u16,
    pub held_percent: u8,
    pub tail_percent: u8,
    pub centroid_ratio: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distance: Option<f64>,
    pub bands: [u8; BINS],
}

#[derive(Serialize)]
pub struct Ranking {
    pub pitches_hz: [f64; 4],
    pub weights: [f64; 4],
    pub notes: usize,
    pub scores: Vec<Metrics>,
}

fn rounded(v: f64) -> f64 {
    (v * 100000.).round() / 100000.
}

impl Ranking {
    pub fn score(&self, id: u16) -> &Metrics {
        &self.scores[id as usize - 1]
    }
    pub fn sort(&self, items: &mut [bank::Instrument], order: Order) {
        let key = |id| {
            let m = self.score(id);
            match order {
                Order::Number => id as f64,
                Order::Similar => m.distance.unwrap_or_default(),
                Order::Contrast => -m.distance.unwrap_or_default(),
                Order::Bright => -m.centroid_ratio,
                Order::Dark => m.centroid_ratio,
                Order::Fast => m.rise_ms as f64,
                Order::Slow => -(m.rise_ms as f64),
                Order::Long => -(m.held_percent as f64),
                Order::Short => m.held_percent as f64,
            }
        };
        items.sort_by(|a, b| key(a.id).total_cmp(&key(b.id)).then(a.id.cmp(&b.id)));
    }
}

pub struct Passage<'a> {
    pub project: &'a Project,
    pub track: u32,
    pub from: Option<u32>,
    pub to: Option<u32>,
}

impl Passage<'_> {
    fn registers(&self, t: &Track) -> Result<([f64; 4], usize)> {
        let p = self.project;
        let (from, to) = (self.from.unwrap_or(0), self.to.unwrap_or(p.length()));
        if from >= to || to > p.length() {
            return Err("Для подбора тембра укажите отрезок внутри проекта".into());
        }
        let mut weights = [0.; 4];
        let mut notes = 0;
        let clock = p.clock();
        for n in t.notes.iter().filter(|n| n.end() > from && n.start < to) {
            let a = n.start.max(from);
            let b = n.end().min(to);
            let seconds = clock.seconds_at(b as f64) - clock.seconds_at(a as f64);
            // Smooth interpolation in octaves. Sampling several points takes
            // intentional pitch gestures into account without scanning ticks.
            let parts = if n.bend.is_empty() { 1 } else { 8 };
            for i in 0..parts {
                let tick = a + ((b - a) as u64 * (2 * i + 1) / (2 * parts)) as u32;
                let x = (p.frequency_at(n, tick) / PITCHES[0]).log2().clamp(0., 3.);
                let low = (x as usize).min(2);
                let f = x - low as f64;
                let weight = seconds / parts as f64;
                weights[low] += weight * (1. - f);
                weights[low + 1] += weight * f;
            }
            notes += 1;
        }
        let sum = weights.iter().sum::<f64>();
        if sum > 0. {
            weights = weights.map(|w| w / sum);
        } else {
            weights = [0., 0., 1., 0.];
        }
        Ok((weights, notes))
    }
}

/// With no track the four listening tests are weighted equally. An empty
/// track defaults to A4, the note used in the browser's one-key audition.
pub fn rank(passage: Option<Passage>, like: Option<u16>, load: &Loader) -> Result<Ranking> {
    let (weights, notes, reference) = if let Some(q) = passage {
        let track = q.project.track(q.track)?;
        let (weights, notes) = q.registers(track)?;
        let reference = if let Some(id) = like {
            *preset(id)?
        } else if track.sample.is_none() && track.tone == Tone::default() {
            *preset(track.instrument)?
        } else {
            measure_in(track, &mut Cache::default(), load, q.project.edo)?
        };
        if !reference
            .iter()
            .zip(weights)
            .any(|(m, w)| w > 0. && m.rise_ms > 0)
        {
            return Err(
                "В этом регистре образец молчит. Выберите другой тембр для сравнения".into(),
            );
        }
        (weights, notes, Some(reference))
    } else {
        ([0.25; 4], 0, like.map(preset).transpose()?.copied())
    };
    let scores = index()
        .iter()
        .map(|profile| {
            let avg = |get: &dyn Fn(&Fingerprint) -> f64| {
                profile
                    .iter()
                    .zip(weights)
                    .map(|(f, w)| get(f) * w)
                    .sum::<f64>()
            };
            let distance = reference.map(|other| {
                let square = profile
                    .iter()
                    .zip(other)
                    .zip(weights)
                    .map(|((f, g), w)| w * f.distance(g))
                    .sum::<f64>();
                rounded(square.sqrt())
            });
            Metrics {
                rise_ms: avg(&|f| f.rise_ms as f64).round() as u16,
                held_percent: (avg(&|f| f.held as f64) * 0.1).round() as u8,
                tail_percent: (avg(&|f| f.tail as f64) * 0.1).round() as u8,
                centroid_ratio: rounded(avg(&|f| f.centroid as f64) * 0.001),
                distance,
                bands: std::array::from_fn(|i| {
                    (avg(&|f| f.front[i] as f64 * 0.4 + f.body[i] as f64 * 0.6) * 0.1).round() as u8
                }),
            }
        })
        .collect();
    Ok(Ranking {
        pitches_hz: PITCHES,
        weights: weights.map(rounded),
        notes,
        scores,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn level_independent_spectrum_and_rise() {
        for hz in PITCHES {
            let sound = |gain: f64, attack: f64| -> Vec<f64> {
                (0..MS * 1400)
                    .map(|i| {
                        let seconds = i as f64 / bank::RATE as f64;
                        if seconds >= 1. {
                            return 0.;
                        }
                        let phase = TAU * seconds * hz;
                        gain * (seconds / attack).min(1.) * (phase.sin() + 0.5 * (phase * 3.).sin())
                    })
                    .collect()
            };
            let a = analyze(&sound(0.55, 0.12), hz);
            let b = analyze(&sound(0.001, 0.12), hz);
            let c = analyze(&sound(0.5, 0.48), hz);
            assert_eq!(a, b);
            assert!(a.rise_ms.abs_diff(60) <= 3, "{hz} {a:?}");
            assert!(a.held > 980 && a.tail == 0);
            assert!(a.body[0].abs_diff(894) < 6 && a.body[2].abs_diff(447) < 6);
            assert!(a.centroid.abs_diff(1400) < 3);
            assert!(a.distance(c) > 0.1);
            assert_eq!(a.distance(c), c.distance(a));
            assert_eq!(a.distance(a), 0.);
        }
    }

    #[test]
    #[ignore = "rebuild the 4096 dry listening tests"]
    fn factory_index_stays_current() {
        let start = std::time::Instant::now();
        let mut cache = Cache::default();
        for id in 1..=bank::SIZE as u16 {
            let t = Track::new(1, String::new(), id);
            let fresh = measure(&t, &mut cache, &|_| unreachable!()).unwrap();
            let saved = preset(id).unwrap();
            // Tiny rounding differences across architectures and libm builds
            // are immaterial. A changed envelope or spectrum must be caught.
            for (i, (a, b)) in fresh.iter().zip(saved).enumerate() {
                assert!(
                    a.rise_ms > 0
                        && a.rise_ms.abs_diff(b.rise_ms) <= 1
                        && a.centroid.abs_diff(b.centroid) <= 2
                        && a.distance(*b) < 0.00006,
                    "{id} {:?}: {a:?} {b:?}",
                    PITCHES[i]
                );
            }
        }
        println!(
            "Regenerated {} factory measurements in {:.2}s",
            PITCHES.len() * bank::SIZE,
            start.elapsed().as_secs_f64()
        );
    }
}
