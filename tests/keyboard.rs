use edo::{
    keyboard::{self, Layout, Mode},
    tuning,
    workspace::{Workspace, unique},
};

#[test]
fn keyboard_shapes_across_all_presets() {
    for edo in tuning::POPULAR {
        let map = keyboard::map(edo, 0, &[], Layout::default()).unwrap();
        println!(
            "{edo} EDO • {}x{} unique pitches {} classes {}",
            map.x, map.y, map.distinct_pitches, map.distinct_classes
        );
        assert!(map.distinct_classes >= 12);
        assert_eq!(map.steps[0], Some(-edo));
        assert_eq!(map.steps.len(), 40);
        for (i, key) in map.steps.iter().enumerate() {
            let v = key.unwrap();
            if i % 10 != 0 {
                assert_eq!(v - map.steps[i - 1].unwrap(), map.x)
            }
            if i >= 10 {
                assert_eq!(v - map.steps[i - 10].unwrap(), map.y)
            }
        }
        for (mode, ratio) in [
            (Mode::Fourth, 4. / 3.),
            (Mode::Fifth, 1.5),
            (Mode::Third, 1.25),
        ] {
            let m = keyboard::map(
                edo,
                0,
                &[],
                Layout {
                    mode,
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(m.y, tuning::nearest(edo, ratio));
        }
    }
}
#[test]
fn all_edo_values_and_scale_degrees_stay_on_the_roll() {
    for edo in 2..=600 {
        let m = keyboard::map(edo, 0, &[], Layout::default()).unwrap();
        assert!(
            m.steps
                .iter()
                .flatten()
                .all(|s| (-5 * edo..=4 * edo).contains(s))
        );
        let scale = [0, edo - 1];
        for tonic in [0, edo - 1] {
            let m = keyboard::map(
                edo,
                tonic,
                &scale,
                Layout {
                    mode: Mode::Scale,
                    ..Default::default()
                },
            )
            .unwrap();
            assert!(
                m.steps
                    .iter()
                    .flatten()
                    .all(|s| scale.contains(&(s - tonic).rem_euclid(edo)))
            );
            let pitches = m.steps.iter().flatten().collect::<Vec<_>>();
            assert!(pitches.windows(2).all(|pair| pair[0] < pair[1]));
        }
    }
}
#[test]
fn profiles_are_per_edo_and_outside_the_score() {
    let dir = std::env::temp_dir().join(unique());
    let w = Workspace::open(dir.clone()).unwrap();
    let mut p = w.read().unwrap().project;
    let original = p.clone();
    let m = Layout {
        mode: Mode::Custom,
        x: Some(1),
        y: Some(5),
        origin: Some(-2),
    };
    assert!(keyboard::get(&w, &p, Some(Layout { y: Some(20), ..m })).is_err());
    let saved = keyboard::get(&w, &p, Some(m)).unwrap();
    assert_eq!(saved.steps[10], Some(3));
    let w = Workspace::open(dir.clone()).unwrap();
    p.edo = 31;
    p.scale.clear();
    assert_eq!(
        keyboard::get(&w, &p, None).unwrap().layout,
        Layout::default()
    );
    assert_eq!(keyboard::get(&w, &original, None).unwrap().layout, m);
    assert_eq!(w.read().unwrap().revision, 1);
    assert_eq!(w.read().unwrap().project, original);
    std::fs::remove_dir_all(dir).unwrap();
}
