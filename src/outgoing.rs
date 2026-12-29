//! An opt-in, single-track MPE performance. Only the desktop output
//! panel can own a port. The MCP and offline render paths never open one.
#[cfg(target_os = "macos")]
mod native;
mod plan;
mod worker;
pub(crate) use worker::Tap;

use crate::{
    Result,
    music::Project,
    realtime::Player,
    synth::{Cache, Region, Render},
    workspace::Workspace,
};
use plan::Plan;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{sync::Arc, time::Instant};
use worker::Performance;
pub(crate) const TOKEN: u32 = 9817;

trait Sink: Send + Sync {
    fn send(&self, due: Instant, words: &[u32]) -> Result<()>;
}
/// The stdio test harness can exercise the complete UI without making
/// any source visible to user applications.
struct Quiet;
impl Sink for Quiet {
    fn send(&self, _: Instant, _: &[u32]) -> Result<()> {
        Ok(())
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Monitor {
    Others,
    All,
    Mute,
}
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    track: u32,
    from: u32,
    to: u32,
    repeat: bool,
    monitor: Monitor,
    adjustment_ms: i32,
}
impl Request {
    fn region(&self) -> Region {
        Region {
            from: self.from,
            to: Some(self.to),
            looping: self.repeat,
            track: Some(self.track),
        }
    }
    fn backing(self, base: &Project, w: &Workspace, cache: &mut Cache) -> Result<Render> {
        let mut p = base.clone();
        let solo = p.tracks.iter().any(|t| t.solo);
        match self.monitor {
            Monitor::All => {
                let t = p.track_mut(self.track)?;
                t.mute = false;
                t.solo = solo;
            }
            Monitor::Others => p.track_mut(self.track)?.mute = true,
            Monitor::Mute => p.tracks.iter_mut().for_each(|t| t.mute = true),
        }
        p.loop_on = self.repeat;
        if self.repeat {
            p.loop_start = self.from;
            p.loop_end = self.to;
        }
        Render::new(
            &p,
            Region {
                track: None,
                ..self.region()
            },
            cache,
            &|s| w.audio(s),
        )
    }
}
struct Open {
    id: String,
    sink: Arc<dyn Sink>,
    run: Option<Performance>,
}
#[derive(Default)]
pub(crate) struct Hub {
    port: Option<Open>,
    pub native: bool,
}
impl Hub {
    pub fn open(&mut self) -> Result<Value> {
        if self.port.is_some() {
            return Err("Порт уже открыт. Закройте окно передачи и повторите".into());
        }
        let sink: Arc<dyn Sink> = if self.native {
            #[cfg(target_os = "macos")]
            {
                // Automated native window checks may only create hidden ports.
                Arc::new(native::Native::open(
                    std::env::var_os("LADA_SMOKE_PNG").is_some(),
                )?)
            }
            #[cfg(not(target_os = "macos"))]
            {
                return Err("Требуется CoreMIDI".into());
            }
        } else {
            Arc::new(Quiet)
        };
        let id = crate::workspace::unique();
        let info = json!({"id":id,"virtual":self.native,"name":"Lada MPE"});
        self.port = Some(Open {
            id,
            sink,
            run: None,
        });
        Ok(info)
    }
    pub fn stop(&mut self, player: &mut Player) -> Result<()> {
        if let Some(port) = self.port.as_mut()
            && port.run.take().is_some()
        {
            player.off(TOKEN)?;
        }
        Ok(())
    }
    pub fn close(&mut self, player: &mut Player) -> Result<()> {
        let result = self.stop(player);
        self.port = None;
        result
    }
    pub fn matches(&self, id: &str) -> bool {
        self.port.as_ref().is_some_and(|p| p.id == id)
    }
    pub fn report(&mut self) -> Value {
        match &mut self.port {
            Some(port) => {
                json!({"id":port.id,"progress":port.run.as_mut().map(Performance::report)})
            }
            None => Value::Null,
        }
    }
    pub fn play(
        &mut self,
        request: Request,
        p: &Project,
        w: &Workspace,
        cache: &mut Cache,
        player: &mut Player,
    ) -> Result<Value> {
        self.stop(player)?;
        let port = self.port.as_mut().ok_or("Сначала создайте порт")?;
        let plan = Plan::new(p, request.region())?;
        let backing = request.backing(p, w, cache)?;
        let mut info = json!({"notes":plan.notes,"messages":plan.messages(),"seconds":plan.frames as f64/48000.});
        let (run, tap) =
            Performance::new(port.sink.clone(), plan, request.adjustment_ms, request.from)?;
        player.routed(backing, tap)?;
        info["run"] = json!(run.id);
        port.run = Some(run);
        Ok(info)
    }
}

#[cfg(test)]
mod tests;
