//! Twenty original four-bar studies for the built-in tunings. These are
//! editable scores. The rows below specify (sixteenth offset, signed EDO step)
//! in each bar, so an ornament that belongs to a grid survives on that grid.
use crate::{Result, music::*, tuning};
use serde_json::{Value, json};

struct Study {
    edo: i32,
    title: &'static str,
    ratio: &'static str,
    tempo: u16,
    meter: u32,
    lead: u16,
    answer: u16,
    bass: u16,
    roots: [i32; 4],
    bars: [&'static [(u32, i32)]; 4],
}
macro_rules! piece {
    ($edo:literal,$title:literal,$focus:literal,$tempo:literal,$meter:literal,$patches:tt,$roots:expr;
     $a:expr;$b:expr;$c:expr;$d:expr) => {{
        let (lead, answer, bass) = $patches;
        Study {
            edo: $edo,
            title: $title,
            ratio: $focus,
            tempo: $tempo,
            meter: $meter,
            lead,
            answer,
            bass,
            roots: $roots,
            bars: [&$a, &$b, &$c, &$d],
        }
    }};
}
const STUDIES: [Study; 20] = [
    piece!(13,"Сломанный луч","11/8",102,4,(707,112,256),[0,-4,-1,0];
      [(0,0),(2,2),(4,6),(7,5),(9,2),(12,6)];
      [(0,5),(3,2),(5,1),(6,2),(9,-1),(12,-4)];
      [(0,0),(2,2),(4,6),(7,9),(10,8),(12,6),(15,5)];
      [(1,2),(4,0),(8,-1),(10,0)]),
    piece!(14,"Короткие волны","11/9",93,3,(407,17,313),[0,-2,-6,0];
      [(0,0),(3,4),(5,5),(6,4),(9,2)];
      [(0,-2),(2,2),(3,4),(6,6),(8,5)];
      [(0,4),(3,0),(5,-2),(6,-3),(8,-2),(10,0)];
      [(0,4),(3,2),(6,0)]),
    piece!(15,"Письма из мая","5/3",119,4,(162,66,273),[0,-4,-2,0];
      [(0,0),(2,4),(4,6),(6,11),(10,9),(13,6)];
      [(0,5),(2,4),(6,2),(7,4),(10,0),(14,-1)];
      [(0,0),(2,4),(4,6),(6,11),(11,12),(12,11),(14,9)];
      [(0,6),(3,5),(5,4),(8,2),(10,0)]),
    piece!(16,"Высокий берег","11/6",89,5,(452,715,314),[0,-5,-2,0];
      [(0,0),(3,5),(6,9),(8,14),(14,13),(16,9)];
      [(1,7),(4,5),(6,4),(10,0),(13,2),(15,4),(17,5)];
      [(0,9),(2,11),(5,14),(10,13),(12,11),(14,9),(17,5)];
      [(0,7),(4,5),(7,2),(9,-2),(12,0)]),
    piece!(17,"Зеркальный пруд","11/9",116,4,(58,133,271),[0,-5,-7,0];
      [(0,0),(3,5),(5,3),(6,5),(8,10),(12,7),(14,5)];
      [(1,3),(4,0),(7,-2),(8,-5),(11,-2),(13,0)];
      [(0,0),(3,5),(5,6),(6,5),(8,10),(11,12),(14,10)];
      [(1,7),(4,5),(7,3),(10,0)]),
    piece!(18,"Открытая дверь","7/6",80,3,(324,703,853),[0,0,-5,0];
      [(0,0),(3,4),(6,7),(9,4)];
      [(0,5),(3,4),(4,3),(6,0),(10,-2)];
      [(0,-5),(3,0),(6,4),(8,5),(9,7)];
      [(0,4),(3,3),(5,0)]),
    piece!(19,"Медовый свет","6/5",124,4,(919,42,261),[0,-6,-3,0];
      [(0,0),(2,5),(6,8),(7,6),(9,5),(12,3)];
      [(0,-1),(2,0),(4,5),(6,3),(9,0),(12,-3),(15,-1)];
      [(0,0),(2,5),(6,8),(7,11),(9,13),(12,11),(14,8)];
      [(0,5),(4,6),(5,5),(7,3),(11,0)]),
    piece!(20,"Синяя лента","13/8",99,4,(154,476,287),[0,-6,-8,0];
      [(0,12),(2,14),(4,12),(8,8),(10,6),(11,5),(12,6)];
      [(0,0),(3,3),(6,6),(8,5),(11,3),(14,0)];
      [(0,8),(3,12),(5,14),(8,17),(10,14),(12,12)];
      [(0,8),(2,6),(6,3),(8,0)]),
    piece!(21,"Между фонарями","8/7",107,5,(508,114,311),[0,-4,-7,0];
      [(0,0),(3,4),(6,7),(9,4),(11,3),(12,4),(16,0)];
      [(1,5),(4,8),(7,7),(9,4),(12,-1),(15,-4)];
      [(0,0),(3,4),(6,7),(9,12),(11,10),(12,9),(16,7)];
      [(0,4),(4,3),(7,4),(10,0),(14,-2),(16,0)]),
    piece!(22,"Пятый вагон","9/7",134,4,(768,203,251),[0,-7,-4,0];
      [(0,0),(3,8),(6,7),(8,4),(10,0),(12,4),(15,7)];
      [(0,8),(2,10),(6,8),(9,4),(12,0)];
      [(0,0),(3,8),(6,7),(8,10),(10,13),(13,15)];
      [(0,13),(3,8),(6,7),(7,4),(10,0)]),
    piece!(23,"Зимняя теплица","13/8",96,3,(109,506,624),[0,-7,-3,0];
      [(0,13),(2,16),(5,13),(6,10),(9,7)];
      [(0,6),(3,3),(4,4),(7,0),(10,-3)];
      [(0,4),(2,7),(4,10),(5,11),(7,13),(9,16)];
      [(0,13),(3,7),(5,4),(7,0)]),
    piece!(24,"Четверть сна","11/8",110,4,(77,462,263),[0,-8,-5,0];
      [(0,0),(2,4),(4,7),(7,11),(10,10),(11,11),(14,7)];
      [(0,6),(3,2),(5,0),(7,-1),(8,0),(12,4)];
      [(0,7),(2,10),(4,11),(7,14),(10,17),(13,14)];
      [(0,11),(2,10),(5,7),(7,4),(10,0)]),
    piece!(26,"Мостовая","7/4",122,4,(211,53,303),[0,-5,-11,0];
      [(0,0),(3,-5),(6,0),(8,5),(11,9),(13,7)];
      [(0,5),(3,0),(4,-5),(7,-7),(9,-5),(13,0)];
      [(0,5),(3,7),(6,10),(8,15),(10,12),(12,10),(15,9)];
      [(0,7),(2,5),(5,0),(8,-5),(10,0)]),
    piece!(27,"Маятник","7/6",84,3,(358,128,317),[0,-7,-3,0];
      [(0,0),(4,6),(6,7),(8,6),(10,4)];
      [(0,0),(2,-3),(5,-7),(8,-3)];
      [(0,0),(4,6),(6,11),(8,13),(10,11)];
      [(0,6),(4,4),(6,0)]),
    piece!(29,"Радиомаяк","13/10",128,4,(814,909,257),[0,-6,-9,0];
      [(0,0),(2,5),(3,11),(6,9),(8,5),(12,0),(14,5)];
      [(0,11),(3,12),(4,11),(7,5),(9,0),(12,-4)];
      [(0,0),(2,5),(3,11),(6,14),(8,17),(11,14),(13,11)];
      [(1,9),(4,5),(6,4),(8,0),(14,-3)]),
    piece!(31,"Линия прибоя","7/4",101,4,(424,82,282),[0,-9,-6,0];
      [(0,0),(3,-6),(5,0),(8,9),(10,8),(12,5)];
      [(0,3),(4,0),(7,5),(8,6),(12,9),(15,11)];
      [(0,13),(3,18),(5,15),(8,13),(10,9),(12,6)];
      [(0,5),(3,0),(6,-6),(8,-5),(10,0)]),
    piece!(41,"Циферблат","8/7",95,5,(6,722,286),[0,-12,-8,0];
      [(0,0),(3,8),(5,12),(8,8),(12,7),(14,8),(16,0)];
      [(0,-4),(3,0),(6,8),(8,12),(10,15),(13,12),(17,7)];
      [(0,8),(3,12),(5,17),(8,19),(11,17),(14,15),(16,12)];
      [(1,8),(4,7),(8,0),(11,-4),(14,0)]),
    piece!(53,"Окна в сад","10/9",114,4,(471,106,308),[0,-17,-9,0];
      [(0,0),(3,8),(5,9),(6,8),(9,17),(12,14)];
      [(0,0),(2,-5),(4,0),(7,8),(9,14),(13,17)];
      [(0,22),(3,24),(5,22),(6,17),(9,14),(12,8),(15,9)];
      [(0,8),(3,5),(6,0),(10,-5),(12,0)]),
    piece!(72,"Лунная дуга","7/5",86,4,(342,706,301),[0,-21,-14,0];
      [(0,0),(4,21),(6,30),(8,35),(12,33),(14,30)];
      [(0,21),(3,16),(6,14),(8,12),(11,0)];
      [(0,7),(4,21),(6,30),(8,35),(11,42),(14,35)];
      [(0,30),(3,21),(6,16),(8,14),(10,0)]),
    piece!(159,"Тонкая грань","11/9",90,4,(957,58,306),[0,-46,-24,0];
      [(0,0),(3,24),(5,46),(8,45),(10,46),(13,27)];
      [(0,0),(4,-15),(6,0),(8,24),(12,42)];
      [(0,46),(3,66),(5,73),(9,77),(11,73),(13,66)];
      [(0,46),(3,45),(4,42),(6,24),(9,0)]),
];

fn find(edo: i32) -> Result<&'static Study> {
    STUDIES
        .iter()
        .find(|s| s.edo == edo)
        .ok_or("Нет этюда для этого строя".into())
}
fn info(s: &Study) -> Value {
    let cents = tuning::ratio_cents(s.ratio).expect("factory interval");
    let step = (cents * s.edo as f64 / 1200.).round() as i32;
    json!({"title":crate::language::label(s.title),"edo":s.edo,"ratio":s.ratio,"step":step,"bpm":s.tempo,"meter":s.meter,
        "error":tuning::cents(s.edo,step)-cents,"patch":s.lead})
}
pub fn catalog() -> Vec<Value> {
    STUDIES.iter().map(info).collect()
}

pub fn project(edo: i32) -> Result<Project> {
    let s = find(edo)?;
    let mut p = Project::blank();
    p.edo = s.edo;
    p.bpm = s.tempo as f64;
    p.bars = 4;
    p.beats_per_bar = s.meter;
    p.loop_end = p.length();
    p.title = format!("{} · {} EDO", crate::language::label(s.title), s.edo);
    p.tracks = vec![
        Track::new(1, crate::language::label("Тема").into(), s.lead),
        Track::new(2, crate::language::label("Отголосок").into(), s.answer),
        Track::new(3, crate::language::label("Опора").into(), s.bass),
    ];
    p.next_track = 4;
    for (t, (gain, pan)) in p
        .tracks
        .iter_mut()
        .zip([(1., 0.07), (0.59, -0.36), (0.69, 0.04)])
    {
        t.gain = gain;
        t.pan = pan;
    }
    p.echo = 0.07;
    p.space = 0.26;
    let fifth = tuning::nearest(edo, 1.5);
    let focus = info(s)["step"].as_i64().unwrap() as i32;
    let bar = s.meter * 4;
    let unit = PPQ / 4;
    let mut put =
        |track: usize, step: i32, start: u32, duration: u32, velocity: u8, bend: Vec<Bend>| {
            p.tracks[track].notes.push(Note {
                modulation: Default::default(),
                id: p.next_note,
                start: start * unit,
                step,
                duration,
                velocity,
                fine: 0.,
                bend,
            });
            p.scale.push(step.rem_euclid(edo));
            p.next_note += 1;
        };
    for (i, events) in s.bars.iter().enumerate() {
        let offset = i as u32 * bar;
        let root = s.roots[i] - 2 * edo;
        let high = events.iter().any(|e| e.1 > edo / 2);
        // Establish the tonic first, then let the bass move independently.
        put(
            2,
            root,
            offset,
            (bar - 4) * unit - 60,
            if i == 3 { 89 } else { 98 },
            vec![],
        );
        if i != 3 {
            put(2, root + fifth, offset + bar - 4, unit * 3 - 20, 78, vec![]);
        } else {
            put(2, root, offset + bar - 4, unit * 4 - 70, 75, vec![]);
        }
        if i == 0 {
            put(1, -edo, offset, unit * 5 - 15, 79, vec![]);
        }
        for (index, &(pos, step)) in events.iter().enumerate() {
            let next = events.get(index + 1).map(|p| p.0).unwrap_or(bar);
            let ticks = (next - pos) * unit;
            let velocity = if pos == 0 {
                107
            } else if step.rem_euclid(edo) == focus {
                103
            } else if ticks == unit {
                76
            } else if pos % 4 == 0 {
                97
            } else {
                88
            };
            let gate = if ticks >= 4 * unit {
                ticks - 88
            } else {
                ticks - 29
            };
            let mut bend = vec![];
            if i == 2 && index == 0 && ticks >= 2 * unit {
                let dip = (1200. / edo as f64 * 0.52).min(25.);
                bend = vec![
                    Bend {
                        at: 0.,
                        cents: -dip,
                    },
                    Bend {
                        at: 0.28,
                        cents: 0.,
                    },
                ];
            }
            put(0, step, offset + pos, gate, velocity, bend);
        }
        let reply = events[1].1 - edo;
        if i == 1 || i == 2 {
            put(
                1,
                s.roots[i] + fifth - edo,
                offset + 2,
                3 * unit - 44,
                79,
                vec![],
            );
        }
        if i == 3 {
            put(
                1,
                -edo + fifth,
                offset + bar / 2,
                (bar / 2) * unit - 90,
                73,
                vec![],
            );
        } else {
            put(1, reply, offset + bar - 5, unit * 2 - 33, 82, vec![]);
            put(
                1,
                if high {
                    s.roots[i] + fifth - edo
                } else {
                    s.roots[i] - edo
                },
                offset + bar - 3,
                unit * 2 - 24,
                72,
                vec![],
            );
        }
    }
    p.scale.sort_unstable();
    p.scale.dedup();
    p.sort();
    p.validate()?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        edit, export,
        synth::{Cache, Region, Render},
    };
    #[test]
    fn twenty_distinct_scores_and_comparisons() {
        let mut phrases = std::collections::BTreeSet::new();
        let mut cache = Cache::default();
        for n in tuning::POPULAR {
            let p = project(n).unwrap();
            let target = info(find(n).unwrap())["step"].as_i64().unwrap() as i32;
            assert!(
                p.tracks[0]
                    .notes
                    .iter()
                    .any(|m| m.start < p.beats_per_bar * PPQ && m.step.rem_euclid(n) == target)
            );
            let rhythm: Vec<_> = p.tracks[0].notes.iter().map(|m| m.start).collect();
            assert!(phrases.insert(rhythm));
            for score in [
                &p,
                &edit::edited(
                    &p,
                    serde_json::from_value(json!([{"op":"settings","edo":12}])).unwrap(),
                )
                .unwrap(),
            ] {
                let mut r =
                    Render::new(score, Region::default(), &mut cache, &|_| unreachable!()).unwrap();
                let mut energy = 0.;
                for _ in 0..24000 {
                    let [a, b] = r.frame();
                    energy += a * a + b * b;
                }
                assert!(energy > 2.);
                export::midi(score, Region::default()).unwrap();
            }
        }
        assert_eq!(phrases.len(), 20);
    }
}
