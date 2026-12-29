//! Locate passages affected by re-quantization, using exactly the base-pitch
//! mapping of the editor. This is a geometric cue for listening, not a model
//! of perceptual salience. Keep accents and long tones in the calculation.
use crate::{
    Result,
    music::{Note, PPQ, Project, Track},
    tuning,
};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Move {
    pub id: u32,
    pub track: u32,
    pub at: u32,
    pub step: i32,
    pub new_step: i32,
    pub shift_cents: f64,
}
#[derive(Debug, Serialize)]
pub struct Passage {
    pub from: u32,
    pub to: u32,
    pub bar: u32,
    pub last_bar: u32,
    pub seconds: f64,
    pub moved: usize,
    pub weighted_rms_cents: f64,
    pub examples: Vec<Move>,
}
#[derive(Debug, Serialize)]
pub struct Overview {
    pub from_edo: i32,
    pub to_edo: i32,
    pub notes: usize,
    pub moved: usize,
    pub at_least_25c: usize,
    pub max_cents: f64,
    pub weighted_rms_cents: f64,
    pub passages: Vec<Passage>,
}
fn rounded(x: f64) -> f64 {
    (x * 1000.).round() / 1000.
}
pub fn shift(source: impl Into<crate::temperament::Grid>, target: i32, n: &Note) -> (i32, f64) {
    let grid = source.into();
    if grid == target.into() {
        return (n.step, 0.);
    }
    let written = grid.cents(n.step) + n.fine;
    let step = tuning::snap(written, target);
    (step, tuning::cents(target, step) - written)
}

#[derive(Default)]
struct Weight {
    amount: f64,
    error: f64,
    moved: usize,
}
impl Weight {
    fn add(&mut self, seconds: f64, velocity: u8, cents: f64) -> f64 {
        let w = seconds * (f64::from(velocity) / 127.).powi(2);
        let contribution = w * cents * cents;
        self.amount += w;
        self.error += contribution;
        self.moved += usize::from(cents.abs() >= 1.);
        contribution
    }
    fn rms(&self) -> f64 {
        if self.amount > 0. {
            rounded((self.error / self.amount).sqrt())
        } else {
            0.
        }
    }
}
#[derive(Default)]
struct Window {
    weight: Weight,
    examples: Vec<(f64, Move)>,
}

pub fn compare<'a>(
    p: &Project,
    notes: impl IntoIterator<Item = (&'a Track, &'a Note)>,
    from: u32,
    to: u32,
    target: i32,
) -> Result<Overview> {
    tuning::check(target, p.reference_hz)?;
    if from >= to || to > p.length() {
        return Err("Проверьте границы сравнения".into());
    }
    let mut total = Weight::default();
    let mut at_least_25c = 0;
    let mut max = 0f64;
    let mut count = 0;
    let clock = p.clock();
    let seconds = |x: u32, y: u32| clock.seconds_at(y as f64) - clock.seconds_at(x as f64);
    let measure = PPQ * p.beats_per_bar;
    let start_bar = from / measure;
    let end_bar = (to - 1) / measure;
    let last_start = end_bar.saturating_sub(1).max(start_bar);
    let mut windows = (start_bar..=last_start)
        .map(|_| Window::default())
        .collect::<Vec<_>>();
    for (t, n) in notes {
        let start = from.max(n.start);
        let end = to.min(n.end());
        if start >= end {
            continue;
        }
        let (step, cents) = shift(p.grid(), target, n);
        total.add(seconds(start, end), n.velocity, cents);
        max = max.max(cents.abs());
        count += 1;
        at_least_25c += usize::from(cents.abs() + 1e-10 >= 25.);
        // Only visit windows overlapping the sounding note, including ties
        // across the left edge. Each window is clipped to the requested range.
        let first = (start / measure).saturating_sub(1).max(start_bar);
        let last = ((end - 1) / measure).min(last_start);
        for b in first..=last {
            let w = &mut windows[(b - start_bar) as usize];
            let at = start.max(b * measure);
            let stop = end.min((b + 2) * measure);
            let value = w.weight.add(seconds(at, stop), n.velocity, cents);
            if cents.abs() >= 1. && (w.examples.len() < 3 || value > w.examples[2].0) {
                w.examples.push((
                    value,
                    Move {
                        id: n.id,
                        track: t.id,
                        at,
                        step: n.step,
                        new_step: step,
                        shift_cents: rounded(cents),
                    },
                ));
                w.examples
                    .sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
                w.examples.truncate(3);
            }
        }
    }
    // A window with a single quiet passing note should not outrank a whole
    // exposed phrase. Rank by accumulated shift energy per second, *then*
    // report RMS in cents normalized by the amount of sounding material.
    let mut candidates = windows
        .into_iter()
        .enumerate()
        .filter_map(|(i, w)| {
            if w.weight.moved == 0 {
                return None;
            }
            let b = start_bar + i as u32;
            let x = from.max(b * measure);
            let y = to.min((b + 2) * measure);
            let duration = seconds(x, y);
            Some((
                w.weight.error / duration,
                Passage {
                    from: x,
                    to: y,
                    bar: b + 1,
                    last_bar: (y - 1) / measure + 1,
                    seconds: rounded(duration),
                    moved: w.weight.moved,
                    weighted_rms_cents: w.weight.rms(),
                    examples: w.examples.into_iter().map(|(_, m)| m).collect(),
                },
            ))
        })
        .collect::<Vec<_>>();
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.from.cmp(&b.1.from)));
    let mut passages = Vec::new();
    for (_, pair) in candidates {
        if passages
            .iter()
            .all(|other: &Passage| pair.from >= other.to || pair.to <= other.from)
        {
            passages.push(pair);
            if passages.len() == 3 {
                break;
            }
        }
    }
    Ok(Overview {
        from_edo: p.edo,
        to_edo: target,
        notes: count,
        moved: total.moved,
        at_least_25c,
        max_cents: rounded(max),
        weighted_rms_cents: total.rms(),
        passages,
    })
}
