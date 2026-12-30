//! The audio callback only deposits a small timing record per block. The
//! worker sends timestamped UMP words off the audio thread, with bounded
//! backlog. A lost audio clock or a missed deadline releases all held notes.
use super::{Sink, plan::Plan};
use crate::{Result, bank::RATE};
use rtrb::{Consumer, Producer, RingBuffer};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, AtomicU64, Ordering::Relaxed},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
const RUN: u32 = 0;
const STOP: u32 = 1;
const OVERFLOW: u32 = 2;
const FINISHED: u32 = 3;
struct Block {
    time: Instant,
    frames: u64,
}
#[derive(Default)]
struct Stats {
    state: AtomicU32,
    tick: AtomicU32,
    count: AtomicU64,
    loops: AtomicU64,
    late_us: AtomicU64,
}
pub(crate) struct Tap {
    tx: Producer<Block>,
    stats: Arc<Stats>,
}
impl Tap {
    pub(crate) fn failed(&self) -> bool {
        self.stats.state.load(Relaxed) == OVERFLOW
    }
    pub(crate) fn pulse(&mut self, frames: usize, tick: u32) {
        if self.stats.state.load(Relaxed) != RUN {
            return;
        }
        self.stats.tick.store(tick, Relaxed);
        if self
            .tx
            .push(Block {
                time: Instant::now(),
                frames: frames as u64,
            })
            .is_err()
        {
            let _ = self
                .stats
                .state
                .compare_exchange(RUN, OVERFLOW, Relaxed, Relaxed);
        }
    }
    pub(crate) fn cancel(&self) {
        let _ = self
            .stats
            .state
            .compare_exchange(RUN, STOP, Relaxed, Relaxed);
    }
}
pub(super) struct Performance {
    thread: Option<JoinHandle<Result<()>>>,
    stats: Arc<Stats>,
    error: Option<String>,
    pub id: String,
}
impl Performance {
    pub fn new(
        sink: Arc<dyn Sink>,
        plan: Plan,
        adjustment_ms: i32,
        from: u32,
    ) -> Result<(Self, Tap)> {
        if !(-10..=50).contains(&adjustment_ms) {
            return Err("Подстройка выхода от −10 до +50 мс".into());
        }
        let (tx, rx) = RingBuffer::new(64);
        let stats = Arc::new(Stats::default());
        stats.tick.store(from, Relaxed);
        let tap = Tap {
            tx,
            stats: stats.clone(),
        };
        let running = stats.clone();
        let thread = thread::Builder::new()
            .name("Lada MPE".into())
            .spawn(move || {
                let result = pump(sink, plan, rx, &running, adjustment_ms);
                running
                    .state
                    .store(if result.is_ok() { FINISHED } else { OVERFLOW }, Relaxed);
                result
            })
            .map_err(|e| e.to_string())?;
        Ok((
            Self {
                thread: Some(thread),
                stats,
                error: None,
                id: crate::workspace::unique(),
            },
            tap,
        ))
    }
    fn join(&mut self) {
        if let Some(worker) = self.thread.take() {
            worker.thread().unpark();
            self.error = worker
                .join()
                .unwrap_or_else(|_| Err("Прервана передача MPE".into()))
                .err();
        }
    }
    pub fn report(&mut self) -> Value {
        if self.thread.as_ref().is_some_and(|t| t.is_finished()) {
            self.join();
        }
        json!({"run":self.id,"playing":self.thread.is_some(),"tick":self.stats.tick.load(Relaxed),
           "messages":self.stats.count.load(Relaxed),"loops":self.stats.loops.load(Relaxed),
           "late_us":self.stats.late_us.load(Relaxed),"error":self.error})
    }
}
impl Drop for Performance {
    fn drop(&mut self) {
        let _ = self
            .stats
            .state
            .compare_exchange(RUN, STOP, Relaxed, Relaxed);
        self.join();
    }
}

struct Sender {
    sink: Arc<dyn Sink>,
    active: [Option<u8>; 16],
    touched: [bool; 16],
    depth: [u8; 16],
    interrupted: bool,
    last: Instant,
}
impl Sender {
    fn transmit(&mut self, due: Instant, words: &[u32]) -> Result<()> {
        self.last = due;
        for word in words {
            let [_, status, key, value] = word.to_be_bytes();
            let c = usize::from(status & 15);
            match status >> 4 {
                9 if value > 0 => {
                    self.touched[c] = true;
                    self.active[c] = Some(key);
                }
                8 | 9 => self.active[c] = None,
                11 => {
                    for axis in crate::modulation::Axis::ALL.into_iter().skip(2) {
                        if key == axis.cc() {
                            self.depth[c] |= 1 << (axis as u8);
                        }
                    }
                }
                _ => {}
            }
        }
        self.sink.send(due, words)
    }
}
impl Drop for Sender {
    fn drop(&mut self) {
        if !self.interrupted && self.active.iter().all(Option::is_none) {
            return;
        }
        let mut out = Vec::with_capacity(96);
        for (c, &key) in self.active.iter().enumerate() {
            if !self.touched[c] {
                continue;
            }
            let mut add = |status: u8, k: u8, v: u8| {
                out.push(u32::from_be_bytes([0x20, status | c as u8, k, v]))
            };
            if let Some(k) = key {
                add(0x80, k, 0);
            }
            add(0xb0, 64, 0);
            add(0xb0, 123, 0);
            add(0xd0, 0, 0);
            add(0xb0, 74, 64);
            for axis in crate::modulation::Axis::ALL.into_iter().skip(2) {
                if self.depth[c] & (1 << (axis as u8)) != 0 {
                    add(0xb0, axis.cc(), axis.initial() as u8);
                }
            }
            add(0xe0, 0, 64);
        }
        if !out.is_empty() {
            let _ = self.sink.send(
                Instant::now().max(self.last + Duration::from_nanos(1)),
                &out,
            );
        }
    }
}
fn nanos(frames: u64) -> Duration {
    Duration::from_nanos((frames * 1_000_000_000 + u64::from(RATE) / 2) / u64::from(RATE))
}
fn check(stats: &Stats) -> Result<bool> {
    match stats.state.load(Relaxed) {
        RUN => Ok(true),
        OVERFLOW => Err("Очередь MPE переполнена. Передача остановлена".into()),
        _ => Ok(false),
    }
}
fn pump(
    sink: Arc<dyn Sink>,
    mut plan: Plan,
    mut rx: Consumer<Block>,
    stats: &Stats,
    adjustment_ms: i32,
) -> Result<()> {
    let mut sender = Sender {
        sink,
        active: [None; 16],
        touched: [false; 16],
        depth: [0; 16],
        interrupted: true,
        last: Instant::now(),
    };
    // The native queue has three 256-frame buffers; on each callback two
    // are still ahead of the buffer being rendered. A receiver may have
    // additional audio latency, so the musician can adjust this estimate.
    let lead =
        nanos(512) + Duration::from_millis((10 + adjustment_ms) as u64) - Duration::from_millis(10);
    let mut expected: Option<Instant> = None;
    let mut last_block = Instant::now();
    while check(stats)? {
        let Ok(block) = rx.pop() else {
            if last_block.elapsed() > Duration::from_secs(2) {
                return Err("Не поступают аудиоданные. Проверьте устройство вывода".into());
            }
            thread::park_timeout(Duration::from_micros(800));
            continue;
        };
        last_block = Instant::now();
        let measured = block.time + lead;
        // Follow the audio device's clock slowly so a callback arriving a
        // little early or late cannot introduce per-note timing jitter.
        let anchor = if let Some(prediction) = expected {
            let early = prediction.saturating_duration_since(measured);
            let late = measured.saturating_duration_since(prediction);
            if late > Duration::from_millis(125) {
                return Err("Потеряна синхронизация с аудиоустройством".into());
            }
            let cap = Duration::from_micros(80);
            prediction + (late / 24).min(cap) - (early / 24).min(cap)
        } else {
            measured
        };
        expected = Some(anchor + nanos(block.frames));
        let more = plan.advance(block.frames, |offset, words| {
            let due = anchor + nanos(offset);
            let margin = Duration::from_micros(450);
            loop {
                if !check(stats)? {
                    return Ok(());
                }
                let remaining = due.saturating_duration_since(Instant::now());
                if remaining <= margin {
                    break;
                }
                thread::park_timeout((remaining - margin).min(Duration::from_millis(4)));
            }
            let late = due.elapsed();
            if late > Duration::from_millis(100) {
                return Err("Приёмник MPE не успевает за темпом".into());
            }
            stats.late_us.fetch_max(late.as_micros() as u64, Relaxed);
            sender.transmit(due, words)?;
            stats.count.fetch_add(words.len() as u64, Relaxed);
            Ok(())
        })?;
        stats.loops.store(plan.loops(), Relaxed);
        if !more {
            sender.interrupted = false;
            break;
        }
    }
    Ok(())
}
