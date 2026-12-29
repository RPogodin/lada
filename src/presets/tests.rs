use super::*;
use crate::{mcp, workspace::unique};
struct Session(Workspace);
impl Session {
    fn new() -> Self {
        Self(Workspace::open(std::env::temp_dir().join(unique())).unwrap())
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0.root);
    }
}
fn voice() -> Track {
    let mut t = Track::new(1, "Партия".into(), 601);
    t.tone = Tone {
        brightness: -51,
        partial_tuning: 87,
        attack: 169,
        ..Default::default()
    };
    t.mute = true;
    t.solo = true;
    t.pan = -0.7;
    t
}
fn tool(w: &Workspace, name: &str, a: Value) -> Value {
    let response = mcp::dispatch(
        w,
        json!({"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":name,"arguments":a}}),
    )
    .unwrap();
    response["result"].clone()
}
#[test]
fn copy_only_voice_and_keep_score_mix_and_history() {
    let session = Session::new();
    let w = &session.0;
    let before = w.read().unwrap();
    let patch = voice();
    let key = store(
        w,
        before.revision,
        Preset::from_track(&patch),
        "Лесные трубы",
        "ночь тёплый organ",
        None,
    )
    .unwrap();
    assert_eq!(before.revision, w.read().unwrap().revision);
    let list = tool(
        w,
        "instruments",
        json!({"source":"saved","query":"ОРГАН ночь"}),
    );
    assert_eq!(list["structuredContent"]["total"], 1, "{list}");
    assert_eq!(list["structuredContent"]["instruments"][0]["preset"], key);
    let english = tool(
        w,
        "instruments",
        json!({"source":"saved","query":"Organ ночь"}),
    );
    assert_eq!(
        english["structuredContent"]["instruments"][0]["preset"],
        key
    );
    let selected = tool(
        w,
        "instruments",
        json!({"preset":key,"track":1,"revision":before.revision}),
    );
    assert_eq!(selected["isError"], false, "{selected}");
    let id = &selected["structuredContent"]["draft_id"];
    assert_eq!(selected["structuredContent"]["committed"], false);
    assert_eq!(w.read().unwrap().project, before.project);
    hide(w, &key, true).unwrap();
    assert_eq!(list_count(w, false), 0);
    assert_eq!(list_count(w, true), 1);
    assert!(load(w, &key).is_err());
    let applied = tool(w, "edit", json!({"revision":before.revision,"draft_id":id}));
    assert_eq!(applied["isError"], false, "{applied}");
    let after = w.read().unwrap();
    let mut expected = before.project.clone();
    expected.tracks[0].instrument = 601;
    expected.tracks[0].tone = patch.tone;
    expected.tracks[0].patch_name = Some("Лесные трубы".into());
    assert_eq!(after.project, expected);
    assert_eq!(
        w.undo(after.revision, "test", false).unwrap().project,
        before.project
    );
    hide(w, &key, false).unwrap();
    assert_eq!(load(w, &key).unwrap().tone, patch.tone);
}
fn list_count(w: &Workspace, hidden: bool) -> u64 {
    list(w, hidden, "", 0, 10).unwrap()["total"]
        .as_u64()
        .unwrap()
}

#[test]
fn portable_multisample_saves_no_notes_or_unrelated_pcm() {
    let a = Session::new();
    let b = Session::new();
    let mut donor = a.0.read().unwrap().project;
    for i in 0..4 {
        let sample = Sample {
            key: unique(),
            name: format!("Регистр {i}"),
            root_hz: 110. * 2f64.powi(i),
            looped: i == 1,
            frames: 1024,
        };
        fs::write(a.0.sample_path(&sample).unwrap(), vec![1 + i as u8; 2048]).unwrap();
        donor.tracks[usize::from(i > 2)]
            .insert_wav(sample, true)
            .unwrap();
    }
    let path = a.0.root.join("export.lada");
    workspace::atomic_output(&path, false, |f| a.0.bundle(&donor, f)).unwrap();
    let src = b.0.inspect(&path).unwrap();
    let p = Preset::from_track(&src.project.tracks[0]);
    assert!(store(&b.0, 99, p.clone(), "Виола", "", Some(&src)).is_err());
    assert!(b.0.files("samples", "pcm").unwrap().is_empty());
    let id = store(&b.0, 1, p, "Виола", "пиццикато", Some(&src)).unwrap();
    assert_eq!(b.0.files("samples", "pcm").unwrap().len(), 3);
    let copy = load(&b.0, &id).unwrap().project().unwrap();
    assert_eq!(copy.tracks.len(), 1);
    assert!(copy.tracks[0].notes.is_empty());
    assert_eq!(copy.tracks[0].recordings().count(), 3);
    let mut buf = Vec::new();
    b.0.bundle(&copy, &mut buf).unwrap();
    let file: Value = serde_json::from_slice(&buf).unwrap();
    assert_eq!(file["pcm16_48k"].as_object().unwrap().len(), 3);
    assert_eq!(file["project"]["tracks"][0]["name"], "Виола");
    let draft = tool(
        &b.0,
        "instruments",
        json!({"preset":id,"track":2,"revision":1}),
    );
    let preview = tool(
        &b.0,
        "preview",
        json!({"revision":1,"track":2,"draft_id":draft["structuredContent"]["draft_id"],"to":3840}),
    );
    assert_eq!(preview["content"][1]["type"], "audio");
    assert_eq!(b.0.read().unwrap().revision, 1);
}
#[test]
fn invalid_access_and_stale_voice_are_refused() {
    let workspace = Session::new();
    let w = &workspace.0;
    let item = Preset::from_track(&voice());
    let id = store(w, 1, item.clone(), "Кларнет", "кларнет", None).unwrap();
    let stale = store(w, 999, item.clone(), "Два", "", None);
    assert!(stale.is_err());
    assert!(store(w, 1, item, "  ", "", None).is_err());
    for a in [
        json!({"preset":"../active"}),
        json!({"preset":id,"track":1}),
        json!({"preset":id,"track":1,"revision":999}),
        json!({"source":"saved","id":1}),
        json!({"source":"saved","track":1}),
        json!({"preset":id,"track":48,"revision":1}),
    ] {
        assert_eq!(tool(w, "instruments", a)["isError"], true);
    }
    fs::write(w.root.join(DIR).join(format!("{}.json", unique())), b"bad").unwrap();
    let r = list(w, false, "", 0, 8).unwrap();
    assert_eq!(
        (r["total"].as_u64(), r["unreadable"].as_u64()),
        (Some(1), Some(1))
    );
    assert_eq!(w.read().unwrap().revision, 1);
}
#[test]
fn many_voices_are_independent_and_page_in_creation_order() {
    let tmp = Session::new();
    let w = &tmp.0;
    for i in 1..=25 {
        let mut t = voice();
        t.instrument = 1000 + i % 25;
        store(
            w,
            1,
            Preset::from_track(&t),
            &format!("№ {i}"),
            "Tëst",
            None,
        )
        .unwrap();
    }
    let a = list(w, false, "tëst", 0, 10).unwrap();
    let b = list(w, false, "tëst", 10, 10).unwrap();
    let c = list(w, false, "tëst", 20, 10).unwrap();
    assert_eq!(a["instruments"][0]["name"], "№ 25");
    assert_eq!(b["instruments"][0]["name"], "№ 15");
    assert_eq!(c["instruments"].as_array().unwrap().len(), 5);
    assert_eq!(c["instruments"][4]["name"], "№ 1");
}
