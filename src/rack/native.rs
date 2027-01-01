//! The same host API is registered by the signed desktop
//! companion and the VST3 wrapper. The command-line and MCP server never
//! load third-party code while inspecting a borrowed score.
use super::{External, Result};
use serde_json::{Value, json};
use std::{
    ffi::{CStr, CString, c_char, c_void},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};

#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub(crate) struct Event {
    pub offset: u32,
    pub status: u8,
    pub key: u8,
    pub value: u8,
    bend: u8,
}
impl Event {
    pub fn new(offset: u32, status: u8, key: u8, value: u8, bend: u8) -> Self {
        Self {
            offset,
            status,
            key,
            value,
            bend,
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Api {
    request: unsafe extern "C" fn(*mut *mut c_void, *const c_char) -> *mut c_char,
    release: unsafe extern "C" fn(*mut c_char),
    destroy: unsafe extern "C" fn(*mut c_void),
    render: unsafe extern "C" fn(
        *mut c_void,
        u64,
        f64,
        f64,
        f64,
        *const Event,
        usize,
        *mut f32,
        *mut f32,
        u32,
        f64,
        u8,
    ) -> i32,
}
static API: OnceLock<Api> = OnceLock::new();
static SERIES: AtomicU64 = AtomicU64::new(1);
pub(crate) fn next() -> u64 {
    SERIES.fetch_add(1, Ordering::Relaxed)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn lr_tracks(api: *const Api) {
    if let Some(api) = unsafe { api.as_ref() } {
        let _ = API.set(*api);
    }
}
fn api() -> Result<&'static Api> {
    API.get()
        .ok_or_else(|| "Откройте Lada.app или Lada Roll с поддержкой VST3".into())
}
fn send(slot: &mut *mut c_void, params: Value) -> Result<Value> {
    let ops = api()?;
    let text = CString::new(params.to_string()).map_err(|e| e.to_string())?;
    // The host returns a malloc-backed, zero-terminated JSON string. Release
    // it in the module that created it, even on a malformed reply.
    let answer = unsafe { (ops.request)(slot, text.as_ptr()) };
    if answer.is_null() {
        return Err("Нет ответа от инструмента".into());
    }
    let parsed = unsafe { serde_json::from_slice::<Value>(CStr::from_ptr(answer).to_bytes()) };
    unsafe { (ops.release)(answer) };
    let parsed = parsed.map_err(|e| e.to_string())?;
    if let Some(s) = parsed["error"].as_str() {
        return Err(s.into());
    }
    Ok(parsed)
}
pub(crate) fn list() -> Result<Value> {
    if API.get().is_none() {
        return Ok(json!({"list":[],"offline":true}));
    }
    send(&mut std::ptr::null_mut(), json!({"op":"list"}))
}
#[derive(Debug)]
struct Slot(*mut c_void, bool);
// Objective-C++ owns this allocation until the last editor/plan reference
// goes away. Only render is callable on the audio thread. The native slot
// serializes control operations with a non-blocking audio-side guard.
unsafe impl Send for Slot {}
unsafe impl Sync for Slot {}
impl Drop for Slot {
    fn drop(&mut self) {
        if let Some(api) = API.get() {
            unsafe { (api.destroy)(self.0) }
        }
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Instance(Arc<Slot>);
impl PartialEq for Instance {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
#[derive(Clone, Copy)]
pub(crate) struct Clock {
    pub owner: u64,
    pub bpm: f64,
    pub beat: f64,
    pub sample: f64,
    pub offline: bool,
    pub rate: f64,
}
impl Instance {
    pub fn connect(ext: &External, rate: f64) -> Result<(Self, Value)> {
        Self::connect_seeded(ext, rate, None)
    }
    pub fn connect_seeded(
        ext: &External,
        rate: f64,
        seed: Option<&crate::device::Program>,
    ) -> Result<(Self, Value)> {
        ext.check()?;
        let mut ptr = std::ptr::null_mut();
        let mut request = json!({"op":"connect","id":ext.id,"rate":rate,"data":ext.data});
        if let Some(program) = seed
            && ext.data.is_empty()
            && crate::device::Kind::hosted(&ext.id) == Some(program.check()?)
        {
            request["seed"] =
                Value::String(serde_json::to_string(program).map_err(|e| e.to_string())?);
        }
        let data = send(&mut ptr, request)?;
        if ptr.is_null() {
            return Err("Не удалось открыть инструмент".into());
        }
        Ok((Self(Arc::new(Slot(ptr, data["track_pitch"] == true))), data))
    }
    pub fn track_pitch(&self) -> bool {
        self.0.1
    }
    pub fn call(&self, args: Value) -> Result<Value> {
        let mut ptr = self.0.0;
        send(&mut ptr, args)
    }
    pub fn render(
        &self,
        clock: Clock,
        events: &[Event],
        left: &mut [f32],
        right: &mut [f32],
    ) -> i32 {
        if left.len() != right.len() || left.len() > 512 {
            return -2;
        }
        let Some(api) = API.get() else { return -2 };
        unsafe {
            (api.render)(
                self.0.0,
                clock.owner,
                clock.bpm,
                clock.beat,
                clock.sample,
                events.as_ptr(),
                events.len(),
                left.as_mut_ptr(),
                right.as_mut_ptr(),
                left.len() as u32,
                clock.rate,
                u8::from(clock.offline),
            )
        }
    }
}
