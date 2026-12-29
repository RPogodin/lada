//! Offline exports own an immutable copy of the exact accepted revision.
//! No audio buffers or session locks are shared with the background worker.
use crate::{
    Result,
    export::{self, Format},
    synth::Region,
    workspace::{Document, Workspace},
};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    },
    thread::{Builder, JoinHandle},
};

#[derive(Default)]
struct Progress {
    cancelled: AtomicBool,
    fraction: AtomicU32,
}

pub struct Job {
    worker: Option<JoinHandle<Result<Option<crate::master::Summary>>>>,
    state: Arc<Progress>,
    path: PathBuf,
    revision: u64,
    stems: bool,
}
impl Job {
    pub fn spawn(
        w: &Workspace,
        d: &Document,
        path: &Path,
        format: Format,
        region: Region,
        master: Option<crate::master::Target>,
    ) -> Result<Self> {
        if let Some(target) = master {
            if !matches!(format, Format::Wav) {
                return Err("Настройка громкости доступна для WAV".into());
            }
            target.validate()?;
        }
        let state = Arc::new(Progress::default());
        let progress = state.clone();
        let target = path.to_owned();
        let w = w.clone();
        let p = d.project.clone();
        let worker = Builder::new()
            .name("Lada export".into())
            .spawn(move || {
                let mut tick = |fraction: f32| {
                    if progress.cancelled.load(Relaxed) {
                        return Err("Экспорт отменён".into());
                    }
                    progress
                        .fraction
                        .store((fraction * 1000.).round() as u32, Relaxed);
                    Ok(())
                };
                if let Some(settings) = master {
                    crate::master::export(&w, &p, &target, region, settings, true, &mut tick)
                        .map(Some)
                } else {
                    export::monitored(&w, &p, &target, format, region, true, &mut tick)
                        .map(|_| None)
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            worker: Some(worker),
            state,
            path: path.to_owned(),
            revision: d.revision,
            stems: matches!(
                format,
                Format::Stems | Format::Midstems | Format::Mpe | Format::Scala
            ),
        })
    }
    pub fn active(&self) -> bool {
        self.worker.as_ref().is_some_and(|j| !j.is_finished())
    }
    pub fn cancel(&self) {
        self.state.cancelled.store(true, Relaxed);
    }
    pub fn status(&self) -> Value {
        json!({"revision":self.revision,"path":self.path,"percent":self.state.fraction.load(Relaxed)/10,"stems":self.stems,"done":false})
    }
    pub fn finish(mut self) -> Value {
        let mut report = self.status();
        let result = self
            .worker
            .take()
            .unwrap()
            .join()
            .unwrap_or_else(|_| Err("Сбой потока экспорта".into()));
        report["done"] = json!(true);
        if let Ok(Some(stats)) = &result {
            report["master"] = json!(stats);
        }
        if let Err(message) = result {
            report["error"] = json!(crate::language::diagnostic(&message));
            report["cancelled"] = json!(self.state.cancelled.load(Relaxed));
        }
        report
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            self.cancel();
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{music::*, workspace::unique};
    use std::fs;
    #[test]
    fn cancel_seals_previous_export() {
        let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
        let mut d = w.read().unwrap();
        let file = w.root.join("existing.wav");
        fs::write(&file, b"original").unwrap();
        d.project.bars = MAX_BARS;
        d.project.bpm = 40.;
        let job = Job::spawn(&w, &d, &file, Format::Wav, Region::default(), None).unwrap();
        job.cancel();
        let r = job.finish();
        assert_eq!(r["cancelled"], true);
        assert_eq!(fs::read(&file).unwrap(), b"original");
        assert!(
            !fs::read_dir(&w.root).unwrap().any(|e| e
                .unwrap()
                .path()
                .extension()
                .is_some_and(|s| s == "tmp"))
        );
        fs::remove_dir_all(w.root).unwrap();
    }
    #[test]
    fn aligned_dry_stems() {
        let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
        let mut d = w.read().unwrap();
        d.project.tracks[0].name = "Соло / слайд".into();
        d.project.tracks[1].mute = true;
        d.project.tracks[2].solo = true;
        d.project.tracks[3].gain = 0.;
        let folder = w.root.join("Tracks");
        let region = Region {
            to: Some(4 * PPQ),
            ..Default::default()
        };
        let job = Job::spawn(&w, &d, &folder, Format::Stems, region, None).unwrap();
        d.project.tracks.clear();
        let r = job.finish();
        assert!(r["error"].is_null());
        let mut size = None;
        let mut count = 0;
        for entry in fs::read_dir(&folder).unwrap() {
            let bytes = fs::read(entry.unwrap().path()).unwrap();
            assert_eq!(&bytes[..4], b"RIFF");
            if let Some(size) = size {
                assert_eq!(size, bytes.len())
            }
            size = Some(bytes.len());
            assert!(bytes[44..].iter().any(|&v| v > 0));
            count += 1;
        }
        assert_eq!(count, 4);
        assert!(
            export::export(
                &w,
                &w.read().unwrap().project,
                &folder,
                Format::Stems,
                region
            )
            .is_err()
        );
        fs::remove_dir_all(w.root).unwrap();
    }
}
