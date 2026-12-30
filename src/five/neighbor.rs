//! A single upper or lower neighbour between repeated attacks. Keep
//! the arrival on its original pitch and preserve the player's rhythm.
use super::{focus, phrase::Movement};
use crate::{
    music::{Note, Project},
    tempo::Clock,
};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Neighbor {
    pub note: u32,
    pub cents: f64,
    pub edits: [Movement; 1],
}

// A narrow local gap can exist even if no alternate third or seventh
// is available. The picker still needs to offer short repeated notes.
pub(crate) fn supports_neighbors(p: &Project) -> bool {
    let rows = if p.temperament.is_some() { p.edo } else { 1 };
    (0..rows).any(|s| move_by(p, s, false).is_some())
}

// Use the same distance at every octave, including negative pitches
// halfway between two rows. Unequal tunings need the actual local gap.
fn move_by(p: &Project, step: i32, above_bass: bool) -> Option<(i32, f64)> {
    let grid = p.grid();
    let from = p.cents(step);
    for sign in [1, -1] {
        // The reference is known to be below this pitch. Moving up
        // preserves that ordering even if the bass has a fine offset.
        if above_bass && sign < 0 {
            break;
        }
        let count = if grid.temperament.is_some() {
            (grid.nearest(from + f64::from(sign) * 50.) - step).abs()
        } else {
            grid.nearest(50.)
        }
        .max(1);
        let delta = count * sign;
        if (-5 * p.edo..=4 * p.edo).contains(&(step + delta)) {
            let cents = p.cents(step + delta) - from;
            if cents.abs() <= super::phrase::MAX_MOVE {
                return Some((delta, cents));
            }
        }
    }
    None
}

pub(super) fn suggest(
    p: &Project,
    clock: &Clock,
    selection: &super::Selection,
    notes: &[&Note],
    line: &[(usize, bool)],
    targets: &mut focus::Targets,
) -> Option<Neighbor> {
    let seconds = |tick| clock.seconds_at(f64::from(tick));
    let mut best = None;
    let mut rank = None;
    // All three notes must be heard even in selected-only playback.
    // The full track indices catch skipped notes and chord voices.
    for window in line.windows(3) {
        let i = window[1].0;
        if window[0].0 + 1 != i || i + 1 != window[2].0 {
            continue;
        }
        let [a, b, c] = [notes[i - 1], notes[i], notes[i + 1]];
        if [a, b, c]
            .iter()
            .any(|n| n.step != b.step || (n.fine - b.fine).abs() > 1e-7 || !n.bend.is_empty())
        {
            continue;
        }
        let [(start, end), (on, off), (back, release)] =
            [a, b, c].map(|n| (seconds(n.start), seconds(n.end())));
        let duration = off - on;
        if on - end > 0.100 + 1e-9
            || back - off > 0.100 + 1e-9
            || end - start + 1e-9 < 0.060
            || duration + 1e-9 < 0.060
            || duration > release - back + 1e-9
        {
            continue;
        }
        let Some((steps, cents)) = move_by(p, b.step, selection.bass_track.is_some()) else {
            continue;
        };
        targets.offer(i, focus::Change::Neighbor);
        if !targets.accepts(b) {
            continue;
        }
        // Prefer a brief, light repetition. Leave ties in playback order.
        let key = ((duration * 1000.).round() as u32, b.velocity);
        if rank.is_none_or(|old| key < old) {
            rank = Some(key);
            best = Some((b.id, steps, cents));
        }
    }
    let (note, steps, cents) = best?;
    Some(Neighbor {
        note,
        cents,
        edits: [Movement {
            track: selection.track,
            ids: vec![note],
            steps,
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temperament::Temperament;

    #[test]
    fn short_repeats_are_reachable_in_the_editor() {
        use Temperament::*;
        let mut p = Project::blank();
        for tuning in [Just, Pythagorean, Meantone, Slendro, Pelog] {
            p.temperament = Some(tuning);
            p.edo = tuning.rows();
            assert_eq!(
                supports_neighbors(&p),
                matches!(tuning, Pythagorean | Meantone)
            );
        }
    }

    #[test]
    fn neighbor_uses_available_rows_and_respects_both_keyboard_limits() {
        let mut p = Project::blank();
        for edo in 2..=600 {
            p.edo = edo;
            assert_eq!(supports_neighbors(&p), edo >= 12);
            for step in [-5 * edo, -1, 0, 4 * edo] {
                let found = move_by(&p, step, false);
                if edo < 12 {
                    assert!(found.is_none());
                    continue;
                }
                let (delta, cents) = found.unwrap();
                assert!((-5 * edo..=4 * edo).contains(&(step + delta)));
                assert_eq!(delta.abs(), (f64::from(edo) / 24.).round() as i32);
                assert!((cents - 1200. * f64::from(delta) / f64::from(edo)).abs() < 1e-7);
                assert_eq!(delta < 0, step == 4 * edo);
            }
            assert!(move_by(&p, 4 * edo, true).is_none());
        }
        p.temperament = Some(Temperament::Pythagorean);
        p.edo = 7;
        let (delta, cents) = move_by(&p, -1, false).unwrap();
        assert_eq!(delta, 1);
        assert!((cents - 90.225).abs() < 0.001);
        assert_eq!(move_by(&p, 0, false).unwrap().0, -1);
        assert!(move_by(&p, 0, true).is_none());
        assert!(move_by(&p, 1, false).is_none());
    }
}
