use crate::{
    Result, bank,
    modulation::Axis,
    music::*,
    synth::{Cache, Region, Render},
    workspace::{Workspace, atomic_output},
};
use schemars::JsonSchema;
use serde::Deserialize;
use std::{io::Write, path::Path};

pub(crate) mod tun;

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Wav,
    Mid,
    Mid1,
    Midstems,
    Mpe,
    Scl,
    Kbm,
    Tun,
    Scala,
    Lada,
    Stems,
}
impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Mid | Self::Mid1 => "mid",
            Self::Midstems => "midstems",
            Self::Mpe => "mpe",
            Self::Scl => "scl",
            Self::Kbm => "kbm",
            Self::Tun => "tun",
            Self::Scala => "scala",
            Self::Lada => "lada",
            Self::Stems => "stems",
        }
    }
}
pub fn export(
    w: &Workspace,
    p: &Project,
    path: &Path,
    format: Format,
    region: Region,
) -> Result<()> {
    write_output(w, p, path, format, region, false)
}
pub fn write_output(
    w: &Workspace,
    p: &Project,
    path: &Path,
    format: Format,
    region: Region,
    replace: bool,
) -> Result<()> {
    monitored(w, p, path, format, region, replace, &mut |_| Ok(()))
}
pub fn monitored(
    w: &Workspace,
    p: &Project,
    path: &Path,
    format: Format,
    region: Region,
    replace: bool,
    progress: &mut dyn FnMut(f32) -> Result<()>,
) -> Result<()> {
    p.validate()?;
    progress(0.)?;
    if region.looping && !matches!(format, Format::Wav | Format::Stems) {
        return Err("Одним оборотом можно экспортировать WAV или дорожки WAV".into());
    }
    if matches!(format, Format::Scala) {
        return crate::scala::package(p, path, region, progress);
    }
    if matches!(format, Format::Stems | Format::Midstems | Format::Mpe) {
        return stems(w, p, path, region, format, progress);
    }
    atomic_output(path, replace, |out| match format {
        Format::Wav => {
            let (mut render, ready) =
                Render::for_export(p, region, &mut Cache::default(), &|s| w.audio(s), progress)?;
            render.write_wav_monitored(out, false, &mut |x| progress(ready + (1. - ready) * x))
        }
        Format::Mid | Format::Mid1 => {
            let data = write_midi(p, region, matches!(format, Format::Mid1), None, progress)?;
            progress(1.)?;
            out.write_all(&data).map_err(|e| e.to_string())
        }
        Format::Scl => out
            .write_all(scala(p).as_bytes())
            .map_err(|e| e.to_string()),
        Format::Kbm => out
            .write_all(crate::scala::keyboard(p).as_bytes())
            .map_err(|e| e.to_string()),
        Format::Tun => out
            .write_all(tun::keyboard(p).as_bytes())
            .map_err(|e| e.to_string()),
        Format::Lada => w.bundle(p, out),
        Format::Stems | Format::Midstems | Format::Mpe | Format::Scala => unreachable!(),
    })
}
/// Dry aligned audio or one independent MIDI channel pool per part.
/// Cancellation can leave complete stems, never a partial file.
fn stems(
    w: &Workspace,
    p: &Project,
    path: &Path,
    region: Region,
    format: Format,
    progress: &mut dyn FnMut(f32) -> Result<()>,
) -> Result<()> {
    let mpe = matches!(format, Format::Mpe);
    let midi_files = mpe || matches!(format, Format::Midstems);
    if region.track.is_some() && !mpe {
        return Err("Для выгрузки дорожек выберите весь проект или участок".into());
    }
    if let Some(id) = region.track {
        p.track(id)?;
    }
    let end = region.to.unwrap_or(p.length());
    if region.from >= end || end > p.length() {
        return Err("Проверьте границы участка".into());
    }
    let mut dry = p.clone();
    dry.space = 0.;
    dry.echo = 0.;
    dry.master = 1.;
    if !midi_files {
        for t in &mut dry.tracks {
            t.gain = 1.;
            t.pan = 0.;
            t.automation.pan.clear();
        }
    }
    let tracks: Vec<_> = dry
        .tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| region.track.is_none_or(|id| t.id == id))
        .filter(|(_, t)| {
            t.notes
                .iter()
                .any(|n| n.start < end && n.end() > region.from)
        })
        .collect();
    if tracks.is_empty() {
        return Err("На участке нет нот".into());
    }
    std::fs::create_dir(path).map_err(|e| format!("Выберите новое имя папки. {e}"))?;
    let count = tracks.len() as f32;
    for (i, (index, t)) in tracks.into_iter().enumerate() {
        let name = t
            .name
            .replace(['/', ':', '\\'], "-")
            .chars()
            .take(52)
            .collect::<String>();
        let kind = if midi_files { Format::Mid } else { Format::Wav };
        let file = path.join(format!("{:02} {}.{}", index + 1, name, kind.extension()));
        let sub = Region {
            track: Some(t.id),
            ..region
        };
        let mut partial = |part: f32| progress((i as f32 + part) / count);
        let result = if mpe {
            atomic_output(&file, false, |out| {
                let bytes = midi_stream(&dry, sub, MidiMode::Mpe, None, &mut partial)?;
                partial(1.)?;
                out.write_all(&bytes).map_err(|e| e.to_string())
            })
        } else {
            monitored(w, &dry, &file, kind, sub, false, &mut partial)
        };
        if let Err(e) = result {
            if i == 0 {
                let _ = std::fs::remove_dir(path);
            }
            return Err(e);
        }
    }
    Ok(())
}
/// Use interoperable ASCII labels in tuning files even on Russian systems.
/// The instructions in the same folder include both localized names.
pub(crate) fn tuning_name(p: &Project) -> String {
    match p.temperament {
        Some(t) => crate::language::text(t.name(), true).replace('¼', "1/4"),
        None => format!("{} EDO", p.edo),
    }
}

pub fn scala(p: &Project) -> String {
    let mut scl = format!(
        "! {}edo.scl\n! Lada, reference A4 = {:.6} Hz\n{} equal divisions of 2/1\n {}\n!\n",
        p.edo, p.reference_hz, p.edo, p.edo
    );
    if p.temperament.is_some() {
        scl = format!(
            "! Lada, reference A4 = {:.6} Hz\n{}\n {}\n!\n",
            p.reference_hz,
            tuning_name(p),
            p.edo
        );
    }
    for step in 1..p.edo {
        scl.push_str(&format!(" {:.9}\n", p.cents(step)))
    }
    scl.push_str(" 2/1\n");
    scl
}
fn vlq(mut n: u32, buf: &mut Vec<u8>) {
    let mut bytes = [0u8; 5];
    let mut i = 4;
    bytes[i] = (n & 127) as u8;
    n >>= 7;
    while n > 0 {
        i -= 1;
        bytes[i] = (n & 127) as u8 | 128;
        n >>= 7;
    }
    buf.extend(&bytes[i..]);
}
pub fn key_bend(hz: f64) -> Result<(u8, u16)> {
    let exact = 69. + 12. * (hz / 440.).log2();
    let key = exact.round().clamp(0., 127.);
    let bend = (8192. + 4096. * (exact - key)).round();
    if !(0.0..=16383.).contains(&bend) {
        return Err("Высота вне диапазона MIDI. Экспортируйте WAV".into());
    }
    Ok((key as u8, bend as u16))
}
#[derive(Default, Clone)]
struct Lane {
    track: u32,
    bend: u16,
    range: u8,
    exclusive: bool,
    expressive: bool,
    depth: u8,
    level: Option<u8>,
    last_off: u32,
    keys: Vec<(u32, u8)>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Edge {
    Off,
    Control(u8, u8),
    Motion,
    Anchor,
    Touch(u8, u8),
    On,
}
fn combine_level(a: u8, b: u8) -> u8 {
    ((a as u16 * b as u16 + 63) / 127) as u8
}
fn controller(t: &Track, parameter: crate::automation::Lane, tick: u32) -> u8 {
    use crate::automation::Lane;
    let value = t.automation.at(parameter, tick);
    match parameter {
        Lane::Expression => (value * 127.).round() as u8,
        Lane::Pan => {
            let pan = (t.pan as f64 + value).clamp(-1., 1.);
            (64. + pan * if pan < 0. { 64. } else { 63. }).round() as u8
        }
    }
}
type Message<'a> = (u32, Edge, &'a Track, Option<&'a Note>);
fn touch_events<'a>(
    edges: &mut Vec<Message<'a>>,
    t: &'a Track,
    n: &'a Note,
    from: u32,
    to: u32,
    bpm: f64,
) -> Result<()> {
    let first = from.max(n.start);
    let last = to.min(n.end()) - 1;
    let stride = (bpm * PPQ as f64 / 7200.).round().max(1.) as u32;
    for axis in Axis::ALL {
        let line = axis.read(&n.modulation);
        let neutral = axis.initial();
        let value = |tick: u32| {
            crate::modulation::value_at(line, neutral, (tick - n.start) as f64 / n.duration as f64)
        };
        let mut start = first;
        for handle in line {
            let pos = handle.at * n.duration as f64;
            for close in [pos.floor() as u32, pos.ceil() as u32] {
                let end = (n.start + close).min(last);
                if end <= start {
                    continue;
                }
                let span = end - start;
                let movement = (value(start) - value(end)).abs();
                // Include anchors on both sides of any hold. Limit a single
                // sweep to one sample per tick or two per controller unit.
                let count = span
                    .div_ceil(stride)
                    .min((2. * movement).ceil() as u32)
                    .max(1);
                if edges.len() + count as usize > 1_500_000 {
                    return Err("Слишком много событий MIDI. Сократите участок".into());
                }
                for i in 1..=count {
                    let tick = start + (span as u64 * i as u64 / count as u64) as u32;
                    edges.push((
                        tick - from,
                        Edge::Touch(axis as u8, value(tick).round().min(127.) as u8),
                        t,
                        Some(n),
                    ));
                }
                start = end;
            }
            if start == last {
                break;
            }
        }
    }
    Ok(())
}
fn mix_events<'a>(
    edges: &mut Vec<Message<'a>>,
    t: &'a Track,
    from: u32,
    to: u32,
    bpm: f64,
) -> Result<()> {
    use crate::automation::Lane;
    let stride = (bpm * PPQ as f64 / 3600.).round().max(1.) as u32;
    for (param, cc) in [(Lane::Expression, 11), (Lane::Pan, 10)] {
        let mut start = from;
        let mut previous = controller(t, param, start);
        for knot in t
            .automation
            .points(param)
            .iter()
            .filter(|pt| pt.tick > from)
        {
            let end = knot.tick.min(to - 1);
            if end <= start {
                continue;
            }
            // Clamp crossings are corners of the *effective* pan curve.
            // Keep them even if the 7-bit value hasn't changed since the
            // previous sample (a plateau at the speaker position).
            if param == Lane::Pan {
                let a = t.pan as f64 + t.automation.at(param, start);
                let b = t.pan as f64 + t.automation.at(param, end);
                if (b - a).abs() > 1e-12 {
                    for threshold in [-1., 1.] {
                        let fraction = (threshold - a) / (b - a);
                        if fraction > 0. && fraction < 1. {
                            let at = fraction * (end - start) as f64;
                            let ticks = [at.floor() as u32, at.ceil() as u32];
                            for delta in ticks[0]..=ticks[1] {
                                if delta > 0 && start + delta < end {
                                    let tick = start + delta;
                                    edges.push((
                                        tick - from,
                                        Edge::Control(cc, controller(t, param, tick)),
                                        t,
                                        None,
                                    ));
                                }
                            }
                        }
                    }
                }
            }
            // At most one sample per tick, roughly 60/s, and never more
            // than two per unit of a full 7-bit movement on a single ramp.
            let count = (end - start).div_ceil(stride).min(254);
            for i in 1..=count {
                let at = start + ((end - start) as u64 * i as u64 / count as u64) as u32;
                let next = controller(t, param, at);
                if next != previous || at == end {
                    if edges.len() >= 1_500_000 {
                        return Err("Слишком много событий MIDI. Сократите участок".into());
                    }
                    edges.push((at - from, Edge::Control(cc, next), t, None));
                    previous = next;
                }
            }
            start = end;
            if start == to - 1 {
                break;
            }
        }
    }
    Ok(())
}
fn wheel(delta: f64, range: u8) -> Result<u16> {
    let value = (8192. + 8192. * delta / range as f64).round();
    if !(0.0..=16383.).contains(&value) {
        return Err("Переход выходит за диапазон MIDI".into());
    }
    Ok(value as u16)
}
#[derive(Default)]
struct MidiTrack<'a> {
    /// Channel-only output is the very same stream, including its event
    /// order on note boundaries. No MIDI file is written for live routing.
    output: Option<&'a mut Vec<(u32, u32)>>,
    stream: Vec<u8>,
    last: u32,
    pending: std::collections::VecDeque<(u32, u8, Vec<u8>)>,
}
impl MidiTrack<'_> {
    fn meta(&mut self, tick: u32, kind: u8, text: &str) {
        self.meta_bytes(tick, kind, text.as_bytes());
    }
    fn meta_bytes(&mut self, tick: u32, kind: u8, data: &[u8]) {
        vlq(tick - self.last, &mut self.stream);
        self.stream.extend([0xff, kind]);
        vlq(data.len() as u32, &mut self.stream);
        self.stream.extend_from_slice(data);
        self.last = tick;
    }
    fn emit(&mut self, tick: u32, msg: &[u8]) {
        if let Some(output) = &mut self.output {
            if (0x80..0xf0).contains(&msg[0]) {
                let word =
                    u32::from_be_bytes([0x20, msg[0], msg[1], msg.get(2).copied().unwrap_or(0)]);
                output.push((tick, word));
            }
            return;
        }
        while self.pending.front().is_some_and(|(at, _, _)| *at <= tick) {
            let (time, kind, data) = self.pending.pop_front().unwrap();
            self.meta_bytes(time, kind, &data);
        }
        vlq(tick - self.last, &mut self.stream);
        self.stream.extend_from_slice(msg);
        self.last = tick;
    }
}
/// Format 0 with channel-wide bend. RPN 0 sets the sensitivity to ±2 semitones
/// for static notes, or a wider interval if needed. Pitch curves get their own
/// channels until note-off. Channel 10 is never used.
pub fn midi(p: &Project, region: Region) -> Result<Vec<u8>> {
    write_midi(p, region, false, None, &mut |_| Ok(()))
}
/// Synchronous tracks, first track for conductor data only. Reserve lanes
/// separately per part: a program or wheel on one track must not affect
/// another track, including on simultaneous note-offs and note-ons.
pub fn midi_tracks(p: &Project, region: Region) -> Result<Vec<u8>> {
    write_midi(p, region, true, None, &mut |_| Ok(()))
}
enum MidiMode<'a> {
    Classic,
    Named,
    Mpe,
    Port(&'a mut Vec<(u32, u32)>),
}
pub(crate) fn mpe_words(p: &Project, region: Region) -> Result<Vec<(u32, u32)>> {
    let mut words = vec![];
    midi_stream(p, region, MidiMode::Port(&mut words), None, &mut |_| Ok(()))?;
    Ok(words)
}
/// One MPE lower zone per output file. Skip member 10 for safety if the
/// file is opened on a GM instrument. The zone itself remains contiguous.
pub fn mpe(p: &Project, region: Region) -> Result<Vec<u8>> {
    midi_stream(p, region, MidiMode::Mpe, None, &mut |_| Ok(()))
}
fn mpe_setup(stream: &mut MidiTrack, t: &Track, from: u32) {
    // MPE configuration (RPN 6) followed by pitch bend sensitivity (RPN 0).
    for (cc, v) in [(101, 0), (100, 6), (6, 15), (101, 127), (100, 127)] {
        stream.emit(0, &[0xb0, cc, v]);
    }
    for c in 0..16 {
        let width = if c == 0 { 2 } else { 48 };
        for (cc, v) in [
            (101, 0),
            (100, 0),
            (6, width),
            (38, 0),
            (101, 127),
            (100, 127),
        ] {
            stream.emit(0, &[0xb0 | c, cc, v]);
        }
    }
    stream.emit(0, &[0xe0, 0, 64]);
    stream.emit(0, &[0xb0, 7, (t.gain * 100.).round().min(127.) as u8]);
    for (cc, param) in [
        (10, crate::automation::Lane::Pan),
        (11, crate::automation::Lane::Expression),
    ] {
        stream.emit(0, &[0xb0, cc, controller(t, param, from)]);
    }
}
pub(crate) fn write_midi(
    p: &Project,
    region: Region,
    split: bool,
    map: Option<&crate::scala::Mapping>,
    progress: &mut dyn FnMut(f32) -> Result<()>,
) -> Result<Vec<u8>> {
    midi_stream(
        p,
        region,
        if split {
            MidiMode::Named
        } else {
            MidiMode::Classic
        },
        map,
        progress,
    )
}
fn midi_stream(
    p: &Project,
    region: Region,
    mode: MidiMode<'_>,
    map: Option<&crate::scala::Mapping>,
    progress: &mut dyn FnMut(f32) -> Result<()>,
) -> Result<Vec<u8>> {
    let split = matches!(mode, MidiMode::Named);
    let mpe = matches!(mode, MidiMode::Mpe | MidiMode::Port(_));
    // The package validates the common project once before splitting.
    if map.is_none() {
        p.validate()?;
    }
    let balanced = crate::continuum::balanced(p);
    let p = balanced.as_ref().unwrap_or(p);
    let (from, to) = (region.from, region.to.unwrap_or(p.length()));
    if from >= to || to > p.length() {
        return Err("Некорректный диапазон MIDI".into());
    }
    if let Some(id) = region.track {
        p.track(id)?;
    }
    let mut edges = Vec::new();
    let mut depth_profile = 0;
    let mut tracks = vec![MidiTrack::default()];
    let mut slot = std::collections::BTreeMap::new();
    let slowest = p
        .tempo
        .iter()
        .filter(|pt| pt.tick > from && pt.tick < to)
        .map(|pt| pt.bpm)
        .fold(p.bpm_at(from), f64::min);
    let clock = p.clock();
    for t in &p.tracks {
        if !region.track.map_or_else(|| p.audible(t), |id| t.id == id) {
            continue;
        }
        if split {
            let mut stream = MidiTrack::default();
            stream.meta(0, 0x03, &t.name);
            slot.insert(t.id, tracks.len());
            tracks.push(stream);
        } else {
            slot.insert(t.id, 0);
        }
        for n in &t.notes {
            if n.start >= to || n.end() <= from || map.is_some_and(|m| m.key(n.step).is_none()) {
                continue;
            }
            let a = n.start.max(from);
            let b = n.end().min(to);
            edges.push((a - from, Edge::On, t, Some(n)));
            edges.push((b - from, Edge::Off, t, Some(n)));
            if n.modulation.has_controls() {
                if !n.modulation.level.is_empty() {
                    depth_profile = if mpe { 2 } else { 1 };
                } else if depth_profile == 0
                    && Axis::ALL[3..]
                        .iter()
                        .any(|a| !a.read(&n.modulation).is_empty())
                {
                    depth_profile = 3;
                }
                touch_events(&mut edges, t, n, from, to, slowest)?;
            }
            if !n.bend.is_empty() && b > a + 1 {
                // About 120 messages/second. Keep the samples bracketing
                // a fractional knot, including at the end of a long hold.
                let mut prev = a;
                let mut last_cents = 0.;
                for knot in &n.bend {
                    let scaled = knot.at * n.duration as f64;
                    let end = (n.start + scaled.floor() as u32).min(b - 1);
                    let right = (n.start + scaled.ceil() as u32).min(b - 1);
                    if knot.cents != last_cents && end > prev {
                        let mut at = prev;
                        for next in clock.inside(prev, end).chain(std::iter::once(end)) {
                            let stride = (p.bpm_at(at) * PPQ as f64 / 7200.).round().max(1.) as u32;
                            let count = (next - at - 1) / stride;
                            if edges.len() + count as usize + 3 > 1_500_000 {
                                return Err("Слишком много событий высоты. Экспортируйте по дорожкам или выберите WAV".into());
                            }
                            for k in 1..=count {
                                edges.push((at + stride * k - from, Edge::Motion, t, Some(n)));
                            }
                            if next < end {
                                edges.push((next - from, Edge::Motion, t, Some(n)));
                            }
                            at = next;
                        }
                    }
                    for knot_tick in [end, right] {
                        if knot_tick > prev {
                            edges.push((knot_tick - from, Edge::Anchor, t, Some(n)));
                            prev = knot_tick;
                        }
                    }
                    last_cents = knot.cents;
                    if prev == b - 1 {
                        break;
                    }
                }
            }
        }
        if !t.automation.is_empty() {
            mix_events(&mut edges, t, from, to, slowest)?;
        }
    }
    progress(0.10)?;
    edges.sort_unstable_by_key(|&(tick, edge, t, n)| (tick, edge, t.id, n.map_or(0, |n| n.id)));
    progress(0.25)?;
    let conductor = &mut tracks[0];
    if split {
        conductor.meta(0, 0x03, &p.title);
    } else if let Some(id) = region.track {
        conductor.meta(0, 0x03, &p.track(id)?.name);
    }
    let tempo = |bpm: f64| ((60_000_000. / bpm).round() as u32).to_be_bytes()[1..].to_vec();
    conductor.meta_bytes(0, 0x51, &tempo(p.bpm_at(from)));
    if depth_profile != 0 {
        let mut marker = crate::midi::DEPTH_PROFILE.to_vec();
        marker.push(depth_profile);
        conductor.meta_bytes(0, 0x7f, &marker);
    }
    conductor.emit(0, &[0xff, 0x58, 4, p.beats_per_bar as u8, 2, 24, 8]);
    conductor.pending = p
        .markers
        .iter()
        .filter_map(|m| {
            let tick = (m.bar - 1) * p.beats_per_bar * PPQ;
            (from..to)
                .contains(&tick)
                .then(|| (tick - from, 0x06, m.name.as_bytes().to_vec()))
        })
        .chain(
            p.tempo
                .iter()
                .filter(|pt| pt.tick > from && pt.tick < to)
                .map(|pt| (pt.tick - from, 0x51, tempo(pt.bpm))),
        )
        .collect();
    conductor.pending.make_contiguous().sort_by_key(|e| e.0);
    if let MidiMode::Port(dest) = mode {
        conductor.output = Some(dest);
    }
    if mpe {
        mpe_setup(
            conductor,
            p.track(region.track.ok_or("Выберите одну дорожку для зоны MPE")?)?,
            from,
        );
    }
    let mut lanes = vec![Lane::default(); 16];
    let delta = |n: &Note, key: u8| {
        if map.is_some() {
            n.fine / 100.
        } else {
            69. + 12. * (p.frequency(n) / 440.).log2() - key as f64
        }
    };
    let count = edges.len() as f32;
    for (i, (tick, edge, t, n)) in edges.into_iter().enumerate() {
        if i % 4096 == 0 {
            progress(0.25 + 0.74 * i as f32 / count)?;
        }
        let stream = &mut tracks[slot[&t.id]];
        let mut emit = |when, msg: &[u8]| stream.emit(when, msg);
        if let Edge::Control(cc, value) = edge {
            if mpe {
                emit(tick, &[0xb0, cc, value]);
                continue;
            }
            for (i, lane) in lanes.iter().enumerate() {
                if lane.track == t.id {
                    let value = if cc == 11 {
                        combine_level(value, lane.level.unwrap_or(127))
                    } else {
                        value
                    };
                    emit(tick, &[0xb0 | i as u8, cc, value]);
                }
            }
            continue;
        }
        let n = n.ok_or("В событии MIDI нет ноты")?;
        if matches!(edge, Edge::Motion | Edge::Anchor | Edge::Touch(..)) {
            let (c, lane) = lanes
                .iter_mut()
                .enumerate()
                .find(|(_, l)| l.exclusive && l.keys.first().is_some_and(|(id, _)| *id == n.id))
                .ok_or("Нет канала для изменения высоты или тембра")?;
            if let Edge::Touch(axis, v) = edge {
                let axis = Axis::ALL[axis as usize];
                if axis == Axis::Pressure {
                    emit(tick, &[0xd0 | c as u8, v]);
                } else {
                    let mut value = v;
                    if axis == Axis::Level {
                        lane.level = Some(v);
                        if !mpe {
                            value = combine_level(
                                controller(t, crate::automation::Lane::Expression, tick + from),
                                v,
                            )
                        }
                    }
                    emit(tick, &[0xb0 | c as u8, axis.cc(), value]);
                }
                continue;
            }
            let bend = wheel(
                delta(n, lane.keys[0].1) + n.bend_at_tick(tick + from) / 100.,
                lane.range,
            )?;
            if bend != lane.bend || edge == Edge::Anchor {
                emit(
                    tick,
                    &[0xe0 | c as u8, (bend & 127) as u8, (bend >> 7) as u8],
                );
                lane.bend = bend;
            }
            continue;
        }
        if edge == Edge::Off {
            for (c, lane) in lanes.iter_mut().enumerate() {
                if let Some(i) = lane.keys.iter().position(|&(id, _)| id == n.id) {
                    let (_, key) = lane.keys.swap_remove(i);
                    lane.last_off = tick;
                    emit(tick, &[0x80 | c as u8, key, 0]);
                    break;
                }
            }
            continue;
        }
        let moving = !n.bend.is_empty() || n.modulation.has_controls();
        let (key, mut bend) = if let Some(map) = map {
            (
                map.key(n.step).ok_or("Ступень вне раскладки Scala")?,
                wheel(n.fine / 100., 2)?,
            )
        } else {
            key_bend(p.frequency(n))?
        };
        let mut range = 2;
        if mpe {
            range = 48;
            bend = wheel(delta(n, key) + n.bend_at_tick(tick + from) / 100., range)?;
        } else if moving {
            let base = delta(n, key);
            let max = n
                .bend
                .iter()
                .map(|b| (base + b.cents / 100.).abs())
                .fold(base.abs(), f64::max);
            range = ((max + 0.002).ceil() as u8).max(2);
            bend = wheel(base + n.bend_at_tick(tick + from) / 100., range)?;
        }
        let index = if mpe {
            lanes.iter().enumerate()
                .filter(|(c,lane)|*c!=0&&*c!=9&&lane.keys.is_empty())
                .min_by_key(|(c,lane)|(lane.track!=0,lane.last_off,*c))
                .map(|(c,_)|c)
                .ok_or_else(||format!("В дорожке «{}» у тика {} больше 14 голосов. Разделите партию для MPE или выберите WAV",t.name,from+tick))?
        } else {
            lanes.iter().enumerate().filter(|(i,_)|*i!=9)
            .filter_map(|(i,lane)|{
                let compatible=!moving&&!lane.exclusive&&lane.track==t.id&&lane.bend==bend&&lane.range==range&&!lane.keys.iter().any(|&(_,k)|k==key);
                if compatible{Some((0,i))}else if !lane.keys.is_empty(){None}
                else if lane.track==t.id{Some((1,i))}
                else if lane.track==0{Some((2,i))}else if split{None}else{Some((3,i))}
            }).min().ok_or_else(||if split {
                format!("Для независимых дорожек требуется больше 15 каналов у тика {}. Выберите отдельные MIDI-файлы или MIDI типа 0",tick+from)
            }else{
                format!("В тике {} нужно более 15 каналов MIDI. Экспортируйте дорожки отдельно или выберите WAV",tick+from)
            })?.1
        };
        let c = index as u8;
        let lane = &mut lanes[index];
        if !mpe && lane.range != range {
            for (cc, v) in [
                (101, 0),
                (100, 0),
                (6, range),
                (38, 0),
                (101, 127),
                (100, 127),
            ] {
                emit(tick, &[0xb0 | c, cc, v]);
            }
        }
        if !mpe && lane.track != t.id {
            if map.is_none() {
                emit(tick, &[0xc0 | c, bank::instrument(t.instrument).gm]);
            }
            emit(
                tick,
                &[0xb0 | c, 7, (t.gain * 100.).round().min(127.) as u8],
            );
            for (cc, param) in [
                (10, crate::automation::Lane::Pan),
                (11, crate::automation::Lane::Expression),
            ] {
                emit(tick, &[0xb0 | c, cc, controller(t, param, tick + from)]);
            }
        }
        if mpe || lane.expressive || n.modulation.has_controls() {
            let phase = (tick + from - n.start) as f64 / n.duration as f64;
            let [pressure, slide] = n.modulation.at(phase).map(|v| v.round() as u8);
            emit(tick, &[0xd0 | c, pressure]);
            emit(tick, &[0xb0 | c, 74, slide]);
        }
        let mut depth = 0;
        lane.level = None;
        for axis in Axis::ALL.into_iter().skip(2) {
            let bit = 1u8 << (axis as u8);
            let active = !axis.read(&n.modulation).is_empty();
            if !active && lane.depth & bit == 0 {
                continue;
            }
            let phase = (tick + from - n.start) as f64 / n.duration as f64;
            let mut v = axis.value(&n.modulation, phase).round().min(127.) as u8;
            if axis == Axis::Level {
                if active {
                    lane.level = Some(v);
                }
                if !mpe {
                    v = combine_level(
                        controller(t, crate::automation::Lane::Expression, tick + from),
                        v,
                    );
                }
            }
            emit(tick, &[0xb0 | c, axis.cc(), v]);
            if active {
                depth |= bit;
            }
        }
        lane.depth = depth;
        lane.expressive = n.modulation.has_controls();
        if mpe || lane.range != range || lane.bend != bend {
            emit(tick, &[0xe0 | c, (bend & 127) as u8, (bend >> 7) as u8]);
        }
        lane.track = t.id;
        lane.bend = bend;
        lane.range = range;
        lane.exclusive = moving || mpe;
        lane.keys.push((n.id, key));
        emit(tick, &[0x90 | c, key, n.velocity]);
    }
    for (i, lane) in lanes.iter().enumerate() {
        if lane.track != 0 {
            for axis in Axis::ALL.into_iter().skip(2) {
                if lane.depth & (1u8 << (axis as u8)) != 0 {
                    tracks[slot[&lane.track]].emit(
                        to - from,
                        &[0xb0 | i as u8, axis.cc(), axis.initial() as u8],
                    );
                }
            }
            if lane.expressive {
                tracks[slot[&lane.track]].emit(to - from, &[0xd0 | i as u8, 0]);
                tracks[slot[&lane.track]].emit(to - from, &[0xb0 | i as u8, 74, 64]);
            }
            tracks[slot[&lane.track]].emit(to - from, &[0xe0 | i as u8, 0, 64]);
        }
    }
    if tracks[0].output.is_some() {
        return Ok(vec![]);
    }
    let mut bytes = b"MThd\0\0\0\x06".to_vec();
    bytes.extend(u16::from(split).to_be_bytes());
    bytes.extend((tracks.len() as u16).to_be_bytes());
    bytes.extend((PPQ as u16).to_be_bytes());
    for mut track in tracks {
        track.emit(to - from, &[0xff, 0x2f, 0]);
        bytes.extend(b"MTrk");
        bytes.extend((track.stream.len() as u32).to_be_bytes());
        bytes.extend(track.stream);
    }
    Ok(bytes)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pitch_accuracy() {
        for n in crate::tuning::POPULAR {
            for step in -5 * n..=4 * n {
                let f = crate::tuning::hz(n, 440., step, 0.);
                let (key, bend) = key_bend(f).unwrap();
                let back = 440. * ((key as f64 + (bend as f64 - 8192.) / 4096. - 69.) / 12.).exp2();
                assert!((1200. * (back / f).log2()).abs() <= 0.01221);
            }
        }
        let p = crate::demo::study();
        let data = midi(&p, Region::default()).unwrap();
        assert_eq!(&data[0..4], b"MThd");
        assert_eq!(
            u32::from_be_bytes(data[18..22].try_into().unwrap()) as usize,
            data.len() - 22
        );
        assert!(scala(&p).ends_with(" 2/1\n"));
    }
    #[test]
    fn no_silent_bend_corruption() {
        let mut p = Project::blank();
        p.edo = 53;
        for i in 0..16 {
            p.tracks[0].notes.push(Note {
                modulation: Default::default(),
                bend: vec![],
                id: i + 1,
                step: i as i32,
                start: 0,
                duration: 960,
                velocity: 96,
                fine: 0.,
            });
        }
        p.next_note = 17;
        p.validate().unwrap();
        assert!(midi(&p, Region::default()).is_err());
    }
}
