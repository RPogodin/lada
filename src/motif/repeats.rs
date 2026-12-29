//! Find repetitions within the user's score. A voice is a line of attacks:
//! for a chordal passage try the upper and lower boundaries separately.
//! Search costs are bounded by O(notes * motif length) plus one ranking sort.
use super::{LIMIT, Plan, cents};
use crate::{Result, edit, music::*};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Exact,
    Transposed,
    #[default]
    Similar,
    Mirror,
}
#[derive(Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Find {
    pub mode: Option<Mode>,
    pub stretch: Option<bool>,
    pub track: Option<u32>,
    pub offset: Option<usize>,
    pub limit: Option<usize>,
}

#[derive(Clone, Copy)]
struct Attack<'a> {
    n: &'a Note,
    pitch: f64,
    source: bool,
}
impl<'a> Attack<'a> {
    fn new(p: &Project, n: &'a Note, source: bool) -> Self {
        Self {
            n,
            pitch: cents(p, n, n.start),
            source,
        }
    }
}
struct Line<'a> {
    track: u32,
    lower: bool,
    notes: Vec<Attack<'a>>,
}
fn lines<'a>(p: &'a Project, t: &'a Track, ids: &HashSet<u32>) -> Vec<Line<'a>> {
    let mut notes: Vec<_> = t
        .notes
        .iter()
        .map(|n| Attack::new(p, n, ids.contains(&n.id)))
        .collect();
    notes.sort_unstable_by(|a, b| {
        a.n.start
            .cmp(&b.n.start)
            .then(a.pitch.total_cmp(&b.pitch))
            .then(a.n.id.cmp(&b.n.id))
    });
    let mut high = vec![];
    let mut low = vec![];
    let mut split = false;
    for group in notes.chunk_by(|a, b| a.n.start == b.n.start) {
        high.push(*group.last().unwrap());
        low.push(group[0]);
        split |= group.len() > 1;
    }
    let mut result = vec![Line {
        track: t.id,
        lower: false,
        notes: high,
    }];
    if split {
        result.push(Line {
            track: t.id,
            lower: true,
            notes: low,
        });
    }
    result
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Fit {
    pub score: f64,
    pub stretch: f64,
    pub shift_cents: f64,
    pub pitch_rms_cents: f64,
    pub max_pitch_cents: f64,
    pub rhythm_rms_percent: f64,
}
fn round(n: f64) -> f64 {
    (n * 1000.).round() / 1000.
}
fn relative_error(target: f64, actual: f64) -> f64 {
    // Symmetric for an early/late onset, bounded even for one-tick notes.
    (actual - target).abs() / actual.max(target)
}

fn compare(
    source: &[Attack<'_>],
    candidate: &[Attack<'_>],
    mode: Mode,
    stretch: bool,
) -> Option<Fit> {
    let s0 = source[0];
    let c0 = candidate[0];
    let shift = c0.pitch - s0.pitch;
    let last = source.len() - 1;
    let factor = if stretch {
        (candidate[last].n.start - c0.n.start) as f64 / (source[last].n.start - s0.n.start) as f64
    } else {
        1.
    };
    if !(0.25..=4.).contains(&factor) || candidate.iter().any(|a| a.source) {
        return None;
    }
    let sign = if mode == Mode::Mirror { -1. } else { 1. };
    let exact = mode == Mode::Exact;
    let strict = matches!(mode, Mode::Transposed | Mode::Exact);
    let tolerance = if stretch && (factor - 1.).abs() > 1e-10 {
        1.00001
    } else {
        0.
    };
    let mut pitch = 0.;
    let mut max_pitch = 0f64;
    let mut timing = 0.;
    let mut length = 0.;
    for (i, (a, b)) in source.iter().zip(candidate).enumerate() {
        if exact && (a.n.step != b.n.step || a.n.fine != b.n.fine || a.n.bend != b.n.bend) {
            return None;
        }
        let delta = (b.pitch - c0.pitch) - sign * (a.pitch - s0.pitch);
        let duration = a.n.duration as f64 * factor;
        let actual = b.n.duration as f64;
        if strict
            && (delta.abs() > 0.5
                || (duration - actual).abs() > tolerance
                || (((a.n.start - s0.n.start) as f64) * factor - (b.n.start - c0.n.start) as f64)
                    .abs()
                    > tolerance)
        {
            return None;
        }
        pitch += delta * delta;
        max_pitch = max_pitch.max(delta.abs());
        length += relative_error(duration, actual).powi(2);
        if i > 0 {
            let ideal = (a.n.start - source[i - 1].n.start) as f64 * factor;
            let found = (b.n.start - candidate[i - 1].n.start) as f64;
            timing += relative_error(ideal, found).powi(2);
        }
    }
    let pitch_rms = (pitch / last as f64).sqrt();
    let rhythm_rms = (timing / last as f64).sqrt();
    let length_rms = (length / source.len() as f64).sqrt();
    let score = 100.
        * (0.62 / (1. + (pitch_rms / 135.).powi(2))
            + 0.28 / (1. + (rhythm_rms / 0.32).powi(2))
            + 0.1 / (1. + (length_rms / 0.45).powi(2)));
    if !strict && (score < 62. || pitch_rms > 165. || rhythm_rms > 0.43) {
        return None;
    }
    Some(Fit {
        score: round(score),
        stretch: factor,
        shift_cents: round(shift),
        pitch_rms_cents: round(pitch_rms),
        max_pitch_cents: round(max_pitch),
        rhythm_rms_percent: round(rhythm_rms * 100.),
    })
}
#[derive(Serialize, Debug)]
pub struct Phrase {
    pub track: u32,
    pub from: u32,
    pub to: u32,
    pub ids: Vec<u32>,
}
impl Phrase {
    fn of(track: u32, notes: &[Attack<'_>]) -> Self {
        Self {
            track,
            from: notes[0].n.start,
            to: notes.iter().map(|v| v.n.end()).max().unwrap(),
            ids: notes.iter().map(|n| n.n.id).collect(),
        }
    }
}
#[derive(Serialize, Debug)]
pub struct Hit {
    #[serde(flatten)]
    pub phrase: Phrase,
    pub lower: bool,
    #[serde(flatten)]
    pub fit: Fit,
}
pub struct Matches {
    pub source: Phrase,
    pub found: Vec<Hit>,
    mode: Mode,
    stretch: bool,
}
impl Matches {
    pub fn page(&self, options: &Find) -> Value {
        let start = options.offset.unwrap_or_default().min(self.found.len());
        let end = (start + options.limit.unwrap_or(8).min(32)).min(self.found.len());
        let mut counts = BTreeMap::new();
        for hit in &self.found {
            *counts.entry(hit.phrase.track).or_insert(0usize) += 1;
        }
        json!({"committed":false,"mode":self.mode,"stretch":self.stretch,"source":self.source,
            "count":self.found.len(),"counts_by_track":counts,"matches":&self.found[start..end],
            "next_offset":(end<self.found.len() && end>start).then_some(end),
            "interpretation":"Ranked disjoint note IDs in onset order. Excludes source notes. Chords use top or lower voice. shift_cents compares first attacks, stretch multiplies timing. In similar or mirror mode the score weights relative pitch 62%, onset spacing 28%, duration 10%. Muted tracks included."
        })
    }
}
impl Find {
    pub fn search(&self, p: &Project, plan: &Plan) -> Result<Matches> {
        if !plan.pin.is_empty()
            || plan.amount.is_some()
            || plan.seed != 0
            || plan.in_scale
            || plan.at.is_some()
            || plan.style.is_some()
        {
            return Err("Для поиска укажите в motif только track и при необходимости ids".into());
        }
        if let Some(id) = self.track {
            p.track(id)?;
        }
        let source = p.track(plan.track)?;
        let ids = if let Some(ids) = &plan.ids {
            edit::ids_checked(source, ids)?
        } else {
            source.notes.iter().map(|n| n.id).collect()
        };
        let width = ids.len();
        if !(2..=LIMIT).contains(&width) {
            return Err(format!("Выберите от 2 до {LIMIT} нот одной мелодии"));
        }
        let mut query: Vec<_> = source
            .notes
            .iter()
            .filter(|n| ids.contains(&n.id))
            .map(|n| Attack::new(p, n, true))
            .collect();
        query.sort_unstable_by_key(|v| v.n.start);
        if query.windows(2).any(|w| w[0].n.start == w[1].n.start) {
            return Err("Для поиска выберите одну ноту на каждое начало".into());
        }
        let mode = self.mode.unwrap_or_default();
        let stretch = mode != Mode::Exact && self.stretch.unwrap_or(true);
        let voices: Vec<_> = p
            .tracks
            .iter()
            .filter(|t| self.track.is_none_or(|id| t.id == id))
            .flat_map(|t| lines(p, t, &ids))
            .collect();
        let mut candidates = vec![];
        for (i, v) in voices.iter().enumerate() {
            for (j, window) in v.notes.windows(width).enumerate() {
                if let Some(fit) = compare(&query, window, mode, stretch) {
                    candidates.push((fit, window[0].n.start, i, j));
                }
            }
        }
        candidates.sort_unstable_by(|(a, t, i, j), (b, u, k, l)| {
            b.score
                .total_cmp(&a.score)
                .then(a.max_pitch_cents.total_cmp(&b.max_pitch_cents))
                .then(t.cmp(u))
                .then(i.cmp(k))
                .then(j.cmp(l))
        });
        let mut used = ids;
        let mut found = vec![];
        for (fit, _, i, j) in candidates {
            let v = &voices[i];
            let line = &v.notes[j..j + width];
            if line.iter().any(|n| used.contains(&n.n.id)) {
                continue;
            }
            let phrase = Phrase::of(v.track, line);
            used.extend(phrase.ids.iter().copied());
            found.push(Hit {
                phrase,
                fit,
                lower: v.lower,
            });
        }
        Ok(Matches {
            source: Phrase::of(plan.track, &query),
            found,
            mode,
            stretch,
        })
    }
}

#[cfg(test)]
mod tests;
