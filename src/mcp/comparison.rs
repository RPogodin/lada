//! A single preview file for two versions. Use the same ticks on each side,
//! but keep each score's own clock, gain, effects and release envelope.
use super::*;

const LIMIT: f64 = 6.;
const RATE: u32 = bank::RATE / 2;
const GAP: usize = RATE as usize / 10;
const RANGE: &str = "Выберите общий фрагмент до 6 секунд в каждой версии";

pub(super) fn preview(
    w: &Workspace,
    projects: [&Project; 2],
    args: &Preview,
    from: u32,
    end: u32,
    progress: &mut dyn FnMut(f32) -> Result<()>,
) -> Result<Value> {
    let to = args.to.unwrap_or_else(|| {
        projects
            .iter()
            .fold(end, |limit, p| limit.min(p.after(from, LIMIT)))
    });
    for p in projects {
        if from >= to || to > p.length() || p.seconds_between(from, to) > LIMIT + 0.00001 {
            return Err(RANGE.into());
        }
        if args.track.is_some_and(|id| p.track(id).is_err()) {
            return Err(
                "Для сравнения выберите дорожку из обеих версий или слушайте весь микс".into(),
            );
        }
    }
    let region = Region {
        from,
        to: Some(to),
        track: args.track,
        looping: false,
    };
    let info = json!({
        "revision":args.revision,"compare_to":args.compare_to,"draft_id":args.draft_id,
        "track":args.track,"from":from,"to":to,"committed":false
    });
    pair(w, projects, args.revision, region, info, progress)
}

/// Append the same gap and frame metadata to a score or an isolated pair of
/// Wave auditions. A caller can supply additional per-side pitch information.
pub(super) fn pair(
    w: &Workspace,
    projects: [&Project; 2],
    revision: u64,
    region: Region,
    mut info: Value,
    progress: &mut dyn FnMut(f32) -> Result<()>,
) -> Result<Value> {
    let mut cache = Cache::default();
    let mut wav = Vec::new();
    crate::wav::header(&mut wav, 0, 1, 16, RATE).map_err(|e| e.to_string())?;
    let header = wav.len();
    info["comparison"]["rate"] = json!(RATE);
    info["comparison"]["gap_frames"] = json!(GAP);
    for (side, p) in ["a", "b"].into_iter().zip(projects) {
        let offset = if side == "a" { 0. } else { 0.5 };
        progress(offset)?;
        let start = wav.len();
        let levels = Render::new(p, region, &mut cache, &|s| w.audio(s))?
            .comparison_side(&mut wav, &mut |value| progress(offset + value * 0.5))?;
        let data = &mut info["comparison"][side];
        data["start_frame"] = json!((start - header) / 2);
        data["frames"] = json!((wav.len() - start) / 2);
        data["levels"] = json!(levels);
        if side == "a" {
            wav.resize(wav.len() + GAP * 2, 0);
        }
    }
    let frames = ((wav.len() - header) / 2).try_into().map_err(|_| RANGE)?;
    crate::wav::header(&mut &mut wav[..header], frames, 1, 16, RATE).map_err(|e| e.to_string())?;
    info["seconds_with_tail"] = json!(f64::from(frames) / f64::from(RATE));
    w.read()?.check(revision)?;
    let mut response = result(info);
    response["content"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"audio","mimeType":"audio/wav","data":STANDARD.encode(wav)}));
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::unique;

    fn audio(response: &Value) -> Vec<u8> {
        let c = &response["content"];
        assert_eq!(c.as_array().unwrap().len(), 2);
        assert_eq!(c[1]["mimeType"], "audio/wav");
        let bytes = STANDARD.decode(c[1]["data"].as_str().unwrap()).unwrap();
        let size = |at| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!(size(4) + 8, bytes.len());
        assert_eq!(size(24), 24000);
        assert_eq!(size(40) + 44, bytes.len());
        bytes[44..].to_vec()
    }

    #[test]
    fn both_sides_match_independent_renders_with_different_clocks() {
        let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
        let d = w.read().unwrap();
        let mut original = d.project.clone();
        original.bpm = 120.;
        original.tempo.clear();
        let mut changed = original.clone();
        changed.bpm = 90.;
        changed.tempo.push(crate::tempo::Point {
            tick: 480,
            bpm: 120.,
        });
        changed.tracks[0].notes[0].step += 1;
        let a = w.drafts.remember(d.revision, original).unwrap();
        let b = w.drafts.remember(d.revision, changed).unwrap();
        let get = |args| call(&w, "preview", args, &|| false).unwrap();
        let req = json!({"revision":d.revision,"from":0,"to":960,"compare_to":a,"draft_id":b});
        let pair = get(req.clone());
        let info = &pair["structuredContent"];
        assert_eq!(info["compare_to"], a);
        assert_eq!(info["draft_id"], b);
        assert_eq!(info["committed"], false);
        let c = &info["comparison"];
        assert_eq!(c["a"]["start_frame"], 0);
        assert_eq!(c["a"]["frames"], 18000);
        assert_eq!(c["b"]["start_frame"], 20400);
        assert_eq!(c["b"]["frames"], 20000);
        assert_eq!(c["a"]["levels"]["frames"], 36000);
        assert_eq!(c["b"]["levels"]["frames"], 40000);
        let data = audio(&pair);
        assert_eq!(data.len(), 2 * (20400 + 20000));
        assert!(data[36000..40800].iter().all(|&b| b == 0));
        for (id, start, frames) in [(a, 0, 18000), (b, 20400, 20000)] {
            let single = get(json!({"revision":d.revision,"from":0,"to":960,"draft_id":id}));
            assert!(single["structuredContent"].get("comparison").is_none());
            // The final 25 ms fade and filter lookahead touch only the release.
            let expected = audio(&single);
            let stop = 2 * (frames - 700);
            assert_eq!(data[2 * start..2 * start + stop], expected[..stop]);
        }
        let diff = call(&w, "piano_roll", req, &|| false).unwrap();
        let info = &diff["structuredContent"];
        assert!(info["compare_to"].is_string());
        assert_eq!(info["changes_in_project"]["modified"], 1);
        assert_eq!(w.read().unwrap().project, d.project);
        std::fs::remove_dir_all(&w.root).unwrap();
    }

    #[test]
    fn comparison_checks_both_ranges_and_can_cancel_or_expire() {
        let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
        let d = w.read().unwrap();
        let mut slow = d.project.clone();
        slow.tempo.clear();
        slow.bpm = 20.;
        let id = w.drafts.remember(d.revision, slow).unwrap();
        let req = json!({"revision":d.revision,"compare_to":id});
        let pair = call(&w, "preview", req.clone(), &|| false).unwrap();
        assert_eq!(pair["structuredContent"]["to"], 1920);
        let frames = audio(&pair).len() / 2;
        assert!(frames <= 302_400);
        let mut too_long = req.clone();
        too_long["to"] = 1921.into();
        assert_eq!(call(&w, "preview", too_long, &|| false).unwrap_err(), RANGE);
        assert!(call(&w, "levels", req.clone(), &|| false).is_err());
        assert_eq!(
            call(&w, "preview", req, &|| true).unwrap_err(),
            "Рендер отменён"
        );
        assert_eq!(w.read().unwrap().revision, d.revision);
        call(
            &w,
            "edit",
            json!({"revision":d.revision,
                "edits":[{"op":"settings","bpm":135.}]
            }),
            &|| false,
        )
        .unwrap();
        let revision = w.read().unwrap().revision;
        assert!(revision > d.revision);
        for id in ["missing", id.as_str()] {
            for name in ["piano_roll", "preview"] {
                assert!(
                    call(
                        &w,
                        name,
                        json!({"revision":revision,"compare_to":id}),
                        &|| false
                    )
                    .is_err()
                );
            }
        }
        std::fs::remove_dir_all(&w.root).unwrap();
    }
}
