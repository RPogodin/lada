//! Original eight-bar 19-EDO study. The small turns between adjacent steps
//! make it possible to inspect retuning, accents and ghost tracks on first open.
use crate::music::{Note, PPQ, Project, Track};

mod radio;
pub use radio::radio;

/// The same opening study, voiced with editable instruments for first launch.
pub fn wave() -> Project {
    let mut p = study();
    for (t, id) in p.tracks.iter_mut().zip([1, 31, 19, 7]) {
        let v = crate::wave::preset(id).expect("factory voice");
        t.wave = Some(v.patch);
        t.patch_name = Some(v.name);
    }
    p
}

pub fn study() -> Project {
    let mut p = Project::blank();
    p.title = crate::language::label("Тёплое течение").into();
    p.markers = vec![
        crate::music::Marker {
            bar: 1,
            name: crate::language::label("Тема").into(),
        },
        crate::music::Marker {
            bar: 5,
            name: crate::language::label("Развитие").into(),
        },
    ];
    p.bpm = 108.;
    p.tracks = vec![
        Track::new(1, crate::language::label("Мелодия").into(), 57),
        Track::new(2, crate::language::label("Ответ").into(), 118),
        Track::new(3, crate::language::label("Гармония").into(), 861),
        Track::new(4, crate::language::label("Бас").into(), 256),
    ];
    p.next_track = 5;
    p.scale = vec![0, 3, 5, 8, 11, 13, 16];
    for (t, (gain, pan)) in
        p.tracks
            .iter_mut()
            .zip([(0.98, 0.06), (0.62, -0.36), (0.42, 0.21), (0.74, 0.)])
    {
        t.gain = gain;
        t.pan = pan;
    }
    let mut put = |track: usize, at: u32, dur: u32, step: i32, velocity: u8| {
        p.tracks[track].notes.push(Note {
            modulation: Default::default(),
            bend: vec![],
            id: p.next_note,
            step,
            start: at * PPQ / 4,
            duration: dur * PPQ / 4 - 35,
            velocity,
            fine: 0.,
        });
        p.next_note += 1;
    };
    // Sixteenth-note offsets inside each bar, measured from A4.
    let a: &[(u32, u32, i32, u8)] = &[
        (0, 3, 0, 108),
        (3, 1, 3, 73),
        (4, 2, 5, 96),
        (6, 3, 8, 102),
        (10, 1, 6, 74),
        (11, 1, 5, 76),
        (12, 4, 3, 93),
    ];
    let b: &[(u32, u32, i32, u8)] = &[
        (1, 2, -3, 81),
        (3, 1, 0, 77),
        (4, 4, 5, 98),
        (9, 2, 3, 84),
        (11, 2, 2, 76),
        (13, 3, 0, 94),
    ];
    let c: &[(u32, u32, i32, u8)] = &[
        (0, 3, 0, 105),
        (3, 1, 3, 68),
        (4, 2, 5, 89),
        (6, 3, 11, 108),
        (9, 1, 10, 75),
        (10, 2, 8, 87),
        (12, 3, 5, 91),
    ];
    let d: &[(u32, u32, i32, u8)] = &[
        (0, 2, 3, 80),
        (2, 2, 0, 88),
        (5, 3, -3, 92),
        (9, 1, -2, 67),
        (10, 5, 0, 102),
    ];
    let e: &[(u32, u32, i32, u8)] = &[
        (0, 3, 8, 102),
        (3, 1, 10, 78),
        (4, 2, 11, 100),
        (6, 4, 13, 109),
        (10, 2, 11, 83),
        (13, 2, 8, 80),
    ];
    let f: &[(u32, u32, i32, u8)] = &[
        (0, 2, 5, 86),
        (3, 1, 6, 63),
        (4, 4, 8, 91),
        (8, 1, 6, 77),
        (9, 2, 5, 86),
        (12, 3, 3, 82),
    ];
    let end: &[(u32, u32, i32, u8)] = &[(0, 3, 3, 93), (3, 2, 2, 73), (6, 9, 0, 104)];
    for (bar, phrase) in [a, b, c, d, e, f, c, end].into_iter().enumerate() {
        let base = bar as u32 * 16;
        for &(at, dur, step, vel) in phrase {
            put(0, base + at, dur, step, vel);
        }
        let root = [-19, -25, -22, -27, -25, -22, -27, -19][bar];
        let third = [5, 6, 6, 5, 6, 6, 6, 5][bar];
        for (i, step) in [root, root + third, root + 11].into_iter().enumerate() {
            put(2, base, 15, step, 64 + i as u8 * 3);
        }
        put(3, base, 10, root - 19, 94);
        put(3, base + 12, 3, root - 8, 70);
        for (at, step) in [
            (2, root + 11),
            (7, root + third + 19),
            (10, root + 19),
            (14, root + 11),
        ] {
            if bar % 2 == 1 || at == 7 || at == 14 {
                put(1, base + at, 2, step, if at == 7 { 76 } else { 65 });
            }
        }
    }
    p.sort();
    p
}

/// Same score and pitches with the sampled quartet. The two versions can be
/// compared without a transposition or a tempo change.
pub fn chamber() -> Project {
    let mut p = study();
    p.title.push(' ');
    p.title.push_str(crate::language::label("· квартет"));
    p.space = 0.19;
    p.echo = 0.045;
    for (t, (id, part, gain, pan)) in p.tracks.iter_mut().zip([
        (1021, "Кларнет", 1.14, 0.07),
        (1005, "Арфа", 1.02, -0.39),
        (1010, "Альты", 0.48, 0.24),
        (1007, "Контрабас", 1.08, -0.08),
    ]) {
        t.instrument = id;
        t.name = crate::language::label(part).into();
        t.gain = gain;
        t.pan = pan;
    }
    p
}
#[test]
fn study_valid() {
    let p = study();
    p.validate().unwrap();
    assert_eq!(p.count() + 1, p.next_note as usize);
    chamber().validate().unwrap();
}
