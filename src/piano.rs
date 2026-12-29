//! Per-EDO piano roll preferences. Marks are relative to the project tonic,
//! so one personal layout works on any key without changing the score.
use crate::{
    Result, tuning,
    workspace::{self, Workspace},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Labels {
    Spelling,
    Pitch,
    Ratio,
    Input,
    Degree,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Scale,
    Marks,
    Both,
}
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub step: i32,
    pub name: String,
    pub color: u8,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub folded: bool,
    pub row_height: u8,
    pub labels: Labels,
    pub source: Source,
    pub radius: u8,
    pub marks: Vec<Mark>,
}

#[derive(Debug, Serialize)]
pub struct Piano {
    pub edo: i32,
    pub tonic: i32,
    pub spelling: crate::spelling::Table,
    pub layout: Layout,
    /// Relative to the tonic. The GUI additionally keeps every occupied row
    /// and optionally expands one local neighborhood in one octave.
    pub fold_steps: Vec<i32>,
}

impl Layout {
    pub fn initial(edo: i32) -> Self {
        Self {
            folded: edo >= 48,
            row_height: 22,
            labels: if edo > 12 {
                Labels::Spelling
            } else {
                Labels::Pitch
            },
            source: Source::Both,
            radius: ((edo.clamp(2, 600) + 11) / 24).clamp(1, 8) as u8,
            marks: vec![],
        }
    }
    fn validate(&self, edo: i32) -> Result<()> {
        if !(10..=42).contains(&self.row_height) || !(1..=12).contains(&self.radius) {
            return Err("Высота ряда 10–42 пикселя, соседних ступеней 1–12".into());
        }
        if self.marks.len() > edo as usize
            || self.marks.windows(2).any(|p| p[0].step >= p[1].step)
            || self.marks.iter().any(|m| {
                !(0..edo).contains(&m.step)
                    || m.color > 7
                    || m.name.chars().count() > 8
                    || m.name.chars().any(|c| c.is_control())
            })
        {
            return Err("Для каждой ступени допустима одна отметка с подписью до 8 знаков".into());
        }
        Ok(())
    }
    fn anchors(&self, edo: i32, scale: &[i32]) -> Vec<i32> {
        let mut steps = BTreeSet::from([0]);
        if self.source != Source::Marks {
            if scale.is_empty() {
                steps.extend((0..12).map(|s| tuning::remap(s, 12, edo) % edo));
            } else {
                steps.extend(scale);
            }
        }
        if self.source != Source::Scale {
            steps.extend(self.marks.iter().map(|m| m.step));
        }
        steps.into_iter().collect()
    }
}
pub fn get(
    w: &Workspace,
    edo: i32,
    tonic: i32,
    scale: &[i32],
    save: Option<Layout>,
) -> Result<Piano> {
    tuning::check(edo, 440.)?;
    if !(0..edo).contains(&tonic)
        || scale.iter().any(|s| !(0..edo).contains(s))
        || scale.windows(2).any(|p| p[0] >= p[1])
        || scale.first().is_some_and(|s| *s != 0)
    {
        return Err("Проверьте лад и тонику".into());
    }
    let path = w.child("piano", &edo.to_string(), "json")?;
    let layout = if let Some(layout) = save {
        layout.validate(edo)?;
        workspace::atomic_write(&path, |f| {
            serde_json::to_writer(f, &layout).map_err(|e| e.to_string())
        })?;
        layout
    } else {
        workspace::read_limit(&path, 96 * 1024)
            .ok()
            .and_then(|b| serde_json::from_slice::<Layout>(&b).ok())
            .filter(|l| l.validate(edo).is_ok())
            .unwrap_or_else(|| Layout::initial(edo))
    };
    Ok(Piano {
        edo,
        tonic,
        spelling: crate::spelling::System::new(edo)?.table(),
        fold_steps: layout.anchors(edo, scale),
        layout,
    })
}
