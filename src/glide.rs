//! Score-native portamento. Each bridge arrives at the next note's real
//! onset pitch, including fine tuning and a possible nonzero bend at t=0.
//! All interpolation is in musical ticks, just like handwritten curves.
use crate::{
    Result, edit,
    modulation::{self, Control, Modulation},
    music::*,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub track: u32,
    pub ids: Option<Vec<u32>>,
    pub ticks: Option<u32>,
    pub gap: Option<u32>,
    pub tie: Option<bool>,
    pub linear: Option<bool>,
}

#[derive(Default, Serialize, Debug)]
pub(crate) struct Report {
    pub from: u32,
    pub to: u32,
    pub input: usize,
    pub ids: Vec<u32>,
    pub joined: usize,
    pub rearticulated: usize,
    pub separate: usize,
    pub limited: usize,
    pub recentred: usize,
    pub ramps: Vec<(u32, u32, bool)>,
}
struct Bridge<'a> {
    left: &'a Note,
    right: &'a Note,
    start: u32,
    tie: bool,
    linear: bool,
}

// Reject, rather than flatten, a pair of distinguishable points that
// cannot both be encoded. Exactly collinear knots are safe to remove.
fn add(out: &mut Vec<Bend>, at: f64, cents: f64) -> Option<()> {
    let point = Bend {
        at: at.clamp(0., 1.),
        cents,
    };
    if let Some(last) = out.last()
        && point.at - last.at < 1e-10
    {
        if (point.cents - last.cents).abs() > 1e-7 {
            return None;
        }
        if point.at == 1. {
            *out.last_mut()? = point;
        }
        return Some(());
    }
    while out.len() >= 2 {
        let a = out[out.len() - 2];
        let b = out[out.len() - 1];
        let expected = a.cents + (point.cents - a.cents) * (b.at - a.at) / (point.at - a.at);
        if (expected - b.cents).abs() > 1e-9 {
            break;
        }
        out.pop();
    }
    out.push(point);
    Some(())
}
fn compact(line: &mut Vec<Bend>) {
    if line.len() >= 2 && (line[line.len() - 1].cents - line[line.len() - 2].cents).abs() < 1e-9 {
        line.pop();
    }
    if line
        .first()
        .is_some_and(|b| b.at == 0. && b.cents.abs() < 1e-9)
    {
        line.remove(0);
    }
}
fn base(n: &Note, grid: crate::temperament::Grid) -> f64 {
    grid.cents(n.step) + n.fine
}

impl Bridge<'_> {
    fn end(&self) -> u32 {
        if self.tie {
            self.right.end()
        } else {
            self.right.start
        }
    }
    fn duration(&self) -> u32 {
        self.end() - self.left.start
    }
    fn line(&self, a: &[Bend], b: &[Bend], from: f64, to: f64, smooth: bool) -> Option<Vec<Bend>> {
        let mut out = Vec::with_capacity(a.len() + b.len() + 6);
        let width = self.duration() as f64;
        let begin = (self.start - self.left.start) as f64;
        let join = (self.right.start - self.left.start) as f64;
        let left_length = self.left.duration as f64;
        let attack = from + bend_at(a, 0.);
        add(&mut out, 0., attack)?;
        for point in a {
            let time = point.at * left_length;
            if time >= begin {
                break;
            }
            add(&mut out, time / width, from + point.cents)?;
        }
        let x = from + bend_at(a, begin / left_length);
        let y = to + bend_at(b, 0.);
        add(&mut out, begin / width, x)?;
        if smooth {
            // Piecewise-linear S shape. Keep ordinary editable handles.
            for t in [0.25, 0.75] {
                let fraction = t * t * (3. - 2. * t);
                add(
                    &mut out,
                    (begin + (join - begin) * t) / width,
                    x + (y - x) * fraction,
                )?;
            }
        }
        add(&mut out, join / width, y)?;
        if self.tie {
            for point in b {
                let time = join + point.at * self.right.duration as f64;
                add(&mut out, time / width, to + point.cents)?;
            }
            add(&mut out, 1., to + bend_at(b, 1.))?;
        }
        Some(out)
    }
    fn controls(&self) -> Option<Modulation> {
        let a = &self.left.modulation;
        if !self.tie {
            return if self.duration() == self.left.duration {
                Some(a.clone())
            } else {
                Some(a.cut(0., self.duration() as f64 / self.left.duration as f64))
            };
        }
        let b = &self.right.modulation;
        let bridge = |first: &[Control], last: &[Control], neutral: f64| -> Option<Vec<Control>> {
            if first.is_empty() && last.is_empty() {
                return Some(vec![]);
            }
            let mut line = self.line(
                &modulation::relative(first, neutral),
                &modulation::relative(last, neutral),
                0.,
                0.,
                false,
            )?;
            compact(&mut line);
            Some(modulation::absolute(&line, neutral))
        };
        let mut out = Modulation {
            blend: a.blend || b.blend,
            fx: a.fx,
            ..Default::default()
        };
        for axis in modulation::Axis::ALL {
            *axis.write(&mut out) = bridge(axis.read(a), axis.read(b), axis.initial())?;
        }
        Some(out)
    }
    fn note(&self, grid: crate::temperament::Grid) -> Option<Note> {
        let current = base(self.left, grid);
        let mut line = self.line(
            &self.left.bend,
            &self.right.bend,
            current,
            base(self.right, grid),
            !self.linear,
        )?;
        let mut note = self.left.clone();
        note.duration = self.duration();
        // Keep the written key whenever possible. If a gesture spans more
        // than one octave, move the written base inside the feasible range.
        let lo = line.iter().map(|b| b.cents).fold(f64::INFINITY, f64::min);
        let hi = line
            .iter()
            .map(|b| b.cents)
            .fold(f64::NEG_INFINITY, f64::max);
        if hi - lo > 2400. + 1e-8 {
            return None;
        }
        if hi - current > 1200. + 1e-8 || current - lo > 1200. + 1e-8 {
            let centre = (lo + hi) * 0.5;
            note.step = grid.snap(centre);
            let origin = grid.cents(note.step);
            note.fine = (hi - 1200. - origin)
                .max(0.)
                .min(lo + 1200. - origin)
                .clamp(-100., 100.);
        }
        let root = base(&note, grid);
        for b in &mut line {
            let delta = b.cents - root;
            if delta.abs() > 1200. + 1e-8 {
                return None;
            }
            b.cents = delta.clamp(-1200., 1200.);
        }
        compact(&mut line);
        if !fits_bend(&line) {
            return None;
        }
        note.bend = line;
        note.modulation = self.controls()?;
        note.modulation.validate().ok()?;
        Some(note)
    }
}
impl Plan {
    pub(crate) fn apply(&self, p: &mut Project) -> Result<Report> {
        let ticks = self.ticks.unwrap_or(120);
        let gap = self.gap.unwrap_or(120);
        let tie = self.tie.unwrap_or(false);
        if !(1..=4 * PPQ).contains(&ticks) || gap > PPQ {
            return Err("Длина скольжения от 1 до 3840 тиков, допуск по паузе от 0 до 960".into());
        }
        let grid = p.grid();
        let t = p.track_mut(self.track)?;
        let ids: HashSet<_> = if let Some(ids) = &self.ids {
            edit::ids_checked(t, ids)?
        } else {
            t.notes.iter().map(|n| n.id).collect()
        };
        if !(2..=512).contains(&ids.len()) {
            return Err("Выделите фразу из 2–512 нот на одной дорожке".into());
        }
        let mut notes: Vec<_> = t.notes.iter().filter(|n| ids.contains(&n.id)).collect();
        notes.sort_unstable_by_key(|n| (n.start, n.id));
        if notes.windows(2).any(|s| s[0].start == s[1].start) {
            return Err(
                "Для скольжения выберите одну мелодическую линию без одновременных атак".into(),
            );
        }
        let mut report = Report {
            input: notes.len(),
            from: notes[0].start,
            to: notes.iter().map(|n| n.end()).max().unwrap(),
            ..Default::default()
        };
        let mut result = Vec::with_capacity(notes.len());
        let mut pending = notes[0].clone();
        for pair in notes.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if a.end().abs_diff(b.start) > gap || a.end() >= b.end() {
                report.separate += 1;
                result.push(pending);
                pending = b.clone();
                continue;
            }
            let start = b.start - ticks.min(b.start - a.start);
            let bridge = Bridge {
                left: &pending,
                right: b,
                start,
                tie,
                linear: self.linear.unwrap_or(false),
            };
            let merged = if tie { bridge.note(grid) } else { None };
            let joined = merged.is_some();
            let candidate = merged.or_else(|| {
                Bridge {
                    tie: false,
                    ..bridge
                }
                .note(grid)
            });
            if let Some(out) = candidate {
                report.recentred +=
                    usize::from(out.step != pending.step || out.fine != pending.fine);
                if joined {
                    report.joined += 1;
                    pending = out;
                } else {
                    report.rearticulated += 1;
                    result.push(out);
                    pending = b.clone();
                }
                report.ramps.push((start, b.start, joined));
            } else {
                report.limited += 1;
                result.push(pending);
                pending = b.clone();
            }
        }
        result.push(pending);
        if report.ramps.is_empty() {
            return Err(if report.limited>0 {
                "Скольжение выходит за пределы изгиба или числа точек. Выберите более короткий переход"
            }else{
                "Нет подходящих соседних нот. Увеличьте допуск по паузе или уменьшите перекрытия"
            }.into());
        }
        report.ids = result.iter().map(|n| n.id).collect();
        t.notes.retain(|n| !ids.contains(&n.id));
        t.notes.extend(result);
        Ok(report)
    }
}

#[cfg(test)]
mod tests;
