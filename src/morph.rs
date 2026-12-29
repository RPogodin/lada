//! Continuous movement between a note and its nearest position in another
//! equal division. Interpolate cents, not Hz. The gesture is baked into the
//! existing fine offset and bend data. No hidden tuning state at playback.
use crate::{
    Result,
    automation::Point,
    edit,
    music::{Bend, MAX_NOTES, MAX_TRACKS, Note, Project, bend_at, fits_bend},
    tuning,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Morph {
    /// One or more affected tracks. Include only intended parts.
    pub tracks: Vec<u32>,
    /// Omit to use all notes on those tracks.
    pub ids: Option<Vec<u32>>,
    /// 2..600. Only changes the selected notes, never the project grid.
    pub target_edo: i32,
    /// Fixed reference step in project EDO. Default is project tonic.
    pub anchor: Option<i32>,
    /// 1..16 increasing ticks. value 0=original, 1=nearest target step.
    /// Linear between points. First and last values extend to the edges.
    pub points: Vec<Point>,
}

const EPS: f64 = 1e-8;

impl Morph {
    fn selection(&self, p: &Project) -> Result<HashSet<u32>> {
        tuning::check(self.target_edo, p.reference_hz)?;
        if self.tracks.is_empty()
            || self.tracks.len() > MAX_TRACKS
            || self.tracks.iter().collect::<HashSet<_>>().len() != self.tracks.len()
            || self.ids.as_ref().is_some_and(|ids| ids.len() > MAX_NOTES)
            || self
                .anchor
                .is_some_and(|s| !(-5 * p.edo..=4 * p.edo).contains(&s))
        {
            return Err("Проверьте дорожки и опорную ступень перехода".into());
        }
        if self.points.is_empty()
            || self.points.len() > 16
            || self
                .points
                .iter()
                .any(|pt| pt.tick > p.length() || !(0.0..=1.).contains(&pt.value))
            || self.points.windows(2).any(|s| s[0].tick >= s[1].tick)
        {
            return Err(
                "Нужно от 1 до 16 точек по возрастанию внутри проекта со значениями 0…1".into(),
            );
        }
        let mut available = HashSet::new();
        for &track in &self.tracks {
            available.extend(p.track(track)?.notes.iter().map(|n| n.id));
        }
        if let Some(ids) = &self.ids {
            let keep: HashSet<_> = ids.iter().copied().collect();
            if ids.len() != keep.len() || !keep.is_subset(&available) {
                return Err("Проверьте дорожки и выделенные ноты перехода".into());
            }
            available = keep;
        }
        if available.is_empty() {
            return Err("Нет нот для перехода между строями".into());
        }
        Ok(available)
    }
    fn value(&self, tick: f64) -> f64 {
        let i = self.points.partition_point(|p| p.tick as f64 <= tick);
        if i == 0 {
            return self.points[0].value;
        }
        let a = self.points[i - 1];
        if let Some(b) = self.points.get(i) {
            a.value + (b.value - a.value) * (tick - a.tick as f64) / (b.tick - a.tick) as f64
        } else {
            a.value
        }
    }
    fn offset(&self, n: &Note, grid: crate::temperament::Grid, anchor: i32) -> f64 {
        // Choose one target per note, independent of vibrato. Avoid jumping
        // between neighbors as the original bend crosses a half-step.
        let rel = grid.cents(n.step) - grid.cents(anchor) + n.fine;
        let n = (rel * self.target_edo as f64 / 1200.).round() as i32;
        tuning::cents(self.target_edo, n) - rel
    }
    fn max_weight(&self, n: &Note) -> f64 {
        self.points
            .iter()
            .filter(|p| p.tick > n.start && p.tick < n.end())
            .map(|p| p.value)
            .fold(
                self.value(n.start as f64).max(self.value(n.end() as f64)),
                f64::max,
            )
    }
    fn tune(&self, n: &mut Note, grid: crate::temperament::Grid, anchor: i32) -> Result<()> {
        let edo = grid.rows;
        let d = self.offset(n, grid, anchor);
        if d.abs() * self.max_weight(n) < EPS {
            return Ok(());
        }
        let base = grid.cents(n.step) + n.fine;
        let mut times = vec![0., 1.];
        times.extend(n.bend.iter().map(|b| b.at));
        times.extend(
            self.points
                .iter()
                .filter(|pt| pt.tick > n.start && pt.tick < n.end())
                .map(|pt| (pt.tick - n.start) as f64 / n.duration as f64),
        );
        times.sort_unstable_by(f64::total_cmp);
        times.dedup();
        let mut curve = Vec::<Bend>::with_capacity(times.len());
        let (mut min, mut max) = (f64::INFINITY, f64::NEG_INFINITY);
        for at in times {
            let cents = base
                + bend_at(&n.bend, at)
                + d * self.value(n.start as f64 + at * n.duration as f64);
            min = min.min(cents);
            max = max.max(cents);
            // Collapse only truly linear segments. Every original turn is
            // kept, even for an extremely short or densely bent note.
            while curve.len() >= 2 {
                let b = curve[curve.len() - 1];
                let a = curve[curve.len() - 2];
                let v = a.cents + (cents - a.cents) * (b.at - a.at) / (at - a.at);
                if (b.cents - v).abs() > 1e-10 {
                    break;
                }
                curve.pop();
            }
            curve.push(Bend { at, cents });
        }
        let ideal = base + d * self.value(n.start as f64);
        // Keep the original row whenever possible. A large shift in a coarse
        // target grid may require changing the base row or a constant bend.
        let safe_lo = max - 1200.;
        let safe_hi = min + 1200.;
        let fail = || {
            format!(
                "Нота #{} выходит за диапазон изгиба ±1200 ¢. Уменьшите долю перехода",
                n.id
            )
        };
        if safe_lo > safe_hi + EPS {
            return Err(fail());
        }
        let near = grid.nearest(ideal);
        let mut first = grid.nearest(safe_lo - 100. - EPS).max(-5 * edo);
        if grid.cents(first) < safe_lo - 100. - EPS {
            first += 1
        }
        let mut last = grid.nearest(safe_hi + 100. + EPS).min(4 * edo);
        if grid.cents(last) > safe_hi + 100. + EPS {
            last -= 1
        }
        if first > last {
            return Err(fail());
        }
        let step = if (first..=last).contains(&n.step)
            && (ideal - grid.cents(n.step)).abs() <= 100. + EPS
        {
            n.step
        } else {
            near.clamp(first, last)
        };
        let origin = grid.cents(step);
        let lo = (origin - 100.).max(safe_lo);
        let hi = (origin + 100.).min(safe_hi);
        if lo > hi + EPS {
            return Err(fail());
        }
        let fine = (ideal.max(lo).min(hi) - origin).clamp(-100., 100.);
        for pt in &mut curve {
            let b = pt.cents - (origin + fine);
            pt.cents = if b.abs() < 1e-10 {
                0.
            } else {
                b.clamp(-1200., 1200.)
            };
        }
        if curve.len() >= 2
            && (curve[curve.len() - 2].cents - curve[curve.len() - 1].cents).abs() < 1e-10
        {
            curve.pop();
        }
        if curve[0].cents == 0. {
            curve.remove(0);
        }
        if !fits_bend(&curve) || curve.windows(2).any(|ab| ab[1].at - ab[0].at < 1e-10) {
            return Err(format!(
                "Для ноты #{} нужна более простая кривая высоты. Переместите точки перехода или сократите изгиб.",
                n.id
            ));
        }
        n.step = step;
        n.fine = if fine.abs() < 1e-10 { 0. } else { fine };
        n.bend = curve;
        Ok(())
    }
    pub(crate) fn apply(&self, p: &mut Project) -> Result<()> {
        let selected = self.selection(p)?;
        let anchor = self.anchor.unwrap_or(p.tonic);
        let grid = p.grid();
        for t in &mut p.tracks {
            for n in &mut t.notes {
                if selected.contains(&n.id) {
                    self.tune(n, grid, anchor)?;
                }
            }
        }
        Ok(())
    }
    pub(crate) fn compare(&self, p: &Project) -> Result<Comparison> {
        let selected = self.selection(p)?;
        let anchor = self.anchor.unwrap_or(p.tonic);
        let candidate = edit::edited(p, vec![edit::Edit::Morph(self.clone())])?;
        let mut notes = p
            .tracks
            .iter()
            .flat_map(|t| t.notes.iter().map(move |n| (t.id, t.color, n)))
            .filter(|(_, _, n)| selected.contains(&n.id))
            .collect::<Vec<_>>();
        notes.sort_unstable_by_key(|(id, _, n)| (n.start, *id, n.id));
        let from = notes[0].2.start;
        let to = notes.iter().map(|v| v.2.end()).max().unwrap();
        let mut changed = 0usize;
        let mut max = 0f64;
        let mut sample = vec![];
        let mut shifts = vec![];
        for (i, &(track, color, n)) in notes.iter().enumerate() {
            let d = self.offset(n, p.grid(), anchor);
            let cents = d * self.max_weight(n);
            if cents.abs() >= EPS {
                changed += 1;
            }
            max = max.max(cents.abs());
            if i % notes.len().div_ceil(480) == 0 {
                sample.push(json!({"track":track,"color":color,"id":n.id,"start":n.start,"end":n.end(),"step":n.step,"offset":d}));
            }
            let before = p.cents(n.step) + n.fine + n.bend_at_tick(n.start);
            shifts.push((n.start, before + d * self.value(n.start as f64), before));
        }
        shifts.sort_unstable_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
        let collisions = shifts
            .windows(2)
            .filter(|s| {
                s[0].0 == s[1].0 && (s[0].1 - s[1].1).abs() < 1e-6 && (s[0].2 - s[1].2).abs() > 1e-6
            })
            .count();
        Ok(Comparison {
            candidate,
            selected,
            from,
            to,
            info: json!({"from":from,"to":to,"changed":changed,"total":notes.len(),"max_cents":max,"merged_onsets":collisions,"sample":sample}),
        })
    }
}
pub(crate) struct Comparison {
    pub candidate: Project,
    pub selected: HashSet<u32>,
    pub from: u32,
    pub to: u32,
    pub info: Value,
}
