//! Two-oscillator sounds with an audible interval. The ratio is a target,
//! independent of the tuning, so a saved voice travels between grids.
use super::{Patch, library::Item};

type Ratio = (u8, u8);
const RATIOS: [Ratio; 16] = [
    (1, 2),
    (2, 3),
    (3, 4),
    (1, 1),
    (9, 8),
    (7, 6),
    (6, 5),
    (5, 4),
    (4, 3),
    (11, 8),
    (3, 2),
    (8, 5),
    (5, 3),
    (7, 4),
    (2, 1),
    (3, 1),
];

fn cents((n, d): Ratio) -> f32 {
    (1200. * (f64::from(n) / f64::from(d)).log2()) as f32
}

/// Name and fixed offset for the interval choices in Wave and Wave MCP.
pub fn intervals() -> [(String, f32); RATIOS.len()] {
    RATIOS.map(|r| (format!("{}:{}", r.0, r.1), cents(r)))
}

pub(super) const COUNT: u16 = 16;

#[rustfmt::skip]
pub(super) fn preset(id: u16, index: usize) -> Item {
    // Leave room for the second pitch. Detune and FM are intentionally
    // low on the plucked and sustained pairs. A few use B as a partial.
    let base = Patch {
        unison: 1, detune: 0., phase: 0., sub: 0., noise: 0., fm: 0.,
        to_a: 0, to_b: 0, morph_a: 0., morph_b: 0., drift: 0., vibrato: 0.,
        movement: 0., scan: 0., drive: 8., output: 1., snap_b: true,
        ..Patch::default()
    };
    let (name, ratio, mut patch) = match index {
        0 => ("Twin Pines", (3, 2), Patch {
            a: 6, b: 1, mix: 36., output: 2.4, to_a: 12, morph_a: 28., fm: 4., noise: 3.,
            attack: 4., decay: 1180., sustain: 21., release: 610.,
            cutoff: 1470., sweep: 2.8, fall: 315., res: 19., key: 59.,
            scan: 11., speed: 0.41, delay: 15., division: 3, feedback: 28., room: 16., ..base
        }),
        1 => ("Apricot", (5, 4), Patch {
            a: 0, b: 8, mix: 31., morph_b: 28., fm: 13., phase: 9., noise: 1.,
            attack: 8., decay: 2160., sustain: 29., release: 770., drive: 24.,
            cutoff: 1630., res: 8., sweep: 1.3, fall: 280., vel: 2.,
            chorus: 13., room: 23., tail: 38., ..base
        }),
        2 => ("Halflight", (6, 5), Patch {
            a: 2, b: 5, mix: 34., output: 1.9, to_a: 10, morph_a: 56., morph_b: 38., scan: 31.,
            unison: 5, detune: 5.2, spread: 87., phase: 72., drift: 0.7,
            attack: 284., decay: 3200., sustain: 78., release: 2230.,
            cutoff: 930., res: 24., sweep: 1.9, rise: 670., fall: 3400.,
            movement: 0.74, speed: 0.16, chorus: 28., room: 39., tail: 68., ..base
        }),
        3 => ("Quay", (4, 3), Patch {
            a: 4, b: 12, mix: 32., to_a: 2, morph_a: 33., unison: 3, detune: 3.2,
            phase: 19., drive: 32., punch: -96., punch_ms: 52., vibrato: 2., speed: 4.7,
            attack: 3., decay: 820., sustain: 68., release: 290.,
            cutoff: 1810., res: 37., sweep: 2.7, fall: 190., delay: 19., division: 2, room: 10., ..base
        }),
        4 => ("Half Moon", (7, 4), Patch {
            a: 0, b: 11, mix: 24., fm: 23., morph_b: 41., snap_b: false,
            attack: 2., decay: 3440., sustain: 7., release: 2010.,
            cutoff: 3700., res: 10., sweep: 1., fall: 260., vel: 1.8,
            speed: 0.25, auto_pan: 19., room: 29., tail: 62., delay: 9., division: 4, ..base
        }),
        5 => ("Reed Garden", (11, 8), Patch {
            a: 12, b: 1, mix: 32., to_a: 5, morph_a: 42., noise: 13., scan: 27.,
            attack: 58., decay: 1920., sustain: 65., release: 460., vibrato: 2.3,
            cutoff: 2850., res: 9., sweep: -1.6, fall: 590., movement: 0.21, speed: 5.2,
            room: 18., chorus: 8., ..base
        }),
        6 => ("Waterline", (7, 6), Patch {
            a: 1, b: 0, mix: 37., output: 2.6, noise: 6., fm: 7., drive: 14., snap_b: false,
            attack: 1.5, decay: 840., sustain: 8., release: 470.,
            cutoff: 1270., res: 27., sweep: 3.6, fall: 160., punch: 63., punch_ms: 29.,
            room: 18., delay: 22., feedback: 42., damping: 55., ..base
        }),
        7 => ("Evergreen", (5, 3), Patch {
            a: 8, b: 6, mix: 31., to_a: 10, morph_a: 43., morph_b: 37., scan: 31.,
            unison: 3, detune: 4.7, phase: 73., spread: 89., sub: 11.,
            attack: 147., decay: 3900., sustain: 83., release: 1810.,
            cutoff: 1280., res: 15., sweep: -1.3, rise: 860., fall: 2800.,
            movement: 0.46, speed: 0.23, chorus: 32., room: 33., tail: 74., ..base
        }),
        8 => ("Melting Ice", (9, 8), Patch {
            a: 7, b: 0, mix: 29., to_a: 1, morph_a: 47., scan: 35., fm: 5.,
            attack: 86., decay: 2410., sustain: 47., release: 1740.,
            cutoff: 3100., res: 16., sweep: -1.4, rise: 310., fall: 1470.,
            speed: 0.18, movement: 0.65, auto_pan: 36., room: 38., damping: 31., tail: 73., ..base
        }),
        9 => ("Night Bus", (8, 5), Patch {
            a: 3, b: 1, mix: 33., to_a: 13, morph_a: 31., scan: 22., drive: 25.,
            attack: 18., decay: 1120., sustain: 74., release: 360.,
            cutoff: 930., res: 42., sweep: 2.8, fall: 290., lfo: 4, sync: 4,
            movement: 1.6, tremolo: 38., auto_pan: 12., delay: 13., room: 9., ..base
        }),
        10 => ("Orchid", (3, 4), Patch {
            a: 10, b: 0, mix: 29., to_a: 12, morph_a: 21., scan: 17., noise: 11.,
            attack: 49., decay: 2250., sustain: 64., release: 930.,
            cutoff: 2360., res: 14., sweep: 1.3, rise: 140., fall: 920.,
            speed: 4.6, vibrato: 2.7, chorus: 22., room: 28., delay: 6., ..base
        }),
        11 => ("Arcade", (2, 3), Patch {
            a: 2, b: 3, mix: 33., output: 3.7, to_b: 4, morph_b: 40., phase: 19., scan: 24.,
            unison: 3, detune: 6., spread: 63., sub: 9., drive: 22.,
            attack: 3., decay: 510., sustain: 17., release: 230.,
            cutoff: 1080., res: 34., sweep: 3.2, fall: 210., lfo: 1, sync: 3,
            movement: 0.8, delay: 17., division: 1, feedback: 25., ..base
        }),
        12 => ("Understory", (1, 2), Patch {
            a: 0, b: 1, mix: 43., drive: 47., fm: 32., phase: 0., snap_b: false,
            attack: 2., decay: 2540., sustain: 33., release: 490.,
            cutoff: 710., res: 9., sweep: 2.4, fall: 220., key: 41., punch: 630., punch_ms: 46., ..base
        }),
        13 => ("Heat Lamp", (1, 1), Patch {
            a: 5, b: 9, mix: 27., output: 1.8, to_a: 4, morph_a: 33., morph_b: 61., scan: 32.,
            unison: 5, detune: 11., spread: 91., phase: 84., sub: 18., snap_b: false,
            attack: 26., decay: 1280., sustain: 72., release: 610.,
            cutoff: 1540., res: 26., sweep: 1.9, rise: 180., fall: 1200.,
            movement: 0.87, speed: 0.33, chorus: 27., room: 17., ..base
        }),
        14 => ("Halo", (2, 1), Patch {
            a: 15, b: 0, mix: 26., to_a: 8, morph_a: 18., scan: 13., snap_b: false,
            draw: [100., 0., 47., 6., 23., 0., 14., 0., 3., 1., 0., 0., 0., 0., 0., 0.],
            attack: 24., decay: 1270., sustain: 91., release: 400.,
            cutoff: 3690., res: 11., sweep: 0.4, fall: 310., drive: 17.,
            tremolo: 16., speed: 5.7, auto_pan: 21., room: 29., tail: 43., ..base
        }),
        15 => ("Ivory Tower", (3, 1), Patch {
            a: 0, b: 7, mix: 19., morph_b: 46., fm: 32., snap_b: false, noise: 1.,
            attack: 2., decay: 2500., sustain: 13., release: 1040.,
            cutoff: 2790., res: 12., sweep: 2.1, fall: 390.,
            delay: 12., division: 3, feedback: 17., room: 24., ..base
        }),
        _ => unreachable!("interval bank index"),
    };
    patch.tune = cents(ratio);
    Item { id, group: "interval", name: name.into(), patch }
}
