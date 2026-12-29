use super::*;
use takes::assembly::Session;

impl Desktop {
    pub(super) fn assembly_command(&mut self, method: &str, a: &Value) -> Result<Value> {
        let w = &self.workspace;
        let id = a["id"].as_str().unwrap_or("");
        let revision: u64 = parse(&a["revision"])?;
        if method == "assemblyClose" {
            if self.comp.as_ref().is_some_and(|s| s.matches(id, revision)) {
                self.comp = None;
            }
            return Ok(Value::Null);
        }
        self.doc.check(revision)?;
        if method == "assemblyOpen" {
            let session = Session::open(w, id, revision)?;
            let info = session.catalog();
            self.comp = Some(session);
            return Ok(info);
        }
        let session = self
            .comp
            .as_mut()
            .filter(|s| s.matches(id, revision))
            .ok_or("Состав предложений изменился. Откройте варианты заново")?;
        let token = a["token"].as_str().unwrap_or("");
        match method {
            "assemblyPlan" => session.prepare(&self.doc.project, parse(&a["plan"])?),
            "assemblyListen" => {
                let (p, region) = session.preview(
                    &self.doc.project,
                    token,
                    a["original"] == true,
                    a["solo"] == true,
                )?;
                let start = region.from;
                let render = Render::new(p, region, &mut self.cache, &|s| w.audio(s))?;
                self.player.play(render)?;
                self.seek = start;
                self.playing = true;
                self.started = Instant::now();
                Ok(Value::Null)
            }
            "assemblyCommit" => {
                let doc = session.commit(w, token, parse(&a["feedback"])?)?;
                self.comp = None;
                self.playing = false;
                self.player.silence()?;
                self.seek = 0;
                self.changed(doc)
            }
            _ => Err("Неизвестная команда сборки партии".into()),
        }
    }
}
