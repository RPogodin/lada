//! A capability for one instrument editor. The plug-in accepts a capture
//! or queues a proposal for the musician. There is no remote apply, key,
//! transport, general GUI RPC, path or score operation in this protocol.
use super::{Kind, Program};
use crate::{Result, rift::Profile};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Snapshot {
    pub revision: u64,
    #[serde(default)]
    pub from_track: bool,
    pub program: Program,
    pub bpm: f32,
    pub phrase: Option<Profile>,
}
#[derive(Serialize)]
pub(crate) struct Instance {
    pub instance: String,
    pub code: String,
    pub kind: Kind,
}

#[cfg(unix)]
mod wire;
#[cfg(unix)]
pub(crate) use wire::Client;
#[cfg(all(unix, feature = "plugin"))]
pub(crate) use wire::Server;

#[cfg(not(unix))]
#[derive(Default, Clone)]
pub(crate) struct Client;
#[cfg(not(unix))]
impl Client {
    pub fn list(&self) -> Vec<Instance> {
        Vec::new()
    }
    pub fn open(&self, _: &str) -> bool {
        false
    }
    pub fn capture(&self, _: &str) -> Result<Snapshot> {
        Err("VST links need a local Unix session.".into())
    }
    pub fn propose(&self, _: &str, _: u64, _: Vec<Program>) -> Result<()> {
        Err("VST links need a local Unix session.".into())
    }
}
#[cfg(all(not(unix), feature = "plugin"))]
pub(crate) struct Server;
#[cfg(all(not(unix), feature = "plugin"))]
impl Server {
    pub fn start(_: Kind) -> Result<Self> {
        Err("VST links need a local Unix session.".into())
    }
    pub fn code(&self) -> &str {
        ""
    }
    pub(in crate::device) fn poll(&mut self, _: &super::audio::Control) {}
    pub fn pending(&self) -> &[Program] {
        &[]
    }
    pub fn dismiss(&mut self) {}
}
