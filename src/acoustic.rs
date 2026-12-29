//! Fixed multisample library. Instrument IDs, zones and lengths come from the
//! compiled catalog. A project can select an ID, never a path or byte offset.
//! Only the zones needed by the render are loaded, outside the audio thread.
use crate::{
    Result,
    bank::RATE,
    music::{Sample, Tone},
    synth::Audio,
    wav,
};
use serde::Deserialize;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
    sync::OnceLock,
};

pub const COUNT: usize = 24;
#[derive(Deserialize)]
pub struct Zone {
    pub sample: Sample,
    pub offset: u64,
    pub quality: f64,
}
#[derive(Deserialize)]
pub struct Instrument {
    pub id: u16,
    pub gm: u8,
    pub name: String,
    pub tags: String,
    pub zones: Vec<Zone>,
}

pub fn catalog() -> &'static [Instrument] {
    static DATA: OnceLock<Vec<Instrument>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/acoustic/catalog.json"))
            .expect("bundled instrument metadata")
    })
}
pub fn program(id: u16) -> Option<&'static Instrument> {
    let index = (id as usize).checked_sub(crate::bank::SYNTH_COUNT + 1)?;
    catalog().get(index).filter(|p| p.id == id)
}

#[cfg(feature = "plugin")]
pub(crate) static PLUGIN_ASSETS: OnceLock<PathBuf> = OnceLock::new();
fn path() -> PathBuf {
    #[cfg(feature = "plugin")]
    if let Some(path) = PLUGIN_ASSETS.get() {
        return path.clone();
    }
    if let Ok(file) = std::env::current_exe()
        && let Some(dir) = file.parent()
        && dir.ends_with("Contents/MacOS")
    {
        return dir
            .parent()
            .unwrap()
            .join("Resources/assets/acoustic/bank.pcm");
    }
    if let Some(root) = std::env::var_os("LADA_ACOUSTIC") {
        return PathBuf::from(root).join("bank.pcm");
    }
    // Cargo places executables in target/<profile> or target/<triple>/<profile>.
    // Find the checkout at runtime so binaries never embed the builder's path.
    let asset = "assets/acoustic/bank.pcm";
    if let Ok(exe) = std::env::current_exe()
        && let Some(target) = exe.ancestors().take(6).find(|p| p.ends_with("target"))
        && let Some(root) = target.parent()
        && root.join("Cargo.toml").is_file()
    {
        return root.join(asset);
    }
    PathBuf::from(asset)
}

#[derive(Clone, Copy)]
pub(crate) struct Envelope {
    pub attack: f32,
    pub release: f32,
    pub tilt: f32,
}

impl Instrument {
    pub fn audio(&self, sample: &Sample) -> Result<Audio> {
        let zone = self
            .zones
            .iter()
            .find(|zone| &zone.sample == sample)
            .ok_or("Неизвестный регистр инструмента")?;
        let location = path();
        let mut f = File::open(&location).map_err(|e|format!(
            "Не удалось открыть библиотеку акустики {} ({e}). Восстановите Lada.app или укажите LADA_ACOUSTIC",
            location.display()))?;
        let mut data = vec![0; zone.sample.frames as usize * 2];
        f.seek(SeekFrom::Start(zone.offset))
            .and_then(|_| f.read_exact(&mut data))
            .map_err(|_| format!("Ошибка чтения акустического инструмента «{}»", self.name))?;
        Ok(wav::decode_pcm(&data).into())
    }
    pub fn extent(&self) -> [f64; 2] {
        [
            self.zones[0].sample.root_hz,
            self.zones.last().unwrap().sample.root_hz,
        ]
    }
    pub(crate) fn envelope(&self, tone: Tone) -> Envelope {
        let (attack, release) = match self.gm {
            0 | 3 => (0.004, 0.27),
            45 | 46 => (0.003, 0.52),
            19 => (0.009, 0.11),
            40..=43 | 48 => (0.017, 0.24),
            _ => (0.011, 0.17),
        };
        Envelope {
            attack: attack * tone.attack as f32 * 0.01,
            release: release * tone.release as f32 * 0.01,
            tilt: tone.brightness as f32 * 0.009,
        }
    }
    pub fn describe(&self, tone: Tone) -> serde_json::Value {
        let env = self.envelope(tone);
        let registers: Vec<_> = self
            .zones
            .iter()
            .map(|z| {
                serde_json::json!({
                    "root_hz":z.sample.root_hz, "duration_ms":z.sample.frames * 1000 / RATE,
                    "looped":z.sample.looped,
                })
            })
            .collect();
        serde_json::json!({
            "engine":"Акустика", "library":"VSCO 2 Community Edition", "license":"CC0-1.0",
            "registers":registers, "attack_ms":env.attack * 1000., "release_ms":env.release * 1000.,
            "brightness":tone.brightness,
            "note":"Natural intonation and vibrato. The closest recorded register in log frequency is chosen at onset. Use tone.brightness, attack, release or pure. Width and vibrato settings are for synthesis only."
        })
    }
}
