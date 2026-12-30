//! Compare shifts around the third and seventh, a pitch approach or
//! a neighbour tone. Protect chord voices and the rest of the line.
use super::{Choice, approach, choices, focus, neighbor};
use crate::{
    Result,
    edit::{Edit, ids_checked},
    music::{Note, Project},
    shift::Shift,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub track: u32,
    pub ids: Vec<u32>,
    /// Reference track with a single held bass note per melody note.
    pub bass_track: Option<u32>,
    /// Change just this selected note. Try five_notes.focus.note.
    pub focus_id: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct Variation {
    pub id: &'static str,
    pub changed: usize,
    /// Only show intervals that actually move in this phrase, in root-relative cents.
    pub intervals: Vec<[f64; 2]>,
    /// A compact transaction ready for edit(dry_run=true). Do not reconstruct
    /// a note from a printed score, where some expression data may be omitted.
    pub edits: Vec<Movement>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "op", rename = "shift")]
pub struct Movement {
    pub track: u32,
    pub ids: Vec<u32>,
    pub steps: i32,
}

impl Movement {
    fn into_edit(self) -> Edit {
        Edit::Shift(Shift {
            track: self.track,
            ids: self.ids,
            steps: Some(self.steps),
            ..Default::default()
        })
    }
}

impl Variation {
    pub(crate) fn into_edits(self) -> Vec<Edit> {
        self.edits.into_iter().map(Movement::into_edit).collect()
    }
}

pub(crate) struct Comparison {
    pub variations: Vec<Variation>,
    pub approach: Option<approach::Approach>,
    pub neighbor: Option<neighbor::Neighbor>,
    bass: Option<(u32, usize)>,
    focus: Option<focus::Focus>,
}

impl Comparison {
    pub(crate) fn attach(self, sets: &mut serde_json::Value) {
        sets["variations"] = serde_json::json!(self.variations);
        if let Some(target) = self.focus {
            sets["focus"] = serde_json::json!(target);
        }
        if let Some((track, covered)) = self.bass {
            sets["bass"] = serde_json::json!({"track":track,"covered":covered});
        }
        if let Some(approach) = self.approach {
            sets["approach"] = serde_json::json!(approach);
        }
        if let Some(neighbor) = self.neighbor {
            sets["neighbor"] = serde_json::json!(neighbor);
        }
    }

    pub(crate) fn edits(self, id: &str) -> Option<Vec<Edit>> {
        if id == "approach" {
            return self.approach.map(|a| vec![a.into_edit()]);
        }
        if id == "neighbor" {
            let [movement] = self.neighbor?.edits;
            return Some(vec![movement.into_edit()]);
        }
        self.variations
            .into_iter()
            .find(|v| v.id == id)
            .map(Variation::into_edits)
    }
}

// A dense grid can distinguish 6/5 from 300 cents and 5/4 from 400.
// Include the rows between the nearest endpoints of each interval family.
// These are listening choices, not a classification of all tunings.
fn role_map(grid: crate::temperament::Grid, tonic: i32, choices: &[Choice]) -> Vec<Option<usize>> {
    let mut role = vec![None; grid.rows as usize];
    let row = |cents| {
        if grid.temperament.is_some() {
            grid.nearest(grid.cents(tonic) + cents) - tonic
        } else {
            grid.nearest(cents)
        }
    };
    for (from, to, index) in [
        (1200. * (7_f64 / 6.).log2(), 400., 1),
        (1200. * (7_f64 / 4.).log2(), 1200. * (9_f64 / 5.).log2(), 4),
    ] {
        for step in row(from).max(1)..=row(to).min(grid.rows - 1) {
            role[step as usize] = Some(index);
        }
    }
    for choice in choices {
        for i in [1, 4] {
            role[choice.steps[i] as usize] = Some(i);
        }
    }
    for choice in choices {
        for i in [0, 2, 3] {
            role[choice.steps[i] as usize] = None;
        }
    }
    role
}

pub(super) const MAX_MOVE: f64 = 100. + 1e-7;

pub(super) fn possible(grid: crate::temperament::Grid, tonic: i32) -> bool {
    let Ok(set) = choices(grid, tonic) else {
        return false;
    };
    if set.choices.len() < 2 {
        return false;
    }
    role_map(grid, tonic, &set.choices)
        .into_iter()
        .enumerate()
        .any(|(s, role)| {
            let Some(role) = role else {
                return false;
            };
            let s = s as i32;
            set.choices.iter().any(|choice| {
                let target = choice.steps[role];
                target != s
                    && (grid.cents(tonic + target) - grid.cents(tonic + s)).abs() <= MAX_MOVE
            })
        })
}

impl Selection {
    pub fn variations(&self, p: &Project, tonic: i32) -> Result<Vec<Variation>> {
        Ok(self.compare(p, tonic)?.variations)
    }

    pub(crate) fn compare(&self, p: &Project, tonic: i32) -> Result<Comparison> {
        self.compare_at(p, tonic, &p.clock())
    }

    pub(crate) fn compare_at(
        &self,
        p: &Project,
        tonic: i32,
        clock: &crate::tempo::Clock,
    ) -> Result<Comparison> {
        let t = p.track(self.track)?;
        if self.ids.is_empty() {
            return Err("Выберите ноты мелодии".into());
        }
        let selected = ids_checked(t, &self.ids)?;
        let base = super::templates(p.grid(), tonic)?.choices;
        let mut notes: Vec<_> = t.notes.iter().collect();
        notes.sort_unstable_by_key(|n| (n.start, n.step, n.id));
        let mut end = 0;
        // Test the furthest preceding release, not just the preceding note.
        // A held bass can outlive several short notes on the same track.
        let mut line = Vec::new();
        let mut previous_single = false;
        for (i, n) in notes.iter().enumerate() {
            let single =
                end <= n.start && notes.get(i + 1).is_none_or(|next| n.end() <= next.start);
            end = end.max(n.end());
            if single && selected.contains(&n.id) {
                line.push((i, previous_single));
            }
            previous_single = single;
        }

        let references = if let Some(id) = self.bass_track {
            let at = super::bass::references(p, id, self.track, &notes, &line)?;
            // Keep the original neighbour for approach direction even
            // when only the current note has a steady bass underneath.
            let mut next = at.iter().peekable();
            line.retain(|&(i, _)| next.next_if(|(j, _)| *j == i).is_some());
            at
        } else {
            line.iter().map(|&(i, _)| (i, tonic)).collect()
        };
        let bass = self.bass_track.map(|id| (id, references.len()));
        let mut targets = focus::Targets::new(self.focus_id, notes.len());
        let approach = approach::suggest(p, clock, self.track, &notes, &line, &mut targets);
        let neighbor = neighbor::suggest(p, clock, self, &notes, &line, &mut targets);
        let mut result: Vec<Variation> = vec![];
        // Equal grids share one projection at every root. An unequal
        // grid needs a separate projection for each rotation we use.
        let mut maps = BTreeMap::new();
        let mut eligible = Vec::new();
        for (i, root) in references {
            let old = (notes[i].step - root).rem_euclid(p.edo);
            let key = if p.temperament.is_some() { root } else { tonic };
            if let std::collections::btree_map::Entry::Vacant(slot) = maps.entry(key) {
                let set = super::templates(p.grid(), key)?.choices;
                let roles = role_map(p.grid(), key, &set);
                slot.insert((set, roles));
            }
            if let Some(role) = maps[&key].1[old as usize] {
                eligible.push((i, key, old, role));
            }
        }
        for (index, choice) in base.iter().enumerate() {
            let mut deltas = vec![0; notes.len()];
            for &(i, key, old, role) in &eligible {
                let note = notes[i];
                let target = maps[&key].0[index].steps[role];
                let next = note.step + target - old;
                if (-5 * p.edo..=4 * p.edo).contains(&next)
                    && (p.cents(next) - p.cents(note.step)).abs() <= MAX_MOVE
                {
                    let delta = target - old;
                    // A shift that works in parallel may flatten an interval
                    // by itself. Test each side with its neighbour unchanged.
                    let alone = delta != 0
                        && (i == 0 || keeps_direction(p, notes[i - 1], note, 0, delta))
                        && notes
                            .get(i + 1)
                            .is_none_or(|next| keeps_direction(p, note, next, delta, 0));
                    if alone {
                        targets.offer(i, focus::Change::Shift);
                    }
                    if self.focus_id.is_none() || (alone && targets.accepts(note)) {
                        deltas[i] = delta;
                    }
                }
            }

            retain_contour(p, &notes, &mut deltas);

            let mut intervals = Vec::new();
            let mut groups = BTreeMap::new();
            let mut changed = 0;
            for &(i, root, old, _) in &eligible {
                let delta = deltas[i];
                if delta == 0 {
                    continue;
                }
                let n = notes[i];
                let cents = |s| p.cents(root + s) - p.cents(root);
                intervals.push([cents(old), cents(old + delta)]);
                groups.entry(delta).or_insert_with(Vec::new).push(n.id);
                changed += 1;
            }
            if changed == 0 {
                continue;
            }
            let edits: Vec<_> = groups
                .into_iter()
                .map(|(steps, ids)| Movement {
                    track: self.track,
                    ids,
                    steps,
                })
                .collect();
            if result.iter().any(|other| other.edits == edits) {
                continue;
            }
            intervals.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
            intervals.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-7 && (a[1] - b[1]).abs() < 1e-7);
            result.push(Variation {
                id: choice.id,
                changed,
                intervals,
                edits,
            });
        }
        Ok(Comparison {
            variations: result,
            approach,
            neighbor,
            bass,
            focus: targets.resolve(&notes, clock)?,
        })
    }
}

// A single move might land on the next original pitch, but moving both
// can preserve the interval. Keep the largest set of compatible changes.
// Each suffix needs just two scores, one for each state of its left
// neighbour. A tie favours the earlier change.
fn retain_contour(p: &Project, notes: &[&Note], moves: &mut [i32]) {
    let mut take = vec![[false; 2]; notes.len()];
    let mut rest = [Some(0usize); 2];
    for i in (0..notes.len()).rev() {
        let left = if i == 0 { 0 } else { moves[i - 1] };
        let mut best = [None; 2];
        for (prev, a) in [0, left].into_iter().enumerate() {
            if prev == 1 && a == 0 {
                continue;
            }
            for (shift, b) in [0, moves[i]].into_iter().enumerate() {
                let Some(score) = rest[shift] else { continue };
                if shift == 1 && b == 0 {
                    continue;
                }
                if i > 0 && (a != 0 || b != 0) && !keeps_direction(p, notes[i - 1], notes[i], a, b)
                {
                    continue;
                }
                let total = score + shift;
                if best[prev].is_none_or(|value| total >= value) {
                    best[prev] = Some(total);
                    take[i][prev] = shift == 1;
                }
            }
        }
        rest = best;
    }
    let mut prev = 0;
    for (delta, row) in moves.iter_mut().zip(take) {
        let change = row[prev];
        if !change {
            *delta = 0;
        }
        prev = usize::from(change);
    }
}

// Check both notated rows and the onset with fine tuning and pitch bends.
fn keeps_direction(p: &Project, a: &Note, b: &Note, da: i32, db: i32) -> bool {
    let before = b.step - a.step;
    let after = before + db - da;
    if before != 0 && before.signum() != after.signum() {
        return false;
    }
    let attack = |n: &Note, delta| p.cents(n.step + delta) + n.fine + n.bend_at_tick(n.start);
    let interval = attack(b, 0) - attack(a, 0);
    let next = attack(b, db) - attack(a, da);
    interval.abs() < 1e-7 || next * interval.signum() > 1e-7
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{edit::edited, modulation::Control, music::Bend, temperament::Temperament};
    use serde_json::json;

    fn line(steps: &[i32]) -> (Project, Selection) {
        let mut p = Project::blank();
        p.edo = 24;
        for (i, &step) in steps.iter().enumerate() {
            let id = p.fresh_id().unwrap();
            p.tracks[0].notes.push(Note {
                id,
                step,
                start: i as u32 * 480,
                duration: 480,
                velocity: 80 + i as u8,
                fine: 0.,
                bend: vec![],
                modulation: Default::default(),
            });
        }
        let ids = p.tracks[0].notes.iter().map(|n| n.id).collect();
        p.validate().unwrap();
        (
            p,
            Selection {
                track: 1,
                ids,
                bass_track: None,
                focus_id: None,
            },
        )
    }

    fn with_bass(steps: &[i32], lower: &[i32]) -> (Project, Selection) {
        let (mut p, mut s) = line(steps);
        let mut bass = crate::music::Track::new(2, "Bass".into(), 1);
        for (i, &step) in lower.iter().enumerate() {
            let mut n = p.tracks[0].notes[i].clone();
            n.id = p.fresh_id().unwrap();
            n.step = step;
            bass.notes.push(n);
        }
        p.tracks.push(bass);
        p.next_track = 3;
        p.validate().unwrap();
        s.bass_track = Some(2);
        (p, s)
    }

    #[test]
    fn focus_keeps_the_rest_of_a_repeated_line_and_the_whole_bass() {
        let (p, mut s) = with_bass(&[6, 14, 10, 18], &[-24, -24, -20, -20]);
        s.ids.reverse();
        let all = s.compare(&p, 0).unwrap();
        let target = all.focus.as_ref().unwrap();
        assert_eq!((target.note, target.index, target.count), (3, 3, 4));
        assert_eq!((target.previous, target.next), (Some(2), Some(4)));
        assert_eq!(all.approach.as_ref().unwrap().note, 4);
        s.focus_id = Some(3);
        let one = s.compare(&p, 0).unwrap();
        assert_eq!(one.bass, Some((2, 4)));
        assert_eq!(one.approach.as_ref().unwrap().note, 3);
        assert!(!one.variations.is_empty());
        for variant in &one.variations {
            assert_eq!(variant.changed, 1);
            assert_eq!(variant.edits[0].ids, [3]);
            assert_eq!(variant.intervals.len(), 1);
        }
        let mut expected = p.clone();
        expected.tracks[0].notes[2].step += 1;
        assert_eq!(edited(&p, one.edits("lift").unwrap()).unwrap(), expected);
        s.focus_id = Some(2);
        let only_bend = s.compare(&p, 0).unwrap();
        assert!(only_bend.variations.is_empty());
        assert_eq!(only_bend.approach.unwrap().note, 2);
        assert_eq!(s.compare(&p, 0).unwrap().focus.unwrap().previous, Some(1));
        s.ids.retain(|&id| id != 2);
        assert!(s.compare(&p, 0).is_err());
    }

    #[test]
    fn focus_never_promises_a_shift_that_requires_a_second_change() {
        let (mut p, mut s) = with_bass(&[0, 1, 2, 3], &[-30, -29, -28, -27]);
        for n in &mut p.tracks[0].notes {
            n.duration = 30;
        }
        assert!(s.compare(&p, 0).unwrap().edits("lift").is_some());
        // The middle notes are trapped between two unchanged neighbours
        // and are too short for an approach. Only the ends can move.
        s.focus_id = Some(2);
        assert!(s.compare(&p, 0).is_err());
        s.focus_id = Some(1);
        let first = s.compare(&p, 0).unwrap();
        let a = first.focus.as_ref().unwrap();
        assert_eq!((a.count, a.previous, a.next), (2, None, Some(4)));
        assert!(first.edits("lift").is_none());
        s.focus_id = Some(4);
        let last = s.compare(&p, 0).unwrap();
        let b = last.focus.as_ref().unwrap();
        assert_eq!((b.count, b.previous, b.next), (2, Some(1), None));
        assert!(last.edits("lift").is_some());
    }

    #[test]
    fn focus_suggestion_uses_the_playback_clock_and_ignores_chords() {
        let (mut p, mut s) = line(&[6, 0, 6, 6]);
        p.tracks[0].notes[3].duration = 480;
        p.tracks[0].notes[1].duration = 540;
        p.tempo = vec![crate::tempo::Point {
            tick: 480,
            bpm: 220.,
        }];
        p.bpm = 60.;
        let pick = s.compare(&p, 0).unwrap().focus.unwrap();
        assert_eq!((pick.note, pick.next), (1, Some(4)));
        let host = crate::tempo::Clock::host(120.).unwrap();
        let other = s.compare_at(&p, 0, &host).unwrap().focus.unwrap();
        assert_eq!((other.note, other.previous), (4, Some(1)));
        s.focus_id = Some(3);
        assert!(s.compare(&p, 0).is_err());
        s.focus_id = Some(99);
        assert!(s.compare(&p, 0).is_err());
    }

    #[test]
    fn a_moving_bass_can_shift_parallel_steps_together_but_stops_at_a_fixed_neighbour() {
        let (p, mut s) = with_bass(&[0, 1, 2, 3], &[-30, -29, -28, -27]);
        let v = s
            .compare(&p, 0)
            .unwrap()
            .variations
            .into_iter()
            .find(|x| x.id == "lift")
            .unwrap();
        assert_eq!(v.edits[0].ids, [1, 2, 3, 4]);
        s.ids.pop();
        assert!(s.compare(&p, 0).unwrap().edits("lift").is_none());
    }

    #[test]
    fn adjacent_shifts_match_an_exhaustive_search_over_short_lines() {
        for seed in 0..96 {
            let (mut p, _) = line(&[0, 1, 3, 3, 2, 1, 0]);
            for (i, n) in p.tracks[0].notes.iter_mut().enumerate() {
                n.fine = ((i * seed) % 97) as f64 - 48.;
            }
            let ns: Vec<_> = p.tracks[0].notes.iter().collect();
            let mut changes: Vec<_> = (0..7)
                .map(|i| (seed * (i + 3) + i * i) % 5)
                .map(|x| x as i32 - 2)
                .collect();
            let valid = |moves: &[i32]| {
                (1..ns.len()).all(|i| keeps_direction(&p, ns[i - 1], ns[i], moves[i - 1], moves[i]))
            };
            let count = |moves: &[i32]| moves.iter().filter(|&&d| d != 0).count();
            let best = (0..128)
                .filter_map(|mask| {
                    let mut v = changes.clone();
                    for (i, d) in v.iter_mut().enumerate() {
                        if mask & (1 << i) == 0 {
                            *d = 0;
                        }
                    }
                    valid(&v).then(|| count(&v))
                })
                .max()
                .unwrap();
            retain_contour(&p, &ns, &mut changes);
            assert!(valid(&changes));
            assert_eq!(count(&changes), best);
        }
    }

    #[test]
    fn focused_choices_match_single_note_edits_on_every_grid() {
        use Temperament::*;
        let equal = (2..=600).map(|edo| (edo, None));
        let unequal = [Just, Pythagorean, Meantone, Slendro, Pelog]
            .into_iter()
            .map(|t| (t.rows(), Some(t)));
        for (edo, temperament) in equal.chain(unequal) {
            let (mut p, mut s) = line(&[0; 8]);
            p.edo = edo;
            p.temperament = temperament;
            p.bpm = 120.;
            let root = edo - 1;
            let grid = p.grid();
            for (note, cents) in p.tracks[0]
                .notes
                .iter_mut()
                .zip([0., 300., 400., 400., 700., 950., 1000., 1200.])
            {
                note.step = grid.nearest(grid.cents(root) + cents);
                note.fine = note.id as f64 - 4.;
                if note.id % 3 == 0 {
                    note.bend.push(Bend { at: 0., cents: 15. });
                }
                if note.id % 2 == 1 {
                    note.duration = 90;
                }
            }
            p.validate().unwrap();
            let mut candidates = Vec::new();
            for id in s.ids.iter().copied() {
                let single = Selection {
                    track: 1,
                    ids: vec![id],
                    bass_track: None,
                    focus_id: None,
                };
                let expected = single.compare(&p, root).unwrap();
                s.focus_id = Some(id);
                let result = s.compare(&p, root);
                if expected.variations.is_empty() && expected.approach.is_none() {
                    assert!(result.is_err(), "{edo} #{id}");
                    continue;
                }
                let actual = result.unwrap();
                assert_eq!(json!(actual.variations), json!(expected.variations));
                assert_eq!(json!(actual.approach), json!(expected.approach));
                candidates.push(actual.focus.unwrap());
            }
            for (index, spot) in candidates.iter().enumerate() {
                assert_eq!(spot.count, candidates.len());
                assert_eq!(spot.index, index + 1);
                assert_eq!(
                    spot.previous,
                    index.checked_sub(1).map(|i| candidates[i].note)
                );
                assert_eq!(spot.next, candidates.get(index + 1).map(|x| x.note));
            }
        }
    }

    #[test]
    fn held_bass_matches_a_fixed_root_on_every_grid_and_unequal_rotation() {
        use Temperament::*;
        let equal = (2..=600).map(|edo| (edo, None, edo - 1));
        let unequal = [Just, Pythagorean, Meantone, Slendro, Pelog]
            .into_iter()
            .flat_map(|t| (0..t.rows()).map(move |s| (t.rows(), Some(t), s)));
        for (edo, temperament, tonic) in equal.chain(unequal) {
            let (mut p, mut s) = with_bass(&[0; 8], &[0]);
            p.edo = edo;
            p.temperament = temperament;
            let grid = p.grid();
            for (note, cents) in p.tracks[0]
                .notes
                .iter_mut()
                .zip([0., 267., 300., 500., 970., 700., 400., 0.])
            {
                note.step = grid.nearest(grid.cents(tonic) + cents);
            }
            p.tracks[1].notes[0].step = tonic - 2 * edo;
            p.tracks[1].notes[0].duration = 8 * 480;
            p.validate().unwrap();
            let a = s.compare(&p, 0).unwrap();
            assert_eq!(a.bass, Some((2, 8)));
            s.bass_track = None;
            let b = s.compare(&p, tonic).unwrap();
            let summary = |result: Comparison| {
                result
                    .variations
                    .into_iter()
                    .map(|v| (v.id, v.edits))
                    .collect::<Vec<_>>()
            };
            assert_eq!(summary(a), summary(b), "{edo} {temperament:?} {tonic}");
        }
    }

    #[test]
    fn settled_bass_bend_uses_the_sounding_row_and_end_is_exclusive() {
        let (mut p, s) = with_bass(&[6, 10, 14], &[-24, -24, -16]);
        p.tracks[1].notes.remove(1);
        let b = &mut p.tracks[1].notes[0];
        b.duration = 960;
        b.bend = vec![Bend {
            at: 0.5,
            cents: 199.,
        }];
        p.validate().unwrap();
        let a = s.compare(&p, 0).unwrap();
        assert_eq!(a.bass, Some((2, 2)));
        let v = a.variations.iter().find(|x| x.id == "lift").unwrap();
        assert_eq!(v.edits[0].ids, [2, 3]);
        assert_eq!(v.intervals, vec![[300., 350.]]);
    }

    #[test]
    fn changing_bass_finds_each_third_without_touching_the_lower_part() {
        let (p, s) = with_bass(&[6, 14, 10, 12], &[-24, -24, -20, -20]);
        let result = s.compare(&p, 0).unwrap();
        assert_eq!(result.bass, Some((2, 4)));
        let v = result.variations.iter().find(|x| x.id == "lift").unwrap();
        assert_eq!(v.changed, 2);
        assert_eq!(v.intervals, vec![[300., 350.]]);
        assert_eq!(v.edits[0].ids, [1, 3]);
        let after = crate::edit::edited(&p, result.edits("lift").unwrap()).unwrap();
        assert_eq!(after.tracks[1], p.tracks[1]);
        assert_eq!(
            after.tracks[0]
                .notes
                .iter()
                .map(|n| n.step)
                .collect::<Vec<_>>(),
            [7, 14, 11, 12]
        );
        assert_eq!(after.tonic, p.tonic);
    }

    #[test]
    fn changing_bass_skips_gaps_crossings_chords_and_returning_bends() {
        let (mut p, s) = with_bass(&[6, 8, 10, 12, 16, 6], &[-24, -22, -20, 30, -14]);
        let id = p.fresh_id().unwrap();
        let lower = &mut p.tracks[1].notes;
        lower[0].duration = 479;
        lower[1].bend = vec![
            Bend {
                at: 0.3,
                cents: 100.,
            },
            Bend { at: 0.8, cents: 0. },
        ];
        let mut overlap = lower[2].clone();
        overlap.id = id;
        overlap.start += 40;
        overlap.duration = 1;
        overlap.step += 2;
        lower.push(overlap);
        p.sort();
        p.validate().unwrap();
        let mut set = serde_json::json!({});
        s.compare(&p, 0).unwrap().attach(&mut set);
        assert_eq!(set["bass"], json!({"track":2,"covered":1}));
        assert_eq!(set["approach"]["note"], 5);
        for v in set["variations"].as_array().unwrap() {
            assert_eq!(v["edits"][0]["ids"], json!([5]));
        }
        let mut wrong = s;
        p.tracks[1].mute = true;
        assert!(wrong.compare(&p, 0).is_err());
        wrong.bass_track = Some(1);
        assert!(wrong.compare(&p, 0).is_err());
    }

    #[test]
    fn neighbor_keeps_the_return_pitch_and_expression_in_both_edit_paths() {
        let (mut p, mut s) = line(&[0, 0, 0]);
        for note in &mut p.tracks[0].notes {
            note.fine = 7.25;
        }
        p.tracks[0].notes[1].modulation.pressure = vec![Control {
            at: 0.4,
            value: 94.,
        }];
        s.ids.reverse();
        let all = s.compare(&p, 0).unwrap();
        assert_eq!(all.focus.as_ref().unwrap().note, 2);
        let mut offer = json!({});
        all.attach(&mut offer);
        assert_eq!(
            offer["neighbor"],
            json!({
                "note":2, "cents":50.0, "edits":[{"op":"shift","track":1,"ids":[2],"steps":1}]
            })
        );
        let edits = serde_json::from_value(offer["neighbor"]["edits"].clone()).unwrap();
        let mcp = edited(&p, edits).unwrap();
        s.focus_id = Some(2);
        let changed = edited(&p, s.compare(&p, 0).unwrap().edits("neighbor").unwrap()).unwrap();
        let mut expected = p.clone();
        expected.tracks[0].notes[1].step += 1;
        assert_eq!(changed, expected);
        assert_eq!(mcp, expected);
        assert!(s.compare(&changed, 0).unwrap().neighbor.is_none());
        s.focus_id = Some(1);
        assert!(s.compare(&p, 0).unwrap().edits("neighbor").is_none());
    }

    #[test]
    fn neighbor_needs_three_consecutive_plain_selected_notes() {
        let (p, mut s) = line(&[0, 0, 0, 0]);
        s.ids = vec![1, 2, 4];
        assert!(s.compare(&p, 0).unwrap().neighbor.is_none());
        s.ids = vec![1, 2, 3];
        for i in 0..3 {
            let mut q = p.clone();
            q.tracks[0].notes[i].fine = 0.5;
            assert!(s.compare(&q, 0).unwrap().neighbor.is_none());
            q.tracks[0].notes[i].fine = 0.;
            q.tracks[0].notes[i].bend.push(Bend {
                at: 0.5,
                cents: 13.,
            });
            assert!(s.compare(&q, 0).unwrap().neighbor.is_none());
            q.tracks[0].notes[i].bend.clear();
            q.tracks[0].notes[i].duration += 1;
            assert!(s.compare(&q, 0).unwrap().neighbor.is_none());
        }
        let mut q = p.clone();
        q.tracks[0].notes[0].duration = 100;
        assert!(s.compare(&q, 0).unwrap().neighbor.is_none());
        q.tracks[0].notes[0].duration = 480;
        q.tracks[0].notes[2].duration = 479;
        assert!(s.compare(&q, 0).unwrap().neighbor.is_none());
    }

    #[test]
    fn neighbor_uses_the_host_clock_and_protects_the_bass() {
        let (mut p, s) = with_bass(&[0, 0, 0], &[-1, -1, -1]);
        p.bpm = 120.;
        for t in &mut p.tracks {
            for n in &mut t.notes {
                n.duration = 120;
                n.start /= 4;
            }
        }
        let clock = crate::tempo::Clock::host(140.).unwrap();
        assert!(s.compare_at(&p, 0, &clock).unwrap().neighbor.is_none());
        let target = s.compare(&p, 0).unwrap();
        assert_eq!(target.neighbor.unwrap().cents, 50.);
        assert_eq!(target.focus.unwrap().count, 1);
        p.tempo = vec![crate::tempo::Point {
            tick: 240,
            bpm: 140.,
        }];
        assert!(s.compare(&p, 0).unwrap().neighbor.is_none());
        p.tempo.clear();
        p.tracks[1].notes[2].duration -= 1;
        assert!(s.compare(&p, 0).unwrap().neighbor.is_none());
    }

    #[test]
    fn approach_reads_the_previous_release_and_preserves_expression() {
        let (mut p, mut s) = line(&[1, 0, 3]);
        s.ids = vec![2];
        let notes = &mut p.tracks[0].notes;
        notes[0].fine = 4.25;
        notes[0].bend = vec![Bend {
            at: 0.6,
            cents: 15.75,
        }];
        notes[1].fine = 10.;
        notes[1].modulation.pressure = vec![Control {
            at: 0.4,
            value: 94.,
        }];
        let a = s.compare(&p, 0).unwrap().approach.unwrap();
        assert_eq!(a.note, 2);
        assert_eq!(a.start_cents, 30.);
        let mut offer = json!({});
        s.compare(&p, 0).unwrap().attach(&mut offer);
        let edits = serde_json::from_value(offer["approach"]["edits"].clone()).unwrap();
        let mut q = edited(&p, edits).unwrap();
        assert_eq!(q, edited(&p, vec![a.into_edit()]).unwrap());
        assert!(s.compare(&q, 0).unwrap().approach.is_none());
        let bend = &mut q.tracks[0].notes[1].bend;
        assert_eq!(bend.len(), 5);
        assert_eq!(bend[0].at, 0.);
        assert_eq!(bend[0].cents, 30.);
        assert_eq!(bend[4].cents, 0.);
        assert!(bend[4].at <= 0.25000001);
        assert!(bend.windows(2).all(|p| p[0].cents > p[1].cents));
        bend.clear();
        assert_eq!(p, q);
    }

    #[test]
    fn approach_keeps_wall_time_at_tempo_changes_and_works_on_coarse_grids() {
        let (mut p, s) = line(&[0]);
        p.edo = 5;
        p.bpm = 120.;
        p.tracks[0].notes[0].duration = 1920;
        p.tempo = vec![crate::tempo::Point { tick: 30, bpm: 40. }];
        let options = s.compare(&p, 0).unwrap();
        assert!(options.variations.is_empty());
        let a = options.approach.unwrap();
        assert_eq!(a.start_cents, -50.);
        assert_eq!(a.arrival_ms, 100.);
        for (i, b) in a.edits[0].points.iter().enumerate() {
            let seconds = p.clock().seconds_at(1920. * b.at);
            assert!((seconds - i as f64 * 0.025).abs() < 1e-8);
        }
    }

    #[test]
    fn offer_uses_the_host_snapshot_without_overwriting_the_project_clock() {
        let (mut p, s) = line(&[0]);
        p.bpm = 140.;
        p.tempo = vec![crate::tempo::Point { tick: 12, bpm: 35. }];
        p.tracks[0].notes[0].duration = 800;
        let clock = crate::tempo::Clock::host(180.).unwrap();
        let a = s.compare_at(&p, 0, &clock).unwrap().approach.unwrap();
        assert!((a.arrival_ms - 1000. * 200. / 2880.).abs() < 1e-8);
        assert!((a.edits[0].points[4].at - 0.25).abs() < 1e-8);
        let q = edited(&p, vec![a.into_edit()]).unwrap();
        assert_eq!(p.bpm, q.bpm);
        assert_eq!(p.tempo, q.tempo);
        for bad in [0., f64::NAN, 2001.] {
            assert!(crate::tempo::Clock::host(bad).is_err());
        }
    }

    #[test]
    fn approach_skips_polyphony_short_notes_close_pitches_and_bends() {
        let (mut p, mut s) = line(&[0, 6, 8, 3, 5, 6]);
        let notes = &mut p.tracks[0].notes;
        notes[0].duration = 1440;
        notes[3].duration = 100;
        notes[4].bend = vec![Bend { at: 1., cents: 44. }];
        assert!(s.compare(&p, 0).unwrap().approach.is_none());
        p.tracks[0].notes[4].bend[0].cents = 30.;
        let a = s.compare(&p, 0).unwrap().approach.unwrap();
        assert_eq!(a.note, 6);
        assert_eq!(a.start_cents, -10.);
        s.ids.pop();
        assert!(s.compare(&p, 0).unwrap().approach.is_none());
    }

    #[test]
    fn only_move_matching_steps_in_selection_keep_everything_else() {
        let (mut p, mut s) = line(&[-18, -14, 0, 6, 14, 20, 24, 30]);
        s.ids.pop();
        let n = &mut p.tracks[0].notes[3];
        n.fine = 7.25;
        n.bend = vec![Bend {
            at: 0.73,
            cents: -75.5,
        }];
        n.modulation.pressure = vec![Control {
            at: 0.4,
            value: 109.,
        }];
        n.modulation.slide = vec![Control {
            at: 0.6,
            value: 38.,
        }];
        p.validate().unwrap();
        let v = s.variations(&p, 0).unwrap();
        assert_eq!(v.len(), 2);
        let mut first = p.clone();
        let mut second = p.clone();
        for pos in [0, 3] {
            first.tracks[0].notes[pos].step += 1;
            second.tracks[0].notes[pos].step -= 1;
        }
        second.tracks[0].notes[5].step -= 1;
        assert_eq!(v[0].id, "lift");
        assert_eq!(v[0].changed, 2);
        assert_eq!(v[0].intervals, vec![[300., 350.]]);
        assert_eq!(v[1].id, "low");
        assert_eq!(v[1].changed, 3);
        assert_eq!(
            json!(v[1].edits),
            json!([{"op":"shift","track":1,"ids":[1,4,6],"steps":-1}])
        );
        for (choice, expected) in v.into_iter().zip([first, second]) {
            let from_wire = serde_json::from_value(json!(choice.edits)).unwrap();
            assert_eq!(edited(&p, from_wire).unwrap(), expected);
            assert_eq!(edited(&p, choice.into_edits()).unwrap(), expected);
        }
    }

    #[test]
    fn dense_thirds_and_local_conflicts_do_not_hide_an_entire_phrase() {
        let (mut p, s) = line(&[0, 14, 22, 17, 31]);
        p.edo = 53;
        let v = s.variations(&p, 0).unwrap();
        let lifted = v.iter().find(|x| x.id == "lift").unwrap();
        assert_eq!(lifted.changed, 2);
        assert_eq!(lifted.intervals.len(), 2);
        let (p, s) = line(&[0, 6, 7, 10, 6, 0]);
        let v = s.variations(&p, 0).unwrap();
        let lifted = v.iter().find(|x| x.id == "lift").unwrap();
        assert_eq!(lifted.edits[0].ids, [5]);
    }

    #[test]
    fn do_not_flatten_reverse_or_move_into_a_neighbour() {
        let (mut p, mut s) = line(&[5, 6, 7]);
        s.ids = vec![2];
        assert!(s.variations(&p, 0).unwrap().is_empty());
        p.tracks[0].notes[0].step = 0;
        p.tracks[0].notes[2].step = 8;
        assert_eq!(s.variations(&p, 0).unwrap().len(), 2);
        // Moving to 7 would be legal on the grid, but would actually
        // reverse the approach to the next attack because of its bend.
        p.tracks[0].notes[2].bend = vec![Bend {
            at: 0.,
            cents: -65.,
        }];
        let choices = s.variations(&p, 0).unwrap();
        assert_eq!(choices.len(), 1);
        assert_eq!(choices[0].id, "low");
    }

    #[test]
    fn leave_polyphonic_and_unselected_notes_in_place_even_with_a_long_sustain() {
        let (mut p, s) = line(&[0, 6, 6, 6, 6, 6]);
        p.tracks[0].notes[0].duration = 480 * 4;
        p.tracks[0].notes.reverse();
        assert_eq!(s.variations(&p, 0).unwrap()[0].edits[0].ids, [5, 6]);
        p.tracks[0].notes[0].start = 480 * 4;
        assert!(s.variations(&p, 0).unwrap().is_empty());
    }

    #[test]
    fn every_grid_keeps_the_order_of_distinct_attacks_and_preserves_expression() {
        use Temperament::*;
        let equal = (2..=600).map(|edo| (edo, None, edo - 1));
        let unequal = [Just, Pythagorean, Meantone, Slendro, Pelog]
            .into_iter()
            .flat_map(|t| (0..t.rows()).map(move |s| (t.rows(), Some(t), s)));
        for (edo, temperament, tonic) in equal.chain(unequal) {
            let (mut p, mut s) = line(&[0; 32]);
            p.edo = edo;
            p.temperament = temperament;
            p.tonic = tonic;
            let grid = p.grid();
            let origin = tonic - edo;
            let intervals = [
                0., 268., 300., 315., 350., 398., 500., 307., 701., 1019., 975., 1000., 0.,
            ];
            for (i, n) in p.tracks[0].notes.iter_mut().enumerate() {
                n.step = grid.nearest(grid.cents(origin) + intervals[i % intervals.len()]);
                n.fine = (i as f64 % 11. - 5.) * 3.;
                n.bend = vec![Bend {
                    at: 0.,
                    cents: (i as f64 % 7. - 3.) * 9.,
                }];
            }
            p.validate().unwrap();
            s.ids.retain(|id| id % 7 != 0);
            for v in s.variations(&p, tonic).unwrap() {
                let expected = v.changed;
                let other = edited(&p, v.into_edits()).unwrap();
                let mut count = 0;
                let notes = &p.tracks[0].notes;
                let moved = &other.tracks[0].notes;
                for (a, b) in notes.iter().zip(moved) {
                    if a != b {
                        assert!(s.ids.contains(&a.id));
                        assert!((p.cents(a.step) - p.cents(b.step)).abs() <= 100.00001);
                        assert_eq!(
                            *b,
                            Note {
                                step: b.step,
                                ..a.clone()
                            }
                        );
                        count += 1;
                    }
                }
                assert_eq!(expected, count);
                for (a, b) in notes.windows(2).zip(moved.windows(2)) {
                    let span = |pair: &[Note]| {
                        p.frequency_at(&pair[1], pair[1].start)
                            - p.frequency_at(&pair[0], pair[0].start)
                    };
                    if span(a).abs() > 1e-7 {
                        assert!(span(a) * span(b) > 0.);
                    }
                    if a[0].step != a[1].step {
                        assert_eq!(a[0].step.cmp(&a[1].step), b[0].step.cmp(&b[1].step));
                    }
                }
            }
        }
    }

    #[test]
    fn full_selection_on_a_six_hundred_row_grid_uses_grouped_edits() {
        use crate::music::{MAX_BARS, MAX_NOTES};
        let (mut p, mut s) = line(&[0]);
        let template = p.tracks[0].notes.pop().unwrap();
        p.edo = 600;
        p.bars = MAX_BARS;
        p.next_note = 4_000_000_000;
        s.ids.clear();
        for i in 0..MAX_NOTES {
            let id = p.fresh_id().unwrap();
            let step = [0, 150, 250, 350, 500][i % 5];
            p.tracks[0].notes.push(Note {
                id,
                step,
                start: i as u32 * 32,
                duration: 31,
                ..template.clone()
            });
            s.ids.push(id);
        }
        p.validate().unwrap();
        let start = std::time::Instant::now();
        let options = s.variations(&p, 0).unwrap();
        println!(
            "{} notes, {} variations in {:?}",
            MAX_NOTES,
            options.len(),
            start.elapsed()
        );
        assert_eq!(options.len(), 2);
        assert_eq!(options[0].changed, MAX_NOTES / 5);
        assert_eq!(options[1].changed, 2 * MAX_NOTES / 5);
        for candidate in options {
            assert!(candidate.edits.len() <= 2);
            let altered = edited(&p, candidate.into_edits()).unwrap();
            assert_eq!(altered.count(), MAX_NOTES);
        }
    }

    #[test]
    fn actual_intervals_on_rotated_unequal_grids_and_no_duplicate_choices() {
        let (mut p, mut s) = line(&[0, 6, 10, 14, 20]);
        p.edo = 12;
        p.temperament = Some(Temperament::Meantone);
        for tonic in 0..p.edo {
            let base = choices(p.grid(), tonic).unwrap().choices[0].steps;
            for (note, step) in p.tracks[0].notes.iter_mut().zip(base) {
                note.step = tonic + step - p.edo;
            }
            p.validate().unwrap();
            for v in s.variations(&p, tonic).unwrap() {
                let signature = v.intervals.clone();
                let changed = edited(&p, v.into_edits()).unwrap();
                for (a, b) in p.tracks[0].notes.iter().zip(&changed.tracks[0].notes) {
                    if a.step == b.step {
                        continue;
                    }
                    let root = p.cents(tonic - p.edo);
                    let old = p.cents(a.step) - root;
                    let new = p.cents(b.step) - root;
                    assert!((new - old).abs() <= 100.00001);
                    assert!(
                        signature
                            .iter()
                            .any(|[x, y]| (x - old).abs() < 1e-8 && (y - new).abs() < 1e-8)
                    );
                }
            }
        }
        p.temperament = None;
        for n in &mut p.tracks[0].notes {
            n.step = 3;
        }
        let v = s.variations(&p, 0).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].intervals, vec![[300., 400.]]);
        p.edo = 5;
        assert!(s.variations(&p, 0).unwrap().is_empty());
        s.ids.push(1);
        assert!(s.variations(&p, 0).is_err());
        s.ids = vec![];
        assert!(s.variations(&p, 0).is_err());
    }
}
