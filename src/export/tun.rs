//! AnaMark V1. See sections 3.5 and 3.6 of the V2 specification.
//! Both tables are absolute cents from standard MIDI 0. Keep the integer
//! fallback for readers that do not implement [Exact Tuning].
use crate::{keyboard::Octave, music::Project};
use std::fmt::Write;

pub(crate) fn table(p: &Project, description: &str, step: impl Fn(u8) -> i32) -> String {
    // All input other than numeric fields is a constant. Keep the file ASCII
    // and avoid inserting project or track names into the tuning syntax.
    let mut out = format!(
        "; Lada by Mar Zinger - {description} - {} - A4 = {} Hz\r\n[Tuning]\r\n",
        super::tuning_name(p),
        p.reference_hz
    );
    let base = 6900. + 1200. * (p.reference_hz / 440.).log2();
    let cents: [f64; 128] = std::array::from_fn(|k| base + p.cents(step(k as u8)));
    for (key, c) in cents.iter().enumerate() {
        write!(out, "note {key} = {}\r\n", c.round() as i32).unwrap();
    }
    out.push_str("\r\n[Exact Tuning]\r\nBaseFreq = 8.175798915643707\r\n");
    for (key, c) in cents.iter().enumerate() {
        write!(out, "note {key} = {c:.9}\r\n").unwrap();
    }
    out
}

/// Direct input on the receiving synth. Unlike live recording this covers
/// even the edge keys outside the editable score. No MIDI bends required.
pub(super) fn keyboard(p: &Project) -> String {
    let octave = Octave::new(p.grid(), p.tonic, &p.scale);
    table(p, "C to C keyboard, MIDI 72 = root", |key| octave.step(key))
}
