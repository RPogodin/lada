//! A short listening list for the phrase the musician actually played.
//! Rank the fitted sounds on the control thread, at the median register.
//! Keep several different materials in the list even in the bottom octave.
use super::{Profile, Scene, Voice, catalog};
use crate::Result;

const COUNT: usize = 8;

struct Choice {
    scene: Scene,
    cost: f32,
}

impl Profile {
    fn choice(&self, mut scene: Scene) -> Result<Choice> {
        let hz = self.centre_hz.clamp(20., 9000.);
        let key = 69. + 12. * (hz / 440.).log2();
        let short = ((440. - self.duration_ms as f32) / 320.).clamp(0., 1.);
        let long = ((self.duration_ms as f32 - 350.) / 960.).clamp(0., 1.);
        let low = ((155. - hz) / 82.).clamp(0., 1.);
        let fast = ((440. - self.spacing_ms as f32) / 320.).clamp(0., 1.);
        let space = (self.spacing_ms.max(40) as f32 * 0.001).min(2.4);
        let duration = (self.duration_ms.max(30) as f32 * 0.001).min(2.8);
        let close = (self.close_ratio * 1.8).min(1.);
        let chords = (self.chord_ratio * 1.7).min(1.);
        let fast_line = fast * short * (1. - chords);
        let source = scene.patch;
        let p = self.fit(source, 100.)?;
        let attack = Voice::profile(&p, hz, (duration * 0.2).min(0.028));
        let body = Voice::profile(&p, hz, duration * 0.77);
        let fundamental = body[1];
        // Inspect the same modes used by the voice. Dense, closely pitched
        // lines benefit from a clear centre and less lingering detuned energy.
        let clarity = close * (0.63 * body[12] + 0.42 * body[11] - 0.62 * fundamental);
        let articulation = short * (0.30 - attack[10]).max(0.) * 2.8
            + fast_line * (0.17 * p.release() / space).min(1.2)
            + long * (0.54 - body[10]).max(0.) * 2.2;
        let bass = low * (0.65 * body[11] + 0.24 * body[12] - 0.83 * fundamental);
        // Prefer scenes which already fit without much intervention.
        let change = (p.bloom - source.bloom).abs() * 0.014
            + (p.space - source.space).abs() * 0.010
            + (p.punch - source.punch).abs() * 0.009;
        let touch = (self.velocity / 127.).clamp(0., 1.);
        let hit = (0.22 + 0.58 * touch + 0.29 * short - 0.29 * long - 0.18 * chords).clamp(0., 1.);
        let feel = (p.punch * 0.01 - hit).abs();
        let sustain = long * (1. - p.bloom * 0.01) - chords * body[11] * 0.35;
        let register = ((f32::from(scene.key) - key).abs() / 12.).min(4.) * (0.66 + low * 0.42);
        scene.patch = p;
        Ok(Choice {
            scene,
            cost: register + change + clarity + articulation + bass + 0.66 * feel + sustain,
        })
    }

    pub(crate) fn choices(&self) -> Result<Vec<Scene>> {
        let mut pool = catalog()
            .into_iter()
            .map(|s| self.choice(s))
            .collect::<Result<Vec<_>>>()?;
        let mut best = Vec::with_capacity(COUNT);
        while best.len() < COUNT {
            let Some((index, _)) = pool.iter().enumerate().min_by(|(_, a), (_, b)| {
                a.cost.total_cmp(&b.cost).then(a.scene.id.cmp(&b.scene.id))
            }) else {
                break;
            };
            let next = pool.swap_remove(index).scene;
            for other in &mut pool {
                if next.patch.family == other.scene.patch.family {
                    other.cost += 0.80;
                }
                if next.patch.end() == other.scene.patch.end() {
                    other.cost += 0.32;
                }
            }
            best.push(next);
        }
        Ok(best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rift::{Family, preset};
    use std::collections::BTreeSet;

    #[test]
    fn short_bass_and_held_chords_get_distinct_playable_shortlists() {
        let bass = Profile {
            notes: 12,
            duration_ms: 90,
            spacing_ms: 123,
            centre_hz: 55.,
            velocity: 113.,
            close_ratio: 0.62,
            chord_ratio: 0.,
        };
        let strings = Profile {
            centre_hz: 305.,
            duration_ms: 1675,
            spacing_ms: 1740,
            velocity: 64.,
            close_ratio: 0.,
            chord_ratio: 0.72,
            ..bass
        };
        let a = bass.choices().unwrap();
        let b = strings.choices().unwrap();
        let keys = |items: &[Scene]| items.iter().map(|x| x.id).collect::<BTreeSet<_>>();
        assert_eq!(keys(&a).intersection(&keys(&b)).count(), 0);
        assert!(
            a[0].key <= 42
                && matches!(a[0].patch.family, Family::Bass | Family::Flux | Family::Arc)
        );
        assert!(a.iter().take(3).any(|s| s.patch.end() == Family::Bass));
        assert!(b[0].key >= 48 && b[0].patch.seconds() > 0.55);
        for (profile, list) in [(bass, a), (strings, b)] {
            let repeat = profile.choices().unwrap();
            assert_eq!(keys(&list).len(), COUNT);
            let families = list
                .iter()
                .map(|x| x.patch.family as u8)
                .collect::<BTreeSet<_>>();
            assert!(families.len() >= 4);
            for (s, r) in list.iter().zip(repeat) {
                assert_eq!(s.id, r.id);
                assert_eq!(
                    s.patch,
                    profile.fit(preset(s.id).unwrap().patch, 100.).unwrap()
                );
                assert_eq!(s.patch, r.patch);
            }
        }
    }
}
