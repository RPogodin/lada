//! Explicit human capture of the return channel, independent of the client
//! stream and fader. Only completed blocks make it to disk, in source PCM16.
//! Reserve 30 s at connection time so even a busy GUI can't stall CoreAudio.
use super::{Hub, Result, Value, Workspace};
pub(super) const LIMIT: u32 = 30 * crate::bank::RATE / super::BLOCK as u32;
pub(super) struct Chunk {
    pub tag: u32,
    pub index: u32,
    pub tick: u32,
    pub data: super::audio::Pcm,
}
#[cfg(unix)]
use super::{Acquire, BLOCK, BYTES, RATE, Release, json, wire::Link};
#[cfg(unix)]
use crate::{wav, workspace};
#[cfg(unix)]
struct Pending {
    tag: u32,
    from: u32,
    stem: String,
    path: std::path::PathBuf,
}
#[cfg(unix)]
struct Take {
    file: Pending,
    report: Value,
    audio: Vec<u8>,
}
#[derive(Default)]
pub(super) struct Recorder {
    #[cfg(unix)]
    serial: u32,
    #[cfg(unix)]
    armed: Option<Pending>,
    #[cfg(unix)]
    retry: Option<Take>,
    last: Value,
}
#[cfg(unix)]
fn seconds(blocks: u32) -> f64 {
    blocks as f64 * BLOCK as f64 / RATE as f64
}

#[cfg(unix)]
impl Recorder {
    fn start(&mut self, w: &Workspace, link: &mut Link) -> Result<()> {
        if self.armed.is_some() {
            return Err("Уже идёт запись ответа".into());
        }
        if self.retry.is_some() {
            return Err("Сначала сохраните или отмените предыдущую запись".into());
        }
        if !link.state.ready.load(Acquire) || link.state.closed.load(Acquire) {
            return Err("Дождитесь подключения программы".into());
        }
        let stem = format!(
            "{}-{}",
            crate::language::label("Ответ"),
            &workspace::unique()[12..]
        );
        let path = w.child("inbox", &stem, "wav")?;
        while link.recorded.pop().is_ok() {}
        self.serial = self.serial.wrapping_add(1).max(1);
        let from = link.state.blocks.load(Acquire);
        self.armed = Some(Pending {
            tag: self.serial,
            from,
            stem,
            path,
        });
        link.state.record_until.store(from + LIMIT, Release);
        link.state.record_tag.store(self.serial, Release);
        Ok(())
    }
    pub(super) fn progress(&mut self, link: &mut Link) -> Value {
        let Some(pending) = &self.armed else {
            return Value::Null;
        };
        let count = link.state.blocks.load(Acquire).saturating_sub(pending.from);
        if count >= LIMIT {
            self.finish(link);
            return Value::Null;
        }
        json!({"tag":pending.tag,"elapsed":seconds(count),"max_seconds":seconds(LIMIT),"blocks":link.recorded.slots()})
    }
    fn cancel(&mut self, link: &mut Link) {
        link.state.record_tag.store(0, Release);
        self.armed = None;
        while link.recorded.pop().is_ok() {}
    }
    pub(super) fn finish(&mut self, link: &mut Link) {
        let Some(file) = self.armed.take() else {
            return;
        };
        link.state.record_tag.store(0, Release);
        let mut bytes = Vec::with_capacity(link.recorded.slots() * BYTES);
        let (mut first, mut tick, mut included) = (None, None, 0u32);
        while let Ok(block) = link.recorded.pop() {
            if block.tag != file.tag || !(file.from..file.from + LIMIT).contains(&block.index) {
                continue;
            }
            if first.is_none() {
                tick = (block.tick != u32::MAX).then_some(block.tick);
            }
            let distance = block.index - *first.get_or_insert(block.index);
            // The ring only contains frames supplied by the program. Preserve
            // pauses between packets exactly, omitting empty edges.
            bytes.resize(distance as usize * BYTES, 0);
            bytes.extend_from_slice(&block.data);
            included += 1;
        }
        let blocks = (bytes.len() / BYTES) as u32;
        let mut report = json!({"name":file.stem,"saved":false,"first_block":first,"first_tick":tick,"blocks":blocks,
            "gap_blocks":blocks-included,"seconds":seconds(blocks)});
        if blocks < 2 || !bytes.iter().any(|b| *b != 0) {
            report["error"] = json!("Нет звука от клиента или запись короче 10 мс");
            self.last = report;
            return;
        }
        self.save(Take {
            file,
            report,
            audio: bytes,
        });
    }
    fn save(&mut self, take: Take) {
        use std::io::Write;
        let path = &take.file.path;
        let result = if path.parent().is_some_and(|p| p.is_symlink()) {
            Err("Папка входящих не должна быть ссылкой".to_string())
        } else {
            workspace::atomic_output(path, false, |f| {
                wav::header(f, (take.audio.len() / 4) as u32, 2, 16, RATE)
                    .and_then(|_| f.write_all(&take.audio))
                    .map_err(|e| e.to_string())
            })
        };
        self.last = take.report.clone();
        match result {
            Ok(()) => self.last["saved"] = json!(true),
            Err(e) => {
                self.last["error"] = json!(format!("Не удалось записать WAV. {e}"));
                self.last["retry"] = json!(true);
                self.retry = Some(take);
            }
        }
    }
}

impl Hub {
    pub fn last_recording(&self) -> Value {
        self.captures.last.clone()
    }
    #[cfg(unix)]
    pub fn record(&mut self, w: &Workspace, q: &Value) -> Result<Value> {
        let action = q["action"].as_str().unwrap_or("");
        if matches!(action, "retry" | "discard") {
            if self.captures.retry.is_none() || q["name"] != self.captures.last["name"] {
                return Err("Нет несохранённого ответа с таким именем".into());
            }
            if let Some(take) = self.captures.retry.take() {
                if action == "retry" {
                    self.captures.save(take)
                } else {
                    self.captures.last = Value::Null;
                }
            }
        } else {
            let link = self
                .session
                .as_mut()
                .filter(|v| q["id"] == v.id)
                .ok_or("Сеанс живого обмена завершён")?;
            if action == "start" {
                self.captures.start(w, link)?;
            } else {
                let tag = self.captures.armed.as_ref().map(|f| f.tag as u64);
                if tag.is_none() || q["tag"].as_u64() != tag {
                    return Err("Запись уже остановлена".into());
                }
                match action {
                    "finish" => self.captures.finish(link),
                    "cancel" => self.captures.cancel(link),
                    _ => return Err("Неизвестная команда записи".into()),
                }
            }
        }
        Ok(json!({"active":self.status(),"recent":self.last_recording()}))
    }
    #[cfg(not(unix))]
    pub fn record(&mut self, _: &Workspace, _: &Value) -> Result<Value> {
        Err("Недоступно".into())
    }
}
