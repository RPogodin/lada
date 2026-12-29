//! Melodic variations for a line of attacks. The search keeps the original
//! rhythm, articulation, bend and fine tuning. Its output is a repeatable edit
//! recipe, with separate states for unchanged and changed paths.
use crate::{Result, edit, music::*};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
pub mod repeats;

const LIMIT: usize = 128;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    #[default]
    Echo,
    Color,
    Answer,
}
impl Style {
    fn number(self) -> usize {
        self as usize
    }
    fn name(self) -> &'static str {
        ["Близкий", "Оттенок", "Ответ"][self.number()]
    }
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub revision: u64,
    pub draft_id: Option<String>,
    pub motif: Plan,
    pub find: Option<repeats::Find>,
}
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub track: u32,
    /// 2..128 IDs, one note per onset. Omit for the entire track.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<u32>>,
    /// Note IDs which must keep their pitches, even outside the scale.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pin: Vec<u32>,
    /// 1..100 controls distance from source, default 55.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<u8>,
    #[serde(default)]
    pub seed: u32,
    #[serde(default)]
    pub in_scale: bool,
    /// Omit to replace pitches in place. Otherwise copy to this free tick,
    /// extending the score by whole bars if needed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<u32>,
    /// Compare all three by default. In a vary edit the default is echo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<Style>,
}
struct Line {
    notes: Vec<Note>,
    pinned: HashSet<u32>,
    from: u32,
    to: u32,
    bars: u32,
    // At most the six lowest sounding notes of the accompaniment at each attack.
    backing: Vec<Vec<f64>>,
}
fn cents(p: &Project, n: &Note, tick: u32) -> f64 {
    p.cents(n.step) + n.fine + n.bend_at_tick(tick)
}
fn allowed(p: &Project, step: i32) -> bool {
    p.scale.is_empty()
        || p.scale
            .binary_search(&(step - p.tonic).rem_euclid(p.edo))
            .is_ok()
}
fn deviation(x: f64) -> f64 {
    (x - (x / 100.).round() * 100.).abs()
}
fn seed01(seed: u32, i: usize) -> f64 {
    // Stable across sessions, unrelated to note IDs or earlier edits.
    let mut x = seed.wrapping_add((i as u32 + 1).wrapping_mul(0x9e3779b9));
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
    (x ^ (x >> 16)) as f64 / u32::MAX as f64
}
impl Plan {
    fn resolve(&self, p: &Project) -> Result<Line> {
        let track = p.track(self.track)?;
        if self.amount.is_some_and(|a| !(1..=100).contains(&a)) {
            return Err("Установите силу вариации от 1 до 100".into());
        }
        let count = self.ids.as_ref().map_or(track.notes.len(), Vec::len);
        if !(2..=LIMIT).contains(&count) {
            return Err(format!("Выберите от 2 до {LIMIT} нот одной мелодии"));
        }
        let ids = self
            .ids
            .as_ref()
            .map(|v| edit::ids_checked(track, v))
            .transpose()?;
        let mut notes: Vec<_> = track
            .notes
            .iter()
            .filter(|n| ids.as_ref().is_none_or(|s| s.contains(&n.id)))
            .cloned()
            .collect();
        notes.sort_unstable_by_key(|n| n.start);
        if notes.windows(2).any(|w| w[0].start == w[1].start) {
            return Err("В мотиве есть аккорд. Выберите по одной ноте на каждое начало".into());
        }
        let pinned: HashSet<_> = self.pin.iter().copied().collect();
        if self.pin.len() != pinned.len()
            || notes.iter().filter(|n| pinned.contains(&n.id)).count() != pinned.len()
        {
            return Err("Для закрепления выберите ноты этого мотива без повторов".into());
        }
        if pinned.len() == count {
            return Err("Оставьте хотя бы одну ноту для изменения".into());
        }
        let origin = notes[0].start;
        let from = self.at.unwrap_or(origin);
        let duration = notes.iter().map(Note::end).max().unwrap() - origin;
        let to = from
            .checked_add(duration)
            .ok_or("Недопустимое положение фразы")?;
        let bars = p.bars.max(to.div_ceil(PPQ * p.beats_per_bar));
        if bars > MAX_BARS {
            return Err(format!("Вариант выходит за {MAX_BARS} тактов"));
        }
        if self.at.is_some() {
            if track.notes.iter().any(|n| n.start < to && n.end() > from) {
                return Err(
                    "Место для ответа уже занято. Выберите другой такт или замену на месте".into(),
                );
            }
            if p.count() + notes.len() > MAX_NOTES {
                return Err("В проекте нет места для новых нот".into());
            }
        }
        let mut backing = vec![Vec::<f64>::new(); count];
        for other in p
            .tracks
            .iter()
            .filter(|t| t.id != self.track && p.audible(t))
        {
            for n in other
                .notes
                .iter()
                .filter(|n| n.start < to && n.end() > from)
            {
                let onset = |k: &Note| from + (k.start - origin);
                let first = notes.partition_point(|k| onset(k) < n.start);
                for (i, k) in notes.iter().enumerate().skip(first) {
                    let tick = onset(k);
                    if tick >= n.end() {
                        break;
                    }
                    let row = &mut backing[i];
                    let pitch = cents(p, n, tick);
                    let index = row.partition_point(|b| *b < pitch);
                    if index < 6 {
                        row.insert(index, pitch);
                        row.truncate(6);
                    }
                }
            }
        }
        Ok(Line {
            notes,
            pinned,
            from,
            to,
            bars,
            backing,
        })
    }
}
#[derive(Clone, Copy, Debug)]
struct Pitch {
    step: i32,
    cents: f64,
    cost: f64,
}

fn backing_cost(x: f64, others: &[f64]) -> f64 {
    if others.is_empty() {
        return 0.;
    }
    // Soft preferences only. Passing tones and small deliberate beats remain possible.
    let mut cost = 0.;
    for (i, &other) in others.iter().enumerate() {
        let distance = (x - other).abs();
        let d = distance.rem_euclid(1200.);
        let error = [
            0., 266.87, 315.64, 347.41, 386.31, 435.08, 498.04, 551.32, 648.68, 701.96, 764.92,
            813.69, 852.59, 884.36, 933.13, 968.83, 1017.60, 1200.,
        ]
        .iter()
        .map(|v| (d - v).abs())
        .fold(f64::INFINITY, f64::min);
        let collision = if (12.0..70.).contains(&distance) {
            1.2
        } else {
            0.
        };
        cost += (collision + (error / 48.).min(1.5)) * if i == 0 { 1. } else { 0.45 };
    }
    cost / (1. + 0.45 * (others.len() - 1) as f64)
}
struct Search<'a> {
    p: &'a Project,
    line: &'a Line,
    plan: &'a Plan,
    style: Style,
    step: f64,
    spread: f64,
    amount: f64,
    center: f64,
    sign: f64,
}
impl<'a> Search<'a> {
    fn new(p: &'a Project, line: &'a Line, plan: &'a Plan, style: Style) -> Self {
        let amount = plan.amount.unwrap_or(55) as f64 / 100.;
        let step = 1200. / p.edo as f64;
        let center =
            line.notes.iter().map(|n| cents(p, n, n.start)).sum::<f64>() / line.notes.len() as f64;
        let sign = if seed01(plan.seed, 0) < 0.5 { -1. } else { 1. };
        let spread = (amount * [184., 286., 660.][style.number()]).max(step);
        Self {
            p,
            line,
            plan,
            style,
            step,
            spread,
            amount,
            center,
            sign,
        }
    }
    fn target(&self, i: usize, base: f64) -> (f64, f64) {
        let t = i as f64 / (self.line.notes.len() - 1) as f64;
        let random = seed01(self.plan.seed, i + 2) * 2. - 1.;
        let swell = (std::f64::consts::PI * t).sin();
        let seed = seed01(self.plan.seed, 1);
        let edge = if i == 0 || i + 1 == self.line.notes.len() {
            1.
        } else {
            0.
        };
        let (change, weight) = match self.style {
            Style::Echo => {
                let turn = 0.36 + 0.38 * seed;
                let local = (1. - (t - turn).abs() * 3.5).max(0.);
                (self.sign * local * 0.92 + random * 0.18, 1.15 + 1.3 * edge)
            }
            Style::Color => {
                let contour = (t * std::f64::consts::TAU + seed * 3.).sin();
                (
                    self.sign * contour * 0.5 + random * 0.28,
                    0.84 + 0.32 * edge,
                )
            }
            Style::Answer => {
                let inversion = ((self.center - base) * 1.6 / self.spread).clamp(-1., 1.);
                let shape = self.sign * (0.62 * swell + 0.32 - 0.86 * t);
                (inversion * 0.72 + shape * 0.59 + random * 0.13, 1.04)
            }
        };
        (base + change * self.spread, weight)
    }
    fn candidates(&self, i: usize) -> Vec<Pitch> {
        let n = &self.line.notes[i];
        let base = cents(self.p, n, n.start);
        if self.line.pinned.contains(&n.id) {
            return vec![Pitch {
                step: n.step,
                cents: base,
                cost: 0.,
            }];
        }
        let (goal, weight) = self.target(i, base);
        let edo = self.p.edo;
        let band = (self.spread / self.step).round().max(1.) as i32;
        let lower = -edo * 5;
        let upper = edo * 4;
        let permitted = |s: &i32| !self.plan.in_scale || allowed(self.p, *s);
        let mut options: Vec<_> = ((n.step - band).max(lower)..=(n.step + band).min(upper))
            .filter(permitted)
            .collect();
        // Sparse scales may have no step in a small search window. Keep
        // access to the nearest member either side on the same octave span.
        if self.plan.in_scale && !self.p.scale.is_empty() {
            for dir in [-1, 1] {
                if options.iter().any(|&s| (s - n.step) * dir > 0) {
                    continue;
                }
                if let Some(s) = (1..=edo)
                    .map(|d| n.step + d * dir)
                    .filter(|s| (lower..=upper).contains(s))
                    .find(permitted)
                {
                    options.push(s);
                }
            }
        }
        let original = cents(self.p, &self.line.notes[0], self.line.notes[0].start);
        let influence = [0.35, 0.6, 0.75][self.style.number()];
        let norm = self.spread.max(self.step * 1.1);
        let mut choices = Vec::new();
        for step in options {
            let pitch = base + (self.p.cents(step) - self.p.cents(n.step));
            let offset = (pitch - base) / norm;
            let mut cost = weight * ((pitch - goal) / norm).powi(2) * 2.6 + offset.abs() * 0.16;
            if step != n.step {
                cost += (1. - self.amount) * [0.54, 0.26, 0.18][self.style.number()];
            }
            cost += influence * backing_cost(pitch, &self.line.backing[i]);
            if self.style == Style::Color && i > 0 {
                cost -= self.amount * 1.22 * deviation(pitch - original) / 50.;
            }
            if self.style == Style::Answer && i + 1 == self.line.notes.len() {
                let tonic = (pitch - self.p.cents(self.p.tonic)).rem_euclid(1200.);
                let close = tonic.min(1200. - tonic).min((tonic - 701.955).abs() + 35.);
                cost += (close / 175.).min(1.4) * 0.72;
            }
            choices.push(Pitch {
                step,
                cents: pitch,
                cost,
            });
        }
        // Keep transitions bounded even in 600 EDO. Retain the source and
        // evenly distributed alternatives in addition to the local optima.
        if choices.len() > 32 {
            let mut pool = choices.clone();
            pool.sort_by(|a, b| a.cost.total_cmp(&b.cost));
            pool.truncate(19);
            for k in 0..12 {
                pool.push(choices[k * (choices.len() - 1) / 11]);
            }
            if let Some(s) = choices.iter().find(|c| c.step == n.step) {
                pool.push(*s)
            }
            pool.sort_unstable_by_key(|c| c.step);
            pool.dedup_by_key(|c| c.step);
            choices = pool;
        }
        choices
    }
    fn transition(&self, source: f64, delta: f64) -> f64 {
        let expected = if self.style == Style::Answer {
            -source * (0.50 + self.amount * 0.50)
        } else {
            source
        };
        let mismatch = ((delta - expected) / (self.spread + 85.)).abs().min(4.);
        let mut cost = mismatch * [0.84, 0.48, 1.12][self.style.number()];
        let leaps = (delta.abs() - source.abs().max(520.)).max(0.) / 320.;
        cost += leaps * leaps;
        if source.abs() > 32. && delta.abs() < 12. {
            cost += 0.7
        }
        if source.abs() < 12. && delta.abs() > 32. {
            cost += 0.38
        }
        if source * delta < 0. && self.style == Style::Echo {
            cost += 0.56
        }
        if self.style == Style::Color {
            cost -= self.amount * 0.68 * deviation(delta) / 50.;
        }
        cost
    }
    fn solve(&self) -> Option<Vec<i32>> {
        let notes = &self.line.notes;
        let rows: Vec<_> = (0..notes.len()).map(|i| self.candidates(i)).collect();
        if rows.iter().any(Vec::is_empty) {
            return None;
        }
        // An identity solution can be cheap in a very sparse EDO. Keep the
        // best changed path separately, without forcing a particular note.
        let mut history = Vec::new();
        let mut costs: Vec<[f64; 2]> = rows[0]
            .iter()
            .map(|pitch| {
                let mut c = [f64::INFINITY; 2];
                c[usize::from(pitch.step != notes[0].step)] = pitch.cost;
                c
            })
            .collect();
        for i in 1..notes.len() {
            let before = cents(self.p, &notes[i - 1], notes[i - 1].start);
            let source = cents(self.p, &notes[i], notes[i].start) - before;
            let mut best = vec![[f64::INFINITY; 2]; rows[i].len()];
            let mut back = vec![[(0usize, 0usize); 2]; rows[i].len()];
            for (j, pitch) in rows[i].iter().enumerate() {
                let change = usize::from(pitch.step != notes[i].step);
                for (k, prev) in rows[i - 1].iter().enumerate() {
                    let increment = pitch.cost + self.transition(source, pitch.cents - prev.cents);
                    for (state, &previous) in costs[k].iter().enumerate() {
                        let next = state | change;
                        let total = previous + increment;
                        if total < best[j][next] {
                            best[j][next] = total;
                            back[j][next] = (k, state);
                        }
                    }
                }
            }
            costs = best;
            history.push(back);
        }
        let (mut index, _) = costs
            .iter()
            .enumerate()
            .filter(|(_, cost)| cost[1].is_finite())
            .min_by(|a, b| a.1[1].total_cmp(&b.1[1]))?;
        let mut result = vec![0; notes.len()];
        let mut state = 1;
        for i in (0..notes.len()).rev() {
            result[i] = rows[i][index].step;
            if i > 0 {
                (index, state) = history[i - 1][index][state]
            }
        }
        Some(result)
    }
}
const NO_VARIANT: &str =
    "Нет другой последовательности. Снимите закрепление или откройте все ступени";
impl Plan {
    fn write(&self, p: &mut Project, line: &Line, steps: &[i32]) -> Result<()> {
        if self.at.is_some() {
            let end = p.length();
            p.bars = line.bars;
            if p.loop_end == end {
                p.loop_end = p.length()
            }
            let mut items = line.notes.clone();
            for (n, &step) in items.iter_mut().zip(steps) {
                n.id = p.fresh_id()?;
                n.start = line.from + (n.start - line.notes[0].start);
                n.step = step;
            }
            p.track_mut(self.track)?.notes.extend(items);
        } else {
            let by_id: HashMap<_, _> = line
                .notes
                .iter()
                .zip(steps)
                .map(|(n, &s)| (n.id, s))
                .collect();
            for n in &mut p.track_mut(self.track)?.notes {
                if let Some(&step) = by_id.get(&n.id) {
                    n.step = step
                }
            }
        }
        Ok(())
    }
    pub(crate) fn apply(&self, p: &mut Project) -> Result<()> {
        let line = self.resolve(p)?;
        let steps = Search::new(p, &line, self, self.style.unwrap_or_default())
            .solve()
            .ok_or(NO_VARIANT)?;
        self.write(p, &line, &steps)
    }
    pub fn compare(&self, p: &Project) -> Result<Value> {
        let line = self.resolve(p)?;
        let start = line.notes[0].start;
        let mut seen = HashSet::new();
        let mut variants = Vec::new();
        for style in [Style::Echo, Style::Color, Style::Answer] {
            if self.style.is_some_and(|s| s != style) {
                continue;
            }
            let Some(steps) = Search::new(p, &line, self, style).solve() else {
                continue;
            };
            if !seen.insert(steps.clone()) {
                continue;
            }
            let mut candidate = p.clone();
            self.write(&mut candidate, &line, &steps)?;
            candidate.validate()?;
            let mut recipe = serde_json::to_value(self).map_err(|e| e.to_string())?;
            recipe["op"] = json!("vary");
            recipe["style"] = json!(style);
            let mut changed = 0;
            let mut max_move = 0;
            let mut outside = 0;
            let mut pivots = 0;
            let mut color = 0.;
            for (i, (n, &s)) in line.notes.iter().zip(&steps).enumerate() {
                if n.step != s {
                    changed += 1;
                }
                if !allowed(p, s) {
                    outside += 1;
                }
                max_move = max_move.max((s - n.step).abs());
                if i > 0 {
                    let delta = s - steps[i - 1];
                    if (n.step - line.notes[i - 1].step) * delta < 0 {
                        pivots += 1;
                    }
                    color += deviation(p.cents(delta));
                }
            }
            variants.push(json!({"style":style,"name":crate::language::label(style.name()),"steps":steps,
                "changed":changed,"max_move_steps":max_move,"outside_scale":outside,
                "reversed_moves":pivots,"mean_interval_distance_from_12edo_cents":color/(steps.len()-1) as f64,
                "edits":[recipe]}));
        }
        if variants.is_empty() {
            return Err(NO_VARIANT.into());
        }
        Ok(
            json!({"committed":false,"track":self.track,"source_from":start,"from":line.from,
            "to":line.to,"bars":line.bars,"notes":line.notes.len(),
            "steps":line.notes.iter().map(|n|n.step).collect::<Vec<_>>(),
            "ids":line.notes.iter().map(|n|n.id).collect::<Vec<_>>(),
            "with_backing":line.backing.iter().filter(|row|!row.is_empty()).count(),"variants":variants}),
        )
    }
    /// Audition the original or the variation against the *same* accompaniment
    /// at the requested destination, even when it extends the score.
    pub(crate) fn preview(
        &self,
        p: &Project,
        original: bool,
        mix: bool,
    ) -> Result<(Project, u32, u32)> {
        let line = self.resolve(p)?;
        let steps = if original {
            line.notes.iter().map(|n| n.step).collect()
        } else {
            Search::new(p, &line, self, self.style.unwrap_or_default())
                .solve()
                .ok_or(NO_VARIANT)?
        };
        let mut next = p.clone();
        self.write(&mut next, &line, &steps)?;
        let isolated: HashSet<_> = line.notes.iter().map(|n| n.id).collect();
        let solo = p.tracks.iter().any(|t| t.solo);
        let t = next.track_mut(self.track)?;
        t.mute = false;
        t.solo = solo;
        if !mix {
            t.notes.retain(|n| {
                if self.at.is_some() {
                    n.id >= p.next_note
                } else {
                    isolated.contains(&n.id)
                }
            });
        }
        next.sort();
        next.validate()?;
        Ok((next, line.from, line.to))
    }
}
