//! A read-only pitch guide for drawing notes against the sounding parts.
//! Compare pitches in cents, without quantizing the backing to the grid.
//! Palette and inversion costs are shared with the phrase tuner.
use super::{
    Query, gcd,
    phrase::{Ratio, palette},
};
use crate::{Result, automation::Lane, music::*};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashSet};

const MAX_DISPLAY_CELLS: usize = 8192;
const MAX_AGENT_CELLS: usize = 2048;
#[derive(Clone, Copy)]
struct Voice {
    id: u32,
    pitch: f64,
    weight: f64,
}
impl Voice {
    fn at(p: &Project, t: &Track, n: &Note, tick: u32) -> Option<Self> {
        let pressure = n.modulation.at((tick - n.start) as f64 / n.duration as f64)[0];
        let weight = (n.velocity as f64 / 127.).powf(1.33)
            * t.gain as f64
            * t.automation.at(Lane::Expression, tick)
            * (1. + 0.75 * pressure / 127.);
        (weight > 0.).then_some(Self {
            id: n.id,
            pitch: p.cents(n.step) + n.fine + n.bend_at_tick(tick),
            weight,
        })
    }
}

/// Nearest inversion on the circle. An extra entry above the octave lets
/// the same search handle negative gaps and pitches just below unison.
struct Ratios(Vec<Ratio>);
impl Ratios {
    fn new(prime: u8) -> Self {
        let mut v = palette(prime);
        v.sort_unstable_by(|a, b| a.cents.total_cmp(&b.cents));
        let mut octave = v[0];
        octave.cents = 1200.;
        octave.pair = (2, 1);
        v.push(octave);
        Self(v)
    }
    fn nearest(&self, gap: f64) -> (Ratio, i32, f64) {
        let octaves = (gap / 1200.).floor();
        let delta = gap - octaves * 1200.;
        let hi = self
            .0
            .partition_point(|r| r.cents < delta)
            .clamp(1, self.0.len() - 1);
        let (a, b) = (self.0[hi - 1], self.0[hi]);
        let ratio = if delta - a.cents <= b.cents - delta {
            a
        } else {
            b
        };
        (ratio, octaves as i32, delta - ratio.cents)
    }
}
#[derive(Serialize)]
struct Cell(i32, u8, u32, i32, i32, f64, Option<u32>);

fn cell(step: i32, pitch: f64, ratios: &Ratios, voices: &[Voice], sum: f64) -> Cell {
    let mut total = 0.;
    let mut most = -1.;
    let mut main = None;
    let mut near = None;
    let mut distance = 40.;
    for v in voices {
        let gap = pitch - v.pitch;
        let (r, octaves, error) = ratios.nearest(gap);
        let proximity = 1. / (1. + (error / 12.).powi(2));
        let component = proximity * (0.6 + 0.4 * r.weight) * v.weight;
        total += component;
        if component > most {
            most = component;
            main = Some((r.pair, octaves, error, v.id));
        }
        if gap.abs() >= 3. && gap.abs() < distance {
            near = Some(v.id);
            distance = gap.abs();
        }
    }
    let ((a, b), octaves, err, id) = main.unwrap();
    let a = a << octaves.max(0);
    let b = b << (-octaves).max(0);
    let div = gcd(a, b);
    Cell(
        step,
        (100. * total / sum).round().min(100.) as u8,
        id,
        a / div,
        b / div,
        (err * 1000.).round() / 1000.,
        near,
    )
}

#[derive(Serialize)]
struct Column {
    tick: u32,
    voices: usize,
    rows: Vec<Cell>,
}

fn backing(p: &Project, q: &Query, t: &Track) -> bool {
    q.reference_step.is_none()
        && q.anchor_track
            .map_or(q.track != Some(t.id), |id| t.id == id)
        && (q.include_muted == Some(true) || p.audible(t))
}

pub fn read(p: &Project, q: &Query, display: bool) -> Result<Value> {
    let steps = q
        .steps
        .as_deref()
        .ok_or("Передайте список ступеней steps")?;
    let prime = q.prime.unwrap_or(7);
    let to = q.to.unwrap_or_else(|| q.at.saturating_add(1));
    if q.at >= to || to > p.length() || ![3, 5, 7, 11, 13].contains(&prime) {
        return Err("Проверьте границы и выберите предел 3, 5, 7, 11 или 13".into());
    }
    let span = to - q.at;
    let unit = q.unit.unwrap_or(span);
    if unit == 0
        || q.anchor.is_some()
        || q.targets.is_some()
        || q.max_cents.is_some()
        || q.strength.is_some()
    {
        return Err(
            "Для карты нужен положительный шаг времени. Не совмещайте её с правками строя".into(),
        );
    }
    if display && q.draft_id.is_some() {
        return Err("Карта редактора показывает открытую партитуру".into());
    }
    let max_steps = if display { 512 } else { 192 };
    if steps.is_empty()
        || steps.len() > max_steps
        || steps.iter().any(|s| !(-5 * p.edo..=4 * p.edo).contains(s))
        || steps.iter().collect::<HashSet<_>>().len() != steps.len()
    {
        return Err(format!(
            "Укажите 1–{max_steps} различных ступеней в диапазоне проекта"
        ));
    }
    let limit = if display {
        (MAX_DISPLAY_CELLS / steps.len()).min(176)
    } else {
        (MAX_AGENT_CELLS / steps.len()).min(128)
    };
    if !display && span.div_ceil(unit) as usize > limit {
        return Err(format!(
            "Для этих ступеней доступно до {limit} позиций. Увеличьте unit или сократите диапазон"
        ));
    }
    for id in [q.track, q.anchor_track].into_iter().flatten() {
        p.track(id)?;
    }
    if let Some(step) = q.reference_step
        && (q.anchor_track.is_some() || !(-5 * p.edo..=4 * p.edo).contains(&step))
    {
        return Err("Для постоянной опоры укажите ступень проекта без anchor_track".into());
    }
    let mut events = vec![];
    let mut edges = BTreeSet::from([q.at]);
    for t in &p.tracks {
        if !backing(p, q, t) {
            continue;
        }
        for n in &t.notes {
            if n.start < to && n.end() > q.at {
                events.push((t, n));
                if display && edges.len() <= limit {
                    if n.start > q.at {
                        edges.insert(n.start);
                    }
                    if n.end() < to {
                        edges.insert(n.end());
                    }
                }
            }
        }
    }
    // Preserve all visible chord boundaries when possible. On a very dense
    // overview fall back to uniformly spaced snapshots, marked as sampled.
    let sampled = edges.len() > limit;
    if sampled {
        edges = BTreeSet::from([q.at]);
    }
    let mut stride = unit.min(span);
    while span.div_ceil(stride) as usize > limit {
        stride *= 2;
    }
    let ticks = loop {
        let mut ticks = edges.clone();
        let start = if display {
            q.at.div_ceil(stride) * stride
        } else {
            q.at
        };
        ticks.extend((start..to).step_by(stride as usize));
        if ticks.len() <= limit {
            break ticks;
        }
        if stride >= span {
            break edges;
        }
        stride = (stride * 2).min(span);
    };
    let ratios = Ratios::new(prime);
    events.sort_unstable_by_key(|(_, n)| (n.start, n.id));
    let mut active: Vec<(&Track, &Note)> = Vec::new();
    let mut next = 0;
    let mut columns = Vec::with_capacity(ticks.len());
    for tick in ticks {
        active.retain(|(_, n)| n.end() > tick);
        while next < events.len() && events[next].1.start <= tick {
            if events[next].1.end() > tick {
                active.push(events[next]);
            }
            next += 1;
        }
        let mut voices: Vec<_> = active
            .iter()
            .filter_map(|(t, n)| Voice::at(p, t, n, tick))
            .collect();
        if let Some(step) = q.reference_step {
            voices.push(Voice {
                id: 0,
                weight: 1.,
                pitch: p.cents(step),
            });
        }
        let mut rows = vec![];
        if !voices.is_empty() {
            let sum = voices.iter().map(|v| v.weight).sum();
            rows = steps
                .iter()
                .map(|&s| cell(s, p.cents(s), &ratios, &voices, sum))
                .collect();
            if !display {
                rows.sort_unstable_by_key(|c| (std::cmp::Reverse(c.1), c.0));
            }
        }
        columns.push(Column {
            tick,
            voices: voices.len(),
            rows,
        });
    }
    let mut data = json!({"revision":q.revision,"committed":false,"edo":p.edo,"prime":prime,"to":to,
        "sampled":sampled,"unit":stride,"columns":columns,
        "row_columns":["step","fit","note","numerator","denominator","error_cents","near_id"]});
    if let Some(id) = &q.draft_id {
        data["draft_id"] = json!(id);
    }
    if !display {
        data["interpretation"] = json!(
            "Grid step vs sounding pitches at the column tick, with bends. fit 0..100 weights closeness to simple ratios by gain and velocity. Ratio and signed error refer to the strongest match. near_id marks a gap of 3..<40 cents. Note 0 means reference_step. A geometric guide only."
        );
    }
    Ok(data)
}

/// Hold exactly the chosen context and sound one extra degree. The
/// candidate is never added to the user's project or undo history.
pub(crate) fn audition(p: &Project, q: &Query) -> Result<Project> {
    let id = q.track.ok_or("Выберите дорожку для прослушивания")?;
    let Some([step]) = q.steps.as_deref() else {
        return Err("Для пробы выберите одну ступень".into());
    };
    read(p, q, true)?;
    let mut out = p.clone();
    for t in &mut out.tracks {
        if !backing(p, q, t) {
            t.notes.clear();
        }
    }
    let duration = 2 * PPQ;
    super::freeze(&mut out, q.at, true, duration);
    for (step, velocity) in [(Some(*step), 100), (q.reference_step, 82)] {
        let Some(step) = step else { continue };
        let note_id = out.next_note;
        out.next_note = note_id.checked_add(1).ok_or("Нет свободного номера ноты")?;
        let t = out.track_mut(id)?;
        if t.notes.is_empty() && t.gain == 0. {
            t.gain = 0.8;
        }
        t.notes.push(Note {
            id: note_id,
            step,
            start: 0,
            duration,
            velocity,
            fine: 0.,
            bend: vec![],
            modulation: Default::default(),
        });
    }
    out.sort();
    out.validate()?;
    Ok(out)
}

#[cfg(test)]
mod tests;
