//! Small, revision-scoped snapshots of the editor's complete selection.
//! The client sees a short sample and an opaque handle. Resolve handles
//! before the normal strict input deserialization and ID validation.
use crate::{Result, music::MAX_NOTES, workspace::unique};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};
const CAPACITY: usize = 8;
const VISIBLE: usize = 256;

struct Entry {
    key: String,
    rev: u64,
    track: u32,
    ids: Vec<u32>,
}
#[derive(Clone, Default)]
pub(crate) struct Selections(Arc<Mutex<VecDeque<Entry>>>);
impl Selections {
    pub fn for_review(&self, review: &mut Value, current: u64) -> Result<()> {
        let Some(rev) = review["revision"].as_u64() else {
            return Ok(());
        };
        let Some(selected) = review["selected"].as_array_mut() else {
            return Ok(());
        };
        let count = selected.len();
        if rev != current {
            selected.truncate(VISIBLE);
        }
        review["selected_count"] = json!(count);
        if rev == current
            && let Some(view) = review.as_object_mut()
        {
            self.save(view, rev)?;
        }
        Ok(())
    }
    pub fn capture(&self, editor: &mut Value) -> Result<()> {
        let Some(rev) = editor["revision"].as_u64() else {
            return Ok(());
        };
        let Some(view) = editor.get_mut("view").and_then(Value::as_object_mut) else {
            return Ok(());
        };
        self.save(view, rev)
    }
    fn save(&self, view: &mut serde_json::Map<String, Value>, rev: u64) -> Result<()> {
        view.remove("selection_id");
        let Some(track) = view
            .get("track")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
        else {
            return Ok(());
        };
        let count = view.get("selected_count").and_then(Value::as_u64);
        let Some(raw) = view.get_mut("selected").and_then(Value::as_array_mut) else {
            return Ok(());
        };
        if raw.is_empty() || count != Some(raw.len() as u64) || raw.len() > MAX_NOTES {
            raw.truncate(VISIBLE);
            return Ok(());
        }
        let ids = raw
            .iter()
            .map(|n| n.as_u64().and_then(|v| u32::try_from(v).ok()))
            .collect::<Option<Vec<_>>>();
        raw.truncate(VISIBLE);
        let Some(ids) = ids else { return Ok(()) };
        let mut entries = self.0.lock().map_err(|_| "Selection cache unavailable")?;
        entries.retain(|e| e.rev == rev);
        let item = if let Some(index) = entries
            .iter()
            .position(|e| e.track == track && e.ids == ids)
        {
            entries.remove(index).unwrap()
        } else {
            Entry {
                key: format!("sel_{}", unique()),
                rev,
                track,
                ids,
            }
        };
        view.insert("selection_id".into(), json!(&item.key));
        while entries.len() >= CAPACITY {
            entries.pop_front();
        }
        entries.push_back(item);
        Ok(())
    }
    pub fn expand(&self, args: &mut Value) -> Result<()> {
        let revision = args["revision"].as_u64();
        let mut remaining = MAX_NOTES * CAPACITY;
        self.resolve(args, revision, &mut remaining)
    }
    fn resolve(&self, v: &mut Value, revision: Option<u64>, remaining: &mut usize) -> Result<()> {
        match v {
            Value::Object(object) => {
                for (field, item) in object {
                    if field == "ids"
                        && let Some(key) = item.as_str()
                    {
                        let revision =
                            revision.ok_or("Pass revision with a studio selection_id")?;
                        let entries = self.0.lock().map_err(|_| "Selection cache unavailable")?;
                        let found=entries.iter().find(|e| e.key==key && e.rev==revision)
                            .ok_or("Unknown or expired selection_id. Read studio in the same MCP session and check revision.")?;
                        *remaining = remaining.checked_sub(found.ids.len()).ok_or(
                            "Too many expanded IDs. Use fewer selection references in one call.",
                        )?;
                        *item = json!(found.ids);
                    } else if matches!(
                        field.as_str(),
                        "edits" | "takes" | "motif" | "melody" | "selection"
                    ) {
                        self.resolve(item, revision, remaining)?;
                    }
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.resolve(item, revision, remaining)?
                }
            }
            _ => {}
        }
        Ok(())
    }
}
/// Extend only the note-vector fields. The public score format and editor's
/// local RPC continue to accept ordinary arrays, without a session handle.
pub fn annotate(schema: &mut Value) {
    let handle = json!({"type":"string","pattern":"^sel_[0-9a-f]{32}$","description":"selection_id from studio, same session and revision"});
    if schema.pointer("/$defs/Edit/oneOf").is_some() {
        // More than a dozen operations share these two schemas. Preserve
        // the generated array types (including nullable) and hoist only
        // identical arrays into the document's own definitions.
        let mut definitions = serde_json::Map::new();
        for variant in schema["$defs"]["Edit"]["oneOf"].as_array_mut().unwrap() {
            let Some(ids) = variant["properties"].get_mut("ids") else {
                continue;
            };
            if ids["items"]["type"] != "integer" {
                continue;
            }
            let mut array = ids.take();
            let caption = array.as_object_mut().unwrap().remove("description");
            let name = if array["type"] == "array" {
                "Ids"
            } else {
                "OptionalIds"
            };
            let content = json!({"anyOf":[array,{"$ref":"#/$defs/Selection"}]});
            let entry = definitions.entry(name).or_insert_with(|| content.clone());
            *ids = if entry == &content {
                json!({"$ref":format!("#/$defs/{name}")})
            } else {
                content
            };
            if let Some(caption) = caption {
                ids["description"] = caption;
            }
        }
        schema["$defs"]["Selection"] = handle;
        schema["$defs"].as_object_mut().unwrap().extend(definitions);
    } else {
        extend_ids(schema, &handle);
    }
}
fn extend_ids(schema: &mut Value, handle: &Value) {
    match schema {
        Value::Array(items) => {
            for item in items {
                extend_ids(item, handle)
            }
        }
        Value::Object(obj) => {
            if let Some(ids) = obj.get_mut("properties").and_then(|p| p.get_mut("ids"))
                && ids["items"]["type"] == "integer"
            {
                let array = ids.take();
                *ids = json!({"anyOf":[array,handle]});
            }
            for item in obj.values_mut() {
                extend_ids(item, handle)
            }
        }
        _ => {}
    }
}
