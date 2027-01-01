//! A soft-edged stereo ensemble for the sustained materials. Six sources
//! breathe around the harmonic core. The first partial stays in the core,
//! especially in the bass. No change of tuning when this layer opens.
use super::Patch;
use std::f32::consts::TAU;

const SOURCES: usize = 6;
#[derive(Clone, Copy, Default)]
struct Member {
    phase: f32,
    step: f32,
    inv: f32,
    pan: f32,
}
impl Member {
    #[inline(always)]
    fn ramp(&self, t: f32) -> f32 {
        // Smooth both edges of the wrap with a two-sample polynomial step.
        let mut y = t + t - 1.;
        if t < self.step {
            y += (1. - t * self.inv).powi(2);
        } else if t > 1. - self.step {
            y -= (1. + (t - 1.) * self.inv).powi(2);
        }
        y
    }
    #[inline(always)]
    fn sample(&mut self, width: f32, pulse: f32) -> f32 {
        let mut y = self.ramp(self.phase);
        if pulse > 0.001 {
            let x = self.phase + width;
            y -= pulse * self.ramp(if x >= 1. { x - 1. } else { x });
        }
        self.phase += self.step;
        if self.phase >= 1. {
            self.phase -= 1.;
        }
        y
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Ensemble {
    members: [Member; SOURCES],
    hp: [[f32; 2]; 2],
    lp: [[f32; 2]; 2],
    damp: f32,
    low: f32,
    pulse: f32,
    width: f32,
    amp: f32,
    d_amp: f32,
    d_width: f32,
    d_pulse: f32,
    engaged: bool,
}

pub(super) struct Colour {
    pub hz: f32,
    pub rate: f32,
    pub join: f32,
    pub air: f32,
    pub edge: f32,
    pub age: f32,
    pub phase: f32,
    pub level: f32,
    pub frames: f32,
}

impl Ensemble {
    pub fn new(seed: f32) -> Self {
        let members = std::array::from_fn(|i| Member {
            phase: ([0.11, 0.64, 0.41, 0.92, 0.17, 0.39][i] + seed * (i as f32 + 1.) * 0.14)
                .rem_euclid(1.),
            pan: [-0.47, 0.48, 0.67, -0.65, -0.86, 0.87][i],
            ..Default::default()
        });
        Self {
            members,
            ..Default::default()
        }
    }

    /// Returns the trim for the modal layer. The same envelope governs
    /// both, including when a short attack opens into a different material.
    pub fn set(&mut self, p: &Patch, x: Colour) -> f32 {
        let start = p.family.shell();
        let end = p.end().shell();
        let mix = |values: [f32; 8]| values[start] + x.join * (values[end] - values[start]);
        let bright = x.edge;
        let motion = p.motion * 0.01;
        let open = 0.28 + 0.72 * bright;
        let diffuse = |family| {
            if family == super::Family::Tide {
                0.26
            } else {
                1.
            }
        };
        let weight = diffuse(p.family) + x.join * (diffuse(p.end()) - diffuse(p.family));
        let power = mix([0.19, 0., 0., 0.44, 0.099, 0.52, 0.53, 0.39]) * open * weight;
        let spin = 1. - (-x.age * (21. + p.punch * 0.68)).exp();
        let lower = 0.42 + 0.58 * ((x.hz - 67.) / 189.).clamp(0., 1.);
        let weight = power
            * spin
            * (0.62 + 0.52 * x.air)
            * lower
            * ((x.rate * 0.27 - x.hz) / (x.rate * 0.16)).clamp(0., 1.);
        let target = x.level * weight;
        let ease = 1. / x.frames;
        if self.amp.abs() < 1e-8 && target.abs() < 1e-8 {
            self.amp = 0.;
            self.d_amp = 0.;
            self.engaged = false;
            return 1.;
        }
        let slow = x.age * (0.28 + motion * 0.87) * TAU + x.phase;
        let movement = slow.sin();
        let spread = (0.0018 + x.air * 0.0105 + motion * 0.002)
            * mix([0.75, 0., 0., 0.74, 0.68, 1.1, 1.57, 1.]);
        let sweep = 1. - mix([0.014, 0., 0., 0.031, 0.009, 0., 0., 0.022]) * (-x.age / 0.042).exp();
        let mut w = movement;
        for (i, s) in self.members.iter_mut().enumerate() {
            let cluster = [-0.31, 0.33, -0.71, 0.63, -1.08, 1.04][i];
            let spread = spread * (cluster + 0.13 * motion * w);
            s.step = (x.hz / x.rate * sweep * (1. + spread)).clamp(1e-7, 0.32);
            s.inv = s.step.recip();
            w = 1.6 * w * w - 0.84;
        }
        // Cut the moving component away from the fundamental. A second,
        // gentler low pass lets the upper harmonics bloom with the path.
        let hpf = (x.hz * (1.53 - 0.54 * x.air)).max(148.);
        let lpf = (492. + 9700. * open * open + 990. * x.air)
            * mix([1., 0.31, 0.45, 0.89, 0.69, 0.73, 0.59, 1.]);
        self.low = 1. - (-TAU * hpf / x.rate).exp();
        self.damp = 1. - (-TAU * lpf / x.rate).exp();
        let width = (0.49 - 0.29 * bright + 0.125 * movement * (0.28 + motion)).clamp(0.07, 0.59);
        let pulse =
            mix([0.67, 0., 0., 0.21, 0.56, 0.43, 0.88, 0.82]) * (0.40 + 0.66 * (1. - x.air));
        if !self.engaged {
            self.width = width;
            self.pulse = pulse;
        }
        self.engaged = true;
        self.d_width = (width - self.width) * ease;
        self.d_pulse = (pulse - self.pulse) * ease;
        self.d_amp = (target - self.amp) * ease;
        (1. - 0.51 * weight * weight).max(0.48)
    }

    #[inline]
    pub fn frame(&mut self) -> [f32; 2] {
        if !self.engaged {
            return [0.; 2];
        }
        self.amp += self.d_amp;
        self.width += self.d_width;
        self.pulse += self.d_pulse;
        let mut out = [0., 0.];
        for s in &mut self.members {
            let v = s.sample(self.width, self.pulse);
            out[0] += v;
            out[1] += v * s.pan;
        }
        for (j, a) in out.iter_mut().enumerate() {
            for k in 0..2 {
                self.hp[k][j] += self.low * (*a - self.hp[k][j]);
                *a -= self.hp[k][j];
                self.lp[k][j] += self.damp * (*a - self.lp[k][j]);
                *a = self.lp[k][j];
            }
            *a *= self.amp;
        }
        out
    }
}
