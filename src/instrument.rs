//! Both the score renderer and the VST processors use the same prepared
//! instruments, preallocated voice storage, effects and exact pitch input.
use crate::{music::Track, rift, temperament::Grid, wave};

pub(crate) enum Instrument {
    Wave(Box<wave::Instrument>),
    Rift(rift::Patch),
}
impl Instrument {
    pub fn from_track(t: &Track, grid: Grid) -> Option<Self> {
        if let Some(p) = t.rift {
            Some(Self::Rift(p))
        } else {
            t.wave
                .as_ref()
                .map(|p| Self::Wave(Box::new(wave::Instrument::new(p, grid))))
        }
    }
    pub fn release(&self) -> f32 {
        match self {
            Self::Wave(w) => w.release(),
            Self::Rift(p) => p.release(),
        }
    }
}

pub(crate) enum Ambience {
    Wave(Box<wave::Space>),
    Rift(Box<rift::Field>),
}
impl Ambience {
    pub fn clear(&mut self) {
        match self {
            Self::Wave(w) => w.clear(),
            Self::Rift(f) => f.clear(),
        }
    }
    pub fn from_track(t: &Track) -> Option<Self> {
        if let Some(p) = &t.rift {
            Some(Self::Rift(Box::new(rift::Field::new(p))))
        } else {
            t.wave
                .as_ref()
                .filter(|p| p.room + p.delay + p.chorus > 0.)
                .map(|p| Self::Wave(Box::new(wave::Space::new(p))))
        }
    }
    #[inline]
    pub fn run(&mut self, pair: [f32; 2], rate: f32, bpm: f32) -> [f32; 2] {
        match self {
            Self::Wave(w) => w.run(pair, rate, bpm),
            Self::Rift(f) => f.run(pair, rate, bpm),
        }
    }
}

// A fixed-size slot is deliberate. Polyphonic note-on and stealing are
// audio-thread operations and must never allocate or free storage.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Copy, Default)]
pub(crate) enum Voice {
    #[default]
    Off,
    Wave(wave::Voice),
    Rift(rift::Voice),
}
impl Voice {
    pub fn new(
        w: &Instrument,
        rate: f32,
        bpm: f32,
        seed: u32,
        vel: f32,
        step: i32,
        seek: (u64, f64),
    ) -> Self {
        match w {
            Instrument::Wave(w) => {
                Self::Wave(wave::Voice::new(w, rate, bpm, seed, vel, step, seek))
            }
            Instrument::Rift(p) => Self::Rift(rift::Voice::new(p, rate, bpm, seed, vel, seek)),
        }
    }
    pub fn quiet(&self) -> bool {
        match self {
            Self::Wave(v) => v.quiet(),
            Self::Rift(v) => v.quiet(),
            Self::Off => true,
        }
    }
    #[inline]
    pub fn frame(
        &mut self,
        w: &Instrument,
        step: f64,
        off: bool,
        controls: Option<&mut crate::modulation::dsp::Values>,
    ) -> [f32; 2] {
        match (self, w) {
            (Self::Wave(v), Instrument::Wave(w)) => v.frame(w, step, off),
            (Self::Rift(v), Instrument::Rift(p)) => {
                v.expression = if let Some(depth) = controls {
                    let movement = [depth[0], depth[1]];
                    // Spend most of the gesture on the spectrum. A small
                    // accent and tilt still work at either edge of the pad.
                    depth[0] *= 0.46;
                    depth[1] *= 0.28;
                    movement
                } else {
                    [0.; 2]
                };
                v.frame(p, step, off)
            }
            _ => [0.; 2],
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Sweep {
    Wave(wave::Sweep),
    Rift(rift::Patch),
}
impl Sweep {
    pub fn advance(
        &mut self,
        w: &mut Instrument,
        v: &mut Voice,
        step: i32,
        space: Option<&mut Ambience>,
    ) -> bool {
        match (self, w, v) {
            (Self::Wave(s), Instrument::Wave(w), Voice::Wave(v)) => s.advance(w, v, step),
            (Self::Rift(p), Instrument::Rift(current), Voice::Rift(_)) => {
                *current = *p;
                if let Some(Ambience::Rift(f)) = space {
                    f.set(p);
                }
                true
            }
            _ => true,
        }
    }
}
