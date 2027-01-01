use crate::{Result, tuning};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const PPQ: u32 = 960;
pub const MAX_TRACKS: usize = 32;
pub const MAX_NOTES: usize = 50000;
pub const MAX_BARS: u32 = 512;
pub const MAX_VOICES: usize = 128;
pub const MAX_REGISTERS: usize = 16;
pub const BEND_POINTS: usize = 64;
pub const TOTAL_POINTS: usize = 65536;

/// Linear interpolation in cents. The implicit start is (0, 0), and the
/// last value is held for the rest of the note, including its release.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Bend {
    /// Position as a fraction of this note's length, 0..1, strictly increasing.
    pub at: f64,
    /// Offset in cents from the step plus its fine correction, -1200..1200.
    pub cents: f64,
}
/// Time reversal can make the two implicit boundaries explicit. Reserve room
/// for them even when a musician has used all 64 interior control points.
pub fn fits_bend(points: &[Bend]) -> bool {
    points.len()
        <= BEND_POINTS
            + usize::from(points.first().is_some_and(|p| p.at == 0.))
            + usize::from(points.last().is_some_and(|p| p.at == 1.))
}

pub fn bend_at(points: &[Bend], position: f64) -> f64 {
    let time = position.clamp(0., 1.);
    let right = points.partition_point(|b| b.at <= time);
    let previous = if right > 0 {
        points[right - 1]
    } else {
        Bend { at: 0., cents: 0. }
    };
    if let Some(b) = points.get(right) {
        previous.cents + (b.cents - previous.cents) * (time - previous.at) / (b.at - previous.at)
    } else {
        previous.cents
    }
}

pub fn reverse_bend(points: &mut Vec<Bend>) {
    if points.is_empty() {
        return;
    }
    if points[0].at > 0. {
        points.insert(0, Bend { at: 0., cents: 0. });
    }
    let end = points.last().unwrap();
    if end.at < 1. {
        points.push(Bend {
            at: 1.,
            cents: end.cents,
        });
    }
    points.reverse();
    for b in points {
        b.at = 1. - b.at;
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub id: u32,
    /// Signed steps relative to A4, which is 0.
    pub step: i32,
    /// Absolute start in ticks, 960 ticks per quarter.
    pub start: u32,
    /// Duration in ticks.
    pub duration: u32,
    /// Integer dynamics 1..127.
    pub velocity: u8,
    /// Optional per-note detuning in cents (-100..100).
    #[serde(default)]
    pub fine: f64,
    /// Optional per-note pitch motion. Time follows any note resize.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bend: Vec<Bend>,
    #[serde(
        default,
        skip_serializing_if = "crate::modulation::Modulation::is_empty"
    )]
    pub modulation: crate::modulation::Modulation,
}
impl Note {
    pub fn end(&self) -> u32 {
        self.start.saturating_add(self.duration)
    }
    pub fn bend_at_tick(&self, tick: u32) -> f64 {
        bend_at(
            &self.bend,
            tick.saturating_sub(self.start) as f64 / self.duration as f64,
        )
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sample {
    pub key: String,
    pub name: String,
    pub root_hz: f64,
    pub looped: bool,
    pub frames: u32,
}
/// Factory overrides (%). Sine keeps bends and fine offsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Tone {
    /// -100..100, 0 keeps the original spectrum.
    pub brightness: i16,
    /// 10..400, 100 keeps the original onset.
    pub attack: u16,
    /// 10..400, subject to a 2.5 s release limit.
    pub release: u16,
    /// 0..200, 0 disables vibrato.
    pub vibrato: u16,
    /// 0..200, 0 disables unison detuning.
    pub width: u16,
    /// Synth partials toward project EDO, 0..100%.
    pub partial_tuning: u8,
    /// Reference sine, independent of the selected factory instrument.
    pub pure: bool,
}
impl Default for Tone {
    fn default() -> Self {
        Self {
            brightness: 0,
            attack: 100,
            release: 100,
            vibrato: 100,
            width: 100,
            partial_tuning: 0,
            pure: false,
        }
    }
}
impl Tone {
    pub fn valid(self) -> bool {
        (-100..=100).contains(&self.brightness)
            && (10..=400).contains(&self.attack)
            && (10..=400).contains(&self.release)
            && self.vibrato <= 200
            && self.width <= 200
            && self.partial_tuning <= 100
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub id: u32,
    pub name: String,
    pub instrument: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wave: Option<crate::wave::Patch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rift: Option<crate::rift::Patch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external: Option<crate::rack::External>,
    #[serde(default, skip_serializing_if = "crate::effects::Strip::empty")]
    pub fx: crate::effects::Strip,
    /// Descriptive name of a copied voice. Never a reference to a library.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patch_name: Option<String>,
    #[serde(default)]
    pub tone: Tone,
    pub gain: f32,
    pub pan: f32,
    #[serde(default, skip_serializing_if = "crate::automation::Controls::is_empty")]
    pub automation: crate::automation::Controls,
    pub mute: bool,
    pub solo: bool,
    pub color: u8,
    pub sample: Option<Sample>,
    /// Additional pitched recordings, ordered by insertion. The primary
    /// sample remains in its original field for existing single-WAV scores.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<Sample>,
    pub notes: Vec<Note>,
}
impl Track {
    pub fn new(id: u32, name: String, instrument: u16) -> Self {
        Self {
            id,
            name,
            instrument,
            wave: None,
            rift: None,
            external: None,
            fx: Default::default(),
            patch_name: None,
            tone: Tone::default(),
            gain: 0.80,
            pan: 0.,
            automation: Default::default(),
            mute: false,
            solo: false,
            color: ((id - 1) % 8) as u8,
            sample: None,
            zones: vec![],
            notes: vec![],
        }
    }
    pub fn recordings(&self) -> impl Iterator<Item = &Sample> {
        self.sample.iter().chain(&self.zones)
    }
    pub fn recordings_mut(&mut self) -> impl Iterator<Item = &mut Sample> {
        self.sample.iter_mut().chain(&mut self.zones)
    }
    pub fn has_synth(&self) -> bool {
        self.wave.is_some() || self.rift.is_some()
    }
    pub fn clear_wav(&mut self) {
        self.wave = None;
        self.rift = None;
        self.external = None;
        self.patch_name = None;
        self.sample = None;
        self.zones.clear();
    }
    pub fn insert_wav(&mut self, sample: Sample, append: bool) -> Result<()> {
        self.patch_name = None;
        self.wave = None;
        self.rift = None;
        self.external = None;
        if !append {
            self.clear_wav();
        }
        if self.sample.is_none() {
            self.sample = Some(sample);
        } else {
            if self.zones.len() + 1 >= MAX_REGISTERS {
                return Err("До 16 регистров WAV на дорожку".into());
            }
            self.zones.push(sample);
        }
        Ok(())
    }
    pub fn remove_wav(&mut self, index: usize) -> Result<()> {
        if self.sample.is_none() || index > self.zones.len() {
            return Err("Нет такого регистра".into());
        }
        self.patch_name = None;
        if index == 0 {
            self.sample = if self.zones.is_empty() {
                None
            } else {
                Some(self.zones.remove(0))
            };
        } else {
            self.zones.remove(index - 1);
        }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marker {
    /// One-based, like the piano roll ruler.
    pub bar: u32,
    pub name: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub format: u32,
    pub title: String,
    pub edo: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperament: Option<crate::temperament::Temperament>,
    pub reference_hz: f64,
    pub bpm: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tempo: Vec<crate::tempo::Point>,
    pub beats_per_bar: u32,
    pub bars: u32,
    #[serde(default)]
    pub markers: Vec<Marker>,
    pub loop_on: bool,
    pub loop_start: u32,
    pub loop_end: u32,
    pub tonic: i32,
    /// Sorted pitch classes above tonic. Empty means the full grid.
    pub scale: Vec<i32>,
    pub master: f32,
    #[serde(default, skip_serializing_if = "crate::effects::Strip::empty")]
    pub fx: crate::effects::Strip,
    pub space: f32,
    pub echo: f32,
    pub tracks: Vec<Track>,
    pub next_track: u32,
    pub next_note: u32,
}
pub fn valid_name(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().count() <= 96 && !s.chars().any(|c| c.is_control())
}
impl Project {
    pub fn blank() -> Self {
        Self {
            format: 1,
            title: crate::language::label("Новая мелодия").into(),
            edo: 19,
            temperament: None,
            reference_hz: 440.,
            bpm: 112.,
            tempo: vec![],
            beats_per_bar: 4,
            bars: 8,
            markers: vec![],
            loop_on: true,
            loop_start: 0,
            loop_end: PPQ * 32,
            tonic: 0,
            scale: vec![],
            master: 0.82,
            fx: Default::default(),
            space: 0.22,
            echo: 0.08,
            tracks: vec![Track::new(1, crate::language::label("Мелодия").into(), 1)],
            next_track: 2,
            next_note: 1,
        }
    }
    pub fn length(&self) -> u32 {
        self.bars
            .saturating_mul(self.beats_per_bar)
            .saturating_mul(PPQ)
    }
    pub fn frequency(&self, n: &Note) -> f64 {
        self.step_hz(n.step, n.fine)
    }
    pub fn frequency_at(&self, n: &Note, tick: u32) -> f64 {
        self.frequency(n) * (n.bend_at_tick(tick) / 1200.).exp2()
    }
    pub fn audible(&self, t: &Track) -> bool {
        !t.mute && (t.solo || !self.tracks.iter().any(|other| other.solo))
    }
    pub fn track(&self, id: u32) -> Result<&Track> {
        self.tracks
            .iter()
            .find(|t| t.id == id)
            .ok_or_else(|| format!("Нет дорожки #{id}"))
    }
    pub fn track_mut(&mut self, id: u32) -> Result<&mut Track> {
        self.tracks
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or_else(|| format!("Нет дорожки #{id}"))
    }
    pub fn fresh_id(&mut self) -> Result<u32> {
        let id = self.next_note;
        self.next_note = id.checked_add(1).ok_or("Закончились ID нот")?;
        Ok(id)
    }
    pub fn count(&self) -> usize {
        self.tracks.iter().map(|t| t.notes.len()).sum()
    }
    pub fn sort(&mut self) {
        for t in &mut self.tracks {
            t.notes.sort_unstable_by_key(|n| (n.start, n.step, n.id));
        }
    }
    pub fn validate(&self) -> Result<()> {
        if self.format != 1 {
            return Err(format!("Неизвестный формат проекта {}", self.format));
        }
        if !valid_name(&self.title) {
            return Err("Укажите название проекта длиной 1–96 символов".into());
        }
        tuning::check(self.edo, self.reference_hz)?;
        crate::temperament::Grid::new(self.edo, self.temperament)?;
        if !(20.0..=400.0).contains(&self.bpm)
            || !(1..=16).contains(&self.beats_per_bar)
            || !(1..=MAX_BARS).contains(&self.bars)
        {
            return Err("Допускается 20–400 BPM, 1–16 четвертей в такте и 1–512 тактов".into());
        }
        self.check_tempo()?;
        if self.loop_start >= self.loop_end
            || self.loop_end > self.length()
            || self.loop_end - self.loop_start < PPQ / 16
        {
            return Err("Петля должна лежать внутри проекта и длиться не менее 60 тиков".into());
        }
        if self.markers.iter().any(|m| {
            m.bar == 0 || m.bar > self.bars || !valid_name(&m.name) || m.name.chars().count() > 40
        }) || self.markers.windows(2).any(|ab| ab[0].bar >= ab[1].bar)
        {
            return Err(
                "Укажите по одной метке на такт внутри проекта, длина названия 1–40 символов"
                    .into(),
            );
        }
        if self.tonic < 0
            || self.tonic >= self.edo
            || self.scale.first().is_some_and(|s| *s != 0)
            || self.scale.iter().any(|s| *s < 0 || *s >= self.edo)
            || !self.scale.windows(2).all(|p| p[0] < p[1])
        {
            return Err("Задайте тонику от 0 до EDO−1 и возрастающие ступени лада от 0".into());
        }
        if [self.master, self.space, self.echo]
            .iter()
            .any(|v| !(0.0..=1.0).contains(v))
        {
            return Err("Громкость и эффекты должны быть в пределах 0–1".into());
        }
        if !(1..=MAX_TRACKS).contains(&self.tracks.len()) || self.count() > MAX_NOTES {
            return Err(format!(
                "В проекте должно быть 1–{MAX_TRACKS} дорожки и до {MAX_NOTES} нот"
            ));
        }
        self.fx.check()?;
        let mut tracks = HashSet::new();
        let mut sample_keys = HashSet::new();
        let mut frames = 0usize;
        let mut controls = 0;
        let mut notes = HashSet::new();
        let mut points = 0;
        let mut express = 0;
        let mut events = Vec::with_capacity(self.count() * 2);
        if self.next_note == 0 {
            return Err("Неверный счётчик нот".into());
        }
        for t in &self.tracks {
            t.fx.check()?;
            if let Some(w) = &t.wave {
                w.check()?
            }
            if let Some(r) = &t.rift {
                r.check()?
            }
            if let Some(e) = &t.external {
                e.check()?
            }
            if t.wave.is_some() as u8
                + t.rift.is_some() as u8
                + t.external.is_some() as u8
                + t.sample.is_some() as u8
                > 1
            {
                return Err("Выберите один источник звука для дорожки".into());
            }
            controls += t.automation.validate(self.length())?;
            if controls > crate::automation::PROJECT_LIMIT {
                return Err("В проекте больше 65 536 точек автоматизации".into());
            }
            if t.zones.len() >= MAX_REGISTERS || (!t.zones.is_empty() && t.sample.is_none()) {
                return Err(
                    "Для дополнительных регистров нужна основная запись. Предел — 16 WAV".into(),
                );
            }
            let mut roots = Vec::<f64>::new();
            for s in t.recordings() {
                if s.key.len() != 32
                    || !s.key.bytes().all(|b| b.is_ascii_hexdigit())
                    || !valid_name(&s.name)
                    || !(20.0..=5000.0).contains(&s.root_hz)
                    || !(480..=48000 * 180).contains(&s.frames)
                {
                    return Err(format!("Некорректный сэмпл на дорожке #{}", t.id));
                }
                if roots.iter().any(|r| (r - s.root_hz).abs() < 0.000001) {
                    return Err(format!(
                        "Регистры WAV на дорожке #{} должны иметь разные опорные частоты",
                        t.id
                    ));
                }
                roots.push(s.root_hz);
                if !sample_keys.insert(&s.key) {
                    continue;
                }
                frames += s.frames as usize;
                if frames > 64 * 1024 * 1024 {
                    return Err("Суммарный размер сэмплов в проекте превышает 128 МиБ".into());
                }
            }
            if !tracks.insert(t.id)
                || t.id == 0
                || t.id >= self.next_track
                || !valid_name(&t.name)
                || t.patch_name.as_deref().is_some_and(|s| !valid_name(s))
                || t.color >= 8
                || !crate::bank::valid(t.instrument)
                || !t.tone.valid()
                || !(0.0..=1.5).contains(&t.gain)
                || !(-1.0..=1.0).contains(&t.pan)
            {
                return Err(format!("Проверьте параметры дорожки #{}", t.id));
            }
            for n in &t.notes {
                express += n.modulation.points();
                if express > TOTAL_POINTS {
                    return Err("В проекте больше 65 536 точек параметров нот".into());
                }
                n.modulation
                    .validate()
                    .map_err(|why| format!("Нота #{}. {why}", n.id))?;
                points += n.bend.len();
                if points > TOTAL_POINTS {
                    return Err("В проекте больше 65 536 точек изменения высоты".into());
                }
                if !fits_bend(&n.bend)
                    || n.bend.iter().any(|b| {
                        !(0.0..=1.0).contains(&b.at) || !(-1200.0..=1200.0).contains(&b.cents)
                    })
                    || n.bend.windows(2).any(|s| s[1].at - s[0].at < 1e-10)
                {
                    return Err(format!(
                        "Нота #{}. Укажите до 64 внутренних точек высоты в пределах ±1200 ¢, позиции от 0 до 1 по возрастанию",
                        n.id
                    ));
                }
                if !notes.insert(n.id) || n.id == 0 || n.id >= self.next_note {
                    return Err(format!("Неверный или повторный ID ноты {}", n.id));
                }
                if n.end() > self.length() || n.duration == 0 {
                    return Err(format!(
                        "Нота #{} выходит за пределы проекта или имеет нулевую длину. Увеличьте число тактов",
                        n.id
                    ));
                }
                if !(1..=127).contains(&n.velocity)
                    || !(-100.0..=100.0).contains(&n.fine)
                    || !(-5 * self.edo..=4 * self.edo).contains(&n.step)
                {
                    return Err(format!(
                        "Нота #{} вне диапазона A−1…A8, силы 1–127 или поправки ±100 ¢",
                        n.id
                    ));
                }
                events.push((n.start, 1i32));
                events.push((n.end(), -1));
            }
        }
        events.sort_unstable();
        let mut voices = 0;
        for (_, delta) in events {
            voices += delta;
            if voices > MAX_VOICES as i32 {
                return Err(format!("Более {MAX_VOICES} одновременных нот"));
            }
        }
        Ok(())
    }
}
