//! Optional tonal time reference for the local audio monitor. Separate from
//! the score and bounce pipeline. Beat positions use the same rounded sample
//! clock as note attacks, including tempo changes and non-bar loop boundaries.
use crate::{
    Result,
    bank::RATE,
    music::{PPQ, Project},
    workspace::{self, Workspace},
};
use serde::{Deserialize, Serialize};
use std::io::Write;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct Settings {
    pub enabled: bool,
    pub level: u8,
    pub count_bars: u8,
    pub latency_ms: i16,
    /// Recorded onsets move this percentage of the way to the grid.
    pub snap_percent: u8,
    pub snap_lengths: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            level: 45,
            count_bars: 0,
            latency_ms: 0,
            snap_percent: 100,
            snap_lengths: true,
        }
    }
}
impl Settings {
    fn check(&self) -> Result<()> {
        if self.level > 100
            || self.count_bars > 2
            || !(-250..=500).contains(&self.latency_ms)
            || self.snap_percent > 100
        {
            return Err("Проверьте уровень, отсчёт и поправку времени записи".into());
        }
        Ok(())
    }
    pub fn load(w: &Workspace) -> Self {
        let path = w.root.join("monitor.json");
        if !path.is_symlink()
            && let Ok(raw) = workspace::read_limit(&path, 1024)
            && let Ok(v) = serde_json::from_slice::<Self>(&raw)
            && v.check().is_ok()
        {
            return v;
        }
        Self::default()
    }
    pub fn save(&self, w: &Workspace) -> Result<()> {
        self.check()?;
        let data = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        workspace::atomic_write(&w.root.join("monitor.json"), |f| {
            f.write_all(&data).map_err(|e| e.to_string())
        })
    }
    pub fn packed(self) -> u32 {
        u32::from(self.level) | if self.enabled { 256 } else { 0 }
    }
}
pub(crate) struct Cue {
    // Each entry is an absolute audio frame from the start of the score.
    beats: Vec<u64>,
    next: usize,
    last: Option<u64>,
    meter: usize,
    // The lead-in uses the tempo at the chosen recording position.
    lead: Vec<u32>,
    prefix: u32,
    heard: u32,
    next_lead: usize,
    tone: [Vec<f32>; 2],
    which: usize,
    age: usize,
}
impl Cue {
    pub fn new(p: &Project, at: u32, bars: u8) -> Self {
        let clock = p.clock();
        let beats = (0..p.length())
            .step_by(PPQ as usize)
            .map(|tick| (clock.seconds_at(tick as f64) * RATE as f64).round() as u64)
            .collect();
        let meter = p.beats_per_bar as usize;
        let count = meter * bars.min(2) as usize;
        let per = RATE as f64 * 60. / p.bpm_at(at);
        let lead = (0..count)
            .map(|i| (per * i as f64).round() as u32)
            .collect();
        let prefix = (per * count as f64).round() as u32;
        // An octave pair around the project's own reference pitch. Taper
        // both ends and keep the monitor well below full scale.
        let tone = [1., 2.].map(|mul| {
            (0..2160)
                .map(|i| {
                    let t = i as f64 / RATE as f64;
                    let wave = (t * p.reference_hz * mul * std::f64::consts::TAU).sin();
                    let envelope = (i as f64 / 84.).min(1.)
                        * (-82. * t).exp()
                        * ((2159 - i) as f64 / 320.).min(1.);
                    (wave * envelope * 0.22) as f32
                })
                .collect()
        });
        Self {
            beats,
            next: 0,
            last: None,
            meter,
            lead,
            prefix,
            heard: 0,
            next_lead: 0,
            tone,
            which: 0,
            age: 2160,
        }
    }
    pub fn remaining(&self) -> u32 {
        self.prefix - self.heard
    }
    fn hit(&mut self, beat: usize) {
        self.which = usize::from(beat.is_multiple_of(self.meter));
        self.age = 0;
    }
    fn sample(&mut self, level: u32) -> f32 {
        let Some(&v) = self.tone[self.which].get(self.age) else {
            return 0.;
        };
        self.age += 1;
        v * (level & 255) as f32 * 0.01
    }
    pub fn lead_in(&mut self, level: u32) -> Option<f32> {
        if self.heard >= self.prefix {
            return None;
        }
        if self.lead.get(self.next_lead) == Some(&self.heard) {
            self.hit(self.next_lead);
            self.next_lead += 1;
        }
        self.heard += 1;
        Some(self.sample(level))
    }
    pub fn pulse(&mut self, frame: Option<u64>, level: u32) -> f32 {
        if let Some(frame) = frame {
            if self.last.is_none_or(|last| last + 1 != frame) {
                self.next = self.beats.partition_point(|&b| b < frame);
            }
            if self.beats.get(self.next) == Some(&frame) {
                if level & 256 != 0 {
                    self.hit(self.next)
                }
                self.next += 1;
            }
            self.last = Some(frame);
        }
        self.sample(level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        realtime,
        synth::{Cache, Region, Render},
        tempo::Point,
    };
    fn start(p: &Project, at: u32, settings: Settings) -> (realtime::Player, realtime::Mixer) {
        let (mut player, mixer) = realtime::pair();
        let r = Render::new(
            p,
            Region {
                from: at,
                looping: true,
                ..Default::default()
            },
            &mut Cache::default(),
            &|_| unreachable!(),
        )
        .unwrap();
        player.set_monitor(settings);
        player
            .monitored(r, Cue::new(p, at, settings.count_bars))
            .unwrap();
        (player, mixer)
    }
    fn tone_starts(buf: &[f32]) -> Vec<usize> {
        let mut last = None;
        let mut attacks = vec![];
        for (frame, x) in buf.iter().step_by(2).enumerate() {
            if x.abs() > 1e-8 {
                if last.is_none_or(|v| frame - v > 1000) {
                    attacks.push(frame - 1)
                }
                last = Some(frame);
            }
        }
        attacks
    }
    #[test]
    fn lead_in_holds_cursor_then_starts_music_and_never_appears_in_bounce() {
        let mut p = Project::blank();
        p.bpm = 120.;
        p.beats_per_bar = 3;
        p.loop_end = p.length();
        p.tempo = vec![Point {
            tick: PPQ,
            bpm: 100.,
        }];
        let at = PPQ + 120;
        let (player, mut mixer) = start(
            &p,
            at,
            Settings {
                count_bars: 2,
                ..Default::default()
            },
        );
        let beat = 28800;
        let mut buf = vec![0.; beat * 6 * 2];
        mixer.fill(&mut buf[..beat * 2]);
        assert_eq!(player.lead_frames(), (beat * 5) as u32);
        assert_eq!(player.tick(), at);
        mixer.fill(&mut buf[beat * 2..]);
        assert_eq!(player.lead_frames(), 0);
        assert_eq!(player.tick(), at);
        assert_eq!(
            tone_starts(&buf),
            vec![0, beat, 2 * beat, 3 * beat, 4 * beat, 5 * beat]
        );
        mixer.fill(&mut buf);
        assert!(player.tick() > at);
        assert!(buf.iter().all(|v| v.abs() < 1e-10));
        player.set_monitor(Settings {
            enabled: true,
            ..Default::default()
        });
        mixer.fill(&mut buf);
        assert!(!tone_starts(&buf).is_empty());
        let mut dry = Render::new(
            &p,
            Region {
                from: at,
                to: Some(at + PPQ),
                ..Default::default()
            },
            &mut Cache::default(),
            &|_| unreachable!(),
        )
        .unwrap();
        let mut bytes = vec![];
        dry.write_wav(&mut bytes, false).unwrap();
        assert!(bytes[44..].iter().all(|&b| b == 0));
    }
    #[test]
    fn beat_frames_match_tempo_map_across_loop_seam_without_drift() {
        let mut p = Project::blank();
        p.bpm = 133.127;
        p.tempo = vec![
            Point {
                tick: 759,
                bpm: 88.5,
            },
            Point {
                tick: PPQ * 3,
                bpm: 161.,
            },
        ];
        p.loop_start = PPQ / 2;
        p.loop_end = PPQ * 3 + 480;
        let from = PPQ + 37;
        let (_, mut mixer) = start(
            &p,
            from,
            Settings {
                enabled: true,
                ..Default::default()
            },
        );
        let frame = |tick| (p.seconds(tick) * RATE as f64).round() as usize;
        let first = frame(p.loop_end) - frame(from);
        let cycle = frame(p.loop_end) - frame(p.loop_start);
        let mut buf = vec![0.; (first + cycle * 4) * 2];
        for block in buf.chunks_mut(494) {
            mixer.fill(block)
        }
        let mut expected = vec![frame(2 * PPQ) - frame(from), frame(3 * PPQ) - frame(from)];
        for j in 0..4 {
            for k in 1..4 {
                expected.push(first + j * cycle + frame(k * PPQ) - frame(p.loop_start));
            }
        }
        assert_eq!(tone_starts(&buf), expected);
    }
    #[test]
    fn preferences_are_local_and_invalid_values_leave_old_file_intact() {
        let path = std::env::temp_dir().join(workspace::unique());
        let w = Workspace::open(path.clone()).unwrap();
        let old = w.read().unwrap();
        let config = Settings {
            enabled: true,
            level: 25,
            count_bars: 1,
            latency_ms: 25,
            snap_percent: 35,
            snap_lengths: false,
        };
        config.save(&w).unwrap();
        assert!(
            Settings {
                level: 120,
                ..config
            }
            .save(&w)
            .is_err()
        );
        assert_eq!(Settings::load(&w), config);
        assert!(
            Settings {
                snap_percent: 101,
                ..config
            }
            .save(&w)
            .is_err()
        );
        assert_eq!(Settings::load(&w), config);
        let legacy: Settings =
            serde_json::from_str(r#"{"enabled":true,"level":11,"count_bars":1,"latency_ms":0}"#)
                .unwrap();
        assert_eq!(legacy.snap_percent, 100);
        assert!(legacy.snap_lengths);
        assert_eq!(w.read().unwrap().revision, old.revision);
        std::fs::remove_dir_all(path).unwrap();
    }
}
