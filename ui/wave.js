// Lada Wave. A single draft is committed when Apply is pressed.
async function wavePanel() {
  const ctx = await studioContext(),
    { data, t } = ctx,
    { presets, shapes, init } = data;
  const groups = {
    keys: lab('Keys', 'Клавиши'),
    bass: lab('Bass', 'Бас'),
    lead: lab('Leads', 'Лиды'),
    pad: lab('Pads', 'Пэды'),
    pluck: lab('Plucks', 'Щипковые'),
    bell: lab('Bells', 'Колокольчики'),
    motion: lab('Motion', 'Ритмика'),
    air: lab('Air', 'Атмосферы'),
  };
  const titles = [
    lab('Voice', 'Голос'),
    lab('Envelope & filter', 'Огибающая и фильтр'),
    'LFO',
    lab('Harmonics / WAV', 'Гармоники / WAV'),
    lab('Pitch & space', 'Строй и объём'),
  ];
  const stars = new Set(await rpc('waveFavorites'));
  if (revision !== ctx.rev || current().id !== t.id) return studioStale();
  const button = (id, glyph, hint) =>
    `<button type="button" class="icon" id="${id}" aria-label="${hint}" title="${hint}">${icon(glyph, 16)}</button>`;
  const drawNames = [
    'Синус',
    'Треугольник',
    'Пила',
    'Меандр',
    'Импульс',
    'Язычок',
    'Струна',
    'Стекло',
    'Орган',
    'Медь',
    'Гласная',
    'Перезвон',
    'Полость',
    'Складка',
    'Острие',
    'Своя',
  ];
  const scales = [lab('Free', 'Свободно'), '1/16', '1/8', '1/4', '1/2', '1', '2', '4'];
  const shapesMenu = (k) => `<div class="waveHead">
    <strong>${k.toUpperCase()}</strong>
    <select id="wave_${k}" aria-label="${lab('Wave', 'Волна')} ${k.toUpperCase()}">${shapes.map((name, i) => opt(i, lab(name, drawNames[i]))).join('')}<option value="16">WAV…</option></select>
    ${icon('right', 16)}
    <select id="wave_to_${k}" aria-label="${lab('Morph target', 'Цель морфинга')} ${k.toUpperCase()}">
      ${opt(16, lab('Next', 'Следующая'))}${shapes.map((name, i) => opt(i, lab(name, drawNames[i]))).join('')}
    </select>
    </div><canvas id="shape_${k}" aria-hidden="true"></canvas><div id="waveMorph_${k}"></div>`;
  modal(
    'Lada Wave  ·  ' + t.name,
    `<div id="waveDesk" class="studio" tabindex="-1">
    <div class="waveTools">
      ${button('waveUndo', 'undo', lab('Undo sound edit · ⌘Z', 'Отменить правку · ⌘Z'))}
      ${button('waveRedo', 'redo', lab('Redo sound edit · ⇧⌘Z', 'Вернуть правку · ⇧⌘Z'))}
      <button id="waveInit" title="${lab('Start from a sine wave', 'Начать с синуса')}">${lab('Init', 'Сброс')}</button>
    </div>
    <div class="waveBody"><section class="waveBank" aria-label="${lab('Factory presets', 'Заводские пресеты')}">
      <div class="waveLookup">${icon('search', 16)}
        <input id="waveFind" type="search" autocomplete="off" spellcheck="false" aria-label="${lab('Search presets', 'Поиск пресетов')}" placeholder="${lab('Search sounds', 'Поиск звука')}">
      </div>
      <div class="waveFilters">
        <select id="waveGroup" aria-label="${lab('Category', 'Категория')}">${opt('', lab('All sounds', 'Все звуки'))}${Object.entries(
          groups,
        )
          .map(([v, n]) => opt(v, n))
          .join('')}</select>
        ${button('waveStars', 'star', lab('Favorites only', 'Только избранное'))}
      </div>
      <div class="waveBankCaption"><span>${lab('Presets', 'Пресеты')}</span><output id="waveCount"></output></div>
      <div id="waveResults"></div>
    </section>
    <section class="waveMain">
      <div class="waveTitle">
        ${button('wavePrev', 'left', lab('Previous preset · ↑', 'Предыдущий пресет · ↑'))}
        ${button('waveNext', 'right', lab('Next preset · ↓', 'Следующий пресет · ↓'))}
        <div class="waveRename">
          <input id="waveName" maxlength="96" autocomplete="off" spellcheck="false" aria-label="${lab('Sound name', 'Имя звука')}" title="${lab('Rename this sound', 'Переименовать звук')}">
          ${icon('pencil', 16)}
        </div>
        <div id="waveOut"></div>
      </div>
      <div class="wavePair"><div>${shapesMenu('a')}</div><div>${shapesMenu('b')}</div></div>
      <div class="studioTabs" id="waveTabs" role="group" aria-label="${lab('Sound controls', 'Настройки звука')}">${titles.map((title, i) => `<button data-tab="${i}" aria-controls="wavePage">${title}</button>`).join('')}</div>
      <div id="wavePage"></div>
      <div class="waveManual">
        ${button('waveLower', 'minus', lab('Down one octave', 'На октаву вниз'))}
        <div id="waveKeys" role="group" aria-label="${esc(gridName())}"></div>
        ${button('waveHigher', 'plus', lab('Up one octave', 'На октаву вверх'))}
        <div class="waveReadout"><span id="waveNote"></span><output id="wavePitch"></output></div>
      </div>
    </section></div>
    ${studioFooter(ctx)}
  </div>`,
    1112,
  );
  $('#modalName').innerHTML =
    `${icon('wave', 20)}Lada Wave<span>${esc(t.name)}</span><small>${esc(gridName())}</small>`;
  const root = $('#waveDesk'),
    name = $('#waveName'),
    list = $('#waveResults'),
    find = $('#waveFind'),
    group = $('#waveGroup');
  root.focus({ preventScroll: true });
  let voice,
    tab = 0,
    patch,
    visible = [],
    serial = 0,
    graph = [],
    grab = null;
  let manual = null;
  const ses = studioSession(
    ctx,
    () => [{ op: 'wave', track: t.id, name: name.value.trim() || 'Lada Wave', patch }],
    'Lada Wave',
    () =>
      manual ??
      (voice?.group === 'bass' && !ctx.notes.length
        ? -2 * p.edo
        : (ctx.notes[0]?.step ?? t.notes[0]?.step ?? 0)),
  );
  const save = waveHistory(
    () => ({ id: voice.id, name: name.value, patch }),
    (snapshot) => loadVoice(snapshot, true, true),
  );
  const piano = $('#waveKeys');
  function keys() {
    const center =
      manual ?? ctx.notes[0]?.step ?? (voice?.group === 'bass' ? -2 * p.edo : (t.notes[0]?.step ?? 0));
    const count = Math.min(25, p.edo + 1),
      first = clamp(center - Math.floor(count / 2), -5 * p.edo, 4 * p.edo - count + 1);
    piano.innerHTML = Array.from({ length: count }, (_, i) => {
      const k = first + i,
        root = mod(k - p.tonic, p.edo) === 0;
      const title = lab('Step ', 'Шаг ') + signed(k) + ' · ' + fmt(toHz(k), 2) + lab(' Hz', ' Гц');
      return `<button data-tone="${k}" title="${title}" class="${root ? 'root' : p.scale.length && inScale(k) ? 'inKey' : ''}" aria-label="${title}"><span>${p.edo === 12 && !tune.preset ? pitch(k).name : mod(k, p.edo)}</span></button>`;
    }).join('');
    display(center);
  }
  function display(k) {
    const { name, cents } = pitch(k);
    $('#waveNote').textContent = name + (cents ? ' ' + signed(cents) + '¢' : '');
    $('#wavePitch').textContent = fmt(toHz(k), 1) + lab(' Hz', ' Гц');
    for (const key of piano.children) {
      const on = +key.dataset.tone === k;
      key.classList.toggle('on', on);
      key.tabIndex = on ? 0 : -1;
      key.setAttribute('aria-pressed', String(on));
    }
  }
  function strike(k) {
    manual = clamp(k, -5 * p.edo, 4 * p.edo);
    if (!piano.querySelector('[data-tone="' + manual + '"]')) keys();
    display(manual);
    ses.hear(false, false, manual);
  }
  piano.onclick = (e) => {
    const key = e.target.closest('button');
    if (key) strike(+key.dataset.tone);
  };
  const transpose = (delta) => strike(+piano.querySelector('.on').dataset.tone + delta);
  piano.onkeydown = (e) => {
    if (!['ArrowLeft', 'ArrowRight'].includes(e.key)) return;
    e.preventDefault();
    transpose(e.key === 'ArrowLeft' ? -1 : 1);
    piano.querySelector('.on').focus({ preventScroll: true });
  };
  $('#waveLower').onclick = () => transpose(-p.edo);
  $('#waveHigher').onclick = () => transpose(p.edo);
  const colors = ['#86edc1', '#96bfff'];
  function graphs() {
    if (!root.isConnected) return;
    for (const [i, k] of ['a', 'b'].entries()) {
      waveStack($('#shape_' + k), graph[i], patch['morph_' + k] / 100, colors[i]);
    }
    if (tab === 1) envelope();
    if (tab === 2) drawLfo();
    if (tab === 3) drawSpectrum();
  }
  let pending = false;
  // A DAW can keep its WebView off screen during attachment or state
  // restoration. Animation callbacks may be paused at that point. Fetch
  // immediately, with one request in flight and only the newest edit queued.
  async function refreshPlots() {
    serial++;
    if (pending) return;
    pending = true;
    try {
      while (root.isConnected && dialog.open) {
        const id = serial;
        try {
          const result = await rpc('waveFrames', { patch });
          if (id !== serial) continue;
          graph = result;
          graphs();
        } catch (e) {
          if (id !== serial) continue;
          if (root.isConnected && dialog.open) fail(e);
        }
        break;
      }
    } finally {
      pending = false;
    }
  }
  function mark() {
    const modified = name.value !== voice.name || JSON.stringify(voice.patch) !== JSON.stringify(patch);
    name.classList.toggle('modified', modified);
  }
  name.onchange = () => {
    mark();
    save();
  };
  name.onkeydown = (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      name.blur();
    }
  };
  function change(key, done = true) {
    if (['a', 'b', 'to_a', 'to_b', 'draw'].includes(key)) refreshPlots();
    if (key === 'morph_a' || key === 'morph_b') graphs();
    if (tab === 1) envelope();
    if (done) {
      mark();
      save();
      ses.audition();
    }
  }
  function shape(k, v) {
    if ((k === 'a' || k === 'b') && v === 16 && !patch['table_' + k]) {
      $('#wave_' + k).value = patch[k];
      page(3);
      $('#loadWave_' + k).focus();
      return;
    }
    patch[k] = v;
    $('#wave_' + k).value = v;
    targets();
    if (v === 15) page(3);
    change(k);
  }
  function targets() {
    for (const k of ['a', 'b']) {
      const el = $('#wave_to_' + k),
        next = patch[k] >= 14 ? 0 : patch[k] + 1;
      const data = patch['table_' + k],
        src = $('#wave_' + k);
      src.options[16].textContent = data ? 'WAV' : 'WAV…';
      el.options[0].textContent =
        patch[k] === 16
          ? lab('Table', 'Таблица')
          : lab('Auto · ' + shapes[next], 'Авто · ' + drawNames[next]);
      el.value = patch['to_' + k];
    }
  }
  for (const k of ['a', 'b', 'to_a', 'to_b'])
    $('#wave_' + k).onchange = (e) => shape(k, +e.currentTarget.value);
  function envelope() {
    $('#waveEnv')?.paintEnvelope?.();
  }
  function drawSpectrum() {
    const el = $('#waveDraw'),
      ctx = el && studioCanvas(el);
    if (!ctx) return;
    const { c, w, h } = ctx;
    studioLattice(c, w, h);
    c.textAlign = 'center';
    c.font = '11px Menlo, monospace';
    for (let i = 0; i < 16; i++) {
      const left = (w * i) / 16,
        height = Math.max(2, (patch.draw[i] * (h - 27)) / 100);
      c.fillStyle = i === 0 ? colors[0] : colors[1];
      c.fillRect(left + 4, h - 20 - height, w / 16 - 8, height);
      c.fillStyle = '#b8c2ce';
      c.fillText(String(i + 1), left + w / 32, h - 5);
    }
  }
  function spectrum() {
    $('#wavePage').innerHTML = `<div class="spectrum">
      <div class="row"><span>${lab('Draw the first 16 harmonics', 'Нарисуйте первые 16 гармоник')}</span><div class="spacer"></div>
      <button class="action" id="waveFundamental">${lab('Fundamental', 'Основной тон')}</button>
      <button class="action" id="waveRestore">${lab('Reset', 'Сброс')}</button></div>
      <canvas id="waveDraw" aria-label="${lab('Partial levels', 'Уровни гармоник')}"></canvas>
      <div class="row waveImport">
      <label for="waveSize">${lab('Samples per cycle', 'Отсчётов за период')}</label>
      <select id="waveSize">${opt(0, lab('Single cycle', 'Один период'))}${[64, 128, 256, 512, 1024, 2048, 4096, 8192].map((n) => opt(n, n, n === 2048)).join('')}</select>
      <div class="spacer"></div>
      ${['a', 'b'].map((k) => `<button class="action" id="loadWave_${k}">WAV → ${k.toUpperCase()}</button>`).join('')}
      </div>
      <small id="waveTip">${lab('Choose Single cycle for one waveform. For a table, set its cycle size and sweep it with Morph.', 'Для одной волны выберите «Один период». Для таблицы задайте длину периода и меняйте звук морфингом.')}</small></div>`;
    const el = $('#waveDraw');
    for (const k of ['a', 'b']) {
      const load = $('#loadWave_' + k);
      load.onclick = async () => {
        const draft = patch;
        $('#dialogError').hidden = true;
        load.disabled = true;
        try {
          const table = await rpc('waveFile', { format: 'wav', cycle: +$('#waveSize').value });
          if (!table || !load.isConnected || draft !== patch || !dialog.open) return;
          patch['table_' + k] = table.data;
          patch['to_' + k] = 16;
          patch['morph_' + k] = table.frames > 1 ? 50 : 0;
          shape(k, 16);
          $('#waveTip').textContent =
            k.toUpperCase() +
            ' · ' +
            lab('Frames in patch', 'Кадров в патче') +
            ' · ' +
            table.frames +
            '   ' +
            (table.frames > 1
              ? lab(
                  'Use Morph and LFO scan to move through the table.',
                  'Меняйте положение в таблице с помощью морфинга и LFO.',
                )
              : lab('Pick a second shape to morph into.', 'Выберите вторую форму для морфинга.'));
        } catch (e) {
          if (load.isConnected) fail(e);
        } finally {
          load.disabled = false;
        }
      };
    }
    function assign() {
      if (!['a', 'b', 'to_a', 'to_b'].some((k) => patch[k] === 15)) {
        patch.a = 15;
        $('#wave_a').value = 15;
        targets();
      }
    }
    function write(e) {
      const r = el.getBoundingClientRect(),
        i = clamp(Math.floor((16 * (e.clientX - r.left)) / r.width), 0, 15),
        v = clamp(Math.round((100 * (r.bottom - 20 - e.clientY)) / (r.height - 27)), 0, 100);
      const start = grab || { i, v };
      for (let j = Math.min(i, start.i); j <= Math.max(i, start.i); j++)
        patch.draw[j] =
          start.i === i ? v : Math.round(start.v + ((v - start.v) * (j - start.i)) / (i - start.i));
      grab = { i, v };
      assign();
      drawSpectrum();
      change('draw', false);
    }
    el.onpointerdown = (e) => {
      el.setPointerCapture(e.pointerId);
      grab = null;
      write(e);
    };
    el.onpointermove = (e) => {
      if (grab) write(e);
    };
    el.onpointercancel = el.onpointerup = () => {
      grab = null;
      change('draw');
    };
    $('#waveFundamental').onclick = () => {
      assign();
      patch.draw = Array(16).fill(0);
      patch.draw[0] = 100;
      change('draw');
    };
    $('#waveRestore').onclick = () => {
      assign();
      patch.draw = init.draw.slice();
      change('draw');
    };
    drawSpectrum();
  }
  function lfoAt(x) {
    x = x - Math.floor(x);
    const edge = (t) => Math.min(1, t * 32);
    if (patch.lfo === 1) return 1 - 4 * Math.abs(x - 0.5);
    if (patch.lfo === 2) return x < 0.96875 ? (x * 64) / 31 - 1 : (1 - x) * 64 - 1;
    if (patch.lfo === 3) return x < 0.5 ? 2 * edge(x) - 1 : 1 - 2 * edge(x - 0.5);
    if (patch.lfo === 4) {
      const shape = [1, -0.75, 0, -1, 0.8, -0.5, 0.4, -1];
      const j = Math.floor(x * 8),
        prev = shape[(j + 7) % 8];
      return prev + (shape[j] - prev) * edge(x - j / 8);
    }
    if (patch.lfo === 5) {
      const t = x * 16,
        i = Math.floor(t),
        a = patch.cycle[i];
      return (a + (patch.cycle[(i + 1) % 16] - a) * (t - i)) * 0.01;
    }
    return Math.sin(2 * Math.PI * x);
  }
  function drawLfo() {
    const el = $('#waveCycle'),
      canvas = el && studioCanvas(el);
    if (!canvas) return;
    const { w, h, c } = canvas;
    studioLattice(c, w, h);
    const y = (x) => h / 2 - (h / 2 - 7) * lfoAt(x);
    const points = Array.from({ length: 257 }, (_, i) => [(w * i) / 256, y(i / 256)]);
    studioPath(c, points, colors[0], 1.9);
    c.lineTo(w, h / 2);
    c.lineTo(0, h / 2);
    c.closePath();
    c.fillStyle = '#86edc117';
    c.fill();
    c.fillStyle = colors[0];
    for (let i = 0; i < 16; i++) {
      c.beginPath();
      c.arc((w * i) / 16, y(i / 16), patch.lfo === 5 ? 3 : 1.75, 0, Math.PI * 2);
      c.fill();
    }
  }
  function bindLfo() {
    const el = $('#waveCycle');
    let prev = null,
      initial;
    const mark = (e) => {
      const r = el.getBoundingClientRect();
      const i = clamp(Math.round((16 * (e.clientX - r.left)) / r.width), 0, 15);
      const v = clamp(
        Math.round((200 * (r.height * 0.5 - (e.clientY - r.top))) / (r.height - 14)),
        -100,
        100,
      );
      if (!prev) {
        initial = { lfo: patch.lfo, cycle: patch.cycle.slice() };
        if (patch.lfo !== 5)
          patch.cycle = Array.from({ length: 16 }, (_, i) => Math.round(100 * lfoAt(i / 16)));
        patch.lfo = 5;
        $('#wave_lfo').value = 5;
        prev = { i, v };
      }
      for (let j = Math.min(i, prev.i); j <= Math.max(i, prev.i); j++) {
        patch.cycle[j] = prev.i === i ? v : Math.round(prev.v + ((v - prev.v) * (j - prev.i)) / (i - prev.i));
      }
      prev = { i, v };
      drawLfo();
      change('cycle', false);
    };
    el.onpointerdown = (e) => {
      if (e.button === 0) {
        el.setPointerCapture(e.pointerId);
        mark(e);
      }
    };
    el.onpointermove = (e) => {
      if (prev && el.hasPointerCapture(e.pointerId)) mark(e);
    };
    el.onpointerup = () => {
      if (prev) change('cycle');
      prev = null;
    };
    el.onpointercancel = () => {
      if (prev) {
        Object.assign(patch, initial);
        $('#wave_lfo').value = patch.lfo;
        drawLfo();
      }
      prev = null;
    };
    drawLfo();
  }
  function page(i) {
    tab = i;
    $('#wavePage').dataset.page = i;
    $('#wavePage').scrollTop = 0;
    $$('#waveTabs button').forEach((b) => b.setAttribute('aria-pressed', String(+b.dataset.tab === i)));
    if (i === 3) return spectrum();
    const isEnv = i === 1,
      isLfo = i === 2,
      isSpace = i === 4;
    const patterns = [
      lab('Sine', 'Синус'),
      lab('Triangle', 'Треугольник'),
      lab('Ramp', 'Подъём'),
      lab('Pulse', 'Импульс'),
      lab('Steps', 'Ступени'),
      lab('Draw', 'Своя'),
    ];
    const ms = lab('ms', 'мс'),
      hz = lab('Hz', 'Гц'),
      oct = lab('oct', 'окт');
    const filterNames = [
      lab('Low pass', 'ФНЧ'),
      lab('High pass', 'ФВЧ'),
      lab('Band pass', 'Полосовой'),
      lab('Notch', 'Режектор'),
      lab('Off', 'Выкл.'),
    ];
    const menu = (key, label, options) =>
      `<div class="row"><label for="wave_${key}">${label}</label><select id="wave_${key}">${options.map((v, j) => opt(j, v, j === patch[key])).join('')}</select></div>`;
    $('#wavePage').innerHTML = `<div class="labColumns"><div>
      ${
        isEnv
          ? '<canvas id="waveEnv"></canvas>'
          : isLfo
            ? menu('lfo', lab('Shape', 'Форма'), patterns) +
              `<canvas id="waveCycle" title="${lab('Drag to draw one LFO cycle', 'Нарисуйте один период LFO')}"></canvas>` +
              menu('sync', lab('Sync', 'Синхронизация'), scales)
            : ''
      }
      <div id="waveLeft"></div></div><div>
      ${
        isEnv
          ? menu('filter', lab('Filter', 'Фильтр'), filterNames)
          : isSpace
            ? menu('division', lab('Echo time', 'Время эха'), [
                '1/16',
                '1/8 T',
                '1/8',
                '1/8 ·',
                '1/4',
                '1/4 ·',
              ])
            : isLfo
              ? `<small class="lfoHint">${lab('Drag on the curve to draw a cycle.', 'Проведите по кривой, чтобы задать форму.')}</small>`
              : ''
      }
      <div id="waveRight"></div></div></div>`;
    const cols = [
      [
        [
          ['mix', lab('B blend', 'Доля B')],
          ['tune', lab('B tuning', 'Строй B'), -2400, 2400, 0.01, '¢'],
          ['fm', 'FM  B → A'],
          ['sub', lab('Sub', 'Суббас')],
          ['noise', lab('Noise', 'Шум')],
        ],
        [
          ['unison', lab('Voices', 'Голоса'), 1, 7, 1, ''],
          ['detune', lab('Detune', 'Расстройка'), 0, 50, 0.1, '¢'],
          ['spread', lab('Spread', 'Ширина')],
          ['phase', lab('Phase', 'Фаза')],
          ['drive', lab('Drive', 'Драйв')],
        ],
      ],
      [
        [
          ['attack', lab('Attack', 'Атака'), 0.5, 5000, 0.1, ms, true],
          ['decay', lab('Decay', 'Спад'), 5, 8000, 1, ms, true],
          ['sustain', lab('Sustain', 'Уровень')],
          ['release', lab('Release', 'Отпускание'), 5, 3000, 1, ms, true],
          ['vel', lab('Velocity', 'Сила удара'), 0, 5, 0.01, oct],
        ],
        [
          ['cutoff', lab('Cutoff', 'Частота'), 30, 20000, 1, hz, true],
          ['res', lab('Resonance', 'Резонанс')],
          ['key', lab('Key track', 'По высоте')],
          ['sweep', lab('Envelope', 'Огибающая'), -8, 8, 0.01, oct],
          ['rise', lab('Rise', 'Подъём'), 0, 4000, 1, ms, true],
          ['fall', lab('Fall', 'Спад'), 5, 8000, 1, ms, true],
        ],
      ],
      [
        [['speed', lab('Rate', 'Частота'), 0.01, 30, 0.01, hz, true]],
        [
          ['movement', lab('To filter', 'На фильтр'), -5, 5, 0.01, oct],
          ['scan', lab('To morph', 'На форму')],
          ['vibrato', lab('Vibrato', 'Вибрато'), 0, 80, 0.1, '¢'],
          ['tremolo', lab('Tremolo', 'Тремоло')],
          ['auto_pan', lab('Auto pan', 'Автопанорама')],
        ],
      ],
      null,
      [
        [
          ['punch', lab('Pitch attack', 'Атака тона'), -2400, 2400, 0.1, '¢'],
          ['punch_ms', lab('Glide time', 'Время спада'), 5, 1000, 1, ms, true],
          ['drift', lab('Drift', 'Дрейф'), 0, 15, 0.1, '¢'],
          ['chorus', lab('Chorus', 'Хорус')],
          ['damping', lab('Damping', 'Глушение')],
        ],
        [
          ['delay', lab('Echo', 'Эхо')],
          ['feedback', lab('Feedback', 'Повторы'), 0, 78],
          ['room', lab('Reverb', 'Реверберация')],
          ['tail', lab('Room tail', 'Хвост')],
        ],
      ],
    ];
    const render = i === 0 ? waveKnobs : studioSliders;
    const updateLeft = render('#waveLeft', cols[i][0], patch, init, change);
    render('#waveRight', cols[i][1], patch, init, change);
    for (const k of isLfo ? ['sync', 'lfo'] : isEnv ? ['filter'] : isSpace ? ['division'] : []) {
      $('#wave_' + k).onchange = (e) => {
        patch[k] = +e.target.value;
        change(k);
        page(i);
      };
    }
    if (isLfo) {
      $('#lab_speed').disabled = $('#val_speed').disabled = patch.sync > 0;
      bindLfo();
    }
    if (isEnv) waveEnvelope($('#waveEnv'), patch, updateLeft, change);
  }
  function loadVoice(v, play = true, restoring = false) {
    voice = presets.find((sound) => sound.id === v.id) ?? { name: v.name, patch: v.patch };
    patch = studioCopy(v.patch);
    name.value = v.name;
    mark();
    for (const k of ['a', 'b']) {
      $('#wave_' + k).value = patch[k];
      const key = 'morph_' + k;
      studioSliders(
        '#waveMorph_' + k,
        [[key, lab('Morph ', 'Морфинг ') + k.toUpperCase()]],
        patch,
        init,
        change,
      );
      waveScrub($('#shape_' + k), $('#lab_' + key));
    }
    targets();
    studioSliders(
      '#waveOut',
      [['output', lab('Output', 'Выход'), -24, 9, 0.1, lab('dB', 'дБ')]],
      patch,
      init,
      change,
    );
    highlight();
    page(tab);
    const drawing = refreshPlots();
    keys();
    if (!restoring) save();
    if (play) ses.audition(35);
    return drawing;
  }
  function highlight() {
    for (const b of list.querySelectorAll('[data-voice]')) {
      const current = voice?.id === +b.dataset.voice;
      b.classList.toggle('on', current);
      b.setAttribute('aria-pressed', String(current));
      b.tabIndex = current ? 0 : -1;
    }
    const selected = list.querySelector('.on');
    if (selected) {
      selected.scrollIntoView({ block: 'nearest' });
      if (list.contains(document.activeElement)) selected.focus({ preventScroll: true });
    } else {
      const first = list.querySelector('[data-voice]');
      if (first) first.tabIndex = 0;
    }
  }
  let favoritesOnly = false;
  function search() {
    const terms = find.value.trim().toLowerCase().split(/\s+/);
    visible = presets.filter((v) => {
      if ((group.value && group.value !== v.group) || (favoritesOnly && !stars.has(v.id))) return false;
      const keywords = [
        v.name,
        v.group,
        groups[v.group],
        ...['a', 'b'].flatMap((k) => [shapes[v.patch[k]], drawNames[v.patch[k]]]),
      ]
        .join(' ')
        .toLowerCase();
      return terms.every((term) => keywords.includes(term) || term === String(v.id));
    });
    $('#waveStars').setAttribute('aria-pressed', String(favoritesOnly));
    $('#waveCount').textContent = visible.length + ' / ' + presets.length;
    list.innerHTML =
      visible
        .map(
          (v) => `<div class="waveEntry">
      <button data-voice="${v.id}" title="${esc(v.name)} · ${groups[v.group]} · ${v.id}"><span>${esc(v.name)}</span><small>${groups[v.group]}</small></button>
      <button data-star="${v.id}" tabindex="-1" aria-pressed="${stars.has(v.id)}" aria-keyshortcuts="F" title="${lab('Favorite', 'Избранное')} · F · ${esc(v.name)}" aria-label="${lab('Favorite', 'Избранное')} · ${esc(v.name)}">${icon('star', 16, stars.has(v.id))}</button>
    </div>`,
        )
        .join('') ||
      `<p>${favoritesOnly && !stars.size ? lab('Star a preset to keep it here', 'Отметьте пресет звёздочкой') : lab('No matching sounds', 'Ничего не найдено')}</p><button id="waveResetSearch" class="action">${lab('Show all', 'Показать все')}</button>`;
    $('#wavePrev').disabled = $('#waveNext').disabled = !visible.length;
    highlight();
  }
  async function favorite(id) {
    if (stars.has(id)) stars.delete(id);
    else stars.add(id);
    const focus = list.contains(document.activeElement);
    const top = list.scrollTop;
    search();
    list.scrollTop = top;
    if (focus) (list.querySelector('[tabindex="0"]') || $('#waveResetSearch')).focus({ preventScroll: true });
    try {
      await rpc('waveFavorites', { values: [...stars] });
    } catch (e) {
      if (root.isConnected) fail(e);
    }
  }
  $('#waveStars').onclick = () => {
    favoritesOnly = !favoritesOnly;
    search();
  };
  list.onclick = (e) => {
    const b = e.target.closest('button');
    if (!b) return;
    if (b.dataset.star) return favorite(+b.dataset.star);
    if (b.dataset.voice) return loadVoice(presets[+b.dataset.voice - 1]);
    favoritesOnly = false;
    group.value = find.value = '';
    search();
    find.focus();
  };
  function next(d) {
    if (!visible.length) return;
    const ix = visible.findIndex((v) => v.id === voice?.id);
    loadVoice(
      visible[(ix < 0 ? (d > 0 ? 0 : visible.length - 1) : ix + d + visible.length) % visible.length],
    );
  }
  $('#wavePrev').onclick = () => next(-1);
  $('#waveNext').onclick = () => next(1);
  root.onkeydown = (e) => {
    if (e.isComposing) return;
    if (e.key === 'Escape' && e.target === find && find.value) {
      e.preventDefault();
      find.value = '';
      search();
      return;
    }
    const editing = e.target.matches('input:not([type=range],[type=checkbox])');
    if (e.metaKey || e.ctrlKey) {
      if (e.code === 'KeyF') {
        e.preventDefault();
        find.focus();
        find.select();
      } else if (!editing && (e.code === 'KeyZ' || e.code === 'KeyY')) {
        e.preventDefault();
        $(e.shiftKey || e.code === 'KeyY' ? '#waveRedo' : '#waveUndo').click();
      }
      return;
    }
    if (e.altKey || e.target.closest('select, input:not([type=search])')) return;
    if (['ArrowUp', 'ArrowDown'].includes(e.key)) {
      e.preventDefault();
      next(e.key === 'ArrowDown' ? 1 : -1);
    }
    if (e.target === find && e.key === 'Enter' && visible.length) {
      e.preventDefault();
      const selected = list.querySelector('.on') || list.querySelector('[data-voice]');
      selected.click();
      selected.focus();
    }
    if (!editing && e.code === 'KeyF' && voice?.id && !e.repeat) {
      e.preventDefault();
      favorite(voice.id);
    }
    if (e.key === ' ' && !editing && (!e.target.closest('button') || e.target.closest('[data-voice]'))) {
      e.preventDefault();
      if (!e.repeat) ses.hear(false, true);
    }
  };
  $('#waveInit').onclick = () =>
    loadVoice({
      name: 'Init',
      patch: {
        ...init,
        a: 0,
        b: 0,
        mix: 0,
        morph_a: 0,
        unison: 1,
        sub: 0,
        noise: 0,
        fm: 0,
        filter: 4,
        drift: 0,
        vibrato: 0,
        scan: 0,
        drive: 0,
      },
    });
  $('#waveTabs').onclick = (e) => {
    if (e.target.dataset.tab) page(+e.target.dataset.tab);
  };
  find.oninput = group.onchange = search;
  const fitted = presets.find(
    (v) => v.name === t.patch_name && JSON.stringify(v.patch) === JSON.stringify(t.wave),
  );
  search();
  await loadVoice(
    t.wave ? { ...fitted, name: t.patch_name || 'Lada Wave', patch: t.wave } : presets[0],
    false,
  );
  const observer = new ResizeObserver(graphs);
  observer.observe($('#shape_a'));
  whenPanelCloses(() => observer.disconnect());
}
