//! Predict if the chosen patch can play every note on its assigned channels.
//! Both real-time hosts use the same keyboard and pitch-wheel calculation.
use crate::{
    music::{Bend, Project, Track},
    temperament::Grid,
};
/// Choose the closest base key that can carry the entire bend, including
/// the attack. This also covers a wide one-way slide from a detuned row.
pub(crate) fn key(pitch: f64, curve: &[Bend], range: u8) -> (u8, bool) {
    let (lo, hi) = bounds(pitch, curve);
    keyboard(pitch, lo, hi, range)
}
fn bounds(pitch: f64, curve: &[Bend]) -> (f64, f64) {
    let (mut lo, mut hi) = (pitch, pitch);
    for b in curve {
        let p = pitch + b.cents / 100.;
        lo = lo.min(p);
        hi = hi.max(p)
    }
    (lo, hi)
}
fn keyboard(pitch: f64, lo: f64, hi: f64, range: u8) -> (u8, bool) {
    let a = (hi - range as f64 - 1e-8).ceil().max(0.);
    let b = (lo + range as f64 + 1e-8).floor().min(127.);
    if a > b {
        return (pitch.round().clamp(0., 127.) as u8, true);
    }
    (pitch.round().clamp(a, b) as u8, false)
}
pub(crate) fn midi(grid: Grid, hz: f64, step: i32, fine: f64) -> f64 {
    69. + 12. * (hz / 440.).log2() + (grid.cents(step) + fine) / 100.
}
pub(crate) fn wheel(pitch: f64, key: u8, bend: u8) -> u16 {
    (8192. + (pitch - key as f64) * 8192. / bend as f64)
        .round()
        .clamp(0., 16383.) as u16
}

#[derive(serde::Serialize, Debug)]
pub(crate) struct Suggestion {
    bend: u32,
    simultaneous: usize,
    shared: bool,
}

pub(crate) fn suggest(p: &Project, t: &Track) -> Suggestion {
    let mut result = Suggestion {
        bend: 1,
        simultaneous: 1,
        shared: true,
    };
    let mut notes: Vec<_> = t.notes.iter().collect();
    notes.sort_unstable_by_key(|n| n.start);
    let mut active: Vec<(u32, f64, f64, bool)> = Vec::new();
    for n in notes {
        let pitch = midi(p.grid(), p.reference_hz, n.step, n.fine);
        let (lo, hi) = bounds(pitch, &n.bend);
        // The integer closest to the middle of the span minimizes the
        // required wheel range. Include the limits of the MIDI keyboard.
        let best = ((lo + hi) * 0.5).round().clamp(0., 127.);
        let required = ((hi - best).max(best - lo) - 1e-8).ceil() as u32;
        result.bend = result.bend.max(required);
        active.retain(|&(end, _, _, _)| end > n.start);
        let key = pitch.round().clamp(0., 127.);
        let offset = pitch - key;
        let moving = super::moves_channel(n);
        if result.shared
            && active.iter().any(|&(_, k, x, dynamic)| {
                moving || dynamic || k == key || (x - offset).abs() > 1e-8
            })
        {
            result.shared = false;
        }
        active.push((n.end(), key, offset, moving));
        result.simultaneous = result.simultaneous.max(active.len());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn routing_follows_bends_overlaps_and_key_limits() {
        let mut p = Project::blank();
        p.edo = 24;
        let note = |id, step, start| crate::music::Note {
            id,
            step,
            start,
            duration: 480,
            velocity: 85,
            fine: 0.,
            bend: vec![],
            modulation: Default::default(),
        };
        let mut t = Track::new(1, "Synth".to_owned(), 1);
        t.notes = vec![note(1, 14, 0), note(2, 0, 0), note(3, 1, 480)];
        assert!(suggest(&p, &t).shared);
        t.notes[2].start = 479;
        assert!(!suggest(&p, &t).shared);
        assert_eq!(suggest(&p, &t).simultaneous, 3);
        t.notes[2].start = 480;
        t.notes[0].bend.push(Bend {
            at: 0.5,
            cents: 701.,
        });
        let r = suggest(&p, &t);
        assert!(!r.shared);
        assert_eq!(r.simultaneous, 2);
        assert_eq!(r.bend, 4);
        assert!(!key(76., &t.notes[0].bend, 4).1);
        assert!(key(76., &t.notes[0].bend, 3).1);
        t.notes = vec![note(1, 172, 0)];
        assert_eq!(suggest(&p, &t).bend, 28);
    }
}
