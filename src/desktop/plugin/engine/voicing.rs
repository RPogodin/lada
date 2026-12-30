//! One bounded message per drag position. A chord must reach the same
//! audio frame even when the editor and plug-in run on different clocks.
use super::*;
use crate::desktop::chord::{LIMIT, TICKS, TOKEN};

#[derive(Debug)]
pub struct Voicing {
    steps: [i32; LIMIT],
    pitches: [f64; LIMIT],
    velocities: [u8; LIMIT],
    len: usize,
    track: u8,
}

impl Editor {
    pub(in crate::desktop::plugin) fn chord(
        &mut self,
        p: &Project,
        notes: &[Note],
        track: u8,
    ) -> Result<()> {
        if !(1..=LIMIT).contains(&notes.len()) {
            return Err("Проверьте параметры фразы".into());
        }
        let mut v = Voicing {
            steps: [0; LIMIT],
            pitches: [0.; LIMIT],
            velocities: [0; LIMIT],
            len: notes.len(),
            track,
        };
        for (i, n) in notes.iter().enumerate() {
            v.steps[i] = n.step;
            v.pitches[i] = midi(p.grid(), p.reference_hz, n.step, n.fine);
            v.velocities[i] = n.velocity;
        }
        self.command(Command::Chord(v))
    }
}

impl Engine {
    // Check the route that is active now, including keys held since the
    // editor posted this message. Never steal one to play a preview.
    fn chord_size(&self, v: &Voicing) -> usize {
        let track = self.plan.p.tracks.get(v.track as usize);
        let external = track.and_then(|t| t.external.as_ref());
        let mut o = self.plan.options;
        if let Some(unit) = external {
            o.routing = if unit.channels > 1 {
                Routing::Voices
            } else {
                Routing::Single
            };
            o.channels = unit.channels;
            o.bend = unit.bend;
            o.first = 1;
        }
        let mut free = self
            .voices
            .iter()
            .filter(|n| n.source == Source::Idle)
            .count();
        if track.is_some_and(|t| t.wave.is_some()) {
            return v.len.min(free);
        }
        let held = || {
            self.voices.iter().filter(|n| {
                n.source != Source::Idle
                    && if external.is_some() {
                        n.local && n.track == v.track
                    } else {
                        !n.local
                    }
            })
        };
        if o.routing == Routing::Voices {
            let used = held().fold(0u32, |mask, n| mask | (1 << n.channel));
            let base = o.first - 1;
            free = free.min(
                (base..base + o.channels)
                    .filter(|ch| used & (1u32 << ch) == 0)
                    .count(),
            );
        }
        if free == 0 {
            return 0;
        }
        let ch = self.channel(v.track);
        let mut pitches = [Pitch {
            key: 0,
            wheel: 0,
            moving: false,
        }; LIMIT];
        for i in 0..v.len {
            let pitch = v.pitches[i];
            let (k, clipped) = key(pitch, &[], o.bend);
            if clipped {
                return usize::from(i > 0);
            }
            if o.routing != Routing::Voices {
                let next = Pitch {
                    key: k,
                    wheel: wheel(pitch, k, o.bend),
                    moving: false,
                };
                if pitches[..i]
                    .iter()
                    .any(|other| next.conflict(*other).is_some())
                    || held().any(|n| {
                        n.channel == ch
                            && next
                                .conflict(Pitch {
                                    key: n.key,
                                    wheel: n.wheel,
                                    moving: n.moves_channel,
                                })
                                .is_some()
                    })
                {
                    return usize::from(i > 0);
                }
                pitches[i] = next;
            }
        }
        if free < v.len { 1 } else { v.len }
    }

    pub(super) fn chord(&mut self, v: Voicing, port: &mut Port) {
        let src = Source::Preview(TOKEN);
        self.release_by(src, port);
        let until = self.frame + (port.rate * f64::from(TICKS) / f64::from(PPQ)).round() as u64;
        for i in 0..self.chord_size(&v) {
            let pitch = v.pitches[i];
            self.start(
                port,
                Attack {
                    src,
                    track: v.track,
                    step: v.steps[i],
                    pitch,
                    key: key(pitch, &[], self.plan.options.bend).0,
                    vel: v.velocities[i],
                    until,
                },
                None,
            );
        }
    }
}
