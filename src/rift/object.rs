//! Find the few ringing modes that distinguish two objects with similar
//! overall brightness. Use the same Hann windows as the colour analysis.
//! A recording contributes no samples, phase, pitch contour or filenames.
use super::{Colour, FFT, RATE};
use crate::rift::Ringing;

const LIMIT: usize = 12;
const BIN: f64 = RATE as f64 / FFT as f64;

#[derive(Clone, Copy, Default)]
pub(super) struct Peak {
    bin: f64,
    power: f64,
}

pub(super) type Peaks = [Peak; LIMIT];

pub(super) fn peaks(fft: &[(f64, f64); FFT], level: f64) -> Peaks {
    let mut found = Peaks::default();
    let power = |i: usize| {
        let (a, b) = fft[i];
        a * a + b * b
    };
    for i in 4..(14000. / BIN) as usize {
        let p = power(i);
        if p <= found[LIMIT - 1].power
            || p < level * 0.0025
            || p <= power(i - 1)
            || p < power(i + 1)
            || p < 2.2 * (power(i - 2) + power(i + 2))
        {
            continue;
        }
        // Parabolic interpolation in log power reduces the dependence on
        // bin boundaries. We measure peaks well above the input noise floor.
        let l = (power(i - 1).max(1e-30) / p).ln();
        let r = (power(i + 1).max(1e-30) / p).ln();
        let offset = (0.5 * (l - r) / (l + r).min(-1e-9)).clamp(-0.5, 0.5);
        let at = found.partition_point(|x| x.power > p);
        found.copy_within(at..LIMIT - 1, at + 1);
        found[at] = Peak {
            bin: i as f64 + offset,
            power: p,
        };
    }
    found
}

#[derive(Default)]
struct Line {
    bin: f64,
    energy: f64,
    max: f64,
    at: usize,
    count: usize,
}
impl Line {
    fn near(&self, bin: f64) -> bool {
        (self.bin - bin).abs() <= 0.37_f64.max(self.bin * 0.0038)
    }
    fn score(&self) -> f64 {
        // A brief flash can be as distinctive as a sustained narrow peak.
        self.energy + self.max * 3.
    }
    fn decay(&self, frames: &[Colour]) -> u16 {
        // Least-squares fall in log amplitude. A second strike starts a new
        // event. Ignore the first missed frame in a continuous resonance.
        let (mut n, mut sx, mut sy, mut xx, mut xy) = (0., 0., 0., 0., 0.);
        let mut missed = 0;
        for (i, frame) in frames[self.at..].iter().take(32).enumerate() {
            let Some(p) = frame.peaks.iter().find(|p| self.near(p.bin)) else {
                missed += 1;
                if missed >= 2 {
                    break;
                }
                continue;
            };
            missed = 0;
            if p.power < self.max * 0.003 || p.power > self.max * 1.35 {
                break;
            }
            let x = i as f64 * 10.;
            let y = 0.5 * (p.power / self.max).ln();
            n += 1.;
            sx += x;
            sy += y;
            xx += x * x;
            xy += x * y;
        }
        if n < 3. {
            return 45;
        }
        let slope = (n * xy - sx * sy) / (n * xx - sx * sx);
        (-1. / slope.min(-1. / 2200.)).round().clamp(14., 2200.) as u16
    }
}

fn lines(frames: &[Colour], start: usize, count: usize) -> Vec<Line> {
    let mut candidates: Vec<Line> = Vec::new();
    let mut total = 0.;
    let mut strongest = 0_f64;
    for (i, f) in frames.iter().enumerate().skip(start).take(count) {
        total += f.level;
        strongest = strongest.max(f.level);
        for p in f.peaks.iter().take_while(|p| p.power > 0.) {
            let mode = if let Some(found) = candidates.iter_mut().find(|c| c.near(p.bin)) {
                found
            } else {
                candidates.push(Line::default());
                candidates.last_mut().unwrap()
            };
            mode.count += 1;
            mode.energy += p.power;
            mode.bin += (p.bin - mode.bin) * p.power / mode.energy;
            if p.power > mode.max {
                mode.max = p.power;
                mode.at = i;
            }
        }
    }
    candidates.retain(|v| v.count >= 3 && v.max > strongest * 0.005 && v.energy > total * 0.003);
    candidates.sort_by(|a, b| b.score().total_cmp(&a.score()));
    candidates
}

pub(super) fn measure(frames: &[Colour], rise: usize) -> Option<Ringing> {
    let n = frames.len();
    let onset = lines(frames, rise.min(9).saturating_sub(2), 18);
    let hold = lines(frames, n / 2, 36);
    // A lone sine, silence, or a noise burst gives no stable intervals.
    let anchor = if onset.len() >= 2 { &onset } else { &hold };
    if anchor.len() < 2 {
        return None;
    }
    let base = anchor
        .iter()
        .take(6)
        .filter(|v| v.score() >= anchor[0].score() * 0.10)
        .map(|v| v.bin)
        .fold(f64::INFINITY, f64::min);
    // Put the strongest low resonance in the upper body of the new note.
    // Preserve ratios between the other peaks, never the source key.
    let octave = ((base * BIN / 290.).log2().round()).clamp(0., 3.);
    let root = base / octave.exp2();
    let mut ringing = Ringing::default();
    for (half, list) in ringing.iter_mut().zip([onset, hold]) {
        let Some(first) = list.first() else { continue };
        let peak = first.score();
        let mut count = 0;
        for line in &list {
            let cents = (1200. * (line.bin / root).log2()).round();
            if !(570.0..=6600.0).contains(&cents) {
                continue;
            }
            let gain = (line.score() / peak).sqrt();
            if gain < 0.10
                || half
                    .iter()
                    .any(|mode| (f64::from(mode[0]) - cents).abs() < 32.)
            {
                continue;
            }
            half[count] = [
                cents as u16,
                (gain * 100.).round() as u16,
                line.decay(frames),
            ];
            count += 1;
            if count == half.len() {
                break;
            }
        }
    }
    (ringing != Ringing::default()).then_some(ringing)
}
