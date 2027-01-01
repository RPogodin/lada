//! A short stereo ensemble, tempo echo and an eight-line diffusing room.
//! Allocation happens during patch preparation. Delay taps are fractional,
//! and every modulation runs independently of the size of the audio block.
use super::Patch;
use std::f32::consts::TAU;
type Pair = [f32; 2];
struct Line {
    buf: Box<[f32]>,
    write: usize,
    low: f32,
    dc: f32,
}
impl Line {
    fn new(cap: usize) -> Self {
        Self {
            buf: vec![0.; cap.next_power_of_two()].into_boxed_slice(),
            write: 0,
            low: 0.,
            dc: 0.,
        }
    }
    #[inline]
    fn tap(&self, d: f32) -> f32 {
        let last = self.buf.len() - 1;
        let dt = d.clamp(1., (last - 1) as f32);
        let i = self.write.wrapping_sub(dt as usize) & last;
        let j = i.wrapping_sub(1) & last;
        self.buf[i] + (self.buf[j] - self.buf[i]) * dt.fract()
    }
    #[inline]
    fn damp(&mut self, v: f32, a: f32, hp: f32) -> f32 {
        self.low += a * (v - self.low);
        self.dc += hp * (self.low - self.dc);
        let out = self.low - self.dc;
        if out.abs() < 1e-19 {
            if self.low.abs() < 1e-20 {
                self.low = 0.;
            }
            if self.dc.abs() < 1e-20 {
                self.dc = 0.;
            }
            0.
        } else {
            out
        }
    }
    #[inline]
    fn push(&mut self, s: f32) {
        self.buf[self.write] = s;
        self.write = (self.write + 1) & (self.buf.len() - 1);
    }
}
const TIMES: [f32; 8] = [1423., 1607., 1891., 2053., 2281., 2477., 2693., 3023.];
pub(crate) struct Space {
    chorus: Option<[Line; 2]>,
    room: Option<[Line; 8]>,
    delay: Option<[Line; 2]>,
    phase: f32,
    modulation: [f32; 8],
    step: [f32; 8],
    frame: u64,
    wet: [f32; 3],
    echo_len: f32,
    beats: f32,
    repeats: f32,
    decay: f32,
    brightness: f32,
}
impl Space {
    pub fn new(p: &Patch) -> Self {
        Self {
            chorus: (p.chorus > 0.).then(|| std::array::from_fn(|_| Line::new(4096))),
            room: (p.room > 0.).then(|| std::array::from_fn(|_| Line::new(16384))),
            delay: (p.delay > 0.).then(|| std::array::from_fn(|_| Line::new(131072))),
            wet: [p.chorus, p.room, p.delay].map(|v| v * 0.01),
            phase: 0.,
            modulation: [0.; 8],
            step: [0.; 8],
            frame: 0,
            echo_len: 0.,
            beats: [0.25, 1. / 3., 0.5, 0.75, 1., 1.5][p.division as usize],
            repeats: p.feedback * 0.01,
            // The feedback matrix has norm sqrt(8). Limit its gain below unity.
            decay: 0.176 + 0.00155 * p.tail,
            brightness: 0.94 - p.damping * 0.0086,
        }
    }
    pub(crate) fn clear(&mut self) {
        for line in self
            .chorus
            .iter_mut()
            .flatten()
            .chain(self.delay.iter_mut().flatten())
            .chain(self.room.iter_mut().flatten())
        {
            line.buf.fill(0.);
            line.write = 0;
            line.low = 0.;
            line.dc = 0.;
        }
        self.phase = 0.;
        self.frame = 0;
        self.modulation.fill(0.);
        self.step.fill(0.);
        self.echo_len = 0.;
    }
    /// Rift controls the room as one scene. The feedback matrix has
    /// spectral radius sqrt(8), so even the longest setting stays below 1.
    pub(crate) fn scene(&mut self, size: f32, pulse: f32) {
        self.wet[2] = 0.025 + 0.535 * pulse * pulse;
        self.repeats = 0.16 + 0.36 * size;
        self.decay = 0.197 + 0.132 * size.sqrt();
        self.brightness = 0.69 + 0.147 * size;
    }
    pub fn run(&mut self, mut x: Pair, rate: f32, bpm: f32) -> Pair {
        let scale = (rate / 48000.).clamp(0.25, 4.);
        if self.frame & 31 == 0 {
            // Interpolate LFO taps over the next 32 samples.
            for i in 0..8 {
                let target = (self.phase * ((i % 3 + 1) as f32) + i as f32 * 2.39).sin();
                if self.frame == 0 {
                    self.modulation[i] = target;
                }
                self.step[i] = (target - self.modulation[i]) / 32.;
            }
        }
        self.phase += TAU * 0.231 / rate;
        if self.phase >= TAU {
            self.phase -= TAU;
        }
        self.frame += 1;
        for i in 0..8 {
            self.modulation[i] += self.step[i];
        }
        let [chorus, room, echo] = self.wet;
        if let Some(lines) = &mut self.chorus {
            let [l, r] = x;
            for k in 0..2 {
                let d = (588. + 136. * self.modulation[k + 1]) * scale;
                let b = (807. + 94. * self.modulation[k + 5]) * scale;
                let delayed = (lines[k].tap(d) + lines[k].tap(b)) * 0.5;
                lines[k].push((l + r) * 0.32 + x[k] * 0.36);
                x[k] = x[k] * (1. - 0.18 * chorus) + delayed * (0.68 * chorus);
            }
        }
        if let Some(lines) = &mut self.delay {
            let target = (rate * 60. * self.beats / bpm.clamp(20., 400.)).min(131060.);
            if self.echo_len == 0. {
                self.echo_len = target;
            }
            self.echo_len += (target - self.echo_len) * 0.0007;
            let [l, r] = [
                lines[0].tap(self.echo_len),
                lines[1].tap(self.echo_len * 2. / 3.),
            ];
            for (i, d) in [r, l].into_iter().enumerate() {
                let tap = lines[i].damp(d, (0.68 * self.brightness / scale).min(1.), 0.015 / scale);
                lines[i].push(x[i] + self.repeats * tap);
                x[i] += echo * tap;
            }
        }
        if let Some(lines) = &mut self.room {
            let mut field = [0.; 8];
            for i in 0..8 {
                let delay = scale * (TIMES[i] + self.modulation[i] * 5.6);
                let tap = lines[i].tap(delay);
                field[i] = lines[i].damp(tap, (self.brightness / scale).min(1.), 0.015 / scale);
            }
            let left = field[0] + field[2] - field[5] + field[6];
            let right = field[1] - field[3] + field[4] + field[7];
            // An orthogonal Walsh-Hadamard feedback matrix with losses.
            for distance in [1, 2, 4] {
                for i in 0..8 {
                    if i & distance == 0 {
                        let j = i + distance;
                        let a = field[i];
                        let b = field[j];
                        field[i] = a + b;
                        field[j] = a - b;
                    }
                }
            }
            for i in 0..8 {
                let feed = x[i % 2] * if i % 3 == 0 { -0.57 } else { 0.57 };
                lines[i].push(feed + field[i] * self.decay);
            }
            x[0] += left * room * 0.55;
            x[1] += right * room * 0.55;
        }
        x
    }
}
