//! One short-lived Unix-domain connection per user-selected invitation.
//! No path arrives over MCP. The invitation is announced through a locked
//! sidecar in the same workspace as the score. No PCM is written there.
use super::{
    Acquire, Arc, Audio, BYTES, MAX_BLOCKS, MAX_SECONDS, MAX_WAIT, Mutex, OFFER_SECONDS, Relaxed,
    Release, Result, State, Value, Workspace,
    audio::{self, Pipe, RETURN},
    json,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, DirBuilder, File, OpenOptions, TryLockError},
    io::{self, ErrorKind, Read, Write},
    os::unix::{
        fs::{DirBuilderExt, OpenOptionsExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    thread::{self, Builder, JoinHandle},
    time::{Duration, Instant},
};

const MAGIC: &[u8; 8] = b"LadaPCM2";
const IDLE: Duration = Duration::from_secs(15);
const HEADER: usize = 8;
const GONE: &str = "Клиент завершил обмен или не отвечает";
fn err(e: io::Error) -> String {
    e.to_string()
}
fn valid(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|v| v.is_ascii_hexdigit())
}
fn directory(id: &str) -> PathBuf {
    Path::new("/tmp").join(format!("lada-live-{id}"))
}
fn invitation(w: &Workspace, id: &str) -> PathBuf {
    w.root.join("live").join(format!("{id}.offer"))
}
fn random() -> Result<String> {
    use std::fmt::Write as _;
    let mut buffer = [0; 16];
    File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut buffer))
        .map_err(err)?;
    let mut text = String::with_capacity(32);
    for v in buffer {
        write!(text, "{v:02x}").unwrap();
    }
    Ok(text)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Info {
    name: String,
    proof: String,
}
fn find(w: &Workspace, id: &str) -> Option<Info> {
    if !valid(id) {
        return None;
    }
    let path = invitation(w, id);
    if !path
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= 1024)
    {
        return None;
    }
    let file = OpenOptions::new().read(true).write(true).open(&path).ok()?;
    let age = file
        .metadata()
        .ok()?
        .modified()
        .ok()?
        .elapsed()
        .unwrap_or_default();
    if age.as_secs() >= OFFER_SECONDS || !matches!(file.try_lock(), Err(TryLockError::WouldBlock)) {
        return None;
    }
    let info = serde_json::from_reader::<_, Info>(file.take(1024)).ok()?;
    (valid(&info.proof) && info.name.chars().count() <= 64).then_some(info)
}
pub(super) fn pending(w: &Workspace) -> Value {
    let Ok(items) = fs::read_dir(w.root.join("live")) else {
        return json!([]);
    };
    let mut result = Vec::new();
    for file in items.flatten().take(256) {
        let s = file.file_name();
        let Some(id) = s.to_str().and_then(|x| x.strip_suffix(".offer")) else {
            continue;
        };
        if let Some(info) = find(w, id) {
            result.push(json!({"name":info.name,"id":id}));
        }
    }
    result.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    json!(result)
}
struct Offer {
    folder: PathBuf,
    notice: Option<PathBuf>,
    lease: Option<File>,
    listener: Option<UnixListener>,
}
impl Drop for Offer {
    fn drop(&mut self) {
        self.listener = None;
        if let Some(path) = &self.notice {
            let _ = fs::remove_file(path);
        }
        let _ = fs::remove_file(self.folder.join("pcm"));
        let _ = fs::remove_dir(&self.folder);
    }
}
pub(super) struct Channel {
    id: String,
    proof: String,
    offer: Option<Offer>,
    socket: Option<UnixStream>,
    changed: Instant,
}
impl Channel {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn expired(&self) -> bool {
        self.changed.elapsed().as_secs()
            >= if self.offer.is_some() {
                OFFER_SECONDS
            } else {
                MAX_SECONDS
            }
    }
    pub fn offer(w: &Workspace, name: &str) -> Result<Self> {
        let id = random()?;
        let proof = random()?;
        let folder = directory(&id);
        DirBuilder::new().mode(0o700).create(&folder).map_err(err)?;
        let mut offer = Offer {
            folder,
            notice: None,
            lease: None,
            listener: None,
        };
        let listener = UnixListener::bind(offer.folder.join("pcm")).map_err(err)?;
        listener.set_nonblocking(true).map_err(err)?;
        offer.listener = Some(listener);
        let path = invitation(w, &id);
        let mut lease = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&path)
            .map_err(err)?;
        offer.notice = Some(path);
        lease.lock().map_err(err)?;
        let info = Info {
            name: name.to_string(),
            proof: proof.clone(),
        };
        serde_json::to_writer(&mut lease, &info).map_err(|e| e.to_string())?;
        offer.lease = Some(lease);
        Ok(Self {
            id,
            proof,
            offer: Some(offer),
            socket: None,
            changed: Instant::now(),
        })
    }
    fn accept(&mut self) -> Result<bool> {
        let Some(offer) = &self.offer else {
            return Ok(true);
        };
        let (mut client, _) = match offer.listener.as_ref().unwrap().accept() {
            Ok(c) => c,
            Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(false),
            Err(e) => return Err(err(e)),
        };
        client.set_nonblocking(false).map_err(err)?;
        let timeout = Some(Duration::from_millis(800));
        client.set_read_timeout(timeout).map_err(err)?;
        client.set_write_timeout(timeout).map_err(err)?;
        let mut hello = [0; 40];
        client.read_exact(&mut hello).map_err(err)?;
        if &hello[..8] != MAGIC || &hello[8..] != self.proof.as_bytes() {
            return Err("Wrong audio handshake".into());
        }
        client.write_all(MAGIC).map_err(err)?;
        self.offer = None;
        self.changed = Instant::now();
        self.socket = Some(client);
        Ok(true)
    }
    pub fn exchange(
        &mut self,
        pcm: &[u8],
        read_blocks: u32,
        wait_ms: u32,
        result: &mut Value,
    ) -> Result<()> {
        if !self.accept()? {
            return Ok(());
        }
        let stream = self.socket.as_mut().unwrap();
        let mut packet = Vec::with_capacity(12 + pcm.len());
        for v in [(pcm.len() / BYTES) as u32, read_blocks, wait_ms] {
            packet.extend(v.to_le_bytes());
        }
        packet.extend_from_slice(pcm);
        stream.write_all(&packet).map_err(err)?;
        let mut response = [0; HEADER * 4];
        stream.read_exact(&mut response).map_err(err)?;
        let [accepted, n, free, backlog, dropped, sent, received, gaps] = response
            .as_chunks::<4>()
            .0
            .first_chunk::<HEADER>()
            .unwrap()
            .map(u32::from_le_bytes);
        if accepted > packet.len() as u32 / BYTES as u32 || n > read_blocks || free > RETURN as u32
        {
            return Err("Bad audio block count".into());
        }
        let mut pcm = Vec::with_capacity(n as usize * BYTES);
        let mut indices = Vec::with_capacity(n as usize);
        let mut song_frames = Vec::with_capacity(n as usize);
        let mut song_ticks = Vec::with_capacity(n as usize);
        let mut block = [0; 12 + BYTES];
        for _ in 0..n {
            stream.read_exact(&mut block).map_err(err)?;
            let value = |k: usize| u32::from_le_bytes(block[k..k + 4].try_into().unwrap());
            indices.push(value(0));
            let (frame, tick) = (value(4), value(8));
            song_frames.push((frame != u32::MAX).then_some(frame));
            song_ticks.push((tick != u32::MAX).then_some(tick));
            pcm.extend_from_slice(&block[12..]);
        }
        result["state"] = json!("open");
        result["accepted_blocks"] = json!(accepted);
        result["return_space"] = json!(free);
        result["queued_capture"] = json!(backlog);
        result["capture_dropped"] = json!(dropped);
        result["captured"] = json!(sent);
        result["played_return"] = json!(received);
        result["return_stops"] = json!(gaps);
        result["indices"] = json!(indices);
        result["song_frames"] = json!(song_frames);
        result["song_ticks"] = json!(song_ticks);
        if !pcm.is_empty() {
            result["pcm16"] = json!(STANDARD.encode(pcm));
        }
        Ok(())
    }
}

pub(super) struct Link {
    pub id: String,
    pub name: String,
    pub state: Arc<State>,
    pub opened: Instant,
    pub recorded: rtrb::Consumer<super::recording::Chunk>,
    worker: Option<JoinHandle<()>>,
    reason: Arc<Mutex<String>>,
}
impl Link {
    pub fn start(w: &Workspace, id: &str) -> Result<(Self, Box<Audio>)> {
        let info = find(w, id).ok_or("Приглашение устарело или относится к другой сессии")?;
        let state = Arc::new(State::default());
        state.percent.store(40, Release);
        let (device, pipe, recorded) = audio::pair(&state);
        let reason = Arc::new(Mutex::new(String::new()));
        let status = reason.clone();
        let worker_state = state.clone();
        let opened = Instant::now();
        let path = directory(id).join("pcm");
        let worker = Builder::new()
            .name("Lada PCM".into())
            .spawn(move || {
                let result = serve(path, &info.proof, pipe, &worker_state, opened);
                if let Err(message) = result
                    && let Ok(mut last) = status.lock()
                {
                    *last = message;
                }
                worker_state.closed.store(true, Release);
            })
            .map_err(err)?;
        Ok((
            Self {
                id: id.into(),
                name: info.name,
                state,
                opened,
                recorded,
                reason,
                worker: Some(worker),
            },
            device,
        ))
    }
    pub fn reason(&self) -> String {
        self.reason
            .lock()
            .map(|message| message.clone())
            .unwrap_or_default()
    }
}
impl Drop for Link {
    fn drop(&mut self) {
        self.state.closed.store(true, Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn check(s: &State, start: Instant) -> Result<()> {
    if s.closed.load(Acquire) {
        return Err("Обмен остановлен".into());
    }
    if start.elapsed().as_secs() >= MAX_SECONDS {
        return Err("Завершены 15 минут живого обмена".into());
    }
    Ok(())
}
fn receive(stream: &mut UnixStream, mut data: &mut [u8], s: &State, start: Instant) -> Result<()> {
    let when = Instant::now();
    while !data.is_empty() {
        check(s, start)?;
        if when.elapsed() > IDLE {
            return Err(GONE.into());
        }
        match stream.read(data) {
            Ok(0) => return Err(GONE.into()),
            Ok(n) => data = &mut data[n..],
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) => {}
            Err(_) => return Err(GONE.into()),
        }
    }
    Ok(())
}

fn serve(path: PathBuf, proof: &str, mut pipe: Pipe, state: &State, opened: Instant) -> Result<()> {
    let mut stream =
        UnixStream::connect(path).map_err(|_| "Не удалось подключиться к локальному клиенту")?;
    stream
        .set_read_timeout(Some(Duration::from_millis(40)))
        .map_err(err)?;
    stream
        .set_write_timeout(Some(Duration::from_millis(200)))
        .map_err(err)?;
    stream
        .write_all(MAGIC)
        .and_then(|_| stream.write_all(proof.as_bytes()))
        .map_err(err)?;
    let mut hello = [0; 8];
    receive(&mut stream, &mut hello, state, opened)?;
    if &hello != MAGIC {
        return Err("Клиент не подтвердил сеанс".into());
    }
    state.ready.store(true, Release);
    let mut payload = vec![0; BYTES * MAX_BLOCKS];
    let mut response = Vec::with_capacity(HEADER * 4 + (BYTES + 12) * MAX_BLOCKS);
    loop {
        let mut request = [0; 12];
        receive(&mut stream, &mut request, state, opened)?;
        let [count, wanted, wait_ms] = request
            .as_chunks::<4>()
            .0
            .first_chunk::<3>()
            .unwrap()
            .map(u32::from_le_bytes);
        if count as usize > MAX_BLOCKS || wanted as usize > MAX_BLOCKS || wait_ms > MAX_WAIT {
            return Err("Недопустимый размер звукового блока".into());
        }
        let bytes = &mut payload[..count as usize * BYTES];
        receive(&mut stream, bytes, state, opened)?;
        let mut accepted = 0;
        for data in bytes.as_chunks::<BYTES>().0 {
            if pipe.send.push(*data).is_err() {
                break;
            }
            accepted += 1;
        }
        let start = Instant::now();
        let wait = Duration::from_millis(wait_ms as u64);
        while pipe.collect.slots() < wanted as usize && start.elapsed() < wait {
            check(state, opened)?;
            thread::sleep(Duration::from_millis(1));
        }
        check(state, opened)?;
        let n = pipe.collect.slots().min(wanted as usize);
        response.clear();
        let fields: [u32; HEADER] = [
            accepted,
            n as u32,
            pipe.send.slots() as u32,
            (pipe.collect.slots() - n) as u32,
            state.dropped.load(Relaxed),
            state.blocks.load(Acquire),
            state.returns.load(Relaxed),
            state.gaps.load(Relaxed),
        ];
        for field in fields {
            response.extend(field.to_le_bytes());
        }
        for _ in 0..n {
            let packet = pipe.collect.pop().map_err(|_| "Нарушена очередь звука")?;
            response.extend(packet.index.to_le_bytes());
            response.extend(packet.frame.to_le_bytes());
            response.extend(packet.tick.to_le_bytes());
            response.extend(packet.data);
        }
        stream.write_all(&response).map_err(|_| GONE)?;
    }
}
