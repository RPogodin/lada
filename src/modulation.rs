//! Continuous per-note controls. Values are in the native 0..127 MIDI range
//! but remain floating point between recorded keys so cuts are reversible.
pub(crate) mod dsp;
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
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub level: Vec<Control>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub low: Vec<Control>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub high: Vec<Control>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub compress: Vec<Control>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub drive: Vec<Control>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pan: Vec<Control>,
    #[serde(skip_serializing_if = "crate::effects::Strip::empty")]
    pub fx: crate::effects::Strip,
    /// Soften unisons on this track during playback. Never bake into the score.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub blend: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[repr(usize)]
pub enum Axis {
    Pressure,
    Slide,
    Level,
    Low,
    High,
    Compress,
    Drive,
    Pan,
}

impl Axis {
    pub const ALL: [Axis; 8] = [
        Axis::Pressure,
        Axis::Slide,
        Axis::Level,
        Axis::Low,
        Axis::High,
        Axis::Compress,
        Axis::Drive,
        Axis::Pan,
    ];
    pub fn max(self) -> f64 {
        if self == Axis::Level { MAX_GAIN } else { 127. }
    }
    pub fn initial(self) -> f64 {
        [0., 64., 127., 64., 64., 0., 0., 64.][self as usize]
    }
    /// Pressure is channel aftertouch. Other axes use per-channel controllers.
    pub fn cc(self) -> u8 {
        [0, 74, 11, 80, 81, 82, 83, 84][self as usize]
    }
    pub fn read(self, m: &Modulation) -> &[Control] {
        match self {
            Axis::Pressure => &m.pressure,
            Axis::Slide => &m.slide,
            Axis::Level => &m.level,
            Axis::Low => &m.low,
            Axis::High => &m.high,
            Axis::Compress => &m.compress,
            Axis::Drive => &m.drive,
            Axis::Pan => &m.pan,
        }
    }
    pub fn write(self, m: &mut Modulation) -> &mut Vec<Control> {
        match self {
            Axis::Pressure => &mut m.pressure,
            Axis::Slide => &mut m.slide,
            Axis::Level => &mut m.level,
            Axis::Low => &mut m.low,
            Axis::High => &mut m.high,
            Axis::Compress => &mut m.compress,
            Axis::Drive => &mut m.drive,
            Axis::Pan => &mut m.pan,
        }
    }
    pub fn value(self, m: &Modulation, phase: f64) -> f64 {
        value_at(self.read(m), self.initial(), phase)
    }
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
// The score keeps unity at 127 for old files. In the sculpting view
// unity is 80, leaving positive headroom up to 127 on the display.
pub const MAX_GAIN: f64 = 127. * 127. / 80.;
pub fn valid(line: &[Control]) -> bool {
    valid_axis(line, Axis::Slide)
}
pub fn valid_axis(line: &[Control], axis: Axis) -> bool {
    line.len()
        <= BEND_POINTS
            + usize::from(line.first().is_some_and(|p| p.at == 0.))
            + usize::from(line.last().is_some_and(|p| p.at == 1.))
        && line
            .iter()
            .all(|p| (0.0..=1.0).contains(&p.at) && (0.0..=axis.max()).contains(&p.value))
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
            value: (p.cents + initial).clamp(0., if initial == 127. { MAX_GAIN } else { 127. }),
        })
        .collect()
}
impl Modulation {
    pub fn is_empty(&self) -> bool {
        !self.blend && self.fx.empty() && !self.has_controls()
    }
    pub fn has_controls(&self) -> bool {
        Axis::ALL.into_iter().any(|a| !a.read(self).is_empty())
    }
    pub fn points(&self) -> usize {
        Axis::ALL.into_iter().map(|a| a.read(self).len()).sum()
    }
    pub fn validate(&self) -> Result<()> {
        self.fx.check()?;
        if Axis::ALL.into_iter().any(|a| !valid_axis(a.read(self), a)) {
            return Err("Для каждого параметра укажите до 64 внутренних точек на кривую. Позиции 0–1 по возрастанию, значения 0–127".into());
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
        let mut out = Self {
            blend: self.blend,
            fx: self.fx,
            ..Default::default()
        };
        for axis in Axis::ALL {
            *axis.write(&mut out) = cut(axis.read(self), axis.initial());
        }
        out
    }
    pub fn reverse(&mut self) {
        for axis in Axis::ALL {
            let initial = axis.initial();
            let line = axis.write(self);
            let mut curve = relative(line, initial);
            reverse_bend(&mut curve);
            *line = absolute(&curve, initial);
        }
    }
}
