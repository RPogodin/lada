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
