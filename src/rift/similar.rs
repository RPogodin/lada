//! Find factory sounds by listening to the same part of the note. All
//! presets are evaluated at the same two pitches, velocity and tempo.
//! Cache only the fixed bank. No user's drawing or recording is cached.
use super::{Part, Patch, Voice, catalog};
use crate::Result;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::LazyLock;

struct Signature {
    windows: [[f32; 14]; 10],
    gesture: [f32; 9],
}

impl Signature {
    fn new(mut p: Patch, part: Option<Part>) -> Self {
        let mut tint = p.imprint.unwrap_or_default();
        let mut ringing = p.ringing.unwrap_or_default();
        // Compare only what Borrow transfers. Standardise the other
        // controls so that choosing a new hold cannot reorder attacks.
        match part {
            Some(Part::Attack) => {
                p.arrival = None;
                p.bloom = 52.;
                p.motion = 38.;
                p.space = 0.;
                let end = p.path[1];
                p.path[2..].fill(end);
                tint[1] = tint[0];
                ringing[1] = [[0; 3]; 4];
            }
            Some(Part::Hold) => {
                p.family = p.end();
                p.arrival = None;
                p.punch = 67.;
                p.charge = false;
                let start = p.path[2];
                p.path[..2].fill(start);
                tint[0] = tint[1];
                ringing[0] = [[0; 3]; 4];
            }
            None => {}
        }
        if p.imprint.is_some() {
            p.imprint = Some(tint);
        }
        p.ringing = p.ringing.map(|_| ringing);
        let times = match part {
            Some(Part::Attack) => [0.003, 0.011, 0.032, 0.071, 0.126],
            Some(Part::Hold) => {
                let s = p.seconds();
                [s * 0.50, s * 0.63, s * 0.75, s, s + 0.29]
            }
            None => [0.009, 0.054, 0.185, 0.46, 1.12],
        };
        let windows = std::array::from_fn(|i| {
            Voice::profile(&p, if i < 5 { 146.83 } else { 369.99 }, times[i % 5])
        });
        let average = |range: std::ops::Range<usize>, k| {
            let count = range.len() as f32;
            range.map(|i| p.path[i][k]).sum::<f32>() / count
        };
        let gesture = [
            1.19 * p.punch,
            1.07 * p.bloom,
            0.72 * p.motion,
            0.86 * p.space,
            0.71 * average(0..2, 0),
            0.48 * average(0..2, 1),
            0.76 * average(2..5, 0),
            0.60 * average(2..5, 1),
            if p.charge { 22. } else { 0. },
        ]
        .map(|x| x * 0.01);
        Self { windows, gesture }
    }

    fn distance(&self, other: &Self) -> f32 {
        let mut value = 0.;
        for (a, b) in self.windows.iter().zip(&other.windows) {
            for i in 0..a.len() {
                let weight = match i {
                    10 => 1.51,
                    11 => 0.48,
                    12 => 0.84,
                    _ => 1.,
                };
                value += weight * (a[i] - b[i]).powi(2);
            }
        }
        value *= 0.1;
        for (a, b) in self.gesture.iter().zip(other.gesture) {
            value += 0.62 * (a - b).powi(2);
        }
        value
    }
}

fn table(part: Option<Part>) -> Vec<(u16, Signature)> {
    catalog()
        .into_iter()
        .map(|s| (s.id, Signature::new(s.patch, part)))
        .collect()
}

pub(crate) fn order(p: Patch, part: Option<Part>) -> Result<Vec<u16>> {
    p.check()?;
    static WHOLE: LazyLock<Vec<(u16, Signature)>> = LazyLock::new(|| table(None));
    static HEAD: LazyLock<Vec<(u16, Signature)>> = LazyLock::new(|| table(Some(Part::Attack)));
    static TAIL: LazyLock<Vec<(u16, Signature)>> = LazyLock::new(|| table(Some(Part::Hold)));
    let bank = match part {
        Some(Part::Attack) => &HEAD,
        Some(Part::Hold) => &TAIL,
        None => &WHOLE,
    };
    let target = Signature::new(p, part);
    let mut matches: Vec<_> = bank
        .iter()
        .map(|(id, item)| (target.distance(item), *id))
        .collect();
    matches.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    Ok(matches.into_iter().map(|v| v.1).collect())
}

pub(crate) fn reply(args: &Value) -> Result<Value> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Request {
        patch: Patch,
        part: Option<Part>,
    }
    let q: Request = serde_json::from_value(args.clone()).map_err(|e| e.to_string())?;
    let ids = order(q.patch, q.part)?;
    let same = catalog()
        .into_iter()
        .find(|s| s.patch == q.patch)
        .map(|s| s.id);
    Ok(json!({"ids":ids,"same":same}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rift::{COUNT, preset};

    #[test]
    fn every_factory_patch_finds_itself_and_all_other_sounds_once() {
        for s in catalog() {
            let mut ids = order(s.patch, None).unwrap();
            assert_eq!(ids[0], s.id);
            ids.sort_unstable();
            assert_eq!(ids, (1..=COUNT).collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_borrowed_start_and_finish_find_their_respective_donors() {
        let attack = preset(73).unwrap().patch;
        let hold = preset(65).unwrap().patch;
        let both = attack.borrow_part(hold, Part::Hold);
        let a = order(both, Some(Part::Attack)).unwrap();
        let b = order(both, Some(Part::Hold)).unwrap();
        assert_eq!(a[0], 73);
        assert_eq!(b[0], 65);
        assert_eq!(a, order(attack, Some(Part::Attack)).unwrap());
        assert_eq!(b, order(hold, Some(Part::Hold)).unwrap());
        assert_ne!(a, b);
        let mut invalid = both;
        invalid.punch = 101.;
        assert!(order(invalid, None).is_err());
    }
}
