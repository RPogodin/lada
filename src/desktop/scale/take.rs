//! Replay the six keys against the chosen scale. The project keeps its
//! existing scale. Only the explicit Insert action submits the returned edits.
use super::*;

const TOKEN: u32 = 9826;
const INVALID: &str = "Проверьте параметры фразы";

#[derive(serde::Deserialize)]
struct Take {
    track: u32,
    at: u32,
    tonic: i32,
    choice: String,
    // Button index, press and release in ms relative to the first press.
    keys: Vec<(usize, u32, u32)>,
}

impl Take {
    fn edits(&self, p: &Project, bpm: Option<f64>) -> Result<(Value, u32)> {
        if self.at >= p.length()
            || !(1..=16).contains(&self.keys.len())
            || self.keys[0].1 != 0
            || self.keys.windows(2).any(|w| w[0].1 > w[1].1)
        {
            return Err(INVALID.into());
        }
        let choice = crate::five::choices(p.grid(), self.tonic)?
            .choices
            .into_iter()
            .find(|c| c.id == self.choice)
            .ok_or(INVALID)?;
        let base = root_step(self.tonic, p.edo);
        let clock = phrase_clock(p, bpm)?;
        let offset = clock.seconds_at(self.at as f64);
        let tick = |ms: u32| clock.tick_at(offset + ms as f64 / 1000.).round() as u32;
        let mut notes = Vec::new();
        let mut end = self.at;
        for (i, &(key, down, up)) in self.keys.iter().enumerate() {
            if key > 5 || down > 12000 || up <= down || up - down > 30000 {
                return Err(INVALID.into());
            }
            let step = base + choice.steps.get(key).copied().unwrap_or(p.edo);
            let start = tick(down);
            // A short tap is sustained for audibility. A repeated key
            // interrupts that sustain, while different keys can form chords.
            let mut stop = tick(up).max(start + 1);
            if let Some(&(_, again, _)) = self.keys[i + 1..].iter().find(|k| k.0 == key) {
                stop = stop.min(tick(again));
                if stop == start {
                    continue;
                }
            }
            notes.push(json!({"step":step,"start":start,"duration":stop-start,"velocity":104}));
            end = end.max(stop);
        }
        let mut edits = Vec::new();
        if end > p.length() {
            edits.push(json!({"op":"settings","bars":end.div_ceil(PPQ * p.beats_per_bar)}));
        }
        edits.push(json!({"op":"write","track":self.track,"notes":notes}));
        Ok((Value::Array(edits), end))
    }
}

pub(in crate::desktop) fn try_phrase(
    desk: &mut Desktop,
    out: &mut dyn PreviewOutput,
    a: &Value,
) -> Result<Value> {
    desk.doc.check(parse(&a["revision"])?)?;
    let take: Take = parse(a)?;
    let source = &desk.doc.project;
    let (edits, to) = take.edits(source, out.bpm())?;
    let mut candidate = crate::edit::edited(source, parse(&edits)?)?;
    let mut result = json!({"edits":edits});
    if a["listen"] == true {
        candidate
            .track_mut(take.track)?
            .notes
            .retain(|note| note.id >= source.next_note);
        let region = Region {
            from: take.at,
            to: Some(to),
            track: Some(take.track),
            looping: false,
        };
        result["seconds"] = out.play(desk, candidate, region, TOKEN)?["seconds"].clone();
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> (Project, Take) {
        let mut p = Project::blank();
        p.edo = 24;
        p.bpm = 120.;
        p.tempo.push(crate::tempo::Point {
            tick: PPQ,
            bpm: 60.,
        });
        let take = Take {
            at: PPQ / 2,
            track: 1,
            tonic: 18,
            choice: "lift".into(),
            keys: vec![(1, 0, 500), (5, 0, 250), (0, 500, 620), (0, 550, 750)],
        };
        (p, take)
    }

    #[test]
    fn chords_retriggers_and_held_keys_cross_a_tempo_boundary() {
        let (p, mut t) = example();
        for (choice, step) in [("minor", 0), ("lift", 1), ("low", -1)] {
            t.choice = choice.into();
            let (edits, to) = t.edits(&p, None).unwrap();
            let after = crate::edit::edited(&p, parse(&edits).unwrap()).unwrap();
            let line: Vec<_> = after.tracks[0]
                .notes
                .iter()
                .map(|n| (n.step, n.start, n.duration))
                .collect();
            assert_eq!(
                line,
                [
                    (step, 480, 720),
                    (18, 480, 480),
                    (-6, 1200, 48),
                    (-6, 1248, 192)
                ]
            );
            assert_eq!(to, 1440);
            assert_eq!(after.scale, p.scale);
            assert_eq!(after.tonic, p.tonic);
        }
    }

    #[test]
    fn a_take_near_the_end_extends_only_a_full_length_loop() {
        let (mut p, mut t) = example();
        t.at = p.length() - 10;
        let old_loop = p.loop_end;
        for end in [old_loop, PPQ * 2] {
            p.loop_end = end;
            let (edits, to) = t.edits(&p, Some(120.)).unwrap();
            let after = crate::edit::edited(&p, parse(&edits).unwrap()).unwrap();
            assert_eq!(after.bars, p.bars + 1);
            assert_eq!(to, t.at + 1440);
            assert_eq!(
                after.loop_end,
                if end == old_loop { after.length() } else { end }
            );
            assert_eq!(after.tracks[0].notes.last().unwrap().end(), to);
        }
    }

    #[test]
    fn reject_bad_gestures_before_preparing_audio() {
        let (p, mut t) = example();
        for bad in [
            vec![],
            vec![(0, 0, 500); 17],
            vec![(6, 0, 30)],
            vec![(0, 0, 0)],
            vec![(0, 0, u32::MAX)],
            vec![(0, 0, 5), (1, 13000, 14000)],
            vec![(0, 0, 5), (1, 8, 60), (2, 4, 12)],
        ] {
            t.keys = bad;
            assert!(t.edits(&p, None).is_err());
        }
    }
}
