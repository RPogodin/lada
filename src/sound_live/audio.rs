//! Stereo PCM16 points on opposite sides of the return bus. Capture has
//! absolutely no return signal in it. The audio callback never waits for a
//! reader, and overflow discards complete packets with visible sequence gaps.
use super::{BLOCK, BYTES, State};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::{
    Arc,
    atomic::Ordering::{Acquire, Relaxed, Release},
};

pub(super) type Pcm = [u8; BYTES];
const CAPTURE: usize = 128;
pub(super) const RETURN: usize = 64;
const RAMP: usize = 96;
pub(super) struct Packet {
    pub index: u32,
    pub frame: u32,
    pub tick: u32,
    pub data: Pcm,
}

pub(super) struct Pipe {
    pub collect: Consumer<Packet>,
    pub send: Producer<Pcm>,
}

pub(crate) struct Audio {
    state: Arc<State>,
    save: Producer<super::recording::Chunk>,
    save_tag: u32,
    stamp: (u32, u32),
    record: Producer<Packet>,
    monitor: Consumer<Pcm>,
    in_block: Option<Pcm>,
    out_block: Pcm,
    index: u32,
    offset: usize,
    start: bool,
    end: bool,
    level: f32,
    target: f32,
    peak: [f32; 2],
    connected: bool,
}
pub(super) fn pair(state: &Arc<State>) -> (Box<Audio>, Pipe, Consumer<super::recording::Chunk>) {
    let (record, collect) = RingBuffer::new(CAPTURE);
    let (send, monitor) = RingBuffer::new(RETURN);
    // Reserve room on the desktop thread for a whole optional return take.
    // The callback only pushes to this ring while explicitly armed.
    let (save, read) = RingBuffer::new(super::recording::LIMIT as usize + 1);
    (
        Box::new(Audio {
            state: state.clone(),
            save,
            save_tag: 0,
            stamp: (u32::MAX, u32::MAX),
            record,
            monitor,
            in_block: None,
            out_block: [0; BYTES],
            index: 0,
            offset: 0,
            start: false,
            end: false,
            level: 0.,
            target: 0.,
            peak: [0.; 2],
            connected: false,
        }),
        Pipe { collect, send },
        read,
    )
}
impl Audio {
    #[inline]
    pub(crate) fn needs_stamp(&self) -> bool {
        self.connected && self.offset == 0
    }
    pub(crate) fn position(&mut self, location: Option<(u32, u32)>) {
        self.stamp = location.unwrap_or((u32::MAX, u32::MAX));
        self.save_tag = self.state.record_tag.load(Acquire);
    }
    #[inline]
    pub(crate) fn begin(&mut self) {
        self.connected = self.state.ready.load(Acquire) && !self.state.closed.load(Acquire);
        self.target = (self.state.percent.load(Relaxed).min(100) as f32) * 0.005;
    }
    #[inline]
    pub(crate) fn mix(&mut self, frame: &mut [f32; 2]) {
        if !self.connected {
            return;
        }
        if self.offset == 0 {
            let was_active = self.in_block.is_some();
            let last = was_active && !self.end;
            self.in_block = self.monitor.pop().ok();
            self.start = !last;
            self.end = self.in_block.is_some() && self.monitor.is_empty();
            if was_active && self.in_block.is_none() {
                self.state.gaps.fetch_add(1, Relaxed);
            }
            if self.start && self.in_block.is_some() && self.state.returns.load(Relaxed) > 0 {
                self.state.resumes.fetch_add(1, Relaxed);
            }
        }
        let base = self.offset * 4;
        for (c, &value) in frame.iter().enumerate() {
            let at = base + 2 * c;
            let sample = value.clamp(-0.99, 0.99);
            self.out_block[at..at + 2].copy_from_slice(&crate::wav::pcm16(sample));
            self.peak[0] = self.peak[0].max(sample.abs());
        }
        // User level 100% is half scale. Smooth edges of a gap so a missed
        // packet cannot leave a sustained DC step on the playback device.
        self.level += (self.target - self.level).clamp(-0.002, 0.002);
        if let Some(data) = &self.in_block {
            if self.offset == BLOCK - RAMP && !self.monitor.is_empty() {
                self.end = false;
            }
            let edge = if self.start && self.offset < RAMP {
                self.offset
            } else if self.end && self.offset >= BLOCK - RAMP {
                BLOCK - 1 - self.offset
            } else {
                RAMP
            };
            let gain = self.level * edge as f32 / (RAMP as f32 * 32768.);
            for (c, value) in frame.iter_mut().enumerate() {
                let at = base + 2 * c;
                let ret = i16::from_le_bytes([data[at], data[at + 1]]) as f32 * gain;
                *value += ret;
                self.peak[1] = self.peak[1].max(ret.abs());
            }
        }
        self.offset += 1;
        if self.offset == BLOCK {
            let packet = Packet {
                index: self.index,
                frame: self.stamp.0,
                tick: self.stamp.1,
                data: self.out_block,
            };
            if self.record.push(packet).is_err() {
                self.state.dropped.fetch_add(1, Relaxed);
            }
            if let Some(data) = &self.in_block {
                if self.save_tag != 0
                    && self.save_tag == self.state.record_tag.load(Acquire)
                    && self.index < self.state.record_until.load(Relaxed)
                {
                    // Copy the raw client signal before user volume, smoothing
                    // and mixing. Never put this data on the outbound stream.
                    let _ = self.save.push(super::recording::Chunk {
                        tag: self.save_tag,
                        index: self.index,
                        tick: self.stamp.1,
                        data: *data,
                    });
                }
                self.state.returns.fetch_add(1, Relaxed);
            }
            self.index = self.index.wrapping_add(1);
            self.state.blocks.store(self.index, Release);
            self.offset = 0;
        }
    }
    pub(crate) fn end(&mut self) -> bool {
        for (cell, peak) in self.state.peaks.iter().zip(std::mem::take(&mut self.peak)) {
            cell.fetch_max(peak.to_bits(), Relaxed);
        }
        self.state.closed.load(Acquire)
    }
}
