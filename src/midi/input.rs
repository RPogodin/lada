//! MPE configuration messages route common controllers and zone bends to
//! members. Unconfigured channel 10 retains General MIDI percussion semantics.
use super::{Change, Channel, Finished, Gesture, Keyboard, Report, Start};
use crate::Result;
use midly::MidiMessage;

#[derive(Default)]
pub(super) struct Port {
    channel: Channel,
    manager: Option<usize>,
    pub keys: Keyboard,
    pub curves: Vec<Gesture>,
    pub controls: Vec<(u32, u8, u8)>,
}
impl Port {
    fn touch(&mut self, tick: u32, axis: usize) {
        if !self.keys.keys.is_empty() {
            self.curves.push(Gesture {
                tick,
                change: Change::Touch {
                    axis,
                    value: self.channel.combined()[axis],
                },
            });
        }
    }
    fn snapshot(&mut self, tick: u32, global: bool) {
        if self.keys.sounding() {
            self.curves.push(Gesture {
                tick,
                change: Change::Pitch {
                    global,
                    local: self.channel.local(),
                    master: self.channel.master,
                },
            })
        }
    }
    fn receive(
        &mut self,
        index: usize,
        tick: u32,
        track: usize,
        message: MidiMessage,
        done: &mut Vec<Finished>,
        report: &mut Report,
    ) {
        let ch = &mut self.channel;
        let keys = &mut self.keys;
        let upto = self.curves.len();
        let before = ch.detune();
        match message {
            MidiMessage::Controller { controller, value } => {
                let cc = controller.as_int();
                let value = value.as_int();
                if matches!(cc, 10 | 11) {
                    self.controls.push((tick, cc, value));
                }
                match cc {
                    64 | 121 => {
                        keys.pedal = cc == 64 && value >= 64;
                        if !keys.pedal {
                            keys.damp(tick, upto, done, report);
                        }
                        if cc == 121 {
                            ch.touch = [0, 64];
                            ch.depth = super::NEUTRAL_DEPTH;
                            ch.expression = 127;
                            self.controls.push((tick, 11, 127));
                            ch.bend = 0;
                            ch.rpn = [127, 127];
                        }
                    }
                    74 => ch.touch[1] = value,
                    120 | 123..=127 => {
                        let silence = cc == 120;
                        keys.release_all(tick, upto, done, silence);
                        if silence {
                            keys.damp(tick, upto, done, report);
                        }
                    }
                    _ => ch.controller(cc, value),
                }
            }
            MidiMessage::ProgramChange { program } => ch.program = program.as_int(),
            MidiMessage::ChannelAftertouch { vel } => ch.touch[0] = vel.as_int(),
            MidiMessage::PitchBend { bend } => ch.bend = bend.as_int(),
            MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                let key = key.as_int();
                keys.keys.entry(key).or_default().push_back(Start {
                    track,
                    channel: *ch,
                    key,
                    vel: vel.as_int(),
                    tick,
                    input: index,
                    first: upto,
                    member: self.manager.is_some(),
                    released_at: None,
                });
            }
            MidiMessage::NoteOn { key, .. } | MidiMessage::NoteOff { key, .. } => {
                keys.off(key.as_int(), tick, upto, done);
            }
            _ => {}
        }
        // Identical values can bracket the end of a plateau.
        if before != ch.detune() || matches!(message, MidiMessage::PitchBend { .. }) {
            self.snapshot(tick, false)
        }
        match message {
            MidiMessage::ChannelAftertouch { .. } => self.touch(tick, 0),
            MidiMessage::Controller { controller, .. } if controller.as_int() == 74 => {
                self.touch(tick, 1)
            }
            MidiMessage::Controller { controller, .. } if controller.as_int() == 121 => {
                for i in 0..7 {
                    self.touch(tick, i);
                }
            }
            _ => {}
        }
    }
}
#[derive(Default)]
pub(super) struct Input {
    pub ports: [Port; 16],
    pub depth: u8,
    routes: usize,
}
impl Input {
    pub fn configure(
        &mut self,
        master: usize,
        count: usize,
        tick: u32,
        report: &mut Report,
    ) -> Result<()> {
        if !matches!(master, 0 | 15) || count > 15 {
            return Err("Некорректная конфигурация зоны MPE".into());
        }
        // A newly configured zone has precedence over an overlapping one.
        for (c, port) in self.ports.iter_mut().enumerate() {
            let member = c != master && c.abs_diff(master) <= count;
            let was = port.manager == Some(master);
            if member || was || c == master && count > 0 {
                let before = port.channel.detune();
                port.manager = member.then_some(master);
                port.channel.master = 0.;
                port.channel.manager_touch = [0, 64];
                port.channel.range = [if member { 48 } else { 2 }, 0];
                if port.channel.detune() != before {
                    port.snapshot(tick, false)
                }
            }
        }
        let zone = self.ports[master].channel;
        for port in &mut self.ports {
            if port.manager == Some(master) {
                port.channel.master = zone.detune();
                port.channel.manager_touch = zone.touch;
                if port.channel.master != 0. {
                    port.snapshot(tick, true)
                }
            }
        }
        report.mpe_configurations += 1;
        Ok(())
    }
    pub fn route(
        &mut self,
        c: usize,
        tick: u32,
        track: usize,
        message: MidiMessage,
        done: &mut Vec<Finished>,
        report: &mut Report,
    ) -> Result<()> {
        if c == 9 && self.ports[c].manager.is_none() {
            if matches!(message,MidiMessage::NoteOn{vel,..} if vel.as_int()>0) {
                report.skipped_drums += 1;
            }
            return Ok(());
        }
        let rpn = self.ports[c].channel.rpn;
        let ctrl = match message {
            MidiMessage::Controller { controller, value } => {
                Some((controller.as_int(), value.as_int()))
            }
            _ => None,
        };
        // Type 0/1 combines expression and level. In MPE a zone manager's
        // CC11 still controls the entire part. Member CC11 is per-note.
        if self.depth != 0
            && let Some((cc, value)) = ctrl
        {
            let axis = match cc {
                11 if self.depth == 1 || self.depth == 2 && self.ports[c].manager.is_some() => {
                    Some(2)
                }
                80..=83 => Some(3 + usize::from(cc - 80)),
                _ => None,
            };
            if let Some(index) = axis {
                let port = &mut self.ports[c];
                port.channel.depth[index - 2] = value;
                port.touch(tick, index);
                return Ok(());
            }
        }
        if let Some((6, count)) = ctrl
            && rpn == [0, 6]
            && matches!(c, 0 | 15)
        {
            self.spend(16)?;
            return self.configure(c, count as usize, tick, report);
        }
        let before = self.ports[c].channel.detune();
        self.ports[c].receive(c, tick, track, message, done, report);
        let source = self.ports[c].channel;
        let shared = matches!(ctrl, Some((7 | 10 | 11 | 64 | 120 | 121 | 123..=127, _)))
            || matches!(message, MidiMessage::ProgramChange { .. });
        let master_motion =
            before != source.detune() || matches!(message, MidiMessage::PitchBend { .. });
        let pressure = matches!(message, MidiMessage::ChannelAftertouch { .. })
            || matches!(ctrl, Some((121, _)));
        let slide = matches!(ctrl, Some((74 | 121, _)));
        let change_width = matches!(ctrl, Some((6 | 38, _))) && rpn == [0, 0];
        let zone = self.ports[c].manager;
        if matches!(c, 0 | 15) && (shared || master_motion || pressure || slide)
            || zone.is_some() && change_width
        {
            self.spend(
                self.ports
                    .iter()
                    .filter(|p| {
                        p.manager == Some(c)
                            || (zone.is_some() && zone == p.manager && change_width)
                    })
                    .count(),
            )?;
            for (ix, port) in self.ports.iter_mut().enumerate() {
                if ix == c {
                    continue;
                }
                if port.manager == Some(c) {
                    if pressure || slide {
                        port.channel.manager_touch = source.touch;
                        if pressure {
                            port.touch(tick, 0);
                        }
                        if slide {
                            port.touch(tick, 1);
                        }
                    }
                    if shared {
                        port.receive(ix, tick, track, message, done, report)
                    }
                    if master_motion {
                        port.channel.master = source.detune();
                        port.snapshot(tick, true);
                    }
                } else if change_width
                    && zone.is_some()
                    && port.manager == zone
                    && port.channel.range != source.range
                {
                    let detune = port.channel.detune();
                    port.channel.range = source.range;
                    if detune != port.channel.detune() {
                        port.snapshot(tick, false)
                    }
                }
            }
        }
        Ok(())
    }
    fn spend(&mut self, n: usize) -> Result<()> {
        self.routes += n;
        if self.routes > 2_000_000 {
            Err("Слишком много зональных событий MPE".into())
        } else {
            Ok(())
        }
    }
}
