//! Exercise the real child process. No client SDK is needed for these tests.
use edo::workspace::unique;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn tool(id: &str, name: &str, args: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":args}})
}
fn cancel(id: &str) -> Value {
    json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":id}})
}
#[test]
fn cancel_watches_and_audio_then_continue() {
    let dir = std::env::temp_dir().join(unique());
    let mut child = Command::new(env!("CARGO_BIN_EXE_edo"))
        .args(["mcp", "--workspace"])
        .arg(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut tx = child.stdin.take().unwrap();
    let mut rx = BufReader::new(child.stdout.take().unwrap())
        .lines()
        .map(|s| serde_json::from_str::<Value>(&s.unwrap()).unwrap());

    writeln!(
        tx,
        "{}",
        tool("current", "studio", json!({"include_editor":false}))
    )
    .unwrap();
    let snapshot = rx.next().unwrap();
    let state = &snapshot["result"]["structuredContent"];
    assert_eq!(state["revision"], 1);
    let watch = json!({"since":state["cursor"],"wait_ms":5000,"include_editor":false});
    for i in 0..9 {
        writeln!(tx, "{}", tool(&i.to_string(), "studio", watch.clone())).unwrap();
    }
    let busy = rx.next().unwrap();
    assert_eq!(busy["id"], "8");
    assert_eq!(busy["error"]["code"], -32000);
    for i in 0..8 {
        writeln!(tx, "{}", cancel(&i.to_string())).unwrap();
    }
    let export = tool(
        "long",
        "export",
        json!({"revision":1,"name":"cancelled","format":"wav"}),
    );
    writeln!(tx, "{}\n{}", export, cancel("long")).unwrap();
    // These frames are rejected. The following complete request still works.
    tx.write_all(b"invalid\n").unwrap();
    tx.write_all(&vec![b'a'; 8 * 1024 * 1024 + 64]).unwrap();
    writeln!(tx, "\n{}", tool("final", "score", json!({"limit":0}))).unwrap();
    drop(tx);
    let replies: Vec<_> = rx.collect();
    assert!(child.wait().unwrap().success());
    assert_eq!(replies.len(), 3);
    assert_eq!(replies[0]["error"]["code"], -32700);
    assert_eq!(replies[1]["error"]["code"], -32600);
    assert_eq!(replies[2]["id"], "final");
    assert_eq!(replies[2]["result"]["structuredContent"]["revision"], 1);
    assert_eq!(std::fs::read_dir(dir.join("exports")).unwrap().count(), 0);
    std::fs::remove_dir_all(dir).unwrap();
}
