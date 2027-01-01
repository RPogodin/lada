//! The instrument plug-ins play incoming notes only. They never access
//! the piano roll, a workspace, an audio device or a sequencer clock.
//! Build complete sound changes on the control thread. Only move ownership
//! into the callback and send retired instruments back for destruction.
mod recall;
use super::{
    Kind, Program,
    parameters::{self, BYPASS, FIRST, MIDI, MIDI_STRIDE, N, OUTPUT},
    pattern::{self, Clip, Pattern},
};
use crate::{
    Result,
    instrument::{Ambience, Instrument, Voice},
    modulation::dsp,
    music::Track,
    temperament::Grid,
};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::{
    Arc,
    atomic::{
        AtomicBool, AtomicPtr, AtomicU32, AtomicU64,
        Ordering::{AcqRel, Acquire, Relaxed, Release},
    },
};

type Pair = [f32; 2];
const POLY: usize = 48;
const MONITOR: usize = 16;
// Slots 0–7 are human key presses. Auto previews and pad gestures
// must not teach Fit their own note lengths.
const SINGLE_ID: i32 = 20;
const PAD_ID: i32 = 32;
const CHANNELS: usize = MONITOR + 1;
const TAIL_SECONDS: f64 = 6.0;

#[derive(Clone, Copy, Default)]
#[repr(C)]
pub(super) struct Event {
    pub offset: u32,
    pub kind: u16,
    pub channel: u16,
    pub key: u32,
    pub id: i32,
    pub value: f64,
    pub tuning: f64,
}

#[derive(Clone, Copy)]
struct Channel {
    bend: f64,
    pressure: f32,
    slide: f32,
    expression: f32,
    pedal: bool,
    wheel: f32,
}
impl Default for Channel {
    fn default() -> Self {
        Self {
            bend: 0.,
            pressure: 0.,
            slide: 0.,
            expression: 1.,
            pedal: false,
            wheel: 0.,
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Key {
    voice: Voice,
    preview: Option<crate::rift::Patch>,
    tone: dsp::Processor,
    params: dsp::Smoother,
    motion: recall::Motion,
    serial: u64,
    channel: usize,
    key: i32,
    id: i32,
    gain: f32,
    fine: f64,
    pitch: f64,
    step: f64,
    target: f64,
    ramp: u32,
    pressure: f32,
    bright: f32,
    pan: f32,
    volume: f32,
    down: bool,
    off: bool,
    age: u64,
    last: Pair,
}
impl Key {
    fn tune(&mut self, c: Channel, settings: Settings, rate: f64, immediate: bool) {
        // A connected Lada track already computed every microtonal pitch.
        // Only its MIDI voices use concert keys. The local keyboard, pad and
        // stored sound retain their tuning and shift for private auditions.
        let (reference, degree, range) = if settings.from_track && self.channel != MONITOR {
            (440., f64::from(self.key - 69) * 100., 2400.)
        } else {
            (
                settings.reference,
                settings.grid.cents(self.key - 69 + settings.transpose),
                settings.bend,
            )
        };
        let hz = reference
            * ((degree + self.fine + self.pitch + c.bend * range) / 1200.)
                .clamp(-14., 14.)
                .exp2();
        self.target = (hz / rate).clamp(0.0000001, 0.499);
        self.ramp = if immediate {
            0
        } else {
            (rate * 0.00085) as u32
        };
        if self.ramp == 0 {
            self.step = self.target;
        }
    }
    fn expression(&mut self, c: Channel, ramp: u32) {
        let mut v = dsp::UNITY;
        v[0] = self.pressure.max(c.pressure);
        v[1] = (self.bright + c.slide + c.wheel * 0.74).clamp(-1., 1.);
        v[2] = self.volume * c.expression;
        v[7] = self.pan;
        self.params.set(v, ramp);
    }
    fn frame(&mut self, sound: &Instrument, rate: f64) -> Pair {
        if self.motion.next == self.age {
            self.motion_frame(rate);
        }
        if self.ramp > 0 {
            self.step += (self.target - self.step) / f64::from(self.ramp);
            self.ramp -= 1;
        }
        let mut expr = self.params.frame();
        let v = if let Some(patch) = self.preview {
            self.voice.frame(
                &Instrument::Rift(patch),
                self.step,
                self.off,
                Some(&mut expr),
            )
        } else {
            self.voice
                .frame(sound, self.step, self.off, Some(&mut expr))
        };
        let [m, s] = if expr == dsp::UNITY {
            v
        } else {
            self.tone.run(v, expr, 48000. / rate as f32)
        };
        self.last = [(m + s) * self.gain, (m - s) * self.gain];
        self.age += 1;
        if self.off && self.voice.quiet() {
            self.serial = 0;
        }
        self.last
    }
}
#[derive(Clone, Copy)]
struct Settings {
    from_track: bool,
    grid: Grid,
    reference: f64,
    transpose: i32,
    bend: f64,
}
#[derive(Copy, Clone)]
struct Playing<'a> {
    channels: &'a [Channel; CHANNELS],
    rate: f64,
    bpm: f32,
    serial: u64,
    clock: f64,
}
struct Layer {
    instrument: Instrument,
    space: Option<Ambience>,
    settings: Settings,
    keys: Box<[Key]>,
    length: usize,
    correction: Pair,
    tail: u64,
}
impl Layer {
    fn new(p: &Program, from_track: bool) -> Self {
        let mut t = Track::new(1, p.name.clone(), 1);
        p.apply(&mut t).expect("checked program");
        Self {
            instrument: Instrument::from_track(&t, p.grid()).expect("checked instrument"),
            space: Ambience::from_track(&t),
            settings: Settings {
                from_track,
                grid: p.grid(),
                reference: p.reference_hz,
                transpose: p.transpose,
                bend: f64::from(p.bend) * 100.,
            },
            keys: vec![Key::default(); POLY].into_boxed_slice(),
            length: 0,
            correction: [0.; 2],
            tail: 0,
        }
    }
    fn reset(&mut self) {
        self.length = 0;
        self.correction = [0.; 2];
        self.tail = 0;
        if let Some(s) = &mut self.space {
            s.clear();
        }
    }
    fn stop_clip(&mut self) {
        for k in &mut self.keys[..self.length] {
            if k.channel == MONITOR && k.id >= pattern::BASE {
                k.off = true;
                k.down = false;
            }
        }
    }
    fn clear_preview(&mut self) {
        let mut i = 0;
        while i < self.length {
            if self.keys[i].channel == MONITOR {
                self.length -= 1;
                self.keys.swap(i, self.length);
            } else {
                i += 1;
            }
        }
        // A host can enter an offline pass without toggling setProcessing.
        // Do not carry monitor reflections or voice-steal ramps into it.
        self.correction = [0.; 2];
        if let Some(s) = &mut self.space {
            s.clear();
        }
        if self.length == 0 {
            self.tail = 0;
        }
    }
    fn release(
        &mut self,
        e: Event,
        c: Channel,
        clock: f64,
        rate: f64,
        monitor: Option<(&Shared, &mut recall::Recall)>,
    ) {
        let Some(k) = self.keys[..self.length]
            .iter_mut()
            .filter(|k| {
                k.channel == usize::from(e.channel)
                    && k.down
                    && if e.id >= 0 {
                        k.id == e.id
                    } else {
                        k.key == e.key as i32
                    }
            })
            .min_by_key(|k| k.serial)
        else {
            return;
        };
        k.down = false;
        k.off = !c.pedal;
        if let Some((shared, recent)) = monitor
            && !(k.channel == MONITOR && k.id >= SINGLE_ID)
            && k.age > 0
        {
            let duration = k.age as f64 / rate;
            let start = (clock + e.offset as f64 / rate - duration).max(0.);
            if recent.remember(k, start, duration, rate) {
                shared.can_recall.store(true, Release);
            }
            if matches!(self.instrument, Instrument::Rift(_)) {
                shared.phrase.record(crate::rift::Played {
                    start,
                    duration: duration as f32,
                    hz: (k.step * rate) as f32,
                    velocity: (k.gain.powf(1. / 1.33) * 127.).round() as u8,
                });
            }
        }
    }
    fn start(&mut self, mut key: Key, c: Channel, rate: f64, bpm: f32) {
        key.voice = Voice::new(
            &self.instrument,
            rate as f32,
            bpm,
            (if key.channel == MONITOR {
                (key.id + 1) as u32
            } else {
                key.serial as u32
            })
            .wrapping_mul(2654435761),
            key.gain,
            key.key - 69 + self.settings.transpose,
            (0, 0.),
        );
        if !key.motion.reading || key.age == 0 {
            key.tune(c, self.settings, rate, true);
            key.expression(c, 0);
            key.recall_start(rate);
        }
        if let Some(Ambience::Rift(field)) = &mut self.space
            && let Voice::Rift(voice) = &mut key.voice
        {
            let hz = (key.step * rate) as f32;
            voice.charge = if key.channel == MONITOR {
                if matches!(key.id, pattern::BASE | recall::BASE | SINGLE_ID | PAD_ID) {
                    field.preview = Default::default();
                }
                field.audition(hz, rate as f32, key.gain)
            } else {
                field.strike(hz, rate as f32, key.gain)
            };
        }
        let index = if self.length < POLY {
            self.length += 1;
            self.length - 1
        } else {
            // Prefer a tail, then the oldest held key. Decay the displaced
            // sample rather than introducing a full-scale discontinuity.
            let (i, k) = self
                .keys
                .iter()
                .enumerate()
                .min_by_key(|(_, k)| (!k.off, k.down, k.serial))
                .unwrap();
            for (dst, s) in self.correction.iter_mut().zip(k.last) {
                *dst += s;
            }
            i
        };
        self.keys[index] = key;
    }
    fn expression(&mut self, e: Event, channels: &[Channel; CHANNELS], rate: f64) {
        let v = e.value.clamp(0., 1.) as f32;
        for k in &mut self.keys[..self.length] {
            if k.off {
                continue;
            }
            if e.kind == 3 {
                if k.channel != usize::from(e.channel)
                    || (if e.id >= 0 {
                        k.id != e.id
                    } else {
                        k.key != e.key as i32
                    })
                {
                    continue;
                }
            } else if e.id < 0 || k.id != e.id || k.channel == MONITOR {
                continue;
            }
            let c = channels[k.channel];
            match e.kind {
                3 => k.pressure = v,
                4 => {
                    k.pitch = (e.value - 0.5) * 24000.;
                    k.tune(c, self.settings, rate, false);
                }
                5 => k.pan = 2. * v - 1.,
                6 => k.volume = v * 4.,
                7 => k.bright = 2. * v - 1.,
                _ => continue,
            }
            k.expression(c, (rate * 0.002) as u32);
        }
    }
    fn controller(&mut self, number: usize, control: usize, c: Channel, rate: f64) {
        for k in &mut self.keys[..self.length] {
            if k.channel != number {
                continue;
            }
            if control == 6 {
                k.serial = 0;
                k.down = false;
                k.off = true;
                continue;
            }
            if k.off {
                continue;
            }
            if control == 5 {
                k.down = false;
            }
            if !k.down && !c.pedal {
                k.off = true;
                continue;
            }
            if control == 0 || control == 8 {
                k.tune(c, self.settings, rate, false);
            }
            if matches!(control, 1 | 2 | 4 | 7 | 8) {
                k.expression(c, (rate * 0.002) as u32);
            }
        }
    }
    fn note(
        &mut self,
        e: Event,
        p: Playing,
        recent: &mut recall::Recall,
        monitor: Option<&Shared>,
    ) {
        let Playing {
            channels,
            rate,
            bpm,
            serial,
            clock,
        } = p;
        let ch = usize::from(e.channel);
        if matches!(e.kind, 1 | 2) {
            if e.kind == 2 || e.value <= 0. {
                self.release(e, channels[ch], clock, rate, monitor.map(|s| (s, recent)));
            } else {
                if e.id >= 0 {
                    for k in &mut self.keys[..self.length] {
                        if k.id == e.id && k.channel == ch && !k.off {
                            k.down = false;
                            k.off = true;
                        }
                    }
                }
                let motion = if monitor.is_some() && (ch != MONITOR || e.id < SINGLE_ID) {
                    recall::Motion::recording(rate)
                } else {
                    recent.motion(e).unwrap_or_default()
                };
                let key = Key {
                    motion,
                    serial,
                    channel: ch,
                    key: e.key as i32,
                    id: e.id,
                    gain: (e.value.min(1.) as f32).powf(1.33),
                    fine: e.tuning.clamp(-12000., 12000.),
                    volume: 1.,
                    down: true,
                    ..Default::default()
                };
                self.start(key, channels[ch], rate, bpm);
            }
        } else if e.kind == 9 && ch == MONITOR {
            for k in &mut self.keys[..self.length] {
                if k.channel == MONITOR
                    && k.id == PAD_ID
                    && k.down
                    && let Voice::Rift(v) = &mut k.voice
                {
                    v.finger = Some([
                        e.value.clamp(0., 100.) as f32,
                        e.tuning.clamp(0., 100.) as f32,
                    ]);
                }
            }
        } else if e.kind == 8 {
            for k in &mut self.keys[..self.length] {
                if k.channel == MONITOR {
                    k.down = false;
                    k.off = true;
                }
            }
        } else {
            self.expression(e, channels, rate);
        }
    }
    fn frame(&mut self, rate: f64, bpm: f32) -> Pair {
        if self.length == 0 && self.tail == 0 {
            return [0.; 2];
        }
        let mut result = self.correction;
        for v in &mut self.correction {
            *v *= 0.971;
            if v.abs() < 1e-12 {
                *v = 0.;
            }
        }
        if self.length > 0 {
            self.tail = (TAIL_SECONDS * rate) as u64;
        } else {
            self.tail -= 1;
        }
        let mut i = 0;
        while i < self.length {
            let k = &mut self.keys[i];
            // A lost cursor or a destroyed editor must not sustain a note.
            if k.channel == MONITOR && k.age >= (rate * 30.) as u64 {
                k.off = true;
                k.down = false;
            }
            if let Voice::Rift(v) = &mut k.voice {
                v.bpm = bpm;
            }
            let [l, r] = if k.serial == 0 {
                [0.; 2]
            } else {
                k.frame(&self.instrument, rate)
            };
            result[0] += l;
            result[1] += r;
            if k.serial == 0 {
                self.length -= 1;
                self.keys.swap(i, self.length);
            } else {
                i += 1;
            }
        }
        if let Some(space) = &mut self.space {
            result = space.run(result, rate as f32, bpm);
        }
        result
    }
    fn set(&mut self, id: usize, value: f32) {
        match &mut self.instrument {
            Instrument::Rift(p) => {
                parameters::set_rift(p, id, value);
                if let Some(Ambience::Rift(f)) = &mut self.space {
                    f.set(p);
                }
            }
            Instrument::Wave(w) => w.set_live(id, value),
        }
    }
}

// One-slot latest-value mailbox. No skipped sessions to play in order
// when the host resumes a suspended processor after several preset edits.
#[derive(Default)]
struct Mailbox(AtomicPtr<Layer>);
impl Mailbox {
    fn exchange(&self, next: Option<Box<Layer>>) -> Option<Box<Layer>> {
        let p = next.map_or(std::ptr::null_mut(), Box::into_raw);
        let previous = self.0.swap(p, AcqRel);
        if previous.is_null() {
            None
        } else {
            // SAFETY: every non-null pointer is from Box::into_raw above.
            // Swap gives its sole owner the exclusive right to recover it.
            Some(unsafe { Box::from_raw(previous) })
        }
    }
}
impl Drop for Mailbox {
    fn drop(&mut self) {
        drop(self.exchange(None));
    }
}

struct Shared {
    phrase: super::phrase::Phrase,
    pending: Mailbox,
    trial: Mailbox,
    trying: AtomicBool,
    values: [AtomicU32; N],
    preview_stop: AtomicBool,
    playing: AtomicBool,
    can_recall: AtomicBool,
    preview_mask: [AtomicU32; 4],
    // One coherent snapshot per voice even if the UI reads while a block
    // completes. The upper half holds pressure and signed slide, bits
    // 31..22 the note, 21..14 brightness and 13..0 path position.
    cursors: [AtomicU64; POLY],
    meter: [AtomicU32; 2],
    charge: AtomicU32,
    note: AtomicU32,
    hits: AtomicU32,
    voices: AtomicU32,
    bpm: AtomicU32,
}

pub(super) struct Control {
    pub kind: Kind,
    pub from_track: bool,
    #[cfg(feature = "plugin")]
    pub link: Option<super::link::Server>,
    #[cfg(feature = "plugin")]
    pub revision: u64,
    program: Program,
    shared: Arc<Shared>,
    keys: Producer<(Event, Option<crate::rift::Patch>)>,
    retired: Consumer<Box<Layer>>,
}
pub(super) struct Audio {
    shared: Arc<Shared>,
    keys: Consumer<(Event, Option<crate::rift::Patch>)>,
    retired: Producer<Box<Layer>>,
    layer: Box<Layer>,
    previous: Option<Box<Layer>>,
    trial: Option<Box<Layer>>,
    trial_mix: f32,
    trial_wanted: bool,
    clip: Clip,
    recent: recall::Recall,
    preview_dirty: bool,
    pub offline: bool,
    fade: u32,
    channels: [Channel; CHANNELS],
    serial: u64,
    clock: f64,
    bpm: f32,
    rate: f64,
    kind: Kind,
    target: [f32; N],
    current: [f32; N],
    dirty: u32,
    output: f32,
}
pub(super) fn pair(kind: Kind) -> (Control, Audio) {
    let program = Program::factory(kind, 1).expect("factory sound");
    let values = program.values(kind);
    let shared = Arc::new(Shared {
        phrase: Default::default(),
        pending: Mailbox::default(),
        trial: Mailbox::default(),
        trying: AtomicBool::new(false),
        values: values.map(|v| AtomicU32::new(v.to_bits())),
        preview_stop: AtomicBool::new(false),
        playing: AtomicBool::new(false),
        can_recall: AtomicBool::new(false),
        preview_mask: Default::default(),
        cursors: std::array::from_fn(|_| AtomicU64::new(0)),
        meter: Default::default(),
        charge: Default::default(),
        note: Default::default(),
        hits: Default::default(),
        voices: Default::default(),
        bpm: AtomicU32::new(120_f32.to_bits()),
    });
    let (keys, events) = RingBuffer::new(128);
    let (retire, retired) = RingBuffer::new(4);
    let audio = Audio {
        shared: shared.clone(),
        keys: events,
        retired: retire,
        layer: Box::new(Layer::new(&program, false)),
        previous: None,
        trial: None,
        trial_mix: 0.,
        trial_wanted: false,
        clip: Clip::default(),
        recent: recall::Recall::default(),
        preview_dirty: false,
        offline: false,
        fade: 0,
        channels: [Channel::default(); CHANNELS],
        serial: 0,
        clock: 0.,
        bpm: 120.,
        rate: 48000.,
        kind,
        target: values,
        current: values,
        dirty: 0,
        output: values[OUTPUT],
    };
    (
        Control {
            kind,
            from_track: false,
            #[cfg(feature = "plugin")]
            link: None,
            #[cfg(feature = "plugin")]
            revision: 0,
            program,
            shared,
            keys,
            retired,
        },
        audio,
    )
}

impl Control {
    /// Negotiated by the containing host once, before the first process call.
    #[cfg(any(test, feature = "plugin"))]
    pub fn follow_track(&mut self) {
        if !self.from_track {
            self.from_track = true;
            let layer = Box::new(Layer::new(&self.program, true));
            drop(self.shared.pending.exchange(Some(layer)));
        }
    }

    pub fn end_trial(&self) {
        self.shared.trying.store(false, Release);
        drop(self.shared.trial.exchange(None));
    }

    /// The musician may temporarily hear a proposal on their own keyboard
    /// or in a playing arrangement. The saved program and automation stay live.
    #[cfg(any(test, feature = "plugin"))]
    pub fn try_sound(&mut self, p: &Program) -> Result<()> {
        if p.check()? != self.kind {
            return Err("Wrong instrument".into());
        }
        let mut current = self.snapshot();
        current.rift = p.rift;
        current.wave = p.wave.clone();
        while let Ok(old) = self.retired.pop() {
            drop(old);
        }
        let layer = Box::new(Layer::new(&current, self.from_track));
        drop(self.shared.trial.exchange(Some(layer)));
        self.shared.trying.store(true, Release);
        Ok(())
    }

    #[cfg(any(test, feature = "plugin"))]
    pub fn snapshot(&self) -> Program {
        let mut p = self.program.clone();
        let values = std::array::from_fn(|i| self.get(i));
        p.merge(self.kind, &values);
        p
    }
    #[cfg(any(test, feature = "plugin"))]
    pub fn get(&self, id: usize) -> f32 {
        self.shared
            .values
            .get(id)
            .map_or(0., |v| f32::from_bits(v.load(Acquire)))
    }
    #[cfg(any(test, feature = "plugin"))]
    pub fn param(&self, id: usize, value: f32) -> bool {
        if !value.is_finite() || !parameters::all(self.kind).any(|p| p.id == id) {
            return false;
        }
        self.shared.values[id].store(value.clamp(0., 1.).to_bits(), Release);
        true
    }
    // Keep host automation independent of an open editor. The web view
    // submits the snapshot it edited as well as the new values. Only
    // parameters actually touched by that gesture may become host edits.
    #[cfg(any(test, feature = "plugin"))]
    pub fn edit(&mut self, base: &Program, mut next: Program) -> Result<u32> {
        if base.check()? != self.kind || next.check()? != self.kind {
            return Err("Выберите Lada Wave или Lada Rift".into());
        }
        if base.name != self.program.name || base.rebuilds(&self.program, self.kind) {
            return Err("Звук в DAW изменился. Повторите правку".into());
        }
        let prior = base.values(self.kind);
        let mut values = next.values(self.kind);
        let mut touched = 0;
        for param in parameters::all(self.kind) {
            let id = param.id;
            if prior[id] != values[id] {
                touched |= 1u32 << id;
            } else {
                values[id] = self.get(id);
            }
        }
        next.merge(self.kind, &values);
        self.replace(next, touched)?;
        Ok(touched)
    }
    pub fn load(&mut self, program: Program) -> Result<()> {
        self.replace(program, u32::MAX)
    }
    pub(super) fn replace(&mut self, program: Program, touched: u32) -> Result<()> {
        if program.check()? != self.kind {
            return Err("Выберите Lada Wave или Lada Rift".into());
        }
        // Retired layers own heap buffers. Only a control operation may free them.
        while let Ok(old) = self.retired.pop() {
            drop(old);
        }
        self.end_trial();
        let layer = self
            .program
            .rebuilds(&program, self.kind)
            .then(|| Box::new(Layer::new(&program, self.from_track)));
        let v = program.values(self.kind);
        for p in parameters::all(self.kind) {
            if touched & (1 << p.id) != 0 {
                self.shared.values[p.id].store(v[p.id].to_bits(), Release);
            }
        }
        if layer.is_some() {
            drop(self.shared.pending.exchange(layer));
        }
        #[cfg(feature = "plugin")]
        {
            self.revision = self.revision.wrapping_add(1);
        }
        self.program = program;
        Ok(())
    }
    pub fn pattern(&mut self, which: Option<Pattern>, key: u8) -> Result<()> {
        if key > 127 {
            return Err("Проверьте настройки инструмента".into());
        }
        let id = match which {
            Some(Pattern::Riff) => 1,
            Some(Pattern::Chords) => 2,
            Some(Pattern::Burst) => 3,
            None => 0,
        };
        self.queue_pattern(id, key)
    }
    #[cfg(any(test, feature = "plugin"))]
    pub fn recall(&mut self) -> Result<()> {
        if !self.shared.can_recall.load(Acquire) {
            return Err("Сначала сыграйте или нарисуйте несколько нот".into());
        }
        self.queue_pattern(4, 0)
    }
    fn queue_pattern(&mut self, id: i32, key: u8) -> Result<()> {
        let e = Event {
            kind: 10,
            id,
            key: u32::from(key),
            channel: MONITOR as u16,
            ..Event::default()
        };
        if self.keys.push((e, None)).is_err() {
            self.shared.preview_stop.store(true, Release);
            return Err("MIDI · 128".into());
        }
        Ok(())
    }
    #[cfg(any(test, feature = "plugin"))]
    pub fn monitor(&mut self, key: u8, id: u16, velocity: f64, cents: f64) -> Result<()> {
        self.enqueue(key, id, velocity, cents, None)
    }
    #[cfg(any(test, feature = "plugin"))]
    fn enqueue(
        &mut self,
        key: u8,
        id: u16,
        velocity: f64,
        cents: f64,
        preview: Option<crate::rift::Patch>,
    ) -> Result<()> {
        if key > 127
            || i32::from(id) >= pattern::BASE
            || !(0.0..=1.0).contains(&velocity)
            || !(-2400.0..=2400.0).contains(&cents)
        {
            return Err("Проверьте настройки инструмента".into());
        }
        let e = Event {
            kind: if velocity > 0. { 1 } else { 2 },
            channel: MONITOR as u16,
            key: u32::from(key),
            id: i32::from(id),
            value: velocity,
            tuning: cents,
            offset: 0,
        };
        if self.keys.push((e, preview)).is_err() {
            self.shared.preview_stop.store(true, Release);
            return Err("MIDI · 128".into());
        }
        Ok(())
    }
    #[cfg(any(test, feature = "plugin"))]
    pub fn replay(&mut self, key: u8, patch: crate::rift::Patch) -> Result<()> {
        if self.kind != Kind::Rift {
            return Err("Выберите Lada Wave или Lada Rift".into());
        }
        patch.check()?;
        self.enqueue(key, PAD_ID as u16, 0.84, 0., Some(patch))
    }
    #[cfg(any(test, feature = "plugin"))]
    pub fn pad(&mut self, point: Option<[f64; 2]>, key: Option<u8>, velocity: f64) -> Result<()> {
        if self.kind != Kind::Rift
            || point.is_some_and(|p| p.iter().any(|v| !(0.0..=100.).contains(v)))
        {
            return Err("Проверьте время и координаты жеста Rift".into());
        }
        if let Some(key) = key {
            self.monitor(key, PAD_ID as u16, velocity, 0.)?;
        }
        if let Some([x, y]) = point
            && self
                .keys
                .push((
                    Event {
                        kind: 9,
                        channel: MONITOR as u16,
                        id: PAD_ID,
                        value: x,
                        tuning: y,
                        ..Default::default()
                    },
                    None,
                ))
                .is_err()
        {
            self.shared.preview_stop.store(true, Release);
            return Err("MIDI · 128".into());
        }
        Ok(())
    }
    #[cfg(any(test, feature = "plugin"))]
    pub fn quiet(&mut self) {
        if self
            .keys
            .push((
                Event {
                    kind: 8,
                    ..Default::default()
                },
                None,
            ))
            .is_err()
        {
            self.shared.preview_stop.store(true, Release);
        }
    }
    #[cfg(any(test, feature = "plugin"))]
    pub fn profile(&self) -> Result<crate::rift::Profile> {
        self.shared.phrase.profile()
    }
    #[cfg(any(test, feature = "plugin"))]
    pub fn bpm(&self) -> f32 {
        f32::from_bits(self.shared.bpm.load(Relaxed))
    }
    #[cfg(any(test, feature = "plugin"))]
    pub fn activity(&self) -> serde_json::Value {
        let s = &self.shared;
        let peaks = s.meter.each_ref().map(|x| f32::from_bits(x.load(Relaxed)));
        let keys = s.preview_mask.each_ref().map(|x| x.load(Relaxed));
        let count = s.voices.load(Relaxed);
        let cursors = if self.kind == Kind::Rift {
            s.cursors[..count as usize]
                .iter()
                .filter_map(|cell| {
                    let v = cell.load(Relaxed);
                    let level = (v >> 14) & 255;
                    (level > 0).then_some([
                        ((v >> 22) & 1023) as f32,
                        (v & 16383) as f32 / 16383.,
                        level as f32 / 255.,
                        (v >> 48) as f32 / 65535.,
                        ((v >> 32) as i16) as f32 / 32767.,
                    ])
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        serde_json::json!({"playing":s.playing.load(Relaxed),"canRecall":s.can_recall.load(Acquire),"charge":f32::from_bits(s.charge.load(Relaxed)),"cursors":cursors,"trying":s.trying.load(Acquire),"phrase":s.phrase.count(),"keys":keys,"peaks":peaks,"bpm":self.bpm(),
            "voices":count,"note":s.note.load(Relaxed),"hits":s.hits.load(Relaxed)})
    }
}
impl Audio {
    fn play_held(&self, next: &mut Layer) {
        let rate = self.rate;
        for k in &self.layer.keys[..self.layer.length] {
            if !k.off {
                let key = Key {
                    voice: Voice::Off,
                    // Keep the gesture clock and touch across a preset
                    // change, even if a key is still held or replaying.
                    tone: Default::default(),
                    last: [0.; 2],
                    ..*k
                };
                next.start(key, self.channels[k.channel], rate, self.bpm);
            }
        }
    }
    // Fade back to the original before switching between two proposals.
    // The original always receives MIDI and automation. Offline bounces
    // use exactly that original signal even while a trial is selected.
    fn trial(&mut self, reset: bool) {
        let pending = !self.shared.trial.0.load(Acquire).is_null();
        let wanted = self.shared.trying.load(Acquire);
        if reset || self.offline {
            self.trial_mix = 0.;
        }
        if self.trial_mix == 0. && self.retired.slots() > 0 {
            if (pending || !wanted)
                && let Some(old) = self.trial.take()
            {
                let returned = self.retired.push(old);
                debug_assert!(returned.is_ok());
            }
            if self.trial.is_none()
                && pending
                && wanted
                && let Some(mut next) = self.shared.trial.exchange(None)
            {
                if !reset {
                    self.play_held(&mut next);
                }
                self.trial = Some(next);
            }
        }
        self.trial_wanted = wanted
            && self.trial.is_some()
            && self.shared.trial.0.load(Acquire).is_null()
            && !self.offline;
        if reset && let Some(trial) = &mut self.trial {
            trial.reset();
        }
    }
    fn take_layer(&mut self) {
        // The controller drains the return queue before publishing a new
        // layer. There are at most two unreclaimed swaps even under races.
        if self.retired.slots() == 0 {
            return;
        }
        let Some(mut next) = self.shared.pending.exchange(None) else {
            return;
        };
        let rate = self.rate;
        self.play_held(&mut next);
        let old = std::mem::replace(&mut self.layer, next);
        self.fade = if old.length != 0 || old.tail != 0 {
            (rate * 0.017) as u32
        } else {
            0
        };
        if let Some(done) = self.previous.replace(old) {
            // slots() above has reserved capacity. There is a single producer.
            let returned = self.retired.push(done);
            debug_assert!(returned.is_ok());
        }
        // A host may automate a macro while a new patch is being prepared.
        // Reapply even unchanged normalized values to the incoming instrument.
        for p in parameters::list(self.kind) {
            let v = f32::from_bits(self.shared.values[p.id].load(Acquire));
            self.target[p.id] = v;
            self.current[p.id] = v;
            self.layer.set(p.id, p.plain(v));
        }
        self.dirty = 0;
    }
    fn target(&mut self, id: usize, v: f32) {
        if id == OUTPUT || id == BYPASS {
            self.target[id] = v;
        } else if (FIRST..FIRST + parameters::list(self.kind).len()).contains(&id)
            && self.target[id] != v
        {
            self.target[id] = v;
            self.dirty |= 1 << id;
        }
    }
    fn smooth(&mut self) {
        let mut mask = self.dirty;
        let c = (1450. / self.rate as f32).min(1.);
        while mask != 0 {
            let i = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            let x = self.target[i];
            let y = &mut self.current[i];
            *y += (x - *y) * c;
            if (x - *y).abs() < 0.00001 {
                *y = x;
                self.dirty &= !(1 << i);
            }
            self.layer
                .set(i, parameters::list(self.kind)[i - FIRST].plain(*y));
        }
    }
    fn channel(&mut self, id: usize, v: f32) {
        let number = (id - MIDI) / MIDI_STRIDE;
        let control = (id - MIDI) % MIDI_STRIDE;
        if number >= MONITOR {
            return;
        }
        let c = &mut self.channels[number];
        match control {
            0 => c.bend = f64::from(v) * 2. - 1.,
            1 => c.pressure = v,
            2 => c.slide = ((v * 127. - 64.) / 64.).clamp(-1., 1.),
            3 => c.pedal = v >= 0.5,
            4 => c.expression = v,
            // Channel-mode controllers (120, 121, 123) are commands. A
            // conventional CC value of zero still invokes the command.
            5 | 6 => c.pedal = false,
            7 => c.wheel = v,
            8 => *c = Channel::default(),
            _ => return,
        }
        self.layer.controller(number, control, *c, self.rate);
        if let Some(trial) = &mut self.trial {
            trial.controller(number, control, *c, self.rate);
        }
    }
    fn stop_clip(&mut self) {
        if self.clip.active() {
            self.clip.cancel();
            self.layer.stop_clip();
            if let Some(layer) = self.trial.as_mut() {
                layer.stop_clip();
            }
        }
    }
    fn event(&mut self, e: Event) {
        if !e.value.is_finite() || !e.tuning.is_finite() {
            return;
        }
        let ch = usize::from(e.channel);
        if e.kind == 0 {
            let id = e.key as usize;
            let v = e.value.clamp(0., 1.) as f32;
            if id >= MIDI {
                self.channel(id, v);
            } else if id < N {
                self.target(id, v);
                self.shared.values[id].store(v.to_bits(), Release);
            }
            return;
        }
        if ch >= CHANNELS || (e.kind <= 3 && e.key > 127) {
            return;
        }
        if e.kind == 8 {
            self.stop_clip();
        }
        if e.kind == 1 && e.value > 0. {
            if ch != MONITOR || e.id < pattern::BASE {
                self.stop_clip();
            }
            if ch == MONITOR {
                self.preview_dirty = true;
            } else {
                self.serial = self.serial.wrapping_add(1).max(1);
            }
            self.shared.note.store(e.key, Relaxed);
            self.shared.hits.fetch_add(1, Relaxed);
        }
        let context = Playing {
            channels: &self.channels,
            rate: self.rate,
            bpm: self.bpm,
            serial: if ch == MONITOR {
                self.serial.max(1)
            } else {
                self.serial
            },
            clock: self.clock,
        };
        let monitor = (!self.offline).then_some(self.shared.as_ref());
        self.layer.note(e, context, &mut self.recent, monitor);
        if let Some(trial) = &mut self.trial {
            trial.note(e, context, &mut self.recent, None);
        }
    }
    fn read_controls(&mut self, reset: bool) {
        self.take_layer();
        self.trial(reset);
        for p in parameters::all(self.kind) {
            self.target(p.id, f32::from_bits(self.shared.values[p.id].load(Acquire)));
        }
        // Every restart must sound as if the program were just loaded, even
        // after a render ended in the middle of a smoothing ramp.
        if reset || (self.layer.length == 0 && self.layer.tail == 0 && self.dirty != 0) {
            for p in parameters::list(self.kind) {
                let v = self.target[p.id];
                self.current[p.id] = v;
                self.layer.set(p.id, p.plain(v));
            }
            self.dirty = 0;
            if reset {
                self.layer.reset();
                self.output = self.target[OUTPUT];
            }
        }
        if reset {
            self.preview_dirty = false;
            self.clip.cancel();
        }
        if self.offline && (self.preview_dirty || self.clip.active()) {
            self.stop_clip();
            self.layer.clear_preview();
            if let Some(layer) = &mut self.previous {
                layer.clear_preview();
            }
            if let Some(layer) = &mut self.trial {
                layer.clear_preview();
            }
            self.preview_dirty = false;
        }
        while let Ok((e, preview)) = self.keys.pop() {
            if !self.offline {
                if e.kind == 10 {
                    self.stop_clip();
                    if e.id == 4 {
                        self.clip = self.recent.clip(self.rate);
                    } else if e.id != 0 {
                        let song = match e.id {
                            1 => Pattern::Riff,
                            2 => Pattern::Chords,
                            3 => Pattern::Burst,
                            _ => continue,
                        };
                        self.clip = song.clip(
                            self.layer.settings.grid,
                            e.key as i32 - 69 + self.layer.settings.transpose,
                            self.layer.settings.transpose,
                            self.bpm,
                            self.rate,
                        );
                    }
                    continue;
                }
                self.event(e);
                if let Some(patch) = preview {
                    for k in &mut self.layer.keys[..self.layer.length] {
                        if k.channel == MONITOR && k.id == PAD_ID && k.down {
                            k.preview = Some(patch);
                        }
                    }
                }
            }
        }
        if self.shared.preview_stop.swap(false, AcqRel) {
            self.event(Event {
                kind: 8,
                ..Default::default()
            });
        }
    }
    fn frame(&mut self) -> Pair {
        if self.clip.active() {
            while let Some(mut event) = self.clip.due() {
                event.channel = MONITOR as u16;
                self.event(event);
            }
            self.clip.sample += 1;
        }
        if self.dirty != 0 {
            self.smooth();
        }
        let mut dry = self.layer.frame(self.rate, self.bpm);
        if self.fade > 0
            && let Some(prev) = &mut self.previous
        {
            let old = prev.frame(self.rate, self.bpm);
            let f = (self.fade as f64 / (self.rate * 0.017)) as f32;
            self.fade -= 1;
            for k in 0..2 {
                dry[k] += (old[k] - dry[k]) * f;
            }
        }
        if let Some(trial) = &mut self.trial {
            let wet = trial.frame(self.rate, self.bpm);
            let slope = (1. / (self.rate * 0.015)) as f32;
            self.trial_mix = if self.trial_wanted {
                (self.trial_mix + slope).min(1.)
            } else {
                (self.trial_mix - slope).max(0.)
            };
            if self.trial_mix > 0. {
                for k in 0..2 {
                    dry[k] += (wet[k] - dry[k]) * self.trial_mix;
                }
            }
        }
        self.output += (self.target[OUTPUT] - self.output) * (450. / self.rate as f32).min(1.);
        if self.output.abs() < 1e-18 {
            self.output = 0.;
        }
        if self.target[BYPASS] >= 0.5 {
            return [0.; 2];
        }
        let gain = self.output * 0.32;
        // A linked soft knee keeps a crowded chord below full scale.
        let peak = dry[0].abs().max(dry[1].abs()) * gain;
        let scale = if peak > 0.71 {
            gain * (0.71 + 0.245 * ((peak - 0.71) / 0.245).tanh()) / peak
        } else {
            gain
        };
        dry.map(|v| if v.is_finite() { v * scale } else { 0. })
    }
    pub fn process(
        &mut self,
        rate: f64,
        bpm: f64,
        reset: bool,
        events: &[Event],
        left: &mut [f32],
        right: &mut [f32],
    ) {
        let rate = if (1000.0..=2_000_000.0).contains(&rate) {
            rate
        } else {
            48000.
        };
        let reset = reset || rate != self.rate;
        if reset {
            self.layer.length = 0;
            self.layer.tail = 0;
            self.fade = 0;
            self.channels = [Channel::default(); CHANNELS];
            self.rate = rate;
            self.serial = 0;
        }
        if bpm.is_finite() && bpm > 0. {
            self.bpm = bpm.clamp(20., 400.) as f32;
        }
        self.read_controls(reset);
        let mut peak = [0_f32; 2];
        let mut next = 0;
        for (i, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            while next < events.len() && events[next].offset as usize <= i {
                self.event(events[next]);
                next += 1;
            }
            [*l, *r] = self.frame();
            peak[0] = peak[0].max(l.abs());
            peak[1] = peak[1].max(r.abs());
        }
        for e in &events[next..] {
            if e.kind == 0 || e.kind == 2 {
                self.event(*e);
            }
        }
        self.clock += left.len() as f64 / self.rate;
        let mut mask = [0u32; 4];
        for (index, k) in self.layer.keys[..self.layer.length].iter().enumerate() {
            if let Voice::Rift(voice) = &k.voice {
                let [position, level] = voice.cursor();
                let packed = ((k.serial as u32) << 22)
                    | (((level * 255. + 0.5) as u32) << 14)
                    | ((position * 16383. + 0.5) as u32);
                let [pressure, slide] = voice.expression;
                let encoded = u64::from(packed)
                    | (u64::from((slide * 32767.) as i16 as u16) << 32)
                    | (((pressure * 65535. + 0.5) as u64) << 48);
                self.shared.cursors[index].store(encoded, Relaxed);
            }
            if !k.off {
                mask[k.key as usize / 32] |= 1 << (k.key % 32);
            }
        }
        let s = &self.shared;
        for (v, w) in s.preview_mask.iter().zip(mask) {
            v.store(w, Relaxed);
        }
        for (v, w) in s.meter.iter().zip(peak) {
            let decay = if reset {
                0.
            } else {
                (-11.0 * left.len() as f32 / self.rate as f32).exp()
            };
            v.store(
                w.max(f32::from_bits(v.load(Relaxed)) * decay).to_bits(),
                Relaxed,
            );
        }
        if let Some(Ambience::Rift(field)) = &self.layer.space {
            let heat = field
                .charge
                .meter(rate as f32)
                .max(field.preview.meter(rate as f32));
            s.charge.store(heat.to_bits(), Relaxed);
        }
        s.playing.store(self.clip.active(), Relaxed);
        s.voices.store(self.layer.length as u32, Relaxed);
        s.bpm.store(self.bpm.to_bits(), Relaxed);
    }
}

#[cfg(test)]
mod tests;
