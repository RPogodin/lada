//! Inspect a chord or balance a phrase. Both operations preserve complete
//! pitch contours and keep an explicit reference voice.
pub mod map;
pub mod phrase;
use crate::{Result, edit, music::*, tuning};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// ID of a sounding note other than the anchor.
    pub note: u32,
    /// Optional frequency ratio in 1/1..2/1. Its closest octave is used.
    pub ratio: Option<String>,
}
#[derive(Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub revision: u64,
    /// Tick, including held notes.
    pub at: u32,
    /// Single chord only. Fixed note ID, default lowest.
    pub anchor: Option<u32>,
    /// Single chord only. Default all but anchor.
    pub targets: Option<Vec<Target>>,
    /// 0..1, default 1.
    pub strength: Option<f64>,
    /// Single chord only.
    pub include_muted: Option<bool>,
    pub to: Option<u32>,
    pub track: Option<u32>,
    pub anchor_track: Option<u32>,
    pub prime: Option<u8>,
    pub max_cents: Option<f64>,
    pub draft_id: Option<String>,
    pub steps: Option<Vec<i32>>,
    pub unit: Option<u32>,
    pub reference_step: Option<i32>,
}
#[derive(Clone, Copy)]
struct Spelling {
    a: i32,
    b: i32,
    octave: i32,
    error: f64,
}
fn gcd(mut a: i32, mut b: i32) -> i32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}
impl Spelling {
    fn new(gap: f64, a: i32, b: i32) -> Self {
        let d = gcd(a, b);
        let a = a / d;
        let b = b / d;
        let delta = gap - 1200. * (a as f64 / b as f64).log2();
        let octave = (delta / 1200.).round() as i32;
        Self {
            a,
            b,
            octave,
            error: delta - octave as f64 * 1200.,
        }
    }
    fn nearest(gap: f64, custom: Option<&str>) -> Result<Self> {
        if let Some(text) = custom {
            let msg = "Укажите дробь от 1/1 до 2/1 с числами 1…4096";
            let (a, b) = text.split_once('/').ok_or(msg)?;
            let a = a.parse::<i32>().map_err(|_| msg)?;
            let b = b.parse::<i32>().map_err(|_| msg)?;
            if !(1..=4096).contains(&a) || !(1..=4096).contains(&b) || a < b || a > 2 * b {
                return Err(msg.into());
            }
            return Ok(Self::new(gap, a, b));
        }
        Ok(tuning::RATIOS
            .iter()
            .map(|&(a, b)| Self::new(gap, a, b))
            .min_by(|a, b| {
                a.error
                    .abs()
                    .total_cmp(&b.error.abs())
                    .then(a.octave.abs().cmp(&b.octave.abs()))
            })
            .unwrap())
    }
    fn integers(self) -> (i32, i32) {
        let a = self.a << self.octave.max(0);
        let b = self.b << (-self.octave).max(0);
        let d = gcd(a, b);
        (a / d, b / d)
    }
}
/// At the start or end of a stroke, consider a small nudge to a simple
/// interval above the lowest audible voice on a different track.
pub(crate) fn bass_correction(p: &Project, track: u32, tick: u32, cents: f64) -> f64 {
    let bass = p
        .tracks
        .iter()
        .filter(|t| {
            t.id != track
                && t.gain > 0.
                && p.audible(t)
                && t.automation.at(crate::automation::Lane::Expression, tick) > 0.
        })
        .flat_map(|t| t.notes.iter())
        .filter(|n| {
            n.start <= tick
                && n.end() > tick
                && crate::modulation::Axis::Level
                    .value(&n.modulation, (tick - n.start) as f64 / n.duration as f64)
                    > 0.
        })
        .map(|n| p.cents(n.step) + n.fine + n.bend_at_tick(tick))
        .min_by(f64::total_cmp);
    let Some(low) = bass.filter(|low| *low <= cents) else {
        return 0.;
    };
    let error = tuning::RATIOS
        .into_iter()
        .filter(|(a, b)| {
            [2, 3, 5, 7].into_iter().fold(*a * *b, |mut value, prime| {
                while value % prime == 0 {
                    value /= prime;
                }
                value
            }) == 1
        })
        .map(|(a, b)| Spelling::new(cents - low, a, b).error)
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        .unwrap_or(0.);
    if error.abs() <= 22. { -error } else { 0. }
}

/// Shift a note by a constant offset. Keep its original step label where
/// possible. If already near the fine control limit, respell on this grid.
fn offset(n: &Note, grid: crate::temperament::Grid, adjustment: f64) -> Option<Note> {
    let mut m = n.clone();
    m.fine += adjustment;
    if m.fine.abs() > 100. {
        let step = grid.snap(grid.cents(m.step) + m.fine);
        m.fine -= grid.cents(step) - grid.cents(m.step);
        m.step = step;
    }
    (m.fine.abs() <= 100.).then_some(m)
}
pub fn inspect(p: &Project, q: &Query) -> Result<Value> {
    if q.steps.is_some() || q.unit.is_some() || q.reference_step.is_some() {
        return Err("Для карты созвучий нужны ступени и отдельный запрос".into());
    }
    if q.to.is_some()
        || q.track.is_some()
        || q.anchor_track.is_some()
        || q.prime.is_some()
        || q.max_cents.is_some()
    {
        return Err("Для настройки фразы укажите её границы at и to".into());
    }
    let at = q.at;
    let strength = q.strength.unwrap_or(1.);
    if !(0.0..=1.0).contains(&strength) || at >= p.length() {
        return Err("Позиция должна быть в проекте, степень коррекции от 0 до 1".into());
    }
    let mut prev = None;
    let mut next = None;
    let mut notes = vec![];
    let mut targets = HashMap::new();
    if let Some(requests) = &q.targets {
        if requests.len() > MAX_VOICES {
            return Err("Слишком много нот в аккорде".into());
        }
        for v in requests {
            if targets.insert(v.note, v.ratio.as_deref()).is_some() {
                return Err("Повторная нота в списке".into());
            }
        }
    }
    for t in &p.tracks {
        if !q.include_muted.unwrap_or(false) && !p.audible(t) {
            continue;
        }
        for n in &t.notes {
            if n.start > at {
                next = Some(next.unwrap_or(u32::MAX).min(n.start));
                continue;
            }
            if n.start < at {
                prev = Some(prev.unwrap_or(0u32).max(n.start));
            }
            if n.end() > at {
                notes.push((p.frequency_at(n, at), t, n));
            }
        }
    }
    notes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.id.cmp(&b.2.id)));
    let anchor = if let Some(id) = q.anchor {
        Some(
            notes
                .iter()
                .find(|r| r.2.id == id)
                .ok_or("Опорная нота не звучит в этот момент")?,
        )
    } else {
        notes.first()
    };
    let mut voices = vec![];
    let mut revised: BTreeMap<u32, Vec<Note>> = BTreeMap::new();
    let mut blocked = 0;
    let mut changed = 0;
    if let Some(&(base, _, root)) = anchor {
        for &(f, t, n) in &notes {
            let fixed = root.id == n.id;
            let specified = targets.remove(&n.id);
            if fixed && specified.is_some() {
                return Err("Опорную ноту нельзя поправлять относительно самой себя".into());
            }
            let selected = !fixed && (q.targets.is_none() || specified.is_some());
            let cents = 1200. * (f / base).log2();
            let ratio = Spelling::nearest(cents, specified.flatten())?;
            let (a, b) = ratio.integers();
            let correction = if selected {
                -strength * ratio.error
            } else {
                0.
            };
            let replacement = offset(n, p.grid(), correction);
            let possible = replacement.is_some();
            if selected && correction.abs() > 0.000001 {
                if let Some(m) = replacement {
                    revised.entry(t.id).or_default().push(m);
                    changed += 1;
                } else {
                    blocked += 1;
                }
            }
            let partial_base = base * a as f64;
            let partial_voice = f * b as f64;
            let gap = if partial_base.max(partial_voice) <= 20_000. {
                Some((partial_base - partial_voice).abs())
            } else {
                None
            };
            voices.push(json!({
                "track":t.id,"note":n.id,"name":t.name,"step":n.step,"hz":f,"audible":p.audible(t),
                "cents_from_anchor":cents,"anchor":fixed,"selected":selected,"curved":!n.bend.is_empty(),
                "ratio":format!("{}/{}",ratio.a,ratio.b),"octaves":ratio.octave,
                "frequency_ratio":format!("{a}/{b}"),"error_cents":ratio.error,"partial_gap_hz":gap,
                "correction_cents":correction,"possible":possible,"corrected_hz":if possible {Some(f*(correction/1200.).exp2())}else{None}
            }));
        }
    }
    if !targets.is_empty() {
        return Err("Часть указанных нот не звучит в этот момент".into());
    }
    let edits: Vec<_> = revised
        .into_iter()
        .map(|(track, notes)| json!({"op":"revise","track":track,"notes":notes}))
        .collect();
    Ok(json!({
        "revision":q.revision,"at":at,"previous":prev,"next":next,"anchor":anchor.map(|r|r.2.id),
        "voices":voices,"changed":changed,"blocked":blocked,"edits":edits,"committed":false,
        "interpretation":"Pitch at this tick includes note bends, before instrument modulation. Fraction is octave-shifted near the current interval. Positive error means sharp. Partial gap is a theoretical harmonic difference below 20 kHz. Edits shift the complete note by a constant amount. Blocked voices cannot be represented and are omitted."
    }))
}
/// A two-second chord with the instantaneous pitches held. Time-varying
/// oscillators keep their patch articulation; all note-level curves are frozen.
pub fn hold(p: &Project, q: &Query, corrected: bool) -> Result<Project> {
    let info = inspect(p, q)?;
    if info["anchor"].is_null() {
        return Err("В этом месте нет звучащих нот".into());
    }
    let mut out = if corrected && info["changed"] != 0 {
        edit::edited(
            p,
            serde_json::from_value(info["edits"].clone()).map_err(|e| e.to_string())?,
        )?
    } else {
        p.clone()
    };
    freeze(&mut out, q.at, q.include_muted == Some(true), 4 * PPQ);
    out.sort();
    out.validate()?;
    Ok(out)
}

fn freeze(out: &mut Project, at: u32, include_muted: bool, duration: u32) {
    use crate::{automation::Lane, modulation::Control};
    out.bpm = 120.;
    out.tempo.clear();
    out.bars = 1;
    out.markers.clear();
    out.beats_per_bar = 4;
    out.loop_on = false;
    out.loop_start = 0;
    out.loop_end = 4 * PPQ;
    for t in &mut out.tracks {
        t.gain *= t.automation.at(Lane::Expression, at) as f32;
        t.pan = (t.pan + t.automation.at(Lane::Pan, at) as f32).clamp(-1., 1.);
        t.automation = Default::default();
        if include_muted {
            t.solo = false;
            t.mute = false;
        }
        t.notes.retain(|n| n.start <= at && n.end() > at);
        for n in &mut t.notes {
            let bend = n.bend_at_tick(at);
            let phase = (at - n.start) as f64 / n.duration as f64;
            for axis in crate::modulation::Axis::ALL {
                let value = axis.value(&n.modulation, phase);
                let lane = axis.write(&mut n.modulation);
                if !lane.is_empty() {
                    *lane = vec![Control { at: 0., value }];
                }
            }
            n.start = 0;
            n.duration = duration;
            n.bend = if bend == 0. {
                vec![]
            } else {
                vec![Bend {
                    at: 0.,
                    cents: bend,
                }]
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn triad() -> Project {
        let mut p = Project::blank();
        p.edo = 12;
        p.tracks.push(Track::new(2, "Top".into(), 32));
        p.next_track = 3;
        let plan = json!([{"op":"write","track":1,"notes":[{"start":0,"duration":960,"step":0}]},
          {"op":"write","track":2,"notes":[{"start":120,"duration":960,"step":4,"bend":[{"at":0.0,"cents":12.},{"at":1.0,"cents":-12.}]},{"start":120,"duration":960,"step":7}]}]);
        edit::edited(&p, serde_json::from_value(plan).unwrap()).unwrap()
    }
    fn query() -> Query {
        Query {
            revision: 2,
            at: 600,
            anchor: None,
            targets: None,
            strength: None,
            include_muted: None,
            ..Default::default()
        }
    }
    #[test]
    fn exact_at_tick_preserves_contours() {
        let p = triad();
        let q = query();
        let old = inspect(&p, &q).unwrap();
        assert_eq!(old["voices"][1]["ratio"], "5/4");
        assert!((old["voices"][1]["error_cents"].as_f64().unwrap() - 13.686).abs() < 0.001);
        assert_eq!(old["previous"], 120);
        assert_eq!(old["changed"], 2);
        let corrected =
            edit::edited(&p, serde_json::from_value(old["edits"].clone()).unwrap()).unwrap();
        assert_eq!(corrected.tracks[0], p.tracks[0]);
        assert_eq!(corrected.tracks[1].notes[0].bend, p.tracks[1].notes[0].bend);
        let study = inspect(&corrected, &q).unwrap();
        assert_eq!(study["changed"], 0);
        for (i, target) in [440., 550., 660.].iter().enumerate() {
            assert!((study["voices"][i]["hz"].as_f64().unwrap() - target).abs() < 1e-8);
        }
        hold(&p, &q, true).unwrap().validate().unwrap();
    }
    #[test]
    fn anchors_subsets_octaves_and_muted_notes() {
        let mut p = triad();
        let mut q = query();
        q.anchor = Some(3);
        q.targets = Some(vec![Target {
            note: 1,
            ratio: Some("4/3".into()),
        }]);
        let result = inspect(&p, &q).unwrap();
        assert_eq!(result["voices"][0]["frequency_ratio"], "2/3");
        assert_eq!(result["changed"], 1);
        assert_eq!(result["edits"][0]["track"], 1);
        p.tracks[1].mute = true;
        assert!(inspect(&p, &q).is_err());
        q.include_muted = Some(true);
        assert_eq!(
            inspect(&p, &q).unwrap()["voices"].as_array().unwrap().len(),
            3
        );
        q.targets = Some(vec![Target {
            note: 3,
            ratio: None,
        }]);
        assert!(inspect(&p, &q).is_err());
        q.at = p.length();
        assert!(inspect(&p, &q).is_err());
    }
}
