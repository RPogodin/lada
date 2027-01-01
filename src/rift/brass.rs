//! A pressure crest takes time to reach the bell. Let the high harmonics
//! follow it with a staggered attack and collapse sooner on key release.
//! This is an additive instrument model inspired by acoustic instruments.
use super::{BODY, HARMONICS, N, Patch, Spectrum, TAU, TICK, Voice, curve, peak};

impl Voice {
    pub(super) fn brass(&self, p: &Patch, hz: f32, point: [f32; 2]) -> Spectrum {
        let age = (self.age as f32 + TICK as f32 * 0.53) / self.rate;
        let release = self.lift as f32 / self.rate;
        let punch = p.punch * 0.01;
        let bloom = p.bloom * 0.01;
        let motion = p.motion * 0.01;
        let air = point[1] * 0.01;
        let strength = self.velocity;
        let hit = punch * strength;
        let bar = TAU * self.beat;
        let pulse = curve((motion - 0.57) * 2.38) * curve(age * 19.);
        let breath = (bar.cos() * 0.5 + 0.5).powi(2);
        let rise = 0.002 + 0.183 * (1. - punch).powi(2) * (0.65 + 0.72 * bloom);
        let open = curve(age / rise);
        let time = (age - rise).max(0.);
        let pop = hit * (-time / (0.026 + 0.046 * bloom)).exp();
        let swish = curve(age * 88.) * (-age / (0.096 + 0.076 * bloom)).exp();
        let swell = curve(time / (0.037 + bloom * 0.51));
        let mood = (age * (0.49 + 0.7 * motion) * TAU + self.start).sin();
        let vibrato = (age * (4.39 + 0.29 * self.start) * TAU + 0.96 * self.start).sin()
            * curve((age - 0.049) * 7.7)
            * (0.23 + motion * 0.77);
        let flutter = (age * (17. + self.start) * TAU + 2.1 * mood).cos() * motion;
        let vent = (-release * (9.5 - 4.5 * bloom)).exp();
        let edge = (0.01 * point[0]
            + (strength - 0.76) * 0.61
            + 0.063 * vibrato
            + 0.059 * motion * mood
            + pulse * (breath - 0.32) * 0.41)
            .clamp(0., 1.);
        let growl = 0.24 + 0.58 * (1. - air) + 0.21 * hit;
        // A low horn can overblow for an instant before the harmony
        // settles. A quiet key has a clean start.
        let force = curve((strength - 0.57) * 2.45);
        let low = 1. - curve((hz - 80.) / 245.);
        let crash = (0.32 + 0.68 * low) * (0.14 + 0.86 * hit) * force;
        let blast = crash * curve(age * 138.) * (-time / (0.082 + 0.052 * low)).exp();
        let pressure = (0.105
            + 0.48 * strength
            + 0.21 * hit
            + 0.12 * air
            + 0.087 * swell
            + 0.24 * pop
            + 0.064 * vibrato
            + 0.046 * flutter
            + 0.19 * swish
            - 0.28 * pulse * (1. - breath))
            .clamp(0., 1.16);
        let blow = curve((0.52 * pressure + 0.74 * edge - 0.29) * 1.11);
        let heat = vent * (0.046 + 0.84 * blow * pressure + 0.17 * blast);
        let body = open
            * (0.95 - 0.16 * curve(time * 10.)
                + 0.061 * vibrato
                + 0.14 * swell
                + 0.067 * motion * mood
                + 0.16 * pop)
            * (1. - 0.38 * pulse * (1. - breath));
        let mut out = Spectrum {
            weights: [0.; N],
            ratios: [1.; N],
            pan: [0.; N],
            edge,
            noise: (0.138 * pop
                + (0.055 + hit * 0.15) * swish
                + 0.41 * blast
                + 0.067 * heat * (0.53 + air)
                + 0.041 * flutter * heat)
                * body,
            scale: body
                * (1.05 - 0.14 * punch - 0.04 * edge + 0.19 * pulse)
                * (1. - 0.115 * air)
                * (1. - 0.20 * curve((hz - 450.) / 1550.)),
        };
        let reach = 2.03 + 16.3 * heat;
        let bell = 808. + 1910. * edge * heat + 351. * air + 310. * pop;
        let ring = 235. + 424. * edge - 56. * (1. - air) + 45. * vibrato;
        let warmth = 0.84 + 0.41 * growl * (1. - heat);
        let slide =
            (0.018 + 0.038 * punch + 0.065 * crash) * (-time / (0.028 + bloom * 0.047)).exp();
        out.weights[0] = 1.31 - 0.22 * heat - 0.19 * air;
        for (i, &h) in HARMONICS.iter().enumerate().skip(1) {
            let f = h * hz;
            let bell_mode = peak((f - bell) / (337. + 0.19 * bell));
            let dark = peak((f - ring) / (184. + 0.05 * f));
            let delay = 0.0013 * h * (1.42 - 0.82 * punch) + rise * 0.19;
            let onset = curve((age - delay) / (0.012 + 0.0015 * h + 0.43 * rise));
            let lip = peak((f - (2820. + 980. * air)) / 930.);
            let width = peak((h - 1.) / reach) * peak(f / (1540. + 8630. * heat));
            let shape = 0.31
                + 0.82 * heat
                + warmth * dark * (0.76 + 0.43 * heat)
                + bell_mode * (0.93 + 1.81 * heat)
                + 1.14 * heat * heat * lip
                + 1.12 * blast * lip;
            let oscillation = 1. + 0.16 * growl * flutter * curve((f - 400.) / 1400.);
            let energy = (0.12 + 0.89 * onset) * width * shape * oscillation;
            out.weights[i] = energy * (0.97 + 0.44 * heat) / (0.74 + 0.89 * h);
            out.ratios[i] = h;
            out.pan[i] = if i & 1 == 0 { -0.06 } else { 0.06 };
        }

        // Two players arrive from below and then settle on either side of
        // the pitch. Preserve the centred voice in the low register.
        let spread = 0.0018 + 0.0048 * air + 0.0022 * motion;
        for j in 0..12 {
            let i = BODY + j;
            let k = j / 2 + 1;
            let h = HARMONICS[k];
            let side = if j & 1 == 0 { 1. } else { -1. };
            let delay = rise * (1.13 + 0.12 * side) + 0.003 * k as f32;
            let locked = curve((age - delay) / 0.027);
            let player = (age * (4.9 + 0.82 * side) * TAU + self.start + side * h).cos();
            let drift = spread * (side + 0.33 * player + 0.51 * vibrato);
            out.ratios[i] = h * (1. + drift - slide * (0.73 + 0.37 * side));
            out.weights[i] = out.weights[k] * (0.24 + 0.39 * air + 0.39 * swish) * locked;
            out.pan[i] = side * (0.48 + 0.41 * air);
        }

        // Alternating sidebands give the harder attacks a rough edge.
        // At softer dynamics the same modes resolve into the harmonic stack.
        let rattle = (0.15 + 0.85 * heat) * (0.71 * swish + growl * (0.39 + 0.20 * flutter));
        for j in 0..8 {
            let i = BODY + 12 + j;
            let h = 2. + (j / 2) as f32;
            let side = if j & 1 == 0 { 1. } else { -1. };
            let pitch = (19. + 23. * swish + 9. * growl + 2.5 * vibrato) / hz;
            let band = pitch.min(0.48);
            out.ratios[i] = h + side * band;
            out.weights[i] = out.weights[h as usize - 1] * rattle * (0.33 + 0.38 * hit);
            out.pan[i] = 0.28 * side;
        }
        let radius = (hz / 122.).powf(0.24).clamp(0.75, 1.57);
        for j in 0..12 {
            let i = N - 12 + j;
            let h = HARMONICS[j + 1];
            let side = if j & 1 == 0 { 1. } else { -1. };
            let late = 0.011 + 0.002 * ((j * 7) % 11) as f32;
            let pop = curve((age - late) * 96.) * (-(age - late).max(0.) * (10. + h * 2.)).exp();
            let flare = 0.024 * pop * (0.48 + 0.5 * hit);
            out.ratios[i] = h * (1. + side * (spread * 1.9 + flare - 0.0013 * mood));
            out.weights[i] = (out.weights[j + 1] * (0.19 + 0.42 * air)
                + 0.47 * (0.25 + 0.71 * edge) * pop * growl)
                * (0.95 + 0.16 * vibrato);
            if j > 3 {
                // Inharmonic burst from the bell. Valve noise dies away
                // before the long tone is established.
                let centre = [634., 893., 1337., 1897., 2119., 2797., 3717., 5231.][j - 4];
                let speed = 0.011 + 0.007 * ((j * 5) % 8) as f32;
                let blur = (-time / speed).exp();
                out.ratios[i] =
                    centre * radius / hz * (1. + side * (0.28 * blur + 0.017 * flutter));
                out.weights[i] = (0.048 + 0.068 * hit + 0.62 * blast + 0.043 * heat * flutter)
                    * (0.19 + 1.8 * pop + 0.62 * swish)
                    * (0.43 + 0.59 * edge)
                    * peak((h - 5.) / 6.);
            }
            out.pan[i] = side * (0.56 + 0.32 * air);
        }
        out
    }
}
