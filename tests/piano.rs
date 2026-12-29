use edo::{
    piano::{Labels, Layout, Mark, Source, get},
    workspace::{Workspace, unique},
};

#[test]
fn fold_rows_are_consistent_in_every_edo() {
    let path = std::env::temp_dir().join(unique());
    let w = Workspace::open(path.clone()).unwrap();
    let before = w.read().unwrap().revision;
    for edo in 2..=600 {
        let v = get(&w, edo, edo - 1, &[], None).unwrap();
        assert_eq!(v.layout.folded, edo >= 48);
        assert!(v.fold_steps.windows(2).all(|p| p[0] < p[1]));
        assert_eq!(v.fold_steps.first(), Some(&0));
        assert!(v.fold_steps.last().is_some_and(|s| *s < edo));
        assert_eq!(v.fold_steps.len(), 12.min(edo as usize));
        let v = get(&w, edo, 0, &[0, edo - 1], None).unwrap();
        assert_eq!(v.fold_steps, [0, edo - 1]);
    }
    assert_eq!(w.read().unwrap().revision, before);
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn saved_marks_survive_relaunch_and_never_mutate_the_score() {
    let path = std::env::temp_dir().join(unique());
    let w = Workspace::open(path.clone()).unwrap();
    let before = w.read().unwrap();
    let mut layout = Layout::initial(159);
    layout.source = Source::Both;
    layout.labels = Labels::Degree;
    layout.radius = 4;
    layout.marks.push(Mark {
        step: 93,
        name: "Квинта".into(),
        color: 2,
    });
    let v = get(&w, 159, 9, &[0, 27, 73, 136], Some(layout.clone())).unwrap();
    assert_eq!(v.fold_steps, [0, 27, 73, 93, 136]);
    let w2 = Workspace::open(path.clone()).unwrap();
    let v = get(&w2, 159, 13, &[0, 39, 73, 121], None).unwrap();
    assert_eq!(v.layout, layout);
    assert_eq!(v.fold_steps, [0, 39, 73, 93, 121]);
    assert!(get(&w, 31, 0, &[], None).unwrap().layout.marks.is_empty());
    layout.source = Source::Marks;
    let v = get(&w2, 159, 5, &[0, 27, 73, 136], Some(layout.clone())).unwrap();
    assert_eq!(v.fold_steps, [0, 93]);
    let mut bad = layout.clone();
    bad.marks.push(bad.marks[0].clone());
    assert!(get(&w, 159, 2, &[], Some(bad)).is_err());
    let mut bad = layout.clone();
    bad.marks[0].name = "Слишком длинная".into();
    assert!(get(&w, 159, 2, &[], Some(bad)).is_err());
    assert!(get(&w, 72, 2, &[], Some(layout.clone())).is_err());
    assert_eq!(get(&w, 159, 0, &[], None).unwrap().layout, layout);
    std::fs::write(path.join("piano/159.json"), "{bad").unwrap();
    assert_eq!(
        get(&w, 159, 0, &[], None).unwrap().layout,
        Layout::initial(159)
    );
    let after = w2.read().unwrap();
    assert_eq!(after.revision, before.revision);
    assert_eq!(after.project, before.project);
    std::fs::remove_dir_all(path).unwrap();
}
