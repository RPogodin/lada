//! Audition a new sound with the last keys played in this instance. This
//! private ring belongs to the audio thread. No input audio, state chunk,
//! editor request or agent payload ever contains a copy of the performance.
use super::{Clip, Event, Key, MONITOR, dsp, pattern};

const NOTES: usize = pattern::CAPACITY;
pub(super) const BASE: i32 = pattern::BASE + NOTES as i32;
const MAX_SECONDS: f64 = 8.;
const PAUSE: f64 = 1.65;
const POINTS: usize = 64;

#[derive(Clone, Copy, Default)]
struct Point {
    hz: f32,
    pressure: f32,
    slide: f32,
}

#[derive(Clone, Copy)]
pub(super) struct Motion {
    frames: [Point; POINTS],
    len: usize,
    stride: u32,
    pub next: u64,
    pub(super) reading: bool,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            frames: [Point::default(); POINTS],
            len: 0,
            stride: 0,
            next: u64::MAX,
            reading: false,
        }
    }
}

impl Motion {
    pub fn recording(rate: f64) -> Self {
        Self {
            stride: (rate / 125.).round() as u32,
            next: 0,
            ..Default::default()
        }
    }
    fn replay(mut self, previous_rate: f64, rate: f64) -> Self {
        self.stride = (f64::from(self.stride) * rate / previous_rate)
            .round()
            .max(1.) as u32;
        self.reading = true;
        self.next = 0;
        self
    }
    fn capture(&mut self, step: f64, touch: &dsp::Values, rate: f64) {
        if self.len == POINTS {
            // Halve the control rate for long holds. A short note retains
            // eight-millisecond detail without growing a buffer on note-on.
            for i in 1..POINTS / 2 {
                self.frames[i] = self.frames[2 * i];
            }
            self.len /= 2;
            self.stride *= 2;
        }
        self.frames[self.len] = Point {
            hz: (step * rate) as f32,
            pressure: touch[0],
            slide: touch[1],
        };
        self.len += 1;
        self.next += u64::from(self.stride);
        if self.next as f64 >= MAX_SECONDS * rate {
            self.next = u64::MAX;
        }
    }
}

impl Key {
    fn recall_point(&mut self, index: usize, rate: f64, ramp: u32) {
        let point = self.motion.frames[index];
        // The stored pitch already includes track tuning, note expression
        // and channel bend. Never pass it through the current grid again.
        self.target = (f64::from(point.hz) / rate).clamp(0.0000001, 0.499);
        self.ramp = ramp;
        if ramp == 0 {
            self.step = self.target;
        }
        let mut touch = dsp::UNITY;
        touch[0] = point.pressure;
        touch[1] = point.slide;
        self.params.set(touch, ramp);
    }
    pub(super) fn recall_start(&mut self, rate: f64) {
        if self.motion.reading {
            self.recall_point(0, rate, 0);
        }
    }
    pub(super) fn motion_frame(&mut self, rate: f64) {
        if self.motion.reading {
            let stride = self.motion.stride;
            let to = self.age as usize / stride as usize + 1;
            if to < self.motion.len {
                self.recall_point(to, rate, stride);
                self.motion.next += u64::from(stride);
            } else {
                self.motion.next = u64::MAX;
            }
        } else {
            // Read the smoothed state at the regular sample boundary.
            // Advancing a copy leaves the synthesis path unchanged.
            let mut touch = self.params;
            self.motion.capture(self.step, &touch.frame(), rate);
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Note {
    start: f64,
    length: f64,
    key: u32,
    velocity: f64,
    rate: f64,
    curve: Motion,
}
pub(super) struct Recall {
    recent: Box<[Note]>,
    queue: Box<[Motion]>,
    cursor: usize,
    count: usize,
}
impl Default for Recall {
    fn default() -> Self {
        Self {
            recent: vec![Note::default(); NOTES].into_boxed_slice(),
            queue: vec![Motion::default(); NOTES].into_boxed_slice(),
            cursor: 0,
            count: 0,
        }
    }
}
impl Recall {
    pub fn remember(&mut self, k: &Key, start: f64, length: f64, rate: f64) -> bool {
        if k.motion.len == 0 || k.motion.reading {
            return false;
        }
        self.recent[self.cursor] = Note {
            start,
            length,
            rate,
            key: k.key as u32,
            velocity: f64::from(k.gain).powf(1. / 1.33),
            curve: k.motion,
        };
        self.cursor = (self.cursor + 1) % NOTES;
        self.count = (self.count + 1).min(NOTES);
        true
    }
    pub fn motion(&self, event: Event) -> Option<Motion> {
        (usize::from(event.channel) == MONITOR && event.id >= BASE)
            .then(|| self.queue.get((event.id - BASE) as usize).copied())
            .flatten()
            .filter(|m| m.reading && m.len > 0)
    }
    pub fn clip(&mut self, rate: f64) -> Clip {
        let mut clip = Clip::default();
        if self.count == 0 {
            return clip;
        }
        let mut indices: [usize; NOTES] = std::array::from_fn(|i| i);
        let order = &mut indices[..self.count];
        let notes = &self.recent;
        order.sort_unstable_by(|&a, &b| {
            notes[a]
                .start
                .total_cmp(&notes[b].start)
                .then_with(|| notes[a].key.cmp(&notes[b].key))
                .then(a.cmp(&b))
        });
        let mut first = 0;
        let mut end = 0_f64;
        for (i, &id) in order.iter().enumerate() {
            let n = &notes[id];
            if n.start > end + PAUSE {
                first = i;
            }
            end = end.max(n.start + n.length);
        }
        // Keep complete attacks, including the last if it was a long hold.
        while first + 1 < self.count && notes[order[first]].start < end - MAX_SECONDS {
            first += 1;
        }
        let origin = notes[order[first]].start;
        for (i, &id) in order[first..].iter().enumerate() {
            let n = &notes[id];
            let sample = |t: f64| ((t - origin).clamp(0., MAX_SECONDS) * rate).round() as u32;
            self.queue[i] = n.curve.replay(n.rate, rate);
            let on = Event {
                offset: sample(n.start),
                kind: 1,
                channel: MONITOR as u16,
                id: BASE + i as i32,
                key: n.key,
                value: n.velocity,
                tuning: 0.,
            };
            clip.push(on, sample(n.start + n.length));
        }
        clip.sort();
        clip
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_phrases_keep_their_shape_and_the_last_group_survives_a_rest() {
        let mut r = Recall::default();
        assert!(!r.clip(48000.).active());
        let mut k = Key {
            gain: 0.7,
            motion: Motion::recording(48000.),
            ..Key::default()
        };
        k.motion.capture(220. / 48000., &dsp::UNITY, 48000.);
        for i in 0..50 {
            k.key = 40 + i;
            assert!(r.remember(&k, f64::from(i) * 0.1, 0.12, 48000.));
        }
        let c = r.clip(44100.);
        assert_eq!(c.events().len(), NOTES * 2);
        assert_eq!(c.events()[0].key, 58);
        assert_eq!(c.events()[1].offset, 4410);
        assert_eq!(c.events().last().unwrap().key, 89);
        for i in 0..4 {
            k.key = 60 + i;
            r.remember(&k, 8. + f64::from(i) * 0.1, 0.11, 48000.);
        }
        let c = r.clip(96000.);
        assert_eq!(c.events().len(), 8);
        assert_eq!(c.events()[0].offset, 0);
        assert_eq!(c.events()[0].key, 60);
        assert_eq!(c.events().last().unwrap().offset, 39360);
        let curve = r.motion(c.events()[0]).unwrap();
        assert_eq!(curve.stride, 768);
        assert_eq!(curve.frames[0].hz, 220.);
        while k.motion.next < 48000 * 12 {
            let at = k.motion.next as f64 / 48000.;
            k.motion
                .capture((220. + 10. * at) / 48000., &dsp::UNITY, 48000.);
        }
        r.remember(&k, 11., 27., 48000.);
        let c = r.clip(44100.);
        assert_eq!(c.events().len(), 2);
        assert_eq!(c.events()[1].offset, 8 * 44100);
        let curve = r.motion(c.events()[0]).unwrap();
        assert!((curve.frames[curve.len - 1].hz - 300.).abs() < 2.);
    }
}
