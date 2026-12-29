//! Factory sounds. Each instrument is a spectrum, a time response, a second
//! resonator and an articulation. All parameters are deterministic and versioned
//! by the project format. The final group selects bundled CC0 recordings.
mod partials;
use crate::music::Tone;
use serde::Serialize;
use std::f32::consts::TAU;

pub const SYNTH_COUNT: usize = 1000;
pub const SIZE: usize = SYNTH_COUNT + crate::acoustic::COUNT;
pub fn valid(id: u16) -> bool {
    (1..=SIZE as u16).contains(&id)
}
pub const WAVE: usize = 1024;
pub const RATE: u32 = 48000;
const PARTIALS: usize = 16;

#[derive(Clone, Copy)]
struct Family {
    name: &'static str,
    tags: &'static str,
    gm: u8,
    spectrum: [f32; 10],
    env: [f32; 4],   // milliseconds, milliseconds, sustain, milliseconds
    color: [f32; 5], // unison cents, vibrato cents, breath, resonance ratio and level
}

macro_rules! family {
    ($name:literal,$tags:literal,$gm:literal,[$($s:literal),+],[$($e:literal),+],[$($c:literal),+])=>{
        Family{name:$name,tags:$tags,gm:$gm,spectrum:[$($s as f32),+],env:[$($e as f32),+],color:[$($c as f32),+]}
    };
}
const FAMILIES: [Family; 20] = [
    family!(
        "Рояль",
        "piano keys acoustic клавиши фортепиано",
        0,
        [100, 63, 38, 31, 20, 13, 14, 9, 5, 4],
        [4, 960, 0.11, 340],
        [2.5, 0, 0.018, 2.008, 0.13]
    ),
    family!(
        "Электропиано",
        "epiano rhodes keys tine клавиши",
        4,
        [100, 31, 20, 18, 3, 7, 2, 6, 2, 1],
        [5, 1080, 0.22, 460],
        [2, 1, 0.005, 3.985, 0.23]
    ),
    family!(
        "Арфа",
        "harp pluck nylon щипковые",
        46,
        [100, 42, 45, 13, 23, 11, 8, 7, 4, 4],
        [6, 740, 0.055, 700],
        [1.4, 0, 0.028, 2.994, 0.11]
    ),
    family!(
        "Гитара",
        "guitar nylon acoustic strings струны",
        24,
        [100, 75, 31, 12, 15, 18, 7, 2, 8, 7],
        [3, 650, 0.16, 280],
        [0.8, 1, 0.055, 2.01, 0.08]
    ),
    family!(
        "Цитра",
        "zither koto pick lute лютня щипковые",
        107,
        [90, 81, 73, 55, 18, 34, 11, 29, 17, 14],
        [2, 510, 0.065, 380],
        [5, 0.4, 0.043, 4.07, 0.17]
    ),
    family!(
        "Бас",
        "bass sub монобас synth",
        38,
        [100, 50, 21, 15, 9, 5, 5, 4, 3, 3],
        [7, 280, 0.56, 130],
        [0, 0, 0.004, 2, 0.06]
    ),
    family!(
        "Виолончель",
        "cello bowed string смычковые струнные",
        42,
        [89, 96, 60, 48, 38, 27, 19, 14, 23, 11],
        [86, 600, 0.80, 320],
        [2, 7, 0.045, 2.004, 0.05]
    ),
    family!(
        "Скрипки",
        "violins orchestral strings ensemble струнные",
        48,
        [100, 73, 65, 56, 47, 38, 29, 24, 21, 18],
        [139, 620, 0.84, 630],
        [7, 6, 0.034, 3.009, 0.06]
    ),
    family!(
        "Флейта",
        "flute winds pipe духовые",
        73,
        [100, 21, 11, 4, 5, 2, 1, 1, 1, 1],
        [51, 360, 0.79, 190],
        [0.5, 6, 0.105, 1.996, 0.05]
    ),
    family!(
        "Кларнет",
        "clarinet reed woodwind духовые",
        71,
        [100, 3, 66, 2, 40, 4, 17, 3, 14, 2],
        [36, 330, 0.83, 155],
        [0.4, 3, 0.043, 2.99, 0.06]
    ),
    family!(
        "Гобой",
        "oboe reeds wind духовые",
        68,
        [58, 95, 89, 61, 24, 38, 21, 22, 10, 7],
        [39, 380, 0.72, 150],
        [1, 5, 0.055, 4, 0.07]
    ),
    family!(
        "Валторна",
        "brass horn медные духовые",
        60,
        [76, 87, 58, 33, 26, 17, 10, 7, 4, 4],
        [98, 340, 0.86, 300],
        [3.6, 3, 0.021, 2.001, 0.09]
    ),
    family!(
        "Орган",
        "organ drawbars pipe клавиши",
        16,
        [100, 75, 67, 44, 0, 37, 0, 34, 0, 0],
        [12, 410, 0.91, 120],
        [1.2, 0, 0.003, 6, 0.11]
    ),
    family!(
        "Хор",
        "choir vocal voice voices pad голоса",
        52,
        [100, 66, 23, 19, 33, 62, 38, 20, 10, 5],
        [221, 850, 0.77, 900],
        [8, 9, 0.063, 2.007, 0.05]
    ),
    family!(
        "Стекло",
        "glass bell crystal keys колокол",
        10,
        [100, 17, 8, 9, 6, 5, 4, 2, 3, 1],
        [7, 1220, 0.09, 1080],
        [3, 0.3, 0.003, 2.708, 0.38]
    ),
    family!(
        "Лид",
        "lead mono saw synth соло пила",
        81,
        [100, 54, 39, 30, 26, 22, 18, 16, 14, 12],
        [11, 240, 0.77, 190],
        [4, 4, 0.009, 2, 0.08]
    ),
    family!(
        "Пульс",
        "pulse square synth chip чип",
        80,
        [100, 9, 36, 6, 20, 3, 19, 2, 12, 1],
        [4, 160, 0.68, 105],
        [0, 0, 0, 3, 0.09]
    ),
    family!(
        "Пэд",
        "pad cloud atmosphere texture синт подклад",
        89,
        [100, 49, 32, 28, 21, 16, 17, 8, 8, 5],
        [340, 1450, 0.72, 1480],
        [11, 3, 0.027, 1.996, 0.10]
    ),
    family!(
        "Плак",
        "pluck synth short щипковый",
        98,
        [100, 72, 48, 23, 25, 11, 14, 7, 10, 4],
        [3, 230, 0.056, 245],
        [3.8, 0, 0.014, 2.025, 0.14]
    ),
    family!(
        "Волна",
        "motion synth evolving fm ambient волновой",
        91,
        [100, 25, 19, 33, 18, 24, 21, 9, 15, 6],
        [130, 690, 0.67, 1020],
        [6, 5, 0.012, 1.502, 0.16]
    ),
];

/// Spectral recipes change independent groups of harmonics, articulation and
/// resonant overtones. No random patches and no pitch offsets on the main voice.
const RECIPES: [(&str, [f32; 8]); 10] = [
    // slope, even gain, odd gain, resonance harmonic, resonance gain, onset, decay, secondary
    ("Лён", [-0.25, 0.85, 0.77, 2., 0.12, 1., 1., 0.82]),
    ("Янтарь", [0.07, 1.28, 0.63, 3., 0.22, 0.8, 1.28, 0.97]),
    ("Шёлк", [-0.38, 0.67, 1.18, 5., 0.25, 1.86, 1.55, 0.6]),
    ("Сланец", [0.24, 0.49, 1.05, 7., 0.31, 0.67, 0.78, 1.2]),
    ("Кедр", [0.06, 0.94, 1.41, 4., 0.37, 1.34, 0.67, 0.73]),
    ("Хром", [0.38, 1.12, 0.87, 8., 0.4, 0.59, 1.45, 1.32]),
    ("Иней", [-0.14, 0.56, 0.54, 6., 0.28, 1.17, 2., 1.9]),
    ("Охра", [0.14, 1.48, 1.06, 2., 0.51, 0.55, 0.57, 0.62]),
    ("Атлас", [-0.54, 1.21, 0.52, 3., 0.13, 2.25, 1.67, 0.92]),
    ("Кварц", [0.33, 0.74, 0.73, 10., 0.35, 0.91, 0.95, 1.61]),
];

const ART: [(&str, &str); 5] = [
    ("Соло", "solo natural clean чистый"),
    ("Мягкий", "soft muted warm dark тёплый"),
    ("Ток", "bright sharp attack яркий"),
    ("Дуэт", "wide detuned chorus хорус"),
    ("Прилив", "swell evolving motion long длинный"),
];
#[derive(Clone, Debug, Serialize)]
pub struct Instrument {
    pub id: u16,
    pub family: &'static str,
    pub name: String,
    pub tags: String,
    pub engine: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registers: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range_hz: Option<[f64; 2]>,
    /// Approximate General MIDI fallback. Not used for local playback.
    pub gm: u8,
}
fn parts(id: u16) -> (usize, usize, usize) {
    let idx = (id.clamp(1, SYNTH_COUNT as u16) - 1) as usize;
    (idx / 50, idx % 50 / 5, idx % 5)
}
pub fn instrument(id: u16) -> Instrument {
    localized_instrument(id, crate::language::english())
}
fn localized_instrument(id: u16, en: bool) -> Instrument {
    let label = |text: &'static str| crate::language::text(text, en);
    if let Some(recorded) = crate::acoustic::program(id) {
        return Instrument {
            id,
            family: label("Акустика"),
            name: label(&recorded.name).to_owned(),
            tags: format!(
                "{} {} acoustic sample multisample vsco акустика запись",
                recorded.tags,
                crate::language::text(&recorded.name, !en)
            ),
            engine: "VSCO 2 CE",
            registers: Some(recorded.zones.len()),
            range_hz: Some(recorded.extent()),
            gm: recorded.gm,
        };
    }
    let (a, b, c) = parts(id);
    let family = FAMILIES[a];
    Instrument {
        id,
        family: label(family.name),
        name: format!(
            "{} · {} / {}",
            label(family.name),
            label(RECIPES[b].0),
            label(ART[c].0)
        ),
        tags: format!(
            "{} {} {} {} {} {}",
            crate::language::text(family.name, !en),
            crate::language::text(RECIPES[b].0, !en),
            crate::language::text(ART[c].0, !en),
            family.tags,
            ART[c].1,
            match a {
                1 | 14 | 19 => "fm pm phase модуляция",
                6..=11 | 13 => "formant resonance форманты",
                2..=4 | 18 => "pluck string щипок",
                _ => "wavetable morph волна",
            }
        ),
        engine: label(match a {
            0 => "Затухающие гармоники",
            1 | 14 | 19 => "Фазовая модуляция",
            6..=11 | 13 => "Формантные фильтры",
            2..=4 | 18 => "Смещение щипка",
            16 => "Импульсная волна",
            12 => "Гармонические регистры",
            _ => "Смена спектра",
        }),
        gm: family.gm,
        registers: None,
        range_hz: None,
    }
}
pub fn catalog() -> Vec<Instrument> {
    let en = crate::language::english();
    (1..=SIZE as u16)
        .map(|id| localized_instrument(id, en))
        .collect()
}

#[derive(Clone, Debug)]
pub struct Patch {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub detune: f32,
    pub vibrato: f32,
    pub breath: f32,
    pub ratio: f32,
    pub level: f32,
    pub unison: f32,
    pub motion: f32,
    pub sparkle: f32,
    pub vibrato_rate: f32,
    pub spectrum: [f32; PARTIALS],
    pub body: [f32; PARTIALS],
    pub fm: f32,
    pub pure: bool,
    pub formants: Option<Formants>,
}
/// Three constant-centre resonances. The input oscillators follow the
/// actual EDO pitch while these resonances remain fixed in Hz.
#[derive(Clone, Debug)]
pub struct Formants {
    pub bands: [[f32; 3]; 3],
    pub mix: f32,
}
fn formants(family: usize, recipe: usize) -> Option<Formants> {
    let vowels = [
        [700., 1180., 2660.],
        [480., 890., 2410.],
        [360., 2140., 2800.],
        [830., 1480., 2950.],
        [525., 1620., 2480.],
        [420., 2380., 3060.],
        [295., 810., 2200.],
        [630., 1900., 2680.],
        [380., 1040., 2540.],
        [540., 2230., 3110.],
    ];
    let (centres, widths, mix) = match family {
        6 => ([228., 490., 1240.], [110., 150., 410.], 0.33),
        7 => ([460., 1110., 2720.], [220., 310., 690.], 0.35),
        8 => ([790., 1740., 3270.], [280., 440., 950.], 0.22),
        9 => ([415., 1330., 2520.], [220., 300., 610.], 0.30),
        10 => ([1000., 1480., 3100.], [410., 450., 840.], 0.42),
        11 => ([370., 765., 1440.], [350., 540., 680.], 0.43),
        13 => (vowels[recipe], [100., 145., 235.], 0.74),
        _ => return None,
    };
    let shift = if family == 13 {
        1.
    } else {
        0.87 + recipe as f32 * 0.03
    };
    let bands = std::array::from_fn(|i| {
        let freq = centres[i] * shift;
        let (sn, cs) = (TAU * freq / RATE as f32).sin_cos();
        let a = sn * widths[i] / (2. * freq);
        let k = 1. / (1. + a);
        [a * k, 2. * cs * k, (a - 1.) * k]
    });
    Some(Formants { bands, mix })
}
pub fn patch(id: u16) -> Patch {
    voiced_patch(id, Tone::default())
}
pub fn voiced_patch(id: u16, tone: Tone) -> Patch {
    let (i, r, a) = parts(id);
    let family = FAMILIES[i];
    let [attack, decay, sustain, release] = family.env;
    let [detune, vibrato, breath, ratio, level] = family.color;
    let ratio = match i {
        1 => [
            2.002, 3.985, 1.001, 2.994, 3.002, 5.997, 4.981, 2., 1.996, 3.496,
        ][r],
        14 => [
            1.414, 2.011, 2.401, 2.708, 3.022, 3.5, 4.235, 1.584, 2.949, 3.811,
        ][r],
        19 => [
            1.502, 2., 1.249, 2.5, 3.003, 1.125, 2.997, 1.75, 1.002, 4.125,
        ][r],
        _ => ratio,
    };
    let [tilt, even, odd, peak, boost, atk, dec, secondary] = RECIPES[r].1;
    let mut spectrum = [0.; PARTIALS];
    let mut body = [0.; PARTIALS];
    for (j, h) in spectrum.iter_mut().enumerate() {
        let harmonic = (j + 1) as f32;
        let base = if j < 10 {
            family.spectrum[j] / 100.
        } else {
            family.spectrum[8 + j % 2] / 100. * (10. / harmonic).powf(2.4)
        };
        let emph = if harmonic % 2. == 0. { even } else { odd };
        let shape = if j == 0 {
            base.max(0.78)
        } else {
            base * emph * harmonic.powf(tilt + [0., -0.64, 0.31, 0.09, -0.23][a])
        };
        let resonance = boost * (-(harmonic - peak).powi(2) / [1.2, 0.9, 1.8, 0.65, 2.][a]).exp();
        let mut amplitude = shape + resonance * [1., 0.35, 1.5, 0.93, 0.7][a];
        // Moving the plucking point changes which harmonics are suppressed.
        // The small residual represents excitation over a finite width.
        if j > 0 && matches!(i, 2..=4 | 18) {
            let pos = [
                0.185, 0.31, 0.42, 0.14, 0.245, 0.073, 0.46, 0.09, 0.375, 0.116,
            ][r] + [0., -0.024, -0.041, 0.019, 0.033][a];
            amplitude *= 0.15 + 1.23 * (TAU * 0.5 * harmonic * pos).sin().abs();
        }
        if i == 16 && j > 0 {
            let duty = [0.50, 0.33, 0.43, 0.21, 0.38, 0.12, 0.46, 0.28, 0.41, 0.16][r];
            amplitude =
                (TAU * 0.5 * harmonic * duty).sin().abs() * harmonic.powf(-0.88 + tilt) * 0.9
                    + amplitude * 0.36;
        }
        let slope = match i {
            0 => -0.37,
            1 => -0.36,
            2..=4 | 18 => -0.46,
            5 => -0.45,
            6 | 7 | 9..=11 | 13 => 0.24,
            14 => -0.32,
            15..=17 | 19 => -0.26,
            _ => -0.08,
        };
        let brightness = tone.brightness as f32 * 0.009;
        *h = amplitude * harmonic.powf(brightness);
        // A different partial rings on after the initial attack. The recipe
        // and articulation set its position, while the family sets its decay.
        let ringing = [2, 4, 3, 5, 6, 9, 7, 3, 2, 8][r];
        let focus = if j + 1 == ringing {
            [0.18, 0.12, 0.34, 0.23, 0.21][a]
        } else {
            0.
        };
        body[j] = *h * harmonic.powf(slope * [1., 1.4, 0.67, 1., 1.4][a])
            + focus * harmonic.powf(brightness);
    }
    let mut p = Patch {
        attack: ((attack * atk * [1., 1.75, 0.48, 1.24, 2.5][a] + [0., 5., 0., 0., 68.][a])
            .max(2.)
            * tone.attack as f32
            / 100000.)
            .clamp(0.001, 4.),
        decay: decay * dec * [1., 1.35, 0.72, 1.2, 1.75][a] / 1000.,
        sustain: (sustain * [1., 0.75, 0.71, 0.95, 1.15][a] + [0., 0., 0., 0.04, 0.18][a])
            .min(0.98),
        release: (release * [1., 1.14, 0.58, 1.27, 1.72][a] * tone.release as f32 / 100000.)
            .clamp(0.005, 2.5),
        detune: (detune + [0., 0.8, 0., 6., 2.][a])
            * (1. + r as f32 * 0.026)
            * tone.width as f32
            * 0.01,
        vibrato: vibrato * [1., 0.46, 0.82, 1., 1.4][a] * tone.vibrato as f32 * 0.01,
        vibrato_rate: 4.35 + 0.12 * r as f32 + i as f32 * 0.048,
        breath: breath * [1., 0.6, 1.55, 0.86, 1.12][a],
        ratio,
        level: (level * secondary * [1., 0.4, 1.2, 0.68, 0.85][a]).min(0.48),
        unison: if tone.width == 0 || (detune == 0. && a < 3) {
            0.
        } else {
            [0.18, 0.12, 0.085, 0.39, 0.24][a]
        },
        motion: [0., 0., 0.04, 0.11, 0.39][a],
        sparkle: [0.36, 0.18, 0.8, 0.54, 0.63][a],
        spectrum,
        body,
        pure: tone.pure,
        fm: match i {
            1 => 0.92,
            14 => 1.35,
            19 => 1.68,
            _ => 0.,
        } * secondary
            * [0.94, 0.56, 1.16, 0.87, 1.05][a],
        formants: formants(i, r),
    };
    if p.pure {
        p.spectrum = [0.; PARTIALS];
        p.spectrum[0] = 1.;
        p.body = p.spectrum;
        p.formants = None;
        p.fm = 0.;
        p.attack = 0.005;
        p.decay = 0.1;
        p.sustain = 1.;
        p.release = 0.052;
        p.vibrato = 0.;
        p.detune = 0.;
        p.unison = 0.;
    }
    p
}
pub fn describe(id: u16, tone: Tone) -> serde_json::Value {
    describe_in(id, tone, 12)
}
pub fn describe_in(id: u16, tone: Tone, edo: i32) -> serde_json::Value {
    if !tone.pure
        && let Some(program) = crate::acoustic::program(id)
    {
        return program.describe(tone);
    }
    let p = voiced_patch(id, tone);
    serde_json::json!({
        "engine":if tone.pure {crate::language::label("Синус")}else{instrument(id).engine},
        "attack_ms":p.attack*1000.,"decay_ms":p.decay*1000.,"sustain":p.sustain,"release_ms":p.release*1000.,
        "vibrato_cents":p.vibrato,"vibrato_hz":p.vibrato_rate,"unison_cents":p.detune,
        "onset_partials":p.spectrum,"held_partials":p.body,
        "partial_tuning":if p.pure {serde_json::Value::Null} else {partials::describe(edo,tone.partial_tuning,p.ratio)},
        "note":"Relative oscillator weights before filtering. The renderer limits partials in the high register."
    })
}
/// Tables indexed by powers of two. Partial count is chosen using the
/// highest fundamental in each octave, leaving headroom for modulation.
pub struct Tables {
    pub patch: Patch,
    pub waves: Vec<Box<[f32]>>,
    pub held: Vec<Box<[f32]>>,
    pub(crate) aligned: Option<partials::Spectrum>,
}
impl Tables {
    pub fn new(id: u16) -> Self {
        Self::voiced(id, Tone::default())
    }
    pub fn voiced(id: u16, tone: Tone) -> Self {
        Self::in_edo(id, tone, 12)
    }
    pub(crate) fn in_edo(id: u16, tone: Tone, edo: i32) -> Self {
        let mut patch = voiced_patch(id, tone);
        if tone.partial_tuning > 0 && !patch.pure {
            let aligned = Some(partials::Spectrum::new(
                &mut patch,
                edo,
                tone.partial_tuning,
            ));
            return Self {
                patch,
                waves: vec![],
                held: vec![],
                aligned,
            };
        }
        let mut waves = Vec::new();
        let mut held = Vec::new();
        for top in [1000., 2000., 4000., 8000., 16000.] {
            let mut wave = vec![0.; WAVE + 1];
            let mut body = vec![0.; WAVE + 1];
            let mut power = 0.;
            let mut body_power = 0.;
            for (j, amp) in patch.spectrum.iter().enumerate() {
                if top * (j + 1) as f32 > RATE as f32 * 0.45 {
                    break;
                }
                power += amp * amp;
                let sustain = patch.body[j];
                body_power += sustain * sustain;
                let phase = 0.46 * (j as f32 * 2.39).sin();
                for (k, v) in wave[..WAVE].iter_mut().enumerate() {
                    let harmonic = (TAU * k as f32 / WAVE as f32 * (j + 1) as f32 + phase).sin();
                    *v += amp * harmonic;
                    body[k] += sustain * harmonic;
                }
            }
            for v in &mut wave[..WAVE] {
                *v /= power.sqrt();
            }
            wave[WAVE] = wave[0];
            for v in &mut body[..WAVE] {
                *v /= body_power.sqrt();
            }
            body[WAVE] = body[0];
            held.push(body.into_boxed_slice());
            waves.push(wave.into_boxed_slice());
        }
        Self {
            patch,
            waves,
            held,
            aligned: None,
        }
    }
    pub fn band(hz: f32) -> usize {
        if hz <= 1000. {
            0
        } else if hz <= 2000. {
            1
        } else if hz <= 4000. {
            2
        } else if hz <= 8000. {
            3
        } else {
            4
        }
    }
}
#[inline]
pub fn lookup(table: &[f32], phase: f32) -> f32 {
    let ix = phase.min(0.99999994) * WAVE as f32;
    let k = ix as i32;
    let (a, b) = (table[k as usize], table[k as usize + 1]);
    a + (b - a) * (ix - k as f32)
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    #[test]
    fn unique_patches() {
        let mut names = HashSet::new();
        let mut spectra = HashSet::new();
        for ins in catalog() {
            assert!(names.insert(ins.name));
            if ins.registers.is_none() {
                assert!(spectra.insert(patch(ins.id).spectrum.map(f32::to_bits)));
            }
        }
        assert_eq!(names.len(), SIZE);
        assert_eq!(spectra.len(), SYNTH_COUNT);
    }
}
