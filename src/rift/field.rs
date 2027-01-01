//! Per-instrument reflections. The early return is deliberately high-passed
//! and ducked by the direct sound. The late room receives an octave of the
//! upper spectrum through a pair of overlapping read heads. Never feed that
//! octave back into the pitch shifter. Four stereo allpasses diffuse the
//! late return, separate from the staggered, signed first reflections.
use super::{Family, Patch};
use crate::wave;

#[path = "charge.rs"]
mod charge;
pub(crate) use charge::Charge;
#[path = "resonance.rs"]
mod resonance;

type Pair = [f32; 2];

const SIZE: usize = 32768;

// At 48 kHz. Unequal stereo paths, alternating signs and increasing
// density keep the direct sound distinct on a single short note.
const EARLY: [(usize, usize, f32); 16] = [
    (359, 421, 0.41),
    (619, 547, -0.29),
    (853, 911, 0.40),
    (1073, 1009, 0.46),
    (1163, 1249, -0.33),
    (1373, 1429, 0.28),
    (1543, 1601, 0.33),
    (1759, 1667, -0.31),
    (1823, 1871, -0.26),
    (2083, 2029, 0.25),
    (2179, 2129, -0.28),
    (2311, 2389, 0.25),
    (2459, 2531, 0.22),
    (2621, 2647, -0.21),
    (2767, 2687, 0.20),
    (2843, 2897, -0.21),
];

struct Diffusion {
    lines: [Box<[Pair]>; 4],
    offset: [[usize; 2]; 16],
    delays: [[usize; 2]; 4],
    rate: f32,
}

impl Diffusion {
    fn new() -> Self {
        Self {
            lines: std::array::from_fn(|_| vec![[0.; 2]; 4096].into_boxed_slice()),
            offset: [[0; 2]; 16],
            delays: [[0; 2]; 4],
            rate: 0.,
        }
    }
    fn configure(&mut self, rate: f32) {
        let scale = |n: usize| (n as f32 * rate / 48000.).round() as usize;
        self.offset = EARLY.map(|(l, r, _)| [scale(l), scale(r)]);
        self.delays = [[89, 131], [277, 239], [467, 521], [839, 751]].map(|pair| pair.map(scale));
        self.rate = rate;
    }
    fn scatter(&self, cursor: usize, ring: &[Pair]) -> Pair {
        let mut y = [0.; 2];
        for (i, &(_, _, amp)) in EARLY.iter().enumerate() {
            let [l, r] = self.offset[i];
            let j = (i / 3) & 1;
            y[0] += ring[cursor.wrapping_sub(l) & (SIZE - 1)][j] * amp;
            y[1] += ring[cursor.wrapping_sub(r) & (SIZE - 1)][1 - j] * amp;
        }
        y
    }
    fn spread(&mut self, cursor: usize, mut x: Pair) -> Pair {
        for (i, line) in self.lines.iter_mut().enumerate() {
            let k = [0.58, -0.61, 0.64, -0.56][i];
            for (j, a) in x.iter_mut().enumerate() {
                let read = cursor.wrapping_sub(self.delays[i][j]) & 4095;
                let v = line[read][j] - k * *a;
                let feedback = *a + k * v;
                line[cursor & 4095][j] = if feedback.abs() < 1e-19 { 0. } else { feedback };
                *a = v;
            }
        }
        x
    }
}
pub(crate) struct Field {
    pub(crate) charge: Charge,
    pub(crate) preview: Charge,
    strings: resonance::Register,
    ring: Box<[Pair]>,
    cursor: usize,
    phase: f32,
    room: wave::Space,
    diffusion: Diffusion,
    hp: Pair,
    lp: [Pair; 2],
    level: f32,
    space: f32,
    shimmer: f32,
    echo: f32,
    echo_target: f32,
    target: Pair,
    window: [f32; 2],
    delta: [f32; 2],
}
fn mix(p: &Patch) -> Pair {
    let bright = p.path[4][1] * 0.01;
    let amount = match p.end() {
        Family::Bass => 0.0,
        Family::Prism => 0.44,
        Family::Flux => 0.17,
        Family::Arc => 0.29,
        Family::Tide => 0.42,
        Family::Glass | Family::Pad => 0.34,
        Family::Brass | Family::Pluck => 0.15,
        _ => 0.26,
    };
    [p.space * 0.01, bright * amount]
}
impl Field {
    pub fn new(p: &Patch) -> Self {
        let target = mix(p);
        Self {
            charge: Charge::default(),
            preview: Charge::default(),
            strings: resonance::Register::default(),
            ring: vec![[0.; 2]; SIZE].into_boxed_slice(),
            cursor: 0,
            phase: 0.,
            hp: [0.; 2],
            lp: [[0.; 2]; 2],
            level: 0.,
            space: target[0],
            shimmer: target[1],
            echo: p.motion * 0.01,
            echo_target: p.motion * 0.01,
            target,
            window: [0., 1.],
            delta: [0.; 2],
            diffusion: Diffusion::new(),
            room: wave::Space::new(&wave::Patch {
                chorus: 0.,
                delay: 25.,
                division: 3,
                feedback: 45.,
                room: 91.,
                tail: 84.,
                damping: 32.,
                ..Default::default()
            }),
        }
    }
    pub fn clear(&mut self) {
        self.charge = Charge::default();
        self.preview = Charge::default();
        self.strings = resonance::Register::default();
        self.room.clear();
        for line in &mut self.diffusion.lines {
            line.fill([0.; 2]);
        }
        self.ring.fill([0.; 2]);
        self.cursor = 0;
        self.hp = [0.; 2];
        self.lp = [[0.; 2]; 2];
        self.phase = 0.;
        self.level = 0.;
        self.window = [0., 1.];
        self.delta = [0.; 2];
        self.space = self.target[0];
        self.shimmer = self.target[1];
        self.echo = self.echo_target;
    }
    pub fn set(&mut self, p: &Patch) {
        self.target = mix(p);
        self.echo_target = p.motion * 0.01;
    }
    pub fn strike(&mut self, hz: f32, rate: f32, velocity: f32) -> f32 {
        self.strings.strike(hz, rate, velocity, self.space);
        self.charge.strike(rate, velocity)
    }
    pub fn audition(&mut self, hz: f32, rate: f32, velocity: f32) -> f32 {
        self.strings.strike(hz, rate, velocity, self.space);
        self.preview.strike(rate, velocity)
    }
    #[inline]
    fn tap(&self, d: f32, k: usize) -> f32 {
        let i = self.cursor.wrapping_sub(d as usize) & (SIZE - 1);
        let x = self.ring[i][k];
        x + (self.ring[i.wrapping_sub(1) & (SIZE - 1)][k] - x) * d.fract()
    }
    pub fn run(&mut self, x: Pair, rate: f32, bpm: f32) -> Pair {
        self.charge.tick();
        self.preview.tick();
        let hz = rate.clamp(12000., 192000.);
        if self.diffusion.rate != hz {
            self.diffusion.configure(hz);
        }
        let slew = 85. / hz;
        self.space += slew * (self.target[0] - self.space);
        self.shimmer += slew * (self.target[1] - self.shimmer);
        let mut feed = [0.; 2];
        for k in 0..2 {
            self.hp[k] += (884. / hz) * (x[k] - self.hp[k]);
            let dry = x[k] - self.hp[k];
            self.lp[0][k] += (29000. / hz).min(0.82) * (dry - self.lp[0][k]);
            self.lp[1][k] += (29000. / hz).min(0.82) * (self.lp[0][k] - self.lp[1][k]);
        }
        // Denormal numbers can make a fully released chord more expensive
        // than a sounding one. Clear only inaudible residual filter memory.
        if self.cursor & 31 == 0 {
            for y in self.hp.iter_mut().chain(self.lp.iter_mut().flatten()) {
                if y.abs() < 1e-20 {
                    *y = 0.;
                }
            }
            if self.level.abs() < 1e-20 {
                self.level = 0.;
            }
            if self.space.abs() < 1e-20 {
                self.space = 0.;
            }
            if self.shimmer.abs() < 1e-20 {
                self.shimmer = 0.;
            }
            if self.echo.abs() < 1e-20 {
                self.echo = 0.;
            }
        }
        self.ring[self.cursor] = self.lp[1];
        let left = x[0].abs().max(x[1].abs());
        self.level += (left - self.level)
            * if left > self.level {
                580. / hz
            } else {
                6. / hz
            };
        if self.cursor & 31 == 0 {
            let a = (0.5 - 0.5 * (self.phase * std::f32::consts::TAU).cos()).clamp(0., 1.);
            self.delta = [(a - self.window[0]) / 32., (1. - a - self.window[1]) / 32.];
        }
        for i in 0..2 {
            self.window[i] += self.delta[i];
        }
        let delay = hz * 0.078;
        let early = self.diffusion.scatter(self.cursor, &self.ring);
        for k in 0..2 {
            let cross = 1 - k;
            let a = self.tap(hz * [0.023, 0.031][k], k);
            let b = self.tap(hz * [0.051, 0.043][k], cross);
            let oct = self.window[0] * self.tap(hz * 0.032 + (1. - self.phase) * delay, cross)
                + self.window[1]
                    * self.tap(
                        hz * 0.032 + (1. - (self.phase + 0.5).fract()) * delay,
                        cross,
                    );
            feed[k] = a * 0.61 + b * 0.17 + early[k] * 0.46 + oct * self.shimmer;
        }
        let feed = self.diffusion.spread(self.cursor, feed);
        self.cursor = (self.cursor + 1) & (SIZE - 1);
        self.phase = (self.phase + 1. / delay).fract();
        self.echo += (self.echo_target - self.echo) * slew;
        self.room.scene(self.space, self.echo);
        let wet = self.room.run(feed, rate, bpm);
        let amount = self.space * (0.79 + 0.49 * self.space) / (1. + 0.53 * self.level);
        let reflected = std::array::from_fn::<_, 2, _>(|k| {
            early[k] * (0.27 + 0.12 * (1. - self.space)) + (wet[k] - feed[k]) * 1.34
        });
        let mid = (reflected[0] + reflected[1]) * 0.5;
        let side = (reflected[0] - reflected[1]) * (0.37 + 0.09 * self.space);
        let [a, b] = self
            .strings
            .run((x[0] + x[1]) * 0.5, hz, self.space, self.level);
        [
            x[0] + (mid + side) * amount + a,
            x[1] + (mid - side) * amount + b,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn impulse(f: &mut Field, rate: f32, i: usize) -> Pair {
        f.run(if i == 0 { [1., 1.] } else { [0.; 2] }, rate, 120.)
    }

    #[test]
    fn size_changes_decay_as_well_as_reflection_level() {
        let response = |size| {
            let p = Patch {
                space: size,
                motion: 0.,
                ..Default::default()
            };
            let mut field = Field::new(&p);
            let mut early = 0.;
            let mut late = 0.;
            for i in 1..=24001 {
                let [l, r] = impulse(&mut field, 24000., i - 1);
                if i == 1 {
                    assert_eq!([l, r], [1.; 2]);
                } else if i < 7200 {
                    early += l * l + r * r;
                } else {
                    late += l * l + r * r;
                }
            }
            (early, late)
        };
        assert_eq!(response(0.), (0., 0.));
        let (short, short_tail) = response(25.);
        let (wide, wide_tail) = response(96.);
        assert!(short > 0. && wide > short);
        assert!(wide_tail / wide > 2. * short_tail / short);
    }

    #[test]
    fn released_field_clears_inaudible_filter_state_and_restarts_exactly() {
        let p = Patch::default();
        let mut field = Field::new(&p);
        let reference = (0..3000)
            .map(|i| impulse(&mut field, 12000., i))
            .collect::<Vec<_>>();
        assert!(reference.iter().any(|a| a[0] != a[1]));
        for i in 3000..120000 {
            let pair = impulse(&mut field, 12000., i);
            assert!(pair.into_iter().all(f32::is_finite));
        }
        assert_eq!(field.hp, [0.; 2]);
        assert_eq!(field.lp, [[0.; 2]; 2]);
        assert_eq!(field.level, 0.);
        field.clear();
        for (i, pair) in reference.into_iter().enumerate() {
            assert_eq!(pair, impulse(&mut field, 12000., i));
        }
    }
}
