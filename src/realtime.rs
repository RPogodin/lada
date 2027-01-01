//! Single producer (desktop command queue), single consumer (native audio).
//! Only the producer builds/destroys render plans and reads files.
use crate::{
    Result,
    mix::{self, Controls},
    monitor::{Cue, Settings},
    music::MAX_TRACKS,
    synth::Render,
};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
};

const PREVIEWS: usize = 24;
/// Independent Wave draft keys. Keep them out of the MIDI, MPE and dialog ranges.
pub(crate) const WAVE_KEYS: std::ops::Range<u32> = 9300..9308;
// A performance on the Rift surface has its own monitor voice. The
// on-screen keyboard and MIDI notes keep their original trajectory.
pub(crate) const RIFT_PAD: u32 = WAVE_KEYS.end;
fn studio_voice(token: u32) -> bool {
    WAVE_KEYS.contains(&token) || token == RIFT_PAD
}
const FADE: u32 = 240;
const DECLICK: u32 = 144;

/// Short residual for voices which must be evicted *now*. Keep other voices
/// and the independent audio return untouched. All cuts in the same quantum
/// share a ramp, so CPU and storage don't depend on the number of cuts.
#[derive(Default)]
struct Residual {
    start: [f32; 2],
    left: u32,
}
impl Residual {
    fn add(&mut self, last: [f32; 2]) {
        if last == [0.; 2] {
            return;
        }
        let weight = self.left as f32 / DECLICK as f32;
        for (start, delta) in self.start.iter_mut().zip(last) {
            *start = *start * weight + delta;
        }
        self.left = DECLICK;
    }
    #[inline]
    fn mix(&mut self, out: &mut [f32; 2]) {
        if self.left > 0 {
            let weight = self.left as f32 / DECLICK as f32;
            for (dst, amp) in out.iter_mut().zip(self.start) {
                *dst += amp * weight;
            }
            self.left -= 1;
        }
    }
}

struct Play {
    render: Box<Render>,
    last: [f32; 2],
    token: u32,
    cue: Option<Box<Cue>>,
    tap: Option<crate::outgoing::Tap>,
}
impl Play {
    fn frame(&mut self, level: u32) -> [f32; 2] {
        if let Some(cue) = &mut self.cue {
            if let Some(sample) = cue.lead_in(level) {
                return [sample; 2];
            }
            let tick = cue.pulse(self.render.monitor_position(), level);
            self.render.frame().map(|x| x + tick)
        } else {
            self.render.frame()
        }
    }
}
enum Command {
    Play(Play),
    Listen(Box<crate::listening::Deck>),
    Sound(Box<crate::sound_live::Audio>),
    Stop,
    Preview(Play),
    Off(u32),
    EndWaveKeys,
    WaveSweep(crate::instrument::Sweep, bool),
    Faders(Controls),
    Wheel(std::ops::Range<u32>, f64),
    Glides {
        tokens: [u16; 16],
        factors: [f64; 16],
        touches: [[u8; 2]; 16],
    },
    Silence,
}
pub fn wheel_factor(cents: f64) -> Result<f64> {
    if !(-1200.0..=1200.0).contains(&cents) {
        return Err("Диапазон колеса составляет ±1200 ¢".into());
    }
    Ok((cents / 1200.).exp2())
}
#[derive(Default)]
struct Status {
    playing: AtomicBool,
    variant: AtomicBool,
    tick: AtomicU32,
    monitor: AtomicU32,
    lead_frames: AtomicU32,
    peak: [AtomicU32; 2],
    mixing: AtomicBool,
    mix_tick: AtomicU32,
    mix_peak: [AtomicU32; MAX_TRACKS],
}
pub struct Player {
    send: Producer<Command>,
    cleanup: Consumer<Command>,
    status: Arc<Status>,
}
pub struct Mixer {
    recv: Consumer<Command>,
    garbage: Producer<Command>,
    listening: Option<Box<crate::listening::Deck>>,
    sound: Option<Box<crate::sound_live::Audio>>,
    active: Option<Play>,
    fading: Option<Play>,
    fade: u32,
    fade_level: f32,
    residual: Residual,
    last_deck: [f32; 2],
    previews: Vec<Play>,
    charge: crate::rift::Charge,
    status: Arc<Status>,
}
pub fn pair() -> (Player, Mixer) {
    let (send, recv) = RingBuffer::new(32);
    let (garbage, cleanup) = RingBuffer::new(128);
    let status = Arc::new(Status::default());
    let p = Player {
        send,
        cleanup,
        status: status.clone(),
    };
    let m = Mixer {
        recv,
        garbage,
        listening: None,
        sound: None,
        active: None,
        fading: None,
        fade: 0,
        fade_level: 1.,
        residual: Residual::default(),
        last_deck: [0.; 2],
        previews: Vec::with_capacity(PREVIEWS),
        charge: Default::default(),
        status,
    };
    (p, m)
}
impl Player {
    pub fn clean(&mut self) {
        while self.cleanup.pop().is_ok() {}
    }
    fn push(&mut self, c: Command) -> Result<()> {
        self.clean();
        self.send.push(c).map_err(|_| "Очередь аудио занята".into())
    }
    pub(crate) fn listen(&mut self, deck: Box<crate::listening::Deck>) -> Result<()> {
        self.push(Command::Listen(deck))
    }
    pub(crate) fn attach(&mut self, audio: Box<crate::sound_live::Audio>) -> Result<()> {
        self.push(Command::Sound(audio))
    }
    pub fn play(&mut self, r: Render) -> Result<()> {
        self.push(Command::Play(Play {
            render: Box::new(r),
            last: [0.; 2],
            token: 0,
            tap: None,
            cue: None,
        }))
    }
    pub(crate) fn monitored(&mut self, r: Render, cue: Cue) -> Result<()> {
        let left = cue.remaining();
        self.push(Command::Play(Play {
            render: Box::new(r),
            last: [0.; 2],
            token: 0,
            tap: None,
            cue: Some(Box::new(cue)),
        }))?;
        self.status.lead_frames.store(left, Relaxed);
        Ok(())
    }
    pub(crate) fn set_monitor(&self, s: Settings) {
        self.status.monitor.store(s.packed(), Relaxed)
    }
    pub(crate) fn lead_frames(&self) -> u32 {
        self.status.lead_frames.load(Relaxed)
    }
    pub fn stop(&mut self) -> Result<()> {
        self.push(Command::Stop)
    }
    pub fn preview(&mut self, r: Render, token: u32) -> Result<()> {
        self.push(Command::Preview(Play {
            render: Box::new(r),
            last: [0.; 2],
            token,
            tap: None,
            cue: None,
        }))
    }
    pub(crate) fn routed(&mut self, r: Render, tap: crate::outgoing::Tap) -> Result<()> {
        self.push(Command::Preview(Play {
            render: Box::new(r),
            last: [0.; 2],
            token: crate::outgoing::TOKEN,
            cue: None,
            tap: Some(tap),
        }))
    }
    pub(crate) fn wave_sweep(&mut self, values: crate::instrument::Sweep, pad: bool) -> Result<()> {
        // Some hosts suspend the audio callback as soon as transport stops.
        // Leave space for key releases and panel dismissal even under a
        // continuous stream of knob gestures.
        if self.send.slots() < 12 {
            return Ok(());
        }
        self.push(Command::WaveSweep(values, pad))
    }
    pub(crate) fn end_wave_keys(&mut self) -> Result<()> {
        self.push(Command::EndWaveKeys)
    }
    pub fn off(&mut self, token: u32) -> Result<()> {
        self.push(Command::Off(token))
    }
    pub(crate) fn set_mix(&mut self, c: Controls) -> Result<()> {
        self.push(Command::Faders(c))
    }
    pub(crate) fn mix_status(&self) -> (bool, u32, [f32; MAX_TRACKS]) {
        (
            self.status.mixing.load(Relaxed),
            self.status.mix_tick.load(Relaxed),
            self.status
                .mix_peak
                .each_ref()
                .map(|x| f32::from_bits(x.swap(0, Relaxed))),
        )
    }
    pub fn wheel(&mut self, channel: u8, cents: f64) -> Result<()> {
        if channel > 15 || channel == 9 {
            return Err("Выберите мелодический канал MIDI".into());
        }
        let first = 2000 + channel as u32 * 128;
        self.push(Command::Wheel(first..first + 128, wheel_factor(cents)?))
    }
    pub fn silence(&mut self) -> Result<()> {
        self.push(Command::Silence)
    }
    /// One block per sixteen independent live voices. No vectors are
    /// allocated or destroyed in the audio callback.
    pub(crate) fn glides(&mut self, values: &[(u16, f64, u8, u8)]) -> Result<()> {
        self.preview_glides(values, 6600..9000, 0)
    }
    pub(crate) fn wave_glides(&mut self, values: &[(u16, f64, u8, u8)]) -> Result<()> {
        self.preview_glides(values, 0..WAVE_KEYS.len() as u16, WAVE_KEYS.start as u16)
    }
    fn preview_glides(
        &mut self,
        values: &[(u16, f64, u8, u8)],
        valid: std::ops::Range<u16>,
        offset: u16,
    ) -> Result<()> {
        if values.len() > PREVIEWS.min(valid.len())
            || values.iter().any(|&(token, cents, pressure, slide)| {
                !valid.contains(&token)
                    || pressure > 127
                    || slide > 127
                    || !(-1200.0..=1200.).contains(&cents)
            })
        {
            return Err("Проверьте значения изгиба MPE".into());
        }
        if offset != 0 && self.send.slots() < 12 {
            return Ok(());
        }
        for group in values.chunks(16) {
            let mut tokens = [0; 16];
            let mut factors = [1.; 16];
            let mut touches = [[0, 64]; 16];
            for (i, &(token, value, pressure, slide)) in group.iter().enumerate() {
                touches[i] = [pressure, slide];
                tokens[i] = token + offset;
                factors[i] = wheel_factor(value)?;
            }
            self.push(Command::Glides {
                tokens,
                factors,
                touches,
            })?;
        }
        Ok(())
    }
    pub fn playing(&self) -> bool {
        self.status.playing.load(Relaxed)
    }
    pub fn tick(&self) -> u32 {
        self.status.tick.load(Relaxed)
    }
    pub(crate) fn variant(&self) -> bool {
        self.status.variant.load(Relaxed)
    }
    pub fn peaks(&self) -> [f32; 2] {
        self.status
            .peak
            .each_ref()
            .map(|x| f32::from_bits(x.swap(0, Relaxed)))
    }
}
impl Mixer {
    // The Roll monitor is for editor auditions only. A host may switch
    // directly to a bounce with held keys, commands or reverb still pending.
    #[cfg(feature = "plugin")]
    pub(crate) fn clear_monitor(&mut self) {
        self.control();
        self.retire_listener();
        self.retire_sound();
        while let Some(p) = self.previews.pop() {
            self.retire(p);
        }
        if let Some(p) = self.active.take() {
            self.retire(p);
        }
        if let Some(p) = self.fading.take() {
            self.retire(p);
        }
        self.fade = 0;
        self.residual = Default::default();
        self.charge = Default::default();
        self.status.playing.store(false, Relaxed);
        self.status.mixing.store(false, Relaxed);
    }
    fn retire(&mut self, p: Play) {
        if let Some(tap) = &p.tap {
            tap.cancel();
        }
        // Capacity covers all live voices and queued commands. Producer drains
        // before each push. Never release a large audio allocation on this thread.
        let returned = self.garbage.push(Command::Play(p));
        debug_assert!(returned.is_ok());
    }
    fn retire_listener(&mut self) {
        if let Some(deck) = self.listening.take() {
            self.residual.add(std::mem::take(&mut self.last_deck));
            let returned = self.garbage.push(Command::Listen(deck));
            debug_assert!(returned.is_ok());
        }
    }
    fn retire_sound(&mut self) {
        if let Some(audio) = self.sound.take() {
            let returned = self.garbage.push(Command::Sound(audio));
            debug_assert!(returned.is_ok());
        }
    }
    fn switch(&mut self, next: Option<Play>) {
        if let Some(new) = next.as_ref() {
            for p in self
                .active
                .iter_mut()
                .chain(&mut self.fading)
                .chain(&mut self.previews)
            {
                p.render.hand_off_to(&new.render)
            }
        }
        if self.fade == FADE {
            // Seeking while editing or Stop followed immediately by Play.
            // We haven't rendered the intervening plan at all, so retain
            // the original outgoing signal at its original level.
            if let Some(p) = self.active.take() {
                self.retire(p);
            }
            self.active = next;
            return;
        }
        self.fade_level = if self.fade == 0 {
            1.
        } else {
            1. - (self.fade + 1) as f32 / FADE as f32
        };
        if let Some(old) = self.fading.take() {
            self.residual.add(old.last);
            self.retire(old);
        }
        self.fading = self.active.take();
        self.active = next;
        self.fade = FADE;
    }
    fn cut_preview(&mut self, p: Play) {
        if let Some(tap) = &p.tap {
            tap.cancel();
        }
        self.residual.add(p.last);
        self.retire(p);
    }
    fn control(&mut self) {
        for _ in 0..32 {
            let Ok(command) = self.recv.pop() else { break };
            match command {
                Command::Play(play) => self.switch(Some(play)),
                Command::Listen(deck) => {
                    self.retire_listener();
                    self.listening = Some(deck);
                }
                Command::Sound(audio) => {
                    self.retire_sound();
                    self.sound = Some(audio);
                }
                Command::Stop => self.switch(None),
                Command::WaveSweep(values, pad) => {
                    for p in &mut self.previews {
                        let target = if pad {
                            p.token == RIFT_PAD
                        } else {
                            WAVE_KEYS.contains(&p.token)
                        };
                        if target && !p.render.in_tail() {
                            p.render.wave_sweep(values);
                        }
                    }
                }
                Command::EndWaveKeys => {
                    self.charge = Default::default();
                    // A panel can close during the release tail of a long pad.
                    // Leave the transport and other preview sources alone.
                    for p in &mut self.previews {
                        if studio_voice(p.token) {
                            p.render.dismiss();
                        }
                    }
                }
                Command::Off(token) => {
                    for p in &mut self.previews {
                        if p.token == token {
                            if let Some(tap) = &p.tap {
                                tap.cancel();
                            }
                            if studio_voice(token) {
                                p.render.release_key();
                            } else if token >= 9800 {
                                p.render.dismiss();
                                if token == mix::TOKEN {
                                    p.token = u32::MAX;
                                }
                            } else {
                                p.render.release();
                            }
                        }
                    }
                }
                Command::Faders(c) => {
                    for p in &mut self.previews {
                        if p.token == mix::TOKEN {
                            p.render.set_mix(c);
                        }
                    }
                }
                Command::Wheel(range, factor) => {
                    for p in &mut self.previews {
                        if range.contains(&p.token) {
                            p.render.set_wheel(factor);
                        }
                    }
                }
                Command::Glides {
                    tokens,
                    factors,
                    touches,
                } => {
                    for p in &mut self.previews {
                        if ((6600..9000).contains(&p.token) || WAVE_KEYS.contains(&p.token))
                            && let Some(i) = tokens.iter().position(|t| u32::from(*t) == p.token)
                        {
                            p.render.set_wheel(factors[i]);
                            p.render.set_touch(touches[i]);
                        }
                    }
                }
                Command::Silence => {
                    self.charge = Default::default();
                    self.retire_listener();
                    self.switch(None);
                    while let Some(p) = self.previews.pop() {
                        self.cut_preview(p);
                    }
                }
                Command::Preview(mut play) => {
                    if WAVE_KEYS.contains(&play.token) {
                        play.render.rift_key(&mut self.charge);
                    }
                    // A preview may replace an older preview on the same
                    // instrument. Transport always retains its live instance.
                    if let Some(song) = &self.active {
                        play.render.hand_off_to(&song.render);
                    }
                    for old in self.previews.iter_mut().chain(&mut self.fading) {
                        if studio_voice(play.token) && old.token == play.token {
                            // Revoice a held key after an edit without stacking attacks.
                            old.render.dismiss();
                        }
                        old.render.hand_off_to(&play.render);
                    }
                    if self.previews.len() == PREVIEWS {
                        // Prefer the oldest release tail. An active output
                        // to a DAW should survive a flurry of key presses.
                        let index = self
                            .previews
                            .iter()
                            .position(|p| p.tap.is_none() && p.render.in_tail())
                            .or_else(|| self.previews.iter().position(|p| p.tap.is_none()))
                            .unwrap_or(0);
                        let old = self.previews.remove(index);
                        self.cut_preview(old);
                    }
                    self.previews.push(play);
                }
            }
        }
    }
    pub fn fill(&mut self, buffer: &mut [f32]) {
        self.control();
        for p in &mut self.previews {
            if let Some(tap) = &mut p.tap {
                if tap.failed() {
                    p.render.dismiss();
                }
                tap.pulse(buffer.len() / 2, p.render.tick());
            }
        }
        let level = self.status.monitor.load(Relaxed);
        if let Some(audio) = &mut self.sound {
            audio.begin();
        }
        if let Some(deck) = &mut self.listening {
            deck.begin();
        }
        let mut peaks = [0f32; 2];
        for frame in buffer.as_chunks_mut::<2>().0 {
            self.charge.tick();
            if let Some(audio) = &mut self.sound
                && audio.needs_stamp()
            {
                let stamp = self.active.as_ref().and_then(|p| {
                    if p.cue.as_ref().is_some_and(|c| c.remaining() > 0) {
                        return None;
                    }
                    p.render.monitor_stamp()
                });
                audio.position(stamp);
            }
            let mut out = if let Some(p) = &mut self.active {
                p.frame(level)
            } else {
                [0., 0.]
            };
            if self.fade > 0 {
                let w = self.fade as f32 / FADE as f32;
                let prev = if let Some(p) = &mut self.fading {
                    p.last = p.frame(level).map(|s| s * w * self.fade_level);
                    p.last
                } else {
                    [0., 0.]
                };
                for i in 0..2 {
                    out[i] = prev[i] + out[i] * (1. - w);
                }
                self.fade -= 1;
                if self.fade == 0
                    && let Some(p) = self.fading.take()
                {
                    self.retire(p);
                }
            }
            for p in &mut self.previews {
                let x = p.render.frame();
                p.last = x;
                out[0] += x[0];
                out[1] += x[1];
            }
            if let Some(deck) = &mut self.listening {
                let pair = deck.frame();
                self.last_deck = pair;
                out[0] += pair[0];
                out[1] += pair[1];
            }
            self.residual.mix(&mut out);
            if let Some(audio) = &mut self.sound {
                audio.mix(&mut out);
            }
            for i in 0..2 {
                frame[i] = out[i].clamp(-0.99, 0.99);
                peaks[i] = peaks[i].max(frame[i].abs());
            }
        }
        if self.sound.as_mut().is_some_and(|audio| audio.end()) {
            self.retire_sound();
        }
        if self.listening.as_ref().is_some_and(|deck| deck.end()) {
            self.retire_listener();
        }
        let mut i = 0;
        let mut mixing = false;
        while i < self.previews.len() {
            let p = &mut self.previews[i];
            if p.token == mix::TOKEN
                && let Some(levels) = p.render.mix_peaks()
            {
                for (peak, value) in self.status.mix_peak.iter().zip(levels) {
                    peak.fetch_max(value.to_bits(), Relaxed);
                }
                self.status.mix_tick.store(p.render.tick(), Relaxed);
                mixing = !p.render.finished();
            }
            if self.previews[i].render.finished() {
                // Preserve age order for stealing keys. There are at most
                // PREVIEWS here, and a Play only holds handles to the plan.
                let p = self.previews.remove(i);
                self.retire(p);
            } else {
                i += 1;
            }
        }
        self.status.mixing.store(mixing, Relaxed);
        if let Some(p) = &self.active {
            self.status.tick.store(p.render.tick(), Relaxed);
            self.status.variant.store(p.render.variant(), Relaxed);
        }
        if self.active.as_ref().is_some_and(|p| p.render.finished())
            && let Some(p) = self.active.take()
        {
            self.retire(p);
        }
        self.status.playing.store(self.active.is_some(), Relaxed);
        self.status.lead_frames.store(
            self.active
                .as_ref()
                .and_then(|p| p.cue.as_ref())
                .map_or(0, |c| c.remaining()),
            Relaxed,
        );
        for (x, peak) in self.status.peak.iter().zip(peaks) {
            x.fetch_max(peak.to_bits(), Relaxed);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        demo,
        music::{Note, PPQ, Project},
        synth::{Cache, Region},
    };
    fn test_tone(volume: f32) -> Render {
        let tone = (0..4800)
            .map(|i| (std::f32::consts::TAU * i as f32 / 480.).sin() * volume)
            .collect::<Vec<_>>();
        Render::reference(tone.into(), 0, 4800).unwrap()
    }

    #[test]
    fn separate_keyboard_renders_share_charge_until_the_editor_closes() {
        let (mut player, mut mixer) = pair();
        let mut p = Project::blank();
        p.next_note = 2;
        p.tracks[0].rift = Some(crate::rift::Patch::default());
        p.tracks[0].notes.push(Note {
            modulation: Default::default(),
            id: 1,
            start: 0,
            step: 0,
            duration: PPQ,
            velocity: 113,
            fine: 0.,
            bend: vec![],
        });
        let mut cache = Cache::default();
        let mut key =
            || Render::new(&p, Region::default(), &mut cache, &|_| unreachable!()).unwrap();
        let mut block = [0.; 9600];
        player.preview(key(), WAVE_KEYS.start).unwrap();
        mixer.fill(&mut block);
        assert!(block.iter().any(|x| x.abs() > 0.001));
        assert_eq!(mixer.charge.meter(48000.), 0.);
        player.preview(key(), RIFT_PAD).unwrap();
        mixer.fill(&mut block);
        assert_eq!(mixer.charge.meter(48000.), 0.);
        player.preview(key(), WAVE_KEYS.start + 1).unwrap();
        mixer.fill(&mut block);
        assert!(mixer.charge.meter(48000.) > 0.12);
        player.end_wave_keys().unwrap();
        mixer.fill(&mut block);
        assert_eq!(mixer.charge.meter(48000.), 0.);
    }

    #[cfg(feature = "plugin")]
    #[test]
    fn offline_monitor_drops_live_tails_and_unread_commands() {
        let (mut player, mut mixer) = pair();
        player.preview(test_tone(1.), WAVE_KEYS.start).unwrap();
        mixer.fill(&mut [0.; 1024]);
        player.play(test_tone(1.)).unwrap();
        player.preview(test_tone(1.), RIFT_PAD).unwrap();
        mixer.clear_monitor();
        let mut block = [1.; 4096];
        mixer.fill(&mut block);
        assert!(block.iter().all(|x| *x == 0.));
        assert!(!player.playing());
    }

    #[test]
    fn hard_cuts_and_restarts_do_not_click() {
        let mut jumps = vec![];
        let mut held = false;
        for scenario in 0..6 {
            let (mut player, mut mixer) = pair();
            if matches!(scenario, 2..=4) {
                player.preview(test_tone(1.), 1).unwrap();
                if scenario != 2 {
                    for i in 1..PREVIEWS {
                        player.preview(test_tone(0.), 1 + i as u32).unwrap();
                    }
                }
            } else {
                player.play(test_tone(1.)).unwrap();
            }
            let mut pcm = [0.; 3200];
            // End the block one sample before the positive peak of 100 Hz.
            mixer.fill(&mut pcm[..1200]);
            assert!(pcm[1198] > 0.255);
            match scenario {
                0 => {
                    player.stop().unwrap();
                    player.play(test_tone(-1.)).unwrap();
                }
                1 => {
                    player.play(test_tone(-1.)).unwrap();
                    player.stop().unwrap();
                    player.stop().unwrap();
                }
                2 => player.silence().unwrap(),
                3 | 4 => {
                    if scenario == 4 {
                        player.off(4).unwrap();
                    }
                    player.preview(test_tone(0.), 70).unwrap();
                }
                5 => player.play(test_tone(-1.)).unwrap(),
                _ => unreachable!(),
            }
            mixer.fill(&mut pcm[1200..1328]);
            if scenario == 5 {
                player.stop().unwrap();
            }
            mixer.fill(&mut pcm[1328..]);
            if matches!(scenario, 1..=3 | 5) {
                assert!(pcm[1860..].iter().all(|v| *v == 0.));
            } else if scenario == 4 {
                // Steal the released key even when an older key is held.
                held = mixer.previews.iter().any(|p| p.token == 1);
            }
            let jump = pcm
                .windows(3)
                .map(|w| (w[2] - w[0]).abs())
                .fold(0., f32::max);
            jumps.push(jump);
        }
        println!("Maximum single-sample jumps at 100 Hz, 0.26 FS: {jumps:?}");
        assert!(held, "released voice must take priority");
        assert!(jumps.iter().all(|j| *j < 0.0065));
    }
    #[test]
    fn mpe_wheels_and_pressure_are_per_voice_in_both_command_blocks() {
        let (mut player, mut mixer) = pair();
        let mut p = Project::blank();
        p.reference_hz = 440.;
        p.bpm = 60.;
        p.space = 0.;
        p.echo = 0.;
        p.next_note = 2;
        p.tracks[0].tone.pure = true;
        p.tracks[0].notes.push(Note {
            modulation: Default::default(),
            id: 1,
            start: 0,
            step: 0,
            duration: PPQ * 2,
            velocity: 100,
            fine: 0.,
            bend: vec![],
        });
        let mut cache = Cache::default();
        let mut values = Vec::new();
        for i in 0..24 {
            p.tracks[0].pan = if i == 0 { -1. } else { 1. };
            p.tracks[0].gain = if i == 0 || i == 23 { 1. } else { 0. };
            let r = Render::new(&p, Region::default(), &mut cache, &|_| unreachable!()).unwrap();
            player.preview(r, 6600 + i).unwrap();
            values.push((
                6600 + i as u16,
                if i == 0 { 75. } else { -120. },
                if i == 0 { 127 } else { 0 },
                64,
            ));
        }
        let mut start = [0.; 2048];
        mixer.fill(&mut start);
        assert!(player.glides(&[(5001, 0., 0, 64)]).is_err());
        assert!(player.glides(&[(9000, 0., 0, 64)]).is_err());
        assert!(player.glides(&[(6600, 1201., 0, 64)]).is_err());
        assert!(player.glides(&[(6600, f64::NAN, 0, 64)]).is_err());
        assert!(player.glides(&[(6600, 0., 0, 64); 25]).is_err());
        player.glides(&values).unwrap();
        let mut audio = vec![0.; 48000];
        mixer.fill(&mut audio);
        let energy = |ch: usize| {
            audio.as_chunks::<2>().0[6000..]
                .iter()
                .map(|x| f64::from(x[ch]).powi(2))
                .sum::<f64>()
        };
        let ratio = (energy(0) / energy(1)).sqrt();
        assert!((1.73..1.77).contains(&ratio), "MPE pressure gain {ratio}");
        for (c, target) in [75., -120.].into_iter().enumerate() {
            let mut last = 0.;
            let mut periods = Vec::new();
            for (i, pair) in audio.as_chunks::<2>().0.iter().enumerate() {
                let sample = pair[c] as f64;
                if i > 4800 && last <= 0. && sample > 0. {
                    periods.push(i as f64 - sample / (sample - last));
                }
                last = sample;
            }
            assert!(periods.len() > 120);
            let n = periods.len() - 1;
            let measured = 48000. * n as f64 / (periods[n] - periods[0]);
            let cents = 1200. * (measured / 440.).log2();
            println!("live MPE channel {c} target {target} cents, measured {cents:.7}");
            assert!((cents - target).abs() < 0.001);
        }
    }
    #[test]
    fn realtime_stress() {
        let (mut player, mut mixer) = pair();
        let p = demo::study();
        let mut cache = Cache::default();
        for _ in 0..24 {
            let r = Render::new(&p, Region::default(), &mut cache, &|_| unreachable!()).unwrap();
            player.play(r).unwrap();
            let mut buf = [0.; 2048];
            mixer.fill(&mut buf);
            assert!(player.playing() && player.tick() > 0 && player.peaks()[0] > 0.);
            player.stop().unwrap();
            mixer.fill(&mut buf);
            assert!(!player.playing());
            assert!(buf[512..].iter().all(|v| *v == 0.));
        }
    }
}
