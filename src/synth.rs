//! The same renderer supplies AudioQueue and bounce files. All tables, buffers,
//! and score events are prepared outside the audio callback.
mod alternate;
mod cycle;
mod touch;
use crate::{
    Result,
    bank::{self, RATE, Tables},
    music::*,
    sampler::Recording,
    tempo::Clock,
    wav,
};
use std::{collections::HashMap, f32::consts::FRAC_PI_4, io::Write, sync::Arc};

type Stereo = [f32; 2];
const SR: f32 = RATE as f32;
const CAP: usize = MAX_VOICES * 2;
// Three milliseconds. The smallest permitted loop still spans 450 frames.
const CROSSFADE: u16 = 144;
pub type Audio = Arc<[f32]>;
pub type Loader<'a> = dyn Fn(&Sample) -> Result<Audio> + 'a;

#[derive(Default)]
pub struct Cache {
    patches: HashMap<(u16, Tone, i32), Arc<Tables>>,
    samples: HashMap<String, Arc<Recording>>,
}
impl Cache {
    fn get(&mut self, id: u16, tone: Tone, edo: i32) -> Arc<Tables> {
        let key = (id, tone, if tone.partial_tuning == 0 { 0 } else { edo });
        if self.patches.len() >= 64 && !self.patches.contains_key(&key) {
            self.patches.retain(|_, v| Arc::strong_count(v) > 1);
        }
        self.patches
            .entry(key)
            .or_insert_with(|| Arc::new(Tables::in_edo(id, tone, edo)))
            .clone()
    }
    fn sample(&mut self, s: &Sample, load: &Loader) -> Result<Arc<Recording>> {
        if let Some(data) = self.samples.get(&s.key) {
            return Ok(data.clone());
        }
        let data = load(s)?;
        if self.samples.values().map(|a| a.len()).sum::<usize>() + data.len() > 24 * 1024 * 1024 {
            self.samples.retain(|_, v| Arc::strong_count(v) > 1);
        }
        if data.len() != s.frames as usize {
            return Err(format!("Повреждён сэмпл {}", s.name));
        }
        let data = Arc::new(Recording::new(data));
        self.samples.insert(s.key.clone(), data.clone());
        Ok(data)
    }
}
enum Source {
    Instrument(crate::instrument::Instrument),
    Return,
    Synth(Arc<Tables>),
    Sample {
        audio: Arc<Recording>,
        root: f64,
        looped: bool,
        envelope: Option<crate::acoustic::Envelope>,
    },
}
struct Channel {
    source: Source,
    volume: Stereo,
    slot: usize,
}
/// Prepared frame positions keep the same interpolated gain when seeking
/// into a sustain, looping, or rendering a subsection of the score.
struct Axis {
    points: Vec<(u64, f32)>,
    index: usize,
}
impl Axis {
    fn new(
        line: &[crate::automation::Point],
        base: f32,
        clock: &Clock,
        frame: &impl Fn(u32) -> u64,
    ) -> Self {
        let mut points = Vec::with_capacity(line.len() + 1);
        if line.first().is_none_or(|p| p.tick != 0) {
            points.push((0, base))
        }
        // Gain and pan are authored in musical time. Add a knot at each
        // tempo change to make frame-space interpolation follow the grid.
        let (mut prev, mut value) = (0, base as f64);
        for pt in line {
            if pt.value != value {
                for t in clock.inside(prev, pt.tick) {
                    let f = (t - prev) as f64 / (pt.tick - prev) as f64;
                    points.push((frame(t), (value + (pt.value - value) * f) as f32));
                }
            }
            (prev, value) = (pt.tick, pt.value);
            points.push((frame(pt.tick), pt.value as f32));
        }
        Self { points, index: 0 }
    }
    #[inline]
    fn at(&mut self, frame: u64) -> f32 {
        if self.points[self.index].0 > frame
            || self
                .points
                .get(self.index + 1)
                .is_some_and(|p| p.0 <= frame)
        {
            self.index = self.points.partition_point(|p| p.0 <= frame) - 1;
        }
        let (t, a) = self.points[self.index];
        if let Some(&(end, b)) = self.points.get(self.index + 1) {
            a + (b - a) * ((frame - t) as f32 / (end - t) as f32)
        } else {
            a
        }
    }
}
struct MixAutomation {
    slot: usize,
    span: std::ops::Range<usize>,
    expression: Axis,
    pan: Axis,
    gain: f32,
    offset: f32,
}
impl MixAutomation {
    fn apply(&mut self, frame: u64, channels: &mut [Channel]) {
        let gain = self.gain * self.expression.at(frame);
        let angle = (1. + (self.offset + self.pan.at(frame)).clamp(-1., 1.)) * FRAC_PI_4;
        let (right, left) = angle.sin_cos();
        for ch in &mut channels[self.span.clone()] {
            ch.volume = [left * gain, right * gain];
        }
    }
}
#[derive(Clone, Copy)]
struct Event {
    channel: usize,
    step: i32,
    start: u64,
    end: u64,
    freq: f64,
    volume: f32,
    seed: u32,
    motion: (usize, usize),
    controls: (usize, usize),
    effect: Option<usize>,
    band: usize,
}

/// One linear pitch ramp in log-frequency space. Its oscillator increment is
/// a geometric progression. Storing the integral allows precise sample seeks.
struct Ramp {
    at: u64,
    inc: f64,
    cycles: f64,
    log_step: f64,
    mul: f64,
}
impl Ramp {
    fn position(&self, age: u64) -> (f64, f64) {
        let n = (age - self.at) as f64;
        if self.log_step == 0. {
            return (self.inc, self.cycles + n * self.inc);
        }
        let log = n * self.log_step;
        (
            self.inc * log.exp(),
            self.cycles + self.inc * log.exp_m1() / self.log_step.exp_m1(),
        )
    }
}
fn prepare_bend(
    note: &Note,
    clock: &Clock,
    first_frame: u64,
    freq: f64,
    ramps: &mut Vec<Ramp>,
) -> (usize, usize) {
    let start = ramps.len();
    if note.bend.is_empty() {
        return (start, start);
    }
    let mut points = note.bend.clone();
    for tick in clock.inside(note.start, note.end()) {
        let at = (tick - note.start) as f64 / note.duration as f64;
        if at >= note.bend.last().unwrap().at {
            break;
        }
        points.push(Bend {
            at,
            cents: note.bend_at_tick(tick),
        });
    }
    if points.len() > note.bend.len() {
        points.sort_by(|a, b| a.at.total_cmp(&b.at));
    }
    let mut keys = vec![(0u64, 0.)];
    for b in points {
        let tick = note.start as f64 + b.at * note.duration as f64;
        let at = (clock.seconds_at(tick) * RATE as f64).round() as u64 - first_frame;
        if keys.last().unwrap().0 == at {
            keys.last_mut().unwrap().1 = b.cents;
        } else {
            keys.push((at, b.cents));
        }
    }
    let mut cycles = 0.;
    for (i, &(at, cents)) in keys.iter().enumerate() {
        let inc = freq / RATE as f64 * (cents / 1200.).exp2();
        let next = keys.get(i + 1);
        let log_step = next.map_or(0., |&(t, c)| {
            (c - cents) * std::f64::consts::LN_2 / (1200. * (t - at) as f64)
        });
        let ramp = Ramp {
            at,
            inc,
            cycles,
            log_step,
            mul: log_step.exp(),
        };
        if let Some((t, _)) = next {
            cycles = ramp.position(*t).1;
        }
        ramps.push(ramp);
    }
    (start, ramps.len())
}

struct Voice {
    tone: touch::State,
    wave: crate::instrument::Voice,
    effect: crate::effects::Processor,
    channel: usize,
    level: f32,
    age: u64,
    duration: u64,
    release: u32,
    release_level: f32,
    crossfade: u16,
    exit_volume: Option<Stereo>,
    amp: f32,
    phase: [f64; 4],
    cycles: f64,
    inc: f64,
    sample_pos: f64,
    band: usize,
    noise: u32,
    lp: f32,
    resonances: [[f32; 2]; 4],
    next_ramp: usize,
    end_ramp: usize,
    inc_mul: f64,
    env_decay: f32,
    bright: f32,
    damp: f32,
    attack: f32,
    sustain: f32,
    release_mul: f32,
    decay_mul: f32,
    bright_mul: f32,
}
impl Voice {
    fn new(
        e: Event,
        ch: &Channel,
        age: u64,
        ramps: &[Ramp],
        controls: &[touch::Key],
        effects: &[crate::effects::Processor],
        bpm: f32,
    ) -> Self {
        let (patch, sample_scale) = match &ch.source {
            Source::Instrument(_) | Source::Return => (None, 0.),
            Source::Synth(w) => (Some(&w.patch), 0.),
            Source::Sample { root, .. } => (None, RATE as f64 / root),
        };
        let [attack, decay, sustain, release] = match &ch.source {
            Source::Instrument(w) => [0.001, 1., 1., w.release()],
            Source::Return => [0.001, 1., 1., 0.001],
            Source::Synth(w) => {
                let p = &w.patch;
                [p.attack, p.decay, p.sustain, p.release]
            }
            Source::Sample {
                envelope: Some(e), ..
            } => [e.attack, 1., 1., e.release],
            Source::Sample { .. } => [0.004, 1., 1., 0.055],
        };
        let (first, end_ramp) = e.motion;
        let next_ramp = first + ramps[first..end_ramp].partition_point(|r| r.at <= age);
        let mut inc = e.freq / RATE as f64;
        let mut cycles = inc * age as f64;
        let mut inc_mul = 1.;
        if next_ramp > first {
            let r = &ramps[next_ramp - 1];
            (inc, cycles) = r.position(age);
            inc_mul = r.mul;
        }
        let attack = (attack * SR).max(1.);
        let decayed = (age as f32 - attack).max(0.);
        let decay_mul = (-3.6 / (decay * SR)).exp();
        let bright_mul = (-5. / (decay.min(0.7) * SR)).exp();
        let spread = patch.map_or(0., |p| p.detune as f64 * 0.00057762);
        let ratio = patch.map_or(1., |p| p.ratio as f64);
        Self {
            tone: touch::State::new(e.controls, controls, age),
            effect: e.effect.map(|i| effects[i]).unwrap_or_default(),
            wave: if let Source::Instrument(w) = &ch.source {
                crate::instrument::Voice::new(w, SR, bpm, e.seed, e.volume, e.step, (age, cycles))
            } else {
                Default::default()
            },
            channel: e.channel,
            level: e.volume,
            age,
            duration: e.end - e.start,
            release: (release * SR) as u32,
            release_level: 1.,
            crossfade: 0,
            exit_volume: None,
            amp: 0.,
            phase: [
                cycles.fract(),
                (cycles * (1. + spread)).fract(),
                (cycles * (1. - spread)).fract(),
                (cycles * ratio).fract(),
            ],
            inc,
            sample_pos: cycles * sample_scale,
            cycles,
            band: e.band,
            noise: e.seed | 1,
            lp: 0.,
            resonances: [[0.; 2]; 4],
            next_ramp,
            end_ramp,
            inc_mul,
            env_decay: decay_mul.powf(decayed),
            bright: bright_mul.powf(age as f32),
            damp: 1.,
            attack,
            sustain,
            release_mul: (-7. / (release * SR)).exp(),
            decay_mul,
            bright_mul,
        }
    }
    fn off(&mut self, exit: Option<Stereo>) {
        if self.age < self.duration {
            self.duration = self.age;
        }
        if exit.is_some() {
            // Hold the outgoing pan/gain before automation jumps back.
            // A voice already in release can be much older than 3 ms.
            self.exit_volume = exit;
            self.crossfade = CROSSFADE;
        }
    }
    fn done(&self) -> bool {
        self.age >= self.duration + self.release as u64
            || (self.crossfade == 0 && self.exit_volume.is_some())
    }
    fn frame(
        &mut self,
        ch: &Channel,
        ramps: &[Ramp],
        live: f64,
        controls: &[touch::Key],
        gesture: Option<touch::Pair>,
    ) -> Stereo {
        if self.age < self.duration {
            if self.next_ramp < self.end_ramp && ramps[self.next_ramp].at == self.age {
                self.inc = ramps[self.next_ramp].inc;
                self.inc_mul = ramps[self.next_ramp].mul;
                self.next_ramp += 1;
            }
            if (self.age as f32) < self.attack {
                let x = self.age as f32 / self.attack;
                self.amp = x * (2. - x);
            } else {
                self.amp = self.sustain + (1. - self.sustain) * self.env_decay;
                self.env_decay *= self.decay_mul;
            }
        } else {
            self.release_level *= self.release_mul;
        }
        let mut depth = self
            .tone
            .controls(controls, self.age.min(self.duration), gesture);
        let (v, side) = match &ch.source {
            Source::Return => (0., 0.),
            Source::Instrument(w) => {
                let [m, s] = self.wave.frame(
                    w,
                    self.inc * live,
                    self.age >= self.duration,
                    depth.as_mut(),
                );
                (m, s)
            }
            Source::Synth(table) => self.synth(table, live),
            Source::Sample {
                audio,
                root,
                looped,
                envelope,
            } => {
                let speed = self.inc * live * RATE as f64 / root;
                let mut x = audio.sample(self.sample_pos, speed, *looped);
                self.sample_pos += speed;
                if let Some(e) = envelope
                    && e.tilt != 0.
                {
                    // A shelf on the recording, independent of the transposition speed.
                    self.lp += 0.18 * (x - self.lp);
                    x += (x - self.lp) * e.tilt;
                }
                (x * 1.7, 0.)
            }
        };
        if self.age < self.duration {
            self.inc *= self.inc_mul;
        }
        let [v, side] = self.tone.apply(depth, [v, side]);
        self.age += 1;
        let mut gain = if matches!(ch.source, Source::Instrument(_)) {
            self.level
        } else {
            self.amp * self.release_level * self.level
        };
        let mut volume = ch.volume;
        if self.crossfade > 0 {
            let left = self.crossfade as f32 * (1. / CROSSFADE as f32);
            self.crossfade -= 1;
            if let Some(old) = self.exit_volume {
                volume = old;
                gain *= left;
            } else {
                gain *= 1. - left;
            }
        }
        let [left, right] = self.effect.run([gain * (v + side), gain * (v - side)]);
        [volume[0] * left, volume[1] * right]
    }
    fn synth(&mut self, table: &Tables, live: f64) -> (f32, f32) {
        let t = self.age as f32 / SR;
        let patch = &table.patch;
        if patch.pure {
            let x = (self.phase[0] as f32 * std::f32::consts::TAU).sin();
            self.phase[0] = (self.phase[0] + self.inc * live).fract();
            return (x * 0.86, 0.);
        }
        let vib = if patch.vibrato != 0. || patch.motion != 0. {
            (std::f32::consts::TAU * patch.vibrato_rate * t).sin()
        } else {
            0.
        };
        let rate =
            self.inc * live * (1. + (vib * patch.vibrato * (t * 3.).min(1.0) * 0.00057762) as f64);
        let spread = patch.detune as f64 * 0.00057762;
        let band = if live > 1. {
            self.band
                .max(Tables::band((self.inc * live * RATE as f64) as f32))
        } else {
            self.band
        };
        let [transient, sustain, left, right] = if let Some(partials) = &table.aligned {
            let result = partials.sample(band, self.cycles);
            self.cycles += rate;
            result
        } else {
            let wave = &table.waves[band];
            let body = &table.held[band];
            [
                bank::lookup(wave, self.phase[0] as f32),
                bank::lookup(body, self.phase[0] as f32),
                if patch.unison != 0. {
                    bank::lookup(body, self.phase[1] as f32)
                } else {
                    0.
                },
                if patch.unison != 0. {
                    bank::lookup(body, self.phase[2] as f32)
                } else {
                    0.
                },
            ]
        };
        let brightness =
            (self.bright * (0.62 + 0.38 * self.level) + patch.motion * 0.41 * (1. + vib)).min(1.);
        let mut main = sustain + (transient - sustain) * brightness;
        let mut extra = 0.;
        let resonator = rate * patch.ratio as f64;
        if resonator < 0.47 {
            let modulation = (std::f32::consts::TAU * self.phase[3] as f32).sin();
            let fade = ((0.47 - resonator) * 25.).min(1.) as f32;
            extra = modulation * fade * patch.level * (0.14 + 0.86 * self.bright);
            if patch.fm > 0. {
                // Roll off phase modulation in high registers as the available
                // sideband bandwidth narrows. Keep the sine carrier in tune.
                let headroom = ((0.45 - rate) / resonator) as f32;
                let index = (patch.fm * (0.13 + 0.87 * brightness) * (0.5 + 0.5 * self.level))
                    .min(((headroom - 2.) * 0.4).max(0.));
                let carrier = std::f32::consts::TAU * self.phase[0] as f32;
                main = main * 0.53 + (carrier + index * modulation).sin() * 0.61;
            }
        }
        // A grouped spectrum already integrates the whole unison in
        // cycles. Only FM needs its separate periodic carrier.
        fn advance(ph: &mut f64, delta: f64) {
            let x = *ph + delta;
            *ph = x - (x as i64) as f64;
        }
        if table.aligned.is_none() {
            advance(&mut self.phase[0], rate);
            if patch.unison != 0. {
                advance(&mut self.phase[1], rate * (1. + spread));
                advance(&mut self.phase[2], rate * (1. - spread));
            }
        } else if patch.fm > 0. {
            advance(&mut self.phase[0], rate);
        }
        advance(&mut self.phase[3], resonator);
        let mut x = self.noise;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.noise = x;
        let noise = (x as i32 as f32 / i32::MAX as f32) * patch.breath * (self.bright + 0.075);
        let blend = patch.unison;
        let raw = main * (1. - blend) + (left + right) * 0.5 * blend;
        let side = (left - right) * 0.49 * blend;
        // Velocity and attack brightness move the cut-off, never the fundamental.
        let movement = if patch.motion > 0. {
            patch.motion * (0.5 + 0.5 * (t * 3.1).sin())
        } else {
            0.
        };
        let tone = (0.16
            + self.inc as f32 * 6.
            + self.level * 0.29
            + patch.sparkle * self.bright
            + movement)
            .min(1.);
        self.lp += tone * (raw - self.lp);
        self.bright = (self.bright * self.bright_mul).max(1e-12);
        self.damp += (movement + 0.8 - self.damp) * 0.002;
        let mut signal = self.lp + extra + noise;
        if let Some(r) = &patch.formants {
            let drive = signal - self.resonances[0][1];
            self.resonances[0] = [signal, self.resonances[0][0]];
            let mut wet = 0.;
            for (i, [gain, a, b]) in r.bands.iter().enumerate() {
                let pair = &mut self.resonances[i + 1];
                let y = drive * gain + pair[0] * a + pair[1] * b;
                *pair = [y, pair[0]];
                wet += y * [1., 0.88, 0.73][i];
            }
            signal += r.mix * (1.55 * wet - 0.8 * signal);
        }
        (signal * self.damp, side)
    }
}

struct Line {
    buf: Vec<f32>,
    i: usize,
    low: f32,
}
impl Line {
    fn new(n: usize) -> Self {
        Self {
            buf: vec![0.; n],
            i: 0,
            low: 0.,
        }
    }
    fn step(&mut self, x: f32, feedback: f32) -> f32 {
        let out = self.buf[self.i];
        self.low += (out - self.low) * 0.58;
        self.buf[self.i] = x + feedback * self.low;
        self.i += 1;
        if self.i == self.buf.len() {
            self.i = 0;
        }
        out
    }
}
struct Space {
    room: [Line; 4],
    delays: [Line; 2],
    reverb: f32,
    echo: f32,
    level: f32,
    master: crate::effects::Processor,
}
impl Space {
    fn new(p: &Project) -> Self {
        let beat = 60. / p.bpm * RATE as f64;
        Self {
            room: [1493, 1877, 2111, 2539].map(Line::new),
            delays: [
                Line::new((beat * 0.75) as usize),
                Line::new((beat * 0.5) as usize),
            ],
            reverb: p.space,
            echo: p.echo,
            level: p.master * 0.29,
            master: crate::effects::Processor::new(p.fx, SR),
        }
    }
    fn mix(&mut self, mut dry: Stereo, live: bool) -> Stereo {
        if self.echo > 0. || live {
            let l = self.delays[0].step(dry[1], 0.31);
            let r = self.delays[1].step(dry[0], 0.29);
            dry[0] += l * self.echo * 0.66;
            dry[1] += r * self.echo * 0.66;
        }
        if self.reverb > 0. || live {
            let input = (dry[0] + dry[1]) * 0.5;
            let [a, b, c, d] = self.room.each_mut().map(|line| line.step(input, 0.68));
            dry[0] += (a + b * 0.7 - c * 0.43 + d * 0.34) * self.reverb * 0.42;
            dry[1] += (c + d * 0.7 - b * 0.43 + a * 0.34) * self.reverb * 0.42;
        }
        self.master.run(dry).map(|v| {
            let x = v * self.level;
            if x.abs() < 0.72 {
                x
            } else {
                x.signum() * (0.72 + 0.26 * ((x.abs() - 0.72) / 0.26).tanh())
            }
        })
    }
}

#[derive(Default, Clone, Copy)]
pub struct Region {
    pub from: u32,
    pub to: Option<u32>,
    pub looping: bool,
    pub track: Option<u32>,
}
pub struct Render {
    reference: Option<Audio>,
    live: Option<Box<crate::mix::Live>>,
    channels: Vec<Channel>,
    automation: Vec<MixAutomation>,
    events: Vec<Event>,
    active: Vec<Voice>,
    space: Space,
    ramps: Vec<Ramp>,
    controls: Vec<touch::Key>,
    effects: Vec<crate::effects::Processor>,
    buses: Vec<(usize, crate::effects::Processor)>,
    hosted: Vec<crate::rack::part::Part>,
    ambience: Vec<(usize, crate::instrument::Ambience)>,
    bpm: f32,
    gesture: Option<touch::Live>,
    wheel: f64,
    wheel_target: f64,
    wave_sweep: Option<crate::instrument::Sweep>,
    cursor: u64,
    start: u64,
    stop: u64,
    loop_at: Option<u64>,
    next: usize,
    clock: Clock,
    tail: u64,
    elapsed: u64,
    carry: Vec<Event>,
    alternate: Option<Box<alternate::Pass>>,
}
impl Render {
    /// Play a dry excerpt of the normalized, local mono source through the
    /// same preview queue. No pitch conversion, reverb or sample registration.
    pub(crate) fn reference(signal: Audio, from: usize, size: usize) -> Result<Self> {
        if size < 480 || from.saturating_add(size) > signal.len() {
            return Err("Проверьте границы записи".into());
        }
        let mut r = Self::new(
            &Project::blank(),
            Region::default(),
            &mut Cache::default(),
            &|_| unreachable!(),
        )?;
        r.reference = Some(signal);
        r.start = from as u64;
        r.cursor = r.start;
        r.tail = (size as u64 / 3).min(1200);
        r.stop = (from + size) as u64 - r.tail;
        Ok(r)
    }
    pub fn new(p: &Project, region: Region, cache: &mut Cache, load: &Loader) -> Result<Self> {
        Self::prepare(p, region, cache, load, None)
    }
    pub(crate) fn for_mixer(
        p: &Project,
        region: Region,
        cache: &mut Cache,
        load: &Loader,
        c: crate::mix::Controls,
    ) -> Result<Self> {
        Self::prepare(p, region, cache, load, Some(c))
    }
    pub(crate) fn set_mix(&mut self, c: crate::mix::Controls) {
        if let Some(live) = &mut self.live {
            live.change(c);
            if self.elapsed == 0 {
                live.left = 1;
            }
        }
    }
    pub(crate) fn mix_peaks(&mut self) -> Option<[f32; MAX_TRACKS]> {
        self.live.as_mut().map(|m| std::mem::take(&mut m.peaks))
    }
    fn prepare(
        p: &Project,
        region: Region,
        cache: &mut Cache,
        load: &Loader,
        mix: Option<crate::mix::Controls>,
    ) -> Result<Self> {
        p.validate()?;
        let balanced = crate::continuum::balanced(p);
        let p = balanced.as_ref().unwrap_or(p);
        let clock = p.clock();
        let frame = |tick: u32| (clock.seconds_at(tick as f64) * RATE as f64).round() as u64;
        let mut from = region.from;
        let mut to = region.to.unwrap_or(p.length());
        let loop_at = if region.looping && p.loop_on {
            to = p.loop_end;
            if from >= to {
                from = p.loop_start;
            }
            Some(frame(p.loop_start))
        } else {
            None
        };
        if from >= to || to > p.length() {
            return Err("Укажите диапазон внутри проекта".into());
        }
        if let Some(track) = region.track {
            p.track(track)?;
        }
        let mut channels = vec![];
        let mut automation = vec![];
        let mut events = vec![];
        let mut ramps = vec![];
        let mut controls = Vec::new();
        let mut effects = Vec::new();
        let mut buses = vec![];
        let mut hosted = vec![];
        let mut ambience = vec![];
        for (slot, t) in p.tracks.iter().enumerate() {
            if mix.is_none() && !region.track.map_or_else(|| p.audible(t), |id| t.id == id) {
                continue;
            }
            // Choose one register at the onset. A bend must never jump to
            // a new recording midway. Read only zones used in this region.
            if !t.notes.is_empty()
                && let Some(space) = crate::instrument::Ambience::from_track(t)
            {
                ambience.push((slot, space));
            }
            if t.fx.active() {
                buses.push((slot, crate::effects::Processor::new(t.fx, SR)));
            }
            let recorded =
                if t.sample.is_none() && !t.tone.pure && !t.has_synth() && t.external.is_none() {
                    crate::acoustic::program(t.instrument)
                } else {
                    None
                };
            let mut zones: Vec<_> = if let Some(ins) = recorded {
                ins.zones.iter().map(|z| &z.sample).collect()
            } else {
                t.recordings().collect()
            };
            zones.sort_by(|a, b| a.root_hz.total_cmp(&b.root_hz));
            let borders: Vec<_> = zones
                .windows(2)
                .map(|w| (w[0].root_hz * w[1].root_hz).sqrt())
                .collect();
            let mut lanes = [None; MAX_REGISTERS];
            let first_channel = channels.len();
            let angle = (1. + t.pan) * FRAC_PI_4;
            let volume = [angle.cos() * t.gain, angle.sin() * t.gain];
            if t.external.is_some() {
                if t.notes.is_empty() {
                    continue;
                }
                let part = crate::rack::part::Part::new(p, t, &clock, first_channel)?;
                hosted.push(part);
                // The channel carries the track fader and its automation.
                // Audio comes from the hosted instance, never from this bank.
                channels.push(Channel {
                    slot,
                    volume,
                    source: Source::Return,
                });
                if mix.is_some() || !t.automation.is_empty() {
                    automation.push(MixAutomation {
                        slot,
                        span: first_channel..first_channel + 1,
                        expression: Axis::new(&t.automation.expression, 1., &clock, &frame),
                        pan: Axis::new(&t.automation.pan, 0., &clock, &frame),
                        gain: t.gain,
                        offset: t.pan,
                    });
                }
                continue;
            }
            let first = if loop_at.is_some() {
                from.min(p.loop_start)
            } else {
                from
            };
            for n in &t.notes {
                if n.end() <= first || n.start >= to {
                    continue;
                }
                let zone = if borders.is_empty() {
                    0
                } else {
                    let hz = p.frequency_at(n, n.start);
                    borders.partition_point(|&b| b <= hz)
                };
                let channel = if let Some(index) = lanes[zone] {
                    index
                } else {
                    let source =
                        if let Some(w) = crate::instrument::Instrument::from_track(t, p.grid()) {
                            Source::Instrument(w)
                        } else if let Some(s) = zones.get(zone) {
                            let audio = if let Some(ins) = recorded {
                                cache.sample(s, &|sample| ins.audio(sample))?
                            } else {
                                cache.sample(s, load)?
                            };
                            if audio.len() != s.frames as usize {
                                return Err(format!("Повреждён сэмпл {}", s.name));
                            }
                            Source::Sample {
                                audio,
                                root: s.root_hz,
                                looped: s.looped,
                                envelope: recorded.map(|ins| ins.envelope(t.tone)),
                            }
                        } else {
                            Source::Synth(cache.get(t.instrument, t.tone, p.edo))
                        };
                    let index = channels.len();
                    channels.push(Channel {
                        source,
                        volume,
                        slot,
                    });
                    lanes[zone] = Some(index);
                    index
                };
                let (start, end, freq) = (frame(n.start), frame(n.end()), p.frequency(n));
                let motion = prepare_bend(n, &clock, start, freq, &mut ramps);
                let touch = touch::prepare(n, &clock, start, &mut controls);
                let max_bend = n.bend.iter().map(|b| b.cents).fold(0., f64::max);
                let band = Tables::band((freq * (max_bend / 1200.).exp2()) as f32);
                events.push(Event {
                    channel,
                    step: n.step,
                    start,
                    end,
                    freq,
                    motion,
                    controls: touch,
                    effect: n.modulation.fx.active().then(|| {
                        effects.push(crate::effects::Processor::new(n.modulation.fx, SR));
                        effects.len() - 1
                    }),
                    band,
                    volume: (n.velocity as f32 / 127.).powf(1.33),
                    seed: n.id.wrapping_mul(2654435761),
                });
            }
            if (mix.is_some() || !t.automation.is_empty()) && channels.len() > first_channel {
                automation.push(MixAutomation {
                    slot,
                    span: first_channel..channels.len(),
                    expression: Axis::new(&t.automation.expression, 1., &clock, &frame),
                    pan: Axis::new(&t.automation.pan, 0., &clock, &frame),
                    gain: t.gain,
                    offset: t.pan,
                });
            }
        }
        events.sort_by_key(|e| e.start);
        let carry = loop_at
            .map(|tick| {
                events
                    .iter()
                    .copied()
                    .filter(|e| e.start < tick && e.end > tick)
                    .collect()
            })
            .unwrap_or_default();
        let mut result = Self {
            reference: None,
            live: mix.map(|c| Box::new(crate::mix::Live::new(c))),
            channels,
            automation,
            events,
            ramps,
            controls,
            effects,
            buses,
            hosted,
            ambience,
            bpm: p.bpm as f32,
            gesture: None,
            wheel: 1.,
            wheel_target: 1.,
            wave_sweep: None,
            active: Vec::with_capacity(CAP),
            space: Space::new(p),
            cursor: frame(from),
            start: frame(from),
            stop: frame(to),
            loop_at,
            next: 0,
            clock,
            tail: RATE as u64 * 3,
            elapsed: 0,
            carry,
            alternate: None,
        };
        result.seek(result.start);
        Ok(result)
    }
    fn seek(&mut self, cursor: u64) {
        self.cursor = cursor;
        self.next = self.events.partition_point(|e| e.start < cursor);
        if Some(cursor) == self.loop_at {
            for i in 0..self.carry.len() {
                let ev = self.carry[i];
                self.trigger(ev, cursor - ev.start);
            }
            return;
        }
        for i in 0..self.next {
            let ev = self.events[i];
            if ev.end > cursor {
                self.trigger(ev, cursor - ev.start);
            }
        }
    }
    fn trigger(&mut self, ev: Event, age: u64) {
        if self.active.len() == CAP {
            let idx = self
                .active
                .iter()
                .position(|v| v.age >= v.duration)
                .unwrap_or(0);
            self.active.swap_remove(idx);
        }
        let mut voice = Voice::new(
            ev,
            &self.channels[ev.channel],
            age,
            &self.ramps,
            &self.controls,
            &self.effects,
            self.bpm,
        );
        if age > 0 && self.elapsed > 0 {
            voice.crossfade = CROSSFADE;
        }
        if let crate::instrument::Voice::Rift(key) = &mut voice.wave
            && let Some((_, crate::instrument::Ambience::Rift(field))) = self
                .ambience
                .iter_mut()
                .find(|(slot, _)| *slot == self.channels[ev.channel].slot)
        {
            key.charge = field.strike((voice.inc * self.wheel) as f32 * SR, SR, voice.level);
        }
        self.active.push(voice);
    }
    pub fn frames(&self) -> u64 {
        self.stop - self.start + self.tail
    }
    /// Absolute position of the next musical frame, excluding the release tail.
    pub(crate) fn monitor_position(&self) -> Option<u64> {
        if self.cursor < self.stop {
            Some(self.cursor)
        } else {
            self.loop_at
        }
    }
    /// Position of the next musical sample, including the first at a loop
    /// wrap. The project limit of 8192 beats at 20 BPM fits u32 at 48 kHz.
    pub(crate) fn monitor_stamp(&self) -> Option<(u32, u32)> {
        let frame = self.monitor_position()?;
        Some((
            frame as u32,
            self.clock.tick_at(frame as f64 / RATE as f64).round() as u32,
        ))
    }
    pub fn tick(&self) -> u32 {
        self.clock
            .tick_at(self.cursor.min(self.stop) as f64 / RATE as f64)
            .round() as u32
    }
    pub fn finished(&self) -> bool {
        self.cursor >= self.stop + self.tail
    }
    // A native plug-in owns a single audio timeline. During a crossfade,
    // the outgoing plan can keep its synth tails but must stop calling the
    // plug-in that the incoming plan now controls.
    pub(crate) fn hand_off_to(&mut self, primary: &Self) {
        for lane in &mut self.hosted {
            lane.hand_off_to(&primary.hosted)
        }
    }
    pub(crate) fn in_tail(&self) -> bool {
        self.loop_at.is_none() && self.cursor >= self.stop
    }
    pub fn release(&mut self) {
        self.loop_at = None;
        self.stop = self.stop.min(self.cursor);
    }
    /// A fast mouse tap may enqueue both edges before the next audio block.
    /// Keep a short attack audible, then use the patch's own release.
    pub(crate) fn release_key(&mut self) {
        self.loop_at = None;
        self.stop = self
            .stop
            .min(self.cursor.max(self.start + u64::from(RATE) / 12));
    }
    /// Fade even an existing reverb tail when comparing alternate takes.
    pub(crate) fn dismiss(&mut self) {
        self.release();
        self.tail = self.tail.min(self.cursor - self.stop + 1200);
    }
    /// Each studio key has an isolated renderer. Hand the next renderer
    /// the attack history of the keyboard before its first sample.
    pub(crate) fn rift_key(&mut self, memory: &mut crate::rift::Charge) {
        if let Some((_, crate::instrument::Ambience::Rift(field))) = self.ambience.first_mut()
            && let Some(e) = self.events.first()
        {
            field.charge = *memory;
            memory.strike(SR, e.volume);
        }
    }

    // Only the single-voice render created by the instrument keyboard receives
    // these changes. Never edit a full arrangement or its release tails.
    pub(crate) fn wave_sweep(&mut self, values: crate::instrument::Sweep) {
        if self.events.len() == 1 && self.channels.len() == 1 && !self.in_tail() {
            self.wave_sweep = Some(values);
        }
    }
    /// Smooth incoming controller values without resetting the oscillator.
    pub(crate) fn set_wheel(&mut self, factor: f64) {
        if self.cursor >= self.stop {
            return;
        }
        self.wheel_target = factor;
        if self.elapsed == 0 {
            self.wheel = factor;
        }
    }
    pub(crate) fn set_touch(&mut self, values: [u8; 2]) {
        if self.cursor < self.stop {
            self.gesture
                .get_or_insert_with(Default::default)
                .set(values, self.elapsed == 0);
        }
    }
    fn wrap_or_release(&mut self) {
        for voice in &mut self.active {
            voice.off(self.loop_at.map(|_| self.channels[voice.channel].volume));
        }
        if let Some(to) = self.loop_at {
            self.next_pass();
            self.seek(to);
        }
    }
    pub fn frame(&mut self) -> Stereo {
        if self.finished() {
            return [0., 0.];
        }
        if let Some(signal) = &self.reference {
            let gain = (self.elapsed as f32 / 96.).min(1.)
                * ((self.stop + self.tail - self.cursor) as f32 / self.tail as f32).min(1.);
            let x = signal[self.cursor as usize] * 0.26 * gain;
            self.cursor += 1;
            self.elapsed += 1;
            return [x, x];
        }
        if self.cursor == self.stop {
            self.wrap_or_release();
        }
        if self.cursor < self.stop {
            while self.next < self.events.len() && self.events[self.next].start <= self.cursor {
                self.trigger(self.events[self.next], 0);
                self.next += 1;
            }
        }
        if let Some(values) = &mut self.wave_sweep
            && let Some(v) = self.active.first_mut()
            && let Source::Instrument(w) = &mut self.channels[0].source
            && values.advance(
                w,
                &mut v.wave,
                self.events[0].step,
                self.ambience.first_mut().map(|(_, f)| f),
            )
        {
            self.wave_sweep = None;
        }
        let mut out = [0., 0.];
        if let Some(live) = &mut self.live
            && live.left > 0
        {
            let target = &live.target;
            let ramp = |v: &mut f32, to: f32| {
                *v = if live.left == 1 {
                    to
                } else {
                    *v + (to - *v) / live.left as f32
                };
            };
            ramp(&mut self.space.level, target.master * 0.29);
            ramp(&mut self.space.reverb, target.space);
            ramp(&mut self.space.echo, target.echo);
            for fader in &mut self.automation {
                ramp(&mut fader.gain, target.gain[fader.slot]);
                ramp(&mut fader.offset, target.pan[fader.slot]);
            }
            live.left -= 1;
        }
        for curve in &mut self.automation {
            curve.apply(self.cursor.min(self.stop), &mut self.channels);
        }
        if self.wheel != self.wheel_target {
            self.wheel += (self.wheel_target - self.wheel) * 0.025;
            if (self.wheel_target - self.wheel).abs() < 1e-10 {
                self.wheel = self.wheel_target;
            }
        }
        let gesture = self.gesture.as_mut().map(touch::Live::frame);
        let grouped = !self.buses.is_empty() || !self.ambience.is_empty();
        let mut sums = [[0f32; 2]; MAX_TRACKS];
        for part in &mut self.hosted {
            let ch = &self.channels[part.channel];
            let pair = part.frame(&self.clock, self.cursor, self.stop, self.wheel);
            for i in 0..2 {
                let x = pair[i] * ch.volume[i] * 2.6;
                if let Some(live) = &mut self.live {
                    live.sums[ch.slot][i] += x
                }
                if !grouped {
                    out[i] += x;
                } else {
                    sums[ch.slot][i] += x;
                }
            }
        }
        self.active.retain_mut(|v| {
            let channel = &self.channels[v.channel];
            let x = v.frame(channel, &self.ramps, self.wheel, &self.controls, gesture);
            if let Some(live) = &mut self.live {
                live.sums[channel.slot][0] += x[0];
                live.sums[channel.slot][1] += x[1];
            }
            if grouped {
                sums[channel.slot][0] += x[0];
                sums[channel.slot][1] += x[1];
            } else {
                out[0] += x[0];
                out[1] += x[1];
            }
            !v.done()
        });
        if grouped {
            for (slot, space) in &mut self.ambience {
                sums[*slot] = space.run(sums[*slot], SR, self.bpm);
                if let Some(live) = &mut self.live {
                    live.sums[*slot] = sums[*slot];
                }
            }
            for (slot, processor) in &mut self.buses {
                sums[*slot] = processor.run(sums[*slot]);
                if let Some(live) = &mut self.live {
                    live.sums[*slot] = sums[*slot];
                }
            }
            for [l, r] in sums {
                out[0] += l;
                out[1] += r;
            }
        }
        if let Some(live) = &mut self.live {
            for lane in &self.automation {
                let [l, r] = std::mem::take(&mut live.sums[lane.slot]);
                let peak = &mut live.peaks[lane.slot];
                *peak = peak.max(l.abs().max(r.abs()) * 0.29);
            }
        }
        let mut out = self.space.mix(out, self.live.is_some());
        let fade_in = (self.elapsed as f32 / 96.).min(1.);
        let fade_out = if self.tail == 0 {
            1.
        } else {
            ((self.stop + self.tail - self.cursor) as f32 / 1200.).min(1.)
        };
        for v in &mut out {
            *v *= fade_in * fade_out;
        }
        self.cursor += 1;
        self.elapsed += 1;
        out
    }
    /// Full fidelity stereo PCM24 for bounces. Previews are mono PCM16, 24 kHz.
    pub fn write_wav(&mut self, out: &mut impl Write, preview: bool) -> Result<()> {
        self.write_wav_monitored(out, preview, &mut |_| Ok(()))
    }
    pub fn write_wav_monitored(
        &mut self,
        out: &mut impl Write,
        preview: bool,
        progress: &mut dyn FnMut(f32) -> Result<()>,
    ) -> Result<()> {
        self.write_measured(out, preview, progress, None)
    }
    /// Analyse stereo frames *before* lowpass and mono conversion. The
    /// lookahead zeros required by the preview filter are not score audio.
    pub(crate) fn write_measured(
        &mut self,
        out: &mut impl Write,
        preview: bool,
        progress: &mut dyn FnMut(f32) -> Result<()>,
        meter: Option<&mut crate::meter::Meter>,
    ) -> Result<()> {
        if self.loop_at.is_some() {
            return Err("Для рендера выберите конечный фрагмент".into());
        }
        let (frames, channels, bits, rate) = if preview {
            (self.frames() / 2, 1, 16, RATE / 2)
        } else {
            (self.frames(), 2, 24, RATE)
        };
        let frames = frames.try_into().map_err(|_| "Слишком длинный WAV")?;
        wav::header(out, frames, channels, bits, rate).map_err(|e| e.to_string())?;
        self.write_samples(out, frames, preview, progress, meter)?;
        if self.hosted.iter().any(|lane| lane.error() != 0) {
            return Err("Ошибка обработки VST3 / AU".into());
        }
        Ok(())
    }

    /// Append one independent side of a comparison using the usual preview
    /// filter. A short release and the normal final fade leave room for the
    /// other version without changing the level or cutting off its attack.
    pub(crate) fn comparison_side(
        mut self,
        out: &mut Vec<u8>,
        progress: &mut dyn FnMut(f32) -> Result<()>,
    ) -> Result<crate::meter::Report> {
        self.tail = u64::from(RATE) / 4;
        let frames = (self.frames() / 2)
            .try_into()
            .map_err(|_| "Слишком длинный WAV")?;
        let mut meter = crate::meter::Meter::default();
        self.write_samples(out, frames, true, progress, Some(&mut meter))?;
        Ok(meter.finish(0))
    }

    fn write_samples(
        &mut self,
        out: &mut impl Write,
        frames: u32,
        preview: bool,
        progress: &mut dyn FnMut(f32) -> Result<()>,
        mut meter: Option<&mut crate::meter::Meter>,
    ) -> Result<()> {
        let mut block = Vec::with_capacity(24576);
        let mut half = preview.then(crate::resample::HalfRate::new);
        for i in 0..frames {
            if let Some(filter) = half.as_mut() {
                let count = if i == 0 {
                    crate::resample::HalfRate::LOOKAHEAD
                } else {
                    2
                };
                for _ in 0..count {
                    let active = !self.finished();
                    let [l, r] = self.frame();
                    if active && let Some(m) = meter.as_deref_mut() {
                        m.push([l, r]);
                    }
                    filter.push((l + r) * 0.5);
                }
                block.extend(wav::pcm16(filter.read()));
            } else {
                let [l, r] = self.frame();
                if let Some(m) = meter.as_deref_mut() {
                    m.push([l, r]);
                }
                block.extend(wav::pcm24(l));
                block.extend(wav::pcm24(r));
            }
            if (i + 1) % 4096 == 0 || i + 1 == frames {
                progress((i + 1) as f32 / frames as f32)?;
                out.write_all(&block).map_err(|e| e.to_string())?;
                block.clear();
            }
        }
        out.flush().map_err(|e| e.to_string())
    }
}
#[derive(Clone, serde::Deserialize)]
pub struct Audition {
    pub step: i32,
    pub fine: Option<f64>,
    pub velocity: Option<u8>,
    pub seconds: Option<f64>,
    #[serde(default)]
    pub bend: Vec<Bend>,
    #[serde(default)]
    pub modulation: crate::modulation::Modulation,
}
/// A single, unmuted audition voice. The project is untouched.
pub fn audition(
    track: &Track,
    grid: impl Into<crate::temperament::Grid>,
    reference: f64,
    n: Audition,
    cache: &mut Cache,
    load: &Loader,
) -> Result<Render> {
    let seconds = n.seconds.unwrap_or(0.39);
    if !(0.02..=30.).contains(&seconds) {
        return Err("Прослушивание длится 0,02–30 с".into());
    }
    let duration = (seconds * PPQ as f64) as u32;
    let notes = vec![Note {
        modulation: n.modulation,
        id: 1,
        start: 0,
        duration,
        velocity: n.velocity.unwrap_or(104),
        step: n.step,
        fine: n.fine.unwrap_or(0.),
        bend: n.bend,
    }];
    audition_notes(track, grid.into(), reference, notes, cache, load)
}

/// Render all attacks on one sample clock, with the selected track's patch.
pub(crate) fn audition_notes(
    track: &Track,
    grid: crate::temperament::Grid,
    reference: f64,
    notes: Vec<Note>,
    cache: &mut Cache,
    load: &Loader,
) -> Result<Render> {
    let mut p = Project::blank();
    p.edo = grid.rows;
    p.temperament = grid.temperament;
    p.reference_hz = reference;
    p.bpm = 60.;
    p.loop_on = false;
    p.echo = 0.;
    p.space = 0.065;
    let duration = notes
        .iter()
        .map(Note::end)
        .max()
        .ok_or("Выберите ноты мелодии")?;
    p.next_note = notes.len() as u32 + 1;
    let mut t = Track::new(1, track.name.clone(), track.instrument);
    t.tone = track.tone;
    t.wave = track.wave.clone();
    t.rift = track.rift;
    t.external = track.external.clone();
    t.fx = track.fx;
    t.pan = track.pan;
    t.gain = track.gain;
    t.sample = track.sample.clone();
    t.zones = track.zones.clone();
    t.notes = notes;
    p.tracks[0] = t;
    Render::new(
        &p,
        Region {
            to: Some(duration),
            ..Default::default()
        },
        cache,
        load,
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    fn no_load(_: &Sample) -> Result<Audio> {
        unreachable!()
    }
    #[test]
    fn loop_is_in_ticks() {
        let mut p = Project::blank();
        p.loop_start = 960;
        p.loop_end = 1920;
        p.bpm = 120.;
        let mut r = Render::new(
            &p,
            Region {
                from: 960,
                looping: true,
                ..Default::default()
            },
            &mut Cache::default(),
            &no_load,
        )
        .unwrap();
        for _ in 0..(24000 * 3 + 12000) {
            r.frame();
        }
        assert_eq!(r.tick(), 1440);
    }
    #[test]
    fn preview_wav_uses_centered_filter() {
        // A 15 kHz partial must not turn into a new audible 9 kHz partial.
        for hz in [440., 15000.] {
            let signal: Audio = (0..48001)
                .map(|i| (i as f64 * std::f64::consts::TAU * hz / 48000.).sin() as f32)
                .collect::<Vec<_>>()
                .into();
            let mut render = Render::reference(signal, 0, 48001).unwrap();
            let mut out = vec![];
            render.write_wav(&mut out, true).unwrap();
            assert_eq!(out.len(), 44 + 24000 * 2);
            assert_eq!(&out[24..28], &24000u32.to_le_bytes());
            assert!(render.finished());
            let data = wav::decode_pcm(&out[44..]);
            let peak = data[256..23000].iter().map(|x| x.abs()).fold(0., f32::max);
            if hz == 440. {
                assert!((peak - 0.26).abs() < 0.0001);
            } else {
                assert!(peak < 0.00004);
            }
        }
    }

    #[test]
    fn identical_render() {
        let mut p = Project::blank();
        p.next_note = 2;
        p.tracks[0].notes.push(Note {
            modulation: Default::default(),
            id: 1,
            start: 0,
            step: -5,
            duration: 480,
            fine: 0.,
            velocity: 115,
            bend: vec![],
        });
        let make = || {
            Render::new(
                &p,
                Region {
                    to: Some(960),
                    ..Default::default()
                },
                &mut Cache::default(),
                &no_load,
            )
            .unwrap()
        };
        let mut audio = vec![];
        make().write_wav(&mut audio, false).unwrap();
        let mut live = make();
        let mut peak = 0f32;
        for frame in audio[44..].as_chunks::<6>().0 {
            let [a, b] = live.frame();
            assert_eq!(wav::pcm24(a), frame[..3]);
            assert_eq!(wav::pcm24(b), frame[3..]);
            peak = peak.max(a.abs());
        }
        assert!(peak > 0.02 && live.finished());
    }
}
