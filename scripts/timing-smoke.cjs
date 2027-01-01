// Desktop JavaScript is embedded at compile time. Check the actual binary and
// exercise its timing functions, including variable tempi and loop seams.
const assert = require('node:assert/strict');
const path = require('node:path');
const vm = require('node:vm');
const fs = require('node:fs');
const { execFileSync } = require('node:child_process');
const root = path.resolve(__dirname, '..');
const bin = path.resolve(process.argv[2] || 'target/debug/edo');
const work = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'lada-timing-'));
let js;
try {
  const html = execFileSync(bin, ['ui-html', '--workspace', work], { encoding: 'utf8', maxBuffer: 4 << 20 });
  const body = html.match(/<script>([\s\S]+?)<\/script>/);
  assert.ok(body);
  js = body[1];
  new vm.Script(js, { filename: 'Lada/embedded.js' });
} finally {
  fs.rmSync(work, { force: true, recursive: true });
}
// MIDI overflow reports through uiText. Run the actual embedded translator
// and its catalog so a missing warning is visible even in this DOM-free test.
const language = fs.readFileSync(path.join(root, 'ui/language.js'), 'utf8');
const langAt = js.indexOf(language);
assert.ok(langAt >= 0, 'The tested binary has a stale language.js');
const locale = process.env.LADA_LANG === 'ru' ? 'ru' : 'en';
const local = ['tempo', 'record', 'miditime']
  .map((part) => {
    const code = fs.readFileSync(path.join(root, 'ui', part + '.js'), 'utf8');
    assert.ok(js.includes(code), 'The tested binary has a stale ' + part + '.js');
    return code;
  })
  .join('\n');

const sandbox = {
  performance: { now: () => 2000 },
  window: { LADA_LANG: locale },
  document: { documentElement: {} },
  p: null,
  setTimeout,
  clearTimeout,
  held: new Map(),
  armed: true,
  ppq: 960,
  tickTotal: () => 30720,
  grid: () => 240,
  snap: (t) => Math.round(t / 240) * 240,
  noteLen: () => 240,
  clamp: (v, a, b) => Math.max(a, Math.min(v, b)),
  mod: (x, n) => ((x % n) + n) % n,
  // Here we check the times. The editor smoke test uses real gestures too.
  wheelCurve: () => undefined,
  recordedControls: () => undefined,
};
const api = vm.runInNewContext(
  js.slice(0, langAt + language.length) +
    '\n' +
    local +
    String.raw`
  ({
    setup(song,start,strength,lengths,latency){
      p=song;takeOrigin=start;takeStarted=777;
      monitorSettings={snap_percent:strength,snap_lengths:lengths,latency_ms:latency};
    },
    clock:tempoClock,
    pending:()=>scheduledMidi.length,
    time:(dt)=>recordTime(takeTick(777+dt),777+dt),
    parts:(origin,dt)=>recordParts({at:origin,velocity:111,step:5},true,dt),
  })`,
  sandbox,
  { filename: 'Lada/timing.js', timeout: 2000 },
);
const warnings = [];
let released = 0;
sandbox.midiWheel = Array(16).fill(100);
sandbox.midiTouch = Array.from({ length: 16 }, () => [30, 91]);
sandbox.toast = (text) => warnings.push(text);
sandbox.releaseKeys = () => released++;
const flood = Array.from({ length: 1024 }, (_, i) => [5000000 + i, 0x904070]).flat();
for (let i = 0; i < 16; ++i) sandbox.window.ladaMidiPacket(flood, 2000000);
assert.equal(api.pending(), 16384);
sandbox.window.ladaMidiPacket(flood, 2000000);
assert.equal(api.pending(), 0);
assert.equal(released, 1);
assert.deepEqual(warnings, [
  locale === 'ru'
    ? 'Очередь MIDI переполнена. Клавиши отпущены. Запись продолжается.'
    : 'MIDI queue full. All keys released. Still recording.',
]);
assert.ok(sandbox.midiWheel.every((v) => v === 0));
assert.ok(sandbox.midiTouch.every(([a, b]) => a === 0 && b === 64));
// Independent integral in seconds using direct overlap with each tempo region.
function seconds(song, tick) {
  const marks = [{ tick: 0, bpm: song.bpm }, ...song.tempo, { tick: 1e9 }];
  let total = 0;
  for (let i = 0; i < marks.length - 1; i++) {
    const span = Math.max(0, Math.min(tick, marks[i + 1].tick) - marks[i].tick);
    total += (span * 60) / marks[i].bpm / 960;
  }
  return total;
}
let checks = 0,
  max = 0;
for (const loop_on of [false, true])
  for (const bpm of [20, 85, 120, 246, 400]) {
    const song = {
      bpm,
      loop_on,
      loop_start: 109,
      loop_end: 9652,
      tempo: [
        { tick: 355, bpm: 121.71 },
        { tick: 1801, bpm: 327.003 },
        { tick: 3567, bpm: 83.25 },
        { tick: 8320, bpm: 78.5 },
      ],
    };
    const left = loop_on ? song.loop_start : 0,
      right = loop_on ? song.loop_end : 30720,
      len = right - left;
    const period = seconds(song, right) - seconds(song, left);
    for (const latency of [-224, 0, 131])
      for (const elapsedLoops of loop_on ? [0, 1, 7, 231] : [0]) {
        api.setup(song, left, 0, true, latency);
        for (let i = 0; i < 257; i++) {
          const origin = left + ((i * 659 + 357) % len);
          const played = seconds(song, origin) - seconds(song, left) + elapsedLoops * period;
          if (played < 0.3) continue;
          const wall = played * 1000 + latency;
          if (!loop_on && wall >= 1000 * period) continue;
          const actual = api.time(wall);
          const err = Math.abs(actual - origin);
          max = Math.max(max, err);
          assert.ok(
            err < 1e-6,
            'Onset ' + JSON.stringify({ bpm, origin, actual, latency, elapsedLoops, wall }),
          );
          let duration = 1 + ((i * 179 + 142) % 3468);
          if (!loop_on) duration = Math.min(duration, right - origin);
          const finish = origin + duration;
          const held =
            finish > right
              ? seconds(song, left + finish - right) - seconds(song, origin) + period
              : seconds(song, finish) - seconds(song, origin);
          const notes = api.parts(actual, held * 1000);
          assert.equal(notes[0].start, origin);
          assert.equal(
            notes.reduce((sum, n) => sum + n.duration, 0),
            duration,
          );
          assert.equal(notes.length, finish > right ? 2 : 1);
          if (notes.length === 2) assert.equal(notes[1].start, left);
          checks++;
        }
      }
  }
let rounded = 0;
const song = { bpm: 125, loop_on: false, tempo: [] };
for (const lengths of [true, false])
  for (let s = 0; s <= 100; s++) {
    api.setup(song, 0, s, lengths, 0);
    for (let i = 1; i <= 200; i++) {
      const start = i * 36 + 17;
      const raw = (i * 1.25 + 15.111) * 2;
      const n = api.parts(start, raw / 2)[0];
      const expected = Math.round((start * (100 - s) + Math.round(start / 240) * 240 * s) / 100);
      const length = lengths
        ? Math.round((raw * (100 - s) + Math.max(1, Math.round(raw / 240)) * 240 * s) / 100)
        : Math.round(raw);
      assert.equal(n.start, expected);
      assert.equal(n.duration, length);
      rounded++;
    }
  }
console.log(
  'Parsed editor JS. Free onsets, holds and loop seams:',
  checks,
  'max tick deviation',
  max,
  'strength/length cases:',
  rounded,
);
