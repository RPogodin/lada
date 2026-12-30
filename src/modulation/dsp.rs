//! Independent, allocation-free processing before voices are mixed. Both
//! the standalone and the plug-in monitor use mid/side pairs here.
use super::{Axis, Modulation};

pub(crate) type Values = [f32; 8];
pub(crate) const UNITY: Values = [0., 0., 1., 0., 0., 0., 0., 0.];

pub(crate) fn values(m: &Modulation, phase: f64) -> Values {
    let v = |a: Axis| a.value(m, phase);
    from_controls(Axis::ALL.map(v))
}

pub(crate) fn from_controls(raw: [f64; 8]) -> Values {
    let v = |a: Axis| raw[a as usize];
    // Gains interpolate linearly between dB handles. A value of 64
    // bypasses the shelf. Endpoints are -12 and +12 dB.
    let shelf = |value: f64| {
        let t = (value - 64.) / if value < 64. { 64. } else { 63. };
        (10f64.powf(t * 0.6) - 1.) as f32
    };
    [
        (v(Axis::Pressure) / 127.) as f32,
        ((v(Axis::Slide) - 64.) / 64.) as f32,
        (v(Axis::Level) / 127.) as f32,
        shelf(v(Axis::Low)),
        shelf(v(Axis::High)),
        (v(Axis::Compress) / 127.) as f32,
        (v(Axis::Drive) / 127.) as f32,
        ((v(Axis::Pan) - 64.) / if v(Axis::Pan) < 64. { 64. } else { 63. }) as f32,
    ]
}

#[derive(Default, Debug, Clone, Copy)]
pub(crate) struct Processor {
    tilt: [f32; 2],
    bass: [f32; 2],
    body: [f32; 2],
    follower: f32,
}

impl Processor {
    #[inline]
    pub(crate) fn run(&mut self, mut sample: [f32; 2], controls: Values, scale: f32) -> [f32; 2] {
        let [pressure, slide, level, low, high, amount, drive, pan] = controls;
        let tilt = if slide < 0. { slide } else { slide * 1.6 };
        for (i, x) in sample.iter_mut().enumerate() {
            self.tilt[i] += 0.15 * (*x - self.tilt[i]);
            *x = (*x + (*x - self.tilt[i]) * tilt) * (1. + 0.75 * pressure);
            self.bass[i] += (0.03 * scale).min(1.) * (*x - self.bass[i]);
            self.body[i] += (0.38 * scale).min(1.) * (*x - self.body[i]);
            *x += low * self.bass[i] + high * (*x - self.body[i]);
            if drive > 0. {
                let driven = *x * (1. + 8. * drive);
                *x += drive * (driven / (1. + driven.abs()) - *x);
            }
        }
        // Linked detector on the stereo peak, ~4 ms attack / 80 ms release.
        // Interpolate dry and gain-reduced signals, with no make-up gain.
        let peak = sample[0].abs() + sample[1].abs();
        let k = if peak > self.follower {
            1. / 192.
        } else {
            1. / 3840.
        };
        self.follower += (peak - self.follower) * (k * scale).min(1.);
        let reduction = if amount > 0. && self.follower > 0.09 {
            0.75 * amount * (1. - 0.09 / self.follower)
        } else {
            0.
        };
        let gain = level * (1. - reduction);
        if pan != 0. {
            let [m, s] = sample;
            let (r, l) = ((pan + 1.) * std::f32::consts::FRAC_PI_4).sin_cos();
            let a = (m + s) * l * std::f32::consts::FRAC_1_SQRT_2;
            let b = (m - s) * r * std::f32::consts::FRAC_1_SQRT_2;
            sample = [a + b, a - b];
        }
        sample.map(|x| x * gain)
    }
}

#[cfg(feature = "plugin")]
#[derive(Debug, Clone, Copy)]
pub(crate) struct Smoother {
    value: Values,
    target: Values,
    left: u32,
}
#[cfg(feature = "plugin")]
impl Default for Smoother {
    fn default() -> Self {
        Self {
            value: UNITY,
            target: UNITY,
            left: 0,
        }
    }
}
#[cfg(feature = "plugin")]
impl Smoother {
    pub fn set(&mut self, values: Values, frames: u32) {
        if self.target != values || frames == 0 {
            self.left = frames;
            self.target = values;
            if frames == 0 {
                self.value = values;
            }
        }
    }
    #[inline]
    pub fn frame(&mut self) -> Values {
        if self.left > 0 {
            for (v, t) in self.value.iter_mut().zip(self.target) {
                *v += (t - *v) / self.left as f32;
            }
            self.left -= 1;
        }
        self.value
    }
}
