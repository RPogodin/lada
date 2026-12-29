use edo::{
    bank,
    music::*,
    tempo::Point,
    timbres::{Order, Passage, Ranking, rank},
};
use std::collections::BTreeSet;

fn listing(p: &Project, from: Option<u32>, to: Option<u32>, like: Option<u16>) -> Ranking {
    rank(
        Some(Passage {
            project: p,
            track: 1,
            from,
            to,
        }),
        like,
        &|_| unreachable!(),
    )
    .unwrap()
}
fn note(id: u32, step: i32) -> Note {
    Note {
        modulation: Default::default(),
        id,
        step,
        start: (id - 1) * PPQ,
        duration: PPQ,
        velocity: 85,
        fine: 0.,
        bend: vec![],
    }
}
#[test]
fn unique_profiles_self_distance_and_different_family() {
    let list = rank(None, Some(392), &|_| unreachable!()).unwrap();
    let mut matched = bank::catalog();
    list.sort(&mut matched, Order::Similar);
    assert_eq!(matched[0].id, 392);
    let mut fingerprints = BTreeSet::new();
    for i in &matched {
        let v = list.score(i.id);
        fingerprints.insert((
            v.rise_ms,
            v.bands,
            v.held_percent,
            v.tail_percent,
            (v.centroid_ratio * 1e5).round() as u32,
        ));
        assert_eq!(v.distance.unwrap() == 0., i.id == 392);
        assert!(v.rise_ms > 0 && v.held_percent <= 100 && v.tail_percent <= 100);
        assert!(v.bands.iter().any(|&a| a > 0));
        assert!((0.6..20.).contains(&v.centroid_ratio));
    }
    assert_eq!(fingerprints.len(), bank::SIZE);
    let similar = matched[1].id;
    let second = rank(None, Some(similar), &|_| unreachable!()).unwrap();
    assert_eq!(list.score(similar).distance, second.score(392).distance);
    let distant = matched.last().unwrap().id;
    list.sort(&mut matched, Order::Contrast);
    assert_eq!(matched[0].id, distant);
    assert!(list.score(distant).distance.unwrap() > 5. * list.score(similar).distance.unwrap());
    list.sort(&mut matched, Order::Bright);
    let brightest = matched[0].id;
    list.sort(&mut matched, Order::Dark);
    assert_eq!(brightest, matched.last().unwrap().id);
    list.sort(&mut matched, Order::Short);
    let slow = list.score(matched.last().unwrap().id).held_percent;
    assert!(list.score(matched[0].id).held_percent < 10 && slow > 80);
    list.sort(&mut matched, Order::Slow);
    assert!(list.score(matched[0].id).rise_ms > 200);
    list.sort(&mut matched, Order::Fast);
    assert!(list.score(matched[0].id).rise_ms <= 4);
    println!(
        "{} measured timbres • neighbors of 392: {similar} • most distant: {distant}",
        fingerprints.len()
    );
    assert!(rank(None, Some(1025), &|_| unreachable!()).is_err());
}
#[test]
fn weight_by_register_hold_overlap_tempo_and_pitch_motion() {
    let mut p = Project::blank();
    p.edo = 31;
    p.bpm = 120.;
    p.reference_hz = 440.;
    p.tracks[0].instrument = 1005;
    let empty = listing(&p, None, None, None);
    assert_eq!(empty.weights, [0., 0., 1., 0.]);
    p.tempo = vec![Point {
        tick: PPQ,
        bpm: 60.,
    }];
    p.tracks[0].notes = vec![note(1, -62), note(2, 31)];
    let both = listing(&p, None, None, None);
    assert_eq!(both.notes, 2);
    assert_eq!(both.weights, [0.33333, 0., 0., 0.66667]);
    assert_eq!(both.score(1005).distance, Some(0.));
    let first = listing(&p, Some(PPQ / 2), Some(PPQ), Some(25));
    assert_eq!(first.notes, 1);
    assert_eq!(first.weights, [1., 0., 0., 0.]);
    assert_eq!(first.score(25).distance, Some(0.));
    assert_ne!(
        first.score(1005).centroid_ratio,
        both.score(1005).centroid_ratio
    );
    p.tracks[0].notes[0].bend = vec![Bend {
        at: 1.,
        cents: 1200.,
    }];
    let bend = listing(&p, None, Some(PPQ), None);
    assert_eq!(bend.weights, [0.5, 0.5, 0., 0.]);
    p.tracks[0].tone.pure = true;
    let sine = listing(&p, None, Some(PPQ), None);
    assert!(sine.score(1005).distance.unwrap() > 0.1);
    let q = Passage {
        project: &p,
        track: 1,
        from: Some(PPQ),
        to: Some(PPQ),
    };
    assert!(rank(Some(q), None, &|_| unreachable!()).is_err());
}

#[test]
fn local_sampler_can_be_the_reference_without_changing_project() {
    let mut p = Project::blank();
    let t = &mut p.tracks[0];
    t.instrument = 201;
    t.sample = Some(Sample {
        key: "aa44aa44aa44aa44aa44aa44aa44aa44".into(),
        name: "Signal".into(),
        root_hz: 440.,
        looped: false,
        frames: 96000,
    });
    let original = p.clone();
    let q = || Passage {
        project: &p,
        track: 1,
        from: None,
        to: None,
    };
    let waveform: edo::synth::Audio = (0..96000)
        .map(|i| (std::f32::consts::TAU * i as f32 * 440. / 48000.).sin() * 0.55)
        .collect();
    let calls = std::cell::Cell::new(0);
    let result = rank(Some(q()), None, &|s| {
        assert_eq!(s.key, "aa44aa44aa44aa44aa44aa44aa44aa44");
        calls.set(calls.get() + 1);
        Ok(waveform.clone())
    })
    .unwrap();
    assert_eq!(calls.get(), 1);
    let mut records = bank::catalog();
    result.sort(&mut records, Order::Similar);
    let near = result.score(records[0].id);
    let far = result.score(records.last().unwrap().id);
    assert!(near.centroid_ratio < 1.6 && near.held_percent > 60);
    assert!(near.distance.unwrap() * 2.5 < far.distance.unwrap());
    assert_eq!(original, p);
    let silent = rank(Some(q()), None, &|_| Ok(vec![0.; 96000].into()));
    assert!(silent.is_err());
}
