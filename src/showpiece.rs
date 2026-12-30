//! "Пока горит окно" — an original 32-bar melodic arrangement in 31 EDO.
//! Positions and lengths in the sketches below are sixteenths. The first
//! section moves away from 12 EDO. The 8–9 turn becomes a neutral third.
use crate::{
    Result,
    automation::Point,
    edit,
    modulation::{Control, Modulation},
    morph::Morph,
    music::{Bend, Marker, Note, PPQ, Project, Track},
    tempo,
};

type Tap = (u32, u32, i32, u8);
const BAR: u32 = 4 * PPQ;
const A: &[Tap] = &[
    (0, 3, 5, 93),
    (3, 1, 8, 76),
    (4, 3, 13, 106),
    (7, 1, 8, 71),
    (8, 2, 5, 92),
    (11, 4, 0, 103),
];
const B: &[Tap] = &[
    (0, 2, -5, 87),
    (3, 2, 0, 101),
    (6, 2, 5, 94),
    (8, 3, 8, 103),
    (11, 1, 5, 71),
    (12, 2, 0, 92),
];
const C: &[Tap] = &[
    (2, 2, 0, 96),
    (4, 3, 8, 101),
    (7, 2, 5, 82),
    (9, 2, 0, 95),
    (12, 4, -5, 88),
];
const D: &[Tap] = &[
    (0, 3, -8, 95),
    (4, 2, -5, 76),
    (7, 4, 0, 103),
    (12, 2, 5, 83),
    (14, 1, 8, 72),
];
const TURN: &[Tap] = &[
    (0, 3, 5, 99),
    (3, 1, 9, 83),
    (4, 3, 13, 109),
    (7, 1, 9, 81),
    (8, 2, 8, 97),
    (11, 4, 5, 101),
];
const CALL: &[Tap] = &[
    (0, 3, 18, 110),
    (3, 1, 13, 79),
    (4, 1, 9, 81),
    (5, 3, 8, 103),
    (9, 2, 5, 90),
    (11, 4, 0, 104),
];
const REPLY: &[Tap] = &[
    (0, 2, 0, 88),
    (3, 1, 5, 77),
    (4, 4, 8, 102),
    (9, 2, 13, 98),
    (11, 1, 14, 72),
    (12, 3, 13, 96),
];
const HIGH: &[Tap] = &[
    (0, 3, 21, 108),
    (3, 1, 18, 81),
    (4, 3, 13, 99),
    (8, 2, 8, 90),
    (10, 1, 9, 77),
    (11, 4, 13, 100),
];
const OPEN: &[Tap] = &[
    (0, 2, 4, 100),
    (3, 3, 0, 87),
    (6, 2, -5, 91),
    (8, 5, 4, 108),
    (14, 2, 13, 79),
];
const FINAL: &[Tap] = &[
    (0, 3, 5, 98),
    (3, 1, 9, 83),
    (4, 2, 8, 101),
    (6, 2, 5, 84),
    (8, 7, 0, 99),
];
const LIFT: &[Tap] = &[
    (0, 3, 13, 93),
    (4, 3, 18, 107),
    (7, 1, 21, 76),
    (8, 3, 25, 103),
    (11, 1, 21, 81),
    (12, 4, 18, 94),
];
const END: &[Tap] = &[
    (0, 2, 5, 98),
    (3, 1, 9, 76),
    (4, 3, 8, 95),
    (7, 1, 5, 77),
    (8, 8, 0, 98),
];

#[derive(Clone, Copy)]
struct Chord {
    bass: i32,
    body: [i32; 3],
    harp: [i32; 4],
}
const AM: Chord = Chord {
    bass: 0,
    body: [-23, -13, -5],
    harp: [-31, -13, -5, 8],
};
// In the refrain the seventh is lowered by one 31 EDO step. On the G
// chord both the melody and its backing meet on the neutral third.
const AM7: Chord = Chord {
    bass: 0,
    body: [-23, -13, -6],
    harp: [-31, -13, -6, 8],
};
const GNEUTRAL: Chord = Chord {
    bass: -5,
    body: [-27, -18, -11],
    harp: [-27, -18, -5, 4],
};
const F: Chord = Chord {
    bass: -10,
    body: [-31, -23, -13],
    harp: [-23, -13, 0, 8],
};
const DM: Chord = Chord {
    bass: -18,
    body: [-31, -23, -10],
    harp: [-18, -10, 0, 8],
};
const G: Chord = Chord {
    bass: -5,
    body: [-26, -18, -13],
    harp: [-26, -18, -5, 5],
};
const EM: Chord = Chord {
    bass: -13,
    body: [-26, -18, -5],
    harp: [-26, -13, -5, 5],
};
const E: Chord = Chord {
    bass: -13,
    body: [-34, -26, -18],
    harp: [-26, -13, -3, 5],
};
const CNEUTRAL: Chord = Chord {
    bass: -23,
    body: [-23, -14, -5],
    harp: [-23, -14, -5, 8],
};
const NEUTRAL: Chord = Chord {
    bass: 0,
    body: [-22, -13, -6],
    harp: [-22, -13, 0, 9],
};
const CLOSE: Chord = Chord {
    bass: 0,
    body: [-31, -13, -8],
    harp: [-31, -13, 0, 9],
};

const LEAD: usize = 0;
const WIND: usize = 1;
const HARP: usize = 2;
const BED: usize = 3;
const BASS: usize = 4;
const CELLO: usize = 5;
const GLASS: usize = 6;

fn inflection(part: usize, bar: u32, length: u32) -> Modulation {
    fn points(line: &[(f64, f64)]) -> Vec<Control> {
        line.iter()
            .map(|&(at, value)| Control { at, value })
            .collect()
    }
    match part {
        // The flute leans into the reply and runs out of air before
        // releasing the note. Broader swells during its four-bar solo.
        WIND if length >= 5 => {
            let peak = if (16..20).contains(&bar) { 40. } else { 27. };
            let turn = if length >= 7 { 0.59 } else { 0.42 };
            Modulation {
                pressure: points(&[
                    (0., 0.),
                    (0.18, peak * 0.68),
                    (turn, peak),
                    (0.84, peak * 0.34),
                    (1., 0.),
                ]),
                slide: points(&[(0., 44.), (0.12, 66.), (turn, 78.), (0.85, 59.), (1., 36.)]),
                ..Default::default()
            }
        }
        // Open the bell attack on the longer notes of the refrain.
        LEAD if (8..16).contains(&bar) || (20..28).contains(&bar) => {
            if length < 3 {
                return Modulation::default();
            }
            Modulation {
                pressure: points(&[(0., 0.), (0.25, 12.), (0.7, 5.), (1., 0.)]),
                slide: points(&[(0., 68.), (0.08, 80.), (0.38, 65.), (1., 45.)]),
                ..Default::default()
            }
        }
        _ => Modulation::default(),
    }
}
fn phrase(p: &mut Project, part: usize, bar: u32, sketch: &[Tap]) {
    for &(at, len, step, velocity) in sketch {
        let id = p.next_note;
        p.next_note += 1;
        let gap = match part {
            LEAD => 29,
            WIND => 28,
            HARP => 48,
            BED => 12,
            BASS => 36,
            _ => 30,
        };
        let late = match part {
            HARP => {
                if at % 4 == 0 {
                    3
                } else {
                    13
                }
            }
            WIND => 10,
            CELLO => 7,
            LEAD if at % 2 == 1 => 9,
            _ => 0,
        };
        let mut bend = vec![];
        if part == LEAD && len >= 3 && matches!(step, 13 | 18 | 21 | 25) && bar >= 4 {
            bend = vec![
                Bend {
                    at: 0.,
                    cents: -16.,
                },
                Bend {
                    at: 0.115,
                    cents: 1.75,
                },
                Bend {
                    at: 0.25,
                    cents: 0.,
                },
            ];
        }
        if part == WIND && len >= 6 {
            bend = vec![
                Bend { at: 0., cents: -9. },
                Bend {
                    at: 0.11,
                    cents: 0.,
                },
                Bend {
                    at: 0.84,
                    cents: 1.,
                },
                Bend { at: 1., cents: -7. },
            ];
        }
        p.tracks[part].notes.push(Note {
            modulation: inflection(part, bar, len),
            id,
            start: bar * BAR + at * PPQ / 4 + late,
            duration: len * PPQ / 4 - gap - late,
            step,
            velocity,
            fine: 0.,
            bend,
        });
    }
}
fn line(points: &[(u32, f64)]) -> Vec<Point> {
    points
        .iter()
        .map(|&(bar, value)| Point {
            tick: BAR * bar,
            value,
        })
        .collect()
}

/// Build it with the same edits, tempo map and voice engine as a user project.
pub fn score() -> Result<Project> {
    let mut p = Project::blank();
    p.title = crate::language::label("Пока горит окно").into();
    p.edo = 31;
    p.bars = 32;
    p.loop_end = p.length();
    p.loop_on = false;
    p.space = 0.21;
    p.echo = 0.105;
    p.master = 0.91;
    p.scale = vec![0, 5, 8, 9, 13, 14, 18, 21, 23, 25, 26, 28];
    p.bpm = 108.;
    p.tempo = [
        (6, 110.),
        (7, 112.),
        (8, 114.),
        (16, 100.),
        (18, 103.),
        (19, 108.),
        (20, 114.),
        (28, 108.),
        (30, 104.),
        (31, 94.),
    ]
    .into_iter()
    .map(|(bar, bpm)| tempo::Point {
        tick: bar * BAR,
        bpm,
    })
    .collect();
    p.markers = [
        (1, "Тема · 12"),
        (5, "Переход"),
        (9, "Припев · 31"),
        (17, "Флейта"),
        (21, "Возвращение"),
        (29, "Кода"),
    ]
    .into_iter()
    .map(|(bar, name)| Marker {
        bar,
        name: crate::language::label(name).into(),
    })
    .collect();
    p.tracks = [
        ("Тема", 57, 1.08, -0.05),
        ("Флейта", 1022, 1.07, 0.22),
        ("Арфа", 1005, 0.87, -0.41),
        ("Облако", 861, 0.37, 0.09),
        ("Бас", 256, 0.86, 0.),
        ("Пиццикато", 1009, 0.92, 0.24),
        ("Стекло", 712, 0.44, 0.43),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (part, id, gain, pan))| {
        let mut t = Track::new(i as u32 + 1, crate::language::label(part).into(), id);
        t.color = i as u8;
        t.gain = gain;
        t.pan = pan;
        t
    })
    .collect();
    p.next_track = p.tracks.len() as u32 + 1;
    p.tracks[LEAD].tone.brightness = 17;
    p.tracks[LEAD].tone.width = 43;
    p.tracks[LEAD].tone.release = 68;
    p.tracks[BED].tone.width = 76;
    p.tracks[BED].tone.release = 50;
    p.tracks[BASS].tone.brightness = -26;
    p.tracks[HARP].tone.release = 65;
    p.tracks[LEAD].automation.expression = line(&[
        (0, 0.83),
        (7, 0.9),
        (8, 1.),
        (15, 0.98),
        (16, 0.74),
        (19, 0.82),
        (20, 1.),
        (27, 1.),
        (29, 0.86),
        (32, 0.78),
    ]);
    p.tracks[WIND].automation.expression = line(&[
        (0, 0.76),
        (11, 0.86),
        (15, 0.84),
        (16, 1.),
        (19, 1.),
        (20, 0.81),
        (26, 0.87),
        (31, 0.7),
    ]);
    p.tracks[HARP].automation.pan = line(&[
        (0, 0.12),
        (10, -0.1),
        (16, 0.17),
        (21, 0.),
        (26, -0.14),
        (31, 0.2),
    ]);
    p.tracks[BED].automation.expression = line(&[
        (0, 0.1),
        (3, 0.71),
        (7, 1.),
        (15, 1.),
        (16, 0.64),
        (19, 0.8),
        (20, 1.),
        (28, 0.74),
        (31, 0.53),
        (32, 0.),
    ]);
    p.tracks[GLASS].automation.pan = line(&[
        (0, -0.35),
        (8, 0.25),
        (18, -0.7),
        (20, 0.26),
        (24, -0.05),
        (32, -0.65),
    ]);
    // The string bass answers in the rests of the lead. All notes have pitch.
    let chords = [
        AM, F, DM, G, AM, F, DM, E, AM7, F, DM, GNEUTRAL, NEUTRAL, F, EM, AM7, CNEUTRAL, GNEUTRAL,
        DM, E, AM7, F, DM, GNEUTRAL, NEUTRAL, F, EM, AM7, F, DM, EM, CLOSE,
    ];
    let lead: [&[Tap]; 32] = [
        A,
        B,
        C,
        D,
        TURN,
        B,
        &[
            (0, 4, 13, 102),
            (5, 1, 14, 75),
            (6, 3, 13, 97),
            (10, 3, 8, 84),
        ],
        &[
            (0, 3, 5, 95),
            (4, 2, -3, 84),
            (7, 4, 5, 99),
            (14, 2, 13, 81),
        ],
        CALL,
        REPLY,
        HIGH,
        OPEN,
        &[
            (0, 3, 18, 103),
            (3, 1, 13, 82),
            (4, 4, 9, 105),
            (9, 2, 5, 92),
            (11, 4, 0, 100),
        ],
        LIFT,
        TURN,
        FINAL,
        &[(0, 3, -5, 84), (5, 3, 0, 76)],
        &[(10, 2, 4, 70), (13, 3, 0, 88)],
        &[(0, 3, 0, 80), (4, 3, 8, 88)],
        &[
            (0, 3, -3, 80),
            (4, 3, 5, 92),
            (8, 2, 13, 99),
            (11, 2, 14, 84),
            (13, 2, 18, 95),
        ],
        CALL,
        REPLY,
        HIGH,
        OPEN,
        &[
            (0, 3, 18, 107),
            (3, 1, 13, 78),
            (4, 4, 9, 109),
            (9, 2, 5, 91),
            (11, 4, 0, 98),
        ],
        LIFT,
        &[
            (0, 3, 26, 108),
            (4, 3, 23, 94),
            (7, 1, 21, 82),
            (8, 3, 18, 98),
            (12, 2, 13, 94),
            (14, 1, 9, 80),
        ],
        END,
        B,
        &[(0, 3, 13, 90), (4, 2, 9, 73), (6, 3, 8, 89), (11, 3, 5, 86)],
        &[(0, 4, 5, 85), (6, 2, -5, 78), (10, 4, -3, 90)],
        &[(0, 12, 0, 94)],
    ];
    for (bar, (&chord, melody)) in chords.iter().zip(lead).enumerate() {
        let k = bar as u32;
        let chorus = (8..16).contains(&k) || (20..28).contains(&k);
        let bridge = (16..20).contains(&k);
        phrase(&mut p, LEAD, k, melody);
        let [a, b, c] = chord.body;
        if k > 0 {
            let vel = if chorus { 78 } else { 68 };
            phrase(
                &mut p,
                BED,
                k,
                &[(0, 15, a, vel), (0, 15, b, vel - 3), (0, 15, c, vel - 5)],
            );
        }
        let root = chord.bass - 62;
        if chorus {
            phrase(
                &mut p,
                BASS,
                k,
                &[
                    (0, 5, root, 103),
                    (6, 2, root + 31, 81),
                    (9, 3, root, 96),
                    (13, 2, root + 18, 79),
                ],
            );
            phrase(
                &mut p,
                CELLO,
                k,
                &[
                    (2, 3, root + 31, 91),
                    (7, 2, b, 82),
                    (11, 3, c, 75),
                    (14, 2, root + 31, 89),
                ],
            );
        } else if (2..=30).contains(&k) {
            if bridge || k > 27 {
                phrase(&mut p, BASS, k, &[(0, 13, root, 80)]);
            } else {
                phrase(&mut p, BASS, k, &[(0, 8, root, 92), (10, 4, root + 18, 77)]);
            }
        } else if k == 31 {
            phrase(&mut p, BASS, k, &[(0, 12, root, 82)]);
        }
        let [a, b, c, d] = chord.harp;
        if k == 31 {
            phrase(
                &mut p,
                HARP,
                k,
                &[
                    (0, 9, a, 82),
                    (1, 9, b, 78),
                    (2, 9, c, 74),
                    (3, 8, d, 70),
                    (6, 6, b + 31, 72),
                ],
            );
        } else if k == 15 || k == 27 {
            phrase(
                &mut p,
                HARP,
                k,
                &[(0, 4, a, 86), (3, 4, b, 78), (6, 5, c, 81), (9, 6, d, 80)],
            );
        } else if chorus {
            phrase(
                &mut p,
                HARP,
                k,
                &[
                    (0, 4, a, 90),
                    (3, 3, b, 74),
                    (6, 3, c, 82),
                    (8, 2, d, 92),
                    (10, 3, b, 76),
                    (13, 3, c, 83),
                ],
            );
        } else if k % 2 == 0 {
            phrase(
                &mut p,
                HARP,
                k,
                &[(0, 4, a, 87), (6, 3, b, 75), (10, 4, c, 79), (14, 2, d, 74)],
            );
        } else {
            phrase(
                &mut p,
                HARP,
                k,
                &[(1, 5, b, 79), (5, 4, c, 81), (9, 3, d, 80), (12, 4, b, 72)],
            );
        }
        if (20..28).contains(&k) || k == 7 || k == 15 {
            phrase(&mut p, GLASS, k, &[(0, 3, d + 31, 72), (10, 4, c + 31, 62)]);
        }
    }
    let answers: &[(u32, &[Tap])] = &[
        (3, &[(10, 5, 13, 87)]),
        (5, &[(10, 5, 18, 89)]),
        (6, &[(3, 8, 21, 88)]),
        (7, &[(5, 5, 13, 85), (11, 4, 18, 91)]),
        (9, &[(0, 6, 21, 92), (7, 6, 18, 93)]),
        (11, &[(3, 7, 13, 93), (11, 4, 18, 96)]),
        (13, &[(1, 6, 8, 88), (8, 7, 13, 96)]),
        (15, &[(7, 8, 18, 91)]),
        (
            16,
            &[
                (0, 5, 17, 111),
                (5, 3, 13, 92),
                (9, 2, 9, 87),
                (11, 5, 8, 107),
            ],
        ),
        (17, &[(0, 4, 4, 95), (4, 5, 13, 109), (10, 5, 20, 95)]),
        (
            18,
            &[
                (0, 6, 21, 108),
                (6, 3, 18, 96),
                (9, 2, 14, 92),
                (11, 5, 13, 107),
            ],
        ),
        (19, &[(0, 4, 5, 99), (5, 4, 13, 97), (10, 5, 18, 104)]),
        (20, &[(6, 4, 13, 91), (11, 5, 18, 94)]),
        (21, &[(0, 7, 21, 97), (8, 7, 18, 91)]),
        (22, &[(0, 5, 8, 95), (6, 4, 5, 87), (11, 4, 8, 93)]),
        (23, &[(3, 7, 13, 98), (11, 4, 18, 99)]),
        (24, &[(0, 4, 25, 103), (6, 7, 18, 95)]),
        (25, &[(1, 5, 8, 90), (7, 8, 13, 95)]),
        (26, &[(0, 6, 13, 94), (7, 5, 5, 91)]),
        (27, &[(0, 5, 18, 93), (6, 9, 8, 91)]),
        (28, &[(8, 7, 18, 94)]),
        (29, &[(5, 10, 13, 91)]),
        (31, &[(0, 11, 18, 85)]),
    ];
    for &(k, notes) in answers {
        phrase(&mut p, WIND, k, notes);
    }
    p.sort();
    p.validate()?;
    let tracks = p.tracks.iter().map(|t| t.id).collect();
    edit::edited(
        &p,
        vec![edit::Edit::Morph(Morph {
            tracks,
            ids: None,
            target_edo: 12,
            anchor: Some(0),
            points: line(&[(0, 1.), (4, 1.), (6, 0.28), (8, 0.)]),
        })],
    )
}
