//! Continuous per-note controls. Values are in the native 0..127 MIDI range
//! but remain floating point between recorded keys so cuts are reversible.
use crate::{Result, edit, music::*};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Control {
    pub at: f64,
    pub value: f64,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Modulation {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pressure: Vec<Control>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub slide: Vec<Control>,
}
pub const PRESSURE: f64 = 0.;
pub const SLIDE: f64 = 64.;

pub fn value_at(line: &[Control], initial: f64, at: f64) -> f64 {
    let at = at.clamp(0., 1.);
    let i = line.partition_point(|p| p.at <= at);
    let a = if i > 0 {
        line[i - 1]
    } else {
        Control {
            at: 0.,
            value: initial,
        }
    };
    if let Some(b) = line.get(i) {
        a.value + (b.value - a.value) * (at - a.at) / (b.at - a.at)
    } else {
        a.value
    }
}
pub fn valid(line: &[Control]) -> bool {
    line.len()
        <= BEND_POINTS
            + usize::from(line.first().is_some_and(|p| p.at == 0.))
            + usize::from(line.last().is_some_and(|p| p.at == 1.))
        && line
            .iter()
            .all(|p| (0.0..=1.0).contains(&p.at) && (0.0..=127.0).contains(&p.value))
        && line.windows(2).all(|p| p[1].at - p[0].at >= 1e-10)
}
// Reuse the same piecewise-linear geometry as pitch. Encoding relative
// values also preserves the implicit neutral slide position at note-on.
pub(crate) fn relative(line: &[Control], initial: f64) -> Vec<Bend> {
    line.iter()
        .map(|p| Bend {
            at: p.at,
            cents: p.value - initial,
        })
        .collect()
}
pub(crate) fn absolute(line: &[Bend], initial: f64) -> Vec<Control> {
    line.iter()
        .map(|p| Control {
            at: p.at,
            value: (p.cents + initial).clamp(0., 127.),
        })
        .collect()
}
impl Modulation {
    pub fn is_empty(&self) -> bool {
        self.pressure.is_empty() && self.slide.is_empty()
    }
    pub fn points(&self) -> usize {
        self.pressure.len() + self.slide.len()
    }
    pub fn validate(&self) -> Result<()> {
        if !valid(&self.pressure) || !valid(&self.slide) {
            return Err("Для давления и яркости укажите до 64 внутренних точек на кривую. Позиции 0–1 по возрастанию, значения 0–127".into());
        }
        Ok(())
    }
    pub fn at(&self, phase: f64) -> [f64; 2] {
        [
            value_at(&self.pressure, PRESSURE, phase),
            value_at(&self.slide, SLIDE, phase),
        ]
    }
    pub fn cut(&self, start: f64, end: f64) -> Self {
        let cut = |line: &[Control], initial| {
            absolute(
                &edit::cut_curve(&relative(line, initial), start, end),
                initial,
            )
        };
        Self {
            pressure: cut(&self.pressure, PRESSURE),
            slide: cut(&self.slide, SLIDE),
        }
    }
    pub fn reverse(&mut self) {
        for (line, initial) in [(&mut self.pressure, PRESSURE), (&mut self.slide, SLIDE)] {
            let mut curve = relative(line, initial);
            reverse_bend(&mut curve);
            *line = absolute(&curve, initial);
        }
    }
}
