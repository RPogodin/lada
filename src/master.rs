//! Optional two-pass normalization for the 48 kHz stereo WAV export.
//! Analyse one immutable score, then re-render with linked L/R gain. Keep
//! summaries per millisecond instead of buffering the entire mix. The final
//! meter sees the exact integer samples sent to disk, not a pre-gain estimate.
use crate::{
    Result,
    bank::RATE,
    meter::{self, Meter, Report},
    music::Project,
    synth::{Cache, Region, Render},
    wav,
    workspace::{Workspace, atomic_output},
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::{io::Write, path::Path};

const MS: usize = RATE as usize / 1000;
const _: () = assert!(MS == 48 && meter::HOP == 10 * MS as u64);
// Reserve a small margin for filter differences and PCM rounding. The
// independently measured hard ceiling is still checked before publication.
const RESERVE: f64 = 0.08;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub lufs: f64,
    pub peak: f64,
    #[serde(default)]
    pub limit_db: f64,
}

impl Target {
    pub fn validate(self) -> Result<()> {
        if !(-36.0..=-8.).contains(&self.lufs) {
            return Err("Задайте громкость от −36 до −8 LUFS".into());
        }
        if !(-6.0..=-0.5).contains(&self.peak) {
            return Err("Задайте предел пиков от −6 до −0,5 dBTP".into());
        }
        if !(0.0..=6.).contains(&self.limit_db) {
            return Err("Допустимое ослабление пиков от 0 до 6 дБ".into());
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct Summary {
    pub target: Target,
    pub gain_db: f64,
    pub reduction_db: f64,
    pub reduced_ms: usize,
    pub reached: bool,
    pub peak_constrained: bool,
    pub input: Report,
    pub output: Report,
}

fn rounded(db: f64) -> f64 {
    (db * 1000.).round() / 1000.
}
fn linear(db: f64) -> f32 {
    10f64.powf(db / 20.) as f32
}

struct Profile {
    input: Report,
    peaks: Vec<f32>,
    power: Vec<f64>,
    cycle: bool,
}

impl Profile {
    fn scan(
        render: &mut Render,
        dynamic: bool,
        cycle: bool,
        progress: &mut dyn FnMut(f32) -> Result<()>,
    ) -> Result<Self> {
        let frames = render.frames() as usize;
        if cycle && frames < 400 * MS {
            return Err(
                "Для измерения LUFS нужен оборот длиной от 0,4 с. Отключите настройку громкости"
                    .into(),
            );
        }
        let mut meter = Meter::default();
        let mut head = [[0.; 2]; 11];
        let mut peaks = Vec::new();
        if dynamic {
            peaks.reserve(frames.div_ceil(MS));
        }
        for start in (0..frames).step_by(MS) {
            if start.is_multiple_of(MS * 100) {
                progress(start as f32 / frames as f32)?;
            }
            let mut max = 0f32;
            for i in start..(start + MS).min(frames) {
                let frame = render.frame();
                if i < head.len() {
                    head[i] = frame;
                }
                max = max.max(meter.push_peak(frame));
            }
            if dynamic {
                peaks.push(max);
            }
        }
        if !render.finished() {
            return Err("Укажите конечный фрагмент для нормализации".into());
        }
        if cycle {
            let seam = meter.loop_peaks(&head);
            if let Some(first) = peaks.first_mut() {
                *first = first.max(seam);
            }
        }
        if let Some(last) = peaks.last_mut() {
            *last = last.max(meter.complete_peaks());
        }
        let power = meter.powers().collect();
        Ok(Self {
            input: meter.finish(0),
            peaks,
            power,
            cycle,
        })
    }
    fn plan(&self, target: Target, progress: &mut dyn FnMut(f32) -> Result<()>) -> Result<Gain> {
        let (Some(level), Some(peak)) = (self.input.integrated_lufs, self.input.true_peak_dbtp)
        else {
            return Err("Нет измеримой громкости. Проверьте участок и заглушённые дорожки".into());
        };
        let ceiling = target.peak - RESERVE;
        let maximum = ceiling - peak + target.limit_db;
        let mut db = (target.lufs - level).min(maximum);
        let mut estimated = Vec::with_capacity(self.power.len());
        let mut best = None;
        let mut error = f64::INFINITY;
        // A gain change can move quiet blocks across the absolute gate. Also
        // account for loss of energy from the optional peak envelope. A
        // discontinuous gate may make the requested value unattainable.
        for pass in 0..6 {
            progress(0.47 + pass as f32 * 0.01)?;
            let candidate = Gain::new(
                db,
                maximum,
                ceiling,
                target.limit_db,
                &self.peaks,
                self.cycle,
            );
            estimated.clear();
            estimated.extend(self.power.iter().enumerate().map(|(i, v)| {
                let amp = candidate.at((i * 10 + 5) * MS) as f64;
                v * amp * amp
            }));
            let Some(lufs) = meter::estimate(&estimated) else {
                break;
            };
            let delta = target.lufs - lufs;
            if delta.abs() < error {
                error = delta.abs();
                best = Some(candidate);
            }
            let next = (db + delta).min(maximum);
            if (next - db).abs() < 0.006 {
                break;
            }
            db = next;
        }
        best.ok_or_else(|| "Не удалось определить уровень этого участка".to_string())
    }
}

/// Linear gain at one-ms knots. When all samples receive identical gain, the
/// envelope is empty and the renderer is just a multiply and quantization.
struct Gain {
    db: f64,
    base: f32,
    peak_constrained: bool,
    reduction_db: f64,
    reduced_ms: usize,
    knots: Vec<f32>,
}
impl Gain {
    fn new(db: f64, maximum: f64, ceiling: f64, limit_db: f64, peaks: &[f32], cycle: bool) -> Self {
        let mut gain = Self {
            db,
            base: linear(db),
            peak_constrained: maximum - db < 0.001,
            reduction_db: 0.,
            reduced_ms: 0,
            knots: Vec::new(),
        };
        if limit_db == 0. || db <= maximum - limit_db || peaks.is_empty() {
            return gain;
        }
        // Feed the side chain 144 ms before/after the period, covering a
        // full release, the lookahead and smoothing on both sides.
        let pad = if cycle { 144 } else { 0 };
        let n = peaks.len();
        let mut cuts = vec![0f32; n + 2 * pad + 1];
        // The measured intersample peak is delayed by < 1 ms. Protect both
        // interpolation endpoints of that window plus the smoothing kernel.
        let threshold = linear(ceiling - db);
        for (i, &sample) in peaks[n - pad..]
            .iter()
            .chain(peaks)
            .chain(&peaks[..pad])
            .enumerate()
        {
            if sample <= threshold {
                continue;
            }
            let reduction = (20. * (sample / threshold).log10()).min(limit_db as f32);
            for k in &mut cuts[i.saturating_sub(5)..=(i + 5).min(n + 2 * pad)] {
                *k = k.max(reduction);
            }
        }
        // A linked attack anticipates peaks by up to 12 ms. Recovery is
        // slower (125 ms for 6 dB). Smooth the slopes with a triangular
        // kernel to reduce kinks without exposing the peak itself.
        for i in (0..cuts.len() - 1).rev() {
            cuts[i] = cuts[i].max(cuts[i + 1] - 0.5);
        }
        for i in 1..cuts.len() {
            cuts[i] = cuts[i].max(cuts[i - 1] - 0.048);
        }
        gain.knots.reserve(n + 1);
        for i in pad..=n + pad {
            let mut sum = 5. * cuts[i];
            for j in 1..=4 {
                sum += (5 - j) as f32
                    * (cuts[i.saturating_sub(j)] + cuts[(i + j).min(cuts.len() - 1)]);
            }
            let reduction = (sum as f64 / 25.).min(limit_db);
            gain.reduction_db = gain.reduction_db.max(reduction);
            gain.knots.push(linear(db - reduction));
        }
        if cycle {
            // The final millisecond may contain just one sample. Hold the
            // lower gain through that cell to avoid a step at the wrap.
            let seam = gain.knots[0].min(gain.knots[n - 1]);
            gain.knots[0] = seam;
            gain.knots[n - 1] = seam;
            gain.knots[n] = seam;
        }
        // Count actual millisecond cells after matching the two ends of
        // a loop. The interpolation guard at n is not itself audible.
        let reduced = linear(db - 0.01);
        gain.reduced_ms = gain.knots[..n].iter().filter(|v| **v <= reduced).count();
        gain
    }
    #[inline]
    fn at(&self, i: usize) -> f32 {
        if self.knots.is_empty() {
            return self.base;
        }
        let k = i / MS;
        let a = self.knots[k];
        a + (self.knots[k + 1] - a) * ((i % MS) as f32 / MS as f32)
    }
}

#[cfg(test)]
#[test]
fn limiter_duration_matches_audible_knots_at_fractional_wraps() {
    let mut peaks = [0.; 430];
    for i in [0, 1, 3, 5, 6, 8, 11, 12, 14, 17, 404, 429] {
        peaks[i] = 1.;
        let gain = Gain::new(3., 5., -1., 6., &peaks, true);
        assert!(gain.reduced_ms > 0);
        assert_eq!(gain.at(0), gain.at(429 * MS + 3));
        let actual = (0..peaks.len())
            .filter(|&j| 20. * (gain.base / gain.at(j * MS)).log10() >= 0.01)
            .count();
        assert_eq!(actual, gain.reduced_ms);
        peaks[i] = 0.;
    }
}

fn write(
    render: &mut Render,
    out: &mut impl Write,
    gain: &Gain,
    cycle: bool,
    progress: &mut dyn FnMut(f32) -> Result<()>,
) -> Result<Report> {
    let frames = render.frames() as u32;
    wav::header(out, frames, 2, 24, RATE).map_err(|e| e.to_string())?;
    let mut buffer = Vec::with_capacity(24576);
    let mut meter = Meter::default();
    let mut head = [[0.; 2]; 11];
    for i in 0..frames {
        let amp = gain.at(i as usize);
        let mut pcm = [0.; 2];
        for (dest, s) in pcm.iter_mut().zip(render.frame()) {
            let x = s * amp;
            if !(-1.0..=1.).contains(&x) {
                return Err("Сигнал за пределами PCM. Файл не сохранён".into());
            }
            let b = wav::pcm24(x);
            buffer.extend(b);
            *dest = i32::from_le_bytes([0, b[0], b[1], b[2]]) as f32 / 2_147_483_648.;
        }
        meter.push(pcm);
        if (i as usize) < head.len() {
            head[i as usize] = pcm;
        }
        if (i + 1).is_multiple_of(4096) || i + 1 == frames {
            out.write_all(&buffer).map_err(|e| e.to_string())?;
            buffer.clear();
            progress((i + 1) as f32 / frames as f32)?;
        }
    }
    if !render.finished() {
        return Err("Фрагмент изменился во время рендера".into());
    }
    if cycle {
        meter.loop_peaks(&head);
    }
    Ok(meter.finish(0))
}

pub fn export(
    w: &Workspace,
    p: &Project,
    path: &Path,
    region: Region,
    target: Target,
    replace: bool,
    progress: &mut dyn FnMut(f32) -> Result<()>,
) -> Result<Summary> {
    target.validate()?;
    p.validate()?;
    if !replace && path.exists() {
        return Err("Файл уже существует. Выберите новое имя".into());
    }
    progress(0.)?;
    let mut cache = Cache::default();
    let (mut render, ready) =
        Render::for_export(p, region, &mut cache, &|s| w.audio(s), &mut |x| {
            progress(0.47 * x)
        })?;
    let frames = u32::try_from(render.frames()).map_err(|_| "Слишком длинный WAV")?;
    wav::header(&mut std::io::sink(), frames, 2, 24, RATE).map_err(|e| e.to_string())?;
    let profile = Profile::scan(
        &mut render,
        target.limit_db > 0.,
        region.looping,
        &mut |x| progress(0.47 * (ready + (1. - ready) * x)),
    )?;
    drop(render);
    let gain = profile.plan(target, progress)?;
    let Profile { input, .. } = profile;
    drop(profile.peaks);
    drop(profile.power);
    progress(0.53)?;
    let (mut render, ready) =
        Render::for_export(p, region, &mut cache, &|s| w.audio(s), &mut |x| {
            progress(0.53 + 0.46 * x)
        })?;
    let mut result = None;
    atomic_output(path, replace, |file| {
        let output = write(&mut render, file, &gain, region.looping, &mut |x| {
            progress(0.53 + 0.46 * (ready + (1. - ready) * x))
        })?;
        if output.true_peak_dbtp.is_none_or(|peak| peak > target.peak)
            || output.frames != input.frames
            || output.integrated_lufs.is_none()
        {
            return Err("Не прошла проверка громкости WAV. Экспорт отменён".into());
        }
        progress(1.)?;
        result = Some(Summary {
            target,
            gain_db: rounded(gain.db),
            reduction_db: rounded(gain.reduction_db),
            reduced_ms: gain.reduced_ms,
            reached: (output.integrated_lufs.unwrap() - target.lufs).abs() <= 0.1,
            peak_constrained: gain.peak_constrained,
            input,
            output,
        });
        Ok(())
    })?;
    result.ok_or_else(|| "Нет результатов измерения".into())
}
