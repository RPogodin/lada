use base64::{Engine, engine::general_purpose::STANDARD};
use edo::{
    analysis, bridge, mcp, wav,
    workspace::{Workspace, unique},
};
use serde_json::{Value, json};

struct Studio(Workspace);
impl Studio {
    fn new() -> Self {
        Self(Workspace::open(std::env::temp_dir().join(unique())).unwrap())
    }
    fn send(&self, v: Value) -> Result<Value, String> {
        tool(&self.0, "sound_transfer", v)
    }
}
impl Drop for Studio {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0.root);
    }
}
fn tool(w: &Workspace, name: &str, a: Value) -> Result<Value, String> {
    let reply = mcp::dispatch(
        w,
        json!({"jsonrpc":"2.0","id":13,"method":"tools/call","params":{"name":name,"arguments":a}}),
    )
    .unwrap();
    let result = &reply["result"];
    if result["isError"] == true {
        return Err(result["content"][0]["text"].as_str().unwrap().into());
    }
    assert_eq!(result["isError"], false);
    Ok(result["structuredContent"].clone())
}
fn source() -> Vec<u8> {
    let mut buf = vec![];
    wav::header(&mut buf, 12000, 1, 16, 48000).unwrap();
    for i in 0..12000 {
        buf.extend(wav::pcm16(
            (std::f32::consts::TAU * 330. * i as f32 / 48000.).sin() * 0.3,
        ));
    }
    buf
}
fn job(w: &Workspace) -> Value {
    bridge::request(
        w,
        bridge::SoundRequest {
            revision: 1,
            track: 1,
            step: 0,
            description: "Стеклянный тембр".into(),
            target: analysis::Target::Tone,
            from: None,
            to: None,
        },
    )
    .unwrap()["id"]
        .clone()
}
#[test]
fn push_is_idempotent_and_finish_publishes_only_whole_valid_wave() {
    let s = Studio::new();
    let data = source();
    for a in [
        json!({"action":"begin","file":"../out","total_bytes":44}),
        json!({"action":"begin","file":"signed.DAT","total_bytes":99}),
        json!({"action":"begin","file":"too big","total_bytes":wav::MAX_BYTES+1}),
        json!({"action":"begin","file":"low","total_bytes":43}),
        json!({"action":"begin","file":"x","total_bytes":44,"other":true}),
        json!({"action":"begin","file":"wrong","total_bytes":44,"request_id":"old"}),
    ] {
        assert!(s.send(a).is_err());
    }
    let request = job(&s.0);
    let begin =
        json!({"action":"begin","file":"кларнет","total_bytes":data.len(),"request_id":request});
    let id = s.send(begin.clone()).unwrap()["id"].clone();
    assert!(s.send(begin.clone()).is_err());
    let push = |offset: usize, bytes: &[u8]| {
        s.send(
            json!({"action":"push","id":id,"offset":offset,"chunk_base64":STANDARD.encode(bytes)}),
        )
    };
    assert!(push(1, &data).is_err());
    assert!(push(usize::MAX, &data).is_err());
    assert!(push(0, &[]).is_err());
    assert!(push(0, &vec![1; 262145]).is_err());
    for _ in 0..3 {
        assert_eq!(push(0, &data[..89]).unwrap()["next_offset"], 89)
    }
    assert!(push(0, b"DIFF").is_err());
    assert!(push(89, &data).is_err());
    let done = json!({"action":"finish","id":id});
    assert!(s.send(done.clone()).is_err());
    assert_eq!(push(89, &data[89..]).unwrap()["complete"], true);
    assert_eq!(bridge::inbox(&s.0).unwrap()["wav_stems"], json!([]));
    let reply = s.send(done.clone()).unwrap();
    assert_eq!(reply["request_id"], request);
    assert!((reply["measured_hz"].as_f64().unwrap() - 330.).abs() < 0.5);
    assert!(s.send(done).is_err());
    assert!(s.send(begin).is_err());
    assert_eq!(s.0.read().unwrap().revision, 1);
    let output = std::fs::read(s.0.root.join("inbox/кларнет.wav")).unwrap();
    assert_eq!(output.len(), 44 + 3 * 12000);
    assert_eq!(output[34], 24);
    let bad = s
        .send(json!({"action":"begin","file":"bad","total_bytes":56}))
        .unwrap()["id"]
        .clone();
    s.send(json!({"action":"push","id":bad,"offset":0,"chunk_base64":STANDARD.encode([32;56])}))
        .unwrap();
    assert!(s.send(json!({"action":"finish","id":bad})).is_err());
    assert!(!s.0.root.join("inbox/bad.wav").exists());
}
#[test]
fn stale_and_aborted_uploads_cannot_reach_the_editor() {
    let s = Studio::new();
    let agent = Workspace::open(s.0.root.clone()).unwrap();
    let data = source();
    for i in 0..4 {
        let token = job(&s.0);
        let id=s.send(json!({"action":"begin","request_id":token,"file":"sample","total_bytes":data.len()})).unwrap()["id"].clone();
        let push =
            json!({"action":"push","id":id,"offset":0,"chunk_base64":STANDARD.encode(&data)});
        assert!(tool(&agent, "sound_transfer", push.clone()).is_err());
        s.send(push).unwrap();
        match i {
            0 => {
                assert_ne!(job(&agent), token);
            }
            1 => bridge::cancel(&agent).unwrap(),
            2 => {
                s.send(json!({"action":"close","id":id})).unwrap();
            }
            _ => {
                tool(
                    &agent,
                    "edit",
                    json!({"revision":1,"edits":[{"op":"settings","bpm":135}]}),
                )
                .unwrap();
            }
        }
        assert!(s.send(json!({"action":"finish","id":id})).is_err());
        assert_eq!(bridge::inbox(&agent).unwrap()["wav_stems"], json!([]));
        assert!(s.send(json!({"action":"status"})).unwrap()["incoming"].is_null());
    }
}
#[test]
fn renderer_pins_a_draft_across_edits_and_retransmits_unaligned_blocks() {
    let s = Studio::new();
    let plan = tool(
        &s.0,
        "edit",
        json!({"revision":1,"dry_run":true,"edits":[{"op":"track","track":1,"instrument":1005}]}),
    )
    .unwrap();
    let render = json!({"action":"render","revision":1,"draft_id":plan["draft_id"],"track":1,"from":240,"to":1440});
    let info = s.send(render.clone()).unwrap();
    assert_eq!(info["draft_id"], plan["draft_id"]);
    assert_eq!(info["next_offset"], 0);
    assert!(s.send(render.clone()).is_err());
    let id = &info["id"];
    let read = |offset: usize, count: usize| {
        s.send(json!({"action":"read","id":id,"offset":offset,"count":count}))
    };
    assert!(read(1, 1).is_err());
    assert!(read(0, 0).is_err());
    assert!(read(0, 262145).is_err());
    let first = read(0, 67).unwrap();
    assert_eq!(read(0, 67).unwrap(), first);
    let mut bytes = STANDARD
        .decode(first["chunk_base64"].as_str().unwrap())
        .unwrap();
    let committed = tool(
        &s.0,
        "edit",
        json!({"revision":1,"draft_id":plan["draft_id"]}),
    )
    .unwrap();
    let reference=tool(&s.0,"export",json!({"revision":committed["revision"],"name":"ref","format":"wav","track":1,"from":240,"to":1440})).unwrap();
    tool(
        &s.0,
        "edit",
        json!({"revision":committed["revision"],"edits":[{"op":"settings","bpm":135}]}),
    )
    .unwrap();
    while bytes.len() < info["total_bytes"].as_u64().unwrap() as usize {
        let part = read(bytes.len(), 41873).unwrap();
        bytes.extend(
            STANDARD
                .decode(part["chunk_base64"].as_str().unwrap())
                .unwrap(),
        );
        assert_eq!(part["next_offset"], bytes.len());
    }
    assert!(bytes == std::fs::read(reference["path"].as_str().unwrap()).unwrap());
    assert_eq!(read(0, 67).unwrap(), first);
    assert!(read(bytes.len(), 1).is_err());
    s.send(json!({"action":"close","id":id})).unwrap();
    assert!(read(0, 1).is_err());
    assert!(s.send(render).is_err());
}
