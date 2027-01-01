use super::{Instance, Kind, Program, Result, Snapshot};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions, TryLockError},
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    time::Duration,
};
#[cfg(feature = "plugin")]
mod server;
#[cfg(feature = "plugin")]
pub(crate) use server::Server;

// Even a pair of Wave programs with four full tables fits in 32 KiB.
const MAX: usize = 64 * 1024;
const WAIT: Duration = Duration::from_secs(3);
const CLOSED: &str = "Open the instrument window and enable MCP. Use vst_list again.";
const TIMEOUT: &str = "The instrument did not respond. Keep its window open and try again.";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Info {
    kind: Kind,
    proof: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    proof: String,
    command: Command,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Command {
    Capture,
    Propose { revision: u64, drafts: Vec<Program> },
}

fn folder(id: &str) -> PathBuf {
    Path::new("/tmp").join(format!("lada-vst-{id}"))
}
fn valid(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|v| v.is_ascii_hexdigit())
}
fn root() -> Result<PathBuf> {
    Ok(crate::workspace::home()?.join("vst-links"))
}
fn encode(v: &impl Serialize) -> Result<Vec<u8>> {
    let mut bytes = vec![0; 4];
    serde_json::to_writer(&mut bytes, v).map_err(|e| e.to_string())?;
    let len = bytes.len() - 4;
    if len > MAX {
        return Err("Instrument data is too large.".into());
    }
    bytes[..4].copy_from_slice(&(len as u32).to_be_bytes());
    Ok(bytes)
}
fn size(head: &[u8]) -> io::Result<usize> {
    let n = u32::from_be_bytes(head[..4].try_into().unwrap()) as usize;
    if !(1..=MAX).contains(&n) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(n)
}

#[derive(Clone)]
pub(crate) struct Client(Option<PathBuf>);
impl Default for Client {
    fn default() -> Self {
        Self(root().ok())
    }
}
impl Client {
    fn find(&self, id: &str) -> Option<Info> {
        if !valid(id) {
            return None;
        }
        let path = self.0.as_ref()?.join(format!("{id}.link"));
        let m = path.symlink_metadata().ok()?;
        if !m.is_file() || m.len() > 256 {
            return None;
        }
        let file = OpenOptions::new().read(true).write(true).open(path).ok()?;
        if !matches!(file.try_lock(), Err(TryLockError::WouldBlock)) {
            return None;
        }
        let info: Info = serde_json::from_reader(file.take(256)).ok()?;
        valid(&info.proof).then_some(info)
    }
    pub fn list(&self) -> Vec<Instance> {
        let Some(items) = self.0.as_ref().and_then(|root| fs::read_dir(root).ok()) else {
            return Vec::new();
        };
        let mut result = vec![];
        for item in items.flatten().take(1024) {
            let name = item.file_name();
            if let Some(id) = name.to_str().and_then(|s| s.strip_suffix(".link"))
                && let Some(info) = self.find(id)
            {
                result.push(Instance {
                    instance: id.into(),
                    code: id[..6].to_string(),
                    kind: info.kind,
                });
            }
        }
        result.sort_by(|a, b| a.instance.cmp(&b.instance));
        result
    }
    pub fn open(&self, id: &str) -> bool {
        self.find(id).is_some()
    }
    fn call(&self, id: &str, command: Command) -> Result<Option<Snapshot>> {
        let info = self.find(id).ok_or(CLOSED)?;
        let mut socket = UnixStream::connect(folder(id).join("patch")).map_err(|_| CLOSED)?;
        let bytes = encode(&Request {
            proof: info.proof,
            command,
        })?;
        let mut head = [0; 4];
        socket
            .set_read_timeout(Some(WAIT))
            .and_then(|_| socket.set_write_timeout(Some(WAIT)))
            .and_then(|_| socket.write_all(&bytes))
            .and_then(|_| socket.read_exact(&mut head))
            .map_err(|_| TIMEOUT)?;
        let mut data = vec![0; size(&head).map_err(|_| CLOSED)?];
        socket.read_exact(&mut data).map_err(|_| TIMEOUT)?;
        let response: Result<Option<Snapshot>> =
            serde_json::from_slice(&data).map_err(|_| CLOSED)?;
        let value = response?;
        if let Some(s) = &value
            && (s.program.check()? != info.kind || !(20.0..=400.0).contains(&s.bpm))
        {
            return Err(CLOSED.into());
        }
        Ok(value)
    }
    pub fn capture(&self, id: &str) -> Result<Snapshot> {
        self.call(id, Command::Capture)?.ok_or(CLOSED.into())
    }
    pub fn propose(&self, id: &str, revision: u64, drafts: Vec<Program>) -> Result<()> {
        self.call(id, Command::Propose { revision, drafts })?;
        Ok(())
    }
}
