//! Alternate the written phrase and a changed version at the loop boundary.
//! Both use a common clock, effects bus and voice pool. A voice that is still
//! releasing must keep the original instrument, pitch and expression tables.
use super::{Event, Render, Result};

pub(super) struct Pass {
    events: Vec<Event>,
    carry: Vec<Event>,
    variant: bool,
    hosted: Vec<crate::rack::part::Part>,
}

impl Render {
    pub(crate) fn alternate_with(&mut self, mut other: Render) -> Result<()> {
        if self.loop_at != Some(self.start)
            || other.loop_at != self.loop_at
            || other.start != self.start
            || other.stop != self.stop
            || self.elapsed != 0
            || other.elapsed != 0
            || self.alternate.is_some()
            || other.alternate.is_some()
            || self.live.is_some()
            || other.live.is_some()
        {
            return Err("Проверьте границы фрагмента".into());
        }

        // Do all copying on the editor thread. At the wrap point swap just
        // the two sorted event lists, including notes held over the start.
        let channels = self.channels.len();
        let bends = self.ramps.len();
        let controls = self.controls.len();
        for e in other.events.iter_mut().chain(&mut other.carry) {
            e.channel += channels;
            if let Some(effect) = &mut e.effect {
                *effect += self.effects.len();
            }
            e.motion.0 += bends;
            e.motion.1 += bends;
            e.controls.0 += controls;
            e.controls.1 += controls;
        }
        for lane in &mut other.automation {
            lane.span.start += channels;
            lane.span.end += channels;
        }
        for part in &mut other.hosted {
            part.channel += channels;
        }
        self.channels.append(&mut other.channels);
        self.automation.append(&mut other.automation);
        self.ramps.append(&mut other.ramps);
        self.controls.append(&mut other.controls);
        self.effects.append(&mut other.effects);
        self.alternate = Some(Box::new(Pass {
            events: other.events,
            carry: other.carry,
            variant: false,
            hosted: other.hosted,
        }));
        Ok(())
    }

    pub(super) fn next_pass(&mut self) {
        if let Some(ref mut pass) = self.alternate {
            std::mem::swap(&mut self.events, &mut pass.events);
            std::mem::swap(&mut self.hosted, &mut pass.hosted);
            std::mem::swap(&mut self.carry, &mut pass.carry);
            pass.variant = !pass.variant;
        }
    }

    pub(crate) fn variant(&self) -> bool {
        self.alternate.as_ref().is_some_and(|s| s.variant)
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::{automation, modulation, tempo};

    fn render(p: &Project) -> Render {
        Render::new(
            p,
            Region {
                from: p.loop_start,
                to: Some(p.loop_end),
                looping: true,
                track: None,
            },
            &mut Cache::default(),
            &|_| unreachable!(),
        )
        .unwrap()
    }

    fn phrase() -> Project {
        let mut p = Project::blank();
        p.edo = 24;
        p.bpm = 120.;
        p.loop_on = true;
        p.loop_start = 240;
        p.loop_end = 960;
        p.tempo.push(tempo::Point {
            tick: 480,
            bpm: 150.,
        });
        p.space = 0.6;
        p.echo = 0.4;
        let t = &mut p.tracks[0];
        t.automation.expression.push(automation::Point {
            tick: 600,
            value: 0.6,
        });
        t.automation.pan.push(automation::Point {
            tick: 780,
            value: -0.8,
        });
        // The bass is held across the start. The next attack has its own
        // motion and expression. Both can still be releasing on the next pass.
        let mut bass = Note {
            id: 1,
            start: 0,
            duration: 1080,
            step: -24,
            fine: 0.,
            velocity: 100,
            modulation: Default::default(),
            bend: vec![Bend {
                at: 0.7,
                cents: -18.,
            }],
        };
        bass.modulation.pressure = vec![modulation::Control {
            at: 0.8,
            value: 74.,
        }];
        let mut lead = Note {
            id: 2,
            start: 360,
            duration: 560,
            step: 6,
            ..bass.clone()
        };
        lead.modulation.slide = vec![modulation::Control {
            at: 0.3,
            value: 106.,
        }];
        lead.bend = vec![
            Bend {
                at: 0.,
                cents: -50.,
            },
            Bend { at: 0.3, cents: 0. },
        ];
        t.notes = vec![bass, lead];
        p.next_note = 3;
        p
    }

    #[test]
    fn alternating_preserves_tails_carry_and_expression_and_starts_on_a() {
        let mut p = phrase();
        let mut reference = render(&p);
        let mut same = render(&p);
        same.alternate_with(render(&p)).unwrap();
        let mut pair = render(&p);
        p.tracks[0].notes[1].step += 1;
        pair.alternate_with(render(&p)).unwrap();
        let frames = reference.stop - reference.start;
        assert_eq!(frames, 15600);
        let mut max_delta = 0f32;
        for i in 0..frames * 5 {
            let expected = reference.frame();
            assert_eq!(expected, same.frame(), "frame {i}");
            let actual = pair.frame();
            assert_eq!(pair.variant(), i / frames % 2 == 1);
            if i < frames + 3000 {
                assert_eq!(actual, expected, "first change before the lead at {i}");
            }
            if i < 2 * frames {
                max_delta = max_delta.max((expected[0] - actual[0]).abs());
            }
        }
        assert!(max_delta > 0.001);
    }

    #[test]
    fn alternating_rejects_mismatched_clocks_or_active_players() {
        let mut p = phrase();
        let mut pair = render(&p);
        p.loop_end += 1;
        assert!(pair.alternate_with(render(&p)).is_err());
        p.loop_end -= 1;
        pair.frame();
        assert!(pair.alternate_with(render(&p)).is_err());
    }
}
