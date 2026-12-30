// Piano roll settings belong to an EDO, never to a particular score or take.
let pianoPrefs,
  pianoSpelling = null,
  keyCache = new Map(),
  pianoAnchors = new Set(),
  pianoMarks = new Map(),
  localStep = null;
let pianoTimer = 0,
  pendingPiano = null;
const rollLabels = {
  spelling: uiText('Названия нот в этом EDO'),
  pitch: uiText('Шаг и нота 12 EDO'),
  ratio: uiText('Интервал и отношение'),
  input: uiText('Клавиша и частота'),
  degree: uiText('Шаг и метка от тоники'),
};
function pianoPreset(edo) {
  return {
    folded: edo >= 48,
    row_height: 22,
    labels: edo > 12 ? 'spelling' : 'pitch',
    source: 'both',
    radius: clamp(Math.floor((edo + 11) / 24), 1, 8),
    marks: [],
  };
}
function loadPiano(data, reset = true) {
  if (data?.spelling) {
    pianoSpelling = data.spelling;
    keyCache.clear();
  }
  if (reset) {
    fiveGuide = null;
    pianoPrefs = data?.layout || pianoPreset(p.edo);
    fold = pianoPrefs.folded;
    rowHeight = pianoPrefs.row_height;
    keyboardMode = stepEntry ? 'input' : pianoPrefs.labels;
    pianoMarks = new Map(pianoPrefs.marks.map((m) => [m.step, m]));
    localStep = null;
  }
  pianoAnchors = new Set(
    data?.fold_steps ||
      (p.scale.length ? p.scale : Array.from({ length: 12 }, (_, i) => Math.round((i * p.edo) / 12) % p.edo)),
  );
}
function spelled(step) {
  if (tune.preset) {
    const k = pitch(step);
    return {
      name: k.name + (k.cents ? ' ' + signed(k.cents) + '¢' : ''),
      flat: '',
      natural: !k.name.includes('♯'),
    };
  }
  if (keyCache.has(step)) return keyCache.get(step);
  if (!pianoSpelling || pianoSpelling.names.length !== p.edo)
    return { name: signed(step), flat: '', natural: false };
  const cls = mod(step, p.edo),
    register = Math.floor(step / p.edo);
  const offset = (s) => s?.replace(/\d+/, (n) => String(+n + register)) || '';
  const key = {
    name: offset(pianoSpelling.names[cls]),
    flat: offset(pianoSpelling.aliases[cls]),
    natural: pianoSpelling.naturals.includes(cls),
  };
  keyCache.set(step, key);
  return key;
}
function spellingHint() {
  return (
    (pianoSpelling?.sharp
      ? uiText('Квинта ') +
        pianoSpelling.fifth +
        uiText(' ш. · ♯ +') +
        pianoSpelling.sharp +
        uiText(' ш. · ♭ −') +
        pianoSpelling.sharp +
        uiText(' ш.')
      : uiText('Буквы и знаки по ближайшим ступеням из 12 EDO')) + uiText(' · ↑ и ↓ на один шаг')
  );
}
function flushPiano() {
  clearTimeout(pianoTimer);
  const a = pendingPiano;
  pendingPiano = null;
  return a ? rpc('piano', a).catch(fail) : Promise.resolve();
}
function rememberPiano(changes, slow = false) {
  if (pendingPiano && pendingPiano.edo !== p.edo) flushPiano();
  pianoPrefs = { ...pianoPrefs, ...changes };
  pendingPiano = { edo: p.edo, layout: pianoPrefs };
  if (!slow) return flushPiano();
  clearTimeout(pianoTimer);
  pianoTimer = setTimeout(flushPiano, 185);
}
function heightBy(delta) {
  if(ink.active)return inkZoomBy('Y',delta>0 ? .8 : 1.25);
  const next = clamp(rowHeight + delta, 10, 42);
  if (rowHeight === next) return;
  rowHeight = next;
  rememberPiano({ row_height: next }, true);
  geometry();
  paint();
}
function pianoView() {
  return {
    five_notes: fiveGuide,
    labels: keyboardMode,
    row_height: rowHeight,
    expanded: localStep,
    radius: localStep === null ? 0 : pianoPrefs.radius,
    visible_steps: ink.active ? inkRows(4) : rows.slice(Math.max(0, topIndex - pSteps() + 1), topIndex + 1),
  };
}
function expandRows(step) {
  if (fiveGuide) leaveFive();
  if (!fold && step !== null) {
    fold = true;
    rememberPiano({ folded: true });
  }
  const position = step ?? localStep;
  if (position === null) return;
  const before = topIndex - closestIndex(position);
  localStep = step === localStep ? null : step;
  rebuild();
  // Preserve the key's location and retain a little space for neighbors.
  const count = pSteps(),
    pad = Math.min(Math.floor(count / 2), pianoPrefs.radius);
  const line = clamp(before, pad, Math.max(pad, count - 1 - pad));
  const next = closestIndex(position) + line - Math.floor(count / 2);
  centerStep = rows[clamp(next, 0, rows.length - 1)];
  geometry();
  paint();
  toast(
    localStep === null
      ? uiText('Соседние ступени свёрнуты')
      : uiText`Шаг ${signed(localStep)} · по ${pianoPrefs.radius} с каждой стороны · Esc свернуть`,
  );
}
function degreeName(step) {
  const rel = mod(step - p.tonic, p.edo);
  const mark = pianoMarks.get(rel);
  if (mark?.name) return mark.name;
  const degree = p.scale.indexOf(rel);
  return degree >= 0 ? uiText('ст. ') + (degree + 1) : 'Δ' + rel;
}
function pianoPanel(start) {
  const edo = p.edo,
    base = revision,
    tonic = p.tonic;
  const initial = pianoPrefs;
  let index = mod((typeof start === 'number' ? start : (selNotes()[0]?.step ?? tonic)) - tonic, edo);
  let marks = new Map(initial.marks.map((m) => [m.step, { ...m }]));
  const degreeHz = (s) => toHz(tonic + s - edo);
  const templates = {
    ratio: uiText('Ближайшие дроби'),
    scale: uiText('Ступени лада'),
    twelve: uiText('Ориентиры 12 EDO'),
    clear: uiText('Убрать все метки'),
  };
  const colors = [
    uiText('Мятный'),
    uiText('Сиреневый'),
    uiText('Персиковый'),
    uiText('Голубой'),
    uiText('Розовый'),
    uiText('Лимонный'),
    uiText('Бирюзовый'),
    uiText('Коралловый'),
  ];
  form(
    uiText`Сетка и клавиши · ${gridName()}`,
    uiText`
    <div class="pianoOpts">
      <label>Подпись клавиш<select id="pianoLabel">
      ${Object.entries(rollLabels)
        .map(([v, s]) => opt(v, s, initial.labels === v))
        .join('')}</select></label>
      ${num('pianoHeight', uiText('Высота ряда, px'), initial.row_height, 10, 42)}
      ${num('pianoRadius', uiText('Соседей с каждой стороны'), initial.radius, 1, 12)}
    </div>
    <small id="pianoNotationHint" hidden>${esc(spellingHint())}</small>
    <div class="row pianoFold">
      ${check('pianoFold', uiText('Свернуть сетку'), fold)}
      <select id="pianoSource" aria-label="Какие ступени оставить">
      ${opt('both', uiText('Лад и метки'), initial.source === 'both')}
      ${opt('scale', uiText('Только лад'), initial.source === 'scale')}
      ${opt('marks', uiText('Только метки'), initial.source === 'marks')}</select>
      <small>Тоника и занятые ступени остаются видимыми.</small>
    </div>
    <hr>
    <div class="row"><strong class="spacer">Метки от тоники · ${esc(pitch(tonic).name)}</strong>
    <small id="pianoCount"></small>
    <select id="pianoFill" aria-label="Шаблон заменит метки">
      ${opt('', uiText('Заменить по шаблону…'))}
      ${Object.entries(templates)
        .filter(([id]) => id !== 'scale' || p.scale.length)
        .map(([v, s]) => opt(v, s))
        .join('')}
    </select></div>
    <div id="pianoMap" role="group" aria-label="Ступени одной октавы">
      ${Array.from(
        { length: edo },
        (
          _,
          s,
        ) => uiText`<button type="button" data-degree="${s}" aria-label="${s} · ${fmt(stepCents(tonic + s) - stepCents(tonic), 2)} цента">
        <b>${s}</b><small></small></button>`,
      ).join('')}
    </div>
    <div class="pianoEdit">
      ${num('pianoIndex', uiText('Шаг от тоники'), index, 0, edo - 1)}
      ${field('pianoText', uiText('Подпись'), '', 8)}
      <div><small>Цвет</small><div class="row" id="pianoSwatches">
      ${palette.map((color, i) => `<button type="button" data-swatch="${i}" aria-label="${colors[i]}" title="${colors[i]}" style="--swatch:${color}"></button>`).join('')}
      </div></div>
    </div>
    <div class="row"><button id="pianoHear" type="button" class="action">${icon('play', 14)}<span></span></button>
      <small id="pianoHz" class="spacer"></small>${check('pianoMark', uiText('Отметить ступень'), false)}</div>
    <small>Клавиши повторяются в каждой октаве. В редакторе нажмите ⇧ и щёлкните по клавише, чтобы открыть соседние ступени. Настройки сохраняются отдельно для ${edo} EDO.</small>
    `,
    async () => {
      if (p.edo !== edo || revision !== base) throw Error(uiText('Строй изменился. Откройте настройки заново'));
      await flushPiano();
      const layout = {
        row_height: +$('#pianoHeight').value,
        folded: $('#pianoFold').checked,
        labels: $('#pianoLabel').value,
        radius: +$('#pianoRadius').value,
        source: $('#pianoSource').value,
        marks: [...marks.values()].sort((a, b) => a.step - b.step),
      };
      const data = await rpc('piano', { edo, layout });
      if (p.edo === edo) {
        loadPiano(data);
        rebuild();
      }
    },
    730,
    uiText('Применить'),
  );
  const cells = $$('#pianoMap [data-degree]');
  const hint = () => ($('#pianoNotationHint').hidden = $('#pianoLabel').value !== 'spelling');
  $('#pianoLabel').onchange = hint;
  hint();
  const choices = $$('#pianoSwatches [data-swatch]');
  const name = $('#pianoText'),
    enabled = $('#pianoMark'),
    input = $('#pianoIndex');
  name.required = false;
  let chosen = 0;
  const markAt = (s) => marks.get(s);
  function paintKey(s) {
    const cell = cells[s],
      m = markAt(s);
    cell.classList.toggle('marked', !!m);
    cell.classList.toggle('isScale', !m && (s === 0 || p.scale.includes(s)));
    cell.style.setProperty('--swatch', palette[m?.color ?? 0]);
    cell.querySelector('small').textContent =
      m?.name || fmt(stepCents(tonic + s) - stepCents(tonic), 1) + ' ¢';
    cell.title = uiText`${s} · ${spelled(tonic + s - edo).name} · ${fmt(degreeHz(s), 2)} Гц · ${fmt(stepCents(tonic + s) - stepCents(tonic), 2)} ¢${m?.name ? ' · ' + m.name : ''}`;
    cell.setAttribute('aria-pressed', String(s === index));
  }
  function showMark() {
    $('#pianoCount').textContent = uiText`${marks.size} из ${edo}`;
    const mark = markAt(index);
    enabled.checked = !!mark;
    for (const button of choices)
      button.setAttribute('aria-pressed', String(!!mark && +button.dataset.swatch === mark.color));
    paintKey(index);
  }
  function update() {
    if (enabled.checked) marks.set(index, { step: index, name: name.value.trim(), color: chosen });
    else marks.delete(index);
    showMark();
  }
  function hear() {
    if (p.edo === edo) preview(tonic + index - edo, { seconds: 0.6 });
  }
  function choose(step, play = true, scroll = true) {
    if (step < 0 || step >= edo || !Number.isInteger(step)) return;
    cells[index].setAttribute('aria-pressed', 'false');
    index = step;
    input.value = step;
    const mark = markAt(step);
    name.value = mark?.name || '';
    chosen = mark?.color ?? chosen;
    $('#pianoHear span').textContent = uiText('Шаг ') + step;
    $('#pianoHz').textContent =
      uiText`${fmt(stepCents(tonic + step) - stepCents(tonic), 2)} ¢　${fmt(degreeHz(step), 2)} Гц`;
    showMark();
    if (scroll) cells[step].scrollIntoView({ block: 'nearest' });
    if (play) hear();
  }
  function redraw() {
    for (let s = 0; s < edo; s++) paintKey(s);
    choose(index, false);
  }
  $('#pianoHear').onclick = hear;
  $('#pianoMap').onclick = (e) => {
    const button = e.target.closest('button');
    if (button) choose(+button.dataset.degree);
  };
  $('#pianoMap').onkeydown = (e) => {
    const delta = { ArrowDown: 8, ArrowUp: -8, ArrowLeft: -1, ArrowRight: 1 }[e.code];
    if (delta) {
      e.preventDefault();
      choose(clamp(index + delta, 0, edo - 1));
      cells[index].focus();
    }
  };
  input.oninput = () => {
    if (input.value !== '') choose(+input.value);
  };
  enabled.onchange = update;
  name.oninput = () => {
    enabled.checked = true;
    update();
  };
  for (const button of choices)
    button.onclick = () => {
      chosen = +button.dataset.swatch;
      enabled.checked = true;
      update();
    };
  $('#pianoFill').onchange = (e) => {
    const id = e.target.value;
    if (!id) return;
    marks.clear();
    const add = (step, name, color) => {
      if (step < edo && !marks.has(step)) marks.set(step, { step, name, color });
    };
    if (id === 'ratio') {
      for (const r of [...tune.ratios].sort((a, b) => Math.abs(a.error) - Math.abs(b.error))) {
        const a = +r.ratio.split('/')[0];
        add(r.steps, r.ratio, a % 13 === 0 ? 4 : a % 11 === 0 ? 1 : a % 7 === 0 ? 2 : a % 5 === 0 ? 3 : 0);
      }
    } else if (id === 'scale') {
      p.scale.forEach((s, i) => add(s, uiText('ст. ') + (i + 1), i === 0 ? 0 : 3));
    } else if (id === 'twelve') {
      for (let i = 0; i < 12; i++) {
        const s = Math.round((i * edo) / 12);
        const label = pitch(tonic + s).name.replace(/-?\d+$/, '');
        add(s, label, label.includes('♯') ? 1 : 0);
      }
    }
    if (id !== 'clear') $('#pianoLabel').value = 'degree';
    hint();
    e.target.value = '';
    redraw();
  };
  const reset = document.createElement('button');
  reset.type = 'button';
  reset.textContent = uiText('По умолчанию');
  reset.className = 'action pianoReset';
  $('#form .actions').prepend(reset);
  reset.onclick = () => {
    const preset = pianoPreset(edo);
    marks.clear();
    $('#pianoFold').checked = preset.folded;
    $('#pianoLabel').value = preset.labels;
    hint();
    $('#pianoSource').value = preset.source;
    $('#pianoHeight').value = preset.row_height;
    $('#pianoRadius').value = preset.radius;
    redraw();
  };
  redraw();
}
