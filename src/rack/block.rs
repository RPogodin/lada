//! Bounded MIDI and return automation for one instrument instance.
//! Voices retain their own pitch wheels. An effect on a shared stereo
//! output follows the most recent articulation until another one starts.
use super::native::{Clock, Event, Instance, next};
use crate::{
    effects::{Processor, Strip},
    modulation::dsp,
};
pub(crate) const N: usize = 128;
pub(crate) type Pair = [f32; 2];
const EVENT_LIMIT: usize = 2048;
#[derive(Clone, Copy)]
struct Control {
    offset: usize,
    values: dsp::Values,
    insert: Option<Strip>,
}
pub(crate) struct Block {
    instance: Instance,
    bend: u8,
    owner: u64,
    events: Vec<Event>,
    controls: Vec<Control>,
    values: dsp::Values,
    current: dsp::Values,
    processor: dsp::Processor,
    insert: Processor,
    previous: Processor,
    settings: Strip,
    remaining: u32,
    left: [f32; N],
    right: [f32; N],
    fade: u32,
    first: bool,
    pub error: i32,
}
impl Block {
    pub fn new(inst: Instance, bend: u8) -> Self {
        Self {
            instance: inst,
            bend,
            owner: next(),
            events: Vec::with_capacity(EVENT_LIMIT),
            controls: Vec::with_capacity(EVENT_LIMIT),
            processor: Default::default(),
            insert: Default::default(),
            previous: Default::default(),
            settings: Default::default(),
            remaining: 0,
            left: [0.; N],
            right: [0.; N],
            values: dsp::UNITY,
            current: dsp::UNITY,
            fade: 0,
            first: true,
            error: 0,
        }
    }
    pub fn same_slot(&self, other: &Self) -> bool {
        self.instance == other.instance && self.bend == other.bend
    }
    pub fn reset(&mut self) {
        self.owner = next();
        self.controls.clear();
        self.events.clear();
        self.processor = Default::default();
        self.insert = Default::default();
        self.settings = Default::default();
        self.remaining = 0;
        self.current = dsp::UNITY;
        self.values = dsp::UNITY;
        self.first = true;
        self.fade = 0;
    }
    #[inline]
    pub fn midi(&mut self, offset: usize, status: u8, a: u8, b: u8) {
        if self.events.len() < EVENT_LIMIT {
            self.events
                .push(Event::new(offset as u32, status, a, b, self.bend));
        } else {
            self.error = -3;
        }
    }
    #[inline]
    pub fn depth(&mut self, offset: usize, mut values: dsp::Values, insert: Option<Strip>) {
        values[0] = 0.;
        values[1] = 0.; // pressure and slide already travel as MIDI
        if self.controls.len() < EVENT_LIMIT {
            self.controls.push(Control {
                offset,
                values,
                insert,
            })
        }
    }
    pub fn process(
        &mut self,
        len: usize,
        rate: f64,
        bpm: f64,
        beat: f64,
        sample: f64,
        offline: bool,
    ) {
        self.left[..len].fill(0.);
        self.right[..len].fill(0.);
        let code = self.instance.render(
            Clock {
                owner: self.owner,
                bpm,
                beat,
                sample,
                offline,
                rate,
            },
            &self.events,
            &mut self.left[..len],
            &mut self.right[..len],
        );
        if code != 0 {
            self.error = code;
        }
        let mut next = 0;
        let smooth = (rate * 0.001).round().clamp(1., 4096.) as u32;
        for i in 0..len {
            while let Some(c) = self.controls.get(next) {
                if c.offset > i {
                    break;
                }
                next += 1;
                if let Some(strip) = c.insert
                    && strip != self.settings
                {
                    // A change of note must not abruptly discard a ringing
                    // filter or reset a compressor on a shared return.
                    if !self.first {
                        self.previous = self.insert;
                        self.remaining = smooth;
                    }
                    self.settings = strip;
                    self.insert = Processor::new(strip, rate as f32);
                }
                if self.first {
                    self.current = c.values;
                    self.first = false;
                }
                if self.values != c.values {
                    self.values = c.values;
                    self.fade = smooth;
                }
            }
            if self.fade > 0 {
                for (x, to) in self.current.iter_mut().zip(self.values) {
                    *x += (to - *x) / self.fade as f32;
                }
                self.fade -= 1;
            }
            let (l, r) = (self.left[i], self.right[i]);
            if !l.is_finite() || !r.is_finite() {
                self.left[i] = 0.;
                self.right[i] = 0.;
                self.error = -4;
                continue;
            }
            let [m, s] = self.processor.run(
                [(l + r) * 0.5, (l - r) * 0.5],
                self.current,
                48000. / rate as f32,
            );
            let stereo = [m + s, m - s];
            let mut out = self.insert.run(stereo);
            if self.remaining > 0 {
                let old = self.previous.run(stereo);
                let a = self.remaining as f32 / smooth as f32;
                for k in 0..2 {
                    out[k] += (old[k] - out[k]) * a;
                }
                self.remaining -= 1;
            }
            let [l, r] = out;
            self.left[i] = l;
            self.right[i] = r;
        }
        self.controls.clear();
        self.events.clear();
    }
    #[inline]
    pub fn at(&self, i: usize) -> Pair {
        [self.left[i], self.right[i]]
    }
}
