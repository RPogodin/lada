use edo::{
    bank::RATE,
    export,
    music::*,
    showpiece,
    synth::{Cache, Region, Render},
};
#[test]
fn editable_arrangement_keeps_the_transition_and_exports_as_midi() {
    let p = showpiece::score().unwrap();
    p.validate().unwrap();
    assert_eq!(p.edo, 31);
    assert_eq!(p.tracks.len(), 7);
    assert_eq!(p.markers.len(), 6);
    assert!(p.count() > 600);
    assert!(p.tracks.iter().all(|t| !t.notes.is_empty()));
    let mut before = 0;
    let mut after = 0;
    for n in p.tracks.iter().flat_map(|t| &t.notes) {
        let half = 12. * (p.frequency_at(n, n.start) / 440.).log2();
        if n.start < PPQ * 16 {
            before += 1;
            assert!((half - half.round()).abs() < 1e-8);
        }
        if n.start >= PPQ * 32 && (half - half.round()).abs() > 0.3 {
            after += 1;
        }
    }
    assert!(before > 30 && after > 60);
    assert!(
        p.tracks
            .iter()
            .flat_map(|t| &t.notes)
            .any(|n| n.start >= PPQ * 16 && n.start < PPQ * 32 && !n.bend.is_empty())
    );
    for track in &p.tracks[..2] {
        assert!(
            track
                .notes
                .iter()
                .filter(|n| !n.modulation.pressure.is_empty() && !n.modulation.slide.is_empty())
                .count()
                >= 10
        );
    }
    assert!(export::midi(&p, Region::default()).is_ok());
    println!(
        "arrangement {} notes, {before} opening notes on semitones, {after} onsets over 30 cents away after bar 8",
        p.count()
    );
}

#[test]
#[ignore = "render every part of the full 32-bar arrangement"]
fn all_sections_and_individual_parts_have_headroom() {
    let p = showpiece::score().unwrap();
    let mut cache = Cache::default();
    let mut sections = (0..=p.bars)
        .map(|i| (p.seconds(i * 4 * PPQ) * RATE as f64).round() as usize)
        .collect::<Vec<_>>();
    sections.push((p.seconds(p.length()) * RATE as f64).round() as usize + 3 * RATE as usize);
    for tr in std::iter::once(None).chain(p.tracks.iter().map(|t| Some(t.id))) {
        let mut r = Render::new(
            &p,
            Region {
                track: tr,
                ..Default::default()
            },
            &mut cache,
            &|_| unreachable!(),
        )
        .unwrap();
        let mut peak = 0f32;
        let mut energy = Vec::new();
        let mut jumps = 0f32;
        let mut last = [0f32; 2];
        for pair in sections.windows(2) {
            let mut sq = 0.;
            for _ in pair[0]..pair[1] {
                let frame = r.frame();
                for (i, &sample) in frame.iter().enumerate() {
                    assert!(sample.is_finite());
                    sq += f64::from(sample).powi(2);
                    peak = peak.max(sample.abs());
                    jumps = jumps.max((sample - last[i]).abs());
                }
                last = frame;
            }
            energy.push((sq / 2. / (pair[1] - pair[0]) as f64).sqrt());
        }
        let max = energy.iter().copied().fold(0., f64::max);
        println!(
            "mix {:?} peak {peak:.4} max_delta {jumps:.4} rms_max {max:.4} rms_per_bar_x_1000 {:?}",
            tr,
            energy
                .iter()
                .map(|v| (1000. * v).round() as u32)
                .collect::<Vec<_>>()
        );
        assert!(peak > 0.008 && peak < 0.92);
        assert!(max > 0.003);
        if tr.is_none() {
            assert!(energy[..32].iter().all(|v| *v > 0.005));
            assert!(last[0].abs() < 0.0005 && last[1].abs() < 0.0005);
        }
    }
}
