//! Import metrical SMF 0/1 and its tempo map into an EDO, optionally keeping
//! the original onset pitches as fine cents. Channel wheel changes become
//! per-note pitch curves with bounded piecewise-linear approximation.
use crate::{Result, bank, music::*, tuning};
use midly::{Format, MetaMessage, Smf, Timing, TrackEventKind};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, VecDeque};

mod input;
pub const SIZE_LIMIT: u64 = 8 * 1024 * 1024;
#[derive(Default, Serialize, Debug)]
pub struct Report {
    pub notes: usize,
    pub mpe_configurations: usize,
    pub tracks: usize,
    pub skipped_drums: usize,
    pub ignored_bends: usize,
    pub curved_notes: usize,
    pub modulated_notes: usize,
    pub sustained_notes: usize,
    pub automated_tracks: usize,
    pub mixed_controllers: usize,
    pub simplified_curves: usize,
    pub tempo_changes: usize,
    pub meter_changes: usize,
    pub unclosed: usize,
    pub out_of_range: usize,
}

// Opt in to Lada's CC mapping only when the file explicitly declares it.
// The payload contains no note data. Hosts can freely edit the MIDI events.
pub(crate) const DEPTH_PROFILE: &[u8] = b"\x7dLada.Z\x01";
const NEUTRAL_DEPTH: [u8; 6] = [127, 64, 64, 0, 0, 64];
#[derive(Clone, Copy)]
struct Channel {
    program: u8,
    master: f64,
    touch: [u8; 2],
    manager_touch: [u8; 2],
    depth: [u8; 6],
    bend: i16,
    rpn: [u8; 2],
    range: [u8; 2],
    pan: u8,
    expression: u8,
    gain: f32,
}
impl Default for Channel {
    fn default() -> Self {
        Self {
            program: 0,
            master: 0.,
            touch: [0, 64],
            manager_touch: [0, 64],
            depth: NEUTRAL_DEPTH,
            bend: 0,
            rpn: [127, 127],
            range: [2, 0],
            pan: 64,
            expression: 127,
            gain: 0.80,
        }
    }
}
impl Channel {
    fn combined(&self) -> [u8; 8] {
        let [level, low, high, compress, drive, pan] = self.depth;
        [
            self.touch[0].saturating_add(self.manager_touch[0]).min(127),
            (self.touch[1] as i16 + self.manager_touch[1] as i16 - 64).clamp(0, 127) as u8,
            level,
            low,
            high,
            compress,
            drive,
            pan,
        ]
    }
    fn detune(&self) -> f64 {
        self.local() + self.master
    }
    fn local(&self) -> f64 {
        self.bend as f64 / 8192. * (self.range[0] as f64 * 100. + self.range[1] as f64)
    }
    fn controller(&mut self, cc: u8, value: u8) {
        match cc {
            101 => self.rpn[0] = value,
            100 => self.rpn[1] = value,
            98 | 99 => self.rpn = [127, 127],
            6 if self.rpn == [0, 0] => self.range[0] = value,
            38 if self.rpn == [0, 0] => self.range[1] = value,
            7 => self.gain = value as f32 / 100.,
            10 => self.pan = value,
            11 => self.expression = value,
            _ => {}
        }
    }
}
fn pan(value: u8) -> f64 {
    (value as f64 - 64.) / if value < 64 { 64. } else { 63. }
}
#[derive(Default)]
struct ControllerMap {
    pan: BTreeMap<u32, u8>,
    expression: BTreeMap<u32, u8>,
}
impl ControllerMap {
    fn add(&mut self, at: u32, cc: u8, value: u8, report: &mut Report) {
        let line = if cc == 10 {
            &mut self.pan
        } else {
            &mut self.expression
        };
        if line.insert(at, value).is_some_and(|old| old != value) {
            report.mixed_controllers += 1;
        }
    }
    /// Coalesce identical CCs emitted on several channels for a chord.
    /// Preserve the ends of held sections and remove collinear samples.
    fn apply(self, track: &mut Track, report: &mut Report) {
        use crate::automation::Point;
        for (is_pan, values) in [(true, self.pan), (false, self.expression)] {
            let Some(&first) = values.values().next() else {
                continue;
            };
            let constant = values.values().all(|v| *v == first);
            if is_pan {
                track.pan = if constant { pan(first) as f32 } else { 0. };
                if constant {
                    continue;
                }
            } else if constant && first == 127 {
                continue;
            }
            let line = if is_pan {
                &mut track.automation.pan
            } else {
                &mut track.automation.expression
            };
            let value = |v: u8| if is_pan { pan(v) } else { v as f64 / 127. };
            line.push(Point {
                tick: 0,
                value: value(first),
            });
            if constant {
                continue;
            }
            for (tick, v) in values {
                if tick == 0 {
                    continue;
                }
                let pt = Point {
                    tick,
                    value: value(v),
                };
                while line.len() >= 2 {
                    let a = line[line.len() - 2];
                    let b = line[line.len() - 1];
                    let middle = a.value
                        + (pt.value - a.value) * (b.tick - a.tick) as f64
                            / (pt.tick - a.tick) as f64;
                    if (middle - b.value).abs() > 1e-8 {
                        break;
                    }
                    line.pop();
                }
                line.push(pt);
            }
        }
        if !track.automation.is_empty() {
            report.automated_tracks += 1;
        }
    }
}
fn patch(program: u8) -> u16 {
    let choice = match program {
        0..=3 => 0,
        4..=6 => 1,
        7 => 4,
        8..=15 => 14,
        16..=23 => 12,
        24..=31 => 3,
        32..=39 => 5,
        40..=41 | 48..=51 => 7,
        42..=44 => 6,
        45 => 4,
        46 => 2,
        52..=55 => 13,
        56..=63 => 11,
        64..=69 => 10,
        70..=71 => 9,
        72..=79 => 8,
        80 => 16,
        81..=87 => 15,
        88..=95 => 17,
        96..=103 => 19,
        104..=111 => 4,
        _ => 0,
    };
    (choice * 50 + 1) as u16
}
#[derive(Clone)]
struct Start {
    track: usize,
    channel: Channel,
    key: u8,
    vel: u8,
    tick: u32,
    input: usize,
    first: usize,
    member: bool,
    released_at: Option<usize>,
}
#[derive(Clone, Copy)]
struct Gesture {
    tick: u32,
    change: Change,
}
#[derive(Clone, Copy)]
enum Change {
    Pitch {
        local: f64,
        master: f64,
        global: bool,
    },
    Touch {
        axis: usize,
        value: u8,
    },
}

type Finished = (Start, u32, usize);

/// One independent keyboard per channel. A key release while the damper
/// pedal is down keeps following that channel's pitch wheel until pedal-up.
/// An MPE release instead freezes the member wheel at the Note Off.
#[derive(Default)]
struct Keyboard {
    pedal: bool,
    keys: BTreeMap<u8, VecDeque<Start>>,
    ringing: Vec<(Start, u32)>,
}
impl Keyboard {
    fn sounding(&self) -> bool {
        !self.keys.is_empty() || !self.ringing.is_empty()
    }

    fn off(&mut self, key: u8, tick: u32, upto: usize, done: &mut Vec<Finished>) {
        let Some(queue) = self.keys.get_mut(&key) else {
            return;
        };
        if let Some(mut start) = queue.pop_front() {
            if self.pedal {
                start.released_at = Some(upto);
                self.ringing.push((start, tick));
            } else {
                done.push((start, tick, upto));
            }
        }
        if queue.is_empty() {
            self.keys.remove(&key);
        }
    }

    fn damp(&mut self, tick: u32, upto: usize, done: &mut Vec<Finished>, report: &mut Report) {
        for (start, release) in self.ringing.drain(..) {
            report.sustained_notes += usize::from(tick > release);
            done.push((start, tick, upto));
        }
    }

    fn release_all(&mut self, tick: u32, upto: usize, done: &mut Vec<Finished>, silence: bool) {
        for mut start in std::mem::take(&mut self.keys).into_values().flatten() {
            if self.pedal && !silence {
                start.released_at = Some(upto);
                self.ringing.push((start, tick));
            } else {
                done.push((start, tick, upto));
            }
        }
    }
}

/// Keep extrema by repeatedly splitting the section with the greatest pitch
/// error, until every approximation is within a quarter cent or the cap is hit.
fn simplify(keys: &[Bend], error_limit: f64) -> (Vec<Bend>, bool) {
    if keys.len() < 2 {
        return (keys.to_owned(), false);
    }
    let mut indices = vec![0, keys.len() - 1];
    let mut limited = false;
    loop {
        let mut worst = error_limit;
        let mut split = None;
        for (i, pair) in indices.windows(2).enumerate() {
            let (left, right) = (pair[0], pair[1]);
            let (a, b) = (keys[left], keys[right]);
            let slope = (b.cents - a.cents) / (b.at - a.at);
            for (j, p) in keys[left + 1..right].iter().enumerate() {
                let error = (a.cents + (p.at - a.at) * slope - p.cents).abs();
                if error > worst {
                    worst = error;
                    split = Some((i + 1, left + 1 + j));
                }
            }
        }
        let Some((pos, ix)) = split else { break };
        if indices.len() >= BEND_POINTS {
            limited = true;
            break;
        }
        indices.insert(pos, ix);
    }
    let result = indices
        .into_iter()
        .map(|i| keys[i])
        .skip_while(|b| b.at == 0. && b.cents == 0.)
        .collect();
    (result, limited)
}
fn expressive(
    n: &Start,
    duration: u32,
    events: &[Gesture],
    report: &mut Report,
) -> crate::modulation::Modulation {
    use crate::modulation::{Modulation, absolute};
    let start = n.channel.combined();
    let released = n.released_at.map_or(events.len(), |i| {
        i.saturating_sub(n.first).min(events.len())
    });
    let mut read = |index: usize, base: f64| {
        let mut points = vec![Bend {
            at: 0.,
            cents: start[index] as f64 - base,
        }];
        for g in &events[..released] {
            let Change::Touch { axis, value } = g.change else {
                continue;
            };
            if axis != index {
                continue;
            }
            let offset = g.tick.saturating_sub(n.tick);
            if offset >= duration {
                break;
            }
            let pt = Bend {
                at: offset as f64 / duration as f64,
                cents: value as f64 - base,
            };
            if points.last().unwrap().at == pt.at {
                *points.last_mut().unwrap() = pt;
            } else {
                points.push(pt);
            }
        }
        if points.iter().all(|p| p.cents == 0.) {
            return vec![];
        }
        let (small, limited) = simplify(&points, 0.96);
        report.simplified_curves += usize::from(limited);
        absolute(&small, base)
    };
    let mut out = Modulation::default();
    for axis in crate::modulation::Axis::ALL {
        *axis.write(&mut out) = read(axis as usize, axis.initial());
    }
    report.modulated_notes += usize::from(!out.is_empty());
    out
}
fn motion(
    n: &Start,
    duration: u32,
    events: &[Gesture],
    project: &Project,
    report: &mut Report,
) -> Vec<Bend> {
    if events.is_empty() {
        return vec![];
    }
    let mut keys = vec![Bend { at: 0., cents: 0. }];
    let mut last_time = 0;
    let mut local = n.channel.local();
    for (i, sample) in events.iter().enumerate() {
        let Change::Pitch {
            local: member,
            master,
            global,
        } = sample.change
        else {
            continue;
        };
        let tick = sample.tick;
        if n.member && n.released_at.is_some_and(|at| n.first + i >= at) {
            if !global {
                continue;
            }
        } else {
            local = member;
        }
        let offset = local + master;
        let step = (project.bpm_at(tick.saturating_sub(1)) * PPQ as f64 / 7200.)
            .round()
            .max(1.) as u32;
        let time = tick.saturating_sub(n.tick);
        if time >= duration {
            break;
        }
        let raw = offset - n.channel.detune();
        if raw.abs() > 1200.2 {
            report.ignored_bends += 1;
        }
        let cents = raw.clamp(-1200., 1200.);
        // A wheel movement after a long hold starts near the event itself.
        if time > last_time + 3 * step {
            keys.push(Bend {
                at: (time - step) as f64 / duration as f64,
                cents: keys.last().unwrap().cents,
            });
        }
        let b = Bend {
            at: time as f64 / duration as f64,
            cents,
        };
        if time == last_time {
            *keys.last_mut().unwrap() = b;
        } else {
            keys.push(b);
        }
        last_time = time;
    }
    if keys.iter().all(|b| b.cents.abs() < 1e-8) {
        return vec![];
    }
    let (result, limited) = simplify(&keys, 0.25);
    if limited {
        report.simplified_curves += 1;
    }
    report.curved_notes += 1;
    result
}
pub fn import(
    raw: &[u8],
    title: &str,
    edo: i32,
    reference: f64,
    keep: bool,
) -> Result<(Project, Report)> {
    import_with_mode(raw, title, edo, reference, keep, false)
}
pub fn import_with_mode(
    raw: &[u8],
    title: &str,
    grid: impl Into<crate::temperament::Grid>,
    reference: f64,
    keep: bool,
    force_mpe: bool,
) -> Result<(Project, Report)> {
    let grid = grid.into();
    let edo = grid.rows;
    tuning::check(edo, reference)?;
    if raw.len() as u64 > SIZE_LIMIT {
        return Err("MIDI больше 8 МиБ".into());
    }
    let smf = Smf::parse(raw).map_err(|e| format!("Ошибка чтения MIDI. {e}"))?;
    if smf.header.format == Format::Sequential {
        return Err("Поддерживаются MIDI типов 0 и 1".into());
    }
    let Timing::Metrical(ppq) = smf.header.timing else {
        return Err("Выберите MIDI со счётом в долях, без SMPTE".into());
    };
    let ppq = ppq.as_int() as u64;
    if ppq == 0 {
        return Err("Пустая сетка MIDI".into());
    }
    let mut report = Report::default();
    let mut p = Project::blank();
    if valid_name(title) {
        p.title = title.into();
    }
    p.edo = edo;
    p.temperament = grid.temperament;
    p.reference_hz = reference;
    p.bpm = 120.;
    p.tracks.clear();
    p.next_track = 1;
    let mut events = Vec::new();
    let mut names = HashMap::new();
    let mut end = 0;
    for (track, stream) in smf.tracks.iter().enumerate() {
        let mut time = 0u64;
        for e in stream {
            time = time.saturating_add(e.delta.as_int() as u64);
            let scaled = (time.saturating_mul(PPQ as u64).saturating_add(ppq / 2)) / ppq;
            if scaled > MAX_BARS as u64 * 16 * PPQ as u64 {
                return Err("MIDI слишком длинный".into());
            }
            let tick = scaled as u32;
            end = end.max(tick);
            if let TrackEventKind::Meta(MetaMessage::TrackName(bytes)) = e.kind {
                let s = String::from_utf8_lossy(bytes).trim().to_owned();
                if valid_name(&s) {
                    names.insert(track, s);
                }
            }
            if events.len() >= 500000 {
                return Err("Более 500 000 событий MIDI".into());
            }
            events.push((tick, track, e.kind));
        }
    }
    events.sort_by_key(|e| e.0);
    let mut input = input::Input::default();
    if force_mpe {
        input.configure(0, 15, 0, &mut report)?;
    }
    let mut complete = vec![];
    let mut markers = BTreeMap::new();
    let mut meter = false;
    for (tick, track, kind) in events {
        match kind {
            TrackEventKind::Meta(MetaMessage::Marker(bytes)) => {
                let name = String::from_utf8_lossy(bytes);
                let name = name.trim();
                if valid_name(name) && markers.len() < MAX_BARS as usize {
                    markers
                        .entry(tick)
                        .or_insert_with(|| name.chars().take(40).collect::<String>());
                }
            }
            TrackEventKind::Meta(MetaMessage::Tempo(us)) => {
                let raw = 60_000_000. / us.as_int() as f64;
                if !(20.0..=400.0).contains(&raw) {
                    return Err(format!(
                        "В MIDI на тике {tick} темп за пределами 20–400 BPM"
                    ));
                }
                // Prefer a human-readable decimal only if the resulting
                // FF 51 value would be exactly the same microsecond.
                let short = (raw * 100.).round() / 100.;
                let bpm = if (60_000_000. / short).round() as u32 == us.as_int() {
                    short
                } else {
                    raw
                };
                if tick == 0 {
                    p.bpm = bpm;
                } else if let Some(last) = p.tempo.last_mut().filter(|pt| pt.tick == tick) {
                    last.bpm = bpm;
                } else {
                    p.tempo.push(crate::tempo::Point { tick, bpm });
                    if p.tempo.len() > crate::tempo::LIMIT + 1 {
                        return Err("Более 4096 смен темпа в MIDI".into());
                    }
                }
            }
            TrackEventKind::Meta(MetaMessage::TimeSignature(n, d, _, _)) => {
                if meter || d != 2 || !(1..=16).contains(&n) {
                    report.meter_changes += 1;
                } else {
                    p.beats_per_bar = n as u32;
                    meter = true;
                }
            }
            TrackEventKind::Meta(MetaMessage::SequencerSpecific(data))
                if tick == 0 && track == 0 =>
            {
                if let Some(&[mode @ 1..=3]) = data.strip_prefix(DEPTH_PROFILE) {
                    input.depth = mode;
                }
            }
            TrackEventKind::Midi { channel, message } => {
                input.route(
                    channel.as_int() as usize,
                    tick,
                    track,
                    message,
                    &mut complete,
                    &mut report,
                )?;
            }
            _ => {}
        }
    }
    for port in &mut input.ports {
        let keys = &mut port.keys;
        let curve = &port.curves;
        report.unclosed += keys.keys.values().map(VecDeque::len).sum::<usize>();
        keys.release_all(end, curve.len(), &mut complete, true);
        keys.damp(end, curve.len(), &mut complete, &mut report);
    }
    complete.sort_by_key(|(n, _, _)| (n.track, n.tick, n.key));
    let mut groups = BTreeMap::new();
    let mut automation: BTreeMap<u32, ControllerMap> = BTreeMap::new();
    let mut visits = 0;
    for (n, off, upto) in complete {
        let cents =
            (n.key as f64 - 69.) * 100. + n.channel.detune() + 1200. * (440. / reference).log2();
        let step = grid.nearest(cents);
        let fine = if keep { cents - grid.cents(step) } else { 0. };
        if !(-5 * edo..=4 * edo).contains(&step) || fine.abs() > 100.00001 {
            report.out_of_range += 1;
            continue;
        }
        let ins = patch(n.channel.program);
        let id = *groups
            .entry((n.track, n.channel.program))
            .or_insert_with(|| {
                let id = p.next_track;
                p.next_track += 1;
                let name = names
                    .get(&n.track)
                    .cloned()
                    .unwrap_or_else(|| format!("{} {}", bank::instrument(ins).family, id));
                let mut t = Track::new(id, name, ins);
                t.gain = n.channel.gain;
                p.tracks.push(t);
                id
            });
        if p.tracks.len() > MAX_TRACKS {
            return Err("Более 32 мелодических партий в MIDI".into());
        }
        let events = &input.ports[n.input].controls;
        let first = events.partition_point(|e| e.0 < n.tick);
        let last = events.partition_point(|e| e.0 < off);
        let actions = &events[first..last.max(first)];
        visits += upto - n.first + actions.len();
        if visits > 2_000_000 {
            return Err("Слишком много наложенных изменений высоты или контроллеров в MIDI".into());
        }
        let lane = automation.entry(id).or_default();
        lane.add(n.tick, 10, n.channel.pan, &mut report);
        lane.add(n.tick, 11, n.channel.expression, &mut report);
        for &(time, cc, value) in actions {
            lane.add(time, cc, value, &mut report);
        }
        let duration = off.saturating_sub(n.tick).max(1);
        let bend = motion(
            &n,
            duration,
            &input.ports[n.input].curves[n.first..upto],
            &p,
            &mut report,
        );
        let note = Note {
            modulation: expressive(
                &n,
                duration,
                &input.ports[n.input].curves[n.first..upto],
                &mut report,
            ),
            bend,
            id: p.fresh_id()?,
            step,
            start: n.tick,
            duration,
            fine: fine.clamp(-100., 100.),
            velocity: n.vel,
        };
        end = end.max(note.end());
        p.track_mut(id)?.notes.push(note);
        report.notes += 1;
    }
    if report.notes == 0 {
        return Err("В MIDI нет доступных мелодических нот".into());
    }
    p.bars = end.div_ceil(PPQ * p.beats_per_bar).max(1);
    let length = p.length();
    p.tempo.retain(|pt| pt.tick < length);
    report.tempo_changes = p.tempo.len();
    for (id, map) in automation {
        map.apply(p.track_mut(id)?, &mut report);
    }
    for (tick, name) in markers {
        let unit = PPQ * p.beats_per_bar;
        if tick.is_multiple_of(unit) && tick < p.length() {
            p.markers.push(Marker {
                bar: tick / unit + 1,
                name,
            });
        }
    }
    p.loop_end = p.length();
    p.sort();
    p.validate()?;
    report.tracks = p.tracks.len();
    Ok((p, report))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo, export, synth::Region};
    fn clip(events: &[[u8; 4]], end: u8) -> (Project, Report) {
        let mut data = b"MThd\x00\x00\x00\x06\x00\x00\x00\x01\x03\xc0MTrk".to_vec();
        data.extend_from_slice(&((events.len() as u32 + 1) * 4).to_be_bytes());
        data.extend_from_slice(events.as_flattened());
        data.extend_from_slice(&[end, 255, 47, 0]);
        import(&data, "Pedal", 12, 440., true).unwrap()
    }

    #[test]
    fn pedal_extends_releases_and_wheel_on_its_channel_only() {
        let (p, r) = clip(
            &[
                [0, 0x90, 69, 101],
                [0, 0x91, 65, 101],
                [9, 0xb0, 64, 64],
                [11, 0x80, 69, 0],
                [0, 0x91, 65, 0],
                [50, 0xe0, 0, 96],
                [30, 0x90, 69, 83],
                [40, 0x90, 69, 0],
                [40, 0xb0, 64, 63],
                [20, 0x90, 70, 91],
                [50, 0x80, 70, 0],
            ],
            30,
        );
        assert_eq!(
            (r.notes, r.sustained_notes, r.unclosed, r.curved_notes),
            (4, 2, 0, 1)
        );
        let find = |velocity, step| {
            p.tracks[0]
                .notes
                .iter()
                .find(|n| n.velocity == velocity && n.step == step)
                .unwrap()
        };
        let sustained = find(101, 0);
        assert_eq!(sustained.duration, 180);
        assert_eq!(sustained.bend_at_tick(90), 100.);
        assert_eq!(find(101, -4).duration, 20);
        assert_eq!(find(83, 1).duration, 80);
        assert_eq!(find(91, 2).duration, 50);
    }

    #[test]
    fn pedal_resets_channel_modes_and_eof_are_bounded() {
        let (p, r) = clip(
            &[
                [0, 0xb0, 64, 127],
                [0, 0x90, 69, 100],
                [20, 0xb0, 123, 0],
                [10, 0xb0, 121, 0],
                [0, 0x90, 70, 100],
                [9, 0x90, 70, 0],
                [0, 0xb0, 64, 127],
                [0, 0x90, 71, 100],
                [13, 0x80, 71, 0],
                [3, 0x90, 72, 100],
                [5, 0xb0, 120, 0],
                [7, 0x90, 73, 100],
                [21, 0x80, 73, 0],
            ],
            20,
        );
        assert_eq!(
            p.tracks[0]
                .notes
                .iter()
                .map(|n| n.duration)
                .collect::<Vec<_>>(),
            [30, 9, 21, 5, 41]
        );
        assert_eq!((r.notes, r.sustained_notes, r.unclosed), (5, 3, 0));
    }
    #[test]
    fn roundtrip() {
        let original = demo::study();
        let bytes = export::midi(&original, Region::default()).unwrap();
        let (p, r) = import(&bytes, "Test", 31, 440., true).unwrap();
        assert_eq!(p.markers, original.markers);
        assert_eq!(r.notes, original.count());
        assert_eq!(r.ignored_bends, 0);
        assert_eq!(r.unclosed, 0);
        for n in original.tracks.iter().flat_map(|t| &t.notes) {
            assert!(
                p.tracks
                    .iter()
                    .flat_map(|t| &t.notes)
                    .any(|m| n.start == m.start
                        && n.duration == m.duration
                        && n.velocity == m.velocity
                        && (1200. * (p.frequency(m) / original.frequency(n)).log2()).abs() < 0.013)
            );
        }
    }
    #[test]
    fn malformed() {
        assert!(import(b"bad", "Test", 31, 440., true).is_err());
    }
}
