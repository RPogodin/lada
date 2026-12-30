//! WAV is the interchange format for recording, Sound and local samples.
//! Frames in sample storage are mono signed PCM16, 48 kHz, little-endian.
use crate::{Result, bank::RATE};
use std::io::{self, Write};

pub const MAX_BYTES: usize = 80 * 1024 * 1024;
pub const MAX_FRAMES: usize = RATE as usize * 180;

pub fn header(
    out: &mut impl Write,
    frames: u32,
    channels: u16,
    bits: u16,
    rate: u32,
) -> io::Result<()> {
    let align = channels * bits / 8;
    let size = frames
        .checked_mul(align as u32)
        .filter(|n| *n <= u32::MAX - 36)
        .ok_or_else(|| io::Error::other("Файл превышает лимит WAV 4 ГБ. Сократите участок"))?;
    out.write_all(b"RIFF")?;
    out.write_all(&(36 + size).to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?;
    out.write_all(&16u32.to_le_bytes())?;
    out.write_all(&1u16.to_le_bytes())?;
    out.write_all(&channels.to_le_bytes())?;
    out.write_all(&rate.to_le_bytes())?;
    out.write_all(&(rate * align as u32).to_le_bytes())?;
    out.write_all(&align.to_le_bytes())?;
    out.write_all(&bits.to_le_bytes())?;
    out.write_all(b"data")?;
    out.write_all(&size.to_le_bytes())
}
pub fn pcm16(x: f32) -> [u8; 2] {
    ((x.clamp(-1., 1.) * 32767.).round() as i16).to_le_bytes()
}
pub fn pcm24(x: f32) -> [u8; 3] {
    let b = ((x.clamp(-1., 1.) * 8388607.).round() as i32).to_le_bytes();
    [b[0], b[1], b[2]]
}
pub fn decode_pcm(pcm: &[u8]) -> Vec<f32> {
    pcm.as_chunks::<2>()
        .0
        .iter()
        .map(|p| i16::from_le_bytes([p[0], p[1]]) as f32 / 32768.)
        .collect()
}
fn word(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}
fn dword(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}
fn decode_sample(data: &[u8], kind: u16, bits: u16) -> Result<f32> {
    let x = match (kind, bits) {
        (1, 8) => (data[0] as f32 - 128.) / 128.,
        (1, 16) => (word(data) as i16) as f32 / 32768.,
        (1, 24) => i32::from_le_bytes([0, data[0], data[1], data[2]]) as f32 / 2147483648.,
        (1, 32) => (dword(data) as i32) as f32 / 2147483648.,
        (3, 32) => f32::from_bits(dword(data)),
        (3, 64) => f64::from_le_bytes(data[..8].try_into().unwrap()) as f32,
        _ => return Err("Нужен WAV PCM 8/16/24/32 бит или float 32/64".into()),
    };
    if !x.is_finite() {
        return Err("Некорректный уровень в WAV".into());
    }
    Ok(x.clamp(-8., 8.))
}
/// Read mono samples without resampling. A wavetable's frame boundaries
/// are sample offsets. Resampling to the playback rate would shift them.
fn read_mono(data: &[u8], cycles: bool) -> Result<(Vec<f32>, u32)> {
    if data.len() < 44 || data.len() > MAX_BYTES || &data[..4] != b"RIFF" || &data[8..12] != b"WAVE"
    {
        return Err("Нужен WAV до 80 МиБ".into());
    }
    let (mut fmt, mut audio) = (None, None);
    let mut pos = 12;
    while pos + 8 <= data.len() {
        let len = dword(&data[pos + 4..]) as usize;
        let chunk = data.get(pos + 8..pos + 8 + len).ok_or("Оборванный WAV")?;
        match &data[pos..pos + 4] {
            b"fmt " => fmt = Some(chunk),
            b"data" => audio = Some(chunk),
            _ => {}
        }
        pos += 8 + len + (len % 2);
    }
    let fmt = fmt
        .filter(|f| f.len() >= 16)
        .ok_or("Нет описания формата WAV")?;
    let audio = audio.ok_or("В WAV нет блока data")?;
    let mut kind = word(fmt);
    if kind == 0xfffe && fmt.len() >= 40 {
        kind = word(&fmt[24..]);
    }
    let channels = word(&fmt[2..]) as usize;
    let rate = dword(&fmt[4..]);
    let align = word(&fmt[12..]) as usize;
    let bits = word(&fmt[14..]);
    let size = (bits / 8) as usize;
    if !(8000..=192000).contains(&rate)
        || !(1..=8).contains(&channels)
        || size == 0
        || align != size * channels
        || !audio.len().is_multiple_of(align)
    {
        return Err("Проверьте разрядность, число каналов и частоту WAV (8–192 кГц)".into());
    }
    let len = audio.len() / align;
    if cycles {
        if !(32..=1_048_576).contains(&len) {
            return Err("Для таблицы Wave нужно от 32 до 1 048 576 отсчётов".into());
        }
    } else if len < (rate as usize).div_ceil(100) || len > rate as usize * 180 {
        return Err("Допускается звук от 10 мс до 180 с".into());
    }
    let mut mono = Vec::with_capacity(len);
    for f in audio.chunks_exact(align) {
        let mut v = 0.;
        for c in f.chunks_exact(size) {
            v += decode_sample(c, kind, bits)?;
        }
        mono.push(v / channels as f32);
    }
    Ok((mono, rate))
}
pub(crate) fn cycles(data: &[u8]) -> Result<Vec<f32>> {
    Ok(read_mono(data, true)?.0)
}
pub fn decode(data: &[u8]) -> Result<Vec<f32>> {
    let (mono, rate) = read_mono(data, false)?;
    let mut mono = crate::resample::convert(mono, rate, RATE);
    let len = mono.len();
    if len > MAX_FRAMES {
        return Err("Запись длиннее трёх минут".into());
    }
    let dc = mono.iter().map(|x| *x as f64).sum::<f64>() / len as f64;
    let mut peak = 0f32;
    for x in &mut mono {
        *x -= dc as f32;
        peak = peak.max(x.abs());
    }
    if peak < 0.0001 {
        return Err("WAV содержит только тишину".into());
    }
    for x in &mut mono {
        *x *= 0.90 / peak;
    }
    Ok(mono)
}
/// Normalised square difference, picking the earliest strong local maximum
/// of periodic similarity to avoid the octave-down ambiguity of autocorrelation.
pub fn pitch(samples: &[f32]) -> Option<(f64, f64)> {
    pitch_window(samples, true)
}
fn pitch_window(samples: &[f32], early_exit: bool) -> Option<(f64, f64)> {
    if samples.len() < 1200 {
        return None;
    }
    let first = samples.iter().position(|v| v.abs() > 0.03)?;
    let start = (first + RATE as usize / 12).min(samples.len() / 3);
    let part = &samples[start..(start + 14400).min(samples.len())];
    let len = (part.len() / 2).min(8192);
    let max = (len - 1).min(2400);
    let mut nsdf = vec![0f64; max + 1];
    let mut best = 0f64;
    let mut used = max;
    for delay in 1..=max {
        let (mut prod, mut energy) = (0f64, 0f64);
        for i in 0..len {
            let a = part[i] as f64;
            let b = part[i + delay] as f64;
            prod += a * b;
            energy += a * a + b * b;
        }
        nsdf[delay] = 2. * prod / energy.max(1e-10);
        if delay >= 10 {
            best = best.max(nsdf[delay]);
        }
        // 2ab <= a² + b² bounds the similarity by 1. Once the first
        // eligible peak clears 0.93 it will remain eligible, even if a
        // later peak raises the relative threshold. No earlier rejected
        // peak can become eligible as the threshold only grows.
        if early_exit
            && delay >= 11
            && nsdf[delay - 1] >= 0.93000001
            && nsdf[delay - 1] > nsdf[delay - 2]
            && nsdf[delay - 1] >= nsdf[delay]
            && let Some(i) = first_peak(&nsdf, best, delay)
            && nsdf[i] >= 0.93000001
        {
            used = delay;
            break;
        }
    }
    let peak = first_peak(&nsdf, best, used)?;
    let (a, b, c) = (nsdf[peak - 1], nsdf[peak], nsdf[peak + 1]);
    let offset = 0.5 * (a - c) / (a - 2. * b + c);
    Some((RATE as f64 / (peak as f64 + offset), b))
}
fn first_peak(nsdf: &[f64], best: f64, max: usize) -> Option<usize> {
    (10..max).find(|&i| {
        nsdf[i] >= (best * 0.93).max(0.65) && nsdf[i] > nsdf[i - 1] && nsdf[i] >= nsdf[i + 1]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn early_peak_matches_complete_search() {
        let mut count = 0;
        for hz in [
            28., 55., 116., 207.65, 392., 440.5, 831., 1200., 2795., 4020.,
        ] {
            for third in [0., 0.4, 1.3, 2.4, 4., 7.] {
                for vibrato in [0., 1.4] {
                    let audio = (0..22000)
                        .map(|i| {
                            let t = i as f64 / 48000.;
                            let a = std::f64::consts::TAU * hz * t + vibrato * (29. * t).sin();
                            ((a.sin() + third * (3. * a).cos()) / (1. + third)) as f32
                        })
                        .collect::<Vec<_>>();
                    assert_eq!(pitch_window(&audio, false), pitch(&audio));
                    count += 1;
                }
            }
        }
        eprintln!("Identical pitch results against full search on {count} synthesized signals");
    }
    #[test]
    fn detect_and_decode() {
        for rate in [32000, 44100, 48000, 96000] {
            let mut data = vec![];
            header(&mut data, rate / 2, 2, 24, rate).unwrap();
            for i in 0..rate / 2 {
                let x = (std::f32::consts::TAU * 329.63 * i as f32 / rate as f32).sin();
                for _ in 0..2 {
                    data.extend(pcm24(x * 0.63));
                }
            }
            let samples = decode(&data).unwrap();
            assert_eq!(samples.len(), 24000);
            let (hz, q) = pitch(&samples).unwrap();
            assert!((hz - 329.63).abs() < 0.1 && q > 0.98);
            assert!(decode(&data[..data.len() - 1]).is_err());
        }
    }
}
