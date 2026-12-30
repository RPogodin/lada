//! A short piano-roll preview. The first attack is the note under the
//! pointer (or the anchor of a keyboard move). Keep it first for mono MIDI.
use super::*;

pub(super) const TOKEN: u32 = 9824;
pub(super) const LIMIT: usize = 16;
pub(super) const TICKS: u32 = PPQ * 3 / 8;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Tone {
    step: i32,
    #[serde(default)]
    fine: f64,
    velocity: u8,
}

pub(super) fn notes(p: &Project, a: &Value) -> Result<Vec<Note>> {
    let tones = a["notes"].as_array().ok_or("Проверьте параметры фразы")?;
    if !(1..=LIMIT).contains(&tones.len()) {
        return Err("Проверьте параметры фразы".into());
    }
    tones
        .iter()
        .enumerate()
        .map(|(i, value)| {
            let n: Tone = parse(value)?;
            if !(-5 * p.edo..=4 * p.edo).contains(&n.step)
                || !(-100.0..=100.0).contains(&n.fine)
                || !(1..=127).contains(&n.velocity)
            {
                return Err("Проверьте высоту ноты".into());
            }
            Ok(Note {
                id: i as u32 + 1,
                step: n.step,
                fine: n.fine,
                velocity: n.velocity,
                start: 0,
                duration: TICKS,
                bend: vec![],
                modulation: Default::default(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chord_preview_matches_the_same_notes_in_a_score() {
        let dir = std::env::temp_dir().join(workspace::unique());
        let (player, mut mixer) = realtime::pair();
        let mut gui = Desktop::new(Workspace::open(dir.clone()).unwrap(), player).unwrap();
        let mut p = Project::blank();
        p.edo = 24;
        p.reference_hz = 432.;
        p.tracks[0].pan = -0.22;
        p.tracks[0].gain = 0.81;
        gui.doc.project = p.clone();
        gui.seek = 743;
        let rev = gui.doc.revision;
        gui.command(
            &json!({"method":"previewChord", "args":{"track":1, "notes":[
                {"step":0, "velocity":85},
                {"step":7, "fine":-5.5, "velocity":86},
                {"step":14, "velocity":87}
            ]}}),
        )
        .unwrap();
        assert_eq!(gui.doc.project, p);
        assert_eq!(gui.seek, 743);
        assert_eq!(gui.doc.revision, rev);
        p.bpm = 60.;
        p.loop_on = false;
        p.echo = 0.;
        p.space = 0.065;
        for (i, step) in [0, 7, 14].into_iter().enumerate() {
            let id = p.fresh_id().unwrap();
            p.tracks[0].notes.push(Note {
                id,
                step,
                velocity: 85 + i as u8,
                fine: if i == 1 { -5.5 } else { 0. },
                start: 0,
                duration: 360,
                bend: vec![],
                modulation: Default::default(),
            });
        }
        let mut expected = Render::new(
            &p,
            Region {
                to: Some(360),
                ..Default::default()
            },
            &mut Cache::default(),
            &|_| unreachable!(),
        )
        .unwrap();
        let mut loudest = 0f32;
        for _ in 0..80 {
            let mut out = [0f32; 512];
            mixer.fill(&mut out);
            for frame in out.as_chunks::<2>().0 {
                let pair = expected.frame();
                for (value, reference) in frame.iter().zip(pair) {
                    loudest = loudest.max(value.abs());
                    assert!((*value - reference.clamp(-0.99, 0.99)).abs() < 1e-7);
                }
            }
        }
        assert!(loudest > 0.01);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn bounded_static_notes_keep_the_focused_pitch_first() {
        let mut p = Project::blank();
        p.edo = 24;
        let v = json!({"step":7,"fine":-3.5,"velocity":101});
        let ns = notes(&p, &json!({"notes":[v, {"step":0, "velocity":77}]})).unwrap();
        assert_eq!((ns[0].step, ns[0].fine, ns[0].velocity), (7, -3.5, 101));
        assert_eq!((ns[1].step, ns[1].velocity), (0, 77));
        assert!(ns.iter().all(|n| n.start == 0 && n.duration == 360));
        for bad in [
            json!([]),
            json!(vec![v; LIMIT + 1]),
            json!([{"step":97,"velocity":1}]),
            json!([{"step":-120,"velocity":0}]),
            json!([{"step":0,"velocity":100,"fine":101}]),
            json!([{"step":0,"velocity":100,"bend":[]}]),
        ] {
            assert!(notes(&p, &json!({"notes":bad})).is_err());
        }
    }
}
