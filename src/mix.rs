//! Mixer audition is private to the editor. Faders travel as a bounded
//! command, without touching the document or restarting sustained sounds.
use crate::{
    Result, meter,
    music::{MAX_TRACKS, Project},
    synth::{Cache, Region, Render},
    workspace::Workspace,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    },
    thread::{Builder, JoinHandle},
};
pub const TOKEN: u32 = 9815;
const RAMP: u32 = 480;

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fader {
    id: u32,
    gain: f32,
    pan: f32,
    mute: bool,
    solo: bool,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    master: f32,
    space: f32,
    echo: f32,
    tracks: Vec<Fader>,
}

#[derive(Clone, Copy)]
pub struct Controls {
    pub master: f32,
    pub space: f32,
    pub echo: f32,
    pub gain: [f32; MAX_TRACKS],
    pub pan: [f32; MAX_TRACKS],
}
impl Settings {
    pub fn controls(&self, p: &Project) -> Result<Controls> {
        if self.tracks.len() != p.tracks.len()
            || self.tracks.len() > MAX_TRACKS
            || [self.master, self.space, self.echo]
                .iter()
                .any(|v| !(0.0..=1.0).contains(v))
        {
            return Err("Проверьте параметры микшера".into());
        }
        let solo = self.tracks.iter().any(|f| f.solo);
        let mut c = Controls {
            master: self.master,
            space: self.space,
            echo: self.echo,
            gain: [0.; MAX_TRACKS],
            pan: [0.; MAX_TRACKS],
        };
        for (i, (track, f)) in p.tracks.iter().zip(&self.tracks).enumerate() {
            if f.id != track.id || !(0.0..=1.5).contains(&f.gain) || !(-1.0..=1.0).contains(&f.pan)
            {
                return Err("Проверьте дорожки и уровни микшера".into());
            }
            if !f.mute && (!solo || f.solo) {
                c.gain[i] = f.gain;
            }
            c.pan[i] = f.pan;
        }
        Ok(c)
    }
    pub fn apply(&self, p: &Project) -> Result<Project> {
        self.controls(p)?;
        let mut candidate = p.clone();
        candidate.master = self.master;
        candidate.space = self.space;
        candidate.echo = self.echo;
        for (t, f) in candidate.tracks.iter_mut().zip(&self.tracks) {
            t.mute = f.mute;
            t.solo = f.solo;
            t.gain = f.gain;
            t.pan = f.pan;
        }
        Ok(candidate)
    }
}
pub struct Live {
    pub target: Controls,
    pub left: u32,
    pub sums: [[f32; 2]; MAX_TRACKS],
    pub peaks: [f32; MAX_TRACKS],
}
impl Live {
    pub fn new(target: Controls) -> Self {
        Self {
            target,
            left: 1,
            sums: [[0.; 2]; MAX_TRACKS],
            peaks: [0.; MAX_TRACKS],
        }
    }
    pub fn change(&mut self, c: Controls) {
        self.target = c;
        self.left = RAMP;
    }
}

#[derive(Default)]
struct Progress {
    percent: AtomicU32,
    cancelled: AtomicBool,
}
pub struct Job {
    id: u64,
    state: Arc<Progress>,
    worker: Option<JoinHandle<Result<meter::Report>>>,
}
impl Job {
    pub fn start(w: &Workspace, score: Project, from: u32, to: u32, id: u64) -> Result<Self> {
        if from >= to || to > score.length() {
            return Err("Проверьте границы измерения".into());
        }
        let state = Arc::new(Progress::default());
        let progress = state.clone();
        let workspace = w.clone();
        let worker = Builder::new()
            .name("Lada levels".into())
            .spawn(move || {
                let check = || {
                    if progress.cancelled.load(Relaxed) {
                        Err("Измерение отменено".to_owned())
                    } else {
                        Ok(())
                    }
                };
                check()?;
                let r = Render::new(
                    &score,
                    Region {
                        from,
                        to: Some(to),
                        ..Default::default()
                    },
                    &mut Cache::default(),
                    &|s| {
                        check()?;
                        workspace.audio(s)
                    },
                )?;
                meter::scan(r, 240, &mut |part| {
                    check()?;
                    progress.percent.store((part * 100.) as u32, Relaxed);
                    Ok(())
                })
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            id,
            state,
            worker: Some(worker),
        })
    }
    pub fn poll(&mut self) -> Value {
        let mut result =
            json!({"id":self.id,"percent":self.state.percent.load(Relaxed),"done":false});
        if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
            let r = self
                .worker
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Ошибка измерения".into()));
            result["done"] = json!(true);
            match r {
                Ok(levels) => result["levels"] = json!(levels),
                Err(message) => result["error"] = json!(crate::language::diagnostic(&message)),
            }
        }
        result
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            self.state.cancelled.store(true, Relaxed);
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{edit, music::*, realtime};
    fn settings(p: &Project) -> Settings {
        Settings {
            master: p.master,
            space: p.space,
            echo: p.echo,
            tracks: p
                .tracks
                .iter()
                .map(|t| Fader {
                    id: t.id,
                    gain: t.gain,
                    pan: t.pan,
                    mute: t.mute,
                    solo: t.solo,
                })
                .collect(),
        }
    }
    fn render(p: &Project, m: &Settings) -> Render {
        Render::for_mixer(
            p,
            Region::default(),
            &mut Cache::default(),
            &|_| unreachable!(),
            m.controls(p).unwrap(),
        )
        .unwrap()
    }
    #[test]
    fn audible_with_effects_and_automation_matches_export() {
        let p = crate::showpiece::score().unwrap();
        let mut m = settings(&p);
        m.tracks[0].pan = 0.2;
        m.tracks[0].gain = 1.18;
        m.tracks[1].mute = true;
        m.space = 0.42;
        m.echo = 0.21;
        m.master = 0.76;
        let compare = m.apply(&p).unwrap();
        let mut desk = render(&p, &m);
        let mut offline = Render::new(
            &compare,
            Region::default(),
            &mut Cache::default(),
            &|_| unreachable!(),
        )
        .unwrap();
        let mut error = 0f32;
        for _ in 0..480_000 {
            let frame = desk.frame();
            let bounce = offline.frame();
            for i in 0..2 {
                error = error.max((frame[i] - bounce[i]).abs());
            }
        }
        let peaks = desk.mix_peaks().unwrap();
        assert_eq!(peaks[1], 0.);
        assert!(peaks[0] > 0.02);
        assert!(desk.mix_peaks().unwrap().iter().all(|v| *v == 0.));
        println!("mixer vs offline, 480000 stereo frames max error {error}");
        assert!(error < 1e-6);
    }
    #[test]
    fn solo_on_sustained_notes_does_not_restart_the_oscillator() {
        let p = edit::edited(
            &Project::blank(),
            serde_json::from_value(json!([
                {"op":"settings","bpm":120,"space":0.0,"echo":0.0,"master":1.0},
                {"op":"write","track":1,"notes":[{"start":0,"step":0,"duration":6000}]},
                {"op":"clone_track","track":1},
                {"op":"track","track":1,"pan":-1.0},
                {"op":"track","track":2,"pan":1.0,"mute":true}
            ]))
            .unwrap(),
        )
        .unwrap();
        let mut m = settings(&p);
        let (mut player, mut mixer) = realtime::pair();
        player.preview(render(&p, &m), TOKEN).unwrap();
        let mut block = vec![0.; 2 * 24576];
        mixer.fill(&mut block);
        let (active, first, peaks) = player.mix_status();
        assert!(active && first > 0 && peaks[0] > 0.01 && peaks[1] == 0.);
        m.tracks[1].mute = false;
        m.tracks[1].solo = true;
        player.set_mix(m.controls(&p).unwrap()).unwrap();
        mixer.fill(&mut block);
        let (_, next, peaks) = player.mix_status();
        assert!(next > first && peaks[1] > 0.01);
        let compare = m.apply(&p).unwrap();
        let mut expected = Render::new(
            &compare,
            Region::default(),
            &mut Cache::default(),
            &|_| unreachable!(),
        )
        .unwrap();
        for _ in 0..24576 {
            expected.frame();
        }
        let mut error = 0f32;
        for (i, pair) in block.as_chunks::<2>().0.iter().enumerate() {
            let v = expected.frame();
            if i >= RAMP as usize {
                for j in 0..2 {
                    error = error.max((v[j] - pair[j]).abs());
                }
            }
        }
        println!("after 10 ms fader ramp, max stereo error {error}");
        assert!(error < 1e-6);
        player.off(TOKEN).unwrap();
        mixer.fill(&mut block);
        assert!(!player.mix_status().0);
        assert!(block[2400..].iter().all(|v| *v == 0.));
    }
    #[test]
    fn reject_invalid_or_stale_controls() {
        let p = crate::demo::study();
        let mut m = settings(&p);
        m.tracks.swap(0, 1);
        assert!(m.apply(&p).is_err());
        let mut m = settings(&p);
        m.tracks[1].gain = 1.51;
        assert!(m.apply(&p).is_err());
        let mut m = settings(&p);
        m.tracks[1].pan = f32::NAN;
        assert!(m.controls(&p).is_err());
        let mut m = settings(&p);
        m.tracks.pop();
        assert!(m.apply(&p).is_err());
        let mut m = settings(&p);
        m.space = 1.01;
        assert!(m.apply(&p).is_err());
    }
}
