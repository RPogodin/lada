use super::*;
use crate::{
    presets::{self, Preset},
    workspace::Archive,
};

pub(super) fn resolve<'a>(
    w: &Workspace,
    project: &Project,
    archive: Option<&'a Archive>,
    source: &Value,
) -> Result<(Preset, Option<&'a Archive>)> {
    let id = source["id"].as_str().unwrap_or_default();
    let track = || parse::<u32>(&source["track"]);
    let from = |t: &Track| {
        if t.external.is_some() {
            Err("Сохраните звук плагина через VST3 / AU на дорожке".to_owned())
        } else {
            Ok(Preset::from_track(t))
        }
    };
    match source["kind"].as_str() {
        Some("saved") => Ok((presets::load(w, id)?, None)),
        Some("track") => Ok((from(project.track(track()?)?)?, None)),
        Some("file") => {
            let src = archive
                .filter(|s| s.id == id)
                .ok_or("Откройте файл заново")?;
            Ok((from(src.project.track(track()?)?)?, Some(src)))
        }
        _ => Err("Выберите инструмент".into()),
    }
}
impl Desktop {
    pub(super) fn preset_command(&mut self, method: &str, a: &Value) -> Result<Value> {
        let w = &self.workspace;
        let rev: u64 = parse(&a["revision"])?;
        self.doc.check(rev)?;
        if matches!(method, "waveLibrary" | "riftLibrary") {
            let list = if method == "riftLibrary" {
                presets::rift_list
            } else {
                presets::wave_list
            };
            return list(
                w,
                a["query"].as_str().unwrap_or_default(),
                parse::<Option<usize>>(&a["offset"])?.unwrap_or_default(),
                100,
                a["hidden"] == true,
            );
        }
        if method == "waveRecall" {
            let (name, patch) = presets::wave_sound(w, a["id"].as_str().unwrap_or_default())?;
            return Ok(json!({"name":name,"patch":patch}));
        }
        if method == "riftRecall" {
            let (name, patch) = presets::rift_sound(w, a["id"].as_str().unwrap_or_default())?;
            return Ok(json!({"name":name,"patch":patch}));
        }
        if matches!(method, "waveStore" | "riftStore") {
            let name = a["name"].as_str().unwrap_or_default();
            let tags = a["tags"].as_str().unwrap_or_default();
            let item = if method == "riftStore" {
                Preset::from_rift(name, parse(&a["patch"])?)
            } else {
                Preset::from_wave(name, parse(&a["patch"])?)
            };
            let id = presets::store(w, rev, item, name, tags, None)?;
            return Ok(json!({"saved_id":id}));
        }
        if method == "presetList" {
            let hidden = a["hidden"] == true;
            let mut list = presets::list(
                w,
                hidden,
                a["query"].as_str().unwrap_or_default(),
                parse::<Option<usize>>(&a["offset"])?.unwrap_or_default(),
                100,
            )?;
            list["tracks"]=json!(self.doc.project.tracks.iter().map(|t|
                 json!({"track":t.id,"name":t.name,"voice":if let Some(e)=&t.external{json!({"source":"external","name":e.name,"instrument":t.instrument,"base":"VST3 / AU","tone":t.tone,"registers":0,"roots_hz":[]})}else{Preset::from_track(t).describe()}})).collect::<Vec<_>>());
            return Ok(list);
        }
        if method == "presetArchive" {
            presets::hide(w, a["id"].as_str().unwrap_or_default(), parse(&a["hide"])?)?;
            return Ok(Value::Null);
        }
        let (item, archive) = resolve(w, &self.doc.project, self.archive.as_ref(), &a["voice"])?;
        match method {
            "presetSave" => {
                let name = a["name"].as_str().unwrap_or_default();
                let tags = a["tags"].as_str().unwrap_or_default();
                let id = presets::store(w, rev, item, name, tags, archive)?;
                Ok(json!({"preset":id}))
            }
            "presetApply" => {
                let track: u32 = parse(&a["track"])?;
                let d = w.update(
                    rev,
                    "Вы",
                    "Выбор инструмента",
                    false,
                    |live| {
                        let mut p = live.clone();
                        item.apply(p.track_mut(track)?);
                        p.validate()?;
                        if let Some(src) = archive {
                            src.install(w, &item.project()?)?;
                        }
                        Ok(p)
                    },
                )?;
                self.player.off(9806)?;
                self.changed(d)
            }
            _ => Err("Неизвестная команда сохранённых инструментов".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{wav, wave};

    #[test]
    fn wave_draft_round_trips_the_library_and_portable_file_without_score_edits() {
        let path = std::env::temp_dir().join(workspace::unique());
        let w = Workspace::open(path.clone()).unwrap();
        let (player, _mixer) = realtime::pair();
        let mut desk = Desktop::new(w, player).unwrap();
        let rev = desk.doc.revision;
        let before = json!(desk.doc.project);
        let mut patch = wave::preset(3).unwrap().patch;
        let mut cycle = vec![];
        wav::header(&mut cycle, 2048, 1, 16, 48000).unwrap();
        for j in 0..2048 {
            cycle.extend(wav::pcm16((j as f32 * std::f32::consts::TAU / 128.).sin()));
        }
        let table = wave::Table::read(&cycle, 128).unwrap();
        patch.a = 16;
        patch.b = 16;
        patch.to_a = 16;
        patch.to_b = 16;
        patch.table_a = Some(table.clone());
        patch.table_b = Some(table);
        patch.morph_b = 71.2;
        let name = "Ёж · Glass";
        let args = json!({"name":name,"patch":patch,"tags":"sweep bass","revision":rev});
        let id = desk
            .command(&json!({"method":"waveStore","args":args}))
            .unwrap()["saved_id"]
            .clone();
        let id = id.as_str().unwrap();
        let live = desk
            .command(&json!({"method":"waveLibrary","args":{"revision":rev,"query":"ёж sweep"}}))
            .unwrap();
        assert_eq!(live["total"], 1);
        assert_eq!(live["instruments"][0]["saved_id"], id);
        assert!(!live.to_string().contains("table_a"));
        let sound = desk
            .command(&json!({"method":"waveRecall","args":{"revision":rev,"id":id}}))
            .unwrap();
        assert_eq!(sound["patch"], json!(patch));
        assert_eq!(sound["name"], name);
        let out = path.join("Lada Wave.lada");
        desk.command(
            &json!({"method":"save","path":out,"args":{"format":"lada","title":name,
            "wave":patch,"revision":rev}}),
        )
        .unwrap();
        let file = desk.workspace.inspect(&out).unwrap();
        assert_eq!(file.project.count(), 0);
        assert_eq!(file.project.edo, desk.doc.project.edo);
        assert_eq!(file.project.tracks.len(), 1);
        assert_eq!(file.project.tracks[0].wave.as_ref(), Some(&patch));
        let opened = desk
            .command(&json!({"method":"partFile","path":out,"args":{"wave":true,"revision":rev}}))
            .unwrap();
        assert_eq!(opened["sounds"][0]["patch"], json!(patch));
        assert!(desk.archive.is_none());
        let sound = path.join("Ёж.ladasynth");
        desk.command(
            &json!({"method":"save","path":sound,"args":{"format":"ladasynth","title":name,
            "wave":patch,"revision":rev}}),
        )
        .unwrap();
        let data = std::fs::read(&sound).unwrap();
        let decoded = crate::device::Program::decode(&data).unwrap();
        assert_eq!(decoded.wave.as_deref(), Some(&patch));
        assert_eq!(decoded.name, name);
        assert!(desk.workspace.inspect(&sound).is_err());
        let opened = desk
            .command(&json!({"method":"partFile","path":sound,"args":{"wave":true,"revision":rev}}))
            .unwrap();
        assert_eq!(opened["sounds"][0]["patch"], json!(patch));
        let other = desk
            .command(&json!({"method":"partFile","path":sound,"args":{"rift":true,"revision":rev}}))
            .unwrap();
        assert_eq!(other["sounds"], json!([]));
        assert!(desk.archive.is_none());
        let mut stale = args;
        stale["revision"] = json!(rev + 1);
        assert!(
            desk.command(&json!({"method":"waveStore","args":stale}))
                .is_err()
        );
        assert_eq!(desk.doc.revision, rev);
        assert_eq!(json!(desk.doc.project), before);
        presets::hide(&desk.workspace, id, true).unwrap();
        assert!(presets::wave_sound(&desk.workspace, id).is_err());
        presets::hide(&desk.workspace, id, false).unwrap();
        assert_eq!(presets::wave_sound(&desk.workspace, id).unwrap().1, patch);
        std::fs::remove_dir_all(path).unwrap();
    }
}
