use super::*;
use crate::{mcp::dispatch_with_cancel, workspace::unique};

fn invoke(w: &Workspace, mode: Mode, name: &str, a: Value) -> Value {
    let frame =
        json!({"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":name,"arguments":a}});
    dispatch_with_cancel(w, frame, mode, &|| false).unwrap()["result"].take()
}

#[test]
fn permissions_cover_raw_calls_and_tool_discovery() {
    let w = Workspace::open_desktop(std::env::temp_dir().join(unique())).unwrap();
    let before = w.read().unwrap();
    let v = json!({"revision":before.revision,"track":1});
    for mode in [Mode::Wave, Mode::WaveReview] {
        let list = mode.tools();
        assert_eq!(list.len(), if mode == Mode::Wave { 12 } else { 10 });
        assert!(serde_json::to_vec(&list).unwrap().len() < 19000);
        for item in &list {
            assert!(offers(item["name"].as_str().unwrap(), mode == Mode::Wave));
            assert_eq!(item["inputSchema"]["type"], "object");
        }
        let draft = invoke(
            &w,
            mode,
            "wave_patch",
            json!({"revision":before.revision,"track":1,"preset":8,"set":{"tune":-22.25}}),
        );
        let id = &draft["structuredContent"]["draft_id"];
        assert!(id.is_string(), "{draft}");
        let mut bad = vec![
            ("edit", json!({"revision":before.revision,"draft_id":id})),
            ("new_score", json!({})),
            ("sound_import", json!({})),
            ("export", json!({})),
            ("preview", json!({"revision":before.revision,"edits":[]})),
            (
                "propose",
                json!({"revision":before.revision,"review_id":"","takes":[{"name":"bad","description":"inline","draft_id":id,"edits":[]}]}),
            ),
        ];
        if mode == Mode::WaveReview {
            bad.push((
                "wave_apply",
                json!({"revision":before.revision,"draft_id":id}),
            ));
            bad.push((
                "wave_save",
                json!({"revision":before.revision,"draft_id":id,"track":1,"name":"Copy"}),
            ));
        }
        for (name, a) in bad {
            let reply = invoke(&w, mode, name, a);
            assert_eq!(reply["isError"], true, "{name} = {reply}");
        }
        for set in [
            json!({"typo":1}),
            json!({"attack":0}),
            json!({"cutoff":24001}),
            json!({"cycle":[1]}),
            json!({"table_a":null}),
            json!({"lfo":6}),
            json!({"a":16}),
            json!({"mix":null}),
            json!({}),
        ] {
            let mut a = v.clone();
            a["set"] = set.clone();
            let reply = invoke(&w, mode, "wave_patch", a);
            assert_eq!(reply["isError"], true, "{set} = {reply}");
        }
        for req in [
            json!({"steps":[]}),
            json!({"steps":[i32::MIN]}),
            json!({"duration":0}),
            json!({"velocity":0}),
            json!({"steps":[1,2,3,4,5,6,7,8,9]}),
        ] {
            let mut a = v.clone();
            a.as_object_mut()
                .unwrap()
                .extend(req.as_object().unwrap().clone());
            assert_eq!(invoke(&w, mode, "wave_audition", a)["isError"], true);
        }
    }
    for mode in [Mode::Review, Mode::Direct] {
        assert_eq!(invoke(&w, mode, "wave_patch", v.clone())["isError"], true);
    }
    assert_eq!(before.project, w.read().unwrap().project);
    std::fs::remove_dir_all(&w.root).unwrap();
}

#[test]
fn partial_edits_keep_imported_frames_and_reject_mixed_drafts() {
    let w = Workspace::open_desktop(std::env::temp_dir().join(unique())).unwrap();
    let mut wav = Vec::new();
    crate::wav::header(&mut wav, 128, 1, 16, 48000).unwrap();
    for i in 0..128 {
        let sample = (22000. * (std::f32::consts::TAU * i as f32 / 64.).sin()) as i16;
        wav.extend(sample.to_le_bytes());
    }
    let table = wave::Table::read(&wav, 64).unwrap();
    let doc = w
        .update(1, "Test", "Wave", false, |p| {
            let mut q = p.clone();
            let voice = q.tracks[0].wave.as_mut().unwrap();
            voice.a = 16;
            voice.table_a = Some(table.clone());
            Ok(q)
        })
        .unwrap();
    let revision = doc.revision;
    let a = invoke(
        &w,
        Mode::Review,
        "instruments",
        json!({"revision":revision,"source":"wave","track":1,"set":{"tune":6.25}}),
    );
    let id = &a["structuredContent"]["draft_id"];
    assert_eq!(a["structuredContent"]["patch"]["frames"]["a"], 2);
    assert!(!a.to_string().contains("table_a"));
    let b = invoke(
        &w,
        Mode::Wave,
        "wave_patch",
        json!({"revision":revision,"track":1,"draft_id":id,"set":{"mix":37}}),
    );
    let branch = &b["structuredContent"]["draft_id"];
    assert_ne!(id, branch);
    let voice = |id: &Value| {
        w.drafts.get(revision, id.as_str().unwrap()).unwrap().tracks[0]
            .wave
            .clone()
            .unwrap()
    };
    assert_eq!(
        voice(id).mix,
        doc.project.tracks[0].wave.as_ref().unwrap().mix
    );
    let mut expected = voice(id);
    expected.mix = 37.;
    assert_eq!(voice(branch), expected);
    assert_eq!(expected.table_a, Some(table));
    assert_eq!(expected.tune, 6.25);
    let params =
        json!({"track":1,"draft_id":branch,"name":"Swell","tags":"soft brass","revision":revision});
    let saved = invoke(&w, Mode::Wave, "wave_save", params.clone());
    let saved_id = &saved["structuredContent"]["saved_id"];
    assert_eq!(saved_id.as_str().unwrap().len(), 32);
    let list = invoke(
        &w,
        Mode::WaveReview,
        "wave_search",
        json!({"query":"BRASS swell","saved":true}),
    );
    assert_eq!(
        list["structuredContent"]["instruments"][0]["saved_id"],
        *saved_id
    );
    assert!(!list.to_string().contains("table_a"));
    let copied = invoke(
        &w,
        Mode::WaveReview,
        "wave_patch",
        json!({"track":2,"revision":revision,"saved_id":saved_id}),
    );
    let copied_id = copied["structuredContent"]["draft_id"].as_str().unwrap();
    let recalled = w.drafts.get(revision, copied_id).unwrap();
    assert_eq!(recalled.tracks[1].wave.as_ref(), Some(&expected));
    assert_eq!(w.read().unwrap().revision, revision);
    for a in [
        json!({"saved_id":saved_id,"preset":1}),
        json!({"saved_id":"../bad"}),
    ] {
        let mut bad = a;
        bad["track"] = json!(1);
        bad["revision"] = json!(revision);
        assert_eq!(invoke(&w, Mode::Wave, "wave_patch", bad)["isError"], true);
    }
    assert_eq!(
        invoke(&w, Mode::WaveReview, "wave_save", params)["isError"],
        true
    );
    let mut mixed = doc.project.clone();
    mixed.title = "Another title".into();
    let mixed_id = w.drafts.remember(revision, mixed).unwrap();
    assert!(apply(&w, json!({"revision":revision,"draft_id":mixed_id})).is_err());
    let request = json!({"revision":revision,"draft_id":branch});
    let after = apply(&w, request.clone()).unwrap();
    assert_eq!(after["revision"], revision + 1);
    assert!(apply(&w, request).is_err());
    let saved = w.read().unwrap();
    assert_eq!(saved.project.tracks[0].wave, Some(expected));
    assert_eq!(saved.project.tracks[0].notes, doc.project.tracks[0].notes);
    assert!(
        invoke(
            &w,
            Mode::Wave,
            "wave_patch",
            json!({"revision":revision,"track":1,"draft_id":id})
        )["isError"]
            == true
    );
    std::fs::remove_dir_all(&w.root).unwrap();
}

#[test]
fn advertised_control_limits_match_patch_validation() {
    let init = json!(Patch::default());
    let params = parameters(json!({})).unwrap();
    for (field, v) in init.as_object().unwrap() {
        let (lo, hi, _) = limits(field);
        assert!(params["fields"][field].is_array());
        for (x, expected) in [(lo, true), (hi, true), (lo - 1., false), (hi + 1., false)] {
            if matches!(field.as_str(), "a" | "b") && x == 16. {
                continue;
            }
            let mut raw = init.clone();
            let value = if v.is_array() {
                json!(vec![x; 16])
            } else if v.is_u64() {
                json!(x as i32)
            } else {
                json!(x)
            };
            raw[field] = value;
            let ok = serde_json::from_value::<Patch>(raw).is_ok_and(|p| p.check().is_ok());
            assert_eq!(ok, expected, "{field} = {x}");
        }
    }
}
