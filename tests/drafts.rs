use edo::{
    mcp, takes,
    workspace::{Workspace, unique},
};
use serde_json::{Value, json};

fn tool(w: &Workspace, name: &str, a: Value) -> Result<Value, String> {
    let v = mcp::dispatch(
        w,
        json!({"jsonrpc":"2.0","id":11,"method":"tools/call",
        "params":{"name":name,"arguments":a}}),
    )
    .unwrap();
    let r = &v["result"];
    assert!(r["isError"].is_boolean(), "{v}");
    if r["isError"] == true {
        return Err(r["content"][0]["text"].as_str().unwrap().into());
    }
    Ok(r["structuredContent"].clone())
}
#[test]
fn agent_can_find_a_wave_patch_and_audition_all_scopes_without_writing() {
    let dir = std::env::temp_dir().join(unique());
    let w = Workspace::open_desktop(dir.clone()).unwrap();
    let list = tool(
        &w,
        "instruments",
        json!({"source":"wave","query":"carbon","limit":2}),
    )
    .unwrap();
    assert_eq!(list["total"], 4);
    let id = list["instruments"][0]["id"].clone();
    let voice = tool(&w, "instruments", json!({"source":"wave","id":id})).unwrap();
    assert_eq!(voice["shapes"][15], "Draw");
    let mut patch = voice["instruments"][0]["patch"].clone();
    patch["tune"] = json!(1199.8);
    let start = w.read().unwrap();
    let n = &start.project.tracks[0].notes[0];
    let edits = json!([
        {"op":"wave","track":1,"patch":patch,"name":"Carbon micro"},
        {"op":"effects","track":1,"ids":[n.id],"settings":{"mid":-3.5,"q":1.1}},
        {"op":"effects","track":1,"settings":{"width":89}},
        {"op":"effects","settings":{"cut":32}},
        {"op":"depth","track":1,"ids":[n.id],"axis":"pan","points":[[n.start,4],[n.end(),110]]},
        {"op":"depth","track":1,"ids":[n.id],"axis":"level","points":[[n.start,170],[n.end(),126]]}
    ]);
    let r = tool(
        &w,
        "edit",
        json!({"revision":1,"dry_run":true,"edits":edits}),
    )
    .unwrap();
    let id = &r["draft_id"];
    let draft = tool(&w, "score", json!({"revision":1,"draft_id":id})).unwrap();
    assert_eq!(draft["tracks"][0]["sound"], "Carbon micro");
    assert_eq!(draft["fx"]["cut"], 32.);
    let pic = tool(
        &w,
        "piano_roll",
        json!({"axis":"level","track":1,"from":0,"to":3840,"revision":1,"draft_id":id}),
    )
    .unwrap();
    assert_eq!(pic["depth"]["range"][1], 201.6125);
    tool(
        &w,
        "preview",
        json!({"track":1,"from":0,"to":960,"revision":1,"draft_id":id}),
    )
    .unwrap();
    assert_eq!(w.read().unwrap().project, start.project);
    drop(w);
    std::fs::remove_dir_all(dir).unwrap();
}

fn make(w: &Workspace, title: &str) -> String {
    let r = tool(
        w,
        "edit",
        json!({"revision":1,"dry_run":true,
        "edits":[{"op":"settings","title":title}]}),
    )
    .unwrap();
    assert_eq!(r["title"], title);
    assert_eq!(r["committed"], false);
    r["draft_id"].as_str().unwrap().into()
}
#[test]
fn branch_review_and_accept_survives_agent_exit() {
    let dir = std::env::temp_dir().join(unique());
    let gui = Workspace::open(dir.clone()).unwrap();
    let live = gui.read().unwrap();
    let review = {
        let agent = Workspace::open(dir.clone()).unwrap();
        let a = make(&agent, "Линия А");
        let b = tool(
            &agent,
            "edit",
            json!({"revision":1,"dry_run":true,"draft_id":a,"edits":[
                {"op":"settings","title":"Линия Б","edo":31},
                {"op":"track","track":1,"instrument":1005}
            ]}),
        )
        .unwrap()["draft_id"]
            .clone();
        assert_ne!(a, b);
        let first = tool(
            &agent,
            "score",
            json!({"revision":1,"draft_id":a,"limit":0}),
        )
        .unwrap();
        let second = tool(
            &agent,
            "score",
            json!({"revision":1,"draft_id":b,"limit":0}),
        )
        .unwrap();
        assert_eq!(first["title"], "Линия А");
        assert_eq!(first["edo"], 19);
        assert_eq!(second["title"], "Линия Б");
        assert_eq!(second["edo"], 31);
        assert_eq!(second["tracks"][0]["instrument"], 1005);
        assert!(tool(&gui, "score", json!({"draft_id":a})).is_err());
        assert_eq!(gui.read().unwrap().project, live.project);
        assert!(
            tool(
                &agent,
                "preview",
                json!({"revision":1,"draft_id":a,"review_id":"x","take_index":1})
            )
            .is_err()
        );
        let res=tool(&agent,"propose",json!({"revision":1,"review_id":"",
            "takes":[
                {"name":"А","description":"Девятнадцать","draft_id":a},
                {"name":"Б","description":"Тридцать одна","draft_id":b,"edits":[{"op":"track","track":2,"gain":0.55}]}
            ]})).unwrap();
        assert_eq!(res["takes"][1]["edo"], 31);
        assert_eq!(gui.read().unwrap().project, live.project);
        res["id"].as_str().unwrap().to_string()
    };
    let (b, _, _) = takes::take(&gui, &review, Some(1)).unwrap();
    assert_eq!(b.track(2).unwrap().gain, 0.55);
    takes::decide(
        &gui,
        takes::Decision {
            revision: 1,
            id: review,
            accepted: Some(1),
            feedback: "Б".into(),
        },
    )
    .unwrap();
    assert_eq!(gui.read().unwrap().project, b);
    assert_eq!(gui.undo(2, "Вы", false).unwrap().project, live.project);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn bounded_and_stale_drafts_never_substitute_the_current_score() {
    let dir = std::env::temp_dir().join(unique());
    let w = Workspace::open(dir.clone()).unwrap();
    let base = w.read().unwrap().project;
    let ids = (0..9)
        .map(|i| make(&w, &format!("Тема {i}")))
        .collect::<Vec<_>>();
    for op in ["score", "analyze", "preview", "edit", "piano_roll"] {
        assert!(tool(&w, op, json!({"revision":1,"draft_id":ids[0]})).is_err());
    }
    assert!(
        tool(
            &w,
            "edit",
            json!({"revision":1,"draft_id":ids[1],
        "edits":[{"op":"track","track":1,"instrument":0}]})
        )
        .is_err()
    );
    assert_eq!(w.read().unwrap().project, base);
    let r = tool(&w, "edit", json!({"revision":1,"draft_id":ids[1]})).unwrap();
    assert_eq!(r["title"], "Тема 1");
    assert_eq!(r["revision"], 2);
    for rev in [1, 2] {
        assert!(tool(&w, "edit", json!({"revision":rev,"draft_id":ids[2]})).is_err());
    }
    assert!(tool(&w, "score", json!({"draft_id":ids[3]})).is_err());
    assert_eq!(w.read().unwrap().revision, 2);
    assert_eq!(w.undo(2, "Вы", false).unwrap().project, base);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn keyboard_pattern_uses_the_draft_grid_and_never_switches_the_score_scale() {
    let dir = std::env::temp_dir().join(unique());
    let w = Workspace::open(dir.clone()).unwrap();
    let before = w.read().unwrap();
    let draft = tool(
        &w,
        "edit",
        json!({
            "revision":1,"dry_run":true,"edits":[
                {"op":"settings","edo":24,"tonic":18,"scale":[0,8,14]}]
        }),
    )
    .unwrap();
    let request = json!({"revision":1,"draft_id":draft["draft_id"],
        "pattern":{"track":1,"at":4800,"unit":240,"keys":"z X:2 . | B,N@80"}});
    let answer = tool(&w, "tuning", request.clone()).unwrap();
    let five = &answer["five_notes"];
    assert_eq!(five["revision"], 1);
    assert_eq!(five["tonic"], 18);
    assert_eq!(five["choices"][1]["keys"], json!([-6, 1, 4, 8, 14, 18]));
    for (i, steps) in [
        "-6 0:2 . 14,18@80",
        "-6 1:2 . 14,18@80",
        "-6 -1:2 . 13,18@80",
    ]
    .iter()
    .enumerate()
    {
        let edits = &five["choices"][i]["edits"];
        assert_eq!(
            edits,
            &json!([{"op":"phrase","at":4800,"unit":240,"track":1,"velocity":104,"steps":steps}])
        );
        let child = tool(
            &w,
            "edit",
            json!({"revision":1,"dry_run":true,
            "draft_id":draft["draft_id"],"edits":edits}),
        )
        .unwrap();
        let report = tool(
            &w,
            "score",
            json!({"revision":1,"draft_id":child["draft_id"],"limit":0}),
        )
        .unwrap();
        assert_eq!(report["scale"], json!([0, 8, 14]));
    }
    for key in [
        "H",
        "Zx",
        "Z,Z",
        "Z:0",
        ".",
        "N@200",
        "Х",
        "×",
        "Z,V:65535",
        "1",
        &"X ".repeat(600),
    ] {
        let mut bad = request.clone();
        bad["pattern"]["keys"] = json!(key);
        assert!(tool(&w, "tuning", bad).is_err(), "{key}");
    }
    for (name, value) in [
        ("edo", json!(31)),
        ("revision", json!(2)),
        ("revision", Value::Null),
        ("reference_hz", json!(421)),
    ] {
        let mut bad = request.clone();
        bad[name] = value;
        assert!(tool(&w, "tuning", bad).is_err(), "{name}");
    }
    let after = w.read().unwrap();
    assert_eq!(after.revision, before.revision);
    assert_eq!(after.project, before.project);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn compact_tools_still_validate_every_edit_and_have_no_broken_references() {
    fn check(root: &Value, v: &Value) {
        if let Some(key) = v["$ref"].as_str() {
            assert!(
                root.pointer(key.strip_prefix('#').unwrap()).is_some(),
                "{key}"
            )
        }
        match v {
            Value::Object(m) => {
                for child in m.values() {
                    check(root, child)
                }
            }
            Value::Array(a) => {
                for child in a {
                    check(root, child)
                }
            }
            _ => {}
        }
    }
    let tools = mcp::tools();
    for tool in &tools {
        check(&tool["inputSchema"], &tool["inputSchema"])
    }
    let bytes = serde_json::to_vec(&tools).unwrap().len();
    println!("MCP tools/list schema bytes {bytes}");
    assert!(bytes < 60000);
    let dir = std::env::temp_dir().join(unique());
    let w = Workspace::open(dir.clone()).unwrap();
    let edits = json!([{"op":"settings","title":"Интервал","unknown":1}]);
    for op in ["preview", "piano_roll", "edit"] {
        assert!(tool(&w, op, json!({"revision":1,"edits":edits})).is_err());
    }
    assert!(
        tool(
            &w,
            "propose",
            json!({"revision":1,"review_id":"",
        "takes":[{"name":"А","description":"пример","edits":edits}]})
        )
        .is_err()
    );
    assert_eq!(w.read().unwrap().revision, 1);
    std::fs::remove_dir_all(dir).unwrap();
}

fn selection(w: &Workspace, ids: &[u32]) -> String {
    let count = ids.len();
    let gui = w.clone();
    let values = ids.to_owned();
    let r = std::thread::spawn(move || {
        let start = std::time::Instant::now();
        loop {
            if gui.root.join("inspect.json").is_file() {
                edo::bridge::respond(&gui,|| json!({"revision":1,"view":{"track":1,"selected_count":count,"selected":values}})).unwrap();
                break;
            }
            assert!(start.elapsed().as_secs() < 3);
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
    });
    let view = tool(w, "studio", json!({})).unwrap()["editor"]["view"].clone();
    r.join().unwrap();
    assert_eq!(view["selected_count"], count);
    assert_eq!(view["selected"].as_array().unwrap().len(), count.min(256));
    view["selection_id"].as_str().unwrap().into()
}
#[test]
fn studio_handles_bind_to_the_exact_notes_session_and_revision() {
    let dir = std::env::temp_dir().join(unique());
    let agent = Workspace::open(dir.clone()).unwrap();
    let stranger = Workspace::open(dir.clone()).unwrap();
    let p = agent.read().unwrap().project;
    let originals = &p.tracks[0].notes[..16];
    let ids: Vec<_> = originals.iter().map(|n| n.id).collect();
    let first = selection(&agent, &ids);
    assert_eq!(first, selection(&agent, &ids));
    let second = selection(&agent, &ids[..5]);
    assert_ne!(first, second);
    let variations = json!({"revision":1,"selection":{"track":1,"ids":first}});
    let sets = tool(&agent, "tuning", variations.clone()).unwrap();
    assert_eq!(sets["five_notes"]["revision"], 1);
    assert!(sets["five_notes"]["variations"].is_array());
    assert!(tool(&stranger, "tuning", variations).is_err());
    assert!(
        tool(
            &agent,
            "tuning",
            json!({"selection":{"track":1,"ids":first}})
        )
        .is_err()
    );
    assert!(
        tool(
            &agent,
            "tuning",
            json!({"revision":2,"selection":{"track":1,"ids":first}})
        )
        .is_err()
    );
    let query = json!({"revision":1,"ids":first,"limit":0});
    assert_eq!(
        tool(&agent, "score", query.clone()).unwrap()["matching_notes"],
        ids.len()
    );
    assert_eq!(
        tool(&agent, "analyze", query.clone()).unwrap()["notes"],
        ids.len()
    );
    assert!(tool(&stranger, "score", query.clone()).is_err());
    assert!(tool(&agent, "score", json!({"ids":first})).is_err());
    let edit = json!({"op":"resize","track":1,"ids":first,"right":25});
    let draft = tool(
        &agent,
        "edit",
        json!({"revision":1,"dry_run":true,"edits":[edit]}),
    )
    .unwrap();
    let changed = tool(
        &agent,
        "score",
        json!({"revision":1,"draft_id":draft["draft_id"],"ids":first}),
    )
    .unwrap();
    for row in changed["notes"].as_array().unwrap() {
        let n = &row["note"];
        let original = originals.iter().find(|x| n["id"] == x.id).unwrap();
        assert_eq!(n["duration"], original.duration + 25);
    }
    let report = tool(&agent, "piano_roll", json!({"revision":1,"edits":[edit]})).unwrap();
    assert_eq!(report["changes_in_project"]["modified"], ids.len());
    let proposal = tool(
        &agent,
        "propose",
        json!({"revision":1,"review_id":"","takes":[{"name":"Идея","description":"Длиннее на 25 тиков","edits":[edit]}]}),
    );
    assert!(proposal.is_ok(), "{proposal:?}");
    assert_eq!(agent.read().unwrap().revision, 1);
    tool(
        &agent,
        "edit",
        json!({"revision":1,"draft_id":draft["draft_id"]}),
    )
    .unwrap();
    assert!(tool(&agent, "score", query).is_err());
    assert!(tool(&agent, "score", json!({"revision":2,"ids":first})).is_err());
    assert!(tool(&agent, "edit", json!({"revision":2,"edits":[edit]})).is_err());
    assert_eq!(agent.read().unwrap().revision, 2);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn evict_old_selections_and_limit_aggregate_expansion() {
    let dir = std::env::temp_dir().join(unique());
    let w = Workspace::open(dir.clone()).unwrap();
    let ids: Vec<_> = w.read().unwrap().project.tracks[0]
        .notes
        .iter()
        .map(|n| n.id)
        .collect();
    let first = selection(&w, &ids[..1]);
    for n in 2..=9 {
        let _ = selection(&w, &ids[..n]);
    }
    assert!(tool(&w, "score", json!({"revision":1,"ids":first})).is_err());
    let many: Vec<_> = (1..=50_000).collect();
    let token = selection(&w, &many);
    let commands = vec![json!({"op":"delete","track":1,"ids":token}); 9];
    let blocked = tool(&w, "edit", json!({"revision":1,"edits":commands})).unwrap_err();
    assert!(blocked.contains("Too many expanded IDs"), "{blocked}");
    assert_eq!(w.read().unwrap().revision, 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn human_request_reloads_all_ids_after_an_agent_reconnects() {
    let dir = std::env::temp_dir().join(unique());
    let gui = Workspace::open(dir.clone()).unwrap();
    let setup = tool(
        &gui,
        "new_score",
        json!({"revision":1,"title":"Заказ","edo":19,"bars":16}),
    )
    .unwrap();
    let notes: Vec<_> = (0..480)
        .map(|i| json!({"start":i*120,"duration":90,"step":i%12}))
        .collect();
    let revision = tool(
        &gui,
        "edit",
        json!({"revision":setup["revision"],"edits":[{"op":"write","track":1,"notes":notes}]}),
    )
    .unwrap()["revision"]
        .as_u64()
        .unwrap();
    let request = edo::takes::request(
        &gui,
        edo::takes::Request {
            revision,
            track: 1,
            selected: (1..=450).collect(),
            from: 0,
            to: 54000,
            request: "Увеличь длину на 15 тиков".into(),
        },
    )
    .unwrap();
    let agent = Workspace::open(dir.clone()).unwrap();
    let read = tool(&agent, "collaboration", json!({})).unwrap();
    let ids = &read["review"]["selection_id"];
    assert_eq!(read["review"]["selected_count"], 450);
    assert_eq!(read["review"]["selected"].as_array().unwrap().len(), 256);
    let response=tool(&agent,"propose",json!({"revision":revision,"review_id":request.id,
       "takes":[{"name":"Дольше","description":"Длина 105 тиков","edits":[{"op":"resize","track":1,"ids":ids,"right":15}]}]})).unwrap();
    assert_eq!(response["selected_count"], 450);
    assert_eq!(response["selection_id"], *ids);
    assert_eq!(response["selected"].as_array().unwrap().len(), 256);
    let other = Workspace::open(dir.clone()).unwrap();
    let ready = tool(&other, "collaboration", json!({})).unwrap();
    let newer = &ready["review"]["selection_id"];
    assert_ne!(ids, newer);
    let count = tool(
        &other,
        "score",
        json!({"revision":revision,"ids":newer,"limit":0}),
    )
    .unwrap();
    assert_eq!(count["matching_notes"], 450);
    let candidate = edo::takes::take(&gui, response["id"].as_str().unwrap(), Some(0))
        .unwrap()
        .0;
    assert_eq!(
        candidate.tracks[0]
            .notes
            .iter()
            .filter(|n| n.duration == 105)
            .count(),
        450
    );
    assert_eq!(gui.read().unwrap().project.tracks[0].notes[0].duration, 90);
    std::fs::remove_dir_all(dir).unwrap();
}
