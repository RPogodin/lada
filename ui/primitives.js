'use strict';
const $ = (s) => document.querySelector(s),
  $$ = (s) => [...document.querySelectorAll(s)];
const icons = {
  side: 'M4 3.5h16a1 1 0 0 1 1 1v15a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-15a1 1 0 0 1 1-1zM9 4v16',
  blocks: 'M3 15h6v3H3z M9 10.5h6v3H9z M15 6h6v3h-6z',
  sliders: 'M3 6h4m4 0h10M3 12h10m4 0h4M3 18h4m4 0h10M7 4h4v4H7zM13 10h4v4h-4zM7 16h4v4H7z',
  ribbon: 'M2 14c5 0 5-9 10-9s3 13 10 13M2 18c6 0 6-10 10-10s3 13 10 13',
  depth: 'M4 13l8 4 8-4M4 17l8 4 8-4M4 9l8-5 8 5-8 4z',
  snapX: 'M4 4v16M20 4v16M8 12h8m-3-3 3 3-3 3',
  intervals: 'M3 5h7m4 0h7M3 12h3m4 0h11M3 19h12m4 0h2M12 3v4M8 10v4M17 17v4',
  pin: 'M15 3l6 6-2 2-1.5-.5-5 5 .5 2-2 2L4.5 13l2-2 2 .5 5-5L13 5z M8 16l-5 5',
  duplex: 'M2 8h19l-4-4M22 16H3l4 4',
  search: 'M17.5 10.5a7 7 0 1 1-14 0 7 7 0 0 1 14 0 M15.5 15.5l5 5',
  keys: 'M3 5h18v14H3z M7.5 5v8 M12 5v8 M16.5 5v8 M6 13h3 M10.5 13h3 M15 13h3 M7.5 13v6 M12 13v6 M16.5 13v6',
  arrange: 'M3 4h12v3H3z M9 10.5h12v3H9z M3 17h8v3H3z M16 17h5v3h-5z',
  curve: 'M2 17c7 0 5-11 12-11h8 M6 13l1.5-2 2 1.5-1.5 2z',
  down: 'M6 9l6 6 6-6',
  right: 'M9 6l6 6-6 6',
  undo: 'M9 5l-6 6 6 6 M3 11h11a6 6 0 0 1 6 6v2',
  redo: 'M15 5l6 6-6 6 M21 11H10a6 6 0 0 0-6 6v2',
  stop: 'M6 6h12v12H6z',
  play: 'M7 4l13 8-13 8Z',
  pause: 'M6 5h4v14H6zM14 5h4v14h-4z',
  loop: 'M17 2l4 4-4 4 M3 11V9a3 3 0 0 1 3-3h15M7 22l-4-4 4-4m14-1v2a3 3 0 0 1-3 3H3',
  record: 'M18 12a6 6 0 1 1-12 0 6 6 0 1 1 12 0',
  pulse: 'M7 21H4L9 3h6l2 7M8 16h10l2 5H7m4-5L20 4m-5 5 3 2',
  volume: 'M3 9h4l5-4v14l-5-4H3z M16 9a5 5 0 0 1 0 6 M19 6a9 9 0 0 1 0 12',
  save: 'M5 3h11l5 5v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z M7 3v6h9V3M7 21v-7h10v7',
  export: 'M12 3v12m-5-5 5 5 5-5 M4 15v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4',
  plus: 'M5 12h14M12 5v14',
  minus: 'M5 12h14',
  settings:
    'M3 7h3m5 0h10M3 17h10m5 0h3 M11 7a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0 M18 17a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0',
  wave: 'M2 10v4m4-8v12M10 3v18m4-14v10m4-12v14m4-9v4',
  plug: 'M6 7h12v5a6 6 0 0 1-12 0zM9 3v4m6-4v4m-3 11v4',
  pencil: 'M4 16 16.5 3.5a2 2 0 0 1 3 0l1 1a2 2 0 0 1 0 3L8 20l-5 1z M14.5 5.5l4 4 M4 16l4 4',
  select: 'M8 4H4v4m8-4h3m3 0h2v4 M4 12v3m0 3v2h4 M11 11l10 4-4 2-2 4z',
  erase: 'M3 14 14 3a2 2 0 0 1 3 0l4 4a2 2 0 0 1 0 3L11 20H7l-4-4a1.5 1.5 0 0 1 0-2z M8 9l8 7M10 20h11',
  hand: 'M7 12V6a1.6 1.6 0 0 1 3.2 0v5-7a1.6 1.6 0 0 1 3.2 0v7-5a1.6 1.6 0 0 1 3.2 0v6-3a1.6 1.6 0 0 1 3.2 0v6a7 7 0 0 1-7 7H12c-3 0-5-2-7-5l-2-4c-1-2 1-3 2-2l2 2',
  grid: 'M4 4h16v16H4zM4 12h16M12 4v16',
  contour:
    'M3 17C7 17 7 5 11 5S15 19 21 9 M1.5 17a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0-3 0 M19.5 9a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0-3 0',
  steps: 'M3 18h6v-5h6V8h6 M3 6h6M3 10h3',
  variations: 'M2 12h4l6-6h9M6 12l6 6h9M18 3l3 3-3 3M18 15l3 3-3 3',
  fold: 'M4 12h16 M9 4l3 4 3-4M9 20l3-4 3 4',
  layers: 'M2 8l10-5 10 5-10 5z M3 12l9 5 9-5M3 16l9 5 9-5',
  follow: 'M5 4v16M19 4v16M8 12h8m-4-4 4 4-4 4',
  fit: 'M4 9V4h5M15 4h5v5M4 15v5h5m6 0h5v-5 M8 12h8',
  more: 'M5 12h.2M12 12h.2M19 12h.2',
  check: 'M4 12l5 5L20 6',
  chart: 'M4 19h16 M6 15V9m6 6V4m6 11v-4',
  help: 'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M9 9a3 3 0 1 1 4 3c-1 .4-1 1-1 2m0 3h.01',
  close: 'M6 6l12 12M6 18 18 6',
  archive: 'M3 4h18v5H3z M5 9v11h14V9 M10 13h4',
  open: 'M3 18V5h6l2 3h9v3M3 19l3-8h16l-3 8z',
  clock: 'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0M12 7v5l3 2',
  note: 'M9 18V6l11-3v12M9 18a3 2.5 0 1 1-6 0 3 2.5 0 1 1 6 0M20 15a3 2.5 0 1 1-6 0 3 2.5 0 1 1 6 0',
  copy: 'M8 8h12v13H8zM4 16V4h11',
  star: 'M12 2l3 6 7 1-5 5 1 7-6-3-6 3 1-7-5-5 7-1z',
  trash: 'M3 6h18M6 6l1 15h10l1-15M9 6V3h6v3m-5 4v7m4-7v7',
  cut: 'M4 4l16 16M20 4 4 20',
  left: 'M15 6l-6 6 6 6',
};
const icon = (name, size = 18, solid = false) =>
  `<svg aria-hidden="true" width="${size}" height="${size}" viewBox="0 0 24 24" fill="${solid || ['play', 'stop', 'pause', 'record'].includes(name) ? 'currentColor' : 'none'}" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="${name === 'more' ? 3.5 : 1.7}"><path d="${icons[name]}"/></svg>`;
const palette = ['#87e3bf', '#c1abff', '#fac385', '#82bdff', '#f99fbb', '#d8df86', '#7cdae8', '#ff977d'];
const esc = (x) =>
  String(x).replace(
    /[&<>"']/g,
    (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c],
  );
const clamp = (v, a, b) => Math.max(a, Math.min(v, b));
const mod = (v, n) => ((v % n) + n) % n;
const signed = (v) => (Number(String(v).replace(',', '.')) > 0 ? '+' : '') + v;
const fmt = (v, d = 1) =>
  Number(v)
    .toFixed(d)
    .replace('.', uiEnglish ? '.' : ',');
const pad = (n, k = 2) => String(n).padStart(k, '0');
const stepCents = (s) =>
  tune?.preset ? Math.floor(s / p.edo) * 1200 + tune.preset.cents[mod(s, p.edo)] : (1200 * s) / p.edo;
const gridName = () => tune?.preset?.name || p.edo + ' EDO';
function nearestRow(cents) {
  if (!tune?.preset) return Math.round((cents * p.edo) / 1200);
  const a = Math.floor(cents / 1200) * p.edo;
  let best = a;
  for (let i = a + 1; i <= a + p.edo; i++)
    if (Math.abs(stepCents(i) - cents) <= Math.abs(stepCents(best) - cents)) best = i;
  return best;
}
// Interpolate the actual gap between neighbours in irregular scales.
function rowAtCents(cents) {
  if (!tune?.preset) return (cents * p.edo) / 1200;
  let lower = nearestRow(cents);
  if (stepCents(lower) > cents) lower--;
  return lower + (cents - stepCents(lower)) / (stepCents(lower + 1) - stepCents(lower));
}
const toHz = (s, f = 0) => p.reference_hz * 2 ** ((stepCents(s) + f) / 1200);
const on = (selector, flag) => {
  const button = $(selector);
  const pressed = button.classList.toggle('on', flag);
  if (button.hasAttribute('aria-pressed')) button.setAttribute('aria-pressed', String(pressed));
  return pressed;
};
const pathName = (s) => String(s).split('/').pop();
const notes12 = ['C', 'C♯', 'D', 'D♯', 'E', 'F', 'F♯', 'G', 'G♯', 'A', 'A♯', 'B'];
function pitch(s, fine = 0) {
  const n = 69 + (stepCents(s) + fine) / 100,
    k = Math.round(n);
  return { name: notes12[mod(k, 12)] + (Math.floor(k / 12) - 1), cents: Math.round((n - k) * 100) };
}
const opt = (v, text, selected = false) =>
  `<option value="${esc(v)}" ${selected ? 'selected' : ''}>${esc(text)}</option>`;
const pianoCodes = [
  'KeyZ',
  'KeyX',
  'KeyC',
  'KeyV',
  'KeyB',
  'KeyN',
  'KeyM',
  'Comma',
  'Period',
  'Slash',
  'KeyQ',
  'KeyW',
  'KeyE',
  'KeyR',
  'KeyT',
  'KeyY',
  'KeyU',
  'KeyI',
  'KeyO',
  'KeyP',
];
