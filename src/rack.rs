//! A project stores installed instrument identifiers, never file paths.
use crate::{Result, music::Project};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
pub(crate) mod block;
pub(crate) mod native;
pub(crate) mod part;
pub(crate) mod plan;

// The dedicated plug-in receives pitch, pressure and CC74 over MIDI.
// Its stereo return is processed after synthesis, so a pan or level
// gesture alone never needs to take a MIDI channel from another key.
pub(crate) fn moves_channel(n: &crate::music::Note) -> bool {
    !n.bend.is_empty() || !n.modulation.pressure.is_empty() || !n.modulation.slide.is_empty()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct External {
    pub id: String,
    pub name: String,
    pub bend: u8,
    #[serde(default)]
    pub channels: u8,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub preset: String,
    #[serde(default, skip_serializing_if = "str::is_empty")]
    pub data: Arc<str>,
    #[serde(skip)]
    pub(crate) live: Option<native::Instance>,
}
impl External {
    pub fn check(&self) -> Result<()> {
        if self.id.len() > 512
            || self.id.chars().any(|c| c.is_control())
            || !(self.id.starts_with("v3-") || self.id.starts_with("au-"))
            || !crate::music::valid_name(&self.name)
            || !(1..=24).contains(&self.bend)
            || self.data.len() > 8 * 1024 * 1024
            || self.channels > 16
            || self.preset.len() > 128
            || !self.preset.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Err("Проверьте инструмент, каналы и диапазон Pitch Bend".into());
        }
        Ok(())
    }
}
impl External {
    pub(crate) fn connected(&self) -> Result<&native::Instance> {
        self.live.as_ref().ok_or_else(|| {
            crate::language::label("Подключите инструмент через VST3 / AU на дорожке").to_owned()
        })
    }
    pub(crate) fn capture(&mut self) -> Result<()> {
        if let Some(instance) = &self.live {
            let state = instance.call(json!({"op":"store"}))?;
            self.data = state["data"]
                .as_str()
                .ok_or("Нет ответа от инструмента")?
                .into();
            self.check()?;
        }
        Ok(())
    }
}
pub(crate) fn snapshot(p: &Project, independent: bool) -> Result<Project> {
    let mut next = p.clone();
    for t in &mut next.tracks {
        if let Some(unit) = &mut t.external
            && unit.live.is_some()
        {
            unit.capture()?;
            if independent {
                unit.live = Some(native::Instance::connect(unit, 48000.)?.0);
            }
        }
    }
    Ok(next)
}
/// Save the last audible settings in the undo entry when a Lada VST3
/// leaves a track. A project can contain untrusted or unavailable plug-ins.
/// Read only the live instrument we already negotiated for this exact slot.
pub(crate) fn capture_departing(old: &mut Project, live: &Project, next: &Project) -> Result<()> {
    for track in &mut old.tracks {
        let Some(saved) = &mut track.external else {
            continue;
        };
        if crate::device::Kind::hosted(&saved.id).is_none()
            || next
                .track(track.id)
                .ok()
                .and_then(|t| t.external.as_ref())
                .is_some_and(|s| s.id == saved.id)
        {
            continue;
        }
        if let Some(slot) = live.track(track.id).ok().and_then(|t| t.external.as_ref())
            && slot.id == saved.id
            && slot.preset == saved.preset
            && slot.data == saved.data
            && slot
                .live
                .as_ref()
                .is_some_and(|instance| instance.track_pitch())
        {
            let mut captured = slot.clone();
            captured.capture()?;
            saved.data = captured.data;
        }
    }
    Ok(())
}

pub(crate) fn attach(next: &mut Project, old: &Project) {
    for t in &mut next.tracks {
        if let Some(e) = &mut t.external
            && e.live.is_none()
            && let Ok(previous) = old.track(t.id)
            && let Some(src) = &previous.external
            && !e.preset.is_empty()
            && src.id == e.id
            && src.preset == e.preset
            && src.data == e.data
        {
            e.live = src.live.clone();
        }
    }
}
