//! Suggest one short pitch approach. Do not shift the target, replace an
//! existing bend, or guess which of several overlapping notes is the melody.
use super::focus;
use crate::{
    edit::Edit,
    music::{Bend, Note, Project, TOTAL_POINTS},
};
use serde::Serialize;

const MIN_SECONDS: f64 = 0.120;
const CONNECTED: f64 = 0.100;
const DEPTH: f64 = 50.;
const POINTS: usize = 5;

#[derive(Debug, Serialize)]
pub struct Approach {
    pub note: u32,
    pub start_cents: f64,
    pub arrival_ms: f64,
    pub edits: [Curve; 1],
}

#[derive(Debug, Serialize)]
#[serde(tag = "op", rename = "bend")]
pub struct Curve {
    pub track: u32,
    pub ids: [u32; 1],
    pub points: [Bend; POINTS],
}

impl Approach {
    pub(crate) fn into_edit(self) -> Edit {
        let [curve] = self.edits;
        Edit::Bend {
            track: curve.track,
            ids: curve.ids.into(),
            points: curve.points.into(),
        }
    }
}

/// The previous note's release matters for connected pitches. Use a gentle
/// rise after a breath or on a repeated note. For a small interval leave at
/// least half the distance between the pitches. Avoid near-zero movements.
fn depth(p: &Project, note: &Note, previous: Option<&Note>) -> Option<f64> {
    let Some(prev) = previous else {
        return Some(-DEPTH);
    };
    let from = p.cents(prev.step) + prev.fine + prev.bend_at_tick(prev.end());
    let delta = from - (p.cents(note.step) + note.fine);
    if delta.abs() < 1e-7 {
        return Some(-DEPTH);
    }
    let depth = (delta / 2.).clamp(-DEPTH, DEPTH);
    (depth.abs() >= 5.).then_some(depth)
}

/// Notes are in chronological order. Each eligible index points to a single,
/// selected note. The boolean tells us if its preceding note was also alone.
pub(super) fn suggest(
    p: &Project,
    clock: &crate::tempo::Clock,
    track: u32,
    notes: &[&Note],
    eligible: &[(usize, bool)],
    targets: &mut focus::Targets,
) -> Option<Approach> {
    if eligible.is_empty()
        || p.tracks
            .iter()
            .flat_map(|t| &t.notes)
            .map(|n| n.bend.len())
            .sum::<usize>()
            + POINTS
            > TOTAL_POINTS
    {
        return None;
    }
    let seconds = |tick| clock.seconds_at(f64::from(tick));
    let mut best = None;
    let mut rank = None;
    for &(i, previous_single) in eligible {
        let n = notes[i];
        if !n.bend.is_empty() {
            continue;
        }
        let start = seconds(n.start);
        let duration = seconds(n.end()) - start;
        if duration + 1e-9 < MIN_SECONDS {
            continue;
        }
        let prev = i.checked_sub(1).map(|k| notes[k]).filter(|previous| {
            previous_single && start - seconds(previous.end()) <= CONNECTED + 1e-9
        });
        let Some(cents) = depth(p, n, prev) else {
            continue;
        };
        targets.offer(i, focus::Change::Approach);
        if !targets.accepts(n) {
            continue;
        }
        // One audible change, even for long selections. Prefer a sustained
        // note, then a stronger attack, then the earliest matching note.
        let key = ((duration * 1000.).round() as u32, n.velocity);
        if rank.is_none_or(|old| key > old) {
            rank = Some(key);
            best = Some((n, start, duration, cents));
        }
    }
    let (n, start, duration, cents) = best?;
    let time = (duration / 4.).min(0.100);
    // Ease in and out in wall time. Store relative tick positions so the
    // ordinary bend editor can still move or resize this note.
    let points = std::array::from_fn(|i| {
        let u = i as f64 / (POINTS - 1) as f64;
        let at = if i == 0 {
            0.
        } else {
            (clock.tick_at(start + u * time) - f64::from(n.start)) / f64::from(n.duration)
        };
        Bend {
            at,
            cents: cents * (1. - u * u * (3. - 2. * u)),
        }
    });
    Some(Approach {
        note: n.id,
        start_cents: cents,
        arrival_ms: time * 1000.,
        edits: [Curve {
            track,
            ids: [n.id],
            points,
        }],
    })
}
