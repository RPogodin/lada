//! Take the colour of an object, not its audio. A local WAV becomes two
//! coarse spectral envelopes, two materials, five movements and four macros.
//! The recording, its name, phase and pitch sequence are never stored.
use super::{Family, Patch};
use crate::{
    Result,
    bank::RATE,
    timbres::{FFT, window},
    wav,
};
use serde::Serialize;

#[path = "object.rs"]
mod object;

const WIDTH: usize = 12;
const HOP: usize = RATE as usize / 100;
const SPAN: usize = 290;

#[derive(Clone, Debug, Serialize)]
pub struct Impression {
    pub patch: Patch,
    pub ms: u32,
    pub rise_ms: u32,
}

#[derive(Clone, Copy, Default)]
struct Colour {
    level: f64,
    light: f64,
    air: f64,
    diffuse: f64,
    bands: [f64; WIDTH],
    peaks: object::Peaks,
}

impl Colour {
    fn frame(signal: &[f64], bins: &[(usize, f64); FFT / 2]) -> Self {
        let mut fft = [(0., 0.); FFT];
        window(signal, &mut fft);
        let mut f = Self::default();
        let mut concentration = 0.;
        let mut high = 0.;
        for (&(re, im), &(k, x)) in fft.iter().zip(bins).skip(1) {
            let power = re * re + im * im;
            f.level += power;
            concentration += power * power;
            f.bands[k] += power * (1. - x);
            f.bands[k + 1] += power * x;
            high += power * ((k as f64 + x - 5.) / 4.).clamp(0., 1.);
        }
        // The inverse concentration is small for single pitched modes,
        // larger for many simultaneous modes, and highest for a noisy jet.
        f.peaks = object::peaks(&fft, f.level);
        let sum = f.level.max(1e-12);
        let count = (f.level * f.level / concentration.max(1e-24)).max(1.);
        f.diffuse = ((count.log2() - 1.15) / 6.).clamp(0., 1.);
        let mut total = 0.;
        for (i, p) in f.bands.iter_mut().enumerate() {
            *p /= sum;
            let mass = p.sqrt();
            f.light += i as f64 * mass;
            total += mass;
        }
        f.light = (f.light / (total.max(1e-12) * 10.)).min(1.);
        f.air = (high / sum).sqrt().clamp(0., 1.) * 0.52 + f.diffuse * 0.48;
        f
    }

    fn mean(frames: &[Self], centre: usize, reach: usize) -> Self {
        let mut out = Self::default();
        let mut sum = 0.;
        for (i, f) in frames.iter().enumerate() {
            let dist = i.abs_diff(centre);
            if dist > reach {
                continue;
            }
            let gain = (1. - dist as f64 / (reach + 1) as f64) * f.level.sqrt();
            out.light += gain * f.light;
            out.air += gain * f.air;
            out.diffuse += gain * f.diffuse;
            out.level += gain * f.level;
            for (p, s) in out.bands.iter_mut().zip(f.bands) {
                *p += gain * s;
            }
            sum += gain;
        }
        if sum < 1e-12 {
            return frames[centre];
        }
        out.light /= sum;
        out.air /= sum;
        out.diffuse /= sum;
        out.level /= sum;
        for v in &mut out.bands {
            *v /= sum;
        }
        out
    }

    fn envelope(self) -> [i8; WIDTH] {
        // Equal width on a log-frequency axis. Local smoothing deliberately
        // discards harmonic lines. Quantize to a bounded, portable colour.
        let smoothed: [f64; WIDTH] = std::array::from_fn(|i| {
            let x = self.bands[i] * 0.5
                + self.bands[i.saturating_sub(1)] * 0.25
                + self.bands[(i + 1).min(WIDTH - 1)] * 0.25;
            (x + 0.0016).log2()
        });
        let average = smoothed.iter().sum::<f64>() / WIDTH as f64;
        smoothed.map(|v| ((v - average) * 28.).round().clamp(-126., 126.) as i8)
    }

    // Each profile stores 12 coarse spectral bands and ten short pairs of
    // low/high noise strengths. Attack windows are 10 ms apart. Hold
    // windows span the last two thirds of the gesture, whatever its speed.
    fn profile(self, frames: &[Self], rms: &[f64], loudest: f64, head: bool) -> [i8; 32] {
        let n = frames.len();
        let mut out = [0; 32];
        out[..WIDTH].copy_from_slice(&self.envelope());
        for i in 0..10 {
            let at = if head { i } else { (n - 1) * (9 + i * 2) / 27 };
            if at >= n {
                break;
            }
            let x = if head {
                frames[at]
            } else {
                Self::mean(frames, at, n / 16)
            };
            let noise = (x.diffuse * 1.35).clamp(0., 1.);
            let energy = noise * (rms[at] / loudest).sqrt();
            let air = x.bands[7..].iter().sum::<f64>().clamp(0., 1.);
            out[WIDTH + 2 * i] = (127. * energy * (1. - air).sqrt()).round() as i8;
            out[WIDTH + 2 * i + 1] = (127. * energy * air.sqrt()).round() as i8;
        }
        out
    }

    fn attack(self, fast: f64, fade: f64) -> Family {
        use Family::*;
        if self.light < 0.205 && self.diffuse < 0.23 {
            Bass
        } else if fast < 0.39 {
            self.held(fade)
        } else if self.diffuse > 0.67 {
            Arc
        } else if self.diffuse > 0.39 && self.light > 0.53 {
            Strike
        } else if self.diffuse > 0.39 {
            Flux
        } else if self.light > 0.60 && self.diffuse < 0.25 {
            Glass
        } else if fade > 0.35 {
            Pluck
        } else if self.diffuse > 0.22 {
            Brass
        } else {
            Lead
        }
    }

    fn held(self, fade: f64) -> Family {
        use Family::*;
        if self.light < 0.20 && self.diffuse < 0.25 {
            Bass
        } else if self.light > 0.67 && fade > 0.61 {
            Glass
        } else if self.diffuse > 0.54 {
            Tide
        } else if self.light > 0.62 {
            if self.diffuse < 0.16 { Glass } else { Prism }
        } else if fade > 0.64 && self.diffuse < 0.24 {
            Pluck
        } else if self.diffuse > 0.28 {
            Choir
        } else if self.diffuse < 0.10 && self.light > 0.34 {
            Lead
        } else {
            Pad
        }
    }
}

fn percent(x: f64) -> f32 {
    (100. * x).round().clamp(0., 100.) as f32
}

// Inline transfers over the local editor or MCP bridge have a smaller
// budget than explicit files in the native chooser. Never resolve a path.
pub(crate) fn from_base64(wav: &str) -> Result<Impression> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    const LIMIT: usize = 4 * 1024 * 1024;
    if wav.len() > LIMIT.div_ceil(3) * 4 {
        return Err("Для передачи WAV используйте файл до 4 МиБ".into());
    }
    let bytes = STANDARD
        .decode(wav)
        .map_err(|_| "Нужны данные WAV в формате Base64")?;
    if bytes.len() > LIMIT {
        return Err("Для передачи WAV используйте файл до 4 МиБ".into());
    }
    from_wav(&bytes)
}

pub fn from_wav(bytes: &[u8]) -> Result<Impression> {
    let mut source = wav::decode(bytes)?;
    // Remove subsonic handling noise before placing the first frame.
    // Forward/backward passes leave the onset in place.
    let alpha = 1. - (-std::f32::consts::TAU * 32. / RATE as f32).exp();
    for _ in 0..2 {
        let mut low = source[0];
        for value in &mut source {
            low += alpha * (*value - low);
            *value -= low;
        }
        source.reverse();
    }
    let rms: Vec<_> = source
        .chunks(HOP)
        .map(|w| (w.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / HOP as f64).sqrt())
        .collect();
    let peak = rms.iter().copied().fold(0., f64::max);
    if peak < 1e-8 {
        return Err("WAV содержит только тишину".into());
    }
    let at = rms
        .iter()
        .position(|v| *v >= peak * 0.11)
        .ok_or("WAV содержит только тишину")?;
    let levels = &rms[at..(at + SPAN).min(rms.len())];
    let loudest = levels.iter().copied().fold(0., f64::max);
    let rise = levels
        .iter()
        .position(|v| *v >= loudest * 0.68)
        .unwrap_or_default();
    let n = levels
        .iter()
        .rposition(|v| *v >= loudest * 0.058)
        .unwrap_or(0)
        + 1;
    let levels = &levels[..n];
    // A soft scrape can precede a hard impact. Preserve the edge of a
    // latch or a key striking metal, even when the object moved first.
    let edge = levels[..(rise + 4).min(n)]
        .windows(3)
        .map(|w| (w[2] - w[0]) / loudest)
        .fold(0., f64::max);
    let fast = (1. / (1. + (rise as f64 / 4.2).powf(1.3))).max((edge * 1.35).min(1.));
    let strength = |w: &[f64]| w.iter().sum::<f64>() / (w.len() as f64 * loudest);
    let sustain = strength(&levels[n * 2 / 3..]);
    let fade = (1. - sustain).clamp(0., 1.);
    let start = at * HOP;
    let mut signal = vec![0.; FFT / 2];
    signal.extend(
        source[start..(start + n * HOP).min(source.len())]
            .iter()
            .map(|v| f64::from(*v)),
    );
    signal.resize(n * HOP + FFT, 0.);
    let bins = std::array::from_fn(|i| {
        let hz = i as f64 * RATE as f64 / FFT as f64;
        let x = ((hz.max(80.) / 80.).log2() * 1.5).clamp(0., 11.);
        let index = (x as usize).min(WIDTH - 2);
        (index, x - index as f64)
    });
    let frames: Vec<_> = (0..n)
        .map(|i| Colour::frame(&signal[i * HOP..], &bins))
        .collect();
    let head = Colour::mean(&frames, rise.min(9), 5);
    let body = Colour::mean(&frames, n * 2 / 3, (n / 3).max(1));
    let ringing = object::measure(&frames, rise);
    // Distinguish e.g. a glass tap from a plucked string of the same
    // brightness. A strong, stable non-harmonic mode suggests a stiff body.
    let crystal = ringing.is_some_and(|sides| {
        sides[0].iter().any(|&[cents, level, _]| {
            let ratio = (f64::from(cents) / 1200.).exp2();
            level >= 27 && (1200. * (ratio / ratio.round()).log2()).abs() > 49.
        })
    }) && head.light > 0.35
        && (head.diffuse < 0.36 || (body.diffuse < 0.08 && body.light > 0.41))
        && fast > 0.43;
    let family = if crystal {
        Family::Glass
    } else {
        head.attack(fast, fade)
    };
    let arrival = if crystal && body.diffuse < 0.25 {
        Family::Glass
    } else {
        body.held(fade)
    };
    let mut movement = 0.;
    let path = std::array::from_fn(|i| {
        let loc = (n - 1) * i / 4;
        let f = Colour::mean(&frames, loc, if i == 0 { 3 } else { (n / 6).max(2) });
        let amp = strength(&levels[loc.saturating_sub(2)..(loc + 3).min(n)]);
        let lift = ((f.light - 0.18) * 1.13 + 0.21 * (amp - 0.45) + 0.13).clamp(0.06, 0.96);
        let air = (0.12 + 0.65 * f.air + 0.18 * (1. - amp) + 0.11 * f.light).clamp(0.04, 0.97);
        if i > 0 {
            movement += (head.light - f.light).abs() + (f.air - head.air).abs();
        }
        [percent(lift), percent(air)]
    });
    // The energy curve drives the speed and reach of the new instrument.
    // Avoid locking a sustained note to the duration of a source file.
    let time = (n as f64 * 0.01 * (0.62 + 0.22 * sustain)).clamp(0.08, 2.7);
    let patch = Patch {
        family,
        arrival: (arrival != family).then_some(arrival),
        path,
        punch: percent(0.12 + 0.69 * fast + 0.10 * head.diffuse),
        bloom: percent((time / 0.065).log2() / 5.5),
        motion: percent((0.16 + 0.26 * movement + 0.18 * head.diffuse).min(0.79)),
        space: percent((0.22 + 0.30 * body.air + 0.17 * (1. - fast) + 0.19 * fade).min(0.74)),
        charge: fast >= 0.72,
        ringing,
        imprint: Some([
            head.profile(&frames, levels, loudest, true),
            body.profile(&frames, levels, loudest, false),
        ]),
    };
    patch.check()?;
    Ok(Impression {
        patch,
        ms: n as u32 * 10,
        rise_ms: rise as u32 * 10,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rift::{Direction, Part, preset};

    fn sample(f: f32, gain: f32, leading: usize, ramp: usize) -> Vec<u8> {
        let mut bytes = Vec::new();
        wav::header(&mut bytes, (leading + 24_000) as u32, 1, 16, RATE).unwrap();
        bytes.resize(44 + leading * 2, 0);
        for i in 0..24_000 {
            let tone = (std::f32::consts::TAU * f * i as f32 / RATE as f32).sin();
            let amp = (i.min(ramp) as f32 / ramp as f32) * gain;
            bytes.extend(wav::pcm16(amp * tone));
        }
        bytes
    }
    #[test]
    fn colour_follows_spectrum_and_rise_and_ignores_initial_silence() {
        let low = from_wav(&sample(112., 0.82, 0, 44)).unwrap();
        let high = from_wav(&sample(1980., 0.82, 0, 44)).unwrap();
        let distant = from_wav(&sample(1980., 0.82, 9600, 16_000)).unwrap();
        let padded = from_wav(&sample(112., 0.82, 9600, 44)).unwrap();
        assert_eq!(low.patch, padded.patch);
        assert!(low.patch.punch > distant.patch.punch + 35.);
        assert!(distant.rise_ms > 100);
        assert_eq!(low.patch.family, Family::Bass);
        assert!(high.patch.path[2][0] > low.patch.path[2][0] + 42.);
        assert_ne!(high.patch.imprint, low.patch.imprint);
        for x in [&low, &high, &distant] {
            let text = serde_json::to_string(&x.patch).unwrap();
            assert!(text.len() < 650);
            assert_eq!(serde_json::from_str::<Patch>(&text).unwrap(), x.patch);
        }
        assert!(from_wav(b"RIFF").is_err());
        assert!(from_wav(&sample(88., 0., 0, 44)).is_err());
    }
    #[test]
    fn glass_modes_keep_their_intervals_and_decay_but_leave_the_played_pitch_free() {
        let analyse = |shift: f64, gain: f64| {
            let mut wav = Vec::new();
            wav::header(&mut wav, 24000, 1, 16, RATE).unwrap();
            for frame in 0..24000 {
                let t = frame as f64 / RATE as f64;
                let tone = |hz: f64, fall: f64| {
                    (std::f64::consts::TAU * hz * shift * t).sin() * (-fall * t).exp()
                };
                let y = 0.4 * tone(648., 5.) + 0.4 * tone(1780., 16.) + 0.2 * tone(3853., 37.);
                wav.extend(wav::pcm16((y * gain) as f32));
            }
            from_wav(&wav).unwrap().patch
        };
        let p = analyse(1., 0.95);
        assert_eq!(p.family, Family::Glass);
        let ringing = p.ringing.unwrap();
        let other = analyse(1.09, 0.31).ringing.unwrap();
        for (i, (ratio, decay)) in [
            (2.0_f64, 200_u16),
            (2. * 1780. / 648., 63),
            (2. * 3853. / 648., 27),
        ]
        .into_iter()
        .enumerate()
        {
            let cents = (ratio.log2() * 1200.).round() as u16;
            for x in [ringing[0][i], other[0][i]] {
                assert!(x[0].abs_diff(cents) <= 4, "{x:?}");
                assert!(x[2].abs_diff(decay) <= 5, "{x:?}");
            }
        }
        let plain = preset(2).unwrap().patch;
        let attack = plain.borrow_part(p, Part::Attack);
        assert_eq!(attack.ringing.unwrap(), [ringing[0], [[0; 3]; 4]]);
        assert!(attack.borrow_part(plain, Part::Attack).ringing.is_none());
        let reverse = p.towards(Direction::Reverse, 100.).unwrap();
        assert_eq!(reverse.ringing.unwrap(), [ringing[1], ringing[0]]);
        let mut bad = p;
        bad.ringing.as_mut().unwrap()[0][0][2] = 0;
        assert!(bad.check().is_err());
        let mut bad = p;
        bad.imprint = None;
        assert!(bad.check().is_err());
        assert_eq!(
            from_wav(&sample(400., 0.7, 480, 500))
                .unwrap()
                .patch
                .ringing,
            None
        );
    }

    #[test]
    fn handling_noise_before_a_strike_cannot_turn_it_into_a_bass() {
        let mut bytes = Vec::new();
        wav::header(&mut bytes, 48_000, 1, 16, RATE).unwrap();
        let mut seed = 17_u32;
        for i in 0..48_000 {
            let time = i as f32 / RATE as f32;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let mut s = 0.07 * (std::f32::consts::TAU * 8. * time).sin();
            if time >= 0.36 {
                s += (seed as i32 as f32 / i32::MAX as f32) * 0.84 * (-13. * (time - 0.36)).exp();
            }
            bytes.extend(wav::pcm16(s));
        }
        let sound = from_wav(&bytes).unwrap();
        assert_ne!(sound.patch.family, Family::Bass);
        assert!(sound.patch.punch > 70.);
        assert!(sound.ms < 410);
        assert!(
            sound.patch.imprint.unwrap()[0][12..]
                .iter()
                .any(|&v| v > 32)
        );
    }
    #[test]
    fn a_partial_copy_and_reverse_only_move_the_matching_half() {
        let instrument = from_wav(&sample(830., 0.7, 480, 2100)).unwrap().patch;
        let preset = preset(1).unwrap().patch;
        let blended = preset.borrow_part(instrument, Part::Hold);
        let bands = blended.imprint.unwrap();
        assert_eq!(bands[0], [0; 32]);
        assert_eq!(bands[1], instrument.imprint.unwrap()[1]);
        let reverse = blended.towards(Direction::Reverse, 100.).unwrap();
        assert_eq!(reverse.imprint.unwrap(), [bands[1], bands[0]]);
        assert_eq!(reverse.towards(Direction::Reverse, 100.).unwrap(), blended);
        assert!(blended.borrow_part(preset, Part::Hold).imprint.is_none());
    }
}
