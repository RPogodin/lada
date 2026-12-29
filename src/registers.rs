//! Split one authorized recording into playable registers. Coordinates
//! always refer to the decoded 48 kHz mono signal. Scanning is read-only.
//! An automatic boundary is a suggestion, not a condition for import.
use crate::{
    Result,
    bank::RATE,
    music::{MAX_REGISTERS, valid_name},
    synth::Audio,
    wav,
    workspace::{self, PreparedSound, Workspace},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const MS: usize = RATE as usize / 1000;
const FRAME: usize = 5 * MS;
const MIN: usize = 30 * MS;
pub type Cut = (u32, u32, Option<f64>);

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Reading {
    pub from: u32,
    pub to: u32,
    pub root_hz: Option<f64>,
    pub periodicity: Option<f64>,
    pub drift_cents: Option<f64>,
    pub check_pitch: bool,
    pub peak: f32,
}

pub struct Sheet {
    pub signal: Audio,
    cache: BTreeMap<(u32, u32), Reading>,
}

fn normalized(slice: &[f32]) -> Result<Vec<f32>> {
    let mean = (slice.iter().map(|&v| v as f64).sum::<f64>() / slice.len() as f64) as f32;
    let peak = slice.iter().map(|&x| (x - mean).abs()).fold(0., f32::max);
    if peak < 0.0001 {
        return Err("В этом регистре тишина".into());
    }
    Ok(slice.iter().map(|&x| (x - mean) * (0.90 / peak)).collect())
}

fn measure(slice: &[f32], from: u32, to: u32) -> Reading {
    let mut pitches = vec![];
    if let Ok(data) = normalized(slice) {
        let size = data.len().min(MS * 400);
        let last = data.len() - size;
        // For longer takes, sample the body in addition to the onset.
        // Skip the very end where only a release or noise may be present.
        for start in [0, last / 3, 2 * last / 3] {
            if let Some((hz, power)) = wav::pitch(&data[start..start + size])
                && (20.0..=5000.0).contains(&hz)
            {
                pitches.push((hz, power));
            }
            if last < 100 * MS {
                break;
            }
        }
    }
    pitches.sort_by(|a, b| a.0.total_cmp(&b.0));
    let best = if pitches.len() == 3 {
        Some(pitches[1])
    } else {
        pitches.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1))
    };
    let drift = if pitches.len() > 1 {
        Some(1200. * (pitches.last().unwrap().0 / pitches[0].0).log2())
    } else {
        None
    };
    Reading {
        from,
        to,
        root_hz: best.map(|p| p.0),
        periodicity: best.map(|p| p.1),
        drift_cents: drift,
        check_pitch: best.is_none_or(|p| p.1 < 0.85)
            || drift.is_some_and(|v| v > 22.)
            || (slice.len() > MS * 600 && pitches.len() < 2),
        peak: slice.iter().map(|x| x.abs()).fold(0., f32::max),
    }
}

impl Sheet {
    pub fn from_bytes(raw: &[u8]) -> Result<Self> {
        Ok(Self {
            signal: wav::decode(raw)?.into(),
            cache: BTreeMap::new(),
        })
    }
    pub fn inbox(w: &Workspace, stem: &str) -> Result<Self> {
        let file = w.child("inbox", stem, "wav")?;
        Self::from_bytes(&workspace::read_limit(&file, wav::MAX_BYTES as u64)?)
    }
    pub fn waveform(&self) -> Vec<(i16, i16)> {
        summarize(&self.signal)
    }
    pub fn detail(&self, from: usize, to: usize) -> Result<Vec<(i16, i16)>> {
        let part = self
            .signal
            .get(from..to)
            .filter(|s| s.len() >= MIN)
            .ok_or("Проверьте границы увеличения")?;
        Ok(summarize(part))
    }
}
fn summarize(signal: &[f32]) -> Vec<(i16, i16)> {
    signal
        .chunks(signal.len().div_ceil(1280))
        .map(|row| {
            let (low, high) = row
                .iter()
                .fold((0f32, 0f32), |(l, h), &v| (l.min(v), h.max(v)));
            ((low * 32767.) as i16, (high * 32767.) as i16)
        })
        .collect()
}
impl Sheet {
    pub fn read(&mut self, from: u32, to: u32) -> Result<Reading> {
        if to as usize > self.signal.len() || (to.saturating_sub(from) as usize) < MIN {
            return Err("Для регистра выберите от 30 мс в пределах записи".into());
        }
        if let Some(r) = self.cache.get(&(from, to)) {
            return Ok(*r);
        }
        let r = measure(&self.signal[from as usize..to as usize], from, to);
        if self.cache.len() >= 128 {
            self.cache.pop_first();
        }
        self.cache.insert((from, to), r);
        Ok(r)
    }
    pub fn scan(
        &mut self,
        floor_db: Option<f64>,
        gap_ms: Option<u32>,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Value> {
        let floor = floor_db.unwrap_or(-36.);
        let gap = gap_ms.unwrap_or(100);
        if !(-66.0..=-12.).contains(&floor) || !(25..=500).contains(&gap) {
            return Err("Порог от −66 до −12 дБ, пауза от 25 до 500 мс".into());
        }
        let energy: Vec<f64> = self
            .signal
            .chunks(FRAME)
            .map(|row| row.iter().map(|&x| x as f64 * x as f64).sum::<f64>() / row.len() as f64)
            .collect();
        let top = energy.iter().copied().fold(0., f64::max);
        let threshold = top * 10f64.powf(floor / 10.);
        let mut islands = Vec::new();
        let mut active = None;
        let mut last = 0;
        for (i, &power) in energy.iter().enumerate() {
            if i % 2048 == 0 && cancel() {
                return Err("Разбор записи отменён".into());
            }
            let high = power >= threshold;
            let in_body = active.is_some() && power >= threshold * 0.25;
            if high || in_body {
                active.get_or_insert(i);
                last = i + 1;
            } else if (i + 1 - last) * 5 >= gap as usize
                && let Some(start) = active.take()
            {
                islands.push((start, last));
            }
        }
        if let Some(start) = active {
            islands.push((start, last));
        }
        let mut registers = Vec::new();
        let mut total = 0;
        for (start, end) in islands {
            if (end - start) * 5 < 55 {
                continue;
            }
            total += 1;
            if registers.len() >= MAX_REGISTERS {
                continue;
            }
            if cancel() {
                return Err("Разбор записи отменён".into());
            }
            let from = (start * FRAME).saturating_sub(8 * MS);
            let to = (end * FRAME + (gap as usize / 2).min(60) * MS).min(self.signal.len());
            let mut r = self.read(from as u32, to as u32)?;
            if let Some(hz) = r.root_hz
                && registers.iter().any(|v: &Reading| {
                    v.root_hz
                        .is_some_and(|k| 1200. * (k / hz).log2().abs() < 18.)
                })
            {
                r.check_pitch = true;
            }
            registers.push(r);
        }
        let slices = registers
            .iter()
            .map(|r| (r.from, r.to, r.root_hz))
            .collect::<Vec<_>>();
        let check = registers
            .iter()
            .enumerate()
            .filter_map(|(i, r)| r.check_pitch.then_some(i))
            .collect::<Vec<_>>();
        Ok(
            json!({"rate":RATE,"frames":self.signal.len(),"detected":total,"floor_db":floor,"gap_ms":gap,
            "registers":registers,"slices":slices,"check_indices":check,
            "usage":"Review check_indices (zero-based). Edit slices [start frame,exclusive end,Hz or null] at 48000 Hz. Use wav.slices with file and track in sound_preview or propose."}),
        )
    }

    pub fn prepare(
        &mut self,
        cuts: &[Cut],
        label: &str,
        looped: bool,
    ) -> Result<Vec<PreparedSound>> {
        if !valid_name(label) {
            return Err("Выберите короткое имя инструмента".into());
        }
        if !(1..=MAX_REGISTERS).contains(&cuts.len()) {
            return Err("Нужно от одного до 16 участков".into());
        }
        let mut right = 0;
        let mut prepared = Vec::new();
        for (i, &(from, to, override_hz)) in cuts.iter().enumerate() {
            if from < right {
                return Err("Регистры должны идти по времени без пересечений".into());
            }
            right = to;
            let r = self.read(from, to)?;
            let estimate = r.root_hz.zip(r.periodicity);
            let mut data = normalized(&self.signal[from as usize..to as usize])?;
            // A hand-drawn cut can end on a large sample. Fade only the
            // last few milliseconds to silence before releasing a voice.
            for (j, x) in data.iter_mut().rev().take(4 * MS).enumerate() {
                *x *= j as f32 / (4 * MS) as f32;
            }
            let name = if i == 0 {
                label.to_owned()
            } else {
                format!(
                    "{} · {}",
                    label.chars().take(88).collect::<String>().trim_end(),
                    i + 1
                )
            };
            let sound = Workspace::prepare_decoded(data, &name, override_hz, looped, estimate)
                .map_err(|why| format!("Регистр {}. {why}", i + 1))?;
            if prepared
                .iter()
                .any(|s: &PreparedSound| (s.sample.root_hz - sound.sample.root_hz).abs() < 0.000001)
            {
                return Err("Для каждого регистра нужна отдельная опорная частота".into());
            }
            prepared.push(sound);
        }
        Ok(prepared)
    }
}

#[cfg(test)]
mod tests;
