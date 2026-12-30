//! A four-row performance surface. Map physical keys to signed EDO steps,
//! independent of viewport folding and note names. Rows start at the bottom.
use crate::temperament::Grid;
use crate::{
    Result,
    music::Project,
    tuning,
    workspace::{self, Workspace},
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

mod octave;
pub(crate) use octave::Octave;

pub const ROWS: [&str; 4] = ["ZXCVBNM,./", "ASDFGHJKL;", "QWERTYUIOP", "1234567890"];

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Default, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Auto,
    Steps,
    Scale,
    Piano,
    Fourth,
    Fifth,
    Third,
    Custom,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Default, JsonSchema, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Layout {
    /// auto optimizes coverage. steps and scale fill consecutive rows.
    /// fourth, fifth and third set vertical intervals. custom uses x and y.
    pub mode: Mode,
    /// Signed EDO step on physical key Z relative to A4, default A3.
    /// Scale snaps upward to a scale degree. Piano uses the tonic in this register.
    pub origin: Option<i32>,
    /// Horizontal step interval for custom mode, 1..edo.
    pub x: Option<i32>,
    /// Vertical step interval for custom mode, 1..edo.
    pub y: Option<i32>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Map {
    pub edo: i32,
    pub layout: Layout,
    pub origin: i32,
    pub x: i32,
    pub y: i32,
    pub rows: [&'static str; 4],
    /// In ROWS order. A null is outside the editor's range or a piano gap.
    pub steps: Vec<Option<i32>>,
    /// Piano only. Physical Z and Q start the two rows of white keys.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub midi_keys: Option<Vec<Option<u8>>>,
    pub distinct_pitches: usize,
    pub distinct_classes: usize,
    pub scale_degrees: bool,
    pub interval: Option<&'static str>,
}

fn choose(edo: i32, mode: Mode) -> (i32, i32, Option<&'static str>) {
    let mut best = (f64::NEG_INFINITY, 1, 1, None);
    for (name, ratio, kind) in [
        ("4/3", 4. / 3., Mode::Fourth),
        ("3/2", 1.5, Mode::Fifth),
        ("5/4", 1.25, Mode::Third),
        ("6/5", 1.2, Mode::Auto),
    ] {
        if mode != Mode::Auto && mode != kind {
            continue;
        }
        let y = tuning::nearest(edo, ratio).max(1);
        // Prefer playable root, third, fourth, fifth and octave shapes,
        // coverage inside two octaves and few duplicate physical pitches.
        for x in 1..=(edo + 5) / 6 {
            let steps: BTreeSet<_> = (0..40).map(|i| (i % 10) * x + (i / 10) * y).collect();
            let classes: BTreeSet<_> = steps.iter().map(|&s| s % edo).collect();
            let reach = [
                (2., 21.),
                (1.5, 12.),
                (4. / 3., 8.),
                (1.25, 9.),
                (1.2, 6.),
                (7. / 4., 5.),
                (11. / 8., 4.),
            ]
            .iter()
            .filter(|(r, _)| steps.contains(&tuning::nearest(edo, *r)))
            .map(|&(_, w)| w)
            .sum::<f64>();
            let span = (x * 9 + y * 3) as f64 / edo as f64;
            let score = 2. * classes.len() as f64 + steps.len() as f64 + reach
                - (tuning::cents(edo, x) - 108.).abs() * 0.122
                - (span - 2.2).abs() * 11.
                - (tuning::cents(edo, y) - 1200. * ratio.log2()).abs() * 0.075;
            if score > best.0 {
                best = (score, x, y, Some(name));
            }
        }
    }
    (best.1, best.2, best.3)
}

pub fn map(edo: i32, tonic: i32, scale: &[i32], layout: Layout) -> Result<Map> {
    for_grid(Grid::new(edo, None)?, tonic, scale, layout)
}

pub(crate) fn for_grid(grid: Grid, tonic: i32, scale: &[i32], layout: Layout) -> Result<Map> {
    let edo = grid.rows;
    if !(0..edo).contains(&tonic)
        || (!scale.is_empty()
            && (scale[0] != 0
                || *scale.last().unwrap() >= edo
                || scale.windows(2).any(|p| p[1] <= p[0])))
    {
        return Err("Проверьте лад и тонику".into());
    }
    let from = layout.origin.unwrap_or(-edo);
    if !(-5 * edo..=4 * edo).contains(&from) {
        return Err("Начальная клавиша вне диапазона".into());
    }
    if layout.mode != Mode::Custom && (layout.x.is_some() || layout.y.is_some()) {
        return Err("Свои интервалы доступны в режиме custom".into());
    }
    let (x, y, interval) = match layout.mode {
        Mode::Steps | Mode::Scale => (1, 10, None),
        Mode::Piano => (0, 0, None),
        Mode::Custom => {
            let x = layout.x.unwrap_or(0);
            let y = layout.y.unwrap_or(0);
            if !(1..=edo).contains(&x) || !(1..=edo).contains(&y) {
                return Err(format!("Задайте оба интервала от 1 до {edo}"));
            }
            (x, y, None)
        }
        m => choose(edo, m),
    };
    let scale_degrees = layout.mode == Mode::Scale && !scale.is_empty();
    let pitch = |i: i32| {
        if !scale_degrees {
            return from + i;
        }
        let key = (from - tonic).rem_euclid(edo);
        let index = scale.partition_point(|&s| s < key) + i as usize;
        tonic
            + ((from - tonic).div_euclid(edo) + (index / scale.len()) as i32) * edo
            + scale[index % scale.len()]
    };
    let (steps, midi_keys): (Vec<Option<i32>>, _) = if layout.mode == Mode::Piano {
        let map = Octave::new(grid, tonic, scale);
        let keys = Octave::computer_keys(from.div_euclid(edo));
        let steps = keys
            .iter()
            .map(|k| k.map(|v| map.step(v)).filter(|&s| s <= 4 * edo))
            .collect();
        (steps, Some(keys))
    } else {
        let steps = (0..40)
            .map(|i| {
                let step = pitch(i % 10 * x + i / 10 * y);
                (step <= 4 * edo).then_some(step)
            })
            .collect();
        (steps, None)
    };
    let origin =
        steps[0].ok_or_else(|| "Выше этой клавиши нет доступной ступени лада".to_owned())?;
    let distinct_pitches = steps.iter().flatten().collect::<BTreeSet<_>>().len();
    let distinct_classes = steps
        .iter()
        .flatten()
        .map(|s| s.rem_euclid(edo))
        .collect::<BTreeSet<_>>()
        .len();
    Ok(Map {
        edo,
        layout,
        origin,
        x,
        y,
        rows: ROWS,
        steps,
        midi_keys,
        distinct_pitches,
        distinct_classes,
        scale_degrees,
        interval,
    })
}

pub fn get(w: &Workspace, p: &Project, config: Option<Layout>) -> Result<Map> {
    let path = w.child("keyboards", &p.edo.to_string(), "json")?;
    let result = if let Some(layout) = config {
        let map = for_grid(p.grid(), p.tonic, &p.scale, layout)?;
        workspace::atomic_write(&path, |f| {
            serde_json::to_writer(f, &layout).map_err(|e| e.to_string())
        })?;
        map
    } else {
        let layout = workspace::read_limit(&path, 1024)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Layout>(&bytes).ok())
            .unwrap_or_default();
        for_grid(p.grid(), p.tonic, &p.scale, layout)
            .or_else(|_| for_grid(p.grid(), p.tonic, &p.scale, Layout::default()))?
    };
    Ok(result)
}
