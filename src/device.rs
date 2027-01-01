//! A portable sound, independent of the DAW, the Lada transport or a
//! workspace. The same document goes into plug-in state and .ladasynth files.
use crate::{
    Result,
    music::{Tone, Track, valid_name},
    rift,
    temperament::{Grid, Temperament},
    tuning, wave,
};
use serde::{Deserialize, Serialize};

mod audio;
pub(crate) mod audition;
#[cfg(feature = "plugin")]
mod bridge;
pub(crate) mod link;
mod parameters;
pub(crate) mod pattern;
mod phrase;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Wave,
    Rift,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
    pub format: u8,
    pub name: String,
    pub edo: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperament: Option<Temperament>,
    pub reference_hz: f64,
    /// Offset in scale steps at MIDI key 69. A sound file never changes it.
    #[serde(default)]
    pub transpose: i32,
    pub bend: u8,
    pub output: f32,
    pub bypass: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wave: Option<Box<wave::Patch>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rift: Option<rift::Patch>,
}

impl Program {
    pub fn factory(kind: Kind, id: u16) -> Result<Self> {
        let mut p = Self {
            format: 1,
            name: String::new(),
            edo: 12,
            temperament: None,
            reference_hz: 440.,
            transpose: 0,
            bend: 2,
            output: 75.,
            bypass: false,
            wave: None,
            rift: None,
        };
        match kind {
            Kind::Wave => {
                let sound = wave::preset(id)?;
                p.name = sound.name;
                p.wave = Some(Box::new(sound.patch));
            }
            Kind::Rift => {
                let sound = rift::preset(id)?;
                p.name = sound.name.to_string();
                p.rift = Some(sound.patch);
            }
        }
        Ok(p)
    }
    pub fn from_track(t: &Track) -> Result<Self> {
        let kind = if t.rift.is_some() {
            Kind::Rift
        } else {
            Kind::Wave
        };
        let mut p = Self::factory(kind, 1)?;
        p.wave = t.wave.clone().map(Box::new);
        p.rift = t.rift;
        p.name = t.patch_name.clone().unwrap_or_else(|| t.name.clone());
        p.check()?;
        Ok(p)
    }
    /// Seed a fresh VST3 with its built-in counterpart. The controller's
    /// preview keys and scale intervals should start in the project's grid.
    pub(crate) fn for_insert(
        project: &crate::music::Project,
        t: &Track,
        identifier: &str,
    ) -> Result<Option<Self>> {
        let matches = match Kind::hosted(identifier) {
            Some(Kind::Rift) => t.rift.is_some(),
            Some(Kind::Wave) => t.wave.is_some(),
            None => false,
        };
        if !matches {
            return Ok(None);
        }
        let mut p = Self::from_track(t)?;
        p.edo = project.edo;
        p.temperament = project.temperament;
        p.reference_hz = project.reference_hz;
        p.check()?;
        Ok(Some(p))
    }
    /// A portable sound cannot retune a keyboard, change the output level
    /// or silently switch bypass. Full DAW state still recalls all three.
    pub fn with_sound(&self, sound: &Self) -> Result<Self> {
        if self.check()? != sound.check()? {
            return Err("Выберите Lada Wave или Lada Rift".into());
        }
        Ok(Self {
            name: sound.name.clone(),
            rift: sound.rift,
            wave: sound.wave.clone(),
            ..self.clone()
        })
    }

    pub fn sound_bytes(&self) -> Result<Vec<u8>> {
        let sound = Self::factory(self.check()?, 1)?.with_sound(self)?;
        serde_json::to_vec(&sound).map_err(|e| e.to_string())
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        if data.is_empty() || data.len() > 512 * 1024 {
            return Err("Проверьте размер файла .ladasynth".into());
        }
        let p: Self =
            serde_json::from_slice(data).map_err(|_| "Проверьте формат файла .ladasynth")?;
        p.check()?;
        Ok(p)
    }

    /// Untrusted drops are decoded here just like a native file open.
    /// Only the name and matching timbre can reach the editor undo stack.
    pub(crate) fn dropped(text: &str, kind: Kind) -> Result<serde_json::Value> {
        let p = Self::decode(text.as_bytes())?;
        match (kind, p.rift, p.wave) {
            (Kind::Rift, Some(patch), _) => Ok(serde_json::json!({"name":p.name,"patch":patch})),
            (Kind::Wave, _, Some(patch)) => Ok(serde_json::json!({"name":p.name,"patch":patch})),
            (Kind::Rift, _, _) => Err("Откройте этот звук в Lada Wave".into()),
            (Kind::Wave, _, _) => Err("Откройте этот звук в Lada Rift".into()),
        }
    }

    pub fn grid(&self) -> Grid {
        Grid {
            rows: self.edo,
            temperament: self.temperament,
        }
    }

    pub fn check(&self) -> Result<Kind> {
        if self.format != 1
            || !valid_name(&self.name)
            || !(tuning::MIN_EDO..=tuning::MAX_EDO).contains(&self.edo)
            || self.temperament.is_some_and(|t| t.rows() != self.edo)
            || !(-5 * self.edo..=4 * self.edo).contains(&self.transpose)
            || !(300.0..=600.0).contains(&self.reference_hz)
            || !(1..=48).contains(&self.bend)
            || !(0.0..=100.0).contains(&self.output)
        {
            return Err("Проверьте настройки инструмента".into());
        }
        match (&self.wave, &self.rift) {
            (Some(p), None) => {
                p.check()?;
                Ok(Kind::Wave)
            }
            (None, Some(p)) => {
                p.check()?;
                Ok(Kind::Rift)
            }
            _ => Err("Выберите Lada Wave или Lada Rift".into()),
        }
    }
    /// Copy the timbre only. A score owns its own tuning, mix and transport.
    pub fn apply(&self, t: &mut Track) -> Result<()> {
        self.check()?;
        t.clear_wav();
        t.tone = Tone::default();
        t.wave = self.wave.as_deref().cloned();
        t.rift = self.rift;
        t.patch_name = Some(self.name.clone());
        Ok(())
    }
}

impl Kind {
    /// A menu label is not an identifier. The native host independently
    /// checks the VST3 class ID and negotiates the private track connection.
    pub(crate) fn hosted(id: &str) -> Option<Self> {
        match id.split_once('/')?.0 {
            "v3-music.lada.rift.vst3" => Some(Self::Rift),
            "v3-music.lada.wave.vst3" => Some(Self::Wave),
            _ => None,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Wave => "Lada Wave",
            Self::Rift => "Lada Rift",
        }
    }
}
