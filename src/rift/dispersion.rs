//! Short, dispersive contacts and slowly converging waves. Both use the
//! voice's fixed set of modes, so borrowing an attack keeps the same cost as
//! any other material. The delay of each mode is evaluated analytically.
use super::{BODY, HARMONICS, N, Patch, Spectrum, TAU, TICK, Voice, curve, peak};

// A short wave packet, with a round leading edge and asymmetric damping.
#[inline]
fn packet(age: f32, width: f32) -> f32 {
    let v = age / width;
    if !(0.0..12.).contains(&v) {
        return 0.;
    }
    v * (1. - v).exp()
}

impl Voice {
    pub(super) fn dispersion(&self, p: &Patch, hz: f32, point: [f32; 2]) -> Spectrum {
        let arc = p.family == super::Family::Arc;
        let time = (self.age as f32 + TICK as f32 * 0.5) / self.rate;
        let lift = self.lift as f32 / self.rate;
        let punch = p.punch * 0.01;
        let bloom = p.bloom * 0.01;
        let motion = p.motion * 0.01;
        let air = point[1] * 0.01;
        let vel = self.velocity;
        let bite = punch * vel;
        let phase = self.orbit * TAU;
        let sweep = (phase * 0.5 + self.start).sin();
        let bright = (point[0] * 0.01 + 0.24 * (vel - 0.76) + 0.11 * motion * sweep).clamp(0., 1.);
        let delay = (1. - punch).powi(3);
        let rise = if arc {
            0.001 + 0.082 * delay
        } else {
            0.0022 + (0.082 + 0.39 * bloom) * delay
        };
        let open = curve(time / rise);
        let t = (time - rise).max(0.);
        let contact = (-t / (0.007 + 0.021 * bloom)).exp() * bite;
        let body = (-t / (0.083 + 0.49 * bloom)).exp();
        let charged = curve((time - lift) / (0.22 + 0.81 * bloom));
        let leave = packet(lift, 0.008 + 0.037 * air) * vel * (0.12 + 0.88 * charged);
        let clock = curve((motion - 0.51) * 2.1);
        let flash = (0.5 + 0.5 * phase.cos()).powi(6);
        let mut out = Spectrum {
            weights: [0.; N],
            ratios: [1.; N],
            pan: [0.; N],
            scale: 1.,
            noise: 0.,
            edge: bright,
        };
        let colour = bright * (1. - 0.52 * air) + 0.22 * air;
        let high = curve((hz - 448.) / 1550.);
        if arc {
            // A central rail with a brief, high-energy strike. The upper
            // modes arrive first and the residual cluster collapses back
            // onto the overtone series. A second much smaller wave travels
            // in the opposite direction when the key is released.
            let snap = contact.powi(2);
            let port = 0.065 + 0.104 * bloom;
            let response = packet(t - 0.034, port) * (0.23 + 0.77 * motion);
            let pulse = clock * (0.5 + 0.5 * (2. * phase).cos()).powi(5);
            let jaw = (0.14 + 0.8 * bright + 0.34 * contact + 0.21 * motion * sweep + 0.34 * pulse)
                .max(0.08);
            let cutoff = 1.13 + 34. * jaw * jaw;
            let ridge = (360. + 3700. * jaw * jaw) / (hz + 78.);
            let width = 1.5 + 3.4 * air;
            for (i, h) in HARMONICS.into_iter().enumerate() {
                out.ratios[i] = h;
                let teeth = if i % 2 == 0 { 1. } else { 0.41 + 0.36 * air };
                let lip = peak((h - ridge) / width);
                let texture = (0.64 + 0.36 * (h * (1.14 + 0.31 * motion * sweep)).cos()).powi(2);
                let loose =
                    1. + 0.68 * packet(t - 0.027, (0.061 + 0.14 * bloom) / h.sqrt()) + 0.38 * pulse;
                let filling = 0.22 + 0.70 * curve(t / (0.063 + 0.096 * bloom));
                let a = teeth * loose * peak((h - 1.) / cutoff) * filling;
                out.weights[i] = if i == 0 {
                    1.34 + 0.48 * (1. - air) + 0.33 * body
                } else {
                    a * (0.71 + 0.75 * texture + lip * (1.07 + 1.26 * bright)) * (0.21 + 0.92 * jaw)
                        / h.sqrt()
                };
            }
            // Different travel times for the rail and its end fittings.
            // These packets have no sustained energy around the bass note.
            let register = (hz / 121.).sqrt().clamp(0.65, 2.4);
            let fall = (-t / (0.009 + 0.027 * bloom)).exp();
            let arc_length = 0.031 + 0.070 * bloom + 0.026 * air;
            let charge = (-t / arc_length).exp();
            let ricochet = packet(t - 0.037 - 0.047 * bloom, 0.011 + 0.058 * air);
            let ejection = leave * (0.35 + 0.65 * bright);
            for j in 0..8 {
                let k = j as f32;
                let rise = [1.0, 1.499, 2.78, 4.78, 6.127, 9.79, 13.977, 17.221][j];
                let chirp = (1.34 + 0.72 * k) * fall * (0.11 + 1.27 * bite);
                let decay = (-t / (0.018 + 0.016 * bloom + 0.004 * k)).exp();
                let i = BODY + j;
                let sign = if j & 1 == 0 { -1. } else { 1. };
                out.ratios[i] = rise * (1. + chirp + 0.22 * ejection);
                out.weights[i] =
                    (2.48 - 0.28 * k) * (0.23 + 0.80 * bright) * bite * (decay + 0.15 * ejection);
                out.pan[i] = sign * (0.09 + 0.069 * k);
                let upper = [2.002, 3.992, 6.01, 8.04, 9.97, 12.113, 16.163, 24.3][j];
                let draw = packet(t - 0.020 - 0.011 * k, 0.058 + 0.23 * bloom);
                if j < 4 {
                    let wire = [0.78, 1.26, 1.75, 2.18][j] + 0.43 * sign * air;
                    let arc_frequency = (275. + 1330. * colour) * register * (0.31 + 0.69 * bite);
                    let recoil = charge * charge * wire * arc_frequency;
                    let delayed = 0.34 * wire * ricochet * arc_frequency * motion;
                    out.ratios[i] = [1., 2., 2.037, 4.][j] + (recoil + delayed) / hz;
                    out.weights[i] = (2.21 - 0.43 * k)
                        * (0.45 + 0.85 * bright)
                        * bite
                        * (charge + 0.52 * ricochet * motion + 0.36 * ejection);
                }
                out.ratios[i + 8] = upper
                    * (1. + sign * (0.009 + 0.047 * colour) * response + 0.014 * leave * (4. - k));
                out.weights[i + 8] = (draw * 0.17 + 0.21 * response + 0.29 * leave)
                    * bite
                    * (0.26 + 0.84 * air)
                    * (0.85 + 0.13 * sign);
                out.pan[i + 8] = -sign * (0.53 + 0.31 * air);
                for n in 0..2 {
                    let m = k * 2. + n as f32;
                    let width = 0.004 + 0.0024 * (15. - m);
                    let freq = register * (225. + (70. + 28.6 * m) * m);
                    let lag = (0.007 + 0.086 * bloom) * ((15. - m) / 15.).powi(2);
                    let blast = packet(t - lag, width);
                    let ricochet = packet(t - lag - 0.032 - 0.008 * (1. - sign), width * 0.77);
                    let exit = packet(lift - 0.0028 * m, width * 0.61) * (0.2 + 0.8 * charged);
                    let level = 0.51 * blast + 0.39 * ricochet * motion + 0.13 * exit;
                    let free = (0.80 + 0.45 * bright) + 0.72 * fall * sign + 0.12 * snap;
                    let i = BODY + 16 + j * 2 + n;
                    out.ratios[i] = (freq / hz * free).max(1.43 + m * 0.13);
                    out.weights[i] =
                        level * (1.06 + 1.9 * bite) * (0.34 + 0.99 * bright) * peak((m - 6.) / 7.);
                    out.pan[i] = sign * (0.32 + 0.51 * air) * if n == 0 { 1. } else { -1. };
                }
            }
            let level =
                0.30 + 0.26 * bloom + 0.45 * body + 0.33 * contact + 0.14 * leave + 0.21 * charge;
            out.scale =
                1.12 * open * level * (1. - 0.24 * clock * (1. - flash)) * (1. - 0.23 * high);
            out.noise = open
                * (0.58 * contact + 0.15 * leave + 0.064 * response + 0.019 * air)
                * (0.32 + 0.68 * bright);
        } else {
            // Two banks of moving upper voices converge into a stationary
            // partial, then peel off in a different register. The centre
            // voice stays tuned and the two crests have independent speeds.
            let front = phase * 0.25;
            let bend = motion * (0.18 + 0.53 * air);
            let tide1 = (0.5 + 0.5 * (front + 0.75 * self.start).cos()).powi(2);
            let tide2 = (0.5 + 0.5 * (front * 1.5 - 0.45 * self.start).sin()).powi(2);
            let swell = (0.61 * tide1 + 0.39 * tide2) * motion;
            let cutoff = 1.4 + (bright + 0.48 * contact + 0.38 * swell).powi(2) * 19.;
            let glass = bright * bright;
            for (i, h) in HARMONICS.into_iter().enumerate() {
                let even = if i & 1 != 0 { 1. } else { 0.52 };
                let lift = peak((h - 3. - 8. * swell) / 2.);
                let mesh = 1. + 0.37 * (h * (0.57 + air * 0.49) + front).cos();
                let level = mesh * (0.32 + even * 0.67 + lift * air) * peak((h - 1.) / cutoff);
                out.ratios[i] = h;
                out.weights[i] = if i == 0 {
                    1.5 - 0.60 * air
                } else {
                    level * (0.18 + 1.07 * bright + contact) / h.sqrt()
                };
            }
            for j in 0..8 {
                let h = [2., 3., 4., 6., 8., 12., 16., 24.][j];
                let band = j as f32;
                let orbit = front * (1. + 0.5 * ((j + 1) % 3) as f32) + band * 1.72;
                let tilt = peak(band / (0.74 + 4.1 * bright + 1.6 * air));
                let glint = packet(t - 0.004 * band, 0.084 + 0.003 * band);
                let wind = packet(t - 0.052 * band * bloom, 0.14 + 0.54 * bloom);
                let gain = (0.23 + 0.72 * air + 0.31 * swell + 0.27 * wind) * tilt;
                for cluster in 0..2 {
                    let side = if cluster == 0 { 1. } else { -1. };
                    let phase = orbit + cluster as f32 * 2.7;
                    let angle = phase.cos();
                    let crest = (0.49 + 0.51 * phase.sin()).powi(2);
                    let fly = (0.5 + 0.5 * angle).powi(3);
                    let scatter = (0.0011 + 0.0054 * air) * (0.27 + 0.89 * fly);
                    let slide =
                        (0.008 + 0.10 * glass) * glint * bite + (0.012 + 0.076 * air) * leave;
                    let reach = fly * (0.018 + 0.045 * motion) * bend + slide;
                    let i = BODY + 4 * j + 2 * cluster;
                    out.ratios[i] = h * (1. + side * (scatter + reach));
                    out.ratios[i + 1] = h * (1. - side * (1.41 * scatter + 0.31 * reach));
                    let sustain = gain
                        * (0.10 + 0.72 * crest + 0.30 * flash * clock)
                        * (0.25 + 0.80 * bright);
                    let reflection = 0.22 * leave + 0.23 * glint * punch;
                    out.weights[i] = sustain + reflection * tilt;
                    out.weights[i + 1] = sustain * (0.67 - 0.35 * angle) + 0.17 * wind * tilt;
                    out.pan[i] = side * (0.42 + 0.47 * air);
                    out.pan[i + 1] = -side * (0.51 + 0.28 * air);
                }
            }
            out.noise = (0.13 * contact + 0.035 * air + 0.040 * leave) * open;
            out.scale = open
                * (0.56 + 0.21 * bloom + 0.22 * body + 0.18 * contact)
                * (0.82 + 0.25 * swell)
                * (1. - 0.15 * clock * (1. - flash))
                * (1. - 0.22 * high);
        }
        out
    }
}
