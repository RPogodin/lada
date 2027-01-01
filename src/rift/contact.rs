//! Six short resonances excited by surface noise, tiny impacts and a
//! pressure pulse. Fixed seeds make every bounce reproducible. State lives
//! in the voice. The texture never runs as an independent pitched note.
use super::{Family, Patch};
use std::f32::consts::PI;

#[derive(Clone, Copy, Default)]
struct Band {
    ic1: f32,
    ic2: f32,
    c: [f32; 3],
    gain: f32,
    delta: f32,
}
impl Band {
    fn set(&mut self, freq: f32, loss: f32, gain: f32, rate: f32, frames: f32) {
        let w = (freq / rate).clamp(0.0001, 0.41);
        let g = (PI * w).tan();
        let k = 1. / (1. + g * (g + loss));
        self.c = [k, g * k, g * g * k];
        // White-noise driven band power grows with bandwidth. Compensate
        // when the note, output rate or damping changes.
        let level = gain * (loss / (g * k).max(0.00001)).sqrt().min(12.);
        self.delta = (level - self.gain) / frames;
    }
    #[inline(always)]
    fn tick(&mut self, inlet: f32) -> f32 {
        let d = inlet - self.ic2;
        let v1 = self.c[0] * self.ic1 + self.c[1] * d;
        let v2 = self.ic2 + self.c[1] * self.ic1 + self.c[2] * d;
        self.ic1 = 2. * v1 - self.ic1;
        self.ic2 = 2. * v2 - self.ic2;
        self.gain += self.delta;
        self.gain * v1
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Contact {
    bands: [Band; 6],
    width: f32,
    density: f32,
    flicker: f32,
    impulse: f32,
    last: f32,
}

pub(super) struct Shape {
    pub hz: f32,
    pub rate: f32,
    pub time: f32,
    pub lift: f32,
    pub edge: f32,
    pub air: f32,
    pub force: f32,
    pub resonance: f32,
    pub path: f32,
    pub join: f32,
    pub frames: f32,
}

const CENTRES: [[f32; 6]; 8] = [
    [146., 385., 903., 1907., 3683., 7305.],
    [446., 834., 1589., 2941., 5286., 9650.],
    [174., 295., 694., 1433., 2512., 5321.],
    [192., 497., 1076., 1850., 3460., 6965.],
    [383., 720., 1234., 2380., 3430., 8160.],
    [329., 642., 1312., 2397., 4720., 8000.],
    [100., 212., 540., 1267., 2319., 4751.],
    [269., 556., 1103., 2619., 3755., 7150.],
];
const COLOUR: [[f32; 6]; 8] = [
    [0.99, 0.90, 0.65, 0.74, 0.54, 0.28],
    [0.34, 0.51, 0.63, 0.66, 0.72, 0.50],
    [0.81, 0.66, 0.35, 0.46, 0.61, 0.32],
    [0.45, 0.72, 0.77, 0.51, 0.32, 0.14],
    [0.38, 0.54, 0.83, 0.77, 0.43, 0.14],
    [0.30, 0.52, 0.61, 0.84, 0.57, 0.16],
    [0.91, 0.87, 0.56, 0.39, 0.22, 0.11],
    [0.42, 0.44, 0.62, 0.69, 0.36, 0.15],
];
fn envelope(t: f32, decay: f32) -> f32 {
    if t < 0. || t > decay * 9. {
        0.
    } else {
        (1. - (-t * 3350.).exp()) * (-t / decay).exp()
    }
}
// Interpolate the measured energy into a fresh synthetic excitation.
// Highs drive the smaller resonances. The monitor never plays source PCM.
fn impulse(bands: &[i8; 32], t: f32) -> [f32; 2] {
    if !(0.0..10.).contains(&t) {
        return [0.; 2];
    }
    let i = t as usize;
    let x = t - i as f32;
    std::array::from_fn(|k| {
        let at = 12 + 2 * i + k;
        let a = f32::from(bands[at].max(0));
        let b = if i < 9 {
            f32::from(bands[at + 2].max(0))
        } else {
            0.
        };
        (a + (b - a) * x) / 127.
    })
}
impl Contact {
    pub fn shape(&mut self, p: &Patch, x: Shape) {
        let a = p.family.shell();
        let b = p.end().shell();
        let bright = x.edge;
        let mix = |list: [f32; 8]| list[a] + x.join * (list[b] - list[a]);
        let impact = p.punch * 0.01;
        let movement = p.motion * 0.01;
        let time = x.time;
        let softness = 1. - impact;
        let scale = (x.hz / 196.).powf(0.21).clamp(0.65, 1.56);
        let contact = [0.46, 0.24, 0.68, 0.18, 0.115, 0.091, 0.18, 0.16][a];
        let length = [0.053, 0.015, 0.013, 0.089, 0.136, 0.154, 0.013, 0.024][a];
        let hit = envelope(time, length * (0.59 + 0.69 * softness + 0.47 * x.air));
        let press = impact * x.force;
        let close = if x.lift > 0. {
            envelope(x.lift, 0.023 + 0.026 * x.air) * x.force * (time * 32.).min(1.) * x.resonance
        } else {
            0.
        };
        let scrape = if p.family == Family::Arc {
            0.94 * envelope(time - 0.006, 0.019)
                + 0.65 * envelope(time - 0.035, 0.031)
                + 0.32 * envelope(time - 0.083, 0.046)
                + (0.03 + 0.24 * ((time - x.lift) * 1.4).clamp(0., 1.))
                    * envelope(x.lift - 0.005, 0.021)
        } else if p.family == Family::Strike {
            0.71 * envelope(time - 0.012, 0.028)
                + 0.43 * envelope(time - 0.043, 0.018)
                + 0.29 * envelope(time - 0.097, 0.025)
        } else if p.family == Family::Pluck {
            0.61 * envelope(time - 0.0035, 0.021)
                + 0.37 * envelope(time - 0.022, 0.024)
                + 0.16 * envelope(time - 0.053, 0.020)
        } else {
            0.
        };
        let t = (x.path * 4.).min(4.);
        let corner = if (0.32..3.68).contains(&t) {
            let j = (t.round() as usize).clamp(1, 3);
            let d = |k: usize| (p.path[j - 1][k] - 2. * p.path[j][k] + p.path[j + 1][k]).abs();
            let at = t - j as f32;
            ((d(0) + d(1)) * 0.006).min(1.) / (1. + 78. * at * at)
        } else {
            0.
        };
        let turbulence = (0.026 + 0.077 * movement) * corner * (0.25 + 0.75 * x.air);
        let contact_noise = contact * (hit + scrape) * press;
        let glint = mix([0.013, 0.003, 0.001, 0.025, 0.045, 0.075, 0., 0.033])
            * (0.26 + 0.84 * x.air)
            * (1. - (-time * (14. + bright * 27.)).exp())
            * x.force;
        let body = contact_noise
            + glint
            + turbulence
            + close * mix([0.092, 0.023, 0.115, 0.021, 0.037, 0.034, 0.009, 0.016]);
        let stretch = 1. + (0.52 * bright - 0.23) + 0.38 * hit * impact;
        self.width = (0.27 + 0.63 * x.air) * mix([0.87, 0.95, 0.43, 0.70, 0.78, 0.85, 0.23, 0.61]);
        self.density =
            ((1150. + x.air * 4700. + 6250. * hit) * 48000. / x.rate).clamp(50., 19600.) / 48000.;
        self.impulse =
            mix([0.52, 0.62, 0.34, 0.21, 0.08, 0.23, 0.20, 0.27]) * (0.48 + 0.85 * movement);
        let grain = if let Some(v) = &p.imprint {
            let onset = impulse(&v[0], time * 100.);
            let hold = impulse(&v[1], (x.path * 1.5 - 0.5).clamp(0., 1.) * 9.);
            let attack = (0.33 + 0.9 * press) * envelope(time, 0.32);
            let sustain = x.join * 0.17 * (0.6 + 0.4 * x.air);
            [
                onset[0] * attack + hold[0] * sustain,
                onset[1] * attack + hold[1] * sustain,
            ]
        } else {
            [0.; 2]
        };
        for (i, d) in self.bands.iter_mut().enumerate() {
            let y = i as f32 * 0.20;
            let tune = CENTRES[a][i] + (CENTRES[b][i] - CENTRES[a][i]) * x.join;
            let colour = COLOUR[a][i] + (COLOUR[b][i] - COLOUR[a][i]) * x.join;
            let f = tune * scale * (1. + (stretch - 1.) * (0.46 + 0.54 * y));
            let damping = mix([0.33, 0.047, 0.19, 0.41, 0.19, 0.12, 0.65, 0.3]) * (0.90 + 0.42 * y);
            let tilt = (1. - 0.78 * y) + y * (bright * bright + 0.26 * x.air);
            let print = if let Some(bands) = &p.imprint {
                let j = (1.5 * (f.max(80.) / 80.).log2()).round().clamp(0., 11.) as usize;
                let [start, end] = bands.map(|v| f32::from(v[j]));
                (1. + (start + (end - start) * x.join) * 0.0071).clamp(0.18, 1.94)
            } else {
                1.
            };
            let extra = if i < 3 {
                0.14 * grain[0]
            } else {
                0.20 * grain[1]
            };
            d.set(
                f,
                damping,
                (colour * tilt * body + extra) * print,
                x.rate,
                x.frames,
            );
        }
    }
    #[inline]
    pub fn frame(&mut self, raw: f32, other: f32) -> [f32; 2] {
        let sign = if other.abs() < self.density {
            if other < 0. { -1. } else { 1. }
        } else {
            0.
        };
        self.flicker = self.flicker * 0.24 + sign;
        let texture =
            raw * (1. - self.impulse * 0.57) + self.impulse * (self.flicker - self.last) * 1.21;
        self.last = self.flicker;
        let mut mid = 0.;
        let mut side = 0.;
        for (i, h) in self.bands.iter_mut().enumerate() {
            let dir = if i & 1 == 0 { 1. } else { -1. };
            let v = h.tick(if i < 2 {
                raw
            } else {
                texture + dir * other * 0.33
            });
            mid += v;
            if i >= 2 {
                side += dir * v;
            }
        }
        [mid, side * self.width]
    }
}
