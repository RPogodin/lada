//! One preview score for the standalone renderer and the VST3 output.
//! Tuning changes in the picker are audible before the user commits them.
use super::*;

mod take;
pub(super) use take::try_phrase;

pub(super) const TOKEN: u32 = 9802;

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
        if let Some(unit) = parse::<Option<u32>>(&a["next_unit"])? {
            sets["next"] = json!(s.next(p, unit)?);
        } else {
            s.compare_at(p, tonic, &phrase_clock(p, host_bpm)?)?
                .attach(&mut sets);
        }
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
    let mut selection: crate::five::Selection = parse(&a["selection"])?;
    let id = a["choice"].as_str().ok_or("Проверьте лад и тонику")?;
    let tonic = parse(&a["tonic"])?;
    let mix = a["mix"] != false;
    if mix && !p.audible(p.track(selection.track)?) {
        return Err("Дорожка не звучит в миксе. Включите её или выберите соло".into());
    }
    let after: Option<u32> = parse(&a["after"])?;
    let next_unit: Option<u32> = parse(&a["next_unit"])?;
    let other = if let Some(unit) = next_unit {
        if after.is_some() || a["alternate"] == true {
            return Err("Проверьте выделение".into());
        }
        let next = selection.next(p, unit)?;
        let option = next
            .choices
            .into_iter()
            .find(|c| c.id == id)
            .ok_or("Этот вариант недоступен для выбранных нот")?;
        selection.ids = next.context;
        selection.ids.push(p.next_note);
        if let Some(id) = next.arrival {
            selection.ids.push(id);
        }
        crate::edit::edited(p, parse(&json!(option.edits))?)?
    } else if let Some(at) = after {
        let answer = crate::five::Repeat {
            track: selection.track,
            ids: selection.ids.clone(),
            at,
            choice: id.to_owned(),
            tonic: Some(tonic),
            bass_track: selection.bass_track,
            focus_id: selection.focus_id,
            host_bpm,
        };
        let candidate = crate::edit::edited(p, vec![crate::edit::Edit::Repeat(answer)])?;
        selection.ids.extend(p.next_note..candidate.next_note);
        candidate
    } else if id == "original" {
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
    plan.passage.alternate =
        after.is_none() && plan.passage.repeat && id != "original" && a["alternate"] == true;
    if let Some(at) = after
        && plan.passage.repeat
    {
        // Preserve the grid gap between phrases at the loop boundary too.
        let period = at - plan.passage.from;
        plan.passage.to = plan.passage.to.max((at + period).min(other.length()));
    } else if mix {
        // Keep one beat of the actual accompaniment on either side.
        plan.passage.from = plan.passage.from.saturating_sub(PPQ);
        plan.passage.to = (plan.passage.to + PPQ).min(other.length());
    }
    Ok((other, plan))
}

pub(super) fn preview(src: &Project, a: &Value) -> Result<(Project, u32)> {
    let mut p = Project::blank();
    p.edo = parse::<Option<i32>>(&a["edo"])?.unwrap_or(src.edo);
    p.temperament = if a["edo"].is_null() {
        src.temperament
    } else {
        parse(&a["temperament"])?
    };
    p.reference_hz = src.reference_hz;
    p.scale = parse(&a["scale"])?;
    p.tonic = parse(&a["tonic"])?;
    p.validate()?;
    let one_step = a["one_step"] == true;
    let mut steps = if one_step {
        if !p.scale.is_empty() || p.tonic != 0 || !a["scl"].is_null() {
            return Err("Проверьте лад и тонику".into());
        }
        vec![0, 1, 0]
    } else if p.scale.is_empty() {
        (0..=p.edo).collect()
    } else {
        let mut steps = p.scale.clone();
        steps.push(p.edo);
        steps
    };
    let base = crate::five::root_step(p.tonic, p.edo);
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
    // Let the ear compare a small step against the same A4 on both sides.
    let unit = match (one_step, steps.len()) {
        (true, _) => 864,
        (_, 33..) => 180,
        _ => 410,
    };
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

#[test]
fn one_step_uses_the_selected_grid_without_changing_the_reference() {
    use crate::temperament::Temperament::*;
    let mut source = Project::blank();
    source.reference_hz = 432.;
    source.temperament = Some(Just);
    source.edo = Just.rows();
    source.tonic = 3;
    source.scale = vec![0, 3];
    source.validate().unwrap();
    let options = (2..=600).map(|n| (n, None)).chain(
        [Just, Pythagorean, Meantone, Slendro, Pelog]
            .into_iter()
            .map(|t| (t.rows(), Some(t))),
    );
    for (edo, temperament) in options {
        let grid = crate::temperament::Grid::new(edo, temperament).unwrap();
        let args = json!({"track":1,"edo":edo,"temperament":temperament, "scale":[],
                          "tonic":0,"one_step":true});
        let (p, len) = preview(&source, &args).unwrap();
        assert_eq!(p.grid(), grid);
        assert_eq!(p.reference_hz, 432.);
        assert!(!p.loop_on);
        assert_eq!(len, 2592);
        let notes = &p.tracks[0].notes;
        assert_eq!(notes.len(), 3);
        for (i, n) in notes.iter().enumerate() {
            assert_eq!(n.start, 864 * i as u32);
            assert_eq!(n.duration, 777);
            let cents = 1200. * (p.frequency(n) / 432.).log2();
            assert!((cents - if i == 1 { grid.cents(1) } else { 0. }).abs() < 1e-8);
        }
    }
}
