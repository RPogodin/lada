//! Session-local validated score snapshots. Each MCP process owns a bounded
//! cache shared only with its own audio workers. Drafts never touch history,
//! portable files, or another client. A live revision change invalidates all.
use crate::{
    Result,
    edit::{self, Edit},
    music::Project,
    workspace::unique,
};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

pub(crate) const CAPACITY: usize = 8;
struct Draft {
    id: String,
    revision: u64,
    project: Arc<Project>,
}

#[derive(Default, Clone)]
pub(crate) struct Drafts(Arc<Mutex<VecDeque<Draft>>>);

impl Drafts {
    pub fn remember(&self, revision: u64, project: Project) -> Result<String> {
        let id = unique();
        let mut entries = self.0.lock().map_err(|_| "Draft cache unavailable")?;
        entries.retain(|d| d.revision == revision);
        while entries.len() >= CAPACITY {
            entries.pop_front();
        }
        entries.push_back(Draft {
            id: id.clone(),
            revision,
            project: Arc::new(project),
        });
        Ok(id)
    }
    pub(crate) fn get(&self, revision: u64, id: &str) -> Result<Arc<Project>> {
        let entries = self.0.lock().map_err(|_| "Draft cache unavailable")?;
        let d = entries
            .iter()
            .find(|d| d.id == id)
            .ok_or("Unknown draft_id. Use the same MCP session and one of the last 8 dry runs.")?;
        if revision != d.revision {
            return Err(
                "Draft belongs to an older revision. Read score and prepare a fresh dry run."
                    .into(),
            );
        }
        Ok(d.project.clone())
    }
    /// A draft is immutable. New edits can branch off it or it can be used
    /// unchanged. With no draft, the usual nonempty transaction is required.
    pub fn candidate(
        &self,
        revision: u64,
        live: &Project,
        id: Option<&str>,
        edits: Vec<Edit>,
    ) -> Result<Project> {
        let Some(id) = id else {
            return edit::edited(live, edits);
        };
        let base = self.get(revision, id)?;
        if edits.is_empty() {
            Ok((*base).clone())
        } else {
            edit::edited(&base, edits)
        }
    }
}
