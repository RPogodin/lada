use edo::{
    bank::RATE,
    edit, export, midi,
    music::*,
    synth::{Cache, Region, Render},
    wav,
};
use serde_json::json;

fn score() -> Project {
    let mut p = Project::blank();
    p.bpm = 120.;
    p.echo = 0.;
    p.space = 0.;
    p.tracks[0].instrument = 251;
    edit::edited(&p,serde_json::from_value(json!([{"op":"write","track":1,"notes":[
      {"step":0,"start":0,"duration":3840,"velocity":112,"bend":[{"at":0.25,"cents":0.},{"at":0.5,"cents":700.},{"at":0.75,"cents":700.},{"at":1.0,"cents":-380.}]},
      {"step":-19,"start":0,"duration":3840,"velocity":92},
      {"step":-7,"start":1920,"duration":960,"velocity":74,"bend":[{"at":0.,"cents":-88.},{"at":0.25,"cents":79.},{"at":1.,"cents":0.}]}
    ]}])).unwrap()).unwrap()
}
#[test]
fn reverse_at_capacity_keeps_both_endpoints() {
    let mut p = score();
    let points: Vec<_> = (1..=64)
        .map(|i| Bend {
            at: i as f64 / 65.,
            cents: i as f64 * 1.25,
        })
        .collect();
    let mut reversed = points.clone();
    reverse_bend(&mut reversed);
    assert_eq!(reversed.len(), 66);
    p.tracks[0].notes[0].bend = reversed.clone();
    p.validate().unwrap();
    for i in 0..=1024 {
        let t = i as f64 / 1024.;
        assert!((bend_at(&points, t) - bend_at(&reversed, 1. - t)).abs() < 1e-9);
    }
    p.tracks[0].notes[0].bend.insert(
        1,
        Bend {
            at: 0.0001,
            cents: 0.,
        },
    );
    assert!(p.validate().is_err());
}
#[test]
fn pulse_and_pitch_roundtrip() {
    let p = score();
    for from in [0, 1320] {
        let bytes = export::midi(
            &p,
            Region {
                from,
                ..Default::default()
            },
        )
        .unwrap();
        let (q, report) = midi::import(&bytes, "Expressions", 31, 440., true).unwrap();
        assert_eq!(report.curved_notes, 2);
        assert_eq!(report.ignored_bends, 0);
        assert_eq!(report.notes, 3);
        for n in &p.tracks[0].notes {
            let m = q.tracks[0]
                .notes
                .iter()
                .find(|m| m.velocity == n.velocity)
                .unwrap();
            assert_eq!(n.start.saturating_sub(from), m.start);
            assert_eq!(n.end() - from, m.end());
            let mut max = 0f64;
            for k in n.start.max(from)..n.end() {
                let original = p.frequency_at(n, k);
                let imported = q.frequency_at(m, k - from);
                max = max.max((1200. * (original / imported).log2()).abs());
            }
            println!(
                "v{}, from {from}, max {max:.4} cents, {} points",
                n.velocity,
                m.bend.len()
            );
            assert!(max < 0.7);
        }
    }
}

#[test]
fn pitched_render_and_seek() {
    let mut p = score();
    p.tracks[0].notes.retain(|n| n.velocity == 112);
    for (from, ideal) in [(0, 440.), (2180, 440. * 2f64.powf(7. / 12.))] {
        let mut r = Render::new(
            &p,
            Region {
                from,
                ..Default::default()
            },
            &mut Cache::default(),
            &|_| unreachable!(),
        )
        .unwrap();
        let audio: Vec<_> = (0..RATE / 4).map(|_| r.frame()[0]).collect();
        let (hz, _) = wav::pitch(&audio).unwrap();
        assert!((hz - ideal).abs() < 0.7, "detected {hz}, expected {ideal}");
    }
}
#[test]
fn invert_and_reverse_preserve_motion() {
    let p = score();
    let altered = edit::edited(
        &p,
        serde_json::from_value(json!([
          {"op":"develop","track":1,"from":0,"to":3840,"at":3840,"reverse":true,"invert_around":0}
        ]))
        .unwrap(),
    )
    .unwrap();
    let originals = &p.tracks[0].notes;
    for n in originals {
        let m = altered.tracks[0]
            .notes
            .iter()
            .find(|m| m.velocity == n.velocity && m.start >= 3840)
            .unwrap();
        assert_eq!(m.start, 7680 - n.end());
        for i in 0..=n.duration {
            let a = p.frequency_at(n, n.start + i);
            let b = altered.frequency_at(m, m.end() - i);
            assert!((a * b - 440. * 440.).abs() < 1e-5);
        }
    }
    for points in [
        json!([{"at":0.9,"cents":5.},{"at":0.8,"cents":2.}]),
        json!([{"at":0.1,"cents":1201.}]),
        json!([{"at":1.1,"cents":3.}]),
    ] {
        assert!(
            edit::edited(
                &p,
                serde_json::from_value(json!([{"op":"bend","track":1,"ids":[1],"points":points}]))
                    .unwrap()
            )
            .is_err()
        );
    }
}

#[test]
fn consonance_is_relative_to_each_voice() {
    for edo in edo::tuning::POPULAR {
        for exact in [true, false] {
            let p=edit::edited(&score(),serde_json::from_value(json!([
                {"op":"settings","edo":edo,"keep_pitch":true},
                {"op":"add_track","instrument":499,"name":"Интервалы"},
                {"op":"harmonize","track":1,"destination":2,"ids":[1,3],"ratios":["11/9","3/2","4/5"],"exact":exact}
            ])).unwrap()).unwrap();
            let voices = p.track(2).unwrap();
            assert_eq!(voices.notes.len(), 6);
            for n in p.track(1).unwrap().notes.iter().filter(|n| n.id != 2) {
                for fraction in [11. / 9f64, 1.5, 0.8] {
                    let expected = if exact {
                        fraction
                    } else {
                        (edo::tuning::nearest(edo, fraction) as f64 / edo as f64).exp2()
                    };
                    for at in [n.start, n.start + n.duration / 2, n.end()] {
                        let root = p.frequency_at(n, at);
                        assert!(voices.notes.iter().any(|v| v.start == n.start
                            && (p.frequency_at(v, at) / root - expected).abs() < 1e-8));
                    }
                }
            }
        }
    }
    for ratio in ["1/1", "2/0", "33/1", "3/2 4/5", "0/2"] {
        assert!(
            edit::edited(
                &score(),
                serde_json::from_value(
                    json!([{"op":"harmonize","track":1,"ids":[1],"ratios":[ratio]}])
                )
                .unwrap()
            )
            .is_err()
        );
    }
}

#[test]
fn split_and_merge_keep_the_pitch_at_every_tick() {
    let p = score();
    let t = &p.tracks[0];
    let source = t.notes.iter().find(|n| n.velocity == 112).unwrap();
    for cut in [1, 239, 960, 1920, 3013, 3839] {
        let after = edit::edited(
            &p,
            serde_json::from_value(json!([{"op":"split","track":1,"at":cut,"ids":[source.id]}]))
                .unwrap(),
        )
        .unwrap();
        let other_id = p.next_note;
        let restored = edit::edited(
            &after,
            serde_json::from_value(json!([{"op":"join","track":1,"ids":[other_id,source.id]}]))
                .unwrap(),
        )
        .unwrap();
        let back = restored.tracks[0]
            .notes
            .iter()
            .find(|n| n.id == source.id)
            .unwrap();
        assert_eq!(back.duration, source.duration);
        for tick in 0..source.end() {
            let id = if tick < cut { source.id } else { other_id };
            let part = after.tracks[0].notes.iter().find(|n| n.id == id).unwrap();
            let f = p.frequency_at(source, tick);
            assert!((f - after.frequency_at(part, tick)).abs() < 1e-8);
            assert!((f - restored.frequency_at(back, tick)).abs() < 1e-8);
        }
    }
    assert!(
        edit::edited(
            &p,
            serde_json::from_value(json!([{"op":"join","track":1,"ids":[1,2]}])).unwrap()
        )
        .is_err()
    );
}
