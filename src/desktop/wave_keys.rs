//! Polyphonic draft monitoring on the editor's local output, also inside
//! Lada Roll. No score edits, transport changes, host MIDI or instrument loads.
use super::*;

fn key_project(p: &Project, a: &Value, host: Option<f64>) -> Result<Project> {
    let source = p.track(parse(&a["track"])?)?;
    let patch: crate::wave::Patch = parse(&a["patch"])?;
    patch.check()?;
    // Start from a short empty score. Cloning the open session would also
    // copy unrelated audio references, connected plug-ins and automation.
    let mut keys = Project::blank();
    keys.edo = p.edo;
    keys.temperament = p.temperament;
    keys.reference_hz = p.reference_hz;
    keys.bpm = host.unwrap_or(p.bpm).clamp(20., 400.);
    keys.space = p.space;
    keys.echo = p.echo;
    keys.master = p.master;
    keys.fx = p.fx;
    keys.loop_on = false;
    let duration = (keys.bpm * PPQ as f64 / 2.).round() as u32; // 30 s safety timeout
    keys.bars = keys.bars.max(duration.div_ceil(PPQ * keys.beats_per_bar));
    let t = &mut keys.tracks[0];
    t.wave = Some(patch);
    t.gain = source.gain;
    t.pan = source.pan;
    t.fx = source.fx;
    let mut n = Note {
        id: 1,
        step: parse(&a["step"])?,
        fine: parse::<Option<f64>>(&a["fine"])?.unwrap_or_default(),
        velocity: parse(&a["velocity"])?,
        start: 0,
        duration,
        modulation: Default::default(),
        bend: vec![],
    };
    if let Some(id) = parse::<Option<u32>>(&a["id"])?
        && let Some(selected) = source.notes.iter().find(|q| q.id == id)
    {
        n.modulation.fx = selected.modulation.fx;
    }
    t.notes.push(n);
    keys.next_note = 2;
    Ok(keys)
}

impl Desktop {
    pub(super) fn wave_key(&mut self, method: &str, a: &Value, host: Option<f64>) -> Result<Value> {
        // Always allow release, even if an agent just changed the revision.
        if method == "waveQuiet" {
            self.player.end_wave_keys()?;
        } else {
            let slot: u8 = parse(&a["slot"])?;
            let token = realtime::WAVE_KEYS.start + u32::from(slot);
            if !realtime::WAVE_KEYS.contains(&token) {
                return Err("Lada Wave · 1–8".into());
            }
            if method == "waveKeyUp" {
                self.player.off(token)?;
            } else {
                self.doc.check(parse(&a["revision"])?)?;
                let project = key_project(&self.doc.project, a, host)?;
                let region = Region {
                    to: Some(project.tracks[0].notes[0].duration),
                    ..Region::default()
                };
                let mut render = Render::new(&project, region, &mut self.cache, &|_| {
                    Err("Lada Wave".into())
                })?;
                if let Some(cents) = parse::<Option<f64>>(&a["wheel"])? {
                    render.set_wheel(realtime::wheel_factor(cents)?);
                }
                self.player.preview(render, token)?;
            }
        }
        Ok(Value::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wave;

    fn play(slot: u8, rev: u64) -> Value {
        json!({"method":"waveKey", "args":{"slot":slot, "patch":wave::preset(1).unwrap().patch,
            "step": -4 + i32::from(slot), "track":1, "revision":rev, "velocity":104}})
    }

    #[test]
    fn key_follows_tuning_and_keeps_mix_without_cloning_the_session() {
        let mut p = Project::blank();
        p.bpm = 20.;
        p.edo = 24;
        p.reference_hz = 436.;
        p.tracks[0].pan = -0.5;
        p.tracks[0].mute = true;
        p.tracks.push(Track::new(2, "Harmony".into(), 2));
        p.next_track = 3;
        let mut a = play(0, 0)["args"].clone();
        a["fine"] = json!(-25.);
        for host in [None, Some(127.5), Some(400.)] {
            let keys = key_project(&p, &a, host).unwrap();
            keys.validate().unwrap();
            assert_eq!(keys.edo, 24);
            assert_eq!(keys.reference_hz, 436.);
            assert_eq!(keys.bpm, host.unwrap_or(p.bpm));
            assert_eq!(keys.tracks.len(), 1);
            let t = &keys.tracks[0];
            assert_eq!(t.pan, -0.5);
            assert!(!t.mute);
            let n = &t.notes[0];
            assert_eq!(n.fine, -25.);
            assert_eq!(n.step, -4);
            assert!((keys.seconds_between(0, n.duration) - 30.).abs() < 0.001);
        }
    }

    #[test]
    fn draft_chord_has_independent_key_lifetimes_and_never_touches_the_score() {
        let dir = std::env::temp_dir().join(workspace::unique());
        let (player, mut mixer) = realtime::pair();
        let mut desk = Desktop::new(
            Workspace::open_with(dir.clone(), Project::blank).unwrap(),
            player,
        )
        .unwrap();
        let rev = desk.doc.revision;
        let original = json!(desk.doc.project);
        let mut sound = |frames: usize| {
            let mut buf = vec![0.; 2 * frames];
            mixer.fill(&mut buf);
            buf.into_iter().map(f32::abs).fold(0., f32::max)
        };
        assert!(desk.command(&play(8, rev)).is_err());
        assert!(desk.command(&play(1, rev + 1)).is_err());
        let mut broken = play(2, rev);
        broken["args"]["patch"]["unison"] = json!(12);
        assert!(desk.command(&broken).is_err());
        assert_eq!(sound(256), 0.);
        desk.command(&play(0, rev)).unwrap();
        // Both edges queued in the same quantum must still make a sound.
        desk.command(&json!({"method":"waveKeyUp","args":{"slot":0}}))
            .unwrap();
        assert!(sound(4800) > 0.001);
        desk.command(&play(1, rev)).unwrap();
        desk.command(&play(2, rev)).unwrap();
        assert!(sound(48000) > 0.001);
        desk.command(&json!({"method":"waveKeyUp","args":{"slot":1}}))
            .unwrap();
        sound(4800);
        assert!(sound(1200) > 0.001);
        desk.command(&json!({"method":"waveQuiet"})).unwrap();
        sound(2400);
        assert_eq!(sound(1200), 0.);
        assert_eq!(json!(desk.doc.project), original);
        assert_eq!(desk.doc.revision, rev);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
