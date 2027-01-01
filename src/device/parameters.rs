//! Public VST ids are persistent. The hidden per-channel MIDI controls
//! occupy another range and never become part of a preset.
use super::{Kind, Program};
use crate::{rift, wave};
use serde::Serialize;

pub(super) const N: usize = 32;
pub(super) const OUTPUT: usize = 1;
pub(super) const BYPASS: usize = 2;
pub(super) const FIRST: usize = 10;
pub(super) const MIDI: usize = 1000;
pub(super) const MIDI_STRIDE: usize = 16;

#[derive(Clone, Copy, Serialize)]
pub(super) struct Parameter {
    pub id: usize,
    name: &'static str,
    unit: &'static str,
    min: f32,
    max: f32,
    log: bool,
    steps: u8,
}

const fn percent(id: usize, name: &'static str) -> Parameter {
    Parameter {
        id,
        name,
        unit: "%",
        min: 0.,
        max: 100.,
        log: false,
        steps: 0,
    }
}
const GLOBAL: [Parameter; 2] = [
    percent(OUTPUT, "Output"),
    Parameter {
        max: 1.,
        unit: "",
        steps: 1,
        ..percent(BYPASS, "Bypass")
    },
];
const RIFT: [Parameter; 14] = [
    percent(10, "Punch"),
    percent(11, "Bloom"),
    percent(12, "Motion"),
    percent(13, "Space"),
    percent(14, "Attack · Light"),
    percent(15, "Attack · Air"),
    percent(16, "Path 2 · Light"),
    percent(17, "Path 2 · Air"),
    percent(18, "Path 3 · Light"),
    percent(19, "Path 3 · Air"),
    percent(20, "Path 4 · Light"),
    percent(21, "Path 4 · Air"),
    percent(22, "Hold · Light"),
    percent(23, "Hold · Air"),
];

const WAVE: [Parameter; 19] = [
    percent(10, "A / B mix"),
    percent(11, "Morph A"),
    percent(12, "Morph B"),
    percent(13, "Sub"),
    percent(14, "Noise"),
    percent(15, "FM"),
    percent(16, "Drive"),
    Parameter {
        min: 30.,
        max: 20000.,
        unit: "Hz",
        log: true,
        ..percent(17, "Cutoff")
    },
    percent(18, "Resonance"),
    Parameter {
        min: -5.,
        max: 5.,
        unit: "oct",
        ..percent(19, "Filter motion")
    },
    percent(20, "Scan"),
    Parameter {
        max: 80.,
        unit: "ct",
        ..percent(21, "Vibrato")
    },
    Parameter {
        max: 15.,
        unit: "ct",
        ..percent(22, "Drift")
    },
    percent(23, "Sustain"),
    Parameter {
        min: -8.,
        max: 8.,
        unit: "oct",
        ..percent(24, "Filter sweep")
    },
    Parameter {
        min: -24.,
        max: 9.,
        unit: "dB",
        ..percent(25, "Patch gain")
    },
    percent(26, "Tremolo"),
    percent(27, "Auto pan"),
    percent(28, "Keyboard tracking"),
];

pub(super) fn list(kind: Kind) -> &'static [Parameter] {
    match kind {
        Kind::Rift => &RIFT,
        Kind::Wave => &WAVE,
    }
}
pub(super) fn all(kind: Kind) -> impl Iterator<Item = &'static Parameter> {
    GLOBAL.iter().chain(list(kind))
}
impl Parameter {
    fn normalized(self, value: f32) -> f32 {
        if self.log {
            (value / self.min).ln() / (self.max / self.min).ln()
        } else {
            (value - self.min) / (self.max - self.min)
        }
        .clamp(0., 1.)
    }
    pub fn plain(self, value: f32) -> f32 {
        if self.log {
            (self.min * (self.max / self.min).powf(value)).clamp(self.min, self.max)
        } else {
            self.min + (self.max - self.min) * value
        }
    }
}

fn rift_value(p: &mut rift::Patch, id: usize) -> &mut f32 {
    match id {
        10 => &mut p.punch,
        11 => &mut p.bloom,
        12 => &mut p.motion,
        13 => &mut p.space,
        _ => &mut p.path[(id - 14) / 2][id % 2],
    }
}
pub(crate) fn set_rift(p: &mut rift::Patch, id: usize, value: f32) {
    *rift_value(p, id) = value;
}
fn wave_value(p: &mut wave::Patch, id: usize) -> &mut f32 {
    match id {
        10 => &mut p.mix,
        11 => &mut p.morph_a,
        12 => &mut p.morph_b,
        13 => &mut p.sub,
        14 => &mut p.noise,
        15 => &mut p.fm,
        16 => &mut p.drive,
        17 => &mut p.cutoff,
        18 => &mut p.res,
        19 => &mut p.movement,
        20 => &mut p.scan,
        21 => &mut p.vibrato,
        22 => &mut p.drift,
        23 => &mut p.sustain,
        24 => &mut p.sweep,
        25 => &mut p.output,
        26 => &mut p.tremolo,
        27 => &mut p.auto_pan,
        _ => &mut p.key,
    }
}
impl Program {
    fn value(&mut self, id: usize) -> &mut f32 {
        if id == OUTPUT {
            return &mut self.output;
        }
        if let Some(p) = &mut self.rift {
            rift_value(p, id)
        } else {
            wave_value(self.wave.as_mut().expect("checked program"), id)
        }
    }
    pub(super) fn values(&self, kind: Kind) -> [f32; N] {
        let mut p = self.clone();
        let mut bank = [0.; N];
        for v in all(kind) {
            bank[v.id] = if v.id == BYPASS {
                u8::from(p.bypass) as f32
            } else {
                v.normalized(*p.value(v.id))
            };
        }
        bank
    }
    #[cfg(any(test, feature = "plugin"))]
    pub(super) fn merge(&mut self, kind: Kind, changes: &[f32; N]) {
        for v in all(kind) {
            if v.id == BYPASS {
                self.bypass = changes[BYPASS] >= 0.5;
            } else {
                let x = self.value(v.id);
                // Keep exact decimal values in state if the host did not edit a control.
                if v.normalized(*x) != changes[v.id] {
                    *x = v.plain(changes[v.id]);
                }
            }
        }
    }
    pub(super) fn rebuilds(&self, next: &Self, kind: Kind) -> bool {
        if self.grid() != next.grid()
            || self.reference_hz != next.reference_hz
            || self.transpose != next.transpose
            || self.bend != next.bend
        {
            return true;
        }
        if self.rift.is_some() {
            return self
                .rift
                .map(|p| (p.family, p.end(), p.imprint, p.ringing, p.charge))
                != next
                    .rift
                    .map(|p| (p.family, p.end(), p.imprint, p.ringing, p.charge));
        }
        let mut current = self.clone();
        let mut target = next.clone();
        for v in list(kind) {
            *current.value(v.id) = *target.value(v.id);
        }
        current.wave != next.wave
    }
}

impl wave::Patch {
    pub(crate) fn set_live(&mut self, id: usize, plain: f32) {
        *wave_value(self, id) = plain;
    }
}
