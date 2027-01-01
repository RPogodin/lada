use super::{
    block::{Block, N, Pair},
    plan::{key, midi, wheel},
};
use crate::{
    Result,
    bank::RATE,
    modulation::dsp,
    music::{Note, PPQ, Project, Track},
    tempo::Clock,
};

struct Hit {
    note: Note,
    pitch: f64,
    key: u8,
    start: u64,
    end: u64,
    through: u64,
}
#[derive(Clone, Copy)]
struct Held {
    index: usize,
    channel: u8,
    bend: u16,
    touch: [u8; 2],
    controls: dsp::Values,
}

pub(crate) struct Part {
    pub channel: usize,
    handed_off: bool,
    hits: Vec<Hit>,
    active: Vec<Held>,
    block: Block,
    index: usize,
    pos: usize,
    valid: usize,
    cursor: u64,
    channels: u8,
    bend: u8,
    released: bool,
}
impl Part {
    pub fn new(p: &Project, t: &Track, clock: &Clock, channel: usize) -> Result<Self> {
        let ext = t.external.as_ref().unwrap();
        let block = Block::new(ext.connected()?.clone(), ext.bend);
        let frame = |tick: u32| (clock.seconds_at(tick as f64) * RATE as f64).round() as u64;
        let mut hits = Vec::with_capacity(t.notes.len());
        for n in &t.notes {
            let pitch = midi(p.grid(), p.reference_hz, n.step, n.fine);
            hits.push(Hit {
                note: n.clone(),
                pitch,
                key: key(pitch, &n.bend, ext.bend).0,
                start: frame(n.start),
                end: frame(n.end()),
                through: 0,
            });
        }
        hits.sort_by_key(|h| h.start);
        let mut through = 0;
        for h in &mut hits {
            through = through.max(h.end);
            h.through = through;
        }
        Ok(Self {
            channel,
            handed_off: false,
            hits,
            active: Vec::with_capacity(crate::music::MAX_VOICES),
            block,
            index: 0,
            pos: 0,
            valid: 0,
            cursor: u64::MAX,
            channels: ext.channels.max(1),
            bend: ext.bend,
            released: false,
        })
    }
    pub fn hand_off_to(&mut self, primary: &[Part]) {
        self.handed_off |= primary
            .iter()
            .any(|other| !other.handed_off && self.block.same_slot(&other.block));
    }
    pub fn error(&self) -> i32 {
        self.block.error
    }
    fn end(&mut self, offset: usize, i: usize) {
        let h = self.active.remove(i);
        self.block
            .midi(offset, 0x80 | h.channel, self.hits[h.index].key, 0);
        if i == self.active.len()
            && let Some(held) = self.active.last()
        {
            let fx = self.hits[held.index].note.modulation.fx;
            self.block.depth(offset, held.controls, Some(fx));
        }
    }
    fn attack(&mut self, at: usize, tick: f64, index: usize, glide: f64) {
        let n = &self.hits[index];
        let phase = ((tick - n.note.start as f64) / n.note.duration as f64).clamp(0., 1.);
        let pitch = n.pitch + crate::music::bend_at(&n.note.bend, phase) / 100. + glide;
        let bend = wheel(pitch, n.key, self.bend);
        let key = n.key;
        let dynamic = super::moves_channel(&n.note);
        let ch = (0..self.channels)
            .find(|c| self.active.iter().all(|h| h.channel != *c))
            .or_else(|| self.active.first().map(|h| h.channel))
            .unwrap_or(0);
        // Keys sharing one MIDI channel must agree on pitch wheel and pressure.
        for i in (0..self.active.len()).rev() {
            let other = self.active[i];
            let other_note = &self.hits[other.index];
            if other.channel == ch
                && (dynamic
                    || super::moves_channel(&other_note.note)
                    || other.bend != bend
                    || key == other_note.key
                    || self.channels > 1)
            {
                self.end(at, i);
            }
        }
        if self.active.len() == self.active.capacity() {
            self.end(at, 0)
        }
        let n = &self.hits[index].note;
        self.block
            .midi(at, 0xe0 | ch, (bend & 127) as u8, (bend >> 7) as u8);
        self.block.midi(at, 0x90 | ch, key, n.velocity);
        let touch = n.modulation.at(phase).map(|v| v.round() as u8);
        self.block.midi(at, 0xd0 | ch, touch[0], 0);
        self.block.midi(at, 0xb0 | ch, 74, touch[1]);
        self.block
            .depth(at, dsp::values(&n.modulation, phase), Some(n.modulation.fx));
        self.active.push(Held {
            index,
            channel: ch,
            bend,
            touch,
            controls: dsp::values(&n.modulation, phase),
        });
    }
    fn update(&mut self, at: usize, tick: f64, glide: f64) {
        for h in &mut self.active {
            let hit = &self.hits[h.index];
            let n = &hit.note;
            let phase = ((tick - n.start as f64) / n.duration as f64).clamp(0., 1.);
            let pitch = hit.pitch + crate::music::bend_at(&n.bend, phase) / 100. + glide;
            let bend = wheel(pitch, hit.key, self.bend);
            if bend != h.bend {
                self.block
                    .midi(at, 0xe0 | h.channel, (bend & 127) as u8, (bend >> 7) as u8);
                h.bend = bend;
            }
            let touch = n.modulation.at(phase).map(|v| v.round() as u8);
            if touch[0] != h.touch[0] {
                self.block.midi(at, 0xd0 | h.channel, touch[0], 0);
            }
            if touch[1] != h.touch[1] {
                self.block.midi(at, 0xb0 | h.channel, 74, touch[1]);
            }
            h.touch = touch;
        }
        if let Some(h) = self.active.last_mut() {
            let n = &self.hits[h.index].note;
            let phase = ((tick - n.start as f64) / n.duration as f64).clamp(0., 1.);
            h.controls = dsp::values(&n.modulation, phase);
            self.block.depth(at, h.controls, None);
        }
    }
    pub fn frame(&mut self, clock: &Clock, now: u64, stop: u64, wheel: f64) -> Pair {
        if self.handed_off {
            return [0.; 2];
        }
        if self.cursor != now {
            self.block.reset();
            self.active.clear();
            self.index = self.hits.partition_point(|h| h.through <= now);
            self.released = false;
            self.valid = 0;
            self.pos = 0;
        }
        if now >= stop && !self.released {
            self.valid = 0;
            self.pos = 0;
            while !self.active.is_empty() {
                self.end(0, 0)
            }
            self.released = true;
        }
        if self.pos == self.valid {
            let tick = |frame: u64| clock.tick_at(frame as f64 / RATE as f64);
            let first = tick(now);
            let len = if now < stop {
                N.min((stop - now) as usize)
            } else {
                N
            };
            let glide = if wheel == 1. { 0. } else { 12. * wheel.log2() };
            if now < stop {
                for at in 0..len {
                    let time = now + at as u64;
                    let mut changed = false;
                    for i in (0..self.active.len()).rev() {
                        if self.hits[self.active[i].index].end <= time {
                            self.end(at, i);
                            changed = true;
                        }
                    }
                    while self.index < self.hits.len() && self.hits[self.index].start <= time {
                        let index = self.index;
                        self.index += 1;
                        if self.hits[index].end > time {
                            self.attack(at, tick(time), index, glide);
                        }
                    }
                    if changed || at % 48 == 0 {
                        self.update(at, tick(time), glide);
                    }
                }
            }
            let bpm = (tick(now + 1) - first) * 60. * RATE as f64 / PPQ as f64;
            self.block
                .process(len, RATE as f64, bpm, first / PPQ as f64, now as f64, false);
            self.pos = 0;
            self.valid = len;
        }
        let pair = self.block.at(self.pos);
        self.pos += 1;
        self.cursor = now + 1;
        pair
    }
}
