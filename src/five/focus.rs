//! A single change inside a longer audition. Leave the passage, surrounding
//! notes and bass coverage alone. Only limit which edit can be offered.
use crate::{Result, music::Note, tempo::Clock};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub(super) struct Focus {
    pub note: u32,
    pub previous: Option<u32>,
    pub next: Option<u32>,
    pub index: usize,
    pub count: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Change {
    Approach,
    Neighbor,
    Shift,
}

/// A position may accept several shifts, a bend, or both. Keep it once and
/// return two neighbours instead of sending a second copy of the selection.
pub(super) struct Targets {
    requested: Option<u32>,
    changes: Vec<Option<Change>>,
}

impl Targets {
    pub fn new(requested: Option<u32>, count: usize) -> Self {
        Self {
            requested,
            changes: vec![None; count],
        }
    }

    pub fn offer(&mut self, index: usize, change: Change) {
        self.changes[index] = self.changes[index].max(Some(change));
    }

    pub fn accepts(&self, note: &Note) -> bool {
        self.requested.is_none_or(|id| id == note.id)
    }

    pub fn resolve(&self, notes: &[&Note], clock: &Clock) -> Result<Option<Focus>> {
        let mut best = None;
        let mut rank = None;
        let mut previous = None;
        let mut count = 0;
        for (note, change) in notes.iter().zip(&self.changes) {
            let Some(change) = change else { continue };
            count += 1;
            if let Some(Focus { next, .. }) = &mut best {
                next.get_or_insert(note.id);
            }
            // First try a grid move. For equal durations and velocities,
            // prefer the later occurrence so the opening stays familiar.
            let duration =
                clock.seconds_at(f64::from(note.end())) - clock.seconds_at(f64::from(note.start));
            let score = (*change, (duration * 1000.).round() as u64, note.velocity);
            let take = match self.requested {
                Some(id) => id == note.id,
                None => rank.is_none_or(|r| score >= r),
            };
            if take {
                rank = Some(score);
                best = Some(Focus {
                    note: note.id,
                    previous,
                    next: None,
                    index: count,
                    count: 0,
                });
            }
            previous = Some(note.id);
        }
        if let Some(item) = &mut best {
            item.count = count;
        } else if self.requested.is_some() {
            return Err(
                "Для этой ноты нет отдельного варианта. Выберите другую ноту в выделении".into(),
            );
        }
        Ok(best)
    }
}
