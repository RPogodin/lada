//! Scala SCL and KBM interchange. A regular .mid already represents the
//! EDO with channel wheels. A paired MIDI file must delegate that part of
//! tuning to the receiving instrument or the pitches would be shifted twice.
use crate::{Result, export, music::*, synth::Region, tuning, workspace::atomic_output};
use serde_json::{Value, json};
use std::{collections::BTreeSet, io::Write, path::Path};

/// A KBM with a zero-size pattern means consecutive scale degrees. A periodic
/// subset only maps the classes used in a part. The final fallback allocates
/// actual pitches to 128 consecutive keys and can use multiple banks.
pub struct Mapping {
    keys: Vec<(i32, u8)>,
    middle: u8,
    reference: u8,
    hz: f64,
    pattern: Vec<i32>,
    kind: &'static str,
}

impl Mapping {
    pub fn key(&self, step: i32) -> Option<u8> {
        self.keys
            .binary_search_by_key(&step, |v| v.0)
            .ok()
            .map(|i| self.keys[i].1)
    }
    fn text(&self, edo: i32) -> String {
        let mut out = format!(
            "! Lada {edo} EDO, {} mapping\n! Mapping size, first and last MIDI key\n{}\n0\n127\n! Middle key, reference key, reference frequency in Hz\n{}\n{}\n{:.12}\n! Scale degrees per octave\n{edo}\n",
            self.kind,
            self.pattern.len(),
            self.middle,
            self.reference,
            self.hz
        );
        for value in &self.pattern {
            out.push_str(&format!("{value}\n"))
        }
        out
    }
    fn describe(&self, p: &Project) -> Value {
        let keys: Vec<_> = self
            .keys
            .iter()
            .map(|&(step, key)| {
                json!({
                    "key":key,"step":step,"hz":p.step_hz(step,0.)
                })
            })
            .collect();
        json!({"kind":self.kind,"reference_key":self.reference,"reference_hz":self.hz,"keys":keys})
    }
}
/// Standalone keyboard for a full EDO grid, matching sequential live input.
pub fn keyboard(p: &Project) -> String {
    Mapping {
        keys: vec![],
        middle: 69,
        reference: 69,
        hz: p.reference_hz,
        pattern: vec![],
        kind: "linear",
    }
    .text(p.edo)
}

fn repeating(p: &Project, steps: &[i32], pattern: Vec<i32>) -> Option<Mapping> {
    let rank = |s: i32| {
        if pattern.is_empty() {
            return s;
        }
        let octave = s.div_euclid(p.edo);
        let class = s.rem_euclid(p.edo);
        octave * pattern.len() as i32 + pattern.partition_point(|&c| c < class) as i32
    };
    let low = rank(*steps.first()?).min(0);
    let high = rank(*steps.last()?).max(0);
    if high - low > 127 || pattern.len() > 128 {
        return None;
    }
    let reference = 69i32.clamp(-low, 127 - high);
    Some(Mapping {
        keys: steps
            .iter()
            .map(|&s| (s, (reference + rank(s)) as u8))
            .collect(),
        middle: reference as u8,
        reference: reference as u8,
        hz: p.reference_hz,
        kind: if pattern.is_empty() {
            "linear"
        } else {
            "classes"
        },
        pattern,
    })
}
fn absolute(p: &Project, steps: &[i32]) -> Mapping {
    let nearest = steps
        .iter()
        .enumerate()
        .min_by_key(|(_, s)| s.abs())
        .unwrap()
        .0;
    let first = 69usize.saturating_sub(nearest).min(128 - steps.len());
    let reference = (first + nearest) as u8;
    let base = steps[0] - first as i32;
    let mut pattern: Vec<_> = (0..first as i32).collect();
    pattern.extend(steps.iter().map(|s| s - base));
    while pattern.len() < 128 {
        pattern.push(pattern.last().unwrap() + 1);
    }
    Mapping {
        keys: steps
            .iter()
            .enumerate()
            .map(|(i, &s)| (s, (first + i) as u8))
            .collect(),
        middle: 0,
        reference,
        hz: p.step_hz(steps[nearest], 0.),
        kind: "absolute",
        pattern,
    }
}
fn layouts(p: &Project, used: BTreeSet<i32>) -> Vec<Mapping> {
    let steps: Vec<_> = used.into_iter().collect();
    if let Some(full) = repeating(p, &steps, vec![]) {
        return vec![full];
    }
    let classes: BTreeSet<_> = steps
        .iter()
        .map(|s| s.rem_euclid(p.edo))
        .chain(std::iter::once(0))
        .collect();
    if let Some(reduced) = repeating(p, &steps, classes.into_iter().collect()) {
        return vec![reduced];
    }
    steps.chunks(128).map(|part| absolute(p, part)).collect()
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    atomic_output(path, false, |f| {
        f.write_all(bytes).map_err(|e| e.to_string())
    })
}

/// Each map has independent SMF 0 parts with the same tick origin, tempo,
/// length and markers. Load each on a separate instance of the target synth.
pub(crate) fn package(
    p: &Project,
    path: &Path,
    region: Region,
    progress: &mut dyn FnMut(f32) -> Result<()>,
) -> Result<()> {
    let (from, to) = (region.from, region.to.unwrap_or(p.length()));
    if from >= to || to > p.length() {
        return Err("Проверьте границы для экспорта Scala".into());
    }
    if let Some(id) = region.track {
        p.track(id)?;
    }
    let selected = |t: &Track| region.track.is_none_or(|id| t.id == id);
    let inside = |n: &Note| n.start < to && n.end() > from;
    let used = p
        .tracks
        .iter()
        .filter(|t| selected(t))
        .flat_map(|t| t.notes.iter())
        .filter(|n| inside(n))
        .map(|n| n.step)
        .collect();
    let maps = layouts(p, used);
    if maps.is_empty() {
        return Err("На участке нет нот для пакета Scala".into());
    }
    let mut plan = Vec::new();
    for (m, map) in maps.iter().enumerate() {
        for (i, t) in p.tracks.iter().enumerate() {
            if selected(t)
                && t.notes
                    .iter()
                    .any(|n| inside(n) && map.key(n.step).is_some())
            {
                plan.push((m, i, t));
            }
        }
    }
    std::fs::create_dir(path).map_err(|e| format!("Выберите новое имя папки для Scala. {e}"))?;
    let scl = export::scala(p);
    let mut details = vec![];
    for (m, map) in maps.iter().enumerate() {
        let prefix = format!("Map {:02}", m + 1);
        let mut info = map.describe(p);
        let kbm_name = format!("{prefix}.kbm");
        let scl_name = format!("{prefix}.scl");
        write(&path.join(&scl_name), scl.as_bytes())?;
        write(&path.join(&kbm_name), map.text(p.edo).as_bytes())?;
        info["scl"] = json!(scl_name);
        info["kbm"] = json!(kbm_name);
        info["parts"] = json!([]);
        details.push(info);
    }
    let count = plan.len() as f32;
    for (j, (m, i, t)) in plan.into_iter().enumerate() {
        let name = t
            .name
            .replace(['/', ':', '\\'], "-")
            .chars()
            .take(42)
            .collect::<String>();
        let filename = format!("Map {:02} — {:02} {name}.mid", m + 1, i + 1);
        let part = Region {
            track: Some(t.id),
            ..region
        };
        let data = export::write_midi(p, part, false, Some(&maps[m]), &mut |f| {
            progress((j as f32 + f) / count)
        })?;
        write(&path.join(&filename), &data)?;
        details[m]["parts"]
            .as_array_mut()
            .unwrap()
            .push(json!({"file":filename,"track":t.id,"name":t.name,"instrument":t.instrument}));
    }
    let info = json!({"version":1,"title":p.title,"edo":p.edo,"a4_hz":p.reference_hz,
      "ppq":PPQ,"from":from,"to":to,"maps":details,"tuning":"SCL + matching KBM required. Pitch Bend carries fine and curves only."});
    write(
        &path.join("mapping.json"),
        &serde_json::to_vec_pretty(&info).map_err(|e| e.to_string())?,
    )?;
    write(&path.join("README.txt"),format!("Lada · {} EDO · A4 = {} Гц

1. Разместите MIDI-файлы в одной позиции. Для каждого файла нужен отдельный многоканальный инструмент с поддержкой SCL и KBM.
2. Загрузите в него пару .scl и .kbm с тем же номером Map, что и у MIDI. Если номеров несколько, одна партия может быть разделена между картами по высоте. Запускайте все её части одновременно.
3. Оставьте MIDI-каналы раздельными. Сетка EDO задаётся картой. Pitch Bend и RPN 0 нужны для индивидуальных поправок и изгибов.
4. Тембр выбирается на принимающем инструменте. Точные базовые частоты для сверки приведены в mapping.json.
5. Если синтезатор принимает только .scl, воспользуйтесь обычным экспортом MIDI из Lada с внешней настройкой 12 EDO и A4 = 440 Гц либо экспортируйте WAV.
",p.edo,p.reference_hz).as_bytes())?;
    progress(1.)
}

pub const MAX_SCL_BYTES: u64 = 128 * 1024;
/// Ordered octave scale. Includes the implicit unison, excludes the octave.
#[derive(Debug)]
pub struct Scale {
    pub description: String,
    pub cents: Vec<f64>,
}

fn interval(line: &str) -> Option<f64> {
    let s = line.trim().trim_start_matches('+');
    let digits = |t: &str| t.bytes().take_while(u8::is_ascii_digit).count();
    let n = digits(s);
    let tail = &s[n..];
    if let Some(rest) = tail.strip_prefix('.') {
        let frac = digits(rest);
        if frac + n == 0 || rest[frac..].starts_with(['.', '/']) {
            return None;
        }
        return s[..n + 1 + frac]
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite());
    }
    let numerator: u64 = s[..n].parse().ok()?;
    let denominator: u64 = if let Some(bottom) = tail.trim_start().strip_prefix('/') {
        let bottom = bottom.trim_start();
        let k = digits(bottom);
        if bottom[k..].starts_with(['.', '/']) {
            return None;
        }
        bottom[..k].parse().ok()?
    } else {
        1
    };
    if numerator == 0 || denominator == 0 {
        return None;
    }
    Some(1200. * (numerator as f64 / denominator as f64).log2())
}

struct Fit {
    edo: i32,
    steps: Vec<i32>,
    // Signed correction needed to get from the EDO step to the source.
    fine: Vec<f64>,
    max: f64,
    rms: f64,
    distinct: bool,
}
impl Fit {
    fn summary(&self) -> Value {
        json!({"edo":self.edo,"distinct":self.distinct,"max_cents":self.max,"rms_cents":self.rms})
    }
}

impl Scale {
    /// Scala descriptions may be empty or encoded in an older 8-bit charset.
    /// Integers denote ratios, while decimal points denote cents.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_SCL_BYTES as usize || bytes.contains(&0) {
            return Err("Нужен текстовый файл .scl до 128 КиБ".into());
        }
        let text = String::from_utf8_lossy(bytes)
            .trim_start_matches('\u{feff}')
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        let mut lines = text.lines().filter(|s| !s.trim_start().starts_with('!'));
        let description = lines
            .next()
            .ok_or("Пустая шкала Scala")?
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(160)
            .collect();
        let count = lines
            .next()
            .and_then(|s| s.trim().parse::<usize>().ok())
            .filter(|n| (1..=600).contains(n))
            .ok_or("После названия .scl укажите количество ступеней от 1 до 600")?;
        let mut cents = Vec::with_capacity(count);
        cents.push(0.);
        for i in 1..=count {
            let value = lines
                .next()
                .and_then(interval)
                .ok_or_else(|| format!("В файле Scala не удалось прочитать интервал №{i}"))?;
            if value <= *cents.last().unwrap() {
                return Err(format!(
                    "Ступени .scl должны возрастать от 1/1. Проверьте интервал №{i}"
                ));
            }
            if i == count {
                if (value - 1200.).abs() > 0.01 {
                    return Err("Нужна октавная шкала с последней ступенью 2/1 или 1200.0 ¢".into());
                }
            } else {
                if value >= 1200. {
                    return Err("Промежуточные ступени должны быть ниже октавы".into());
                }
                cents.push(value);
            }
        }
        if lines.any(|s| !s.trim().is_empty()) {
            return Err("В .scl больше интервалов, чем указано в заголовке".into());
        }
        Ok(Self { description, cents })
    }
    fn fit(&self, edo: i32) -> Fit {
        let steps: Vec<_> = self
            .cents
            .iter()
            .map(|v| (v * edo as f64 / 1200.).round() as i32)
            .collect();
        let fine: Vec<_> = self
            .cents
            .iter()
            .zip(&steps)
            .map(|(v, s)| v - tuning::cents(edo, *s))
            .collect();
        let max = fine.iter().map(|v| v.abs()).fold(0., f64::max);
        let rms = (fine.iter().map(|v| v * v).sum::<f64>() / fine.len() as f64).sqrt();
        let distinct = steps.windows(2).all(|ab| ab[0] < ab[1]) && steps.last().unwrap() < &edo;
        Fit {
            edo,
            steps,
            fine,
            max,
            rms,
            distinct,
        }
    }
    /// Compare all supported EDOs, without ever silently merging two degrees.
    /// Report just the most useful alternatives and one fully detailed result.
    pub fn report(&self, p: &Project, target: Option<i32>) -> Result<Value> {
        if let Some(n) = target {
            tuning::check(n, p.reference_hz)?
        }
        let n = self.cents.len() as i32;
        let equal_edo = (n >= 2 && self.fit(n).max < 0.001).then_some(n);
        let mut best = None::<Fit>;
        let mut compact = None;
        let mut exact = None;
        let mut popular = vec![];
        let mut candidates = 0;
        for edo in n.max(2)..=tuning::MAX_EDO {
            let fit = self.fit(edo);
            if !fit.distinct {
                continue;
            }
            candidates += 1;
            if compact.is_none() && fit.max <= 2. {
                compact = Some(edo);
            }
            if exact.is_none() && fit.max < 0.001 {
                exact = Some(edo);
            }
            if tuning::POPULAR.contains(&edo) {
                popular.push((fit.max, edo));
            }
            if best.as_ref().is_none_or(|b| fit.max + 1e-8 < b.max) {
                best = Some(fit)
            }
        }
        popular.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let best = best.as_ref().map(|x| x.edo);
        let recommended = equal_edo
            .or(exact)
            .or_else(|| {
                popular
                    .iter()
                    .filter(|(error, _)| *error <= 3.)
                    .map(|(_, n)| *n)
                    .min()
            })
            .or(compact)
            .or(best);
        let selected = target.or(recommended).unwrap_or(p.edo);
        let result = self.fit(selected);
        let mut options = vec![];
        for edo in [Some(p.edo), recommended, compact, best, Some(12)]
            .into_iter()
            .flatten()
            .chain(popular.iter().take(6).map(|x| x.1))
        {
            if !options.contains(&edo) {
                options.push(edo);
            }
        }
        let choices = options
            .iter()
            .map(|edo| self.fit(*edo).summary())
            .collect::<Vec<_>>();
        let mut fit = result.summary();
        let scale = if result.steps.len() == selected as usize {
            &[][..]
        } else {
            result.steps.as_slice()
        };
        if result.distinct {
            let tonic = tuning::remap(p.tonic, p.edo, selected).rem_euclid(selected);
            fit["settings"] = json!({"op":"settings","edo":selected,"keep_pitch":true,"scale":scale,"tonic":tonic});
        }
        fit["steps"] = json!(result.steps);
        fit["fine_cents"] = json!(result.fine);
        Ok(
            json!({"description":self.description,"cents":self.cents,"equal_edo":equal_edo,
           "recommended_edo":recommended,"best_edo":best,"eligible_edos":candidates,"fit":fit,"choices":choices,
           "usage":"The scale is projected onto an EDO. Use fit.settings to set the grid and highlight degrees. For exact source intervals add fit.fine_cents[i] to a note at tonic + fit.steps[i], within the note limit of +/-100 cents. No project changes were made."}),
        )
    }
}
