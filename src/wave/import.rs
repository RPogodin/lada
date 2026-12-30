//! A Wave preset stores Fourier coefficients, never the WAV path or its
//! metadata. Preserve phase and relative frame levels through the sweep.
use crate::{Result, wav};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

const PARTIALS: usize = 64;
const FRAMES: usize = 16;
const VERSION: u8 = 1;
type Frame = [[i16; 2]; PARTIALS];

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(try_from = "String", into = "String")]
pub struct Table(pub(super) Arc<[Frame]>);

impl Table {
    /// cycle = 0 treats the entire file as one cycle, regardless of rate.
    pub fn read(data: &[u8], cycle: usize) -> Result<Self> {
        let samples = wav::cycles(data)?;
        let size = if cycle == 0 { samples.len() } else { cycle };
        if !(32..=8192).contains(&size)
            || !samples.len().is_multiple_of(size)
            || samples.len() / size > 256
        {
            return Err("Для Wave нужен WAV с 1–256 полными периодами по 32–8192 отсчёта. Проверьте длину периода".into());
        }
        let count = samples.len() / size;
        let keep = count.min(FRAMES);
        let unit: Vec<_> = (0..size)
            .map(|i| (std::f64::consts::TAU * i as f64 / size as f64).sin_cos())
            .collect();
        let mut frames = Vec::with_capacity(keep);
        let mut peak = 0f64;
        for i in 0..keep {
            // Include both endpoints, even when reducing a 256-frame table.
            let index = (i * (count - 1) + (keep - 1) / 2) / (keep - 1).max(1);
            let block = &samples[index * size..][..size];
            let mut frame = [[0.; 2]; PARTIALS];
            // DC and the ambiguous Nyquist component are intentionally absent.
            for k in 1..=PARTIALS.min((size - 1) / 2) {
                let mut sin = 0.;
                let mut cos = 0.;
                for (j, &sample) in block.iter().enumerate() {
                    let (s, c) = unit[(j * k) % size];
                    sin += sample as f64 * s;
                    cos += sample as f64 * c;
                }
                let scale = 2. / size as f64;
                frame[k - 1] = [sin * scale, cos * scale];
                peak = peak.max(sin.abs().max(cos.abs()) * scale);
            }
            frames.push(frame);
        }
        if peak < 0.00001 {
            return Err("В WAV нет слышимых гармоник для таблицы Wave".into());
        }
        let out: Vec<Frame> = frames
            .into_iter()
            .map(|frame| frame.map(|pair| pair.map(|x| (x * 32767. / peak).round() as i16)))
            .collect();
        Ok(Self(out.into()))
    }
    pub fn frames(&self) -> usize {
        self.0.len()
    }
}

impl TryFrom<String> for Table {
    type Error = String;
    fn try_from(s: String) -> Result<Self> {
        const ERROR: &str = "Некорректная волновая таблица Wave";
        const WIDTH: usize = PARTIALS * 4;
        if s.len() > (1 + WIDTH * FRAMES).div_ceil(3) * 4 {
            return Err(ERROR.into());
        }
        let bytes = STANDARD.decode(s).map_err(|_| ERROR)?;
        let Some((&VERSION, data)) = bytes.split_first() else {
            return Err(ERROR.into());
        };
        if data.is_empty()
            || data.len() > WIDTH * FRAMES
            || !data.len().is_multiple_of(WIDTH)
            || data.iter().all(|&b| b == 0)
        {
            return Err(ERROR.into());
        }
        let frames: Vec<Frame> = data
            .as_chunks::<WIDTH>()
            .0
            .iter()
            .map(|chunk| {
                std::array::from_fn(|i| {
                    std::array::from_fn(|j| {
                        let k = i * 4 + j * 2;
                        i16::from_le_bytes([chunk[k], chunk[k + 1]])
                    })
                })
            })
            .collect();
        Ok(Self(frames.into()))
    }
}
impl From<Table> for String {
    fn from(table: Table) -> Self {
        let mut bytes = Vec::with_capacity(1 + PARTIALS * 4 * table.frames());
        bytes.push(VERSION);
        for f in table.0.iter() {
            for x in f.iter().flatten() {
                bytes.extend(x.to_le_bytes());
            }
        }
        STANDARD.encode(bytes)
    }
}
