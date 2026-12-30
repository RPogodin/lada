//! Dialogs select and edit the notes once. Only the sound source and
//! the clock differ between the standalone editor and a DAW.
use super::*;

pub(super) trait PreviewOutput {
    fn listen(
        &mut self,
        desk: &mut Desktop,
        project: Project,
        region: Region,
        token: u32,
    ) -> Result<()>;

    /// A DAW sets the tempo even while its transport is stopped.
    fn bpm(&self) -> Option<f64> {
        None
    }

    fn seconds(&self, p: &Project, from: u32, to: u32) -> f64 {
        match self.bpm() {
            Some(bpm) => (to.saturating_sub(from) as f64) * 60. / (bpm * PPQ as f64),
            None => p.seconds_between(from, to),
        }
    }

    fn after(&self, p: &Project, from: u32, seconds: f64) -> u32 {
        match self.bpm() {
            Some(bpm) => {
                let ticks = (seconds * bpm * PPQ as f64 / 60. + 1e-7).floor() as u32;
                from.saturating_add(ticks).min(p.length())
            }
            None => p.after(from, seconds),
        }
    }

    fn play(
        &mut self,
        desk: &mut Desktop,
        project: Project,
        region: Region,
        token: u32,
    ) -> Result<Value> {
        let from = region.from;
        let to = region.to.unwrap_or_else(|| project.length());
        let seconds = self.seconds(&project, from, to);
        self.listen(desk, project, region, token)?;
        Ok(json!({"from":from,"to":to,"seconds":seconds}))
    }
}

pub(super) struct Bank;

impl PreviewOutput for Bank {
    fn listen(
        &mut self,
        desk: &mut Desktop,
        project: Project,
        region: Region,
        token: u32,
    ) -> Result<()> {
        let r = Render::new(&project, region, &mut desk.cache, &|s| {
            desk.workspace.audio(s)
        })?;
        desk.player.off(token)?;
        desk.player.preview(r, token)
    }
}
