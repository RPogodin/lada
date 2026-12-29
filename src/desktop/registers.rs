use super::*;
use crate::registers::{Cut, Sheet};
pub(super) const TOKEN: u32 = 9819;

pub(super) struct Session {
    id: String,
    revision: u64,
    track: u32,
    sheet: Sheet,
}
impl Desktop {
    pub(super) fn register_command(
        &mut self,
        method: &str,
        a: &Value,
        req: &Value,
    ) -> Result<Value> {
        let id = a["id"].as_str().unwrap_or("");
        let revision: u64 = parse(&a["revision"])?;
        let w = &self.workspace;
        if method == "registerClose" {
            if self
                .registers
                .as_ref()
                .is_some_and(|s| s.id == id && s.revision == revision)
            {
                self.registers = None;
                self.player.off(TOKEN)?;
            }
            return Ok(Value::Null);
        }
        self.doc.check(revision)?;
        if matches!(method, "registerFile" | "registerInbox") {
            let track: u32 = parse(&a["track"])?;
            self.doc.project.track(track)?;
            let (mut sheet, name) = if method == "registerFile" {
                let path = file(req)?;
                let data = workspace::read_limit(path, wav::MAX_BYTES as u64)?;
                (
                    Sheet::from_bytes(&data)?,
                    path.file_stem().and_then(|x| x.to_str()).unwrap_or("WAV"),
                )
            } else {
                let name = a["file"].as_str().ok_or("Укажите запись во входящих")?;
                (Sheet::inbox(w, name)?, name)
            };
            let scan = sheet.scan(None, None, &|| false)?;
            let id = workspace::unique();
            let label: String = name.chars().filter(|x| !x.is_control()).take(92).collect();
            let report = json!({"id":id,"revision":revision,"name":label,"track":track,"scan":scan,"wave":sheet.waveform()});
            self.player.off(TOKEN)?;
            self.registers = Some(Session {
                id,
                track,
                revision,
                sheet,
            });
            return Ok(report);
        }
        let session = self
            .registers
            .as_mut()
            .filter(|s| s.id == id && s.revision == revision)
            .ok_or("Запись закрыта или проект обновлён. Откройте WAV заново")?;
        let sheet = &mut session.sheet;
        let track = session.track;
        match method {
            "registerScan" => sheet.scan(parse(&a["floor_db"])?, parse(&a["gap_ms"])?, &|| false),
            "registerMeasure" => Ok(json!(sheet.read(parse(&a["from"])?, parse(&a["to"])?)?)),
            "registerPlay" => {
                let from: usize = parse(&a["from"])?;
                let to: usize = parse(&a["to"])?;
                let r = Render::reference(sheet.signal.clone(), from, to.saturating_sub(from))?;
                self.player.off(TOKEN)?;
                self.player.preview(r, TOKEN)?;
                Ok(Value::Null)
            }
            "registerDetail" => Ok(json!(sheet.detail(parse(&a["from"])?, parse(&a["to"])?)?)),
            "registerStop" => {
                self.player.off(TOKEN)?;
                Ok(Value::Null)
            }
            "registerTry" | "registerCommit" => {
                let cuts: Vec<Cut> = parse(&a["slices"])?;
                let sounds = sheet.prepare(
                    &cuts,
                    a["name"].as_str().unwrap_or_default(),
                    a["looped"] == true,
                )?;
                let append = a["append"] == true;
                self.player.off(TOKEN)?;
                if method == "registerTry" {
                    let doc = w.read()?;
                    doc.check(revision)?;
                    let (r, report) = bridge::audition_prepared(
                        w,
                        doc,
                        track,
                        &sounds,
                        append,
                        parse(&a["from"])?,
                        parse(&a["step"])?,
                    )?;
                    self.player.preview(r, TOKEN)?;
                    Ok(report)
                } else {
                    let (d, report) = bridge::commit(w, revision, track, &sounds, append, "Вы")?;
                    self.registers = None;
                    Ok(json!({"state":self.changed(d)?,"report":report}))
                }
            }
            _ => Err("Неизвестная команда разбора WAV".into()),
        }
    }
}
