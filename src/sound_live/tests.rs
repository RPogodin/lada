use super::*;
use crate::{
    realtime,
    synth::{Cache, Region, Render},
    workspace::unique,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{fs, thread, time::Duration};

fn request(w: &Workspace, data: Value) -> Result<Value> {
    w.live.call(w, serde_json::from_value(data).unwrap())
}
fn send(w: &Workspace, data: Value) -> Value {
    request(w, data).unwrap()
}

fn attach(w: &Workspace, player: &mut Player, hub: &mut Hub) -> String {
    w.live.identify("Секция A");
    let id = send(w, json!({"action":"offer"}))["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(hub.pending(w)[0]["id"], id);
    assert_eq!(hub.pending(w)[0]["name"], "Секция A");
    assert_eq!(send(w, json!({"action":"status"}))["state"], "pending");
    assert_eq!(
        send(w, json!({"action":"exchange","id":id}))["state"],
        "pending"
    );
    assert!(request(w, json!({"action":"offer"})).is_err());
    assert!(request(w, json!({"action":"exchange","id":"other"})).is_err());
    assert!(hub.start(w, player, "../../score").is_err());
    hub.start(w, player, &id).unwrap();
    for _ in 0..100 {
        if send(w, json!({"action":"status","id":id}))["state"] == "open" {
            assert!(hub.pending(w).as_array().unwrap().is_empty());
            assert!(hub.status()["ready"].as_bool().unwrap());
            return id;
        }
        thread::sleep(Duration::from_millis(4));
    }
    panic!("No listener handshake");
}

#[test]
fn full_duplex_matches_control_audio_and_never_feeds_return_back() {
    let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
    let d = w.read().unwrap();
    let prepared = || {
        Render::new(&d.project, Region::default(), &mut Cache::default(), &|s| {
            w.audio(s)
        })
        .unwrap()
    };
    let (mut player, mut mixer) = realtime::pair();
    let (mut reference, mut other) = realtime::pair();
    let mut hub = Hub::default();
    let id = attach(&w, &mut player, &mut hub);
    let pcm = STANDARD.encode([0x24; BYTES * 8]);
    let mut output = [0.; 2 * BLOCK];
    let mut baseline = [0.; 2 * BLOCK];
    let mut peak = 0f32;
    let mut index = 0;
    for i in 0..32 {
        if i == 4 {
            player.play(prepared()).unwrap();
            reference.play(prepared()).unwrap();
        }
        let offered = send(
            &w,
            json!({"action":"exchange","id":id,"read_blocks":0,"send_pcm16":pcm}),
        );
        assert_eq!(offered["accepted_blocks"], 8);
        let mut original = Vec::new();
        for _ in 0..8 {
            mixer.fill(&mut output);
            other.fill(&mut baseline);
            for (play, dry) in output.iter().zip(baseline) {
                peak = peak.max((play - dry).abs());
                original.extend(crate::wav::pcm16(dry));
            }
        }
        let result = send(&w, json!({"action":"exchange","id":id,"read_blocks":8}));
        assert_eq!(result["capture_dropped"], 0);
        assert_eq!(result["indices"][0], index);
        for j in 0..8 {
            if i < 4 {
                assert!(result["song_frames"][j].is_null() && result["song_ticks"][j].is_null())
            } else {
                let absolute = (index + j - 32) * BLOCK;
                let tick = d
                    .project
                    .clock()
                    .tick_at(absolute as f64 / RATE as f64)
                    .round() as u32;
                assert_eq!(result["song_frames"][j], absolute);
                assert_eq!(result["song_ticks"][j], tick);
            }
        }
        let actual = STANDARD.decode(result["pcm16"].as_str().unwrap()).unwrap();
        assert_eq!(original.len(), actual.len());
        assert!(original == actual);
        index += 8;
        if i < 4 {
            assert!(actual.iter().all(|&x| x == 0));
        }
    }
    println!(
        "full duplex {index} blocks, {} samples identical, return peak {peak}",
        index * BLOCK * 2
    );
    assert!(peak > 0.02);
    assert_eq!(hub.status()["returns"], 256);
    assert!(hub.volume(&id, 101).is_err());
    hub.volume(&id, 0).unwrap();
    assert_eq!(hub.status()["percent"], 0);
    assert!(request(&w, json!({"action":"exchange","id":id,"send_pcm16":"AQI="})).is_err());
    assert!(request(&w, json!({"action":"exchange","id":id,"read_blocks":33})).is_err());
    assert!(request(&w, json!({"action":"exchange","id":id,"wait_ms":201})).is_err());
    assert!(request(&w, json!({"action":"close","id":"xx"})).is_err());
    hub.stop();
    mixer.fill(&mut output);
    player.clean();
    assert!(hub.status().is_null());
    assert_eq!(send(&w, json!({"action":"status"}))["state"], "closed");
    assert_eq!(w.read().unwrap().revision, d.revision);
    fs::remove_dir_all(w.root).unwrap();
}
#[test]
fn no_invitation_without_a_client_and_a_late_peer_cannot_block_the_editor() {
    let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
    assert!(request(&w, json!({"action":"offer"})).is_err());
    let (mut player, mut mixer) = realtime::pair();
    let mut hub = Hub::default();
    let id = attach(&w, &mut player, &mut hub);
    let pcm = STANDARD.encode([0x12; BYTES * 32]);
    for accepted in [32, 32, 0] {
        let r = send(
            &w,
            json!({"action":"exchange","id":id,"read_blocks":0,"send_pcm16":pcm}),
        );
        assert_eq!(r["accepted_blocks"], accepted);
    }
    let mut frames = [0.; BLOCK * 2];
    for _ in 0..200 {
        mixer.fill(&mut frames);
    }
    assert!(frames.iter().all(|&v| v == 0.));
    let r = send(&w, json!({"action":"exchange","id":id,"read_blocks":32}));
    assert_eq!(r["capture_dropped"], 72);
    assert_eq!(r["queued_capture"], 96);
    assert_eq!(r["played_return"], 64);
    assert_eq!(r["indices"][31], 31);
    assert_eq!(
        send(&w, json!({"action":"close","id":id}))["state"],
        "closed"
    );
    for _ in 0..100 {
        if hub.status()["closed"] == true {
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
    assert!(hub.status().is_null());
    let session = send(&w, json!({"action":"offer"}));
    assert_ne!(session["id"], id);
    assert!(hub.start(&w, &mut player, &id).is_err());
    send(&w, json!({"action":"close","id":session["id"]}));
    assert!(hub.pending(&w).as_array().unwrap().is_empty());
    assert_eq!(fs::read_dir(w.root.join("live")).unwrap().count(), 0);
    fs::remove_dir_all(w.root).unwrap();
}

#[test]
fn explicit_capture_keeps_stereo_before_fader_with_timed_gaps_and_no_dry_audio() {
    let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
    let (mut player, mut mixer) = realtime::pair();
    let mut hub = Hub::default();
    let id = attach(&w, &mut player, &mut hub);
    let stamp = |action: &str, tag: u32| json!({"action":action,"id":id,"tag":tag});
    let source = w.read().unwrap();
    let p = &source.project;
    let render = Render::new(p, Region::default(), &mut Cache::default(), &|s| w.audio(s)).unwrap();
    player.play(render).unwrap();
    let mut frames = [0f32; 2 * BLOCK];
    let transmit = |n: usize, v: u8| {
        let pcm: Vec<_> = (0..BYTES * n).map(|i| (i % 251) as u8 ^ v).collect();
        let reply = send(
            &w,
            json!({"action":"exchange","id":id,"read_blocks":32,"send_pcm16":STANDARD.encode(&pcm)}),
        );
        assert_eq!(reply["accepted_blocks"], n);
        pcm
    };
    transmit(4, 4);
    for _ in 0..4 {
        mixer.fill(&mut frames)
    }
    assert!(hub.last_recording().is_null());
    assert!(w.files("inbox", "wav").unwrap().is_empty());
    assert!(
        hub.record(&w, &json!({"action":"start","id":"other"}))
            .is_err()
    );
    let s = hub.record(&w, &stamp("start", 0)).unwrap();
    let tag = s["active"]["recording"]["tag"].as_u64().unwrap() as u32;
    assert!(hub.record(&w, &stamp("start", 0)).is_err());
    assert!(hub.record(&w, &stamp("finish", tag + 1)).is_err());
    for _ in 0..5 {
        mixer.fill(&mut frames)
    }
    hub.volume(&id, 0).unwrap();
    let mut expected = transmit(10, 243);
    for _ in 0..13 {
        mixer.fill(&mut frames)
    }
    assert!(frames.iter().any(|&v| v != 0.));
    expected.extend([0; 3 * BYTES]);
    expected.extend(transmit(24, 93));
    for _ in 0..31 {
        mixer.fill(&mut frames)
    }
    assert_eq!(hub.status()["recording"]["blocks"], 34);
    let r = hub.record(&w, &stamp("finish", tag)).unwrap();
    let recent = &r["recent"];
    assert_eq!(recent["saved"], true);
    assert_eq!(recent["blocks"], 37);
    assert_eq!(recent["first_block"], 9);
    assert!(recent["first_tick"].is_number());
    assert_eq!(recent["gap_blocks"], 3);
    let path = w
        .child("inbox", recent["name"].as_str().unwrap(), "wav")
        .unwrap();
    let wav = fs::read(path).unwrap();
    assert_eq!(wav.len(), 44 + expected.len());
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(wav[22], 2);
    assert_eq!(wav[34], 16);
    assert!(wav[44..] == expected);
    assert_eq!(crate::wav::decode(&wav).unwrap().len(), 37 * BLOCK);
    println!(
        "return capture: {} exact stereo source bytes including three missing block intervals",
        expected.len()
    );
    let new = hub.record(&w, &stamp("start", 0)).unwrap();
    let next = new["active"]["recording"]["tag"].as_u64().unwrap() as u32;
    assert_ne!(tag, next);
    transmit(15, 77);
    for _ in 0..15 {
        mixer.fill(&mut frames)
    }
    hub.record(&w, &stamp("cancel", next)).unwrap();
    assert_eq!(w.files("inbox", "wav").unwrap().len(), 1);
    hub.record(&w, &stamp("start", 0)).unwrap();
    let last = transmit(17, 95);
    for _ in 0..17 {
        mixer.fill(&mut frames)
    }
    hub.stop();
    let recent = hub.last_recording();
    assert_eq!(recent["blocks"], 17);
    let path = w
        .child("inbox", recent["name"].as_str().unwrap(), "wav")
        .unwrap();
    assert!(fs::read(path).unwrap()[44..] == last);
    assert_eq!(w.read().unwrap().revision, source.revision);
    fs::remove_dir_all(w.root).unwrap();
}
#[test]
fn capture_limit_is_exact_without_polling_the_desktop() {
    let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
    let (mut player, mut mixer) = realtime::pair();
    let mut hub = Hub::default();
    let id = attach(&w, &mut player, &mut hub);
    hub.record(&w, &json!({"id":id,"action":"start"})).unwrap();
    let mut frames = [0f32; 2 * BLOCK];
    let payload = STANDARD.encode([66; 32 * BYTES]);
    let req = json!({"action":"exchange","id":id,"send_pcm16":payload,"read_blocks":32});
    for _ in 0..180 {
        let v = send(&w, req.clone());
        assert_eq!(v["accepted_blocks"], 32);
        for _ in 0..32 {
            mixer.fill(&mut frames);
        }
    }
    assert!(hub.status()["recording"].is_null());
    let r = hub.last_recording();
    assert_eq!(r["seconds"], 30.0);
    assert_eq!(r["blocks"], 5625);
    assert_eq!(r["gap_blocks"], 0);
    let path = w
        .child("inbox", r["name"].as_str().unwrap(), "wav")
        .unwrap();
    let wav = fs::read(path).unwrap();
    assert_eq!(wav.len(), 44 + 30 * 48000 * 4);
    assert!(wav[44..].iter().all(|&b| b == 66));
    hub.stop();
    fs::remove_dir_all(w.root).unwrap();
}

#[test]
fn transport_locations_remain_sample_aligned_through_tempo_and_loop_wrap() {
    let w = Workspace::open(std::env::temp_dir().join(unique())).unwrap();
    let mut p = w.read().unwrap().project;
    p.bpm = 120.;
    p.tempo = vec![
        crate::tempo::Point {
            tick: 800,
            bpm: 90.,
        },
        crate::tempo::Point {
            tick: 1300,
            bpm: 170.,
        },
    ];
    p.loop_on = true;
    p.loop_start = 317;
    p.loop_end = 1513;
    let (mut player, mut mixer) = realtime::pair();
    let mut hub = Hub::default();
    let id = attach(&w, &mut player, &mut hub);
    let r = Render::new(
        &p,
        Region {
            from: p.loop_start,
            looping: true,
            ..Default::default()
        },
        &mut Cache::default(),
        &|s| w.audio(s),
    )
    .unwrap();
    let clock = p.clock();
    let first = (p.seconds(p.loop_start) * RATE as f64).round() as usize;
    let len = (p.seconds(p.loop_end) * RATE as f64).round() as usize - first;
    player.play(r).unwrap();
    // Deliberately use 128- and 384-frame slices to cross callback boundaries.
    let mut out = [0f32; 3 * BLOCK];
    let mut count = 0usize;
    for _ in 0..24 {
        for _ in 0..16 {
            mixer.fill(&mut out[..BLOCK]);
            mixer.fill(&mut out);
        }
        let data = send(&w, json!({"action":"exchange","id":id,"read_blocks":32}));
        for i in 0..32 {
            let frame = first + count * BLOCK % len;
            let tick = clock.tick_at(frame as f64 / RATE as f64).round() as u32;
            assert_eq!(data["indices"][i], count);
            assert_eq!(data["song_frames"][i], frame);
            assert_eq!(data["song_ticks"][i], tick);
            count += 1;
        }
    }
    player.stop().unwrap();
    mixer.fill(&mut out[..BLOCK * 2]);
    let data = send(&w, json!({"action":"exchange","id":id,"read_blocks":1}));
    assert!(data["song_frames"][0].is_null());
    assert_eq!(data["song_ticks"], json!([null]));
    println!(
        "{count} block timestamps matched, {} complete wraps, {len} samples per loop",
        count * BLOCK / len
    );
    hub.stop();
    fs::remove_dir_all(w.root).unwrap();
}
