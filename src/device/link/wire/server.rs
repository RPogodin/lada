//! Driven by the editor's activity timer. No worker survives detach. Each
//! tick handles at most one small message and never waits on the client.
use super::*;
use crate::device::audio::Control;
use std::{
    fs::{DirBuilder, File},
    os::unix::{
        fs::{DirBuilderExt, OpenOptionsExt},
        net::UnixListener,
    },
    time::Instant,
};
fn random() -> io::Result<String> {
    let mut buffer = [0; 16];
    File::open("/dev/urandom")?.read_exact(&mut buffer)?;
    Ok(format!("{:032x}", u128::from_be_bytes(buffer)))
}
struct Lease {
    folder: PathBuf,
    notice: Option<(PathBuf, File)>,
}
impl Drop for Lease {
    fn drop(&mut self) {
        if let Some((path, _)) = self.notice.as_ref() {
            let _ = fs::remove_file(path);
        }
        let _ = fs::remove_file(self.folder.join("patch"));
        let _ = fs::remove_dir(&self.folder);
    }
}
pub(crate) struct Server {
    id: String,
    proof: String,
    listener: UnixListener,
    peer: Option<Peer>,
    pending: Vec<Program>,
    _lease: Lease,
}
impl Server {
    pub fn start(kind: Kind) -> Result<Self> {
        Self::listen(kind, &root()?).map_err(|e| e.to_string())
    }
    fn listen(kind: Kind, root: &Path) -> io::Result<Self> {
        let id = random()?;
        let proof = random()?;
        let path = folder(&id);
        DirBuilder::new().mode(0o700).create(&path)?;
        let mut lease = Lease {
            folder: path,
            notice: None,
        };
        let listener = UnixListener::bind(lease.folder.join("patch"))?;
        listener.set_nonblocking(true)?;
        DirBuilder::new().mode(0o700).recursive(true).create(root)?;
        if !root.symlink_metadata()?.is_dir() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let notice = root.join(format!("{id}.link"));
        let file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&notice)?;
        lease.notice = Some((notice, file));
        let file = &mut lease.notice.as_mut().unwrap().1;
        file.try_lock()?;
        serde_json::to_writer(
            file,
            &Info {
                proof: proof.clone(),
                kind,
            },
        )?;
        Ok(Self {
            id,
            proof,
            listener,
            peer: None,
            pending: Vec::new(),
            _lease: lease,
        })
    }
    pub fn code(&self) -> &str {
        &self.id[..6]
    }
    pub fn pending(&self) -> &[Program] {
        &self.pending
    }
    pub fn dismiss(&mut self) {
        self.pending.clear();
    }
    fn reply(&mut self, c: &Control, q: Request) -> Result<Option<Snapshot>> {
        if q.proof != self.proof {
            return Err(CLOSED.into());
        }
        match q.command {
            Command::Capture => Ok(Some(Snapshot {
                revision: c.revision,
                program: c.snapshot(),
                from_track: c.from_track,
                bpm: c.bpm(),
                phrase: if c.kind == Kind::Rift {
                    c.profile().ok()
                } else {
                    None
                },
            })),
            Command::Propose { revision, drafts } => {
                if revision != c.revision {
                    return Err("The musician changed the sound. Capture again.".into());
                }
                if !self.pending.is_empty() {
                    return Err("Wait for the musician to finish the current comparison.".into());
                }
                if !(1..=2).contains(&drafts.len()) {
                    return Err("Send one sound or two alternatives.".into());
                }
                for d in &drafts {
                    if d.check()? != c.kind {
                        return Err("The sound belongs to a different instrument.".into());
                    }
                }
                // Do not allow the sender to propose tuning, output or bypass changes.
                self.pending = drafts
                    .into_iter()
                    .map(|d| Program {
                        name: d.name,
                        rift: d.rift,
                        wave: d.wave,
                        ..c.snapshot()
                    })
                    .collect();
                Ok(None)
            }
        }
    }
    pub(in crate::device) fn poll(&mut self, c: &Control) {
        let Some(mut peer) = self
            .peer
            .take()
            .or_else(|| Peer::accept(&self.listener).ok())
        else {
            return;
        };
        if peer.since.elapsed() > WAIT {
            return;
        }
        if peer.output.is_empty() {
            match peer.request() {
                Ok(Some(req)) => {
                    let Ok(bytes) = encode(&self.reply(c, req)) else {
                        return;
                    };
                    peer.output = bytes;
                }
                Ok(None) => {
                    self.peer = Some(peer);
                    return;
                }
                Err(_) => return,
            }
        }
        if peer.more().unwrap_or(false) {
            self.peer = Some(peer)
        }
    }
}

struct Peer {
    socket: UnixStream,
    input: Vec<u8>,
    output: Vec<u8>,
    sent: usize,
    since: Instant,
}
impl Peer {
    fn accept(listener: &UnixListener) -> io::Result<Self> {
        let (socket, _) = listener.accept()?;
        socket.set_nonblocking(true)?;
        Ok(Self {
            socket,
            input: Vec::new(),
            output: Vec::new(),
            sent: 0,
            since: Instant::now(),
        })
    }
    fn request(&mut self) -> io::Result<Option<Request>> {
        let mut buf = [0; 8192];
        loop {
            if self.input.len() >= 4 {
                let n = size(&self.input)? + 4;
                if self.input.len() >= n {
                    if n != self.input.len() {
                        return Err(io::ErrorKind::InvalidData.into());
                    }
                    return Ok(Some(serde_json::from_slice(&self.input[4..])?));
                }
            }
            match self.socket.read(&mut buf) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => self.input.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(None),
                Err(e) => return Err(e),
            }
        }
    }
    fn more(&mut self) -> io::Result<bool> {
        match self.socket.write(&self.output[self.sent..]) {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(true),
            Err(e) => Err(e),
            Ok(n) => {
                self.sent += n;
                Ok(n > 0 && self.sent < self.output.len())
            }
        }
    }
}

#[cfg(test)]
mod tests;
