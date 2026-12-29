//! Fit one constant pitch offset per *written* note across a phrase. Anchor
//! voices and pitches crossing an edit boundary never move, even for one tick.
//! The sparse least-squares objective is convex. Coordinate minimization from
//! zero and a final convex blend preserve the option to leave the EDO alone.
use super::gcd;
use crate::{Result, music::*, tempo::Clock, tuning};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const PAIR_LIMIT: usize = 131_072;
const SEGMENT_LIMIT: usize = 2_000_000;
const MIN_SECONDS: f64 = 0.03;
#[derive(Clone, Copy, Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub track: Option<u32>,
    pub anchor_track: Option<u32>,
    pub prime: Option<u8>,
    pub max_cents: Option<f64>,
    pub strength: Option<f64>,
}
#[derive(Debug, Serialize)]
pub struct Change {
    pub track: u32,
    pub note: u32,
    pub at: u32,
    pub step: i32,
    pub before: f64,
    pub correction_cents: f64,
    pub after: f64,
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub from: u32,
    pub to: u32,
    pub notes: usize,
    pub prime: u8,
    pub strength: f64,
    pub limit_cents: f64,
    pub anchor_track: Option<u32>,
    pub track: Option<u32>,
    pub fixed: usize,
    pub crossing: usize,
    pub pairs: usize,
    pub skipped: usize,
    pub before_rms_cents: Option<f64>,
    pub after_rms_cents: Option<f64>,
    pub changed: usize,
    pub moved: usize,
    pub max_cents: f64,
    pub examples: Vec<Change>,
}

struct Voice<'a> {
    note: &'a Note,
    locator: (usize, usize),
    base: f64,
    anchored: bool,
    fixed: bool,
    low: f64,
    high: f64,
    duration: f64,
}
#[derive(Clone, Copy)]
pub(super) struct Ratio {
    pub(super) pair: (i32, i32),
    pub(super) cents: f64,
    unison: bool,
    pub(super) weight: f64,
}
pub(super) fn palette(prime: u8) -> Vec<Ratio> {
    let fits = |mut n: i32| {
        for k in [2, 3, 5, 7, 11, 13] {
            if k > prime as i32 {
                break;
            }
            while n % k == 0 {
                n /= k
            }
        }
        n == 1
    };
    let mut set = BTreeSet::new();
    for (a, b) in tuning::RATIOS {
        if a == 2 && b == 1 || !fits(a) || !fits(b) {
            continue;
        }
        set.insert((a, b));
        if a != b {
            let g = gcd(2 * b, a);
            set.insert((2 * b / g, a / g));
        }
    }
    set.into_iter()
        .map(|(a, b)| {
            // A ratio and its inversion get the same weight. Prefer coincident
            // low harmonics when different intervals compete for one voice.
            let g = gcd(2 * b, a);
            let complexity = (a * b).min((2 * b / g) * (a / g));
            Ratio {
                pair: (a, b),
                cents: 1200. * (a as f64 / b as f64).log2(),
                unison: a == b,
                weight: 1. / (complexity as f64).sqrt(),
            }
        })
        .collect()
}
#[derive(Debug)]
struct Interval {
    seconds: f64,
    mean: f64,
    variance: f64,
}
fn melody(n: &Note, t: f64) -> f64 {
    bend_at(&n.bend, (t - n.start as f64) / n.duration as f64)
}
/// Integrate linear pitch trajectories in physical seconds, splitting at
/// both gestures' fractional breakpoints and every tempo boundary. The
/// integral of a linear ramp squared is dt * (a² + ab + b²) / 3.
fn interval(
    clock: &Clock,
    a: &Note,
    b: &Note,
    start: u32,
    end: u32,
    work: &mut usize,
    points: &mut Vec<f64>,
) -> Result<Interval> {
    let t0 = clock.seconds_at(start as f64);
    let seconds = clock.seconds_at(end as f64) - t0;
    if a.bend.is_empty() && b.bend.is_empty() {
        return Ok(Interval {
            seconds,
            mean: 0.,
            variance: 0.,
        });
    }
    points.clear();
    for n in [a, b] {
        points.extend(
            n.bend
                .iter()
                .map(|pt| n.start as f64 + pt.at * n.duration as f64)
                .filter(|t| *t > start as f64 && *t < end as f64),
        );
    }
    points.extend(clock.inside(start, end).map(f64::from));
    points.push(end as f64);
    *work += points.len();
    if *work > SEGMENT_LIMIT {
        return Err("Слишком много участков изгиба и темпа. Сократите фрагмент".into());
    }
    points.sort_unstable_by(f64::total_cmp);
    let at = |t| melody(b, t) - melody(a, t);
    let (mut prev, mut x) = (t0, at(start as f64));
    let (mut sum, mut energy) = (0., 0.);
    for &tick in points.iter() {
        let t = clock.seconds_at(tick);
        let y = at(tick);
        let dt = t - prev;
        sum += dt * (x + y) / 2.;
        energy += dt * (x * x + x * y + y * y) / 3.;
        x = y;
        prev = t;
    }
    let mean = sum / seconds;
    Ok(Interval {
        seconds,
        mean,
        variance: (energy / seconds - mean * mean).max(0.),
    })
}
struct Pair {
    i: usize,
    j: usize,
    weight: f64,
    error: f64,
    variance: f64,
    seconds: f64,
}
fn pair(i: usize, j: usize, v: &[Voice], edo: i32, ratios: &[Ratio], iv: Interval) -> Option<Pair> {
    // Short overlaps can be artifacts of legato. Leave intentional large
    // glissandi and distinct microtonal neighbors near the unison alone.
    if iv.seconds < MIN_SECONDS || iv.variance > 9. * 9. {
        return None;
    }
    let (a, b) = (&v[i], &v[j]);
    let gap = b.base - a.base + iv.mean;
    let (best, error) = ratios
        .iter()
        .map(|r| {
            let d = gap - r.cents;
            (r, d - (d / 1200.).round() * 1200.)
        })
        .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
    if error.abs() > 36. || (best.unison && (b.note.step - a.note.step) % edo != 0) {
        return None;
    }
    let velocity = a.note.velocity as f64 * b.note.velocity as f64 / (127. * 127.);
    Some(Pair {
        i,
        j,
        error,
        variance: iv.variance,
        seconds: iv.seconds,
        weight: iv.seconds * best.weight * velocity,
    })
}

/// Lock the lowest written pitch on each nonempty polyphonic segment.
/// Consider note-offs too, since the low voice may change between attacks.
fn bass(voices: &mut [Voice], from: u32, to: u32) {
    let mut edges = Vec::with_capacity(2 * voices.len());
    for (i, v) in voices.iter().enumerate() {
        edges.push((v.note.start.max(from), true, i));
        edges.push((v.note.end().min(to), false, i));
    }
    edges.sort_unstable();
    let mut active = Vec::new();
    for (index, &(tick, starts, i)) in edges.iter().enumerate() {
        if starts {
            active.push(i)
        } else {
            active.retain(|&j| j != i)
        }
        if active.len() <= 1 || edges.get(index + 1).is_some_and(|x| x.0 == tick) {
            continue;
        }
        let &low = active
            .iter()
            .min_by(|&&i, &&j| {
                voices[i]
                    .base
                    .total_cmp(&voices[j].base)
                    .then(voices[i].note.id.cmp(&voices[j].note.id))
            })
            .unwrap();
        voices[low].anchored = true;
        voices[low].fixed = true;
    }
}
#[derive(Default)]
struct Row {
    links: Vec<(usize, f64)>,
    denominator: f64,
    rhs: f64,
    seconds: f64,
}
fn fit(voices: &mut [Voice], pairs: &[Pair], cancelled: &dyn Fn() -> bool) -> Result<Vec<f64>> {
    let mut rows: Vec<Row> = (0..voices.len()).map(|_| Row::default()).collect();
    for &Pair {
        i,
        j,
        weight,
        error,
        seconds,
        ..
    } in pairs
    {
        for (u, v, sign) in [(i, j, 1.), (j, i, -1.)] {
            let row = &mut rows[u];
            row.links.push((v, weight));
            row.denominator += weight;
            row.rhs += weight * error * sign;
            row.seconds += seconds;
        }
    }
    // A disconnected island must not acquire an arbitrary pitch reference.
    // In particular, keep the arrangement still while an explicit anchor
    // track is resting and has no sustained connections to that island.
    let mut reached: Vec<_> = voices.iter().map(|v| v.anchored).collect();
    let mut open: Vec<_> = (0..reached.len()).filter(|&i| reached[i]).collect();
    while let Some(i) = open.pop() {
        for &(j, _) in &rows[i].links {
            if !reached[j] {
                reached[j] = true;
                open.push(j)
            }
        }
    }
    let mut free = Vec::new();
    for (i, v) in voices.iter_mut().enumerate() {
        v.fixed |= !reached[i] || rows[i].links.is_empty();
        if v.fixed {
            continue;
        }
        let row = &mut rows[i];
        // Penalize moving a long exposed tone for a brief overlap. Fully
        // supported notes receive no bias toward equal temperament.
        row.denominator +=
            0.12 * (v.duration - row.seconds).max(0.) * (v.note.velocity as f64 / 127.).powi(2);
        free.push(i);
    }
    let mut x = vec![0.; voices.len()];
    for _ in 0..96 {
        if cancelled() {
            return Err("Настройка отменена".into());
        }
        let mut delta = 0.0f64;
        for &i in &free {
            let v = &voices[i];
            let row = &rows[i];
            let next = ((row.rhs + row.links.iter().map(|&(j, w)| w * x[j]).sum::<f64>())
                / row.denominator)
                .clamp(v.low, v.high);
            delta = delta.max((x[i] - next).abs());
            x[i] = next;
        }
        if delta < 1e-8 {
            break;
        }
    }
    Ok(x)
}

pub fn balance(
    p: &mut Project,
    from: u32,
    to: u32,
    opt: Options,
    cancelled: &dyn Fn() -> bool,
) -> Result<Report> {
    let prime = opt.prime.unwrap_or(7);
    let strength = opt.strength.unwrap_or(1.);
    let requested = opt.max_cents.unwrap_or(12.);
    if from >= to || to > p.length() {
        return Err("Проверьте границы фразы".into());
    }
    if !matches!(prime, 3 | 5 | 7 | 11 | 13) {
        return Err("Выберите простое число 3, 5, 7, 11 или 13".into());
    }
    if !(0.0..=1.0).contains(&strength) || !(0.1..=50.).contains(&requested) {
        return Err("Доля поправки от 0 до 1, предел от 0,1 до 50 центов".into());
    }
    if opt.track.is_some() && opt.track == opt.anchor_track {
        return Err("Опорная дорожка должна оставаться без изменений".into());
    }
    for id in [opt.track, opt.anchor_track].into_iter().flatten() {
        if !p.audible(p.track(id)?) {
            return Err(format!(
                "Дорожка #{id} заглушена или выключена режимом соло"
            ));
        }
    }
    let clock = p.clock();
    let ratios = palette(prime);
    let limit = requested.min(540. / p.edo as f64);
    let mut crossing = 0;
    let mut voices = Vec::new();
    for (ti, t) in p.tracks.iter().enumerate() {
        if !p.audible(t) {
            continue;
        }
        for (ni, n) in t.notes.iter().enumerate() {
            if n.start >= to || n.end() <= from {
                continue;
            }
            let boundary = n.start < from || n.end() > to;
            crossing += usize::from(boundary);
            let anchored = opt.anchor_track == Some(t.id);
            let fixed = anchored || boundary || opt.track.is_some_and(|id| t.id != id);
            voices.push(Voice {
                note: n,
                locator: (ti, ni),
                base: p.cents(n.step) + n.fine,
                anchored,
                fixed,
                low: (-limit).max(-100. - n.fine),
                high: limit.min(100. - n.fine),
                duration: clock.seconds_at(n.end() as f64) - clock.seconds_at(n.start as f64),
            });
        }
    }
    if voices.is_empty() {
        return Err("В этом фрагменте нет слышимых нот".into());
    }
    if opt.anchor_track.is_some() && !voices.iter().any(|v| v.anchored) {
        return Err("Опорная дорожка молчит на этом участке".into());
    }
    voices.sort_unstable_by_key(|v| (v.note.start, v.note.id));
    if opt.anchor_track.is_none() {
        bass(&mut voices, from, to)
    }
    let mut active = Vec::<usize>::new();
    let mut pairs = Vec::new();
    let (mut count, mut work) = (0, 0);
    let mut points = Vec::new();
    for (j, v) in voices.iter().enumerate() {
        if j.is_multiple_of(64) && cancelled() {
            return Err("Настройка отменена".into());
        }
        let b = v.note;
        active.retain(|&i| voices[i].note.end() > b.start);
        for &i in &active {
            count += 1;
            if count > PAIR_LIMIT {
                return Err("Слишком много одновременных пар. Сократите фрагмент".into());
            }
            let a = voices[i].note;
            let iv = interval(
                &clock,
                a,
                b,
                b.start.max(from),
                a.end().min(b.end()).min(to),
                &mut work,
                &mut points,
            )?;
            if let Some(pair) = pair(i, j, &voices, p.edo, &ratios, iv) {
                pairs.push(pair)
            }
        }
        active.push(j);
    }
    let mut x = fit(&mut voices, &pairs, cancelled)?;
    let mut changes = Vec::new();
    let mut max_cents = 0.0f64;
    let mut moved = 0;
    for (i, v) in voices.iter().enumerate() {
        let n = v.note;
        let delta = x[i] * strength;
        x[i] = 0.;
        if delta.abs() < 1e-8 {
            continue;
        }
        let after = (n.fine + delta).clamp(-100., 100.);
        x[i] = after - n.fine;
        max_cents = max_cents.max(x[i].abs());
        moved += usize::from(x[i].abs() >= 1.);
        changes.push((
            v.locator,
            Change {
                track: p.tracks[v.locator.0].id,
                note: n.id,
                step: n.step,
                at: n.start,
                before: n.fine,
                correction_cents: x[i],
                after,
            },
        ));
    }
    let mut used = 0;
    let (mut weight, mut before, mut after) = (0., 0., 0.);
    for pair in pairs {
        let Pair {
            i,
            j,
            weight: w,
            error,
            variance,
            ..
        } = pair;
        if voices[i].fixed && voices[j].fixed {
            continue;
        }
        used += 1;
        weight += w;
        before += w * (variance + error * error);
        after += w * (variance + (error + x[j] - x[i]).powi(2));
    }
    let rms = |v: f64| {
        if weight > 0. {
            Some((v / weight).sqrt())
        } else {
            None
        }
    };
    let fixed = voices.iter().filter(|v| v.fixed).count();
    let notes = voices.len();
    drop(voices);
    if cancelled() {
        return Err("Настройка отменена".into());
    }
    for &((ti, ni), ref c) in &changes {
        p.tracks[ti].notes[ni].fine = c.after;
    }
    p.validate()?;
    changes.sort_unstable_by(|a, b| {
        b.1.correction_cents
            .abs()
            .total_cmp(&a.1.correction_cents.abs())
            .then(a.1.note.cmp(&b.1.note))
    });
    Ok(Report {
        from,
        to,
        notes,
        prime,
        strength,
        limit_cents: limit,
        anchor_track: opt.anchor_track,
        track: opt.track,
        fixed,
        crossing,
        pairs: used,
        skipped: count - used,
        before_rms_cents: rms(before),
        after_rms_cents: rms(after),
        changed: changes.len(),
        moved,
        max_cents,
        examples: changes.into_iter().map(|(_, c)| c).take(12).collect(),
    })
}

#[cfg(test)]
mod tests;
