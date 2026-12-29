//! Relative editing of a group. Never reconstruct a Note from a printed
//! score, which would quantize cents or lose per-note controls.
use crate::{Result, edit, music::*};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Shift {
    pub track: u32,
    pub ids: Vec<u32>,
    pub steps: Option<i32>,
    pub degrees: Option<i32>,
    pub cents: Option<f64>,
    pub ticks: Option<i32>,
    pub velocity: Option<i16>,
}

/// Signed displacement in grid steps, independent of octave. Use the
/// closest degree as a reference and keep the accidental. Exact ties
/// prefer the lower degree, even just below the tonic.
fn degree_delta(edo: i32, scale: &[i32], local: i32, degrees: i32) -> i32 {
    if scale.is_empty() || degrees == 0 {
        return degrees;
    }
    let count = scale.len() as i32;
    let key = |i: i32| scale[i.rem_euclid(count) as usize] + edo * i.div_euclid(count);
    let mut lower = scale.partition_point(|&s| s <= local) as i32 - 1;
    if key(lower + 1) - local < local - key(lower) {
        lower += 1;
    }
    key(lower + degrees) - key(lower)
}

impl Shift {
    pub(crate) fn apply(&self, p: &mut Project) -> Result<()> {
        let steps = self.steps.unwrap_or(0);
        let degrees = self.degrees.unwrap_or(0);
        let cents = self.cents.unwrap_or(0.);
        let ticks = self.ticks.unwrap_or(0);
        let velocity = i32::from(self.velocity.unwrap_or(0));
        if self.ids.is_empty()
            || (steps == 0 && degrees == 0 && cents == 0. && ticks == 0 && velocity == 0)
        {
            return Err("Для сдвига нужны ноты и хотя бы одно изменение".into());
        }
        let (edo, tonic, length) = (p.edo, p.tonic, p.length());
        let limit = (edo * 9) as u32;
        if steps.unsigned_abs() > limit
            || degrees.unsigned_abs() > limit
            || !(-200.0..=200.0).contains(&cents)
            || !(-126..=126).contains(&velocity)
        {
            return Err("Слишком большой сдвиг группы нот".into());
        }
        let intervals: Vec<_> = (0..edo)
            .map(|local| steps + degree_delta(edo, &p.scale, local, degrees))
            .collect();
        let t = p.track_mut(self.track)?;
        let ids = edit::ids_checked(t, &self.ids)?;
        for n in t.notes.iter_mut().filter(|n| ids.contains(&n.id)) {
            let at = i64::from(n.start) + i64::from(ticks);
            let cls = (n.step - tonic).rem_euclid(edo);
            let step = n.step + intervals[cls as usize];
            let fine = n.fine + cents;
            let v = i32::from(n.velocity) + velocity;
            if at < 0 || at + i64::from(n.duration) > i64::from(length) {
                return Err(format!(
                    "Нота #{} выходит за границы проекта. Уменьшите сдвиг во времени",
                    n.id
                ));
            }
            if !(-5 * edo..=4 * edo).contains(&step) {
                return Err(format!("Нота #{} окажется вне диапазона A−1…A8", n.id));
            }
            if !(-100.0..=100.0).contains(&fine) {
                return Err(format!(
                    "Поправка ноты #{} превысит ±100 ¢. Часть интервала задайте шагами",
                    n.id
                ));
            }
            if !(1..=127).contains(&v) {
                return Err(format!(
                    "Сила ноты #{} должна остаться в пределах 1–127",
                    n.id
                ));
            }
            n.start = at as u32;
            n.step = step;
            n.fine = fine;
            n.velocity = v as u8;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
