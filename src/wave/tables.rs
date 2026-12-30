use super::Table;
use std::{
    f32::consts::{PI, TAU},
    sync::{Arc, OnceLock},
};

const N: usize = 2048;
const BANDS: usize = 10;
const MASK: usize = N - 1;
type Spectra = Vec<Box<[f32]>>;
static FACTORY: [OnceLock<Arc<Spectra>>; 15] = [const { OnceLock::new() }; 15];

// The first harmonic keeps the same polarity across the entire bank so
// sweeping a table never loses the anchor pitch. All spectra are original.
fn partial(shape: u8, n: usize, custom: &[f32; 16]) -> f32 {
    let k = n as f32;
    let odd = if n % 2 == 1 { 1. } else { 0. };
    let peak = |x: f32, w: f32| (-0.5 * ((k - x) / w).powi(2)).exp();
    match shape {
        0 => {
            if n == 1 {
                1.
            } else {
                0.
            }
        }
        1 => odd * if n % 4 == 1 { 1. } else { -1. } / (k * k),
        2 => 1. / k,
        3 => odd / k,
        4 => (k * PI * 0.23).sin() / k,
        5 => (0.34 + 0.66 * odd) * (0.72 + peak(5., 1.5) + 0.4 * peak(12., 2.)) / k.powf(1.13),
        6 => (0.55 + 0.65 * (k * 1.17).sin().abs()) * k.powf(-1.48),
        7 => match n {
            1 => 1.,
            2 => 0.09,
            3 => 0.26,
            5 => 0.34,
            8 => 0.19,
            13 => 0.085,
            21 => 0.035,
            _ => 0.,
        },
        8 => match n {
            1 => 1.,
            2 => 0.72,
            3 => 0.54,
            4 => 0.42,
            6 => 0.21,
            8 => 0.14,
            12 => 0.08,
            _ => 0.,
        },
        9 => (0.74 + 1.5 * peak(4., 2.) + 2.5 * peak(10., 3.)) / k,
        10 => {
            (0.87 * peak(1., 0.6)
                + 0.81 * peak(3.2, 0.65)
                + 0.34 * peak(6.7, 1.3)
                + 0.17 * peak(12.4, 1.9))
                / k.sqrt()
        }
        11 => match n {
            1 => 1.,
            2 => 0.3,
            4 => 0.22,
            7 => 0.43,
            11 => 0.2,
            16 => 0.16,
            25 => 0.07,
            _ => 0.,
        },
        12 => odd * (0.6 + 1.4 * peak(3., 1.2)) / k.powf(1.26),
        13 => (k * PI * 0.71).sin() * (0.82 + 0.86 * peak(6., 1.9)) / k.powf(1.1),
        14 => (0.91 + 0.53 * (3.25 * k).cos()) / k.powf(0.94),
        _ => custom.get(n - 1).copied().unwrap_or(0.) * 0.01,
    }
}
fn spectrum(id: u8, draw: &[f32; 16]) -> Arc<Spectra> {
    let build = || {
        let sine: Vec<f32> = (0..N).map(|i| (TAU * i as f32 / N as f32).sin()).collect();
        let mut acc = vec![0f32; N];
        let mut banks = Vec::with_capacity(BANDS);
        for n in 1..=1usize << (BANDS - 1) {
            let gain = partial(id, n, draw);
            if gain.abs() > 1e-6 {
                for (i, s) in acc.iter_mut().enumerate() {
                    *s += sine[(i * n) & MASK] * gain
                }
            }
            if n.is_power_of_two() {
                let energy = (acc.iter().map(|x| x * x).sum::<f32>() / N as f32).sqrt();
                let peak = acc.iter().map(|x| x.abs()).fold(0., f32::max);
                let scale = (0.51 / energy.max(0.28)).min(1.59 / peak.max(0.1));
                banks.push(acc.iter().map(|x| x * scale).collect::<Box<[f32]>>());
            }
        }
        Arc::new(banks)
    };
    if id == 15 {
        build()
    } else {
        FACTORY[id as usize].get_or_init(build).clone()
    }
}
type Frames = Arc<[Arc<Spectra>]>;
thread_local! {
    // Slider drags send fresh patch snapshots for the plots. Reuse up to two
    // prepared tables on this control thread. The audio path only reads.
    static RECENT:std::cell::RefCell<Vec<(Table,Frames)>>=const{std::cell::RefCell::new(Vec::new())};
}
fn imported(table: &Table) -> Frames {
    RECENT.with_borrow_mut(|cache| {
        if let Some((_, data)) = cache.iter().find(|(t, _)| t == table) {
            return data.clone();
        }
        let sine: Vec<f32> = (0..N).map(|i| (TAU * i as f32 / N as f32).sin()).collect();
        let mut frames = Vec::with_capacity(table.frames());
        let mut energy = 0f32;
        let mut peak = 0f32;
        for frame in table.0.iter() {
            let mut acc = vec![0f32; N];
            let mut parts: Spectra = Vec::with_capacity(BANDS);
            for (k, &[sin, cos]) in frame.iter().enumerate() {
                let n = k + 1;
                if sin != 0 || cos != 0 {
                    let s = sin as f32 / 32768.;
                    let c = cos as f32 / 32768.;
                    for (i, x) in acc.iter_mut().enumerate() {
                        *x += s * sine[(n * i) & MASK] + c * sine[(n * i + N / 4) & MASK];
                    }
                }
                if n.is_power_of_two() {
                    peak = peak.max(acc.iter().map(|x| x.abs()).fold(0., f32::max));
                    parts.push(acc.to_vec().into_boxed_slice());
                }
            }
            energy = energy.max((acc.iter().map(|x| x * x).sum::<f32>() / N as f32).sqrt());
            frames.push(parts);
        }
        // A common gain across the whole scan preserves dynamics between frames.
        let gain = (0.51 / energy.max(0.001)).min(1.59 / peak.max(0.001));
        let data: Frames = frames
            .into_iter()
            .map(|mut bands| {
                for x in bands.iter_mut().flatten() {
                    *x *= gain;
                }
                Arc::new(bands)
            })
            .collect();
        if cache.len() >= 2 {
            cache.remove(0);
        }
        cache.push((table.clone(), data.clone()));
        data
    })
}
pub(super) struct Oscillator {
    frames: Frames,
    pub(super) position: f32,
}
impl Oscillator {
    pub fn new(shape: u8, to: u8, position: f32, draw: &[f32; 16], table: Option<&Table>) -> Self {
        let position = position * 0.01;
        if shape == 16
            && let Some(table) = table
        {
            let frames = imported(table);
            if to == 16 {
                return Self { frames, position };
            }
            return Self {
                frames: Arc::new([frames[0].clone(), spectrum(to, draw)]),
                position,
            };
        }
        let shape = shape.min(15);
        let target = match (shape, to) {
            (14.., 16) => 0,
            (_, 16) => shape + 1,
            (_, id) => id,
        };
        Self {
            frames: Arc::new([spectrum(shape, draw), spectrum(target, draw)]),
            position,
        }
    }
    pub fn frame_previews(mut self) -> Vec<Vec<f32>> {
        (0..self.frames.len())
            .map(|index| {
                self.position = index as f32 / (self.frames.len() - 1).max(1) as f32;
                self.preview()
            })
            .collect()
    }
    pub fn preview(&self) -> Vec<f32> {
        let bands = Band::new(1. / 140.);
        (0..256)
            .map(|i| self.sample(i as f32 / 256., bands, 0.))
            .collect()
    }
    #[inline]
    pub fn sample(&self, phase: f32, band: Band, scan: f32) -> f32 {
        let f = phase * N as f32;
        let i = f as usize;
        let x = f - i as f32;
        let read = |waves: &Spectra| {
            let at = |b: usize| {
                let s = &waves[b.min(waves.len() - 1)];
                let a = s[i & MASK];
                a + (s[(i + 1) & MASK] - a) * x
            };
            let lo = at(band.low);
            if band.fade == 0. {
                lo
            } else {
                lo + band.fade * (at(band.low + 1) - lo)
            }
        };
        let pos = (self.position + scan).clamp(0., 1.) * (self.frames.len() - 1) as f32;
        let frame = pos as usize;
        let fade = pos - frame as f32;
        let v = read(&self.frames[frame]);
        if fade == 0. {
            v * band.amp
        } else {
            (v + fade * (read(&self.frames[frame + 1]) - v)) * band.amp
        }
    }
}
#[derive(Clone, Copy, Default)]
pub(super) struct Band {
    low: usize,
    fade: f32,
    pub amp: f32,
}
impl Band {
    #[inline]
    pub fn new(step: f32) -> Self {
        let ny = (0.459 / step.max(1e-7)).max(1.);
        let oct = ((ny.to_bits() >> 23) as usize).saturating_sub(127);
        let low = oct.saturating_sub(1).min(BANDS - 1);
        let fade = if (1..BANDS).contains(&oct) {
            (ny / ((1u32 << oct) as f32) - 1.).clamp(0., 1.)
        } else {
            0.
        };
        Self {
            low,
            fade,
            amp: ((0.483 - step) * 32.).clamp(0., 1.),
        }
    }
}
