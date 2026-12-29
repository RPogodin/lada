//! Expression editing. Compute once per onset to keep chords together and
//! constrain timing to non-overlapping neighbourhoods of the original onsets.
use crate::{
    Result, edit,
    music::{Note, Project},
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    pub track: u32,
    /// Omit to shape this entire track.
    pub ids: Option<Vec<u32>>,
    /// Add to note velocity at first, middle and last onset. Linear between points. Each -126..126.
    pub dynamics: Option<[i16; 3]>,
    /// Multiply duration by 0.05..2, default 1.
    pub gate: Option<f64>,
    /// Use the distance to the next selected onset as the base duration, except at the last onset.
    pub legato: Option<bool>,
    /// Timing variation in ticks, 0..240 per chord. Never reorders selected attacks.
    pub timing: Option<u32>,
    /// Extra velocity variation up to 32 per note.
    pub touch: Option<u8>,
    /// Repeating the same edit on the same input makes the same take.
    pub seed: Option<u32>,
}

// Two bounded uniform draws. Their difference favours subtle changes.
fn variation(state: &mut u32, limit: u32) -> i32 {
    let mut draw = || {
        *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        ((u64::from(*state) * (u64::from(limit) + 1)) >> 32) as i32
    };
    draw() - draw()
}
impl Shape {
    fn selection(&self, p: &Project) -> Result<HashSet<u32>> {
        let t = p.track(self.track)?;
        let ids = match &self.ids {
            Some(ids) => edit::ids_checked(t, ids)?,
            None => t.notes.iter().map(|n| n.id).collect(),
        };
        if ids.is_empty() {
            return Err("Выберите хотя бы одну ноту".into());
        }
        Ok(ids)
    }
    pub(crate) fn apply(&self, p: &mut Project) -> Result<()> {
        let dynamics = self.dynamics.unwrap_or([0; 3]);
        let timing = self.timing.unwrap_or(0);
        let touch = self.touch.unwrap_or(0);
        let gate = self.gate.unwrap_or(1.);
        if dynamics.iter().any(|d| !(-126..=126).contains(d))
            || !(0.05..=2.).contains(&gate)
            || timing > 240
            || touch > 32
        {
            return Err("Проверьте параметры фразировки. Допустимая длина 5–200%, разброс времени до 240 тиков, силы до 32.".into());
        }
        let ids = self.selection(p)?;
        let end = p.length();
        let mut rand = self.seed.unwrap_or(1);
        let t = p.track_mut(self.track)?;
        let mut notes: Vec<_> = t.notes.iter_mut().filter(|n| ids.contains(&n.id)).collect();
        notes.sort_unstable_by_key(|n| (n.start, n.id));
        let mut onsets: Vec<_> = notes.iter().map(|n| n.start).collect();
        onsets.dedup();
        let first = onsets[0];
        let span = (onsets[onsets.len() - 1] - first).max(1);
        let shifted: Vec<_> = onsets
            .iter()
            .enumerate()
            .map(|(i, &pos)| {
                // Half-open midpoint cuts reserve at least one tick for each
                // attack, even in a cluster of consecutive one-tick positions.
                let lo = if i == 0 {
                    0
                } else {
                    (onsets[i - 1] + pos) / 2 + 1
                };
                let hi = onsets.get(i + 1).map_or(end - 1, |&next| (pos + next) / 2);
                pos.saturating_add_signed(variation(&mut rand, timing))
                    .clamp(lo, hi)
            })
            .collect();

        let mut i = 0;
        for n in notes {
            if n.start != onsets[i] {
                i += 1;
            }
            let x = (n.start - first) as f64 / span as f64 * 2.;
            let k = usize::from(x > 1.);
            let d = dynamics[k] as f64 + (dynamics[k + 1] - dynamics[k]) as f64 * (x - k as f64);
            n.start = shifted[i];
            let base = if self.legato == Some(true) && i + 1 < onsets.len() {
                shifted[i + 1] - shifted[i]
            } else {
                n.duration
            };
            n.duration = ((base as f64 * gate).round() as u32).clamp(1, end - n.start);
            n.velocity =
                (i32::from(n.velocity) + d.round() as i32 + variation(&mut rand, touch as u32))
                    .clamp(1, 127) as u8;
        }
        Ok(())
    }

    /// Build the same proposal as the edit endpoint. A bounded display sample
    /// keeps the native bridge fast even for a whole, very large selection.
    pub(crate) fn compare(&self, p: &Project) -> Result<Comparison> {
        let ids = self.selection(p)?;
        let candidate = edit::edited(p, vec![edit::Edit::Shape(self.clone())])?;
        let by_id: HashMap<_, _> = candidate
            .track(self.track)?
            .notes
            .iter()
            .filter(|n| ids.contains(&n.id))
            .map(|n| (n.id, n))
            .collect();
        let mut from = p.length();
        let mut end = 0;
        let mut rows = Vec::new();
        let stride = ids.len().div_ceil(480);
        let mut changed = 0;
        let mut lowest = 127;
        let mut highest = 1;
        for (i, n) in p
            .track(self.track)?
            .notes
            .iter()
            .filter(|n| ids.contains(&n.id))
            .enumerate()
        {
            let dest = by_id[&n.id];
            changed += usize::from(n != dest);
            lowest = lowest.min(dest.velocity);
            highest = highest.max(dest.velocity);
            from = from.min(n.start.min(dest.start));
            end = end.max(n.end().max(dest.end()));
            if i % stride != 0 && i + 1 != ids.len() {
                continue;
            }
            let row = |v: &Note| [v.start, v.duration, u32::from(v.velocity)];
            rows.push([row(n), row(dest)]);
        }
        let to = end.min(p.after(from, 12.));
        let report = json!({"rows":rows,"from":from,"to":to,"end":end,"seconds":p.seconds_between(from,to),
            "lowest":lowest,"highest":highest,"total":ids.len(),"changed":changed});
        Ok(Comparison {
            candidate,
            ids,
            from,
            to,
            report,
        })
    }
}

pub(crate) struct Comparison {
    pub candidate: Project,
    pub ids: HashSet<u32>,
    pub from: u32,
    pub to: u32,
    pub report: Value,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::edited;
    use serde_json::from_value;

    fn example() -> Project {
        edited(&Project::blank(),from_value(json!([{"op":"write","track":1,"notes":[
            {"start":0,"duration":250,"step":1,"velocity":60,"fine":-0.18,"bend":[{"at":0.4,"cents":12.6}]},
            {"start":0,"duration":600,"step":2,"velocity":103},
            {"start":250,"duration":80,"step":-2,"velocity":118},
            {"start":500,"duration":400,"step":3,"velocity":50},
            {"start":501,"duration":10,"step":-4,"velocity":32}
        ]}])).unwrap()).unwrap()
    }
    #[test]
    fn dynamics_gate_and_chords() {
        let before = example();
        let after=edited(&before,from_value(json!([{"op":"shape","track":1,"ids":[1,2,3,4],"legato":true,"gate":0.8,"dynamics":[-5,20,7]}])).unwrap()).unwrap();
        let n = &after.tracks[0].notes;
        let old = &before.tracks[0].notes;
        assert_eq!(
            n.iter()
                .map(|n| (n.duration, n.velocity))
                .collect::<Vec<_>>(),
            vec![(200, 55), (200, 98), (200, 127), (320, 57), (10, 32)]
        );
        assert_eq!(old[0].bend, n[0].bend);
        assert_eq!(old[0].fine, n[0].fine);
        assert_eq!(n[4], old[4]);
    }
    #[test]
    fn reproducible_and_ordered() {
        let p = example();
        for seed in 0..128 {
            let shape: Shape =
                from_value(json!({"track":1,"legato":true,"timing":240,"touch":32,"seed":seed}))
                    .unwrap();
            let cmp = shape.compare(&p).unwrap();
            let result = edited(&p, vec![edit::Edit::Shape(shape)]).unwrap();
            assert_eq!(cmp.candidate, result);
            let ns = &result.tracks[0].notes;
            assert_eq!(ns[0].start, ns[1].start);
            for (a, b) in [(0, 2), (1, 2), (2, 3), (3, 4)] {
                assert!(ns[a].start < ns[b].start);
                assert_eq!(ns[a].end(), ns[b].start);
            }
            assert_eq!(
                ns.iter().map(|n| n.id).collect::<Vec<_>>(),
                vec![1, 2, 3, 4, 5]
            );
        }
    }
    #[test]
    fn invalid_or_empty_selection_rejected() {
        let p = example();
        for item in [
            json!({"ids":[]}),
            json!({"ids":[3,3]}),
            json!({"ids":[33]}),
            json!({"dynamics":[0,-127,0]}),
            json!({"gate":0}),
            json!({"timing":241}),
            json!({"touch":33}),
        ] {
            let mut item = item;
            item["op"] = json!("shape");
            item["track"] = json!(1);
            assert!(edited(&p, from_value(json!([item])).unwrap()).is_err());
        }
    }
}
