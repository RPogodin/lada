// CoreMIDI uses the host clock. Estimate a conversion to WebKit's monotonic
// millisecond clock from the shortest main-thread -> web-process delivery.
// Preserve each event's musical time even when many arrive together.
let midiClock = Infinity,
  midiClockAt = 0,
  midiEpoch = null,
  midiTimer = 0;
const scheduledMidi = [];
function inputTime(event) {
  const now = performance.now(),
    stamp = event?.timeStamp;
  return Number.isFinite(stamp) && stamp > 0 && stamp < now + 5 && stamp > now - 5000 ? stamp : now;
}
function syncHostClock(us, now = performance.now()) {
  const offset = now - us / 1000;
  if (!Number.isFinite(offset)) return;
  if (now - midiClockAt > 5000 || offset < midiClock || !Number.isFinite(midiClock)) {
    midiClock = offset;
    midiClockAt = now;
  }
}
function flushMidiPackets() {
  clearTimeout(midiTimer);
  scheduledMidi.length = 0;
  midiTimer = 0;
  midiEpoch = null;
}
function clearMidiState() {
  flushMidiPackets();
  midiWheel.fill(0);
  midiTouch.forEach((v) => {
    v[0] = 0;
    v[1] = 64;
  });
}
function drainMidi() {
  clearTimeout(midiTimer);
  midiTimer = 0;
  const now = performance.now();
  let i = 0;
  while (i < scheduledMidi.length && scheduledMidi[i].at <= now + 0.65) {
    const { at, word } = scheduledMidi[i++];
    window.ladaMidi((word >>> 16) & 255, (word >>> 8) & 127, word & 127, at);
  }
  if (i) scheduledMidi.splice(0, i);
  if (scheduledMidi.length) {
    midiTimer = setTimeout(drainMidi, Math.max(1, scheduledMidi[0].at - performance.now()));
  }
}
window.ladaMidiPacket = (events, hostMicros) => {
  const now = performance.now();
  syncHostClock(hostMicros, now);
  // Keep the queue bounded even when a virtual source floods the next
  // several seconds with future timestamps. Never leave a key sounding
  // if its pending NoteOff had to be discarded.
  if (scheduledMidi.length + events.length / 2 > 16384) {
    releaseKeys(true);
    clearMidiState();
    toast(uiText('Очередь MIDI переполнена. Клавиши отпущены.') + (armed ? uiText(' Запись продолжается.') : ''), true);
    return;
  }
  // One offset for a sustained note and for a complete recording. A busy
  // web process can delay the preview, never stretch a recorded trill.
  if (midiEpoch === null || (!armed && !held.size && !scheduledMidi.length)) midiEpoch = midiClock;
  for (let i = 0; i + 1 < events.length; i += 2) {
    const host = events[i] / 1000,
      word = events[i + 1];
    let at = host + midiEpoch;
    // Some virtual sources send invalid or stale time stamps. Bound their
    // effect on a new session and on queued future messages.
    if (!Number.isFinite(at) || at < now - 10000 || at > now + 5000) at = now;
    let j = scheduledMidi.length;
    if (j && scheduledMidi[j - 1].at > at) {
      let l = 0;
      while (l < j) {
        const m = (l + j) >>> 1;
        if (scheduledMidi[m].at <= at) l = m + 1;
        else j = m;
      }
    }
    scheduledMidi.splice(j, 0, { at, word });
  }
  drainMidi();
};
