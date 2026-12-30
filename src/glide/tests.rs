use super::*;
use crate::{automation::Point, tuning};

fn note(id: u32, start: u32, duration: u32, step: i32) -> Note {
    Note {
        id,
        start,
        duration,
        step,
        velocity: (70 + id % 50) as u8,
        fine: (id % 8) as f64 * 1.35,
        bend: vec![
            Bend {
                at: 0.,
                cents: id as f64 % 19. - 11.,
            },
            Bend {
                at: 0.549,
                cents: 21.,
            },
            Bend {
                at: 0.95,
                cents: -3.,
            },
        ],
        modulation: Modulation {
            pressure: vec![
                Control { at: 0., value: 12. },
                Control {
                    at: 0.64,
                    value: 116.,
                },
                Control {
                    at: 0.99,
                    value: 67.,
                },
            ],
            slide: vec![
                Control {
                    at: 0.31,
                    value: 121.,
                },
                Control {
                    at: 1.,
                    value: id as f64 % 90.,
                },
            ],
            ..Default::default()
        },
    }
}
fn score(edo: i32) -> Project {
    let mut p = Project::blank();
    p.edo = edo;
    p.scale.clear();
    p.next_note = 6;
    let key = |i: f64| (i * edo as f64).round() as i32;
    p.tracks[0].notes = vec![
        note(1, 140, 461, key(-0.15)),
        note(2, 700, 592, key(0.52)),
        note(3, 1200, 525, key(0.03)),
        note(4, 1790, 756, key(1.14)),
        note(5, 3200, 960, key(1.2)),
    ];
    p.tracks[0].automation.expression = vec![Point {
        tick: 740,
        value: 0.93,
    }];
    p.tempo = vec![crate::tempo::Point {
        tick: 1512,
        bpm: 99.,
    }];
    p.validate().unwrap();
    p
}
fn phase(n: &Note, at: u32) -> f64 {
    (at - n.start) as f64 / n.duration as f64
}
fn pitch(n: &Note, at: u32, unit: f64) -> f64 {
    n.step as f64 * unit + n.fine + n.bend_at_tick(at)
}
fn gain(n: &Note, at: u32) -> [f64; 2] {
    n.modulation.at(phase(n, at))
}
fn plan(tie: bool) -> Plan {
    Plan {
        track: 1,
        tie: Some(tie),
        ids: Some(vec![4, 1, 3, 2]),
        ..Default::default()
    }
}
#[test]
fn exact_joins_controls_and_every_tick_of_each_shape() {
    let mut max = 0f64;
    let mut cases = 0;
    for edo in tuning::POPULAR {
        let p = score(edo);
        let unit = 1200. / edo as f64;
        for tie in [false, true] {
            for linear in [false, true] {
                for ticks in [1, 28, 119, 850] {
                    let mut q = plan(tie);
                    q.linear = Some(linear);
                    q.ticks = Some(ticks);
                    let mut dest = p.clone();
                    let report = q.apply(&mut dest).unwrap();
                    dest.sort();
                    dest.validate().unwrap();
                    assert_eq!(report.joined, if tie { 3 } else { 0 });
                    assert_eq!(report.limited, 0);
                    assert_eq!(p.tracks[0].automation, dest.tracks[0].automation);
                    assert_eq!(p.tempo, dest.tempo);
                    assert_eq!(dest.tracks[0].notes.last().unwrap(), &p.tracks[0].notes[4]);
                    for i in 0..4 {
                        let a = &p.tracks[0].notes[i];
                        let o = &dest.tracks[0].notes[if tie { 0 } else { i }];
                        let b = p.tracks[0].notes.get(i + 1).filter(|_| i < 3);
                        let end = b.map_or(a.end(), |n| n.start);
                        let from = b.map_or(end, |_| end - ticks.min(end - a.start));
                        for tick in a.start..=end {
                            let mut expected = pitch(a, tick, unit);
                            let mut controls = gain(a, tick);
                            if tick > from {
                                let b = b.unwrap();
                                let f = (tick - from) as f64 / (end - from) as f64;
                                let shape = if linear {
                                    f
                                } else if f < 0.25 {
                                    0.625 * f
                                } else if f <= 0.75 {
                                    0.15625 + 1.375 * (f - 0.25)
                                } else {
                                    1. - 0.625 * (1. - f)
                                };
                                expected = pitch(a, from, unit) * (1. - shape)
                                    + pitch(b, end, unit) * shape;
                                if tie {
                                    controls = std::array::from_fn(|k| {
                                        gain(a, from)[k] * (1. - f) + gain(b, end)[k] * f
                                    });
                                }
                            }
                            max = max.max((expected - pitch(o, tick, unit)).abs());
                            for (v, w) in controls.into_iter().zip(gain(o, tick)) {
                                max = max.max((v - w).abs());
                            }
                            cases += 1;
                        }
                    }
                }
            }
        }
    }
    eprintln!("{cases} portamento tick comparisons, max cents or control error {max}");
    assert!(max < 1e-7);
}
#[test]
fn pauses_maximum_ranges_and_automatic_reattacks() {
    let mut p = score(19);
    let mut q = plan(true);
    q.ids = None;
    let mut candidate = p.clone();
    let r = q.apply(&mut candidate).unwrap();
    candidate.validate().unwrap();
    assert_eq!(r.separate, 1);
    assert_eq!(r.joined, 3);
    assert_eq!(r.ids, [1, 5]);
    assert!(r.recentred > 0);
    p.tracks[0].notes[1].step = -94;
    let r = q.apply(&mut p).unwrap();
    assert!(r.limited >= 2);
    p.validate().unwrap();
    let mut p = score(19);
    p.tracks[0].notes = (0..60)
        .map(|i| note(i + 1, 60 * i, 60, (i % 5) as i32))
        .collect();
    p.next_note = 61;
    q.ticks = Some(20);
    let r = q.apply(&mut p).unwrap();
    p.validate().unwrap();
    assert!(r.joined > 40 && r.rearticulated > 0);
    assert_eq!(r.ramps.len() + r.limited, 59);
    assert_eq!(p.count(), 60 - r.joined);
    for n in &p.tracks[0].notes {
        assert!(fits_bend(&n.bend));
    }
}
#[test]
fn invalid_inputs_are_atomic_and_held_end_controls_are_not_stretched() {
    let mut p = score(19);
    p.tracks[0].notes[0].bend.push(Bend {
        at: 1.,
        cents: -17.,
    });
    for q in [
        Plan {
            ticks: Some(0),
            ..plan(false)
        },
        Plan {
            gap: Some(970),
            ..plan(false)
        },
        Plan {
            gap: Some(0),
            ..plan(false)
        },
        Plan {
            ids: Some(vec![3, 3]),
            ..plan(false)
        },
    ] {
        assert!(edit::edited(&p, vec![edit::Edit::Glide(q)]).is_err());
    }
    let mut q = plan(false);
    q.ticks = Some(20);
    let result = edit::edited(&p, vec![edit::Edit::Glide(q)]).unwrap();
    let n = &result.tracks[0].notes[0];
    assert_eq!(n.duration, 560);
    assert!((n.bend_at_tick(644) + 17.).abs() < 1e-8);
    assert!((gain(n, 660)[0] - 67.).abs() < 1e-8);
    assert_eq!(p.tracks[0].notes[0].duration, 461);
    p.tracks[0].notes[1].start = 140;
    assert!(edit::edited(&p, vec![edit::Edit::Glide(plan(true))]).is_err());
}
