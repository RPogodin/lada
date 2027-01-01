//! The audio side owns one immutable score at a time. Publication is latest-wins.
//! The editor reclaims all retired scores, including when a DAW suspends audio.
mod entry;
mod studio;
use crate::rack::{
    block::N,
    plan::{key, midi, wheel},
};
mod probe;
mod routing;
mod voicing;
use crate::desktop::scale::TOKEN as SCALE_TOKEN;
use crate::keyboard::Octave;
use crate::modulation::{Axis, dsp};
use crate::{Result, automation::Lane, music::*, temperament::Grid};
pub(super) use probe::Reading;
use routing::Pitch;
use rtrb::{Consumer, Producer, RingBuffer};
use serde::{Deserialize, Serialize};
use std::ptr;
use std::sync::{
    Arc,
    atomic::{
        AtomicBool, AtomicPtr, AtomicU32, AtomicU64,
        Ordering::{AcqRel, Acquire, Relaxed, Release},
    },
};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Routing {
    Single,
    Voices,
    Tracks,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Run {
    Song,
    Gate,
    Keys,
    Octave,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub routing: Routing,
    pub run: Run,
    pub channels: u8,
    pub first: u8,
    pub bend: u8,
    pub bar: u32,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            routing: Routing::Single,
            run: Run::Song,
            channels: 8,
            first: 1,
            bend: 2,
            bar: 1,
        }
    }
}
impl Options {
    pub fn check(self) -> Result<Self> {
        if !(1..=16).contains(&self.channels)
            || !(1..=16).contains(&self.first)
            || !(1..=24).contains(&self.bend)
            || !(1..=4096).contains(&self.bar)
            || (self.routing == Routing::Voices && self.channels + self.first > 17)
        {
            return Err("Проверьте каналы, такт и диапазон Pitch Bend".into());
        }
        Ok(self)
    }
}
#[derive(Clone, Copy, Debug)]
struct Hit {
    begin: u32,
    end: u32,
    through: u32,
    track: usize,
    note: usize,
    pitch: f64,
    key: u8,
    vel: u8,
}
struct Alternate {
    studio: Box<studio::Studio>,
    p: Project,
    hits: Vec<Hit>,
    variant: bool,
}
struct Plan {
    studio: Box<studio::Studio>,
    p: Project,
    options: Options,
    octave: Option<Octave>,
    hits: Vec<Hit>,
    clipped: usize,
    missing: usize,
    excerpt: Option<(u32, u32)>,
    excerpt_id: u64,
    transport_before: u64,
    other: Option<Box<Plan>>,
    alternate: Option<Box<Alternate>>,
}
impl Plan {
    fn next_pass(&mut self) {
        // Only the two prepared scores and their event indices change.
        // The original transport and its restore plan stay parked.
        if let Some(other) = &mut self.alternate {
            std::mem::swap(&mut self.hits, &mut other.hits);
            std::mem::swap(&mut self.studio, &mut other.studio);
            std::mem::swap(&mut self.p, &mut other.p);
            other.variant = !other.variant;
        }
    }

    fn compile(p: Project, options: Options) -> Self {
        let p = crate::continuum::balanced(&p).unwrap_or(p);
        let mut hits = Vec::with_capacity(p.count());
        let mut clipped = 0;
        let mut missing = 0;
        for (i, t) in p.tracks.iter().enumerate() {
            if !p.audible(t) || t.gain == 0. {
                continue;
            }
            let dedicated = t.has_synth() || t.external.is_some();
            if !dedicated && options.routing == Routing::Tracks && i + options.first as usize > 16 {
                missing += t.notes.len();
                continue;
            }
            for (j, n) in t.notes.iter().enumerate() {
                let pitch = midi(p.grid(), p.reference_hz, n.step, n.fine);
                let (key, clip) = key(
                    pitch,
                    &n.bend,
                    t.external.as_ref().map_or(options.bend, |e| e.bend),
                );
                clipped += usize::from(clip && !t.has_synth());
                let gain = t.gain as f64 / 0.8 * t.automation.at(Lane::Expression, n.start);
                if gain <= 0. && !dedicated {
                    continue;
                }
                hits.push(Hit {
                    begin: n.start,
                    end: n.end(),
                    through: 0,
                    track: i,
                    note: j,
                    pitch,
                    key,
                    vel: if dedicated {
                        n.velocity
                    } else {
                        (n.velocity as f64 * gain).round().clamp(1., 127.) as u8
                    },
                });
            }
        }
        hits.sort_by_key(|h| (h.begin, h.track, h.note));
        let mut until = 0;
        for h in &mut hits {
            until = until.max(h.end);
            h.through = until;
        }
        Self {
            studio: studio::Studio::new(&p),
            octave: (options.run == Run::Octave).then(|| Octave::new(p.grid(), p.tonic, &p.scale)),
            p,
            options,
            hits,
            clipped,
            missing,
            excerpt: None,
            excerpt_id: 0,
            transport_before: 0,
            other: None,
            alternate: None,
        }
    }
}
#[derive(Default)]
pub struct Status {
    pending: AtomicPtr<Plan>,
    pub position: AtomicU32,
    pub running: AtomicBool,
    pub excerpt: AtomicBool,
    pub variant: AtomicBool,
    processed_transport: AtomicU64,
    processed_excerpt: AtomicU64,
    cancelled_excerpt: AtomicU64,
    pub follows: AtomicBool,
    pub bpm: AtomicU32,
    pub steals: AtomicU32,
    pub panic: AtomicBool,
}
impl Status {
    fn take(&self) -> Option<Box<Plan>> {
        let p = self.pending.swap(ptr::null_mut(), AcqRel);
        // Only the thread removing this allocation can recover ownership.
        (!p.is_null()).then(|| unsafe { Box::from_raw(p) })
    }
}
impl Drop for Status {
    fn drop(&mut self) {
        drop(self.take())
    }
}
// Curves own heap buffers. Bound the total number in flight (queued,
// sounding or retired) so every curve can return to the editor without
// a free or any waiting on the audio thread, even during bypass.
const PREVIEWS: usize = 64;
#[derive(Debug)]
pub struct Gesture {
    pitch: f64,
    start: u64,
    bend: Vec<Bend>,
    modulation: crate::modulation::Modulation,
}
#[derive(Debug)]
pub struct ScaleRun {
    pitches: Vec<(i32, f64)>,
    probe: Option<Box<probe::Probe>>,
    track: u8,
    interval: f64,
    duration: f64,
    last_duration: f64,
    velocity: u8,
    origin: u64,
    index: usize,
}

// Each owned allocation reserves one recycling slot before being posted.
// Only the editor frees memory, including on panic, replacement and bypass.
#[expect(
    clippy::large_enum_variant,
    reason = "The audio thread moves gestures into preallocated recycling slots without allocating"
)]
enum Finished {
    Tap(Gesture),
    Scale(ScaleRun),
}
// Reserved by the canvas in both hosts. Live MIDI input stops at 8998.
const BRUSH: u32 = 8999;
#[derive(Debug)]
pub enum Command {
    Start(u32),
    Seek(u32),
    Stop(u32),
    Tap {
        step: i32,
        pitch: f64,
        velocity: u8,
        token: u32,
        seconds: f64,
        track: u8,
        gesture: Option<Gesture>,
    },
    Scale(ScaleRun),
    Brush(f64),
    Off(u32),
    Chord(voicing::Voicing),
}
impl Command {
    fn position(&self) -> Option<u32> {
        match *self {
            Self::Start(at) | Self::Seek(at) | Self::Stop(at) => Some(at),
            _ => None,
        }
    }
}
pub struct Editor {
    pub entry: entry::Receiver,
    send: Producer<Command>,
    retired: Consumer<Box<Plan>>,
    finished: Consumer<Finished>,
    in_flight: usize,
    test_id: u32,
    completed: Option<Box<probe::Probe>>,
    excerpt_id: u64,
    transport_id: u64,
    pending_position: u32,
    pub status: Arc<Status>,
    pub clipped: usize,
    pub missing: usize,
    pub warning: Option<routing::Warning>,
    pub preview_warning: Option<routing::Warning>,
}
impl Editor {
    pub fn publish(&mut self, p: &Project, o: Options) {
        while self.retired.pop().is_ok() {}
        let plan = Box::new(Plan::compile(p.clone(), o));
        self.clipped = plan.clipped;
        self.missing = plan.missing;
        self.warning = routing::check(&plan);
        self.preview_warning = None;
        self.post(plan);
    }
    // Both versions are prepared off the audio thread. Returning to the
    // original takes one pointer swap, even when the editor has been closed.
    pub fn audition(
        &mut self,
        p: &Project,
        alt: Project,
        o: Options,
        from: u32,
        to: u32,
    ) -> Result<()> {
        self.audition_pair(p, alt, None, o, from, to)
    }
    pub fn audition_pair(
        &mut self,
        p: &Project,
        alt: Project,
        original: Option<Project>,
        o: Options,
        from: u32,
        to: u32,
    ) -> Result<()> {
        if from >= to || to > alt.length() {
            return Err("Проверьте границы фрагмента".into());
        }
        if self.status.follows.load(Acquire) {
            return Err("Для отдельного прослушивания остановите транспорт FL".into());
        }
        while self.retired.pop().is_ok() {}
        let mut plan = Box::new(Plan::compile(alt, o));
        plan.other = Some(Box::new(Plan::compile(p.clone(), o)));
        plan.excerpt = Some((from, to));
        let mut warning = routing::check(&plan);
        if let Some(score) = original {
            let loops = |p: &Project| p.loop_on && p.loop_start == from && p.loop_end == to;
            if !loops(&score) || !loops(&plan.p) || score.grid() != plan.p.grid() {
                return Err("Проверьте границы фрагмента".into());
            }
            let mut first = Plan::compile(score, o);
            first.excerpt = plan.excerpt;
            warning = warning.or_else(|| routing::check(&first));
            plan.alternate = Some(Box::new(Alternate {
                p: first.p,
                studio: first.studio,
                hits: first.hits,
                variant: true,
            }));
            plan.next_pass();
        }
        self.preview_warning = warning;
        self.excerpt_id = self.excerpt_id.wrapping_add(1).max(1);
        plan.excerpt_id = self.excerpt_id;
        plan.transport_before = self.transport_id;
        self.post(plan);
        Ok(())
    }
    pub fn awaiting_excerpt(&self) -> bool {
        self.status.processed_excerpt.load(Acquire) != self.excerpt_id
    }
    pub fn position(&self) -> u32 {
        // A stopped host can leave the queue untouched between two chords.
        // Until that block arrives, show the last accepted transport command.
        if self.status.processed_transport.load(Acquire) != self.transport_id {
            self.pending_position
        } else {
            self.status.position.load(Relaxed)
        }
    }
    pub fn finish_excerpt(&self) {
        // A stop can arrive between taking the pending score and draining
        // commands. Keep it until the corresponding plan has been seen.
        self.status
            .cancelled_excerpt
            .store(self.excerpt_id, Release);
    }
    fn post(&mut self, plan: Box<Plan>) {
        let old = self.status.pending.swap(Box::into_raw(plan), AcqRel);
        if !old.is_null() {
            unsafe { drop(Box::from_raw(old)) }
        }
    }
    fn collect(&mut self) {
        while let Ok(done) = self.finished.pop() {
            match done {
                Finished::Tap(g) => drop(g),
                Finished::Scale(run) => {
                    if let Some(probe) = run.probe
                        && probe.id == self.test_id
                    {
                        self.completed = Some(probe);
                    }
                }
            }
            self.in_flight -= 1;
        }
    }
    pub fn take_reading(&mut self) -> Option<(u32, Reading)> {
        self.collect();
        self.completed.take().map(|p| (p.id, p.read()))
    }
    pub fn command(&mut self, c: Command) -> Result<()> {
        let owned = matches!(
            &c,
            Command::Scale(_)
                | Command::Tap {
                    gesture: Some(_),
                    ..
                }
        );
        self.collect();
        if owned && self.in_flight == PREVIEWS {
            return Err("Дождитесь окончания прослушивания".into());
        }
        let position = c.position();
        self.send.push(c).map_err(|_| {
            self.status.panic.store(true, Release);
            "FL приостановила обработку. Запустите транспорт или отключите Smart disable"
        })?;
        if let Some(at) = position {
            self.transport_id += 1;
            self.pending_position = at;
        }
        self.in_flight += usize::from(owned);
        Ok(())
    }
    pub fn scale(&mut self, p: &Project, ticks: u32, track: u8) -> Result<()> {
        let notes = &p.tracks[0].notes;
        let first = notes.first().ok_or("Проверьте лад и тонику")?;
        let per_tick = 60. / (p.bpm * PPQ as f64);
        self.command(Command::Scale(ScaleRun {
            pitches: notes
                .iter()
                .map(|n| (n.step, midi(p.grid(), p.reference_hz, n.step, n.fine)))
                .collect(),
            track,
            interval: ticks as f64 * per_tick / notes.len() as f64,
            duration: first.duration as f64 * per_tick,
            last_duration: first.duration as f64 * per_tick,
            probe: None,
            velocity: first.velocity,
            origin: 0,
            index: 0,
        }))
    }
    /// Schedule the pair as a single audition. Stop, bypass or a new test
    /// must also cancel a second note that has not started yet.
    pub fn test_tuning(
        &mut self,
        p: &Project,
        step: i32,
        track: u8,
        measure: bool,
    ) -> Result<Option<u32>> {
        if !(-5 * p.edo..4 * p.edo).contains(&step) {
            return Err("Проверьте высоту ноты".into());
        }
        self.collect();
        // A suspended DAW may still accept clicks. Bound the total storage
        // while allowing the tone pair to restart without a reading.
        let id = self.test_id.wrapping_add(1);
        let ticket = (measure && self.in_flight < 3).then_some(id);
        self.command(Command::Scale(ScaleRun {
            pitches: [step, step + 1]
                .map(|s| (s, midi(p.grid(), p.reference_hz, s, 0.)))
                .into(),
            track,
            interval: probe::STEP_SECONDS,
            probe: ticket.map(|id| Box::new(probe::Probe::new(id))),
            duration: 0.36,
            last_duration: 0.7,
            velocity: 104,
            origin: 0,
            index: 0,
        }))?;
        self.test_id = id;
        self.completed = None;
        Ok(ticket)
    }
    pub fn tap(
        &mut self,
        grid: Grid,
        hz: f64,
        n: crate::synth::Audition,
        track: u8,
        token: u32,
        wheel: f64,
    ) -> Result<()> {
        if !(-5 * grid.rows..=4 * grid.rows).contains(&n.step) {
            return Err("Проверьте высоту ноты".into());
        }
        let pitch = midi(grid, hz, n.step, n.fine.unwrap_or(0.) + wheel);
        if !fits_bend(&n.bend)
            || n.bend
                .iter()
                .any(|b| !(0.0..=1.).contains(&b.at) || b.cents.abs() > 1200.)
            || n.bend.windows(2).any(|p| p[0].at >= p[1].at)
            || !(-240.0..=240.).contains(&(pitch - 69.))
        {
            return Err("Проверьте кривую высоты".into());
        }
        n.modulation.validate()?;
        let moving = !n.bend.is_empty() || n.modulation.has_controls();
        let gesture = moving.then_some(Gesture {
            pitch,
            start: 0,
            bend: n.bend,
            modulation: n.modulation,
        });
        self.command(Command::Tap {
            step: n.step,
            pitch,
            gesture,
            velocity: n.velocity.unwrap_or(104).clamp(1, 127),
            token,
            seconds: n.seconds.unwrap_or(0.39).clamp(0.02, 30.),
            track,
        })
    }
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Source {
    #[default]
    Idle,
    Score(usize),
    Preview(u32),
    Key(i32),
}
#[derive(Clone, Copy, Default)]
struct Voice {
    source: Source,
    track: u8,
    local: bool,
    range: u8,
    channel: u8,
    key: u8,
    velocity: u8,
    wheel: u16,
    until: u64,
    end: u32,
    serial: u64,
    controls: [u8; 8],
    tone: dsp::Processor,
    depth: dsp::Smoother,
    last: f32,
    moving: bool,
    moves_channel: bool,
    phase: f64,
    speed: f64,
    amplitude: f32,
    level: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Input {
    pub offset: i32,
    pub id: i32,
    pub key: i32,
    pub velocity: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Clock {
    pub rate: f64,
    pub bpm: f64,
    pub ppq: f64,
    pub playing: i32,
    pub reset: i32,
    pub tone: i32,
    pub bypass: i32,
    pub offline: i32,
}
pub type Emit<'a> = dyn FnMut(u32, u8, u8, u8, u8) + 'a;
struct Attack {
    src: Source,
    step: i32,
    track: u8,
    pitch: f64,
    key: u8,
    vel: u8,
    until: u64,
}
struct Port<'a> {
    offset: u32,
    bend: u8,
    rate: f64,
    send: &'a mut Emit<'a>,
}
impl Port<'_> {
    fn control(&mut self, axis: Axis, ch: u8, value: u8) {
        if axis == Axis::Pressure {
            self.message(0xd0, ch, value, 0);
        } else {
            self.message(0xb0, ch, axis.cc(), value);
        }
    }
    fn message(&mut self, code: u8, ch: u8, a: u8, b: u8) {
        (self.send)(self.offset, code | ch, a, b, self.bend)
    }
}
const VOICE_LIMIT: usize = 32;
pub struct Engine {
    plan: Box<Plan>,
    entry: entry::Sender,
    recv: Consumer<Command>,
    transport_id: u64,
    retire: Producer<Box<Plan>>,
    status: Arc<Status>,
    voices: [Voice; VOICE_LIMIT],
    gestures: [Option<Gesture>; VOICE_LIMIT],
    recycle: Producer<Finished>,
    scale: Option<ScaleRun>,
    scale_at: u64,
    serial: u64,
    frame: u64,
    next: usize,
    time: f64,
    expected: f64,
    home: f64,
    follows: bool,
    local: bool,
    gate: Option<i32>,
    muted: bool,
    bypassed: bool,
    offline: bool,
    control: u32,
    expires: u64,
    release: f32,
    limit: u32,
}
pub fn pair(p: Project, options: Options) -> (Editor, Engine) {
    let (keys, entry) = entry::pair();
    let status = Arc::new(Status::default());
    let (send, recv) = RingBuffer::new(256);
    let (retire, retired) = RingBuffer::new(8);
    let (recycle, finished) = RingBuffer::new(PREVIEWS);
    let plan = Box::new(Plan::compile(p, options));
    (
        Editor {
            entry,
            send,
            retired,
            finished,
            in_flight: 0,
            test_id: 0,
            completed: None,
            excerpt_id: 0,
            transport_id: 0,
            pending_position: 0,
            status: status.clone(),
            clipped: plan.clipped,
            missing: plan.missing,
            warning: routing::check(&plan),
            preview_warning: None,
        },
        Engine {
            entry: keys,
            plan,
            recv,
            transport_id: 0,
            retire,
            status,
            voices: [Voice::default(); VOICE_LIMIT],
            gestures: std::array::from_fn(|_| None),
            recycle,
            scale: None,
            scale_at: u64::MAX,
            serial: 0,
            frame: 0,
            next: 0,
            time: 0.,
            expected: 0.,
            home: 0.,
            follows: false,
            local: false,
            muted: false,
            gate: None,
            bypassed: false,
            offline: false,
            control: 0,
            expires: u64::MAX,
            release: 0.,
            limit: u32::MAX,
        },
    )
}
fn phase_step(pitch: f64, rate: f64) -> f64 {
    (440. * ((pitch - 69.) / 12.).exp2() / rate).min(0.48)
}
impl Engine {
    fn end(&mut self, i: usize, port: &mut Port) {
        let v = &mut self.voices[i];
        if v.source == Source::Idle {
            return;
        }
        let ch = v.channel;
        self.plan.studio.release(i);
        self.plan.studio.message(v.track, port, 0x80, ch, v.key, 0);
        let reset = v.controls;
        let local = v.local;
        let track = v.track;
        self.release += v.last;
        v.source = Source::Idle;
        v.moving = false;
        v.moves_channel = false;
        if let Some(gesture) = self.gestures[i].take() {
            let _ = self.recycle.push(Finished::Tap(gesture));
        }
        if local {
            self.plan
                .studio
                .restore(i, track, port.offset, &self.voices);
            for axis in [Axis::Pressure, Axis::Slide] {
                if reset[axis as usize] != axis.initial() as u8 {
                    self.plan
                        .studio
                        .control(track, port, axis, ch, axis.initial() as u8);
                }
            }
        }
        if !local
            && !self
                .voices
                .iter()
                .any(|x| x.source != Source::Idle && !x.local && x.channel == ch)
        {
            for axis in Axis::ALL {
                if reset[axis as usize] != axis.initial() as u8 {
                    port.control(axis, ch, axis.initial() as u8);
                }
            }
        }
    }
    fn silence(&mut self, port: &mut Port, all: bool) {
        if all {
            self.entry.cancel();
            self.cancel_scale();
        }
        let mut used = 0u32;
        for i in 0..self.voices.len() {
            let v = self.voices[i];
            if v.source != Source::Idle && (all || matches!(v.source, Source::Score(_))) {
                if !v.local {
                    used |= 1 << v.channel;
                }
                self.end(i, port);
            }
        }
        for c in 0..16 {
            if used & (1 << c) != 0
                && !self
                    .voices
                    .iter()
                    .any(|v| v.source != Source::Idle && !v.local && v.channel == c)
            {
                port.message(0xe0, c, 0, 64)
            }
        }
        self.expires = 0;
    }
    fn release_by(&mut self, src: Source, port: &mut Port) {
        for i in 0..self.voices.len() {
            if self.voices[i].source == src {
                self.end(i, port)
            }
        }
    }
    fn channel(&self, track: u8) -> u8 {
        let o = self.plan.options;
        if let Some(unit) = self
            .plan
            .p
            .tracks
            .get(track as usize)
            .and_then(|t| t.external.as_ref())
        {
            let count = unit.channels.max(1);
            return (0..count)
                .find(|&c| {
                    !self
                        .voices
                        .iter()
                        .any(|v| v.source != Source::Idle && v.track == track && v.channel == c)
                })
                .unwrap_or_else(|| {
                    self.voices
                        .iter()
                        .filter(|v| v.track == track && v.source != Source::Idle)
                        .min_by_key(|v| v.serial)
                        .map_or(0, |v| v.channel)
                });
        }
        let base = o.first - 1;
        match o.routing {
            Routing::Single => base,
            Routing::Tracks => base.saturating_add(track).min(15),
            Routing::Voices => {
                let mut occupied = 0u32;
                let mut first = (u64::MAX, base);
                for v in self
                    .voices
                    .iter()
                    .filter(|v| v.source != Source::Idle && !v.local)
                {
                    occupied |= 1 << v.channel;
                    if v.serial < first.0 {
                        first = (v.serial, v.channel)
                    }
                }
                (base..base + o.channels)
                    .find(|c| occupied & (1 << c) == 0)
                    .unwrap_or(first.1)
            }
        }
    }
    fn start(&mut self, port: &mut Port, attack: Attack, gesture: Option<Gesture>) {
        let Attack {
            src,
            step,
            track,
            pitch,
            key,
            vel,
            until,
        } = attack;
        let ch = self.channel(track);
        // A preview can address a MIDI part without a score lane.
        let t = self.plan.p.tracks.get(track as usize);
        let wave = t.is_some_and(|t| t.has_synth());
        let external = t.and_then(|t| t.external.as_ref());
        let local = wave || external.is_some();
        let range = external.map_or(self.plan.options.bend, |u| u.bend);
        let exclusive = external.map_or(self.plan.options.routing == Routing::Voices, |u| {
            u.channels > 1
        });
        // A preview or a different number of earlier notes must not change
        // the transient when this same note plays again. Match the renderer.
        let (fx, seed) = match src {
            Source::Score(h) => {
                let hit = self.plan.hits[h];
                let note = &self.plan.p.tracks[hit.track].notes[hit.note];
                (note.modulation.fx, note.id)
            }
            _ => (
                gesture
                    .as_ref()
                    .map(|g| g.modulation.fx)
                    .unwrap_or_default(),
                self.serial.wrapping_add(1) as u32,
            ),
        };
        let bend = wheel(pitch, key, range);
        let (end, moving, moves_channel) = if let Source::Score(h) = src {
            let hit = self.plan.hits[h];
            let n = &self.plan.p.tracks[hit.track].notes[hit.note];
            let moving = !n.bend.is_empty() || n.modulation.has_controls();
            let midi = if external.is_some() {
                crate::rack::moves_channel(n)
            } else {
                moving
            };
            (hit.end, moving, midi)
        } else {
            let moving = gesture.is_some() || src == Source::Preview(BRUSH);
            (u32::MAX, moving, moving)
        };
        // Compatible static notes can share one part. A conflicting wheel
        // must never retune a held note: explicitly release the old voice.
        let next = Pitch {
            key,
            wheel: bend,
            moving: moves_channel,
        };
        let mut free = None;
        let mut oldest = (u64::MAX, 0);
        for i in 0..self.voices.len() {
            let v = self.voices[i];
            if v.source != Source::Idle
                && v.channel == ch
                && !wave
                && local == v.local
                && (!local || v.track == track)
                && (exclusive
                    || next
                        .conflict(Pitch {
                            key: v.key,
                            wheel: v.wheel,
                            moving: v.moves_channel,
                        })
                        .is_some())
            {
                self.end(i, port);
                self.status.steals.fetch_add(1, Relaxed);
            }
            if self.voices[i].source == Source::Idle {
                free = Some(i)
            } else if v.serial < oldest.0 {
                oldest = (v.serial, i)
            }
        }
        let i = free.unwrap_or_else(|| {
            self.end(oldest.1, port);
            self.status.steals.fetch_add(1, Relaxed);
            oldest.1
        });
        self.serial = self.serial.wrapping_add(1);
        self.gestures[i] = gesture;
        self.voices[i] = Voice {
            source: src,
            track,
            local,
            range,
            channel: ch,
            key,
            velocity: vel,
            wheel: bend,
            until,
            end,
            serial: self.serial,
            moving,
            moves_channel,
            controls: Axis::ALL.map(|a| a.initial() as u8),
            speed: phase_step(pitch, port.rate),
            amplitude: vel as f32 / 127. * 0.17,
            ..Default::default()
        };
        self.expires = self.expires.min(until);
        self.plan
            .studio
            .start(i, &self.voices[i], step, fx, seed, port);
        self.plan
            .studio
            .message(track, port, 0xe0, ch, (bend & 127) as u8, (bend >> 7) as u8);
        self.plan.studio.message(track, port, 0x90, ch, key, vel);
        self.plan
            .studio
            .depth(i, track, port.offset, dsp::UNITY, Some(fx));
        if moving {
            self.expression(i, port, true)
        }
    }
    fn expression(&mut self, i: usize, port: &mut Port, initial: bool) {
        let v = &mut self.voices[i];
        let (base, bend, modulation, phase) = match v.source {
            Source::Score(h) => {
                let hit = self.plan.hits[h];
                let note = &self.plan.p.tracks[hit.track].notes[hit.note];
                (
                    hit.pitch,
                    &note.bend,
                    &note.modulation,
                    (self.time - hit.begin as f64) / note.duration as f64,
                )
            }
            Source::Preview(_) => {
                let Some(g) = self.gestures[i].as_ref() else {
                    return;
                };
                (
                    g.pitch,
                    &g.bend,
                    &g.modulation,
                    (self.frame - g.start) as f64 / (v.until - g.start).max(1) as f64,
                )
            }
            _ => return,
        };
        let pitch = base + bend_at(bend, phase) / 100.;
        let value = wheel(pitch, v.key, v.range);
        if v.local {
            v.speed = phase_step(pitch, port.rate);
        }
        if v.wheel != value {
            v.wheel = value;
            self.plan.studio.message(
                v.track,
                port,
                0xe0,
                v.channel,
                (value & 127) as u8,
                (value >> 7) as u8,
            );
            v.speed = phase_step(pitch, port.rate)
        }
        if modulation.has_controls() {
            let raw = Axis::ALL.map(|axis| axis.value(modulation, phase));
            for axis in Axis::ALL {
                let idx = axis as usize;
                let next = raw[idx].round().clamp(0., 127.) as u8;
                if v.controls[idx] != next
                    || (initial && idx >= 2 && !axis.read(modulation).is_empty())
                {
                    self.plan
                        .studio
                        .control(v.track, port, axis, v.channel, next);
                    v.controls[idx] = next;
                }
            }
            self.plan
                .studio
                .depth(i, v.track, port.offset, dsp::from_controls(raw), None);
            v.depth.set(
                dsp::from_controls(raw),
                if initial {
                    0
                } else {
                    (port.rate * 0.001).round() as u32
                },
            );
        }
    }

    fn locate(&mut self, at: f64, port: &mut Port) {
        self.silence(port, false);
        self.time = self.wrap(at);
        // Anchor modulation to the musical start, independent of how many
        // blocks the host processed while the editor was open.
        self.control = 0;
        self.limit = u32::MAX;
        self.next = self
            .plan
            .hits
            .partition_point(|h| h.through as f64 <= self.time);
    }
    fn wrap(&self, time: f64) -> f64 {
        let p = &self.plan.p;
        if p.loop_on && time >= p.loop_end as f64 {
            p.loop_start as f64
                + (time - p.loop_start as f64).rem_euclid((p.loop_end - p.loop_start) as f64)
        } else {
            time
        }
    }
    fn input(&mut self, ev: Input, port: &mut Port) {
        if self.plan.options.run == Run::Gate {
            if ev.velocity > 0 {
                self.leave_excerpt(port);
                self.gate = Some(ev.id);
                self.local = false;
                self.locate(0., port)
            } else if self.gate == Some(ev.id) {
                self.gate = None;
                self.locate(0., port)
            }
        } else {
            let src = Source::Key(ev.id);
            self.release_by(src, port);
            if ev.velocity == 0 || !(0..=127).contains(&ev.key) {
                self.entry.up(ev.id);
                return;
            }
            let step = match &self.plan.octave {
                Some(map) => map.step(ev.key as u8),
                None => ev.key - 69,
            };
            let p = &self.plan.p;
            if !(-5 * p.edo..=4 * p.edo).contains(&step) {
                self.entry.up(ev.id);
                return;
            }
            let velocity = ev.velocity.clamp(1, 127) as u8;
            self.entry.down(ev.id, step, velocity);
            let pitch = midi(p.grid(), p.reference_hz, step, 0.);
            let k = key(pitch, &[], self.plan.options.bend).0;
            self.start(
                port,
                Attack {
                    src,
                    track: self.entry.track(),
                    step,
                    pitch,
                    key: k,
                    vel: velocity,
                    until: u64::MAX,
                },
                None,
            )
        }
    }
    fn schedule(&mut self, port: &mut Port, half: f64) {
        if self.time + half >= self.limit as f64 {
            self.limit = u32::MAX;
            for i in 0..self.voices.len() {
                let v = self.voices[i];
                if matches!(v.source, Source::Score(_)) {
                    if v.end as f64 <= self.time + half {
                        self.end(i, port)
                    } else {
                        self.limit = self.limit.min(v.end)
                    }
                }
            }
        }
        while let Some(&h) = self.plan.hits.get(self.next) {
            if h.begin as f64 > self.time + half {
                break;
            }
            let i = self.next;
            self.next += 1;
            if h.end as f64 <= self.time + half {
                continue;
            }
            let n = &self.plan.p.tracks[h.track].notes[h.note];
            let phase = (self.time - h.begin as f64) / n.duration as f64;
            let pitch = h.pitch + bend_at(&n.bend, phase) / 100.;
            self.start(
                port,
                Attack {
                    src: Source::Score(i),
                    track: h.track as u8,
                    step: n.step,
                    pitch,
                    key: h.key,
                    vel: h.vel,
                    until: u64::MAX,
                },
                None,
            );
            self.limit = self.limit.min(h.end)
        }
    }
    fn update_voices(&mut self, port: &mut Port) {
        if self.control == 0 {
            for i in 0..self.voices.len() {
                if self.voices[i].moving {
                    self.expression(i, port, false)
                }
            }
            self.control = (port.rate * 0.001).round().max(1.) as u32
        }
        self.control -= 1;
    }
    fn leave_excerpt(&mut self, port: &mut Port) {
        if self.plan.excerpt.is_none() {
            return;
        }
        self.silence(port, false);
        if let Some(mut main) = self.plan.other.take() {
            // Even a comparison that ends in its first block has been seen.
            main.excerpt_id = self.plan.excerpt_id;
            let old = std::mem::replace(&mut self.plan, main);
            self.plan.other = Some(old);
        }
        self.time = self.home;
        self.local = false;
        self.limit = u32::MAX;
        self.next = 0;
    }
    fn cancel_scale(&mut self) {
        self.scale_at = u64::MAX;
        if let Some(run) = self.scale.take() {
            let _ = self.recycle.push(Finished::Scale(run));
        }
    }
    /// Called after the instrument has filled the buffer. No allocation,
    /// pitch detection, locks or communication with the UI on this path.
    pub fn measure(&mut self, l: &[f32], r: &[f32], rate: f64, exclusive: bool) {
        let Some(run) = &self.scale else {
            return;
        };
        if run.probe.is_none() {
            return;
        }
        let isolated = exclusive
            && !self.running()
            && self
                .voices
                .iter()
                .all(|voice| matches!(voice.source, Source::Idle | Source::Preview(SCALE_TOKEN)));
        let Some(run) = self.scale.as_mut() else {
            return;
        };
        let offset = self
            .frame
            .wrapping_sub(run.origin)
            .wrapping_sub(l.len() as u64);
        if let Some(probe) = &mut run.probe
            && probe.copy(offset, rate, l, r, isolated)
            && run.index == run.pitches.len()
        {
            self.cancel_scale();
        }
    }
    fn next_scale_note(&mut self, port: &mut Port) {
        let Some(run) = self.scale.as_mut() else {
            return;
        };
        let (step, pitch) = run.pitches[run.index];
        let last = run.index + 1 == run.pitches.len();
        let duration = if last {
            run.last_duration
        } else {
            run.duration
        };
        let attack = Attack {
            src: Source::Preview(SCALE_TOKEN),
            track: run.track,
            step,
            pitch,
            key: key(pitch, &[], self.plan.options.bend).0,
            vel: run.velocity,
            until: self.frame + (port.rate * duration).round() as u64,
        };
        run.index += 1;
        if last {
            if run.probe.is_some() {
                // Keep the storage until the second note has sounded.
                self.scale_at = u64::MAX;
            } else {
                self.cancel_scale();
            }
        } else {
            // Round each absolute onset once. Long scales cannot accumulate
            // one rounding error per note at 44.1 kHz.
            self.scale_at =
                run.origin + (port.rate * run.interval * run.index as f64).round() as u64;
        }
        self.start(port, attack, None);
    }
    fn command(&mut self, c: Command, port: &mut Port) {
        if matches!(c, Command::Start(_) | Command::Stop(_) | Command::Seek(_)) {
            self.leave_excerpt(port);
        }
        match c {
            Command::Start(at) => {
                self.muted = false;
                if !self.follows {
                    self.local = true;
                    self.gate = None;
                    self.locate(at as f64, port)
                }
            }
            Command::Stop(at) => {
                self.local = false;
                self.muted = self.follows;
                self.gate = None;
                self.silence(port, true);
                self.locate(at as f64, port);
            }
            Command::Seek(at) => {
                if !self.follows {
                    self.locate(at as f64, port)
                }
            }
            Command::Scale(mut run) => {
                self.cancel_scale();
                self.release_by(Source::Preview(SCALE_TOKEN), port);
                run.origin = self.frame;
                self.scale_at = self.frame;
                self.scale = Some(run);
            }
            Command::Chord(v) => self.chord(v, port),
            Command::Brush(cents) => {
                let pitch = 69. + 12. * (self.plan.p.reference_hz / 440.).log2() + cents / 100.;
                let Some(v) = self
                    .voices
                    .iter_mut()
                    .find(|v| v.source == Source::Preview(BRUSH))
                else {
                    return;
                };
                let range = v.range;
                // Do not retrigger envelopes for each pointer event. Cross a
                // MIDI key boundary only when the configured range runs out.
                let next_key = if (pitch - f64::from(v.key)).abs() > f64::from(range) {
                    pitch.round().clamp(0., 127.) as u8
                } else {
                    v.key
                };
                let next = wheel(pitch, next_key, range);
                let key_changed = v.key != next_key;
                if key_changed {
                    self.plan
                        .studio
                        .message(v.track, port, 0x80, v.channel, v.key, 0);
                    v.key = next_key;
                }
                if key_changed || v.wheel != next {
                    self.plan.studio.message(
                        v.track,
                        port,
                        0xe0,
                        v.channel,
                        (next & 127) as u8,
                        (next >> 7) as u8,
                    );
                    v.wheel = next;
                }
                v.speed = phase_step(pitch, port.rate);
                if key_changed {
                    self.plan
                        .studio
                        .message(v.track, port, 0x90, v.channel, v.key, v.velocity);
                }
            }
            Command::Off(token) => {
                if token == SCALE_TOKEN {
                    self.cancel_scale();
                }
                self.release_by(Source::Preview(token), port);
            }
            Command::Tap {
                step,
                pitch,
                velocity,
                seconds,
                track,
                token,
                mut gesture,
            } => {
                if token != 0 {
                    self.release_by(Source::Preview(token), port)
                }
                let curve = if let Some(g) = gesture.as_mut() {
                    g.start = self.frame;
                    g.bend.as_slice()
                } else {
                    &[]
                };
                let range = self
                    .plan
                    .p
                    .tracks
                    .get(track as usize)
                    .and_then(|t| t.external.as_ref())
                    .map_or(self.plan.options.bend, |u| u.bend);
                let k = key(pitch, curve, range).0;
                let pitch = pitch + bend_at(curve, 0.) / 100.;
                self.start(
                    port,
                    Attack {
                        src: Source::Preview(token),
                        step,
                        track,
                        pitch,
                        key: k,
                        vel: velocity,
                        until: self.frame + (port.rate * seconds) as u64,
                    },
                    gesture,
                )
            }
        }
    }
    fn begin_block(&mut self, clock: Clock, n: usize, port: &mut Port, bpm: f64) {
        let mut reset = clock.reset != 0 || self.bypassed != (clock.bypass != 0);
        self.bypassed = clock.bypass != 0;
        reset |= self.offline != (clock.offline != 0);
        self.offline = clock.offline != 0;
        if self.retire.slots() > 0
            && let Some(next) = self.status.take()
        {
            if self.plan.excerpt.is_some() {
                // Replacing a comparison (including A/B in one block)
                // always starts from the original transport position.
                self.time = self.home;
                self.local = false;
            }
            let routing = self.plan.options != next.options
                || self.plan.p.grid() != next.p.grid()
                || self.plan.p.reference_hz != next.p.reference_hz;
            if routing {
                self.gate = None;
            }
            self.silence(
                port,
                routing || self.plan.studio.separate() || next.studio.separate(),
            );
            let old = std::mem::replace(&mut self.plan, next);
            port.bend = self.plan.options.bend;
            // Single producer and slots()>0 ensure the push succeeds.
            let _ = self.retire.push(old);
            self.status.steals.store(0, Relaxed);
            if let Some((from, _)) = self.plan.excerpt {
                self.home = self.time;
                self.local = true;
                self.gate = None;
                self.time = from as f64;
            }
            self.locate(self.time, port);
            reset |= routing;
        }
        self.plan.studio.setup(&self.plan.p, clock.rate, bpm);
        let follow = clock.playing != 0 && self.plan.options.run == Run::Song && !self.bypassed;
        if self.plan.excerpt.is_some()
            && (follow
                || self.bypassed
                || self.offline
                || self.transport_id > self.plan.transport_before
                || self.status.cancelled_excerpt.load(Acquire) == self.plan.excerpt_id)
        {
            self.leave_excerpt(port);
            reset = true;
        }
        let ppq = if clock.ppq.is_finite() { clock.ppq } else { 0. };
        let rate = bpm / (60. * clock.rate);
        let discontinuity = (self.expected - ppq).abs() > (rate * 2.5).max(0.00005);
        self.expected = ppq + n as f64 * rate;
        if reset || self.follows != follow || follow && discontinuity {
            self.silence(port, true);
            self.plan.studio.reset();
            if self.follows != follow || discontinuity {
                self.muted = false;
            }
            if follow || self.offline {
                self.local = false;
                self.gate = None
            }
            if self.follows && !follow {
                self.time = 0.
            }
            self.follows = follow;
            let start = if follow {
                self.host_time(ppq)
            } else {
                self.time
            };
            self.locate(start, port)
        }
        if self.bypassed {
            self.local = false;
            self.gate = None
        }
        let panic = self.status.panic.swap(false, AcqRel);
        while let Ok(c) = self.recv.pop() {
            // Count accepted moves in FIFO order, including ones discarded
            // on bypass or panic. The score mailbox is separate from this
            // queue, so an earlier seek may arrive alongside a newer preview.
            if let Some(at) = c.position() {
                self.transport_id += 1;
                if self.plan.excerpt.is_some() && self.transport_id <= self.plan.transport_before {
                    if matches!(c, Command::Stop(_)) {
                        self.silence(port, true);
                    }
                    self.home = f64::from(at);
                    continue;
                }
            }
            if !panic && !self.bypassed && !self.offline {
                self.command(c, port)
            } else {
                let owned = match c {
                    Command::Tap {
                        gesture: Some(g), ..
                    } => Finished::Tap(g),
                    Command::Scale(run) => Finished::Scale(run),
                    _ => continue,
                };
                let _ = self.recycle.push(owned);
            }
        }
        if panic {
            self.command(Command::Stop(0), port);
            self.plan.studio.reset();
            let o = self.plan.options;
            let count = match o.routing {
                Routing::Single => 1,
                Routing::Voices => o.channels,
                Routing::Tracks => (self.plan.p.tracks.len() as u8).min(17 - o.first),
            };
            for ch in o.first - 1..o.first - 1 + count {
                port.message(0xb0, ch, 64, 0);
                port.message(0xb0, ch, 123, 0);
                port.message(0xb0, ch, 120, 0);
                port.message(0xe0, ch, 0, 64);
            }
            self.release = 0.;
            self.status.steals.store(0, Relaxed);
        }
        if follow && !self.muted {
            let time = self.wrap(self.host_time(ppq));
            if (self.time - time).abs() > rate * PPQ as f64 * 2.5 {
                self.locate(time, port)
            } else {
                self.time = time
            }
        }
        self.entry.enable(
            !panic
                && !self.bypassed
                && !self.running()
                && !self.offline
                && clock.playing == 0
                && matches!(self.plan.options.run, Run::Keys | Run::Octave),
        );
        self.status.follows.store(follow, Relaxed)
    }
    fn host_time(&self, ppq: f64) -> f64 {
        (ppq - f64::from(self.plan.options.bar - 1) * self.plan.p.beats_per_bar as f64) * PPQ as f64
    }
    fn running(&self) -> bool {
        self.local || self.gate.is_some() || (self.follows && !self.muted)
    }
    pub fn process(
        &mut self,
        clock: Clock,
        left: &mut [f32],
        right: &mut [f32],
        events: &[Input],
        emit: &mut Emit,
    ) {
        let n = left.len();
        if n == 0 || n != right.len() || !(1000.0..=2000000.).contains(&clock.rate) {
            return;
        }
        let mut port = Port {
            send: emit,
            bend: self.plan.options.bend,
            offset: 0,
            rate: clock.rate,
        };
        let bpm = if (1.0..=2000.).contains(&clock.bpm) {
            clock.bpm
        } else {
            self.plan.p.bpm
        };
        self.begin_block(clock, n, &mut port, bpm);
        let inc = PPQ as f64 * bpm / (clock.rate * 60.);
        let half = 0.5 * inc;
        let mut input = 0;
        for i in 0..n {
            port.offset = i as u32;
            while input < events.len() && events[input].offset <= i as i32 {
                if !self.bypassed {
                    self.input(events[input], &mut port)
                }
                input += 1
            }
            if self.frame >= self.expires {
                self.expires = u64::MAX;
                for j in 0..self.voices.len() {
                    let v = self.voices[j];
                    if v.source != Source::Idle {
                        if self.frame >= v.until {
                            self.end(j, &mut port)
                        } else {
                            self.expires = self.expires.min(v.until)
                        }
                    }
                }
            }
            if self.frame >= self.scale_at {
                self.next_scale_note(&mut port);
            }
            if self.running() {
                let p = &self.plan.p;
                let length = self.plan.excerpt.map_or_else(|| p.length(), |(_, to)| to) as f64;
                if p.loop_on && self.time + half >= p.loop_end as f64 {
                    let start = p.loop_start as f64 + (self.time - p.loop_end as f64);
                    self.plan.next_pass();
                    self.plan.studio.setup(&self.plan.p, clock.rate, bpm);
                    self.locate(start, &mut port)
                } else if self.time + half >= length {
                    self.silence(&mut port, false);
                    self.time = length;
                    self.leave_excerpt(&mut port);
                    self.local = false;
                    self.gate = None;
                    self.muted = self.follows
                }
                if self.running() {
                    self.schedule(&mut port, half);
                }
            }
            self.update_voices(&mut port);
            if self.running() {
                self.time += inc;
            }
            self.frame = self.frame.wrapping_add(1);
            self.plan.studio.setup(&self.plan.p, clock.rate, bpm);
            let monitor = clock.tone != 0 && !self.bypassed;
            if monitor {
                self.release *= 0.986;
                if self.release.abs() < 1e-8 {
                    self.release = 0.;
                }
            } else {
                self.release = 0.;
            }
            let [l, r] = self.plan.studio.frame(
                &mut self.voices,
                monitor,
                &self.plan.p,
                self.time.max(0.) as u32,
                i % 32 == 0,
            );
            left[i] = (l + self.release).clamp(-0.95, 0.95);
            right[i] = (r + self.release).clamp(-0.95, 0.95);
            let first = i / N * N;
            if i + 1 == n || i + 1 == first + N {
                let beat = self.time / PPQ as f64 - (i + 1 - first) as f64 * bpm / 60. / clock.rate;
                self.plan.studio.flush(
                    &mut left[first..=i],
                    &mut right[first..=i],
                    beat,
                    self.frame as f64 - (i + 1 - first) as f64,
                    self.plan.p.master,
                    self.offline,
                );
            }
        }
        self.status.bpm.store((bpm * 100.).round() as u32, Relaxed);
        self.status
            .position
            .store(self.time.max(0.) as u32, Relaxed);
        self.status
            .excerpt
            .store(self.plan.excerpt.is_some(), Release);
        self.status.variant.store(
            self.plan.alternate.as_ref().is_some_and(|p| p.variant),
            Relaxed,
        );
        self.status.running.store(self.running(), Release);
        self.status
            .processed_transport
            .store(self.transport_id, Release);
        self.status
            .processed_excerpt
            .store(self.plan.excerpt_id, Release)
    }
}
impl Voice {
    fn last_sample(&self) -> f32 {
        let a = std::f32::consts::TAU * self.phase as f32;
        self.level * (a.sin() + 0.12 * (a * 2.).sin())
    }
}

#[cfg(test)]
mod tests;
