//! Verify exported loops against repeated live playback at the sample level.
use edo::{
    bank::RATE,
    edit,
    export::{self, Format},
    master::{self, Target},
    meter::Meter,
    music::*,
    synth::{Cache, Region, Render},
    workspace::{Workspace, unique},
};
use serde_json::{from_value, json};
use std::fs;

fn work() -> Workspace {
    Workspace::open(std::env::temp_dir().join(unique())).unwrap()
}
fn frames(p: &Project, r: Region) -> usize {
    let count = |t| (p.seconds(t) * RATE as f64).round() as usize;
    count(r.to.unwrap()) - count(r.from)
}
fn parsed(bytes: &[u8]) -> Vec<[f32; 2]> {
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(
        u32::from_le_bytes(bytes[40..44].try_into().unwrap()) as usize,
        bytes.len() - 44
    );
    assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), RATE);
    let decode = |i: &[u8]| i32::from_le_bytes([0, i[0], i[1], i[2]]) as f32 / 2_147_483_648.;
    bytes[44..]
        .as_chunks::<6>()
        .0
        .iter()
        .map(|p| [decode(&p[..3]), decode(&p[3..])])
        .collect()
}
fn signal(end: u32) -> Project {
    let mut p = Project::blank();
    p.bpm = 120.;
    p.tracks[0].tone.pure = true;
    p.tracks[0].instrument = 601;
    p.tracks[0].gain = 1.;
    p.loop_on = true;
    p.loop_start = 665;
    p.loop_end = 1844;
    p.echo = 0.;
    p.space = 0.;
    edit::edited(&p,from_value(json!([
        {"op":"write","track":1,"notes":[{"start":0,"step":0,"duration":end,"velocity":112}]},
        {"op":"automation","track":1,"lane":"pan","points":[{"tick":665,"value":-1.0},{"tick":1844,"value":1.0}]}
    ])).unwrap()).unwrap()
}
fn live(p: &Project, r: Region) -> Render {
    let mut p = p.clone();
    p.loop_on = true;
    p.loop_start = r.from;
    p.loop_end = r.to.unwrap();
    Render::new(&p, r, &mut Cache::default(), &|_| unreachable!()).unwrap()
}
#[test]
fn no_jump_across_sustain_pan_or_old_release() {
    // At 120 BPM a note ending 50 ticks before the loop already has
    // 1,250 frames of release. The old 960-frame cap cut it abruptly.
    let mut largest = 0f32;
    for end in [2500, 1844, 1794, 1754] {
        let p = signal(end);
        let r = Region::cycle(&p);
        let mut playing = live(&p, r);
        let period = frames(&p, r);
        let mut previous = [0.; 2];
        let mut max_step = 0f32;
        let mut edge = 0f32;
        let mut body = 0f32;
        for i in 0..period * 21 {
            let frame = playing.frame();
            if i >= period {
                let t = i % period;
                for ch in 0..2 {
                    let step = (frame[ch] - previous[ch]).abs();
                    if t <= 144 {
                        edge = edge.max(step);
                    } else {
                        max_step = max_step.max(step);
                    }
                    body = body.max(frame[ch].abs());
                }
            }
            previous = frame;
        }
        let ratio = edge / max_step;
        eprintln!(
            "off {end}, body {body:.6}, largest step at seam {edge:.6}, inside {max_step:.6}, ratio {ratio:.4}"
        );
        assert!(body > 0.02 && ratio < 1.17);
        largest = largest.max(ratio);
    }
    assert!(largest > 0.5);
}
#[test]
fn arbitrary_tempo_fx_and_controls_match_continuous_audio() {
    let w = work();
    let mut p = signal(4500);
    p.loop_on = false;
    p.bpm = 147.012;
    p.echo = 0.61;
    p.space = 0.79;
    p=edit::edited(&p,from_value(json!([
        {"op":"tempo","points":[{"tick":708,"bpm":88.21},{"tick":1798,"bpm":239.5}]},
        {"op":"write","track":1,"notes":[{"start":836,"step":7,"duration":1650,
            "bend":[{"at":0.23,"cents":40},{"at":0.98,"cents":-72}],
            "modulation":{"pressure":[{"at":0.2,"value":104}],"slide":[{"at":1.0,"value":12}]}}]}
    ])).unwrap()).unwrap();
    let mut largest = 0f32;
    let mut total = 0usize;
    for (i, (a, b)) in [(91, 2400), (1720, 1852), (1819, 1879), (692, 1703)]
        .into_iter()
        .enumerate()
    {
        let r = Region {
            from: a,
            to: Some(b),
            looping: true,
            track: None,
        };
        let path = w.root.join(format!("take{i}.wav"));
        let mut last = 0.;
        export::monitored(&w, &p, &path, Format::Wav, r, false, &mut |v| {
            assert!((last..=1.).contains(&v));
            last = v;
            Ok(())
        })
        .unwrap();
        assert_eq!(last, 1.);
        let wav = parsed(&fs::read(path).unwrap());
        let n = frames(&p, r);
        assert_eq!(wav.len(), n);
        let mut playing = live(&p, r);
        for _ in 0..(600000usize.div_ceil(n) * n) {
            playing.frame();
        }
        for f in wav.iter().cycle().take(n * 3) {
            let actual = playing.frame();
            for c in 0..2 {
                largest = largest.max((f[c] - actual[c]).abs());
            }
            total += 1;
        }
    }
    eprintln!("continuous playback vs PCM24 loop: {total} stereo samples, max error {largest}");
    assert!(largest < 3.0 / 8_388_608.);
    assert!(!p.loop_on);
    fs::remove_dir_all(w.root).unwrap();
}
#[test]
fn exact_aligned_stems_and_abort_while_priming() {
    let w = work();
    let p = w.read().unwrap().project;
    let r = Region {
        from: 94,
        to: Some(3700),
        looping: true,
        track: None,
    };
    let out = w.root.join("segments.stems");
    export::export(&w, &p, &out, Format::Stems, r).unwrap();
    let files: Vec<_> = fs::read_dir(out).unwrap().collect();
    assert!(files.len() >= 2);
    for f in files {
        assert_eq!(
            f.unwrap().metadata().unwrap().len() as usize,
            44 + frames(&p, r) * 6
        );
    }
    let path = w.root.join("loop.wav");
    let err = export::monitored(&w, &p, &path, Format::Wav, r, false, &mut |v| {
        if v > 0.02 {
            return Err("cancel".into());
        }
        Ok(())
    })
    .unwrap_err();
    assert_eq!(&err, "cancel");
    assert!(!path.exists());
    assert!(export::export(&w, &p, &path, Format::Mid, r).is_err());
    let short = Region {
        to: Some(r.from + 59),
        ..r
    };
    assert!(export::export(&w, &p, &path, Format::Wav, short).is_err());
    assert!(!path.exists());
    fs::remove_dir_all(w.root).unwrap();
}
#[test]
fn periodic_limiter_protects_true_peak_across_wraps() {
    let w = work();
    let mut p = w.read().unwrap().project;
    p.bpm = 129.71;
    let mut reduced = 0;
    for (i, (start, end)) in [
        (612, 3021),
        (229, 2181),
        (71, 3918),
        (1612, 5181),
        (2143, 2999),
    ]
    .into_iter()
    .enumerate()
    {
        let r = Region {
            from: start,
            to: Some(end),
            track: None,
            looping: true,
        };
        let path = w.root.join(format!("clip-{i}.wav"));
        let target = Target {
            lufs: -9.,
            peak: -4.,
            limit_db: 6.,
        };
        let mut last = 0.;
        let summary = master::export(&w, &p, &path, r, target, false, &mut |v| {
            assert!((last..=1.).contains(&v));
            last = v;
            Ok(())
        })
        .unwrap();
        assert_eq!(last, 1.);
        let pcm = parsed(&fs::read(path).unwrap());
        assert_eq!(pcm.len(), frames(&p, r));
        assert_eq!(pcm.len(), summary.output.frames as usize);
        let mut repeated = Meter::default();
        for f in pcm.iter().cycle().take(pcm.len() * 3) {
            repeated.push(*f);
        }
        let peak = repeated.finish(0).true_peak_dbtp.unwrap();
        eprintln!(
            "loop {start}..{end} frames={} peak={peak} reduction={}",
            pcm.len(),
            summary.reduction_db
        );
        assert!(peak <= target.peak);
        assert_eq!(Some(peak), summary.output.true_peak_dbtp);
        reduced += usize::from(summary.reduction_db > 0.);
    }
    assert!(reduced > 0);
    let path = w.root.join("short.wav");
    assert!(
        master::export(
            &w,
            &p,
            &path,
            Region {
                from: 0,
                to: Some(100),
                looping: true,
                track: None
            },
            Target {
                lufs: -14.,
                peak: -1.,
                limit_db: 0.
            },
            false,
            &mut |_| Ok(())
        )
        .is_err()
    );
    assert!(!path.exists());
    fs::remove_dir_all(w.root).unwrap();
}
