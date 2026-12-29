//! Borrow a passage from a different score without running an edit script
//! or mutating either input. All positions are in musical time (960 PPQ).
use crate::{
    Result, arrange,
    automation::{Controls, Lane, Point},
    music::{MAX_BARS, MAX_TRACKS, Note, PPQ, Project},
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub track: u32,
    pub from: Option<u32>,
    pub to: Option<u32>,
    pub at: Option<u32>,
    #[serde(default)]
    pub snap: bool,
}

fn passage(source: &Controls, lane: Lane, from: u32, to: u32, at: u32) -> Vec<Point> {
    let line = source.points(lane);
    if line.is_empty() {
        return vec![];
    }
    let mut result = Vec::new();
    if from > 0 || at > 0 {
        result.push(Point {
            tick: at,
            value: source.at(lane, from),
        });
    }
    for p in line.iter().filter(|p| p.tick >= from && p.tick <= to) {
        if p.tick == from && !result.is_empty() {
            continue;
        }
        result.push(Point {
            tick: at + (p.tick - from),
            value: p.value,
        });
    }
    // Preserve the slope to a key outside the copied passage.
    if line.last().is_some_and(|p| p.tick > to)
        && result.last().is_none_or(|p| p.tick != at + (to - from))
    {
        result.push(Point {
            tick: at + (to - from),
            value: source.at(lane, to),
        });
    }
    result
}

/// Transfer the written pitch between grid/reference pairs. Time, bend
/// and expression have no bearing on the static pitch conversion.
pub(crate) fn transfer_pitch(
    item: &mut Note,
    source: &Project,
    live: &Project,
    snap: bool,
) -> Result<f64> {
    // Keep spelling, including enharmonic choices, on the same grid.
    if !snap && source.grid() == live.grid() && source.reference_hz == live.reference_hz {
        return Ok(0.);
    }
    let correction = 1200. * (source.reference_hz / live.reference_hz).log2();
    let ideal = source.cents(item.step) + item.fine + correction;
    let step = live.grid().nearest(ideal);
    item.step = step.clamp(-5 * live.edo, 4 * live.edo);
    let residual = ideal - live.cents(item.step);
    if snap {
        item.fine = 0.;
    } else if residual.abs() <= 100. + 1e-8 {
        item.fine = residual.clamp(-100., 100.);
    } else {
        return Err(format!(
            "Для ноты #{} нужна поправка {:.1} ¢ при пределе ±100 ¢. Выберите привязку к сетке или другой строй",
            item.id, residual
        ));
    }
    Ok((residual - item.fine).abs())
}

impl Part {
    pub fn bounds(self, source: &Project) -> Result<(u32, u32, u32)> {
        let from = self.from.unwrap_or(0);
        let to = self.to.unwrap_or_else(|| source.length());
        let at = self.at.unwrap_or(0);
        if from >= to || to > source.length() {
            return Err("Укажите непустой фрагмент внутри исходной мелодии".into());
        }
        Ok((from, to, at))
    }
    pub fn add(self, live: &Project, source: &Project) -> Result<(Project, Value)> {
        let (from, to, at) = self.bounds(source)?;
        let track = source.track(self.track)?;
        if live.tracks.len() >= MAX_TRACKS {
            return Err("В проекте уже 32 дорожки".into());
        }
        let bar = live.beats_per_bar * PPQ;
        let end = at
            .checked_add(to - from)
            .filter(|x| *x <= MAX_BARS * bar)
            .ok_or("После вставки в проекте больше 512 тактов")?;
        let mut p = live.clone();
        let whole = p.loop_start == 0 && p.loop_end == p.length();
        p.bars = p.bars.max(end.div_ceil(bar));
        if whole {
            p.loop_end = p.length();
        }
        let mut added = track.clone();
        added.id = p.next_track;
        p.next_track = p
            .next_track
            .checked_add(1)
            .ok_or("Закончились ID дорожек")?;
        added.color = ((added.id - 1) % 8) as u8;
        added.mute = false;
        added.solo = p.tracks.iter().any(|t| t.solo);
        added.automation = Controls {
            expression: passage(&track.automation, Lane::Expression, from, to, at),
            pan: passage(&track.automation, Lane::Pan, from, to, at),
        };
        added.notes.clear();
        let mut error = 0f64;
        let mut fine = 0f64;
        let mut clipped = 0;
        for n in &track.notes {
            let left = from.max(n.start);
            let right = to.min(n.end());
            if left >= right {
                continue;
            }
            clipped += usize::from(left > n.start || right < n.end());
            let mut item = arrange::clip(n, left, right);
            item.start = at + (left - from);
            item.id = p.fresh_id()?;
            error = error.max(transfer_pitch(&mut item, source, live, self.snap)?);
            fine = fine.max(item.fine.abs());
            added.notes.push(item);
        }
        if added.notes.is_empty() {
            return Err("В выбранном фрагменте этой дорожки нет нот".into());
        }
        let info = json!({"source_track":track.id,"source_edo":source.edo,"track":added.id,"notes":added.notes.len(),
            "clipped":clipped,"from":from,"to":to,"at":at,"end":end,"snap":self.snap,"solo":added.solo,
            "max_error_cents":error,"max_fine_cents":fine,
            "source_seconds":source.seconds(to)-source.seconds(from),
            "seconds":p.seconds(end)-p.seconds(at)});
        p.tracks.push(added);
        p.sort();
        p.validate()?;
        Ok((p, info))
    }
}
