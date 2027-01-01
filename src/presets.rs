//! Snapshot just the sound of one track, without a score, effect levels,
//! automation or a filesystem path. Immutable PCM stays in the same workspace.
//! A project that uses the sound has its own complete copy of the metadata.
use crate::{
    Result, bank,
    music::{Project, Sample, Tone, Track, valid_name},
    workspace::{self, Archive, Workspace},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, io::Write, path::PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Preset {
    name: String,
    tags: String,
    instrument: u16,
    tone: Tone,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wave: Option<crate::wave::Patch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rift: Option<crate::rift::Patch>,
    sample: Option<Sample>,
    zones: Vec<Sample>,
}

impl Preset {
    pub(crate) fn from_rift(name: &str, patch: crate::rift::Patch) -> Self {
        let mut t = Track::new(1, name.to_owned(), 1);
        t.patch_name = Some(name.trim().to_owned());
        t.rift = Some(patch);
        Self::from_track(&t)
    }
    pub(crate) fn from_wave(name: &str, patch: crate::wave::Patch) -> Self {
        let mut t = Track::new(1, name.to_owned(), 1);
        t.patch_name = Some(name.trim().to_owned());
        t.wave = Some(patch);
        Self::from_track(&t)
    }
    pub fn from_track(t: &Track) -> Self {
        let name = t
            .patch_name
            .clone()
            .or_else(|| t.sample.as_ref().map(|s| s.name.clone()))
            .unwrap_or_else(|| {
                if t.tone.pure {
                    crate::language::label("Синус").into()
                } else {
                    bank::instrument(t.instrument).name
                }
            });
        Self {
            name,
            tags: String::new(),
            instrument: t.instrument,
            tone: t.tone,
            wave: t.wave.clone(),
            rift: t.rift,
            sample: t.sample.clone(),
            zones: t.zones.clone(),
        }
    }
    pub fn apply(&self, t: &mut Track) {
        t.instrument = self.instrument;
        t.tone = self.tone;
        t.external = None;
        t.wave = self.wave.clone();
        t.rift = self.rift;
        t.sample = self.sample.clone();
        t.zones = self.zones.clone();
        t.patch_name = Some(self.name.clone());
    }
    pub fn describe(&self) -> Value {
        let base = bank::instrument(self.instrument);
        let count = if self.wave.is_some() || self.rift.is_some() {
            0
        } else if self.sample.is_some() {
            1 + self.zones.len()
        } else if self.tone.pure {
            0
        } else {
            base.registers.unwrap_or(0)
        };
        let roots = self
            .sample
            .iter()
            .chain(&self.zones)
            .map(|s| s.root_hz)
            .collect::<Vec<_>>();
        let source = if self.rift.is_some() {
            "rift"
        } else if self.wave.is_some() {
            "wave"
        } else if self.sample.is_some() {
            "wav"
        } else if self.tone.pure {
            "sine"
        } else if base.registers.is_some() {
            "acoustic"
        } else {
            "synth"
        };
        json!({"name":self.name,"tags":self.tags,"source":source,"instrument":self.instrument,"base":if self.rift.is_some(){"Lada Rift".to_owned()}else if self.wave.is_some(){"Lada Wave".to_owned()}else{base.name},
            "tone":self.tone,"registers":count,"roots_hz":roots})
    }
    pub fn project(&self) -> Result<Project> {
        if self.tags.chars().count() > 120
            || self.tags.chars().any(|c| c.is_control())
            || !valid_name(&self.name)
        {
            return Err("Для имени доступно 96 символов, для меток 120".into());
        }
        let mut p = Project::blank();
        p.title = self.name.clone();
        p.tracks[0].name = self.name.clone();
        self.apply(&mut p.tracks[0]);
        p.validate()?;
        Ok(p)
    }
    fn check_audio(&self, w: &Workspace) -> Result<()> {
        for s in self.sample.iter().chain(&self.zones) {
            let path = w.sample_path(s)?;
            if !fs::metadata(path)
                .is_ok_and(|info| info.is_file() && info.len() == s.frames as u64 * 2)
            {
                return Err(format!(
                    "Нет записи для «{}». Восстановите её из файла .lada",
                    s.name
                ));
            }
        }
        Ok(())
    }
    fn matches(&self, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        // A saved name and its tags are user text. The factory aliases in
        // base.tags keep the same search working after a language switch.
        let base = bank::instrument(self.instrument);
        let text =
            format!("{} {} {} {}", self.name, self.tags, base.name, base.tags).to_lowercase();
        query.split_whitespace().all(|word| text.contains(word))
    }
}
const DIR: &str = "presets";
fn suffix(hidden: bool) -> &'static str {
    if hidden { "hidden" } else { "json" }
}
fn path(w: &Workspace, id: &str, hidden: bool) -> Result<PathBuf> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Проверьте код сохранённого инструмента".into());
    }
    w.child(DIR, id, suffix(hidden))
}
fn read(w: &Workspace, id: &str, hidden: bool) -> Result<Preset> {
    let file = path(w, id, hidden)?;
    let data = workspace::read_limit(&file, 16 * 1024)
        .map_err(|_| "Инструмент недоступен. Обновите список")?;
    let item: Preset = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    item.project()?;
    Ok(item)
}
pub(crate) fn load(w: &Workspace, id: &str) -> Result<Preset> {
    let item = read(w, id, false)?;
    item.check_audio(w)?;
    Ok(item)
}
/// Only Wave drafts can be recalled here. Ordinary samples, external
/// instruments and their paths never enter the Wave tool responses.
pub(crate) fn wave_sound(w: &Workspace, id: &str) -> Result<(String, crate::wave::Patch)> {
    let item = read(w, id, false)?;
    Ok((item.name, item.wave.ok_or("Нет такого пресета Lada Wave")?))
}

pub(crate) fn rift_sound(w: &Workspace, id: &str) -> Result<(String, crate::rift::Patch)> {
    let item = read(w, id, false)?;
    Ok((item.name, item.rift.ok_or("Нет такого пресета Lada Rift")?))
}

pub(crate) fn rift_list(
    w: &Workspace,
    query: &str,
    offset: usize,
    limit: usize,
    hidden: bool,
) -> Result<Value> {
    let query = query.to_lowercase();
    let mut total = 0;
    let mut instruments = vec![];
    for id in w.files(DIR, suffix(hidden))?.into_iter().rev() {
        let Ok(item) = read(w, &id, hidden) else {
            continue;
        };
        let Some(patch) = item.rift else { continue };
        let text = format!("{} {} {:?}", item.name, item.tags, patch.family).to_lowercase();
        if !query.split_whitespace().all(|word| text.contains(word)) {
            continue;
        }
        total += 1;
        if total > offset && instruments.len() < limit {
            instruments.push(
                json!({"saved_id":id,"name":item.name,"tags":item.tags,"family":patch.family}),
            );
        }
    }
    Ok(json!({"source":"saved","total":total,"instruments":instruments}))
}

/// A summary keeps even two imported tables out of the list response.
/// IDs are immutable, so the client can request a chosen sound on demand.
pub(crate) fn wave_list(
    w: &Workspace,
    query: &str,
    offset: usize,
    limit: usize,
    hidden: bool,
) -> Result<Value> {
    let query = query.to_lowercase();
    let mut found = 0;
    let mut instruments = vec![];
    for id in w.files(DIR, suffix(hidden))?.into_iter().rev() {
        let Ok(item) = read(w, &id, hidden) else {
            continue;
        };
        let Some(patch) = item.wave else { continue };
        let shape = |i: u8| {
            crate::wave::SHAPES
                .get(i as usize)
                .copied()
                .unwrap_or("WAV")
        };
        let text = format!(
            "{} {} {} {}",
            item.name,
            item.tags,
            shape(patch.a),
            shape(patch.b)
        )
        .to_lowercase();
        if !query.split_whitespace().all(|word| text.contains(word)) {
            continue;
        }
        found += 1;
        if found <= offset || instruments.len() >= limit {
            continue;
        }
        instruments.push(json!({"saved_id":id,"name":item.name,"tags":item.tags,
            "a":patch.a,"b":patch.b}));
    }
    Ok(json!({"source":"saved","total":found,"instruments":instruments}))
}

pub(crate) fn list(
    w: &Workspace,
    hidden: bool,
    query: &str,
    offset: usize,
    limit: usize,
) -> Result<Value> {
    let query = query.to_lowercase();
    let mut skipped = 0;
    let mut found = 0;
    let mut instruments = vec![];
    for id in w.files(DIR, suffix(hidden))?.into_iter().rev() {
        let Ok(item) = read(w, &id, hidden) else {
            skipped += 1;
            continue;
        };
        if !item.matches(&query) {
            continue;
        }
        found += 1;
        if found <= offset || instruments.len() >= limit {
            continue;
        }
        let mut info = item.describe();
        info["preset"] = json!(id);
        info["ready"] = json!(item.check_audio(w).is_ok());
        instruments.push(info);
    }
    Ok(json!({"source":"saved","instruments":instruments,"total":found,"unreadable":skipped}))
}
pub(crate) fn store(
    w: &Workspace,
    revision: u64,
    mut item: Preset,
    name: &str,
    tags: &str,
    archive: Option<&Archive>,
) -> Result<String> {
    item.name = name.trim().into();
    item.tags = tags.trim().into();
    let instrument = item.project()?;
    let data = serde_json::to_vec(&item).map_err(|e| e.to_string())?;
    let _guard = w.lock()?;
    w.read()?.check(revision)?;
    let id = workspace::unique();
    let output = path(w, &id, false)?;
    if let Some(src) = archive {
        src.install(w, &instrument)?;
    }
    item.check_audio(w)?;
    workspace::atomic_output(&output, false, |f| {
        f.write_all(&data).map_err(|e| e.to_string())
    })?;
    Ok(id)
}
/// Hiding is always reversible. Audio is never removed or renamed, so open
/// projects, undo snapshots, and pending proposals keep sounding the same.
pub(crate) fn hide(w: &Workspace, id: &str, hide: bool) -> Result<()> {
    let _guard = w.lock()?;
    let src = path(w, id, !hide)?;
    let dest = path(w, id, hide)?;
    if dest.exists() || !src.is_file() {
        return Err("Список уже изменился. Откройте его заново".into());
    }
    fs::rename(src, dest).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;
