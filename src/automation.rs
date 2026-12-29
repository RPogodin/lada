//! Continuous expression and pan offset in project ticks. Track gain and
//! base pan remain independently adjustable. The nominal values before the
//! first control are 100% and center, unless a point sets the value at zero.
use crate::{Result, music::*};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const LANE_LIMIT: usize = 8192;
pub const PROJECT_LIMIT: usize = 65536;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Point {
    /// Absolute tick, including the end of the project.
    pub tick: u32,
    /// Expression 0..1 multiplies gain. Pan -1..1 offsets track pan.
    pub value: f64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Lane {
    Expression,
    Pan,
}
impl Lane {
    pub fn initial(self) -> f64 {
        match self {
            Self::Expression => 1.,
            Self::Pan => 0.,
        }
    }
    pub fn minimum(self) -> f64 {
        match self {
            Self::Expression => 0.,
            Self::Pan => -1.,
        }
    }
    fn valid(self, points: &[Point], length: u32) -> bool {
        points.len() <= LANE_LIMIT
            && points
                .iter()
                .all(|pt| pt.tick <= length && (self.minimum()..=1.).contains(&pt.value))
            && points.windows(2).all(|ab| ab[0].tick < ab[1].tick)
    }
}
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct Controls {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub expression: Vec<Point>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pan: Vec<Point>,
}
impl Controls {
    pub fn is_empty(&self) -> bool {
        self.expression.is_empty() && self.pan.is_empty()
    }
    pub fn points(&self, lane: Lane) -> &[Point] {
        match lane {
            Lane::Expression => &self.expression,
            Lane::Pan => &self.pan,
        }
    }
    fn points_mut(&mut self, lane: Lane) -> &mut Vec<Point> {
        match lane {
            Lane::Expression => &mut self.expression,
            Lane::Pan => &mut self.pan,
        }
    }
    pub fn validate(&self, length: u32) -> Result<usize> {
        for lane in [Lane::Expression, Lane::Pan] {
            if !lane.valid(self.points(lane), length) {
                return Err("Проверьте автоматизацию. До 8192 точек по возрастанию внутри проекта, динамика 0…1, сдвиг панорамы −1…1".into());
            }
        }
        Ok(self.expression.len() + self.pan.len())
    }
    pub fn at(&self, lane: Lane, tick: u32) -> f64 {
        let points = self.points(lane);
        let right = points.partition_point(|pt| pt.tick <= tick);
        let prev = if right > 0 {
            points[right - 1]
        } else {
            Point {
                tick: 0,
                value: lane.initial(),
            }
        };
        if let Some(next) = points.get(right) {
            prev.value
                + (next.value - prev.value) * (tick - prev.tick) as f64
                    / (next.tick - prev.tick) as f64
        } else {
            prev.value
        }
    }
    /// Rebuild the automation on both sides of a bar splice. Endpoints
    /// adjacent to a cut preserve the original values at integer ticks.
    pub(crate) fn splice(
        &mut self,
        old_len: u32,
        cut: u32,
        resume: u32,
        moved: u32,
        repeat: Option<(u32, u32, u32)>,
    ) {
        for lane in [Lane::Expression, Lane::Pan] {
            let points = self.points(lane);
            if points.is_empty() {
                continue;
            }
            let mut out: Vec<Point> = Vec::new();
            let mut push = |pt: Point| {
                if out.last().is_some_and(|last| last.tick == pt.tick) {
                    out.pop();
                }
                // Limit growth for repeated edits in an unchanging segment.
                while out.len() >= 2 {
                    let a = out[out.len() - 2];
                    let b = out[out.len() - 1];
                    let interp = a.value
                        + (pt.value - a.value) * (b.tick - a.tick) as f64
                            / (pt.tick - a.tick) as f64;
                    if (interp - b.value).abs() > 1e-12 {
                        break;
                    }
                    out.pop();
                }
                out.push(pt);
            };
            let mut slice = |from: u32, last: u32, dest: u32| {
                push(Point {
                    tick: dest,
                    value: self.at(lane, from),
                });
                for pt in points.iter().filter(|pt| pt.tick > from && pt.tick < last) {
                    push(Point {
                        tick: dest + (pt.tick - from),
                        value: pt.value,
                    })
                }
                if last > from {
                    push(Point {
                        tick: dest + (last - from),
                        value: self.at(lane, last),
                    })
                }
            };
            if cut > 0 {
                slice(0, cut - 1, 0)
            }
            if let Some((a, b, copies)) = repeat {
                for i in 0..copies {
                    let last = if i + 1 == copies && resume == old_len {
                        b
                    } else {
                        b - 1
                    };
                    slice(a, last, cut + i * (b - a));
                }
            } else if moved > cut {
                let held = cut.saturating_sub(1);
                slice(held, held, cut);
                slice(held, held, moved - 1);
            }
            if resume < old_len {
                slice(resume, old_len, moved);
            } else if repeat.is_none() {
                slice(cut, cut, moved);
            }
            *self.points_mut(lane) = out;
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub track: u32,
    pub lane: Lane,
    /// Sorted control points. Empty removes the selected points.
    pub points: Vec<Point>,
    /// Replace points in this inclusive range. Defaults to the entire lane.
    pub from: Option<u32>,
    pub to: Option<u32>,
}
impl Change {
    pub(crate) fn apply(self, p: &mut Project) -> Result<()> {
        let from = self.from.unwrap_or(0);
        let to = self.to.unwrap_or(p.length());
        if from > to
            || to > p.length()
            || !self.lane.valid(&self.points, to)
            || self.points.first().is_some_and(|pt| pt.tick < from)
        {
            return Err("Проверьте участок автоматизации, порядок точек и их значения".into());
        }
        let points = p.track_mut(self.track)?.automation.points_mut(self.lane);
        let start = points.partition_point(|pt| pt.tick < from);
        let end = points.partition_point(|pt| pt.tick <= to);
        points.splice(start..end, self.points);
        Ok(())
    }
}
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub revision: u64,
    pub track: u32,
    pub lane: Lane,
    /// Both endpoints included. Values between points are linear.
    pub from: Option<u32>,
    pub to: Option<u32>,
    pub offset: Option<usize>,
    /// Return up to 500 points, default 128.
    pub limit: Option<usize>,
}
impl Query {
    pub fn read(&self, p: &Project) -> Result<Value> {
        let from = self.from.unwrap_or(0);
        let to = self.to.unwrap_or(p.length());
        if from > to || to > p.length() {
            return Err("Проверьте границы автоматизации".into());
        }
        let track = p.track(self.track)?;
        let controls = &track.automation;
        let points = controls.points(self.lane);
        let range = &points[points.partition_point(|pt| pt.tick < from)
            ..points.partition_point(|pt| pt.tick <= to)];
        let start = self.offset.unwrap_or(0).min(range.len());
        let end = (start + self.limit.unwrap_or(128).min(500)).min(range.len());
        let next = (end < range.len() && end > start).then_some(end);
        Ok(
            json!({"revision":self.revision,"track":self.track,"lane":self.lane,"from":from,"to":to,
            "value_from":controls.at(self.lane,from),"value_to":controls.at(self.lane,to),
            "track_gain":track.gain,"track_pan":track.pan,"points":&range[start..end],
            "matching_points":range.len(),"next_offset":next}),
        )
    }
}
