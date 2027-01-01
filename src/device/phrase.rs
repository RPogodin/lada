//! Small, in-memory performance summary for Fit. The single audio writer
//! publishes a whole observation in one atomic store at note-off, even
//! without an editor attached. There are no files, audio recordings or
//! project notes. Only aggregate values reach the UI.
use crate::rift::Played;
#[cfg(any(test, feature = "plugin"))]
use crate::{Result, rift::Profile};
#[cfg(any(test, feature = "plugin"))]
use std::sync::atomic::Ordering::Acquire;
use std::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Relaxed, Release},
};

const N: usize = 32;
#[derive(Default)]
pub(super) struct Phrase {
    head: AtomicU32,
    data: [AtomicU64; N],
}

impl Phrase {
    pub fn record(&self, s: Played) {
        // Millisecond start time, 14-bit duration, pitch in decacents,
        // velocity. Limit history to the most recent complete phrase.
        let at = (s.start * 1000.).round() as u64;
        let span = (s.duration * 1000.).round().clamp(1., 16383.) as u64;
        let pitch = (690. + 120. * (s.hz / 440.).log2())
            .round()
            .clamp(0., 2047.) as u64;
        let value = at << 32 | span << 18 | pitch << 7 | u64::from(s.velocity.min(127));
        let index = self.head.load(Relaxed);
        self.data[index as usize % N].store(value, Release);
        self.head.store(index.wrapping_add(1), Release);
    }
    #[cfg(any(test, feature = "plugin"))]
    pub fn count(&self) -> usize {
        (self.head.load(Acquire) as usize).min(N)
    }
    #[cfg(any(test, feature = "plugin"))]
    pub fn profile(&self) -> Result<Profile> {
        let mut notes = Vec::with_capacity(N);
        for slot in &self.data[..self.count()] {
            let x = slot.load(Acquire);
            if x == 0 {
                continue;
            }
            let pitch = ((x >> 7) & 2047) as f32;
            notes.push(Played {
                start: (x >> 32) as f64 / 1000.,
                duration: ((x >> 18) & 16383) as f32 / 1000.,
                hz: 440. * ((pitch - 690.) / 120.).exp2(),
                velocity: (x & 127) as u8,
            });
        }
        let end = notes
            .iter()
            .map(|n| n.start + f64::from(n.duration))
            .fold(0., f64::max);
        notes.retain(|n| end - n.start - f64::from(n.duration) < 12.);
        Profile::measure(notes)
    }
}
