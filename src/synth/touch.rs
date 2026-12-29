//! Two independent expressive controls per note. The renderer prepares one
//! shared, contiguous table before playback. Voices carry only cursor indices
//! and the two filter memories. The neutral path is bit-identical.
use super::{Clock, Note, RATE};
pub(super) type Pair = [f32; 2];

pub(super) struct Key {
    age: u64,
    values: Pair,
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
    if m.is_empty() {
        return (first, first);
    }
    let mut keys = vec![0.];
    keys.extend(m.pressure.iter().chain(&m.slide).map(|p| p.at));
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
        let [p, s] = m.at(phase);
        let key = Key {
            age,
            values: normal(p, s),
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
    low: Pair,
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
            low: [0.; 2],
        }
    }
    #[inline]
    fn read(&mut self, table: &[Key], age: u64) -> Pair {
        while self.cursor + 1 < self.end && table[self.cursor + 1].age <= age {
            self.cursor += 1;
        }
        let a = &table[self.cursor];
        if self.cursor + 1 >= self.end {
            return a.values;
        }
        let b = &table[self.cursor + 1];
        let f = (age - a.age) as f32 / (b.age - a.age) as f32;
        [
            a.values[0] + (b.values[0] - a.values[0]) * f,
            a.values[1] + (b.values[1] - a.values[1]) * f,
        ]
    }

    #[inline]
    pub fn apply(&mut self, table: &[Key], age: u64, live: Option<Pair>, mut sample: Pair) -> Pair {
        let [pressure, slide] = match live {
            Some(t) => t,
            None if self.cursor < self.end => self.read(table, age),
            None => return sample,
        };
        // Pressure lifts the amplitude by up to 75%. A complementary
        // low-pass/high-pass pair changes color on synth and sampled voices.
        let tilt = if slide < 0. { slide } else { slide * 1.6 };
        for (x, lp) in sample.iter_mut().zip(&mut self.low) {
            *lp += 0.15 * (*x - *lp);
            *x = (*x + (*x - *lp) * tilt) * (1. + 0.75 * pressure);
        }
        sample
    }
}
