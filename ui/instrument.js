'use strict';
// A separate instance per instrument. This API never opens a score or transport.
const unitPending = new Map();
let unitRequestId = 0;
function unitRequest(method, args = {}) {
  const id = ++unitRequestId;
  return new Promise((resolve, reject) => {
    unitPending.set(id, { resolve, reject });
    window.webkit.messageHandlers.synth.postMessage({ id, method, args });
  });
}
window.lsReply = (id, response) => {
  const pending = unitPending.get(id);
  if (!pending) return;
  unitPending.delete(id);
  if (response.error) pending.reject(new Error(response.error));
  else pending.resolve(response.ok);
};

const dialog = $('#dialog'),
  revision = 1,
  tune = {};
const check = (id, label, flag) =>
  `<label class="check"><input type="checkbox" id="${id}" ${flag ? 'checked' : ''}>${label}</label>`;
let p = { edo: 12, reference_hz: 440, scale: [], tonic: 0 },
  unit,
  program,
  kind;
const current = () => unit.t;
const whenPanelCloses = (fn) => window.addEventListener('pagehide', fn, { once: true });
let notice;
function fail(e) {
  const alert = $('#dialogError');
  alert.hidden = false;
  alert.textContent = e?.message || String(e);
  clearTimeout(notice);
  alert.onclick = () => (alert.hidden = true);
  notice = setTimeout(() => (alert.hidden = true), 6500);
}
window.addEventListener('error', (e) => fail(e.message));
window.addEventListener('unhandledrejection', (e) => fail(e.reason));
function modal(title, html) {
  dialog.open = true;
  $('#dialogBody').innerHTML = html;
  // Let the header distribute space between the actual-sized controls.
  // Tuning names, step shifts and MCP offer counts vary while it is open.
  const tools = $('#dialogBody .riftTools, #dialogBody .waveTools');
  if (tools) $('#unitBar').before(tools);
  $('#modalName').textContent = title;
}
const preview = new Map();
async function rpc(method, args = {}) {
  if (method === 'riftFavorites' || method === 'waveFavorites') return unitRequest('favorites', args);
  if (method === 'waveQuiet') {
    preview.clear();
    return unitRequest('quiet');
  }
  if (method === 'waveKey') {
    const key = synthMidiKey(args.step);
    preview.set(args.slot, key);
    return unitRequest('key', {
      key,
      id: args.slot,
      velocity: args.velocity / 127,
      cents: (args.fine || 0) + (args.wheel || 0),
    });
  }
  if (method === 'waveKeyUp') {
    const key = preview.get(args.slot);
    if (key === undefined) return;
    preview.delete(args.slot);
    return unitRequest('key', { key, id: args.slot, velocity: 0 });
  }
  return unitRequest(method, args);
}
function deviceFooter(ctx, extra) {
  return `<footer class="studioFoot">
    <select id="labMode" aria-label="${lab('Audition', 'Прослушивание')}">
      ${opt('note', lab('Note', 'Нота'))}
      <option value="recent" disabled>${lab('My notes', 'Мои ноты')}</option>
      ${exampleChoices()}
    </select>
    <button class="action" id="labPlay" type="button" aria-pressed="false"></button>
    ${check('labAuto', lab('Auto preview', 'Автозвук'), false)}
    ${extra}
    <span id="unitActivity" aria-live="off"></span>
    <div class="spacer"></div>
    <div class="unitOutput">
      <label for="unitLevel">${lab('Master', 'Мастер')}</label>
      <input id="unitLevel" type="range" min="0" max="100" step="0.1">
      <output for="unitLevel" id="unitValue"></output>
      <div id="unitMeter" aria-hidden="true"><div></div><div></div></div>
    </div>
    <button class="icon" id="unitBypass" aria-pressed="false"></button>
  </footer>`;
}
function deviceSession(ctx, step, beforePlay) {
  const button = $('#labPlay'),
    auto = $('#labAuto'),
    mode = $('#labMode');
  let timer, pending, current;
  function paint() {
    const label = current ? lab('Stop', 'Стоп') : lab('Preview', 'Слушать');
    button.setAttribute('aria-pressed', String(!!current));
    button.setAttribute('aria-label', label);
    button.title = label;
    button.classList.toggle('on', !!current);
    button.innerHTML = icon(current ? 'stop' : 'play', 14) + '<span>' + label + '</span>';
  }
  function stop(tellEngine = true) {
    clearTimeout(pending);
    clearTimeout(timer);
    if (!current) return;
    const { pattern, key } = current;
    current = null;
    paint();
    if (tellEngine)
      (pattern
        ? unitRequest('pattern', { key, pattern: null })
        : unitRequest('key', { id: 20, key, velocity: 0 })
      ).catch(fail);
  }
  ctx.onPlaying = (playing) => {
    if (!current?.pattern) return;
    if (playing) current.started = true;
    else if (current.started) stop(false);
  };
  function hear(_original = false, toggle = false, one = null) {
    if (toggle && current) return stop();
    stop();
    beforePlay();
    const key = synthMidiKey(one ?? step());
    const pattern = one === null && mode.value !== 'note' ? mode.value : null;
    const cue = (current = { key, pattern, started: false });
    paint();
    (pattern
      ? unitRequest('pattern', { key, pattern })
      : unitRequest('key', { id: 20, key, velocity: 0.84 })
    ).catch((e) => {
      if (current === cue) stop(false);
      fail(e);
    });
    timer = setTimeout(
      stop,
      pattern === 'recent' ? 8300 : pattern ? 6800 : kind === 'rift' ? clamp(riftMs(program.rift) + 180, 580, 2200) : 800,
    );
  }
  paint();
  mode.onchange = () => hear();
  button.onclick = () => hear(false, true);
  auto.onchange = () => {
    if (!auto.checked) stop();
  };
  window.addEventListener('blur', stop);
  return {
    stop,
    hear,
    audition: (delay = 80) => {
      clearTimeout(pending);
      if (auto.checked) pending = setTimeout(() => hear(), delay);
    },
  };
}

// One WKWebView request at a time during a drag. A commit must always be
// delivered, even when it has exactly the same value as the last movement.
let queued,
  writing,
  epoch = 0,
  gesture = false,
  base,
  refreshState = false;

// This copy tracks what the musician saw. A separate incoming update can
// change any untouched automation lane between a drag and its reply.
function sameProgram(left, right) {
  if (left === right) return true;
  if (!left || !right || typeof left !== 'object' || typeof right !== 'object') return false;
  const keys = Object.keys(left);
  return (
    keys.length === Object.keys(right).length &&
    keys.every((k) => Object.hasOwn(right, k) && sameProgram(left[k], right[k]))
  );
}
function receive(state, automation = false) {
  base = studioCopy(state);
  if (!automation || !sameProgram(program, state)) adopt(state, automation);
}
function pushProgram(done = true) {
  epoch++;
  queued = { state: program, drag: !done };
  gesture = !done;
  if (!writing) writing = drain();
  return writing;
}
async function drain() {
  try {
    while (queued) {
      const update = queued;
      queued = null;
      const state = studioCopy(update.state);
      await unitRequest('update', { ...update, state, base });
      base = state;
      refreshState = true;
    }
    return true;
  } catch (e) {
    fail(e);
    try {
      receive(await unitRequest('state'));
    } catch (err) {
      fail(err);
    }
    gesture = false;
    queued = null;
    refreshState = true;
    unitRequest('end').catch(fail);
    return false;
  } finally {
    writing = null;
  }
}
function endGesture() {
  if (!gesture) return;
  gesture = false;
  if (queued) queued.drag = false;
  else unitRequest('end').catch(fail);
}
window.addEventListener('pointerup', endGesture);
window.addEventListener('pointercancel', endGesture);
window.addEventListener('blur', endGesture);
function tuning() {
  return [program.edo, program.temperament, program.reference_hz, program.bend, program.transpose].join('/');
}
function setGrid() {
  p.edo = program.edo;
  p.transpose = program.transpose ?? 0;
  p.reference_hz = program.reference_hz;
  tune.preset = tune.options.find((t) => t.id === program.temperament);
}
function reflect() {
  $('#unitLevel').value = program.output;
  $('#unitValue').textContent = Math.round(program.output) + '%';
  $('#unitLevel').style.setProperty('--pct', program.output + '%');
  const power = $('#unitBypass');
  const label = program.bypass
    ? lab('Enable instrument', 'Включить инструмент')
    : lab('Bypass instrument', 'Отключить инструмент');
  power.setAttribute('aria-pressed', String(program.bypass));
  power.setAttribute('aria-label', label);
  power.title = label;
  $('#unitActivity').dataset.bypass = lab('Bypassed', 'Отключён');
  document.body.classList.toggle('bypass', program.bypass);
  $('#unitTuning span').textContent = unit.trackInput ? lab('Roll', 'Ролл') : gridName();
  const midi69 = fmt(toHz(p.transpose), 2) + lab(' Hz', ' Гц');
  const source = unit.trackInput
    ? lab('Track pitch from Lada. Preview keyboard', 'Высота с дорожки Lada. Клавиатура для прослушивания') +
      ' · '
    : '';
  $('#unitTuning').title = source + gridName() + ' · MIDI 69 → ' + midi69;
  const badge = $('#unitOffset');
  badge.hidden = !p.transpose;
  badge.textContent = signed(p.transpose);
  const anchor = pitch(p.transpose);
  $('#unitAnchor').textContent =
    'MIDI 69 → ' + anchor.name + (anchor.cents ? ' ' + signed(anchor.cents) + '¢' : '') + ' · ' + midi69;
  const shift = $('#unit_transpose');
  shift.min = -5 * p.edo;
  shift.max = 4 * p.edo;
  shift.value = p.transpose;
  $('#unitLower').disabled = p.transpose <= -5 * p.edo;
  $('#unitHigher').disabled = p.transpose >= 4 * p.edo;
  $('#unitScale').value = program.temperament ?? (tune.equal.includes(program.edo) ? program.edo : 'edo');
  $('#unit_edo').disabled = !!tune.preset;
  const description = $('#unitDescription');
  description.hidden = !tune.preset;
  description.textContent = tune.preset?.about ?? '';
  for (const key of ['edo', 'reference_hz', 'bend']) {
    const el = $('#unit_' + key);
    if (document.activeElement !== el) el.value = program[key];
  }
}
function adopt(state, automation) {
  const old = tuning();
  // Keep the same physical key while moving to a different register.
  const key =
    state.edo === p.edo && state.transpose !== p.transpose ? synthMidiKey(unit.keyboard.previewStep()) : null;
  // Master level, bypass and keyboard configuration do not replace the
  // sound. Keep the current undo history, comparison and browser position.
  const sound = state.name !== program.name || !sameProgram(state[kind], program[kind]);
  program = state;
  const retune = old !== tuning();
  setGrid();
  reflect();
  if (retune) {
    unit.keyboard.resetKeys(key === null ? null : key - 69 + p.transpose);
    $('#waveKeys').setAttribute('aria-label', gridName());
  }
  if (sound) unit.sync(program[kind], program.name, automation);
  else if (retune) unit.retuned?.();
}
function unitBar() {
  const hint = unit.trackInput
    ? lab(
        'Lada tunes incoming notes. These settings control the preview keyboard and scale-based intervals.',
        'Высоту нот задаёт Lada. Здесь настраиваются клавиши для прослушивания и интервалы по ступеням.',
      )
    : lab(
        'If a sequencer sends pre-tuned MIDI, start at 12 EDO, A4 440 Hz, zero shift and match its bend range.',
        'Если секвенсор уже передаёт строй, выберите 12 EDO, Ля 440 Гц, сдвиг 0 и тот же диапазон изгиба.',
      );
  const fields = [
    ['edo', lab('Keys per octave', 'Клавиш на октаву'), 2, 600, 1],
    ['reference_hz', lab('A4 · Hz', 'Ля 4 · Гц'), 300, 600, 0.01],
    ['bend', lab('Bend · semitones', 'Изгиб · полутонов'), 1, 48, 1],
  ];
  $('#unitBar').innerHTML = `
    <button id="unitMCP" aria-expanded="false" aria-controls="linkMenu"><span></span>MCP</button>
    <div id="linkMenu" hidden></div>
    <button id="unitTuning" aria-expanded="false" aria-controls="unitTune">${icon('keys', 16)}<span></span><b id="unitOffset" hidden></b>${icon('down', 12)}</button>
    <div id="unitTune" hidden><strong><label for="unitScale">${unit.trackInput ? lab('Preview keyboard', 'Клавиши для прослушивания') : lab('MIDI tuning', 'Строй MIDI')}</label></strong>
      <select id="unitScale">
        ${opt('edo', lab('Custom EDO', 'Своё число делений'))}
        <optgroup label="${lab('Unequal steps', 'Неравные ступени')}">${tune.options.map((t) => opt(t.id, t.name)).join('')}</optgroup>
        <optgroup label="${lab('Equal steps', 'Равные ступени')}">${tune.equal.map((n) => opt(n, n + ' EDO')).join('')}</optgroup>
      </select>
      <p id="unitDescription" hidden></p>
      ${fields.map(([id, text, min, max, step]) => `<label>${text}<input id="unit_${id}" type="number" min="${min}" max="${max}" step="${step}"></label>`).join('')}
      <div id="unitRegister">
        <label for="unit_transpose">${lab('Shift in steps', 'Сдвиг в шагах')}</label>
        <div>
          <button type="button" class="action" id="unitLower" title="${lab('Down one octave', 'На октаву ниже')}">${lab('−oct', '−окт')}</button>
          <input id="unit_transpose" type="number" step="1">
          <button type="button" class="action" id="unitHigher" title="${lab('Up one octave', 'На октаву выше')}">${lab('+oct', '+окт')}</button>
        </div>
      </div>
      <output id="unitAnchor" for="unit_transpose"></output>
      <p>${hint}</p>
      <button id="unitStandard" class="action">${unit.trackInput ? '12 EDO · 440 Hz' : lab('12 EDO · A4 440 Hz · ±2', '12 EDO · Ля 440 Гц · ±2')}</button>
    </div>
    ${waveButton('unitOpen', 'open', lab('Open .ladasynth…', 'Открыть .ladasynth…'))}
    ${waveButton('unitSave', 'save', lab('Save .ladasynth…', 'Сохранить .ladasynth…'))}
    <select id="unitLang" aria-label="${lab('Language', 'Язык')}">${opt('en', 'EN', uiEnglish)}${opt('ru', 'RU', !uiEnglish)}</select>`;
  $('#unit_bend').closest('label').hidden = unit.trackInput;
  const menu = $('#unitTune'),
    tuningButton = $('#unitTuning');
  function show(visible) {
    menu.hidden = !visible;
    tuningButton.setAttribute('aria-expanded', String(visible));
  }
  tuningButton.onclick = () => show(menu.hidden);
  document.addEventListener('pointerdown', (e) => {
    if (!menu.hidden && !menu.contains(e.target) && !tuningButton.contains(e.target)) show(false);
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && !menu.hidden) {
      e.preventDefault();
      show(false);
      tuningButton.focus();
    }
  });
  const setTuning = (edo, temperament, changes = {}) => {
    const transpose = Math.round((p.transpose * edo) / p.edo);
    const next = { ...program, edo, transpose, ...changes };
    if (temperament) next.temperament = temperament;
    else delete next.temperament;
    adopt(next, false);
    pushProgram();
  };
  $('#unitScale').onchange = (e) => {
    const key = e.target.value;
    const preset = tune.options.find((t) => t.id === key);
    if (key === 'edo') {
      if (program.temperament) setTuning(program.edo);
      $('#unit_edo').focus();
      $('#unit_edo').select();
    } else setTuning(preset?.rows ?? Number(key), preset?.id);
  };
  $('#unitStandard').onclick = () => {
    setTuning(12, null, { reference_hz: 440, bend: unit.trackInput ? program.bend : 2, transpose: 0 });
    show(false);
  };
  const octave = (d) =>
    setTuning(p.edo, program.temperament, {
      transpose: clamp(p.transpose + d * p.edo, -5 * p.edo, 4 * p.edo),
    });
  $('#unitLower').onclick = () => octave(-1);
  $('#unitHigher').onclick = () => octave(1);
  for (const [k] of [...fields, ['transpose']]) {
    const input = $('#unit_' + k);
    input.onkeydown = (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        input.blur();
      }
    };
    input.onchange = () => {
      if (!input.value || !input.checkValidity()) {
        input.value = program[k];
        return;
      }
      if (program[k] === input.valueAsNumber) return;
      if (k === 'edo') setTuning(input.valueAsNumber, null);
      else setTuning(p.edo, program.temperament, { [k]: input.valueAsNumber });
    };
  }
  for (const method of ['open', 'save']) {
    const b = $(method === 'open' ? '#unitOpen' : '#unitSave');
    b.onclick = async () => {
      if (b.disabled) return;
      b.disabled = true;
      try {
        await writing;
        const result = await unitRequest(method);
        if (method === 'open' && result) receive(result);
      } finally {
        b.disabled = false;
      }
    };
  }
  $('#unitLang').onchange = async (e) => {
    await writing;
    await unitRequest('language', { code: e.target.value });
  };
}
async function bootInstrument() {
  const data = await unitRequest('boot');
  kind = data.kind;
  program = data.state;
  base = studioCopy(program);
  tune.options = data.tunings;
  tune.equal = [5, 7, 9, 12, ...data.equal].sort((a, b) => a - b);
  setGrid();
  unit = {
    device: true,
    trackInput: !!data.from_track,
    t: { id: 1, name: 'VST3', notes: [], patch_name: program.name, [kind]: studioCopy(program[kind]) },
    notes: [],
    rev: revision,
    scenes: data.scenes,
    data: { presets: data.scenes, init: data.init, shapes: data.shapes, intervals: data.intervals },
    changed: (patch, name, done) => {
      program = {
        ...program,
        name: name.trim() || 'Lada ' + (kind === 'wave' ? 'Wave' : 'Rift'),
        [kind]: patch,
      };
      pushProgram(done);
    },
  };
  unitBar();
  const link = instrumentLink();
  if (kind === 'wave') await waveEditor(unit);
  else await riftEditor(unit);
  const level = $('#unitLevel');
  level.oninput = () => {
    program = { ...program, output: +level.value };
    reflect();
    pushProgram(false);
  };
  level.onchange = () => pushProgram();
  level.ondblclick = () => {
    program = { ...program, output: 75 };
    reflect();
    pushProgram();
  };
  const power = $('#unitBypass');
  power.innerHTML =
    '<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 2v10 M6.5 5.2a9 9 0 1 0 11 0"/></svg>';
  power.onclick = () => {
    program = { ...program, bypass: !program.bypass };
    reflect();
    pushProgram();
  };
  reflect();
  const levels = [0, 0],
    meters = $$('#unitMeter div');
  let hits,
    closed = false;
  window.addEventListener('pagehide', () => {
    closed = true;
  });
  async function poll() {
    if (closed) return;
    let delay = 50;
    try {
      const at = epoch;
      const refresh = refreshState && !writing && !gesture;
      const status = await unitRequest('activity', { refresh });
      if (status.state) {
        if (writing || gesture || at !== epoch) refreshState = true;
        else {
          receive(status.state, !!status.automation);
          refreshState = false;
        }
      }
      link(status);
      unit.onPlaying?.(status.playing);
      if (unit.onCursors && status.cursors)
        unit.onCursors(status.trying ? [] : status.cursors, status.trying ? 0 : status.charge);
      else if (hits !== undefined && hits !== status.hits) unit.onStrike?.();
      hits = status.hits;
      unit.phrase?.(status.phrase || 0);
      const recent = $('#labMode option[value="recent"]');
      if (recent && recent.disabled === !!status.canRecall) recent.disabled = !status.canRecall;
      const n = status.voices;
      const label = n ? lab('Voices ', 'Голосов ') + n : '';
      if ($('#unitActivity').textContent !== label) $('#unitActivity').textContent = label;
      if (n) delay = 32;
      for (const key of document.querySelectorAll('#waveKeys button')) {
        const k = synthMidiKey(+key.dataset.tone);
        key.classList.toggle('incoming', Boolean(status.keys[k >> 5] & (1 << (k % 32))));
      }
      for (const [i, m] of meters.entries()) {
        levels[i] = Math.max(status.peaks[i], levels[i] * 0.86);
        const value = clamp(1 + Math.log10(Math.max(0.001, levels[i])) / 2.5, 0, 1);
        m.style.transform = 'scaleX(' + value + ')';
      }
    } catch (e) {
      fail(e);
      delay = 800;
    }
    if (!closed) setTimeout(poll, document.hidden ? 250 : delay);
  }
  document.body.dataset.ready = kind;
  poll();
}
bootInstrument().catch(fail);
