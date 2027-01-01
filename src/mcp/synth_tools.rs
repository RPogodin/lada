//! Shared draft guards, keyboard audition and commits for instrument sessions.
use super::*;
use crate::device::Kind;
pub(super) const SHARED: [&str; 6] = [
    "score",
    "studio",
    "collaboration",
    "propose",
    "preview",
    "levels",
];
pub(super) fn check(name: &str, a: &Value) -> Result<()> {
    // Restrict both the advertised schemas and raw calls. In particular a
    // proposal must use a draft from this process, never inline score edits.
    if name == "preview" && a.get("edits").is_some() {
        return Err("Instrument preview accepts a draft_id only.".into());
    }
    if name == "propose"
        && let Some(takes) = a["takes"].as_array()
    {
        for take in takes {
            if !take["draft_id"].is_string()
                || take.get("edits").is_some()
                || take.get("wav").is_some()
            {
                return Err("Each sound take needs a draft_id, name and description only.".into());
            }
        }
    }
    Ok(())
}

params!(Save{revision:u64,track:u32,draft_id:String,name:String,tags:Option<String>});
params!(Audition{
    revision:u64,track:u32,draft_id:Option<String>,compare_to:Option<String>,steps:Option<Vec<i32>>,
    chord:Option<bool>,velocity:Option<u8>,duration:Option<u32>,pattern:Option<crate::device::pattern::Pattern>
});
params!(Apply {
    revision: u64,
    draft_id: String
});

pub(super) fn shared_tools() -> Vec<Value> {
    let mut list = super::tools();
    list.retain(|t| SHARED.contains(&t["name"].as_str().unwrap_or_default()));
    for t in &mut list {
        match t["name"].as_str() {
            Some("preview") => {
                let schema = &mut t["inputSchema"];
                schema["properties"]
                    .as_object_mut()
                    .unwrap()
                    .remove("edits");
                schema.as_object_mut().unwrap().remove("$defs");
                t["description"] = json!(
                    "Hear the existing phrase in context, by track or in the mix. draft_id optional, compare_to='score' or a draft ID for A/B. 12 s single or 6 s per side."
                );
            }
            Some("propose") => {
                let schema = &mut t["inputSchema"];
                let mut variation = schema["$defs"]["Variation"].take();
                variation["properties"]
                    .as_object_mut()
                    .unwrap()
                    .retain(|k, _| matches!(k.as_str(), "name" | "description" | "draft_id"));
                variation["properties"]["draft_id"] = json!({"type":"string"});
                variation["required"] = json!(["name", "description", "draft_id"]);
                schema["$defs"] = json!({"Variation":variation});
                t["description"] = json!(
                    "Read collaboration first. Submit 1–4 instrument draft IDs with names and descriptions for the musician to audition."
                );
            }
            _ => {}
        }
    }
    list
}
pub(super) fn finish(list: &mut Vec<Value>, kind: Kind, direct: bool) {
    let mut add = |name: &str, description: &str, input: Value, read: bool| {
        list.push(json!({"name":name,"description":description,"inputSchema":input,"annotations":{"readOnlyHint":read,"destructiveHint":!read,"openWorldHint":false}}));
    };
    let wave = kind == Kind::Wave;
    let mut audition = schema::<Audition>("wave_audition");
    let props = &mut audition["properties"];
    props["compare_to"]["description"] = json!(
        "Optional sound draft ID or 'score' for side A. Side B uses draft_id or the current instrument track. Max 6 seconds each."
    );
    props["pattern"]["description"] = json!(
        "Play a riff, two chords or an accelerating burst on this grid. Optional steps=[root]. Omit duration, velocity and chord."
    );
    props["steps"]["minItems"] = json!(1);
    props["steps"]["maxItems"] = json!(8);
    props["duration"]["minimum"] = json!(60);
    props["duration"]["maximum"] = json!(3840);
    props["velocity"]["minimum"] = json!(1);
    props["velocity"]["maximum"] = json!(127);
    add(
        if wave {
            "wave_audition"
        } else {
            "rift_audition"
        },
        if wave {
            "Play 1–8 project steps as a sequence or chord without adding notes. Defaults to step 0, velocity 106 and 960 ticks per note. Up to 8 s plus release. Mono WAV, stereo levels, hz, b_hz and interval_cents. Compare grid_steps and grid_delta_cents against target_cents per key."
        } else {
            "Hear a single Rift note or up to eight project steps in a sequence or chord. The default step matches the scene register. Returns a mono WAV, stereo measurements, pitch, path and envelope times. Compare drafts or use compare_to=score. Up to 8 s plus release."
        },
        audition,
        true,
    );
    if direct {
        add(
            if wave { "wave_save" } else { "rift_save" },
            "Save an approved draft track as a new named sound in My Instruments. The score revision stays unchanged. Ask for explicit approval first.",
            schema::<Save>("wave_save"),
            false,
        );
        add(
            if wave { "wave_apply" } else { "rift_apply" },
            "Commit the exact instrument draft exactly once at its original revision. Require explicit user approval.",
            schema::<Apply>("wave_apply"),
            false,
        );
    }
}

pub(super) fn project(w: &Workspace, revision: u64, draft: Option<&str>) -> Result<Project> {
    let d = w.read()?;
    d.check(revision)?;
    match draft {
        Some(id) => Ok((*w.drafts.get(revision, id)?).clone()),
        None => Ok(d.project),
    }
}
pub(super) fn save(w: &Workspace, a: Value, kind: Kind) -> Result<Value> {
    let s: Save = args(a)?;
    let p = project(w, s.revision, Some(&s.draft_id))?;
    let t = p.track(s.track)?;
    let name = s.name.trim();
    let item = match kind {
        Kind::Wave => crate::presets::Preset::from_wave(
            name,
            t.wave.clone().ok_or("Select a Wave track in the draft.")?,
        ),
        Kind::Rift => crate::presets::Preset::from_rift(
            name,
            t.rift.ok_or("Select a Rift track in the draft.")?,
        ),
    };
    let id = crate::presets::store(
        w,
        s.revision,
        item,
        name,
        s.tags.as_deref().unwrap_or_default(),
        None,
    )?;
    Ok(json!({"saved_id":id,"name":name,"track":s.track,"revision":s.revision,"committed":false}))
}

pub(super) fn apply(w: &Workspace, a: Value, kind: Kind) -> Result<Value> {
    let change: Apply = args(a)?;
    let d = w.update(change.revision, "MCP", kind.title(), false, |p| {
        let target = w.drafts.get(change.revision, &change.draft_id)?;
        // A sound-only change must reproduce the whole candidate. A mixed
        // draft must never smuggle in notation, effects or a third-party host.
        let mut next = p.clone();
        for t in &target.tracks {
            if p.track(t.id)? == t {
                continue;
            }
            let sound = crate::device::Program::from_track(t)?;
            if sound.check()? != kind {
                return Err("Wrong instrument in sound draft.".into());
            }
            sound.apply(next.track_mut(t.id)?)?;
        }
        if &next != target.as_ref() {
            return Err(format!(
                "This draft contains changes outside {}.",
                kind.title()
            ));
        }
        Ok(next)
    })?;
    Ok(json!({"committed":true,"revision":d.revision}))
}

fn audition_score(
    w: &Workspace,
    play: &Audition,
    draft: Option<&str>,
    kind: Kind,
    reference: bool,
) -> Result<(Project, Value, u32)> {
    let mut p = project(w, play.revision, draft)?;
    let track = p.track(play.track)?;
    if !reference
        && match kind {
            Kind::Wave => track.wave.is_none(),
            Kind::Rift => track.rift.is_none(),
        }
    {
        return Err(format!(
            "Choose a {} sound before auditioning this track.",
            kind.title()
        ));
    }
    let steps = play.steps.as_deref().unwrap_or(&[0]);
    let velocity = play.velocity.unwrap_or(106);
    let duration = play.duration.unwrap_or(PPQ);
    let chord = play.chord.unwrap_or(false);
    if !(1..=8).contains(&steps.len())
        || steps.iter().any(|k| !(-5 * p.edo..=4 * p.edo).contains(k))
        || !(1..=127).contains(&velocity)
        || !(60..=4 * PPQ).contains(&duration)
    {
        return Err(
            "Use 1–8 project steps in -5..+4 octaves, velocity 1..127 and duration 60..3840 ticks."
                .into(),
        );
    }
    let example = play
        .pattern
        .map(|song| song.score(p.grid(), steps[0], p.bpm));
    let demo_steps: Vec<_> = example.iter().flatten().map(|n| n.step).collect();
    let steps = if example.is_some() {
        &demo_steps[..]
    } else {
        steps
    };
    let end = if let Some(notes) = &example {
        notes.iter().map(Note::end).max().unwrap_or(PPQ)
    } else if chord {
        duration
    } else {
        duration * steps.len() as u32
    };
    let hz: Vec<_> = steps.iter().map(|&s| p.step_hz(s, 0.)).collect();
    let pitches = if let Some(patch) = &track.wave {
        let intervals: Vec<_> = steps
            .iter()
            .map(|&s| patch.interval_cents(p.grid(), s))
            .collect();
        let b_hz: Vec<_> = hz
            .iter()
            .zip(&intervals)
            .map(|(f, cents)| f * (cents / 1200.).exp2())
            .collect();
        let (grid_steps, grid_delta): (Vec<_>, Vec<_>) = steps
            .iter()
            .map(|&s| {
                let (count, cents) = patch.grid_interval(p.grid(), s);
                (count, cents - f64::from(patch.tune))
            })
            .unzip();
        json!({
            "name":p.track(play.track)?.patch_name, "bpm":p.bpm, "hz":hz,
            "b_hz":b_hz, "interval_cents":intervals, "snap_b":patch.snap_b,
            "target_cents":patch.tune, "grid_steps":grid_steps, "grid_delta_cents":grid_delta
        })
    } else if let Some(patch) = &track.rift {
        json!({"name":track.patch_name,"bpm":p.bpm,"hz":hz,"family":patch.family,"arrival":patch.arrival,"path":patch.path,
               "travel_ms":(patch.seconds()*1000.).round(),"release_ms":(patch.release()*1000.).round()})
    } else {
        json!({"name":track.name,"bpm":p.bpm,"hz":hz})
    };
    p.tempo.clear();
    p.bars = 32;
    p.loop_on = false;
    p.loop_start = 0;
    p.loop_end = p.length();
    p.markers.clear();
    if play.compare_to.is_some() && p.seconds_between(0, end) > 6.00001 {
        return Err("Shorten the comparison to at most six seconds per side.".into());
    }
    if p.seconds_between(0, end) > 8.00001 {
        return Err("Shorten the audition to at most eight seconds.".into());
    }
    p.tracks.retain(|t| t.id == play.track);
    let t = p.track_mut(play.track)?;
    t.automation = Default::default();
    t.notes = example.unwrap_or_else(|| {
        steps
            .iter()
            .enumerate()
            .map(|(i, &step)| Note {
                id: i as u32 + 1,
                step,
                start: if chord { 0 } else { i as u32 * duration },
                duration,
                velocity,
                fine: 0.,
                bend: vec![],
                modulation: Default::default(),
            })
            .collect()
    });
    p.next_note = steps.len() as u32 + 1;
    p.sort();
    p.validate()?;
    Ok((p, pitches, end))
}

pub(super) fn audition(
    w: &Workspace,
    a: Value,
    kind: Kind,
    progress: &mut dyn FnMut(f32) -> Result<()>,
) -> Result<Value> {
    let mut play: Audition = args(a)?;
    if play.pattern.is_some()
        && (play.steps.as_ref().is_some_and(|s| s.len() != 1)
            || play.velocity.is_some()
            || play.duration.is_some()
            || play.chord.is_some())
    {
        return Err(
            "A pattern takes one optional root step. Omit duration, velocity and chord.".into(),
        );
    }
    if kind == Kind::Rift && play.steps.is_none() {
        let score = project(w, play.revision, play.draft_id.as_deref())?;
        let t = score.track(play.track)?;
        let patch = t
            .rift
            .ok_or("Choose a Rift sound before auditioning this track.")?;
        let step = crate::rift::preview_step(&score, t.patch_name.as_deref(), &patch);
        play.steps = Some(vec![step]);
    }
    let (p, right, end) = audition_score(w, &play, play.draft_id.as_deref(), kind, false)?;
    let mut info = json!({
        "revision":play.revision, "track":play.track, "draft_id":play.draft_id,
        "steps":play.steps.as_deref().unwrap_or(&[0]), "chord":play.chord.unwrap_or(false),
        "velocity":play.velocity.unwrap_or(106), "duration":play.duration.unwrap_or(PPQ),
        "committed":false
    });
    if let Some(pattern) = play.pattern {
        let notes = &p.track(play.track)?.notes;
        info = json!({"revision":play.revision,"track":play.track,"draft_id":play.draft_id,"pattern":pattern,
            "steps":notes.iter().map(|n|n.step).collect::<Vec<_>>(),
            "notes": notes.iter().map(|n|[i64::from(n.start),i64::from(n.duration),i64::from(n.step),i64::from(n.velocity)]).collect::<Vec<_>>(),
            "committed":false});
    }
    let region = Region {
        from: 0,
        to: Some(end),
        track: Some(play.track),
        looping: false,
    };
    if let Some(id) = play.compare_to.as_deref() {
        let (reference, left, _) = audition_score(
            w,
            &play,
            (id != "score").then_some(id),
            kind,
            id == "score" && kind == Kind::Rift,
        )?;
        info["compare_to"] = json!(id);
        info["comparison"] = json!({"a":left, "b":right});
        return super::comparison::pair(w, [&reference, &p], play.revision, region, info, progress);
    }
    info.as_object_mut()
        .unwrap()
        .extend(right.as_object().unwrap().clone());
    let mut render = Render::new(&p, region, &mut Cache::default(), &|s| w.audio(s))?;
    let mut audio = vec![];
    let mut meter = crate::meter::Meter::default();
    render.write_measured(&mut audio, true, progress, Some(&mut meter))?;
    w.read()?.check(play.revision)?;
    info["levels"] = json!(meter.finish(0));
    let mut r = result(info);
    r["content"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"audio","mimeType":"audio/wav","data":STANDARD.encode(audio)}));
    Ok(r)
}
