//! The same gestures must survive step edits, drafts, timing changes and
//! round trips through a document. No GUI or plug-in is required here.
use edo::{
    edit,
    modulation::Axis,
    music::*,
    synth::{Cache, Region, Render},
    temperament::Temperament,
};
use serde_json::{Value, json};

fn change(p: &Project, ops: Value) -> edo::Result<Project> {
    edit::edited(p, serde_json::from_value(ops).unwrap())
}
fn blank() -> Project {
    let mut p = Project::blank();
    p.edo = 24;
    p.bpm = 120.;
    p.echo = 0.;
    p.space = 0.;
    p.tracks[0].tone.pure = true;
    p
}

#[test]
fn harmonic_anchors_follow_the_sounding_bass_only_and_keep_inner_detours() {
    let base = change(
        &blank(),
        json!([
            {"op":"add_track","name":"Root","instrument":1},
            {"op":"stroke","track":2,"points":[[0,-1200],[959,-1192],[960,-1192]],"tolerance":0},
            {"op":"stroke","track":2,"points":[[960,-1100],[1920,-1100]]}
        ]),
    )
    .unwrap();
    let stroke =
        json!({"op":"stroke","track":1,"fit_bass":true,"points":[[0,400],[480,445],[960,408]]});
    let fit = change(&base, json!([stroke])).unwrap();
    let n = &fit.tracks[0].notes[0];
    let origin = 1200.0 * 1.25f64.log2();
    for (tick, expected) in [(0, origin), (480, origin + 45.), (960, origin + 8.)] {
        assert!((fit.cents(n.step) + n.fine + n.bend_at_tick(tick) - expected).abs() < 1e-6);
    }
    let mut muted = base;
    muted.tracks[1].mute = true;
    let free = change(&muted, json!([stroke])).unwrap();
    let n = &free.tracks[0].notes[0];
    assert_eq!(free.cents(n.step) + n.fine + n.bend_at_tick(480), 445.);
}
fn render(p: &Project) -> Render {
    Render::new(
        p,
        Region::default(),
        &mut Cache::default(),
        &|_| unreachable!(),
    )
    .unwrap()
}
fn z(n: &Note, axis: Axis, tick: u32) -> f64 {
    axis.value(&n.modulation, (tick - n.start) as f64 / n.duration as f64)
}
#[test]
fn all_lanes_survive_midi_roundtrips_with_separate_polyphonic_controls() {
    let mut p = change(
        &blank(),
        json!([
            {"op":"stroke","track":1,"points":[[0,12.25],[960,46.25]]},
            {"op":"stroke","track":1,"points":[[0,390],[960,420]]},
            {"op":"stroke","track":1,"points":[[960,113],[1920,166]]}
        ]),
    )
    .unwrap();
    for axis in Axis::ALL {
        p = change(
            &p,
            json!([
                {"op":"depth","track":1,"axis":axis,"ids":[1],"points":[[0,16],[480,105],[960,32]]},
                {"op":"depth","track":1,"axis":axis,"ids":[2],"points":[[0,100],[960,64]]}
            ]),
        )
        .unwrap();
    }
    let r = Region {
        track: Some(1),
        ..Default::default()
    };
    for bytes in [
        edo::export::midi(&p, r),
        edo::export::midi_tracks(&p, r),
        edo::export::mpe(&p, r),
    ] {
        let mut bytes = bytes.unwrap();
        let (q, report) = edo::midi::import(&bytes, "Z", 24, 440., true).unwrap();
        assert_eq!(report.modulated_notes, 2);
        assert_eq!(q.count(), 3);
        let imported = &q.tracks[0].notes;
        assert!(imported[2].modulation.is_empty());
        for (src, dest) in p.tracks[0].notes.iter().zip(imported).take(2) {
            for axis in Axis::ALL {
                for t in 0..960 {
                    let error = (z(src, axis, t) - z(dest, axis, t)).abs();
                    assert!(error < 1.6, "{:?} at {} drifted by {}", axis, t, error);
                }
            }
        }
        let index = bytes.windows(6).position(|w| w == b"Lada.Z").unwrap();
        bytes[index] = b'X';
        let (ordinary, _) = edo::midi::import(&bytes, "Other", 24, 440., true).unwrap();
        assert!(
            ordinary.tracks[0]
                .notes
                .iter()
                .all(|n| n.modulation.high.is_empty())
        );
    }
}

#[test]
fn absolute_cent_stroke_uses_the_same_pitch_in_every_grid() {
    let mut p = blank();
    p.reference_hz = 432.;
    for preset in [
        None,
        Some(Temperament::Slendro),
        Some(Temperament::Just),
        Some(Temperament::Pelog),
    ] {
        for edo in [2, 5, 7, 9, 12, 19, 24, 31, 53, 600] {
            p.temperament = preset;
            p.edo = preset.map_or(edo, |t| t.rows());
            let data = [
                (11, -351.17),
                (420, -40.54),
                (439, 11.67),
                (903, 41.99),
                (936, 177.12),
            ];
            let score = change(&p, json!([{"op":"stroke","track":1,"points":data}])).unwrap();
            assert_eq!(score.count(), 1);
            let n = &score.tracks[0].notes[0];
            for (tick, cents) in data {
                let actual = 1200. * (score.frequency_at(n, tick) / 432.).log2();
                assert!(
                    (actual - cents).abs() < 0.501,
                    "{preset:?} {edo}: {actual} vs {cents}"
                );
            }
            assert!(n.modulation.blend);
            assert_eq!(
                serde_json::from_slice::<Project>(&serde_json::to_vec(&score).unwrap()).unwrap(),
                score
            );
        }
    }
}

#[test]
fn wide_pitch_splits_do_not_restart_other_axes_or_lose_the_first_id() {
    let p = change(
        &blank(),
        json!([{"op":"stroke","track":1,"velocity":81,"points":[[120,0],[1320,21]]},
        {"op":"depth","track":1,"ids":[1],"axis":"level","points":[[120,5],[1320,125]]}]),
    )
    .unwrap();
    let moved = change(
        &p,
        json!([{"op":"stroke","track":1,"replace":1,"points":[[120,-4200],[1320,2130]]}]),
    )
    .unwrap();
    assert!(moved.count() > 1);
    let mut next = 120;
    for n in &moved.tracks[0].notes {
        assert_eq!(n.velocity, 81);
        assert_eq!(n.start, next);
        next = n.end();
        for t in n.start..=n.end() {
            let time = (t - 120) as f64 / 1200.;
            assert!((z(n, Axis::Level, t) - (5. + 120. * time)).abs() < 1e-6);
            let pitch = 1200. * (moved.frequency_at(n, t) / 440.).log2();
            assert!((pitch - (-4200. + 6330. * time)).abs() < 1e-6);
        }
    }
    assert_eq!(moved.tracks[0].notes[0].id, 1);
    assert_eq!(next, 1320);
}

#[test]
fn plane_clips_to_each_sounding_note_and_preserves_every_other_axis() {
    let orig = change(
        &blank(),
        json!([
            {"op":"stroke","track":1,"points":[[0,50],[1000,90]]},
            {"op":"stroke","track":1,"points":[[250,450],[750,90]]},
            {"op":"stroke","track":1,"points":[[900,120],[1000,80]]},
            {"op":"depth","axis":"low","track":1,"ids":[2],"points":[[250,0],[750,127]]}
        ]),
    )
    .unwrap();
    let p = change(
        &orig,
        json!([{"op":"depth","track":1,"axis":"level","points":[[100,21],[600,71],[900,101]]}]),
    )
    .unwrap();
    let notes = &p.tracks[0].notes;
    assert_eq!(
        notes[1].modulation.low,
        orig.tracks[0].notes[1].modulation.low
    );
    assert_eq!(notes[2], orig.tracks[0].notes[2]);
    for t in 0..=1000 {
        let v = if (100..=900).contains(&t) {
            11. + 0.1 * t as f64
        } else {
            127.
        };
        assert!((z(&notes[0], Axis::Level, t) - v).abs() < 1e-6);
        if (250..=750).contains(&t) {
            assert!((z(&notes[1], Axis::Level, t) - v).abs() < 1e-6);
        }
    }
    let one = change(
        &p,
        json!([{"op":"depth","track":1,"axis":"level","ids":[2],"points":[]}]),
    )
    .unwrap();
    assert_eq!(one.tracks[0].notes[1], orig.tracks[0].notes[1]);
    assert_eq!(one.tracks[0].notes[0], notes[0]);
    assert!(
        change(
            &p,
            json!([{"op":"depth","axis":"level","track":1,"points":[]}])
        )
        .is_err()
    );
    let tapped = change(
        &p,
        json!([{"op":"depth","axis":"high","track":1,"points":[[750,85]]}]),
    )
    .unwrap();
    assert_eq!(tapped.tracks[0].notes[1], notes[1]);
    assert_eq!(z(&tapped.tracks[0].notes[0], Axis::High, 750), 85.);
}

#[test]
fn each_lane_is_audible_and_survives_step_operations() {
    let p = change(
        &blank(),
        json!([{"op":"stroke","track":1,"points":[[0,17.2],[960,-6.8]]}]),
    )
    .unwrap();
    let mut all = p.clone();
    for axis in [
        "pressure", "slide", "low", "high", "compress", "drive", "level",
    ] {
        let op =
            json!([{"op":"depth","track":1,"axis":axis,"points":[[0,10.5],[310,111.125],[960,4]]}]);
        let changed = change(&p, op.clone()).unwrap();
        let mut a = render(&p);
        let mut b = render(&changed);
        let mut error = 0.;
        for _ in 0..24000 {
            let x = a.frame()[0];
            let y = b.frame()[0];
            assert!(y.is_finite());
            error += (x - y).abs();
        }
        assert!(error > 0.001, "{axis} {error}");
        all = change(&all, op).unwrap();
    }
    let joined = change(
        &all,
        json!([
            {"op":"split","track":1,"ids":[1],"at":339},
            {"op":"join","track":1,"ids":[1,2]},
            {"op":"develop","track":1,"from":0,"to":960,"at":960,"reverse":true}
        ]),
    )
    .unwrap();
    for axis in Axis::ALL {
        for tick in 0..=960 {
            let v = z(&all.tracks[0].notes[0], axis, tick);
            for (i, t) in [(0, tick), (1, 1920 - tick)] {
                assert!((v - z(&joined.tracks[0].notes[i], axis, t)).abs() < 1e-6);
            }
        }
    }
}
#[test]
fn stacked_unisons_do_not_multiply_level_or_write_back_to_the_score() {
    let ink = json!({"op":"stroke","track":1,"points":[[0,0],[960,50]]});
    let single = change(&blank(), json!([ink])).unwrap();
    let chord = change(&single, json!([ink, ink])).unwrap();
    let mut a = render(&single);
    let mut b = render(&chord);
    let mut peak = 0f32;
    for _ in 0..24000 {
        peak = peak.max((a.frame()[0] - b.frame()[0]).abs());
    }
    assert!(peak < 1e-6, "{peak}");
    assert!(
        chord.tracks[0]
            .notes
            .iter()
            .all(|n| n.modulation.level.is_empty())
    );
}

#[test]
fn malformed_gestures_leave_the_source_unchanged() {
    let original = blank();
    for bad in [
        json!({"op":"stroke","track":1,"points":[[0,0],[0,200]]}),
        json!({"op":"stroke","track":1,"points":[[1,4801],[400,200]]}),
        json!({"op":"depth","track":1,"axis":"low","points":[[110,130]]}),
        json!({"op":"depth","track":1,"axis":"low","points":[[110,79]],"ids":[1,1]}),
        json!({"op":"depth","track":1,"axis":"low","points":[[400,77]]}),
        json!({"op":"stroke","track":1,"replace":7,"points":[[110,13],[230,18]]}),
    ] {
        assert!(
            change(
                &original,
                json!([{"op":"stroke","track":1,"points":[[0,0],[320,45]]},bad])
            )
            .is_err()
        );
        assert_eq!(original.count(), 0);
    }
}
