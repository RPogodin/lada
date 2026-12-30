//! Musical drawing. Time is always a score tick and pitch a fractional grid
//! step. The same operation serves the piano roll and an agent's sparse
//! sketches. Continuous gestures are approximated vertically in cents, never
//! by distance in screen pixels or seconds. Stepped gestures integrate pitch
//! over a cell, so their rhythm is independent of pointer event density.
use crate::{Result, music::*, temperament::Grid};
use schemars::JsonSchema;
use serde::Deserialize;

type Point = (u32, f64);
const LIMIT: usize = 4096;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Contour {
    pub track: u32,
    /// 2..4096 [tick,fractional step from A4] pairs, increasing ticks.
    pub points: Vec<Point>,
    /// Omit for a glide. Otherwise average each unit (ticks) and tie repeats.
    pub unit: Option<u32>,
    pub scale: Option<bool>,
    pub gate: Option<f64>,
    pub velocity: Option<u8>,
    /// Glide tolerance in cents (0..25, default 2).
    pub tolerance: Option<f64>,
}

pub struct Drawing {
    pub notes: Vec<Note>,
    pub max_error_cents: f64,
}

pub(crate) fn linear(a: Point, b: Point, t: u32) -> f64 {
    if t == b.0 {
        return b.1;
    }
    a.1 + (b.1 - a.1) * f64::from(t - a.0) / f64::from(b.0 - a.0)
}
fn note(start: u32, end: u32, step: i32, velocity: u8) -> Note {
    Note {
        id: 0,
        start,
        duration: end - start,
        step,
        velocity,
        fine: 0.,
        bend: Vec::new(),
        modulation: Default::default(),
    }
}

impl Contour {
    pub fn draw(&self, p: &Project) -> Result<Drawing> {
        let path = &self.points;
        if !(2..=LIMIT).contains(&path.len())
            || path.windows(2).any(|s| s[0].0 >= s[1].0)
            || path.last().unwrap().0 > p.length()
        {
            return Err(
                "Для линии нужно 2–4096 точек с возрастающим временем внутри проекта".into(),
            );
        }
        let edo = f64::from(p.edo);
        if path
            .iter()
            .any(|&(_, y)| !(-5. * edo..=4. * edo).contains(&y))
        {
            return Err("Линия вышла за пределы клавиатуры".into());
        }
        let velocity = self.velocity.unwrap_or(96);
        if !(1..=127).contains(&velocity) {
            return Err("Укажите силу от 1 до 127".into());
        }
        let grid = p.grid();
        // All fitting, interpolation and error bounds below use actual cents.
        let samples: Vec<_> = path
            .iter()
            .map(|&(t, y)| (t, grid.fractional_cents(y)))
            .collect();
        let path = &samples;
        let (notes, error) = if let Some(unit) = self.unit {
            let gate = self.gate.unwrap_or(1.);
            if !(1..=16 * PPQ).contains(&unit)
                || !(0.05..=1.).contains(&gate)
                || self.tolerance.is_some()
            {
                return Err("Для ступеней укажите шаг 1–15360 тиков и длину 5–100%".into());
            }
            if self.scale == Some(true) && p.scale.is_empty() {
                return Err("Сначала выберите лад или используйте все ступени".into());
            }
            quantize(path, p, velocity, unit, gate, self.scale.unwrap_or(false))?
        } else {
            let tolerance = self.tolerance.unwrap_or(2.);
            if !(0.0..=25.).contains(&tolerance) || self.scale == Some(true) || self.gate.is_some()
            {
                return Err(
                    "Для глиссандо укажите допуск 0–25 центов без шага, лада и длины".into(),
                );
            }
            let reduced = simplify(path, tolerance);
            let error = deviation(path, &reduced);
            let result = glide(&reduced, grid, velocity)?;
            (result, error)
        };
        Ok(Drawing {
            notes,
            max_error_cents: error,
        })
    }
}

// Maintain the cone of acceptable slopes from the last retained anchor.
// When the next sample falls outside it, use the previous exact sample.
// Since both curves are linear between knots, the error is bounded on the
// entire segment. This is linear even for an adversarial zigzag input.
pub(crate) fn simplify(input: &[Point], tolerance: f64) -> Vec<Point> {
    let mut anchor = input[0];
    let mut out = vec![anchor];
    let mut lo = f64::NEG_INFINITY;
    let mut hi = f64::INFINITY;
    for i in 1..input.len() {
        let (tick, y) = input[i];
        let slope = (y - anchor.1) / f64::from(tick - anchor.0);
        if slope < lo || slope > hi {
            anchor = input[i - 1];
            out.push(anchor);
            lo = f64::NEG_INFINITY;
            hi = f64::INFINITY;
        }
        let dt = f64::from(tick - anchor.0);
        lo = lo.max((y - anchor.1 - tolerance) / dt);
        hi = hi.min((y - anchor.1 + tolerance) / dt);
    }
    out.push(*input.last().unwrap());
    out
}
fn deviation(input: &[Point], line: &[Point]) -> f64 {
    let mut j = 1;
    let mut max = 0f64;
    for &(t, y) in input {
        while t > line[j].0 {
            j += 1;
        }
        max = max.max((linear(line[j - 1], line[j], t) - y).abs());
    }
    max
}
fn center(low: f64, high: f64, grid: Grid) -> Option<(i32, i32)> {
    let mut lo = grid.nearest(high - 1200.);
    let mut hi = grid.nearest(low + 1200.);
    if grid.cents(lo) < high - 1200. - 1e-8 {
        lo += 1;
    }
    if grid.cents(hi) > low + 1200. + 1e-8 {
        hi -= 1;
    }
    (lo <= hi).then_some((lo, hi))
}
pub(crate) fn glide(line: &[Point], grid: Grid, velocity: u8) -> Result<Vec<Note>> {
    let mut expanded = vec![line[0]];
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let span = (a.1 - b.1).abs();
        if span > 1200. && center(a.1.min(b.1), a.1.max(b.1), grid).is_none() {
            // The interval needs two or more pitch-bend ranges. Add exact
            // integer-tick knots on the original straight segment.
            let stride = ((f64::from(b.0 - a.0) * 1200. / span).floor() as u32).max(1);
            let mut t = a.0 + stride;
            while t < b.0 {
                expanded.push((t, linear(a, b, t)));
                t += stride;
            }
        }
        expanded.push(b);
    }
    let mut start = 0;
    let mut notes = Vec::new();
    while start + 1 < expanded.len() {
        let (at, first) = expanded[start];
        let mut low = first;
        let mut high = first;
        let mut end = start;
        // Two explicit endpoints and up to 64 internal knots per note.
        while end + 1 < expanded.len() && end - start <= BEND_POINTS {
            let y = expanded[end + 1].1;
            let (a, b) = (low.min(y), high.max(y));
            if center(a, b, grid).is_none() {
                break;
            }
            (low, high) = (a, b);
            end += 1;
        }
        if end == start {
            return Err(
                "Скачок за один тик превышает диапазон изгиба. Выберите режим ступеней".into(),
            );
        }
        if notes.len() >= LIMIT {
            return Err("Более 4096 нот в одной линии".into());
        }
        let (lo, hi) = center(low, high, grid).unwrap();
        let base = grid.nearest(first).clamp(lo, hi);
        let mut item = note(at, expanded[end].0, base, velocity);
        let fine = first - grid.cents(base);
        if fine.abs() <= 100. && high - first <= 1200. && first - low <= 1200. {
            item.fine = fine;
        }
        if high > low || item.fine != fine {
            item.bend = expanded[start..=end]
                .iter()
                .map(|&(tick, y)| Bend {
                    at: f64::from(tick - at) / f64::from(item.duration),
                    cents: (y - grid.cents(base) - item.fine).clamp(-1200., 1200.),
                })
                .collect();
        }
        notes.push(item);
        start = end;
    }
    Ok(notes)
}

fn quantize(
    path: &[Point],
    p: &Project,
    velocity: u8,
    unit: u32,
    gate: f64,
    scale: bool,
) -> Result<(Vec<Note>, f64)> {
    let mut at = path[0].0;
    let last = path.last().unwrap().0;
    if (last - at).div_ceil(unit) > LIMIT as u32 {
        return Err("Более 4096 ячеек. Увеличьте шаг".into());
    }
    let keys: Vec<i32> = (-5 * p.edo..=4 * p.edo)
        .filter(|s| {
            !scale
                || p.scale
                    .binary_search(&(*s - p.tonic).rem_euclid(p.edo))
                    .is_ok()
        })
        .collect();
    let mut out = Vec::<Note>::new();
    let mut next = 1;
    let mut worst = 0f64;
    while at < last {
        let stop = (at + unit).min(last);
        let mut t = at;
        let mut area = 0.;
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        while t < stop {
            let right = stop.min(path[next].0);
            let a = linear(path[next - 1], path[next], t);
            let b = linear(path[next - 1], path[next], right);
            area += f64::from(right - t) * (a + b) * 0.5;
            low = low.min(a).min(b);
            high = high.max(a).max(b);
            t = right;
            if right == path[next].0 {
                next += 1;
            }
        }
        let y = area / f64::from(stop - at);
        let j = keys.partition_point(|&k| p.cents(k) < y);
        let l = keys[j.saturating_sub(1)];
        let r = keys[j.min(keys.len() - 1)];
        // A midpoint always chooses the upper key, even after integrating thousands of tiny segments.
        let step = if y - p.cents(l) + 1e-8 < p.cents(r) - y {
            l
        } else {
            r
        };
        worst = worst
            .max((low - p.cents(step)).abs())
            .max((high - p.cents(step)).abs());
        if let Some(n) = out.last_mut()
            && n.step == step
        {
            n.duration += stop - at;
        } else {
            out.push(note(at, stop, step, velocity));
        }
        at = stop;
    }
    for n in &mut out {
        n.duration = ((f64::from(n.duration) * gate).round() as u32).max(1);
    }
    Ok((out, worst))
}

#[cfg(test)]
mod tests;
