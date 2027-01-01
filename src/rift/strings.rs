//! Two planes of string motion feed a resonant body. Each bridge mode
//! radiates at its own frequency. The pitched modes borrow that colour
//! but follow the playing pitch, including a continuous bend.
use super::{BODY, HARMONICS, N, Patch, Spectrum, TAU, TICK, Voice, curve, peak};

// A pair of low air and plate resonances, wood, then finger and wire.
const BODY_HZ: [f32; 12] = [
    104., 196., 257., 368., 515., 714., 983., 1509., 2178., 2810., 4287., 6851.,
];
const BODY_LEVEL: [f32; 12] = [
    0.41, 0.72, 0.58, 0.47, 0.36, 0.39, 0.29, 0.34, 0.23, 0.26, 0.20, 0.125,
];

impl Voice {
    pub(super) fn string(&self, p: &Patch, hz: f32, point: [f32; 2]) -> Spectrum {
        let age = (self.age as f32 + TICK as f32 * 0.61) / self.rate;
        let release = self.lift as f32 / self.rate;
        let punch = p.punch * 0.01;
        let bloom = p.bloom * 0.01;
        let motion = p.motion * 0.01;
        let air = point[1] * 0.01;
        let velocity = self.velocity;
        let hit = velocity * punch;
        let t = (age - 0.001).max(0.);
        let z = TAU * self.beat;
        let pulse = curve((motion - 0.56) * 2.4) * curve(age * 20.);
        let bow = 0.5 + 0.5 * z.cos();
        let twitch = (z * 0.5 + self.start).sin();
        let edge = (0.01 * point[0]
            + (velocity - 0.81) * 0.46
            + pulse * (bow - 0.52) * 0.5
            + motion * 0.064 * twitch)
            .clamp(0., 1.);
        let air0 = 0.01 * p.path[0][1];
        let near = 0.01 * p.path[0][0];
        // A soft, dark stroke damps the wire against the hand. A bright,
        // forceful one can flick the string into a brief fret buzz.
        let mute = curve((0.72 - punch) * 2.9)
            * curve((0.79 - near) * 2.4)
            * (1. - curve((bloom - 0.13) * 3.4));
        let slap = curve((near - 0.69) * 4.) * curve((hit - 0.64) * 3.2);
        let rise = 0.0007 + 0.018 * (1. - punch).powi(3);
        let snap = hit * (-t / (0.008 + 0.029 * bloom)).exp();
        let finger = curve(release * 394.) * (-release * 55.).exp() * curve(age * 12.) * velocity;
        let scale = (hz / 240.).powf(0.096).clamp(0.72, 1.36);
        let size = (0.91 + 0.28 * air0) * scale;
        let wire = (0.000013 + 0.000046 * air0.powi(2)) * scale;
        let bend = snap * snap * (0.004 + 0.017 * near);
        let lambda = (0.123 + bloom * (0.39 + 1.56 * bloom)) * (1. - 0.52 * mute) / scale;
        let pressure = (-t / lambda).exp();
        let ringing = (-t / (0.032 + bloom * 0.122)).exp();
        let damper = (0.008 + 0.052 * bloom) * (1. - 0.67 * mute);
        let body = damper + (1. - damper) * (0.67 * pressure + 0.33 * ringing);
        let open = curve(age / rise);
        let env = body * open * (1. + 0.23 * snap) * (1. - 0.33 * pulse * (1. - bow));
        let mut out = Spectrum {
            weights: [0.; N],
            ratios: [1.; N],
            pan: [0.; N],
            scale: env
                * (1.21 + 0.46 * (1. - bloom).powi(2) + 0.24 * mute)
                * (1. - 0.19 * curve((hz - 490.) / 1440.)),
            noise: (0.37 * snap + 0.31 * finger + 0.003 * air) * env * (0.17 + 0.94 * edge),
            edge,
        };

        // A pick further from the bridge excites fewer high partials.
        // Its position is stable during the note, with a little variation
        // between strokes. The width of the contact damps short wavelengths.
        let pick = (0.075 + 0.294 * (1. - near) + 0.052 * (1. - air0) - 0.044 * (velocity - 0.75)
            + 0.014 * self.start)
            * std::f32::consts::PI;
        let excite = 0.28 + 0.72 * edge;
        let width = 3.2 + 23. * excite * (0.42 + 0.58 * velocity);
        let roll = (630. + 6050. * excite * excite + 2800. * snap) * size;
        let life = t / (0.24 + 1.4 * bloom);
        let split = 0.00081 + 0.00121 * air + 0.00036 * self.start + 0.00143 * motion;
        let coupling = curve(t * (18. + 19. * air0));
        let whisper = curve((t - 0.013) * 55.);
        let buzz_time = (age - 0.017).max(0.);
        let buzz = slap * curve(buzz_time * 290.) * (-buzz_time * 22.).exp();
        let glint = (0.25 + 0.75 * near) * whisper * (-t / (0.092 + 0.15 * air0)).exp();
        out.weights[0] = 0.79 + 0.27 * (1. - air) + 0.15 * (1. - edge);
        for (i, &h) in HARMONICS.iter().enumerate().skip(1) {
            let f = h * hz;
            let tune = f / size;
            let strength = 0.29
                + 0.80 * peak((tune - 210.) / 69.)
                + 0.48 * peak((tune - 541.) / 176.)
                + 0.66 * peak((tune - 968.) / 181.)
                + 0.74 * peak((tune - 1820.) / 360.)
                + 0.71 * peak((tune - 3260.) / 544.);
            let node = 0.054 + 1.07 * (pick * h).sin().abs();
            let loss = life * (0.23 * h + 0.024 * h * h + 0.00031 * f);
            let across = (0.026 + 0.974 * peak(loss * 0.77) / (1. + 0.46 * loss)) * open;
            let mode = (0.85 + 1.2 * edge + 0.19 * hit)
                * (0.80 + 0.44 * air)
                * (1. - 0.84 * mute * curve(t * (17. + h)))
                * strength
                * node
                * peak(h / width)
                * peak(f / roll)
                / (0.72 + h * 0.57);
            let ratio = h * (1. + wire * (h * h - 1.) + bend);
            let dir = if i & 1 == 0 { 1. } else { -1. };
            out.ratios[i] = ratio;
            out.weights[i] = mode * across;
            out.pan[i] = dir * (0.085 + 0.23 * air);

            // The plane less directly coupled to the soundboard takes
            // over as the initial vertical motion decays. No second root.
            let k = BODY + i - 1;
            let polish = (1. + 0.17 * h) * (0.63 + 0.44 * motion);
            out.ratios[k] =
                h * (1. + wire * (h * h - 1.) * 1.31 + 0.81 * bend + dir * split * polish);
            out.weights[k] = mode
                * (0.11 + coupling * (0.54 + 0.35 * air))
                * (0.046 + 0.95 * peak(loss * 0.38) / (1. + 0.20 * loss));
            let sweet = peak((f - (1030. + 1680. * air)) / (290. + 480. * air));
            out.weights[k] += (1. - mute) * glint * (0.048 + 0.32 * sweet) * (0.78 + 0.22 * twitch);
            out.weights[k] += 0.53 * buzz * peak((f - (2480. + 1670. * buzz)) / 840.);
            out.pan[k] = -dir * (0.45 + 0.39 * air);
        }

        // A brief thumb sound below the string, followed by the fixed
        // resonances of the resonator. High notes still have a body.
        let scrape = (0.22 + 0.78 * hit) * (0.47 + 0.81 * air0);
        let damping = (0.041 + bloom * 0.072) * (1. - mute * 0.39);
        // Tension sends a short high pulse back along the wire.
        let snap_age = (age - 0.003).max(0.);
        let bounce = (-snap_age / 0.019).exp();
        let k = N - BODY_HZ.len() - 1;
        out.ratios[k] = (988. + 2907. * near + 2889. * bounce) / hz;
        out.weights[k] = 0.29 * curve(snap_age * 917.) * bounce * hit * hit;
        for (j, f) in BODY_HZ.into_iter().enumerate() {
            let i = N - BODY_HZ.len() + j;
            let u = j as f32 / 11.;
            let age = age - 0.00026 * ((j * 7) % 9) as f32;
            let attack = curve(age * (224. + 814. * u));
            let damping = damping * (1.3 - 0.96 * u);
            let response = (-age.max(0.) / damping).exp() * attack;
            let bridge = (1. - u) * 0.98 + (0.15 + 1.17 * edge) * u;
            out.ratios[i] = f * size / hz;
            out.weights[i] =
                BODY_LEVEL[j] * bridge * (scrape * response + 0.27 * finger * (0.57 + u));
            out.pan[i] = if j & 1 == 0 { 0.42 } else { -0.42 };
        }
        out
    }
}
