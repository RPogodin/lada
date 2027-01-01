//! Control-thread actions for the instrument selector and channel strip.
//! Only a local editor request can create a hosted instrument.
use super::*;
use crate::rack::{External, native};
impl Desktop {
    pub(super) fn rack_action(&mut self, method: &str, a: &Value) -> Result<Value> {
        if method == "rackList" {
            return native::list();
        }
        let rev = parse(&a["revision"])?;
        self.doc.check(rev)?;
        let track = parse(&a["track"])?;
        let t = self.doc.project.track(track)?;
        if method == "rackPlan" {
            return Ok(json!(crate::rack::plan::suggest(&self.doc.project, t)));
        }
        let mut current = t.external.clone();
        if method == "rackSound" {
            let kind: crate::device::Kind = parse(&a["kind"])?;
            // Only a live, matching Lada instrument can supply a draft.
            // No implicit plug-in loads when a project has offline tracks.
            if let Some(slot) = &current
                && crate::device::Kind::hosted(&slot.id) == Some(kind)
                && let Some(live) = &slot.live
                && live.track_pitch()
            {
                let reply = live.call(json!({"op":"trackProgram"}))?;
                if let Some(text) = reply["program"].as_str() {
                    return crate::device::Program::dropped(text, kind);
                }
            }
            return Ok(Value::Null);
        }
        let original = || "Подключите инструмент через VST3 / AU на дорожке".to_owned();
        if method == "rackCopy" {
            // A second track needs its own native instance, even if the
            // original editor has not stored the current patch yet.
            self.workspace.read()?.check(rev)?;
            let mut slot = current.ok_or_else(original)?;
            slot.connected()?;
            slot.capture()?;
            slot.preset = workspace::unique();
            slot.live = Some(native::Instance::connect(&slot, self.rack_rate)?.0);
            let doc =
                self.workspace
                    .update(rev, "Вы", "Копия дорожки", false, |p| {
                        let mut copy = crate::edit::edited(
                            p,
                            vec![crate::edit::Edit::CloneTrack {
                                track,
                                empty: false,
                            }],
                        )?;
                        copy.track_mut(p.next_track)?.external = Some(slot);
                        Ok(copy)
                    })?;
            return self.changed(doc);
        }
        if method == "rackShow" || method == "rackInfo" {
            let unit = current.as_ref().ok_or_else(original)?.connected()?;
            return unit.call(json!({"op":if method=="rackShow"{"show"}else{"info"}}));
        }
        // Restoring an existing instance is a session action. Do not fork
        // the undo history or replace the stored patch on every reopen.
        let reconnect = current.as_ref().is_some_and(|s| {
            s.live.is_none()
                && a["fresh"] != true
                && a["id"] == s.id
                && a["bend"] == s.bend
                && a["channels"] == s.channels
        });
        if method == "rackResume" || (method == "rackConnect" && reconnect) {
            self.workspace.read()?.check(rev)?;
            let slot = self
                .doc
                .project
                .track_mut(track)?
                .external
                .as_mut()
                .ok_or_else(original)?;
            if slot.live.is_none() {
                let (live, _) = native::Instance::connect(slot, self.rack_rate)?;
                slot.live = Some(live);
            }
            let warning = if a["show"] == true {
                slot.connected()?.call(json!({"op":"show"})).err()
            } else {
                None
            };
            return Ok(json!({"state":self.state(),"notice":warning}));
        }
        let mut warning = None;
        if method == "rackConnect" {
            let id: String = parse(&a["id"])?;
            let restore = current.as_ref().is_some_and(|s| s.id == id) && a["fresh"] != true;
            let mut slot = if restore {
                current.take().unwrap()
            } else {
                External {
                    id,
                    name: "Plugin".into(),
                    bend: 2,
                    channels: 1,
                    preset: String::new(),
                    data: "".into(),
                    live: None,
                }
            };
            slot.preset = workspace::unique();
            slot.bend = parse(&a["bend"])?;
            slot.channels = parse(&a["channels"])?;
            let seed = if restore || a["fresh"] == true {
                None
            } else {
                crate::device::Program::for_insert(&self.doc.project, t, &slot.id)?
            };
            let (live, info) =
                native::Instance::connect_seeded(&slot, self.rack_rate, seed.as_ref())?;
            slot.name = info["name"]
                .as_str()
                .unwrap_or("Plugin")
                .chars()
                .filter(|c| !c.is_control())
                .take(96)
                .collect();
            slot.live = Some(live);
            if a["show"] != false {
                warning = slot.connected()?.call(json!({"op":"show"})).err();
            }
            if seed.is_some() {
                slot.capture()?;
            } else if slot.data.is_empty() {
                // Some instruments do not implement state serialization.
                // Keep them playable and report the limitation at capture.
                let _ = slot.capture();
            }
            current = Some(slot);
        } else if method == "rackStore" {
            let ins = current.as_mut().ok_or_else(original)?;
            if let Some(v) = a.get("bend") {
                ins.bend = parse(v)?;
            }
            if let Some(v) = a.get("channels") {
                ins.channels = parse(v)?;
            }
            ins.capture()?;
            ins.preset = workspace::unique();
        } else if method == "rackRemove" {
            current = None;
        } else {
            return Err("Нет такой команды".into());
        }
        let doc = self.workspace.update_from(
            rev,
            "Вы",
            "Инструмент дорожки",
            false,
            Some(&self.doc),
            |p| {
                let mut p = p.clone();
                let t = p.track_mut(track)?;
                if current.is_some() {
                    t.clear_wav();
                    t.tone = Tone::default();
                }
                t.external = current;
                Ok(p)
            },
        )?;
        let state = self.changed(doc)?;
        Ok(json!({"state":state,"notice":warning}))
    }

    pub(super) fn hear_sound(&mut self, a: &Value, out: &mut dyn PreviewOutput) -> Result<Value> {
        self.doc.check(parse(&a["revision"])?)?;
        let edits: Vec<crate::edit::Edit> = parse(&a["edits"])?;
        let mut p = if edits.is_empty() {
            self.doc.project.clone()
        } else {
            crate::edit::edited(&self.doc.project, edits)?
        };
        let track = parse(&a["track"])?;
        p.track(track)?;
        let (from, to) = if matches!(a["mode"].as_str(), Some("riff" | "chords" | "burst")) {
            let pattern: crate::device::pattern::Pattern = parse(&a["mode"])?;
            let root = parse::<Option<i32>>(&a["step"])?.unwrap_or_default();
            let notes = pattern.score(p.grid(), root, out.bpm().unwrap_or(p.bpm));
            let end = notes.iter().map(Note::end).max().unwrap_or(PPQ);
            for t in &mut p.tracks {
                t.notes.clear();
                t.automation = Default::default();
            }
            p.tempo.clear();
            p.markers.clear();
            p.bars = 32;
            p.loop_on = false;
            p.loop_start = 0;
            p.loop_end = p.length();
            p.next_note = notes.len() as u32 + 1;
            p.track_mut(track)?.notes = notes;
            (0, end)
        } else if a["mode"] == "note" {
            let step = parse::<Option<i32>>(&a["step"])?.unwrap_or(0);
            let source = parse::<Option<u32>>(&a["id"])?;
            let t = p.track_mut(track)?;
            let mut n = Note {
                id: 1,
                start: 0,
                step,
                fine: 0.,
                velocity: 106,
                duration: PPQ,
                bend: vec![],
                modulation: Default::default(),
            };
            if let Some(selected) = t.notes.iter().find(|q| Some(q.id) == source) {
                n.modulation.fx = selected.modulation.fx;
            }
            // Preserve slot order for hosts that assign MIDI channels by track.
            for t in &mut p.tracks {
                t.notes.clear();
                t.automation = Default::default();
            }
            p.track_mut(track)?.notes.push(n);
            p.next_note = 2;
            p.bpm = 80.;
            p.tempo.clear();
            (0, PPQ)
        } else {
            let from = parse::<u32>(&a["from"])?;
            let to = parse::<u32>(&a["to"])?.min(out.after(&p, from, 20.));
            if from >= to
                || !p.tracks.iter().any(|t| {
                    (if a["mode"] == "mix" {
                        p.audible(t)
                    } else {
                        t.id == track
                    }) && t.notes.iter().any(|n| n.end() > from && n.start < to)
                })
            {
                return Err("В этом фрагменте партия не звучит".into());
            }
            (from, to)
        };
        let region = Region {
            from,
            to: Some(to),
            track: (a["mode"] != "mix").then_some(track),
            looping: false,
        };
        // Draw the same notes as the audition, with the host's tempo in
        // Roll and the complete tempo map in the desktop app. A selection
        // may start inside a note, so the first onset can be negative.
        let source = p.track(track)?;
        let markers = if source.rift.is_some() && (region.track.is_some() || p.audible(source)) {
            let clock = match out.bpm() {
                Some(bpm) => crate::tempo::Clock::host(bpm)?,
                None => p.clock(),
            };
            let offset = clock.seconds_at(f64::from(from));
            let mut left = 16_384;
            source
                .notes
                .iter()
                .filter(|n| n.end() > from && n.start < to)
                .take(1024)
                .map(|n| {
                    let at = clock.seconds_at(f64::from(n.start)) - offset;
                    let end = clock.seconds_at(f64::from(n.end().min(to))) - offset;
                    let movement = timbre_curve(n, &clock, &mut left);
                    (at * 1000., end * 1000., n.velocity, movement)
                })
                .collect()
        } else {
            Vec::new()
        };
        let mut reply = out.play(self, p, region, 9816)?;
        if !markers.is_empty() {
            reply["riftNotes"] = json!(markers);
        }
        Ok(reply)
    }
}

// Keep the editor's visual trace in audio time. In particular a slide
// across a tempo change must not reach its target ahead of the sound.
// The display budget does not affect the curves sent to the renderer.
fn timbre_curve(
    note: &crate::music::Note,
    clock: &crate::tempo::Clock,
    left: &mut usize,
) -> Vec<[f32; 3]> {
    use crate::modulation::Axis;
    let m = &note.modulation;
    if *left == 0 || (m.pressure.is_empty() && m.slide.is_empty()) {
        return Vec::new();
    }
    let mut phases = vec![0.];
    phases.extend(m.pressure.iter().chain(&m.slide).map(|p| p.at));
    let duration = f64::from(note.duration);
    phases.extend(
        clock
            .inside(note.start, note.end())
            .take(128)
            .map(|tick| f64::from(tick - note.start) / duration),
    );
    phases.sort_by(f64::total_cmp);
    phases.dedup();
    phases.truncate(*left);
    *left -= phases.len();
    let first = f64::from(note.start);
    let start = clock.seconds_at(first);
    phases
        .into_iter()
        .map(|t| {
            [
                ((clock.seconds_at(first + t * duration) - start) * 1000.) as f32,
                (Axis::Pressure.value(m, t) / 127.) as f32,
                ((Axis::Slide.value(m, t) - 64.) / 64.) as f32,
            ]
        })
        .collect()
}
