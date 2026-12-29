//! Audition and accept a comp from multiple MCP proposals. The UI can paint
//! only a single destination part within the agreed review range. No MCP
//! method commits a selection for the author. All edits, including note
//! splits, are in one ordinary, revision-checked workspace transaction.
mod splice;
use super::Review;
use crate::{
    Result,
    music::*,
    workspace::{self, Document, Workspace},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub take_index: usize,
    pub source_track: u32,
    pub from: u32,
    pub to: u32,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plan {
    pub track: Option<u32>,
    pub spans: Vec<Span>,
    pub snap: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Receipt {
    pub track: u32,
    pub created: bool,
    pub snap: bool,
    pub spans: Vec<Span>,
    pub clipped: usize,
    pub source_notes: usize,
    pub max_error_cents: f64,
}

struct Candidate {
    p: Project,
    report: Receipt,
    token: String,
}
pub(crate) struct Session {
    review: Review,
    versions: Vec<Project>,
    candidate: Option<Candidate>,
}

// Provide a bounded score preview. Use absolute cent coordinates relative to
// concert A even for candidates that changed the pitch reference or EDO.
// Only the view may be thinned. Splice and preview always use every note.
fn trace(p: &Project, t: &Track, start: u32, end: u32, stride: usize) -> Value {
    let events = || t.notes.iter().filter(|n| n.start < end && n.end() > start);
    let offset = 1200. * (p.reference_hz / 440.).log2();
    let points: Vec<_> = events()
        .step_by(stride)
        .map(|n| {
            (
                n.start.max(start),
                n.end().min(end),
                (p.cents(n.step) + n.fine + offset).round() as i32,
                n.velocity,
            )
        })
        .collect();
    json!({"track":t.id,"name":t.name,"instrument":t.instrument,"notes":events().count(),"points":points})
}

impl Session {
    pub(crate) fn open(w: &Workspace, id: &str, revision: u64) -> Result<Self> {
        let _guard = w.review_lock()?;
        let review = super::read(w)?;
        if review.status != "proposed"
            || review.id != id
            || review.revision != revision
            || !(1..=4).contains(&review.takes.len())
        {
            return Err("Для сборки нужны актуальные предложения".into());
        }
        let doc = w.read()?;
        doc.check(revision)?;
        super::valid_range(&doc.project, review.from, review.to)?;
        let mut versions = Vec::new();
        for index in 0..review.takes.len() {
            let score = workspace::load_project(&w.root.join(super::name(id, index)?))?;
            super::valid_range(&score, review.from, review.to)?;
            versions.push(score);
        }
        Ok(Self {
            review,
            versions,
            candidate: None,
        })
    }
    pub(crate) fn matches(&self, id: &str, revision: u64) -> bool {
        self.review.id == id && self.review.revision == revision
    }
    pub(crate) fn catalog(&self) -> Value {
        let r = &self.review;
        let versions: Vec<_> = self
            .versions
            .iter()
            .map(|p| {
                let stride = p.count().div_ceil(8192).max(1);
                let rows: Vec<_> = p
                    .tracks
                    .iter()
                    .map(|t| trace(p, t, r.from, r.to, stride))
                    .collect();
                json!({"tracks":rows,"edo":p.edo,"reference_hz":p.reference_hz,"stride":stride})
            })
            .collect();
        json!({"versions":versions,"from":r.from,"to":r.to})
    }
    pub(crate) fn prepare(&mut self, live: &Project, plan: Plan) -> Result<Value> {
        self.candidate = None;
        let (p, report) = splice::build(
            live,
            &self.versions,
            &plan,
            self.review.from,
            self.review.to,
        )?;
        let track = p.track(report.track)?;
        let row = trace(
            &p,
            track,
            self.review.from,
            self.review.to,
            track.notes.len().div_ceil(8192).max(1),
        );
        let token = workspace::unique();
        let data = json!({"report":report,"token":token,"changed":p!=*live,"row":row,"audible":p.audible(track)});
        self.candidate = Some(Candidate { p, report, token });
        Ok(data)
    }
    fn checked(&self, token: &str) -> Result<&Candidate> {
        self.candidate
            .as_ref()
            .filter(|c| c.token == token)
            .ok_or_else(|| "Состав партии изменился. Обновите прослушивание".into())
    }
    pub(crate) fn preview<'a>(
        &'a self,
        live: &'a Project,
        token: &str,
        original: bool,
        solo: bool,
    ) -> Result<(&'a Project, crate::synth::Region)> {
        let candidate = self.checked(token)?;
        if original && solo && candidate.report.created {
            return Err("У новой дорожки нет отдельной партии в оригинале".into());
        }
        let p = if original { live } else { &candidate.p };
        Ok((
            p,
            crate::synth::Region {
                from: self.review.from,
                to: Some(self.review.to),
                track: solo.then_some(candidate.report.track),
                looping: false,
            },
        ))
    }
    pub(crate) fn commit(&self, w: &Workspace, token: &str, feedback: String) -> Result<Document> {
        let candidate = self.checked(token)?;
        if feedback.chars().count() > 1200 {
            return Err("Комментарий длиннее 1200 символов".into());
        }
        let _guard = w.review_lock()?;
        let mut r = super::read(w)?;
        if r.status != "proposed" || !self.matches(&r.id, r.revision) {
            return Err("Варианты изменились. Снова откройте предложения".into());
        }
        let doc = w.update(
            r.revision,
            "Вы",
            "Сборка партии из вариантов MCP",
            false,
            |live| {
                if *live == candidate.p {
                    return Err("Партия уже совпадает с исходной".into());
                }
                Ok(candidate.p.clone())
            },
        )?;
        r.status = "assembled".into();
        r.assembly = Some(candidate.report.clone());
        r.feedback = feedback;
        super::store(w, &r)?;
        super::cleanup(w, &r);
        Ok(doc)
    }
}

#[cfg(test)]
mod tests;
