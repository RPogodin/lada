//! Two spellings of the same phrase operation. Typed input is a list of
//! musical cells, never executable code. Every choice is resolved on the EDO
//! and scale in effect at this point in the atomic transaction.
use crate::{Result, music::*, spelling::System};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Sequence {
    Steps(Vec<Option<i32>>),
    Text(String),
}
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Phrase {
    pub track: u32,
    pub at: u32,
    pub unit: u32,
    pub steps: Sequence,
    pub lengths: Option<Vec<u16>>,
    /// Integers as zero-based degrees from tonic, including negative octaves.
    pub degrees: Option<bool>,
    pub gate: Option<f64>,
    pub velocity: Option<u8>,
    pub accents: Option<Vec<i8>>,
}

pub struct Line {
    pub notes: Vec<Note>,
    pub end: u32,
    /// Start tick for each typed token, including rests.
    pub cells: Vec<u32>,
}
#[derive(Default)]
struct Cell {
    keys: Vec<i32>,
    units: Option<u16>,
    velocity: Option<u8>,
}
fn parse_cell(sys: System, degrees: bool, token: &str) -> Result<Cell> {
    let velocity = |s: &str| {
        s.parse::<u8>()
            .ok()
            .filter(|v| (1..=127).contains(v))
            .ok_or("Сила после @ от 1 до 127")
    };
    let units = |s: &str| {
        s.parse::<u16>()
            .ok()
            .filter(|v| *v > 0)
            .ok_or("Число единиц после двоеточия от 1 до 65535")
    };
    let mut cell = Cell::default();
    let mut notes = token;
    if let Some((head, v)) = notes.split_once('@') {
        cell.velocity = Some(velocity(v)?);
        notes = head;
    }
    if let Some((head, v)) = notes.split_once(':') {
        cell.units = Some(units(v)?);
        notes = head;
    }
    if matches!(notes, "." | "_") {
        if cell.velocity.is_some() {
            return Err("У паузы нет силы".into());
        }
        return Ok(cell);
    }
    for word in notes.split(',') {
        if cell.keys.len() >= MAX_VOICES {
            return Err("Слишком много нот в аккорде".into());
        }
        let step = if degrees {
            word.parse::<i32>()
                .map_err(|_| "В режиме ладовых ступеней нужны целые числа")?
        } else {
            sys.parse(word)?
        };
        if cell.keys.contains(&step) {
            return Err("Две ноты аккорда попадают на одну ступень".into());
        }
        cell.keys.push(step);
    }
    Ok(cell)
}
fn degree(p: &Project, n: i32) -> i32 {
    if p.scale.is_empty() {
        n.saturating_add(p.tonic)
    } else {
        let size = p.scale.len() as i32;
        (p.tonic + p.scale[n.rem_euclid(size) as usize])
            .saturating_add(n.div_euclid(size).saturating_mul(p.edo))
    }
}
impl Phrase {
    pub fn compose(&self, p: &Project) -> Result<Line> {
        let gate = self.gate.unwrap_or(0.9);
        let velocity = self.velocity.unwrap_or(96);
        let lengths = self.lengths.as_deref().unwrap_or(&[1]);
        let accents = self.accents.as_deref().unwrap_or_default();
        let degrees = self.degrees.unwrap_or(false);
        if !(0.05..=1.).contains(&gate) || self.unit == 0 || !(1..=127).contains(&velocity) {
            return Err("Проверьте длину фразы, силу, ритм и gate (0.05–1)".into());
        }
        if lengths.is_empty() || lengths.contains(&0) {
            return Err("Длительности фразы должны быть положительными".into());
        }
        let mut line = Line {
            notes: vec![],
            cells: vec![],
            end: self.at,
        };
        let append = |line: &mut Line,
                      i: usize,
                      keys: &[i32],
                      units: Option<u16>,
                      force: Option<u8>|
         -> Result<()> {
            let duration = units.unwrap_or(lengths[i % lengths.len()]);
            let ticks = self
                .unit
                .checked_mul(duration as u32)
                .ok_or("Слишком длинная позиция фразы")?;
            let accent = if accents.is_empty() {
                0
            } else {
                accents[i % accents.len()]
            };
            let v = force.unwrap_or((velocity as i16 + accent as i16).clamp(1, 127) as u8);
            for &key in keys {
                let step = if degrees { degree(p, key) } else { key };
                if !(-5 * p.edo..=4 * p.edo).contains(&step) {
                    return Err("Высота вне диапазона A−1…A8".into());
                }
                line.notes.push(Note {
                    modulation: Default::default(),
                    id: 0,
                    step,
                    start: line.end,
                    duration: ((ticks as f64 * gate).round() as u32).max(1),
                    velocity: v,
                    fine: 0.,
                    bend: vec![],
                });
            }
            line.end = line
                .end
                .checked_add(ticks)
                .ok_or("Фраза выходит за пределы проекта")?;
            Ok(())
        };
        match &self.steps {
            Sequence::Steps(steps) => {
                if steps.is_empty() || steps.len() > MAX_NOTES {
                    return Err("Проверьте число позиций фразы".into());
                }
                for (i, key) in steps.iter().enumerate() {
                    append(&mut line, i, key.as_slice(), None, None)?;
                }
            }
            Sequence::Text(source) => {
                if source.len() > 65_536 {
                    return Err("Сократите текст до 64 КиБ".into());
                }
                let sys = System::new(p.edo)?;
                for (i, word) in source
                    .split(|c: char| c.is_whitespace() || c == '|')
                    .filter(|s| !s.is_empty())
                    .enumerate()
                {
                    if i >= 4096 {
                        return Err("В одной строке до 4096 позиций".into());
                    }
                    let context = |e: String| {
                        format!(
                            "Позиция {} «{}» · {e}",
                            i + 1,
                            word.chars().take(40).collect::<String>()
                        )
                    };
                    let cell = parse_cell(sys, degrees, word).map_err(context)?;
                    line.cells.push(line.end);
                    append(&mut line, i, &cell.keys, cell.units, cell.velocity).map_err(context)?;
                    if line.notes.len() > 4096 {
                        return Err("Допускается до 4096 нот в текстовой фразе".into());
                    }
                    if line.end > p.length() {
                        return Err(context("За границей проекта. Уменьшите длительность или увеличьте число тактов".into()));
                    }
                }
                if line.notes.is_empty() {
                    return Err("Введите хотя бы одну ноту".into());
                }
            }
        }
        Ok(line)
    }
}
#[cfg(test)]
mod tests;
