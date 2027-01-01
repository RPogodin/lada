//! An attack remembers the spacing and force of the preceding attack.
//! The history is local to one instrument, including its preview variants.
//! The count is in rendered samples so the result doesn't depend on block size.

#[derive(Clone, Copy, Default)]
pub(crate) struct Charge {
    active: bool,
    elapsed: u32,
    peak: f32,
    level: f32,
}

impl Charge {
    #[inline]
    pub fn tick(&mut self) {
        self.elapsed = self.elapsed.saturating_add(1);
    }

    pub fn meter(&self, rate: f32) -> f32 {
        self.level * (1. - self.elapsed as f32 / (rate * 0.72)).max(0.)
    }

    pub fn strike(&mut self, rate: f32, gain: f32) -> f32 {
        let delay = self.elapsed as f32 / rate;
        let gain = gain.clamp(0., 1.);
        if self.active && delay < 0.035 {
            // Stacked or lightly strummed notes belong to the same attack.
            // Max avoids a dependence on voice count or MIDI ordering.
            self.peak = self.peak.max(gain);
            return self.level;
        }
        self.level = if self.active && delay < 0.72 {
            let close = (1. - delay / 0.62).max(0.);
            let retained = self.level * (-delay * 2.6).exp();
            let impulse = (0.18 + 0.41 * self.peak.sqrt()) * close * close;
            (retained + impulse).min(1.)
        } else {
            0.
        };
        self.peak = gain;
        self.elapsed = 0;
        self.active = true;
        self.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fast_attacks_build_charge_and_a_pause_resets_it() {
        for rate in [32000, 44100, 48000, 96000, 192000] {
            let mut c = Charge::default();
            let mut hit = |ms: u32, gain| {
                for _ in 0..ms * rate / 1000 {
                    c.tick()
                }
                c.strike(rate as f32, gain)
            };
            assert_eq!(hit(0, 0.8), 0.);
            let second = hit(130, 0.8);
            let third = hit(130, 0.8);
            let fourth = hit(130, 0.8);
            assert!(second > 0.25 && second < third && third < fourth && fourth < 1.);
            assert!(hit(450, 0.8) < second);
            assert_eq!(hit(730, 1.), 0.);
        }
    }

    #[test]
    fn a_chord_charges_once_regardless_of_note_order() {
        fn run(chord: &[f32]) -> f32 {
            let mut c = Charge::default();
            for &gain in chord {
                assert_eq!(c.strike(48000., gain), 0.);
                for _ in 0..240 {
                    c.tick();
                }
            }
            for _ in chord.len() * 240..7200 {
                c.tick();
            }
            let second = c.strike(48000., 0.9);
            assert_eq!(c.strike(48000., 0.4), second);
            second
        }
        assert_eq!(run(&[0.8]), run(&[0.2, 0.8, 0.4, 0.7]));
        assert_eq!(run(&[0.8]), run(&[0.8, 0.2]));
        assert!(run(&[0.2]) < run(&[0.8]));
    }
}
