//! Audition a portable version or a passage of a second score. A handle
//! identifies the inspected bytes, so replacing a file in Finder cannot
//! change what the musician hears or inserts after inspection.
use super::{Desktop, file, parse};
use crate::{
    Result,
    parts::Part,
    synth::{Region, Render},
};
use serde_json::{Value, json};
pub(super) const TOKEN: u32 = 9816;

impl Desktop {
    pub(super) fn library(&mut self, method: &str, req: &Value) -> Result<Value> {
        let a = &req["args"];
        let w = &self.workspace;
        if matches!(method, "versionSource" | "partFile") {
            let path = if method == "partFile" {
                file(req)?.to_owned()
            } else {
                w.child("versions", a["name"].as_str().unwrap_or_default(), "lada")?
            };
            let src = if method == "partFile"
                && (a["wave"] == true || a["rift"] == true || a["sound"] == true)
            {
                w.inspect_sound(&path)?
            } else {
                w.inspect(&path)?
            };
            let p = &src.project;
            // Opening a sound file must not replace the score, retain a file
            // handle, install samples or connect any third-party instruments.
            if method == "partFile" && (a["wave"] == true || a["rift"] == true) {
                self.doc.check(parse(&a["revision"])?)?;
                let sounds: Vec<_> = p.tracks.iter().filter_map(|t| {
                    let patch = if a["rift"]==true {json!(t.rift?)} else {json!(t.wave.as_ref()?)};
                    Some(json!({"track":t.name,"name":t.patch_name.as_ref().unwrap_or(&t.name),"patch":patch}))
                }).collect();
                return Ok(json!({"sounds":sounds}));
            }
            let tracks: Vec<Value> = p
                .tracks
                .iter()
                .map(|t| {
                    let notes: Vec<_> = t
                        .notes
                        .iter()
                        .map(|n| (n.start, n.duration, n.step))
                        .collect();
                    json!({"id":t.id,"name":t.name,"instrument":t.instrument,"notes":notes,
                    "wav":t.recordings().count(),"color":t.color,"pure":t.tone.pure,
                    "voice":crate::presets::Preset::from_track(t).describe()})
                })
                .collect();
            let data = json!({"id":src.id,"title":p.title,"bars":p.bars,"beats":p.beats_per_bar,
                "reference_hz":p.reference_hz,"edo":p.edo,"bpm":p.bpm,"tempo_changes":p.tempo.len(),
                "tracks":tracks,"seconds":p.seconds(p.length())});
            self.player.off(TOKEN)?;
            self.archive = Some(src);
            return Ok(data);
        }
        let src = self
            .archive
            .as_ref()
            .filter(|s| Some(s.id.as_str()) == a["id"].as_str());
        if method == "partClose" {
            if src.is_some() {
                self.archive = None;
                self.player.off(TOKEN)?;
            }
            return Ok(Value::Null);
        }
        let src = src.ok_or("Выберите версию или файл заново")?;
        let revision: u64 = parse(&a["revision"])?;
        self.doc.check(revision)?;
        let part = || parse::<Part>(&a["part"]);
        match method {
            "partPlan" => {
                let (_, report) = part()?.add(&self.doc.project, &src.project)?;
                Ok(report)
            }
            "partPlay" => {
                let part = part()?;
                let (from, to, at) = part.bounds(&src.project)?;
                let candidate;
                let (p, track, from, to) = match a["mode"].as_str() {
                    Some("original") => (&src.project, None, from, to),
                    Some("source") => (&src.project, Some(part.track), from, to),
                    Some(mode @ ("solo" | "mix")) => {
                        (candidate, _) = part.add(&self.doc.project, &src.project)?;
                        let tr = (mode == "solo").then_some(self.doc.project.next_track);
                        (&candidate, tr, at, at + (to - from))
                    }
                    _ => return Err("Укажите режим прослушивания".into()),
                };
                let region = Region {
                    from,
                    to: Some(to),
                    track,
                    looping: false,
                };
                let r = Render::new(p, region, &mut self.cache, &|s| src.audio(w, s))?;
                let duration = r.frames() as f64 / crate::bank::RATE as f64;
                self.player.off(TOKEN)?;
                self.player.preview(r, TOKEN)?;
                Ok(json!({"seconds":duration}))
            }
            "partApply" => {
                let whole = a["whole"] == true;
                let label = if whole {
                    "Открытие проекта"
                } else {
                    "Партия из другой мелодии"
                };
                let mut report = Value::Null;
                let d = w.update(revision, "Вы", label, false, |live| {
                    let p = if whole {
                        src.project.clone()
                    } else {
                        let (p, r) = part()?.add(live, &src.project)?;
                        report = r;
                        p
                    };
                    src.install(w, &p)?;
                    Ok(p)
                })?;
                self.playing = false;
                self.player.silence()?;
                self.seek = report["at"].as_u64().unwrap_or(0) as u32;
                self.archive = None;
                Ok(json!({"state":self.changed(d)?,"part":report}))
            }
            _ => Err("Неизвестная команда библиотеки".into()),
        }
    }
}
