//! Offline stereo metering at the renderer's native 48 kHz. ITU-R BS.1770-5
//! Annex 1 (K-weighting and two passes of gating) and Annex 2 (4x FIR).
//! Keep this off the audio callback. All accumulators are linear quantities.
use crate::{Result, bank::RATE, synth::Render};
use serde::Serialize;

const _: () = assert!(RATE == 48_000);
// Search short-term and momentary maxima every 10 ms. For integrated
// loudness only every tenth window is used (75% overlap of 400 ms blocks).
pub(crate) const HOP: u64 = RATE as u64 / 100;
const K: f64 = -0.691;

#[derive(Default)]
struct Filter {
    shelf: [f64; 2],
    highpass: [f64; 2],
}
impl Filter {
    #[inline]
    fn push(&mut self, x: f64) -> f64 {
        // Transposed direct form II. The RLB stage's numerator is unscaled.
        let s = &mut self.shelf;
        let y = 1.53512485958697 * x + s[0];
        s[0] = -2.69169618940638 * x + 1.69065929318241 * y + s[1];
        s[1] = 1.19839281085285 * x - 0.73248077421585 * y;
        let h = &mut self.highpass;
        let z = y + h[0];
        h[0] = -2. * y + 1.99004745483398 * z + h[1];
        h[1] = y - 0.99007225036621 * z;
        z
    }
}

// Quantized polyphase coefficients of the 48-tap example in Annex 2.
// The last two phases reverse B and A. No headroom shift is needed for float.
const A: [f32; 12] = [
    14., 90., -161., 272., -487., 1125., 7964., -838., 390., -218., 122., -68.,
];
const B: [f32; 12] = [
    -239., 240., -424., 730., -1364., 3810., 6388., -1641., 832., -477., 271., -155.,
];

#[derive(Default)]
struct TruePeak {
    x: [[f32; 2]; 12],
    peak: f32,
}
impl TruePeak {
    #[inline]
    fn push(&mut self, x: [f32; 2]) -> f32 {
        self.x.copy_within(1.., 0);
        self.x[11] = x;
        let mut phases = [0f32; 8];
        for (i, [l, r]) in self.x.iter().copied().enumerate() {
            for (p, coeff) in [A[i], B[i], B[11 - i], A[11 - i]].iter().enumerate() {
                phases[2 * p] += l * coeff;
                phases[2 * p + 1] += r * coeff;
            }
        }
        let max = phases.iter().map(|x| x.abs()).fold(0., f32::max);
        let level = max * (1. / 8192.);
        self.peak = self.peak.max(level);
        level
    }
}

#[derive(Default)]
struct Bin {
    power: f64, // sum of both K-weighted channel energies over this hop
    peak: f32,
}
#[derive(Default)]
pub struct Meter {
    frames: u64,
    energy: [f64; 2],
    cross: f64,
    peak: f32,
    peak_frame: u64,
    interp: TruePeak,
    filters: [Filter; 2],
    bins: Vec<Bin>,
}

#[derive(Debug, Serialize)]
pub struct Timeline {
    pub step_seconds: f64,
    pub peak_dbfs: Vec<Option<f64>>,
    pub momentary_max_lufs: Vec<Option<f64>>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub rate: u32,
    pub frames: u64,
    pub integrated_lufs: Option<f64>,
    pub momentary_max_lufs: Option<f64>,
    pub short_term_max_lufs: Option<f64>,
    pub loudest_400ms_start_seconds: Option<f64>,
    pub true_peak_dbtp: Option<f64>,
    pub peak_dbfs: Option<f64>,
    pub peak_seconds: Option<f64>,
    pub rms_dbfs: Option<f64>,
    pub rms_lr_dbfs: [Option<f64>; 2],
    pub stereo_correlation: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeline: Option<Timeline>,
}

fn round(x: f64) -> f64 {
    (x * 1000.).round() / 1000.
}
fn db(x: f64) -> Option<f64> {
    (x > 0.).then(|| round(20. * x.log10()))
}
fn lufs(power: f64) -> Option<f64> {
    (power > 0.).then(|| round(K + 10. * power.log10()))
}
fn gated(powers: impl Iterator<Item = f64> + Clone) -> Option<f64> {
    let mean = |gate: f64| {
        let (sum, n) = powers
            .clone()
            .filter(|x| *x > gate)
            .fold((0., 0usize), |(v, n), x| (v + x, n + 1));
        sum / n.max(1) as f64
    };
    let absolute = 10f64.powf((-70. - K) / 10.);
    let relative = mean(absolute) / 10.;
    lufs(mean(absolute.max(relative)))
}
impl Meter {
    #[inline]
    pub fn push(&mut self, s: [f32; 2]) {
        self.push_peak(s);
    }
    /// Includes the delayed polyphase peak of this twelve-sample window.
    #[inline]
    pub(crate) fn push_peak(&mut self, s: [f32; 2]) -> f32 {
        if self.frames.is_multiple_of(HOP) {
            self.bins.push(Bin::default());
        }
        let bin = self.bins.last_mut().unwrap();
        let peak = s[0].abs().max(s[1].abs());
        if peak > self.peak {
            self.peak = peak;
            self.peak_frame = self.frames;
        }
        bin.peak = bin.peak.max(peak);
        let true_peak = self.interp.push(s);
        let x = s.map(f64::from);
        self.cross += x[0] * x[1];
        for (i, v) in x.into_iter().enumerate() {
            self.energy[i] += v * v;
            let y = self.filters[i].push(v);
            bin.power += y * y;
        }
        self.frames += 1;
        true_peak.max(peak)
    }
    pub(crate) fn complete_peaks(&mut self) -> f32 {
        (0..11)
            .map(|_| self.interp.push([0., 0.]))
            .fold(0., f32::max)
    }
    /// Also test interpolated peaks across a repeat. Restore the FIR history
    /// so that finish() still includes the standalone file's transition to zero.
    pub(crate) fn loop_peaks(&mut self, head: &[[f32; 2]; 11]) -> f32 {
        let history = self.interp.x;
        let peak = head.iter().map(|&s| self.interp.push(s)).fold(0., f32::max);
        self.interp.x = history;
        peak
    }
    pub(crate) fn powers(&self) -> impl Iterator<Item = f64> + '_ {
        self.bins[..(self.frames / HOP) as usize]
            .iter()
            .map(|b| b.power / HOP as f64)
    }
    /// A zero resolution omits the time series. All level calculations use
    /// the entire output, including the release tail and any silent frames.
    pub fn finish(mut self, resolution: usize) -> Report {
        self.complete_peaks();
        let full = &self.bins[..(self.frames / HOP) as usize];
        let powers = |width: usize| {
            full.windows(width).map(move |window| {
                window.iter().map(|x| x.power).sum::<f64>() / (width as u64 * HOP) as f64
            })
        };
        let moments: Vec<_> = powers(40).collect();
        let mut loudest = None;
        let mut max_m = 0.;
        for (i, &v) in moments.iter().enumerate() {
            if v > max_m {
                max_m = v;
                loudest = Some(i as f64 / 100.);
            }
        }
        let timeline = (resolution > 0 && !self.bins.is_empty()).then(|| {
            let width = self.bins.len().div_ceil(resolution);
            let mut peaks = vec![];
            let mut levels = vec![];
            for (i, section) in self.bins.chunks(width).enumerate() {
                peaks.push(db(section.iter().map(|s| s.peak).fold(0., f32::max) as f64));
                // The time of a 400 ms block is the *start* of its window.
                let at = (i * width).min(moments.len());
                levels.push(lufs(
                    moments[at..].iter().take(width).copied().fold(0., f64::max),
                ));
            }
            Timeline {
                step_seconds: width as f64 / 100.,
                peak_dbfs: peaks,
                momentary_max_lufs: levels,
            }
        });
        let n = self.frames.max(1) as f64;
        let [l, r] = self.energy;
        let norm = (l * r).sqrt();
        Report {
            rate: RATE,
            frames: self.frames,
            integrated_lufs: gated(moments.iter().step_by(10).copied()),
            momentary_max_lufs: lufs(max_m),
            short_term_max_lufs: lufs(powers(300).fold(0., f64::max)),
            loudest_400ms_start_seconds: loudest,
            true_peak_dbtp: db(self.interp.peak.max(self.peak) as f64),
            peak_dbfs: db(self.peak as f64),
            peak_seconds: (self.peak > 0.).then_some(self.peak_frame as f64 / RATE as f64),
            rms_dbfs: db(((l + r) / (2. * n)).sqrt()),
            rms_lr_dbfs: self.energy.map(|v| db((v / n).sqrt())),
            stereo_correlation: (norm > 0.).then(|| round((self.cross / norm).clamp(-1., 1.))),
            timeline,
        }
    }
}
/// An estimate for offline gain planning. Bins hold mean K-weighted channel
/// power at 10 ms cadence. Only a fresh PCM scan is used as the final result.
pub(crate) fn estimate(powers: &[f64]) -> Option<f64> {
    gated(
        powers
            .windows(40)
            .step_by(10)
            .map(|x| x.iter().sum::<f64>() / 40.),
    )
}

/// Measure a finite render without allocating a file or a copy of the signal.
pub fn scan(
    mut render: Render,
    resolution: usize,
    progress: &mut dyn FnMut(f32) -> Result<()>,
) -> Result<Report> {
    let frames = render.frames();
    let mut meter = Meter::default();
    let mut left = frames;
    while left > 0 {
        let block = left.min(4096);
        for _ in 0..block {
            meter.push(render.frame());
        }
        left -= block;
        progress(1. - left as f32 / frames as f32)?;
    }
    if !render.finished() {
        return Err("Для измерения нужен конечный фрагмент".into());
    }
    Ok(meter.finish(resolution))
}
