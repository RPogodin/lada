//! Offline monophonic WAV to notes. A time-domain normalized squared
//! difference detector inspired by McLeod & Wyvill, ICMC 2005, followed by
//! independent onset segmentation and projection into the current EDO.
//! No files, project state or sample registrations are changed by detection.
#[cfg(feature = "plugin")]
pub(crate) mod measure;
use crate::{
    Result,
    bank::RATE,
    edit,
    music::*,
    wav,
    workspace::{Workspace, read_limit},
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

const DOWNSAMPLE: usize = 4;
const SR: usize = RATE as usize / DOWNSAMPLE;
const HOP: usize = SR / 100; // 10 ms
const N: usize = 576;
const MAX_LAG: usize = 246;
const MAX_NOTES_IN_CLIP: usize = 256;

#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PitchMode {
    /// Place on nearest EDO rows.
    #[default]
    Snap,
    /// Retain the median pitch in fine cents.
    Pitch,
    /// Also preserve pitch motion using simplified per-note curves.
    Curve,
}
#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Options {
    /// Omit for a new track. A supplied track is not cleared.
    pub track: Option<u32>,
    /// Instrument for a new track, default 51.
    pub instrument: Option<u16>,
    /// Destination tick. First voiced onset lands here unless keep_silence=true.
    pub at: Option<u32>,
    /// Quantize relative to at. 0 or omitted retains recorded timing.
    pub grid: Option<u32>,
    pub mode: Option<PitchMode>,
    /// Ignore sounds below this many dB relative to max short-term RMS. -65..-12.
    pub floor_db: Option<i32>,
    /// Pitch jump required for a separate note, 1..400 cents.
    pub threshold_cents: Option<f64>,
    /// Shortest note, 40..500 ms. Default 70.
    pub min_ms: Option<u32>,
    pub keep_silence: Option<bool>,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub revision: u64,
    /// Stem of a local monophonic WAV in the Sound inbox.
    pub file: String,
    /// Start within the recording, seconds.
    pub offset: Option<f64>,
    /// Analyze 0.1..30 seconds. Omit for up to 30 s from offset.
    pub seconds: Option<f64>,
    pub options: Option<Options>,
}

#[derive(Default, Copy, Clone, Debug)]
struct Frame {
    hz: f64,
    quality: f32,
    level: f32,
}
pub struct Scan {
    frames: Vec<Frame>,
    pub offset: usize,
    pub size: usize,
}

fn decimate(input: &[f32]) -> Vec<f32> {
    // Windowed-sinc low pass before downsampling. Use only a 35-tap dot
    // product at retained sample positions. Centre the filter to avoid delay.
    let kernel: [f32; 35] = std::array::from_fn(|i| {
        let x = (i as f64 - 17.) * std::f64::consts::PI;
        let sinc = if i == 17 { 0.20 } else { (0.20 * x).sin() / x };
        (sinc * (0.5 + 0.5 * (x / 18.).cos())) as f32
    });
    let count = input.len().div_ceil(DOWNSAMPLE);
    let mut dst = vec![0.; count + N + HOP];
    for i in 0..count {
        let c = i * DOWNSAMPLE;
        dst[i + N / 2] = kernel
            .iter()
            .enumerate()
            .map(|(j, &k)| input.get((c + j).wrapping_sub(17)).copied().unwrap_or(0.) * k)
            .sum();
    }
    dst
}
#[inline]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    // Independent accumulators keep this hot loop vectorizable on both
    // architectures. A frame is short enough for f32 accumulation.
    let mut sums = [0f32; 8];
    let (a, t) = a.as_chunks::<8>();
    let (b, u) = b.as_chunks::<8>();
    for (a, b) in a.iter().zip(b) {
        for j in 0..8 {
            sums[j] += a[j] * b[j];
        }
    }
    sums.iter().sum::<f32>() + t.iter().zip(u).map(|(x, y)| x * y).sum::<f32>()
}
fn peak(d: &[f32], k: usize) -> (f64, f32) {
    let (a, b, c) = (d[k - 1], d[k], d[k + 1]);
    let curvature = a - 2. * b + c;
    let dx = if curvature.abs() > 1e-8 {
        (0.5 * (a - c) / curvature).clamp(-0.5, 0.5)
    } else {
        0.
    };
    (
        k as f64 + f64::from(dx),
        (b + (c - a) * dx * 0.25).clamp(-1., 1.),
    )
}
fn period(buf: &[f32]) -> Option<(f64, f32)> {
    let mut d = [0f32; MAX_LAG + 1];
    let mut energy = 2. * dot(buf, buf);
    if energy < 1e-8 {
        return None;
    }
    d[0] = 1.;
    for lag in 1..=MAX_LAG {
        let (x, y) = (buf[lag - 1], buf[N - lag]);
        energy -= x * x + y * y;
        d[lag] = (2. * dot(&buf[..N - lag], &buf[lag..])) / energy.max(1e-8);
    }
    // One maximum per positive lobe after the zero-delay peak. The earliest
    // strong maximum avoids treating a multiple of the period as the pitch.
    let mut peaks = [(0., 0f32); 48];
    let mut count = 0;
    let mut best = 0f32;
    let mut i = 1;
    while i < MAX_LAG && d[i] > 0. {
        i += 1;
    }
    while i < MAX_LAG && count < peaks.len() {
        while i < MAX_LAG && d[i] <= 0. {
            i += 1;
        }
        let mut k = i;
        while i < MAX_LAG && d[i] > 0. {
            if d[i] > d[k] {
                k = i;
            }
            i += 1;
        }
        if !(6..MAX_LAG).contains(&k) || d[k] < d[k + 1] {
            continue;
        }
        let (lag, quality) = peak(&d, k);
        if quality < 0.56 {
            continue;
        }
        peaks[count] = (lag, quality);
        count += 1;
        best = best.max(quality);
    }
    let peaks = &peaks[..count];
    let (mut lag, quality) = *peaks.iter().find(|(_, q)| *q >= (best * 0.91).max(0.67))?;
    // Refine short periods using nearby peaks at multiple cycles. A one-
    // sample rounding error matters most at high pitch and in dense EDOs.
    let mut weighted = lag;
    let mut weights = 1.;
    for &(k, q) in peaks {
        let multiple = (k / lag).round();
        if (2.0..=10.0).contains(&multiple)
            && (k - lag * multiple).abs() < (0.09 * lag).max(1.0)
            && q > quality * 0.89
        {
            weighted += k;
            weights += multiple;
        }
    }
    lag = weighted / weights;
    let hz = SR as f64 / lag;
    (49.0..=1900.).contains(&hz).then_some((hz, quality))
}

pub fn range(signal: &[f32], offset: f64, seconds: f64) -> Result<(usize, usize)> {
    if !(0.0..=180.).contains(&offset) || !(0.1..=30.).contains(&seconds) {
        return Err("Выберите фрагмент от 0,1 до 30 секунд".into());
    }
    let start = (offset * RATE as f64).round() as usize;
    let size = signal
        .len()
        .saturating_sub(start)
        .min((seconds * RATE as f64).round() as usize);
    if size < RATE as usize / 10 {
        return Err("В выбранном фрагменте меньше 0,1 секунды".into());
    }
    Ok((start, size))
}
pub fn scan(
    signal: &[f32],
    offset: f64,
    seconds: f64,
    cancelled: &dyn Fn() -> bool,
) -> Result<Scan> {
    let (offset, size) = range(signal, offset, seconds)?;
    let input = decimate(&signal[offset..offset + size]);
    let mut frames = Vec::new();
    let mut max = 0f32;
    for start in (0..input.len() - N - HOP).step_by(HOP) {
        if cancelled() {
            return Err("Распознавание отменено".into());
        }
        let center = &input[start + N / 2..start + N / 2 + HOP];
        let level = (dot(center, center) / HOP as f32).sqrt();
        let mut f = Frame {
            level,
            ..Default::default()
        };
        if level > 0.00005
            && let Some((hz, quality)) = period(&input[start + HOP / 2..start + HOP / 2 + N])
        {
            f.hz = hz;
            f.quality = quality;
        }
        max = max.max(level);
        frames.push(f);
    }
    if max < 0.0001 {
        return Err("В этом участке тишина".into());
    }
    for f in &mut frames {
        f.level /= max;
    }
    Ok(Scan {
        frames,
        offset,
        size,
    })
}

fn median(xs: &[f64]) -> f64 {
    let mut tmp = xs.to_vec();
    let i = tmp.len() / 2;
    let (left, mid, _) = tmp.select_nth_unstable_by(i, f64::total_cmp);
    if i * 2 == xs.len() {
        (*mid + left.iter().copied().fold(f64::NEG_INFINITY, f64::max)) * 0.5
    } else {
        *mid
    }
}
fn segment(
    frames: &[Frame],
    reference: f64,
    floor_db: i32,
    min: usize,
    jump: f64,
) -> (Vec<f64>, Vec<(usize, usize)>) {
    let threshold = 10f32.powf(floor_db as f32 / 20.);
    let raw: Vec<_> = frames
        .iter()
        .map(|f| {
            if f.hz > 0. && f.level >= threshold {
                1200. * (f.hz / reference).log2()
            } else {
                f64::NAN
            }
        })
        .collect();
    let mut pitch = raw.clone();
    // Reject a single spurious octave or fill one short dropout only
    // between reliable observations of a continuous tone.
    for i in 1..raw.len() - 1 {
        let (a, b, c) = (raw[i - 1], raw[i], raw[i + 1]);
        if a.is_finite() && c.is_finite() {
            if b.is_finite() {
                pitch[i] = b.clamp(a.min(c), a.max(c));
            } else if (a - c).abs() < jump && frames[i].level >= threshold * 0.5 {
                pitch[i] = 0.5 * (a + c);
            }
        }
    }
    let mut segments = Vec::new();
    let mut i = 0;
    while i < pitch.len() {
        if !pitch[i].is_finite() {
            i += 1;
            continue;
        }
        let mut start = i;
        while i < pitch.len() && pitch[i].is_finite() {
            i += 1;
        }
        let end = i;
        if end - start < min {
            continue;
        }
        for k in start + min..=end - min {
            if k - start < min {
                continue;
            }
            let diff = (pitch[k] - pitch[k - 1]).abs();
            let left = median(&pitch[k - 4..k]);
            let right = median(&pitch[k..k + 4]);
            let different = (left - right).abs() >= jump
                && diff >= jump * 0.15
                && (pitch[k] - right).abs() <= (pitch[k] - left).abs();
            let level = |a: usize, b: usize| {
                frames[a..b].iter().map(|f| f.level).sum::<f32>() / (b - a) as f32
            };
            let reattack = frames[k].level > frames[k - 1].level * 1.35
                && level(k, k + 3) > level(k - 3, k) * 1.95
                && level(k, k + 3) > 0.08
                && frames[k - 1].level < level(start, k) * 0.75;
            if different || reattack {
                segments.push((start, k));
                start = k;
            }
        }
        segments.push((start, end));
    }
    (pitch, segments)
}
fn round2(v: f64) -> f64 {
    (v * 100.).round() / 100.
}
fn pitch_curve(xs: &[f64], base: f64, positions: &[f64]) -> Vec<Bend> {
    // Split the worst remaining line segment until the record is within
    // 3 cents, or 16 control points. Omit tiny oscillations in steady tones.
    let mut values: Vec<_> = (0..xs.len())
        .map(|i| median(&xs[i.saturating_sub(1)..(i + 2).min(xs.len())]) - base)
        .collect();
    if values.iter().all(|v| v.abs() < 2.) {
        return vec![];
    }
    // Window edges can include a fraction of the preceding or following note.
    if values.len() >= 6 {
        let last = values.len() - 1;
        values[0] = values[1];
        values[last] = values[last - 1];
    }
    let n = values.len() - 1;
    let mut keep = vec![0, n];
    while keep.len() < 16 {
        let mut worst = 3.;
        let mut pos = None;
        for (pair, ab) in keep.windows(2).enumerate() {
            let (a, b) = (ab[0], ab[1]);
            for i in a + 1..b {
                let part = (positions[i] - positions[a]) / (positions[b] - positions[a]);
                let line = values[a] + (values[b] - values[a]) * part;
                let error = (values[i] - line).abs();
                if error > worst {
                    worst = error;
                    pos = Some((pair + 1, i));
                }
            }
        }
        let Some((at, index)) = pos else {
            break;
        };
        keep.insert(at, index);
    }
    keep.into_iter()
        .map(|i| Bend {
            at: (positions[i] * 1_000_000.).round() / 1_000_000.,
            cents: round2(values[i]).clamp(-1200., 1200.),
        })
        .collect()
}

impl Scan {
    pub fn project(&self, p: &Project, o: &Options) -> Result<Value> {
        let at = o.at.unwrap_or(0);
        let grid = o.grid.unwrap_or(0);
        let db = o.floor_db.unwrap_or(-34);
        let min = o.min_ms.unwrap_or(70);
        let jump = o
            .threshold_cents
            .unwrap_or_else(|| (0.61 * 1200. / p.edo as f64).clamp(3., 58.));
        if !(-65..=-12).contains(&db)
            || !(40..=500).contains(&min)
            || !(1.0..=400.).contains(&jump)
            || grid > 16 * PPQ
            || at > p.length()
        {
            return Err("Проверьте чувствительность, позицию и сетку разбора WAV".into());
        }
        if o.track.is_some() && o.instrument.is_some() {
            return Err("Для существующей дорожки оставьте её инструмент".into());
        }
        if let Some(track) = o.track {
            p.track(track)?;
        }
        let (pitch, segments) = segment(
            &self.frames,
            p.reference_hz,
            db,
            min.div_ceil(10) as usize,
            jump,
        );
        if segments.is_empty() {
            return Err("Не удалось выделить ноты. Выберите одноголосную запись без аккомпанемента или уменьшите порог и минимальную длину".into());
        }
        if segments.len() > MAX_NOTES_IN_CLIP {
            return Err(
                "Выделено больше 256 нот. Сократите участок или увеличьте порог смены высоты"
                    .into(),
            );
        }
        let origin = if o.keep_silence == Some(true) {
            0
        } else {
            segments[0].0
        };
        let track = o.track.unwrap_or(p.next_track);
        let mode = o.mode.unwrap_or_default();
        let clock = p.clock();
        let anchor = clock.seconds_at(at as f64);
        let raw_tick = |position: usize| clock.tick_at(anchor + (position - origin) as f64 * 0.01);
        let ticks = |position: usize| {
            let raw = (raw_tick(position) - at as f64).max(0.);
            at + if grid == 0 {
                raw.round() as u32
            } else {
                (raw / grid as f64).round() as u32 * grid
            }
        };
        let mut notes = Vec::new();
        let mut sum_quality = 0.;
        let mut uncertain = Vec::new();
        let mut voiced = 0;
        let mut end_tick = at;
        let mut cents_error = 0.;
        let mut previous = None;
        let mut clipped_curves = 0;
        for (index, (start, end)) in segments.into_iter().enumerate() {
            let xs = &pitch[start..end];
            let typical = median(xs);
            let step = p.grid().nearest(typical);
            let base = p.cents(step);
            let offset = round2(typical - base);
            let fine = if matches!(mode, PitchMode::Snap) {
                0.
            } else {
                offset
            };
            if fine.abs() > 100. {
                return Err("Нужная поправка больше 100 ¢. Выберите привязку к ступеням".into());
            }
            let peak = self.frames[start..end]
                .iter()
                .map(|f| f.level)
                .fold(0., f32::max);
            let quality = self.frames[start..end]
                .iter()
                .map(|f| f64::from(f.quality))
                .sum::<f64>()
                / xs.len() as f64;
            sum_quality += quality;
            cents_error += offset.abs();
            voiced += end - start;
            if quality < 0.86 {
                uncertain.push(index);
            }
            let begin = ticks(start);
            if previous == Some(begin) {
                return Err("Две атаки попали на один шаг сетки. Выберите более мелкий шаг или исходный ритм".into());
            }
            previous = Some(begin);
            end_tick = ticks(end).max(begin + 1);
            let velocity = (32. + peak.sqrt() * 80.).round() as u8;
            let mut note =
                json!({"step":step,"start":begin,"duration":end_tick-begin,"velocity":velocity});
            if fine != 0. {
                note["fine"] = json!(fine);
            }
            if matches!(mode, PitchMode::Curve) {
                // The input frames are evenly spaced in seconds. A change
                // of tempo inside a held note makes their tick spacing vary.
                let first = raw_tick(start);
                let span = (raw_tick(end - 1) - first).max(1e-8);
                let positions: Vec<_> = (start..end)
                    .map(|pos| (raw_tick(pos) - first) / span)
                    .collect();
                let curve = pitch_curve(xs, base + fine, &positions);
                if xs.iter().any(|v| (v - base - fine).abs() > 1200.) {
                    clipped_curves += 1;
                }
                if !curve.is_empty() {
                    note["bend"] = json!(curve);
                }
            }
            notes.push(note);
        }
        let n = notes.len();
        let bars = end_tick.div_ceil(PPQ * p.beats_per_bar);
        if bars > MAX_BARS {
            return Err(
                "Для этой фразы нужно больше 512 тактов. Выберите более короткий участок".into(),
            );
        }
        let mut edits = Vec::new();
        if bars > p.bars {
            edits.push(json!({"op":"settings","bars":bars}));
        }
        if o.track.is_none() {
            edits.push(json!({"op":"add_track","name":crate::language::label("Фраза WAV"),"instrument":o.instrument.unwrap_or(51)}));
        }
        edits.push(json!({"op":"write","track":track,"notes":notes}));
        let ops = serde_json::from_value(json!(edits)).map_err(|e| e.to_string())?;
        edit::edited(p, ops)?;
        Ok(json!({
            "committed":false,"edits":edits,"track":track,"notes":n,"at":at,"to":end_tick,
            "bars":bars.max(p.bars),"offset":self.offset as f64/RATE as f64,
            "analyzed_seconds":self.size as f64/RATE as f64,"trim_seconds":origin as f64/100.,
            "threshold_cents":jump,"mean_periodicity":sum_quality/n as f64,
            "voiced_fraction":voiced as f64/self.frames.len() as f64,"uncertain_indices":uncertain,
            "clipped_curves":clipped_curves,"mean_grid_distance_cents":cents_error/n as f64,
            "usage":"Estimate for a single pitched source only. Inspect the zero-based uncertain_indices, check timing, pitch and any octave errors with preview and piano_roll. Use the returned edits in propose or edit. Existing notes are not removed."
        }))
    }
}

pub fn inbox(w: &Workspace, r: Request, cancelled: &dyn Fn() -> bool) -> Result<Value> {
    let d = w.read()?;
    d.check(r.revision)?;
    let path = w.child("inbox", &r.file, "wav")?;
    let signal = wav::decode(&read_limit(&path, wav::MAX_BYTES as u64)?)?;
    let scan = scan(
        &signal,
        r.offset.unwrap_or(0.),
        r.seconds.unwrap_or(30.),
        cancelled,
    )?;
    let mut result = scan.project(&d.project, &r.options.unwrap_or_default())?;
    result["revision"] = json!(d.revision);
    result["file"] = json!(r.file);
    Ok(result)
}
