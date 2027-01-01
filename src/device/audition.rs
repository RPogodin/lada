//! Render with a private instance of the same VST3 processor. The editor
//! and the host never receive audition notes or transport changes.
use super::{
    Program,
    audio::{Event, pair},
    link::Snapshot,
};
use crate::{Result, bank::RATE, meter::Meter, rift, wav};
use serde_json::{Value, json};

pub(crate) fn key(p: &Program) -> u8 {
    let Some(patch) = p.rift else {
        return (69 - p.transpose + p.grid().nearest(-900.)).clamp(0, 127) as u8;
    };
    let suggested = rift::catalog()
        .into_iter()
        .find(|scene| scene.name == p.name || scene.patch == patch)
        .map_or(
            if matches!(
                patch.family,
                rift::Family::Bass | rift::Family::Flux | rift::Family::Arc
            ) {
                36
            } else {
                60
            },
            |s| s.key,
        );
    (69 - p.transpose + p.grid().nearest((f64::from(suggested) - 69.) * 100.)).clamp(0, 127) as u8
}

pub(crate) struct Keys {
    pub keys: Vec<u8>,
    pub velocity: u8,
    pub ms: u32,
    pub chord: bool,
    pub pattern: Option<super::pattern::Pattern>,
}
impl Keys {
    pub fn render(
        &self,
        s: &Snapshot,
        wav_out: &mut Vec<u8>,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Value> {
        let p = &s.program;
        let kind = p.check()?;
        if !(1..=8).contains(&self.keys.len())
            || self.keys.iter().any(|k| *k > 127)
            || !(1..=127).contains(&self.velocity)
            || !(30..=6000).contains(&self.ms)
            || !self.chord && self.ms * self.keys.len() as u32 > 6000
        {
            return Err("Use 1–8 MIDI keys in 0..127, velocity 1..127 and 30..6000 ms per key. Maximum six seconds before release.".into());
        }
        let pitch = |step| p.reference_hz * (p.grid().cents(step) / 1200.).exp2();
        let mut hz: Vec<_> = self
            .keys
            .iter()
            .map(|&k| pitch(i32::from(k) - 69 + p.transpose))
            .collect();
        if hz.iter().any(|v| !(8.0..=21000.).contains(v)) {
            return Err("Select keys in the audible range for this tuning and register.".into());
        }
        let (mut control, mut audio) = pair(kind);
        control.load(p.clone())?;
        let mut meter = Meter::default();
        let duration = self.ms * RATE / 1000;
        let mut events = Vec::<Event>::new();
        let mut end = 0;
        if let Some(song) = self.pattern {
            let root = i32::from(self.keys[0]) - 69 + p.transpose;
            let clip = song.clip(p.grid(), root, p.transpose, s.bpm, f64::from(RATE));
            // Use the editor's exact audio-clock scheduler and voice seeds.
            end = clip.events().last().ok_or("Empty example.")?.offset;
            control.pattern(Some(song), self.keys[0])?;
            hz = song
                .hits(p.grid(), root, s.bpm.into())
                .map(|hit| pitch(hit.step))
                .collect();
        } else {
            for (i, key) in self.keys.iter().copied().enumerate() {
                let start = if self.chord { 0 } else { duration * i as u32 };
                let on = Event {
                    offset: start,
                    kind: 1,
                    key: u32::from(key),
                    id: i as i32,
                    value: f64::from(self.velocity) / 127.,
                    ..Default::default()
                };
                end = start + duration;
                events.push(on);
                events.push(Event {
                    kind: 2,
                    offset: end,
                    ..on
                });
            }
            events.sort_by_key(|e| e.offset);
        }
        // Keep the tail audible in a comparison and taper the last 30 ms.
        let frames = end + RATE * 5 / 2;
        let mut l = [0.; 512];
        let mut r = [0.; 512];
        let mut at = 0;
        let mut next = 0;
        while at < frames {
            if cancelled() {
                return Err("Cancelled".into());
            }
            let n = (frames - at).min(512);
            let start = next;
            while next < events.len() && events[next].offset < at + n {
                events[next].offset -= at;
                next += 1;
            }
            audio.process(
                RATE.into(),
                s.bpm.into(),
                at == 0,
                &events[start..next],
                &mut l[..n as usize],
                &mut r[..n as usize],
            );
            for i in 0..n as usize {
                let gain = ((frames - at - i as u32 - 1) as f32 / (0.03 * RATE as f32)).min(1.);
                let sample = [l[i] * gain, r[i] * gain];
                meter.push(sample);
                for v in sample {
                    wav_out.extend_from_slice(&wav::pcm16(v));
                }
            }
            at += n;
        }
        Ok(
            json!({"name":p.name,"bpm":s.bpm,"hz":hz,"frames":frames,"levels":meter.finish(0),
            "output":p.output,"bypass":p.bypass}),
        )
    }
}
