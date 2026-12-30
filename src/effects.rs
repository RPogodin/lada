//! A channel strip can sit on one voice, one track or the summed mix.
//! Settings are portable. The filter histories are private to each instance.
use crate::Result;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Strip {
    pub bypass: bool,
    pub cut: f32,
    pub low: f32,
    pub low_hz: f32,
    pub mid: f32,
    pub mid_hz: f32,
    pub q: f32,
    pub high: f32,
    pub high_hz: f32,
    pub threshold: f32,
    pub ratio: f32,
    pub attack: f32,
    pub release: f32,
    pub drive: f32,
    pub width: f32,
    pub trim: f32,
}
impl Default for Strip {
    fn default() -> Self {
        Self {
            bypass: false,
            cut: 0.,
            low: 0.,
            low_hz: 160.,
            mid: 0.,
            mid_hz: 1200.,
            q: 0.85,
            high: 0.,
            high_hz: 6000.,
            threshold: -18.,
            ratio: 1.,
            attack: 14.,
            release: 130.,
            drive: 0.,
            width: 100.,
            trim: 0.,
        }
    }
}
impl Strip {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn active(&self) -> bool {
        !self.bypass
            && (self.cut != 0.
                || self.low != 0.
                || self.mid != 0.
                || self.high != 0.
                || self.ratio > 1.
                || self.drive != 0.
                || self.width != 100.
                || self.trim != 0.)
    }
    // Magnitude of the cascaded biquads, using the same normalized
    // coefficients as playback. The display is logarithmic from 20 Hz.
    pub fn response(&self, rate: f32) -> Vec<f32> {
        let f = Processor::new(
            Self {
                bypass: false,
                ..*self
            },
            rate,
        );
        (0..=384)
            .map(|i| {
                let hz = 20. * 1000f64.powf(i as f64 / 384.);
                let w = std::f64::consts::TAU * hz / rate as f64;
                let (s, c) = w.sin_cos();
                let norm = |a: f64, b: f64, d: f64| {
                    (a + b * c + d * (2. * c * c - 1.)).powi(2) + (s * (b + d * 2. * c)).powi(2)
                };
                f.filters[..f.used]
                    .iter()
                    .map(|b| {
                        let [a, b, d, e, g] = b.c.map(f64::from);
                        (10. * (norm(a, b, d).max(1e-32) / norm(1., -e, -g).max(1e-32)).log10())
                            as f32
                    })
                    .sum()
            })
            .collect()
    }
    pub fn check(&self) -> Result<()> {
        for (v, a, b) in [
            (self.cut, 0., 2000.),
            (self.low, -18., 18.),
            (self.mid, -18., 18.),
            (self.high, -18., 18.),
            (self.low_hz, 40., 800.),
            (self.mid_hz, 80., 12000.),
            (self.high_hz, 1000., 18000.),
            (self.q, 0.2, 8.),
            (self.threshold, -60., 0.),
            (self.ratio, 1., 20.),
            (self.attack, 0.1, 200.),
            (self.release, 10., 1200.),
            (self.drive, 0., 100.),
            (self.width, 0., 200.),
            (self.trim, -24., 12.),
        ] {
            if !(a..=b).contains(&v) {
                return Err("Проверьте диапазоны параметров обработки".into());
            }
        }
        Ok(())
    }
}
type Pair = [f32; 2];

#[derive(Default, Clone, Copy)]
struct Filter {
    c: [f32; 5],
    s: [[f32; 2]; 2],
}
impl Filter {
    fn new(hz: f32, gain: f32, q: f32, rate: f32, kind: usize) -> Self {
        // Bilinear transform. Compute coefficients in f64, including at the
        // bottom of the sweep where 1 - cos(w) loses precision.
        let (s, c) =
            (std::f64::consts::TAU * (hz as f64 / rate as f64).clamp(0.00005, 0.46)).sin_cos();
        let a = 10f64.powf(gain as f64 / 40.);
        let u = a + 1.;
        let d = a - 1.;
        let k = s * std::f64::consts::FRAC_1_SQRT_2;
        let z = 2. * a.sqrt() * k;
        let h = s / (2. * q as f64);
        let [b0, b1, b2, a0, a1, a2] = match kind {
            0 => [
                (1. + c) / 2.,
                -(1. + c),
                (1. + c) / 2.,
                1. + k,
                -2. * c,
                1. - k,
            ],
            1 => [
                a * (u - d * c + z),
                2. * a * (d - u * c),
                a * (u - d * c - z),
                u + d * c + z,
                -2. * (d + u * c),
                u + d * c - z,
            ],
            2 => [
                1. + h * a,
                -2. * c,
                1. - h * a,
                1. + h / a,
                -2. * c,
                1. - h / a,
            ],
            _ => [
                a * (u + d * c + z),
                -2. * a * (d + u * c),
                a * (u + d * c - z),
                u - d * c + z,
                2. * (d - u * c),
                u - d * c - z,
            ],
        };
        Self {
            c: [b0, b1, b2, -a1, -a2].map(|x| (x / a0) as f32),
            ..Default::default()
        }
    }
    #[inline]
    fn run(&mut self, xy: &mut Pair) {
        let [b0, b1, b2, a1, a2] = self.c;
        for (x, state) in xy.iter_mut().zip(&mut self.s) {
            let y = b0 * *x + state[0];
            state[0] = b1 * *x + a1 * y + state[1];
            state[1] = b2 * *x + a2 * y;
            if state[0].abs() < 1e-25 {
                state[0] = 0.;
            }
            if state[1].abs() < 1e-25 {
                state[1] = 0.;
            }
            *x = y;
        }
    }
}

#[derive(Default, Clone, Copy)]
pub(crate) struct Processor {
    filters: [Filter; 4],
    used: usize,
    threshold: f32,
    exponent: f32,
    attack: f32,
    release: f32,
    env: f32,
    drive: f32,
    gain: f32,
    width: f32,
    active: bool,
}
impl Processor {
    pub fn new(f: Strip, rate: f32) -> Self {
        if !f.active() {
            return Self::default();
        }
        let coef = |ms: f32| 1. - (-1000. / (ms * rate)).exp();
        let mut out = Self {
            active: true,
            threshold: 10f32.powf(f.threshold / 20.),
            exponent: 1. / f.ratio - 1.,
            attack: coef(f.attack),
            release: coef(f.release),
            drive: f.drive * 0.01,
            width: f.width / 100.,
            gain: 10f32.powf(f.trim / 20.),
            ..Default::default()
        };
        for (i, (hz, db)) in [
            (f.cut, 1.),
            (f.low_hz, f.low),
            (f.mid_hz, f.mid),
            (f.high_hz, f.high),
        ]
        .into_iter()
        .enumerate()
        {
            if hz > 0. && db != 0. {
                out.filters[out.used] = Filter::new(hz, db, f.q, rate, i);
                out.used += 1;
            }
        }
        out
    }
    #[inline]
    pub fn run(&mut self, mut signal: Pair) -> Pair {
        if !self.active {
            return signal;
        }
        for f in &mut self.filters[..self.used] {
            f.run(&mut signal)
        }
        if self.drive > 0. {
            let k = 1. + self.drive * 7.;
            for x in &mut signal {
                // A soft symmetric transfer with a dry path at low drive.
                *x += self.drive * ((*x * k).tanh() / (1. + self.drive * 0.65) - *x);
            }
        }
        let mut g = self.gain;
        if self.exponent < 0. {
            let peak = signal[0].abs().max(signal[1].abs());
            let c = if peak > self.env {
                self.attack
            } else {
                self.release
            };
            self.env += c * (peak - self.env);
            if self.env > self.threshold {
                g *= (self.env / self.threshold).powf(self.exponent)
            }
        }
        let side = (signal[0] - signal[1]) * 0.5 * (self.width - 1.);
        [(signal[0] + side) * g, (signal[1] - side) * g]
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Effects {
    pub track: Option<u32>,
    pub ids: Option<Vec<u32>>,
    pub settings: Strip,
}
impl Effects {
    pub(crate) fn apply(self, p: &mut crate::music::Project) -> Result<()> {
        self.settings.check()?;
        match (self.track, self.ids) {
            (Some(id), Some(ids)) => {
                let t = p.track_mut(id)?;
                let set = crate::edit::ids_checked(t, &ids)?;
                for n in &mut t.notes {
                    if set.contains(&n.id) {
                        n.modulation.fx = self.settings;
                    }
                }
            }
            (Some(id), None) => p.track_mut(id)?.fx = self.settings,
            (None, None) => p.fx = self.settings,
            (None, Some(_)) => return Err("Укажите дорожку для выбранных нот".into()),
        }
        Ok(())
    }
}
