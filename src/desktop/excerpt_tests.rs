use super::*;
use std::time::Duration;

#[test]
fn audition_matches_rendered_selection_and_restores_the_cursor() {
    let dir = std::env::temp_dir().join(crate::workspace::unique());
    let mut checked = 0;
    let mut worst = 0f32;
    for mix in [false, true] {
        for repeat in [false, true] {
            let (player, mut mixer) = realtime::pair();
            let workspace = Workspace::open(dir.clone()).unwrap();
            let mut gui = Desktop::new(workspace, player).unwrap();
            let rev = gui.doc.revision;
            let mut p = gui.doc.project.clone();
            let part = &p.tracks[0];
            let track = part.id;
            let ids = [part.notes[2].id, part.notes[5].id];
            let from = part.notes[2].start;
            let to = part.notes[5].end();
            let start = 173;
            // Deliberately keep the stored loop and the selected phrase
            // disjoint. A muted part can still be auditioned in isolation.
            p.loop_on = true;
            p.loop_start = p.length() - PPQ;
            p.loop_end = p.length();
            p.tracks[0].mute = !mix;
            p.validate().unwrap();
            gui.doc.project = p.clone();
            gui.seek = start;
            let request = json!({"method":"transport","args":{
                "action":"audition","revision":rev,"track":track,"ids":ids,
                "mix":mix,"repeat":repeat
            }});
            let ack = gui.command(&request).unwrap();
            assert_eq!(ack["at"], from);
            assert_eq!(ack["audition"]["to"], to);
            assert_eq!(ack["audition"]["notes"], 2);
            assert_eq!(ack["audition"]["ids"].is_array(), !mix);
            let steady = gui.audition_view(&ack["audition"]["key"]);
            assert!(steady.get("ids").is_none());
            assert_eq!(steady["track"], track);
            assert_eq!(gui.doc.project.loop_start, p.length() - PPQ);

            p.loop_on = repeat;
            p.loop_start = from;
            p.loop_end = to;
            if !mix {
                p.tracks.truncate(1);
                p.tracks[0].mute = false;
                p.tracks[0].notes.retain(|n| ids.contains(&n.id));
            }
            let mut reference = Render::new(
                &p,
                Region {
                    from,
                    to: Some(to),
                    looping: repeat,
                    track: None,
                },
                &mut Cache::default(),
                &|_| unreachable!(),
            )
            .unwrap();
            let mut position = 0;
            let mut maximum = 0f32;
            for _ in 0..900 {
                let mut out = [0f32; 512];
                mixer.fill(&mut out);
                for frame in out.as_chunks::<2>().0 {
                    let expected = reference.frame();
                    let f = 1. - (240usize.saturating_sub(position) as f32 / 240.);
                    for c in 0..2 {
                        maximum = maximum.max(frame[c].abs());
                        worst = worst.max((frame[c] - (expected[c] * f).clamp(-0.99, 0.99)).abs());
                    }
                    position += 1;
                    checked += 1;
                }
            }
            assert!(maximum > 0.02);
            gui.started = Instant::now() - Duration::from_secs(1);
            let poll = gui.poll(rev, &json!({})).unwrap();
            assert_eq!(poll["playing"], repeat);
            if repeat {
                assert!(gui.seek >= from && gui.seek <= to);
                gui.transport(parse(&json!({"revision":rev,"action":"pause"})).unwrap())
                    .unwrap();
            }
            assert_eq!(gui.seek, start);
            assert!(gui.audition.is_none());
            assert_eq!(gui.doc.revision, rev);
            assert_eq!(gui.workspace.read().unwrap().revision, rev);
        }
    }
    println!(
        "Audition vs independent renders across {checked} stereo frames, largest sample delta {worst}"
    );
    assert!(worst < 1e-7);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn invalid_transport_never_replaces_an_active_audition() {
    let dir = std::env::temp_dir().join(crate::workspace::unique());
    let (player, _mixer) = realtime::pair();
    let mut gui = Desktop::new(Workspace::open(dir.clone()).unwrap(), player).unwrap();
    let rev = gui.doc.revision;
    gui.transport(parse(&json!({"revision":rev,"action":"audition","track":1})).unwrap())
        .unwrap();
    let key = gui.audition.as_ref().unwrap().key.clone();
    let first = gui.doc.project.tracks[0].notes[0].id;
    for args in [
        json!({"revision":rev,"action":"audition","track":1,"ids":[]}),
        json!({"revision":rev,"action":"audition","track":1,"ids":[first,first]}),
        json!({"revision":rev,"action":"audition","track":2,"ids":[first]}),
        json!({"revision":rev,"action":"audition","track":1,"at":0}),
        json!({"revision":rev,"action":"audition"}),
        json!({"revision":rev+1,"action":"audition","track":1}),
    ] {
        assert!(gui.transport(parse(&args).unwrap()).is_err());
        assert_eq!(gui.audition.as_ref().unwrap().key, key);
    }
    let invalid: Transport = parse(&json!({"revision":rev,"action":"play","track":1})).unwrap();
    assert!(invalid.validate(&gui.doc.project).is_err());
    let mut doc = gui.workspace.read().unwrap();
    doc.revision += 1;
    gui.changed(doc).unwrap();
    assert!(!gui.playing && gui.audition.is_none());
    drop(gui);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn phrase_comparison_matches_the_edited_mix_and_returns_to_the_cursor() {
    check_phrase_preview("lift");
}

#[test]
fn pitch_approach_preview_matches_the_offered_bend_in_the_mix() {
    check_phrase_preview("approach");
}

fn check_phrase_preview(choice: &str) {
    let dir = std::env::temp_dir().join(crate::workspace::unique());
    let (player, mut mixer) = realtime::pair();
    let mut gui = Desktop::new(Workspace::open(dir.clone()).unwrap(), player).unwrap();
    let rev = gui.doc.revision;
    let mut p = Project::blank();
    p.edo = 24;
    p.bpm = 120.;
    p.loop_on = true;
    p.loop_start = 8 * PPQ;
    p.loop_end = 12 * PPQ;
    let input = |id, step, start, duration| Note {
        id,
        step,
        start,
        duration,
        velocity: 95,
        fine: 0.,
        bend: vec![],
        modulation: Default::default(),
    };
    p.next_track = 3;
    p.next_note = 4;
    p.tracks[0].notes = vec![input(1, 6, 2 * PPQ, PPQ), input(2, 14, 3 * PPQ, PPQ)];
    p.tracks.push(Track::new(2, "Bass".into(), 2));
    p.tracks[1].notes = vec![input(3, -48, PPQ, 3 * PPQ)];
    p.validate().unwrap();
    gui.doc.project = p.clone();
    gui.seek = 394;
    let request = |choice: &str, mix: bool| {
        json!({"method":"fivePlay","args":{
            "revision":rev,"selection":{"track":1,"ids":[1]},"choice":choice,"mix":mix,"tonic":0
        }})
    };
    let result = gui.command(&request(choice, true)).unwrap();
    let pass = &result["audition"];
    assert_eq!(pass["from"], PPQ);
    assert_eq!(pass["to"], 4 * PPQ);
    assert_eq!(pass["notes"], 1);
    let mut changed = p.clone();
    if choice == "approach" {
        let offer = gui
            .command(&json!({"method":"fiveNotes","args":{
                "revision":rev,"selection":{"track":1,"ids":[1]},"tonic":0
            }}))
            .unwrap();
        let bend = &offer["approach"];
        assert_eq!(bend["note"], 1);
        assert_eq!(bend["start_cents"], -50.);
        assert_eq!(bend["arrival_ms"], 100.);
        changed = crate::edit::edited(&p, parse(&bend["edits"]).unwrap()).unwrap();
    } else {
        changed.tracks[0].notes[0].step = 7;
    }
    changed.loop_on = false;
    let mut reference = Render::new(
        &changed,
        Region {
            from: PPQ,
            to: Some(4 * PPQ),
            ..Default::default()
        },
        &mut Cache::default(),
        &|_| unreachable!(),
    )
    .unwrap();
    check_frames(&mut mixer, &mut reference, 280);
    let solo = gui.command(&request("original", false)).unwrap();
    assert_eq!(solo["audition"]["from"], PPQ * 2);
    assert_eq!(solo["audition"]["to"], PPQ * 3);
    let finish = |k: &Value| json!({"method":"finishExcerpt","args":{"key":k}});
    gui.command(&finish(&pass["key"])).unwrap();
    assert!(gui.playing);
    assert!(gui.command(&request("unknown", true)).is_err());
    gui.command(&finish(&solo["audition"]["key"])).unwrap();
    assert!(!gui.playing);
    assert_eq!(gui.seek, 394);
    // Alternate on the audio clock. While A plays, the chosen edit is
    // still B. The stored loop and transport must survive both versions.
    for mix in [false, true] {
        let mut ab = request(choice, mix);
        ab["args"]["alternate"] = true.into();
        ab["args"]["repeat"] = true.into();
        let heard = gui.command(&ab).unwrap();
        let key = &heard["audition"]["key"];
        assert_eq!(heard["audition"]["variant"], false);
        let frames = if mix { 72000 } else { 24000 };
        let mut block = [0f32; 2 * 240];
        for variant in [false, true, false, true] {
            for _ in 0..frames / 240 {
                mixer.fill(&mut block);
            }
            let status = gui.poll(rev, &json!({"audition_key":key})).unwrap();
            assert_eq!(status["audition"]["key"], *key);
            assert_eq!(status["audition"]["variant"], variant);
            assert!(status["audition"].get("ids").is_none());
            assert_eq!(gui.doc.project, p);
        }
        gui.command(&finish(key)).unwrap();
        assert_eq!(gui.seek, 394);
        assert!(!gui.playing);
        mixer.fill(&mut block);
        for (which, repeat) in [("original", true), (choice, false)] {
            ab["args"]["choice"] = which.into();
            ab["args"]["repeat"] = repeat.into();
            let ack = gui.command(&ab).unwrap();
            assert!(ack["audition"].get("variant").is_none());
            gui.command(&finish(&ack["audition"]["key"])).unwrap();
            mixer.fill(&mut block);
        }
    }
    assert_eq!(gui.doc.project, p);
    assert_eq!(gui.doc.revision, rev);
    assert_eq!(gui.workspace.read().unwrap().revision, rev);
    std::fs::remove_dir_all(dir).unwrap();
}

fn check_frames(mixer: &mut realtime::Mixer, reference: &mut Render, blocks: usize) {
    let mut pos = 0;
    let mut maximum = 0f32;
    for _ in 0..blocks {
        let mut out = [0f32; 512];
        mixer.fill(&mut out);
        for frame in out.as_chunks::<2>().0 {
            let expected = reference.frame();
            let gain = 1. - 240_usize.saturating_sub(pos) as f32 / 240.;
            for c in 0..2 {
                maximum = maximum.max(frame[c].abs());
                assert!((frame[c] - (expected[c] * gain).clamp(-0.99, 0.99)).abs() < 1e-7);
            }
            pos += 1;
        }
    }
    assert!(maximum > 0.02);
}

#[test]
fn hear_the_next_note_beyond_the_saved_loop_without_changing_the_score() {
    let dir = std::env::temp_dir().join(crate::workspace::unique());
    let (player, mut mixer) = realtime::pair();
    let mut gui = Desktop::new(Workspace::open(dir.clone()).unwrap(), player).unwrap();
    let rev = gui.doc.revision;
    let p = crate::edit::edited(
        &Project::blank(),
        parse(&json!([
            {"op":"settings","bars":1,"bpm":120.,"edo":24,"reference_hz":432.},
            {"op":"phrase","track":1,"at":2400,"unit":480,"steps":[0,0,0],"gate":0.875},
            {"op":"add_track","name":"Bass","instrument":2},
            {"op":"write","track":2,"notes":[{"start":1560,"duration":2280,"step":-48}]}
        ]))
        .unwrap(),
    )
    .unwrap();
    gui.doc.project = p.clone();
    gui.seek = 881;
    let mut args =
        json!({"revision":rev,"selection":{"track":1,"ids":[3]},"tonic":0,"next_unit":960});
    let reply = gui
        .command(&json!({"method":"fiveNotes","args":args}))
        .unwrap();
    let next = &reply["next"];
    assert_eq!(next["context"], json!([1, 2, 3]));
    assert_eq!(next["at"], 3840);
    let color = next["choices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "color")
        .unwrap();
    assert_eq!(color["step"], 3);
    args["choice"] = "color".into();
    args["mix"] = true.into();
    let pass = gui
        .command(&json!({"method":"fivePlay","args":args}))
        .unwrap()["audition"]
        .clone();
    assert_eq!(pass["from"], 1440);
    assert_eq!(pass["to"], 5220);
    assert_eq!(pass["notes"], 4);
    let mut expected = crate::edit::edited(&p, parse(&color["edits"]).unwrap()).unwrap();
    expected.loop_on = false;
    assert_eq!(expected.bars, 2);
    let mut reference = Render::new(
        &expected,
        Region {
            from: 1440,
            to: Some(5220),
            ..Default::default()
        },
        &mut Cache::default(),
        &|_| unreachable!(),
    )
    .unwrap();
    check_frames(&mut mixer, &mut reference, 365);
    gui.command(&json!({"method":"finishExcerpt","args":{"key":pass["key"]}}))
        .unwrap();
    assert_eq!(gui.seek, 881);
    assert_eq!(gui.doc.project, p);
    assert_eq!(gui.doc.revision, rev);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn hear_original_then_answer_in_the_mix_beyond_the_end_of_the_saved_project() {
    let dir = std::env::temp_dir().join(crate::workspace::unique());
    let (player, mut mixer) = realtime::pair();
    let mut gui = Desktop::new(Workspace::open(dir.clone()).unwrap(), player).unwrap();
    let rev = gui.doc.revision;
    let p = crate::edit::edited(
        &Project::blank(),
        parse(&json!([
            {"op":"settings","bars":1,"bpm":120.,"edo":24},
            {"op":"phrase","track":1,"at":2160,"unit":480,"steps":[0,0,0],"gate":0.875},
            {"op":"add_track","name":"Bass","instrument":2},
            {"op":"write","track":2,"notes":[{"start":2160,"duration":1680,"step":-48}]}
        ]))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(p.length(), 3840);
    gui.doc.project = p.clone();
    gui.seek = 881;
    let request = json!({"method":"fivePlay","args":{
        "revision":rev,"selection":{"track":1,"ids":[1,2,3]},"choice":"neighbor",
        "tonic":0,"after":3600,"mix":true,"repeat":true,"alternate":true
    }});
    let pass = gui.command(&request).unwrap()["audition"].clone();
    assert_eq!(pass["from"], 2160);
    assert_eq!(pass["to"], 5040);
    assert_eq!(pass["notes"], 6);
    assert!(pass.get("variant").is_none());
    let mut expected = p.clone();
    expected.bars = 2;
    expected.loop_start = 2160;
    expected.loop_end = 5040;
    for i in 0..3 {
        let mut n = expected.tracks[0].notes[i].clone();
        n.id = expected.fresh_id().unwrap();
        n.start += 1440;
        n.step = i32::from(i == 1);
        expected.tracks[0].notes.push(n);
    }
    expected.validate().unwrap();
    let mut reference = Render::new(
        &expected,
        Region {
            from: 2160,
            to: Some(5040),
            looping: true,
            track: None,
        },
        &mut Cache::default(),
        &|_| unreachable!(),
    )
    .unwrap();
    // Two full 72,000-frame pairs plus the start of the third.
    check_frames(&mut mixer, &mut reference, 580);
    gui.command(&json!({"method":"finishExcerpt","args":{"key":pass["key"]}}))
        .unwrap();
    assert_eq!(gui.seek, 881);
    assert_eq!(gui.doc.project, p);
    assert_eq!(gui.doc.revision, rev);
    std::fs::remove_dir_all(dir).unwrap();
}
