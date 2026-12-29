//! Steps are signed offsets from the reference A4. Never quantize via MIDI.
use crate::Result;
use serde_json::{Value, json};

pub const POPULAR: [i32; 20] = [
    17, 19, 31, 22, 24, 15, 23, 41, 72, 14, 16, 18, 26, 21, 20, 13, 159, 29, 27, 53,
];
pub const MIN_EDO: i32 = 2;
pub const MAX_EDO: i32 = 600;
pub const RATIOS: [(i32, i32); 24] = [
    (1, 1),
    (33, 32),
    (16, 15),
    (12, 11),
    (10, 9),
    (9, 8),
    (8, 7),
    (7, 6),
    (6, 5),
    (11, 9),
    (5, 4),
    (9, 7),
    (13, 10),
    (4, 3),
    (11, 8),
    (7, 5),
    (3, 2),
    (8, 5),
    (13, 8),
    (5, 3),
    (7, 4),
    (11, 6),
    (15, 8),
    (2, 1),
];

pub fn check(edo: i32, reference: f64) -> Result<()> {
    if !(MIN_EDO..=MAX_EDO).contains(&edo) {
        return Err("Число делений должно быть от 2 до 600".into());
    }
    if !(380.0..=500.0).contains(&reference) {
        return Err("Укажите частоту A4 от 380 до 500 Гц".into());
    }
    Ok(())
}
pub fn hz(edo: i32, reference: f64, step: i32, fine: f64) -> f64 {
    reference * (step as f64 / edo as f64 + fine / 1200.).exp2()
}
pub fn nearest(edo: i32, ratio: f64) -> i32 {
    (ratio.log2() * edo as f64).round() as i32
}
pub fn remap(step: i32, from: i32, to: i32) -> i32 {
    (step as f64 * to as f64 / from as f64).round() as i32
}
pub fn cents(edo: i32, step: i32) -> f64 {
    1200. * step as f64 / edo as f64
}
pub fn snap(written_cents: f64, edo: i32) -> i32 {
    ((written_cents * edo as f64 / 1200.).round() as i32).clamp(-5 * edo, 4 * edo)
}
pub fn ratios(edo: i32) -> Vec<Value> {
    RATIOS
        .iter()
        .map(|&(a, b)| {
            let r = a as f64 / b as f64;
            let s = nearest(edo, r);
            json!({"ratio":format!("{a}/{b}"),"steps":s,"cents":cents(edo,s),
               "error":cents(edo,s)-1200.*r.log2()})
        })
        .collect()
}
/// Return the ratio in cents. Limit both the representation and the resulting
/// register. Small positive integers give useful spellings such as 11/9.
pub fn ratio_cents(s: &str) -> Result<f64> {
    let message = "Укажите отношение частот от 1/4 до 4/1 в виде дроби, например 11/8";
    let (a, b) = s.split_once('/').ok_or(message)?;
    let read = |n: &str| {
        n.parse::<u16>()
            .ok()
            .filter(|k| (1..=4096).contains(k))
            .ok_or(message)
    };
    let r = read(a)? as f64 / read(b)? as f64;
    if !(0.25..=4.).contains(&r) {
        return Err(message.into());
    }
    Ok(1200. * r.log2())
}

/// Check the size of every generic interval around the octave. A two-size
/// step pattern by itself does not imply a moment of symmetry.
fn mos(edo: i32, generator: i32, count: usize) -> Option<(Vec<i32>, usize, i32, i32)> {
    let mut v: Vec<_> = (-1..count as i32 - 1)
        .map(|i| (i * generator).rem_euclid(edo))
        .collect();
    v.sort_unstable();
    v.dedup();
    if v.len() != count {
        return None;
    }
    let dist =
        |i: usize, d: usize| v[(i + d) % count] + if i + d >= count { edo } else { 0 } - v[i];
    let small = (0..count).map(|i| dist(i, 1)).min()?;
    let large = (0..count).map(|i| dist(i, 1)).max()?;
    if large == small {
        return None;
    }
    for d in 1..=count / 2 {
        let a = dist(0, d);
        let mut b = None;
        for i in 1..count {
            let k = dist(i, d);
            if k != a {
                if b.is_some_and(|j| j != k) {
                    return None;
                }
                b = Some(k);
            }
        }
    }
    let big = (0..count).filter(|&i| dist(i, 1) == large).count();
    Some((v, big, large, small))
}
/// Equal-step projections and pure-ratio projections are kept distinct.
pub fn scales(edo: i32) -> Vec<Value> {
    let en = crate::language::english();
    let mut list = Vec::new();
    for (name, pattern) in [
        ("Мажор", &[0, 2, 4, 5, 7, 9, 11][..]),
        ("Минор", &[0, 2, 3, 5, 7, 8, 10]),
        ("Дорийский", &[0, 2, 3, 5, 7, 9, 10]),
        ("Пентатоника", &[0, 3, 5, 7, 10]),
        ("Лидийский", &[0, 2, 4, 6, 7, 9, 11]),
        ("Гармонический минор", &[0, 2, 3, 5, 7, 8, 11]),
        ("Опоры 12-EDO", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
    ] {
        let v: Vec<i32> = pattern.iter().map(|&x| remap(x, 12, edo)).collect();
        if v.windows(2).all(|p| p[0] < p[1]) && v.last() < Some(&edo) {
            list.push(json!({"name":crate::language::text(name,en),"steps":v}));
        }
    }
    for (name, degrees) in [
        (
            "Гармоники 8–15",
            &[
                (1, 1),
                (9, 8),
                (5, 4),
                (11, 8),
                (3, 2),
                (13, 8),
                (7, 4),
                (15, 8),
            ][..],
        ),
        (
            "Нейтральные терции",
            &[(1, 1), (9, 8), (11, 9), (4, 3), (3, 2), (18, 11), (11, 6)],
        ),
        (
            "Септимальный",
            &[(1, 1), (8, 7), (7, 6), (4, 3), (3, 2), (12, 7), (7, 4)],
        ),
    ] {
        let mut v: Vec<_> = degrees
            .iter()
            .map(|&(a, b)| nearest(edo, a as f64 / b as f64) % edo)
            .collect();
        v.sort_unstable();
        v.dedup();
        if v.len() >= 5 {
            list.push(json!({"name":crate::language::text(name,en),"steps":v}));
        }
    }
    // A chain of fifths is especially useful where a 12-step projection misses the third.
    for count in [5, 7, 9, 12] {
        let fifth = nearest(edo, 1.5);
        let mut steps: Vec<_> = (-1..count - 1)
            .map(|i| (i * fifth).rem_euclid(edo))
            .collect();
        steps.sort_unstable();
        steps.dedup();
        if steps.len() == count as usize && !list.iter().any(|v| v["steps"] == json!(steps)) {
            list.push(json!({"name":format!("{} · {count}",crate::language::text("Цепь квинт",en)),"steps":steps}));
        }
    }
    // Keep a compact palette of non-duplicate EDO-specific scales. Try
    // several generators and prefer approachable sizes and non-tiny steps.
    let mut signatures = std::collections::BTreeSet::new();
    for (a, b) in [
        (3, 2),
        (5, 4),
        (7, 4),
        (11, 8),
        (13, 8),
        (7, 6),
        (9, 8),
        (6, 5),
        (11, 9),
        (4, 3),
    ] {
        let g = nearest(edo, a as f64 / b as f64);
        for count in [7, 9, 5, 8, 6, 10, 11, 12, 13, 15] {
            let Some((steps, big, large, small)) = mos(edo, g, count) else {
                continue;
            };
            if large > 5 * small
                || list.iter().any(|v| v["steps"] == json!(steps))
                || !signatures.insert((big, count - big))
            {
                continue;
            }
            list.push(
                json!({"name":format!("MOS · {big}L {}s · {a}/{b}",count-big),"steps":steps,
                "generator":g,"target":format!("{a}/{b}"),"large":large,"small":small}),
            );
            break;
        }
        if signatures.len() == 5 {
            break;
        }
    }
    list
}
pub fn table(edo: i32, reference: f64) -> Result<Value> {
    check(edo, reference)?;
    Ok(
        json!({"edo":edo,"reference_hz":reference,"step_cents":1200./edo as f64,
        "ratios":ratios(edo),"scales":scales(edo),"popular":POPULAR,"quick":[5,7,9,12],"presets":crate::temperament::presets()}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_temperaments() {
        for n in MIN_EDO..=MAX_EDO {
            assert_eq!(hz(n, 440., -n, 0.), 220.);
            assert_eq!(hz(n, 440., n, 0.), 880.);
            assert!(hz(n, 440., -1, 0.) < 440.);
            for (p, q) in RATIOS {
                let r = p as f64 / q as f64;
                assert!(
                    (cents(n, nearest(n, r)) - 1200. * r.log2()).abs() <= 600. / n as f64 + 1e-8
                );
            }
            for scale in scales(n) {
                let v: Vec<i32> = serde_json::from_value(scale["steps"].clone()).unwrap();
                assert!(v[0] == 0 && v.windows(2).all(|p| p[0] < p[1]) && v.last().unwrap() < &n);
            }
        }
        assert_eq!(nearest(31, 1.5), 18);
        assert_eq!(nearest(19, 1.5), 11);
    }
    #[test]
    fn generated_scales() {
        let (steps, big, large, small) = mos(12, 7, 7).unwrap();
        assert_eq!(steps, [0, 2, 4, 5, 7, 9, 11]);
        assert_eq!((big, large, small), (5, 2, 1));
        assert!(mos(12, 7, 6).is_none());
        for n in POPULAR {
            let choices = scales(n);
            assert!(
                choices.iter().any(|v| v.get("generator").is_some()),
                "Missing MOS for {n} EDO"
            );
            for entry in choices.iter().filter(|v| v.get("generator").is_some()) {
                let steps: Vec<i32> = serde_json::from_value(entry["steps"].clone()).unwrap();
                for d in 1..steps.len() {
                    let mut gaps = std::collections::BTreeSet::new();
                    for i in 0..steps.len() {
                        gaps.insert((steps[(i + d) % steps.len()] - steps[i]).rem_euclid(n));
                    }
                    assert!(gaps.len() <= 2);
                }
            }
        }
    }
}
