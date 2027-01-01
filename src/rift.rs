//! Lada Rift. A gesture traces a timbral path over the life of each note.
//! All coordinates are continuous percentages. A patch is self-contained.
use crate::{
    Result,
    music::{Project, Tone},
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

mod bank;
mod blend;
mod choices;
pub use blend::Part;
pub(crate) use blend::{Borrow, reply as borrow};
mod contact;
mod ensemble;
mod field;
mod fit;
mod gesture;
mod imprint;
pub(crate) mod similar;
pub(crate) use fit::Played;
pub use fit::Profile;
pub(crate) use gesture::reply as performance;
pub(crate) use imprint::from_base64;
pub use imprint::{Impression, from_wav};
mod voice;
pub use bank::{COUNT, Scene, catalog, preset};
pub(crate) use field::{Charge, Field};
pub(crate) use voice::Voice;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Family {
    #[default]
    Strike,
    Glass,
    Pluck,
    Brass,
    Choir,
    Pad,
    Bass,
    Lead,
    Prism,
    Flux,
    Arc,
    Tide,
}

pub const FAMILIES: [Family; 12] = [
    Family::Strike,
    Family::Glass,
    Family::Pluck,
    Family::Brass,
    Family::Choir,
    Family::Pad,
    Family::Bass,
    Family::Lead,
    Family::Prism,
    Family::Flux,
    Family::Arc,
    Family::Tide,
];

impl Family {
    // Strike the same physical shell for related synthetic materials.
    fn shell(self) -> usize {
        match self {
            Self::Prism => Self::Glass as usize,
            Self::Flux | Self::Arc => Self::Strike as usize,
            Self::Tide => Self::Pad as usize,
            v => v as usize,
        }
    }
}

/// Four resonances on each side of the gesture, stored as
/// [cents above the played pitch, prominence in percent, decay in ms].
/// [0, 0, 0] leaves the corresponding synthetic mode in place.
pub type Ringing = [[[u16; 3]; 4]; 2];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "RiftPatch")]
pub struct Patch {
    pub family: Family,
    /// Optional material at the end of the gesture. None follows the attack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrival: Option<Family>,
    /// Five points from onset to hold. Each pair is [brightness, air], 0–100.
    pub path: [[f32; 2]; 5],
    /// Emphasis and sharpness of the initial excitation, 0–100.
    pub punch: f32,
    /// Time to travel the path, also affects sustain and release, 0–100.
    pub bloom: f32,
    /// From still through breathing to tempo-linked accents, 0–100.
    pub motion: f32,
    /// From dry and close to a wide, diffuse reflection, 0–100.
    pub space: f32,
    /// Repeated attacks build a transient harmonic emphasis that rests after a pause.
    #[serde(default)]
    pub charge: bool,
    /// Colour and short energy envelopes, one profile per material.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub imprint: Option<[[i8; 32]; 2]>,
    /// A few stable resonances measured during WAV analysis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ringing: Option<Ringing>,
}

impl Scene {
    pub(crate) fn terms(&self) -> String {
        use std::{collections::BTreeMap, sync::LazyLock};
        static WORDS: LazyLock<BTreeMap<&str, &str>> = LazyLock::new(|| {
            serde_json::from_str(include_str!("rift/vocab.json")).expect("Rift vocabulary")
        });
        let terms = format!(
            "{:?} {:?} {}",
            self.patch.family,
            self.patch.end(),
            self.tags
        )
        .to_lowercase();
        let terms = if self.patch.charge {
            terms + " charge"
        } else {
            terms
        };
        let mut words = terms.clone();
        for term in terms.split_whitespace() {
            if let Some(extra) = WORDS.get(term) {
                words.push(' ');
                words.push_str(extra);
            }
        }
        words.replace('ё', "е")
    }
}

/// Keep preset search consistent across both languages and both editors.
pub(crate) fn library() -> serde_json::Value {
    serde_json::Value::Array(
        catalog()
            .iter()
            .map(|v| {
                let mut item = serde_json::json!(v);
                item["terms"] = serde_json::Value::String(v.terms());
                item
            })
            .collect(),
    )
}

impl Default for Patch {
    fn default() -> Self {
        bank::first()
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Warmer,
    Brighter,
    Closer,
    Wider,
    Tighter,
    Longer,
    Still,
    Pulse,
    Reverse,
}

impl Patch {
    pub fn check(&self) -> Result<()> {
        if let Some(ringing) = &self.ringing
            && (self.imprint.is_none()
                || ringing
                    .iter()
                    .flatten()
                    .any(|mode| !matches!(mode, [0, 0, 0] | [570..=6600, 1..=100, 14..=2200])))
        {
            return Err("Lada Rift · WAV".into());
        }
        if self
            .path
            .iter()
            .flatten()
            .copied()
            .chain([self.punch, self.bloom, self.motion, self.space])
            .all(|v| (0.0..=100.0).contains(&v))
        {
            Ok(())
        } else {
            Err("Lada Rift · значения от 0 до 100".into())
        }
    }

    /// Interpolate between landmarks without overshooting either coordinate.
    pub fn at(&self, t: f32) -> [f32; 2] {
        let q = t.clamp(0., 1.) * 4.;
        if q >= 4. {
            return self.path[4];
        }
        let i = (q as usize).min(3);
        let x = q - i as f32;
        // Monotone cubic Hermite with a zero tangent at a turn. The
        // editor draws the same curve. A drag cannot overshoot either axis.
        let slope = |a: f32, b: f32| {
            if a * b <= 0. {
                0.
            } else {
                2. * a * b / (a + b)
            }
        };
        std::array::from_fn(|j| {
            let at = |k: usize| self.path[k][j];
            let d = at(i + 1) - at(i);
            let u = if i == 0 {
                d
            } else {
                slope(at(i) - at(i - 1), d)
            };
            let v = if i == 3 {
                d
            } else {
                slope(d, at(i + 2) - at(i + 1))
            };
            at(i) + x * (u + x * ((3. * d - 2. * u - v) + x * (u + v - 2. * d)))
        })
    }

    pub fn seconds(&self) -> f32 {
        // Most of the travel is in the musically useful 70 ms to 1 s range.
        0.065 * (self.bloom * 0.055).exp2()
    }

    pub fn end(&self) -> Family {
        self.arrival.unwrap_or(self.family)
    }

    pub fn release(&self) -> f32 {
        let b = self.bloom * 0.01;
        let f = [
            1.50, 2.15, 1.30, 0.90, 2.45, 3.10, 0.48, 0.88, 2.85, 1.12, 1.86, 3.35,
        ][self.end() as usize];
        0.070 + f * (0.08 + b * b)
    }

    /// Deterministic alternatives preserve pitch. A full reversal swaps the materials too.
    pub fn towards(mut self, d: Direction, amount: f32) -> Result<Self> {
        use Direction::*;
        if !(0.0..=100.0).contains(&amount) {
            return Err("Lada Rift · значения от 0 до 100".into());
        }
        let m = |v: &mut f32, target: f32| {
            *v = if amount == 100. {
                target
            } else {
                *v + (target - *v) * (amount * 0.01)
            }
        };
        let original = self.path;
        for (i, [x, y]) in self.path.iter_mut().enumerate() {
            match d {
                Warmer => m(x, 0.),
                Brighter => m(x, 100.),
                Closer => m(y, 8.),
                Wider => m(y, 90.),
                Reverse => {
                    m(x, original[4 - i][0]);
                    m(y, original[4 - i][1]);
                }
                _ => {}
            }
        }
        match d {
            Closer => m(&mut self.space, 0.),
            Wider => m(&mut self.space, 95.),
            Tighter => {
                m(&mut self.punch, 100.);
                m(&mut self.bloom, 0.);
                m(&mut self.space, 5.);
            }
            Longer => {
                m(&mut self.punch, 10.);
                m(&mut self.bloom, 100.);
            }
            Reverse if amount == 100. => {
                if let Some(end) = &mut self.arrival {
                    std::mem::swap(&mut self.family, end);
                }
                if let Some(ends) = &mut self.imprint {
                    ends.reverse();
                }
                if let Some(ends) = &mut self.ringing {
                    ends.reverse();
                }
            }
            Still => m(&mut self.motion, 0.),
            Pulse => m(&mut self.motion, 100.),
            _ => {}
        }
        self.check()?;
        Ok(self)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub track: u32,
    pub preset: Option<u16>,
    pub name: Option<String>,
    pub patch: Option<Patch>,
}

impl Change {
    pub fn apply(self, p: &mut Project) -> Result<()> {
        let t = p.track_mut(self.track)?;
        let (patch, title) = match (self.preset, self.patch) {
            (Some(id), None) => {
                let item = preset(id)?;
                (item.patch, item.name)
            }
            (None, Some(settings)) => (settings, "Lada Rift"),
            _ => return Err("Выберите сцену или укажите настройки Lada Rift".into()),
        };
        patch.check()?;
        t.clear_wav();
        t.tone = Tone::default();
        t.patch_name = Some(self.name.unwrap_or_else(|| title.to_owned()));
        t.rift = Some(patch);
        Ok(())
    }
}

pub(crate) fn variation(a: &serde_json::Value) -> Result<serde_json::Value> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Request {
        patch: Patch,
        direction: Direction,
        amount: f32,
    }
    let req: Request = serde_json::from_value(a.clone()).map_err(|e| e.to_string())?;
    req.patch.check()?;
    Ok(serde_json::json!(
        req.patch.towards(req.direction, req.amount)?
    ))
}

pub(crate) fn fit_reply(profile: &Profile, a: &serde_json::Value) -> Result<serde_json::Value> {
    if a["shortlist"] == true {
        return Ok(serde_json::json!({"profile":profile,"choices":profile.choices()?}));
    }
    let patch: Patch = serde_json::from_value(a["patch"].clone()).map_err(|e| e.to_string())?;
    let result = profile.fit(patch, 100.)?;
    Ok(serde_json::json!({"patch":result,"profile":profile}))
}

pub fn preview_step(p: &Project, name: Option<&str>, patch: &Patch) -> i32 {
    let key = catalog()
        .into_iter()
        .find(|scene| Some(scene.name) == name || &scene.patch == patch)
        .map_or(
            if matches!(patch.family, Family::Bass | Family::Flux | Family::Arc) {
                36
            } else {
                60
            },
            |s| s.key,
        );
    p.grid()
        .nearest((f64::from(key) - 69.) * 100.)
        .clamp(-5 * p.edo, 4 * p.edo)
}
