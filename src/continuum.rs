//! Continuum shares the score with the step roll. X is an absolute tick,
//! Y is log frequency in cents from the reference, Z is an independent
//! channel on the note. No pixel coordinates or camera state are persisted.
mod blend;
use crate::{
    Result, contour, edit,
    modulation::{self, Axis, Control, Modulation},
    music::{Note, Project, TOTAL_POINTS},
};
pub(crate) use blend::balanced;
use schemars::JsonSchema;
use serde::Deserialize;

type Point = (u32, f64);

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Stroke {
    pub track: u32,
    pub points: Vec<Point>,
    pub velocity: Option<u8>,
    pub replace: Option<u32>,
    pub tolerance: Option<f64>,
    pub modulation: Option<Modulation>,
    pub blend: Option<bool>,
    /// Nudge endpoints up to 22 cents to 7-limit intervals above another track's bass.
    pub fit_bass: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Depth {
    pub track: u32,
    pub ids: Option<Vec<u32>>,
    pub axis: Axis,
    pub points: Vec<Point>,
}

fn check(path: &[Point], length: u32) -> Result<()> {
    if path.len() > 4096
        || path.windows(2).any(|p| p[1].0 <= p[0].0)
        || path.last().is_some_and(|p| p.0 > length)
    {
        return Err("Для мазка укажите до 4096 точек внутри проекта по возрастанию времени".into());
    }
    Ok(())
}

impl Stroke {
    pub(crate) fn apply(self, p: &mut Project) -> Result<()> {
        check(&self.points, p.length())?;
        let original = self
            .replace
            .map(|id| {
                p.track(self.track)?
                    .notes
                    .iter()
                    .find(|n| n.id == id)
                    .cloned()
                    .ok_or_else(|| "Выберите мазок на текущей дорожке".to_owned())
            })
            .transpose()?;
        let velocity = self
            .velocity
            .or_else(|| original.as_ref().map(|n| n.velocity))
            .unwrap_or(96);
        let tolerance = self.tolerance.unwrap_or(0.5);
        if self.points.len() < 2
            || !(0.0..=25.).contains(&tolerance)
            || self
                .points
                .iter()
                .any(|pt| !(-6000.0..=4800.).contains(&pt.1))
        {
            return Err(
                "Нужны хотя бы две точки в пределах A−1…A8 и допуск от 0 до 25 центов".into(),
            );
        }
        let mut depth = self
            .modulation
            .or_else(|| original.as_ref().map(|n| n.modulation.clone()))
            .unwrap_or_default();
        depth.blend = self
            .blend
            .unwrap_or_else(|| original.as_ref().is_none_or(|n| n.modulation.blend));
        depth.validate()?;
        let from = self.points[0].0;
        let width = (self.points.last().unwrap().0 - from) as f64;
        let mut path = contour::simplify(&self.points, tolerance);
        if self.fit_bass == Some(true) {
            let &(end, release) = path.last().unwrap();
            let l = crate::intonation::bass_correction(p, self.track, from, path[0].1);
            let r = crate::intonation::bass_correction(p, self.track, end - 1, release);
            for (t, c) in &mut path {
                *c = (*c + l + (r - l) * (*t - from) as f64 / width).clamp(-6000., 4800.);
            }
        }
        let mut notes = contour::glide(&path, p.grid(), velocity)?;
        // A wide stroke may cross the bend limit. Split its gestures at the
        // exact same ticks. Never restart a pressure or level envelope.
        let mut budget = TOTAL_POINTS;
        for n in &mut notes {
            let at = |t| (t - from) as f64 / width;
            n.modulation = if n.duration as f64 == width {
                depth.clone()
            } else {
                depth.cut(at(n.start), at(n.end()))
            };
            budget = budget
                .checked_sub(n.modulation.points())
                .ok_or("Слишком много точек параметров нот")?;
        }
        if let Some(old) = original {
            let first = notes.remove(0);
            let slot = p
                .track_mut(self.track)?
                .notes
                .iter_mut()
                .find(|n| n.id == old.id)
                .unwrap();
            *slot = Note {
                id: old.id,
                ..first
            };
        }
        edit::add_notes(p, self.track, notes)
    }
}

impl Depth {
    pub(crate) fn apply(self, p: &mut Project) -> Result<()> {
        check(&self.points, p.length())?;
        if self
            .points
            .iter()
            .any(|pt| !(0.0..=self.axis.max()).contains(&pt.1))
        {
            return Err("Значения глубины должны быть от 0 до 127".into());
        }
        let track = p.track_mut(self.track)?;
        let ids = self
            .ids
            .as_deref()
            .map(|ids| edit::ids_checked(track, ids))
            .transpose()?;
        if self.points.is_empty() && ids.is_none() {
            return Err("Для сброса параметра выберите мазки".into());
        }
        let path = if self.points.len() > 2 {
            contour::simplify(&self.points, 0.125)
        } else {
            self.points
        };
        let mut count = 0;
        let mut budget = TOTAL_POINTS;
        for n in &mut track.notes {
            if ids.as_ref().is_some_and(|ids| !ids.contains(&n.id)) {
                continue;
            }
            if path.len() == 1 && path[0].0 == n.end() && ids.is_none() {
                continue;
            }
            if path.is_empty() {
                self.axis.write(&mut n.modulation).clear();
            } else if let Some(curve) = paint(n, self.axis, &path) {
                if !modulation::valid_axis(&curve, self.axis) {
                    return Err(
                        "Больше 64 точек на кривой. Сократите мазок или сгладьте линию".into(),
                    );
                }
                budget = budget
                    .checked_sub(curve.len())
                    .ok_or("Слишком много точек параметров нот")?;
                *self.axis.write(&mut n.modulation) = curve;
            } else {
                continue;
            }
            count += 1;
        }
        if count == 0 {
            return Err("В этом срезе нет выбранных мазков".into());
        }
        Ok(())
    }
}

fn sample(path: &[Point], tick: u32) -> f64 {
    let i = path.partition_point(|p| p.0 < tick);
    if i == 0 {
        path[0].1
    } else {
        contour::linear(path[i - 1], path[i], tick)
    }
}

// One tap places a handle. A drag replaces just the painted interval,
// keeping one shoulder on each side so untouched time stays intact.
// An explicit selection may grab the release of its final note.
fn paint(n: &Note, axis: Axis, path: &[Point]) -> Option<Vec<Control>> {
    let start = n.start.max(path[0].0);
    let end = n.end().min(path.last()?.0);
    if start > end || (path.len() > 1 && start == end) {
        return None;
    }
    let position = |tick| (tick - n.start) as f64 / n.duration as f64;
    let key = |tick| Control {
        at: position(tick),
        value: sample(path, tick),
    };
    let src = axis.read(&n.modulation);
    let mut dst = Vec::<Control>::with_capacity(src.len() + 4);
    let left = position(start);
    let right = position(end);
    dst.extend(src.iter().filter(|v| v.at < left - 1e-10));
    let keep = |tick| {
        let at = position(tick);
        Control {
            at,
            value: axis.value(&n.modulation, at),
        }
    };
    if end > start
        && start > n.start
        && dst
            .last()
            .is_none_or(|v| v.at < position(start - 1) - 1e-10)
    {
        dst.push(keep(start - 1));
    }
    dst.push(key(start));
    if end > start {
        let lo = path.partition_point(|p| p.0 <= start);
        for &(tick, value) in path[lo..].iter().take_while(|p| p.0 < end) {
            dst.push(Control {
                at: position(tick),
                value,
            });
        }
        dst.push(key(end));
    }
    let after = src.partition_point(|p| p.at <= right + 1e-10);
    if end > start
        && end < n.end()
        && src
            .get(after)
            .is_none_or(|v| v.at > position(end + 1) + 1e-10)
    {
        dst.push(keep(end + 1));
    }
    dst.extend_from_slice(&src[after..]);
    Some(dst)
}
