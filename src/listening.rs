//! Synchronized, optional loudness-matched A/B listening. A finite render of
//! both versions is prepared outside the realtime callback. The ABX choice is
//! private to the editor. Project data and ordinary transport stay untouched.
mod player;
use crate::{
    Result,
    bank::RATE,
    contrast,
    meter::Meter,
    music::{Note, Project, Track},
    realtime::Player,
    synth::{Cache, Region, Render},
    workspace::Workspace,
};
pub(crate) use player::Deck;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{
        AtomicBool, AtomicU32,
        Ordering::{Acquire, Release},
    },
};
use std::thread::{Builder, JoinHandle};

const FRAMES_PER_MS: u32 = RATE / 1000;
const COLUMNS: usize = 256;
const MAX_SECONDS: u32 = 75;

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    pub id: u32,
    pub target: i32,
    pub from: u32,
    pub to: u32,
    pub track: Option<u32>,
    pub balance: Option<crate::intonation::phrase::Options>,
}
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Changes {
    b: Option<bool>,
    matched: Option<bool>,
    repeat: Option<bool>,
    seek: Option<u32>,
    playing: Option<bool>,
}
struct State {
    cancelled: AtomicBool,
    progress: AtomicU32,
    at: AtomicU32,
    b: AtomicBool,
    matched: AtomicBool,
    repeat: AtomicBool,
    playing: AtomicBool,
    seek: AtomicU32,
}
impl State {
    fn new() -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            progress: AtomicU32::new(0),
            at: AtomicU32::new(0),
            b: AtomicBool::new(false),
            matched: AtomicBool::new(true),
            repeat: AtomicBool::new(true),
            playing: AtomicBool::new(false),
            seek: AtomicU32::new(u32::MAX),
        }
    }
    fn check(&self) -> Result<()> {
        if self.cancelled.load(Acquire) {
            Err("Сравнение отменено".into())
        } else {
            Ok(())
        }
    }
}
fn notes(p: &Project, track: Option<u32>) -> impl Iterator<Item = (&Track, &Note)> {
    p.tracks
        .iter()
        .filter(move |t| track.map_or_else(|| p.audible(t), |id| t.id == id))
        .flat_map(|t| t.notes.iter().map(move |n| (t, n)))
}
pub(crate) fn overview(p: &Project, target: i32, track: Option<u32>) -> Result<contrast::Overview> {
    if let Some(id) = track {
        p.track(id)?;
    }
    contrast::compare(p, notes(p, track), 0, p.length(), target)
}

struct Prepared {
    deck: Box<Deck>,
    info: Value,
    variation: Option<Project>,
}

fn frame_count(p: &Project, q: Request) -> Result<u32> {
    if q.from >= q.to || q.to > p.length() {
        return Err("Проверьте границы сравнения".into());
    }
    if let Some(id) = q.track {
        p.track(id)?;
    }
    crate::tuning::check(q.target, p.reference_hz)?;
    if q.balance.is_some() && (q.track.is_some() || q.target != p.edo) {
        return Err("Для настройки фразы используется весь микс в исходном строе".into());
    }
    let clock = p.clock();
    let frame = |tick| (clock.seconds_at(tick as f64) * RATE as f64).round() as u32;
    let length = frame(q.to) - frame(q.from);
    if length > MAX_SECONDS * RATE {
        return Err("Для сравнения выберите фрагмент до 75 секунд".into());
    }
    if length < FRAMES_PER_MS * 50 {
        return Err("Для сравнения выберите не менее 50 мс".into());
    }
    Ok(length)
}

fn prepare(
    w: &Workspace,
    mut project: Project,
    q: Request,
    length: u32,
    state: Arc<State>,
) -> Result<Prepared> {
    state.check()?;
    let mut variation = None;
    let stats = if let Some(options) = q.balance {
        let mut other = project.clone();
        let report =
            crate::intonation::phrase::balance(&mut other, q.from, q.to, options, &|| {
                state.cancelled.load(Acquire)
            })?;
        variation = Some(other);
        json!(report)
    } else {
        let data = contrast::compare(&project, notes(&project, q.track), q.from, q.to, q.target)?;
        if data.notes == 0 {
            return Err("В этом фрагменте нет слышимых нот".into());
        }
        json!(data)
    };
    let mut peaks = vec![0f32; COLUMNS];
    let mut shifts = vec![0f64; COLUMNS];
    let clock = project.clock();
    let frame = |tick| (clock.seconds_at(tick as f64) * RATE as f64).round() as usize;
    let base = frame(q.from);
    let movements: std::collections::HashMap<_, _> = variation
        .iter()
        .flat_map(|alt| notes(alt, q.track))
        .map(|(_, n)| (n.id, n.fine))
        .collect();
    for (_, n) in notes(&project, q.track).filter(|(_, n)| n.start < q.to && n.end() > q.from) {
        let first = (frame(n.start.max(q.from)) - base) * COLUMNS / length as usize;
        let end = ((frame(n.end().min(q.to)) - base) * COLUMNS).div_ceil(length as usize);
        let size = movements
            .get(&n.id)
            .map_or_else(
                || contrast::shift(project.grid(), q.target, n).1,
                |v| v - n.fine,
            )
            .abs();
        for x in &mut shifts[first..end] {
            *x = x.max(size);
        }
    }
    let mut cache = Cache::default();
    let mut audio: [Vec<[f32; 2]>; 2] = [Vec::new(), Vec::new()];
    let mut levels = [None; 2];
    let mut rms = [None; 2];
    let region = Region {
        from: q.from,
        to: Some(q.to),
        track: q.track,
        looping: false,
    };
    for (side, pcm) in audio.iter_mut().enumerate() {
        state.check()?;
        if side == 1 && variation.is_none() {
            crate::edit::retune(&mut project, q.target, false)?;
        }
        let version = if side == 1 {
            variation.as_ref().unwrap_or(&project)
        } else {
            &project
        };
        let mut render = Render::new(version, region, &mut cache, &|s| {
            state.check()?;
            w.audio(s)
        })?;
        pcm.reserve_exact(length as usize);
        let mut meter = Meter::default();
        for i in 0..length {
            if i.is_multiple_of(4096) {
                state.check()?;
                state
                    .progress
                    .store(side as u32 * 50 + i * 50 / length, Release);
            }
            // Loop on the same musical beat in both versions, without adding
            // an extra three seconds of decay between repeated phrases.
            let weight = ((length - 1 - i) as f32 / (FRAMES_PER_MS * 5) as f32).min(1.);
            let s = render.frame().map(|x| x * weight);
            meter.push(s);
            let col = i as usize * COLUMNS / length as usize;
            peaks[col] = peaks[col].max(s[0].abs()).max(s[1].abs());
            pcm.push(s);
        }
        let report = meter.finish(0);
        levels[side] = report.integrated_lufs;
        rms[side] = report.rms_dbfs;
    }
    let use_lufs = levels.iter().all(Option::is_some);
    let [Some(a), Some(b)] = (if use_lufs { levels } else { rms }) else {
        return Err("Один из вариантов не звучит. Проверьте участок и громкость".into());
    };
    let quiet = a.min(b);
    let trim = [quiet - a, quiet - b];
    let match_gain = trim.map(|db| 10f64.powf(db / 20.) as f32);
    let full = peaks.iter().copied().fold(0.000001f32, f32::max);
    let peaks: Vec<_> = peaks
        .into_iter()
        .map(|v| (v / full * 255.).round() as u8)
        .collect();
    let shifts: Vec<_> = shifts
        .into_iter()
        .map(|v| (v * 10.).round() / 10.)
        .collect();
    let info = json!({"frames":length,"seconds":length as f64/RATE as f64,"rate":RATE,
        "stats":stats,"peaks":peaks,"shifts":shifts,"levels":[a,b],"unit":if use_lufs{"LUFS"}else{"dB RMS"},"trim":trim});
    Ok(Prepared {
        deck: Box::new(Deck::new(state, audio, match_gain)),
        info,
        variation,
    })
}
pub(crate) struct Session {
    pub id: u32,
    len: u32,
    state: Arc<State>,
    worker: Option<JoinHandle<Result<Prepared>>>,
    ready: bool,
    error: Option<String>,
    variation: Option<Project>,
}
impl Session {
    pub fn spawn(w: &Workspace, project: Project, q: Request) -> Result<Self> {
        let len = frame_count(&project, q)?;
        let state = Arc::new(State::new());
        let client = state.clone();
        let workspace = w.clone();
        let worker = Builder::new()
            .name("Lada A/B".into())
            .spawn(move || prepare(&workspace, project, q, len, client))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            id: q.id,
            len,
            state,
            worker: Some(worker),
            ready: false,
            error: None,
            variation: None,
        })
    }
    pub fn poll(&mut self, player: &mut Player) -> Value {
        let mut status = json!({"id":self.id,"at":self.state.at.load(Acquire),
            "playing":self.state.playing.load(Acquire),"percent":self.state.progress.load(Acquire)});
        if self.worker.as_ref().is_some_and(|job| job.is_finished()) {
            let result = self
                .worker
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Сбой подготовки сравнения".into()))
                .and_then(|ready| {
                    player.listen(ready.deck)?;
                    self.variation = ready.variation;
                    Ok(ready.info)
                });
            match result {
                Ok(info) => {
                    self.ready = true;
                    status["data"] = info;
                    self.state.progress.store(100, Release);
                }
                Err(e) => self.error = Some(e),
            }
        }
        if let Some(message) = &self.error {
            status["error"] = json!(crate::language::diagnostic(message));
        }
        status
    }
    pub fn variation(&self) -> Result<&Project> {
        self.variation
            .as_ref()
            .ok_or_else(|| "Настройка фразы ещё не готова".into())
    }
    pub fn control(&self, c: Changes) -> Result<Value> {
        if !self.ready {
            return Err("Сравнение ещё не готово".into());
        }
        if c.seek.is_some_and(|at| at >= self.len) {
            return Err("Курсор за пределами фразы".into());
        }
        let s = &self.state;
        if let Some(b) = c.b {
            s.b.store(b, Release);
        }
        if let Some(matched) = c.matched {
            s.matched.store(matched, Release);
        }
        if let Some(repeat) = c.repeat {
            s.repeat.store(repeat, Release);
        }
        if let Some(seek) = c.seek {
            s.seek.store(seek, Release);
        }
        if let Some(playing) = c.playing {
            s.playing.store(playing, Release);
        }
        Ok(Value::Null)
    }
    pub fn pause(&self) {
        self.state.playing.store(false, Release);
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.state.cancelled.store(true, Release);
        if let Some(job) = self.worker.take() {
            let _ = job.join();
        }
    }
}

#[cfg(test)]
mod tests;
