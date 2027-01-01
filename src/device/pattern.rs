//! Original listening examples shared by the score, VST3 and MCP.
//! The figures below are onsets and gates at 960 PPQ, intervals in cents
//! and touch. Quantize each destination on the active grid. In particular
//! 347 → 298 is a quarter-tone turn in 24 EDO and a repeated note in 12.
use super::audio::Event;
use crate::{
    music::{Note, PPQ},
    temperament::Grid,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, schemars::JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Pattern {
    Riff,
    Chords,
    Burst,
}

type Stroke = (u32, u32, i32, u8);
const RIFF: [Stroke; 10] = [
    (0, 326, 0, 115),
    (468, 154, 702, 77),
    (717, 142, 969, 86),
    (940, 591, 1200, 103),
    (1682, 162, 969, 72),
    (1918, 416, 702, 94),
    (2440, 341, 347, 106),
    (2816, 177, 298, 74),
    (3110, 402, -196, 88),
    (3570, 1824, 0, 108),
];
// Keep pitch and strike strength constant. Compare the first attack,
// the drumroll-like acceleration and the first note after a full rest.
const BURST: [Stroke; 10] = [
    (0, 318, 0, 109),
    (480, 160, 0, 109),
    (720, 167, 0, 109),
    (960, 82, 0, 109),
    (1080, 82, 0, 109),
    (1200, 82, 0, 109),
    (1320, 82, 0, 109),
    (1440, 82, 0, 109),
    (1560, 1060, 0, 109),
    (3840, 905, 0, 109),
];
const CHORDS: [Stroke; 8] = [
    (0, 1670, 0, 100),
    (26, 1578, 347, 76),
    (52, 1596, 702, 71),
    (83, 1378, 969, 60),
    (1893, 2878, -196, 94),
    (1924, 2766, 298, 78),
    (1947, 2788, 702, 66),
    (1996, 2595, 1200, 70),
];
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    pub start: u32,
    pub duration: u32,
    pub step: i32,
    pub velocity: u8,
}

impl Hit {
    pub fn note(self, index: usize) -> Note {
        Note {
            id: index as u32 + 1,
            step: self.step,
            start: self.start,
            duration: self.duration,
            velocity: self.velocity,
            fine: 0.,
            bend: Vec::new(),
            modulation: Default::default(),
        }
    }
}
impl Pattern {
    pub fn hits(self, grid: Grid, root: i32, bpm: f64) -> impl Iterator<Item = Hit> {
        let score: &[Stroke] = match self {
            Self::Riff => &RIFF,
            Self::Chords => &CHORDS,
            Self::Burst => &BURST,
        };
        // At extreme tempi use double or half time so a comparison always
        // fits into six seconds, without changing the project's own tempo.
        let rate = if bpm < 30. {
            0.25
        } else if bpm < 60. {
            0.5
        } else if bpm > 360. {
            4.
        } else if bpm > 180. {
            2.
        } else {
            1.
        };
        let ticks = move |v| (v as f64 * rate).round() as u32;
        let base = grid.cents(root.clamp(-4 * grid.rows, 3 * grid.rows));
        let mut last = None;
        score
            .iter()
            .filter_map(move |&(on, gate, cents, velocity)| {
                let step = grid.snap(base + f64::from(cents));
                let start = ticks(on);
                // Several chord tones can land on the same row of a very
                // small EDO. Keep its first strike and avoid a doubled attack.
                if last.is_some_and(|(key, end)| key == step && start < end) {
                    return None;
                }
                let end = ticks(on + gate);
                last = Some((step, end));
                Some(Hit {
                    step,
                    start,
                    duration: end - start,
                    velocity,
                })
            })
    }

    pub fn score(self, grid: Grid, root: i32, bpm: f64) -> Vec<Note> {
        self.hits(grid, root, bpm)
            .enumerate()
            .map(|(i, h)| h.note(i))
            .collect()
    }
    pub(super) fn clip(self, grid: Grid, root: i32, transpose: i32, bpm: f32, rate: f64) -> Clip {
        let mut clip = Clip::default();
        let sample = |tick| (tick as f64 * 60. * rate / (bpm as f64 * PPQ as f64)).round() as u32;
        for (i, h) in self.hits(grid, root, bpm.into()).enumerate() {
            // EDOs with more than 128 keys still have an audible octave.
            // Use an internal pitch offset for notes beyond MIDI's ends.
            let key = (69 + h.step - transpose).clamp(0, 127);
            let on = Event {
                kind: 1,
                key: key as u32,
                id: BASE + i as i32,
                channel: 0,
                value: f64::from(h.velocity) / 127.,
                tuning: grid.cents(h.step) - grid.cents(key - 69 + transpose),
                offset: sample(h.start),
            };
            clip.push(on, sample(h.start + h.duration));
        }
        clip.sort();
        clip
    }
}

// Screen keys use slots 0–7, the single-note button uses 20 and the
// performance pad uses 32. Clip IDs never collide with those or host notes.
pub(super) const BASE: i32 = 40;
pub(super) const CAPACITY: usize = 32;
const MAX: usize = 2 * CAPACITY;
const _: () =
    assert!(CAPACITY >= RIFF.len() && CAPACITY >= CHORDS.len() && CAPACITY >= BURST.len());

pub(super) struct Clip {
    events: [Event; MAX],
    len: usize,
    next: usize,
    pub(super) sample: u32,
}
impl Default for Clip {
    fn default() -> Self {
        Self {
            events: [Event::default(); MAX],
            len: 0,
            next: 0,
            sample: 0,
        }
    }
}
impl Clip {
    pub(super) fn push(&mut self, on: Event, end: u32) {
        self.events[self.len] = on;
        self.events[self.len + 1] = Event {
            kind: 2,
            offset: end.max(on.offset + 1),
            ..on
        };
        self.len += 2;
    }
    pub(super) fn sort(&mut self) {
        self.events[..self.len].sort_unstable_by_key(|e| (e.offset, e.kind == 1, e.id));
    }
    pub(super) fn events(&self) -> &[Event] {
        &self.events[..self.len]
    }
    pub(super) fn active(&self) -> bool {
        self.next < self.len
    }
    pub(super) fn cancel(&mut self) {
        self.next = self.len;
    }
    pub(super) fn due(&mut self) -> Option<Event> {
        if self.active() && self.events[self.next].offset <= self.sample {
            let event = self.events[self.next];
            self.next += 1;
            return Some(event);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn listening_examples_follow_the_grid_and_have_a_bounded_duration() {
        for edo in [2, 3, 5, 7, 9, 12, 19, 24, 53, 128, 600] {
            for bpm in [20., 45., 60., 90., 128., 183., 240., 400.] {
                for song in [Pattern::Riff, Pattern::Chords, Pattern::Burst] {
                    let notes = song.score(edo.into(), -edo, bpm);
                    let clip = song.clip(edo.into(), -edo, 0, bpm as f32, 48000.);
                    assert_eq!(clip.events().len(), notes.len() * 2);
                    assert!(clip.events().last().unwrap().offset <= 288000);
                    for (i, n) in notes.iter().enumerate() {
                        assert!(
                            notes
                                .iter()
                                .take(i)
                                .all(|other| other.step != n.step || other.end() <= n.start)
                        );
                        let e = clip
                            .events()
                            .iter()
                            .find(|e| e.id == BASE + i as i32 && e.kind == 1)
                            .unwrap();
                        let g = Grid::from(edo);
                        assert!(
                            (g.cents(n.step) - g.cents(e.key as i32 - 69) - e.tuning).abs()
                                < 0.00001
                        );
                    }
                }
            }
        }
        let phrase = Pattern::Riff.score(24.into(), 0, 120.);
        assert_eq!(phrase[6].step - phrase[7].step, 1);
        let phrase = Pattern::Riff.score(12.into(), 0, 120.);
        assert_eq!(phrase[6].step, phrase[7].step);
    }
}
