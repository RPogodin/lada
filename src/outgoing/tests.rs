use super::*;
use crate::{export, music::PPQ, realtime, showpiece};
use midly::{MidiMessage, Smf, TrackEventKind};
use std::sync::Mutex;
use std::time::Duration;

fn file_words(p: &Project, r: Region) -> Vec<(u64, u32)> {
    let bytes = export::mpe(p, r).unwrap();
    let file = Smf::parse(&bytes).unwrap();
    let frame = |tick| (p.seconds(tick) * 48_000.).round() as u64;
    let start = frame(r.from);
    let mut tick = r.from;
    let mut out = vec![];
    for e in &file.tracks[0] {
        tick += e.delta.as_int();
        if let TrackEventKind::Midi { channel, message } = e.kind {
            let (kind, a, b) = match message {
                MidiMessage::NoteOn { key, vel } => (0x90, key.as_int(), vel.as_int()),
                MidiMessage::NoteOff { key, vel } => (0x80, key.as_int(), vel.as_int()),
                MidiMessage::ChannelAftertouch { vel } => (0xd0, vel.as_int(), 0),
                MidiMessage::Controller { controller, value } => {
                    (0xb0, controller.as_int(), value.as_int())
                }
                MidiMessage::PitchBend { bend } => {
                    let value = (bend.as_int() + 8192) as u16;
                    (0xe0, (value & 127) as u8, (value >> 7) as u8)
                }
                _ => panic!("Unexpected event in MPE stream"),
            };
            out.push((
                frame(tick) - start,
                u32::from_be_bytes([0x20, kind | channel.as_int(), a, b]),
            ));
        }
    }
    out
}
fn perform(plan: &mut Plan, end: u64) -> Vec<(u64, u32)> {
    let mut messages = vec![];
    let mut pos = 0;
    for count in [1, 255, 256, 257, 511, 2048].into_iter().cycle() {
        if pos == end {
            break;
        }
        let size = count.min(end - pos);
        let more = plan
            .advance(size, |delta, words| {
                assert!(delta < size);
                messages.extend(words.iter().map(|&word| (pos + delta, word)));
                Ok(())
            })
            .unwrap();
        pos += size;
        if !more {
            break;
        }
    }
    messages
}
#[test]
fn routed_gestures_match_every_timed_file_event_and_trim() {
    let p = showpiece::score().unwrap();
    let mut count = 0;
    for track in &p.tracks {
        let first = &track.notes[0];
        let last = track.notes.last().unwrap();
        for (from, to) in [
            (0, p.length()),
            (
                first.start + first.duration / 3,
                last.start + last.duration * 2 / 3,
            ),
        ] {
            let r = Region {
                track: Some(track.id),
                from,
                to: Some(to),
                looping: false,
            };
            let mut plan = Plan::new(&p, r).unwrap();
            let limit = plan.frames + 256;
            let file = file_words(&p, r);
            let live = perform(&mut plan, limit);
            assert_eq!(live.len(), file.len());
            for (a, b) in live.iter().zip(&file) {
                assert_eq!(a, b);
            }
            count += file.len();
        }
    }
    println!(
        "MPE port · 14 full and trimmed performances · {count} words identical to independently parsed files down to the audio frame"
    );
}
#[test]
fn a_buffer_boundary_releases_members_before_retrigger_and_configures_once() {
    let p = showpiece::score().unwrap();
    let r = Region {
        track: Some(1),
        from: 11,
        to: Some(480),
        looping: true,
    };
    let mut plan = Plan::new(&p, r).unwrap();
    let frames = plan.frames;
    let mut live = perform(&mut plan, 1024 * frames + 1);
    let on = |&&(_, w): &&(u64, u32)| w >> 20 & 15 == 9 && w & 127 != 0;
    assert_eq!(live.iter().filter(|&&(_, w)| w == 0x20b0060f).count(), 1);
    assert_eq!(live.iter().filter(on).count(), 1025);
    assert_eq!(plan.loops(), 1024);
    let mut held = false;
    for (t, w) in live.drain(..) {
        match (w >> 20) & 15 {
            8 => {
                assert!(held);
                held = false;
                assert_eq!(t % frames, 0);
            }
            9 => {
                assert!(!held);
                held = true;
                assert_eq!(t % frames, 0);
            }
            _ => {}
        }
    }
    assert!(held);
}
#[derive(Default)]
struct Capture(Mutex<Vec<(Instant, u32)>>);
impl Sink for Capture {
    fn send(&self, due: Instant, words: &[u32]) -> Result<()> {
        self.0
            .lock()
            .unwrap()
            .extend(words.iter().map(|&word| (due, word)));
        Ok(())
    }
}
#[test]
fn interrupt_delivers_note_off_and_neutral_controls_without_waiting_for_audio() {
    let p = showpiece::score().unwrap();
    let region = Region {
        from: 0,
        to: Some(PPQ * 2),
        track: Some(1),
        looping: false,
    };
    let plan = Plan::new(&p, region).unwrap();
    let sink = Arc::new(Capture::default());
    let (player, mut mixer) = realtime::pair();
    let mut player = player;
    let render = Render::new(&p, region, &mut Cache::default(), &|_| unreachable!()).unwrap();
    let (run, tap) = Performance::new(sink.clone(), plan, 0, 0).unwrap();
    player.routed(render, tap).unwrap();
    mixer.fill(&mut [0.; 512]);
    let start = Instant::now();
    loop {
        let any = sink
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|&(_, w)| w >> 20 & 15 == 9);
        if any || start.elapsed() > Duration::from_secs(2) {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    drop(run);
    let log = sink.0.lock().unwrap();
    let on = log.iter().find(|(_, w)| w >> 20 & 15 == 9).unwrap().1;
    let ch = ((on >> 16) & 15) as u8;
    for pair in log.windows(2) {
        assert!(pair[0].0 <= pair[1].0);
    }
    let has = |k, a, b| {
        log.iter()
            .any(|&(_, word)| word == u32::from_be_bytes([0x20, k | ch, a, b]))
    };
    assert!(has(0x80, ((on >> 8) & 127) as u8, 0));
    assert!(has(0xb0, 123, 0));
    assert!(has(0xd0, 0, 0));
    assert!(has(0xb0, 74, 64));
    assert!(has(0xe0, 0, 64));
}
#[test]
fn monitor_can_exclude_the_routed_part_without_touching_the_project() {
    let w = Workspace::open(std::env::temp_dir().join(crate::workspace::unique())).unwrap();
    let p = showpiece::score().unwrap();
    let mut alt = p.clone();
    alt.tracks[0].mute = true;
    let req = Request {
        track: 1,
        from: 91,
        to: 2400,
        repeat: false,
        monitor: Monitor::Others,
        adjustment_ms: 0,
    };
    let mut cache = Cache::default();
    let mut a = req.backing(&p, &w, &mut cache).unwrap();
    let mut b = Render::new(
        &alt,
        Region {
            track: None,
            ..req.region()
        },
        &mut cache,
        &|_| unreachable!(),
    )
    .unwrap();
    let mut silent = Request {
        monitor: Monitor::Mute,
        ..req
    }
    .backing(&p, &w, &mut cache)
    .unwrap();
    for _ in 0..34000 {
        assert_eq!(a.frame(), b.frame());
        assert_eq!(silent.frame(), [0., 0.]);
    }
    assert!(!p.tracks[0].mute);
    std::fs::remove_dir_all(&w.root).unwrap();
}
