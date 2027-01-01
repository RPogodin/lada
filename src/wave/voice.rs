use super::{
    Patch,
    tables::{Band, Oscillator},
};
use std::f32::consts::{PI, TAU};
type Pair = [f32; 2];

mod live;
pub(crate) use live::Sweep;

// EDO and fixed intervals have one entry. Unequal tunings repeat after
// at most twelve degrees. Build this table only on the control thread.
#[derive(Clone, Copy)]
struct Ratios {
    values: [f64; 12],
    period: i32,
}
impl Ratios {
    fn new(p: &Patch, grid: crate::temperament::Grid) -> Self {
        let period = grid
            .temperament
            .filter(|_| p.snap_b)
            .map_or(1, |t| t.rows());
        let mut values = [1.; 12];
        for i in 0..period {
            values[i as usize] = (p.interval_cents(grid, i) / 1200.).exp2();
        }
        Self { values, period }
    }
    fn at(&self, step: i32) -> f64 {
        self.values[step.rem_euclid(self.period) as usize]
    }
}

pub(crate) struct Instrument {
    p: Patch,
    a: Oscillator,
    b: Oscillator,
    pitches: [f64; 7],
    pans: [Pair; 7],
    ratios: Ratios,
    norm: f32,
    gain: f32,
}
impl Instrument {
    pub(crate) fn set_live(&mut self, id: usize, plain: f32) {
        self.p.set_live(id, plain);
        match id {
            11 => self.a.position = plain * 0.01,
            12 => self.b.position = plain * 0.01,
            25 => self.gain = 10f32.powf(plain / 20.),
            _ => {}
        }
    }
    pub fn release(&self) -> f32 {
        self.p.release * 0.001
    }
    pub fn new(p: &Patch, grid: crate::temperament::Grid) -> Self {
        let ratios = Ratios::new(p, grid);
        let pitch = |i: usize| {
            if p.unison == 1 {
                0.
            } else {
                2. * i as f32 / (p.unison - 1) as f32 - 1.
            }
        };
        let pitches = std::array::from_fn(|i| (f64::from(p.detune * pitch(i)) / 1200.).exp2());
        let pans = std::array::from_fn(|i| {
            let (r, l) = ((1. + pitch(i) * p.spread * 0.01) * PI * 0.25).sin_cos();
            [l * std::f32::consts::SQRT_2, r * std::f32::consts::SQRT_2]
        });
        let [a, b] = p.oscillators();
        Self {
            p: p.clone(),
            a,
            b,
            pitches,
            pans,
            ratios,
            norm: 1. / (p.unison as f32).powf(0.67),
            gain: 10f32.powf(p.output / 20.),
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Filter {
    i1: Pair,
    i2: Pair,
    g: f32,
    k: f32,
    a: f32,
}
impl Filter {
    fn tune(&mut self, cutoff: f32, res: f32, rate: f32) {
        self.g = (PI * (cutoff / (2. * rate)).clamp(0.00005, 0.22)).tan();
        self.k = 1.48 - 1.29 * res * 0.01;
        self.a = 1. / (1. + self.g * (self.g + self.k));
    }
    #[inline]
    fn run(&mut self, x: f32, i: usize, mode: u8) -> f32 {
        if mode == 4 {
            return x;
        }
        let bp = (self.i1[i] + self.g * (x - self.i2[i])) * self.a;
        let lp = self.i2[i] + self.g * bp;
        self.i1[i] = 2. * bp - self.i1[i];
        self.i2[i] = 2. * lp - self.i2[i];
        let hp = x - self.k * bp - lp;
        match mode {
            0 => lp,
            1 => hp,
            2 => bp,
            _ => lp + hp,
        }
    }
}
#[derive(Clone, Copy, Default)]
pub(crate) struct Voice {
    phases: [f64; 7],
    sub: f64,
    b: f64,
    ratio: f64,
    lfo: f64,
    offset: f32,
    age: u64,
    rate: f32,
    filter: Filter,
    attack: f32,
    decay: f32,
    decay_step: f32,
    release_step: f32,
    env: f32,
    sweep: f32,
    sweep_step: f32,
    rise: f32,
    velocity: f32,
    noise: u32,
    trans: f32,
    transient_step: f32,
    a_band: Band,
    b_band: Band,
    sub_band: Band,
    step: f64,
    pitch_delta: f64,
    lfo_step: f64,
    pulse: f32,
    pulse_step: f32,
    amp: Pair,
    amp_step: Pair,
    scan: f32,
    idx: f32,
    vel_cut: f32,
    hist: [Pair; 11],
    head: usize,
}
// The last editable node interpolates into the first. Even a pulse
// or a step pattern is slewed to avoid clicks in volume and pan.
fn motion(p: &Patch, x: f32) -> f32 {
    let edge = |v: f32| (v * 32.).min(1.);
    match p.lfo {
        1 => 1. - 4. * (x - 0.5).abs(),
        2 => {
            if x < 0.96875 {
                x * (64. / 31.) - 1.
            } else {
                (1. - x) * 64. - 1.
            }
        }
        3 => {
            if x < 0.5 {
                2. * edge(x) - 1.
            } else {
                1. - 2. * edge(x - 0.5)
            }
        }
        4 => {
            let pattern = [1., -0.75, 0., -1., 0.8, -0.5, 0.4, -1.];
            let j = ((x * 8.) as usize) & 7;
            let prev = pattern[(j + 7) & 7];
            prev + (pattern[j] - prev) * edge((x * 8.).fract() / 8.)
        }
        5 => {
            let t = x * 16.;
            let i = (t as usize) & 15;
            let a = p.cycle[i];
            (a + (p.cycle[(i + 1) & 15] - a) * t.fract()) * 0.01
        }
        _ => (x * TAU).sin(),
    }
}

fn random(seed: &mut u32) -> f32 {
    let mut x = *seed;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *seed = x;
    x as i32 as f32 / i32::MAX as f32
}
impl Voice {
    pub fn new(
        inst: &Instrument,
        rate: f32,
        bpm: f32,
        seed: u32,
        vel: f32,
        step: i32,
        (age, cycles): (u64, f64),
    ) -> Self {
        let p = &inst.p;
        let ratio = inst.ratios.at(step);
        let mut noise = seed | 1;
        let phase = p.phase as f64 * 0.005;
        let phases = std::array::from_fn(|i| {
            (cycles * inst.pitches[i] + (1. + random(&mut noise) as f64) * phase).fract()
        });
        let seconds = rate * 0.001;
        let attack = p.attack * seconds;
        let decay_step = (-4. / (p.decay * seconds)).exp();
        let transient_step = (-1. / (0.048 * rate)).exp();
        let sweep_step = (-4. / (p.fall * seconds)).exp();
        let rise = p.rise * seconds;
        let hz = if p.sync > 0 {
            bpm / 60. / [1., 0.25, 0.5, 1., 2., 4., 8., 16.][p.sync as usize]
        } else {
            p.speed
        };
        let lfo_step = hz as f64 / rate as f64;
        let pulse_step = (-6. / (p.punch_ms * seconds)).exp();
        Self {
            rate,
            age,
            phases,
            noise,
            attack,
            decay_step,
            decay: decay_step.powf((age as f32 - attack).max(0.)),
            release_step: (-8.0 / (p.release * seconds)).exp(),
            b: (cycles * ratio + 0.07).fract(),
            ratio,
            sub: (cycles * 0.5).fract(),
            lfo: (lfo_step * age as f64).fract(),
            lfo_step,
            pulse: p.punch * pulse_step.powf(age as f32),
            pulse_step,
            amp: [1.; 2],
            offset: random(&mut noise) * PI,
            sweep: sweep_step.powf((age as f32 - rise).max(0.)),
            rise,
            sweep_step,
            velocity: vel,
            vel_cut: p.vel * (vel - 0.7),
            trans: transient_step.powf(age as f32),
            transient_step,
            ..Default::default()
        }
    }
    pub fn quiet(&self) -> bool {
        self.env < 0.0004
    }
    #[inline]
    pub fn frame(&mut self, inst: &Instrument, step: f64, off: bool) -> Pair {
        let p = &inst.p;
        let t = self.age as f32;
        if off {
            self.env *= self.release_step;
        } else if t < self.attack {
            let f = t / self.attack;
            self.env = f * (2. - f);
        } else {
            let sustain = p.sustain * 0.01;
            self.env = sustain + (1. - sustain) * self.decay;
            self.decay *= self.decay_step;
        }
        let sweep = if t < self.rise {
            t / self.rise
        } else {
            let v = self.sweep;
            self.sweep *= self.sweep_step;
            v
        };
        if self.age & 15 == 0 || self.step == 0. || (step - self.step).abs() > self.step * 0.05 {
            let lfo = motion(p, self.lfo as f32);
            if p.tremolo != 0. || p.auto_pan != 0. {
                let v = 1. - p.tremolo * 0.005 * (1. - lfo);
                let angle = (1. + p.auto_pan * 0.01 * lfo) * PI * 0.25;
                let (r, l) = angle.sin_cos();
                let next = [l, r].map(|s| v * s * std::f32::consts::SQRT_2);
                if self.step == 0. {
                    self.amp = next;
                }
                let span = 16 - (self.age & 15);
                self.amp_step = std::array::from_fn(|i| (next[i] - self.amp[i]) / span as f32);
            }
            let drift = (t / self.rate * 1.73 + self.offset).sin();
            let delta = (p.vibrato * lfo * (1. - self.trans) + p.drift * drift) / 1200.;
            self.step = step;
            self.scan = p.scan * 0.01 * lfo;
            let rate = step as f32 * 1.031 * (self.pulse.max(0.) / 1200.).exp2();
            // Keep FM sidebands down in the highest registers.
            let mod_rate = rate * self.ratio as f32;
            self.idx = (p.fm * 0.0038 * (0.24 + 0.76 * sweep) * (0.65 + 0.35 * self.velocity))
                .min(((0.44 - rate) / mod_rate.max(1e-6) - 1.5).max(0.) * 0.04);
            self.a_band = Band::new(rate + mod_rate * self.idx * 4.);
            self.b_band = Band::new(mod_rate);
            self.sub_band = Band::new(rate * 0.5);
            let cents = p.sweep * sweep + p.movement * lfo + self.vel_cut;
            let key = (step as f32 * self.rate / 261.6256)
                .max(0.01)
                .powf(p.key * 0.01);
            self.filter.tune(
                (p.cutoff * key * cents.exp2()).clamp(20., 21000.),
                p.res,
                self.rate,
            );
            self.pitch_delta = delta.exp2() as f64;
        }
        self.lfo += self.lfo_step;
        self.lfo -= self.lfo.floor();
        let mut inc = 0.5 * step * self.pitch_delta;
        if self.pulse.abs() > 0.0001 {
            inc *= (self.pulse as f64 / 1200.).exp2();
            self.pulse *= self.pulse_step;
        }
        let mix = p.mix * 0.01;
        let mut result = [0.; 2];
        for subframe in 0..2 {
            let osc_b = inst.b.sample(self.b as f32, self.b_band, -self.scan);
            let shift = osc_b * self.idx;
            let mut out = [0f32; 2];
            for i in 0..p.unison as usize {
                let phase = (self.phases[i] as f32 + 2. + shift).fract();
                let a = inst.a.sample(phase, self.a_band, self.scan);
                out[0] += a * inst.pans[i][0];
                out[1] += a * inst.pans[i][1];
                self.phases[i] = (self.phases[i] + inc * inst.pitches[i]).fract();
            }
            self.b = (self.b + inc * self.ratio).fract();
            let sub = (TAU * self.sub as f32).sin() * p.sub * 0.009 * self.sub_band.amp;
            self.sub = (self.sub + inc * 0.5).fract();
            let layer = sub
                + osc_b * mix
                + random(&mut self.noise) * p.noise * 0.006 * (0.085 + self.trans);
            let drive = p.drive * 0.01;
            let mut filtered = [0.; 2];
            for i in 0..2 {
                let mut x = out[i] * inst.norm * (1. - mix) + layer;
                if drive > 0. {
                    let sat = x * (1. + drive * 4.);
                    x += drive * (sat / (1. + sat * sat).sqrt() - x);
                }
                filtered[i] = self.filter.run(x, i, p.filter);
            }
            self.head = if self.head == 0 { 10 } else { self.head - 1 };
            self.hist[self.head] = filtered;
            if subframe == 1 {
                // Eleven-tap symmetric half-band FIR before downsampling.
                let at = |n: usize| self.hist[(self.head + n) % 11];
                for (i, s) in result.iter_mut().enumerate() {
                    *s = 0.5 * at(5)[i] + 0.299 * (at(4)[i] + at(6)[i])
                        - 0.055 * (at(2)[i] + at(8)[i])
                        + 0.006 * (at(0)[i] + at(10)[i]);
                }
            }
        }
        for (i, s) in result.iter_mut().enumerate() {
            self.amp[i] += self.amp_step[i];
            *s *= self.amp[i];
        }
        self.trans *= self.transient_step;
        self.age += 1;
        let gain = self.env * inst.gain * 0.5;
        [
            (result[0] + result[1]) * gain,
            (result[0] - result[1]) * gain,
        ]
    }
}
