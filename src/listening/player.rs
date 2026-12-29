//! Synchronized A/B player. Both streams are pre-rendered. The audio thread
//! does no I/O, allocation, deallocation, locking or randomization.
use super::{FRAMES_PER_MS, State};
use std::sync::{
    Arc,
    atomic::Ordering::{Acquire, Release},
};

const SEEK_FADE: u32 = 5 * FRAMES_PER_MS;
const CHANGE: u32 = 16 * FRAMES_PER_MS;

pub(crate) struct Deck {
    state: Arc<State>,
    pair: [Vec<[f32; 2]>; 2],
    match_gain: [f32; 2],
    length: u32,
    at: u32,
    next: Option<u32>,
    fade: u32,
    balance: [f32; 2],
    target: [f32; 2],
    left: u32,
    playing: bool,
    repeat: bool,
    closing: bool,
}
impl Deck {
    pub(super) fn new(state: Arc<State>, pair: [Vec<[f32; 2]>; 2], match_gain: [f32; 2]) -> Self {
        let length = pair[0].len() as u32;
        debug_assert!(length > 0 && pair[1].len() == length as usize);
        Self {
            state,
            pair,
            match_gain,
            length,
            at: 0,
            next: None,
            fade: 0,
            balance: [1., 0.],
            target: [1., 0.],
            left: 0,
            playing: false,
            repeat: false,
            closing: false,
        }
    }
    pub(crate) fn begin(&mut self) {
        self.closing = self.state.cancelled.load(Acquire);
        self.playing = !self.closing && self.state.playing.load(Acquire);
        self.repeat = self.state.repeat.load(Acquire);
        let seek = self.state.seek.swap(u32::MAX, Acquire);
        if seek != u32::MAX {
            self.next = Some(seek.min(self.length - 1));
        }
        let side = usize::from(self.state.b.load(Acquire));
        let mut target = [0., 0.];
        target[side] = if self.state.matched.load(Acquire) {
            self.match_gain[side]
        } else {
            1.
        };
        if target != self.target {
            self.target = target;
            self.left = CHANGE;
        }
        if self.fade == 0 {
            self.balance = self.target;
            self.left = 0;
        }
        if self.at == self.length && self.playing {
            self.at = 0;
        }
    }
    #[inline]
    pub(crate) fn frame(&mut self) -> [f32; 2] {
        if self.fade == 0
            && let Some(next) = self.next.take()
        {
            self.at = next;
        }
        if self.playing && self.next.is_none() {
            self.fade = (self.fade + 1).min(SEEK_FADE);
        } else {
            self.fade = self.fade.saturating_sub(1);
            if self.fade == 0 {
                return [0.; 2];
            }
        }
        if self.left > 0 {
            for i in 0..2 {
                self.balance[i] += (self.target[i] - self.balance[i]) / self.left as f32;
            }
            self.left -= 1;
        }
        let a = self.pair[0][self.at as usize];
        let b = self.pair[1][self.at as usize];
        let scale = self.fade as f32 / SEEK_FADE as f32;
        let output =
            std::array::from_fn(|c| (a[c] * self.balance[0] + b[c] * self.balance[1]) * scale);
        self.at += 1;
        if self.at == self.length {
            self.fade = 0;
            if self.repeat || self.next.is_some() {
                self.at = 0;
            } else {
                self.playing = false;
                self.state.playing.store(false, Release);
            }
        }
        output
    }
    /// True hands ownership back to the control thread for destruction.
    pub(crate) fn end(&self) -> bool {
        self.state.at.store(self.at, Release);
        self.closing && self.fade == 0
    }
}
