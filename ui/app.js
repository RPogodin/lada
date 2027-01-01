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
  if (dialog.open && $('#waveDesk,#riftDesk') && !$('#waveSaveAs')?.open && (name === 'undo' || name === 'redo') &&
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
    rift: riftPanel,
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
  $('#patchMark').innerHTML = t.rift ? icon('ribbon', 28) : t.wave ? icon('wave', 28) : t.external ? icon('plug', 28) : bars(t.instrument, 32);
  $('#patchMark').style.color = color(t);
  $('#timbre').hidden = !!t.sample || !!t.external || !!t.wave || !!t.rift;
  studioControls(t);
  on('#timbre', customTone(t.tone));
  $('#choose b').textContent =
    t.external?.name || t.patch_name || t.sample?.name || (t.tone.pure ? uiText('Синус') : ins.registers ? ins.name : ins.family);
  $('#choose small').textContent = t.rift ? 'Lada Rift' : t.wave ? 'Lada Wave' : t.external ? (t.external.connected ? lab('Open editor','Окно плагина') : lab('Reconnect','Подключить')) : t.sample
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
    choose: openTrackSound,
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
