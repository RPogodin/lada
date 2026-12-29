use super::*;
use std::collections::HashSet;

impl Desktop {
    pub(super) fn glide(&mut self, method: &str, a: &Value) -> Result<Value> {
        self.doc.check(parse(&a["revision"])?)?;
        let plan: crate::glide::Plan = parse(&a["plan"])?;
        let mut candidate = self.doc.project.clone();
        let report = match plan.apply(&mut candidate).and_then(|report| {
            candidate.sort();
            candidate.validate()?;
            Ok(report)
        }) {
            Ok(ok) => ok,
            Err(error) if method == "glidePlan" => {
                return Ok(json!({"error":crate::language::diagnostic(&error)}));
            }
            Err(error) => return Err(error),
        };
        let ids: HashSet<_> = report.ids.iter().copied().collect();
        if method == "glidePlan" {
            let track = candidate.track(plan.track)?;
            let notes: Vec<_> = track
                .notes
                .iter()
                .filter(|n| ids.contains(&n.id))
                .map(|n| (n.start, n.duration, n.step, n.fine, &n.bend))
                .collect();
            let changed = self.doc.project.track(plan.track)?.notes != track.notes;
            return Ok(json!({"report":report,"notes":notes,"changed":changed}));
        }
        let original = a["original"] == true;
        let mix = a["mix"] == true;
        if original {
            candidate = self.doc.project.clone();
        }
        if !mix {
            let t = candidate.track_mut(plan.track)?;
            if original {
                if let Some(selected) = plan.ids {
                    let source: HashSet<_> = selected.into_iter().collect();
                    t.notes.retain(|n| source.contains(&n.id));
                }
            } else {
                t.notes.retain(|n| ids.contains(&n.id));
            }
        }
        let from = parse::<Option<u32>>(&a["from"])?
            .unwrap_or(report.from)
            .clamp(report.from, report.to - 1);
        let to = candidate.after(from, 30.).min(report.to);
        let r = Render::new(
            &candidate,
            Region {
                from,
                to: Some(to),
                track: (!mix).then_some(plan.track),
                looping: false,
            },
            &mut self.cache,
            &|s| self.workspace.audio(s),
        )?;
        self.player.off(9821)?;
        self.player.preview(r, 9821)?;
        Ok(json!({"from":from,"to":to,"seconds":candidate.seconds_between(from,to)}))
    }
}
