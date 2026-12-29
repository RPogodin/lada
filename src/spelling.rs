//! Exact key names for an EDO, shared by drawing, typed phrases and MCP.
//! A4 is the fixed origin. A chain of fifths is used only when both the
//! diatonic semitone and the augmented unison contain positive whole steps.
//! Otherwise project the familiar twelve letters/accidentals first. Arrows
//! always mean *one step of this project*, independent of the accidental.
use crate::{Result, tuning};
use serde::Serialize;

const LETTERS: [char; 7] = ['C', 'D', 'E', 'F', 'G', 'A', 'B'];
const SEMITONES: [i32; 7] = [-9, -7, -5, -4, -2, 0, 2];

#[derive(Debug, Clone, Copy)]
pub struct System {
    edo: i32,
    fifth: i32,
    sharp: Option<i32>,
    naturals: [i32; 7],
}
#[derive(Debug, Serialize)]
pub struct Table {
    pub fifth: i32,
    pub sharp: Option<i32>,
    /// From A4 inclusive to A5 exclusive. Add floor(step/edo) octaves.
    pub names: Vec<String>,
    pub aliases: std::collections::BTreeMap<i32, String>,
    pub naturals: Vec<i32>,
}
#[derive(Clone, Copy, Debug)]
struct Key {
    letter: usize,
    octave: i32,
    acc: i32,
    step: i32,
}
impl Key {
    fn label(self, delta: i32) -> String {
        let acc = match self.acc {
            -1 => "♭",
            1 => "♯",
            _ => "",
        };
        let arrow = match delta.cmp(&0) {
            std::cmp::Ordering::Less => "↓",
            std::cmp::Ordering::Greater => "↑",
            _ => "",
        };
        let number = if delta.abs() > 1 {
            delta.abs().to_string()
        } else {
            String::new()
        };
        format!(
            "{}{acc}{}{arrow}{number}",
            LETTERS[self.letter], self.octave
        )
    }
}
impl System {
    pub fn new(edo: i32) -> Result<Self> {
        tuning::check(edo, 440.)?;
        let fifth = tuning::nearest(edo, 1.5);
        let sharp = 7 * fifth - 4 * edo;
        let diatonic = 3 * edo - 5 * fifth;
        let sharp = (sharp > 0 && diatonic > 0).then_some(sharp);
        let naturals = if sharp.is_some() {
            [
                edo - 3 * fifth,
                -fifth,
                fifth - edo,
                2 * edo - 4 * fifth,
                edo - 2 * fifth,
                0,
                2 * fifth - edo,
            ]
        } else {
            SEMITONES.map(|n| Self::project(n, edo))
        };
        Ok(Self {
            edo,
            fifth,
            sharp,
            naturals,
        })
    }
    fn project(semitones: i32, edo: i32) -> i32 {
        // Round ties upward consistently, including below the origin.
        (semitones * edo + 6).div_euclid(12)
    }
    fn written(&self, letter: usize, acc: i32, octave: i32) -> i32 {
        let base = if let Some(s) = self.sharp {
            self.naturals[letter] + acc * s
        } else {
            Self::project(SEMITONES[letter] + acc, self.edo)
        };
        base + (octave - 4) * self.edo
    }
    /// The parser also accepts ASCII b, #, ^, v and absolute signed steps.
    pub fn parse(&self, token: &str) -> Result<i32> {
        let range = |s: i32| {
            if (-5 * self.edo..=4 * self.edo).contains(&s) {
                Ok(s)
            } else {
                Err("Высота вне диапазона A−1…A8".to_string())
            }
        };
        if let Ok(v) = token.parse::<i32>() {
            return range(v);
        }
        let message = "Укажите ноту с октавой, например C♯5, или шаг от A4";
        let mut chars = token.chars();
        let initial = chars.next().ok_or(message)?.to_ascii_uppercase();
        let letter = LETTERS.iter().position(|&x| x == initial).ok_or(message)?;
        let acc = match chars.clone().next() {
            Some('♭' | 'b') => -1,
            Some('♯' | '#') => 1,
            _ => 0,
        };
        if acc != 0 {
            chars.next();
        }
        let text = chars.as_str();
        let pos = text.find(['↑', '↓', '^', 'v']).unwrap_or(text.len());
        let octave = text[..pos].parse::<i32>().map_err(|_| message)?;
        if !(-2..=10).contains(&octave) {
            return Err("Проверьте номер октавы".into());
        }
        let mut suffix = text[pos..].chars();
        let delta = if let Some(sign) = suffix.next() {
            let invalid = "После стрелки допустимо от 1 шага до одной октавы";
            let magnitude = suffix.as_str();
            let steps = if magnitude.is_empty() {
                1
            } else {
                if !magnitude.bytes().all(|c| c.is_ascii_digit()) {
                    return Err(invalid.into());
                }
                magnitude.parse::<i32>().map_err(|_| invalid)?
            };
            if !(1..=self.edo).contains(&steps) {
                return Err(invalid.into());
            }
            if sign == '↑' || sign == '^' {
                steps
            } else {
                -steps
            }
        } else {
            0
        };
        range(self.written(letter, acc, octave) + delta)
    }
    pub fn table(&self) -> Table {
        let mut choices = Vec::new();
        // Prefer spellings which don't cross another natural letter.
        for octave in 3..=6 {
            for letter in 0..7 {
                let base = self.written(letter, 0, octave);
                let prev = self.written((letter + 6) % 7, 0, octave - i32::from(letter == 0));
                let next = self.written((letter + 1) % 7, 0, octave + i32::from(letter == 6));
                for acc in [0, 1, -1] {
                    let step = self.written(letter, acc, octave);
                    if acc != 0 && (step <= prev || step >= next || step == base) {
                        continue;
                    }
                    choices.push(Key {
                        letter,
                        octave,
                        acc,
                        step,
                    });
                }
            }
        }
        let mut names = Vec::new();
        let mut aliases = std::collections::BTreeMap::new();
        let mut naturals = Vec::new();
        for step in 0..self.edo {
            let rank = |k: &Key| {
                (
                    (k.step - step).abs(),
                    k.acc != 0,
                    k.step > step,
                    k.acc < 0,
                    k.letter != 5,
                    k.letter,
                )
            };
            let best = *choices.iter().min_by_key(|k| rank(k)).unwrap();
            let delta = step - best.step;
            names.push(best.label(delta));
            if delta == 0 && best.acc == 0 {
                naturals.push(step)
            }
            if delta == 0
                && best.acc == 1
                && let Some(flat) = choices.iter().find(|k| k.acc == -1 && k.step == step)
            {
                aliases.insert(step, flat.label(0));
            }
        }
        Table {
            fifth: self.fifth,
            sharp: self.sharp,
            names,
            aliases,
            naturals,
        }
    }
}
impl Table {
    pub fn name(&self, step: i32) -> String {
        let size = self.names.len() as i32;
        let name = &self.names[step.rem_euclid(size) as usize];
        let octaves = step.div_euclid(size);
        if octaves == 0 {
            return name.clone();
        }
        // Every representative lies in octave four or five by construction.
        let i = name.find(|c: char| c.is_ascii_digit()).unwrap();
        let original = i32::from(name.as_bytes()[i] - b'0');
        format!("{}{}{}", &name[..i], original + octaves, &name[i + 1..])
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accidentals_reflect_the_actual_fifth() {
        let notes = |edo| {
            let t = System::new(edo).unwrap();
            ["C5", "C#5", "Db5", "D5", "E#5", "Fb5"].map(|name| t.parse(name).unwrap())
        };
        assert_eq!(notes(19), [5, 6, 7, 8, 12, 12]);
        assert_eq!(notes(17), [4, 6, 5, 7, 12, 9]);
        assert_eq!(notes(31), [8, 10, 11, 13, 20, 19]);
        assert_eq!(notes(24), [6, 8, 8, 10, 16, 14]);
        assert_eq!(notes(12), [3, 4, 4, 5, 8, 7]);
        let table = System::new(19).unwrap().table();
        assert_eq!(table.aliases[&12], "F♭5");
        assert_eq!(table.name(6), "C♯5");
        assert_eq!(table.name(7), "D♭5");
        let s = System::new(31).unwrap();
        assert_eq!(s.parse("c5^"), Ok(9));
        assert_eq!(s.parse("D5v2"), Ok(11));
        assert_eq!(s.parse("C♯5↓"), Ok(9));
        assert_eq!(s.parse("C5↑2"), Ok(10));
        assert_eq!(s.parse("+5"), Ok(5));
        assert_eq!(s.parse("A-1"), Ok(-155));
    }
    #[test]
    fn every_representable_step_roundtrips_including_negative_octaves() {
        let mut count = 0;
        for edo in 2..=600 {
            let sys = System::new(edo).unwrap();
            let table = sys.table();
            assert_eq!(table.name(0), "A4");
            assert_eq!(table.name(edo), "A5");
            assert_eq!(table.names.len(), edo as usize);
            for step in -5 * edo..=4 * edo {
                let name = table.name(step);
                assert_eq!(sys.parse(&name), Ok(step), "{edo} EDO {step} {name}");
                count += 1;
            }
            for (s, label) in table.aliases {
                assert_eq!(sys.parse(&label), Ok(s));
            }
        }
        println!("{count} exact EDO names parsed back on 599 grids");
    }
    #[test]
    fn malformed_names_cannot_escape_an_octave_or_overflow() {
        let s = System::new(159).unwrap();
        for bad in [
            "",
            "A",
            "A#",
            "A4↓0",
            "A4↑-1",
            "A5↑↑",
            "A♯♯5",
            "C#5^99999999999",
            "А4",
            "X9",
            "-2147483648",
            "2147483647",
            "A-2147483648",
            "Db5♭",
            "A8^",
            "A-1v",
            "A4^160",
            "👋",
        ] {
            assert!(s.parse(bad).is_err(), "{bad}");
        }
    }
}
