use super::*;
use crate::{
    edit::ids_checked,
    motif::{Plan, repeats::Find},
};

impl Desktop {
    pub(super) fn repeats(
        &mut self,
        out: &mut dyn PreviewOutput,
        method: &str,
        a: &Value,
    ) -> Result<Value> {
        self.doc.check(parse(&a["revision"])?)?;
        let p = &self.doc.project;
        if method == "repeatPlay" {
            let id = parse(&a["track"])?;
            let notes: Vec<u32> = parse(&a["ids"])?;
            if !(2..=128).contains(&notes.len()) {
                return Err("Проверьте длину мотива".into());
            }
            let ids = ids_checked(p.track(id)?, &notes)?;
            let mut selected = p.clone();
            let t = selected.track_mut(id)?;
            t.notes.retain(|n| ids.contains(&n.id));
            let from = t.notes.iter().map(|n| n.start).min().unwrap();
            let end = t.notes.iter().map(Note::end).max().unwrap();
            let to = end.min(out.after(p, from, 30.));
            let mix = a["mix"] == true;
            if mix {
                selected.clone_from(p);
            }
            return out.play(
                self,
                selected,
                Region {
                    from,
                    to: Some(to),
                    track: (!mix).then_some(id),
                    looping: false,
                },
                9822,
            );
        }
        let find: Find = parse(&a["find"])?;
        let motif: Plan = parse(&a["motif"])?;
        let matches = find.search(p, &motif)?;
        if method == "repeatPlan" {
            return Ok(matches.page(&find));
        }
        let target: u32 = parse(&a["target"])?;
        let index: Option<usize> = parse(&a["index"])?;
        if index.is_some_and(|k| k >= matches.source.ids.len()) {
            return Err("Проверьте номер ноты в мотиве".into());
        }
        let mut ids = Vec::new();
        let mut take = |notes: &[u32]| {
            if let Some(i) = index {
                ids.push(notes[i]);
            } else {
                ids.extend_from_slice(notes);
            }
        };
        if target == matches.source.track && a["original"] == true {
            take(&matches.source.ids);
        }
        for hit in &matches.found {
            if hit.phrase.track == target {
                take(&hit.phrase.ids);
            }
        }
        if ids.is_empty() {
            return Err("На этой дорожке больше нет совпадений".into());
        }
        Ok(json!({"ids":ids}))
    }
}
