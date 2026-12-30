//! A single message for all currently held preview keys. Keep only scalar
//! fields and prepared ratios on the audio thread, never a cloned Patch.
use super::{Instrument, Patch, Ratios, Voice};
use crate::temperament::Grid;

#[derive(Clone, Copy)]
pub(crate) struct Sweep {
    mix: f32,
    a: f32,
    b: f32,
    sub: f32,
    noise: f32,
    fm: f32,
    drive: f32,
    cutoff: f32,
    res: f32,
    movement: f32,
    scan: f32,
    vibrato: f32,
    drift: f32,
    sustain: f32,
    sweep: f32,
    gain: f32,
    ratios: Ratios,
    left: u16,
}

impl Sweep {
    pub fn new(p: &Patch, grid: Grid) -> Self {
        Self {
            mix: p.mix,
            a: p.morph_a * 0.01,
            b: p.morph_b * 0.01,
            sub: p.sub,
            noise: p.noise,
            fm: p.fm,
            drive: p.drive,
            cutoff: p.cutoff,
            res: p.res,
            movement: p.movement,
            scan: p.scan,
            vibrato: p.vibrato,
            drift: p.drift,
            sustain: p.sustain,
            sweep: p.sweep,
            gain: 10f32.powf(p.output / 20.),
            ratios: Ratios::new(p, grid),
            left: (crate::bank::RATE / 80) as u16,
        }
    }

    /// Interpolate from the actual current values, even if a newer gesture
    /// interrupts this one. Oscillator phases, envelopes and FX continue.
    #[inline]
    pub fn advance(&mut self, w: &mut Instrument, v: &mut Voice, step: i32) -> bool {
        let amount = 1. / f32::from(self.left);
        let move_to = |x: &mut f32, end: f32| {
            *x = if self.left == 1 {
                end
            } else {
                *x + (end - *x) * amount
            };
        };
        let p = &mut w.p;
        move_to(&mut p.mix, self.mix);
        move_to(&mut w.a.position, self.a);
        move_to(&mut w.b.position, self.b);
        move_to(&mut p.sub, self.sub);
        move_to(&mut p.noise, self.noise);
        move_to(&mut p.fm, self.fm);
        move_to(&mut p.drive, self.drive);
        move_to(&mut p.cutoff, self.cutoff);
        move_to(&mut p.res, self.res);
        move_to(&mut p.movement, self.movement);
        move_to(&mut p.scan, self.scan);
        move_to(&mut p.vibrato, self.vibrato);
        move_to(&mut p.drift, self.drift);
        move_to(&mut p.sustain, self.sustain);
        move_to(&mut p.sweep, self.sweep);
        move_to(&mut w.gain, self.gain);
        let ratio = self.ratios.at(step);
        v.ratio += (ratio - v.ratio) * f64::from(amount);
        self.left -= 1;
        self.left == 0
    }
}
