use super::*;
use crate::{music::PPQ, workspace::unique};
use std::fs;

fn tick(deck: &mut Deck, n: usize) -> Vec<[f32; 2]> {
    deck.begin();
    let samples = (0..n).map(|_| deck.frame()).collect();
    deck.end();
    samples
}
fn ramps(s: &Arc<State>, len: usize) -> Deck {
    let a = (0..len).map(|i| [i as f32 / len as f32, 0.]).collect();
    let b = (0..len).map(|i| [0., i as f32 / len as f32]).collect();
    Deck::new(s.clone(), [a, b], [1., 0.5])
}
#[test]
fn continuous_time_and_no_wrong_gain_or_extra_attack_when_switching() {
    let s = Arc::new(State::new());
    let mut deck = ramps(&s, 48000);
    s.matched.store(false, Release);
    s.playing.store(true, Release);
    let initial = tick(&mut deck, 600);
    assert_eq!(initial[599], [599. / 48000., 0.]);
    let mut drift = 0f32;
    let mut frame = 600;
    for (b, n) in [
        (true, 1000),
        (false, 100),
        (true, 89),
        (false, 22),
        (true, 2010),
    ] {
        s.b.store(b, Release);
        for sample in tick(&mut deck, n) {
            let err = ((sample[0] + sample[1]) - frame as f32 / 48000.).abs();
            drift = drift.max(err);
            frame += 1;
        }
        assert_eq!(s.at.load(Acquire), frame);
    }
    assert!(drift < 2e-6);
    s.matched.store(true, Release);
    let b = tick(&mut deck, 960);
    assert_eq!(b[959], [0., 0.5 * (frame as f32 + 959.) / 48000.]);
    println!("overlapping switches: {frame} frames, max aligned gain residual {drift}");
}
#[test]
fn pausing_loop_wrap_seeking_natural_end_and_retirement() {
    let s = Arc::new(State::new());
    let mut deck = ramps(&s, 1920);
    s.playing.store(true, Release);
    tick(&mut deck, 2432);
    assert_eq!(s.at.load(Acquire), 512);
    s.playing.store(false, Release);
    let tail = tick(&mut deck, 400);
    assert!(tail[0][0] > 0.);
    assert!(tail[240..].iter().all(|x| *x == [0., 0.]));
    let at = s.at.load(Acquire);
    tick(&mut deck, 4096);
    assert_eq!(s.at.load(Acquire), at);
    s.seek.store(1512, Release);
    s.repeat.store(false, Release);
    tick(&mut deck, 2);
    assert_eq!(s.at.load(Acquire), 1512);
    s.playing.store(true, Release);
    let end = tick(&mut deck, 1280);
    assert!(end[408..].iter().all(|x| *x == [0., 0.]));
    assert!(!s.playing.load(Acquire));
    assert_eq!(s.at.load(Acquire), 1920);
    s.playing.store(true, Release);
    tick(&mut deck, 512);
    assert_eq!(s.at.load(Acquire), 512);
    // Seek while audible, then seek again during the short ramp.
    s.seek.store(20, Release);
    tick(&mut deck, 96);
    s.seek.store(1900, Release);
    tick(&mut deck, 241);
    assert!(!s.playing.load(Acquire));
    s.cancelled.store(true, Release);
    tick(&mut deck, 256);
    assert!(deck.end());
}

#[test]
fn queue_returns_owned_buffers_and_ends_on_silence() {
    let (mut player, mut mixer) = crate::realtime::pair();
    let s = Arc::new(State::new());
    s.playing.store(true, Release);
    let mut block = [0.; 2048];
    player.listen(Box::new(ramps(&s, 1920))).unwrap();
    mixer.fill(&mut block);
    assert!(block[1720] > 0.);
    assert_eq!(Arc::strong_count(&s), 2);
    let last = [block[block.len() - 2], block[block.len() - 1]];
    assert!(last[0] > 0.5);
    player.silence().unwrap();
    // Forced retirement returns the deck immediately. The mixer alone keeps
    // the last stereo sample for a 3 ms declick ramp across callback boundaries.
    let fade = 3 * FRAMES_PER_MS as usize;
    mixer.fill(&mut block[..74]);
    assert_eq!(Arc::strong_count(&s), 2);
    player.clean();
    assert_eq!(Arc::strong_count(&s), 1);
    mixer.fill(&mut block[74..]);
    for (i, &pair) in block.as_chunks::<2>().0.iter().take(fade).enumerate() {
        let weight = (fade - i) as f32 / fade as f32;
        assert_eq!(pair, last.map(|v| v * weight), "fade frame {i}");
    }
    assert!(block[fade * 2..].iter().all(|&x| x == 0.));
    mixer.fill(&mut block);
    assert!(block.iter().all(|&x| x == 0.));
}

#[test]
fn real_pair_common_clock_matches_a_separate_render_and_makes_no_edits() {
    let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
    let d = w.read().unwrap();
    let p = d.project.clone();
    let req = Request {
        id: 12,
        target: 12,
        track: Some(1),
        from: 26,
        to: 3 * PPQ,
        balance: None,
    };
    let length = frame_count(&p, req).unwrap();
    let s = Arc::new(State::new());
    let Prepared {
        mut deck,
        info,
        variation,
    } = prepare(&w, p.clone(), req, length, s.clone()).unwrap();
    assert!(variation.is_none());
    assert_eq!(info["unit"], "LUFS");
    assert_eq!(info["stats"]["to_edo"], 12);
    assert_eq!(info["shifts"].as_array().unwrap().len(), COLUMNS);
    assert!(
        info["trim"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v.as_f64().unwrap() <= 0.)
    );
    let mut other = p.clone();
    crate::edit::retune(&mut other, 12, false).unwrap();
    let mut r = Render::new(
        &other,
        Region {
            from: req.from,
            to: Some(req.to),
            track: req.track,
            looping: false,
        },
        &mut Cache::default(),
        &|sample| w.audio(sample),
    )
    .unwrap();
    s.b.store(true, Release);
    s.matched.store(false, Release);
    s.playing.store(true, Release);
    let b = tick(&mut deck, length as usize);
    for (i, sample) in b.iter().enumerate() {
        let expected = r.frame();
        if (240..length - 240).contains(&(i as u32)) {
            assert_eq!(sample, &expected);
        }
    }
    assert_eq!(w.read().unwrap().revision, d.revision);
    assert_eq!(p.edo, 19);
    let mut long = p.clone();
    long.bars = 42;
    assert!(
        frame_count(
            &long,
            Request {
                to: long.length(),
                ..req
            }
        )
        .is_err()
    );
    assert!(frame_count(&long, Request { to: 28, ..req }).is_err());
    assert!(frame_count(&long, Request { target: 601, ..req }).is_err());
    assert!(
        frame_count(
            &long,
            Request {
                track: Some(1234),
                ..req
            }
        )
        .is_err()
    );
    fs::remove_dir_all(w.root).unwrap();
}

#[test]
fn balance_audition_b_is_exactly_the_candidate_and_never_touches_history() {
    let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
    let d = w.read().unwrap();
    let req = Request {
        id: 12,
        target: d.project.edo,
        track: None,
        from: 0,
        to: PPQ * 4,
        balance: Some(Default::default()),
    };
    let len = frame_count(&d.project, req).unwrap();
    let s = Arc::new(State::new());
    let Prepared {
        mut deck,
        info,
        variation,
    } = prepare(&w, d.project.clone(), req, len, s.clone()).unwrap();
    let other = variation.unwrap();
    assert!(info["stats"]["changed"].as_u64().unwrap() > 0);
    assert_ne!(other, d.project);
    assert_eq!(other.edo, d.project.edo);
    let mut render = Render::new(
        &other,
        Region {
            from: 0,
            to: Some(req.to),
            track: None,
            looping: false,
        },
        &mut Cache::default(),
        &|sample| w.audio(sample),
    )
    .unwrap();
    s.b.store(true, Release);
    s.matched.store(false, Release);
    s.playing.store(true, Release);
    let b = tick(&mut deck, len as usize);
    for (i, sample) in b.iter().enumerate() {
        let expected = render.frame();
        if (960..len - 240).contains(&(i as u32)) {
            assert_eq!(sample, &expected)
        }
    }
    assert_eq!(d.project, w.read().unwrap().project);
    assert!(frame_count(&d.project, Request { target: 12, ..req }).is_err());
    fs::remove_dir_all(w.root).unwrap();
}
