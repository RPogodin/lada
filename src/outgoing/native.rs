//! The native client is owned by a single open panel. The endpoint stays
//! alive until its last scheduler drops the Arc. No physical destination is
//! enumerated, connected to, or written to by this module.
use super::Sink;
use crate::Result;
use std::time::Instant;

unsafe extern "C" {
    fn lada_output_create(hidden: i32, client: *mut u32, port: *mut u32) -> i32;
    fn lada_output_dispose(client: u32, port: u32);
    fn lada_host_nanos() -> u64;
    fn lada_output_send(port: u32, time: u64, words: *const u32, count: usize) -> i32;
}
pub(super) struct Native {
    client: u32,
    port: u32,
    start: Instant,
    epoch: u64,
}
impl Native {
    pub fn open(private: bool) -> Result<Self> {
        let mut client = 0;
        let mut port = 0;
        // SAFETY: the two output arguments are distinct initialized UInt32s.
        let error = unsafe { lada_output_create(i32::from(private), &mut client, &mut port) };
        if error != 0 {
            return Err(format!("CoreMIDI не создал выход · код {error}"));
        }
        let start = Instant::now();
        // SAFETY: this reads the host clock without borrowing any state.
        let epoch = unsafe { lada_host_nanos() };
        Ok(Self {
            client,
            port,
            start,
            epoch,
        })
    }
}
impl Sink for Native {
    fn send(&self, due: Instant, words: &[u32]) -> Result<()> {
        let stamp = self
            .epoch
            .saturating_add(due.saturating_duration_since(self.start).as_nanos() as u64);
        // SAFETY: C reads this slice synchronously. The port is owned by
        // self and is not disposed until all worker references are gone.
        let status = unsafe { lada_output_send(self.port, stamp, words.as_ptr(), words.len()) };
        if status == 0 {
            Ok(())
        } else {
            Err(format!("Ошибка передачи CoreMIDI · код {status}"))
        }
    }
}
impl Drop for Native {
    fn drop(&mut self) {
        // SAFETY: creation transferred one live client and endpoint here.
        unsafe { lada_output_dispose(self.client, self.port) }
    }
}
