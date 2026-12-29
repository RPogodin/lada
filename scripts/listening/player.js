'use strict';
const byId = (id) => document.getElementById(id);
const catalog = JSON.parse(byId('data').textContent);
byId('data').remove();
function bytes(base64) {
  const raw = atob(base64),
    data = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) data[i] = raw.charCodeAt(i);
  return data;
}
for (const item of catalog) {
  item.p = JSON.parse(new TextDecoder().decode(bytes(item.score))).project;
  item.name = item.p.title.split(' · ')[0];
  item.duration = item.pair[0].frames / 48000;
  item.gains = item.pair.map((part) =>
    Math.pow(10, (Math.min(...item.pair.map((p) => p.lufs)) - part.lufs) / 20),
  );
  const points = [{ tick: 0, bpm: item.p.bpm }, ...(item.p.tempo || [])];
  item.sec = (tick) => {
    let sum = 0;
    for (let i = 0; i < points.length && points[i].tick < tick; i++) {
      const end = Math.min(tick, points[i + 1]?.tick ?? tick);
      sum += ((end - points[i].tick) * 60) / 960 / points[i].bpm;
    }
    return sum;
  };
  item.bars = Array.from({ length: item.p.bars + 1 }, (_, i) => item.sec(i * item.p.beats_per_bar * 960));
  item.notes = item.p.tracks.flatMap((track, part) =>
    track.notes.map((n) => {
      const cents = (1200 * n.step) / item.p.edo + (n.fine || 0);
      const round = Math.sign(cents) * Math.round((Math.abs(cents) * 12) / 1200) * 100;
      return { start: item.sec(n.start), end: item.sec(n.start + n.duration), pitch: [cents, round], part };
    }),
  );
  const pitches = item.notes.flatMap((n) => n.pitch);
  item.lo = Math.min(...pitches) - 170;
  item.hi = Math.max(...pitches) + 170;
}
let index = 0,
  mode = 0,
  offset = 0,
  context,
  buffers,
  loading,
  running = false,
  epoch = 0,
  base = 0;
let players = [],
  animation,
  link;
const active = () => catalog[index];
const clock = (s) => Math.floor(s / 60) + ':' + String(Math.floor(s % 60)).padStart(2, '0');
function time() {
  if (!players.length) return offset;
  const t = Math.max(0, context.currentTime - base);
  return index ? t % active().duration : Math.min(active().duration, t);
}
function tick() {
  const item = active();
  const pos = time();
  const bar = item.bars.findIndex((t) => t > pos);
  byId('time').textContent = clock(pos);
  byId('bar').textContent = bar < 0 ? 'Tail' : 'Bar ' + bar + ' / ' + item.p.bars;
  const needle = byId('needle');
  needle.style.left = 'clamp(0px,' + (100 * pos) / item.duration + '%,100% - 2px)';
  const seek = byId('seek');
  seek.value = pos;
  seek.setAttribute('aria-valuetext', clock(pos));
  if (!index && players.length && pos >= item.duration) {
    stop();
    offset = 0;
    update();
    return;
  }
  if (running) animation = requestAnimationFrame(tick);
}
function update() {
  cancelAnimationFrame(animation);
  byId('play').setAttribute('aria-label', running ? 'Pause' : 'Play');
  byId('symbol').setAttribute('d', running ? 'M5 4h5v16H5zM14 4h5v16h-5z' : 'M6 3l15 9-15 9z');
  tick();
}
function silence() {
  const now = context?.currentTime || 0;
  for (const [src, gain] of players) {
    gain.gain.setTargetAtTime(0, now, 0.003);
    src.stop(now + 0.025);
  }
  players = [];
}
function stop() {
  epoch++;
  offset = time();
  running = false;
  silence();
  byId('status').textContent = '';
  update();
}
function position(at) {
  const end = active().duration;
  offset = Math.max(0, Math.min(end - 0.001, at));
  if (players.length) {
    silence();
    startPair();
  }
  update();
}
function startPair() {
  const item = active();
  const now = context.currentTime + 0.025;
  if (offset >= item.duration - 0.005) offset = 0;
  base = now - offset;
  players = buffers.map((buffer, n) => {
    const source = context.createBufferSource(),
      gain = context.createGain();
    source.buffer = buffer;
    source.loop = index !== 0;
    source.loopEnd = item.duration;
    source.connect(gain);
    gain.connect(context.destination);
    gain.gain.value = 0;
    if (n === mode) gain.gain.setTargetAtTime(item.gains[n], now, 0.0025);
    source.start(now, offset);
    return [source, gain];
  });
}
async function play() {
  if (running) return;
  const id = ++epoch;
  running = true;
  update();
  try {
    context ??= new AudioContext();
    const item = active();
    const resume = context.resume();
    if (!buffers) byId('status').textContent = 'Preparing both recordings…';
    loading ??= Promise.all(item.pair.map((raw) => context.decodeAudioData(bytes(raw.audio).buffer)));
    const [pair] = await Promise.all([loading, resume]);
    if (id !== epoch) return;
    buffers = pair;
    byId('status').textContent = '';
    startPair();
    update();
  } catch (e) {
    if (id !== epoch) return;
    loading = null;
    stop();
    byId('status').textContent =
      'Audio could not be decoded. Try a browser with AAC support or download the Lada project.';
  }
}
function compare(next) {
  mode = next;
  byId('original').setAttribute('aria-pressed', String(mode === 0));
  byId('twelve').setAttribute('aria-pressed', String(mode === 1));
  byId('facts').style.color = mode ? 'var(--b)' : 'var(--a)';
  if (players.length) {
    const now = context.currentTime;
    players.forEach(([, gain], n) =>
      gain.gain.setTargetAtTime(n === mode ? active().gains[n] : 0, now, 0.005),
    );
  }
  draw();
}
function draw() {
  const item = active(),
    chart = byId('chart');
  const w = chart.clientWidth,
    h = chart.clientHeight;
  const dpr = Math.min(devicePixelRatio || 1, 3);
  chart.width = Math.round(w * dpr);
  chart.height = Math.round(h * dpr);
  const c = chart.getContext('2d');
  c.scale(dpr, dpr);
  const x = (s) => (s * w) / item.duration,
    y = (p) => ((item.hi - p) * h) / (item.hi - item.lo);
  for (let at = Math.ceil(item.lo / 1200) * 1200; at < item.hi; at += 1200) {
    c.fillStyle = '#ffffff04';
    c.fillRect(0, y(at + 600), w, y(at) - y(at + 600));
    c.fillStyle = '#ffffff12';
    c.fillRect(0, y(at), w, 1);
  }
  for (const [b, t] of item.bars.entries()) {
    if (!index && b % 4 !== 0) c.fillStyle = '#ffffff08';
    else c.fillStyle = '#ffffff24';
    c.fillRect(Math.round(x(t)), 0, 1, h);
  }
  if (!index) {
    c.fillStyle = '#ffcb8410';
    c.fillRect(x(item.bars[23]), 0, x(item.bars[25] - item.bars[23]), h);
  }
  const thickness = Math.max(2.4, Math.min(h / 37, 6));
  for (let j = item.notes.length - 1; j >= 0; j--) {
    const n = item.notes[j];
    const focus = !n.part || (!index && n.part === 1);
    c.fillStyle = focus ? (mode ? '#cebbff' : '#8deac5') : n.part === 1 ? '#e7c89cbc' : '#9db1cd73';
    const height = focus ? thickness : thickness * 0.73;
    const length = Math.max(focus ? 2 : 1.5, x(n.end - n.start) - 0.6);
    c.fillRect(x(n.start), y(n.pitch[mode]) - height / 2, length, height);
  }
}
function select(n) {
  const keep = running;
  stop();
  index = n;
  offset = 0;
  buffers = null;
  loading = null;
  const item = active(),
    p = item.p;
  document.title = item.name + ' · Lada';
  byId('title').textContent = item.name;
  byId('facts').textContent = [
    n ? 'Étude ' + String(n).padStart(2, '0') : 'Feature',
    p.edo + ' EDO',
    p.beats_per_bar + '/4',
    n ? p.bpm + ' BPM' : '32 bars',
  ].join('  ·  ');
  const difference = Math.max(
    ...item.notes.filter((x) => !x.part).map((x) => Math.abs(x.pitch[0] - x.pitch[1])),
  );
  byId('story').textContent = !n
    ? 'The first four bars fit a piano keyboard. By the chorus, the octave has 31 steps. Jump to bars 24–25 and switch between A and B to hear the difference.'
    : 'Each step spans ' +
      (1200 / p.edo).toFixed(2) +
      ' cents. In 12 EDO, notes in the theme shift by up to ' +
      difference.toFixed(1) +
      ' cents. The étude loops.';
  byId('original').querySelector('span').textContent = p.edo + ' EDO';
  byId('cue').textContent = n ? 'Restart' : 'From bar 24';
  byId('seek').max = item.duration;
  byId('total').textContent = clock(Math.round(item.duration));
  if (link) URL.revokeObjectURL(link);
  link = URL.createObjectURL(new Blob([bytes(item.score)], { type: 'application/octet-stream' }));
  byId('download').href = link;
  byId('download').download = p.title + '.lada';
  byId('download').setAttribute('aria-label', 'Download “' + p.title + '” as a .lada project');
  Array.from(byId('list').children).forEach((el, k) => el.setAttribute('aria-current', String(k === n)));
  compare(0);
  update();
  if (keep) play();
}
catalog.forEach((item, n) => {
  const button = document.createElement('button');
  const label = document.createElement('small'),
    name = document.createElement('span'),
    tuning = document.createElement('b');
  label.textContent = n ? String(n).padStart(2, '0') : '♪';
  name.textContent = item.name;
  tuning.textContent = item.p.edo;
  button.append(label, name, tuning);
  button.onclick = () => {
    if (n !== index) select(n);
    if (!running) play();
    if (window.innerWidth <= 800) byId('facts').scrollIntoView({ block: 'start' });
  };
  byId('list').append(button);
});
byId('play').onclick = () => (running ? stop() : play());
byId('original').onclick = () => compare(0);
byId('twelve').onclick = () => compare(1);
byId('cue').onclick = () => {
  position(index ? 0 : active().bars[23]);
  play();
};
byId('seek').oninput = (e) => position(Number(e.target.value));
document.onkeydown = (e) => {
  if (e.ctrlKey || e.metaKey || e.altKey || e.repeat) return;
  if (e.code === 'KeyA') compare(0);
  else if (e.code === 'KeyB') compare(1);
  else if (e.code === 'Space') {
    e.preventDefault();
    byId('play').click();
  }
};
window.onresize = draw;
select(0);
