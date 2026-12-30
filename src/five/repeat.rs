//! Write a second statement of the selected notes without changing the first.
use crate::{
    Result, edit,
    five::Selection,
    music::{Note, Project},
    tempo::Clock,
};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Repeat {
    pub track: u32,
    pub ids: Vec<u32>,
    pub at: u32,
    pub choice: String,
    pub tonic: Option<i32>,
    pub bass_track: Option<u32>,
    pub focus_id: Option<u32>,
    pub host_bpm: Option<f64>,
}

impl Repeat {
    pub(crate) fn apply(self, p: &mut Project) -> Result<()> {
        let t = p.track(self.track)?;
        let ids = edit::ids_checked(t, &self.ids)?;
        let source = t.notes.iter().filter(|n| ids.contains(&n.id));
        let first = source
            .clone()
            .map(|n| n.start)
            .min()
            .ok_or("Выберите ноты мелодии")?;
        let last = source.map(Note::end).max().unwrap();
        let (_, bars) = edit::answer_region(p, t, self.at, last - first, ids.len())?;

        // Work from the same source, tuning and tempo as the version the
        // musician heard. The accompaniment under the copy can be different.
        let clock = match self.host_bpm {
            Some(bpm) => Clock::host(bpm)?,
            None => p.clock(),
        };
        let version;
        let part = if self.choice == "original" {
            t
        } else {
            let selection = Selection {
                track: self.track,
                ids: self.ids,
                bass_track: self.bass_track,
                focus_id: self.focus_id,
            };
            let edits = selection
                .compare_at(p, self.tonic.unwrap_or(p.tonic), &clock)?
                .edits(&self.choice)
                .ok_or("Этот вариант недоступен для выбранных нот")?;
            version = edit::edited(p, edits)?;
            version.track(self.track)?
        };
        let copies = part
            .notes
            .iter()
            .filter(|n| ids.contains(&n.id))
            .map(|n| Note {
                start: self.at + (n.start - first),
                ..n.clone()
            })
            .collect();
        edit::extend_answer(p, bars);
        edit::add_notes(p, self.track, copies)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        edit::{Edit, edited},
        modulation::Control,
        music::{Bend, MAX_BARS, PPQ, Track},
    };
    use serde_json::json;

    fn line() -> Project {
        let mut p = Project::blank();
        p.edo = 24;
        p.bpm = 120.;
        p.bars = 1;
        p.loop_end = p.length();
        for i in 0..3 {
            let id = p.fresh_id().unwrap();
            let mut n = Note {
                id,
                start: 240 + 480 * i,
                step: 0,
                duration: 420,
                velocity: 82 + i as u8,
                fine: -3.25,
                bend: vec![],
                modulation: Default::default(),
            };
            n.modulation.slide.push(Control {
                at: 0.25,
                value: 27.5,
            });
            p.tracks[0].notes.push(n);
        }
        p.validate().unwrap();
        p
    }

    fn repeat(at: u32, choice: &str) -> Edit {
        serde_json::from_value(json!({
            "op":"repeat","track":1,"ids":[3,1,2],"at":at,"choice":choice
        }))
        .unwrap()
    }

    #[test]
    fn answer_changes_only_the_middle_copy_and_extends_the_end_of_the_loop() {
        let p = line();
        let at = p.length() + 240;
        let q = edited(&p, vec![repeat(at, "neighbor")]).unwrap();
        assert_eq!((q.bars, q.loop_end, q.next_note), (2, 8 * PPQ, 7));
        assert_eq!(&q.tracks[0].notes[..3], p.tracks[0].notes);
        for (i, n) in q.tracks[0].notes[3..].iter().enumerate() {
            let mut expected = p.tracks[0].notes[i].clone();
            expected.id += 3;
            expected.start += p.length();
            expected.step += i32::from(i == 1);
            assert_eq!(n, &expected);
        }
        let mut p = p;
        p.loop_end -= 480;
        let q = edited(&p, vec![repeat(at, "approach")]).unwrap();
        assert_eq!(&q.tracks[0].notes[..3], p.tracks[0].notes);
        assert_eq!(
            q.tracks[0]
                .notes
                .iter()
                .filter(|n| !n.bend.is_empty())
                .count(),
            1
        );
        assert_eq!(q.loop_end, p.loop_end);
    }

    #[test]
    fn a_copy_keeps_curves_and_timing_and_never_uses_unselected_attacks() {
        let mut p = line();
        p.tracks[0].notes[0].bend = vec![Bend {
            at: 0.,
            cents: 14.2,
        }];
        p.tracks[0].notes[2].start += 31;
        let mut selection = repeat(1800, "original");
        if let Edit::Repeat(ref mut r) = selection {
            r.ids = vec![3, 1];
        }
        let q = edited(&p, vec![selection]).unwrap();
        let notes = &q.tracks[0].notes;
        assert_eq!(notes.len(), 5);
        assert_eq!(notes[3].bend, notes[0].bend);
        assert_eq!(notes[4].start, 1800 + 960 + 31);
        assert_eq!(notes[4].velocity, notes[2].velocity);
        assert_eq!(q.bars, 1);
    }

    #[test]
    fn no_overwrite_including_sustains_and_rests_but_boundaries_are_free() {
        let mut p = line();
        let at = p.tracks[0].notes[2].end();
        let span = at - 240;
        for start in [at - 1, at, at + 420, at + span - 1, at + span] {
            let mut other = p.tracks[0].notes[0].clone();
            other.id = 4;
            other.start = start;
            other.duration = 8;
            p.tracks[0].notes.truncate(3);
            p.tracks[0].notes.push(other.clone());
            p.next_note = 5;
            p.validate().unwrap();
            assert_eq!(
                edited(&p, vec![repeat(at, "original")]).is_ok(),
                start == at + span
            );
        }
        let mut bass = Track::new(2, "Bass".into(), 2);
        bass.notes.push(Note {
            id: 5,
            step: -24,
            start: at - 200,
            duration: span + 260,
            ..p.tracks[0].notes[0].clone()
        });
        p.tracks.push(bass);
        p.next_track = 3;
        p.next_note = 6;
        let q = edited(&p, vec![repeat(at, "neighbor")]).unwrap();
        assert_eq!(q.tracks[1], p.tracks[1]);
    }

    #[test]
    fn reject_invalid_targets_limits_and_unavailable_choices_atomically() {
        let p = line();
        let at = p.length();
        for r in [
            repeat(u32::MAX, "original"),
            repeat(PPQ * 4 * MAX_BARS, "original"),
            repeat(200, "original"),
            repeat(at, "lift"),
            repeat(at, "unknown"),
        ] {
            assert!(edited(&p, vec![r]).is_err());
        }
        for ids in [vec![], vec![3, 3], vec![4]] {
            let mut op = repeat(at, "original");
            if let Edit::Repeat(ref mut r) = op {
                r.ids = ids;
            }
            assert!(edited(&p, vec![op]).is_err());
        }
        assert!(edited(&p, vec![repeat(at, "neighbor"), repeat(at, "original")]).is_err());
        assert_eq!(p, line());
    }
}
