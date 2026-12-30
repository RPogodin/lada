//! An AU/VST3 instrument generally returns just one stereo signal. For
//! lanes assigned to that return, follow a solo line exactly or average
//! active channels. Other lanes travel as independent controller events.
use crate::modulation::{Axis, dsp};

#[derive(Clone, Copy)]
struct Change {
    frame: u32,
    channel: usize,
    lane: usize,
    value: u8,
}

const ON: usize = 8;
const OFF: usize = 9;
const CAPACITY: usize = 16384;
const DEFAULTS: [u8; 8] = [0, 64, 127, 64, 64, 0, 0, 64];

pub(super) struct Return {
    events: Vec<Change>,
    controls: [[u8; 8]; 16],
    sounding: [u8; 16],
    active: u32,
    mask: u32,
    smoother: dsp::Smoother,
    processor: dsp::Processor,
}

impl Return {
    pub fn new() -> Self {
        Self {
            events: Vec::with_capacity(CAPACITY),
            controls: [DEFAULTS; 16],
            sounding: [0; 16],
            active: 0,
            mask: 0,
            smoother: Default::default(),
            processor: Default::default(),
        }
    }

    pub fn start(&mut self, mask: u32, reset: bool) {
        if self.mask != mask || reset || self.events.len() == CAPACITY {
            self.mask = mask;
            self.sounding = [0; 16];
            self.controls = [DEFAULTS; 16];
            self.active = 0;
            self.processor = Default::default();
            self.smoother = Default::default();
        }
        self.events.clear();
    }

    /// Called in event order, even for an attack and expression on one sample.
    /// Return true only if this control is being processed locally.
    pub fn capture(&mut self, frame: u32, status: u8, key: u8, value: u8) -> bool {
        if self.mask == 0 {
            return false;
        }
        let lane = match status & 0xf0 {
            0x90 => ON,
            0x80 => OFF,
            0xb0 if key == 11 => Axis::Level as usize,
            0xb0 if (80..=84).contains(&key) => 3 + (key - 80) as usize,
            _ => return false,
        };
        if lane < ON && self.mask & (1 << (lane - 2)) == 0 {
            return false;
        }
        if self.events.len() < CAPACITY {
            self.events.push(Change {
                frame,
                channel: (status & 15) as usize,
                lane,
                value,
            });
        }
        lane < ON
    }

    fn update(&mut self, e: Change) {
        let key = e.channel;
        match e.lane {
            ON => {
                self.active |= 1 << key;
                self.sounding[key] = self.sounding[key].saturating_add(1);
            }
            OFF => {
                self.sounding[key] = self.sounding[key].saturating_sub(1);
                if self.sounding[key] == 0 {
                    self.active &= !(1 << key);
                }
            }
            _ => self.controls[key][e.lane] = e.value,
        }
    }

    fn target(&self) -> dsp::Values {
        let mut raw = [0.; 8];
        let mut bits = self.active;
        while bits != 0 {
            let channel = bits.trailing_zeros() as usize;
            for (dest, v) in raw.iter_mut().zip(self.controls[channel]) {
                *dest += v as f64;
            }
            bits &= bits - 1;
        }
        dsp::from_controls(raw.map(|v| v / self.active.count_ones() as f64))
    }

    pub fn render(&mut self, l: &mut [f32], r: &mut [f32], rate: f64) {
        if self.mask == 0 {
            return;
        }
        let mut cursor = 0;
        let scale = 48000. / rate as f32;
        for (frame, (l, r)) in l.iter_mut().zip(r).enumerate() {
            let first = cursor;
            let silent = self.active == 0;
            while let Some(&e) = self.events.get(cursor) {
                if e.frame as usize > frame {
                    break;
                }
                self.update(e);
                cursor += 1;
            }
            // Keep the last value through release. In particular a voice
            // fading into silence must not rebound on a CC11 reset.
            if first != cursor && self.active != 0 {
                self.smoother.set(
                    self.target(),
                    if silent {
                        0
                    } else {
                        (0.001 * rate).round() as u32
                    },
                );
            }
            let values = self.smoother.frame();
            if values != dsp::UNITY {
                let [mid, side] =
                    self.processor
                        .run([(*l + *r) * 0.5, (*l - *r) * 0.5], values, scale);
                *l = mid + side;
                *r = mid - side;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn output_is_sample_aligned_routes_once_and_keeps_quiet_releases() {
        let mut ret = Return::new();
        ret.start(1, false);
        assert!(!ret.capture(0, 0xb0, 80, 127));
        assert!(!ret.capture(0, 0xd1, 80, 0));
        assert!(!ret.capture(8, 0x90, 69, 105));
        assert!(ret.capture(8, 0xb0, 11, 0));
        assert!(!ret.capture(50, 0x80, 69, 0));
        assert!(ret.capture(50, 0xb0, 11, 127));
        let mut l = [0.35; 128];
        let mut r = [0.24; 128];
        ret.render(&mut l, &mut r, 48000.);
        assert_eq!(&l[..8], &[0.35; 8]);
        assert_eq!(&r[8..], &[0.; 120]);
        ret.start(1, false);
        ret.capture(0, 0x92, 69, 105);
        ret.capture(0, 0xb2, 11, 10);
        ret.capture(0, 0x93, 69, 105);
        ret.capture(0, 0xb3, 11, 117);
        let mut l = [1.; 128];
        let mut r = [0.5; 128];
        ret.render(&mut l, &mut r, 48000.);
        assert_eq!(l, [0.5; 128]);
        assert_eq!(r, [0.25; 128]);
    }
}
