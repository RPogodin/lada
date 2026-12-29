//! Parse and audition the very same edit(s) the user can copy to an agent.
use super::*;
use crate::{
    edit::{self, Edit},
    sequence::Sequence,
};

impl Desktop {
    pub(super) fn type_phrase(&mut self, a: &Value) -> Result<Value> {
        self.doc.check(parse(&a["revision"])?)?;
        let source = &self.doc.project;
        let edits: Vec<Edit> = parse(&a["edits"])?;
        let last = match edits.as_slice() {
            [op]
            | [
                Edit::CloneTrack { empty: true, .. } | Edit::Delete { .. },
                op,
            ] => op,
            _ => return Err("Проверьте параметры фразы".into()),
        };
        let (from, id, line, contour) = match last {
            Edit::Phrase(phrase) if matches!(phrase.steps, Sequence::Text(_)) => {
                (phrase.at, phrase.track, phrase.compose(source)?, None)
            }
            Edit::Contour(path) => {
                let part = path.draw(source)?;
                let end = path.points.last().unwrap().0;
                let info = json!({"notes":part.notes,"max_error_cents":part.max_error_cents});
                let line = crate::sequence::Line {
                    notes: part.notes,
                    end,
                    cells: vec![],
                };
                (path.points[0].0, path.track, line, Some(info))
            }
            _ => return Err("Ожидается текст или линия мелодии".into()),
        };
        let mut candidate = edit::edited(source, edits)?;
        let audible = candidate.audible(candidate.track(id)?);
        let to = line.end.min(candidate.after(from, 45.));
        let listen: Option<String> = parse(&a["listen"])?;
        let show_time = candidate.seconds_between(from, to);
        if let Some(mode) = listen {
            let track = match mode.as_str() {
                "solo" => {
                    candidate
                        .track_mut(id)?
                        .notes
                        .retain(|n| n.id >= source.next_note);
                    Some(id)
                }
                "mix" if audible => None,
                "mix" => return Err("Дорожка не звучит в общем миксе".into()),
                _ => return Err("Неизвестный режим прослушивания".into()),
            };
            let render = Render::new(
                &candidate,
                Region {
                    from,
                    to: Some(to),
                    track,
                    looping: false,
                },
                &mut self.cache,
                &|sample| self.workspace.audio(sample),
            )?;
            self.player.off(9818)?;
            self.player.preview(render, 9818)?;
        }
        let notes: Vec<_> = line
            .notes
            .iter()
            .map(|n| {
                [
                    n.step as i64,
                    n.start as i64,
                    n.duration as i64,
                    n.velocity as i64,
                ]
            })
            .collect();
        Ok(
            json!({"from":from,"end":line.end,"notes":notes,"cells":line.cells,
            "seconds":candidate.seconds_between(from,line.end),"audible":audible,"contour":contour,
            "preview_to":to,"preview_seconds":show_time}),
        )
    }
}
