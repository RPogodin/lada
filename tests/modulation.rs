use edo::{
    edit, export, midi,
    modulation::{Control, Modulation},
    music::*,
    synth::{Cache, Region, Render},
};
use serde_json::{Value, json};
fn change(p: &Project, items: Value) -> edo::Result<Project> {
    edit::edited(p, serde_json::from_value(items).unwrap())
}
fn fixture() -> Project {
    let mut p = Project::blank();
    p.edo = 31;
    p.bpm = 120.;
    p.echo = 0.;
    p.space = 0.;
    change(&p,json!([{"op":"write","track":1,"notes":[
      {"step":3,"start":960,"duration":1920,"velocity":105,
       "bend":[{"at":0.2,"cents":79.},{"at":0.85,"cents":-11.}],
       "modulation":{"pressure":[{"at":0.2,"value":79.},{"at":0.72,"value":11.}],
             "slide":[{"at":0.,"value":24},{"at":0.3,"value":122},{"at":1.,"value":44}]}},
      {"step":9,"start":960,"duration":1920,"modulation":{"pressure":[{"at":0.,"value":87},{"at":0.6,"value":22.}],
             "slide":[{"at":0.3,"value":16.},{"at":0.5,"value":115.}]}},
      {"step":5,"start":2880,"duration":480}
    ]}])).unwrap()
}
fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).abs().max((a[1] - b[1]).abs())
}
#[test]
fn modulation_edits_split_join_reverse_and_resize() {
    let original = fixture();
    let a = &original.tracks[0].notes[0];
    assert_eq!(a.id, 1);
    let at = |n: &Note, t: u32| {
        n.modulation
            .at((t as f64 - n.start as f64) / n.duration as f64)
    };
    let mut peak = 0f64;
    for tick in [961, 1144, 1368, 1648, 2000, 2879] {
        let q = change(
            &original,
            json!([{"op":"split","track":1,"at":tick,"ids":[1]}]),
        )
        .unwrap();
        let b = q.tracks[0].notes.iter().find(|n| n.id == 4).unwrap();
        let c = q.tracks[0].notes.iter().find(|n| n.id == 1).unwrap();
        assert!(dist(c.modulation.at(1.), b.modulation.at(0.)) < 1e-8);
        let joined = change(&q, json!([{"op":"join","track":1,"ids":[1,4]}])).unwrap();
        let n = joined.tracks[0].notes.iter().find(|n| n.id == 1).unwrap();
        for t in a.start..=a.end() {
            peak = peak
                .max(dist(at(a, t), at(n, t)))
                .max(dist(at(a, t), at(if t < tick { c } else { b }, t)));
        }
    }
    let sized = change(
        &original,
        json!([{"op":"resize","track":1,"ids":[1],"left":-300,"right":-111,"fixed_bend":true}]),
    )
    .unwrap();
    let c = &sized.tracks[0].notes[0];
    for t in c.start..=c.end() {
        peak = peak.max(dist(at(a, t), at(c, t)));
    }
    let dev = change(
        &original,
        json!([{"op":"develop","track":1,"from":960,"to":2880,"at":3840,"reverse":true}]),
    )
    .unwrap();
    let c = dev.tracks[0]
        .notes
        .iter()
        .find(|n| n.step == 3 && n.id != 1)
        .unwrap();
    for t in 0..=1920 {
        peak = peak.max(dist(at(a, a.start + t), at(c, c.end() - t)));
    }
    println!("Modulation cuts, joins, retrograde and absolute resize, maximum error {peak}");
    assert!(peak < 1e-8);
    let q = change(
        &original,
        json!([{"op":"modulate","track":1,"ids":[1,2],"slide":[]}]),
    )
    .unwrap();
    for n in q.tracks[0].notes.iter().take(2) {
        assert!(n.modulation.slide.is_empty());
        assert_eq!(
            n.modulation.pressure,
            original.tracks[0]
                .notes
                .iter()
                .find(|k| k.id == n.id)
                .unwrap()
                .modulation
                .pressure
        );
    }
    for bad in [
        json!({"at":-0.1,"value":10}),
        json!({"at":1.1,"value":120}),
        json!({"at":0,"value":128}),
        json!({"at":0,"value":-1}),
    ] {
        assert!(
            change(
                &original,
                json!([{"op":"modulate","track":1,"ids":[1],"pressure":[bad]}])
            )
            .is_err()
        );
    }
}

#[test]
fn independent_expression_survives_three_midi_formats_and_region_trim() {
    let p = fixture();
    let mut worst = 0f64;
    for from in [0, 960, 1044, 1777, 2520] {
        let r = Region {
            track: Some(1),
            from,
            ..Default::default()
        };
        for bytes in [
            export::midi(&p, r),
            export::midi_tracks(&p, r),
            export::mpe(&p, r),
        ] {
            let (q, report) = midi::import(&bytes.unwrap(), "MPE", 31, 440., true).unwrap();
            assert_eq!(report.modulated_notes, 2);
            assert_eq!(report.simplified_curves, 0);
            let ns = &q.tracks[0].notes;
            assert_eq!(ns.len(), 3);
            assert!(ns[2].modulation.is_empty());
            for (n, m) in p.tracks[0].notes.iter().zip(ns) {
                for t in m.start..m.end() {
                    let a = n
                        .modulation
                        .at((t + from - n.start) as f64 / n.duration as f64);
                    let b = m.modulation.at((t - m.start) as f64 / m.duration as f64);
                    worst = worst.max(dist(a, b));
                    assert!(
                        dist(a, b) < 1.55,
                        "from {from} note {} tick {t} {a:?} {b:?}",
                        n.id
                    );
                }
            }
        }
    }
    println!(
        "Per-note MIDI pressure / CC74 round trip worst error {worst:.4} of 127 over every tick of 15 files"
    );
}
#[test]
fn manager_member_reuse_with_pedal_freezes_touch_on_release() {
    let data = [
        0, 0xb0, 101, 0, 0, 0xb0, 100, 6, 0, 0xb0, 6, 15, 0, 0xb0, 64, 127, 0, 0xd1, 50, 0, 0xb1,
        74, 27, 0, 0x91, 65, 112, 8, 0xd0, 30, 0, 0xb0, 74, 80, 8, 0x81, 65, 0, 0, 0xd1, 10, 0,
        0xb1, 74, 100, 0, 0x91, 67, 89, 12, 0xd0, 55, 0, 0xb0, 74, 40, 4, 0x81, 67, 0, 4, 0xb0, 64,
        0, 0, 255, 47, 0,
    ];
    let mut raw = b"MThd\0\0\0\x06\0\0\0\x01\x03\xc0MTrk".to_vec();
    raw.extend((data.len() as u32).to_be_bytes());
    raw.extend(data);
    let (p, r) = midi::import(&raw, "Zone", 19, 440., true).unwrap();
    assert_eq!(r.modulated_notes, 2);
    let ns = &p.tracks[0].notes;
    assert_eq!(ns[0].modulation.at(0.), [50., 27.]);
    assert_eq!(ns[0].modulation.at(1.), [80., 43.]);
    assert_eq!(ns[1].modulation.at(0.), [40., 116.]);
    assert_eq!(ns[1].modulation.at(1.), [65., 76.]);
    assert_eq!(ns[0].end(), ns[1].end());
}

fn render(p: &Project, from: u32) -> Render {
    Render::new(
        p,
        Region {
            from,
            ..Default::default()
        },
        &mut Cache::default(),
        &|_| unreachable!(),
    )
    .unwrap()
}
#[test]
fn pressure_is_sample_accurate_across_tempo_changes_and_leaves_other_voice_alone() {
    let mut p = change(
        &Project::blank(),
        json!([
            {"op":"settings","bpm":120.,"echo":0.,"space":0.},
            {"op":"tempo","points":[{"tick":480,"bpm":60.},{"tick":1440,"bpm":96.}]},
            {"op":"track","track":1,"pan":-1.,"tone":{"pure":true}},
            {"op":"add_track","instrument":30,"name":"R"},
            {"op":"track","track":2,"pan":1.,"tone":{"pure":true}},
            {"op":"write","track":1,"notes":[{"start":0,"step":0,"duration":2400,"velocity":110}]},
            {"op":"write","track":2,"notes":[{"start":0,"step":3,"duration":2400,"velocity":110}]}
        ]),
    )
    .unwrap();
    let mut dry = render(&p, 0);
    p.tracks[0].notes[0].modulation = Modulation {
        pressure: vec![
            Control {
                at: 0.25,
                value: 127.,
            },
            Control { at: 1., value: 0. },
        ],
        slide: vec![],
        ..Default::default()
    };
    let mut wet = render(&p, 0);
    let mut seek = render(&p, 768);
    let clock = p.clock();
    let seek_frame = (p.seconds(768) * 48_000.).round() as u32;
    let frames = (p.seconds(2400) * 48_000.).round() as u32;
    let mut max_err = 0f64;
    let mut seek_err = 0f32;
    let mut gain = 0f32;
    for frame in 0..frames {
        let raw = dry.frame();
        let actual = wet.frame();
        assert_eq!(actual[1], raw[1]);
        let phase = clock.tick_at(frame as f64 / 48000.) / 2400.;
        let expected =
            raw[0] as f64 * (1. + 0.75 * p.tracks[0].notes[0].modulation.at(phase)[0] / 127.);
        max_err = max_err.max((actual[0] as f64 - expected).abs());
        if raw[0].abs() > 0.02 {
            gain = gain.max(actual[0] / raw[0]);
        }
        if frame >= seek_frame {
            let read = seek.frame();
            if frame > seek_frame + 200 {
                seek_err = seek_err.max((read[0] - actual[0]).abs());
            }
        }
    }
    println!(
        "Pressure ramp {frames} frames, maximum amplitude error {max_err}, peak gain {gain}, seek error {seek_err}"
    );
    assert!(max_err < 1e-6 && (1.749..=1.751).contains(&gain) && seek_err < 1e-5);
}
#[test]
fn measured_brightness_changes_high_partials_and_neutral_is_exact() {
    let mut p = change(
        &Project::blank(),
        json!([
            {"op":"settings","bpm":60.,"echo":0.,"space":0.},
            {"op":"write","track":1,"notes":[{"start":0,"step":0,"duration":960}]}
        ]),
    )
    .unwrap();
    p.tracks[0].sample = Some(Sample {
        key: "44".repeat(16),
        name: "Тест".into(),
        root_hz: 440.,
        looped: false,
        frames: 48000,
    });
    let wav: edo::synth::Audio = (0..48000)
        .map(|i| {
            let phase = i as f64 * std::f64::consts::TAU * 440. / 48000.;
            (0.32 * phase.sin() + 0.18 * (phase * 12.).sin()) as f32
        })
        .collect();
    let mut sample = |slide: Option<f64>| {
        p.tracks[0].notes[0].modulation.slide =
            slide.map_or_else(Vec::new, |value| vec![Control { at: 0., value }]);
        let mut r = Render::new(&p, Region::default(), &mut Cache::default(), &|_| {
            Ok(wav.clone())
        })
        .unwrap();
        (0..33600)
            .map(|_| r.frame()[0])
            .skip(9600)
            .collect::<Vec<_>>()
    };
    let normal = sample(None);
    assert_eq!(sample(Some(64.)), normal);
    let ratio = |x: Vec<f32>| {
        let amplitude = |hz: f64| {
            let (mut y, mut z) = (0., 0.);
            for (i, &v) in x.iter().enumerate() {
                let (s, c) = (std::f64::consts::TAU * i as f64 * hz / 48000.).sin_cos();
                y += v as f64 * s;
                z += v as f64 * c;
            }
            y.hypot(z)
        };
        amplitude(5280.) / amplitude(440.)
    };
    let a = ratio(sample(Some(0.)));
    let b = ratio(normal);
    let c = ratio(sample(Some(127.)));
    println!("Slide spectral ratios at 0, 64, 127: {a:.4}, {b:.4}, {c:.4}");
    assert!(a < b * 0.4 && c > b * 1.6);
}
