//! Per-track destinations are independent of the legacy global test/MIDI/
//! instrument selector. Runs at the DAW sample rate and reuses its clock.
use super::{Port, Project, Source, VOICE_LIMIT, Voice};
use crate::{
    automation::Lane as Automation,
    effects::{Processor, Strip},
    instrument,
    modulation::{Axis, dsp},
    rack::block::{Block, N, Pair},
};

struct Lane {
    wave: Option<instrument::Instrument>,
    ambience: Option<instrument::Ambience>,
    host: Option<Box<Block>>,
    dedicated: bool,
    latest: Option<usize>,
    strip: Processor,
    mix: Pair,
    gain: Pair,
    ready: bool,
}
impl Lane {
    fn pan(&mut self, t: &crate::music::Track, tick: u32) {
        let automate = t.automation.at(Automation::Expression, tick) as f32;
        let pan = (t.pan + t.automation.at(Automation::Pan, tick) as f32).clamp(-1., 1.);
        let level = if self.dedicated {
            t.gain * automate
        } else {
            1.
        };
        let (r, l) = ((pan + 1.) * std::f32::consts::FRAC_PI_4).sin_cos();
        self.gain = [l * level, r * level];
    }
}
#[derive(Clone, Copy, Default)]
struct Key {
    oscillator: instrument::Voice,
    insert: Processor,
    settings: Strip,
    gain: f32,
    active: bool,
    slot: usize,
    rate: f64,
    tone: dsp::Processor,
    depth: dsp::Values,
}
pub(super) struct Studio {
    lanes: Vec<Lane>,
    keys: Box<[Key]>,
    tails: Vec<Key>,
    sr: f32,
    master: Processor,
    bpm: f32,
    separate: bool,
}
impl Studio {
    pub fn new(project: &Project) -> Box<Self> {
        let lanes = project
            .tracks
            .iter()
            .map(|t| Lane {
                wave: instrument::Instrument::from_track(t, project.grid()),
                ambience: instrument::Ambience::from_track(t),
                host: t.external.as_ref().and_then(|u| {
                    u.live
                        .clone()
                        .map(|slot| Box::new(Block::new(slot, u.bend)))
                }),
                dedicated: t.has_synth() || t.external.is_some(),
                latest: None,
                strip: Default::default(),
                mix: [0.; 2],
                gain: [0.; 2],
                ready: false,
            })
            .collect();
        Box::new(Self {
            lanes,
            keys: vec![Key::default(); VOICE_LIMIT].into_boxed_slice(),
            tails: Vec::with_capacity(VOICE_LIMIT),
            sr: 0.,
            master: Default::default(),
            bpm: project.bpm as f32,
            separate: project
                .tracks
                .iter()
                .any(|t| t.has_synth() || t.external.is_some()),
        })
    }
    pub fn separate(&self) -> bool {
        self.separate
    }
    pub fn setup(&mut self, project: &Project, rate: f64, bpm: f64) {
        self.bpm = bpm as f32;
        if rate as f32 == self.sr {
            return;
        }
        self.sr = rate as f32;
        for (t, lane) in project.tracks.iter().zip(&mut self.lanes) {
            lane.strip = Processor::new(t.fx, self.sr);
            lane.ready = false;
        }
        self.master = Processor::new(project.fx, self.sr);
    }
    pub fn message(&mut self, t: u8, port: &mut Port, code: u8, ch: u8, a: u8, b: u8) {
        if let Some(lane) = self.lanes.get_mut(t as usize)
            && lane.dedicated
        {
            if let Some(host) = &mut lane.host {
                host.midi(port.offset as usize % N, code | ch, a, b);
            }
        } else {
            port.message(code, ch, a, b)
        }
    }
    pub fn control(&mut self, t: u8, port: &mut Port, axis: Axis, ch: u8, v: u8) {
        if self.lanes.get(t as usize).is_some_and(|l| l.dedicated) {
            match axis {
                Axis::Pressure => self.message(t, port, 0xd0, ch, v, 0),
                Axis::Slide => self.message(t, port, 0xb0, ch, 74, v),
                _ => {}
            }
        } else {
            port.control(axis, ch, v)
        }
    }
    pub fn depth(&mut self, index: usize, t: u8, at: u32, values: dsp::Values, fx: Option<Strip>) {
        if let Some(lane) = self.lanes.get_mut(t as usize)
            && let Some(host) = &mut lane.host
        {
            self.keys[index].depth = values;
            if fx.is_some() {
                lane.latest = Some(index);
            }
            if lane.latest == Some(index) {
                host.depth(at as usize % N, values, fx)
            }
        }
    }
    // A hosted stereo pair has one return. Restore the newest held
    // articulation when the note which owned that return releases.
    pub fn restore(&mut self, i: usize, t: u8, at: u32, voices: &[Voice]) {
        if let Some(lane) = self.lanes.get_mut(t as usize)
            && lane.latest == Some(i)
            && let Some(host) = &mut lane.host
        {
            lane.latest = voices
                .iter()
                .enumerate()
                .filter(|(j, v)| *j != i && v.source != Source::Idle && v.track == t)
                .max_by_key(|(_, v)| v.serial)
                .map(|(j, _)| j);
            if let Some(next) = lane.latest {
                let key = &self.keys[next];
                host.depth(at as usize % N, key.depth, Some(key.settings));
            }
        }
    }
    pub fn start(&mut self, index: usize, v: &Voice, step: i32, fx: Strip, seed: u32, port: &Port) {
        self.keys[index] = Key {
            insert: Processor::new(fx, port.rate as f32),
            settings: fx,
            ..Default::default()
        };
        if let Some(lane) = self.lanes.get_mut(v.track as usize)
            && let Some(w) = &lane.wave
        {
            let gain = (v.velocity as f32 / 127.).powf(1.33);
            let mut oscillator = instrument::Voice::new(
                w,
                port.rate as f32,
                self.bpm,
                seed.wrapping_mul(2654435761),
                gain,
                step,
                (0, 0.),
            );
            if let Some(instrument::Ambience::Rift(field)) = &mut lane.ambience
                && let instrument::Voice::Rift(voice) = &mut oscillator
            {
                voice.charge = field.strike((v.speed * port.rate) as f32, port.rate as f32, gain);
            }
            self.keys[index] = Key {
                oscillator,
                gain,
                slot: v.track as usize,
                active: true,
                depth: dsp::UNITY,
                ..self.keys[index]
            };
        }
    }
    pub fn release(&mut self, i: usize) {
        let k = &mut self.keys[i];
        if k.active {
            if self.tails.len() == VOICE_LIMIT {
                self.tails.remove(0);
            }
            self.tails.push(*k);
            k.active = false;
        }
    }
    pub fn reset(&mut self) {
        self.tails.clear();
        // Invalidate the track and master inserts on a hard transport reset.
        self.sr = 0.;
        for key in &mut self.keys {
            key.active = false
        }
        for lane in &mut self.lanes {
            lane.latest = None;
            if let Some(room) = &mut lane.ambience {
                room.clear();
            }
            if let Some(h) = &mut lane.host {
                h.reset()
            }
        }
    }
    #[inline]
    fn sound(lane: &mut Lane, k: &mut Key, release: bool, sr: f32) {
        let Some(w) = &lane.wave else { return };
        let mut depth = k.depth;
        let raw = k.oscillator.frame(w, k.rate, release, Some(&mut depth));
        let [m, s] = if depth == dsp::UNITY {
            raw
        } else {
            k.tone.run(raw, depth, 48000. / sr)
        };
        let out = k.insert.run([(m + s) * k.gain, (m - s) * k.gain]);
        for (sum, sample) in lane.mix.iter_mut().zip(out) {
            *sum += sample;
        }
    }
    pub fn frame(
        &mut self,
        voices: &mut [Voice],
        monitor: bool,
        p: &Project,
        tick: u32,
        update: bool,
    ) -> Pair {
        let mut sum = [0.; 2];
        for (i, v) in voices.iter_mut().enumerate() {
            if v.source == Source::Idle {
                continue;
            }
            let Some(lane) = self.lanes.get_mut(v.track as usize) else {
                continue;
            };
            let k = &mut self.keys[i];
            if k.active {
                k.rate = v.speed;
                k.depth = v.depth.frame();
                Self::sound(lane, k, false, self.sr);
            } else if monitor && !lane.dedicated {
                v.phase = (v.phase + v.speed).fract();
                v.level += (v.amplitude - v.level) * 0.024;
                let dry = v.last_sample();
                let depth = v.depth.frame();
                let [m, s] = if depth == dsp::UNITY {
                    [dry, 0.]
                } else {
                    v.tone.run([dry, 0.], depth, 48000. / self.sr)
                };
                let [l, r] = k.insert.run([m + s, m - s]);
                v.last = (l + r) * 0.5;
                lane.mix[0] += l;
                lane.mix[1] += r;
            }
        }
        self.tails.retain_mut(|k| {
            Self::sound(&mut self.lanes[k.slot], k, true, self.sr);
            !k.oscillator.quiet()
        });
        for (i, lane) in self.lanes.iter_mut().enumerate() {
            if update || !lane.ready {
                lane.pan(&p.tracks[i], tick);
                lane.ready = true;
            }
            if lane.host.is_some() {
                continue;
            }
            let gain = if lane.dedicated {
                p.master * 0.29
            } else {
                std::f32::consts::SQRT_2
            };
            let mut pair = std::mem::take(&mut lane.mix);
            if let Some(space) = &mut lane.ambience {
                pair = space.run(pair, self.sr, self.bpm);
            }
            let pair = lane.strip.run(pair);
            for k in 0..2 {
                sum[k] += pair[k] * lane.gain[k] * gain;
            }
        }
        sum
    }
    pub fn flush(
        &mut self,
        l: &mut [f32],
        r: &mut [f32],
        beat: f64,
        sample: f64,
        master: f32,
        offline: bool,
    ) {
        for lane in &mut self.lanes {
            if let Some(host) = &mut lane.host {
                host.process(
                    l.len(),
                    self.sr as f64,
                    self.bpm as f64,
                    beat,
                    sample,
                    offline,
                );
                for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
                    let [x, y] = lane.strip.run(host.at(i));
                    *a += x * lane.gain[0] * master * 0.76;
                    *b += y * lane.gain[1] * master * 0.76;
                }
            }
        }
    }
    pub fn finish(&mut self, l: &mut [f32], r: &mut [f32]) {
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
            [*a, *b] = self.master.run([*a, *b]);
        }
    }
}
impl super::Engine {
    pub fn finish_mix(&mut self, l: &mut [f32], r: &mut [f32]) {
        self.plan.studio.finish(l, r);
    }
}
