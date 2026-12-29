//! Structural bar edits. A project has one common ruler. Human-facing bar
//! indices start at one, while note/loop times stay zero-based absolute ticks.
use crate::{Result, edit::cut_curve, music::*};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Copy,
    Insert,
    Delete,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub action: Action,
    /// First source or deleted bar. For insert, first bar of the new silence.
    /// Bar numbers start at 1. bars+1 appends at the end.
    pub first: u32,
    /// Number of bars affected, at least one.
    pub bars: u32,
    /// Copy only. Insert before this bar, by default just after the source.
    pub before: Option<u32>,
    /// Copy only. Repeat 1..16 times, default 1.
    pub copies: Option<u32>,
    /// Copy only. Transpose the added notes by this many EDO steps.
    pub transpose: Option<i32>,
}

pub fn mark(p: &mut Project, bar: u32, name: Option<String>) -> Result<()> {
    if !(1..=p.bars).contains(&bar) {
        return Err("Выберите такт внутри проекта".into());
    }
    p.markers.retain(|m| m.bar != bar);
    if let Some(name) = name {
        p.markers.push(Marker { bar, name });
        p.markers.sort_unstable_by_key(|m| m.bar);
    }
    Ok(())
}

pub(crate) fn clip(n: &Note, start: u32, end: u32) -> Note {
    debug_assert!(start >= n.start && end <= n.end() && start < end);
    let mut part = n.clone();
    if start == n.start && end == n.end() {
        return part;
    }
    part.start = start;
    part.duration = end - start;
    let a = (start - n.start) as f64 / n.duration as f64;
    let b = (end - n.start) as f64 / n.duration as f64;
    part.bend = cut_curve(&n.bend, a, b);
    part.modulation = n.modulation.cut(a, b);
    part
}
fn fresh(next: &mut u32) -> Result<u32> {
    let id = *next;
    *next = next.checked_add(1).ok_or("Закончились ID нот")?;
    Ok(id)
}

impl Section {
    pub(crate) fn apply(&self, p: &mut Project) -> Result<()> {
        let first = self.first;
        let size = self.bars;
        if !(1..=p.bars + 1).contains(&first) || !(1..=MAX_BARS).contains(&size) {
            return Err("Проверьте первый такт и длину раздела".into());
        }
        let copy = self.action == Action::Copy;
        let delete = self.action == Action::Delete;
        if !copy && (self.copies.is_some() || self.before.is_some() || self.transpose.is_some()) {
            return Err(
                "Копии, позицию вставки и транспозицию указывайте только для копирования".into(),
            );
        }
        if (copy || delete) && first + size > p.bars + 1 {
            return Err("Раздел выходит за пределы проекта".into());
        }
        let copies = self.copies.unwrap_or(1);
        let transpose = self.transpose.unwrap_or(0);
        let place = self
            .before
            .unwrap_or(if copy { first + size } else { first });
        if !(1..=16).contains(&copies)
            || !(1..=p.bars + 1).contains(&place)
            || !(-9 * p.edo..=9 * p.edo).contains(&transpose)
        {
            return Err("Проверьте число повторений, транспозицию и позицию вставки".into());
        }
        let amount = size * copies;
        let total = if delete {
            p.bars - amount
        } else {
            p.bars + amount
        };
        if !(1..=MAX_BARS).contains(&total) {
            return Err("После изменения должно остаться от 1 до 512 тактов".into());
        }
        let unit = p.beats_per_bar * PPQ;
        let a = (first - 1) * unit;
        let b = a + size * unit;
        let cut = (place - 1) * unit;
        let shift = amount * unit;
        let resume = if delete { cut + shift } else { cut };
        let moved = if delete { cut } else { cut + shift };
        let full_loop = p.loop_start == 0 && p.loop_end == p.length();
        let mut count = 0usize;
        let old_len = p.length();
        crate::tempo::splice(p, cut, resume, moved, copy.then_some((a, b, copies)))?;
        for track in &mut p.tracks {
            track
                .automation
                .splice(old_len, cut, resume, moved, copy.then_some((a, b, copies)));
            let original = std::mem::take(&mut track.notes);
            let dst = &mut track.notes;
            for n in original {
                if copy && n.start < b && n.end() > a {
                    let mut part = clip(&n, n.start.max(a), n.end().min(b));
                    part.step += transpose;
                    let delta = part.start - a;
                    for k in 0..copies {
                        part.id = fresh(&mut p.next_note)?;
                        part.start = cut + delta + k * (b - a);
                        dst.push(part.clone());
                    }
                }
                // Split any note crossing a splice. For a deletion keep the
                // original ID on the first surviving fragment only.
                if n.start < cut {
                    dst.push(clip(&n, n.start, n.end().min(cut)));
                }
                if n.end() > resume {
                    let mut right = clip(&n, n.start.max(resume), n.end());
                    right.start = moved + (right.start - resume);
                    if n.start < cut {
                        right.id = fresh(&mut p.next_note)?;
                    }
                    dst.push(right);
                }
                if count + dst.len() > MAX_NOTES {
                    return Err(format!("Максимум {MAX_NOTES} нот"));
                }
            }
            count += dst.len();
        }
        for m in std::mem::take(&mut p.markers) {
            if copy && (first..first + size).contains(&m.bar) {
                for k in 0..copies {
                    p.markers.push(Marker {
                        bar: place + (m.bar - first) + k * size,
                        name: m.name.clone(),
                    });
                }
            }
            if delete && (place..place + amount).contains(&m.bar) {
                continue;
            }
            let bar = if m.bar < place {
                m.bar
            } else if delete {
                m.bar - amount
            } else {
                m.bar + amount
            };
            p.markers.push(Marker { bar, name: m.name });
        }
        p.markers.sort_unstable_by_key(|m| m.bar);
        p.bars = total;
        // A loop starting exactly on an insertion stays attached to its
        // original first bar. A loop ending there stays before the insert.
        let remap = |t: u32, start: bool| {
            if delete {
                if t <= cut {
                    t
                } else if t < resume {
                    cut
                } else {
                    t - shift
                }
            } else if t > cut || (start && t == cut) {
                t + shift
            } else {
                t
            }
        };
        p.loop_start = remap(p.loop_start, true);
        p.loop_end = remap(p.loop_end, false);
        if full_loop || p.loop_end.saturating_sub(p.loop_start) < PPQ / 16 {
            p.loop_start = 0;
            p.loop_end = p.length();
        }
        Ok(())
    }
}
