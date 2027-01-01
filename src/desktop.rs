use crate::takes;
mod assembly;
mod chord;
#[cfg(test)]
mod excerpt_tests;
mod glide;
mod library;
#[cfg(feature = "plugin")]
pub mod plugin;
mod presets;
mod preview;
mod studio;
mod wave_keys;
use preview::PreviewOutput;
mod registers;
mod repeats;
mod scale;
mod shift;
mod typing;
use crate::{
    Result, analysis, bank,
    bridge::{self, Action, Transport},
    demo,
    export::{self, Format},
    music::*,
    realtime::{self, Player},
    synth::{self, Cache, Region, Render},
    wav,
    workspace::{self, Document, Workspace},
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::{
    io::{BufRead, Write},
    path::Path,
    time::{Instant, SystemTime},
};

pub fn html() -> String {
    include_str!("../ui/index.html")
        .replace(
            "/*STYLE*/",
            concat!(
                include_str!("../ui/style.css"),
                "\n",
                include_str!("../ui/manual.css"),
                "\n",
                include_str!("../ui/continuum.css"),
                "\n",
                include_str!("../ui/studio.css"),
                "\n",
                include_str!("../ui/wave.css"),
                "\n",
                include_str!("../ui/rift.css"),
                "\n",
                include_str!("../ui/workspace.css")
            ),
        )
        .replace(
            "/*EDITOR*/",
            &[
                crate::language::script().as_str(),
                include_str!("../ui/primitives.js"),
                include_str!("../ui/app.js"),
                include_str!("../ui/excerpt.js"),
                include_str!("../ui/roll.js"),
                include_str!("../ui/workspace.js"),
                include_str!("../ui/intervals.js"),
                include_str!("../ui/glide.js"),
                include_str!("../ui/modulation.js"),
                include_str!("../ui/continuum.js"),
                include_str!("../ui/ink-model.js"),
                include_str!("../ui/relief.js"),
                include_str!("../ui/sculpt.js"),
                include_str!("../ui/ink-scene.js"),
                include_str!("../ui/ink-input.js"),
                include_str!("../ui/piano.js"),
                include_str!("../ui/five-take.js"),
                include_str!("../ui/five.js"),
                include_str!("../ui/variations.js"),
                include_str!("../ui/next.js"),
                include_str!("../ui/typing.js"),
                include_str!("../ui/contour.js"),
                include_str!("../ui/panels.js"),
                include_str!("../ui/assembly.js"),
                include_str!("../ui/registers.js"),
                include_str!("../ui/presets.js"),
                include_str!("../ui/commands.js"),
                include_str!("../ui/chat.js"),
                include_str!("../ui/export.js"),
                include_str!("../ui/balance.js"),
                include_str!("../ui/listening.js"),
                include_str!("../ui/duplex.js"),
                include_str!("../ui/manual.js"),
                include_str!("../ui/guide.js"),
                include_str!("../ui/collection.js"),
                include_str!("../ui/daw.js"),
                include_str!("../ui/mixer.js"),
                include_str!("../ui/expression.js"),
                include_str!("../ui/voice.js"),
                include_str!("../ui/studio.js"),
                include_str!("../ui/wave-desk.js"),
                include_str!("../ui/wave-keys.js"),
                include_str!("../ui/wave-interval.js"),
                include_str!("../ui/wave-library.js"),
                include_str!("../ui/wave-review.js"),
                include_str!("../ui/wave.js"),
                include_str!("../ui/rift-stage.js"),
                include_str!("../ui/rift-perform.js"),
                include_str!("../ui/rift.js"),
                include_str!("../ui/channel-fx.js"),
                include_str!("../ui/rack.js"),
                include_str!("../ui/transcribe.js"),
                include_str!("../ui/arrange.js"),
                include_str!("../ui/counterline.js"),
                include_str!("../ui/motif.js"),
                include_str!("../ui/repeats.js"),
                include_str!("../ui/shift.js"),
                include_str!("../ui/morph.js"),
                include_str!("../ui/automation.js"),
                include_str!("../ui/keyboard.js"),
                include_str!("../ui/octave.js"),
                include_str!("../ui/record.js"),
                include_str!("../ui/miditime.js"),
                include_str!("../ui/tempo.js"),
                include_str!("../ui/scala.js"),
            ]
            .join("\n"),
        )
}
fn parse<T: DeserializeOwned>(v: &Value) -> Result<T> {
    serde_json::from_value(v.clone()).map_err(|e| e.to_string())
}
fn file(req: &Value) -> Result<&Path> {
    req["path"]
        .as_str()
        .map(Path::new)
        .ok_or("Выберите файл".into())
}

struct Excerpt {
    part: bridge::Passage,
    home: u32,
    key: String,
    ids: Vec<u32>,
}

pub struct Desktop {
    _lease: Option<std::fs::File>,
    workspace: Workspace,
    doc: Document,
    player: Player,
    monitor: crate::monitor::Settings,
    cache: Cache,
    rack_rate: f64,
    modified: Option<(SystemTime, u64)>,
    last_poll: Instant,
    client_check: Option<Instant>,
    seek: u32,
    playing: bool,
    audition: Option<Excerpt>,
    started: Instant,
    review_stamp: Option<SystemTime>,
    inbox_stamp: Option<SystemTime>,
    inbox: Vec<String>,
    review_id: String,
    last_transport: String,
    job: Option<crate::bounce::Job>,
    levels: Option<crate::mix::Job>,
    duplex: crate::sound_live::Hub,
    listening: Option<crate::listening::Session>,
    clip: Option<synth::Audio>,
    scan: Option<crate::transcribe::Scan>,
    archive: Option<workspace::Archive>,
    comp: Option<takes::assembly::Session>,
    registers: Option<registers::Session>,
    port: crate::outgoing::Hub,
}
impl Desktop {
    fn new(workspace: Workspace, player: Player) -> Result<Self> {
        let modified = workspace.modified().ok();
        let doc = workspace.read()?;
        let monitor = crate::monitor::Settings::load(&workspace);
        player.set_monitor(monitor);
        let inbox_stamp = std::fs::metadata(workspace.root.join("inbox"))
            .and_then(|m| m.modified())
            .ok();
        let inbox = workspace.files("inbox", "wav")?;
        Ok(Self {
            clip: None,
            scan: None,
            archive: None,
            comp: None,
            registers: None,
            port: Default::default(),
            inbox_stamp,
            inbox,
            _lease: bridge::editor_lease(&workspace),
            workspace,
            doc,
            player,
            monitor,
            cache: Cache::default(),
            rack_rate: 48000.,
            modified,
            last_poll: Instant::now(),
            client_check: None,
            seek: 0,
            playing: false,
            audition: None,
            started: Instant::now(),
            review_stamp: None,
            review_id: String::new(),
            last_transport: String::new(),
            job: None,
            levels: None,
            duplex: Default::default(),
            listening: None,
        })
    }
    fn state(&self) -> Value {
        let d = &self.doc;
        let mut project = serde_json::to_value(&d.project).expect("score");
        for (i, t) in d.project.tracks.iter().enumerate() {
            if let Some(unit) = &t.external {
                let target = &mut project["tracks"][i]["external"];
                target.as_object_mut().unwrap().remove("data");
                target["connected"] = json!(unit.live.is_some());
                target["stored"] = json!(!unit.data.is_empty());
                target["track_pitch"] = json!(unit.live.as_ref().is_some_and(|x| x.track_pitch()));
            }
        }
        json!({"revision":d.revision,"can_undo":!d.undo.is_empty(),"can_redo":!d.redo.is_empty(),
            "by":d.author,"label":d.label,"p":project,
            "supports_variations":crate::five::supports_variations(d.project.grid()),
            "supports_neighbors":crate::five::supports_neighbors(&d.project),
            "octave":crate::keyboard::Octave::new(d.project.grid(),d.project.tonic,&d.project.scale),
            "piano":crate::piano::get(&self.workspace,d.project.edo,d.project.tonic,&d.project.scale,None).ok(),
            "tuning":d.project.grid().table(d.project.reference_hz).ok()})
    }
    fn play(&mut self, at: u32) -> Result<()> {
        self.play_at(at, 0)
    }
    fn play_at(&mut self, at: u32, count_bars: u8) -> Result<()> {
        self.listening = None;
        self.port.stop(&mut self.player)?;
        if self.archive.is_some() {
            self.player.off(library::TOKEN)?;
        }
        if self.player.mix_status().0 {
            self.player.off(crate::mix::TOKEN)?;
        }
        let p = &self.doc.project;
        let mut at = if at >= p.length() { 0 } else { at };
        if p.loop_on && at >= p.loop_end {
            at = p.loop_start;
        }
        let render = Render::new(
            p,
            Region {
                from: at,
                looping: true,
                ..Default::default()
            },
            &mut self.cache,
            &|s| self.workspace.audio(s),
        )?;
        self.player
            .monitored(render, crate::monitor::Cue::new(p, at, count_bars))?;
        self.audition = None;
        self.playing = true;
        self.seek = at;
        self.started = Instant::now();
        Ok(())
    }
    fn audition(&mut self, p: Project, plan: bridge::AuditionPlan) -> Result<()> {
        let part = plan.passage;
        let region = Region {
            from: part.from,
            to: Some(part.to),
            looping: part.repeat,
            track: (!part.mix).then_some(part.track),
        };
        let mut render = |project| {
            Render::new(&plan.prepare(project), region, &mut self.cache, &|s| {
                self.workspace.audio(s)
            })
        };
        let changed = render(p)?;
        let r = if part.alternate {
            let mut original = render(self.doc.project.clone())?;
            original.alternate_with(changed)?;
            original
        } else {
            changed
        };
        let home = self.audition.as_ref().map_or(self.seek, |a| a.home);
        self.port.stop(&mut self.player)?;
        self.listening = None;
        self.player.silence()?;
        self.player.play(r)?;
        self.audition = Some(Excerpt {
            part,
            home,
            key: crate::workspace::unique(),
            ids: if part.mix {
                vec![]
            } else {
                plan.ids.into_iter().collect()
            },
        });
        self.playing = true;
        self.seek = part.from;
        self.started = Instant::now();
        Ok(())
    }
    fn audition_view(&self, known: &Value) -> Value {
        let Some(a) = &self.audition else {
            return Value::Null;
        };
        let mut info = json!(a.part);
        info["key"] = json!(a.key);
        if a.part.alternate {
            let same = known.as_str() == Some(a.key.as_str());
            info["variant"] = json!(same && self.player.variant());
        }
        // The highlight set can exceed half a megabyte. Only the local
        // window gets it, once, on seeing a new solo performance.
        if !a.part.mix && known.as_str() != Some(a.key.as_str()) {
            info["ids"] = json!(a.ids);
        }
        info
    }
    fn transport(&mut self, t: Transport) -> Result<()> {
        self.doc.check(t.revision)?;
        match t.action {
            Action::Audition => {
                let part = t
                    .validate(&self.doc.project)?
                    .ok_or("Проверьте выделение")?;
                self.audition(self.doc.project.clone(), part)?;
            }
            Action::Play => self.play(t.at.unwrap_or(self.seek))?,
            Action::Seek => {
                if self.audition.take().is_some() {
                    self.player.stop()?;
                    self.playing = false;
                }
                self.seek = t.at.unwrap_or(0).min(self.doc.project.length() - 1);
                if self.playing {
                    self.play(self.seek)?;
                }
            }
            Action::Stop | Action::Pause => {
                self.port.stop(&mut self.player)?;
                let part = self.audition.take();
                if matches!(t.action, Action::Stop) {
                    self.listening = None;
                    self.seek = 0;
                    self.player.silence()?;
                } else {
                    if let Some(session) = &self.listening {
                        session.pause();
                    }
                    if let Some(a) = part {
                        self.seek = a.home;
                    } else if self.playing {
                        self.seek = self.player.tick();
                    }
                    self.player.stop()?;
                }
                self.playing = false;
            }
        }
        Ok(())
    }
    fn changed(&mut self, mut doc: Document) -> Result<Value> {
        crate::rack::attach(&mut doc.project, &self.doc.project);
        let changed = doc.revision != self.doc.revision;
        self.doc = doc;
        self.modified = None;
        if changed {
            self.listening = None;
            self.comp = None;
            if self.registers.take().is_some() {
                self.player.off(registers::TOKEN)?;
            }
            self.port.close(&mut self.player)?;
            self.levels = None;
            if self.player.mix_status().0 {
                self.player.off(crate::mix::TOKEN)?;
            }
            if let Some(a) = self.audition.take() {
                self.player.stop()?;
                if self.playing {
                    self.seek = a.home;
                }
                self.playing = false;
            }
            self.seek = self.seek.min(self.doc.project.length() - 1);
            if self.playing {
                self.play(self.player.tick())?;
            }
        }
        Ok(self.state())
    }
    fn poll(&mut self, known: u64, view: &Value) -> Result<Value> {
        self.player.clean();
        let mut incoming = None;
        let regular =
            self.last_poll.elapsed().as_millis() > 145 || view["complete_selection"] == true;
        if regular {
            self.last_poll = Instant::now();
            let stamp = self.workspace.modified()?;
            if self.modified != Some(stamp) {
                let d = self.workspace.read()?;
                if d.revision != self.doc.revision {
                    self.changed(d)?;
                }
                self.modified = Some(stamp);
            }
            if let Some((id, t)) = bridge::receive(&self.workspace, self.doc.revision)
                && !(matches!(t.action, Action::Audition) && view["recording"] == true)
            {
                self.transport(t)?;
                self.last_transport = id;
            }
            let stamp = std::fs::metadata(self.workspace.root.join("review.json"))
                .and_then(|m| m.modified())
                .ok();
            if self.review_stamp != stamp {
                self.review_stamp = stamp;
                let review = takes::read(&self.workspace)?;
                self.review_id = if review.status == "proposed" {
                    review.id
                } else {
                    String::new()
                };
            }
            let stamp = std::fs::metadata(self.workspace.root.join("inbox"))
                .and_then(|m| m.modified())
                .ok();
            if self.inbox_stamp != stamp {
                let names = self.workspace.files("inbox", "wav")?;
                let added: Vec<_> = names
                    .iter()
                    .filter(|n| self.inbox.binary_search(n).is_err())
                    .collect();
                if names != self.inbox {
                    incoming = Some(json!({"all":names,"added":added}));
                }
                self.inbox = names;
                self.inbox_stamp = stamp;
            }
        }
        if self.playing && self.started.elapsed().as_millis() > 28 {
            self.seek = self.player.tick();
            if !self.player.playing() {
                self.playing = false;
                self.seek = self.audition.as_ref().map_or(0, |a| a.home);
            }
        }
        if !self.playing {
            self.audition = None;
        }
        let audition = self.audition.as_ref().map(|a| a.part);
        let mut out = json!({"at":self.seek,"playing":self.playing,"lead_frames":if self.playing{self.player.lead_frames()}else{0},"peaks":self.player.peaks(),"review":self.review_id});
        out["audition"] = self.audition_view(&view["audition_key"]);
        if self
            .client_check
            .is_none_or(|t| t.elapsed().as_millis() >= 1000)
        {
            self.client_check = Some(Instant::now());
            out["clients"] = crate::mcp::clients(&self.workspace);
            out["invitations"] = self.duplex.pending(&self.workspace);
        }
        out["duplex"] = self.duplex.status();
        if regular {
            out["return_take"] = self.duplex.last_recording();
        }
        // A 50k-note selection crosses WebKit only on a studio request.
        // The small head is sufficient for ordinary UI polls.
        if regular {
            let count = view["selected"].as_array().map_or(0, Vec::len) as u64;
            if known == self.doc.revision && view["selected_count"].as_u64().unwrap_or(0) > count {
                if self.workspace.root.join("inspect.json").is_file() {
                    out["get_selection"] = json!(true);
                }
            } else {
                bridge::respond(&self.workspace, || {
                    let mut view = if known == self.doc.revision {
                        view.clone()
                    } else {
                        Value::Null
                    };
                    if let Some(fields) = view.as_object_mut() {
                        fields.remove("complete_selection");
                        fields.remove("audition_key");
                    }
                    json!({"revision":self.doc.revision,"at":self.seek,
                        "playing":self.playing,"audition":audition,"last_transport":self.last_transport,"view":view})
                })?;
            }
        }
        if let Some(inbox) = incoming {
            out["inbox"] = inbox;
        }
        if view["daw"] == true {
            out["daw"] = self.port.report();
        }
        if let Some(session) = &mut self.listening
            && view["listening"].as_u64() == Some(session.id as u64)
        {
            out["listening"] = session.poll(&mut self.player);
        }
        if view["mixer"] == true {
            let (playing, tick, peaks) = self.player.mix_status();
            out["mix"] = json!({"playing":playing,"at":tick,"peaks":&peaks[..self.doc.project.tracks.len()]});
        }
        if let Some(job) = &mut self.levels {
            let result = job.poll();
            if result["done"] == true {
                self.levels = None;
            }
            out["levels"] = result;
        }
        if known != self.doc.revision {
            out["state"] = self.state();
        }
        if let Some(job) = &self.job {
            out["job"] = if job.active() {
                job.status()
            } else {
                self.job.take().unwrap().finish()
            };
        }
        Ok(out)
    }
    fn command(&mut self, req: &Value) -> Result<Value> {
        self.dispatch(req, &mut preview::Bank)
    }
    fn dispatch(&mut self, req: &Value, out: &mut dyn PreviewOutput) -> Result<Value> {
        let a = &req["args"];
        let rev = || parse::<u64>(&a["revision"]);
        let track = || parse::<u32>(&a["track"]);
        let w = &self.workspace;
        let method = req["method"].as_str().unwrap_or("");
        match method {
            "boot" => Ok(
                json!({"state":self.state(),"bank":bank::catalog(),"root":w.root,"ppq":PPQ,"monitor":self.monitor,
                "binary":std::env::current_exe().ok(),"version":env!("CARGO_PKG_VERSION")}),
            ),
            "ready" => Ok(json!(true)),
            "rackList" | "rackPlan" | "rackConnect" | "rackResume" | "rackRemove" | "rackStore"
            | "rackShow" | "rackInfo" | "rackCopy" | "rackSound" => self.rack_action(method, a),
            "riftFit" => {
                self.doc.check(rev()?)?;
                let ids = parse::<Option<Vec<u32>>>(&a["ids"])?;
                let profile = crate::rift::Profile::from_track(
                    &self.doc.project,
                    parse(&a["track"])?,
                    ids.as_deref(),
                )?;
                crate::rift::fit_reply(&profile, a)
            }
            "soundDrop" => crate::device::Program::dropped(
                a["text"].as_str().unwrap_or_default(),
                parse(&a["kind"])?,
            ),
            "riftList" => Ok(crate::rift::library()),
            "riftBorrow" => crate::rift::borrow(a),
            "riftSimilar" => crate::rift::similar::reply(a),
            "riftDirection" => crate::rift::variation(a),
            "riftGesture" => crate::rift::performance(a),
            "waveList" => Ok(
                json!({"presets":crate::wave::catalog(),"intervals":crate::wave::intervals(),"shapes":crate::wave::SHAPES,"init":crate::wave::Patch::default(),"strip":crate::effects::Strip::default()}),
            ),
            "eqCurve" => {
                let fx: crate::effects::Strip = parse(&a["settings"])?;
                fx.check()?;
                Ok(json!(fx.response(self.rack_rate as f32)))
            }
            "riftBytes" => Ok(json!(crate::rift::from_base64(
                a["wav"].as_str().unwrap_or_default()
            )?)),
            "riftFile" => {
                let bytes = workspace::read_limit(file(req)?, wav::MAX_BYTES as u64)?;
                Ok(json!(crate::rift::from_wav(&bytes)?))
            }
            "waveFile" => {
                let data = workspace::read_limit(file(req)?, wav::MAX_BYTES as u64)?;
                let table = crate::wave::Table::read(&data, parse(&a["cycle"])?)?;
                Ok(json!({"frames":table.frames(),"data":table}))
            }
            "waveShape" | "waveFrames" => {
                let patch: crate::wave::Patch = parse(&a["patch"])?;
                patch.check()?;
                if method == "waveFrames" {
                    Ok(json!(patch.frame_previews()))
                } else {
                    Ok(json!(patch.waveforms()))
                }
            }
            "waveKey" | "waveKeyUp" | "waveQuiet" | "waveSweep" | "waveGlides" => {
                self.wave_key(method, a, out.bpm())
            }
            "hearSound" => self.hear_sound(a, out),
            "duplexStart" => {
                self.duplex
                    .start(w, &mut self.player, a["id"].as_str().unwrap_or_default())
            }
            "duplexRecord" => self.duplex.record(w, a),
            "duplexStop" => {
                self.duplex.stop();
                Ok(self.duplex.last_recording())
            }
            "duplexVolume" => {
                self.duplex
                    .volume(a["id"].as_str().unwrap_or_default(), parse(&a["value"])?)?;
                Ok(Value::Null)
            }
            "duplexInfo" => Ok(
                json!({"active":self.duplex.status(),"pending":self.duplex.pending(w),"recent":self.duplex.last_recording()}),
            ),
            "contrast" => {
                self.doc.check(rev()?)?;
                let info = crate::listening::overview(
                    &self.doc.project,
                    parse(&a["target"])?,
                    parse(&a["track"])?,
                )?;
                Ok(json!(info))
            }
            "listenStart" => {
                self.doc.check(rev()?)?;
                self.listening = None;
                let session = crate::listening::Session::spawn(
                    w,
                    self.doc.project.clone(),
                    parse(&a["request"])?,
                )?;
                if self.playing {
                    self.seek = self.player.tick().min(self.doc.project.length() - 1);
                }
                self.port.stop(&mut self.player)?;
                self.player.silence()?;
                self.playing = false;
                self.listening = Some(session);
                Ok(Value::Null)
            }
            "listenControl" => {
                self.doc.check(rev()?)?;
                let id = parse::<u32>(&a["id"])?;
                self.listening
                    .as_ref()
                    .filter(|s| s.id == id)
                    .ok_or("Сравнение остановлено")?
                    .control(parse(&a["control"])?)
            }
            "listenApply" => {
                let revision = rev()?;
                self.doc.check(revision)?;
                let id = parse::<u32>(&a["id"])?;
                let version = self
                    .listening
                    .as_ref()
                    .filter(|s| s.id == id)
                    .ok_or("Сравнение остановлено")?
                    .variation()?;
                let d = w.update(
                    revision,
                    "Вы",
                    "Интонация фразы",
                    false,
                    |_| Ok(version.clone()),
                )?;
                self.changed(d)
            }
            "listenClose" => {
                let id = parse::<u32>(&a["id"])?;
                if self.listening.as_ref().is_some_and(|s| s.id == id) {
                    self.listening = None;
                }
                Ok(Value::Null)
            }
            "guide" => {
                let english = a["language"]
                    .as_str()
                    .map_or_else(crate::language::english, |lang| lang == "en");
                Ok(if a["withIndex"] == true {
                    crate::guide::reader(english)
                } else {
                    crate::guide::books(english)
                })
            }
            "guideImage" => crate::guide::illustration(a["id"].as_str().unwrap_or_default())
                .map(Value::String)
                .ok_or_else(|| "Иллюстрация не найдена".into()),
            "piano" => {
                let p = &self.doc.project;
                let edo: i32 = parse(&a["edo"])?;
                let (tonic, scale) = if edo == p.edo {
                    (p.tonic, p.scale.as_slice())
                } else {
                    (0, &[][..])
                };
                let config = parse(&a["layout"])?;
                Ok(json!(crate::piano::get(w, edo, tonic, scale, config)?))
            }
            "monitor" => {
                let config: crate::monitor::Settings = parse(a)?;
                config.save(w)?;
                self.player.set_monitor(config);
                self.monitor = config;
                Ok(json!(config))
            }
            "recordStart" => {
                self.doc.check(rev()?)?;
                let at = parse::<u32>(&a["at"])?;
                self.play_at(at, self.monitor.count_bars)?;
                Ok(json!({"at":self.seek,"playing":true,"lead_frames":self.player.lead_frames()}))
            }
            "keyboard" => {
                let p = &self.doc.project;
                let edo: i32 = parse(&a["edo"])?;
                if edo != p.edo {
                    return Err("Строй изменился".into());
                }
                Ok(json!(crate::keyboard::get(w, p, parse(&a["layout"])?)?))
            }
            "poll" => self.poll(rev()?, &a["view"]),
            "refresh" => {
                let d = w.read()?;
                self.changed(d)
            }
            "edit" => {
                let d = w.edit_from(parse(a)?, "Вы", Some(&self.doc))?;
                self.changed(d)
            }
            "undo" => {
                let d = w.undo_from(rev()?, "Вы", a["redo"] == true, Some(&self.doc))?;
                self.changed(d)
            }
            "etudes" => Ok(json!(crate::etudes::catalog())),
            "typePhrase" => self.type_phrase(out, a),
            "hearTempo" => {
                self.doc.check(rev()?)?;
                let old = &self.doc.project;
                let change: Option<crate::tempo::Change> = parse(&a["change"])?;
                let edited = change
                    .map(|c| crate::edit::edited(old, vec![crate::edit::Edit::Tempo(c)]))
                    .transpose()?;
                let p = edited.as_ref().unwrap_or(old);
                let from: u32 = parse(&a["from"])?;
                let to = parse::<u32>(&a["to"])?.min(p.after(from, 30.));
                let r = Render::new(
                    p,
                    Region {
                        from,
                        to: Some(to),
                        ..Default::default()
                    },
                    &mut self.cache,
                    &|s| w.audio(s),
                )?;
                self.player.off(9812)?;
                self.player.preview(r, 9812)?;
                Ok(json!({"from":from,"to":to,"seconds":p.seconds_between(from,to)}))
            }
            "hearSection" => {
                self.doc.check(rev()?)?;
                let p = &self.doc.project;
                let first: u32 = parse(&a["first"])?;
                let bars: u32 = parse(&a["bars"])?;
                if !(1..=p.bars).contains(&first) || !(1..=p.bars + 1 - first).contains(&bars) {
                    return Err("Выберите такты в пределах проекта".into());
                }
                let unit = p.beats_per_bar * PPQ;
                let from = (first - 1) * unit;
                out.play(
                    self,
                    p.clone(),
                    Region {
                        from,
                        to: Some(from + bars * unit),
                        ..Default::default()
                    },
                    9810,
                )
            }
            "hearEtude" => {
                let mut p = crate::etudes::project(parse(&a["edo"])?)?;
                if a["compare"] == true {
                    p = crate::edit::edited(&p, parse(&json!([{"op":"settings","edo":12}]))?)?;
                }
                out.play(self, p, Region::default(), 9805)
            }
            "new" | "demo" | "etude" => {
                let d = w.update(rev()?, "Вы", "Смена проекта", false, |_| {
                    if method == "etude" {
                        return crate::etudes::project(parse(&a["edo"])?);
                    }
                    if method == "demo" && a["rift"] == true {
                        return demo::radio();
                    }
                    if method == "demo" && a["window"] == true {
                        return crate::showpiece::score();
                    }
                    Ok(if method == "demo" {
                        if a["wave"] == true {
                            demo::wave()
                        } else if a["acoustic"] == true {
                            demo::chamber()
                        } else {
                            demo::study()
                        }
                    } else {
                        let mut p = Project::blank();
                        if a["wave"] == true {
                            let v = crate::wave::preset(1)?;
                            p.tracks[0].wave = Some(v.patch);
                            p.tracks[0].patch_name = Some(v.name);
                        }
                        p
                    })
                })?;
                self.playing = false;
                self.player.silence()?;
                self.seek = 0;
                self.changed(d)
            }
            "tuning" => {
                crate::temperament::Grid::new(parse(&a["edo"])?, parse(&a["temperament"])?)?
                    .table(self.doc.project.reference_hz)
            }
            "tryTuning" => {
                self.doc.check(rev()?)?;
                let edo: i32 = parse(&a["edo"])?;
                let edits = serde_json::from_value(
                    json!([{"op":"settings","edo":edo,"temperament":a["temperament"],"keep_pitch":a["keep"]==true}]),
                )
                .map_err(|e| e.to_string())?;
                let p = crate::edit::edited(&self.doc.project, edits)?;
                let from: u32 = parse(&a["from"])?;
                let to: u32 = parse(&a["to"])?;
                let render = Render::new(
                    &p,
                    Region {
                        from,
                        to: Some(to),
                        ..Default::default()
                    },
                    &mut self.cache,
                    &|s| w.audio(s),
                )?;
                self.player.play(render)?;
                self.audition = None;
                self.seek = from;
                self.playing = true;
                self.started = Instant::now();
                Ok(Value::Null)
            }
            "riftLibrary" | "riftRecall" | "riftStore" | "waveLibrary" | "waveRecall"
            | "waveStore" | "presetList" | "presetArchive" | "presetSave" | "presetApply" => {
                self.preset_command(method, a)
            }
            "favorites" | "waveFavorites" | "riftFavorites" => {
                let rift = method == "riftFavorites";
                let wave = method == "waveFavorites";
                let path = w.root.join(if rift {
                    "rift-favorites.json"
                } else if wave {
                    "wave-favorites.json"
                } else {
                    "favorites.json"
                });
                if path.is_symlink() {
                    return Err("Проверьте файл избранного".into());
                }
                if let Some(values) = a.get("values") {
                    let mut list: Vec<u16> = parse(values)?;
                    list.retain(|i| {
                        if rift {
                            (1..=crate::rift::COUNT).contains(i)
                        } else if wave {
                            (1..=crate::wave::COUNT).contains(i)
                        } else {
                            bank::valid(*i)
                        }
                    });
                    list.sort_unstable();
                    list.dedup();
                    workspace::atomic_write(&path, |out| {
                        serde_json::to_writer(out, &list).map_err(|e| e.to_string())
                    })?;
                    Ok(json!(list))
                } else if path.exists() {
                    let list: Vec<u16> =
                        serde_json::from_slice(&workspace::read_limit(&path, 8192)?)
                            .map_err(|e| e.to_string())?;
                    Ok(json!(list))
                } else {
                    Ok(json!([]))
                }
            }
            "finishExcerpt" => {
                if self.audition.as_ref().is_some_and(|s| s.key == a["key"]) {
                    self.transport(parse(
                        &json!({"action":"pause","revision":self.doc.revision}),
                    )?)?;
                }
                Ok(Value::Null)
            }
            "transport" | "fivePlay" => {
                if method == "fivePlay" {
                    self.doc.check(rev()?)?;
                    let (p, plan) = scale::phrase_preview(&self.doc.project, a, None)?;
                    self.audition(p, plan)?;
                } else {
                    self.transport(parse(a)?)?;
                }
                Ok(
                    json!({"at":self.seek,"playing":self.playing,"audition":self.audition_view(&Value::Null)}),
                )
            }
            "scaleFile" | "scaleFit" => {
                self.doc.check(rev()?)?;
                let path = if method == "scaleFile" {
                    Some(file(req)?)
                } else {
                    None
                };
                let data = if let Some(source) = path {
                    workspace::read_limit(source, crate::scala::MAX_SCL_BYTES)?
                } else {
                    a["scl"]
                        .as_str()
                        .ok_or("Передайте текст .scl")?
                        .as_bytes()
                        .to_vec()
                };
                let scale = crate::scala::Scale::parse(&data)?;
                let mut report = scale.report(&self.doc.project, parse(&a["edo"])?)?;
                if let Some(path) = path {
                    report["name"] = json!(path.file_name().unwrap_or_default().to_string_lossy());
                    // Pass only pitch data back for subsequent grid comparisons.
                    let mut numeric = format!("Lada\n{}\n", scale.cents.len());
                    for &c in scale.cents.iter().skip(1) {
                        numeric.push_str(&format!("{c:.14}\n"));
                    }
                    numeric.push_str("2/1\n");
                    report["scl"] = json!(numeric);
                }
                Ok(report)
            }
            "fiveNotes" => scale::choices(&self.doc, a, None),
            "fiveTake" => scale::try_phrase(self, out, a),
            "scalePreview" => {
                self.doc.check(rev()?)?;
                let (p, len) = scale::preview(&self.doc.project, a)?;
                let r = Render::new(
                    &p,
                    Region {
                        to: Some(len),
                        ..Default::default()
                    },
                    &mut self.cache,
                    &|s| w.audio(s),
                )?;
                self.player.off(scale::TOKEN)?;
                self.player.preview(r, scale::TOKEN)?;
                Ok(Value::Null)
            }
            "glidePlan" | "glidePlay" => self.glide(out, method, a),
            "shiftPlan" | "shiftPlay" => self.shift(out, method, a),
            "repeatPlan" | "repeatPlay" | "repeatPick" => self.repeats(out, method, a),
            "motif" => {
                self.doc.check(rev()?)?;
                let plan: crate::motif::Plan = parse(&a["motif"])?;
                plan.compare(&self.doc.project)
            }
            "hearMotif" => {
                self.doc.check(rev()?)?;
                let plan: crate::motif::Plan = parse(&a["motif"])?;
                let mix = a["mix"] == true;
                let (p, start, end) =
                    plan.preview(&self.doc.project, a["original"] == true, mix)?;
                let from = parse::<Option<u32>>(&a["from"])?
                    .unwrap_or(start)
                    .clamp(start, end - 1);
                let to = out.after(&p, from, 12.).min(end);
                out.play(
                    self,
                    p,
                    Region {
                        from,
                        to: Some(to),
                        track: (!mix).then_some(plan.track),
                        looping: false,
                    },
                    9813,
                )
            }
            "counterline" => {
                let q: crate::counterline::Request = parse(a)?;
                self.doc.check(q.revision)?;
                crate::counterline::compare(&self.doc.project, &q.melody, true)
            }
            "hearCounterline" => {
                self.doc.check(rev()?)?;
                let plan: crate::counterline::Plan = parse(&a["melody"])?;
                let current = &self.doc.project;
                let dest = plan.destination.unwrap_or(current.next_track);
                let lead = plan.track;
                let selected: Option<std::collections::HashSet<_>> =
                    plan.ids.as_ref().map(|ids| ids.iter().copied().collect());
                let mut p =
                    crate::edit::edited(current, vec![crate::edit::Edit::Counterline(plan)])?;
                let part: Vec<_> = p
                    .track(dest)?
                    .notes
                    .iter()
                    .filter(|n| n.id >= current.next_note)
                    .collect();
                let first = part.first().ok_or("Нет второго голоса")?.start;
                let end = part.last().unwrap().end();
                let from = parse::<Option<u32>>(&a["from"])?
                    .unwrap_or(first)
                    .clamp(first, end - 1);
                let to = out.after(&p, from, 12.).min(end);
                if a["mode"] != "mix" {
                    for t in &mut p.tracks {
                        t.solo = false;
                        if t.id == dest {
                            t.mute = false;
                            t.notes.retain(|n| n.id >= current.next_note);
                        } else if t.id == lead && a["mode"] == "duet" {
                            t.mute = false;
                            t.notes.retain(|n| {
                                selected.as_ref().is_none_or(|ids| ids.contains(&n.id))
                            });
                        } else {
                            t.mute = true;
                        }
                    }
                }
                out.play(
                    self,
                    p,
                    Region {
                        from,
                        to: Some(to),
                        ..Default::default()
                    },
                    9811,
                )
            }
            "mixPreview" | "mixLevels" | "mixChange" => {
                self.doc.check(rev()?)?;
                let faders: crate::mix::Settings = parse(&a["mix"])?;
                let p = &self.doc.project;
                let controls = faders.controls(p)?;
                if method == "mixChange" {
                    self.player.set_mix(controls)?;
                    return Ok(Value::Null);
                }
                let from: u32 = parse(&a["from"])?;
                let to: u32 = parse(&a["to"])?;
                if from >= to || to > p.length() {
                    return Err("Проверьте границы микса".into());
                }
                if method == "mixLevels" {
                    let id: u64 = parse(&a["id"])?;
                    self.levels = None;
                    self.levels = Some(crate::mix::Job::start(w, faders.apply(p)?, from, to, id)?);
                    return Ok(json!({"id":id}));
                }
                let at = parse::<Option<u32>>(&a["at"])?
                    .unwrap_or(from)
                    .clamp(from, to - 1);
                let looping = a["repeat"] == true && to - from >= PPQ / 16;
                let mut project = p.clone();
                project.loop_on = looping;
                if looping {
                    project.loop_start = from;
                    project.loop_end = to;
                }
                let render = Render::for_mixer(
                    &project,
                    Region {
                        from: at,
                        to: Some(to),
                        looping,
                        track: None,
                    },
                    &mut self.cache,
                    &|s| w.audio(s),
                    controls,
                )?;
                if self.playing {
                    self.seek = self.player.tick().min(p.length() - 1);
                    self.player.stop()?;
                    self.playing = false;
                }
                self.player.off(crate::mix::TOKEN)?;
                self.player.preview(render, crate::mix::TOKEN)?;
                Ok(json!({"at":at,"from":from,"to":to,"repeat":looping}))
            }
            "mixCancel" => {
                self.levels = None;
                Ok(Value::Null)
            }
            "morphPreview" => {
                self.doc.check(rev()?)?;
                let plan: crate::morph::Morph = parse(&a["plan"])?;
                let result = plan.compare(&self.doc.project)?;
                if matches!(a["play"].as_str(), Some("before" | "after")) {
                    let mut p = if a["play"] == "before" {
                        self.doc.project.clone()
                    } else {
                        result.candidate
                    };
                    let solo = p.tracks.iter().any(|t| t.solo);
                    for t in &mut p.tracks {
                        let keep = plan.tracks.contains(&t.id);
                        if a["mix"] == true {
                            if keep {
                                t.mute = false;
                                t.solo = solo;
                            }
                        } else {
                            t.mute = !keep;
                            t.solo = false;
                            t.notes.retain(|n| result.selected.contains(&n.id));
                        }
                    }
                    let from = parse::<Option<u32>>(&a["from"])?
                        .unwrap_or(result.from)
                        .clamp(result.from, result.to - 1);
                    let to = out.after(&p, from, 15.).min(result.to);
                    out.play(
                        self,
                        p,
                        Region {
                            from,
                            to: Some(to),
                            ..Default::default()
                        },
                        9814,
                    )
                } else {
                    Ok(result.info)
                }
            }
            "shapePreview" => {
                self.doc.check(rev()?)?;
                let shape: crate::phrasing::Shape = parse(&a["shape"])?;
                let mut comparison = shape.compare(&self.doc.project)?;
                let from = comparison.from;
                let to = out.after(&self.doc.project, from, 12.).min(comparison.end);
                comparison.report["to"] = to.into();
                comparison.report["seconds"] = out.seconds(&self.doc.project, from, to).into();
                if matches!(a["play"].as_str(), Some("before" | "after")) {
                    let mut p = if a["play"] == "before" {
                        self.doc.project.clone()
                    } else {
                        comparison.candidate
                    };
                    let mix = a["mix"] == true;
                    let solo = p.tracks.iter().any(|t| t.solo);
                    let t = p.track_mut(shape.track)?;
                    if !mix {
                        t.notes.retain(|n| comparison.ids.contains(&n.id));
                    }
                    t.solo = solo;
                    t.mute = false;
                    out.listen(
                        self,
                        p,
                        Region {
                            from,
                            to: Some(to),
                            track: (!mix).then_some(shape.track),
                            looping: false,
                        },
                        9808,
                    )?;
                }
                Ok(comparison.report)
            }
            "voicingPreview" => {
                self.doc.check(rev()?)?;
                let mut p = self.doc.project.clone();
                let id: u32 = parse(&a["id"])?;
                let source = track()?;
                for t in &mut p.tracks {
                    t.notes.retain(|n| t.id == source && n.id == id);
                    t.solo = false;
                    t.mute = false;
                }
                let length = (PPQ * 2).min(p.length());
                let root = p
                    .track_mut(source)?
                    .notes
                    .first_mut()
                    .ok_or("Выберите исходную ноту")?;
                root.start = 0;
                root.duration = length;
                p.bpm = 108.;
                p.tempo.clear();
                p.echo = 0.;
                let edits: Vec<crate::edit::Edit> = parse(&a["edits"])?;
                let p = crate::edit::edited(&p, edits)?;
                out.listen(
                    self,
                    p,
                    Region {
                        to: Some(length),
                        ..Default::default()
                    },
                    9803,
                )?;
                Ok(Value::Null)
            }
            "timbres" => {
                self.doc.check(rev()?)?;
                let passage = crate::timbres::Passage {
                    project: &self.doc.project,
                    track: track()?,
                    from: parse(&a["from"])?,
                    to: parse(&a["to"])?,
                };
                Ok(json!(crate::timbres::rank(
                    Some(passage),
                    parse(&a["like"])?,
                    &|s| w.audio(s)
                )?))
            }
            "voiceInfo" => {
                self.doc.check(rev()?)?;
                let tone: Tone = parse(&a["tone"])?;
                if !tone.valid() {
                    return Err("Проверьте параметры тембра".into());
                }
                Ok(bank::describe_in(
                    self.doc.project.track(track()?)?.instrument,
                    tone,
                    self.doc.project.edo,
                ))
            }
            "tryPatch" => {
                self.doc.check(rev()?)?;
                let id = track()?;
                let mut p = self.doc.project.clone();
                let solo = p.tracks.iter().any(|t| t.solo);
                let t = p.track_mut(id)?;
                let mut bank_archive = None;
                if let Some(item) = a.get("voice") {
                    let (preset, src) =
                        presets::resolve(w, &self.doc.project, self.archive.as_ref(), item)?;
                    preset.apply(t);
                    bank_archive = src;
                }
                let audio = |s: &Sample| {
                    if let Some(src) = bank_archive {
                        src.audio(w, s)
                    } else {
                        w.audio(s)
                    }
                };
                if let Some(patch) = parse::<Option<u16>>(&a["instrument"])? {
                    if !bank::valid(patch) {
                        return Err("Нет инструмента".into());
                    }
                    t.instrument = patch;
                    t.tone = Tone::default();
                    t.clear_wav();
                }
                if let Some(tone) = parse::<Option<Tone>>(&a["tone"])? {
                    if !tone.valid() {
                        return Err("Проверьте параметры тембра".into());
                    }
                    t.tone = tone;
                }
                // In context, make the candidate audible while keeping the rest
                // of the current mix intact, including any existing solos.
                t.mute = false;
                t.solo = solo;
                let (render, seconds) = match a["mode"].as_str() {
                    Some("note") => {
                        let r = synth::audition(
                            t,
                            self.doc.project.grid(),
                            self.doc.project.reference_hz,
                            parse(a)?,
                            &mut self.cache,
                            &audio,
                        )?;
                        (r, a["seconds"].as_f64().unwrap_or(0.39))
                    }
                    Some("track" | "mix") => {
                        let from: u32 = parse(&a["from"])?;
                        let to: u32 = parse(&a["to"])?;
                        if !t.notes.iter().any(|n| n.end() > from && n.start < to) {
                            return Err("В этом фрагменте партия не звучит".into());
                        }
                        let region = Region {
                            from,
                            to: Some(to),
                            track: (a["mode"] == "track").then_some(id),
                            looping: false,
                        };
                        let r = Render::new(&p, region, &mut self.cache, &audio)?;
                        (r, p.seconds_between(from, to))
                    }
                    _ => return Err("Укажите режим прослушивания".into()),
                };
                self.player.off(9806)?;
                self.player.preview(render, 9806)?;
                Ok(json!({"seconds": seconds}))
            }
            "previewChord" => {
                let p = &self.doc.project;
                let render = synth::audition_notes(
                    p.track(track()?)?,
                    p.grid(),
                    p.reference_hz,
                    chord::notes(p, a)?,
                    &mut self.cache,
                    &|s| w.audio(s),
                )?;
                self.player.off(chord::TOKEN)?;
                self.player.preview(render, chord::TOKEN)?;
                Ok(Value::Null)
            }
            "preview" => {
                let p = &self.doc.project;
                let source = p.track(track()?)?;
                let mut t = Track::new(1, source.name.clone(), source.instrument);
                t.gain = source.gain;
                t.pan = source.pan;
                t.tone = source.tone;
                t.wave = source.wave.clone();
                t.rift = source.rift;
                t.external = source.external.clone();
                t.fx = source.fx;
                t.sample = source.sample.clone();
                t.zones = source.zones.clone();
                if let Some(id) = a.get("instrument") {
                    let id: u16 = parse(id)?;
                    if !bank::valid(id) {
                        return Err("Нет инструмента".into());
                    }
                    t.instrument = id;
                    t.tone = Tone::default();
                    t.clear_wav();
                }
                let n: synth::Audition = parse(a)?;
                let token = a["token"].as_u64().unwrap_or(0) as u32;
                let edo = parse::<Option<i32>>(&a["edo"])?.unwrap_or(p.edo);
                let mut r = synth::audition(
                    &t,
                    if a["edo"].is_null() {
                        p.grid()
                    } else {
                        crate::temperament::Grid::new(edo, parse(&a["temperament"])?)?
                    },
                    p.reference_hz,
                    n,
                    &mut self.cache,
                    &|s| w.audio(s),
                )?;
                if let Some(cents) = a["wheel"].as_f64() {
                    r.set_wheel(realtime::wheel_factor(cents)?);
                }
                if let Some(touch) = parse::<Option<[u8; 2]>>(&a["touch"])? {
                    if touch.iter().any(|&v| v > 127) {
                        return Err("Проверьте давление и яркость".into());
                    }
                    r.set_touch(touch);
                }
                self.player.preview(r, token)?;
                Ok(Value::Null)
            }
            "wheel" => {
                self.player
                    .wheel(parse(&a["channel"])?, parse(&a["cents"])?)?;
                Ok(Value::Null)
            }
            "glides" => {
                self.player
                    .glides(&parse::<Vec<(u16, f64, u8, u8)>>(&a["values"])?)?;
                Ok(Value::Null)
            }
            "off" => {
                self.player.off(parse(&a["token"])?)?;
                Ok(Value::Null)
            }
            "save" => {
                self.doc.check(rev()?)?;
                let path = file(req)?;
                if a.get("wave").is_some()
                    || a.get("rift").is_some()
                    || a.get("preset").and_then(Value::as_str).is_some()
                {
                    if a["format"] != "lada" && a["format"] != "ladasynth" {
                        return Err("Пакет тембра сохраняется в формате .lada".into());
                    }
                    let name = a["sound_name"]
                        .as_str()
                        .or_else(|| a["title"].as_str())
                        .unwrap_or_default();
                    let voice = if let Some(rift) = a.get("rift") {
                        crate::presets::Preset::from_rift(name, parse(rift)?)
                    } else if let Some(wave) = a.get("wave") {
                        crate::presets::Preset::from_wave(name, parse(wave)?)
                    } else {
                        crate::presets::load(w, a["preset"].as_str().unwrap_or_default())?
                    };
                    let mut only = voice.project()?;
                    if a["format"] == "ladasynth" {
                        let data =
                            crate::device::Program::from_track(&only.tracks[0])?.sound_bytes()?;
                        workspace::atomic_write(path, |out| {
                            std::io::Write::write_all(out, &data).map_err(|e| e.to_string())
                        })?;
                        return Ok(json!({"path":path}));
                    }
                    only.edo = self.doc.project.edo;
                    only.temperament = self.doc.project.temperament;
                    only.reference_hz = self.doc.project.reference_hz;
                    workspace::atomic_write(path, |out| w.bundle(&only, out))?;
                    return Ok(json!({"path":path}));
                }
                let format: Format = parse(&a["format"])?;
                let region = Region {
                    from: parse::<Option<u32>>(&a["from"])?.unwrap_or(0),
                    to: parse(&a["to"])?,
                    track: parse(&a["track"])?,
                    looping: parse::<Option<bool>>(&a["cycle"])?.unwrap_or(false),
                };
                if region.looping && !matches!(format, Format::Wav | Format::Stems) {
                    return Err("Для повтора выберите WAV или дорожки WAV".into());
                }
                if matches!(
                    format,
                    Format::Wav
                        | Format::Stems
                        | Format::Midstems
                        | Format::Mpe
                        | Format::Mid
                        | Format::Mid1
                        | Format::Scala
                ) {
                    if self.job.is_some() {
                        return Err("Уже идёт экспорт. Дождитесь окончания или отмените его".into());
                    }
                    let mut frozen = self.doc.clone();
                    if matches!(format, Format::Wav | Format::Stems) {
                        frozen.project = crate::rack::snapshot(&self.doc.project, true)?;
                    }
                    let job = crate::bounce::Job::spawn(
                        w,
                        &frozen,
                        path,
                        format,
                        region,
                        parse(&a["master"])?,
                    )?;
                    let state = job.status();
                    self.job = Some(job);
                    return Ok(json!({"job":state}));
                }
                let project = if matches!(format, Format::Lada) {
                    crate::rack::snapshot(&self.doc.project, false)?
                } else {
                    self.doc.project.clone()
                };
                export::write_output(w, &project, path, format, region, true)?;
                Ok(json!({"path":path}))
            }
            "cancelExport" => {
                if let Some(job) = &self.job {
                    job.cancel();
                }
                Ok(Value::Null)
            }
            "exportBusy" => Ok(json!(self.job.as_ref().is_some_and(|j| j.active()))),
            "dawOpen" => {
                let rev = rev()?;
                self.doc.check(rev)?;
                self.port.open()
            }
            "dawClose" | "dawStop" => {
                if self.port.matches(a["id"].as_str().unwrap_or_default()) {
                    if method == "dawClose" {
                        self.port.close(&mut self.player)?;
                    } else {
                        self.port.stop(&mut self.player)?;
                    }
                }
                Ok(Value::Null)
            }
            "dawPlay" => {
                if !self.port.matches(a["id"].as_str().unwrap_or_default()) {
                    return Err("Создайте выход заново".into());
                }
                let rev = rev()?;
                self.doc.check(rev)?;
                self.workspace.read()?.check(rev)?;
                if self.playing {
                    self.seek = self.player.tick();
                    self.player.stop()?;
                    self.playing = false;
                }
                self.port.play(
                    parse(&a["request"])?,
                    &self.doc.project,
                    w,
                    &mut self.cache,
                    &mut self.player,
                )
            }
            "detach" => {
                self.duplex.stop();
                self.listening = None;
                self.port.close(&mut self.player)?;
                self.archive = None;
                self.levels = None;
                self.playing = false;
                self.player.silence()?;
                Ok(Value::Null)
            }
            "shutdown" => {
                self.duplex.stop();
                self.listening = None;
                self.port.close(&mut self.player)?;
                self.job.take();
                Ok(Value::Null)
            }
            "open" | "restore" => {
                let path = if method == "open" {
                    file(req)?.to_owned()
                } else {
                    w.child("versions", a["name"].as_str().unwrap_or(""), "lada")?
                };
                let d = w.update(
                    rev()?,
                    "Вы",
                    "Открытие проекта",
                    false,
                    |_| w.unbundle(&path),
                )?;
                self.playing = false;
                self.player.silence()?;
                self.seek = 0;
                self.changed(d)
            }
            "finderOpen" => {
                let path = file(req)?;
                let d = w.update(
                    self.doc.revision,
                    "Вы",
                    "Открытие из Finder",
                    false,
                    |_| w.unbundle(path),
                )?;
                self.playing = false;
                self.player.silence()?;
                self.seek = 0;
                self.changed(d)
            }
            "midiImport" => {
                let path = file(req)?;
                let data = workspace::read_limit(path, crate::midi::SIZE_LIMIT)?;
                let title = path.file_stem().and_then(|v| v.to_str()).unwrap_or("MIDI");
                let (p, report) = crate::midi::import_with_mode(
                    &data,
                    title,
                    self.doc.project.grid(),
                    self.doc.project.reference_hz,
                    a["keep"] == true,
                    a["mpe"] == true,
                )?;
                let d = w.update(rev()?, "Вы", "Импорт MIDI", false, |_| Ok(p))?;
                self.playing = false;
                self.player.silence()?;
                self.seek = 0;
                Ok(json!({"state":self.changed(d)?,"report":report}))
            }
            "versionSource" | "partFile" | "partPlan" | "partPlay" | "partApply" | "partClose" => {
                self.library(method, req)
            }
            "versions" => Ok(json!(w.files("versions", "lada")?)),
            "checkpoint" => Ok(json!(
                w.checkpoint(rev()?, a["name"].as_str().unwrap_or(""))?
            )),
            "analyze" => analysis::analyze(&self.doc, parse(a)?),
            "intervalMap" => {
                self.doc.check(rev()?)?;
                crate::intonation::map::read(&self.doc.project, &parse(a)?, true)
            }
            "intervalHear" => {
                self.doc.check(rev()?)?;
                let chord = crate::intonation::map::audition(&self.doc.project, &parse(a)?)?;
                out.listen(
                    self,
                    chord,
                    Region {
                        to: Some(2 * PPQ),
                        ..Default::default()
                    },
                    9820,
                )?;
                Ok(Value::Null)
            }
            "intonation" => {
                self.doc.check(rev()?)?;
                crate::intonation::inspect(&self.doc.project, &parse(a)?)
            }
            "hearIntonation" => {
                let query: crate::intonation::Query = parse(&a["query"])?;
                self.doc.check(query.revision)?;
                let frozen =
                    crate::intonation::hold(&self.doc.project, &query, a["corrected"] == true)?;
                out.listen(self, frozen, Region::default(), 9807)?;
                Ok(Value::Null)
            }
            "review" => takes::context(w),
            "guardedAsk" => Ok(json!(takes::guarded_request(
                w,
                parse(&a["request"])?,
                Some(a["expected"].as_str().ok_or("Проверьте задание")?)
            )?)),
            "chatPrompt" => crate::chat::prompt(w, parse(a)?),
            "chatResponse" => crate::chat::propose(w, parse(a)?),
            "assemblyOpen" | "assemblyPlan" | "assemblyListen" | "assemblyCommit"
            | "assemblyClose" => self.assembly_command(method, a),
            "ask" => Ok(json!(takes::request(w, parse(a)?)?)),
            "decide" => {
                takes::decide(w, parse(a)?)?;
                let d = w.read()?;
                self.playing = false;
                self.player.silence()?;
                self.seek = 0;
                self.changed(d)
            }
            "waveReview" | "riftReview" => {
                self.doc.check(rev()?)?;
                takes::instrument_sounds(
                    w,
                    self.doc.revision,
                    a["id"].as_str().unwrap_or(""),
                    parse(&a["index"])?,
                )
            }
            "reviewMap" => {
                use base64::{Engine, engine::general_purpose::STANDARD};
                self.doc.check(rev()?)?;
                let index: Option<usize> = parse(&a["index"])?;
                let (p, from, to) = takes::take(w, a["id"].as_str().unwrap_or(""), index)?;
                let (from, to) = if a["all"] == true {
                    (0, p.length().max(self.doc.project.length()))
                } else {
                    (from, to)
                };
                let (body, png) =
                    crate::rollmap::render(index.map(|_| &self.doc.project), &p, None, from, to)?;
                Ok(json!({"map":body,"png":STANDARD.encode(png)}))
            }
            "compare" => {
                let (p, from, to) =
                    takes::take(w, a["id"].as_str().unwrap_or(""), parse(&a["index"])?)?;
                let r = Render::new(
                    &p,
                    Region {
                        from,
                        to: Some(to),
                        ..Default::default()
                    },
                    &mut self.cache,
                    &|s| w.audio(s),
                )?;
                self.player.play(r)?;
                self.audition = None;
                self.playing = true;
                self.seek = from;
                self.started = Instant::now();
                Ok(Value::Null)
            }
            "soundPrompt" => bridge::build_request(w, parse(a)?),
            "soundRequest" => bridge::request(w, parse(a)?),
            "registerFile" | "registerInbox" | "registerScan" | "registerMeasure"
            | "registerDetail" | "registerPlay" | "registerTry" | "registerCommit"
            | "registerClose" | "registerStop" => self.register_command(method, a, req),
            "soundCancel" => {
                bridge::cancel(w)?;
                Ok(Value::Null)
            }
            "inbox" => bridge::inbox(w),
            "readPhrase" | "inboxPhrase" => {
                self.doc.check(rev()?)?;
                let path = if method == "readPhrase" {
                    file(req)?.to_owned()
                } else {
                    w.child("inbox", a["file"].as_str().ok_or("Выберите WAV")?, "wav")?
                };
                let source = workspace::read_limit(&path, wav::MAX_BYTES as u64)?;
                let data = wav::decode(&source)?;
                if data.len() < bank::RATE as usize / 10 {
                    return Err("Для разбора нужно не меньше 0,1 секунды записи".into());
                }
                let seconds = data.len() as f64 / bank::RATE as f64;
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("WAV");
                self.clip = Some(data.into());
                self.scan = None;
                Ok(json!({"name":name,"seconds":seconds}))
            }
            "clearPhrase" => {
                self.clip = None;
                self.scan = None;
                self.player.off(9809)?;
                Ok(Value::Null)
            }
            "phraseNotes" => {
                self.doc.check(rev()?)?;
                let data = self.clip.as_ref().ok_or("Сначала выберите WAV")?;
                let offset = parse::<f64>(&a["offset"])?;
                let seconds = parse::<f64>(&a["seconds"])?;
                let (from, size) = crate::transcribe::range(data, offset, seconds)?;
                if a["play"] == "original" {
                    let render = Render::reference(data.clone(), from, size)?;
                    self.player.off(9809)?;
                    self.player.preview(render, 9809)?;
                    return Ok(json!({"seconds":size as f64/bank::RATE as f64}));
                }
                if self
                    .scan
                    .as_ref()
                    .is_none_or(|s| s.offset != from || s.size != size)
                {
                    self.scan = Some(crate::transcribe::scan(data, offset, seconds, &|| false)?);
                }
                let p = &self.doc.project;
                let out = self
                    .scan
                    .as_ref()
                    .unwrap()
                    .project(p, &parse(&a["options"])?)?;
                if a["play"] == "result" {
                    let mut candidate = crate::edit::edited(p, parse(&out["edits"])?)?;
                    let id: u32 = parse(&out["track"])?;
                    let solo = candidate.tracks.iter().any(|t| t.solo);
                    let t = candidate.track_mut(id)?;
                    let mix = a["mix"] == true;
                    if !mix {
                        t.notes.retain(|n| n.id >= p.next_note);
                    }
                    t.solo = solo;
                    t.mute = false;
                    let render = Render::new(
                        &candidate,
                        Region {
                            from: parse(&out["at"])?,
                            to: Some(parse(&out["to"])?),
                            track: (!mix).then_some(id),
                            looping: false,
                        },
                        &mut self.cache,
                        &|s| w.audio(s),
                    )?;
                    self.player.off(9809)?;
                    self.player.preview(render, 9809)?;
                }
                Ok(out)
            }
            "soundPreview" => {
                let (r, report) = bridge::audition(w, parse(a)?)?;
                self.player.off(9804)?;
                self.player.preview(r, 9804)?;
                Ok(report)
            }
            "attach" => {
                let (d, report) = bridge::import(w, parse(a)?, "Вы")?;
                Ok(json!({"state":self.changed(d)?,"report":report}))
            }
            "sample" => {
                let path = file(req)?;
                let data = workspace::read_limit(path, wav::MAX_BYTES as u64)?;
                let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("WAV");
                self.doc.check(rev()?)?;
                let sound = Workspace::prepare_sound(
                    &data,
                    name,
                    parse(&a["root_hz"])?,
                    a["looped"] == true,
                )?;
                let (d, report) =
                    bridge::commit(w, rev()?, track()?, &[sound], a["append"] == true, "Вы")?;
                Ok(json!({"state":self.changed(d)?,"report":report}))
            }
            "playZone" => {
                self.doc.check(rev()?)?;
                let t = self.doc.project.track(track()?)?;
                let index: usize = parse(&a["index"])?;
                let s = t.recordings().nth(index).ok_or("Нет такого регистра")?;
                let pitch = 12. * (s.root_hz / 440.).log2();
                let r = synth::audition(
                    t,
                    12,
                    440.,
                    synth::Audition {
                        modulation: Default::default(),
                        step: pitch.round() as i32,
                        fine: Some(100. * (pitch - pitch.round())),
                        velocity: Some(110),
                        seconds: Some(1.7),
                        bend: vec![],
                    },
                    &mut self.cache,
                    &|s| w.audio(s),
                )?;
                let token = if a["after"] == true { 9808 } else { 9804 };
                self.player.off(token)?;
                self.player.preview(r, token)?;
                Ok(Value::Null)
            }
            "sampleTune" => {
                let d = w.update(rev()?, "Вы", "Настройка WAV", false, |p| {
                    bridge::tune_sample(
                        p,
                        track()?,
                        parse::<Option<usize>>(&a["index"])?.unwrap_or(0),
                        parse(&a["root_hz"])?,
                        a["looped"] == true,
                    )
                })?;
                self.changed(d)
            }
            "sampleRemove" => {
                let d = w.update(
                    rev()?,
                    "Вы",
                    "Удаление регистра WAV",
                    false,
                    |p| {
                        let mut p = p.clone();
                        p.track_mut(track()?)?.remove_wav(parse(&a["index"])?)?;
                        Ok(p)
                    },
                )?;
                self.changed(d)
            }
            _ => Err("Неизвестная команда".into()),
        }
    }
    fn request(&mut self, raw: &str) -> String {
        let req: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
        match self.command(&req) {
            Ok(v) => json!({"id":req["id"],"value":v}),
            Err(err) => json!({"id":req["id"],"error":crate::language::diagnostic(&err)}),
        }
        .to_string()
    }
}
/// Non-network UI harness: Playwright talks to the exact desktop protocol
/// through a child process with a disposable workspace.
pub fn harness(w: Workspace) -> Result<()> {
    let (player, mut mixer) = realtime::pair();
    let gui = Desktop::new(w, player)?;
    #[cfg(target_os = "macos")]
    if std::env::var_os("LADA_TEST_QUEUE").is_some() {
        return native::silent_test(&mut mixer, gui);
    }
    read_host(gui, Some(&mut mixer))
}
fn read_host(mut gui: Desktop, mut virtual_clock: Option<&mut realtime::Mixer>) -> Result<()> {
    let time = Instant::now();
    let mut last = 0;
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if let Some(mixer) = virtual_clock.as_deref_mut() {
            let now = (time.elapsed().as_secs_f64() * 48000.) as usize;
            let mut n = (now - last).min(96000);
            last = now;
            let mut block = [0.; 512];
            while n > 0 {
                let frames = n.min(256);
                mixer.fill(&mut block[..2 * frames]);
                n -= frames;
            }
        }
        println!("{}", gui.request(&line));
        std::io::stdout().flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}
#[cfg(target_os = "macos")]
mod native {
    use super::*;
    use crate::realtime::Mixer;
    use std::ffi::{CStr, CString, c_char, c_void};
    unsafe extern "C" {
        fn lada_window(state: *mut c_void, mixer: *mut c_void, html: *const c_char);
        fn lada_test_queue(mixer: *mut c_void) -> *mut c_void;
        fn lada_test_end(queue: *mut c_void);
    }
    pub(super) fn silent_test(mixer: &mut Mixer, gui: Desktop) -> Result<()> {
        struct Guard(*mut c_void);
        impl Drop for Guard {
            fn drop(&mut self) {
                unsafe { lada_test_end(self.0) }
            }
        }
        // The guard drains the queue before the borrowed mixer is released.
        // No virtual clock touches Mixer while the callback is running.
        let queue = unsafe { lada_test_queue(std::ptr::from_mut(mixer).cast()) };
        if queue.is_null() {
            return Err("Нет тестового аудиовыхода".into());
        }
        let _guard = Guard(queue);
        read_host(gui, None)
    }
    // The native adapter serializes commands. Only its audio callback accesses
    // Mixer. Both pointers remain valid until the window closes and queues drain.
    #[unsafe(no_mangle)]
    unsafe extern "C" fn lada_command(ptr: *mut Desktop, cmd: *const c_char) -> *mut c_char {
        let state = unsafe { &mut *ptr };
        let raw = unsafe { CStr::from_ptr(cmd) }.to_string_lossy();
        CString::new(state.request(&raw)).unwrap().into_raw()
    }
    #[unsafe(no_mangle)]
    unsafe extern "C" fn lada_free(ptr: *mut c_char) {
        drop(unsafe { CString::from_raw(ptr) });
    }
    #[unsafe(no_mangle)]
    unsafe extern "C" fn lada_audio(ptr: *mut Mixer, samples: *mut f32, len: usize) {
        let mixer = unsafe { &mut *ptr };
        let data = unsafe { std::slice::from_raw_parts_mut(samples, len) };
        mixer.fill(data);
    }
    pub fn run(w: Workspace) -> Result<()> {
        let (player, mut mixer) = realtime::pair();
        let mut desktop = Desktop::new(w, player)?;
        desktop.port.native = true;
        let web = CString::new(html()).map_err(|e| e.to_string())?;
        unsafe {
            lada_window(
                (&raw mut desktop).cast(),
                (&raw mut mixer).cast(),
                web.as_ptr(),
            );
        }
        Ok(())
    }
}
#[cfg(target_os = "macos")]
pub use native::run;
#[cfg(not(target_os = "macos"))]
pub fn run(_: Workspace) -> Result<()> {
    Err("Окно приложения собрано для macOS. Команды CLI и MCP работают отдельно.".into())
}
