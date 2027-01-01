'use strict';
const $ = (s) => document.querySelector(s),
  $$ = (s) => [...document.querySelectorAll(s)];
const icons = {
  side: 'M4 3.5h16a1 1 0 0 1 1 1v15a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-15a1 1 0 0 1 1-1zM9 4v16',
  blocks: 'M3 15h6v3H3z M9 10.5h6v3H9z M15 6h6v3h-6z',
  sliders:'M3 6h4m4 0h10M3 12h10m4 0h4M3 18h4m4 0h10M7 4h4v4H7zM13 10h4v4h-4zM7 16h4v4H7z',
  ribbon:'M2 14c5 0 5-9 10-9s3 13 10 13M2 18c6 0 6-10 10-10s3 13 10 13',
  depth:'M4 13l8 4 8-4M4 17l8 4 8-4M4 9l8-5 8 5-8 4z',
  snapX:'M4 4v16M20 4v16M8 12h8m-3-3 3 3-3 3',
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
const fmt = (v, d = 1) => Number(v).toFixed(d).replace('.', uiEnglish ? '.' : ',');
const pad = (n, k = 2) => String(n).padStart(k, '0');
const tickTotal = () => p.bars * p.beats_per_bar * ppq;
function tickText(ticks) {
  const n = Math.abs(ticks);
  if (uiEnglish) return ticks + (n === 1 ? ' tick' : ' ticks');
  if (n % 100 >= 11 && n % 100 <= 14) return ticks + ' тиков';
  return ticks + (n % 10 === 1 ? ' тик' : n % 10 >= 2 && n % 10 <= 4 ? ' тика' : ' тиков');
}
const color = (t) => palette[t.color];
const current = () => p.tracks.find((t) => t.id === trackID) || p.tracks[0];
const selNotes = () => (selected.size ? current().notes.filter((n) => selected.has(n.id)) : []);
const grid = () => Number($('#grid').value);
const noteLen = () => (grid() === 1 ? 240 : grid());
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
function timeAt(tick) {
  const q = Math.floor(tick / ppq);
  return (
    pad(1 + Math.floor(q / p.beats_per_bar), 3) +
    '.' +
    (1 + (q % p.beats_per_bar)) +
    '.' +
    (Math.floor(((tick % ppq) * 4) / ppq) + 1)
  );
}
let p,
  revision = 0,
  ppq = 960,
  tune,
  bank,
  root,
  binary,
  trackID = 1,
  selected = new Set(),
  tool = 'draw';
let ghosts = true,
  fold = false,
  follow = true,
  armed = false,
  playing = false,
  at = 0,
  atTime = 0,
  lastDoc;
let pending = 0,
  requestID = 0,
  polling = false,
  external = null,
  toastTimer,
  recorded = [],
  baseOctave = 0;
const waiting = new Map(),
  held = new Map();
const dialog = $('#dialog');
const roll = $('#roll');
function rpc(method, args = {}) {
  return new Promise((resolve, reject) => {
    const id = ++requestID;
    waiting.set(id, { resolve, reject });
    try {
      window.webkit.messageHandlers.lada.postMessage({ method, id, args: JSON.parse(JSON.stringify(args)) });
    } catch (e) {
      waiting.delete(id);
      reject(e);
    }
  });
}
window.ladaReply = ({ id, value, error }, hostMicros) => {
  if (hostMicros) syncHostClock(hostMicros);
  if (id === -1) {
    if (error) {
      fail(error);
      return;
    }
    if (dialog.open) dialog.close();
    drag = null;
    fiveGuide = null;
    interruptTake();
    generation++;
    selected.clear();
    trackID = value.p.tracks[0].id;
    scrollXTick = 0;
    span = 16 * ppq;
    playState(false, 0);
    applyState(value);
    focusNotes(false);
    return;
  }
  const cb = waiting.get(id);
  if (!cb) return;
  waiting.delete(id);
  if (error) cb.reject(new Error(uiFragment(String(error))));
  else cb.resolve(value);
};
function toast(text, err = false, duration = null) {
  if (dialog.open && err) {
    $('#dialogError').textContent = text;
    $('#dialogError').hidden = false;
    return;
  }
  const t = $('#toast');
  t.hidden = false;
  t.textContent = text;
  t.classList.toggle('error', err);
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (t.hidden = true), duration ?? (err ? 5200 : 2300));
}
function fail(e) {
  toast(e?.message || String(e), true);
}
window.addEventListener('unhandledrejection', (e) => fail(e.reason));
window.addEventListener('error', (e) => fail(e.message));
function bars(id, w = 28) {
  const heights = [
    [5, 11, 18, 14, 9, 7, 3],
    [6, 14, 10, 19, 12, 6, 3],
    [3, 9, 15, 20, 12, 6, 3],
    [7, 15, 12, 17, 7, 5, 4],
    [12, 18, 10, 8, 7, 5, 3],
    [18, 10, 7, 12, 5, 4, 2],
  ];
  return `<svg aria-hidden="true" class="mini" width="${w}" height="24" viewBox="0 0 28 24" fill="currentColor">${heights[Math.floor((id - 1) / 50) % 6].map((h, i) => `<rect x="${i * 4}" y="${12 - h / 2}" width="2.5" height="${h}" rx="1.25"/>`).join('')}</svg>`;
}

let queue = Promise.resolve(),
  generation = 0,
  writeErrors = 0;
window.ladaBeforeClose = async () => {
  const before = writeErrors;
  if (armed) finishRecord();
  else releaseKeys(true);
  await flushPiano();
  await queue;
  await rpc('quitReady', { ok: writeErrors === before });
};
window.ladaMenu = (name) => {
  if (!p || drag) return true;
  const textEdit = ['cut', 'copy', 'paste', 'selectAll', 'undo', 'redo'].includes(name);
  if (name === 'save' && !window.LADA_VST && dialog.open && $('#waveSave')) {
    if (!$('#waveSaveAs').open) $('#waveSave').click();
    return true;
  }
  if (dialog.open && $('#waveDesk') && !$('#waveSaveAs')?.open && (name === 'undo' || name === 'redo') &&
      !document.activeElement?.matches('input:not([type=range],[type=checkbox])')) {
    $(name === 'undo' ? '#waveUndo' : '#waveRedo').click();
    return true;
  }
  if (textEdit && inField()) return false;
  if (dialog.open) {
    if (name === 'guide' && $('#bookSearch')) {
      $('#bookSearch').focus();
      $('#bookSearch').select();
    }
    return true;
  }
  const commands = {
    new: newProject,
    open: openProject,
    import: importMidi,
    transcribe: () => transcribePanel(),
    arrange: arrangePanel,
    tempoMap: tempoPanel,
    scalaImport: scalaPanel,
    etudes: etudePanel,
    save: () => saveFile('lada'),
    versions: versionsPanel,
    part: () => openPart(),
    export: exportPanel,
    settings: projectSettings,
    undo: () => historyStep(false),
    redo: () => historyStep(true),
    cut: () => copySelection(true),
    copy: () => copySelection(),
    paste: pasteSelection,
    selectAll: () => select(current().notes.map((n) => n.id)),
    duplicate,
    split: splitNotes,
    join: joinNotes,
    notes: notePanel,
    tuning: tuningPanel,
    listen: listeningPanel,
    piano: pianoPanel,
    scale: scalePanel,
    fiveNotes: fivePanel,
    variations: () => variationPanel(),
    nextNote: nextNotePanel,
    continuum: () => {
      if (!ink.active) toggleContinuum();
      roll.focus();
    },
    wave: wavePanel,
    rack: rackPanel,
    effects: effectsPanel,
    instruments: instrumentPanel,
    presets: presetPanel,
    timbre: timbrePanel,
    bend: bendPanel,
    harmony: harmonyPanel,
    counterline: counterPanel,
    motif: motifPanel,
    repeats: repeatPanel,
    hear: playChoices,
    nudge: shiftPanel,
    morph: morphPanel,
    automation: laneMenu,
    intonation: intonationPanel,
    intervals: () => {
      if (!intervalGuide.open) toggleIntervals();
    },
    balance: balancePanel,
    glide: glidePanel,
    typing: typingPanel,
    contour: () => setTool('contour'),
    shape: shapePanel,
    analyze: analyzePanel,
    midi: midiPanel,
    daw: dawPanel,
    monitor: monitorPanel,
    commands: commandPanel,
    guide: guidePanel,
    mixer: mixPanel,
    keyboard: toggleKeyDock,
    sound: soundPanel,
    live: duplexPanel,
    mcp: mcpPanel,
    help: helpPanel,
    connect: connectMcp,
  };
  if (!Object.hasOwn(commands, name)) return false;
  if (armed) {
    finishRecord();
    queue.then(() => commands[name]());
  } else commands[name]();
  return true;
};
function enqueue(task) {
  pending++;
  const version = generation;
  const run = queue.then(() => {
    if (generation !== version) throw new Error(uiText('Действие отменено после изменения проекта'));
    return task();
  });
  queue = run
    .catch(async (e) => {
      writeErrors++;
      if (generation !== version) return;
      generation++;
      fail(e);
      try {
        const fresh = await rpc('refresh');
        applyState(fresh, fresh.revision !== revision);
      } catch (reload) {
        fail(reload);
      }
    })
    .finally(() => {
      pending--;
    });
  return run;
}
function edit(label, edits, after = () => {}) {
  if (!edits.length) return Promise.resolve();
  return enqueue(async () => {
    const s = await rpc('edit', { revision, label, edits });
    applyState(s);
    after();
    selectionInfo();
    paint();
    return s;
  });
}
function settings(changes, label = uiText('Параметры проекта')) {
  return edit(label, [{ op: 'settings', ...changes }]);
}
function setTrack(changes, label = uiText('Дорожка'), track = trackID) {
  return edit(label, [{ op: 'track', track, ...changes }]);
}
function historyStep(redo) {
  if (armed) finishRecord();
  return enqueue(async () => {
    applyState(await rpc('undo', { revision, redo }));
  });
}
function updateSaveBadge() {
  if (!lastDoc) return;
  $('#saved').textContent =
    (armed
      ? uiText('Запись · ') + recorded.length + ' · '
      : lastDoc.by === 'MCP'
        ? 'MCP · '
        : window.LADA_VST
          ? 'VST3 · '
          : uiText('Сохранено · ')) +
    'v' +
    revision;
  $('.saveState').classList.toggle('capturing', armed);
}
function applyState(doc, externalChange = false) {
  if (doc.revision < revision) return;
  const old = p;
  if (ink.active && drag?.ink && revision !== doc.revision) endDrag(null,true);
  if (externalChange) {
    generation++;
    if (!interruptTake()) toast(uiFragment(doc.by) + ' · ' + uiFragment(doc.label));
  }
  const centerCents = old && stepCents(centerStep);
  p = doc.p;
  overviewKey = '';
  rollPreview = null;
  if (fiveGuide && (!old || old.edo !== p.edo || old.temperament !== p.temperament ||
      old.tonic !== p.tonic || old.scale.join() !== p.scale.join())) fiveGuide = null;
  revision = doc.revision;
  tune = doc.tuning;
  lastDoc = doc;
  if (!p.tracks.some((t) => t.id === trackID)) trackID = p.tracks[0].id;
  if (old && (old.edo !== p.edo || old.temperament !== p.temperament)) {
    flushPiano();
    selected.clear();
    baseOctave = 0;
    centerStep = nearestRow(centerCents);
  }
  const oldSel = selected;
  selected = new Set(
    current()
      .notes.filter((n) => oldSel.has(n.id))
      .map((n) => n.id),
  );
  $('#title').textContent = p.title;
  $('#undo').disabled = !doc.can_undo;
  $('#redo').disabled = !doc.can_redo;
  tempoHeader(estimated());
  on('#tempoMap', !!p.tempo?.length);
  $('#meter').textContent = p.beats_per_bar + '/4';
  $('#tuning b').textContent = gridName();
  $('#tuning').title = gridName() + ' · ' + uiText('Строй и точность интервалов');
  $('#stepSize').textContent = tune.preset
    ? p.edo + uiText(' ст. · 2/1')
    : uiText('1 шаг = ') + fmt(tune.step_cents, 2) + ' ¢';
  updateSaveBadge();
  $('#saved').title = uiFragment(doc.by) + ' · ' + uiFragment(doc.label);
  if (!old || old.edo !== p.edo || old.temperament !== p.temperament) loadPiano(doc.piano);
  else if (old.tonic !== p.tonic || old.scale.join() !== p.scale.join()) loadPiano(doc.piano, false);
  on('#loop', p.loop_on);
  if (
    keysOpen &&
    (!old ||
      old.edo !== p.edo ||
      old.temperament !== p.temperament ||
      old.tonic !== p.tonic ||
      old.scale.join() !== p.scale.join() ||
      old.reference_hz !== p.reference_hz)
  )
    refreshKeyboard();
  paintTracks();
  rebuild();
  selectionInfo();
}
function selectTrack(id) {
  if (id === trackID) return;
  if (armed) finishRecord();
  releaseKeys(false);
  trackID = id;
  if (window.LADA_VST && stepEntry) vstResetEntry();
  selected.clear();
  paintTracks();
  rebuild();
  selectionInfo();
  focusNotes(false);
}
function paintTracks() {
  const t = current(),
    ins = bank[t.instrument - 1];
  $('#trackCount').textContent = p.tracks.length;
  $('#tracks').innerHTML = p.tracks
    .map((v, i) => {
      const chosen = v.id === trackID,
        mute = v.mute || (!v.solo && p.tracks.some((o) => o.solo));
      const inst = bank[v.instrument - 1];
      return uiText`<div class="track ${chosen ? 'chosen' : ''} ${mute ? 'muted' : ''}" style="--tc:${color(v)}" data-id="${v.id}">
      <button class="pick" aria-pressed="${chosen}" aria-label="${esc(v.name)}" title="${esc(v.name)} · двойной щелчок для настройки">
        <span class="trackIndex" aria-hidden="true">${pad(i + 1)}</span>
        <span class="tText"><span class="trackName">${esc(v.name)}</span><span class="trackSound">${v.external&&!v.external.connected?lab('Offline · ','Откл. · '):''}${esc(v.external?.name || v.patch_name || v.sample?.name || (v.tone.pure ? uiText('Синус') : inst.registers ? inst.name.split(' · ')[0] : inst.family))} · ${v.notes.length}</span></span>
        <canvas aria-hidden="true" class="partPreview"></canvas>
      </button>
      <button aria-label="${lab('Mute', 'Заглушить')} · ${esc(v.name)}" class="icon mute ${v.mute ? 'on' : ''}" title="Заглушить ${esc(v.name)}" aria-pressed="${v.mute}">M</button>
      <button aria-label="${lab('Solo', 'Соло')} · ${esc(v.name)}" class="icon solo ${v.solo ? 'on' : ''}" title="Соло ${esc(v.name)}" aria-pressed="${v.solo}">S</button>
    </div>`;
    })
    .join('');
  paintPartPreviews();
  $('#editor').style.setProperty('--track', color(t));
  $('#addTrack').disabled = p.tracks.length >= 32;
  $('#channelName').textContent = t.name;
  $('#channel').style.setProperty('--fill', color(t));
  $('#patchMark').innerHTML = bars(t.instrument, 32);
  $('#patchMark').style.color = color(t);
  $('#timbre').hidden = !!t.sample || !!t.external || !!t.wave;
  studioControls(t);
  on('#timbre', customTone(t.tone));
  $('#choose b').textContent =
    t.external?.name || t.patch_name || t.sample?.name || (t.tone.pure ? uiText('Синус') : ins.registers ? ins.name : ins.family);
  $('#choose small').textContent = (t.wave || t.external) ? lab('Sound library','Библиотека') : t.sample
    ? t.zones?.length
      ? uiText('WAV · регистров ') + (t.zones.length + 1)
      : 'WAV · ' + fmt(t.sample.root_hz, 2) + uiText(' Гц')
    : t.tone.pure
      ? uiText('Чистый тон')
      : (ins.registers ? uiText('VSCO · регистров ') + ins.registers : ins.name.split(' · ')[1]) +
        (customTone(t.tone) ? uiText(' · свой') : '');
  $('#gain').value = Math.round(t.gain * 100);
  $('#pan').value = Math.round(t.pan * 100);
  if (window.LADA_VST) vstTracks();
  sliders();
}
function sliders() {
  $$('input[type=range]').forEach((x) =>
    x.style.setProperty('--pct', ((x.value - x.min) / (x.max - x.min)) * 100 + '%'),
  );
  $('#gainO').textContent = $('#gain').value + '%';
  const pan = +$('#pan').value;
  $('#panO').textContent = pan === 0 ? uiText('Центр') : (pan < 0 ? uiText('Л ') : uiText('П ')) + Math.abs(pan);
}
function selectionInfo() {
  if (intervalGuide.open) $('#intervalPin').disabled = !selected.size;
  const ns = selNotes(),
    n = ns[0],
    x = $('#noteInfo');
  x.disabled = !n;
  showFiveButton();
  if (ink.active) inkControls();
  x.title =
    (n
      ? uiText('Номера нот для MCP · ') +
        ns
          .slice(0, 10)
          .map((v) => '#' + v.id)
          .join(' ') +
        (ns.length > 10 ? ' …' : '') +
        '\n'
      : '') + uiText('Параметры нот · двойной щелчок по ноте');
  $('#bend').hidden = $('#harmony').hidden = !n;
  $('#playPick').hidden = !n && !pickPlayback;
  $('#varButton').hidden = !canVary(ns);
  on(
    '#bend',
    ns.some(hasExpression),
  );
  x.textContent =
    ns.length === 1
      ? uiText`Шаг ${signed(n.step)} · ${fmt(toHz(n.step, n.fine), 2)} Гц · ${tickText(n.duration)} · ${n.velocity}${n.fine ? ' · ' + signed(fmt(n.fine)) + ' ¢' : ''}`
      : ns.length
        ? uiText`Выбрано нот · ${ns.length}`
        : uiText('Нет выделения');
}
function preview(step, extra = {}) {
  if (window.LADA_AUDIO) return;
  rpc('preview', { track: trackID, step, ...extra }).catch(fail);
}
function playState(isPlaying, tick, left = 0, audition = null) {
  if (playing !== isPlaying) {
    playing = isPlaying;
    $('#play').innerHTML = icon(playing ? 'pause' : 'play');
    if (!playing && armed) finishRecord();
  }
  at = tick;
  atTime = performance.now();
  showPick(isPlaying ? audition : null);
  cuePosition(isPlaying ? left : 0);
  updateHead();
}
function estimated() {
  if (!playing) return at;
  if (window.LADA_VST && vstStatus?.bpm && !pickPlayback) {
    let tick = at + (clamp(performance.now() - atTime, 0, 120) * vstStatus.bpm * ppq) / 60000;
    if (p.loop_on && tick >= p.loop_end)
      tick = p.loop_start + mod(tick - p.loop_start, p.loop_end - p.loop_start);
    return clamp(tick, 0, tickTotal());
  }
  const c = tempoClock();
  let time = c.seconds(at) + clamp(performance.now() - atTime, 0, 150) / 1000;
  if (pickPlayback) {
    const { from, to, repeat } = pickPlayback;
    if (time >= c.seconds(to)) {
      if (!repeat) return to;
      const start = c.seconds(from);
      time = start + mod(time - start, c.seconds(to) - start);
    }
    return clamp(c.tick(time), from, to);
  }
  if (p.loop_on && time >= c.seconds(p.loop_end)) {
    const start = c.seconds(p.loop_start);
    time = start + mod(time - start, c.seconds(p.loop_end) - start);
  }
  return clamp(c.tick(time), 0, tickTotal());
}
function updateHead() {
  if (!p || !W) return;
  const tick = estimated();
  const secs = tempoClock().seconds(tick);
  if (p.tempo?.length) tempoHeader(tick);
  $('#position').textContent = timeAt(tick);
  $('#clock').textContent =
    pad(Math.floor(secs / 60)) + ':' + pad(Math.floor(secs % 60)) + '.' + (Math.floor(secs * 10) % 10);
  if (playing && leadUntil > performance.now()) displayLead(performance.now());
  if (playing && follow && !drag && (tick < scrollXTick || xAt(tick) > KEYS + viewWidth() - 1)) {
    scrollXTick = clamp(tick, 0, Math.max(0, tickTotal() - span));
    paint();
  }
  const x = xAt(tick);
  $('#mapHead').style.transform = 'translateX(' + Math.round(KEYS + (tick / tickTotal()) * viewWidth()) + 'px)';
  reliefPlayhead(tick);
  if (ink.active) inkPlayhead(tick);
  else illuminatePlayback(tick);
  $('#playhead').hidden = x < KEYS - 1 || x > KEYS + viewWidth()+2;
  $('#playhead').style.transform = 'translateX(' + Math.round(x) + 'px)';
}
async function transport(action, pos, details) {
  if (pending) {
    const before = generation;
    await queue;
    if (generation !== before) return;
  }
  if ((action === 'play' || action === 'audition') && window.LADA_AUDIO) {
    fail(uiText('Не удалось открыть аудиовыход macOS. Проверьте устройство вывода и перезапустите Lada'));
    return;
  }
  if (action === 'play' && !dialog.open && showOfflineTracks(()=>transport(action,pos,details)))return;
  if (['stop', 'pause'].includes(action)) releaseKeys(true);
  try {
    const r =
      action === 'record'
        ? await rpc('recordStart', { at: Math.floor(pos), revision })
        : await rpc('transport', { action, at: pos, revision, ...details });
    if (r.review !== undefined) reviewNotice(r.review);
    if (armed && (action === 'seek' || action === 'record')) {
      takeOrigin = r.at;
      takeStarted = performance.now();
      if (action === 'seek' || waitingForCount) captureFrom = takeStarted;
    }
    playState(r.playing, r.at, r.lead_frames, r.audition);
  } catch (e) {
    if (action === 'record') interruptTake();
    fail(e);
  } finally {
    if (action === 'record') waitingForCount = false;
  }
}
function playPause() {
  transport(playing ? 'pause' : 'play');
}
let fullSelectionRequested = false;
async function poll() {
  if (!p || polling) return;
  polling = true;
  try {
    const ids = [];
    for (const id of selected) {
      if (!fullSelectionRequested && ids.length >= 256) break;
      ids.push(id);
    }
    const complete = fullSelectionRequested;
    fullSelectionRequested = false;
    const view = {
      track: trackID,
      selected: ids,
      complete_selection: complete,
      audition_key: pickPlayback?.key,
      selected_count: selected.size,
      recording: armed,
      counting_in: counting(),
      metronome: monitorSettings.enabled,
      record_snap: monitorSettings.snap_percent,
      snap_lengths: monitorSettings.snap_lengths,
      step_entry: stepEntry,
      keyboard: keysOpen ? (keyMap?.layout ?? null) : null,
      grid: grid(),
      folded: fold || !!fiveGuide,
      piano: pianoView(),
      intervals: intervalView(),
      lane: lowerLane,
      continuum: continuumView(),
      bpm: tempoClock().segment(estimated()).bpm,
      comparing,
      mixer: !!mixView,
      listening: listenerView?.current ?? null,
      daw: !!dawView,
      from: Math.floor(scrollXTick),
      to: Math.ceil(scrollXTick + span),
    };
    const request = { revision, view };
    if (window.LADA_VST) request.entry = vstEntryTarget();
    const r = await rpc('poll', request);
    if (window.LADA_VST) vstUpdate(r);
    fullSelectionRequested = !!r.get_selection;
    if (r.job) renderProgress(r.job);
    if (mixView) mixView(r.mix, r.levels, r.peaks);
    if (dawView) dawView(r.daw, r.state?.revision);
    if (listenerView) listenerView.poll(view.listening, r.listening, r.state?.revision, r.playing);
    if (r.inbox) inboxNotice(r.inbox);
    if (r.clients) clientNotice(r.clients);
    duplexNotice(r.duplex, r.invitations, r.return_take);
    if (r.state && r.state.revision > revision) external = r.state;
    if (external && !pending && !drag) {
      if (external.revision > revision) applyState(external, true);
      external = null;
    }
    if (r.review !== undefined) reviewNotice(r.review);
    playState(r.playing, r.at, r.lead_frames, r.audition);
    if (armed && held.size) paint();
    updateReviewCursor();
    updateAssemblyHead();
    $$('#vu b').forEach((b, i) =>
      b.style.setProperty(
        '--volume',
        clamp(100 + 40 * Math.log10(Math.max(0.001, r.peaks[i])), 0, 100) + '%',
      ),
    );
  } catch (e) {
    fail(e);
  } finally {
    polling = false;
  }
  // Return an explicitly requested long selection before the next timer.
  if (fullSelectionRequested) poll();
}
function animation() {
  if (playing) updateHead();
  requestAnimationFrame(animation);
}
function setTool(t) {
  if (intervalGuide.listen) listenIntervals(false);
  tool = t;
  rollPreview = null;
  paint();
  $$('[data-tool]').forEach((e) => {
    e.classList.toggle('on', e.dataset.tool === tool);
    e.setAttribute('aria-pressed', String(e.dataset.tool === tool));
  });
  roll.style.cursor = {
    draw: 'crosshair',
    select: 'default',
    erase: 'cell',
    hand: 'grab',
    contour: 'crosshair',
  }[tool];
  if (ink.active) inkTool(t);
  if (t === 'contour') toast(uiText('Проведите линию слева направо · ⇧ для выделения'));
  paint();
}
function toggleFold() {
  if (fiveGuide) {
    leaveFive();
    return;
  }
  fold = !fold;
  localStep = null;
  rememberPiano({ folded: fold });
  rebuild();
  focusNotes(false);
}
function toggleGhosts() {
  ghosts = !ghosts;
  on('#ghosts', ghosts);
  paint();
}
function addTrack() {
  const id = p.next_track,
    ix = p.tracks.length;
  edit(
    uiText('Добавлена дорожка'),
    [
      {
        op: 'add_track',
        name: uiText('Дорожка ') + (ix + 1),
        instrument: [1, 103, 361, 261, 806, 412, 707, 918][ix % 8],
      },
      ...(window.LADA_VST?[]:[{op:'wave', track:id, preset:[1, 8, 19, 25, 14, 4, 37, 31][ix % 8]}]),
    ],
    () => {
      selectTrack(id);
      $('.track.chosen')?.scrollIntoView({ block: 'nearest' });
    },
  );
}
function bindApp() {
  bindIntervals();
  $('#wireButton').onclick = duplexPanel;
  $('#wireHead').onclick = disconnectWire;
  window.addEventListener(
    'keydown',
    (e) => {
      if ((wireState || pairing) && e.altKey && e.code === 'Escape') {
        e.preventDefault();
        e.stopImmediatePropagation();
        disconnectWire();
      }
    },
    true,
  );
  $('#cancelExport').onclick = () => rpc('cancelExport').catch(fail);
  $$('[data-icon]').forEach((b) => {
    b.innerHTML = icon(b.dataset.icon);
    if (b.title) b.setAttribute('aria-label', b.title);
  });
  $$('[data-tool]').forEach((b) => (b.onclick = () => setTool(b.dataset.tool)));
  const buttons = {
    project: projectPanel,
    commands: commandPanel,
    goTo: () => commandPanel(timeAt(Math.min(estimated(), tickTotal() - 1))),
    save: () => saveFile('lada'),
    export: exportPanel,
    undo: () => historyStep(false),
    redo: () => historyStep(true),
    play: playPause,
    loop: () => settings({ loop_on: !p.loop_on }, uiText('Петля')),
    stop: () => transport('stop'),
    meter: projectSettings,
    tempoMap: tempoPanel,
    record: toggleRecord,
    mixer: mixPanel,
    addTrack,
    arrange: arrangePanel,
    choose: instrumentPanel,
    waveOpen: wavePanel,
    rackOpen: rackPanel,
    fxOpen: effectsPanel,
    timbre: timbrePanel,
    editTrack: trackPanel,
    sound: soundPanel,
    mcp: mcpPanel,
    tuning: tuningPanel,
    scale: () => (fiveGuide ? fivePanel() : scalePanel()),
    fiveNotes: fivePanel,
    noteInfo: notePanel,
    playPick: togglePicked,
    varButton: () => variationPanel(),
    bend: bendPanel,
    harmony: harmonyPanel,
    fold: toggleFold,
    ghosts: toggleGhosts,
    intervals: toggleIntervals,
    follow: () => {
      follow = !follow;
      on('#follow', follow);
    },
    zoomOut: () => zoom(1.35),
    zoomIn: () => zoom(1 / 1.35),
    fit: () => focusNotes(true),
    analyze: analyzePanel,
    more: editPanel,
    stepEntry: toggleStepEntry,
    playKeys: toggleKeyDock,
    hideKeys: toggleKeyDock,
    help: helpPanel,
    closeDialog: () => dialog.close(),
  };
  const captureBefore = new Set([
    'project',
    'commands',
    'goTo',
    'mixer',
    'meter',
    'addTrack',
    'arrange',
    'export',
    'sound',
    'mcp',
    'tuning',
    'scale',
    'fiveNotes',
    'varButton',
    'noteInfo',
    'harmony',
    'bend',
    'analyze',
    'editTrack',
    'timbre',
    'more',
    'help',
  ]);
  for (const [id, fn] of Object.entries(buttons))
    $('#' + id).onclick = async () => {
      if (armed && captureBefore.has(id)) {
        finishRecord();
        await queue;
      }
      return fn();
    };
  $('#tracks').onclick = (e) => {
    const row = e.target.closest('.track');
    if (!row) return;
    const id = +row.dataset.id,
      t = p.tracks.find((v) => v.id === id);
    if (e.target.closest('.mute')) setTrack({ mute: !t.mute }, uiText('Звук дорожки'), id);
    else if (e.target.closest('.solo')) setTrack({ solo: !t.solo }, uiText('Соло'), id);
    else selectTrack(id);
  };
  $('#tracks').ondblclick = (e) => {
    if (e.target.closest('.pick')) trackPanel();
  };
  for (const key of ['gain', 'pan']) {
    const slider = $('#' + key);
    slider.oninput = sliders;
    slider.onchange = () => setTrack({ [key]: Number(slider.value) / 100 }, uiText('Микшер'));
  }
  bindTempo();
  $('#grid').onchange = () => {
    rollPreview = null;
    paint();
    roll.focus();
  };
  for (const id of ['#play', '#playPick', '#loop'])
    $(id).oncontextmenu = (e) => {
      e.preventDefault();
      playChoices();
    };
  $('#fold').oncontextmenu = (e) => {
    e.preventDefault();
    pianoPanel();
  };
  document.addEventListener('keydown', keyDown);
  document.addEventListener('keyup', keyUp);
  window.addEventListener('blur', () => releaseKeys(true));
  document.addEventListener('copy', clipboardEvent);
  document.addEventListener('cut', clipboardEvent);
  document.addEventListener('paste', clipboardEvent);
  dialog.addEventListener('close', () => {
    if (!dialog.open) roll.focus();
  });
  dialog.addEventListener('click', (e) => {
    if (e.target === dialog) {
      const r = dialog.getBoundingClientRect();
      if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom)
        dialog.close();
    }
  });
  $('#export').setAttribute('aria-label', $('#export').title);
  bindWorkspace();
  bindRoll();
  bindKeyboard();
  on('#ghosts', ghosts);
  on('#follow', follow);
  bindContinuum();
  setTool('draw');
}
async function boot() {
  localizeShell();
  const info = await rpc('boot');
  $('#language').value = uiEnglish ? 'en' : 'ru';
  $('#language').onchange = changeLanguage;
  ({ bank, root, binary, ppq } = info);
  try {
    favorites = new Set(await rpc('favorites'));
  } catch (e) {
    fail(e);
  }
  bindApp();
  if (window.LADA_VST) vstBoot(info);
  initMonitor(info.monitor);
  applyState(info.state);
  resizeRoll();
  focusNotes(false);
  if (W && H) draw();
  if (info.state.label === 'Восстановлено из истории')
    toast(uiText('Открыта последняя исправная версия из истории. Проверьте проект и сохраните копию.'), true);
  if (window.LADA_AUDIO) fail(uiText('Аудиовыход недоступен. Экспорт WAV работает'));
  setInterval(poll, 40);
  requestAnimationFrame(animation);
  await rpc('ready');
}
window.addEventListener('DOMContentLoaded', () => boot().catch(fail));
