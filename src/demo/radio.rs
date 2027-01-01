//! Radio Shadow. An original quarter-tone study for six Rift parts.
//! The low voice answers a bright signal. The third shifts by 50 cents
//! while the held upper fifth stays put. All timings below are sixteenths.
use crate::{
    Result,
    automation::Point,
    language::label,
    modulation::{Control, Modulation},
    music::{Bend, Marker, Note, PPQ, Project, Track},
    rift::{self, Part},
};

const SIGNAL: usize = 0;
const ARC: usize = 1;
const SUB: usize = 2;
const SKY: usize = 3;
const SPARK: usize = 4;
const CALL: usize = 5;
const Q: u32 = PPQ / 4;
// F# in each register, as steps relative to A4.
const ROOTS: [i32; 6] = [-30, -54, -78, -30, -6, -30];

type Cell = (u32, u32, i32, u8);

fn inflection(part: usize, bar: u32, length: u32, step: i32) -> Modulation {
    // Let the question open as the third bends. The answer recedes into the room.
    let points = |line: &[(f64, f64)]| {
        line.iter()
            .map(|&(at, value)| Control { at, value })
            .collect()
    };
    let mut touch = Modulation::default();
    match part {
        SIGNAL if length >= 5 && (step == 7 || bar >= 9) => {
            touch.slide = points(&[(0., 55.), (0.28, 73.), (0.69, 118.), (1., 46.)]);
            touch.pressure = points(&[(0., 0.), (0.45, 70.), (0.92, 0.)]);
        }
        ARC if length >= 6 => {
            touch.slide = points(&[(0., 66.), (0.25, 30.), (0.86, 116.), (1., 80.)]);
        }
        CALL if length >= 5 => {
            touch.pressure = points(&[(0.17, 0.), (0.38, 91.), (0.71, 5.), (1., 0.)]);
            touch.slide = points(&[(0., 63.), (0.5, 85.), (0.96, 17.)]);
        }
        _ => {}
    }
    touch
}

fn phrase(p: &mut Project, part: usize, bar: u32, cells: &[Cell]) {
    for &(on, gate, step, velocity) in cells {
        let delay = match part {
            SIGNAL | CALL if on % 2 == 1 => 24,
            ARC if on > 0 => 10,
            SPARK => 36,
            _ => 0,
        };
        let duration = gate * Q
            - delay
            - match part {
                ARC => 63,
                SUB => 36,
                SIGNAL => 29,
                _ => 16,
            };
        let bend = match part {
            SUB if step == 1 || step == 7 || step == 15 => vec![
                Bend {
                    at: 0.23,
                    cents: 0.,
                },
                Bend {
                    at: 0.66,
                    cents: -50.,
                },
            ],
            SUB if gate >= 6 => vec![
                Bend {
                    at: 0.,
                    cents: 100.,
                },
                Bend {
                    at: 0.055,
                    cents: 0.,
                },
                Bend {
                    at: 0.86,
                    cents: 0.,
                },
                Bend {
                    at: 1.,
                    cents: -50.,
                },
            ],
            SIGNAL | CALL if step == 7 && gate >= 4 => vec![
                Bend {
                    at: 0.,
                    cents: -50.,
                },
                Bend {
                    at: 0.13,
                    cents: 0.,
                },
                Bend {
                    at: 0.75,
                    cents: 0.,
                },
                Bend {
                    at: 0.96,
                    cents: -50.,
                },
            ],
            SIGNAL | CALL if gate >= 6 => vec![
                Bend {
                    at: 0.66,
                    cents: 0.,
                },
                Bend {
                    at: 0.87,
                    cents: -31.,
                },
                Bend { at: 1., cents: 0. },
            ],
            _ => vec![],
        };
        p.tracks[part].notes.push(Note {
            id: p.next_note,
            step: ROOTS[part] + step,
            start: (bar * 16 + on) * Q + delay,
            duration,
            velocity,
            bend,
            fine: 0.,
            modulation: inflection(part, bar, gate, step),
        });
        p.next_note += 1;
    }
}

fn lane(points: &[(u32, f64)]) -> Vec<Point> {
    points
        .iter()
        .map(|&(x, value)| Point { tick: x * Q, value })
        .collect()
}

#[rustfmt::skip]
pub fn radio() -> Result<Project> {
    let mut p=Project::blank();
    p.title=label("Радиотень").into();
    p.bpm=138.;
    p.bars=16;
    p.edo=24;
    p.tonic=18;
    p.scale=vec![0,4,7,10,14,16,19,21];
    p.space=0.11;
    p.echo=0.;
    p.master=0.87;
    p.loop_on=false;
    p.loop_end=p.length();
    p.markers=[(1,"Сигнал"),(5,"Разряд"),(9,"Невесомость"),(13,"Возвращение")].into_iter()
        .map(|(bar,title)|Marker{bar,name:label(title).into()}).collect();
    p.tracks.clear();
    for (i,(name,id,gain,pan)) in [
        ("Сигнал",71,0.91,0.06),
        ("Разряд",81,0.60,-0.05),
        ("Бас",49,1.00,0.),
        ("Сияние",41,0.33,0.),
        ("Искры",15,0.68,-0.21),
        ("Ответ",73,0.78,-0.03)
    ].into_iter().enumerate() {
        let mut t=Track::new(i as u32+1,label(name).into(),1);
        let scene=rift::preset(id)?;
        let mut patch=scene.patch;
        let mut title=scene.name.to_string();
        if matches!(i,SIGNAL|CALL) {
            let donor=rift::preset(if i==SIGNAL {35} else {65})?;
            patch=patch.borrow_part(donor.patch,Part::Hold);
            title=format!("{} → {}",scene.name,donor.name);
        }
        t.rift=Some(patch);
        t.patch_name=Some(title);
        t.gain=gain;
        t.pan=pan;
        p.tracks.push(t);
    }
    p.next_track=p.tracks.len() as u32+1;

    let question:&[Cell]=&[(0,3,14,113),(3,1,19,79),(4,5,21,99),(10,2,14,94),(13,3,7,90)];
    let answer:&[Cell]=&[(0,2,6,74),(2,2,4,87),(5,7,0,108),(13,1,-4,69),(14,2,0,85)];
    let lift:&[Cell]=&[(0,3,14,111),(3,1,19,76),(4,3,24,110),(7,1,21,84),(9,3,19,95),(12,4,14,89)];
    let fall:&[Cell]=&[(1,2,10,85),(3,2,14,98),(6,5,7,107),(13,1,4,78),(14,2,0,95)];
    phrase(&mut p,SIGNAL,0,question);
    phrase(&mut p,SIGNAL,1,&answer[..3]);
    phrase(&mut p,SIGNAL,2,&[(4,9,7,89),(14,2,10,72)]);
    phrase(&mut p,SIGNAL,3,&[(3,5,14,102)]);
    for start in [4,12] {
        phrase(&mut p,CALL,start,question);
        phrase(&mut p,CALL,start+1,answer);
        phrase(&mut p,CALL,start+2,lift);
        phrase(&mut p,SIGNAL,start+1,&[(2,5,21,54),(9,5,19,48)]);
        if start==12 {
            phrase(&mut p,SIGNAL,start,&[(3,6,38,64),(9,4,31,57),(13,3,28,63)]);
            phrase(&mut p,SIGNAL,start+2,&[(2,6,24,71),(8,4,21,62),(12,4,19,57)]);
        }
    }
    phrase(&mut p,CALL,7,fall);
    phrase(&mut p,SIGNAL,9,&[(7,6,7,78),(14,2,4,65)]);
    phrase(&mut p,SIGNAL,10,&[(0,7,0,89),(10,2,10,73),(13,3,14,83)]);
    phrase(&mut p,SIGNAL,11,&[(0,6,19,95),(6,3,21,81),(9,3,24,102)]);
    phrase(&mut p,CALL,15,&[(0,5,7,92),(5,1,4,71),(6,9,0,105)]);
    phrase(&mut p,SIGNAL,15,&[(6,8,24,67)]);

    phrase(&mut p,ARC,0,&[(0,7,0,91)]);
    phrase(&mut p,ARC,2,&[(0,2,-4,91),(6,2,10,89),(10,2,15,78)]);
    phrase(&mut p,ARC,3,&[(0,4,0,112),(8,1,0,82),(10,1,0,97),(11,1,14,65)]);
    for start in [4,12] {
        phrase(&mut p,ARC,start,&[(0,2,0,120),(6,1,0,85),(8,3,14,107),(13,1,7,84)]);
        phrase(&mut p,ARC,start+1,&[(0,2,-4,114),(5,3,10,93),(11,2,0,89),(14,1,14,67)]);
        phrase(&mut p,ARC,start+2,&[(0,2,-8,120),(6,1,6,87),(8,3,-4,103),(11,2,10,94)]);
    }
    phrase(&mut p,ARC,7,&[(0,2,0,113),(3,1,14,81),(6,7,0,107)]);
    phrase(&mut p,ARC,11,&[(0,3,-4,82),(6,1,10,87),(8,2,14,104),(10,1,19,85),(11,1,21,73)]);
    phrase(&mut p,ARC,15,&[(0,4,0,107),(6,9,24,87)]);

    phrase(&mut p,SUB,0,&[(0,12,0,95)]);
    phrase(&mut p,SUB,2,&[(0,6,-4,102),(6,5,10,84),(12,4,1,82)]);
    phrase(&mut p,SUB,3,&[(0,8,0,113),(8,3,14,90)]);
    for start in [4,12] {
        phrase(&mut p,SUB,start,&[(0,6,0,122),(6,2,24,81),(8,4,0,108),(13,3,7,95)]);
        phrase(&mut p,SUB,start+1,&[(0,5,-4,115),(5,5,10,96),(11,3,1,105),(14,2,14,88)]);
        phrase(&mut p,SUB,start+2,&[(0,6,-8,119),(6,2,7,86),(8,3,-4,116),(11,4,15,95)]);
    }
    phrase(&mut p,SUB,7,&[(0,3,0,116),(3,2,24,88),(6,10,0,115)]);
    phrase(&mut p,SUB,10,&[(0,12,0,97)]);
    phrase(&mut p,SUB,11,&[(0,6,-4,102),(6,2,10,92),(8,4,15,100)]);
    phrase(&mut p,SUB,15,&[(0,5,0,110),(6,9,0,115)]);

    for &(bar,gate,chord) in &[
        (0,26,[0,14,28]), (2,25,[-4,10,24]),
        (4,28,[0,14,19]), (6,14,[-8,6,16]), (7,14,[0,14,28]),
        (8,29,[10,24,31]), (10,16,[7,14,24]),(11,12,[10,19,28]),
        (12,30,[0,14,19]), (14,14,[-8,6,16]), (15,15,[0,14,24]),
    ] {
        for (i,step) in chord.into_iter().enumerate() {
            phrase(&mut p,SKY,bar,&[(i as u32,gate-i as u32,step,[85,79,71][i])]);
        }
    }
    p.tracks[SKY].automation.expression=lane(&[
        (0,0.4),(12,0.9),(32,0.65),(56,1.),(60,0.),(64,0.4),(92,0.78),(113,0.4),
        (128,1.),(160,0.94),(188,0.68),(192,0.48),(220,0.85),(252,0.68),(256,0.)
    ]);
    for start in [0,4,12] {
        phrase(&mut p,SPARK,start+1,&[(3,1,21,64),(6,1,19,78),(9,2,14,84),(12,4,4,68)]);
        phrase(&mut p,SPARK,start+2,&[(1,2,0,78),(7,2,4,71),(11,4,6,74)]);
    }
    phrase(&mut p,SPARK,3,&[(0,8,14,78)]);
    phrase(&mut p,SPARK,8,&[(0,4,14,96),(5,1,19,73),(6,5,21,89),(12,3,14,86),(15,5,7,83)]);
    phrase(&mut p,SPARK,9,&[(6,2,4,78),(9,6,0,93)]);
    phrase(&mut p,SPARK,11,&[(3,2,10,75),(6,1,14,79),(9,3,24,84)]);
    phrase(&mut p,SPARK,15,&[(9,3,14,84),(12,3,7,65)]);
    p.tracks[SPARK].automation.pan=lane(&[
        (0,0.56),(32,-0.30),(51,0.86),(85,-0.36),(112,0.61),(131,-0.13),
        (154,0.64),(185,-0.25),(209,0.84),(225,-0.27),(255,0.31)
    ]);
    p.sort();
    p.validate()?;
    Ok(p)
}
