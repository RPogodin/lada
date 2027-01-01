//! Musical context for agent and human collaborators. No model or network required.
use crate::{Result, bank, music::*, tuning, workspace::Document};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

#[derive(Default, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Query {
    /// Session draft from edit(dry_run=true).
    pub draft_id: Option<String>,
    /// Version guard for pages and studio selection.
    pub revision: Option<u64>,
    /// Filter by note IDs. [] matches none.
    pub ids: Option<Vec<u32>>,
    /// score only: compact notes as rows [id,track,start,duration,step,velocity,fine,bend], bend=[[at,cents],...]. Frequencies omitted.
    pub compact: Option<bool>,
    pub contrast_edo: Option<i32>,
    pub track: Option<u32>,
    /// Start tick, including held notes.
    pub from: Option<u32>,
    pub to: Option<u32>,
    pub offset: Option<usize>,
    /// Return at most 500 notes. Set to 0 for a summary.
    pub limit: Option<usize>,
}
impl Query {
    fn gather<'a>(&self, doc: &'a Document) -> Result<Vec<(&'a Track, &'a Note)>> {
        if let Some(rev) = self.revision {
            doc.check(rev)?;
        }
        let p = &doc.project;
        if self.ids.as_ref().is_some_and(|ids| ids.len() > MAX_NOTES) {
            return Err(format!("Укажите не более {MAX_NOTES} ID нот"));
        }
        let ids = self
            .ids
            .as_ref()
            .map(|ids| ids.iter().copied().collect::<HashSet<_>>());
        let from = self.from.unwrap_or(0);
        let to = self.to.unwrap_or(p.length());
        if from >= to || to > p.length() {
            return Err("Укажите диапазон внутри проекта".into());
        }
        if let Some(id) = self.track {
            p.track(id)?;
        }
        let mut notes = vec![];
        for t in &p.tracks {
            if self.track.is_some_and(|id| t.id != id) {
                continue;
            }
            for n in &t.notes {
                if n.start < to
                    && n.end() > from
                    && ids.as_ref().is_none_or(|ids| ids.contains(&n.id))
                {
                    notes.push((t, n));
                }
            }
        }
        notes.sort_unstable_by_key(|(t, n)| (n.start, t.id, n.step, n.id));
        Ok(notes)
    }
}
pub fn score(d: &Document, q: Query) -> Result<Value> {
    let p = &d.project;
    let tracks:Vec<_>=p.tracks.iter().map(|t|json!({
        "id":t.id,"name":t.name,"instrument":t.instrument,
        "tone":t.tone,
        "automation":{"expression_points":t.automation.expression.len(),"pan_points":t.automation.pan.len()},
        "wave":t.wave,"rift":t.rift,"fx":t.fx,"external":t.external.as_ref().map(|e|json!({"id":e.id,"name":e.name,"bend":e.bend,"channels":e.channels})),
        "sound":t.external.as_ref().map(|e|e.name.clone()).or_else(||t.patch_name.clone()).or_else(||t.sample.as_ref().map(|s|s.name.clone())).unwrap_or_else(||if t.tone.pure{"Синус".into()}else{bank::instrument(t.instrument).name}),
        "sample":t.sample.as_ref().map(|s|json!({"root_hz":s.root_hz,"looped":s.looped,
            "recordings":t.recordings().enumerate().map(|(i,z)|json!({"index":i,"name":z.name,
            "root_hz":z.root_hz,"looped":z.looped,"seconds":z.frames as f64/48000.})).collect::<Vec<_>>()})),
        "gain":t.gain,"pan":t.pan,"mute":t.mute,"solo":t.solo,"color":t.color,"notes":t.notes.len(),
        "modulated_notes": t.notes.iter().filter(|n|n.modulation.has_controls()).count()
    })).collect();
    let all = q.gather(d)?;
    let start = q.offset.unwrap_or(0).min(all.len());
    let last = (start + q.limit.unwrap_or(96).min(500)).min(all.len());
    let compact = q.compact == Some(true);
    let names = crate::spelling::System::new(p.edo)?.table();
    let notes: Vec<_> = all[start..last]
        .iter()
        .map(|(t, n)| {
            if compact {
                let curve: Vec<_> = n.bend.iter().map(|b| [b.at, b.cents]).collect();
                return json!([
                    n.id, t.id, n.start, n.duration, n.step, n.velocity, n.fine, curve
                ]);
            }
            json!({
                "track":t.id,"note":n,"name":names.name(n.step),"hz":p.frequency_at(n,n.start),"base_hz":p.frequency(n)
            })
        })
        .collect();
    let mut body = json!({
        "revision":d.revision,"last_change":{"by":d.author,"label":d.label},
        "can_undo":!d.undo.is_empty(),"can_redo":!d.redo.is_empty(),
        "title":p.title,"edo":p.edo,"temperament":p.temperament.map(|t|t.description()),"step_cents":p.temperament.is_none().then_some(1200./p.edo as f64),"step_zero_hz":p.reference_hz,
        "tonic":p.tonic,"scale":p.scale,"bpm":p.bpm,"beats_per_bar":p.beats_per_bar,"bars":p.bars,
        "markers":p.markers,
        "tempo_changes":p.tempo.len(),"length_seconds":p.seconds(p.length()),
        "length_ticks":p.length(),"ppq":PPQ,"loop_on":p.loop_on,"loop_start":p.loop_start,"loop_end":p.loop_end,
        "master":p.master,"fx":p.fx,"space":p.space,"echo":p.echo,"tracks":tracks,"next_track":p.next_track,
        "next_note":p.next_note,"matching_notes":all.len(),"notes":notes,
        "next_offset":if last<all.len() && start!=last {Some(last)}else{None}
    });
    if compact {
        body["note_columns"] = json!([
            "id", "track", "start", "duration", "step", "velocity", "fine", "bend"
        ]);
        body["bend_columns"] = json!(["at", "cents"]);
        // Keep the 8 existing compact columns stable. Only add the sparse
        // control map on pages containing notes that actually have curves.
        let controls: serde_json::Map<String, Value> = all[start..last]
            .iter()
            .filter(|(_, n)| !n.modulation.is_empty())
            .map(|(_, n)| (n.id.to_string(), json!(n.modulation)))
            .collect();
        if !controls.is_empty() {
            body["modulation_by_id"] = Value::Object(controls);
        }
    }
    Ok(body)
}
pub fn analyze(d: &Document, q: Query) -> Result<Value> {
    let p = &d.project;
    let data = q.gather(d)?;
    let mut last: BTreeMap<u32, &Note> = BTreeMap::new();
    let mut classes = BTreeMap::new();
    let mut intervals = BTreeMap::new();
    let mut held: Vec<(u32, &Note)> = vec![];
    let mut close = vec![];
    let mut overlaps = 0;
    let mut active = 0;
    let mut out_of_scale = 0;
    let mut lowest = f64::INFINITY;
    let mut highest = 0f64;
    let mut total = 0.;
    let mut velocity = 0u32;
    let mut curved = 0;
    let mut modulated = 0;
    let mut pressure_peak = 0f64;
    let mut slide_range = [127f64, 0.];
    let mut deviations = vec![];
    for &(t, n) in &data {
        let class = (n.step - p.tonic).rem_euclid(p.edo);
        *classes.entry(class).or_insert(0) += 1;
        if !p.scale.is_empty() && !p.scale.contains(&class) {
            out_of_scale += 1;
        }
        let f = p.frequency_at(n, n.start);
        if n.modulation.has_controls() {
            modulated += 1;
        }
        let m = &n.modulation;
        for point in &m.pressure {
            pressure_peak = pressure_peak.max(point.value);
        }
        if m.slide.first().is_none_or(|b| b.at > 0.) {
            slide_range[0] = slide_range[0].min(64.);
            slide_range[1] = slide_range[1].max(64.);
        }
        for point in &m.slide {
            slide_range[0] = slide_range[0].min(point.value);
            slide_range[1] = slide_range[1].max(point.value);
        }
        if !n.bend.is_empty() {
            curved += 1;
            for b in &n.bend {
                let hz = p.frequency(n) * (b.cents / 1200.).exp2();
                lowest = lowest.min(hz);
                highest = highest.max(hz);
            }
        }
        lowest = lowest.min(f);
        highest = highest.max(f);
        let semi = 12. * (f / p.reference_hz).log2();
        total += (semi - semi.round()).abs() * 100.;
        velocity += n.velocity as u32;
        if let Some(prev) = last.insert(t.id, n)
            && prev.start < n.start
            && prev.end() <= n.start
        {
            *intervals.entry(n.step - prev.step).or_insert(0) += 1;
        }
        held.retain(|(_, b)| b.end() > n.start);
        for &(id, b) in &held {
            let gap = (1200. * (p.frequency_at(b, n.start) / f).log2()).abs();
            if gap < 40. && (gap > 0.01 || id == t.id) {
                overlaps += 1;
                if close.len() < 24 {
                    close.push(json!({"ids":[b.id,n.id],"start":n.start,"gap_cents":gap}));
                }
            }
        }
        held.push((t.id, n));
        active = active.max(held.len());
    }
    for n in tuning::POPULAR.into_iter().chain([12]) {
        let mut sum = 0.;
        let mut max = 0f64;
        let mut keys = HashSet::new();
        for &(_, v) in &data {
            let ideal = p.cents(v.step) + v.fine;
            let grid = tuning::snap(ideal, n);
            let deviation = tuning::cents(n, grid) - ideal;
            sum += deviation * deviation;
            max = max.max(deviation.abs());
            keys.insert(grid);
        }
        let rms = (sum / data.len().max(1) as f64).sqrt();
        deviations
            .push(json!({"edo":n,"rms_cents":rms,"max_cents":max,"different_pitches":keys.len()}));
    }
    deviations.sort_by(|a, b| {
        a["rms_cents"]
            .as_f64()
            .unwrap()
            .total_cmp(&b["rms_cents"].as_f64().unwrap())
    });
    let contrast = crate::contrast::compare(
        p,
        data.iter().copied(),
        q.from.unwrap_or(0),
        q.to.unwrap_or(p.length()),
        q.contrast_edo.unwrap_or(if p.edo == 12 { 19 } else { 12 }),
    )?;
    Ok(
        json!({"revision":d.revision,"notes":data.len(),"hz_range":if data.is_empty(){None}else{Some([lowest,highest])},
        "contrast":contrast,
        "outside_highlight":out_of_scale,"peak_polyphony":active,"degree_histogram":classes,"curved_notes":curved,"modulated_notes":modulated,
        "pressure_peak":(!data.is_empty()).then_some(pressure_peak),
        "slide_range":(!data.is_empty()).then_some(slide_range),
        "melodic_steps":intervals,"mean_velocity":velocity as f64/data.len().max(1) as f64,
        "mean_distance_to_12edo_cents":total/data.len().max(1) as f64,
        "overlapping_unisons_or_close_pairs":overlaps,"examples":close,
        "retune_to_grid":deviations,
        "interpretation":"Close pairs under 40 cents at note onsets and off-scale notes can be intentional. Statistics include muted tracks. Retune error is measured at each note base relative to the project reference. Range includes pitch curves."}),
    )
}
#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    #[default]
    Tone,
    Melody,
    Registers,
}
pub fn sound_brief(
    d: &Document,
    track: u32,
    step: i32,
    from: Option<u32>,
    to: Option<u32>,
    target: Target,
) -> Result<Value> {
    make_sound_brief(d, track, step, from, to, target, None)
}
pub(crate) fn make_sound_brief(
    d: &Document,
    track: u32,
    step: i32,
    from: Option<u32>,
    to: Option<u32>,
    target: Target,
    direction: Option<&str>,
) -> Result<Value> {
    let p = &d.project;
    let t = p.track(track)?;
    if !(-5 * p.edo..=4 * p.edo).contains(&step) {
        return Err("Высота за пределами клавиатуры".into());
    }
    let hz = p.step_hz(step, 0.);
    if !(20.0..=5000.0).contains(&hz) {
        return Err("Для звука выберите исходную частоту от 20 до 5000 Гц".into());
    }
    let ins = bank::instrument(t.instrument);
    let family = if direction.is_some() {
        "specified"
    } else {
        ins.tags.split_whitespace().next().unwrap_or("synth")
    };
    let tone_prompt = format!(
        "Isolated instrument multisample: one single sustained, stable {family} tone near {hz:.2} Hz, dry and intimate. Clear soft onset at the start, steady body for 3 seconds, natural release, silence at the end. No pitch modulation, harmony, rhythm, percussion, effects, backing, or speech."
    );
    let query = Query {
        track: Some(track),
        from,
        to,
        limit: Some(32),
        ..Default::default()
    };
    let mut context = score(d, query)?;
    // Keep the local brief bounded even if every note carries a dense bend.
    if let Some(notes) = context["notes"].as_array_mut() {
        for n in notes {
            if let Some(v) = n["note"].as_object_mut() {
                if let Some(curve) = v.remove("bend") {
                    v.insert(
                        "curve_points".into(),
                        json!(curve.as_array().map_or(0, Vec::len)),
                    );
                }
                if let Some(controls) = v.remove("modulation") {
                    for axis in [
                        "pressure", "slide", "level", "low", "high", "compress", "drive",
                    ] {
                        if let Some(line) = controls[axis].as_array() {
                            v.insert(format!("{axis}_points"), json!(line.len()));
                        }
                    }
                }
            }
        }
    }
    let mut result = json!({"revision":d.revision,"target":target,
        "tempo":p.bpm_at(from.unwrap_or(0)),"edo":p.edo,"instrument":ins.name,"note_context":context["notes"],
        "note":"Only send an approved caption and duration to Sound. Exact tuning or tempo cannot be assumed. The signed .dat must remain private, outside the inbox. No network request was made."});
    match target {
        Target::Registers => {
            let center = if hz < 100. {
                hz * 4.
            } else if hz > 1800. {
                hz / 4.
            } else {
                hz
            };
            let pitches: Vec<f64> = (-2..=2)
                .map(|k| center * 2.0_f64.powi(k))
                .filter(|f| (25.0..=4000.).contains(f))
                .collect();
            let labels = pitches
                .iter()
                .map(|f| format!("{f:.2} Hz"))
                .collect::<Vec<_>>()
                .join(", ");
            let description = format!(
                "Record a dry multisample of one solo {family} instrument. Play exactly {} separate sustained notes in ascending order near {labels}. For each, allow a clear natural attack, hold a steady pitch for 2.4 seconds, then release into 0.6 seconds of complete silence. Keep the same timbre and level. No vibrato, chords, delay, accompaniment, drums, effects or voices.",
                pitches.len()
            );
            result["root_hz_hint"] = json!(hz);
            result["register_hz_hints"] = json!(pitches);
            result["request"] =
                json!({"caption":{"description":description},"seconds":pitches.len()*3});
            result["next"] = json!(
                "Use sound_inbox(scan=stem) to measure actual pitches. Review the slices, sound_preview, then propose."
            );
        }
        Target::Tone => {
            result["root_hz_hint"] = json!(hz);
            result["request"] = json!({"caption":{"description":tone_prompt},"seconds":4.0});
            result["next"] = json!(
                "Use sound_preview to check the measured pitch, then propose a wav or use sound_import for an approved direct edit."
            );
        }
        Target::Melody => {
            let start = from.unwrap_or(0);
            let end = to.unwrap_or_else(|| (start + 2 * p.beats_per_bar * PPQ).min(p.length()));
            let seconds = (p.seconds_between(start, end) * 10.)
                .round()
                .clamp(20., 300.)
                / 10.;
            let description = format!(
                "Compose a new, unaccompanied monophonic melody for the solo {family} instrument, one voice at a time, around {hz:.2} Hz. Aim for {:.1} BPM and {}/4, with inflections inspired by {} equal steps per octave. A short memorable question and answer. Distinct articulations, tiny rests, dry sound and a clean ending. No backing, chords, percussion, dialogue or effects.",
                p.bpm_at(start),
                p.beats_per_bar,
                p.edo
            );
            result["request"] = json!({"caption":{"description":description},"seconds":seconds});
            result["next"] = json!(
                "After receiving the authorized WAV, run sound_transcribe, preview the edits, then propose for author review. Do not treat a whole melody as an instrument sample."
            );
            result["range"] = json!({"from":start,"to":end});
        }
    }
    if let Some(detail) = direction {
        let prompt = &mut result["request"]["caption"]["description"];
        *prompt = json!(format!(
            "Desired timbre: {}. {}",
            detail.trim(),
            prompt.as_str().unwrap_or_default()
        ));
    }
    Ok(result)
}
