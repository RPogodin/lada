//! A lead built from a moving two-segment phase curve. Instead of
//! resampling the kink in a waveform, take its Fourier magnitudes and
//! send them through the voice's bandlimited, pitch-tracking modes.
use super::{BODY, HARMONICS, N, Patch, Spectrum, TAU, TICK, Voice, curve, peak};
use std::f32::consts::PI;

// At fraction d of the period the phase has travelled m turns. Each
// segment has a constant slope. Integrating their complex exponentials
// against harmonic n leaves a common phase pi * (m - n*d). Extract it
// here, with the two removable singularities evaluated by continuity.
#[derive(Clone, Copy)]
struct Peak {
    d: f32,
    m: f32,
    cross: f32,
}

impl Peak {
    fn new(d: f32, m: f32) -> Self {
        Self {
            d,
            m,
            cross: -2. * (TAU * m).cos(),
        }
    }

    #[inline]
    fn coefficient(self, n: f32) -> f32 {
        let a = self.m - n * self.d;
        let b = a + (n - 1.);
        if a.abs() < 0.0007 {
            if n == 1. {
                return 1.;
            }
            return self.d + (1. - self.d) * a / b;
        }
        if b.abs() < 0.0007 {
            let sign = if (n as i32) & 1 == 0 { -1. } else { 1. };
            return sign * ((1. - self.d) + self.d * b / a);
        }
        (self.m - self.d) * (PI * a).sin() / (PI * a * b)
    }

    fn harmonic(self, h: f32) -> f32 {
        let a = self.coefficient(h);
        let b = self.coefficient(-h);
        (a * a + b * b + self.cross * a * b).max(0.).sqrt()
    }
}

impl Voice {
    pub(super) fn lead(&self, p: &Patch, hz: f32, point: [f32; 2]) -> Spectrum {
        let age = (self.age as f32 + TICK as f32 * 0.59) / self.rate;
        let release = self.lift as f32 / self.rate;
        let punch = p.punch * 0.01;
        let bloom = p.bloom * 0.01;
        let motion = p.motion * 0.01;
        let air = point[1] * 0.01;
        let force = self.velocity * punch;
        let beat = TAU * self.beat;
        let chopper = curve((motion - 0.54) * 2.63) * curve(age * 19.);
        let pulse = (0.5 + 0.5 * beat.cos()).powi(3);
        let slow = age * (0.43 + 0.69 * motion) * TAU + self.start;
        let rise = 0.0016 + 0.119 * (1. - punch).powi(2) * (0.51 + 0.74 * bloom);
        let time = (age - rise).max(0.);
        let pop = force * (-time / (0.019 + 0.031 * bloom)).exp();
        let lift =
            self.velocity * curve(release * 102.) * (-release * 16.).exp() * curve(age * 10.);
        let bend = (TAU * (4.72 + self.start * 0.31) * age + 1.71 * self.start).sin()
            * (0.17 + 0.83 * motion)
            * curve((age - 0.019) * 5.);
        let bright = (0.01 * point[0]
            + (self.velocity - 0.74) * 0.38
            + 0.12 * motion * slow.sin()
            + 0.29 * chopper * (pulse - 0.47)
            + 0.036 * bend
            + 0.17 * lift)
            .clamp(0., 1.);
        let beam = curve((p.path[0][0] * 0.01 - 0.51) * 2.45) * curve((punch - 0.54) * 2.45);
        let laser = beam * force * (-time / (0.027 + 0.05 * bloom)).exp();
        let glide = (-time / (0.011 + 0.02 * bloom)).exp() * force;
        let sweep = curve(time / (0.048 + 0.071 * bloom));
        let turn = 0.55 - 0.39 * bright + 0.010 * air + 0.04 * motion * (slow * 1.69).sin();
        let focus = 0.48
            + 0.26 * air
            + (0.47 + 2.22 * air) * bright
            + 0.49 * glide
            + 0.093 * bend
            + 0.18 * motion * slow.cos()
            - 0.12 * sweep;
        let wave = Peak::new(turn.clamp(0.071, 0.7), focus);
        let width = 0.58 - 0.41 * bright + 0.096 * slow.sin() * motion;
        let amp = curve(age / rise)
            * (0.91 + 0.158 * pop - 0.081 * sweep + 0.074 * motion * slow.cos() + 0.056 * bend)
            * (1. - 0.34 * chopper * (1. - pulse));
        let mut out = Spectrum {
            weights: [0.; N],
            ratios: [1.; N],
            pan: [0.; N],
            scale: amp
                * (0.97 - 0.16 * air + 0.11 * chopper - 0.095 * force)
                * (1. - 0.24 * curve((hz - 390.) / 1480.)),
            noise: amp * (0.19 * pop + 0.038 * air + 0.074 * lift) * (0.4 + 0.7 * bright),
            edge: bright,
        };
        let open = 0.105 + 0.895 * bright;
        let freq = 885. + 7560. * open * open + 2800. * glide;
        let fire = 0.22 + 0.78 * curve(time * (60. + 68. * punch));
        let even = 0.62 + 0.34 * air;
        let v = 0.11 + 0.68 * air;
        for (i, &h) in HARMONICS.iter().enumerate() {
            let dir = if i & 1 == 0 { -1. } else { 1. };
            let focus = wave.harmonic(h);
            let f = hz * h;
            let smooth = peak(f / freq);
            let pulse = 0.19 + 0.86 * (PI * width * h).sin().abs();
            let fold = (1.26 + 0.42 * open) * focus * (0.59 + 0.57 * open);
            out.weights[i] = if i == 0 {
                1.06 - 0.35 * bright + 0.23 * focus
            } else {
                let colour = if dir > 0. { even } else { 1. };
                fire * ((0.35 + bright) * pulse / h + fold * colour) * smooth * (1. - 0.41 * lift)
            };
            out.ratios[i] = h;
            out.pan[i] = dir * (0.04 + 0.19 * air);
        }
        // Three slightly staggered responses to the same phase curve.
        // Leave the pitch of the first harmonic alone.
        let drift = (0.0022 + 0.0071 * air) * (0.69 + 0.55 * motion);
        let reach = 2.1 + (0.49 + 5.7 * air) * open + 1.2 * pop;
        for j in 0..12 {
            let i = BODY + j;
            let k = 1 + j / 2;
            let h = HARMONICS[k];
            let side = if j & 1 == 0 { 1. } else { -1. };
            let drift = drift * (side + 0.24 * bend + 0.13 * (slow + h * side).sin());
            out.ratios[i] = h * (1. + drift + side * 0.029 * glide);
            out.weights[i] = out.weights[k] * (0.18 + 0.47 * v) * (0.78 + 0.22 * sweep);
            out.pan[i] = side * (0.49 + 0.43 * air);
        }
        for j in 0..8 {
            let i = BODY + 12 + j;
            let h = 2. + j as f32;
            let side = if j & 1 == 0 { -1. } else { 1. };
            let click = (0.033 + 0.078 * force) * glide + 0.018 * lift;
            let focus = peak((h - reach) / (0.3 + 0.37 * air));
            out.ratios[i] = h * (1. + side * click + 0.0017 * bend + 1.53 * laser);
            out.weights[i] = (0.13 + 0.49 * bright) * focus * (0.42 + 0.47 * pop + 0.87 * lift)
                + 1.13 * laser * peak((h - 2.) / 1.7);
            out.pan[i] = side * 0.43;
        }
        for j in 0..12 {
            let i = N - 12 + j;
            let h = HARMONICS[j + 1];
            let side = if j & 1 == 0 { 1. } else { -1. };
            let orbit = (slow * 1.17 + self.start + side * h).cos();
            let halo = peak((h - reach * 1.91) / (0.77 + bright));
            out.ratios[i] =
                h * (1. + drift * (side * 1.86 + orbit * 0.41) - (0.035 + 0.59 * laser) * glide);
            out.weights[i] = (0.17 + 0.17 * orbit) * out.weights[j + 1]
                + (0.13 + 0.26 * bright) * halo * (pop + motion * pulse * 0.46 + 2.24 * lift)
                + laser * (0.79 * peak((h - 3.) / 1.4) + 0.11);
            out.pan[i] = side * (0.54 + 0.35 * air);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_slopes_agree_with_the_integrated_waveform_at_exact_and_fractional_turns() {
        for (d, m) in [
            (0.25, 0.25),
            (0.25, 0.75),
            (0.14, 0.89),
            (0.23, 2.14),
            (0.1, 3.2),
            (0.43, 1.860001),
        ] {
            let p = Peak::new(d, m);
            let samples = 8192;
            for h in HARMONICS {
                let mut re = 0.;
                let mut im = 0.;
                for i in 0..samples {
                    let x = i as f64 / samples as f64;
                    let turns = if x < d as f64 {
                        m as f64 * x / d as f64
                    } else {
                        1. - (1. - x) * (1. - m as f64) / (1. - d as f64)
                    };
                    let v = (std::f64::consts::TAU * turns).sin();
                    let a = std::f64::consts::TAU * x * h as f64;
                    re += v * a.cos();
                    im += v * a.sin();
                }
                let amp = 2. * re.hypot(im) / samples as f64;
                assert!(
                    (amp - f64::from(p.harmonic(h))).abs() < 0.00005,
                    "{d} {m} {h} {amp}"
                );
            }
        }
    }
}
