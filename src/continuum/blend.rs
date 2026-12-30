//! Same-track unison protection. Work on a private playback copy before
//! audio starts. Preserve independent note IDs, attacks, tuning and ADSRs.
//! Adjacent notes with no overlap need no correction.
use crate::{modulation::Axis, modulation::Control, music::*};
use std::collections::BTreeMap;

const WIDTH: f64 = 20.; // outside this band, leave the interval alone
const RAMP: f64 = 24.; // about 12.5 ms at 120 BPM

// Add a piecewise-linear proximity weight using slope changes. This makes
// simultaneous three-way crossings additive without repeatedly resampling.
#[derive(Clone, Copy)]
struct Change {
    tick: f64,
    slope: f64,
    value: f64,
}
fn proximity(a: &Note, b: &Note, base: f64) -> Vec<(f64, f64)> {
    let from = a.start.max(b.start) as f64;
    let to = a.end().min(b.end()) as f64;
    let mut keys = vec![from, to];
    for n in [a, b] {
        keys.extend(
            n.bend
                .iter()
                .map(|p| n.start as f64 + p.at * n.duration as f64)
                .filter(|&t| t > from && t < to),
        );
    }
    keys.sort_by(f64::total_cmp);
    keys.dedup();
    let offset = |n: &Note, t| bend_at(&n.bend, (t - n.start as f64) / n.duration as f64);
    let delta = |t| base + offset(a, t) - offset(b, t);
    let weight = |d: f64| (1. - d.abs() / WIDTH).max(0.);
    let mut start = from;
    let mut left = delta(from);
    let mut path = vec![(start, weight(left))];
    for &end in &keys[1..] {
        let right = delta(end);
        // Keep the crossing exactly even for very fast opposing glides.
        let direction = (right - left).signum();
        for target in [-WIDTH * direction, 0., WIDTH * direction] {
            if target > left.min(right) && target < left.max(right) {
                let t = start + (end - start) * (target - left) / (right - left);
                path.push((t, weight(target)));
            }
        }
        path.push((end, weight(right)));
        start = end;
        left = right;
    }
    path
}
fn add(changes: &mut Vec<Change>, n: &Note, path: &[(f64, f64)]) {
    let (begin, attack) = path[0];
    let (end, release) = *path.last().unwrap();
    let mut prev = ((begin - RAMP).max(n.start as f64), 0.);
    let mut slope = 0.;
    let tail = ((end + RAMP).min(n.end() as f64), 0.);
    for &(t, w) in path.iter().chain([&tail]) {
        let span = t - prev.0;
        if span > 1e-7 {
            let next = (w - prev.1) / span;
            if (next - slope).abs() > 1e-14 {
                changes.push(Change {
                    tick: prev.0,
                    slope: next - slope,
                    value: 0.,
                });
            }
            slope = next;
        } else if prev.0 == n.start as f64 && attack > 0. {
            changes.push(Change {
                tick: prev.0,
                slope: 0.,
                value: attack,
            });
        }
        prev = (t, w);
    }
    if release > 0. && tail.0 > end {
        changes.push(Change {
            tick: tail.0,
            slope: -slope,
            value: 0.,
        });
    }
}
fn apply(n: &mut Note, mut changes: Vec<Change>) {
    if changes.is_empty() {
        return;
    }
    let start = n.start as f64;
    let duration = n.duration as f64;
    for at in n.modulation.level.iter().map(|p| p.at).chain([0., 1.]) {
        changes.push(Change {
            tick: start + at * duration,
            slope: 0.,
            value: 0.,
        });
    }
    changes.sort_by(|a, b| a.tick.total_cmp(&b.tick));
    let mut out: Vec<Control> = vec![];
    let (mut value, mut slope, mut prev) = (0., 0., start);
    for change in changes {
        value += (change.tick - prev) * slope + change.value;
        slope += change.slope;
        prev = change.tick;
        let at = ((prev - start) / duration).clamp(0., 1.);
        let v = Axis::Level.value(&n.modulation, at) / (1. + value.max(0.));
        if out.last().is_some_and(|p| at - p.at < 1e-10) {
            out.pop();
        }
        out.push(Control { at, value: v });
    }
    n.modulation.level = out;
}

/// Only allocate a second project when an actual collision is found. The
/// generated level curves never affect saved scores or later edits.
pub(crate) fn balanced(p: &Project) -> Option<Project> {
    let mut copy = None;
    // Bound adversarial dense, very long chords in the same way as other
    // preparation tables. Keep processing the notes even if the table fills.
    let mut remaining = TOTAL_POINTS * 8;
    // Count non-intersecting pairs as work too. A pathological file can
    // contain 50,000 simultaneous notes at unrelated pitches.
    let mut work = TOTAL_POINTS * 128;
    for (ti, t) in p.tracks.iter().enumerate() {
        if !t.notes.iter().any(|n| n.modulation.blend) {
            continue;
        }
        let mut order: Vec<_> = (0..t.notes.len()).collect();
        order.sort_by_key(|&i| (t.notes[i].start, t.notes[i].id));
        let mut active = Vec::<usize>::new();
        let pitches: Vec<_> = t
            .notes
            .iter()
            .map(|n| {
                let base = p.cents(n.step) + n.fine;
                let mut low = base + bend_at(&n.bend, 0.);
                let mut high = low;
                for b in &n.bend {
                    low = low.min(base + b.cents);
                    high = high.max(base + b.cents);
                }
                (base, low, high)
            })
            .collect();
        let mut curves = BTreeMap::<usize, Vec<Change>>::new();
        for i in order {
            let a = &t.notes[i];
            let (base, low, high) = pitches[i];
            work = work.saturating_sub(active.len());
            if work == 0 {
                break;
            }
            active.retain(|&j| t.notes[j].end() > a.start);
            for &j in &active {
                let b = &t.notes[j];
                if !a.modulation.blend && !b.modulation.blend {
                    continue;
                }
                let (other, bottom, top) = pitches[j];
                if low - top >= WIDTH || bottom - high >= WIDTH {
                    continue;
                }
                work = work.saturating_sub(a.bend.len() + b.bend.len());
                if work == 0 {
                    break;
                }
                let path = proximity(a, b, base - other);
                if path.iter().all(|p| p.1 == 0.) {
                    continue;
                }
                let cost = 2 * (path.len() + 2);
                if remaining < cost {
                    remaining = 0;
                    break;
                }
                remaining -= cost;
                add(curves.entry(i).or_default(), a, &path);
                add(curves.entry(j).or_default(), b, &path);
            }
            if remaining == 0 || work == 0 {
                break;
            }
            active.push(i);
        }
        if !curves.is_empty() {
            let dest = &mut copy.get_or_insert_with(|| p.clone()).tracks[ti];
            for (i, c) in curves {
                apply(&mut dest.notes[i], c);
            }
        }
        if remaining == 0 || work == 0 {
            break;
        }
    }
    copy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crossing_softens_both_voices_only_near_unison() {
        let mut p = Project::blank();
        for (start, end) in [(-120., 120.), (120., -120.)] {
            let mut n = crate::contour::glide(&[(0, start), (960, end)], p.grid(), 96)
                .unwrap()
                .remove(0);
            n.id = p.tracks[0].notes.len() as u32 + 1;
            n.modulation.blend = n.id == 1;
            n.modulation.level = vec![
                Control {
                    at: 0.,
                    value: 110.,
                },
                Control { at: 1., value: 70. },
            ];
            p.tracks[0].notes.push(n);
        }
        let copy = balanced(&p).unwrap();
        for (old, n) in p.tracks[0].notes.iter().zip(&copy.tracks[0].notes) {
            assert_eq!(n.bend, old.bend);
            for t in [0., 0.4, 0.5, 0.6, 1.] {
                let before = Axis::Level.value(&old.modulation, t);
                let expected = if t == 0.5 { before / 2. } else { before };
                assert!((Axis::Level.value(&n.modulation, t) - expected).abs() < 1e-8);
            }
        }
        p.tracks[0].notes[0].modulation.blend = false;
        assert!(balanced(&p).is_none());
    }
}
