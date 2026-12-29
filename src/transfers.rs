//! Independent, session-local directions over the MCP pipe. The reader drives
//! synthesis in bounded blocks. Slow readers never queue new audio in the
//! desktop's playback thread. No system audio or microphone is accessed.
use crate::{
    Result,
    bank::RATE,
    bridge,
    synth::{Cache, Region, Render},
    wav,
    workspace::{Workspace, unique},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

const BLOCK: usize = 256 * 1024;
const TTL: Duration = Duration::from_secs(900);
const CLOSED: &str = "Передача закрыта или принадлежит другому подключению. Проверьте status";

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, tag = "action", rename_all = "snake_case")]
pub(crate) enum Command {
    Begin {
        file: String,
        total_bytes: usize,
        request_id: Option<String>,
    },
    Push {
        id: String,
        offset: usize,
        chunk_base64: String,
    },
    Finish {
        id: String,
    },
    Render {
        revision: u64,
        draft_id: Option<String>,
        track: Option<u32>,
        from: Option<u32>,
        to: Option<u32>,
    },
    Read {
        id: String,
        offset: usize,
        count: Option<usize>,
    },
    Close {
        id: String,
    },
    Status,
}

struct Port<T> {
    id: String,
    last: Instant,
    meta: Value,
    total: usize,
    bytes: Vec<u8>,
    direction: T,
}
struct In {
    file: String,
    request_id: Option<String>,
}
struct Out {
    renderer: Option<Box<Render>>,
    sent: usize,
}
impl<T> Port<T> {
    fn info(&self, offset: usize) -> Value {
        let mut v = self.meta.clone();
        v["id"] = json!(self.id);
        v["total_bytes"] = json!(self.total);
        v["next_offset"] = json!(offset);
        v["max_chunk_bytes"] = json!(BLOCK);
        v["complete"] = json!(offset == self.total);
        v
    }
}
#[derive(Clone, Default)]
pub(crate) struct Transfers {
    incoming: Arc<Mutex<Option<Port<In>>>>,
    outgoing: Arc<Mutex<Option<Port<Out>>>>,
}
fn slot<T>(port: &Mutex<Option<Port<T>>>) -> Result<MutexGuard<'_, Option<Port<T>>>> {
    let mut slot = port.lock().map_err(|_| "Ошибка передачи звука")?;
    if slot.as_ref().is_some_and(|p| p.last.elapsed() >= TTL) {
        *slot = None;
    }
    Ok(slot)
}
fn get<'a, T>(port: &'a mut Option<Port<T>>, id: &str) -> Result<&'a mut Port<T>> {
    port.as_mut()
        .filter(|v| v.id == id)
        .ok_or_else(|| CLOSED.into())
}
fn close<T>(port: &Mutex<Option<Port<T>>>, id: &str) -> Result<bool> {
    let mut s = slot(port)?;
    if s.as_ref().is_some_and(|v| v.id == id) {
        *s = None;
        return Ok(true);
    }
    Ok(false)
}
impl Port<In> {
    fn push(&mut self, offset: usize, encoded: String) -> Result<Value> {
        if encoded.is_empty() || encoded.len() > BLOCK.div_ceil(3) * 4 {
            return Err("Размер блока WAV от 1 байта до 256 КиБ".into());
        }
        let block = STANDARD
            .decode(encoded)
            .map_err(|_| "Нужен стандартный base64")?;
        let end = offset.saturating_add(block.len());
        if block.is_empty() || block.len() > BLOCK || end > self.total {
            return Err("Блок выходит за границы передачи".into());
        }
        if offset == self.bytes.len() {
            self.bytes.extend_from_slice(&block);
        } else if self.bytes.get(offset..end) != Some(&block) {
            return Err(format!(
                "Ожидается смещение {}. Повторять можно только идентичный блок",
                self.bytes.len()
            ));
        }
        self.last = Instant::now();
        Ok(self.info(self.bytes.len()))
    }
}
impl Port<Out> {
    fn read(&mut self, offset: usize, count: usize, cancelled: &dyn Fn() -> bool) -> Result<Value> {
        if count == 0 || count > BLOCK || offset > self.direction.sent || offset >= self.total {
            return Err(format!(
                "Проверьте размер блока (1..{BLOCK}) и смещение (следующее {})",
                self.direction.sent
            ));
        }
        let end = (offset + count).min(self.total);
        if let Some(renderer) = self.direction.renderer.as_mut() {
            let frames = end.saturating_sub(self.bytes.len()).div_ceil(6);
            self.bytes.reserve(frames * 6);
            for i in 0..frames {
                if i % 1024 == 0 && cancelled() {
                    return Err("Чтение отменено".into());
                }
                let [l, r] = renderer.frame();
                self.bytes.extend(wav::pcm24(l));
                self.bytes.extend(wav::pcm24(r));
            }
            if self.bytes.len() == self.total {
                // Drop all synthesis tables and samples once the last frame exists.
                self.direction.renderer = None;
            }
        }
        self.direction.sent = self.direction.sent.max(end);
        self.last = Instant::now();
        let data = STANDARD.encode(&self.bytes[offset..end]);
        Ok(
            json!({"id":self.id,"offset":offset,"next_offset":end,"total_bytes":self.total,
         "complete":end==self.total,"chunk_base64":data}),
        )
    }
}

pub(crate) fn exchange(w: &Workspace, cmd: Command, cancelled: &dyn Fn() -> bool) -> Result<Value> {
    let t = &w.transfers;
    if cancelled() {
        return Err("Передача отменена".into());
    }
    match cmd {
        Command::Begin {
            file,
            total_bytes,
            request_id,
        } => {
            if !(44..=wav::MAX_BYTES).contains(&total_bytes) {
                return Err("Нужен WAV до 80 МиБ".into());
            }
            bridge::destination(w, &file, request_id.as_deref())?;
            let mut s = slot(&t.incoming)?;
            if s.is_some() {
                return Err(
                    "Уже есть входящая передача. Завершите её через finish или close".into(),
                );
            }
            let input = Port {
                id: unique(),
                last: Instant::now(),
                meta: json!({"direction":"in","file":file,"request_id":request_id}),
                total: total_bytes,
                bytes: Vec::new(),
                direction: In { file, request_id },
            };
            let info = input.info(0);
            *s = Some(input);
            Ok(info)
        }
        Command::Push {
            id,
            offset,
            chunk_base64,
        } => {
            let mut s = slot(&t.incoming)?;
            get(&mut s, &id)?.push(offset, chunk_base64)
        }
        Command::Finish { id } => {
            let input = {
                let mut s = slot(&t.incoming)?;
                let saved = get(&mut s, &id)?;
                if saved.bytes.len() != saved.total {
                    return Err(format!(
                        "Получено {} из {} байт",
                        saved.bytes.len(),
                        saved.total
                    ));
                }
                s.take().ok_or(CLOSED)?
            };
            let mut res = bridge::deliver_bytes(
                w,
                &input.direction.file,
                input.direction.request_id.as_deref(),
                &input.bytes,
                cancelled,
            )?;
            res["id"] = json!(id);
            Ok(res)
        }
        Command::Render {
            revision,
            draft_id,
            track,
            from,
            to,
        } => {
            if slot(&t.outgoing)?.is_some() {
                return Err("Сначала закройте исходящий рендер через close".into());
            }
            let doc = w.read()?;
            doc.check(revision)?;
            let project = if let Some(id) = draft_id.as_deref() {
                w.drafts
                    .candidate(revision, &doc.project, Some(id), vec![])?
            } else {
                doc.project
            };
            let from = from.unwrap_or(0);
            let to = to.unwrap_or_else(|| project.length());
            if from >= to || to > project.length() || project.seconds_between(from, to) > 180.00001
            {
                return Err("Укажите фрагмент проекта длиной до 180 секунд".into());
            }
            let region = Region {
                from,
                to: Some(to),
                track,
                looping: false,
            };
            let render = Render::new(&project, region, &mut Cache::default(), &|s| w.audio(s))?;
            let frames = render.frames() as u32;
            let mut header = Vec::new();
            wav::header(&mut header, frames, 2, 24, RATE).map_err(|e| e.to_string())?;
            let output = Port {
                id: unique(),
                last: Instant::now(),
                total: header.len() + frames as usize * 6,
                bytes: header,
                meta: json!({"direction":"out","revision":revision,"draft_id":draft_id,"track":track,
                    "from":from,"to":to,"sample_rate":RATE,"bits":24,"channels":2,"frames":frames,
                    "seconds_with_tail":frames as f64/RATE as f64,"committed":false}),
                direction: Out {
                    renderer: Some(Box::new(render)),
                    sent: 0,
                },
            };
            let mut s = slot(&t.outgoing)?;
            if s.is_some() || cancelled() {
                return Err("Рендер занят или отменён".into());
            }
            let info = output.info(0);
            *s = Some(output);
            Ok(info)
        }
        Command::Read { id, offset, count } => {
            let mut s = slot(&t.outgoing)?;
            get(&mut s, &id)?.read(offset, count.unwrap_or(BLOCK), cancelled)
        }
        Command::Close { id } => {
            if close(&t.incoming, &id)? || close(&t.outgoing, &id)? {
                Ok(json!({"id":id,"closed":true}))
            } else {
                Err(CLOSED.into())
            }
        }
        Command::Status => {
            let incoming = slot(&t.incoming)?.as_ref().map(|p| p.info(p.bytes.len()));
            let outgoing = slot(&t.outgoing)?
                .as_ref()
                .map(|p| p.info(p.direction.sent));
            Ok(
                json!({"incoming":incoming,"outgoing":outgoing,"idle_seconds":TTL.as_secs(),
                "max_chunk_bytes":BLOCK,"max_upload_bytes":wav::MAX_BYTES,"max_seconds":180}),
            )
        }
    }
}
