//! Use the SMF exporter as the single MPE encoder, then map absolute musical
//! ticks through the exact same 48 kHz clock and rounding rule as Render.
use crate::{
    Result,
    bank::RATE,
    export,
    music::{PPQ, Project},
    synth::Region,
};

pub(super) struct Group {
    pub frame: u64,
    pub start: usize,
}
pub(super) struct Plan {
    groups: Vec<Group>,
    words: Vec<u32>,
    pub frames: u64,
    pub notes: usize,
    // RPN 6 and RPN 0 configure the zone once per performance. Reconfiguring
    // a receiver on each short repeat may silence its release envelopes.
    skip_setup: usize,
    repeat: bool,
    group: usize,
    start: u64,
    frame: u64,
}
impl Plan {
    pub fn new(p: &Project, region: Region) -> Result<Self> {
        let end = region.to.unwrap_or(p.length());
        if region.looping && end.saturating_sub(region.from) < PPQ / 16 {
            return Err("Для повтора выберите хотя бы 1/64".into());
        }
        let stream = export::mpe_words(p, region)?;
        let clock = p.clock();
        let frame = |tick: u32| (clock.seconds_at(tick as f64) * RATE as f64).round() as u64;
        let origin = frame(region.from);
        let frames = frame(end) - origin;
        let mut words = Vec::with_capacity(stream.len());
        let mut groups = Vec::<Group>::new();
        let mut notes = 0;
        for (dt, word) in stream {
            let time = frame(region.from + dt) - origin;
            if groups.last().is_none_or(|g| g.frame != time) {
                groups.push(Group {
                    frame: time,
                    start: words.len(),
                });
            }
            if (word >> 20) & 15 == 9 && word & 127 != 0 {
                notes += 1;
            }
            words.push(word);
        }
        if notes == 0 {
            return Err("В этом фрагменте выбранной партии нет нот".into());
        }
        let skip_setup = words
            .iter()
            .take_while(|&&word| {
                let [_, status, key, _] = word.to_be_bytes();
                status >> 4 == 11 && matches!(key, 101 | 100 | 6 | 38)
            })
            .count();
        Ok(Self {
            groups,
            words,
            frames,
            notes,
            skip_setup,
            repeat: region.looping,
            group: 0,
            start: 0,
            frame: 0,
        })
    }
    pub fn messages(&self) -> usize {
        self.words.len()
    }
    pub fn loops(&self) -> u64 {
        self.start / self.frames
    }
    /// Process one real audio buffer. The tick at the end of one iteration
    /// occurs before the first tick of the next, even at a buffer boundary.
    pub fn advance(
        &mut self,
        count: u64,
        mut send: impl FnMut(u64, &[u32]) -> Result<()>,
    ) -> Result<bool> {
        let until = self.frame + count;
        loop {
            let Some(group) = self.groups.get(self.group) else {
                if !self.repeat {
                    return Ok(false);
                }
                self.start += self.frames;
                self.group = 0;
                continue;
            };
            let at = self.start + group.frame;
            if at >= until {
                break;
            }
            let end = self
                .groups
                .get(self.group + 1)
                .map_or(self.words.len(), |g| g.start);
            let first = if self.start > 0 && self.group == 0 {
                self.skip_setup
            } else {
                group.start
            };
            if first < end {
                send(at - self.frame, &self.words[first..end])?;
            }
            self.group += 1;
        }
        self.frame = until;
        Ok(true)
    }
}
