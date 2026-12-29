use edo::{edit, music::*};
use serde_json::{Value, json};
fn change(p: &Project, items: Value) -> edo::Result<Project> {
    edit::edited(p, serde_json::from_value(items).unwrap())
}
fn source() -> Project {
    change(&Project::blank(),json!([{"op":"write","track":1,"notes":[
      {"step":3,"start":1920,"duration":1920,"fine":-12.5,"velocity":105,
       "bend":[{"at":0.2,"cents":79.},{"at":0.85,"cents":-11.}]},
      {"step":7,"start":1920,"duration":480,"bend":[{"at":0.,"cents":13.},{"at":0.3,"cents":72.},{"at":1.,"cents":-104.}]}
    ]}])).unwrap()
}
#[test]
fn crop_extend_and_slip_bends_stay_on_original_ticks() {
    let p = source();
    let mut worst = 0f64;
    let mut compared = 0;
    for left in [-1920, -815, -120, -1, 0, 1, 135, 210, 320, 479] {
        for right in [-479, -166, -20, 0, 1, 187, 344, 1200] {
            if 480 + right - left < 1 || (left == 0 && right == 0) {
                continue;
            }
            let out=change(&p,json!([{"op":"resize","track":1,"ids":[1,2],"left":left,"right":right,"fixed_bend":true}])).unwrap();
            for before in &p.tracks[0].notes {
                let after = out.tracks[0]
                    .notes
                    .iter()
                    .find(|n| n.id == before.id)
                    .unwrap();
                assert_eq!(after.step, before.step);
                assert_eq!(after.fine, before.fine);
                assert_eq!(after.velocity, before.velocity);
                assert_eq!(after.start as i32, before.start as i32 + left);
                assert_eq!(after.end() as i32, before.end() as i32 + right);
                for tick in after.start..=after.end() {
                    worst = worst.max((after.bend_at_tick(tick) - before.bend_at_tick(tick)).abs());
                    compared += 1;
                }
            }
        }
    }
    println!("fixed bend, {compared} ticks worst error {worst:.12} cents");
    assert!(worst < 1e-8);
}
#[test]
fn edge_resize_scales_time_and_keeps_unselected_notes() {
    let p = source();
    let changed = change(&p, json!([{"op":"resize","track":1,"ids":[1],"left":240}])).unwrap();
    let after = changed.tracks[0].notes.iter().find(|n| n.id == 1).unwrap();
    assert_eq!(after.start, 2160);
    assert_eq!(after.end(), 3840);
    let b = &p.tracks[0].notes;
    assert_eq!(after.bend, b.iter().find(|n| n.id == 1).unwrap().bend);
    assert_eq!(
        changed.tracks[0].notes.iter().find(|n| n.id == 2),
        b.iter().find(|n| n.id == 2)
    );
}
#[test]
fn rejects_empty_crossed_or_out_of_range_edits_atomically() {
    let p = source();
    for (left, right) in [
        (0, 0),
        (-1921, 0),
        (480, 0),
        (1, -479),
        (0, -480),
        (0, i32::MAX),
        (i32::MIN, 7),
    ] {
        assert!(
            change(
                &p,
                json!([{"op":"resize","track":1,"ids":[1,2],"left":left,"right":right}])
            )
            .is_err()
        );
    }
    for ids in [vec![], vec![3], vec![2, 2]] {
        assert!(change(&p, json!([{"op":"resize","track":1,"ids":ids,"right":100}])).is_err());
    }
    assert_eq!(p, source());
}
