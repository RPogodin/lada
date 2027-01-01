//! File-backed session shared by the desktop and any number of stdio agents.
//! A revision check and the write are protected by the same OS file lock.
use crate::{Result, demo, edit::EditArgs, music::*, synth::Audio, wav};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

// All 50k notes, three 65k-point budgets, tempo, markers and registers
// can coexist. Allow decimal fields at full round-trip precision.
const LIMIT: u64 = 24 * 1024 * 1024;
// 128 MiB of PCM expands to just under 171 MiB after base64, plus the
// largest score and a small allowance for keys and the enclosing object.
const PORTABLE_LIMIT: u64 = LIMIT + 176 * 1024 * 1024;
const HISTORY: usize = 80;
static SEQ: AtomicU64 = AtomicU64::new(0);
pub fn home() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("LADA_HOME") {
        return Ok(dir.into());
    }
    let root = PathBuf::from(std::env::var_os("HOME").ok_or("Задайте LADA_HOME или --workspace")?);
    Ok(if cfg!(target_os = "macos") {
        root.join("Library/Application Support/Lada")
    } else {
        root.join(".local/share/lada")
    })
}

pub fn unique() -> String {
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!(
        "{:032x}",
        (t << 32)
            ^ ((std::process::id() as u128) << 12)
            ^ (SEQ.fetch_add(1, Ordering::Relaxed) as u128)
    )
}
pub fn read_limit(path: &Path, limit: u64) -> Result<Vec<u8>> {
    if !path.is_file() {
        return Err(format!("Нет файла {}", path.display()));
    }
    let mut data = vec![];
    File::open(path)
        .map_err(err)?
        .take(limit + 1)
        .read_to_end(&mut data)
        .map_err(err)?;
    if data.len() as u64 > limit {
        return Err(format!("Слишком большой файл {}", path.display()));
    }
    Ok(data)
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn atomic_write(path: &Path, write: impl FnOnce(&mut File) -> Result<()>) -> Result<()> {
    atomic_output(path, true, write)
}
pub fn atomic_output(
    path: &Path,
    replace: bool,
    write: impl FnOnce(&mut File) -> Result<()>,
) -> Result<()> {
    if !replace && path.exists() {
        return Err("Файл уже существует. Выберите новое имя".into());
    }
    let tmp = path.with_file_name(format!(".lada-{}.tmp", unique()));
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
        .map_err(err)?;
    let result = write(&mut f)
        .and_then(|_| f.sync_all().map_err(err))
        .and_then(|_| {
            if replace {
                fs::rename(&tmp, path).map_err(err)
            } else {
                fs::hard_link(&tmp, path).map_err(err)
            }
        });
    if !replace || result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
fn save(path: &Path, object: &impl Serialize) -> Result<()> {
    let data = serde_json::to_vec(object).map_err(err)?;
    if data.len() as u64 > LIMIT {
        return Err("Слишком большой файл сессии".into());
    }
    atomic_write(path, |w| w.write_all(&data).map_err(err))
}
pub(crate) fn load_project(path: &Path) -> Result<Project> {
    let mut p: Project = serde_json::from_slice(&read_limit(path, LIMIT)?).map_err(err)?;
    p.validate()?;
    p.sort();
    Ok(p)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    pub revision: u64,
    pub author: String,
    pub label: String,
    pub project: Project,
    pub undo: Vec<u64>,
    pub redo: Vec<u64>,
}
impl Document {
    fn first(project: Project) -> Self {
        Self {
            revision: 1,
            author: "Lada".into(),
            label: "Начало".into(),
            project,
            undo: vec![],
            redo: vec![],
        }
    }
    pub fn check(&self, revision: u64) -> Result<()> {
        if self.revision != revision {
            return Err(format!(
                "Конфликт версий. Получена {revision}, открыта {}. Обновите партитуру и повторите правку",
                self.revision
            ));
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Portable {
    project: Project,
    /// Interleaved assets cannot point outside the bundle.
    pcm16_48k: BTreeMap<String, String>,
}
/// An inspected portable project. Until the user imports it, its attached
/// recordings only exist in memory, even when auditioning the full mix.
pub(crate) struct Archive {
    pub id: String,
    pub project: Project,
    samples: BTreeMap<String, Vec<u8>>,
}
impl Archive {
    pub(crate) fn audio(&self, w: &Workspace, s: &Sample) -> Result<Audio> {
        if let Some(data) = self.samples.get(&s.key) {
            return Ok(wav::decode_pcm(data).into());
        }
        w.audio(s)
    }
    /// Only write recordings which are actually referenced by the chosen
    /// part. A conflicting local key is never overwritten.
    pub(crate) fn install(&self, w: &Workspace, p: &Project) -> Result<()> {
        let mut seen = HashSet::new();
        for s in p.tracks.iter().flat_map(Track::recordings) {
            let Some(data) = self.samples.get(&s.key) else {
                continue;
            };
            if !seen.insert(&s.key) {
                continue;
            }
            let path = w.sample_path(s)?;
            if path.exists() {
                if read_limit(&path, data.len() as u64)? != *data {
                    return Err("Содержимое сэмпла изменилось. Откройте файл заново".into());
                }
            } else {
                atomic_output(&path, false, |f| f.write_all(data).map_err(err))?;
            }
        }
        Ok(())
    }
}
#[derive(Clone)]
pub struct Workspace {
    pub root: PathBuf,
    pub(crate) drafts: crate::drafts::Drafts,
    pub(crate) selections: crate::selections::Selections,
    pub(crate) transfers: crate::transfers::Transfers,
    pub(crate) live: crate::sound_live::Client,
}
pub struct PreparedSound {
    pub sample: Sample,
    pub estimate: Option<(f64, f64)>,
    pub pcm: Vec<u8>,
}
impl Workspace {
    pub fn open_desktop(root: PathBuf) -> Result<Self> {
        Self::open_with(root, demo::wave)
    }
    pub fn open(root: PathBuf) -> Result<Self> {
        Self::open_with(root, demo::study)
    }
    pub(crate) fn open_with(root: PathBuf, initial: impl FnOnce() -> Project) -> Result<Self> {
        fs::create_dir_all(&root).map_err(err)?;
        let w = Self {
            root: root.canonicalize().map_err(err)?,
            drafts: Default::default(),
            selections: Default::default(),
            transfers: Default::default(),
            live: Default::default(),
        };
        for dir in [
            "history",
            "samples",
            "exports",
            "inbox",
            "live",
            "versions",
            "keyboards",
            "piano",
            "presets",
        ] {
            let path = w.root.join(dir);
            if path.is_symlink() {
                return Err(format!("Каталог {dir} не должен быть ссылкой"));
            }
            fs::create_dir_all(path).map_err(err)?;
        }
        let _guard = w.lock()?;
        if w.active().is_symlink() {
            return Err("Файл сессии не должен быть ссылкой".into());
        }
        if !w.active().exists() {
            if !w.recover()? {
                save(&w.active(), &Document::first(initial()))?;
            }
        } else if let Err(e) = w.read()
            && !w.recover()?
        {
            return Err(format!(
                "Не удалось прочитать {}. Исходный файл сохранён. {e}",
                w.active().display()
            ));
        }
        Ok(w)
    }
    /// Only called at startup under the session lock. Preserve the damaged file,
    /// then move to a fresh revision to reject edits prepared for the old score.
    fn recover(&self) -> Result<bool> {
        let mut revisions: Vec<u64> = fs::read_dir(self.root.join("history"))
            .map_err(err)?
            .filter_map(|e| e.ok()?.path().file_stem()?.to_str()?.parse().ok())
            .collect();
        revisions.sort_unstable_by(|a, b| b.cmp(a));
        for revision in revisions {
            let path = self.history(revision);
            if path.is_symlink() {
                continue;
            }
            let Ok(p) = load_project(&path) else { continue };
            if self.active().is_file() {
                let backup = self.root.join(format!("damaged-{}.json", unique()));
                fs::copy(self.active(), backup).map_err(err)?;
            }
            let mut d = Document::first(p);
            d.revision = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64;
            d.label = "Восстановлено из истории".into();
            save(&self.active(), &d)?;
            return Ok(true);
        }
        Ok(false)
    }
    pub(crate) fn lock(&self) -> Result<File> {
        self.lock_named("session.lock")
    }
    pub(crate) fn review_lock(&self) -> Result<File> {
        self.lock_named("review.lock")
    }
    pub(crate) fn sound_lock(&self) -> Result<File> {
        self.lock_named("sound.lock")
    }
    pub(crate) fn inspect_lock(&self) -> Result<File> {
        self.lock_named("inspect.lock")
    }
    fn lock_named(&self, name: &str) -> Result<File> {
        let guard = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.root.join(name))
            .map_err(err)?;
        guard.lock().map_err(err)?;
        Ok(guard)
    }
    fn active(&self) -> PathBuf {
        self.root.join("active.json")
    }
    pub fn modified(&self) -> Result<(SystemTime, u64)> {
        let meta = fs::metadata(self.active()).map_err(err)?;
        Ok((meta.modified().map_err(err)?, meta.len()))
    }
    /// Reading an atomically replaced file sees either complete revision.
    pub fn read(&self) -> Result<Document> {
        let mut d: Document =
            serde_json::from_slice(&read_limit(&self.active(), LIMIT)?).map_err(err)?;
        d.project.validate()?;
        d.project.sort();
        if d.revision == 0
            || d.revision >= 9007199254740991
            || d.undo.len() > HISTORY
            || d.redo.len() > HISTORY
            || d.undo.iter().chain(&d.redo).any(|&v| v >= d.revision)
        {
            return Err("Повреждён заголовок сессии".into());
        }
        Ok(d)
    }
    fn history(&self, revision: u64) -> PathBuf {
        self.root.join("history").join(format!("{revision}.json"))
    }
    pub fn edit(&self, args: EditArgs, author: &str) -> Result<Document> {
        self.edit_from(args, author, None)
    }
    pub(crate) fn edit_from(
        &self,
        args: EditArgs,
        author: &str,
        live: Option<&Document>,
    ) -> Result<Document> {
        let label = args.label.as_deref().unwrap_or("Правка");
        self.update_from(args.revision, author, label, args.dry_run, live, |p| {
            self.drafts
                .candidate(args.revision, p, args.draft_id.as_deref(), args.edits)
        })
    }
    pub fn update(
        &self,
        revision: u64,
        author: &str,
        label: &str,
        dry_run: bool,
        change: impl FnOnce(&Project) -> Result<Project>,
    ) -> Result<Document> {
        self.update_from(revision, author, label, dry_run, None, change)
    }
    pub(crate) fn update_from(
        &self,
        revision: u64,
        author: &str,
        label: &str,
        dry_run: bool,
        live: Option<&Document>,
        change: impl FnOnce(&Project) -> Result<Project>,
    ) -> Result<Document> {
        let _guard = self.lock()?;
        let mut d = self.read()?;
        d.check(revision)?;
        let mut next = change(&d.project)?;
        next.validate()?;
        next.sort();
        if d.project == next {
            return Ok(d);
        }
        if dry_run {
            d.project = next;
            return Ok(d);
        }
        let mut discard = std::mem::take(&mut d.redo);
        d.undo.push(d.revision);
        if d.undo.len() > HISTORY {
            discard.push(d.undo.remove(0));
        }
        self.commit(&mut d, next, author, label, live)?;
        for rev in discard {
            let _ = fs::remove_file(self.history(rev));
        }
        Ok(d)
    }
    pub fn undo(&self, revision: u64, author: &str, redo: bool) -> Result<Document> {
        self.undo_from(revision, author, redo, None)
    }
    pub(crate) fn undo_from(
        &self,
        revision: u64,
        author: &str,
        redo: bool,
        live: Option<&Document>,
    ) -> Result<Document> {
        let _guard = self.lock()?;
        let mut d = self.read()?;
        d.check(revision)?;
        let target = if redo { d.redo.pop() } else { d.undo.pop() }.ok_or("История пуста")?;
        let next = load_project(&self.history(target))?;
        if redo {
            d.undo.push(d.revision);
        } else {
            d.redo.push(d.revision);
        }
        self.commit(
            &mut d,
            next,
            author,
            if redo { "Повтор" } else { "Отмена" },
            live,
        )?;
        let _ = fs::remove_file(self.history(target));
        Ok(d)
    }
    fn commit(
        &self,
        d: &mut Document,
        next: Project,
        author: &str,
        label: &str,
        live: Option<&Document>,
    ) -> Result<()> {
        if !valid_name(label) {
            return Err("Название операции должно содержать 1–96 символов".into());
        }
        // The disk document is authoritative. Only the outgoing undo/redo
        // snapshot needs the unsaved state of an open instrument editor.
        if let Some(active) = live
            && active.revision == d.revision
        {
            crate::rack::capture_departing(&mut d.project, &active.project, &next)?;
        }
        save(&self.history(d.revision), &d.project)?;
        d.project = next;
        d.revision += 1;
        d.author = author.into();
        d.label = label.into();
        save(&self.active(), d)
    }
    pub(crate) fn sample_path(&self, s: &Sample) -> Result<PathBuf> {
        if s.key.len() != 32 || !s.key.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("Недопустимый ключ WAV".into());
        }
        let path = self.root.join("samples").join(format!("{}.pcm", s.key));
        if path.is_symlink() {
            return Err("Ссылки на внешние сэмплы не поддерживаются".into());
        }
        Ok(path)
    }
    pub fn audio(&self, s: &Sample) -> Result<Audio> {
        let data = read_limit(&self.sample_path(s)?, (wav::MAX_FRAMES * 2) as u64)?;
        if data.len() != s.frames as usize * 2 {
            return Err("Неверная длина сэмпла".into());
        }
        Ok(wav::decode_pcm(&data).into())
    }
    pub fn prepare_sound(
        data: &[u8],
        name: &str,
        hz: Option<f64>,
        looped: bool,
    ) -> Result<PreparedSound> {
        if !valid_name(name) {
            return Err("Выберите короткое имя инструмента".into());
        }
        let audio = wav::decode(data)?;
        let estimate = wav::pitch(&audio);
        Self::prepare_decoded(audio, name, hz, looped, estimate)
    }
    pub(crate) fn prepare_decoded(
        mut audio: Vec<f32>,
        name: &str,
        hz: Option<f64>,
        looped: bool,
        estimate: Option<(f64, f64)>,
    ) -> Result<PreparedSound> {
        if !valid_name(name) {
            return Err("Выберите короткое имя инструмента".into());
        }
        let root_hz = hz
            .or(estimate.map(|v| v.0))
            .ok_or("Нет устойчивого тона. Укажите исходную частоту сэмпла вручную")?;
        if !(20.0..=5000.0).contains(&root_hz) {
            return Err("Частота сэмпла должна быть 20–5000 Гц".into());
        }
        let skip = audio
            .iter()
            .position(|v| v.abs() > 0.008)
            .unwrap_or(0)
            .saturating_sub(96);
        audio.drain(..skip);
        if audio.len() < 480 {
            return Err("Слишком короткий звук".into());
        }
        let s = Sample {
            key: unique(),
            name: name.into(),
            root_hz,
            looped,
            frames: audio.len() as u32,
        };
        let pcm: Vec<_> = audio.into_iter().flat_map(wav::pcm16).collect();
        Ok(PreparedSound {
            sample: s,
            estimate,
            pcm,
        })
    }
    pub fn store_sound(&self, sound: &PreparedSound) -> Result<()> {
        atomic_output(&self.sample_path(&sound.sample)?, false, |f| {
            f.write_all(&sound.pcm).map_err(err)
        })
    }
    pub fn bundle(&self, p: &Project, out: &mut impl Write) -> Result<()> {
        p.validate()?;
        let mut pcm16_48k = BTreeMap::new();
        let mut total = 0;
        for s in p.tracks.iter().flat_map(Track::recordings) {
            if pcm16_48k.contains_key(&s.key) {
                continue;
            }
            let raw = read_limit(&self.sample_path(s)?, (wav::MAX_FRAMES * 2) as u64)?;
            if raw.len() != s.frames as usize * 2 {
                return Err("Неверная длина сэмпла".into());
            }
            total += raw.len();
            if total > 128 * 1024 * 1024 {
                return Err("Суммарный размер сэмплов в проекте превышает 128 МиБ".into());
            }
            pcm16_48k.insert(s.key.clone(), STANDARD.encode(raw));
        }
        let mut writer = std::io::BufWriter::new(out);
        serde_json::to_writer(
            &mut writer,
            &Portable {
                project: p.clone(),
                pcm16_48k,
            },
        )
        .map_err(err)?;
        writer.flush().map_err(err)
    }
    pub fn unbundle(&self, path: &Path) -> Result<Project> {
        let archive = self.inspect(path)?;
        archive.install(self, &archive.project)?;
        Ok(archive.project)
    }
    /// Treat a standalone VST3 sound as a read-only one-instrument library.
    /// This route is never used for opening a project or restoring a version.
    pub(crate) fn inspect_sound(&self, path: &Path) -> Result<Archive> {
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("ladasynth"))
        {
            return self.inspect(path);
        }
        let sound = crate::device::Program::decode(&read_limit(path, 512 * 1024)?)?;
        let mut project = Project::blank();
        project.title = sound.name.clone();
        project.tracks[0].name = sound.name.clone();
        sound.apply(&mut project.tracks[0])?;
        project.validate()?;
        Ok(Archive {
            id: unique(),
            project,
            samples: BTreeMap::new(),
        })
    }
    pub(crate) fn inspect(&self, path: &Path) -> Result<Archive> {
        self.decode_bundle(&read_limit(path, PORTABLE_LIMIT)?)
    }
    pub(crate) fn decode_bundle(&self, data: &[u8]) -> Result<Archive> {
        if data.len() as u64 > PORTABLE_LIMIT {
            return Err("Слишком большой проект".into());
        }
        let Portable {
            mut project,
            mut pcm16_48k,
        } = serde_json::from_slice(data).map_err(err)?;
        project.validate()?;
        let mut samples = BTreeMap::<String, Vec<u8>>::new();
        let mut remap = BTreeMap::<String, String>::new();
        let mut total = 0;
        for s in project.tracks.iter_mut().flat_map(Track::recordings_mut) {
            if let Some(key) = remap.get(&s.key) {
                s.key.clone_from(key);
            } else {
                let raw = pcm16_48k
                    .remove(&s.key)
                    .ok_or("В проекте отсутствует сэмпл")?;
                let data = STANDARD.decode(raw).map_err(err)?;
                total += data.len();
                if total > 128 * 1024 * 1024 {
                    return Err("Превышен лимит сэмплов".into());
                }
                // Checkpoints made here usually contain a local recording.
                // Reuse it only after comparing every byte. External files
                // can never designate a new local filename for us to write.
                let same = self
                    .sample_path(s)
                    .and_then(|path| read_limit(&path, data.len() as u64))
                    .is_ok_and(|bytes| bytes == data);
                let key = if same { s.key.clone() } else { unique() };
                remap.insert(s.key.clone(), key.clone());
                s.key.clone_from(&key);
                if samples.insert(key, data).is_some() {
                    return Err("Конфликт ключей сэмплов".into());
                }
            }
            if samples[&s.key].len() != s.frames as usize * 2 {
                return Err("Неверная длина сэмпла".into());
            }
        }
        project.sort();
        Ok(Archive {
            id: unique(),
            project,
            samples,
        })
    }
    /// A named version is a complete portable file. Never overwrite another take.
    pub fn checkpoint(&self, rev: u64, name: &str) -> Result<PathBuf> {
        let _guard = self.lock()?;
        let d = self.read()?;
        d.check(rev)?;
        let path = self.child("versions", name, "lada")?;
        if path.exists() {
            return Err("Такое имя уже занято. Выберите новое".into());
        }
        atomic_output(&path, false, |w| self.bundle(&d.project, w))?;
        Ok(path)
    }
    pub fn child(&self, dir: &str, stem: &str, suffix: &str) -> Result<PathBuf> {
        if !valid_name(stem)
            || stem.starts_with('.')
            || stem.contains(['/', '\\', ':'])
            || stem.trim() != stem
        {
            return Err("Ожидается имя файла без пути".into());
        }
        let base = self.root.join(dir);
        let path = base.join(format!("{stem}.{suffix}"));
        if base.is_symlink() || path.is_symlink() {
            return Err("Ссылки за пределы сессии недопустимы".into());
        }
        Ok(path)
    }
    pub fn files(&self, dir: &str, suffix: &str) -> Result<Vec<String>> {
        let mut files = HashSet::new();
        let base = self.root.join(dir);
        if base.is_symlink() {
            return Err("Каталог не должен быть ссылкой".into());
        }
        for e in fs::read_dir(base).map_err(err)? {
            let path = e.map_err(err)?.path();
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                && path.extension().is_some_and(|s| s == suffix)
                && path.is_file()
                && !path.is_symlink()
            {
                files.insert(stem.to_string());
            }
        }
        let mut names: Vec<_> = files.into_iter().collect();
        names.sort();
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audition_is_memory_only_then_commit_installs_just_the_borrowed_recordings() {
        let a = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
        let b = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
        let mut p = demo::study();
        for (i, t) in p.tracks.iter_mut().take(2).enumerate() {
            let s = Sample {
                key: unique(),
                name: format!("Образец {i}"),
                root_hz: 440.,
                looped: false,
                frames: 1024,
            };
            let signal = vec![7 + i as u8; 2048];
            fs::write(a.sample_path(&s).unwrap(), signal).unwrap();
            t.sample = Some(s);
        }
        let path = a.root.join("two.lada");
        atomic_output(&path, false, |f| a.bundle(&p, f)).unwrap();
        let same = a.inspect(&path).unwrap();
        same.install(&a, &same.project).unwrap();
        assert_eq!(a.files("samples", "pcm").unwrap().len(), 2);
        assert_eq!(same.project, p);
        let old = p.tracks[0].sample.as_ref().unwrap();
        let collision = b.sample_path(old).unwrap();
        fs::write(&collision, vec![42u8; 2048]).unwrap();
        let src = b.inspect(&path).unwrap();
        let used = src.project.tracks[0].sample.as_ref().unwrap();
        assert_ne!(old.key, used.key);
        assert_eq!(
            src.audio(&b, used).unwrap().as_ref(),
            a.audio(old).unwrap().as_ref()
        );
        assert_eq!(b.files("samples", "pcm").unwrap().len(), 1);
        let part = crate::parts::Part {
            track: src.project.tracks[0].id,
            from: None,
            to: None,
            at: None,
            snap: false,
        };
        let (candidate, _) = part.add(&Project::blank(), &src.project).unwrap();
        src.install(&b, &candidate).unwrap();
        src.install(&b, &candidate).unwrap();
        assert_eq!(b.files("samples", "pcm").unwrap().len(), 2);
        assert_eq!(fs::read(collision).unwrap(), vec![42u8; 2048]);
        assert_eq!(
            fs::read(b.sample_path(used).unwrap()).unwrap(),
            vec![7u8; 2048]
        );
        assert!(
            !b.sample_path(src.project.tracks[1].sample.as_ref().unwrap())
                .unwrap()
                .exists()
        );
        assert_eq!(b.read().unwrap().revision, 1);
        for w in [a, b] {
            fs::remove_dir_all(&w.root).unwrap();
        }
    }
    #[test]
    fn no_lost_update() {
        let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
        let mut jobs = vec![];
        for name in ["A", "B"] {
            let w = w.clone();
            jobs.push(std::thread::spawn(move || {
                w.update(1, name, "Смена", false, |p| {
                    let mut p = p.clone();
                    p.title = name.into();
                    Ok(p)
                })
            }));
        }
        assert_eq!(
            jobs.into_iter()
                .map(|j| j.join().unwrap())
                .filter(Result::is_ok)
                .count(),
            1
        );
        let d = w.read().unwrap();
        assert_eq!(d.revision, 2);
        let undo = w.undo(2, "A", false).unwrap();
        assert_eq!(undo.project, demo::study());
        let redo = w.undo(3, "B", true).unwrap();
        assert_eq!(redo.project, d.project);
        assert!(w.checkpoint(4, "../b").is_err());
        let file = w.checkpoint(4, "v1").unwrap();
        assert_eq!(w.unbundle(&file).unwrap(), d.project);
        assert!(w.checkpoint(4, "v1").is_err());
        fs::remove_dir_all(&w.root).unwrap();
    }
}
