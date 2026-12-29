use super::*;
use crate::{
    edit::{self, Edit},
    tuning,
};
use serde_json::json;
fn line(text: &str) -> Phrase {
    Phrase {
        track: 1,
        at: 0,
        unit: 240,
        steps: Sequence::Text(text.into()),
        lengths: None,
        degrees: None,
        gate: None,
        velocity: None,
        accents: None,
    }
}
#[test]
fn symbols_and_numeric_phrases_use_same_rhythm_and_pitch_rules() {
    for edo in tuning::POPULAR {
        for degree in [true, false] {
            let mut p = Project::blank();
            p.edo = edo;
            p.tonic = 3;
            p.scale = vec![0, 2, 4, 8];
            let mut a = line("-2 0 | 4 . -4 5 1 _ +3");
            a.degrees = Some(degree);
            a.lengths = Some(vec![3, 1, 1, 2]);
            a.accents = Some(vec![-35, 18, 55, 0]);
            let x = a.compose(&p).unwrap();
            a.steps = Sequence::Steps(vec![
                Some(-2),
                Some(0),
                Some(4),
                None,
                Some(-4),
                Some(5),
                Some(1),
                None,
                Some(3),
            ]);
            let y = a.compose(&p).unwrap();
            assert_eq!(x.notes, y.notes);
            assert_eq!(x.end, y.end);
            assert_eq!(x.cells.len(), 9);
        }
    }
}
#[test]
fn chord_text_roundtrips_and_responds_to_the_edo_at_its_place_in_an_edit() {
    let p = Project::blank();
    let mut a = line("C#5@91 Db5:2 _ | A3,0,E5^:4@108 C♯5↓");
    a.gate = Some(0.75);
    let r = a.compose(&p).unwrap();
    assert_eq!(r.cells, vec![0, 240, 720, 960, 1920]);
    assert_eq!(r.end, 2160);
    let v: Vec<_> = r
        .notes
        .iter()
        .map(|n| (n.step, n.start, n.duration, n.velocity))
        .collect();
    assert_eq!(
        v,
        vec![
            (6, 0, 180, 91),
            (7, 240, 360, 96),
            (-19, 960, 720, 108),
            (0, 960, 720, 108),
            (12, 960, 720, 108),
            (5, 1920, 180, 96)
        ]
    );
    let operations:Vec<Edit>=serde_json::from_value(json!([{"op":"settings","edo":17},{"op":"phrase","track":1,"at":30,"unit":201,"steps":"C#5 Db5"}])).unwrap();
    let out = edit::edited(&p, operations).unwrap();
    assert_eq!(out.tracks[0].notes[0].step, 6);
    assert_eq!(out.tracks[0].notes[1].step, 5);
    assert_eq!(out.tracks[0].notes[1].start, 231);
    assert!(p.tracks[0].notes.is_empty());
    assert!(
        serde_json::from_value::<Edit>(
            json!({"op":"phrase","track":1,"at":0,"unit":201,"steps":"D5","unexpected":true})
        )
        .is_err()
    );
}
#[test]
fn every_preferred_name_in_20_edos_compiles_to_the_correct_step() {
    let mut p = Project::blank();
    for edo in tuning::POPULAR {
        p.edo = edo;
        let sys = System::new(edo).unwrap();
        let table = sys.table();
        let mut a = line(&table.names.join(" "));
        a.unit = 10;
        let s = a.compose(&p).unwrap();
        assert_eq!(s.notes.len(), edo as usize);
        for (i, n) in s.notes.iter().enumerate() {
            assert_eq!(n.step, i as i32)
        }
    }
}
#[test]
fn ambiguous_duplicate_and_malformed_cells_fail_before_commit() {
    let mut p = Project::blank();
    p.edo = 12;
    for text in [
        "", "|..", "_ .", "A4 E4:", "C#5,Db5", "A4,0", "A4:0", "A4 3@128", ".@100", "D5,,0",
        "A4@60:2", "A4^999", "3:65536", "0|0|⅓", "A4@-1", "<img>", "A4:129", "A4 _:128",
    ] {
        assert!(line(text).compose(&p).is_err(), "{text}");
    }
    let mut a = line("A4 _ B5 C");
    let err = a.compose(&p).err().unwrap();
    assert!(err.contains("Позиция 4"), "{err}");
    a.unit = u32::MAX;
    a.steps = Sequence::Text("A4:90".into());
    assert!(a.compose(&p).is_err());
}
