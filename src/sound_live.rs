//! Optional local duplex monitoring for a programmatic MCP client. The
//! editor must select an explicit pending invitation. A client cannot arm the
//! audio thread itself. Neither system output nor a microphone is opened.
mod audio;
mod recording;
#[cfg(unix)]
mod wire;
use crate::{Result, bank::RATE, realtime::Player, workspace::Workspace};
pub(crate) use audio::Audio;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex,
    atomic::{
        AtomicBool, AtomicU32,
        Ordering::{Acquire, Relaxed, Release},
    },
};

const BLOCK: usize = 256;
const BYTES: usize = BLOCK * 4;
const MAX_BLOCKS: usize = 32;
const MAX_WAIT: u32 = 200;
const MAX_SECONDS: u64 = 900;
const OFFER_SECONDS: u64 = 180;
#[derive(Default)]
struct State {
    ready: AtomicBool,
    closed: AtomicBool,
    blocks: AtomicU32,
    dropped: AtomicU32,
    returns: AtomicU32,
    resumes: AtomicU32,
    gaps: AtomicU32,
    percent: AtomicU32,
    record_tag: AtomicU32,
    record_until: AtomicU32,
    peaks: [AtomicU32; 2],
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Action {
    Offer,
    Status,
    Exchange,
    Close,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    action: Action,
    id: Option<String>,
    send_pcm16: Option<String>,
    read_blocks: Option<u32>,
    wait_ms: Option<u32>,
}
#[derive(Clone, Default)]
pub(crate) struct Client {
    label: Arc<Mutex<String>>,
    #[cfg(unix)]
    channel: Arc<Mutex<Option<wire::Channel>>>,
}
impl Client {
    pub(crate) fn identify(&self, name: &str) {
        if let Ok(mut label) = self.label.lock() {
            *label = name.to_string();
        }
    }
    #[cfg(unix)]
    pub(crate) fn call(&self, w: &Workspace, q: Request) -> Result<Value> {
        use base64::{Engine, engine::general_purpose::STANDARD};
        let mut slot = self
            .channel
            .lock()
            .map_err(|_| "Live connection unavailable")?;
        if q.action != Action::Exchange
            && (q.send_pcm16.is_some() || q.read_blocks.is_some() || q.wait_ms.is_some())
        {
            return Err("Only exchange accepts audio or timing parameters".into());
        }
        if q.action == Action::Offer {
            if q.id.is_some() {
                return Err("Use offer without an id".into());
            }
            let name = self
                .label
                .lock()
                .map_err(|_| "Live connection unavailable")?
                .clone();
            if name.is_empty() {
                return Err("Initialize MCP before inviting the editor".into());
            }
            if slot.as_ref().is_some_and(|s| !s.expired()) {
                return Err(
                    "An invitation or link already exists. Check status and close it first".into(),
                );
            }
            *slot = Some(wire::Channel::offer(w, &name)?);
        }
        if q.action != Action::Status && q.action != Action::Offer && q.id.is_none() {
            return Err("Specify the id returned by offer".into());
        }
        if let Some(id) = &q.id
            && !slot.as_ref().is_some_and(|session| session.id() == id)
        {
            return Err("Unknown or expired live session".into());
        }
        if q.action == Action::Close || slot.as_ref().is_some_and(wire::Channel::expired) {
            *slot = None;
            return Ok(json!({"state":"closed"}));
        }
        let Some(channel) = slot.as_mut() else {
            return Ok(json!({"state":"closed"}));
        };
        let mut result = json!({"id":channel.id(),"state":"pending","rate":RATE,"channels":2,
            "block_frames":BLOCK,"max_blocks":MAX_BLOCKS,"format":"signed PCM16 LE, interleaved stereo",
            "invite_seconds":OFFER_SECONDS,"session_seconds":MAX_SECONDS});
        if q.action == Action::Offer {
            return Ok(result);
        }
        let exchanging = q.action == Action::Exchange;
        let blocks = q.read_blocks.unwrap_or(if exchanging { 8 } else { 0 });
        let wait = q.wait_ms.unwrap_or(0);
        if blocks as usize > MAX_BLOCKS || wait > MAX_WAIT {
            return Err(format!(
                "Use read_blocks 0..{MAX_BLOCKS}, wait_ms 0..{MAX_WAIT}"
            ));
        }
        let pcm = if let Some(encoded) = q.send_pcm16 {
            if encoded.len() > (BYTES * MAX_BLOCKS).div_ceil(3) * 4 {
                return Err("PCM packet too large".into());
            }
            let bytes = STANDARD
                .decode(encoded)
                .map_err(|_| "Invalid base64 PCM data")?;
            if !bytes.len().is_multiple_of(BYTES) || bytes.len() > BYTES * MAX_BLOCKS {
                return Err(format!(
                    "Send at most {MAX_BLOCKS} complete blocks of {BYTES} bytes"
                ));
            }
            bytes
        } else {
            Vec::new()
        };
        match channel.exchange(&pcm, blocks, wait, &mut result) {
            Ok(()) => Ok(result),
            Err(error) => {
                *slot = None;
                if !exchanging {
                    return Ok(json!({"state":"closed","reason":error}));
                }
                Err(error)
            }
        }
    }
    #[cfg(not(unix))]
    pub(crate) fn call(&self, _w: &Workspace, _q: Request) -> Result<Value> {
        Err("Live audio requires local Unix IPC".into())
    }
}
#[derive(Default)]
pub(crate) struct Hub {
    #[cfg(unix)]
    session: Option<wire::Link>,
    captures: recording::Recorder,
}
impl Hub {
    #[cfg(unix)]
    pub fn pending(&self, w: &Workspace) -> Value {
        wire::pending(w)
    }
    #[cfg(not(unix))]
    pub fn pending(&self, _w: &Workspace) -> Value {
        json!([])
    }
    pub fn stop(&mut self) {
        #[cfg(unix)]
        {
            if let Some(link) = &mut self.session {
                self.captures.finish(link);
            }
            self.session = None;
        }
    }
    #[cfg(unix)]
    pub fn start(&mut self, w: &Workspace, player: &mut Player, id: &str) -> Result<Value> {
        if self.session.is_some() {
            return Err("Уже есть подключение. Завершите его перед новым сеансом".into());
        }
        let (link, device) = wire::Link::start(w, id)?;
        player.attach(device)?;
        self.session = Some(link);
        Ok(self.status())
    }
    #[cfg(not(unix))]
    pub fn start(&mut self, _: &Workspace, _: &mut Player, _: &str) -> Result<Value> {
        Err("Недоступно".into())
    }
    pub fn volume(&mut self, id: &str, value: u32) -> Result<()> {
        if value > 100 {
            return Err("Укажите уровень от 0 до 100".into());
        }
        #[cfg(unix)]
        if let Some(link) = &self.session
            && link.id == id
        {
            link.state.percent.store(value, Release);
            return Ok(());
        }
        Err("Живой обмен завершён".into())
    }
    pub fn status(&mut self) -> Value {
        #[cfg(unix)]
        if let Some(link) = &mut self.session {
            let recording = self.captures.progress(link);
            let s = &link.state;
            if s.closed.load(Acquire) {
                let error = link.reason();
                self.stop();
                return json!({"closed":true,"reason":error});
            }
            let peaks = s
                .peaks
                .each_ref()
                .map(|value| f32::from_bits(value.swap(0, Relaxed)));
            return json!({"id":link.id,"name":link.name,"ready":s.ready.load(Acquire),"recording":recording,
                "percent":s.percent.load(Relaxed),"peaks":peaks,"blocks":s.blocks.load(Acquire),
                "dropped":s.dropped.load(Relaxed),"returns":s.returns.load(Relaxed),
                "gaps":s.gaps.load(Relaxed),"resumes":s.resumes.load(Relaxed),
                "remaining":MAX_SECONDS.saturating_sub(link.opened.elapsed().as_secs())});
        }
        Value::Null
    }
}

#[cfg(all(test, unix))]
mod tests;
