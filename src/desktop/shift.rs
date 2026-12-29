use super::*;
use std::collections::HashMap;

impl Desktop {
    pub(super) fn shift(&mut self, method: &str, a: &Value) -> Result<Value> {
        self.doc.check(parse(&a["revision"])?)?;
        let plan: crate::shift::Shift = parse(&a["plan"])?;
        let p = &self.doc.project;
        let mut candidate = p.clone();
        let change = plan.apply(&mut candidate).and_then(|_| {
            candidate.sort();
            candidate.validate()
        });
        if let Err(e) = change {
            return if method == "shiftPlan" {
                Ok(json!({"error":crate::language::diagnostic(&e)}))
            } else {
                Err(e)
            };
        }
        let track = plan.track;
        let source = p.track(track)?;
        let ids = crate::edit::ids_checked(source, &plan.ids)?;
        let old: HashMap<_, _> = source
            .notes
            .iter()
            .filter(|n| ids.contains(&n.id))
            .map(|n| (n.id, n))
            .collect();
        let mut rows = Vec::new();
        let (mut original_from, mut changed_from, mut original_to, mut changed_to) =
            (p.length(), p.length(), 0, 0);
        let (mut low, mut high) = (f64::MAX, f64::MIN);
        for b in &candidate.track(track)?.notes {
            let Some(&v) = old.get(&b.id) else { continue };
            let delta = p.cents(b.step) - p.cents(v.step) + b.fine - v.fine;
            original_from = original_from.min(v.start);
            changed_from = changed_from.min(b.start);
            original_to = original_to.max(v.end());
            changed_to = changed_to.max(b.end());
            low = low.min(delta);
            high = high.max(delta);
            if rows.len() < 64 {
                rows.push((
                    v.id,
                    v.start,
                    v.step,
                    b.start,
                    b.step,
                    b.fine,
                    p.frequency_at(b, b.start),
                    delta,
                    b.velocity,
                ));
            }
        }
        // Keep the attacks in the same context to compare timing. With a
        // long relocation, never spend the whole preview waiting for a note.
        let first = original_from.min(changed_from);
        let (before, after) = if p.seconds_between(first, original_from.max(changed_from)) < 6. {
            let start = if original_from == changed_from {
                first
            } else {
                first.saturating_sub(PPQ / 2)
            };
            (start, start)
        } else {
            (
                original_from.saturating_sub(PPQ / 2),
                changed_from.saturating_sub(PPQ / 2),
            )
        };
        let before_end = original_to.min(p.after(before, 30.));
        let after_end = changed_to.min(p.after(after, 30.));
        if method == "shiftPlan" {
            return Ok(json!({"rows":rows,"count":ids.len(),"low":low,"high":high,
                "limited":before_end<original_to||after_end<changed_to,"different_start":before!=after,
                "from":changed_from,"to":changed_to}));
        }
        let original = a["original"] == true;
        let mix = a["mix"] == true;
        let (from, to) = if original {
            candidate.clone_from(p);
            (before, before_end)
        } else {
            (after, after_end)
        };
        if !mix {
            candidate
                .track_mut(track)?
                .notes
                .retain(|n| ids.contains(&n.id));
        }
        let r = Render::new(
            &candidate,
            Region {
                from,
                to: Some(to),
                track: (!mix).then_some(track),
                looping: false,
            },
            &mut self.cache,
            &|s| self.workspace.audio(s),
        )?;
        self.player.off(9823)?;
        self.player.preview(r, 9823)?;
        Ok(json!({"seconds":p.seconds_between(from,to)}))
    }
}
