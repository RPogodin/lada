use super::{Plan, Receipt, Span};
use crate::{Result, arrange, music::*, parts::transfer_pitch};
use std::collections::HashMap;

fn source<'a>(versions: &'a [Project], span: &Span) -> Result<(&'a Project, &'a Track)> {
    let p = versions.get(span.take_index).ok_or("Нет такого варианта")?;
    Ok((p, p.track(span.source_track)?))
}

struct Piece {
    // Keep the entire note until we know whether the next segment contains
    // the same sustained event. Never re-trigger a common tone at a seam.
    n: Note,
    source: u32,
    left: u32,
    right: u32,
}

pub(super) fn build(
    live: &Project,
    versions: &[Project],
    plan: &Plan,
    from: u32,
    to: u32,
) -> Result<(Project, Receipt)> {
    if plan.spans.is_empty() || plan.spans.len() > 128 {
        return Err("Выберите от одного до 128 участков из предложений".into());
    }
    let mut prev = from;
    for s in &plan.spans {
        if s.from < prev || s.from >= s.to || s.to > to {
            return Err("Проверьте границы и порядок участков внутри запроса".into());
        }
        let (p, _) = source(versions, s)?;
        if s.to > p.length() {
            return Err("Участок выходит за конец варианта".into());
        }
        prev = s.to;
    }
    let mut p = live.clone();
    let dest = if let Some(id) = plan.track {
        live.track(id)?;
        id
    } else {
        if p.tracks.len() >= MAX_TRACKS {
            return Err("В проекте уже 32 дорожки".into());
        }
        let (_, t) = source(versions, &plan.spans[0])?;
        let id = p.next_track;
        p.next_track = id.checked_add(1).ok_or("Закончились ID дорожек")?;
        let label = format!("{} · {}", crate::language::label("Сборка"), t.name);
        let mut track = Track::new(id, label.chars().take(96).collect(), t.instrument);
        track.tone = t.tone;
        track.patch_name = t.patch_name.clone();
        track.sample = t.sample.clone();
        track.zones = t.zones.clone();
        track.solo = p.tracks.iter().any(|t| t.solo);
        p.tracks.push(track);
        id
    };
    let mut report = Receipt {
        track: dest,
        created: plan.track.is_none(),
        snap: plan.snap,
        spans: plan.spans.clone(),
        clipped: 0,
        source_notes: 0,
        max_error_cents: 0.,
    };
    let mut pieces: Vec<Piece> = Vec::new();
    let mut previous: HashMap<(u32, u32), usize> = HashMap::new();
    let original = plan.track.map(|id| live.track(id)).transpose()?;
    let old: HashMap<u32, &Note> = original
        .into_iter()
        .flat_map(|t| &t.notes)
        .map(|n| (n.id, n))
        .collect();
    let limit = MAX_NOTES - (live.count() - old.len());
    let mut push =
        |score: &Project, track: &Track, a: u32, b: u32, borrowing: bool| -> Result<()> {
            for n in track.notes.iter().filter(|n| n.start < b && n.end() > a) {
                let left = a.max(n.start);
                let right = b.min(n.end());
                let mut item = n.clone();
                if borrowing {
                    let error = transfer_pitch(&mut item, score, live, plan.snap)?;
                    report.max_error_cents = report.max_error_cents.max(error);
                    report.source_notes += 1;
                }
                let key = (track.id, n.id);
                if let Some(&j) = previous.get(&key) {
                    let piece = &mut pieces[j];
                    if piece.right == left && piece.n == item {
                        piece.right = right;
                        continue;
                    }
                }
                if pieces.len() >= limit {
                    return Err("После сборки больше 50 000 нот".into());
                }
                previous.insert(key, pieces.len());
                pieces.push(Piece {
                    n: item,
                    source: track.id,
                    left,
                    right,
                });
            }
            Ok(())
        };
    let mut cursor = 0;
    for s in &plan.spans {
        if let Some(track) = original
            && s.from > cursor
        {
            push(live, track, cursor, s.from, false)?;
        }
        let (q, track) = source(versions, s)?;
        push(q, track, s.from, s.to, true)?;
        cursor = s.to;
    }
    if let Some(track) = original
        && cursor < live.length()
    {
        push(live, track, cursor, live.length(), false)?;
    }
    if report.created && pieces.is_empty() {
        return Err("Для новой партии выберите участок с нотами".into());
    }

    // Two proposals can reuse the same numeric id for unrelated new notes.
    // Reuse live ids only on the destination track, once each, preferring
    // an unmodified fragment left outside the musician's selection.
    let mut keep: HashMap<u32, usize> = HashMap::new();
    for (i, piece) in pieces.iter().enumerate() {
        if piece.source != dest {
            continue;
        }
        if let Some(&n) = old.get(&piece.n.id) {
            let old_index = keep.entry(n.id).or_insert(i);
            if piece.n == *n && pieces[*old_index].n != *n {
                *old_index = i;
            }
        }
    }
    let mut notes = Vec::with_capacity(pieces.len());
    for (i, part) in pieces.into_iter().enumerate() {
        report.clipped += usize::from(part.left != part.n.start || part.right != part.n.end());
        let mut n = arrange::clip(&part.n, part.left, part.right);
        if keep.get(&n.id) != Some(&i) {
            n.id = p.fresh_id()?;
        }
        notes.push(n);
    }
    p.track_mut(dest)?.notes = notes;
    p.sort();
    p.validate()?;
    Ok((p, report))
}
