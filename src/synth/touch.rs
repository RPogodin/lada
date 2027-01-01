//! The renderer prepares one contiguous control table before playback.
//! No curve lookup, locks or allocation in the mixer.
use super::{Clock, Note, RATE};
use crate::modulation::{Axis, dsp};
pub(super) type Pair = [f32; 2];

pub(super) struct Key {
    age: u64,
    values: dsp::Values,
}

fn normal(pressure: f64, slide: f64) -> Pair {
    [(pressure / 127.) as f32, ((slide - 64.) / 64.) as f32]
}

pub(super) fn prepare(
    n: &Note,
    clock: &Clock,
    first_frame: u64,
    table: &mut Vec<Key>,
) -> (usize, usize) {
    let m = &n.modulation;
    let first = table.len();
    if !m.has_controls() {
        return (first, first);
    }
    let mut keys = vec![0.];
    for axis in Axis::ALL {
        keys.extend(axis.read(m).iter().map(|p| p.at));
    }
    let last = keys.iter().copied().fold(0., f64::max);
    for tick in clock.inside(n.start, n.end()) {
        let phase = (tick - n.start) as f64 / n.duration as f64;
        if phase >= last {
            break;
        }
        keys.push(phase);
    }
    keys.sort_by(f64::total_cmp);
    for phase in keys {
        let tick = n.start as f64 + phase * n.duration as f64;
        let age = (clock.seconds_at(tick) * RATE as f64).round() as u64 - first_frame;
        let key = Key {
            age,
            values: dsp::values(m, phase),
        };
        if table.len() > first && table.last().unwrap().age == age {
            *table.last_mut().unwrap() = key;
        } else {
            table.push(key);
        }
    }
    (first, table.len())
}

#[derive(Default)]
pub(super) struct Live {
    value: Pair,
    target: Pair,
    left: u32,
}
impl Live {
    pub fn set(&mut self, values: [u8; 2], initial: bool) {
        self.target = normal(values[0] as f64, values[1] as f64);
        if initial {
            self.value = self.target;
            self.left = 0;
        } else {
            self.left = 144;
        }
    }
    pub fn frame(&mut self) -> Pair {
        if self.left > 0 {
            for (v, t) in self.value.iter_mut().zip(self.target) {
                *v += (t - *v) / self.left as f32;
            }
            self.left -= 1;
        }
        self.value
    }
}

pub(super) struct State {
    cursor: usize,
    end: usize,
    processor: dsp::Processor,
}
impl State {
    pub fn new((first, end): (usize, usize), table: &[Key], age: u64) -> Self {
        let cursor = first
            + table[first..end]
                .partition_point(|p| p.age <= age)
                .saturating_sub(1);
        Self {
            cursor,
            end,
            processor: dsp::Processor::default(),
        }
    }
    #[inline]
    fn read(&mut self, table: &[Key], age: u64) -> dsp::Values {
        while self.cursor + 1 < self.end && table[self.cursor + 1].age <= age {
            self.cursor += 1;
        }
        let a = &table[self.cursor];
        if self.cursor + 1 >= self.end {
            return a.values;
        }
        let b = &table[self.cursor + 1];
        let f = (age - a.age) as f32 / (b.age - a.age) as f32;
        std::array::from_fn(|i| a.values[i] + (b.values[i] - a.values[i]) * f)
    }

    #[inline]
    pub fn controls(&mut self, table: &[Key], age: u64, live: Option<Pair>) -> Option<dsp::Values> {
        let mut values = if self.cursor < self.end {
            self.read(table, age)
        } else if live.is_some() {
            dsp::UNITY
        } else {
            return None;
        };
        if let Some([p, s]) = live {
            values[0] = p;
            values[1] = s;
        }
        Some(values)
    }

    #[inline]
    pub fn apply(&mut self, controls: Option<dsp::Values>, sample: Pair) -> Pair {
        controls.map_or(sample, |values| self.processor.run(sample, values, 1.))
    }
}
