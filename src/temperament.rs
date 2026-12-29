//! Octave-repeating unequal temperaments. Row zero is always the project
//! reference. Negative rows use Euclidean division, including below A4.
use crate::{Result, music::Project, tuning};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Temperament {
    Just,
    Pythagorean,
    Meantone,
    Slendro,
    Pelog,
}
use Temperament::*;
const PRESETS: [Temperament; 5] = [Just, Pythagorean, Meantone, Slendro, Pelog];

impl Temperament {
    pub fn name(self) -> &'static str {
        match self {
            Just => "Чистый мажор",
            Pythagorean => "Пифагорейский",
            Meantone => "Мезотоника ¼",
            Slendro => "Слендро",
            Pelog => "Пелог",
        }
    }
    pub fn rows(self) -> i32 {
        match self {
            Slendro => 5,
            Meantone => 12,
            _ => 7,
        }
    }
    fn degree(self, r: usize) -> f64 {
        let c = |x: f64| 1200. * x.log2();
        match self {
            Just => c([1., 9. / 8., 5. / 4., 4. / 3., 3. / 2., 5. / 3., 15. / 8.][r]),
            Pythagorean => c([
                1.,
                9. / 8.,
                81. / 64.,
                4. / 3.,
                3. / 2.,
                27. / 16.,
                243. / 128.,
            ][r]),
            // Eleven consecutive fifths, from three below to eight above the reference.
            Meantone => ([0., 7., 2., -3., 4., -1., 6., 1., 8., 3., -2., 5.][r] * c(5.) / 4.)
                .rem_euclid(1200.),
            Slendro => SLENDRO[r],
            Pelog => PELOG[r],
        }
    }
    pub fn description(self) -> Value {
        let cents: Vec<_> = (0..self.rows()).map(|r| self.degree(r as usize)).collect();
        let about = match self {
            Just => "Диатоника с чистыми терциями 5/4 и квинтой 3/2.",
            Pythagorean => "Диатоника по цепочке чистых квинт. Большая терция 81/64.",
            Meantone => {
                "Четверть синтонической коммы. Цепочка квинт от −3 до +8 относительно опоры."
            }
            Slendro | Pelog => GAMELAN,
        };
        let en = crate::language::english();
        json!({"id":self,"name":crate::language::text(self.name(),en),"rows":self.rows(),"cents":cents,"about":crate::language::text(about,en)})
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub rows: i32,
    pub temperament: Option<Temperament>,
}
impl From<i32> for Grid {
    fn from(rows: i32) -> Self {
        Self {
            rows,
            temperament: None,
        }
    }
}
impl Grid {
    pub fn new(rows: i32, temperament: Option<Temperament>) -> Result<Self> {
        tuning::check(rows, 440.)?;
        if temperament.is_some_and(|t| t.rows() != rows) {
            return Err("Число строк не соответствует строю".into());
        }
        Ok(Self { rows, temperament })
    }
    pub fn cents(self, step: i32) -> f64 {
        match self.temperament {
            None => tuning::cents(self.rows, step),
            Some(t) => {
                1200. * f64::from(step.div_euclid(t.rows()))
                    + t.degree(step.rem_euclid(t.rows()) as usize)
            }
        }
    }
    /// Height in a piano roll is measured in rows. Interpolate between
    /// adjacent keys so that a stroke through a key centre hits its tuning.
    pub fn fractional_cents(self, row: f64) -> f64 {
        if self.temperament.is_none() {
            return row * 1200. / self.rows as f64;
        }
        let lower = row.floor() as i32;
        let cents = self.cents(lower);
        cents + (self.cents(lower + 1) - cents) * (row - lower as f64)
    }
    pub fn nearest(self, cents: f64) -> i32 {
        if self.temperament.is_none() {
            return (cents * self.rows as f64 / 1200.).round() as i32;
        }
        let octave = (cents / 1200.).floor() as i32;
        let mut a = octave * self.rows;
        let mut b = a + self.rows;
        while a + 1 < b {
            let m = (a + b).div_euclid(2);
            if self.cents(m) <= cents { a = m } else { b = m }
        }
        if cents - self.cents(a) < self.cents(b) - cents {
            a
        } else {
            b
        }
    }
    pub fn snap(self, cents: f64) -> i32 {
        self.nearest(cents).clamp(-5 * self.rows, 4 * self.rows)
    }
    pub fn table(self, reference: f64) -> Result<Value> {
        let mut result = tuning::table(self.rows, reference)?;
        if let Some(t) = self.temperament {
            result["preset"] = t.description();
            result["step_cents"] = Value::Null;
            result["scales"] = json!([]);
            for it in result["ratios"].as_array_mut().unwrap() {
                let ideal = it["cents"].as_f64().unwrap() - it["error"].as_f64().unwrap();
                let step = self.nearest(ideal);
                it["steps"] = json!(step);
                it["cents"] = json!(self.cents(step));
                it["error"] = json!(self.cents(step) - ideal);
            }
        }
        Ok(result)
    }
}
pub fn presets() -> Value {
    json!(PRESETS.map(Temperament::description))
}
impl Project {
    pub fn grid(&self) -> Grid {
        Grid {
            rows: self.edo,
            temperament: self.temperament,
        }
    }
    pub fn cents(&self, step: i32) -> f64 {
        self.grid().cents(step)
    }
    pub fn step_hz(&self, step: i32, fine: f64) -> f64 {
        if self.temperament.is_none() {
            return tuning::hz(self.edo, self.reference_hz, step, fine);
        }
        self.reference_hz * ((self.cents(step) + fine) / 1200.).exp2()
    }
}

// Kanjutmesem, 1972. Experimental Musical Instruments VI/2, pp. 15,17.
// S1' - S1 = 1220; P1' - P1 = 1264 - 37. Normalize each period once.
const SLENDRO: [f64; 5] = [
    0.,
    252. * 1200. / 1220.,
    490. * 1200. / 1220.,
    731. * 1200. / 1220.,
    967. * 1200. / 1220.,
];
const PELOG: [f64; 7] = [
    0.,
    141. * 1200. / 1227.,
    282. * 1200. / 1227.,
    554. * 1200. / 1227.,
    694. * 1200. / 1227.,
    809. * 1200. / 1227.,
    981. * 1200. / 1227.,
];
const GAMELAN: &str = "Ява · гамелан Kanjutmesem, замеры 1972 года. Интервалы пропорционально приведены к октаве 2/1.";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{edit, export, midi, scala, synth::Region};
    use serde_json::from_value;

    fn apply(p: &Project, ops: Value) -> Result<Project> {
        edit::edited(p, from_value(ops).unwrap())
    }

    #[test]
    fn unequal_settings_and_return_to_equal_at_the_same_number_of_rows() {
        let p = apply(
            &Project::blank(),
            json!([
                {"op":"settings","temperament":"just"},
                {"op":"write","track":1,"notes":[{"start":0,"duration":600,"step":2}]}
            ]),
        )
        .unwrap();
        assert_eq!(p.edo, 7);
        assert!((p.step_hz(2, 0.) - 550.).abs() < 1e-8);
        assert!(apply(&p, json!([{"op":"settings","edo":5,"temperament":"just"}])).is_err());
        let q = apply(&p, json!([{"op":"settings","edo":7,"keep_pitch":true}])).unwrap();
        assert_eq!(q.temperament, None);
        assert!((q.frequency_at(&q.tracks[0].notes[0], 0) - 550.).abs() < 1e-8);
        assert!(q.tracks[0].notes[0].fine > 40.);
        let snapped = apply(&p, json!([{"op":"settings","edo":7}])).unwrap();
        assert_eq!(snapped.tracks[0].notes[0].fine, 0.);
        assert!((snapped.step_hz(2, 0.) - 440. * 2f64.powf(2. / 7.)).abs() < 1e-8);
        let raw = serde_json::to_value(&snapped).unwrap();
        assert!(raw.get("temperament").is_none());
    }
    #[test]
    fn every_unequal_preset_survives_scala_midi_and_document_roundtrip() {
        for t in PRESETS {
            let notes = (-t.rows()..=t.rows())
                .enumerate()
                .map(|(i, step)| json!({"start":i*480,"duration":360,"step":step,"fine":-3.5}))
                .collect::<Vec<_>>();
            let p = apply(
                &Project::blank(),
                json!([{"op":"settings","temperament":t},
                {"op":"write","track":1,"notes":notes}]),
            )
            .unwrap();
            let restored: Project =
                serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
            assert_eq!(restored.grid(), p.grid());
            let scl = scala::Scale::parse(export::scala(&p).as_bytes()).unwrap();
            assert_eq!(scl.cents.len() as i32, t.rows());
            for (s, c) in scl.cents.iter().enumerate() {
                assert!((p.cents(s as i32) - c).abs() < 1e-6);
            }
            let raw = export::midi(&p, Region::default()).unwrap();
            let (q, _) =
                midi::import_with_mode(&raw, "Проверка", p.grid(), 440., true, false).unwrap();
            assert_eq!(q.grid(), p.grid());
            assert_eq!(q.count(), p.count());
            for n in &p.tracks[0].notes {
                let found = q
                    .tracks
                    .iter()
                    .flat_map(|t| &t.notes)
                    .find(|m| m.start == n.start)
                    .unwrap();
                let error = 1200.
                    * (p.frequency_at(n, n.start) / q.frequency_at(found, found.start)).log2();
                assert!(error.abs() < 0.31, "{t:?} {} {error}", n.step);
            }
        }
    }
    #[test]
    fn roundtrip_negative_rows() {
        for preset in PRESETS {
            let g = Grid::new(preset.rows(), Some(preset)).unwrap();
            for s in -5 * g.rows..4 * g.rows {
                assert!(g.cents(s) < g.cents(s + 1));
                assert_eq!(g.snap(g.cents(s)), s);
                assert!((g.cents(s + g.rows) - g.cents(s) - 1200.).abs() < 1e-8);
            }
        }
        let g = Grid::new(7, Some(Just)).unwrap();
        assert!(((g.cents(-5) / 1200.).exp2() - 0.625).abs() < 1e-12);
    }
}
