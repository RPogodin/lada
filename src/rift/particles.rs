//! Two synthetic materials. Prism splits the upper voice into moving
//! clusters, Flux sends a pressure pulse through a pair of resonant bands.
//! They use the normal phase bank, including its pitch and alias guards.
use super::{BODY, Family, HARMONICS, N, Patch, Spectrum, TAU, TICK, Voice, curve, peak};

pub(super) fn speed(bpm: f32, motion: f32) -> f32 {
    let free = 0.41 + motion * 0.018;
    free + (bpm / 60. - free) * curve((motion - 48.) / 26.)
}

impl Voice {
    pub(super) fn particles(&self, p: &Patch, hz: f32, point: [f32; 2]) -> Spectrum {
        let age = (self.age as f32 + TICK as f32 * 0.5) / self.rate;
        let release = self.lift as f32 / self.rate;
        let punch = p.punch * 0.01;
        let length = p.bloom * 0.01;
        let motion = p.motion * 0.01;
        let force = self.velocity;
        let air = point[1] * 0.01;
        let prism = p.family == Family::Prism;
        let phase = self.orbit * TAU;
        let sweep = (self.orbit * (TAU * 0.5) + self.start).sin();
        let pulse = (0.5 + 0.5 * (phase * 2.).cos()).powi(4);
        let gate = curve((motion - 0.60) * 2.5);
        let edge = (point[0] * 0.01
            + 0.25 * (force - 0.77)
            + 0.11 * motion * sweep
            + 0.24 * gate * (pulse - 0.31))
            .clamp(0., 1.);
        let press = punch * force;
        let soft = (1. - punch).powi(3);
        let attack = 0.0014 + soft * (0.06 + 0.24 * length);
        let enter = curve(age / attack);
        let front = (age - attack).max(0.);
        let crack = (-front / (0.009 + 0.028 * length)).exp() * press;
        let body = (-front / (0.11 + 0.58 * length)).exp();
        let ring = curve(release * 93.) * (-release * 8.).exp() * force;
        let mut out = Spectrum {
            weights: [0.; N],
            ratios: [1.; N],
            pan: [0.; N],
            edge,
            noise: 0.,
            scale: 1.,
        };
        if prism {
            // The core remains audible between particles, even under a
            // single very short tap. Keep the centre frequencies related to
            // the played key, with the brightest octave receding first.
            for (i, h) in HARMONICS.iter().copied().enumerate() {
                let open = 0.68 + 12. * edge * edge;
                let bell = match i {
                    0 => 1.15,
                    1 => 0.62,
                    2 => 0.22,
                    3 => 0.50,
                    7 => 0.28,
                    15 => 0.11,
                    _ => 0.048,
                };
                out.ratios[i] = h;
                out.weights[i] = if i == 0 {
                    bell * (1. - 0.42 * air)
                } else {
                    bell * (0.16 + 1.15 * edge + crack)
                        * peak((h - 1.) / open)
                        * (0.74 + 0.26 * (phase * 0.25 + 4.17 * h).cos())
                };
            }
            // Eight streams of four partials. A stream picks a new cluster
            // only in the silent gap between its windows. Consecutive peaks
            // rock from one side to the other without moving the bass.
            for j in 0..8 {
                let k = j as f32;
                let rate = [1., 1., 2., 2., 3., 3., 4., 4.][j];
                let tick = self.orbit * rate + k * 0.375;
                let x = tick.fract();
                let order = (tick as usize + j * 3) & 7;
                let h = [2., 4., 3., 8., 4., 6., 2., 12.][order];
                let on = 0.13 - motion * 0.094;
                let window =
                    curve((x - 0.02) / on) * (1. - curve((x - on) / (0.87 - 0.4 * motion)));
                let reach = 0.65 + (2.31 + 1.16 * air) * edge;
                let lit = (0.16 + 0.87 * air)
                    * (0.19 + edge * 0.95)
                    * (0.46 + window.powi(2) * (1.12 + 1.92 * motion))
                    * window;
                let gain = lit
                    * peak((h - 1.) / (reach * 2.5))
                    * (0.56 + 0.49 * (phase * 0.125 + k * 3.49).cos().abs());
                let dir = if j & 1 == 0 { 1. } else { -1. };
                let spin = dir * (0.30 + 0.48 * air) * (0.78 + 0.22 * (k + phase * 0.25).cos());
                for partial in 0..4 {
                    let i = BODY + j * 4 + partial;
                    let ratio = h * [1., 1., 2., 3.][partial];
                    let flutter = dir * (0.0007 + 0.0032 * air) * [0.21, -1., 1.4, -1.7][partial];
                    let gleam = (0.82 - x) * (0.006 + 0.041 * motion);
                    out.ratios[i] = ratio * (1. + flutter + if partial >= 2 { gleam } else { 0. });
                    out.weights[i] = gain
                        * [0.65, 0.42, 0.31, 0.17][partial]
                        * (0.82 + 0.15 * body + 0.48 * ring);
                    out.pan[i] = spin * [0.87, -0.83, 0.76, 1.][partial];
                }
            }
            out.noise = (0.137 * crack + 0.034 * air * edge + 0.06 * ring) * enter;
            out.scale = enter
                * (0.65 + 0.32 * body + 0.2 * crack)
                * (0.94 - 0.09 * air)
                * (1. - 0.25 * gate * (1. - pulse));
        } else {
            // A narrow moving passband opens after the pressure wave. The
            // spectral centre moves continuously across *fixed* harmonics.
            let drive = (0.68 + 0.3 * motion) * (0.1 + edge);
            let fire = (-front / (0.022 + 0.084 * length)).exp();
            let cutoff = (3.15 + 13.4 * edge * edge + 5.3 * air) * (1. + 0.34 * crack);
            let mouth = (255. + 1650. * edge.powi(2) + 880. * air) * (1. + 0.24 * fire);
            let first = 2.2 + 11.7 * edge * edge + 3.6 * air + 0.71 * motion * sweep;
            for (i, h) in HARMONICS.iter().copied().enumerate() {
                let comb = (h * (0.53 + 1.91 * air - 0.35 * edge)).sin().abs();
                let bar = peak((h - first) / (0.37 + 0.84 * air));
                let throat = peak((hz * h - mouth) / (100. + 346. * air));
                let density = 0.50 + drive * (0.89 + 1.4 * comb);
                let smooth = peak((h - 1.) / cutoff);
                let low = if i & 1 == 0 { 1.1 } else { 0.57 + 0.22 * edge };
                out.ratios[i] = h;
                out.weights[i] = if i == 0 {
                    1.62 - 0.41 * air
                } else {
                    let resonance = bar * (0.6 + 2.1 * drive) + 1.44 * throat * (0.32 + drive);
                    low * smooth * (density / h + resonance * (0.32 + 0.66 * drive))
                };
            }
            // The mechanism emits a short downward chirp, a scattering of
            // metallic sidebands and a quieter upward echo on key release.
            let speed = 0.013 + 0.032 * length;
            let burst = (-front / speed).exp();
            let piston = (age * TAU * (3.25 + motion * 7.75) + self.start).sin();
            for j in 0..16 {
                let k = j as f32;
                let dir = if j & 1 == 0 { 1. } else { -1. };
                let start = 0.0015 * ((j * 7) % 11) as f32;
                let strike = curve((front - start) * 600.) * press;
                let i = BODY + j;
                let h = HARMONICS[j];
                if j < 4 {
                    let down = burst * (1.15 + 0.88 * k + 1.4 * edge);
                    out.ratios[i] = h * (1. + down + ring * (0.81 - 0.11 * k));
                    out.weights[i] = (0.93 - 0.17 * k) * (strike * fire + 0.29 * ring);
                } else {
                    let gap = 0.35 + air * (0.47 + 0.25 * motion);
                    let bar = peak((h - cutoff * 1.12) / (1.57 + 3. * air));
                    out.ratios[i] = h + dir * (gap * fire + 0.27 * burst * k);
                    out.weights[i] =
                        (0.6 * fire * strike + 0.22 * ring) * (0.32 + bar * 1.38) * (0.3 + drive);
                }
                out.pan[i] = dir * (0.18 + 0.56 * air);
                let q = i + 16;
                out.ratios[q] = h * (1. + dir * (0.0014 + 0.0031 * air) * (0.66 + 0.27 * piston));
                out.weights[q] =
                    out.weights[j] * (0.12 + 0.38 * air) * curve((h * hz - 123.) / 165.);
                out.pan[q] = -dir * (0.4 + 0.27 * air);
            }
            out.noise = enter * (0.21 * crack + 0.024 * air + 0.09 * ring);
            out.scale = enter
                * (0.51 + 0.19 * length + 0.37 * body + 0.19 * crack)
                * (1.15 - 0.11 * air)
                * (1. - 0.44 * gate * (1. - pulse));
        }
        out.scale *= 1. - 0.19 * curve((hz - 429.) / 2040.);
        out
    }
}
