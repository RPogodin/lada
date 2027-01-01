//! Server mode belongs to the process, never to a client argument. The same
//! decision gates discovery and execution, including background audio workers.
use super::{INSTRUCTIONS, Result, Value, json};
use crate::workspace::{Workspace, unique};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io::{Read, Write},
    path::PathBuf,
};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Direct,
    Review,
    Wave,
    #[serde(rename = "wave-review")]
    WaveReview,
    Rift,
    #[serde(rename = "rift-review")]
    RiftReview,
    Vst,
}
impl Mode {
    pub(super) fn wave(self) -> bool {
        matches!(self, Self::Wave | Self::WaveReview)
    }
    pub(super) fn rift(self) -> bool {
        matches!(self, Self::Rift | Self::RiftReview)
    }
    fn offers(self, name: &str) -> bool {
        if self.rift() {
            return super::rift_tools::offers(name, self == Self::Rift);
        }
        if self.wave() {
            return super::wave_tools::offers(name, self == Self::Wave);
        }
        self == Self::Direct && !name.starts_with("wave_") && !name.starts_with("rift_")
            || matches!(
                name,
                "score"
                    | "studio"
                    | "tuning"
                    | "instruments"
                    | "analyze"
                    | "tempo"
                    | "automation"
                    | "motif"
                    | "counterline"
                    | "intonation"
                    | "collaboration"
                    | "propose"
                    | "edit"
                    | "piano_roll"
                    | "preview"
                    | "levels"
                    | "versions"
                    | "sound_brief"
                    | "sound_inbox"
                    | "sound_receive"
                    | "sound_transfer"
                    | "sound_live"
                    | "sound_transcribe"
                    | "sound_preview"
            )
    }
    pub(super) fn check(self, name: &str, a: &Value) -> Result<()> {
        if self == Self::Vst {
            return if name.starts_with("vst_") {
                Ok(())
            } else {
                Err("Only vst_* tools are available. No score, transport, file or remote apply access.".into())
            };
        }
        if name.starts_with("vst_") {
            return Err("Use mcp --vst for open instrument windows.".into());
        }
        if self.rift() {
            if !self.offers(name) {
                return Err(format!(
                    "Tool {name} is unavailable in this Rift session. Use rift_patch and propose for review."
                ));
            }
            return super::synth_tools::check(name, a);
        }
        if name.starts_with("rift_") {
            return Err("Use mcp --rift or instruments with source=rift.".into());
        }
        if self.wave() {
            if !self.offers(name) {
                return Err(format!(
                    "Tool {name} is unavailable in this Wave session. Use wave_patch to draft a sound and propose for review."
                ));
            }
            return super::synth_tools::check(name, a);
        }
        if name.starts_with("wave_") {
            return Err("Start mcp --wave for dedicated Wave tools or use instruments with source=wave here.".into());
        }
        if !self.offers(name) {
            return Err(format!(
                "Review-only MCP session. {name} is unavailable. Use edit with dry_run=true and propose alternatives for the musician."
            ));
        }
        if self == Self::Review && name == "edit" && a["dry_run"] != true {
            return Err("Review-only MCP session. Set dry_run=true and pass draft_id to propose. Only the musician can apply a take.".into());
        }
        Ok(())
    }
    pub(super) fn instructions(self) -> String {
        let access = match self {
            Self::Vst => return super::vst_tools::INSTRUCTIONS.into(),
            Self::Rift | Self::RiftReview => {
                return super::rift_tools::instructions(self == Self::Rift);
            }
            Self::Wave | Self::WaveReview => {
                return super::wave_tools::instructions(self == Self::Wave);
            }
            Self::Direct => {
                "Use edit with draft_id and revision only for requested direct changes."
            }
            Self::Review => {
                "Review-only session. edit requires dry_run=true. Send alternatives with propose. Only the musician applies a take. The shared WAV inbox remains writable."
            }
        };
        format!("{access} {INSTRUCTIONS}")
    }
    pub fn tools(self) -> Vec<Value> {
        if self == Self::Vst {
            return super::vst_tools::tools();
        }
        if self.rift() {
            return super::rift_tools::tools(self == Self::Rift);
        }
        if self.wave() {
            return super::wave_tools::tools(self == Self::Wave);
        }
        let mut tools = super::tools();
        if self == Self::Review {
            tools.retain(|t| self.offers(t["name"].as_str().unwrap_or_default()));
            let edit = tools.iter_mut().find(|t| t["name"] == "edit").unwrap();
            edit["description"] = json!(
                "Draft only. Requires dry_run=true. Ordered score edits (1..256). Track IDs start at 1. Returns draft_id for audition, branching or propose. Only the human applies a take."
            );
            edit["inputSchema"]["properties"]["dry_run"] = json!({"type":"boolean","const":true,"description":"Required in review mode. Only true is accepted."});
            edit["inputSchema"]["properties"]["draft_id"]["description"] =
                json!("Branch an immutable session draft from this revision.");
            edit["inputSchema"]["required"]
                .as_array_mut()
                .unwrap()
                .push(json!("dry_run"));
            edit["annotations"]["readOnlyHint"] = json!(true);
            edit["annotations"]["destructiveHint"] = json!(false);
        }
        tools
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Client {
    name: String,
    mode: Mode,
}

/// The UI lists initialized local stdio processes, never the contents of
/// their messages. The kernel releases this lock even after a hard crash.
pub(super) struct Connection {
    path: PathBuf,
    _lease: File,
}
fn label(name: &str) -> String {
    let safe: String = name
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(*c, '\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        .take(64)
        .collect();
    if safe.trim().is_empty() {
        "MCP".into()
    } else {
        safe.trim().into()
    }
}
impl Connection {
    pub(super) fn open(w: &Workspace, mode: Mode, req: &Value) -> std::io::Result<Self> {
        let dir = w.root.join("clients");
        fs::create_dir_all(&dir)?;
        let name = label(
            req["params"]["clientInfo"]["name"]
                .as_str()
                .unwrap_or("MCP"),
        );
        let entry = serde_json::to_vec(&Client {
            name: name.clone(),
            mode,
        })?;
        let key = unique();
        let hidden = dir.join(format!(".{key}.tmp"));
        let mut lease = File::create_new(&hidden)?;
        let path = dir.join(format!("{key}.json"));
        let result = lease
            .lock()
            .and_then(|_| lease.write_all(&entry))
            .and_then(|_| fs::rename(&hidden, &path));
        if let Err(e) = result {
            let _ = fs::remove_file(hidden);
            return Err(e);
        }
        w.live.identify(&name);
        Ok(Self {
            path,
            _lease: lease,
        })
    }
}
impl Drop for Connection {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
pub(crate) fn clients(w: &Workspace) -> Value {
    let dir = w.root.join("clients");
    let Ok(items) = fs::read_dir(dir) else {
        return json!([]);
    };
    let mut list = Vec::new();
    for entry in items.flatten().take(256) {
        let path = entry.path();
        if path.extension().is_none_or(|x| x != "json")
            || !path
                .file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            || !entry.file_type().is_ok_and(|t| t.is_file())
        {
            continue;
        }
        let Ok(file) = OpenOptions::new().read(true).write(true).open(&path) else {
            continue;
        };
        let held = match file.try_lock() {
            Err(TryLockError::WouldBlock) => true,
            Ok(()) => false,
            _ => continue,
        };
        let Ok(mut client) = serde_json::from_reader::<_, Client>((&file).take(1024)) else {
            continue;
        };
        if !held {
            // A well-formed lease in the private directory is now abandoned.
            let _ = fs::remove_file(&path);
            continue;
        }
        client.name = label(&client.name);
        list.push(client);
    }
    list.sort_by(|a, b| a.name.cmp(&b.name));
    json!(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::dispatch_with_cancel;

    #[test]
    fn only_a_live_initialized_process_is_listed() {
        let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
        let init = json!({"params":{"clientInfo":{"name":"\nСекция \u{202e}A\r"}}});
        assert_eq!(clients(&w), json!([]));
        let client = Connection::open(&w, Mode::Direct, &init).unwrap();
        assert_eq!(clients(&w), json!([{"name":"Секция A","mode":"direct"}]));
        let other = Connection::open(&w, Mode::Review, &json!({})).unwrap();
        assert_eq!(clients(&w).as_array().unwrap().len(), 2);
        drop(client);
        assert_eq!(clients(&w), json!([{"name":"MCP","mode":"review"}]));
        let copy = w.root.join("clients").join(format!("{}.json", unique()));
        fs::copy(&other.path, &copy).unwrap();
        drop(other);
        // An abandoned descriptor never produces a phantom client.
        assert_eq!(clients(&w), json!([]));
        assert!(!copy.exists());
        fs::remove_dir_all(&w.root).unwrap();
    }
    #[test]
    fn review_gate_matches_discovery_including_native_writes_and_direct_commit() {
        let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
        let mode = Mode::Review;
        let tools = mode.tools();
        assert_eq!(tools.len(), 24);
        let before = w.read().unwrap();
        let invoke = |name: &str, args: &Value| {
            let frame = json!({"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":name,"arguments":args}});
            dispatch_with_cancel(&w, frame, mode, &|| false).unwrap()["result"].clone()
        };
        for t in Mode::Direct.tools() {
            let name = t["name"].as_str().unwrap();
            let offered = tools.iter().any(|e| e["name"] == name);
            assert_eq!(mode.offers(name), offered);
            if !offered {
                let v = invoke(name, &json!({"revision":before.revision}));
                assert_eq!(v["isError"], true);
                assert!(
                    v["content"][0]["text"]
                        .as_str()
                        .unwrap()
                        .contains("Review-only")
                );
            }
        }
        let mut a =
            json!({"revision":before.revision,"edits":[{"op":"settings","title":"Каталог"}]});
        assert_eq!(invoke("edit", &a)["isError"], true);
        for bad in [
            json!(false),
            json!("true"),
            json!([true]),
            json!(1),
            json!(null),
        ] {
            a["dry_run"] = bad;
            assert_eq!(invoke("edit", &a)["isError"], true);
        }
        a["dry_run"] = json!(true);
        let draft = invoke("edit", &a)["structuredContent"]["draft_id"].clone();
        assert!(draft.is_string());
        assert_eq!(
            invoke(
                "edit",
                &json!({"revision":before.revision,"draft_id":draft})
            )["isError"],
            true
        );
        assert_eq!(
            invoke(
                "propose",
                &json!({"revision":before.revision,"review_id":"",
             "takes":[{"name":"Эскиз","description":"Другое название","draft_id":draft}]})
            )["isError"],
            false
        );
        assert_eq!(w.read().unwrap().project, before.project);
        assert_eq!(w.read().unwrap().revision, before.revision);
        fs::remove_dir_all(&w.root).unwrap();
    }
}
