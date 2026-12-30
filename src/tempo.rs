//! One conductor for the piano roll, audio, transcription and MIDI.
//! The base BPM lives on Project for compatibility with constant-tempo files.
//! Points are instantaneous changes at positive ticks. Curves in the score
//! remain linear in ticks, including across a tempo boundary.
use crate::{
    Result,
    music::{PPQ, Project},
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const LIMIT: usize = 4096;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Point {
    /// Absolute tick. Zero sets the starting BPM.
    pub tick: u32,
    /// Quarter notes per minute, 20..400. Held until the next point.
    pub bpm: f64,
}

#[derive(Debug)]
struct Segment {
    tick: u32,
    seconds: f64,
    per_tick: f64,
}

#[derive(Debug)]
pub struct Clock {
    segments: Vec<Segment>,
}

impl Clock {
    pub fn new(p: &Project) -> Self {
        Self::from_points(p.bpm, &p.tempo)
    }
    /// Host previews follow the DAW. Imported tempo points remain part of
    /// the saved project but do not override the plug-in transport.
    pub(crate) fn host(bpm: f64) -> Result<Self> {
        if !(1.0..=2000.0).contains(&bpm) {
            return Err("Проверьте темп хоста".into());
        }
        Ok(Self::from_points(bpm, &[]))
    }
    fn from_points(bpm: f64, points: &[Point]) -> Self {
        let mut segments = Vec::with_capacity(points.len() + 1);
        let mut tick = 0;
        let mut seconds = 0.;
        let mut per_tick = 60. / (PPQ as f64 * bpm);
        segments.push(Segment {
            tick,
            seconds,
            per_tick,
        });
        for pt in points {
            seconds += pt.tick.saturating_sub(tick) as f64 * per_tick;
            tick = pt.tick;
            per_tick = 60. / (PPQ as f64 * pt.bpm);
            segments.push(Segment {
                tick,
                seconds,
                per_tick,
            });
        }
        Self { segments }
    }
    /// The last segment continues beyond the project, useful during recording.
    pub fn seconds_at(&self, tick: f64) -> f64 {
        let i = self.segments.partition_point(|s| s.tick as f64 <= tick);
        let s = &self.segments[i.saturating_sub(1)];
        s.seconds + (tick - s.tick as f64) * s.per_tick
    }
    pub fn tick_at(&self, seconds: f64) -> f64 {
        let i = self.segments.partition_point(|s| s.seconds <= seconds);
        let s = &self.segments[i.saturating_sub(1)];
        s.tick as f64 + (seconds - s.seconds) / s.per_tick
    }
    /// Ticks strictly between the endpoints of an interpolation segment.
    pub(crate) fn inside(&self, first: u32, last: u32) -> impl Iterator<Item = u32> + '_ {
        let start = self.segments.partition_point(|s| s.tick <= first);
        self.segments[start..]
            .iter()
            .take_while(move |s| s.tick < last)
            .map(|s| s.tick)
    }
}

impl Project {
    pub fn clock(&self) -> Clock {
        Clock::new(self)
    }
    pub fn bpm_at(&self, tick: u32) -> f64 {
        let i = self.tempo.partition_point(|pt| pt.tick <= tick);
        if i == 0 {
            self.bpm
        } else {
            self.tempo[i - 1].bpm
        }
    }
    pub fn seconds(&self, tick: u32) -> f64 {
        if self.tempo.is_empty() {
            tick as f64 * 60. / (self.bpm * PPQ as f64)
        } else {
            self.clock().seconds_at(tick as f64)
        }
    }
    pub fn seconds_between(&self, from: u32, to: u32) -> f64 {
        if self.tempo.is_empty() {
            return self.seconds(to.saturating_sub(from));
        }
        let clock = self.clock();
        (clock.seconds_at(to as f64) - clock.seconds_at(from as f64)).max(0.)
    }
    /// End of a bounded preview, never more than the requested time.
    pub fn after(&self, from: u32, seconds: f64) -> u32 {
        let clock = self.clock();
        let absolute = clock.seconds_at(from as f64) + seconds;
        ((clock.tick_at(absolute) + 1e-7).floor() as u32).min(self.length())
    }
    pub(crate) fn check_tempo(&self) -> Result<()> {
        if self.tempo.len() > LIMIT
            || self.tempo.iter().any(|pt| {
                pt.tick == 0 || pt.tick >= self.length() || !(20.0..=400.0).contains(&pt.bpm)
            })
            || self.tempo.windows(2).any(|p| p[0].tick >= p[1].tick)
        {
            return Err(format!(
                "Карта темпа допускает до {LIMIT} смен по возрастанию внутри проекта при 20–400 BPM"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Change {
    /// Replace all points in [from,to] inclusive. Defaults to the full project.
    pub from: Option<u32>,
    pub to: Option<u32>,
    /// An empty list clears changes in range. The initial BPM remains unless set at tick 0.
    pub points: Vec<Point>,
}
impl Change {
    pub(crate) fn apply(self, p: &mut Project) -> Result<()> {
        let from = self.from.unwrap_or(0);
        let to = self.to.unwrap_or(p.length());
        if from > to
            || to > p.length()
            || self
                .points
                .iter()
                .any(|pt| !(from..=to).contains(&pt.tick) || pt.tick >= p.length())
            || self.points.len() > LIMIT + 1
            || self.points.windows(2).any(|ab| ab[0].tick >= ab[1].tick)
        {
            return Err(
                "Укажите возрастающие позиции смен темпа в выбранном диапазоне до конца проекта"
                    .into(),
            );
        }
        p.tempo.retain(|pt| pt.tick < from || pt.tick > to);
        for pt in self.points {
            if pt.tick == 0 {
                p.bpm = pt.bpm
            } else {
                p.tempo.push(pt)
            }
        }
        p.tempo.sort_unstable_by_key(|pt| pt.tick);
        p.check_tempo()
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ramp {
    /// First tick. Existing tempo is used unless start_bpm is given.
    pub from: u32,
    /// Tick where the final tempo is reached, strictly before project end.
    pub to: u32,
    pub start_bpm: Option<f64>,
    pub end_bpm: f64,
    /// Staircase approximating a linear BPM ramp, default every 240 ticks.
    pub every: Option<u32>,
}
impl Ramp {
    pub(crate) fn apply(self, p: &mut Project) -> Result<()> {
        let Self {
            from,
            to,
            start_bpm,
            end_bpm,
            every,
        } = self;
        let every = every.unwrap_or(PPQ / 4);
        let start = start_bpm.unwrap_or_else(|| p.bpm_at(from));
        if from >= to
            || to >= p.length()
            || every == 0
            || (to - from).div_ceil(every) > LIMIT as u32
            || ![start, end_bpm].iter().all(|n| (20.0..=400.0).contains(n))
        {
            return Err("Укажите 20–400 BPM, начало и конец перехода внутри проекта и положительный шаг до 4096 смен".into());
        }
        let mut points = Vec::new();
        for tick in (from..to).step_by(every as usize) {
            let ratio = (tick - from) as f64 / (to - from) as f64;
            points.push(Point {
                tick,
                bpm: start + (end_bpm - start) * ratio,
            });
        }
        points.push(Point {
            tick: to,
            bpm: end_bpm,
        });
        Change {
            from: Some(from),
            to: Some(to),
            points,
        }
        .apply(p)
    }
}

/// Preserve both the internal tempo changes and the tempo active at the
/// beginning of each surviving passage. Silence holds the preceding tempo.
pub(crate) fn splice(
    p: &mut Project,
    cut: u32,
    resume: u32,
    moved: u32,
    copy: Option<(u32, u32, u32)>,
) -> Result<()> {
    if p.tempo.is_empty() {
        return Ok(());
    }
    let mut dst = Vec::<Point>::new();
    let mut part = |a: u32, b: u32, at: u32| -> Result<()> {
        if a >= b {
            return Ok(());
        }
        let bpm = p.bpm_at(a);
        if dst.last().is_none_or(|prev| prev.bpm != bpm) {
            dst.push(Point { tick: at, bpm });
        }
        let index = p.tempo.partition_point(|pt| pt.tick <= a);
        for pt in p.tempo[index..].iter().take_while(|pt| pt.tick < b) {
            dst.push(Point {
                tick: at + pt.tick - a,
                bpm: pt.bpm,
            });
        }
        if dst.len() > LIMIT + 1 {
            return Err(format!("После монтажа будет больше {LIMIT} смен темпа"));
        }
        Ok(())
    };
    part(0, cut, 0)?;
    if let Some((a, b, copies)) = copy {
        for k in 0..copies {
            part(a, b, cut + k * (b - a))?;
        }
    } else if cut == 0 && moved > 0 {
        // An insertion before the first bar also needs the old base tempo.
        part(0, 1, 0)?;
    }
    part(resume, p.length(), moved)?;
    if let Some(base) = dst.first() {
        p.bpm = base.bpm;
        p.tempo = dst.into_iter().skip(1).collect();
    }
    Ok(())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub revision: Option<u64>,
    pub draft_id: Option<String>,
    /// Absolute tick range, both ends inclusive.
    pub from: Option<u32>,
    pub to: Option<u32>,
    pub offset: Option<usize>,
    pub limit: Option<usize>,
    /// Convert up to 128 absolute ticks to seconds and effective BPM.
    pub ticks: Option<Vec<u32>>,
    /// Convert up to 128 positions in seconds to the nearest tick.
    pub seconds: Option<Vec<f64>>,
}

impl Query {
    pub fn report(&self, p: &Project) -> Result<Value> {
        let clock = p.clock();
        let total = clock.seconds_at(p.length() as f64);
        let a = self.from.unwrap_or(0);
        let b = self.to.unwrap_or(p.length());
        let positions = self.ticks.as_deref().unwrap_or_default();
        let times = self.seconds.as_deref().unwrap_or_default();
        if a > b
            || b > p.length()
            || positions.len() > 128
            || times.len() > 128
            || positions.iter().any(|t| *t > p.length())
            || times.iter().any(|s| !(0.0..=total + 1e-8).contains(s))
        {
            return Err(
                "Проверьте границы проекта и укажите до 128 позиций в каждом списке".into(),
            );
        }
        let left = p.tempo.partition_point(|pt| pt.tick < a);
        let right = p.tempo.partition_point(|pt| pt.tick <= b);
        let changes = &p.tempo[left..right];
        let first = self.offset.unwrap_or(0).min(changes.len());
        let end = (first + self.limit.unwrap_or(64).clamp(1, 256)).min(changes.len());
        let time = |tick: u32| clock.seconds_at(tick as f64);
        let inspect = |t: u32| json!({"tick":t,"seconds":time(t),"bpm":p.bpm_at(t)});
        Ok(json!({
            "from":a,"to":b,"start_seconds":time(a),"end_seconds":time(b),"duration_seconds":time(b)-time(a),
            "initial_bpm":p.bpm,"bpm_at_from":p.bpm_at(a),"bpm_at_to":p.bpm_at(b),"length_seconds":total,
            "changes":&changes[first..end],"matching_changes":changes.len(),
            "next_offset":(end<changes.len()).then_some(end),
            "ticks":positions.iter().map(|&t|inspect(t)).collect::<Vec<_>>(),
            "seconds":times.iter().map(|&s|inspect(clock.tick_at(s).round() as u32)).collect::<Vec<_>>()
        }))
    }
}
