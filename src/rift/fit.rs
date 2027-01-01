//! Match the response of the four macros to the part. No pitch, timing,
//! path, family, level or mix edits. This is a reversible suggestion.
use super::{Family, Patch};
use crate::{Result, music::Project};
use serde::Serialize;

#[derive(Clone, Copy)]
pub(crate) struct Played {
    pub start: f64,
    pub duration: f32,
    pub hz: f32,
    pub velocity: u8,
}

#[derive(Clone, Copy, Debug, Serialize, serde::Deserialize)]
pub struct Profile {
    pub notes: usize,
    pub duration_ms: u32,
    pub spacing_ms: u32,
    pub centre_hz: f32,
    pub velocity: f32,
    pub chord_ratio: f32,
    pub close_ratio: f32,
}

fn median(mut a: Vec<f32>) -> f32 {
    a.sort_unstable_by(f32::total_cmp);
    (a[a.len() / 2] + a[(a.len() - 1) / 2]) * 0.5
}

impl Profile {
    pub fn from_track(p: &Project, track: u32, ids: Option<&[u32]>) -> Result<Self> {
        let t = p.track(track)?;
        let selected = ids.map(|keys| {
            keys.iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>()
        });
        let clock = p.clock();
        let data: Vec<_> = t
            .notes
            .iter()
            .filter(|n| selected.as_ref().is_none_or(|s| s.contains(&n.id)))
            .map(|n| {
                let start = clock.seconds_at(n.start as f64);
                Played {
                    start,
                    duration: (clock.seconds_at((n.start + n.duration) as f64) - start) as f32,
                    hz: p.step_hz(n.step, n.fine) as f32,
                    velocity: n.velocity,
                }
            })
            .collect();
        if ids.is_some_and(|s| s.len() != data.len()) {
            return Err("Выберите ноты одной дорожки".into());
        }
        Self::measure(data)
    }

    pub(crate) fn measure(mut data: Vec<Played>) -> Result<Self> {
        let notes = data.len();
        if notes == 0 {
            return Err("Сначала сыграйте или нарисуйте несколько нот".into());
        }
        data.sort_unstable_by(|a, b| {
            a.start
                .total_cmp(&b.start)
                .then_with(|| a.hz.total_cmp(&b.hz))
        });
        let mut chords = 0usize;
        let mut close = 0usize;
        let mut spacing = Vec::new();
        let mut attack = data[0].start;
        for pair in data.windows(2) {
            let span = pair[1].start - attack;
            if span < 0.022 {
                chords += 1
            } else {
                if span <= 4. {
                    spacing.push(span as f32);
                }
                attack = pair[1].start;
            }
            let cents = (pair[1].hz / pair[0].hz).log2().abs() * 1200.;
            if (1.0..95.).contains(&cents) && pair[1].start - pair[0].start < 1.6 {
                close += 1;
            }
        }
        let duration = median(data.iter().map(|n| n.duration).collect());
        let spacing = if spacing.is_empty() {
            duration
        } else {
            median(spacing)
        };
        let count = (notes.saturating_sub(1)).max(1) as f32;
        Ok(Self {
            notes,
            duration_ms: (duration * 1000.).round() as u32,
            spacing_ms: (spacing * 1000.).round() as u32,
            centre_hz: median(data.iter().map(|n| n.hz).collect()),
            velocity: data.iter().map(|n| f32::from(n.velocity)).sum::<f32>() / (notes as f32),
            chord_ratio: chords as f32 / count,
            close_ratio: close as f32 / count,
        })
    }

    /// The rendered note should expose the end of its path just before
    /// the next attack. Reduce masking on low, dense or narrowly spaced lines.
    /// Amount = 0 leaves the instrument exactly as it was.
    pub fn fit(&self, mut p: Patch, amount: f32) -> Result<Patch> {
        p.check()?;
        if !(0.0..=100.0).contains(&amount) {
            return Err("Lada Rift · значения от 0 до 100".into());
        }
        let ease = |v: f32| {
            let v = v.clamp(0., 1.);
            v * v * (3. - 2. * v)
        };
        let low = ease((210. - self.centre_hz) / 144.);
        let fast = ease((490. - self.spacing_ms as f32) / 377.);
        let short = ease((410. - self.duration_ms as f32) / 310.);
        let long = ease((self.duration_ms as f32 - 360.) / 950.);
        let near = ease(self.close_ratio * 1.9);
        let chords = ease(self.chord_ratio * 1.65);
        let force = ease((self.velocity - 50.) / 65.);
        let brief = (fast * 0.72 + short * 0.56).min(1.);
        let sustain = matches!(
            p.end(),
            Family::Choir | Family::Pad | Family::Prism | Family::Tide
        );
        let percussive = matches!(
            p.family,
            Family::Strike | Family::Pluck | Family::Flux | Family::Arc
        );
        let aim = (self.duration_ms as f32).min(self.spacing_ms as f32 * (1.14 + 0.18 * chords));
        let travel = aim * (0.78 + 0.17 * long - 0.18 * near);
        let target_bloom = ((travel.max(65.) / 65.).log2() / 0.055).clamp(7., 97.);
        let target_punch = (if sustain {
            31.
        } else if percussive {
            74.
        } else {
            53.
        }) + brief * 34.
            - long * 12.
            - chords * 9.
            + (0.52 - force) * 22.;
        let target_space = 52. + 24. * long - 22. * brief - 29. * low - 13. * chords - 22. * near;
        let target_motion = 42. + 26. * long - 18. * brief - 20. * near - 9. * chords;
        let m = amount / 100.;
        let mix = |value: f32, target: f32, weight: f32| {
            let t = target.clamp(0., 100.);
            (value + (t - value) * weight * m).clamp(0., 100.)
        };
        p.punch = mix(p.punch, target_punch, 0.46 + 0.34 * brief);
        p.bloom = mix(p.bloom, target_bloom, 0.71 + 0.21 * brief);
        p.space = mix(
            p.space,
            target_space,
            0.31 + 0.56 * low.max(near).max(brief),
        );
        p.motion = mix(p.motion, target_motion, 0.26 + 0.32 * near + 0.16 * brief);
        p.check()?;
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fast_microtonal_low_lines_get_more_definition_without_rewriting_the_gesture() {
        let line = |dt: f32, hz: f32, gap: f32| {
            Profile::measure(
                (0..8)
                    .map(|i| Played {
                        start: (i as f32 * dt) as f64,
                        duration: dt,
                        hz: hz * 2.0_f32.powf(i as f32 * gap / 1200.),
                        velocity: 86,
                    })
                    .collect(),
            )
            .unwrap()
        };
        let bass = line(0.12, 59., 50.);
        let slow = line(1.7, 210., 200.);
        assert_eq!(bass.close_ratio, 1.);
        assert_eq!(slow.close_ratio, 0.);
        for s in super::super::catalog() {
            let fast = bass.fit(s.patch, 92.).unwrap();
            let held = slow.fit(s.patch, 92.).unwrap();
            assert_eq!(bass.fit(s.patch, 0.).unwrap(), s.patch);
            assert_eq!(fast.path, s.patch.path);
            assert_eq!(fast.family, s.patch.family);
            assert!(
                fast.bloom < held.bloom && fast.space < held.space && fast.punch > held.punch,
                "{}",
                s.name
            );
        }
    }
}
