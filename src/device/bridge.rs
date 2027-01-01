//! FFI for the two instrument bundles. The controller serializes GUI and
//! program edits. The processor has its own exclusive, real-time handle.
use super::{
    Kind, Program,
    audio::{self, Audio, Control, Event},
    parameters,
};
use crate::{Result, rift, wave};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::ffi::{CStr, CString, c_char};
use std::ptr;

fn guarded<T: Default>(f: impl FnOnce() -> T) -> T {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_default()
}
fn text(body: String) -> *mut c_char {
    CString::new(body).map_or(ptr::null_mut(), CString::into_raw)
}
fn parse<T: DeserializeOwned>(v: &Value) -> Result<T> {
    serde_json::from_value(v.clone()).map_err(|e| e.to_string())
}
impl Control {
    fn request(&mut self, req: Value) -> Result<Value> {
        let a = &req["args"];
        match req["method"].as_str().unwrap_or_default() {
            "state" => Ok(json!(self.snapshot())),
            "boot" => Ok(json!({
                "kind":self.kind,"state":self.snapshot(),"from_track":self.from_track,"version":env!("CARGO_PKG_VERSION"),
                "tunings": crate::temperament::presets(),
                "equal":crate::tuning::POPULAR,
                "scenes":match self.kind{
                    Kind::Rift=>rift::library(),
                    Kind::Wave=>json!(wave::catalog()),
                },
                "init":if self.kind==Kind::Wave{json!(wave::Patch::default())}else{json!(rift::Patch::default())},
                "shapes":wave::SHAPES,"intervals":wave::intervals(),
            })),
            "update" => {
                let base = parse::<Program>(&a["base"])?;
                let mask = self.edit(&base, parse(&a["state"])?)?;
                Ok(json!({"mask":mask}))
            }
            "link" => {
                if parse::<bool>(&a["enabled"])? {
                    if self.link.is_none() {
                        self.link = Some(super::link::Server::start(self.kind)?);
                    }
                } else {
                    self.end_trial();
                    self.link = None;
                }
                Ok(json!(self.link.as_ref().map(|s| s.code())))
            }
            "listen" => {
                if let Some(i) = parse::<Option<usize>>(&a["index"])? {
                    let p = self
                        .link
                        .as_ref()
                        .and_then(|s| s.pending().get(i))
                        .cloned()
                        .ok_or("Unknown proposal.")?;
                    self.try_sound(&p)?;
                } else {
                    self.end_trial();
                }
                Ok(Value::Null)
            }
            "proposals" => {
                if a["dismiss"] == true {
                    self.end_trial();
                }
                let link = self.link.as_mut().ok_or("MCP is off.")?;
                if a["dismiss"] == true {
                    link.dismiss();
                }
                Ok(json!(link.pending()))
            }
            "activity" => {
                let mut activity = self.activity();
                if let Some(mut link) = self.link.take() {
                    link.poll(self);
                    activity["link"] = json!(link.code());
                    activity["proposals"] = json!(link.pending().len());
                    self.link = Some(link);
                }
                Ok(activity)
            }
            "pad" if self.kind == Kind::Rift => {
                if let Some(patch) = a.get("preview") {
                    self.replay(parse(&a["key"])?, parse(patch)?)?;
                } else {
                    self.pad(
                        parse(&a["point"])?,
                        parse(&a["key"])?,
                        parse::<Option<f64>>(&a["velocity"])?.unwrap_or_default(),
                    )?;
                }
                Ok(Value::Null)
            }
            "pattern" => {
                if a["pattern"] == "recent" {
                    self.recall()?;
                } else {
                    self.pattern(parse(&a["pattern"])?, parse(&a["key"])?)?;
                }
                Ok(Value::Null)
            }
            "key" => {
                self.monitor(
                    parse(&a["key"])?,
                    parse(&a["id"])?,
                    parse(&a["velocity"])?,
                    parse::<Option<f64>>(&a["cents"])?.unwrap_or_default(),
                )?;
                Ok(Value::Null)
            }
            "quiet" => {
                self.quiet();
                Ok(Value::Null)
            }
            "soundDrop" => Program::dropped(a["text"].as_str().unwrap_or_default(), self.kind),
            "waveFrames" if self.kind == Kind::Wave => {
                let p: wave::Patch = parse(&a["patch"])?;
                p.check()?;
                Ok(json!(p.frame_previews()))
            }
            "riftBytes" if self.kind == Kind::Rift => Ok(json!(crate::rift::from_base64(
                a["wav"].as_str().unwrap_or_default()
            )?)),
            "riftFit" if self.kind == Kind::Rift => crate::rift::fit_reply(&self.profile()?, a),
            "riftBorrow" if self.kind == Kind::Rift => crate::rift::borrow(a),
            "riftSimilar" if self.kind == Kind::Rift => crate::rift::similar::reply(a),
            "riftDirection" if self.kind == Kind::Rift => crate::rift::variation(a),
            "riftGesture" if self.kind == Kind::Rift => crate::rift::performance(a),
            _ => Err("Unknown instrument command".into()),
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ls_new(rift: bool, out: *mut *mut Audio) -> *mut Control {
    guarded(|| {
        if out.is_null() {
            return ptr::null_mut();
        }
        let (c, a) = audio::pair(if rift { Kind::Rift } else { Kind::Wave });
        unsafe { *out = Box::into_raw(Box::new(a)) };
        Box::into_raw(Box::new(c))
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ls_follow(c: *mut Control) -> bool {
    guarded(|| {
        let Some(c) = (unsafe { c.as_mut() }) else {
            return false;
        };
        c.follow_track();
        true
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ls_drop(c: *mut Control, a: *mut Audio) {
    guarded(|| unsafe {
        if !a.is_null() {
            drop(Box::from_raw(a));
        }
        if !c.is_null() {
            drop(Box::from_raw(c));
        }
    });
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ls_free(p: *mut c_char) {
    if !p.is_null() {
        unsafe { drop(CString::from_raw(p)) }
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ls_describe(c: *const Control) -> *mut c_char {
    guarded(|| {
        let control = unsafe { &*c };
        let values = control.snapshot().values(control.kind);
        let list = parameters::all(control.kind)
            .map(|p| {
                let mut item = json!(p);
                item["value"] = json!(values[p.id]);
                item
            })
            .collect::<Vec<_>>();
        text(json!(list).to_string())
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ls_rpc(c: *mut Control, data: *const c_char) -> *mut c_char {
    guarded(|| {
        if data.is_null() {
            return ptr::null_mut();
        }
        let body = unsafe { CStr::from_ptr(data) }.to_bytes();
        let reply = serde_json::from_slice(body)
            .map_err(|e| e.to_string())
            .and_then(|req| unsafe { (&mut *c).request(req) });
        let response = match reply {
            Ok(result) => json!({"ok":result}),
            Err(err) => json!({"error":crate::language::diagnostic(&err)}),
        };
        text(response.to_string())
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ls_state(c: *const Control) -> *mut c_char {
    guarded(|| text(serde_json::to_string(&unsafe { &*c }.snapshot()).unwrap_or_default()))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ls_load(c: *mut Control, bytes: *const u8, len: usize) -> bool {
    guarded(|| {
        if bytes.is_null() || !(1..=512 * 1024).contains(&len) {
            return false;
        }
        let data = unsafe { std::slice::from_raw_parts(bytes, len) };
        let Ok(p) = Program::decode(data) else {
            return false;
        };
        unsafe { (&mut *c).load(p).is_ok() }
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ls_sound(c: *const Control) -> *mut c_char {
    guarded(|| {
        let Ok(bytes) = unsafe { &*c }.snapshot().sound_bytes() else {
            return ptr::null_mut();
        };
        CString::new(bytes).map_or(ptr::null_mut(), CString::into_raw)
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ls_open_sound(c: *mut Control, bytes: *const u8, len: usize) -> bool {
    guarded(|| {
        if bytes.is_null() || !(1..=512 * 1024).contains(&len) {
            return false;
        }
        let data = unsafe { std::slice::from_raw_parts(bytes, len) };
        let control = unsafe { &mut *c };
        Program::decode(data)
            .and_then(|p| control.snapshot().with_sound(&p))
            .and_then(|p| control.replace(p, u32::MAX << parameters::FIRST))
            .is_ok()
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ls_imprint(bytes: *const u8, len: usize) -> *mut c_char {
    guarded(|| {
        if bytes.is_null() || !(1..=crate::wav::MAX_BYTES).contains(&len) {
            return ptr::null_mut();
        }
        let data = unsafe { std::slice::from_raw_parts(bytes, len) };
        let reply = match crate::rift::from_wav(data) {
            Ok(imprint) => json!({"ok":imprint}),
            Err(e) => json!({"error":crate::language::diagnostic(&e)}),
        };
        text(reply.to_string())
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ls_table(bytes: *const u8, len: usize, cycle: usize) -> *mut c_char {
    guarded(|| {
        if bytes.is_null() || !(1..=crate::wav::MAX_BYTES).contains(&len) {
            return ptr::null_mut();
        }
        let data = unsafe { std::slice::from_raw_parts(bytes, len) };
        let reply = match wave::Table::read(data, cycle) {
            Ok(t) => json!({"ok":{"frames":t.frames(),"data":t}}),
            Err(e) => json!({"error":crate::language::diagnostic(&e)}),
        };
        text(reply.to_string())
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ls_param(c: *const Control, id: u32, value: f64) -> bool {
    guarded(|| unsafe { (&*c).param(id as usize, value as f32) })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ls_get(c: *const Control, id: u32) -> f64 {
    guarded(|| unsafe { f64::from((&*c).get(id as usize)) })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ls_disconnect(c: *mut Control) {
    guarded(|| unsafe {
        (&*c).end_trial();
        (&mut *c).link = None;
    });
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ls_quiet(c: *mut Control) {
    guarded(|| unsafe { (&mut *c).quiet() });
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ls_process(
    a: *mut Audio,
    rate: f64,
    bpm: f64,
    reset: bool,
    offline: bool,
    events: *const Event,
    count: usize,
    l: *mut f32,
    r: *mut f32,
    n: usize,
) -> bool {
    guarded(|| {
        if a.is_null()
            || (events.is_null() && count != 0)
            || l.is_null()
            || r.is_null()
            || n > 1048576
            || count > 16384
        {
            return false;
        }
        unsafe {
            (*a).offline = offline;
            (&mut *a).process(
                rate,
                bpm,
                reset,
                if count == 0 {
                    &[]
                } else {
                    std::slice::from_raw_parts(events, count)
                },
                std::slice::from_raw_parts_mut(l, n),
                std::slice::from_raw_parts_mut(r, n),
            );
        }
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_wav_enters_the_plug_in_as_a_small_playable_patch() {
        let mut bytes = Vec::new();
        crate::wav::header(&mut bytes, 24000, 1, 16, 48000).unwrap();
        for i in 0..24_000 {
            bytes.extend(crate::wav::pcm16((i as f32 * 0.12).sin() * 0.61));
        }
        let (mut control, mut processor) = audio::pair(Kind::Rift);
        let mut state = control.snapshot();
        let raw = unsafe { CString::from_raw(ls_imprint(bytes.as_ptr(), bytes.len())) };
        let parsed: Value = serde_json::from_slice(raw.as_bytes()).unwrap();
        assert_eq!(parsed["ok"], json!(crate::rift::from_wav(&bytes).unwrap()));
        assert!(raw.as_bytes().len() < 950);
        let note = audio::Event {
            kind: 1,
            id: 0,
            key: 60,
            value: 0.87,
            ..Default::default()
        };
        let mut output = vec![0.; 4096];
        let mut play = |p: Program| {
            control.load(p).unwrap();
            let mut l = output.clone();
            processor.process(48000., 120., true, &[note], &mut l, &mut output);
            l
        };
        let mut patch =
            serde_json::from_value::<crate::rift::Patch>(parsed["ok"]["patch"].clone()).unwrap();
        state.rift = Some(patch);
        let printed = play(state.clone());
        patch.imprint = None;
        patch.ringing = None;
        state.rift = Some(patch);
        let plain = play(state);
        assert_ne!(printed, plain);
        assert!(printed.iter().any(|v| v.abs() > 0.01));
    }
    #[test]
    fn portable_sounds_cross_over_without_retuning_or_changing_the_output() {
        let mut source = Program::factory(Kind::Rift, 28).unwrap();
        source.edo = 31;
        source.output = 0.;
        source.bypass = true;
        source.name = "Свет · 23".into();
        let (mut original, _) = audio::pair(Kind::Rift);
        original.load(source.clone()).unwrap();
        let mut target = Program::factory(Kind::Rift, 3).unwrap();
        target.edo = 24;
        target.reference_hz = 432.;
        target.transpose = -target.edo;
        target.output = 64.7;
        target.bend = 48;
        let (mut recipient, _) = audio::pair(Kind::Rift);
        recipient.load(target.clone()).unwrap();
        let (mut other, _) = audio::pair(Kind::Wave);
        let wave = other.snapshot();
        unsafe {
            let data = CString::from_raw(ls_sound(&original));
            let raw = data.as_bytes();
            assert!(Program::decode(raw).unwrap().rift == source.rift);
            assert!(!ls_open_sound(&mut recipient, raw.as_ptr(), raw.len() - 1));
            assert_eq!(recipient.snapshot(), target);
            assert!(!ls_open_sound(&mut other, raw.as_ptr(), raw.len()));
            assert_eq!(other.snapshot(), wave);
            assert!(ls_open_sound(&mut recipient, raw.as_ptr(), raw.len()));
            target.rift = source.rift;
            target.name = source.name.clone();
            assert_eq!(recipient.snapshot(), target);
            let host = CString::from_raw(ls_state(&original));
            assert!(ls_load(
                &mut recipient,
                host.as_ptr().cast(),
                host.as_bytes().len()
            ));
            assert_eq!(recipient.snapshot(), source);
        }
    }
}
