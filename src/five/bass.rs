//! An explicit backing track lets the player choose changing references.
//! A bass note is a point of comparison, not a chord-root estimate.
use crate::{
    Result,
    automation::Lane,
    music::{Note, Project},
};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

fn held_cents(p: &Project, bass: &Note, lead: &Note) -> Option<f64> {
    let bend = bass.bend_at_tick(lead.start);
    let same = |c: f64| (c - bend).abs() <= 1e-7;
    // A bend can return to its starting value inside the note. Test
    // every interior breakpoint as well as both ends of this overlap.
    if !same(bass.bend_at_tick(lead.end()))
        || bass.bend.iter().any(|pt| {
            let tick = bass.start as f64 + pt.at * bass.duration as f64;
            tick > lead.start as f64 && tick < lead.end() as f64 && !same(pt.cents)
        })
    {
        return None;
    }
    let cents = p.cents(bass.step) + bass.fine + bend;
    (cents < p.cents(lead.step) + lead.fine + lead.bend_at_tick(lead.start)).then_some(cents)
}

/// Return the melody index and the reference on its actual keyboard.
/// Work in onset order so dense arrangements never scan the full
/// accompaniment once per melody note.
pub(super) fn references(
    p: &Project,
    id: u32,
    melody: u32,
    notes: &[&Note],
    line: &[(usize, bool)],
) -> Result<Vec<(usize, i32)>> {
    let t = p.track(id)?;
    if id == melody || !p.audible(t) || t.gain <= 0. {
        return Err("Для баса выберите другую звучащую дорожку".into());
    }
    let mut bass: Vec<_> = t.notes.iter().collect();
    bass.sort_unstable_by_key(|n| (n.start, n.id));
    let mut active = BinaryHeap::new();
    let mut cursor = 0;
    let mut references = Vec::new();
    for &(i, _) in line {
        let lead = notes[i];
        while cursor < bass.len() && bass[cursor].start <= lead.start {
            active.push(Reverse((bass[cursor].end(), cursor)));
            cursor += 1;
        }
        while active
            .peek()
            .is_some_and(|Reverse((end, _))| *end <= lead.start)
        {
            active.pop();
        }
        if active.len() != 1
            || bass.get(cursor).is_some_and(|n| n.start < lead.end())
            || t.automation.at(Lane::Expression, lead.start) <= 0.
        {
            continue;
        }
        let &Reverse((end, k)) = active.peek().unwrap();
        if end >= lead.end()
            && let Some(cents) = held_cents(p, bass[k], lead)
        {
            let root = p.grid().nearest(cents).rem_euclid(p.edo);
            references.push((i, root));
        }
    }
    Ok(references)
}
