//! One preview score for the standalone renderer and the VST3 output.
//! Tuning changes in the picker are audible before the user commits them.
use super::*;

mod take;
pub(super) use take::try_phrase;

pub(super) const TOKEN: u32 = 9802;

fn root_step(tonic: i32, rows: i32) -> i32 {
    if tonic > rows / 2 {
        tonic - rows
    } else {
        tonic
    }
}

fn phrase_clock(p: &Project, host_bpm: Option<f64>) -> Result<crate::tempo::Clock> {
    match host_bpm {
        Some(bpm) => crate::tempo::Clock::host(bpm),
        None => Ok(p.clock()),
    }
}

pub(super) fn choices(doc: &Document, a: &Value, host_bpm: Option<f64>) -> Result<Value> {
    doc.check(parse(&a["revision"])?)?;
    let p = &doc.project;
    let tonic = parse(&a["tonic"])?;
    let mut sets = json!(crate::five::choices(p.grid(), tonic)?);
    if let Some(s) = parse::<Option<crate::five::Selection>>(&a["selection"])? {
        s.compare_at(p, tonic, &phrase_clock(p, host_bpm)?)?
            .attach(&mut sets);
        if let Some(bpm) = host_bpm {
            sets["host_bpm"] = json!(bpm);
        }
    }
    Ok(sets)
}

/// Recompute the selected version on the revision checked by the caller.
/// The UI returns the choice ID and, in the plug-in, the offered tempo.
pub(super) fn phrase_preview(
    p: &Project,
    a: &Value,
    host_bpm: Option<f64>,
) -> Result<(Project, bridge::AuditionPlan)> {
    let selection: crate::five::Selection = parse(&a["selection"])?;
    let id = a["choice"].as_str().ok_or("Проверьте лад и тонику")?;
    let tonic = parse(&a["tonic"])?;
    let mix = a["mix"] != false;
    if mix && !p.audible(p.track(selection.track)?) {
        return Err("Дорожка не звучит в миксе. Включите её или выберите соло".into());
    }
    let other = if id == "original" {
        p.clone()
    } else {
        let edits = selection
            .compare_at(p, tonic, &phrase_clock(p, host_bpm)?)?
            .edits(id)
            .ok_or("Этот вариант недоступен для выбранных нот")?;
        crate::edit::edited(p, edits)?
    };
    let mut plan = Transport {
        action: Action::Audition,
        track: Some(selection.track),
        ids: Some(selection.ids),
        mix: Some(mix),
        repeat: parse(&a["repeat"])?,
        revision: parse(&a["revision"])?,
        at: None,
    }
    .validate(&other)?
    .ok_or("Проверьте выделение")?;
    plan.passage.alternate = plan.passage.repeat && id != "original" && a["alternate"] == true;
    if mix {
        // Keep one beat of the actual accompaniment on either side.
        plan.passage.from = plan.passage.from.saturating_sub(PPQ);
        plan.passage.to = (plan.passage.to + PPQ).min(p.length());
    }
    Ok((other, plan))
}

pub(super) fn preview(src: &Project, a: &Value) -> Result<(Project, u32)> {
    let mut p = Project::blank();
    p.edo = parse::<Option<i32>>(&a["edo"])?.unwrap_or(src.edo);
    if a["edo"].is_null() {
        p.temperament = src.temperament;
    }
    p.reference_hz = src.reference_hz;
    p.scale = parse(&a["scale"])?;
    p.tonic = parse(&a["tonic"])?;
    p.validate()?;
    let mut steps = if p.scale.is_empty() {
        (0..p.edo).collect()
    } else {
        p.scale.clone()
    };
    steps.push(p.edo);
    let base = root_step(p.tonic, p.edo);
    let original = if let Some(text) = a["scl"].as_str() {
        let mut values = crate::scala::Scale::parse(text.as_bytes())?.cents;
        values.push(1200.);
        let tonic = p.cents(base);
        // Use a dense temporary grid and residual fine cents so
        // an arbitrary octave scale is audible before projection.
        p.edo = 600;
        p.temperament = None;
        p.scale.clear();
        p.tonic = 0;
        steps = (0..values.len() as i32).collect();
        Some((values, tonic))
    } else {
        None
    };
    let unit = if steps.len() > 32 { 180 } else { 410 };
    p.bpm = 120.;
    p.loop_on = false;
    p.echo = 0.;
    p.space = 0.1;
    let len = steps.len() as u32 * unit;
    p.bars = len.div_ceil(PPQ * 4);
    p.loop_end = p.length();
    let mut t = src.track(parse(&a["track"])?)?.clone();
    t.id = 1;
    t.automation = Default::default();
    t.mute = false;
    t.solo = false;
    t.notes.clear();
    for (i, s) in steps.into_iter().enumerate() {
        let (step, fine) = if let Some((cents, tonic)) = &original {
            let pitch = cents[i] + tonic;
            let step = (pitch / 2.).round() as i32;
            (step, pitch - 2. * step as f64)
        } else {
            (base + s, 0.)
        };
        t.notes.push(Note {
            modulation: Default::default(),
            step,
            id: p.fresh_id()?,
            start: i as u32 * unit,
            duration: unit * 9 / 10,
            velocity: 98,
            fine,
            bend: vec![],
        });
    }
    p.tracks[0] = t;

    p.validate()?;
    Ok((p, len))
}
