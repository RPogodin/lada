//! Second-voice writing. Choose a sequence of ratios for the entire phrase,
//! balancing tuning error, nearby voices and horizontal motion. This is a
//! deterministic arrangement tool, not a learned model or an online service.
use crate::{Result, edit, music::*, tuning};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const LIMIT: usize = 512;
const NAMES: [&str; 3] = ["Плавный", "Встречный", "Выразительный"];
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    #[default]
    Smooth,
    Contrary,
    Color,
}
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    #[default]
    Below,
    Above,
}
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
pub enum Palette {
    #[default]
    Classic,
    Septimal,
    Neutral,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub revision: u64,
    pub melody: Plan,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    /// Source melody, up to 512 notes. Select just one note per onset.
    pub track: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<u32>>,
    /// Default below. A ratio is always the higher frequency divided by the lower.
    #[serde(default)]
    pub side: Side,
    #[serde(default)]
    pub palette: Palette,
    /// Optional custom palette of 1..16 ratios larger than 1/1 through 2/1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ratios: Option<Vec<String>>,
    /// Only use degrees of the current scale.
    #[serde(default)]
    pub in_scale: bool,
    /// Preserve ratios via fine cents, copying the source contour.
    #[serde(default)]
    pub exact: bool,
    /// Omit to compare all three in counterline, or use smooth in an edit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<Style>,
    /// Append to a different track. Omit for a new one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination: Option<u32>,
    /// Optional 1..1024 for the new track only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instrument: Option<u16>,
    /// Offset from the source velocity. Default -16.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub velocity_delta: Option<i16>,
}
struct Target {
    ratio: String,
    cents: f64,
}
#[derive(Debug, Clone)]
struct Voice {
    step: i32,
    fine: f64,
    target: usize,
    /// Error in the sounding interval, in cents.
    error: f64,
    /// Cents relative to A4, with source bend at onset.
    pitch: f64,
    context: f64,
    outside: bool,
}
fn base(p: &Project, n: &Note) -> f64 {
    p.cents(n.step) + n.fine
}
fn member(p: &Project, step: i32) -> bool {
    p.scale.is_empty()
        || p.scale
            .binary_search(&(step - p.tonic).rem_euclid(p.edo))
            .is_ok()
}
impl Plan {
    fn targets(&self) -> Result<Vec<Target>> {
        let defaults = match self.palette {
            Palette::Classic => ["5/4", "6/5", "5/3", "8/5", "4/3", "3/2", "2/1"],
            Palette::Septimal => ["7/6", "9/7", "7/4", "12/7", "7/5", "3/2", "4/3"],
            Palette::Neutral => ["11/9", "18/11", "11/8", "16/11", "11/6", "3/2", "4/3"],
        };
        let ratios = self
            .ratios
            .clone()
            .unwrap_or_else(|| defaults.into_iter().map(String::from).collect());
        if !(1..=16).contains(&ratios.len()) {
            return Err("Укажите от 1 до 16 отношений частот".into());
        }
        ratios
            .into_iter()
            .map(|ratio| {
                let cents = tuning::ratio_cents(&ratio)?;
                if !(0. < cents && cents <= 1200.) {
                    return Err("Отношение должно быть больше 1/1 и не больше 2/1".into());
                }
                Ok(Target { ratio, cents })
            })
            .collect()
    }
    fn melody(&self, p: &Project) -> Result<Vec<Note>> {
        if self
            .velocity_delta
            .is_some_and(|v| !(-126..=126).contains(&v))
        {
            return Err("Сдвиг силы должен быть в пределах ±126".into());
        }
        if let Some(id) = self.destination {
            p.track(id)?;
            if id == self.track || self.instrument.is_some() {
                return Err(
                    "Выберите отдельную дорожку. Инструмент задаётся только для новой дорожки"
                        .into(),
                );
            }
        } else if p.tracks.len() >= MAX_TRACKS
            || self.instrument.is_some_and(|id| !crate::bank::valid(id))
        {
            return Err("Проверьте инструмент и наличие свободной дорожки".into());
        }
        let track = p.track(self.track)?;
        let ids = self
            .ids
            .as_deref()
            .map(|ids| edit::ids_checked(track, ids))
            .transpose()?;
        let mut line: Vec<Note> = track
            .notes
            .iter()
            .filter(|n| ids.as_ref().is_none_or(|s| s.contains(&n.id)))
            .take(LIMIT + 1)
            .cloned()
            .collect();
        if !(1..=LIMIT).contains(&line.len()) {
            return Err(format!("Выберите от 1 до {LIMIT} нот мелодии"));
        }
        line.sort_unstable_by_key(|n| n.start);
        for i in 1..line.len() {
            let next = line[i].start;
            let n = &mut line[i - 1];
            if n.start == next {
                return Err(
                    "В мелодии есть аккорд. Выделите для второго голоса одну ноту на каждую атаку"
                        .into(),
                );
            }
            if n.end() > next {
                let duration = next - n.start;
                n.bend = edit::cut_curve(&n.bend, 0., duration as f64 / n.duration as f64);
                n.modulation = n.modulation.cut(0., duration as f64 / n.duration as f64);
                n.duration = duration;
            }
        }
        Ok(line)
    }
}
/// Sweep the other audible tracks once. Only notes actually held at the
/// current onset contribute a proximity cost. A unison remains legal.
fn surroundings(p: &Project, source: u32, line: &[Note]) -> Vec<Vec<f64>> {
    let mut notes: Vec<_> = p
        .tracks
        .iter()
        .filter(|t| t.id != source && p.audible(t))
        .flat_map(|t| &t.notes)
        .collect();
    notes.sort_unstable_by_key(|n| (n.start, n.id));
    let mut held: Vec<&Note> = vec![];
    let mut pos = 0;
    line.iter()
        .map(|source| {
            let at = source.start;
            held.retain(|n| n.end() > at);
            while let Some(&next) = notes.get(pos) {
                if next.start > at {
                    break;
                }
                if next.end() > at {
                    held.push(next)
                }
                pos += 1;
            }
            held.iter()
                .map(|n| base(p, n) + n.bend_at_tick(at))
                .collect()
        })
        .collect()
}

fn candidates(
    p: &Project,
    plan: &Plan,
    line: &[Note],
    targets: &[Target],
) -> Result<Vec<Vec<Voice>>> {
    let degrees: Vec<i32> = (-5 * p.edo..=4 * p.edo)
        .filter(|s| !plan.in_scale || member(p, *s))
        .collect();
    let side = match plan.side {
        Side::Below => -1.,
        Side::Above => 1.,
    };
    let contexts = surroundings(p, plan.track, line);
    let mut rows = Vec::with_capacity(line.len());
    for (n, context) in line.iter().zip(&contexts) {
        let mut choices = Vec::<Voice>::new();
        let melody = base(p, n);
        for (i, t) in targets.iter().enumerate() {
            let ideal = melody + side * t.cents;
            let j = degrees.partition_point(|&s| p.cents(s) < ideal);
            let options = &degrees[j.saturating_sub(1)..(j + 1).min(degrees.len())];
            let Some(&step) = options.iter().min_by(|&&x, &&y| {
                (p.cents(x) - ideal)
                    .abs()
                    .total_cmp(&(p.cents(y) - ideal).abs())
            }) else {
                continue;
            };
            let on_grid = p.cents(step);
            let fine = if plan.exact { ideal - on_grid } else { 0. };
            if fine.abs() > 100.0000001
                || (ideal - on_grid).abs() > 150f64.max(600. / p.edo as f64) + 1e-8
            {
                continue;
            }
            let fine = fine.clamp(-100., 100.);
            let interval = (on_grid + fine - melody) * side;
            if interval <= 1e-8 || interval > 1200.000001 {
                continue;
            }
            let pitch = on_grid + fine + n.bend_at_tick(n.start);
            let candidate = Voice {
                step,
                fine,
                pitch,
                target: i,
                error: interval - t.cents,
                context: context
                    .iter()
                    .map(|hz| (1. - (hz - pitch).abs() / 82.).clamp(0., 1.) * 2.2)
                    .sum(),
                outside: !member(p, step),
            };
            // Multiple ratios often share one step, especially in coarse EDOs.
            if let Some(old) = choices
                .iter_mut()
                .find(|old| (old.pitch - pitch).abs() < 1e-7)
            {
                if candidate.error.abs() < old.error.abs() {
                    *old = candidate
                }
            } else {
                choices.push(candidate)
            }
        }
        if choices.is_empty() {
            return Err(format!(
                "Для ноты #{} нет подходящего интервала. Смените сторону, палитру или ограничение по ладу",
                n.id
            ));
        }
        rows.push(choices);
    }
    Ok(rows)
}

fn price(v: &Voice, style: Style, targets: &[Target]) -> f64 {
    let distance = v.error.abs() / 34.;
    let spacing = targets[v.target].cents;
    let preference = match style {
        Style::Smooth => v.target as f64 * 0.095,
        Style::Contrary => v.target as f64 * 0.055,
        Style::Color => {
            if v.target <= 2 {
                0.
            } else {
                0.65
            }
        }
    };
    (distance * 0.42).min(2.)
        + preference
        + (spacing - 1000.).max(0.) / 165.
        + if v.outside { 0.28 } else { 0. }
        + v.context
}
/// Costs are in relative units. Favor short movements without sustaining
/// one pitch throughout, and offer a reading with more contrary movement.
fn transition(source: f64, change: f64, same_target: bool, style: Style) -> f64 {
    let leap = change.abs();
    let repeated = leap < 18.;
    let parallel = source.abs() > 20. && same_target;
    let opposite = source.abs() > 20. && change * source < 0. && !repeated;
    let large = ((leap - 360.) / 315.).max(0.).powi(2);
    match style {
        Style::Smooth => {
            leap / 310.
                + large
                + if repeated { 0.36 } else { 0. }
                + if parallel { 0.16 } else { 0. }
        }
        Style::Contrary => {
            leap / 490.
                + large * 0.55
                + if opposite {
                    -1.4
                } else if repeated {
                    0.24
                } else {
                    0.52
                }
                + if parallel { 0.62 } else { 0. }
        }
        Style::Color => {
            (leap - 190.).abs() / 420. + large * 0.34 + if same_target { 1.15 } else { 0. }
        }
    }
}
fn solve<'a>(
    p: &Project,
    line: &[Note],
    rows: &'a [Vec<Voice>],
    targets: &[Target],
    style: Style,
) -> Vec<&'a Voice> {
    let mut previous: Vec<f64> = rows[0].iter().map(|v| price(v, style, targets)).collect();
    let mut links = vec![vec![]];
    for i in 1..line.len() {
        let mut path = vec![];
        let mut costs = vec![];
        let a = &line[i - 1];
        let b = &line[i];
        let motion = b.bend_at_tick(b.start) - a.bend_at_tick(a.end());
        let release = a.bend_at_tick(a.end()) - a.bend_at_tick(a.start);
        let source = base(p, b) - base(p, a) + motion;
        let gap = b.start - a.end();
        let weight = if gap >= 2 * PPQ {
            0.12
        } else if gap >= PPQ / 2 {
            0.65
        } else {
            1.
        };
        for v in &rows[i] {
            let mut best = (0, f64::INFINITY);
            for (j, u) in rows[i - 1].iter().enumerate() {
                let cost = previous[j]
                    + weight
                        * transition(
                            source,
                            v.pitch - u.pitch - release,
                            u.target == v.target,
                            style,
                        );
                if cost < best.1 {
                    best = (j, cost)
                }
            }
            path.push(best.0);
            costs.push(best.1 + price(v, style, targets));
        }
        links.push(path);
        previous = costs;
    }
    let mut dest = (0..previous.len())
        .min_by(|&a, &b| previous[a].total_cmp(&previous[b]))
        .unwrap();
    let mut notes = Vec::with_capacity(line.len());
    for i in (0..line.len()).rev() {
        notes.push(&rows[i][dest]);
        if i > 0 {
            dest = links[i][dest]
        }
    }
    notes.reverse();
    notes
}

fn attach(p: &mut Project, plan: &Plan, line: &[Note], chosen: &[&Voice]) -> Result<u32> {
    let track = if let Some(id) = plan.destination {
        id
    } else {
        let id = p.next_track;
        let default = match plan.side {
            Side::Below => 307,
            Side::Above => 402,
        };
        let mut t = Track::new(
            id,
            "Второй голос".into(),
            plan.instrument.unwrap_or(default),
        );
        t.gain = 0.68;
        t.solo = p.tracks.iter().any(|t| t.solo);
        t.pan = match plan.side {
            Side::Below => -0.18,
            Side::Above => 0.18,
        };
        p.next_track = id.checked_add(1).ok_or("Закончились ID дорожек")?;
        p.tracks.push(t);
        id
    };
    let delta = plan.velocity_delta.unwrap_or(-16);
    for (n, v) in line.iter().zip(chosen) {
        let mut new = n.clone();
        new.id = p.fresh_id()?;
        new.step = v.step;
        new.fine = v.fine;
        new.velocity = (n.velocity as i16 + delta).clamp(1, 127) as u8;
        p.track_mut(track)?.notes.push(new);
    }
    Ok(track)
}
impl Plan {
    pub(crate) fn apply(&self, p: &mut Project) -> Result<()> {
        let line = self.melody(p)?;
        let targets = self.targets()?;
        let rows = candidates(p, self, &line, &targets)?;
        let choices = solve(p, &line, &rows, &targets, self.style.unwrap_or_default());
        attach(p, self, &line, &choices)?;
        Ok(())
    }
}
/// Return the exact recipe used for each distinct take. A client can pass
/// those edits straight to preview, piano_roll, propose or a transaction.
pub fn compare(p: &Project, plan: &Plan, graph: bool) -> Result<Value> {
    let line = plan.melody(p)?;
    let targets = plan.targets()?;
    let rows = candidates(p, plan, &line, &targets)?;
    let mut variants = vec![];
    let mut seen: Vec<Vec<(i32, f64)>> = vec![];
    let mut track = 0;
    for (index, style) in [Style::Smooth, Style::Contrary, Style::Color]
        .into_iter()
        .enumerate()
    {
        if plan.style.is_some_and(|s| s != style) {
            continue;
        }
        let chosen = solve(p, &line, &rows, &targets, style);
        let key: Vec<_> = chosen.iter().map(|v| (v.step, v.fine)).collect();
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let mut candidate = p.clone();
        track = attach(&mut candidate, plan, &line, &chosen)?;
        candidate.validate()?;
        let mut op = serde_json::to_value(plan).map_err(|e| e.to_string())?;
        op["op"] = json!("counterline");
        op["style"] = json!(style);
        let mut counts = std::collections::BTreeMap::new();
        let mut intervals = vec![];
        let mut total_error = 0.;
        let mut opposite = 0;
        let mut leap = 0f64;
        for (i, v) in chosen.iter().enumerate() {
            total_error += v.error.abs();
            let ratio = &targets[v.target].ratio;
            *counts.entry(ratio).or_insert(0usize) += 1;
            if graph {
                intervals.push(json!([v.pitch, ratio, v.error, v.step, v.fine]));
            }
            if i > 0 {
                let b = base(p, &line[i]) + line[i].bend_at_tick(line[i].start);
                let a = base(p, &line[i - 1]) + line[i - 1].bend_at_tick(line[i - 1].start);
                let change = v.pitch - chosen[i - 1].pitch;
                if change.abs() >= 18. && (b - a).abs() > 20. && change * (b - a) < 0. {
                    opposite += 1
                }
                leap = leap.max(change.abs());
            }
        }
        let mut result = json!({"name":crate::language::label(NAMES[index]),"style":style,
            "ratio_counts":counts,"mean_abs_error_cents":total_error/line.len() as f64,
            "largest_jump_cents":leap,"contrary_moves":opposite,
            "outside_scale":chosen.iter().filter(|v|v.outside).count(),
            "edits":[op]});
        if graph {
            result["intervals"] = json!(intervals)
        }
        variants.push(result);
    }
    let mut result = json!({"committed":false,"source":plan.track,
        "from":line[0].start,"to":line.last().unwrap().end(),"destination":track,
        "notes":line.len(),"variants":variants});
    if graph {
        result["line"] = json!(
            line.iter()
                .map(|n| (
                    n.start,
                    n.duration,
                    base(p, n) + n.bend_at_tick(n.start),
                    n.id
                ))
                .collect::<Vec<_>>()
        );
    }
    Ok(result)
}
