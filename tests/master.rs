//! Mastering is a separate export path. No project changes, no implicit
//! limiter and no partially replaced file on cancelled or silent output.
use edo::{
    bank::RATE,
    export::{self, Format},
    master::{self, Target},
    meter::Meter,
    music::{PPQ, Project},
    synth::Region,
    workspace::{Workspace, unique},
};
use std::fs;

fn stereo(bytes: &[u8]) -> impl Iterator<Item = [f32; 2]> + '_ {
    fn sample(b: &[u8]) -> f32 {
        let scale = 1 << 23;
        let x = (b[0] as i32) | ((b[1] as i32) << 8) | ((b[2] as i8 as i32) << 16);
        x as f32 / scale as f32
    }
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), RATE);
    assert_eq!(&bytes[34..36], &24u16.to_le_bytes());
    assert_eq!((bytes.len() - 44) % 6, 0);
    bytes[44..]
        .as_chunks::<6>()
        .0
        .iter()
        .map(|p| [sample(&p[..3]), sample(&p[3..])])
}
fn work() -> Workspace {
    Workspace::open(std::env::temp_dir().join(unique())).unwrap()
}
fn target() -> Target {
    Target {
        lufs: -20.,
        peak: -1.,
        limit_db: 0.,
    }
}
fn selection() -> Region {
    Region {
        from: 218,
        to: Some(2 * PPQ + 19),
        track: None,
        looping: false,
    }
}
#[test]
fn gain_preserves_all_samples_and_reports_exact_pcm() {
    let w = work();
    let d = w.read().unwrap();
    let region = selection();
    let raw = w.root.join("raw.wav");
    let file = w.root.join("leveled.wav");
    export::export(&w, &d.project, &raw, Format::Wav, region).unwrap();
    let mut last = 0.;
    let r = master::export(&w, &d.project, &file, region, target(), false, &mut |p| {
        assert!((last..=1.).contains(&p));
        last = p;
        Ok(())
    })
    .unwrap();
    assert_eq!(last, 1.);
    assert_eq!(r.reduced_ms, 0);
    assert_eq!(r.reduction_db, 0.);
    assert!(r.reached);
    let bytes = fs::read(&file).unwrap();
    let before = fs::read(&raw).unwrap();
    assert_eq!(bytes.len(), before.len());
    let mut m = Meter::default();
    let gain = 10f32.powf(r.gain_db as f32 / 20.);
    let mut max_error = 0f32;
    for (a, b) in stereo(&before).zip(stereo(&bytes)) {
        m.push(b);
        for c in 0..2 {
            max_error = max_error.max((a[c] * gain - b[c]).abs());
        }
    }
    assert!(max_error < (1. + gain) / 8_388_608. + 1e-7, "{max_error}");
    assert_eq!(
        serde_json::to_value(m.finish(0)).unwrap(),
        serde_json::to_value(r.output).unwrap()
    );
    assert_eq!(w.read().unwrap().revision, d.revision);
    assert!(
        master::export(&w, &d.project, &file, region, target(), false, &mut |_| Ok(
            ()
        ))
        .is_err()
    );
    assert_eq!(fs::read(&file).unwrap(), bytes);
    fs::remove_dir_all(w.root).unwrap();
}

#[test]
fn linked_peak_reduction_is_optional_bounded_and_cancel_safe() {
    let w = work();
    let d = w.read().unwrap();
    let file = w.root.join("peak.wav");
    let region = selection();
    let loud = Target {
        lufs: -8.,
        peak: -6.,
        limit_db: 0.,
    };
    let fixed =
        master::export(&w, &d.project, &file, region, loud, false, &mut |_| Ok(())).unwrap();
    assert!(fixed.peak_constrained && !fixed.reached && fixed.reduced_ms == 0);
    assert!(fixed.output.true_peak_dbtp.unwrap() <= loud.peak);
    let allowed = Target {
        limit_db: 3.,
        ..loud
    };
    let r = master::export(
        &w,
        &d.project,
        &file,
        region,
        allowed,
        true,
        &mut |_| Ok(()),
    )
    .unwrap();
    assert!(r.peak_constrained && r.reduced_ms > 0);
    assert!((2.98..=3.).contains(&r.reduction_db));
    assert!(r.output.integrated_lufs > fixed.output.integrated_lufs);
    assert!(r.output.true_peak_dbtp.unwrap() <= allowed.peak);
    let bytes = fs::read(&file).unwrap();
    for threshold in [0., 0.22, 0.5, 0.8, 1.] {
        let cancelled = master::export(&w, &d.project, &file, region, allowed, true, &mut |p| {
            if p >= threshold {
                Err("stop".into())
            } else {
                Ok(())
            }
        });
        assert_eq!(cancelled.unwrap_err(), "stop");
        assert_eq!(fs::read(&file).unwrap(), bytes);
    }
    assert!(
        fs::read_dir(&w.root).unwrap().all(|e| !e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".tmp"))
    );
    fs::remove_dir_all(w.root).unwrap();
}

#[test]
fn silence_and_invalid_targets_do_not_publish() {
    let w = work();
    let file = w.root.join("nothing.wav");
    let p = Project::blank();
    for target in [
        Target {
            lufs: -7.,
            ..target()
        },
        Target {
            lufs: -37.,
            ..target()
        },
        Target {
            peak: 0.,
            ..target()
        },
        Target {
            peak: -7.,
            ..target()
        },
        Target {
            limit_db: 6.1,
            ..target()
        },
        Target {
            limit_db: f64::NAN,
            ..target()
        },
    ] {
        assert!(target.validate().is_err());
    }
    for looping in [false, true] {
        assert!(
            master::export(
                &w,
                &p,
                &file,
                Region {
                    looping,
                    ..selection()
                },
                target(),
                false,
                &mut |_| Ok(())
            )
            .is_err()
        );
        assert!(!file.exists());
    }
    fs::remove_dir_all(w.root).unwrap();
}
