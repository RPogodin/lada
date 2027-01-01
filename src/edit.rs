//! Atomic score edits, shared by the GUI and the MCP server.
use crate::modulation::{self, Control, Modulation};
use crate::{Result, music::*, tuning};
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InputNote {
    pub step: i32,
    pub start: u32,
    pub duration: u32,
    pub velocity: Option<u8>,
    pub fine: Option<f64>,
    #[serde(default)]
    pub bend: Vec<Bend>,
    #[serde(default)]
    pub modulation: Modulation,
}
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EditArgs {
    /// Current score revision. Stale writes fail.
    pub revision: u64,
    pub label: Option<String>,
    /// Validate without writing.
    #[serde(default)]
    pub dry_run: bool,
    /// Include diagnostics, also for dry runs.
    #[serde(default)]
    pub diagnose: bool,
    /// Same-revision dry run. Omit edits to commit it exactly.
    pub draft_id: Option<String>,
    /// Required without draft_id. Extra edits branch a draft.
    #[serde(default)]
    pub edits: Vec<Edit>,
}
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    /// Patch settings. Loop bounds in absolute ticks.
    Settings {
        title: Option<String>,
        edo: Option<i32>,
        /// Unequal grid. Omit edo or match its size. Set edo alone for EDO.
        temperament: Option<crate::temperament::Temperament>,
        reference_hz: Option<f64>,
        /// Preserve pitch via fine offsets when retuning.
        keep_pitch: Option<bool>,
        /// Initial tempo only.
        bpm: Option<f64>,
        beats_per_bar: Option<u32>,
        bars: Option<u32>,
        loop_on: Option<bool>,
        loop_start: Option<u32>,
        loop_end: Option<u32>,
        /// Tonic pitch class 0..edo-1.
        tonic: Option<i32>,
        /// Sorted offsets from tonic starting at 0. [] for chromatic.
        scale: Option<Vec<i32>>,
        master: Option<f32>,
        space: Option<f32>,
        echo: Option<f32>,
    },
    /// New track ID is score.next_track.
    AddTrack {
        name: String,
        instrument: u16,
    },
    /// Instrument (1..1000 synth, 1001..1024 acoustic) replaces any sample.
    Track {
        track: u32,
        name: Option<String>,
        instrument: Option<u16>,
        /// Replaces all tone settings. Set with instrument to override its defaults.
        tone: Option<Tone>,
        mute: Option<bool>,
        solo: Option<bool>,
        gain: Option<f32>,
        pan: Option<f32>,
        color: Option<u8>,
    },
    /// Wavetable patch. Choose a preset ID or supply patch fields.
    Wave(crate::wave::Change),
    /// A Lada Rift scene or a complete timbre trajectory.
    Rift(crate::rift::Change),
    /// Omit track for master. Add ids to process notes instead of the track.
    Effects(crate::effects::Effects),
    RemoveTrack {
        track: u32,
    },
    /// Copy notes, mix and sample with fresh IDs.
    CloneTrack {
        track: u32,
        #[serde(default)]
        empty: bool,
    },
    /// Absolute ticks. Lada assigns IDs.
    Write {
        track: u32,
        notes: Vec<InputNote>,
    },
    /// Steps from A4 (null rest), or text "A4 C#5 Db5 E5^ . 0,7:2@96". ^/v one EDO step. Lengths in unit ticks and accents cycle. Gate 0.05..1.
    Phrase(crate::sequence::Phrase),
    /// Draw a glide, stepped or scale-snapped line.
    Contour(crate::contour::Contour),
    /// Continuum [tick,cents from reference]. Optional replace keeps the first ID.
    Stroke(crate::continuum::Stroke),
    /// Z [tick,value 0..127]. Omit ids for a track slice. [] resets selected curves.
    Depth(crate::continuum::Depth),
    /// Replace by ID with complete notes.
    Revise {
        track: u32,
        notes: Vec<Note>,
    },
    /// Signed deltas. Degrees keep the offset from the nearest scale note (ties down). No clipping.
    Shift(crate::shift::Shift),
    /// Split notes crossing at. Omit ids for all. Keep left IDs and both pitch curves.
    Split {
        track: u32,
        at: u32,
        ids: Option<Vec<u32>>,
    },
    /// Join same-pitch notes without overlaps. Keep first velocity and interpolate gaps.
    Join {
        track: u32,
        ids: Vec<u32>,
    },
    /// Signed edge offsets in ticks. fixed_bend pins curve timing and holds endpoints.
    Resize {
        track: u32,
        ids: Vec<u32>,
        left: Option<i32>,
        right: Option<i32>,
        fixed_bend: Option<bool>,
    },
    /// Set pitch curves. [] removes bends.
    Bend {
        track: u32,
        ids: Vec<u32>,
        points: Vec<Bend>,
    },
    /// MPE at 0..1, value 0..127. [] resets an axis to 0 or 64.
    Modulate {
        track: u32,
        ids: Vec<u32>,
        pressure: Option<Vec<Control>>,
        slide: Option<Vec<Control>>,
    },
    /// Add 1..8 voices per note with shared bends. Ratios like "3/2" or "11/9" snap to steps unless exact=true.
    Harmonize {
        track: u32,
        ids: Vec<u32>,
        ratios: Vec<String>,
        exact: Option<bool>,
        destination: Option<u32>,
        velocity_delta: Option<i16>,
    },
    Delete {
        track: u32,
        ids: Vec<u32>,
    },
    /// Delete attacks in [from,to).
    Clear {
        track: u32,
        from: u32,
        to: u32,
    },
    /// Copy or move a region. invert_around mirrors pitch, reverse mirrors time.
    Develop {
        track: u32,
        from: u32,
        to: u32,
        at: u32,
        destination: Option<u32>,
        transpose: Option<i32>,
        invert_around: Option<i32>,
        reverse: Option<bool>,
        stretch: Option<f64>,
        velocity_delta: Option<i16>,
        remove_source: Option<bool>,
    },
    /// Snap starts. Swing delays odd grid points by up to 75% of unit.
    Quantize {
        track: u32,
        unit: u32,
        swing: Option<f64>,
        ids: Option<Vec<u32>>,
        snap_scale: Option<bool>,
    },
    /// Shape dynamics, articulation and timing.
    Shape(crate::phrasing::Shape),
    /// Glide to next attack. ticks 1..3840, gap 0..960. tie merges.
    Glide(crate::glide::Plan),
    /// Move toward another EDO over time, retaining bends.
    Morph(crate::morph::Morph),
    /// Set marker on bar 1+. Omit name to remove.
    Marker {
        bar: u32,
        name: Option<String>,
    },
    /// Edit whole bars across all tracks, including muted.
    Section(crate::arrange::Section),
    /// Second voice for a single line. See counterline.
    Counterline(crate::counterline::Plan),
    /// Vary pitch, keeping pins, bends and rhythm. See motif.
    Vary(crate::motif::Plan),
    /// Copy to a free tick range starting at 'at'. Use a tuning variation ID, approach, neighbor or original.
    Repeat(crate::five::Repeat),
    /// Linear expression or pan offsets. Defaults to full lane.
    Automation(crate::automation::Change),
    /// Replace tempo steps in an inclusive tick range.
    Tempo(crate::tempo::Change),
    /// Tempo ramp using MIDI-compatible events.
    TempoRamp(crate::tempo::Ramp),
}
pub(crate) fn ids_checked(t: &Track, ids: &[u32]) -> Result<HashSet<u32>> {
    let set: HashSet<_> = ids.iter().copied().collect();
    if set.len() != ids.len() || t.notes.iter().filter(|n| set.contains(&n.id)).count() != ids.len()
    {
        return Err("Проверьте ID нот. Каждая нота должна существовать на этой дорожке и встречаться один раз".into());
    }
    Ok(set)
}
/// Reserve the whole answer, including its rests. Notes ending on the
/// first attack or starting at the last release are outside the region.
pub(crate) fn answer_region(
    p: &Project,
    track: &Track,
    from: u32,
    duration: u32,
    count: usize,
) -> Result<(u32, u32)> {
    let to = from
        .checked_add(duration)
        .ok_or("Недопустимое положение фразы")?;
    let bars = p.bars.max(to.div_ceil(PPQ * p.beats_per_bar));
    if bars > MAX_BARS {
        return Err(format!("Вариант выходит за {MAX_BARS} тактов"));
    }
    if track.notes.iter().any(|n| n.start < to && n.end() > from) {
        return Err("Место для ответа уже занято. Выберите другой такт или замену на месте".into());
    }
    if p.count() + count > MAX_NOTES {
        return Err("В проекте нет места для новых нот".into());
    }
    Ok((to, bars))
}

pub(crate) fn extend_answer(p: &mut Project, bars: u32) {
    let end = p.length();
    p.bars = bars;
    if p.loop_end == end {
        p.loop_end = p.length();
    }
}

pub(crate) fn add_notes(p: &mut Project, track: u32, mut notes: Vec<Note>) -> Result<()> {
    if notes.len() + p.count() > MAX_NOTES {
        return Err(format!("Максимум {MAX_NOTES} нот"));
    }
    for n in &mut notes {
        n.id = p.fresh_id()?;
    }
    p.track_mut(track)?.notes.extend(notes);
    Ok(())
}
pub(crate) fn retune(p: &mut Project, edo: i32, keep: bool) -> Result<()> {
    retune_grid(p, crate::temperament::Grid::new(edo, None)?, keep)
}
pub(crate) fn retune_grid(
    p: &mut Project,
    grid: crate::temperament::Grid,
    keep: bool,
) -> Result<()> {
    let old = p.grid();
    let edo = grid.rows;
    if old == grid {
        return Ok(());
    }
    for t in &mut p.tracks {
        for n in &mut t.notes {
            let ideal = old.cents(n.step) + n.fine;
            n.step = grid.snap(ideal);
            n.fine = if keep { ideal - grid.cents(n.step) } else { 0. };
            if n.fine.abs() > 100. + 1e-8 {
                return Err(
                    "В этом строе нужна поправка больше 100 ¢. Выберите привязку к ступеням".into(),
                );
            }
            n.fine = n.fine.clamp(-100., 100.);
        }
    }
    p.temperament = grid.temperament;
    p.tonic = grid.nearest(old.cents(p.tonic)).rem_euclid(edo);
    for s in &mut p.scale {
        *s = grid.nearest(old.cents(*s)).rem_euclid(edo);
    }
    p.scale.sort_unstable();
    p.scale.dedup();
    p.edo = edo;
    Ok(())
}
pub(crate) fn cut_curve(bends: &[Bend], start: f64, end: f64) -> Vec<Bend> {
    if bends.is_empty() {
        return vec![];
    }
    let mut out = vec![Bend {
        at: 0.,
        cents: bend_at(bends, start),
    }];
    // An extension to the left moves the implicit zero-cent attack
    // inside the new note. Keep the corner at the original attack time.
    if start < 0. && end > 0. && bends[0].at > 0. {
        out.push(Bend {
            at: -start / (end - start),
            cents: 0.,
        });
    }
    for b in bends {
        let at = (b.at - start) / (end - start);
        if at > 1e-10 && at < 1. - 1e-10 {
            out.push(Bend { at, cents: b.cents });
        }
    }
    out.push(Bend {
        at: 1.,
        cents: bend_at(bends, end),
    });
    if out.iter().all(|v| v.cents == 0.) {
        out.clear();
    }
    out
}
fn split(p: &mut Project, track: u32, at: u32, ids: Option<Vec<u32>>) -> Result<()> {
    let t = p.track_mut(track)?;
    let ids = ids.map(|ids| ids_checked(t, &ids)).transpose()?;
    let mut rights = vec![];
    for n in &mut t.notes {
        if ids.as_ref().is_some_and(|s| !s.contains(&n.id)) || n.start >= at || n.end() <= at {
            continue;
        }
        let mut tail = n.clone();
        let phase = (at - n.start) as f64 / n.duration as f64;
        tail.start = at;
        tail.duration = n.end() - at;
        tail.bend = cut_curve(&n.bend, phase, 1.);
        tail.modulation = n.modulation.cut(phase, 1.);
        n.modulation = n.modulation.cut(0., phase);
        n.duration = at - n.start;
        n.bend = cut_curve(&n.bend, 0., phase);
        rights.push(tail);
    }
    if rights.is_empty() {
        return Err("Поставьте курсор внутри разделяемой ноты".into());
    }
    add_notes(p, track, rights)
}
fn join(t: &mut Track, ids: Vec<u32>) -> Result<()> {
    let selected = ids_checked(t, &ids)?;
    if selected.len() < 2 {
        return Err("Выделите несколько нот на одной высоте".into());
    }
    let mut notes: Vec<_> = t
        .notes
        .iter()
        .filter(|n| selected.contains(&n.id))
        .collect();
    notes.sort_unstable_by_key(|n| (n.start, n.id));
    let mut first = notes[0].clone();
    if notes
        .iter()
        .any(|n| n.step != first.step || (n.fine - first.fine).abs() > 1e-7)
        || notes.windows(2).any(|pair| pair[0].end() > pair[1].start)
    {
        return Err("Для объединения нужны неперекрывающиеся ноты одной высоты".into());
    }
    first.duration = notes.last().unwrap().end() - first.start;
    let join_line = |get: &dyn Fn(&Note) -> Vec<Bend>, mismatch: &str| -> Result<Vec<Bend>> {
        let mut line = Vec::<Bend>::new();
        if notes.iter().any(|n| !get(n).is_empty()) {
            for n in &notes {
                let points = get(n);
                let begin = Bend {
                    at: 0.,
                    cents: bend_at(&points, 0.),
                };
                let end = Bend {
                    at: 1.,
                    cents: bend_at(&points, 1.),
                };
                for b in std::iter::once(begin)
                    .chain(points.iter().copied().filter(|b| b.at > 0. && b.at < 1.))
                    .chain([end])
                {
                    let at = ((n.start - first.start) as f64 + b.at * n.duration as f64)
                        / first.duration as f64;
                    let next = Bend { at, cents: b.cents };
                    if let Some(last) = line.last()
                        && (last.at - next.at).abs() < 1e-10
                    {
                        if (last.cents - next.cents).abs() > 1e-7 {
                            return Err(mismatch.into());
                        }
                        continue;
                    }
                    // Remove only redundant points, never simplify an audible curve.
                    while line.len() >= 2 {
                        let a = line[line.len() - 2];
                        let middle = line[line.len() - 1];
                        let on_line = a.cents
                            + (next.cents - a.cents) * (middle.at - a.at) / (next.at - a.at);
                        if (on_line - middle.cents).abs() > 1e-8 {
                            break;
                        }
                        line.pop();
                    }
                    line.push(next);
                }
            }
        }
        // The start at zero cents is already implicit in the score format.
        // Keeping it would add a redundant handle after every split and join.
        if line.first().is_some_and(|b| b.at == 0. && b.cents == 0.) {
            line.remove(0);
        }
        if line.len() >= 2 && line[line.len() - 1].cents == line[line.len() - 2].cents {
            line.pop();
        }
        Ok(line)
    };
    first.bend = join_line(
        &|n| n.bend.clone(),
        "Изгибы не совпадают в месте соединения",
    )?;
    first.modulation.blend = notes.iter().any(|n| n.modulation.blend);
    for axis in modulation::Axis::ALL {
        let why = match axis {
            modulation::Axis::Pressure => "Давление не совпадает в месте соединения",
            modulation::Axis::Slide => "Яркость не совпадает в месте соединения",
            _ => "Параметры мазков не совпадают в месте соединения",
        };
        let curve = join_line(
            &|n| modulation::relative(axis.read(&n.modulation), axis.initial()),
            why,
        )?;
        *axis.write(&mut first.modulation) = modulation::absolute(&curve, axis.initial());
    }
    t.notes.retain(|n| !selected.contains(&n.id));
    t.notes.push(first);
    Ok(())
}
macro_rules! set {
    ($obj:ident,$($field:ident),+) => { $(if let Some(v)=$field {$obj.$field=v;})+ };
}
impl Edit {
    fn perform(self, p: &mut Project) -> Result<()> {
        match self {
            Self::Settings {
                title,
                edo,
                temperament,
                reference_hz,
                keep_pitch,
                bpm,
                beats_per_bar,
                bars,
                loop_on,
                loop_start,
                loop_end,
                tonic,
                scale,
                master,
                space,
                echo,
            } => {
                if let Some(edo) = edo.or_else(|| temperament.map(|t| t.rows())) {
                    retune_grid(
                        p,
                        crate::temperament::Grid::new(edo, temperament)?,
                        keep_pitch.unwrap_or(false),
                    )?;
                }
                let old_length = p.length();
                set!(
                    p,
                    title,
                    reference_hz,
                    bpm,
                    beats_per_bar,
                    bars,
                    loop_on,
                    tonic,
                    scale,
                    master,
                    space,
                    echo
                );
                if old_length != p.length() {
                    if p.loop_end == old_length || p.loop_end > p.length() {
                        p.loop_end = p.length();
                    }
                    if p.loop_start.saturating_add(PPQ / 16) > p.loop_end {
                        p.loop_start = 0;
                    }
                }
                set!(p, loop_start, loop_end);
            }
            Self::AddTrack { name, instrument } => {
                if p.tracks.len() >= MAX_TRACKS {
                    return Err(format!("Максимум {MAX_TRACKS} дорожки"));
                }
                p.tracks.push(Track::new(p.next_track, name, instrument));
                p.next_track = p
                    .next_track
                    .checked_add(1)
                    .ok_or("Закончились ID дорожек")?;
            }
            Self::Track {
                track,
                name,
                instrument,
                tone,
                mute,
                solo,
                gain,
                pan,
                color,
            } => {
                let t = p.track_mut(track)?;
                if tone.is_some_and(|v| v != t.tone) {
                    t.patch_name = None;
                }
                if instrument.is_some() {
                    t.clear_wav();
                    t.tone = Tone::default();
                }
                set!(t, name, instrument, tone, mute, solo, gain, pan, color);
            }
            Self::Wave(change) => change.apply(p)?,
            Self::Rift(change) => change.apply(p)?,
            Self::Effects(change) => change.apply(p)?,
            Self::RemoveTrack { track } => {
                p.track(track)?;
                p.tracks.retain(|t| t.id != track);
            }
            Self::CloneTrack { track, empty } => {
                let mut t = p.track(track)?.clone();
                if let Some(unit) = &mut t.external {
                    // A dry run or an agent edit must not share a live audio port.
                    unit.live = None;
                }
                t.id = p.next_track;
                t.name = format!(
                    "{} · {}",
                    t.name.chars().take(87).collect::<String>(),
                    crate::language::label("копия")
                );
                t.color = (p.tracks.len() % 8) as u8;
                t.solo = false;
                if empty {
                    t.notes.clear();
                    t.automation = Default::default();
                }
                for n in &mut t.notes {
                    n.id = p.fresh_id()?;
                }
                p.next_track = p
                    .next_track
                    .checked_add(1)
                    .ok_or("Закончились ID дорожек")?;
                p.tracks.push(t);
            }
            Self::Write { track, notes } => {
                add_notes(
                    p,
                    track,
                    notes
                        .into_iter()
                        .map(|n| Note {
                            modulation: n.modulation,
                            id: 0,
                            step: n.step,
                            start: n.start,
                            duration: n.duration,
                            velocity: n.velocity.unwrap_or(96),
                            fine: n.fine.unwrap_or(0.),
                            bend: n.bend,
                        })
                        .collect(),
                )?;
            }
            Self::Phrase(phrase) => {
                let notes = phrase.compose(p)?.notes;
                add_notes(p, phrase.track, notes)?;
            }
            Self::Contour(path) => {
                let part = path.draw(p)?;
                add_notes(p, path.track, part.notes)?;
            }
            Self::Stroke(path) => path.apply(p)?,
            Self::Depth(depth) => depth.apply(p)?,
            Self::Bend { track, ids, points } => {
                if ids.is_empty()
                    || !fits_bend(&points)
                    || points.len().saturating_mul(ids.len()) > TOTAL_POINTS
                {
                    return Err("Выберите ноты и задайте до 64 внутренних точек высоты".into());
                }
                let t = p.track_mut(track)?;
                let set = ids_checked(t, &ids)?;
                for n in &mut t.notes {
                    if set.contains(&n.id) {
                        n.bend.clone_from(&points);
                    }
                }
            }
            Self::Modulate {
                track,
                ids,
                pressure,
                slide,
            } => {
                if ids.is_empty() || (pressure.is_none() && slide.is_none()) {
                    return Err("Укажите ноты и хотя бы одну кривую давления или яркости".into());
                }
                let count =
                    pressure.as_ref().map_or(0, Vec::len) + slide.as_ref().map_or(0, Vec::len);
                if count.saturating_mul(ids.len()) > TOTAL_POINTS {
                    return Err("Слишком много точек давления или яркости".into());
                }
                let t = p.track_mut(track)?;
                let set = ids_checked(t, &ids)?;
                for n in t.notes.iter_mut().filter(|n| set.contains(&n.id)) {
                    if let Some(line) = &pressure {
                        n.modulation.pressure.clone_from(line);
                    }
                    if let Some(line) = &slide {
                        n.modulation.slide.clone_from(line);
                    }
                }
            }
            Self::Harmonize {
                track,
                ids,
                ratios,
                exact,
                destination,
                velocity_delta,
            } => {
                if ids.is_empty()
                    || !(1..=8).contains(&ratios.len())
                    || ids.len().saturating_mul(ratios.len()) > MAX_NOTES - p.count()
                {
                    return Err(
                        "Выберите ноты и от одного до восьми интервалов в пределах размера проекта"
                            .into(),
                    );
                }
                let source = p.track(track)?;
                let set = ids_checked(source, &ids)?;
                let mut offsets: Vec<f64> = Vec::new();
                for ratio in ratios {
                    let cents = tuning::ratio_cents(&ratio)?;
                    let offset = if exact.unwrap_or(false) || p.temperament.is_some() {
                        cents
                    } else {
                        tuning::cents(p.edo, (cents * p.edo as f64 / 1200.).round() as i32)
                    };
                    if offset.abs() < 1e-8 || offsets.iter().any(|&v| (v - offset).abs() < 1e-8) {
                        return Err("Несколько голосов совпадут по высоте. Попробуйте чистые отношения или другой строй".into());
                    }
                    offsets.push(offset);
                }
                let mut voices = Vec::new();
                for n in source.notes.iter().filter(|n| set.contains(&n.id)) {
                    for &offset in &offsets {
                        let mut v = n.clone();
                        let interval = offset + n.fine;
                        if p.temperament.is_some() {
                            let written = p.cents(n.step) + interval;
                            v.step = p.grid().nearest(written);
                            v.fine = if exact.unwrap_or(false) {
                                written - p.cents(v.step)
                            } else {
                                n.fine
                            };
                            if (v.step == n.step && (v.fine - n.fine).abs() < 1e-8)
                                || voices
                                    .iter()
                                    .rev()
                                    .take_while(|m: &&Note| m.id == n.id)
                                    .any(|m| m.step == v.step && (m.fine - v.fine).abs() < 1e-8)
                            {
                                return Err(
                                    "Голоса совпадут по высоте. Выберите другой интервал".into()
                                );
                            }
                        } else {
                            let delta = (interval * p.edo as f64 / 1200.).round() as i32;
                            v.step += delta;
                            v.fine = interval - tuning::cents(p.edo, delta);
                        }
                        if v.fine.abs() < 1e-9 {
                            v.fine = 0.;
                        }
                        v.velocity = (n.velocity as i32 + velocity_delta.unwrap_or(-12) as i32)
                            .clamp(1, 127) as u8;
                        voices.push(v);
                    }
                }
                add_notes(p, destination.unwrap_or(track), voices)?;
            }
            Self::Split { track, at, ids } => split(p, track, at, ids)?,
            Self::Shape(shape) => shape.apply(p)?,
            Self::Shift(plan) => plan.apply(p)?,
            Self::Glide(plan) => {
                plan.apply(p)?;
            }
            Self::Morph(morph) => morph.apply(p)?,
            Self::Marker { bar, name } => crate::arrange::mark(p, bar, name)?,
            Self::Section(section) => section.apply(p)?,
            Self::Counterline(plan) => plan.apply(p)?,
            Self::Vary(plan) => plan.apply(p)?,
            Self::Repeat(plan) => plan.apply(p)?,
            Self::Automation(change) => change.apply(p)?,
            Self::Tempo(change) => change.apply(p)?,
            Self::TempoRamp(ramp) => ramp.apply(p)?,
            Self::Join { track, ids } => join(p.track_mut(track)?, ids)?,
            Self::Resize {
                track,
                ids,
                left,
                right,
                fixed_bend,
            } => {
                let length = i64::from(p.length());
                let t = p.track_mut(track)?;
                let ids = ids_checked(t, &ids)?;
                let left = i64::from(left.unwrap_or(0));
                let right = i64::from(right.unwrap_or(0));
                if ids.is_empty() || (left == 0 && right == 0) {
                    return Err("Выберите ноты и сдвиньте хотя бы одну границу".into());
                }
                for n in t.notes.iter_mut().filter(|n| ids.contains(&n.id)) {
                    let start = i64::from(n.start) + left;
                    let end = i64::from(n.end()) + right;
                    if start < 0 || end > length || end <= start {
                        return Err(format!("Проверьте границы и длину ноты #{}", n.id));
                    }
                    if fixed_bend == Some(true) {
                        let d = f64::from(n.duration);
                        n.bend = cut_curve(&n.bend, left as f64 / d, 1. + right as f64 / d);
                        n.modulation = n.modulation.cut(left as f64 / d, 1. + right as f64 / d);
                    }
                    n.start = start as u32;
                    n.duration = (end - start) as u32;
                }
            }
            Self::Revise { track, notes } => {
                let t = p.track_mut(track)?;
                ids_checked(t, &notes.iter().map(|n| n.id).collect::<Vec<_>>())?;
                let mut changes: HashMap<_, _> = notes.into_iter().map(|n| (n.id, n)).collect();
                for n in &mut t.notes {
                    if let Some(repl) = changes.remove(&n.id) {
                        *n = repl;
                    }
                }
            }
            Self::Delete { track, ids } => {
                let t = p.track_mut(track)?;
                let set = ids_checked(t, &ids)?;
                t.notes.retain(|n| !set.contains(&n.id));
            }
            Self::Clear { track, from, to } => {
                if from >= to || to > p.length() {
                    return Err("Некорректный диапазон очистки".into());
                }
                p.track_mut(track)?
                    .notes
                    .retain(|n| !(from..to).contains(&n.start));
            }
            Self::Develop {
                track,
                from,
                to,
                at,
                destination,
                transpose,
                invert_around,
                reverse,
                stretch,
                velocity_delta,
                remove_source,
            } => {
                let factor = stretch.unwrap_or(1.);
                if from >= to || to > p.length() || !(0.0625..=16.).contains(&factor) {
                    return Err("Проверьте границы и растяжение фразы (1/16–16)".into());
                }
                let mut copies = Vec::new();
                for n in &p.track(track)?.notes {
                    if !(from..to).contains(&n.start) {
                        continue;
                    }
                    let mut copy = n.clone();
                    let delta = if reverse == Some(true) {
                        to.saturating_sub(n.end())
                    } else {
                        n.start - from
                    };
                    copy.start = at.saturating_add((delta as f64 * factor).round() as u32);
                    copy.duration = ((copy.duration as f64 * factor).round() as u32).max(1);
                    if reverse == Some(true) {
                        reverse_bend(&mut copy.bend);
                        copy.modulation.reverse();
                    }
                    if let Some(axis) = invert_around {
                        copy.step = axis.saturating_mul(2).saturating_sub(n.step);
                        copy.fine = -copy.fine;
                        for b in &mut copy.bend {
                            b.cents = -b.cents;
                        }
                    }
                    copy.step = copy.step.saturating_add(transpose.unwrap_or(0));
                    copy.velocity = (copy.velocity as i32 + velocity_delta.unwrap_or(0) as i32)
                        .clamp(1, 127) as u8;
                    copies.push(copy);
                }
                if copies.is_empty() {
                    return Err("В исходном диапазоне нет нот".into());
                }
                let dest = destination.unwrap_or(track);
                if remove_source == Some(true) {
                    p.track_mut(track)?
                        .notes
                        .retain(|n| !(from..to).contains(&n.start));
                    p.track_mut(dest)?.notes.extend(copies);
                } else {
                    add_notes(p, dest, copies)?;
                }
            }
            Self::Quantize {
                track,
                unit,
                swing,
                ids,
                snap_scale,
            } => {
                let swing = swing.unwrap_or(0.);
                if unit == 0 || unit > PPQ * 16 || !(0.0..=0.75).contains(&swing) {
                    return Err("Проверьте сетку и свинг 0–0.75".into());
                }
                let len = p.length();
                let (edo, tonic, scale) = (p.edo, p.tonic, p.scale.clone());
                let t = p.track_mut(track)?;
                let set = ids.map(|ids| ids_checked(t, &ids)).transpose()?;
                for n in &mut t.notes {
                    if set.as_ref().is_some_and(|s| !s.contains(&n.id)) {
                        continue;
                    }
                    let ix = (n.start as f64 / unit as f64).round() as u32;
                    let shift = if ix % 2 == 1 {
                        (swing * unit as f64).round() as u32
                    } else {
                        0
                    };
                    n.start = ix
                        .saturating_mul(unit)
                        .saturating_add(shift)
                        .min(len.saturating_sub(n.duration));
                    if snap_scale == Some(true) && !scale.is_empty() {
                        let base = (n.step - tonic).div_euclid(edo) * edo + tonic;
                        let positions = scale
                            .iter()
                            .map(|&s| base + s)
                            .chain([base + edo, base - edo + scale.last().unwrap()]);
                        n.step = positions
                            .filter(|s| (-5 * edo..=4 * edo).contains(s))
                            .min_by_key(|s| (s - n.step).abs())
                            .unwrap_or(n.step);
                        n.fine = 0.;
                    }
                }
            }
        }
        Ok(())
    }
}
/// Reject invalid intermediate data before applying any dependent calculation.
pub fn edited(project: &Project, edits: Vec<Edit>) -> Result<Project> {
    if edits.is_empty() || edits.len() > 256 {
        return Err("В одной транзакции от 1 до 256 команд".into());
    }
    let mut next = project.clone();
    for (i, edit) in edits.into_iter().enumerate() {
        edit.perform(&mut next)
            .and_then(|_| next.validate())
            .map_err(|e| format!("Правка {}. {e}", i + 1))?;
    }
    next.sort();
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn batch_rejects_partial() {
        let p = Project::blank();
        let edits=serde_json::from_value(json!([{"op":"add_track","name":"B","instrument":123},{"op":"phrase","track":2,"at":0,"steps":[0,200],"unit":480}])).unwrap();
        assert!(edited(&p, edits).is_err());
        assert_eq!(p.tracks.len(), 1);
    }
    #[test]
    fn retune_and_invert() {
        let p = Project::blank();
        let edits=serde_json::from_value(json!([{"op":"phrase","track":1,"at":0,"steps":[-9,null,0,3],"unit":480},{"op":"develop","track":1,"from":0,"to":1920,"at":1920,"invert_around":0}])).unwrap();
        let p = edited(&p, edits).unwrap();
        assert_eq!(p.tracks[0].notes[3].step, 9);
        let mut n = p.clone();
        retune(&mut n, 31, true).unwrap();
        for (src, dst) in p.tracks[0].notes.iter().zip(n.tracks[0].notes.iter()) {
            assert!((n.frequency(dst) - p.frequency(src)).abs() < 1e-8)
        }
    }
    #[test]
    fn rhythmic_degrees() {
        let edits=serde_json::from_value(json!([
            {"op":"settings","edo":19,"tonic":2,"scale":[0,3,5,8,11,13,16]},
            {"op":"phrase","track":1,"unit":240,"at":0,"steps":[0,-1,null,7,10],"lengths":[3,1,2],"accents":[10,-5],"velocity":90,"gate":0.75,"degrees":true}
        ])).unwrap();
        let score = edited(&Project::blank(), edits).unwrap();
        let events: Vec<_> = score.tracks[0]
            .notes
            .iter()
            .map(|n| (n.start, n.duration, n.step, n.velocity))
            .collect();
        assert_eq!(
            events,
            [
                (0, 540, 2, 100),
                (720, 180, -1, 85),
                (1440, 540, 21, 85),
                (2160, 180, 29, 100)
            ]
        );
    }
}
