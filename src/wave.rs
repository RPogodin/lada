//! Lada Wave. A pair of independently tuned, band-limited oscillators,
//! a centered sub, two envelopes, movement and a per-voice stereo filter.
//! Build tables once per patch, outside the audio thread.
mod import;
pub use import::Table;
mod intervals;
mod library;
pub use intervals::intervals;
mod space;
mod tables;
mod voice;
use crate::{
    Result,
    music::{Project, Tone},
};
pub use library::{COUNT, catalog, preset};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
pub(crate) use space::Space;
pub(crate) use voice::{Instrument, Sweep, Voice};

pub const SHAPES: [&str; 16] = [
    "Sine", "Triangle", "Saw", "Square", "Pulse", "Reed", "String", "Glass", "Organ", "Copper",
    "Vowel", "Chime", "Hollow", "Fold", "Bite", "Draw",
];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Patch {
    pub a: u8,
    pub b: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    pub table_a: Option<Table>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    pub table_b: Option<Table>,
    // 0..15 is a shape. 16 scans the imported table or the next factory shape.
    pub to_a: u8,
    pub to_b: u8,
    pub mix: f32,
    pub tune: f32,
    /// Snap B to the nearest project interval per key.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub snap_b: bool,
    pub morph_a: f32,
    pub morph_b: f32,
    pub unison: u8,
    pub detune: f32,
    pub spread: f32,
    pub phase: f32,
    pub sub: f32,
    pub noise: f32,
    pub fm: f32,
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub filter: u8,
    pub cutoff: f32,
    pub res: f32,
    pub key: f32,
    pub sweep: f32,
    pub rise: f32,
    pub fall: f32,
    pub vel: f32,
    pub lfo: u8,
    pub cycle: [f32; 16],
    pub tremolo: f32,
    pub auto_pan: f32,
    pub punch: f32,
    pub punch_ms: f32,
    pub speed: f32,
    pub sync: u8,
    pub movement: f32,
    pub scan: f32,
    pub vibrato: f32,
    pub drift: f32,
    pub drive: f32,
    pub output: f32,
    pub chorus: f32,
    pub room: f32,
    pub delay: f32,
    pub division: u8,
    pub feedback: f32,
    pub tail: f32,
    pub damping: f32,
    pub draw: [f32; 16],
}
impl Default for Patch {
    fn default() -> Self {
        Self {
            table_a: None,
            table_b: None,
            a: 6,
            b: 7,
            to_a: 16,
            to_b: 16,
            mix: 27.,
            tune: 1202.,
            snap_b: false,
            morph_a: 8.,
            morph_b: 20.,
            unison: 3,
            detune: 6.,
            spread: 72.,
            phase: 34.,
            sub: 6.,
            noise: 1.6,
            fm: 6.,
            attack: 7.,
            decay: 1250.,
            sustain: 38.,
            release: 880.,
            filter: 0,
            cutoff: 1920.,
            res: 17.,
            key: 48.,
            sweep: 2.1,
            rise: 3.,
            fall: 520.,
            vel: 1.2,
            lfo: 0,
            cycle: [
                0., 38., 71., 92., 100., 92., 71., 38., 0., -38., -71., -92., -100., -92., -71.,
                -38.,
            ],
            tremolo: 0.,
            auto_pan: 0.,
            punch: 0.,
            punch_ms: 52.,
            speed: 0.38,
            sync: 0,
            movement: 0.46,
            scan: 14.,
            vibrato: 1.1,
            drift: 1.2,
            drive: 11.,
            output: -1.,
            chorus: 0.,
            room: 0.,
            delay: 0.,
            division: 3,
            feedback: 36.,
            tail: 47.,
            damping: 42.,
            draw: [
                100., 20., 37., 5., 12., 0., 8., 0., 4., 0., 2., 0., 1., 0., 0., 0.,
            ],
        }
    }
}
impl Patch {
    /// Nominal interval from oscillator A to B. Use relative rounding in
    /// EDO so a half-step tie is independent of the register of the note.
    pub fn interval_cents(&self, grid: crate::temperament::Grid, step: i32) -> f64 {
        if self.snap_b {
            self.grid_interval(grid, step).1
        } else {
            f64::from(self.tune)
        }
    }

    /// Nearest signed step count and its size in cents, even in fixed mode.
    pub(crate) fn grid_interval(&self, grid: crate::temperament::Grid, step: i32) -> (i32, f64) {
        let start = if grid.temperament.is_none() {
            0
        } else {
            step.rem_euclid(grid.rows)
        };
        let root = grid.cents(start);
        let end = grid.nearest(root + f64::from(self.tune));
        (end - start, grid.cents(end) - root)
    }
    pub fn check(&self) -> Result<()> {
        let ok = (self.a < 16 || (self.a == 16 && self.table_a.is_some()))
            && (self.b < 16 || (self.b == 16 && self.table_b.is_some()))
            && self.to_a <= 16
            && self.to_b <= 16
            && self.division <= 5
            && self.lfo <= 5
            && self.cycle.iter().all(|v| (-100.0..=100.).contains(v))
            && (1..=7).contains(&self.unison)
            && self.filter <= 4
            && self.sync <= 7
            && [
                self.mix,
                self.morph_a,
                self.morph_b,
                self.spread,
                self.phase,
                self.sub,
                self.noise,
                self.fm,
                self.sustain,
                self.res,
                self.key,
                self.scan,
                self.drive,
                self.chorus,
                self.room,
                self.delay,
                self.damping,
                self.tail,
                self.tremolo,
                self.auto_pan,
            ]
            .into_iter()
            .chain(self.draw)
            .all(|x| (0.0..=100.).contains(&x))
            && [
                (self.tune, -2400., 2400.),
                (self.punch, -2400., 2400.),
                (self.punch_ms, 5., 1000.),
                (self.feedback, 0., 78.),
                (self.detune, 0., 50.),
                (self.attack, 0.5, 5000.),
                (self.decay, 5., 8000.),
                (self.release, 5., 3000.),
                (self.cutoff, 30., 20000.),
                (self.sweep, -8., 8.),
                (self.rise, 0., 4000.),
                (self.fall, 5., 8000.),
                (self.vel, 0., 5.),
                (self.speed, 0.01, 30.),
                (self.movement, -5., 5.),
                (self.vibrato, 0., 80.),
                (self.drift, 0., 15.),
                (self.output, -24., 9.),
            ]
            .into_iter()
            .all(|(v, a, b)| (a..=b).contains(&v));
        if ok {
            Ok(())
        } else {
            Err("Проверьте параметры Lada Wave".into())
        }
    }
    pub fn waveforms(&self) -> [Vec<f32>; 2] {
        self.oscillators().map(|osc| osc.preview())
    }
    /// One cycle of every frame at the preview bandwidth. The editor can
    /// scrub between adjacent frames without rebuilding tables on each move.
    pub fn frame_previews(&self) -> [Vec<Vec<f32>>; 2] {
        self.oscillators().map(|osc| osc.frame_previews())
    }
    fn oscillators(&self) -> [tables::Oscillator; 2] {
        let osc =
            |wave, to, amount, table| tables::Oscillator::new(wave, to, amount, &self.draw, table);
        [
            osc(self.a, self.to_a, self.morph_a, self.table_a.as_ref()),
            osc(self.b, self.to_b, self.morph_b, self.table_b.as_ref()),
        ]
    }
}
#[derive(Debug, Deserialize, JsonSchema)]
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
            (None, Some(settings)) => (settings, "Lada Wave".to_owned()),
            _ => return Err("Выберите пресет или укажите настройки Lada Wave".into()),
        };
        patch.check()?;
        t.clear_wav();
        t.tone = Tone::default();
        t.patch_name = Some(self.name.unwrap_or(title));
        t.wave = Some(patch);
        Ok(())
    }
}
