//! Per-instance VST3 bridge. No shared active.json or application event loop.
//! The audio callback owns a separate handle, even while FL saves a document.
mod comparisons;
mod engine;
mod return_fx;
use super::*;
use comparisons::{Excerpt, Instrument};
use engine::{Clock, Command, Input, Options};
use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};

struct Session(std::path::PathBuf);
impl Drop for Session {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
struct Control {
    desk: Desktop,
    editor: engine::Editor,
    options: Options,
    changed: u64,
    excerpt: Option<Excerpt>,
    _session: Session,
}
struct Audio {
    mixer: realtime::Mixer,
    post: return_fx::Return,
    engine: engine::Engine,
    phase: f64,
    delay: [f32; 2],
    source: [f32; 512],
    cursor: usize,
}
impl Audio {
    // Non-transport tools in the existing editor (patch library, A/B etc.)
    // render at the standalone rate. Monitor them through the host, never by
    // opening a second audio device. The sequencer itself runs at host rate.
    fn monitor(&mut self, rate: f64, left: &mut [f32], right: &mut [f32]) {
        let ratio = 48000. / rate;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            while self.phase >= 1. {
                if self.cursor == self.source.len() {
                    self.mixer.fill(&mut self.source);
                    self.cursor = 0
                }
                self.delay = [self.source[self.cursor], self.source[self.cursor + 1]];
                self.cursor += 2;
                self.phase -= 1.;
            }
            if self.cursor == self.source.len() {
                self.mixer.fill(&mut self.source);
                self.cursor = 0
            }
            let b = self.phase as f32;
            *l += self.delay[0] * (1. - b) + self.source[self.cursor] * b;
            *r += self.delay[1] * (1. - b) + self.source[self.cursor + 1] * b;
            self.phase += ratio;
        }
    }
}
impl Control {
    fn create() -> Result<(Self, Audio)> {
        let path = std::env::temp_dir().join(format!("lada-vst3-{}", workspace::unique()));
        std::fs::DirBuilder::new()
            .create(&path)
            .map_err(|e| e.to_string())?;
        let temp = Session(path.clone());
        let w = Workspace::open_with(path, || {
            let mut p = Project::blank();
            p.title = crate::language::label("Новая партия").into();
            p.edo = 24;
            p.bpm = 140.;
            p.bars = 4;
            p.loop_end = p.length();
            p
        })?;
        let (player, mixer) = realtime::pair();
        let desk = Desktop::new(w, player)?;
        let options = Options::default();
        let (editor, engine) = engine::pair(desk.doc.project.clone(), options);
        Ok((
            Self {
                desk,
                editor,
                options,
                changed: 0,
                excerpt: None,
                _session: temp,
            },
            Audio {
                mixer,
                post: return_fx::Return::new(),
                engine,
                phase: 0.,
                delay: [0.; 2],
                source: [0.; 512],
                cursor: 512,
            },
        ))
    }
    fn publish(&mut self) {
        self.excerpt = None;
        self.editor.publish(&self.desk.doc.project, self.options);
        self.changed = self.changed.wrapping_add(1)
    }
    fn encode(&self) -> Result<String> {
        let mut data = Vec::new();
        self.desk.workspace.bundle(
            &crate::rack::snapshot(&self.desk.doc.project, false)?,
            &mut data,
        )?;
        Ok(format!(
            r#"{{"version":1,"options":{},"sheet":{}}}"#,
            serde_json::to_string(&self.options).map_err(|e| e.to_string())?,
            String::from_utf8(data).map_err(|e| e.to_string())?
        ))
    }
    fn restore(&mut self, bytes: &[u8]) -> Result<()> {
        if bytes.len() > 201 * 1024 * 1024 {
            return Err("Слишком большой проект".into());
        }
        let v: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if v["version"] != 1 {
            return Err("Неизвестный формат Lada Roll".into());
        }
        let options = parse::<Options>(&v["options"])?.check()?;
        let w = &self.desk.workspace;
        let archive =
            w.decode_bundle(&serde_json::to_vec(&v["sheet"]).map_err(|e| e.to_string())?)?;
        archive.install(w, &archive.project)?;
        let d = w.update(
            self.desk.doc.revision,
            "FL Studio",
            "Загружено из проекта",
            false,
            |_| Ok(archive.project),
        )?;
        self.desk.playing = false;
        self.desk.audition = None;
        self.desk.seek = 0;
        self.desk.doc = d;
        for t in &mut self.desk.doc.project.tracks {
            if let Some(ext) = &mut t.external {
                ext.live = crate::rack::native::Instance::connect(ext, self.desk.rack_rate)
                    .ok()
                    .map(|x| x.0);
            }
        }
        self.desk.modified = None;
        self.options = options;
        self.editor.entry.listen(0);
        let _ = self.desk.player.silence();
        self.publish();
        Ok(())
    }
    fn status(&self) -> Value {
        let status = &self.editor.status;
        json!({"options":self.options,"bpm":status.bpm.load(Relaxed) as f64/100.,
            "host":status.follows.load(Relaxed),"clipped":self.editor.clipped,"missing":self.editor.missing,
            "steals":status.steals.load(Relaxed),"warning":self.editor.warning})
    }
    fn preview_track(&self, id: u32) -> Result<u8> {
        let index = self
            .desk
            .doc
            .project
            .tracks
            .iter()
            .position(|t| t.id == id)
            .ok_or_else(|| format!("Нет дорожки #{id}"))?;
        let t = &self.desk.doc.project.tracks[index];
        if !t.has_synth() && t.external.is_none() {
            comparisons::check_channel(self.options, index)?;
        }
        Ok(index as u8)
    }
    fn host_bpm(&self) -> f64 {
        let raw = self.editor.status.bpm.load(Relaxed);
        if raw == 0 {
            self.desk.doc.project.bpm
        } else {
            raw as f64 / 100.
        }
    }
    fn request(&mut self, req: &Value) -> Result<Value> {
        let old = self.desk.doc.revision;
        let a = &req["args"];
        let method = req["method"].as_str().unwrap_or("");
        let mut result = match method {
            "vstOptions" => {
                let o = parse::<Options>(a)?.check()?;
                if o != self.options {
                    self.editor.entry.listen(0);
                    self.options = o;
                    self.publish();
                }
                self.status()
            }
            "vstPanic" => {
                self.editor.entry.listen(0);
                self.editor.status.panic.store(true, Release);
                let _ = self.desk.player.silence();
                Value::Null
            }
            "vstInfo" => self.status(),
            "vstTest" => {
                self.desk.doc.check(parse(&a["revision"])?)?;
                let track = self.preview_track(parse(&a["track"])?)?;
                let p = &self.desk.doc.project;
                let step = parse(&a["step"])?;
                let ticket = self
                    .editor
                    .test_tuning(p, step, track, a["measure"] == true)?;
                json!({"from":p.step_hz(step,0.),"to":p.step_hz(step+1,0.),
                    "cents":p.cents(step+1)-p.cents(step),"ticket":ticket})
            }
            "fiveNotes" => {
                // A tempo change can arrive between two editor polls.
                // Read the latest audio block before offering a timed bend.
                scale::choices(&self.desk.doc, a, Some(self.host_bpm()))?
            }
            "vstStep" => {
                let target = parse(&a["target"])?;
                let track = if target == 0 {
                    0
                } else {
                    self.preview_track(parse(&a["track"])?)?
                };
                self.editor.entry.listen_on(target, track);
                Value::Null
            }
            "finishExcerpt" => {
                if matches!(&self.excerpt, Some(Excerpt::Selection(info)) if info["key"] == a["key"])
                {
                    self.editor.finish_excerpt();
                    self.excerpt = None;
                }
                Value::Null
            }
            "scalePreview" => {
                self.desk.doc.check(parse(&a["revision"])?)?;
                let index = self.preview_track(parse(&a["track"])?)?;
                let (preview, ticks) = scale::preview(&self.desk.doc.project, a)?;
                self.editor.scale(&preview, ticks, index)?;
                Value::Null
            }
            "previewChord" => {
                let p = &self.desk.doc.project;
                let index = self.preview_track(parse(&a["track"])?)?;
                self.editor.chord(p, &chord::notes(p, a)?, index)?;
                Value::Null
            }
            "brush" => {
                let cents: f64 = parse(&a["cents"])?;
                if !(-6000.0..=4800.0).contains(&cents) {
                    return Err("Проверьте высоту ноты".into());
                }
                self.editor.command(Command::Brush(cents))?;
                Value::Null
            }
            "preview" if a["instrument"].is_null() => {
                let p = &self.desk.doc.project;
                let grid = if a["edo"].is_null() {
                    p.grid()
                } else {
                    crate::temperament::Grid::new(parse(&a["edo"])?, parse(&a["temperament"])?)?
                };
                let index = self
                    .preview_track(parse::<Option<u32>>(&a["track"])?.unwrap_or(p.tracks[0].id))?;
                self.editor.tap(
                    grid,
                    p.reference_hz,
                    parse(a)?,
                    index,
                    a["token"].as_u64().unwrap_or(0) as u32,
                    a["wheel"].as_f64().unwrap_or(0.),
                )?;
                Value::Null
            }
            "off" => {
                let token = parse(&a["token"])?;
                if matches!(self.excerpt, Some(Excerpt::Dialog(id)) if token == id) {
                    self.editor.finish_excerpt();
                    self.excerpt = None;
                } else {
                    self.editor.command(Command::Off(token))?;
                }
                self.desk.command(req)?
            }
            "tryTuning" => {
                self.desk.doc.check(parse(&a["revision"])?)?;
                let edits = parse(
                    &json!([{"op":"settings","edo":a["edo"],"temperament":a["temperament"],"keep_pitch":a["keep"]==true}]),
                )?;
                let original = &self.desk.doc.project;
                let mut other = crate::edit::edited(original, edits)?;
                other.loop_on = false;
                self.desk.player.silence()?;
                self.desk.playing = false;
                self.editor.audition(
                    original,
                    other,
                    self.options,
                    parse(&a["from"])?,
                    parse(&a["to"])?,
                )?;
                self.excerpt = None;
                Value::Null
            }
            "fivePlay" | "transport" if method == "fivePlay" || a["action"] == "audition" => {
                self.desk.doc.check(parse(&a["revision"])?)?;
                let original = &self.desk.doc.project;
                let (other, plan) = if method == "fivePlay" {
                    self.preview_track(parse(&a["selection"]["track"])?)?;
                    scale::phrase_preview(original, a, Some(parse(&a["host_bpm"])?))?
                } else {
                    let t: Transport = parse(a)?;
                    let plan = t.validate(original)?.ok_or("Проверьте фрагмент")?;
                    (original.clone(), plan)
                };
                let part = plan.passage;
                let first = part.alternate.then(|| plan.prepare(original.clone()));
                let other = plan.prepare(other);
                self.desk.player.silence()?;
                self.desk.playing = false;
                self.editor.audition_pair(
                    original,
                    other,
                    first,
                    self.options,
                    part.from,
                    part.to,
                )?;
                let mut info = json!(part);
                info["key"] = json!(workspace::unique());
                if part.alternate {
                    info["variant"] = false.into();
                }
                if !part.mix {
                    info["ids"] = json!(plan.ids);
                }
                let out = json!({"at":part.from,"playing":true,"audition":info,
                    "routing_warning":self.editor.preview_warning});
                info.as_object_mut().unwrap().remove("ids");
                self.excerpt = Some(Excerpt::Selection(info));
                out
            }
            "transport" => {
                let t: Transport = parse(a)?;
                self.desk.doc.check(t.revision)?;
                let position = self.editor.position();
                let start = t.at.unwrap_or(position);
                let at = if start >= self.desk.doc.project.length() {
                    0
                } else {
                    start
                };
                let active = self.editor.status.running.load(Acquire);
                let (cmd, is_playing, at) = match t.action {
                    Action::Stop => (Command::Stop(0), false, 0),
                    Action::Pause => (Command::Stop(position), false, position),
                    Action::Play => (Command::Start(at), true, at),
                    Action::Seek => (Command::Seek(at), active, at),
                    _ => return Err("Проверьте транспорт".into()),
                };
                self.desk.playing = false;
                self.desk.audition = None;
                self.excerpt = None;
                self.desk.player.silence()?;
                self.editor.command(cmd)?;
                json!({"at":at,"playing":is_playing})
            }
            "recordStart" => {
                self.desk.doc.check(parse(&a["revision"])?)?;
                let at: u32 = parse(&a["at"])?;
                self.editor.command(Command::Start(at))?;
                json!({"at":at,"playing":true,"lead_frames":0})
            }
            "poll" => {
                let mut v = self.desk.command(req)?;
                let target = if a["view"]["step_entry"] == true {
                    parse::<Option<u32>>(&a["entry"])?.unwrap_or_default()
                } else {
                    0
                };
                let track = a["view"]["track"]
                    .as_u64()
                    .and_then(|id| u32::try_from(id).ok());
                if target != 0
                    && let Some(index) = track.and_then(|id| self.preview_track(id).ok())
                {
                    self.editor.entry.listen_on(target, index);
                } else {
                    self.editor.entry.listen(0);
                }
                // A poll can overtake the response to the preceding score edit.
                // Keep those keys until this view has the up-to-date document.
                if v.get("state").is_none()
                    && let Some(batch) = self.editor.entry.drain()
                {
                    v["entry"] = json!(batch);
                }
                if target != 0 {
                    v["held_steps"] = json!(self.editor.entry.held_steps().collect::<Vec<_>>());
                }
                let s = &self.editor.status;
                if !self.desk.playing || s.follows.load(Relaxed) {
                    // A suspended host can receive many polls before the next
                    // process call. Keep Stop available for the queued piece.
                    let waiting = self.excerpt.is_some() && self.editor.awaiting_excerpt();
                    v["playing"] = json!(s.running.load(Acquire));
                    v["at"] = json!(self.editor.position());
                    v["lead_frames"] = json!(0);
                    if (waiting || s.excerpt.load(Acquire))
                        && let Some(source) = &self.excerpt
                    {
                        match source {
                            Excerpt::Selection(info) => {
                                if waiting {
                                    v["at"] = info["from"].clone();
                                    v["playing"] = true.into();
                                }
                                v["audition"] = info.clone();
                                if info.get("variant").is_some() && !waiting {
                                    v["audition"]["variant"] = json!(s.variant.load(Relaxed));
                                }
                            }
                            Excerpt::Dialog(_) => {
                                // A tool can audition a temporary score of a different length.
                                // Keep the main playhead parked during that comparison.
                                v["at"] = self.desk.seek.into();
                                v["playing"] = false.into();
                            }
                        }
                    }
                }
                v["plugin"] = self.status();
                if let Some((id, result)) = self.editor.take_reading() {
                    use engine::Reading;
                    let mut reading = match result {
                        Reading::Notes([from, to]) => {
                            json!({"state":"measured","from":from,"to":to})
                        }
                        Reading::Quiet => json!({"state":"quiet"}),
                        Reading::Unstable => json!({"state":"unstable"}),
                        Reading::Busy => json!({"state":"busy"}),
                        Reading::Unsupported => json!({"state":"unsupported"}),
                        Reading::Cancelled => json!({"state":"cancelled"}),
                    };
                    reading["ticket"] = id.into();
                    v["tuning_test"] = reading;
                }
                v
            }
            "midiDevices" => json!([]),
            "midiConnect" | "dawOpen" | "dawPlay" => {
                return Err("Используйте вход и выход VST3 в FL Studio".into());
            }
            _ => {
                let mut instrument = Instrument {
                    tempo: self.host_bpm(),
                    editor: &mut self.editor,
                    options: self.options,
                    excerpt: &mut self.excerpt,
                };
                self.desk.dispatch(req, &mut instrument)?
            }
        };
        if self.desk.doc.revision != old || matches!(method, "rackResume" | "rackConnect") {
            self.publish()
        }
        if method == "boot" {
            self.editor.entry.listen(0);
            result["plugin"] = self.status()
        }
        Ok(result)
    }
}
#[test]
fn previews_respect_channel_capacity_and_do_not_save_auditions() {
    let (mut c, _audio) = Control::create().unwrap();
    c.desk
        .doc
        .project
        .tracks
        .push(Track::new(8, "Response".into(), 1));
    c.desk.doc.project.next_track = 9;
    c.options.first = 16;
    c.options.routing = engine::Routing::Tracks;
    let revision = c.desk.doc.revision;
    let req = json!({"method":"scalePreview", "args":{"revision":revision,"track":8,"tonic":0,"scale":[0,7,10,14,20]}});
    assert!(c.request(&req).is_err());
    assert!(
        c.request(&json!({"method":"preview","args":{"track":8,"step":1}}))
            .is_err()
    );
    assert_eq!(c.preview_track(1).unwrap(), 0);
    assert!(c.preview_track(2).is_err());
    c.options.first = 15;
    let original = c.encode().unwrap();
    c.request(&req).unwrap();
    c.request(&json!({"method":"off","args":{"token":scale::TOKEN}}))
        .unwrap();
    assert_eq!(c.encode().unwrap(), original);
    assert_eq!(c.changed, 0);
}
fn cstr(s: String) -> *mut c_char {
    CString::new(s).map_or(ptr::null_mut(), CString::into_raw)
}
use std::ptr;
fn guarded<T: Default>(f: impl FnOnce() -> T) -> T {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_default()
}
// All FFI pointers are owned by the native component, never by the view.
// The native wrapper serializes Control calls and stops processing before free.
#[unsafe(no_mangle)]
unsafe extern "C" fn lr_new(out: *mut *mut Audio, path: *const c_char) -> *mut Control {
    guarded(|| {
        if !path.is_null() {
            let path = unsafe { CStr::from_ptr(path) }.to_string_lossy();
            let _ = crate::acoustic::PLUGIN_ASSETS
                .set(Path::new(path.as_ref()).join("assets/acoustic/bank.pcm"));
        }
        let Ok((c, a)) = Control::create() else {
            return ptr::null_mut();
        };
        unsafe { *out = Box::into_raw(Box::new(a)) };
        Box::into_raw(Box::new(c))
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn lr_drop(c: *mut Control, a: *mut Audio) {
    guarded(|| unsafe {
        if !a.is_null() {
            drop(Box::from_raw(a))
        }
        if !c.is_null() {
            drop(Box::from_raw(c))
        }
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn lr_free(s: *mut c_char) {
    if !s.is_null() {
        unsafe { drop(CString::from_raw(s)) }
    }
}
#[unsafe(no_mangle)]
extern "C" fn lr_html() -> *mut c_char {
    guarded(|| {
        cstr(
            html()
                .replacen("<body>", "<body class=\"vst\">", 1)
                .replacen(
                    "</style>",
                    concat!(include_str!("../../plugin/roll.css"), "</style>"),
                    1,
                )
                .replacen(
                    "</script>",
                    concat!("\n", include_str!("../../plugin/roll.js"), "\n</script>"),
                    1,
                ),
        )
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn lr_rpc(
    c: *mut Control,
    req: *const c_char,
    changed: *mut bool,
) -> *mut c_char {
    guarded(|| unsafe {
        let req: Value = serde_json::from_slice(CStr::from_ptr(req).to_bytes()).unwrap_or_default();
        let c = &mut *c;
        let rev = c.changed;
        let reply = match c.request(&req) {
            Ok(v) => json!({"id":req["id"],"value":v}),
            Err(err) => json!({"id":req["id"],"error":crate::language::diagnostic(&err)}),
        };
        *changed = rev != c.changed;
        cstr(reply.to_string())
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn lr_cancel_entry(c: *mut Control) {
    if let Some(control) = unsafe { c.as_mut() } {
        control.editor.entry.listen(0);
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn lr_save(c: *mut Control) -> *mut c_char {
    guarded(|| unsafe { (*c).encode().map_or(ptr::null_mut(), cstr) })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn lr_load(c: *mut Control, state: *const u8, len: usize) -> bool {
    guarded(|| unsafe { (*c).restore(std::slice::from_raw_parts(state, len)).is_ok() })
}
type Sink = extern "C" fn(*mut c_void, u32, u8, u8, u8, u8);
#[unsafe(no_mangle)]
unsafe extern "C" fn lr_rate(c: *mut Control, rate: f64) {
    guarded(|| unsafe {
        let c = &mut *c;
        if !(8000.0..=384000.).contains(&rate) || rate == c.desk.rack_rate {
            return;
        }
        c.desk.rack_rate = rate;
        for t in &mut c.desk.doc.project.tracks {
            if let Some(ext) = &mut t.external
                && let Some(live) = &ext.live
                && live.call(json!({"op":"setup","rate":rate})).is_err()
            {
                ext.live = None;
            }
        }
        c.publish()
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn lr_finish_mix(audio: *mut Audio, l: *mut f32, r: *mut f32, n: usize) {
    guarded(|| unsafe {
        (*audio).engine.finish_mix(
            std::slice::from_raw_parts_mut(l, n),
            std::slice::from_raw_parts_mut(r, n),
        )
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn lr_measure(
    audio: *mut Audio,
    l: *const f32,
    r: *const f32,
    n: usize,
    rate: f64,
    exclusive: bool,
) {
    guarded(|| unsafe {
        let a = &mut *audio;
        a.engine.measure(
            std::slice::from_raw_parts(l, n),
            std::slice::from_raw_parts(r, n),
            rate,
            exclusive,
        );
    });
}
#[unsafe(no_mangle)]
unsafe extern "C" fn lr_process(
    audio: *mut Audio,
    clock: *const Clock,
    l: *mut f32,
    r: *mut f32,
    n: usize,
    events: *const Input,
    count: usize,
    context: *mut c_void,
    sink: Sink,
    fx: u32,
) -> bool {
    guarded(|| unsafe {
        let a = &mut *audio;
        let left = std::slice::from_raw_parts_mut(l, n);
        let right = std::slice::from_raw_parts_mut(r, n);
        let clock = *clock;
        if !(1000.0..=2000000.).contains(&clock.rate) {
            return false;
        }
        let input = std::slice::from_raw_parts(events, count);
        a.post.start(fx, clock.reset != 0 || clock.bypass != 0);
        a.engine
            .process(clock, left, right, input, &mut |i, status, x, y, bend| {
                if !a.post.capture(i, status, x, y) {
                    sink(context, i, status, x, y, bend)
                }
            });
        if clock.offline != 0 {
            a.mixer.clear_monitor();
            a.phase = 0.;
            a.delay = [0.; 2];
            a.cursor = a.source.len();
        } else if clock.bypass == 0 {
            a.monitor(clock.rate, left, right)
        }
        true
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn lr_return(audio: *mut Audio, l: *mut f32, r: *mut f32, n: usize, rate: f64) {
    guarded(|| unsafe {
        (*audio).post.render(
            std::slice::from_raw_parts_mut(l, n),
            std::slice::from_raw_parts_mut(r, n),
            rate,
        )
    });
}
