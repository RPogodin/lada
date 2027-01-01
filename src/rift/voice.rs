//! The core, stereo choir and struck modes share one phase bank. The
//! fundamental is always centred, follows the exact incoming pitch and is
//! never modulated by a material change. There are no samples or note maps.
use super::{
    Family, Patch,
    contact::{Contact, Shape},
    ensemble::{Colour, Ensemble},
};
use std::f32::consts::TAU;

#[path = "bass.rs"]
mod bass;
#[path = "brass.rs"]
mod brass;
#[path = "dispersion.rs"]
mod dispersion;
#[path = "particles.rs"]
mod particles;
#[path = "phase.rs"]
mod phase;
#[path = "strings.rs"]
mod strings;

const BODY: usize = 20;
const UNISON: usize = 12;
const ACCENTS: usize = BODY + UNISON + 8;
const N: usize = ACCENTS + 12;
const TICK: u64 = 32;
const TURN: f64 = 4294967296.;

// Four independent oscillators per group. Keeping each field contiguous
// lets LLVM evaluate the same polynomial across four modes on NEON or SSE.
// The phase accumulator remains exact and wraps once per 2^32 increments.
const LANES: usize = 4;
const GROUPS: usize = N / LANES;
const _: () = assert!(LANES * GROUPS == N);

#[inline(always)]
fn sine(phase: u32) -> f32 {
    // Fold one turn to [-1, 1] around the extrema. The odd Chebyshev fit
    // of sin(x*pi/2) is within 3e-7 including f32 evaluation and folding.
    let x = (phase.wrapping_add(1 << 30) as i32 as f32).abs() * (1. / 1073741824.) - 1.;
    let square = x * x;
    x * (std::f32::consts::FRAC_PI_2
        + square
            * (-0.645_963_4
                + square
                    * (0.079_688_475 + square * (-0.004_672_220_4 + square * 0.000_150_817_16))))
}

#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
struct Group {
    phase: [u32; LANES],
    inc: [u32; LANES],
    mid: [f32; LANES],
    side: [f32; LANES],
    mid_step: [f32; LANES],
    side_step: [f32; LANES],
}

impl Group {
    #[inline(always)]
    fn tick(&mut self, mid: &mut [f32; LANES], side: &mut [f32; LANES]) {
        for i in 0..LANES {
            let v = sine(self.phase[i]);
            self.phase[i] = self.phase[i].wrapping_add(self.inc[i]);
            self.mid[i] += self.mid_step[i];
            self.side[i] += self.side_step[i];
            mid[i] += v * self.mid[i];
            side[i] += v * self.side[i];
        }
    }
}

// A double notch on the unpitched layer leaves a narrow opening at the
// played frequency for the undetuned fundamental. The topology-preserving
// form remains bounded while a bend moves both sections together.
#[derive(Clone, Copy, Default)]
struct Centre {
    bands: [[f32; 2]; 2],
    c: [f32; 3],
}
impl Centre {
    const LOSS: f32 = 0.70;
    fn set(&mut self, step: f32) {
        let g = (std::f32::consts::PI * step.clamp(1e-6, 0.44)).tan();
        let k = 1. / (1. + g * (g + Self::LOSS));
        self.c = [k, g * k, g * g * k];
    }
    #[inline(always)]
    fn remove(&mut self, mut x: f32) -> f32 {
        let [a, b, c] = self.c;
        for [one, two] in &mut self.bands {
            let d = x - *two;
            let v = a * *one + b * d;
            let w = b * *one + c * d;
            *one = 2. * v - *one;
            *two += 2. * w;
            x -= Self::LOSS * v;
        }
        x
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Voice {
    bank: [Group; GROUPS],
    age: u64,
    velocity: f32,
    seed: u32,
    rate: f32,
    pub(crate) bpm: f32,
    travel: f32,
    beat: f32,
    orbit: f32,
    pub(crate) finger: Option<[f32; 2]>,
    pub(crate) expression: [f32; 2],
    pub(crate) charge: f32,
    trim: f32,
    trim_delta: f32,
    cycles: f64,
    lift: u32,
    fade: f32,
    decay: f32,
    breath: f32,
    breath_delta: f32,
    contact: Contact,
    ensemble: Ensemble,
    centre: Centre,
    dust: [f32; 2],
    noise_lp: [f32; 2],
    start: f32,
    last_step: f64,
}
impl Default for Voice {
    fn default() -> Self {
        Self {
            bank: [Group::default(); GROUPS],
            age: 0,
            velocity: 1.,
            seed: 1,
            rate: 48000.,
            bpm: 120.,
            travel: 0.,
            beat: 0.,
            orbit: 0.,
            finger: None,
            expression: [0.; 2],
            charge: 0.,
            trim: 1.,
            trim_delta: 0.,
            cycles: 0.,
            lift: 0,
            fade: 1.,
            decay: 1.,
            breath: 0.,
            breath_delta: 0.,
            contact: Contact::default(),
            ensemble: Ensemble::default(),
            centre: Centre::default(),
            dust: [0.; 2],
            noise_lp: [0.; 2],
            start: 0.,
            last_step: 0.,
        }
    }
}

// Level matching across materials, calibrated on taps, held notes and
// chords in four registers. The estimate is independent of velocity and
// voice count. A soft note stays soft even when a loud chord follows.
fn balance(p: &Patch) -> f32 {
    // Family order. Plucked starts have a high crest factor, while a
    // plucked ending removes much of the energy of a sustained sound.
    const START: [f32; 12] = [0., 0., -0.8, 0., 0.8, 1.8, 0., 0.3, 1., -1., -1.3, 0.3];
    const HOLD: [f32; 12] = [
        0.6, 0.6, 1.6, -0.2, -0.3, -0.25, -0.5, -0.3, -0.8, 0.1, 0.3, -0.3,
    ];
    let path: f32 = p
        .path
        .iter()
        .map(|[x, y]| 1.3 * (x - 50.) + 2. * (y - 50.))
        .sum();
    let colour = -0.2 * path - (p.bloom - 50.) + 0.8 * (p.motion - 50.) - 1.6 * (p.space - 50.);
    let db = START[p.family as usize] + HOLD[p.end() as usize] + 0.01 * colour - 0.22;
    (db.clamp(-3., 3.) * (std::f32::consts::LOG2_10 / 20.)).exp2()
}

fn rand(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed as i32 as f32 * (1. / 2147483648.)
}

const HARMONICS: [f32; BODY] = [
    1., 2., 3., 4., 5., 6., 7., 8., 9., 10., 11., 12., 13., 14., 15., 16., 18., 21., 25., 32.,
];

// Relative frequencies of the fast-decaying modes. They do not retune the core.
const RINGS: [[f32; 8]; 8] = [
    [1.413, 2.016, 2.328, 4.271, 5.886, 7.443, 11.743, 16.293],
    [2.009, 2.756, 4.083, 5.407, 6.964, 8.91, 13.26, 18.52],
    [2.001, 3.005, 4.014, 5.029, 6.05, 8.12, 12.31, 16.67],
    [1.996, 3.01, 4.02, 5.018, 6.034, 7.041, 8.04, 10.075],
    [2.006, 2.994, 3.991, 5.021, 5.982, 6.982, 8.033, 9.963],
    [2.001, 3.003, 4.005, 5.012, 6.022, 7.031, 8.044, 10.05],
    [1.999, 3., 3.996, 5.002, 7.009, 9.01, 12.04, 17.02],
    [2.002, 3.014, 4.023, 5.008, 6.022, 7.021, 8.03, 12.06],
];

#[inline]
fn peak(distance: f32) -> f32 {
    1. / (1. + distance * distance)
}
#[inline]
fn curve(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

// The recording contributes a broad spectral shape. Apply it only to
// overtones, before the usual energy compensation and Nyquist taper.
// Keep the fast path through factory scenes unchanged.
fn colour_modes(
    weights: &mut [f32; N],
    ratios: &[f32; N],
    hz: f32,
    tint: &[[i8; 32]; 2],
    phase: f32,
) {
    let curve: [f32; 12] = std::array::from_fn(|i| {
        let a = f32::from(tint[0][i]);
        let b = f32::from(tint[1][i]);
        ((a + (b - a) * phase) / 96.).exp2()
    });
    for (&ratio, weight) in ratios[1..].iter().zip(&mut weights[1..]) {
        if *weight == 0. {
            continue;
        }
        let x = (((hz * ratio).max(80.) / 80.).log2() * 1.5).clamp(0., 11.);
        let k = (x as usize).min(10);
        *weight *= curve[k] + (x - k as f32) * (curve[k + 1] - curve[k]);
    }
}

/// Two materials can share one phase bank. The pitched modes retain phase
/// throughout. Widely spaced modes trade places in a short energy dip so a
/// transition from metal to choir cannot sweep a loud partial across the ear.
struct Spectrum {
    weights: [f32; N],
    ratios: [f32; N],
    pan: [f32; N],
    scale: f32,
    noise: f32,
    edge: f32,
}
impl Spectrum {
    fn morph(&mut self, other: &Self, blend: f32) {
        let lerp = |x: f32, y: f32| x + (y - x) * blend;
        self.scale = lerp(self.scale, other.scale);
        self.noise = lerp(self.noise, other.noise);
        self.edge = lerp(self.edge, other.edge);
        for i in 0..N {
            let a = self.ratios[i];
            let b = other.ratios[i];
            self.pan[i] = lerp(self.pan[i], other.pan[i]);
            if (a - b).abs() < 0.032 * a.min(b) {
                self.ratios[i] = lerp(a, b);
                self.weights[i] = lerp(self.weights[i], other.weights[i]);
            } else {
                // Spread the changeovers over the note, independent of voice seed.
                let pivot = 0.36 + 0.28 * ((i * 17) % 23) as f32 / 22.;
                if blend < pivot {
                    self.weights[i] *= curve(1. - blend / pivot);
                } else {
                    self.ratios[i] = b;
                    self.weights[i] = other.weights[i] * curve((blend - pivot) / (1. - pivot));
                }
            }
        }
    }
}

impl Voice {
    pub fn new(
        p: &Patch,
        rate: f32,
        bpm: f32,
        seed: u32,
        vel: f32,
        (age, cycles): (u64, f64),
    ) -> Self {
        let mut seed = seed | 1;
        let mut v = Self {
            rate,
            bpm,
            age,
            cycles,
            travel: (age as f32 / (rate * p.seconds())).min(1.),
            beat: (age as f64 * bpm as f64 / (rate as f64 * 30.)).fract() as f32,
            orbit: (age as f64 * f64::from(particles::speed(bpm, p.motion)) / rate as f64)
                .rem_euclid(8.) as f32,
            velocity: vel.clamp(0., 1.).sqrt(),
            start: rand(&mut seed) * 1.58,
            ..Default::default()
        };
        // A consistent onset in the low end. Decorrelate only the upper
        // layers so two identical notes cannot randomly lose their bass.
        for i in 0..N {
            let phase = if i == 0 {
                0.
            } else if i < BODY {
                let scattering = 0.036 * rand(&mut seed);
                if p.family == Family::Bass {
                    // Phase lock the sub's first overtones. The even
                    // harmonics bring an asymmetric edge to the stroke.
                    if HARMONICS[i] as u32 & 1 == 0 {
                        0.23
                    } else {
                        0.
                    }
                } else {
                    (i as f32 * (i as f32 + 1.) * 0.023 + scattering).fract()
                }
            } else {
                0.5 + 0.47 * rand(&mut seed)
            };
            v.bank[i / LANES].phase[i % LANES] = (phase as f64 * TURN) as u32;
        }
        v.seed = seed;
        v.ensemble = Ensemble::new(v.start);
        v
    }

    /// Compare the actual modal envelopes without having to render a buffer.
    /// The caller is a preset browser, never the audio callback.
    pub(super) fn profile(p: &Patch, hz: f32, seconds: f32) -> [f32; 14] {
        let age = (seconds * 48000.).round() as u64;
        let mut v = Self::new(p, 48000., 120., 0x4a_75_6e_65, 0.76, (age, 0.));
        v.tune(p, f64::from(hz) / 48000.);
        let mut out = [0.; 14];
        let mut sum = 0.;
        let mut side = 0.;
        let mut rough = 0.;
        for bank in v.bank {
            for j in 0..LANES {
                let ratio = (bank.inc[j] as f32 * (48000. / TURN as f32)) / hz;
                let width = (bank.side_step[j] * TICK as f32).powi(2);
                let power = (bank.mid_step[j] * TICK as f32).powi(2) + width;
                // Split between neighbouring half-octave bands. A small
                // shift of an overtone should only move a little energy.
                let at = (1. + 2. * ratio.max(0.5).log2()).min(9.);
                let i = at as usize;
                let f = at - i as f32;
                out[i] += power * (1. - f);
                out[i + 1] += power * f;
                let detune = (ratio - ratio.round()).abs();
                rough += power * (detune * 5.).min(1.);
                sum += power;
                side += width;
            }
        }
        let norm = (0.008 + sum).sqrt();
        for x in &mut out[..10] {
            *x = x.sqrt() / norm;
        }
        out[10] = (sum.sqrt() * v.trim).sqrt();
        out[11] = side.sqrt() / norm;
        out[12] = rough.sqrt() / norm;
        out[13] = (v.breath_delta * TICK as f32 * 4.).clamp(0., 1.);
        out
    }

    /// Follow the actual envelope, including host hold, release and Bloom
    /// automation. The editor never has to guess a note's age from MIDI.
    pub(crate) fn cursor(&self) -> [f32; 2] {
        [self.travel, self.velocity * self.fade.sqrt()]
    }

    /// The release is driven by the key, including legato and sustain pedal.
    pub fn quiet(&self) -> bool {
        self.lift != 0 && self.fade < 0.00015
    }

    fn material(&self, p: &Patch, hz: f32, point: [f32; 2]) -> Spectrum {
        use Family::*;
        let share = match p.family {
            Pluck => return self.string(p, hz, point),
            Brass => return self.brass(p, hz, point),
            Bass => return self.bass(p, hz, point),
            Lead => return self.lead(p, hz, point),
            Prism | Flux => return self.particles(p, hz, point),
            Arc | Tide => return self.dispersion(p, hz, point),
            family => family as usize,
        };
        let dt = TICK as f32 / self.rate;
        let age = self.age as f32 / self.rate;
        let b = p.bloom * 0.01;
        let mut impact = p.punch * 0.01;
        if p.charge {
            impact += (1. - impact) * self.charge * 0.68;
        }
        let move_by = p.motion * 0.01;
        let vel = self.velocity;
        let slow = age * (0.32 + 0.83 * move_by) * TAU + self.start;
        let bow = slow.sin();
        let beat = self.beat * TAU;
        let pulse = (0.5 + 0.5 * beat.cos()).powi(3);
        let rhythm = curve((move_by - 0.57) * 2.5);
        let [light, lift] = point;
        let air = (lift * 0.01 + 0.07 * move_by * bow).clamp(0., 1.);
        let edge = (light * 0.01
            + 0.23 * (vel - 0.73)
            + 0.125 * move_by * (slow * 1.71).sin()
            + 0.27 * rhythm * (pulse - 0.45))
            .clamp(0., 1.);
        let t = age + dt * 0.60;
        let attack = [0.052, 0.023, 0.012, 0.116, 0.177, 0.433, 0.020, 0.074][share]
            * (1. - impact).powi(2)
            * (0.60 + 0.83 * b)
            + 0.0014;
        let opening = curve(t / attack);
        let percussive = matches!(p.family, Strike | Glass);
        let floor = [0.14, 0.035, 0.013, 0.72, 0.78, 0.87, 0.43, 0.82][share];
        let sustain = floor
            + (1. - floor)
                * b
                * match p.family {
                    Glass => 0.14,
                    Strike => 0.26,
                    _ => 0.35,
                };
        let decay = [0.36, 0.657, 0.51, 0.34, 0.50, 0.93, 0.63, 0.43][share] * (0.23 + b * b * 3.3);
        let struck = (-(t - attack).max(0.) / decay).exp();
        let body = match p.family {
            Strike => {
                let t1 = (t - attack).max(0.);
                // The up-front pressure and the ringing metal lose energy
                // independently. Soft starts can swell in after the impact.
                let snap = impact * impact;
                let rise = curve(t1 / (0.12 + 0.29 * b));
                struck * (1. - 0.45 * snap) * (0.9 + 0.1 * rise)
                    + 0.70 * snap * (-t1 / (0.034 + 0.02 * b)).exp()
            }
            Glass => {
                let t1 = (t - attack).max(0.);
                0.54 * struck + 0.46 * (-t1 / (0.038 + b * 0.16)).exp()
            }
            _ => struck,
        };
        let mut env = (sustain + (1. - sustain) * body) * opening;
        let pop = (-age / (0.014 + b * 0.041)).exp() * impact * vel;
        env *= 1. + 0.25 * pop;
        env *= 1. - 0.33 * rhythm * (1. - pulse) * curve(t * 14.);
        let release_time = self.lift as f32 / self.rate;
        let rebound = if self.lift == 0 {
            0.
        } else {
            // A quiet key-up exciter. Grow it from zero to avoid an edge
            // on a short tap and let the existing release envelope contain it.
            curve(release_time * 90.) * (-release_time * 12.).exp() * curve(age * 20.) * vel
        };
        let open = (0.18 + 0.82 * edge) * (0.7 + 0.3 * air);
        let brightness = (0.035 + open * open + 0.21 * pop + 0.10 * rebound).min(1.24);
        let cutoff = (1.14 + 19. * brightness).min((930. + 12700. * brightness) / hz + 0.72);
        let metal_life = [0.183, 0.69, 0.108, 0.11, 0.17, 0.16, 0.053, 0.12][share];
        let ring = (-age / (metal_life * (0.33 + 2.2 * b))).exp();
        let tail = [0.041, 0.10, 0.02, 0.09, 0.075, 0.083, 0.006, 0.067][share];
        let resonance = [0.42, 0.62, 0.19, 0.13, 0.11, 0.13, 0.11, 0.17][share]
            * (tail + (0.32 + 0.90 * impact) * ring + 0.41 * rebound)
            * (0.24 + 0.76 * edge)
            * (0.44 + 0.62 * vel);
        let drift = [
            0.0039, 0.0015, 0.0014, 0.0068, 0.0037, 0.0084, 0.0092, 0.0063,
        ][share]
            * (0.23 + air * 0.86 + move_by * 0.29);
        let choir = [0.19, 0.044, 0.082, 0.44, 0.44, 0.52, 0.29, 0.32][share] * (0.29 + air);
        // Lower path = rounded vowels, upper path = open, brighter vowels.
        // Leave the formants in Hz so moving the key does not move the mouth.
        let vowel = curve((t - 0.007) * 13.);
        let formant1 = 236. + edge * (578. - 129. * air) + move_by * 33. * bow + 66. * (1. - vowel);
        let formant2 =
            716. + 518. * edge + (1810. - 1140. * edge) * air + move_by * 67. * (slow * 1.6).cos()
                - 145. * (1. - vowel);
        let choir_band = (0.24 * hz).clamp(23., 114.);
        let vibrato = (age * TAU * (5.17 + 0.20 * self.start) + self.start * 1.78).sin()
            * curve((age - 0.071) * 4.3)
            * (0.31 + 0.69 * move_by);
        let shell = (1. + (hz / 165.).sqrt()) * 0.48;
        let bite = (edge + air * 0.58).min(1.0);
        let mut weights = [0.; N];
        let mut ratios = [0.; N];
        let mut pan = [0.; N];
        for (i, h) in HARMONICS.iter().copied().enumerate() {
            let band = peak((h - 1.) / cutoff);
            let f = hz * h;
            let even = i & 1 == 1;
            let shape = match p.family {
                Prism | Flux | Arc | Tide | Pluck | Brass | Lead | Bass => unreachable!(),
                Strike => {
                    // Most of the strike lives in noisy, inharmonic modes,
                    // underpinned by just a few pitched, slowly decaying bars.
                    let clang = 0.07 + 0.69 * peak((h - 2.) / 0.4) + 0.42 * peak((h - 5.) / 0.9);
                    let shell =
                        peak((f - 520. * shell) / 240.) + 0.85 * peak((f - 2010. * shell) / 690.);
                    (clang + shell * 0.44 * ring) * (0.29 + 0.71 * struck)
                }
                Glass => 0.021 + 0.045 * pop,
                Choir => {
                    let f1 = peak((f - formant1) / (63. + choir_band));
                    let f2 = peak((f - formant2) / (87. + choir_band));
                    let high = peak((f - 2530. - 530. * air) / (130. + choir_band));
                    (0.033 + f1 * 2.35 + f2 * 1.83 + high * 0.77)
                        * (0.65 + 0.30 * vowel)
                        * (1. + 0.081 * vibrato)
                }
                Pad => {
                    // Thin bands of light travel independently through
                    // the octaves. Leave space between the lower ones.
                    let octave = match h as usize {
                        2 => 1.18,
                        4 => 1.32,
                        8 => 1.49,
                        16 => 1.76,
                        32 => 1.2,
                        3 | 6 | 12 => 0.78,
                        _ => 0.28,
                    };
                    let band = peak((h - 2. - edge * (6. + 7. * air)) / (0.57 + 1.6 * edge));
                    let drift = (slow * (0.27 + h * 0.037) + h * 1.42).sin();
                    (octave * (0.42 + 0.69 * air) + 0.87 * band) * (0.60 + 0.38 * drift)
                }
            };
            let harmonic = shape * (1.14 + 0.72 * edge) * band / (h + 0.13);
            let root = [1.39, 0.96, 1.05, 0.94, 0.71, 0.99, 1.49, 1.08][share];
            weights[i] = if i == 0 {
                root * (1.12 - 0.39 * air)
            } else {
                harmonic * (0.63 + 0.64 * edge + 0.42 * air)
            };
            ratios[i] = h;
            pan[i] = if even { -0.21 } else { 0.21 } * air;
        }
        for j in 0..UNISON {
            let i = BODY + j;
            let k = 1 + j / 2;
            let sign = if j & 1 == 0 { -1. } else { 1. };
            let h = HARMONICS[k];
            let spread = curve((hz * h - 88.) / 134.);
            let detune = if p.family == Choir {
                drift * (0.94 + 0.59 * vibrato * sign + 0.21 * (slow * 1.75 + sign).sin())
            } else {
                drift * (0.81 + 0.091 * k as f32 + 0.13 * move_by * (slow * 0.81 + j as f32).sin())
            };
            ratios[i] = h * (1. + sign * detune);
            weights[i] = weights[k] * choir * spread;
            pan[i] = sign * (0.52 + 0.36 * air);
        }
        for (j, &r) in RINGS[share].iter().enumerate() {
            let i = BODY + UNISON + j;
            let distance = (j as f32 * 0.15) / (0.25 + 0.81 * edge);
            let bend = if p.family == Strike {
                (0.25 + 0.16 * j as f32) * impact * (-t / (0.012 + 0.008 * j as f32)).exp()
            } else {
                0.
            };
            ratios[i] = r * (1. + bend);
            weights[i] = resonance * peak(distance) * (1. - (1. - ring) * j as f32 * 0.09);
            match p.family {
                Strike => {
                    let k = j as f32;
                    let lick = 0.08 + 0.83 * impact * vel;
                    let level = [0.35, 0.29, 0.43, 0.65, 0.49, 0.38, 0.22, 0.19][j];
                    let decay = [0.08, 0.18, 0.085, 0.7, 0.18, 0.37, 0.21, 0.115][j];
                    let decay = (-age / ((0.42 + 1.23 * b) * decay)).exp();
                    weights[i] =
                        level * (0.29 + 0.81 * edge) * lick * (decay + 0.24 * rebound + 0.09 * air);
                    ratios[i] = r
                        * (1. + (0.027 + 0.087 * k) * impact * (-age / (0.013 + 0.003 * k)).exp());
                }
                Choir => {
                    let dir = if j & 1 == 0 { 1. } else { -1. };
                    ratios[i] = r * (1. + dir * 0.0026 * vibrato);
                    weights[i] = weights[j + 1] * (0.17 + 0.27 * air);
                }
                Glass => {
                    // A struck bar and a rim have uneven modal spacing.
                    // Give each mode its own loss and its own response to
                    // a soft mallet. Low modes keep beating after the hit.
                    let weights0 = [0.13, 0.84, 0.28, 0.68, 0.18, 0.43, 0.24, 0.15];
                    let tail = [0.51, 0.86, 0.16, 0.31, 0.075, 0.115, 0.053, 0.027];
                    let time = (0.28 + 1.72 * b) * tail[j];
                    let bright = 0.12 + 0.93 * edge + 0.36 * pop;
                    let first = 0.21 + 0.94 * impact;
                    let fade = (-age / time).exp();
                    weights[i] = weights0[j]
                        * bright
                        * first
                        * (0.17 + fade + 0.35 * rebound)
                        * (0.50 + 0.5 * air)
                        * (1. + 0.22 * (slow * 1.72 + r).sin());
                }
                _ => {}
            }
            pan[i] = if j & 1 == 1 { -0.67 } else { 0.67 } * (0.3 + air * 0.70);
        }

        // The extra modes are independent of the body. Stagger the
        // mechanical contact times and let each material lose energy at
        // a different rate. High modes can open again on a key release.
        let glint = curve((t - 0.008) * 55.) * (-t / (0.17 + b * 0.31)).exp();
        let strike = curve((t - 0.001) * 800.) * impact * (0.35 + 0.65 * vel);
        let gliss = (-age / (0.009 + 0.026 * b)).exp();
        let size = (hz / 185.).sqrt().clamp(0.53, 1.94);
        for j in 0..12 {
            let i = ACCENTS + j;
            let k = j as f32;
            let dir = if j & 1 == 0 { 1. } else { -1. };
            let t0 = t - ((j * 7) % 11) as f32 * 0.0015;
            let hit = curve(t0 * 720.) * (-t0.max(0.) / (0.015 + 0.006 * (11. - k))).exp();
            let h = [1., 2., 3., 4., 5., 6., 7., 8., 9., 10., 11., 12.][j];
            let breath = (slow * (0.24 + 0.091 * k) + 1.88 * k + self.start).sin();
            let f = [
                387., 801., 1373., 1951., 2341., 2735., 3210., 4070., 5006., 6413., 7762., 9167.,
            ][j] * size;
            let (r, g) = match p.family {
                Prism | Flux | Arc | Tide | Pluck | Brass | Lead | Bass => unreachable!(),
                Strike => {
                    // A dense travelling attack, then a soft bright halo.
                    if j == 0 {
                        (
                            1. + (1.63 + 1.69 * impact) * gliss,
                            (0.95 + 0.59 * impact) * strike * (-age / 0.063).exp(),
                        )
                    } else if j < 3 {
                        let drop = (-age / (0.030 + 0.025 * b)).exp();
                        let near = [0., 2.002, 4.004][j];
                        (
                            near * (1. + impact * drop * (0.83 + 1.70 * k)),
                            (1.10 - 0.24 * k) * strike * drop,
                        )
                    } else {
                        let slide = (-age / (0.022 + 0.005 * k)).exp();
                        let tail = 0.23 * glint * air + 0.17 * rebound;
                        (
                            f / hz * (1. + dir * (0.44 + 0.027 * k) * slide * impact),
                            (0.29 + 0.82 * bite)
                                * (0.39 * hit * strike + tail)
                                * peak((k - 5.) / 4.5),
                        )
                    }
                }
                Glass => {
                    let mode = [
                        1.004, 2.764, 3.989, 5.382, 6.1, 7.151, 8.948, 10.06, 13.173, 15.18, 18.31,
                        23.12,
                    ][j];
                    (
                        mode * (1. + dir * 0.0004 * breath * move_by),
                        (0.18 + 0.59 * bite)
                            * (0.73 * hit * strike + 0.58 * glint + 0.12 * rebound)
                            / (1. + 0.23 * k),
                    )
                }
                Choir => (
                    h * (1. + dir * drift * (1.92 + 0.47 * breath) + 0.0023 * vibrato),
                    (weights[j] * 0.41 + 0.092 * peak((h * hz - formant2) / 215.))
                        * (0.75 + 0.21 * breath),
                ),
                Pad => {
                    let pw = [1., 2., 3., 4., 6., 8., 12., 16., 3., 8., 9., 12.][j];
                    let glow = (0.52 + 0.47 * breath) * (0.42 + 0.58 * air);
                    let floating = if j < 4 {
                        weights[j] * 0.55
                    } else {
                        (0.90 + edge * 1.49) / (pw + 1.)
                    };
                    (
                        pw * (1. + dir * drift * (1.37 + 0.73 * breath)),
                        glow * floating,
                    )
                }
            };
            ratios[i] = r;
            weights[i] = g;
            pan[i] = dir * (0.48 + air * 0.41);
        }

        let level = [1.17, 1.15, 1.38, 0.94, 0.81, 0.74, 1.15, 0.79][share]
            * (1. - 0.24 * curve((hz - 450.) / 1550.));
        let trim = if percussive {
            1. + 0.42 * (1. - b) * (1. - b) - 0.07 * b
        } else {
            1. - 0.14 * air
        };
        let jet = [0.32, 0.117, 0.256, 0.17, 0.12, 0.113, 0.086, 0.165][share];
        let hiss = [0.022, 0.007, 0.003, 0.028, 0.051, 0.062, 0.001, 0.027][share];
        let noise = (jet * pop + hiss * air + 0.027 * rebound) * env * (0.20 + 0.93 * edge);
        let scale = env * level * trim * (1. + rhythm * 0.14);
        Spectrum {
            weights,
            ratios,
            pan,
            scale,
            noise,
            edge,
        }
    }
    fn tune(&mut self, p: &Patch, step: f64) {
        let t = self.travel;
        self.orbit += particles::speed(self.bpm, p.motion) * TICK as f32 / self.rate;
        if self.orbit >= 8. {
            self.orbit -= 8.;
        }
        // Integrate progress so turning Bloom never sends a note backwards.
        self.travel = (t + TICK as f32 / (self.rate * p.seconds())).min(1.);
        let hz = (step as f32 * self.rate).max(0.1);
        let point = self.finger.unwrap_or_else(|| {
            let [x, y] = p.at(t);
            let [pressure, slide] = self.expression;
            // Move towards the edge in proportion to the headroom on that
            // side. This preserves the drawing even under full pressure.
            // The same transform drives the light in rift-stage.js.
            let room = if slide >= 0. { 100. - x } else { x };
            [x + room * 0.68 * slide, y * (1. - pressure * 0.62)]
        });
        let start = p.family;
        let end = p.end();
        let destination = Patch { family: end, ..*p };
        let m = curve((t - 0.045) / 0.88);
        let Spectrum {
            mut weights,
            mut ratios,
            mut pan,
            scale,
            noise,
            edge,
        } = if end == start || m == 0. {
            self.material(p, hz, point)
        } else if m == 1. {
            self.material(&destination, hz, point)
        } else {
            let mut first = self.material(p, hz, point);
            let last = self.material(&destination, hz, point);
            first.morph(&last, m);
            first
        };
        if p.charge && self.charge > 0. {
            // A short, moving band of existing partials opens with a run.
            // Keep the root outside the filter and run the same energy
            // balance and anti-aliasing path as a single strike.
            let seconds = self.age as f32 / self.rate;
            let burst = (-seconds * 8.6).exp();
            let heat = self.charge * (0.12 + 0.88 * burst);
            // The upper resonances of a sub are far below a lead's.
            // Keep the focus inside its useful partials as pressure builds.
            let low = if p.family == Family::Bass || p.end() == Family::Bass {
                1.
            } else {
                0.
            };
            let peak_harmonic = 4. + (21. - 16. * low) * self.charge;
            let band = (510. + 3380. * self.charge * self.charge + hz.min(640.) * 1.8)
                .min(peak_harmonic * hz)
                * (0.61 + 0.49 * burst);
            let inverse_width = 3.4 / band;
            for i in 1..N {
                let from_key = curve((ratios[i] - 1.16) * 2.8);
                let centre = peak((hz * ratios[i] - band) * inverse_width);
                weights[i] *= 1. + heat * from_key * (0.225 + (3.4 - 1.55 * low) * centre);
            }
        }
        if let Some(resonances) = &p.ringing {
            // Reserve at most the eight existing metallic voices. Keep the
            // core, unison, pitch wheel and upper-frequency taper intact.
            let elapsed = self.age as f32 * 1000. / self.rate;
            let reach = 0.26 + 0.71 * edge + 0.32 * point[1] * 0.01;
            let force = 0.22 + 0.78 * self.velocity;
            for (part, rings) in resonances.iter().enumerate() {
                for (j, &[cents, level, decay]) in rings.iter().enumerate() {
                    if level == 0 {
                        continue;
                    }
                    let i = BODY + UNISON + 4 * part + j;
                    let env = if part == 0 {
                        let time = (decay as f32 * (0.81 + p.bloom * 0.012)).clamp(22., 1580.);
                        (-elapsed / time).exp() * (1. - 0.62 * m) * (0.39 + 0.57 * p.punch * 0.01)
                    } else {
                        m * (0.22 + 0.28 * (decay as f32 * 0.002).min(1.).sqrt())
                    };
                    let blend = if cents.abs_diff(1200) < 34 { 0.91 } else { 1.8 };
                    weights[i] = (level as f32 * 0.01).sqrt() * blend * reach * env * force;
                    ratios[i] = (cents as f32 / 1200.).exp2();
                    pan[i] = if i % 2 == 0 { 0.32 } else { -0.32 };
                }
            }
        }
        if let Some(tint) = &p.imprint {
            colour_modes(&mut weights, &ratios, hz, tint, m);
        }
        // Compensate for spectral density. Fade modes before Nyquist and
        // progressively collapse the low end to mono, even on wide patches.
        let mut energy = 0.;
        let first = self.last_step == 0.;
        let target = balance(p);
        if first {
            self.trim = target;
        }
        self.trim_delta = (target - self.trim) / TICK as f32;
        for i in 0..N {
            let ratio = ratios[i] as f64;
            let inc = step * ratio;
            let f = hz * ratios[i];
            let rolloff = if i == 0 {
                1.
            } else {
                curve((16600. - f) / 5700.) * (0.67 + 0.33 * peak(f / 4800.))
            };
            if i != 0 && ratios[i] < 1.24 {
                // A pitched fall may approach the played key at its end.
                // Fade the moving mode before it can pull the pitch.
                weights[i] *= curve(((ratios[i] - 1.).abs() - 0.026) / 0.146);
            }
            weights[i] *= curve((0.489 - inc as f32) / 0.094) * rolloff;
            pan[i] *= if i == 0 { 0. } else { curve((f - 135.) / 187.) };
            energy += weights[i] * weights[i] * (1. + pan[i] * pan[i]);
            let h = &mut self.bank[i / LANES];
            let j = i % LANES;
            if first {
                h.phase[j] = h.phase[j].wrapping_add(((self.cycles * ratio).fract() * TURN) as u32);
            }
            h.inc[j] = (inc.min(0.49) * TURN + 0.5) as u32;
        }
        self.last_step = step;
        self.centre.set(step as f32);
        let trim = self.ensemble.set(
            p,
            Colour {
                hz,
                rate: self.rate,
                join: m,
                air: point[1] * 0.01,
                edge,
                age: (self.age as f32 + TICK as f32 * 0.55) / self.rate,
                phase: self.start,
                level: scale,
                frames: TICK as f32,
            },
        );
        let gain = scale * trim / (0.24 + energy).sqrt();
        for i in 0..N {
            let g = weights[i] * gain;
            let h = &mut self.bank[i / LANES];
            let j = i % LANES;
            h.mid_step[j] = (g - h.mid[j]) / TICK as f32;
            h.side_step[j] = (g * pan[i] - h.side[j]) / TICK as f32;
        }
        self.contact.shape(
            p,
            Shape {
                hz,
                rate: self.rate,
                time: (self.age as f32 + TICK as f32 * 0.55) / self.rate,
                edge,
                air: point[1] * 0.01,
                path: if self.finger.is_some() { 0. } else { t },
                join: m,
                resonance: scale.min(1.),
                force: self.velocity,
                lift: self.lift as f32 / self.rate,
                frames: TICK as f32,
            },
        );
        self.breath_delta = (0.39 * noise - self.breath) / TICK as f32;
        self.noise_lp = [
            (1600. / self.rate).min(0.5),
            ((4400. + 22800. * edge) / self.rate).min(0.93),
        ];
    }

    #[inline]
    pub fn frame(&mut self, patch: &Patch, step: f64, off: bool) -> [f32; 2] {
        if off {
            if self.lift == 0 {
                let speed = if patch.charge {
                    1. + 0.85 * self.charge
                } else {
                    1.
                };
                self.decay = (-9. * speed / (patch.release() * self.rate)).exp();
            }
            self.lift = self.lift.saturating_add(1);
            self.fade *= self.decay;
        }
        if self.age & (TICK - 1) == 0 || self.last_step == 0. {
            self.tune(patch, step);
            // Integrate tempo changes instead of restarting a pulse on
            // every tempo change from the host.
            self.beat = (self.beat + TICK as f32 * self.bpm / (30. * self.rate)).fract();
        }
        let mut m = [0.; LANES];
        let mut s = [0.; LANES];
        for g in &mut self.bank {
            g.tick(&mut m, &mut s);
        }
        let mut mid = m.into_iter().sum::<f32>();
        let mut side = s.into_iter().sum::<f32>();
        let [body, spread] = self.ensemble.frame();
        side += spread;
        self.breath += self.breath_delta;
        let jet = rand(&mut self.seed);
        self.dust[0] += self.noise_lp[0] * (jet - self.dust[0]);
        self.dust[1] += self.noise_lp[1] * (jet - self.dust[1]);
        let [contact, width] = self.contact.frame(jet, rand(&mut self.seed));
        mid += self
            .centre
            .remove(body + (self.dust[1] - self.dust[0]) * self.breath + contact);
        side += width;
        side *= 0.88;
        self.age += 1;
        // Tame coincident overtones on a hard strike before mixing voices.
        // Apply the same gain to both channels to keep the image still.
        let peak = mid.abs() + side.abs();
        let knee = 1.62;
        let level = if peak > knee {
            let over = peak - knee;
            (knee + over / (1. + over * 1.72)) / peak
        } else {
            1.
        };
        self.trim += self.trim_delta;
        let gain = self.fade * level * self.trim;
        [mid * gain, side * gain]
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn drawing_and_velocity_do_not_retune_the_root_or_fold_upper_modes() {
        for scene in crate::rift::catalog() {
            for (rate, hz) in [(44100., 5816.45), (48000., 113.271), (96000., 30.87)] {
                let step = hz / rate;
                let mut v = super::Voice::new(&scene.patch, rate as f32, 127., 29, 0.81, (0, 0.));
                for (time, point) in [
                    (0., [100., 100.]),
                    (0.25, [0., 0.]),
                    (0.5, [70., 43.]),
                    (1., [97., 80.]),
                ] {
                    v.age = (time * scene.patch.seconds() * v.rate) as u64;
                    v.travel = time;
                    v.finger = Some(point);
                    v.tune(&scene.patch, step);
                    let actual = f64::from(v.bank[0].inc[0]) / super::TURN;
                    assert!(
                        (actual - step).abs() <= 0.501 / super::TURN,
                        "{}",
                        scene.name
                    );
                    // The taper must close before a partial reaches Nyquist.
                    for bank in v.bank {
                        for i in 0..super::LANES {
                            if f64::from(bank.inc[i]) / super::TURN >= 0.48901 {
                                assert_eq!(bank.mid_step[i], 0., "{}", scene.name);
                                assert_eq!(bank.side_step[i], 0., "{}", scene.name);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn softening_a_pluck_damps_its_tail_and_loud_brass_opens_its_upper_band() {
        let scale = |p: &super::Patch, t: u64| {
            let v = super::Voice::new(p, 48000., 120., 104, 0.94, (t, 0.));
            v.string(p, 146., p.at(v.travel)).scale
        };
        let soft = crate::rift::preset(18).unwrap().patch;
        let mut hard = soft;
        hard.punch = 96.;
        assert!(scale(&soft, 12000) < scale(&hard, 12000) * 0.68);
        let p = crate::rift::preset(25).unwrap().patch;
        let high_band = |velocity| {
            let v = super::Voice::new(&p, 48000., 120., 75, velocity, (4700, 0.));
            let out = v.brass(&p, 143., [69., 50.]);
            out.weights[8..super::BODY]
                .iter()
                .map(|x| x * x)
                .sum::<f32>()
        };
        assert!(high_band(0.9) > high_band(0.31) * 2.);
    }

    #[test]
    fn oscillator_folds_continuously_at_the_extrema() {
        let mut max_error = 0.0f64;
        for i in 0u32..=65535 {
            for j in [0, 32767, 65535] {
                let p = (i << 16) + j;
                let x = (p as f64 / super::TURN * std::f64::consts::TAU).sin();
                let error = (x - f64::from(super::sine(p))).abs();
                max_error = max_error.max(error);
            }
        }
        assert!(max_error < 3e-7, "{max_error}");
    }
}
