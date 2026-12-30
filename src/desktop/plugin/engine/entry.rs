//! Capture physical gestures independently of synth voice stealing. Only the
//! control thread groups notes, allocates memory or touches the document.
use rtrb::{Consumer, Producer, RingBuffer};
use serde::Serialize;
use std::sync::{
    Arc,
    atomic::{
        AtomicU32, AtomicU64,
        Ordering::{AcqRel, Acquire, Release},
    },
};

const CAPACITY: usize = 512;
const MAX_KEYS: usize = 128;

#[derive(Clone, Copy)]
enum Change {
    Down(i32, i32, u8),
    Up(i32),
    Clear,
}
#[derive(Default)]
struct Channel {
    // Load the view epoch and its monitor track in one audio-thread read.
    active: AtomicU64,
    overflow: AtomicU32,
}
pub(super) struct Sender {
    channel: Arc<Channel>,
    events: Producer<(u32, Change)>,
    epoch: u32,
    track: u8,
}
pub(crate) struct Receiver {
    channel: Arc<Channel>,
    events: Consumer<(u32, Change)>,
    epoch: u32,
    target: u32,
    track: u8,
    held: Vec<(i32, i32)>,
    chord: Vec<(i32, u8)>,
}
#[derive(Serialize, Default)]
pub(crate) struct Batch {
    target: u32,
    chords: Vec<Vec<(i32, u8)>>,
    lost: bool,
}

pub(super) fn pair() -> (Sender, Receiver) {
    let channel = Arc::new(Channel::default());
    let (events, input) = RingBuffer::new(CAPACITY);
    let send = Sender {
        channel: channel.clone(),
        events,
        epoch: 0,
        track: 0,
    };
    let read = Receiver {
        channel,
        events: input,
        epoch: 0,
        target: 0,
        track: 0,
        held: Vec::new(),
        chord: Vec::new(),
    };
    (send, read)
}

impl Sender {
    pub fn enable(&mut self, allow: bool) {
        if allow {
            let active = self.channel.active.load(Acquire);
            self.epoch = active as u32;
            self.track = (active >> 32) as u8;
        } else {
            self.cancel();
        }
    }
    pub fn cancel(&mut self) {
        self.send(Change::Clear);
        self.epoch = 0;
        self.track = 0;
    }
    pub fn track(&self) -> u8 {
        self.track
    }
    pub fn down(&mut self, id: i32, step: i32, velocity: u8) {
        self.send(Change::Down(id, step, velocity));
    }
    pub fn up(&mut self, id: i32) {
        self.send(Change::Up(id));
    }
    fn send(&mut self, change: Change) {
        if self.epoch != 0 && self.events.push((self.epoch, change)).is_err() {
            self.channel.overflow.store(self.epoch, Release);
            self.epoch = 0;
        }
    }
}

impl Receiver {
    fn clear(&mut self) {
        self.held.clear();
        self.chord.clear();
    }
    /// A target identifies one open editor, track and step-entry session.
    /// Each activation gets a fresh epoch even after a view is recreated.
    pub fn listen(&mut self, target: u32) {
        self.listen_on(target, 0);
    }
    pub fn listen_on(&mut self, target: u32, track: u8) {
        if target == self.target && track == self.track {
            return;
        }
        self.target = target;
        self.track = track;
        self.channel.active.store(0, Release);
        for _ in 0..self.events.slots() {
            let _ = self.events.pop();
        }
        self.clear();
        self.epoch = self.epoch.wrapping_add(1).max(1);
        if target != 0 {
            let active = (u64::from(track) << 32) | u64::from(self.epoch);
            self.channel.active.store(active, Release);
        }
    }
    pub fn held_steps(&self) -> impl Iterator<Item = i32> + '_ {
        self.held.iter().map(|&(_, step)| step)
    }
    fn release(&mut self, id: i32, batch: &mut Batch) {
        if let Some(i) = self.held.iter().position(|&(k, _)| k == id) {
            self.held.swap_remove(i);
            if self.held.is_empty() {
                batch.chords.push(std::mem::take(&mut self.chord));
            }
        }
    }
    pub fn drain(&mut self) -> Option<Batch> {
        if self.target == 0 {
            return None;
        }
        let mut batch = Batch {
            target: self.target,
            ..Batch::default()
        };
        for _ in 0..self.events.slots() {
            let Ok((epoch, event)) = self.events.pop() else {
                break;
            };
            if epoch != self.epoch {
                continue;
            }
            match event {
                Change::Clear => self.clear(),
                Change::Up(id) => self.release(id, &mut batch),
                Change::Down(id, step, velocity) => {
                    self.release(id, &mut batch);
                    if self.held.len() >= MAX_KEYS || self.chord.len() >= MAX_KEYS {
                        batch.lost = true;
                        break;
                    }
                    self.held.push((id, step));
                    // Several physical keys can play the same scale degree.
                    if let Some((_, vel)) = self.chord.iter_mut().find(|(s, _)| *s == step) {
                        *vel = (*vel).max(velocity);
                    } else {
                        self.chord.push((step, velocity));
                    }
                }
            }
        }
        // If a note-off was dropped, discard the entire affected batch. A
        // new epoch also rejects any older packets still being written.
        if self.channel.overflow.swap(0, AcqRel) == self.epoch || batch.lost {
            let track = self.track;
            self.listen(0);
            self.listen_on(batch.target, track);
            batch.chords.clear();
            batch.lost = true;
        }
        (batch.lost || !batch.chords.is_empty()).then_some(batch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouped_until_release_across_polls_with_several_chords_in_one_block() {
        let (mut send, mut read) = pair();
        read.listen(1);
        send.enable(true);
        send.down(-5, 0, 20);
        send.down(11, 0, 95);
        send.up(-5);
        assert!(read.drain().is_none());
        send.down(12, 7, 78);
        send.up(11);
        assert!(read.drain().is_none());
        send.up(12);
        send.down(12, 10, 78);
        send.up(12);
        send.down(15, 14, 100);
        send.up(15);
        let got = read.drain().unwrap();
        assert_eq!(got.target, 1);
        assert_eq!(
            got.chords,
            [vec![(0, 95), (7, 78)], vec![(10, 78)], vec![(14, 100)]]
        );
        assert!(!got.lost);
        assert!(read.drain().is_none());
    }

    #[test]
    fn views_and_transport_cannot_share_partly_played_chords() {
        let (mut send, mut read) = pair();
        read.listen(8);
        send.enable(true);
        send.down(15, 9, 101);
        assert!(read.drain().is_none());
        read.listen(0);
        read.listen(8);
        send.up(15);
        send.down(15, 11, 92);
        send.up(15);
        send.enable(true);
        send.down(4, 27, 84);
        send.enable(false);
        send.up(4);
        send.enable(true);
        send.up(4);
        assert!(read.drain().is_none());
        send.down(-1, 5, 111);
        send.up(-1);
        assert_eq!(read.drain().unwrap().chords, [vec![(5, 111)]]);
    }

    #[test]
    fn an_overflow_is_reported_once_and_next_input_starts_fresh() {
        let (mut send, mut read) = pair();
        read.listen(1);
        for flood in [true, false] {
            send.enable(true);
            if flood {
                for _ in 0..=CAPACITY / 2 {
                    send.down(1, 0, 88);
                    send.up(1);
                }
            } else {
                for id in 0..=MAX_KEYS as i32 {
                    send.down(id, 0, 90);
                }
            }
            let batch = read.drain().unwrap();
            assert!(batch.lost);
            assert!(batch.chords.is_empty());
            assert!(read.drain().is_none());
            send.enable(true);
            send.down(1, 3, 111);
            send.up(1);
            assert_eq!(read.drain().unwrap().chords, [vec![(3, 111)]]);
        }
    }
}
