use edo::{contrast, edit, etudes, music::*, tempo, tuning::POPULAR};
use serde_json::json;

fn pairs(p: &Project) -> impl Iterator<Item = (&Track, &Note)> {
    p.tracks
        .iter()
        .flat_map(|t| t.notes.iter().map(move |n| (t, n)))
}

#[test]
fn recommendations_use_the_same_pitches_as_a_real_retuning() {
    let mut total = 0;
    let mut worst = 0f64;
    for source in POPULAR {
        let mut p = etudes::project(source).unwrap();
        p.tracks[0].notes[0].fine = 27.55;
        for target in POPULAR {
            let change = serde_json::from_value(json!([{"op":"settings","edo":target}])).unwrap();
            let edited = edit::edited(&p, change).unwrap();
            let info = contrast::compare(&p, pairs(&p), 0, p.length(), target).unwrap();
            assert_eq!(info.notes, p.count());
            if source == target {
                assert!(info.passages.is_empty());
                assert_eq!(info.moved, 0);
            }
            let mut max = 0f64;
            for (t, n) in pairs(&p) {
                let after = edited
                    .track(t.id)
                    .unwrap()
                    .notes
                    .iter()
                    .find(|x| x.id == n.id)
                    .unwrap();
                let (step, cents) = contrast::shift(p.edo, target, n);
                assert_eq!(step, after.step);
                let actual = 1200. * (edited.frequency(after) / p.frequency(n)).log2();
                worst = worst.max((actual - cents).abs());
                max = max.max(actual.abs());
                total += 1;
            }
            assert!((max - info.max_cents).abs() <= 0.000501);
            for (i, passage) in info.passages.iter().enumerate() {
                assert!(passage.last_bar <= passage.bar + 1);
                for other in &info.passages[i + 1..] {
                    assert!(passage.to <= other.from || passage.from >= other.to);
                }
                for movement in &passage.examples {
                    let n = p
                        .track(movement.track)
                        .unwrap()
                        .notes
                        .iter()
                        .find(|n| n.id == movement.id)
                        .unwrap();
                    assert!(movement.at >= passage.from && movement.at < passage.to);
                    assert!(movement.at >= n.start && movement.at < n.end());
                    assert!(movement.shift_cents.abs() >= 1.);
                }
            }
        }
    }
    assert!(worst < 1e-8);
    println!("400 tuning pairs, {total} pitches, max discrepancy {worst} cents");
}
#[test]
fn duration_salience_follows_real_seconds_under_tempo_and_clip_edges() {
    let mut p = Project::blank();
    p.edo = 24;
    p.bpm = 120.;
    p.bars = 8;
    let bar = 4 * PPQ;
    p.loop_end = p.length();
    p.tempo = vec![tempo::Point {
        tick: 4 * bar,
        bpm: 60.,
    }];
    p.next_note = 5;
    let note = |id, start, duration, velocity, step| Note {
        id,
        step,
        start,
        duration,
        velocity,
        fine: 0.,
        bend: vec![],
        modulation: Default::default(),
    };
    p.tracks[0].notes = vec![
        note(1, 0, bar, 100, 1),
        note(2, 2 * bar, 1, 1, 1),
        note(3, 4 * bar, bar, 100, 1),
        note(4, 5 * bar, bar, 100, 0),
    ];
    let whole = contrast::compare(&p, pairs(&p), 0, p.length(), 12).unwrap();
    assert_eq!(whole.passages[0].examples[0].id, 3);
    assert_eq!(whole.at_least_25c, 3);
    let from = 4 * bar + bar / 2;
    let to = 6 * bar;
    let fragment = contrast::compare(&p, pairs(&p), from, to, 12).unwrap();
    assert_eq!(fragment.notes, 2);
    assert_eq!(fragment.passages[0].from, from);
    assert_eq!(fragment.passages[0].to, to);
    assert_eq!(fragment.passages[0].examples[0].at, from);
    assert_eq!(fragment.passages[0].seconds, 6.);
    assert_eq!(fragment.weighted_rms_cents, 28.868);
    assert!(contrast::compare(&p, pairs(&p), 0, 0, 12).is_err());
    assert!(contrast::compare(&p, pairs(&p), 0, p.length(), 1).is_err());
}
#[test]
fn showpiece_recommends_audibly_shifted_passages_beyond_the_exact_intro() {
    let p = edo::showpiece::score().unwrap();
    let intro = contrast::compare(&p, pairs(&p), 0, 16 * PPQ, 12).unwrap();
    assert_eq!(intro.moved, 0);
    let overview = contrast::compare(&p, pairs(&p), 0, p.length(), 12).unwrap();
    assert_eq!(overview.passages.len(), 3);
    assert!(overview.passages.iter().all(|s| s.bar > 4));
    for part in overview.passages {
        println!(
            "bars {}–{}, {} moved notes, weighted RMS {} cents",
            part.bar, part.last_bar, part.moved, part.weighted_rms_cents
        );
    }
}
