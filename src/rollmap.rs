//! Compact, deterministic score and difference views for the desktop and MCP.
//! The Y axis uses one fixed reference even if an edit changes EDO or A4.
use crate::{
    Result,
    modulation::Axis,
    music::{Note, PPQ, Project, Track, bend_at},
};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};

type Color = [u8; 3];
const W: i32 = 1440;
const H: i32 = 396;
const LEFT: i32 = 96;
const RIGHT: i32 = W - 14;
const TOP: i32 = 40;
const BOTTOM: i32 = H - 22;
const OLD: Color = [255, 141, 148];
const PALETTE: [Color; 8] = [
    [135, 227, 191],
    [193, 171, 255],
    [250, 195, 133],
    [130, 189, 255],
    [249, 159, 187],
    [216, 223, 134],
    [124, 218, 232],
    [255, 151, 125],
];
struct Canvas(Vec<u8>);
impl Canvas {
    fn new() -> Self {
        let mut c = Self(vec![0; (W * H * 3) as usize]);
        c.rect(0, 0, W, H, [24, 26, 31]);
        c
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color) {
        let start = x.max(0);
        let stop = (x + w).min(W);
        if start >= stop {
            return;
        }
        let height = (self.0.len() / (W as usize * 3)) as i32;
        for v in y.max(0)..(y + h).min(height) {
            let row = &mut self.0[((v * W + start) * 3) as usize..((v * W + stop) * 3) as usize];
            row.as_chunks_mut::<3>().0.fill(color);
        }
    }
    // A small fixed numeric alphabet avoids a system font dependency.
    fn number(&mut self, x: i32, y: i32, s: &str, ink: Color) {
        for (i, c) in s.chars().enumerate() {
            let glyph = [
                [14, 17, 19, 21, 25, 17, 14],
                [4, 12, 4, 4, 4, 4, 14],
                [14, 17, 1, 6, 8, 16, 31],
                [30, 1, 1, 14, 1, 1, 30],
                [2, 6, 10, 18, 31, 2, 2],
                [31, 16, 16, 30, 1, 17, 14],
                [6, 8, 16, 30, 17, 17, 14],
                [31, 1, 2, 4, 8, 8, 8],
                [14, 17, 17, 14, 17, 17, 14],
                [14, 17, 17, 15, 1, 2, 12],
                [0, 4, 4, 31, 4, 4, 0],
                [0, 0, 0, 31, 0, 0, 0],
            ][match c {
                '+' => 10,
                '-' => 11,
                _ => c.to_digit(10).unwrap_or_default() as usize,
            }];
            for (r, mask) in glyph.into_iter().enumerate() {
                for a in 0..5 {
                    if mask & (1 << (4 - a)) != 0 {
                        self.rect(x + i as i32 * 14 + a * 2, y + 2 * r as i32, 2, 2, ink);
                    }
                }
            }
        }
    }
    fn png(self) -> Result<Vec<u8>> {
        let mut data = vec![];
        {
            let height = (self.0.len() / (W as usize * 3)) as u32;
            let mut enc = png::Encoder::new(&mut data, W as u32, height);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_color(png::ColorType::Rgb);
            enc.set_compression(png::Compression::Fast);
            let mut sink = enc.write_header().map_err(|e| e.to_string())?;
            sink.write_image_data(&self.0).map_err(|e| e.to_string())?;
            sink.finish().map_err(|e| e.to_string())?;
        }
        Ok(data)
    }
}
#[derive(Clone, Copy)]
struct Window {
    from: u32,
    to: u32,
    track: Option<u32>,
    reference: f64,
}
impl Window {
    fn includes(&self, t: &Track, n: &Note) -> bool {
        self.track.is_none_or(|id| t.id == id) && n.start < self.to && n.end() > self.from
    }
}
struct Stroke {
    points: Vec<(f64, f64)>,
    color: Color,
    prior: bool,
    changed: bool,
    velocity: u8,
}
impl Stroke {
    fn abs_cents(p: &Project, n: &Note, reference: f64) -> f64 {
        1200. * (p.reference_hz / reference).log2() + p.cents(n.step) + n.fine
    }
    fn new(p: &Project, t: &Track, n: &Note, view: Window, prior: bool, changed: bool) -> Self {
        let from = view.from.max(n.start);
        let to = view.to.min(n.end());
        let base = Self::abs_cents(p, n, view.reference);
        let mut points = vec![(from as f64, base + n.bend_at_tick(from))];
        for b in &n.bend {
            let tick = n.start as f64 + n.duration as f64 * b.at;
            if tick > from as f64 && tick < to as f64 {
                points.push((tick, base + b.cents));
            }
        }
        points.push((to as f64, base + n.bend_at_tick(to)));
        Self {
            points,
            color: PALETTE[t.color as usize],
            prior,
            changed,
            velocity: n.velocity,
        }
    }
}
const CENT_EPSILON: f64 = 0.0001;
const MAX_PITCH_DETAILS: usize = 16;

#[derive(Default)]
struct PitchChanges {
    count: usize,
    max_abs: f64,
    notes: Vec<Value>,
}

fn rounded(cents: f64) -> f64 {
    (cents * 10000.).round() / 10000.
}

impl PitchChanges {
    fn compare(&mut self, track: u32, before: &Note, after: &Note, base: f64) {
        if base.abs() <= CENT_EPSILON && before.bend == after.bend {
            return;
        }
        // Compare corresponding positions within each note even if it
        // moved in time. A difference of linear segments is linear, so its
        // largest absolute value occurs at one of the two curves' knots.
        let delta = |at| base + bend_at(&after.bend, at) - bend_at(&before.bend, at);
        let attack = delta(0.);
        let (mut peak, mut at) = (attack, 0.);
        for b in after.bend.iter().chain(&before.bend) {
            let d = delta(b.at);
            if d.abs() > peak.abs() || (d.abs() == peak.abs() && b.at < at) {
                peak = d;
                at = b.at;
            }
        }
        if peak.abs() <= CENT_EPSILON {
            return;
        }
        self.count += 1;
        self.max_abs = self.max_abs.max(peak.abs());
        if self.notes.len() < MAX_PITCH_DETAILS {
            self.notes.push(json!({
                "id":after.id, "track":track, "start":after.start,
                "base_delta_cents":rounded(base), "attack_delta_cents":rounded(attack),
                "peak_delta_cents":rounded(peak), "peak_at":at
            }));
        }
    }

    fn report(self) -> Value {
        json!({
            "count":self.count, "omitted":self.count - self.notes.len(),
            "max_abs_cents":rounded(self.max_abs), "notes":self.notes
        })
    }
}

struct Axes {
    from: u32,
    to: u32,
    low: f64,
    high: f64,
    interval: i32,
}
impl Axes {
    fn fit(view: Window, strokes: &[Stroke]) -> Self {
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        for s in strokes {
            for &(_, v) in &s.points {
                low = low.min(v);
                high = high.max(v);
            }
        }
        if !low.is_finite() {
            low = -600.;
            high = 600.;
        }
        let extent = (high - low).max(100.);
        let mid = (low + high) * 0.5;
        let interval = [20, 25, 50, 100, 150, 200, 300, 400, 600, 1200, 2400]
            .into_iter()
            .find(|&n| n as f64 * 8. >= extent)
            .unwrap_or(2400);
        let gap = interval as f64;
        low = ((mid - extent * 0.57) / gap).floor() * gap;
        high = ((mid + extent * 0.57) / gap).ceil() * gap;
        Self {
            from: view.from,
            to: view.to,
            low,
            high,
            interval,
        }
    }
    fn x(&self, t: f64) -> i32 {
        LEFT + ((t - self.from as f64) * (RIGHT - LEFT) as f64 / (self.to - self.from) as f64)
            .round() as i32
    }
    fn y(&self, v: f64) -> i32 {
        TOP + ((self.high - v) * (BOTTOM - TOP) as f64 / (self.high - self.low)).round() as i32
    }
    fn grid(&self, c: &mut Canvas, beats: u32) {
        let bar = beats * PPQ;
        let start = self.from / bar;
        let stop = (self.to - 1) / bar;
        let mut skip = 1;
        while (self.to - self.from) as f64 / (bar * skip) as f64 > 21. {
            skip *= 2;
        }
        c.rect(LEFT, TOP, RIGHT - LEFT, BOTTOM - TOP + 1, [29, 32, 38]);
        if (self.to - self.from) / PPQ < 100 {
            for b in self.from.div_ceil(PPQ)..=self.to / PPQ {
                let x = self.x((b * PPQ) as f64);
                c.rect(x, TOP, 1, BOTTOM - TOP, [44, 47, 54]);
            }
        }
        for b in start..=stop {
            if b % skip != 0 {
                continue;
            }
            let x = self.x((b * bar) as f64);
            if x < LEFT {
                continue;
            }
            c.rect(x, TOP - 5, 2, BOTTOM - TOP + 5, [67, 73, 83]);
            if x + 46 < W {
                c.number(x + 3, 11, &(b + 1).to_string(), [198, 204, 217]);
            }
        }
        for v in (self.low as i32..=self.high as i32).step_by(self.interval as usize) {
            let y = self.y(v as f64);
            let anchor = v % 1200 == 0;
            let name = if v == 0 { "0".into() } else { format!("{v:+}") };
            c.number(
                LEFT - 12 - name.len() as i32 * 14,
                y - 7,
                &name,
                if anchor { PALETTE[0] } else { [157, 165, 180] },
            );
            c.rect(
                LEFT,
                y,
                RIGHT - LEFT,
                if anchor { 2 } else { 1 },
                if anchor { [62, 94, 83] } else { [51, 55, 64] },
            );
        }
    }
    fn draw(&self, c: &mut Canvas, s: &Stroke, edo: i32) {
        let base = (0.68 * 1200. / edo as f64 * (BOTTOM - TOP) as f64 / (self.high - self.low))
            .round() as i32;
        let radius = if s.prior { 1 } else { (base / 2).clamp(2, 9) };
        let color = if s.prior {
            OLD
        } else {
            s.color
                .map(|v| (v as f32 * (0.62 + 0.38 * s.velocity as f32 / 127.)).round() as u8)
        };
        let mut end_x = LEFT;
        for pair in s.points.windows(2) {
            let (t0, v0) = pair[0];
            let (t1, v1) = pair[1];
            let (x0, x1, y0, y1) = (self.x(t0), self.x(t1), self.y(v0), self.y(v1));
            let steps = (x1 - x0).max(1);
            let mut y = y0;
            for k in 0..steps {
                let next = y0 + ((y1 - y0) as f64 * (k + 1) as f64 / steps as f64).round() as i32;
                let x = x0 + k;
                if !s.prior || (x / 7) % 2 == 0 {
                    let (a, b) = (y.min(next) - radius, y.max(next) + radius);
                    if !s.prior {
                        let edge = if s.changed {
                            [251, 252, 255]
                        } else {
                            [21, 23, 28]
                        };
                        c.rect(x, a - 1, 1, b - a + 3, edge);
                    }
                    c.rect(x, a, 1, b - a + 1, color);
                }
                y = next;
            }
            end_x = x1;
        }
        if !s.prior {
            let (t, v) = s.points[0];
            let x = self.x(t);
            c.rect(
                x,
                self.y(v) - radius,
                if end_x - x > 3 { 2 } else { 1 },
                2 * radius + 1,
                if s.changed { [255, 255, 255] } else { s.color },
            );
            if end_x - x > 5 {
                c.rect(
                    end_x - 1,
                    self.y(s.points.last().unwrap().1) - radius,
                    1,
                    2 * radius + 1,
                    [25, 28, 34],
                );
            }
        }
    }
}

// A separate orthographic projection keeps absolute ticks aligned across both
// panels, even for agents which read only the structured numeric result.
fn depth_lane(
    canvas: &mut Canvas,
    axes: &Axes,
    view: Window,
    axis: Axis,
    base: Option<&Project>,
    p: &Project,
) -> Value {
    const TOP_Z: i32 = H + 16;
    const BOTTOM_Z: i32 = TOP_Z + 127;
    canvas.0.resize((W * (H + 160) * 3) as usize, 0);
    canvas.rect(0, H, W, 160, [24, 26, 31]);
    canvas.rect(LEFT, TOP_Z, RIGHT - LEFT, 128, [29, 32, 38]);
    let boosted = axis == Axis::Level
        && base.into_iter().chain([p]).any(|score| {
            score.tracks.iter().any(|t| {
                t.notes.iter().any(|n| {
                    view.includes(t, n) && n.modulation.level.iter().any(|b| b.value > 127.)
                })
            })
        });
    let ceiling = if boosted { axis.max() } else { 127. };
    let project = |v: f64| BOTTOM_Z - (v * 127. / ceiling).round() as i32;
    for value in if boosted {
        [0, 64, 127, 160, 201]
    } else {
        [0, 32, 64, 96, 127]
    } {
        let y = project(value as f64);
        let tint = if value as f64 == axis.initial() {
            PALETTE[0]
        } else {
            [157, 165, 180]
        };
        let name = value.to_string();
        canvas.number(LEFT - 12 - name.len() as i32 * 14, y - 7, &name, tint);
        canvas.rect(LEFT, y, RIGHT - LEFT, 1, [51, 55, 64]);
    }
    let mut details = vec![];
    let mut count = 0usize;
    let mut prior_count = 0usize;
    for (prior, project) in base.into_iter().map(|b| (true, b)).chain([(false, p)]) {
        for t in &project.tracks {
            for n in &t.notes {
                let curve = axis.read(&n.modulation);
                if curve.is_empty() || !view.includes(t, n) {
                    continue;
                }
                let color = if prior {
                    OLD
                } else {
                    PALETTE[t.color as usize]
                };
                let begin = f64::from(view.from.max(n.start));
                let end = f64::from(view.to.min(n.end()));
                let at = |tick| {
                    axis.value(
                        &n.modulation,
                        (tick - f64::from(n.start)) / f64::from(n.duration),
                    )
                };
                let mut points = vec![(begin, at(begin))];
                for b in curve {
                    let tick = f64::from(n.start) + b.at * f64::from(n.duration);
                    if tick > begin && tick < end {
                        points.push((tick, b.value));
                    }
                }
                points.push((end, at(end)));
                for pair in points.windows(2) {
                    let (l, r) = (axes.x(pair[0].0), axes.x(pair[1].0));
                    let steps = (r - l).max(1);
                    let mut y = (BOTTOM_Z as f64 - pair[0].1 * 127. / ceiling).round() as i32;
                    for k in 0..steps {
                        let value = pair[0].1
                            + (pair[1].1 - pair[0].1) * f64::from(k + 1) / f64::from(steps);
                        let next = (BOTTOM_Z as f64 - value * 127. / ceiling).round() as i32;
                        if !prior || ((l + k) / 7) % 2 == 0 {
                            canvas.rect(l + k, y.min(next) - 1, 1, (next - y).abs() + 3, color);
                        }
                        y = next;
                    }
                }
                if prior {
                    prior_count += 1;
                    continue;
                }
                count += 1;
                if details.len() < 16 {
                    let data: Vec<_> = points
                        .into_iter()
                        .map(|(t, v)| [rounded(t), rounded(v)])
                        .collect();
                    details.push(json!({"track":t.id,"id":n.id,"points":data}));
                }
            }
        }
    }
    json!({"axis":axis,"neutral":axis.initial(),"top":TOP_Z,"bottom":BOTTOM_Z,"range":if boosted{json!([0,ceiling])}else{json!([0,127])},
        "curves_in_view":count,"prior_curves_in_view":prior_count,"curves":details,
        "legend":"Lower panel. Explicit curves, clipped to view. Dashed coral for comparison. First 16 current curves as [absolute tick, value]."})
}

fn by_id(p: &Project) -> HashMap<u32, (&Track, &Note)> {
    p.tracks
        .iter()
        .flat_map(|t| t.notes.iter().map(move |n| (n.id, (t, n))))
        .collect()
}
fn compare_tracks(a: &Project, b: &Project) -> Value {
    let ids: BTreeSet<_> = a.tracks.iter().chain(&b.tracks).map(|t| t.id).collect();
    let mut tracks = vec![];
    for id in ids {
        match (a.track(id), b.track(id)) {
            (Ok(old), Ok(new)) => {
                let patch = old.instrument != new.instrument
                    || old.patch_name != new.patch_name
                    || old.tone != new.tone
                    || old.sample != new.sample
                    || old.zones != new.zones;
                let mix = old.gain != new.gain
                    || old.automation != new.automation
                    || old.pan != new.pan
                    || old.mute != new.mute
                    || old.solo != new.solo;
                let header = old.name != new.name || old.color != new.color;
                if patch || mix || header {
                    tracks.push(json!({"track":id,"patch":patch,"mix":mix,"name_or_color":header}));
                }
            }
            (Ok(_), Err(_)) => tracks.push(json!({"track":id,"deleted":true})),
            (Err(_), Ok(_)) => tracks.push(json!({"track":id,"created":true})),
            _ => {}
        }
    }
    json!(tracks)
}
pub fn render(
    base: Option<&Project>,
    p: &Project,
    track: Option<u32>,
    from: u32,
    to: u32,
) -> Result<(Value, Vec<u8>)> {
    render_axis(base, p, track, from, to, None)
}

pub fn render_axis(
    base: Option<&Project>,
    p: &Project,
    track: Option<u32>,
    from: u32,
    to: u32,
    axis: Option<Axis>,
) -> Result<(Value, Vec<u8>)> {
    p.validate()?;
    if let Some(b) = base {
        b.validate()?;
    }
    let original = base.unwrap_or(p);
    if let Some(id) = track
        && p.track(id).is_err()
    {
        original.track(id)?;
    }
    if from >= to || to > p.length().max(original.length()) {
        return Err("Укажите область карты в пределах проекта".into());
    }
    let view = Window {
        from,
        to,
        track,
        reference: original.reference_hz,
    };
    let mut left = base.map(by_id).unwrap_or_default();
    let mut pitches = PitchChanges::default();
    let mut strokes = vec![];
    let (mut added, mut removed, mut modified, mut outside, mut visible) = (0, 0, 0, 0, 0);
    let mut tracks = vec![];
    for t in &p.tracks {
        let mut count = 0;
        for n in &t.notes {
            let here = view.includes(t, n);
            let mut changed = false;
            if let Some(b) = base {
                if let Some((old_t, old_n)) = left.remove(&n.id) {
                    let diff = Stroke::abs_cents(p, n, view.reference)
                        - Stroke::abs_cents(b, old_n, view.reference);
                    let moved = diff.abs() > CENT_EPSILON
                        || n.start != old_n.start
                        || n.duration != old_n.duration
                        || n.bend != old_n.bend;
                    changed = moved
                        || n.velocity != old_n.velocity
                        || n.modulation != old_n.modulation
                        || t.id != old_t.id;
                    if changed {
                        modified += 1;
                        let was_here = view.includes(old_t, old_n);
                        if !here && !was_here {
                            outside += 1;
                        } else {
                            pitches.compare(t.id, old_n, n, diff);
                        }
                        if was_here && (moved || !here) {
                            strokes.push(Stroke::new(b, old_t, old_n, view, true, true));
                        }
                    }
                } else {
                    added += 1;
                    changed = true;
                    if !here {
                        outside += 1;
                    }
                }
            }
            if here {
                strokes.push(Stroke::new(p, t, n, view, false, changed));
                visible += 1;
                count += 1;
            }
        }
        if track.is_none_or(|id| t.id == id) {
            let [r, g, b] = PALETTE[t.color as usize];
            tracks.push(
                json!({"id":t.id,"name":t.name,"color":format!("#{r:02x}{g:02x}{b:02x}"),
                "audible":p.audible(t),"notes_in_view":count}),
            );
        }
    }
    for (_, (t, n)) in left {
        removed += 1;
        if view.includes(t, n) {
            strokes.push(Stroke::new(original, t, n, view, true, true));
        } else {
            outside += 1;
        }
    }
    let mut canvas = Canvas::new();
    let axes = Axes::fit(view, &strokes);
    axes.grid(&mut canvas, p.beats_per_bar);
    for layer in [0, 1, 2] {
        for s in &strokes {
            let level = if s.prior {
                0
            } else if !s.changed {
                1
            } else {
                2
            };
            if layer == level {
                axes.draw(&mut canvas, s, p.edo);
            }
        }
    }
    let changes = base.map(|b| {
        json!({
            "added":added,"removed":removed,"modified":modified,"outside_view":outside,
            "tracks":compare_tracks(b,p),
            "tuning":b.grid()!=p.grid() || b.reference_hz!=p.reference_hz,
            "scale":b.scale!=p.scale || b.tonic!=p.tonic,
            "markers":b.markers!=p.markers,
            "time":b.bpm!=p.bpm || b.tempo!=p.tempo || b.bars!=p.bars || b.beats_per_bar!=p.beats_per_bar,
            "loop":b.loop_start!=p.loop_start || b.loop_end!=p.loop_end || b.loop_on!=p.loop_on,
            "master":b.master!=p.master || b.space!=p.space || b.echo!=p.echo,
            "title":b.title!=p.title,
        })
    });
    let mut body = json!({
        "edo":p.edo,"temperament":p.temperament,"bpm":p.bpm,"reference_hz":p.reference_hz,"from":from,"to":to,
        "notes_in_view":visible,"tracks":tracks,"changes_in_project":changes,"committed":false,
        "legend":"Time in bars from 1. Vertical pitch in cents above the original reference. Track colors include muted parts. White edges mark changed or added notes. Dashed coral shows former pitches and removed notes. Changed note counts cover the full project.",
        "axes":{"zero_hz":view.reference,"low_cents":axes.low,"high_cents":axes.high,
            "left":LEFT,"right":RIGHT,"top":TOP,"bottom":BOTTOM,"width":W,"height":H,
            "beats_per_bar":p.beats_per_bar,"ppq":PPQ}
    });
    if base.is_some() {
        body["pitch_changes_in_view"] = pitches.report();
    }
    if let Some(axis) = axis {
        body["depth"] = depth_lane(&mut canvas, &axes, view, axis, base, p);
        body["axes"]["height"] = json!(H + 160);
    }
    Ok((body, canvas.png()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{edit::edited, music::Bend};
    #[test]
    fn compares_audible_pitch_not_step_labels() {
        let a = crate::demo::study();
        let b = edited(
            &a,
            serde_json::from_value(json!([{"op":"settings","edo":31,"keep_pitch":true}])).unwrap(),
        )
        .unwrap();
        let (body, png) = render(Some(&a), &b, None, 0, b.length()).unwrap();
        assert_eq!(body["changes_in_project"]["tuning"], true);
        assert_eq!(body["changes_in_project"]["modified"], 0);
        assert_eq!(body["pitch_changes_in_view"]["count"], 0);
        assert_eq!(body["notes_in_view"], b.count());
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert!(png.len() < 180_000);
        let mut c = b.clone();
        let n = &mut c.tracks[0].notes[0];
        let tick = n.start;
        n.bend = vec![Bend {
            at: 0.25,
            cents: -463.,
        }];
        let (v, _) = render(Some(&b), &c, None, tick, tick + 1).unwrap();
        assert_eq!(v["changes_in_project"]["modified"], 1);
        assert_eq!(v["changes_in_project"]["outside_view"], 0);
        assert!(render(None, &c, None, 44, 43).is_err());
    }
    #[test]
    fn names_changed_temperaments_even_when_the_number_of_rows_stays_the_same() {
        use crate::temperament::Temperament::{Just, Pythagorean};
        let mut a = Project::blank();
        a.edo = 7;
        a.scale.clear();
        a.temperament = Some(Just);
        a.tracks[0].notes.push(Note {
            id: 1,
            start: 0,
            duration: 960,
            step: 2,
            velocity: 100,
            fine: 0.,
            bend: vec![],
            modulation: Default::default(),
        });
        a.next_note = 2;
        let mut b = a.clone();
        for (tuning, id) in [
            (Some(Pythagorean), json!("pythagorean")),
            (None, Value::Null),
        ] {
            b.temperament = tuning;
            let (info, _) = render(Some(&a), &b, None, 0, 960).unwrap();
            assert_eq!(info["changes_in_project"]["tuning"], true);
            assert_eq!(info["changes_in_project"]["modified"], 1);
            let shift = &info["pitch_changes_in_view"]["notes"][0];
            assert_eq!(shift["id"], 1);
            let cents = rounded(b.cents(2) - a.cents(2));
            for key in ["base_delta_cents", "attack_delta_cents", "peak_delta_cents"] {
                assert_eq!(shift[key], cents);
            }
            assert_eq!(shift["peak_at"], 0.);
            assert_eq!(info["temperament"], id);
            let (same, _) = render(Some(&b), &b, None, 0, 960).unwrap();
            assert_eq!(same["changes_in_project"]["tuning"], false);
            assert_eq!(same["changes_in_project"]["modified"], 0);
        }
    }

    #[test]
    fn pitch_changes_follow_both_curves_and_timing_filters() {
        let a = edited(
            &Project::blank(),
            serde_json::from_value(json!([
                {"op":"settings","edo":24,"reference_hz":440.0},
                {"op":"write","track":1,"notes":[
                    {"step":0,"start":0,"duration":600,"fine":-3.5,
                     "bend":[{"at":0.25,"cents":90.},{"at":0.5,"cents":0.}]},
                    {"step":3,"start":1920,"duration":360}
                ]}
            ]))
            .unwrap(),
        )
        .unwrap();
        let mut b = a.clone();
        let notes = &mut b.tracks[0].notes;
        notes[0].start = 960;
        notes[0].duration = 320;
        notes[0].fine = -1.;
        notes[0].bend = vec![
            Bend { at: 0., cents: 10. },
            Bend {
                at: 0.5,
                cents: -10.,
            },
        ];
        notes[1].velocity -= 1;
        let (info, _) = render(Some(&a), &b, None, 0, 960).unwrap();
        let pitch = &info["pitch_changes_in_view"];
        assert_eq!(pitch["count"], 1);
        assert_eq!(pitch["max_abs_cents"], 87.5);
        assert_eq!(
            pitch["notes"][0],
            json!({
                "id":1,"track":1,"start":960,"base_delta_cents":2.5,
                "attack_delta_cents":12.5,"peak_delta_cents":-87.5,"peak_at":0.25
            })
        );
        let (later, _) = render(Some(&a), &b, None, 1400, 2300).unwrap();
        assert_eq!(later["pitch_changes_in_view"]["count"], 0);
        assert_eq!(later["changes_in_project"]["modified"], 2);
        // Two different sets of bends can produce the same sounding curve.
        let mut equivalent = a.clone();
        let n = &mut equivalent.tracks[0].notes[0];
        n.step -= 1;
        n.bend.insert(0, Bend { at: 0., cents: 0. });
        for b in &mut n.bend {
            b.cents += 50.;
        }
        let (same, _) = render(Some(&a), &equivalent, None, 0, 2000).unwrap();
        assert_eq!(same["pitch_changes_in_view"]["count"], 0);
    }

    #[test]
    fn pitch_report_caps_details_but_counts_every_retuned_note() {
        let mut a = crate::demo::study();
        a.reference_hz = 440.;
        let mut b = a.clone();
        b.reference_hz = 432.;
        let count = a.count();
        assert!(count > MAX_PITCH_DETAILS);
        let last = b.tracks.last_mut().unwrap().notes.last_mut().unwrap();
        last.step -= b.edo;
        let (info, _) = render(Some(&a), &b, None, 0, b.length()).unwrap();
        let report = &info["pitch_changes_in_view"];
        assert_eq!(report["count"], count);
        assert_eq!(report["notes"].as_array().unwrap().len(), MAX_PITCH_DETAILS);
        assert_eq!(report["omitted"], count - MAX_PITCH_DETAILS);
        assert_eq!(report["notes"][0]["base_delta_cents"], -31.7667);
        assert_eq!(report["max_abs_cents"], 1231.7667);
    }

    #[test]
    fn shows_removed_track_even_without_destination() {
        let a = crate::demo::study();
        let mut b = a.clone();
        let lost = b.tracks.remove(0);
        let (v, _) = render(Some(&a), &b, Some(lost.id), 0, a.length()).unwrap();
        assert_eq!(v["changes_in_project"]["removed"], lost.notes.len());
        assert_eq!(v["notes_in_view"], 0);
        assert_eq!(v["changes_in_project"]["tracks"][0]["deleted"], true);
    }
}
