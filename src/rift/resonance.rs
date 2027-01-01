//! A sympathetic register tuned from note onsets, including fractional pitch.
//! Each pitch contributes four damped complex poles. The complex response
//! gives us a decorrelated width channel without detuning the centre.
//! There is no feedback from the wet mix or synthetic note trigger.
use std::f32::consts::TAU;

// Only the latest six distinct pitches take part. Each mode has
// |pole| < 1 and a passband gain near one before the mix and ducking.
const TONES: usize = 6;
const MODES: usize = 4;
const PAN: [f32; MODES] = [-0.74, 0.65, 0.42, -0.5];
#[derive(Clone, Copy, Default)]
struct Tone {
    real: [f32; MODES],
    imag: [f32; MODES],
    gain: [f32; MODES],
    a: [f32; MODES],
    b: [f32; MODES],
    energy: f32,
    target: f32,
    duration: f32,
    direction: f32,
    hz: f32,
}
impl Tone {
    fn new(hz: f32, rate: f32, space: f32, direction: f32) -> Self {
        let start = ((201. / hz).ceil() as i32).max(2);
        let mut tone = Self {
            hz,
            direction,
            ..Self::default()
        };
        for i in 0..MODES {
            let f = hz * (start + i as i32) as f32;
            if f > 7800. || f > rate * 0.41 {
                continue;
            }
            let (s, c) = (TAU * f / rate).sin_cos();
            let decay = (0.025 + 0.11 * space * space) / (1. + f / 4600.);
            let loss = 1. / (rate * decay);
            let weight = [1., 0.92, 0.83, 0.7][i];
            tone.a[i] = (1. - loss) * c;
            tone.b[i] = (1. - loss) * s;
            tone.gain[i] = 2. * loss * weight;
        }
        tone
    }
    #[inline]
    fn run(&mut self, x: f32, per_frame: f32) -> [f32; 2] {
        let mut mid = [0.; MODES];
        let mut side = [0.; MODES];
        for i in 0..MODES {
            let (r, j) = (self.real[i], self.imag[i]);
            self.real[i] = self.a[i] * r - self.b[i] * j + self.gain[i] * x;
            self.imag[i] = self.b[i] * r + self.a[i] * j;
            // The quadrature component keeps the response from simply
            // doubling a matching overtone in a long chord.
            mid[i] = self.imag[i];
            side[i] = self.real[i] * PAN[i];
        }
        self.duration -= per_frame;
        let amplitude = self.energy * (self.duration * 64.).clamp(0., 1.);
        let target = self.target * (self.duration * 3.).clamp(0., 1.);
        self.energy += (target - self.energy) * 200. * per_frame;
        [
            mid.into_iter().sum::<f32>() * amplitude,
            side.into_iter().sum::<f32>() * amplitude * self.direction,
        ]
    }
}

#[derive(Default)]
pub(super) struct Register {
    count: usize,
    times: usize,
    pitches: [Tone; TONES],
    correction: [f32; 2],
    cursor: usize,
}
impl Register {
    pub fn strike(&mut self, hz: f32, rate: f32, velocity: f32, space: f32) {
        if space <= 0. || !(18.0..3900.).contains(&hz) {
            return;
        }
        let near = self.pitches[..self.count]
            .iter()
            .position(|v| (v.hz - hz).abs() < hz * 0.00001);
        let tone = if let Some(i) = near {
            &mut self.pitches[i]
        } else {
            let i = if self.count < TONES {
                self.count += 1;
                self.count - 1
            } else {
                let first = self
                    .pitches
                    .iter()
                    .enumerate()
                    .min_by(|(_, x), (_, y)| x.duration.total_cmp(&y.duration))
                    .unwrap()
                    .0;
                // Fade the last output of a stolen string for a few ms.
                let [m, s] = self.pitches[first].run(0., 0.);
                self.correction[0] += m;
                self.correction[1] += s;
                first
            };
            self.times = self.times.wrapping_add(1);
            let direction = if self.times.is_multiple_of(2) {
                1.
            } else {
                -1.
            };
            self.pitches[i] = Tone::new(hz, rate, space, direction);
            &mut self.pitches[i]
        };
        tone.duration = 0.76 + space * 1.1;
        tone.target = velocity.clamp(0., 1.).sqrt() * 0.76 + 0.24;
    }
    #[inline]
    pub fn run(&mut self, x: f32, rate: f32, space: f32, level: f32) -> [f32; 2] {
        if self.count == 0 && self.correction == [0., 0.] {
            return [0.; 2];
        }
        let mut pair = self.correction;
        let mut i = 0;
        while i < self.count {
            let [m, s] = self.pitches[i].run(x, 1. / rate);
            pair[0] += m;
            pair[1] += s;
            if self.pitches[i].duration <= 0. {
                self.count -= 1;
                self.pitches.swap(i, self.count);
            } else {
                i += 1;
            }
        }
        if self.cursor.is_multiple_of(64) {
            for mode in &mut self.pitches[..self.count] {
                for v in mode.real.iter_mut().chain(mode.imag.iter_mut()) {
                    if v.abs() < 1e-19 {
                        *v = 0.;
                    }
                }
            }
        }
        self.cursor = self.cursor.wrapping_add(1);
        for x in &mut self.correction {
            *x *= 0.985;
            if x.abs() < 1e-13 {
                *x = 0.;
            }
        }
        let pressure = pair[0].abs() + pair[1].abs();
        let amount = space * (0.6 + 1.35 * space) / (1. + level * 0.9 + pressure * 1.12);
        let mid = pair[0] * amount;
        let side = pair[1] * amount * 0.86;
        [mid + side, mid - side]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_matching_overtone_sets_a_quarter_tone_string_in_motion() {
        let response = |offset: f32| {
            let mut r = Register::default();
            let root = 220. * 2f32.powf(1. / 24.);
            let rate = 48000.;
            r.strike(root, rate, 0.8, 1.);
            let mut power = 0.;
            for i in 0..33600 {
                let drive = if i < 24000 {
                    (TAU * (root * 2. + offset) * i as f32 / rate).sin() * 0.13
                } else {
                    0.
                };
                let [a, b] = r.run(drive, rate, 1., 0.22);
                if i >= 24000 {
                    power += a * a + b * b;
                }
            }
            power
        };
        assert!(response(0.) > 12. * response(-12.9));
    }

    #[test]
    fn bounded_register_never_self_excites_and_returns_to_digital_silence() {
        for rate in [12000., 44100., 48000., 96000., 192000.] {
            let mut r = Register::default();
            for i in 0..64 {
                let hz = 150. * (1. + i as f32 * 0.1);
                r.strike(hz, rate, 1., 1.);
                r.strike(hz, rate, 1., 1.);
                assert_eq!(r.count, (i + 1).min(TONES));
                for _ in 0..96 {
                    let out = r.run(if i < 16 { 0. } else { 0.3 }, rate, 1., 0.1);
                    assert!(out.iter().all(|v| v.is_finite() && v.abs() < 2.));
                    if i < 16 {
                        assert_eq!(out, [0., 0.]);
                    }
                }
            }
            for _ in 0..(2. * rate) as usize {
                r.run(0., rate, 1., 0.);
            }
            assert_eq!(r.count, 0);
            assert_eq!(r.run(0., rate, 1., 0.), [0., 0.]);
        }
    }
}
