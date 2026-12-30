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
            let (live, info) = native::Instance::connect(&slot, self.rack_rate)?;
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
            if slot.data.is_empty() {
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
        let doc = self.workspace.update(
            rev,
            "Вы",
            "Инструмент дорожки",
            false,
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
        let (from, to) = if a["mode"] == "note" {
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
        out.play(self, p, region, 9816)
    }
}
