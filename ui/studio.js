// Panels share the current score revision, numeric controls and an isolated audition.
const lab = (english, russian) => (uiEnglish ? english : russian);
let studioData;
function studioControls(t) {
  $('#rackOpen span').textContent = lab('Instruments', 'Инструменты');
  $('#choose').title = t.wave || t.rift || t.external
    ? lab('Open instrument editor', 'Открыть редактор инструмента')
    : lab('Sound library', 'Банк звуков');
  $('#rackOpen').title = lab(
    'Lada Rift, Lada Wave, VST3 and Audio Units · ⇧I',
    'Lada Rift, Lada Wave, VST3 и Audio Units · ⇧I',
  );
  $('#fxOpen').title = lab(
    'EQ and dynamics for notes, track or master',
    'Эквалайзер и динамика для нот, дорожки или мастера',
  );
  on('#rackOpen', !!(t.rift || t.wave || t.external));
  $('#rackOpen').classList.toggle('offline', !!t.external && !t.external.connected);
  on('#fxOpen', !!(p.fx || t.fx || t.notes.some((n) => n.modulation?.fx)));
}
async function studioContext(loadWave = true) {
  if (armed) finishRecord();
  await queue;
  if (playing) await transport('pause');
  if (loadWave && !studioData) studioData = await rpc('waveList');
  return { t: current(), notes: selNotes(), rev: revision, data: studioData };
}
// An open VST3 may have changed since the last project save. Read its
// current sound into a draft without replacing the live instrument.
async function synthContext(kind) {
  const ctx = await studioContext(kind === 'wave');
  if (ctx.t.external?.track_pitch) {
    const sound = await rpc('rackSound', {kind, track: ctx.t.id, revision: ctx.rev});
    if (sound) ctx.t = {...ctx.t, patch_name: sound.name, [kind]: sound.patch};
  }
  return ctx;
}
const studioCopy = (item) => JSON.parse(JSON.stringify(item));
const studioStale = () => fail(uiText('Партитура обновлена. Откройте настройки заново'));
function exampleChoices() {
  return opt('riff', lab('Riff', 'Рифф')) + opt('chords', lab('Chords', 'Аккорды')) + opt('burst', lab('Burst', 'Серия'));
}
function studioFooter(ctx, extra = '') {
  if (ctx.device) return deviceFooter(ctx, extra);
  const hasNotes = ctx.t.notes.length,
    any = p.tracks.some((t) => t.notes.length);
  return `<footer class="studioFoot">
    <select id="labMode" aria-label="${lab('Audition', 'Прослушивание')}">
      ${opt('note', lab('One note', 'Одна нота'))}
      ${extra ? exampleChoices() : ''}
      ${hasNotes ? opt('track', ctx.notes.length ? lab('Selection', 'Выделение') : lab('Phrase', 'Партия'), !!ctx.notes.length) : ''}
      ${any ? opt('mix', lab('In the mix', 'В миксе')) : ''}
    </select>
    <button id="labPlay" class="action">${lab('Play', 'Слушать')}</button>
    <button id="labOriginal" class="action" title="${lab('Compare with the saved sound', 'Сравнить с текущим звуком')}">${lab('Original', 'Было')}</button>
    ${check('labAuto', lab('Auto play', 'Автозвук'), true)}
    <div class="spacer"></div>${extra}
    <button id="labApply" class="primary">${uiText('Применить')}</button>
  </footer>`;
}
function studioSession(ctx, getEdits, label, step, beforePlay) {
  if (ctx.device) return deviceSession(ctx, step, beforePlay);
  const { t, notes, rev } = ctx;
  const owner = $('#labApply'),
    mode = $('#labMode'),
    auto = $('#labAuto');
  let session = 0,
    timer,
    pending,
    last;
  const active = () => owner.isConnected && dialog.open;
  const mark = (x) => {
    if (!active()) return;
    for (const k of ['labPlay', 'labOriginal']) {
      const b = $('#' + k);
      b.classList.toggle('on', x === k);
      b.textContent =
        x === k ? uiText('Стоп') : k === 'labPlay' ? lab('Play', 'Слушать') : lab('Original', 'Было');
    }
    last = x;
  };
  function stop() {
    session++;
    clearTimeout(timer);
    clearTimeout(pending);
    ctx.onPhrase?.([]);
    if (last) rpc('off', { token: 9816 }).catch(() => {});
    mark(null);
  }
  async function hear(original = false, toggle = false, one = null) {
    if (!active()) return;
    if (revision !== rev) return studioStale();
    const key = original ? 'labOriginal' : 'labPlay';
    if (toggle && last === key) return stop();
    beforePlay?.();
    clearTimeout(timer);
    clearTimeout(pending);
    const id = ++session,
      mix = mode.value === 'mix',
      loop =
        p.loop_on &&
        (mix || t.notes.some((n) => n.start < p.loop_end && n.start + n.duration > p.loop_start)),
      first = mix
        ? p.tracks.reduce((a, x) => Math.min(a, x.notes[0]?.start ?? Infinity), Infinity)
        : t.notes[0]?.start,
      from = notes.length ? notes[0].start : loop ? p.loop_start : first || 0,
      to = notes.length
        ? notes.reduce((a, n) => Math.max(a, n.start + n.duration), from)
        : loop
          ? p.loop_end
          : from + 4 * p.beats_per_bar * ppq;
    mark(key);
    ctx.onPhrase?.([]);
    $('#dialogError').hidden = true;
    try {
      const result = await rpc('hearSound', {
        track: t.id,
        revision: rev,
        mode: one === null ? mode.value : 'note',
        id: notes[0]?.id,
        step: one ?? step?.() ?? notes[0]?.step ?? t.notes[0]?.step ?? 0,
        from: Number.isFinite(from) ? from : 0,
        to: Number.isFinite(to) ? to : ppq,
        edits: original ? [] : getEdits(),
      });
      if (id === session && active()) {
        if (!original) ctx.onPhrase?.(result.riftNotes ?? [[0, result.seconds * 1000, 106]]);
        timer = setTimeout(() => mark(null), result.seconds * 1000);
      }
    } catch (e) {
      if (id === session && active()) {
        mark(null);
        fail(e);
      }
    }
  }
  $('#labPlay').onclick = () => hear(false, true);
  $('#labOriginal').onclick = () => hear(true, true);
  mode.onchange = () => hear();
  auto.onchange = () => {
    if (!auto.checked) clearTimeout(pending);
  };
  whenPanelCloses(stop);
  owner.onclick = async () => {
    if (revision !== rev) return studioStale();
    const changes = getEdits();
    stop();
    owner.disabled = true;
    try {
      if (changes.length) await edit(label, changes);
      if (active()) close();
    } finally {
      owner.disabled = false;
    }
  };
  return {
    stop,
    hear,
    audition: (delay = 85) => {
      clearTimeout(pending);
      if (auto.checked) pending = setTimeout(() => hear(), delay);
    },
  };
}

// Logarithmic sliders for durations and frequencies. The number field always
// accepts real units. Both controls use the same bounds and double-click reset.
function studioSliders(parent, defs, values, defaults, update) {
  const root = typeof parent === 'string' ? $(parent) : parent;
  const refresh = {};
  root.innerHTML = defs
    .map(
      ([k, label, min = 0, max = 100, step = 0.1, unit = '%', log = false]) => `<div class="labFader">
    <label for="lab_${k}">${label}</label>
    <input id="lab_${k}" type="range" min="${log ? 0 : min}" max="${log ? 1000 : max}" step="${log ? 1 : step}">
    <div><input id="val_${k}" type="number" step="${step}" min="${min}" max="${max}" aria-label="${label} ${unit}"><span>${unit}</span></div>
    </div>`,
    )
    .join('');
  for (const [k, label, min = 0, max = 100, step = 0.1, unit = '%', log = false] of defs) {
    const x = root.querySelector('#lab_' + k),
      n = root.querySelector('#val_' + k);
    const offset = min <= 0 ? 1 : 0,
      factor = Math.log((max + offset) / (min + offset));
    const digits = (String(step).split('.')[1] || '').length;
    const round = (v) => Number((Math.round(v / step) * step).toFixed(digits));
    refresh[k] = () => {
      const v = values[k];
      n.value = round(v);
      x.value = log ? (1000 * Math.log((v + offset) / (min + offset))) / factor : v;
      x.style.setProperty('--pct', ((+x.value - x.min) / (x.max - x.min)) * 100 + '%');
      x.setAttribute('aria-valuetext', n.value + ' ' + unit);
    };
    function change(v, done = false) {
      values[k] = clamp(round(v), min, max);
      refresh[k]();
      update(k, done);
    }
    x.refreshValue = refresh[k];
    x.oninput = () => change(log ? (min + offset) * Math.exp((factor * +x.value) / 1000) - offset : +x.value);
    x.onchange = () => update(k, true);
    x.ondblclick = () => {
      values[k] = defaults[k];
      refresh[k]();
      update(k, true);
    };
    x.title = lab('Double-click to reset', 'Двойной щелчок для сброса');
    n.onchange = () => (Number.isFinite(n.valueAsNumber) ? change(n.valueAsNumber, true) : refresh[k]());
    n.onkeydown = (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        n.blur();
      }
    };
    refresh[k]();
  }
  return (k) => (k ? refresh[k]?.() : Object.values(refresh).forEach((f) => f()));
}
function studioCanvas(el) {
  const w = el.clientWidth,
    h = el.clientHeight,
    ratio = Math.min(3, window.devicePixelRatio || 1);
  if (!w || !h) return;
  el.width = w * ratio;
  el.height = h * ratio;
  const c = el.getContext('2d');
  c.scale(ratio, ratio);
  return { c, w, h };
}
function studioPath(c, points, color, width = 1.6) {
  c.beginPath();
  points.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
  c.strokeStyle = color;
  c.lineWidth = width;
  c.lineJoin = 'round';
  c.stroke();
}
function studioLattice(c, w, h) {
  c.fillStyle = '#14171c';
  c.fillRect(0, 0, w, h);
  for (let i = 1; i < 8; i++)
    studioPath(
      c,
      [
        [(w * i) / 8, 0],
        [(w * i) / 8, h],
      ],
      '#292f38',
      1,
    );
  for (let i = 1; i < 4; i++)
    studioPath(
      c,
      [
        [0, (h * i) / 4],
        [w, (h * i) / 4],
      ],
      i === 2 ? '#444d57' : '#292f38',
      1,
    );
}
