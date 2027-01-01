//! A centred sub and a bank of upper partials that follows the key.
//! The low sine stays in tune under the falling knock. On a low key
//! a little of its energy goes into a consecutive group of harmonics
//! that can still fit through a small loudspeaker.
use super::{ACCENTS, BODY, HARMONICS, N, Patch, Spectrum, TAU, TICK, Voice, curve, peak};

impl Voice {
    pub(super) fn bass(&self, p: &Patch, hz: f32, point: [f32; 2]) -> Spectrum {
        let age = (self.age as f32 + TICK as f32 * 0.61) / self.rate;
        let release = self.lift as f32 / self.rate;
        let vel = self.velocity;
        let b = p.bloom * 0.01;
        let punch = p.punch * 0.01;
        let motion = p.motion * 0.01;
        let force = punch * vel;
        let turn = TAU * self.beat;
        let pulse = (0.5 + 0.5 * turn.cos()).powi(3);
        let gate = curve((motion - 0.60) * 2.85) * curve(age * 19.);
        let sweep = TAU * (0.28 + 0.63 * motion) * age + self.start;
        let drift = sweep.sin() * motion;
        let air = (point[1] * 0.01 + 0.066 * drift).clamp(0., 1.);
        let edge = (point[0] * 0.01
            + 0.25 * (vel - 0.78)
            + 0.085 * motion * (sweep * 1.32).cos()
            + gate * 0.37 * (pulse - 0.40))
            .clamp(0., 1.);
        let pressure = force * (-age / (0.016 + b * 0.031)).exp();
        let kick = curve((force - 0.21) * 1.57) * (1. - 0.62 * air);
        let rise = 0.0007 + 0.037 * (1. - punch).powi(3);
        let fall = (-(age - rise).max(0.) / (0.094 + 1.79 * b * b)).exp();
        let tail = 0.21 + 0.46 * b + 0.15 * air;
        let amp = curve(age / rise)
            * (tail + (1. - tail) * fall + 0.31 * pressure)
            * (1. - 0.40 * gate * (1. - pulse));
        let shift = curve((127. - hz) / 86.);
        let low = curve((244. - hz) / 149.);
        let hard = curve((edge - 0.20) * 1.21) * (0.54 + 0.46 * kick);
        let width = curve((air - 0.14) * 1.74) * (0.64 + 0.36 * motion);
        let mut out = Spectrum {
            weights: [0.; N],
            ratios: [1.; N],
            pan: [0.; N],
            scale: amp
                * (1.12 + 0.102 * low + 0.36 * (1. - b).powi(2) - 0.17 * air + 0.084 * gate
                    - 0.16 * hard)
                * (1. - 0.27 * curve((hz - 395.) / 1550.)),
            noise: amp
                * (0.031 + 0.125 * edge)
                * (pressure + 0.076 * air + 0.085 * curve(release * 200.) * (-release * 62.).exp()),
            edge,
        };
        // Odd drive and a bias-dependent even response share one set of
        // harmonic phases. This avoids wave shaping above Nyquist.
        out.weights[0] = 1.23 - 0.32 * air;
        let bite = edge * (0.42 + 0.58 * vel);
        let bias = 0.14 + 0.47 * (1. - air) + 0.24 * drift;
        let amount = 0.06 + 0.52 * bite + 0.32 * force + 0.31 * pressure;
        let knee = 2.27 + 17. * edge * edge + 4.7 * pressure + 3.8 * air;
        let frequency = 620. + 2700. * edge * edge + 3080. * pressure;
        let focus = 2.45 + bite * bite * (8.5 + 7. * air) + 1.77 * pressure + 0.72 * drift;
        let upper = shift
            * (0.089 + 0.113 * force)
            * (1. - 0.72 * air)
            * (0.74 + 0.32 * (-age / (0.1 + 0.48 * b)).exp());
        let centre = 202. + 52. * force + 44. * edge;
        let slope = 1. / (85. + 36. * force);
        for (i, &h) in HARMONICS.iter().enumerate().skip(1) {
            let f = h * hz;
            let odd = (h as u32 & 1) != 0;
            let weight = if odd { 1. } else { bias };
            let band = peak((h - focus) / (0.61 + 0.61 * air + 0.44 * bite));
            let roll = peak((f / frequency).powi(2)) * peak((h / knee).powi(2));
            let gain = (1.65 * weight * amount + band * (1.75 * bite + 0.55 * pressure))
                * (0.62 + 0.67 * bite + 0.37 * air)
                * roll
                / h;
            let missing = upper * peak((f - centre) * slope) * (if odd { 1.13 } else { 0.81 });
            out.weights[i] = gain + missing;
            out.ratios[i] = h;
            out.pan[i] = if odd { -0.15 } else { 0.15 } * air;
        }
        // A moving pair only above the sub. Their beating speeds differ
        // across the spectrum. A held wide note folds and opens in mono.
        for j in 0..10 {
            let k = j + 1;
            let h = HARMONICS[k];
            let f = hz * h;
            let high = curve((f - 115.) / 165.);
            let spread = 0.0016 + 0.0079 * air + 0.0038 * motion;
            let asymmetry = 0.32 * (sweep * 0.61 + h * 0.78).sin();
            let gain =
                high * (0.09 + 0.72 * width) * (out.weights[k] + edge * (0.19 + 0.36 * width) / h);
            for (bus, sign) in [-1., 1.].into_iter().enumerate() {
                let i = BODY + j * 2 + bus;
                out.ratios[i] = h * (1. + sign * spread * (1. + sign * asymmetry));
                out.weights[i] = gain;
                out.pan[i] = sign * (0.58 + 0.29 * air);
            }
        }
        // The fall belongs to the exciter alone. Its harmonics punch
        // through a small speaker then give way to the stationary bank.
        let fall = (-age / (0.009 + 0.011 * b)).exp();
        let knock = 1. + (1.44 + 2.83 * kick) * fall;
        let thump = kick * (0.47 + 0.51 * low) * pressure;
        let snap = edge * punch * vel * (-age / (0.009 + 0.015 * b)).exp();
        let metal = 0.09 + 0.91 * hard;
        for j in 0..12 {
            let i = ACCENTS + j;
            let h = j as f32 + 1.;
            let dir = if j & 1 == 0 { -1. } else { 1. };
            let (r, g) = if j < 4 {
                (knock * h, thump * (1.28 - 0.14 * h) * fall.sqrt() / h)
            } else {
                let t = (sweep * (0.41 + 0.05 * h) + 0.5 * h).cos();
                let band = 2.1 + (0.41 + 0.81 * hard) * h;
                let r = band * (1. + dir * (0.034 + 0.043 * fall) + 0.013 * t);
                let brush = (0.13 + 0.58 * motion) * peak((h - 3. - 6. * edge) / 2.2);
                let g = metal * (1.28 * snap + width * brush * (1.12 + t)) / h;
                (r, g)
            };
            out.ratios[i] = r;
            out.weights[i] = g;
            out.pan[i] = if j < 4 { 0. } else { dir * (0.19 + 0.54 * air) };
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_sub_keeps_the_pitch_and_audible_upper_harmonics_in_mono() {
        for id in [49, 51, 56] {
            let sound = crate::rift::preset(id).unwrap().patch;
            for fundamental in [33.7, 55., 67.25] {
                let v = Voice::new(&sound, 48000., 100., 12, 0.8, (21840, 0.));
                let s = v.bass(&sound, fundamental, sound.at(v.travel));
                assert_eq!(s.ratios[0], 1.);
                assert_eq!(s.pan[0], 0.);
                let mut upper = 0.;
                for i in 1..BODY {
                    assert_eq!(s.ratios[i], s.ratios[i].round());
                    if (180.0..450.).contains(&(fundamental * s.ratios[i])) {
                        upper += s.weights[i].powi(2);
                    }
                }
                // Compare energy at the same velocity, before the final
                // common gain. The low sine must still carry most of it.
                let ratio = upper / s.weights[0].powi(2);
                assert!((0.006..0.4).contains(&ratio), "{id} {fundamental} {ratio}");
            }
        }
    }
}
