//! Offer one note at a time. The choices use the current grid and scale.
//! The labels describe the move, never a probability or a quality grade.
use super::Selection;
use crate::{Result, edit, motif, music::*};
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Debug, Serialize)]
pub(crate) struct Next {
    pub track: u32,
    pub anchor: u32,
    pub context: Vec<u32>,
    pub at: u32,
    pub duration: u32,
    pub choices: Vec<OptionNote>,
}
#[derive(Debug, Serialize)]
pub(crate) struct OptionNote {
    pub id: &'static str,
    pub step: i32,
    pub cents: f64,
    pub hz: f64,
    pub edits: Vec<Value>,
}

#[derive(Clone, Copy)]
struct Candidate {
    step: i32,
    cents: f64,
    cost: f64,
    colour: f64,
}

fn ending(p: &Project, n: &Note) -> f64 {
    p.cents(n.step) + n.fine + n.bend_at_tick(n.end())
}

// Do not learn a pulse from a single long silence. Keep the last regular
// attack spacing when it fits, otherwise use the editor's grid.
fn distance(notes: &[&Note], unit: u32) -> u32 {
    let n = notes[0];
    if let [_, previous, earlier, ..] = notes {
        let gap = n.start - previous.start;
        if gap >= n.duration && gap <= 4 * PPQ && gap == previous.start - earlier.start {
            return gap;
        }
    }
    n.duration.div_ceil(unit) * unit
}

fn backing(p: &Project, at: u32, track: u32) -> Vec<f64> {
    let mut pitches: Vec<_> = p
        .tracks
        .iter()
        .filter(|t| {
            t.id != track
                && t.gain > 0.
                && p.audible(t)
                && t.automation.at(crate::automation::Lane::Expression, at) > 0.
        })
        .flat_map(|t| &t.notes)
        .filter(|n| n.start <= at && at < n.end())
        .map(|n| p.cents(n.step) + n.fine + n.bend_at_tick(at))
        .collect();
    pitches.sort_unstable_by(f64::total_cmp);
    pitches.truncate(8);
    pitches
}

impl Selection {
    pub(crate) fn next(&self, p: &Project, unit: u32) -> Result<Next> {
        if !(1..=4 * PPQ).contains(&unit) {
            return Err("Для продолжения выберите шаг сетки от 1 до 3840 тиков".into());
        }
        if self.focus_id.is_some() || self.bass_track.is_some() {
            return Err("Для продолжения передайте только track и ids в selection".into());
        }
        let t = p.track(self.track)?;
        let ids = edit::ids_checked(t, &self.ids)?;
        let mut selected = t.notes.iter().filter(|n| ids.contains(&n.id));
        let n = selected
            .clone()
            .max_by_key(|n| (n.start, n.id))
            .ok_or("Выберите ноты мелодии")?;
        if selected.any(|other| other.id != n.id && other.end() > n.start) {
            return Err("Выберите одну ноту, после которой продолжить мелодию".into());
        }
        let mut notes = vec![n];
        let mut history: Vec<_> = t
            .notes
            .iter()
            .filter(|other| other.start < n.start)
            .collect();
        history.sort_unstable_by_key(|x| (x.start, x.id));
        for previous in history.into_iter().rev() {
            if (ids.len() > 1 && !ids.contains(&previous.id))
                || n.start - previous.start > 4 * PPQ
                || previous.end() > notes.last().unwrap().start
                || notes.last().unwrap().start - previous.end() > 2 * PPQ
            {
                break;
            }
            notes.push(previous);
            if notes.len() == 4 {
                break;
            }
        }
        let at = n.start + distance(&notes, unit);
        // Never skip an intervening attack to fill a later grid slot.
        if t.notes
            .iter()
            .any(|other| other.end() > n.end() && other.start < at + n.duration)
        {
            return Err("После выделения уже есть нота. Выберите конец фразы".into());
        }
        let (_, bars) = edit::answer_region(p, t, at, n.duration, 1)?;
        let last = ending(p, n);
        let motion = notes.get(1).map_or(0., |prev| last - ending(p, prev));
        let up_first = (motion >= 0.) != (motion.abs() >= 500.);
        let aim = if (100. ..=260.).contains(&motion.abs()) {
            motion.abs()
        } else {
            180.
        };
        let chord = backing(p, at, self.track);
        let mut options = Vec::new();
        let center = p.grid().nearest(last).clamp(-5 * p.edo, 4 * p.edo);
        for step in (center - p.edo).max(-5 * p.edo)..=(center + p.edo).min(4 * p.edo) {
            if !motif::allowed(p, step) {
                continue;
            }
            let pitch = p.cents(step);
            let cents = pitch - last;
            let from_root = pitch - p.cents(p.tonic);
            let colour = (from_root - (from_root / 100.).round() * 100.).abs();
            let gap = cents.abs();
            // The chosen scale is the hard constraint. A nearby repeated
            // degree in the line and a stable backing are soft preferences.
            let familiar = notes
                .iter()
                .skip(1)
                .any(|n| (step - n.step).rem_euclid(p.edo) == 0);
            let cost = (gap - aim).abs() / 100. + motif::backing_cost(pitch, &chord) * 1.1
                - if familiar { 0.24 } else { 0. };
            options.push(Candidate {
                step,
                cents,
                colour,
                cost,
            });
        }
        let mut choices = Vec::with_capacity(4);
        let mut push = |id, item: Candidate, options: &mut Vec<Candidate>| {
            let mut edits = Vec::with_capacity(2);
            if p.bars < bars {
                edits.push(json!({"op":"settings","bars":bars}));
            }
            edits.push(json!({"op":"write","track":self.track,"notes":[{
                "step":item.step,"velocity":n.velocity,"start":at,"duration":n.duration
            }]}));
            choices.push(OptionNote {
                id,
                step: item.step,
                cents: item.cents,
                hz: p.step_hz(item.step, 0.),
                edits,
            });
            options.retain(|c| c.step != item.step);
        };
        for up in [up_first, !up_first] {
            let item = options
                .iter()
                .copied()
                .filter(|c| c.step != n.step && (if up { c.cents } else { -c.cents }) >= 25.)
                .min_by(|a, b| a.cost.total_cmp(&b.cost));
            if let Some(item) = item {
                push(if up { "up" } else { "down" }, item, &mut options);
            }
        }
        if let Some(item) = options
            .iter()
            .copied()
            .filter(|c| {
                c.step != n.step && c.colour >= 20. && (35. ..=400.).contains(&c.cents.abs())
            })
            .min_by(|a, b| {
                let color_cost = |c: &Candidate| {
                    c.cost - c.colour / 50. + if (c.cents > 0.) == up_first { 0. } else { 0.16 }
                };
                color_cost(a).total_cmp(&color_cost(b))
            })
        {
            push("color", item, &mut options);
        }
        if let Some(item) = options
            .iter()
            .copied()
            .filter(|c| (c.step - p.tonic).rem_euclid(p.edo) == 0 && c.cents.abs() <= 600.0001)
            .min_by(|a, b| a.cents.abs().total_cmp(&b.cents.abs()))
        {
            push("home", item, &mut options);
        }
        let Some(first) = choices.first() else {
            return Err("Нет подходящей ступени в этом регистре".into());
        };
        // Timing, voice count, IDs and bar extension are the same in
        // every option. The only other difference is a legal, in-range step.
        edit::edited(
            p,
            serde_json::from_value(json!(first.edits)).map_err(|e| e.to_string())?,
        )?;
        Ok(Next {
            track: self.track,
            anchor: n.id,
            context: notes.iter().rev().map(|n| n.id).collect(),
            at,
            duration: n.duration,
            choices,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temperament::Temperament::*;

    fn line(steps: &[i32]) -> (Project, Selection) {
        let mut p = Project::blank();
        p.edo = 24;
        p.reference_hz = 432.;
        let notes: Vec<_> = steps
            .iter()
            .enumerate()
            .map(|(i, step)| {
                json!({
            "step":step,"start":i*480,"duration":390,"velocity":71+i})
            })
            .collect();
        let p = edit::edited(
            &p,
            serde_json::from_value(json!([{"op":"write","track":1,"notes":notes}])).unwrap(),
        )
        .unwrap();
        let s = Selection {
            track: 1,
            ids: vec![p.next_note - 1],
            bass_track: None,
            focus_id: None,
        };
        (p, s)
    }
    fn apply(p: &Project, option: &OptionNote) -> Project {
        edit::edited(p, serde_json::from_value(json!(option.edits)).unwrap()).unwrap()
    }

    #[test]
    fn keeps_spacing_gate_velocity_and_reference_and_resolves_the_actual_bend() {
        let (mut p, s) = line(&[0, 3, 7, 10, 14]);
        let n = &mut p.tracks[0].notes[4];
        n.fine = 7.;
        n.bend = vec![Bend {
            at: 0.75,
            cents: 31.,
        }];
        p.validate().unwrap();
        let offer = s.next(&p, 960).unwrap();
        assert_eq!(offer.at, 2400);
        assert_eq!(offer.anchor, 5);
        assert_eq!(offer.context, [2, 3, 4, 5]);
        assert_eq!(offer.choices[0].id, "up");
        assert!(
            offer
                .choices
                .iter()
                .any(|c| c.id == "color" && c.step.rem_euclid(2) == 1)
        );
        for option in &offer.choices {
            let after = apply(&p, option);
            let n = after.tracks[0].notes.last().unwrap();
            assert_eq!((n.start, n.velocity, n.duration, n.id), (2400, 75, 390, 6));
            assert_eq!(n.step, option.step);
            assert!((option.cents - (p.cents(n.step) - 738.)).abs() < 1e-8);
            assert!((option.hz - after.frequency(n)).abs() < 1e-9);
        }
        assert_eq!(p.count(), 5);
    }
    #[test]
    fn every_grid_offers_a_unique_playable_next_step_and_respects_the_mask() {
        let (mut p, s) = line(&[0]);
        for (rows, temperament) in (2..=600).map(|r| (r, None)).chain(
            [Just, Pythagorean, Meantone, Slendro, Pelog]
                .into_iter()
                .map(|t| (t.rows(), Some(t))),
        ) {
            p.edo = rows;
            p.temperament = temperament;
            p.tonic = rows - 1;
            p.scale = vec![0, rows / 2];
            for step in [-5 * rows, 0, 4 * rows] {
                p.tracks[0].notes[0].step = step;
                p.validate().unwrap();
                let offer = s.next(&p, 240).unwrap();
                assert!((1..=4).contains(&offer.choices.len()));
                assert_eq!(offer.at, 480);
                let mut seen = std::collections::BTreeSet::new();
                for opt in &offer.choices {
                    assert!(seen.insert(opt.step));
                    assert!(motif::allowed(&p, opt.step));
                    let after = apply(&p, opt);
                    assert_eq!(after.count(), 2);
                    assert!((opt.cents - (p.cents(opt.step) - p.cents(step))).abs() < 1e-7);
                }
            }
        }
    }

    #[test]
    fn a_leap_changes_the_first_direction_and_audible_backing_can_change_the_degree() {
        for step in [-14, 14] {
            let (mut p, s) = line(&[0, step]);
            let first = |p: &Project| s.next(p, 240).unwrap().choices[0].step;
            let alone = first(&p);
            assert!((alone - step) * step < 0);
            let mut t = Track::new(2, "Bass".into(), 1);
            let mut n = p.tracks[0].notes[1].clone();
            n.id = p.fresh_id().unwrap();
            n.start = 960;
            t.notes = vec![n];
            p.tracks.push(t);
            p.next_track = 3;
            let changed = (-36..=0).any(|s| {
                p.tracks[1].notes[0].step = s;
                alone != first(&p)
            });
            assert!(changed);
            p.tracks[1].mute = true;
            assert_eq!(alone, first(&p));
            p.tracks[1].mute = false;
            p.tracks[0].solo = true;
            assert_eq!(alone, first(&p));
        }
    }

    #[test]
    fn rejects_bad_selections_occupied_space_and_polyphony() {
        let (mut p, mut s) = line(&[0, 2, 4]);
        for unit in [0, 4 * PPQ + 1, u32::MAX] {
            assert!(s.next(&p, unit).is_err());
        }
        for ids in [vec![], vec![3, 3], vec![8], vec![1]] {
            s.ids = ids;
            assert!(s.next(&p, 240).is_err());
        }
        s.ids = vec![1];
        assert!(s.next(&p, 960).is_err());
        s.ids = vec![2, 3];
        p.tracks[0].notes[1].duration = 600;
        assert!(s.next(&p, 240).is_err());
        p.tracks[0].notes[1].duration = 300;
        let mut t = Track::new(2, "Pads".into(), 1);
        for _ in 0..MAX_VOICES {
            let mut n = p.tracks[0].notes[0].clone();
            n.id = p.fresh_id().unwrap();
            n.start = 1441;
            t.notes.push(n);
        }
        p.tracks.push(t);
        p.next_track = 3;
        p.validate().unwrap();
        assert!(s.next(&p, 240).is_err());
    }
    #[test]
    fn extends_only_when_needed_and_allows_touching_endpoints() {
        let (mut p, s) = line(&[0]);
        let end = p.length();
        let n = &mut p.tracks[0].notes[0];
        n.duration = 480;
        n.start = end - 480;
        let offer = s.next(&p, 240).unwrap();
        assert_eq!(offer.at, end);
        let after = apply(&p, &offer.choices[0]);
        assert_eq!(after.bars, p.bars + 1);
        assert_eq!(after.loop_end, after.length());
        p.bars = MAX_BARS;
        p.tracks[0].notes[0].start = p.length() - 480;
        assert!(s.next(&p, 240).is_err());
    }
}
