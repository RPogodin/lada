//! Drive editor RPCs and observe MIDI emitted by the actual audio loop.
use super::*;
use crate::desktop::plugin::{Audio, Control};
use serde_json::{Value, json};

fn setup() -> (Control, Audio) {
    let (mut c, mut a) = Control::create().unwrap();
    let mut p = project(vec![
        note(1, 0, 0, 480),
        note(2, 1, 480, 480),
        note(3, 5, 960, 480),
        note(4, 4, 1440, 480),
    ]);
    p.loop_on = true;
    p.loop_end = 480;
    p.bpm = 60.;
    let mut t = Track::new(2, "Bass".into(), 1);
    t.notes.push(note(5, -24, 0, 1920));
    p.tracks.push(t);
    p.next_track = 3;
    p.next_note = 6;
    p.validate().unwrap();
    c.options.routing = Routing::Tracks;
    c.options.first = 3;
    c.desk.doc.project = p;
    c.publish();
    c.editor.command(Command::Seek(321)).unwrap();
    block(&mut a.engine, 0., 128, false, 120., &[]);
    (c, a)
}

fn ask(c: &mut Control, method: &str, mut args: Value) -> crate::Result<Value> {
    args["revision"] = c.desk.doc.revision.into();
    c.request(&json!({"method":method,"args":args}))
}

#[test]
fn live_brush_retunes_only_its_voice_and_reanchors_once_out_of_range() {
    let (mut c, mut a) = setup();
    let before = c.encode().unwrap();
    let run = |a: &mut Audio| block(&mut a.engine, 0., 128, false, 120., &[]);
    ask(
        &mut c,
        "preview",
        json!({"token":8999,"track":1,"step":0,"velocity":77,"seconds":3}),
    )
    .unwrap();
    assert_eq!(messages(&run(&mut a), 0x90), [(0, 2, 69)]);
    ask(&mut c, "brush", json!({"cents":50.0})).unwrap();
    let events = run(&mut a);
    assert_eq!(events, [(0, 0xe2, 0, 80)]);
    ask(&mut c, "brush", json!({"cents":-375.0})).unwrap();
    assert_eq!(
        run(&mut a),
        [(0, 0x82, 69, 0), (0, 0xe2, 0, 72), (0, 0x92, 65, 77)]
    );
    ask(&mut c, "off", json!({"token":8999})).unwrap();
    assert_eq!(messages(&run(&mut a), 0x80), [(0, 2, 65)]);
    ask(&mut c, "brush", json!({"cents":700})).unwrap();
    assert!(run(&mut a).is_empty());
    assert!(ask(&mut c, "brush", json!({"cents":4801})).is_err());
    assert_eq!(c.encode().unwrap(), before);
}
#[test]
fn five_keys_keep_the_rhythm_on_a_muted_second_track_and_return_to_the_cursor() {
    let (mut c, mut a) = setup();
    c.desk.doc.project.tracks[1].mute = true;
    c.publish();
    block(&mut a.engine, 0., 128, false, 120., &[]);
    let before = c.encode().unwrap();
    let mut trial = json!({"track":2,"tonic":0,"choice":"lift","at":240,
        "keys":[[1,0,125],[3,250,375]],"listen":true});
    let reply = ask(&mut c, "fiveTake", trial.clone()).unwrap();
    assert_eq!(reply["seconds"], 0.375);
    let first = block(&mut a.engine, 0., 18100, false, 120., &[]);
    assert_eq!(messages(&first, 0x90), [(0, 3, 73), (12000, 3, 76)]);
    assert_eq!(messages(&first, 0x80), [(6000, 3, 73), (18000, 3, 76)]);
    assert_eq!(c.editor.position(), 321);
    trial["listen"] = false.into();
    let silent = ask(&mut c, "fiveTake", trial).unwrap();
    assert_eq!(silent["edits"], reply["edits"]);
    assert!(messages(&block(&mut a.engine, 0., 128, false, 120., &[]), 0x90).is_empty());
    assert_eq!(before, c.encode().unwrap());
}

#[test]
fn a_queued_seek_parks_the_next_preview_but_a_later_seek_cancels_it() {
    let (mut c, mut a) = setup();
    let play = json!({"plan":{"track":1,"ids":[1],"steps":1}});
    for at in [120, 240] {
        ask(&mut c, "transport", json!({"action":"seek","at":at})).unwrap();
    }
    ask(&mut c, "shiftPlay", play.clone()).unwrap();
    assert_eq!(ask(&mut c, "poll", json!({})).unwrap()["at"], 240);
    let first = block(&mut a.engine, 0., 128, false, 120., &[]);
    assert_eq!(messages(&first, 0x90), [(0, 2, 70)]);
    assert_eq!(ask(&mut c, "poll", json!({})).unwrap()["at"], 240);
    let end = block(&mut a.engine, 0., 12000, false, 120., &[]);
    assert_eq!(messages(&end, 0x80).len(), 1);
    assert_eq!(a.engine.time, 240.);
    assert_eq!(c.editor.position(), 240);
    ask(&mut c, "shiftPlay", play).unwrap();
    ask(&mut c, "transport", json!({"action":"seek","at":360})).unwrap();
    assert_eq!(c.editor.position(), 360);
    let skip = block(&mut a.engine, 0., 128, false, 120., &[]);
    assert!(messages(&skip, 0x90).is_empty());
    assert!(!a.engine.running());
    assert_eq!(a.engine.time, 360.);
    assert_eq!(c.editor.position(), 360);
}

#[test]
fn shift_solo_mix_clock_and_dialog_close_match_the_active_candidate() {
    let (mut c, mut a) = setup();
    let before = c.encode().unwrap();
    let change = json!({"plan":{"track":1,"ids":[1],"steps":1}});
    let info = ask(&mut c, "shiftPlay", change.clone()).unwrap();
    assert_eq!(info["seconds"], 0.25);
    let first = block(&mut a.engine, 0., 128, false, 120., &[]);
    assert_eq!(messages(&first, 0x90), [(0, 2, 70)]);
    assert!(first.iter().any(|&(_, s, _, v)| s == 0xe2 && v == 48));
    let poll = ask(&mut c, "poll", json!({})).unwrap();
    assert_eq!(poll["at"], 321);
    assert_eq!(poll["playing"], false);
    assert!(poll["audition"].is_null());
    // Switch before rendering another block. An old close message must
    // never cut off a new candidate, even with the same dialog token.
    ask(&mut c, "off", json!({"token":9823})).unwrap();
    let mut mix = change;
    mix["mix"] = true.into();
    mix["original"] = true.into();
    ask(&mut c, "shiftPlay", mix).unwrap();
    ask(&mut c, "off", json!({"token":9822})).unwrap();
    let replay = block(&mut a.engine, 0., 128, false, 120., &[]);
    assert_eq!(messages(&replay, 0x90), [(0, 2, 69), (0, 3, 57)]);
    assert_eq!(messages(&replay, 0x80), [(0, 2, 70)]);
    ask(&mut c, "off", json!({"token":9823})).unwrap();
    let end = block(&mut a.engine, 0., 128, false, 120., &[]);
    assert_eq!(messages(&end, 0x80).len(), 2);
    assert!(!a.engine.running());
    assert_eq!(a.engine.time, 321.);
    assert_eq!(a.engine.plan.p, c.desk.doc.project);
    assert_eq!(before, c.encode().unwrap());
}

#[test]
fn glides_reach_the_synth_and_stop_even_if_the_project_loops() {
    let (mut c, mut a) = setup();
    let r = ask(
        &mut c,
        "glidePlay",
        json!({"plan":{"track":1,"ids":[1,2],"ticks":120,"tie":true}}),
    )
    .unwrap();
    assert_eq!(r["seconds"], 0.5);
    let events = block(&mut a.engine, 0., 24100, false, 120., &[]);
    assert_eq!(messages(&events, 0x90), [(0, 2, 69)]);
    assert_eq!(messages(&events, 0x80), [(24000, 2, 69)]);
    assert!(
        events
            .iter()
            .any(|&(i, s, _, hi)| (9000..12000).contains(&i) && s == 0xe2 && hi > 64 && hi < 80)
    );
    assert!(
        events
            .iter()
            .any(|&(i, s, _, hi)| (11900..12100).contains(&i) && s == 0xe2 && hi == 80)
    );
    assert_eq!(a.engine.time, 321.);
    assert_eq!(a.engine.plan.p, c.desk.doc.project);
}

#[test]
fn score_dialogs_use_host_notes_and_leave_the_document_intact() {
    let (mut c, mut a) = setup();
    let rev = c.desk.doc.revision;
    let before = c.encode().unwrap();
    let changed = c.changed;
    for (method, token, args) in [
        (
            "typePhrase",
            9818,
            json!({"listen":"solo","edits":[{"op":"phrase","track":1,"at":1920,"unit":240,"steps":"0 1 4"}]}),
        ),
        ("hearSection", 9810, json!({"first":1,"bars":1})),
        ("hearEtude", 9805, json!({"edo":24,"compare":true})),
        (
            "hearMotif",
            9813,
            json!({"motif":{"track":1,"ids":[1,2,3,4]},"original":true}),
        ),
        (
            "hearCounterline",
            9811,
            json!({"melody":{"track":1},"mode":"duet"}),
        ),
        (
            "morphPreview",
            9814,
            json!({"plan":{"tracks":[1],"target_edo":12,"points":[{"tick":0,"value":1}]},"play":"after"}),
        ),
        (
            "shapePreview",
            9808,
            json!({"shape":{"track":1,"gate":0.65},"play":"after"}),
        ),
        (
            "voicingPreview",
            9803,
            json!({"track":1,"id":1,"edits":[{"op":"harmonize","track":1,"ids":[1],"ratios":["3/2"],"exact":true,"destination":1}]}),
        ),
        (
            "intervalHear",
            9820,
            json!({"track":1,"at":0,"steps":[1],"reference_step":0}),
        ),
        (
            "hearIntonation",
            9807,
            json!({"query":{"revision":rev,"at":0},"corrected":true}),
        ),
    ] {
        let r = ask(&mut c, method, args).unwrap_or_else(|e| panic!("{method}: {e}"));
        let events = block(&mut a.engine, 0., 4096, false, 120., &[]);
        assert!(!messages(&events, 0x90).is_empty(), "{method} returned {r}");
        if method == "shapePreview" {
            assert_eq!(r["seconds"], 1.);
        }
        if method == "typePhrase" {
            assert_eq!(r["preview_seconds"], 0.375);
        }
        assert!(!a.engine.plan.p.loop_on);
        let mut left = [0.; 128];
        a.mixer.fill(&mut left);
        assert!(
            left.iter().all(|&x| x == 0.),
            "standalone sound leaked from {method}"
        );
        ask(&mut c, "off", json!({"token":token})).unwrap();
        let released = block(&mut a.engine, 0., 128, false, 120., &[]);
        assert!(
            !messages(&released, 0x80).is_empty(),
            "{method} did not release its voices"
        );
        assert_eq!(a.engine.time, 321.);
        assert_eq!(a.engine.plan.p, c.desk.doc.project);
        assert_eq!(before, c.encode().unwrap());
        assert_eq!(changed, c.changed);
    }
}

#[test]
fn dialog_yields_to_host_and_does_not_remove_or_silence_a_daw_track() {
    let (mut c, mut a) = setup();
    let req = json!({"track":1,"ids":[2,3]});
    ask(&mut c, "repeatPlay", req.clone()).unwrap();
    let solo = block(&mut a.engine, 0., 80, false, 120., &[]);
    assert_eq!(messages(&solo, 0x90), [(0, 2, 70)]);
    let host = block(&mut a.engine, 0., 80, true, 120., &[]);
    assert_eq!(messages(&host, 0x80), [(0, 2, 70)]);
    assert_eq!(messages(&host, 0x90), [(0, 2, 69), (0, 3, 57)]);
    assert!(ask(&mut c, "repeatPlay", req).is_err());
    ask(&mut c, "off", json!({"token":9822})).unwrap();
    let more = block(&mut a.engine, 80. / 24000., 200, true, 120., &[]);
    assert!(messages(&more, 0x80).is_empty());
    assert!(a.engine.running());
    assert_eq!(a.engine.plan.p, c.desk.doc.project);
}

#[test]
fn muted_solo_preserves_channel_number_and_rejects_an_unavailable_route() {
    let (mut c, mut a) = setup();
    c.desk.doc.project.tracks[0].solo = true;
    c.desk.doc.project.tracks[1].mute = true;
    c.publish();
    let plan = json!({"plan":{"track":2,"ids":[5],"steps":2}});
    ask(&mut c, "shiftPlay", plan.clone()).unwrap();
    let bass = block(&mut a.engine, 0., 128, false, 120., &[]);
    assert_eq!(messages(&bass, 0x90), [(0, 3, 58)]);
    c.options.first = 16;
    c.publish();
    assert!(ask(&mut c, "shiftPlay", plan).is_err());
    let idle = block(&mut a.engine, 0., 128, false, 120., &[]);
    assert!(messages(&idle, 0x90).is_empty());
    assert_eq!(a.engine.plan.p, c.desk.doc.project);
}
