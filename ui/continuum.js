// Both editors own the same selection, notes, undo stack and transport.
// The projection is a view. Changing it never commits a score edit.
const ink = {
  active: false,
  axis: '',
  face: '',
  tilt: 0,
  tween: 0,
  deadline: 0,
  zZoom: 1,
  center: 0,
  range: 1200,
  nib: 'brush',
  scope: 'area',
  yaw: 11,
  elevation: 33,
  radius: 60,
  pitch: 'free',
  time: false,
  showX: true,
  showY: true,
  showZ: true,
  spacing: 0,
  zStep: 0,
  smooth: 1,
  blend: true,
  monitor: true,
  pressure: false,
  shapes: [],
  hover: null,
  wet: null,
  voice: null,
};
const depthLabels = {
  level: uiText('Громкость'),
  pan: uiText('Панорама'),
  low: uiText('Низкие'),
  high: uiText('Высокие'),
  compress: uiText('Компрессия'),
  drive: uiText('Насыщение'),
  pressure: uiText('Давление'),
  slide: uiText('Яркость'),
};
function continuumView() {
  if (!ink.active) return;
  return {
    axis: ink.axis || 'pitch',
    scope: ink.scope,
    ...(ink.axis ? {radius:ink.radius,camera:[ink.yaw,ink.elevation],unity:ink.axis==='level'?80:0}:{}),
    cents: [ink.center - ink.range / 2, ink.center + ink.range / 2],
    snap: { time: ink.time, pitch: ink.pitch, cents: ink.spacing, depth: ink.zStep },
  };
}
function toggleContinuum() {
  if (!p) return;
  if (drag) endDrag(null, true);
  ink.active = !ink.active;
  ink.hover = null;
  inkStopTilt();
  ink.axis = ink.face = '';
  ink.tilt = 0;
  ink.shapes = [];
  liveKeyStamp = '~';
  $('#editor').classList.toggle('inkOpen', ink.active);
  $('#editor').classList.remove('hasRelief');
  $('#inkToggle').setAttribute('aria-pressed', String(ink.active));
  $('#inkBar').hidden = !ink.active;
  on('#inkToggle', ink.active);
  if (ink.active) {
    ink.center = stepCents(centerStep);
    $('#inkZoom').value = 'Y';
    setTool('draw');
    inkFit(false);
  }
  roll.focus();
  resizeRoll();
}
function inkStopTilt() {
  cancelAnimationFrame(ink.tween);
  clearTimeout(ink.deadline);
  ink.tween = ink.deadline = 0;
  ink.tilt = ink.axis ? 1 : 0;
  ink.face = ink.axis;
}
function chooseDepth(axis) {
  if (axis && !['level','pan'].includes(axis)) return;
  if (drag) endDrag(null, true);
  if (ink.axis === axis) return;
  ink.axis = axis;
  if (axis) {
    ink.face = axis;
    setTool('draw');
  } else if (tool === 'erase') setTool('draw');
  ink.hover = null;
  $('#inkZoom').value = axis ? 'Z' : 'Y';
  inkControls();
  roll.focus();
  cancelAnimationFrame(ink.tween);
  clearTimeout(ink.deadline);
  const from = ink.tilt,
    to = axis ? 1 : 0,
    start = performance.now();
  function transition(now) {
    const t = clamp((now - start) / 245, 0, 1);
    ink.tilt = from + (to - from) * t * t * (3 - 2 * t);
    if (t < 1) ink.tween = requestAnimationFrame(transition);
    else inkStopTilt();
    if (W && H) draw();
  }
  if (from === to || matchMedia('(prefers-reduced-motion: reduce)').matches) transition(start + 300);
  else {
    ink.tween = requestAnimationFrame(transition);
    // WKWebView can suspend animation frames when a hosted instrument's
    // window covers the roll. Never leave editing on an intermediate plane.
    ink.deadline = setTimeout(() => transition(start + 300), 300);
  }
}
function inkTool(t) {
  if (t === 'contour' && ink.axis) chooseDepth('');
  inkControls();
}
function routedAxis() {
  return (
    window.LADA_VST &&
    typeof vstUnit !== 'undefined' &&
    vstUnit?.depth?.length &&
    ink.axis==='level' && !current().external && !current().wave &&
    /^(au|v3)-/.test(vstUnit.id)
  );
}
function inkControls() {
  if (!ink.active) return;
  const z = !!ink.axis;
  $('#inkAxis').value = ink.axis;
  $('#inkXY').hidden = z;
  $('#inkRadiusBox').hidden = $('#inkCameraHome').hidden = !z;
  $('#editor').classList.toggle('hasRelief',z);
  $('#inkScope').value=ink.scope;
  $('#inkScope').hidden = $('#inkClear').hidden = $('#inkFlat').hidden = !z;
  $('#inkZoom option:last-child').disabled = !z;
  $('#inkRoute').hidden = !routedAxis();
  $('#inkClear').disabled = !selNotes().some((n) => n.modulation?.[ink.axis]?.length);
  const numeric = !selected.size || (z && ink.scope === 'slice');
  $('#inkPoints').disabled = z && ink.scope !== 'slice' && !selected.size;
  $('#inkPoints').title = numeric ? uiText('Точные координаты · ⌥6') : uiText('Точные значения точек');
  $('#inkPoints').setAttribute('aria-label', $('#inkPoints').title);
  $('#inkAxis').setAttribute('aria-label', z ? 'Z · ' + depthLabels[ink.axis] : uiText('Параметр звука'));
  $('#inkTime').setAttribute('aria-pressed', String(ink.time));
  on('#inkTime', ink.time);
  $('#inkNib').classList.toggle('inactive', tool !== 'draw');
  $('#inkBar').classList.toggle('inkRaised', z);
  const label = z
    ? lab('Drag up or down to sculpt. Hold ⌘ or Ctrl and drag to rotate. Esc closes the plane.','Тяните вверх или вниз. Для поворота зажмите ⌘ или Ctrl и тяните. Esc закроет плоскость.')
    : uiText('Проведите мазок. Shift выделяет, Alt отключает привязку.');
  $('#inkBar').title = label;
  let route = '';
  if (routedAxis()) {
    const dest = vstUnit.depth[depthNames.indexOf(ink.axis)];
    route = dest === -2 ? uiText('Стереовыход') : dest === -1 ? 'MIDI' : 'VST3 #' + dest;
    $('#inkRoute').title = route + ' · ' + uiText('Назначить выход параметра');
    on('#inkRoute', dest !== -2);
  }
  $('#inkReadout').textContent =
    route ||
    (z ? lab('⌘ drag · rotate','⌘ мышь · поворот') : tool === 'draw' ? uiText('Shift · выделить') : uiText('1 · кисть'));
}
function bindContinuum() {
  $('#inkToggle').onclick = toggleContinuum;
  $('#inkNib').onchange = (e) => {
    ink.nib = e.target.value;
    setTool('draw');
    roll.focus();
  };
  $('#inkPitch').onchange = (e) => {
    ink.pitch = e.target.value;
    roll.focus();
    paint();
  };
  $('#inkTime').onclick = () => {
    ink.time = !ink.time;
    inkControls();
    roll.focus();
  };
  $('#inkSettings').onclick = inkSettings;
  inkSetRadius(ink.radius);
  $('#inkScope [value=area]').textContent=lab('Area','Область');
  const radius=$('#inkRadius');
  radius.title=lab('Brush radius · [ ]','Радиус кисти · [ ]');
  radius.setAttribute('aria-label',radius.title);
  radius.oninput=()=>inkSetRadius(+radius.value);
  radius.ondblclick=()=>inkSetRadius(60);
  $('#inkCameraHome').title=lab('Reset camera · ⌘ or Ctrl + drag rotates','Сброс камеры · ⌘ или Ctrl + мышь поворачивает');
  $('#inkCameraHome').setAttribute('aria-label',$('#inkCameraHome').title);
  $('#inkCameraHome').onclick=()=>{ink.yaw=11;ink.elevation=33;ink.zZoom=1;ink.hover=null;roll.focus();paint();};
  $('#inkAxis').innerHTML =
    opt('', uiText('Параметр +')) + ['level','pan'].map((key) => opt(key, depthLabels[key])).join('');
  $('#inkAxis').onchange = (e) => chooseDepth(e.target.value);
  $('#inkScope').onchange = (e) => {
    ink.scope = e.target.value;
    inkControls();
    roll.focus();
    paint();
  };
  $('#inkFlat').onclick = () => chooseDepth('');
  $('#inkClear').onclick = () => inkReset([...selected]);
  $('#inkPoints').onclick = () =>
    !selected.size || (ink.axis && ink.scope === 'slice') ? inkExact() : bendPanel(ink.axis || 'pitch');
  $('#inkPoints').oncontextmenu = (e) => {
    e.preventDefault();
    inkExact();
  };
  $('#inkZoom').onchange = () => roll.focus();
  $('#inkAssist').onclick = inkAssist;
  $('#inkRoute').onclick = () => inkRouting().catch(fail);
  $('#inkMinus').onclick = () => inkZoomBy($('#inkZoom').value, 1.3);
  $('#inkPlus').onclick = () => inkZoomBy($('#inkZoom').value, 1 / 1.3);
}
function inkSettings() {
  const dropdown = (id, name, values, current) =>
    `<label>${name}<select id="${id}">${values.map(([v, text]) => opt(v, text, current === v)).join('')}</select></label>`;
  form(
    uiText('Сетки и кисть'),
    `<div class="inkPrefs">
      ${check('inkX', uiText('Сетка X'), ink.showX)}
      <label>${uiText('Время')}<select id="inkDivision">${$('#grid').innerHTML}</select></label>
      ${check('inkY', uiText('Сетка Y'), ink.showY)}
      ${dropdown('inkSpacing', uiText('Высота'), [[0, gridName()], ...[1, 5, 10, 25, 50, 100].map((v) => [v, v + ' ¢'])], ink.spacing)}
      ${check('inkZ', uiText('Сетка Z'), ink.showZ)}
      ${dropdown('inkZStep', uiText('Шаг параметра'), [[0, uiText('Свободно')], ...[1, 2, 4, 8, 16, 32, 64].map((v) => [v, v])], ink.zStep)}
    </div>
    ${dropdown(
      'inkSmooth',
      uiText('Сглаживание кисти'),
      [
        [0, uiText('Точно')],
        [1, uiText('Лёгкое')],
        [3, uiText('Мягкое')],
        [8, uiText('Сильное')],
      ],
      ink.smooth,
    )}
    ${check('inkBlend', uiText('Смягчать унисоны у новых мазков'), ink.blend)}
    ${check('inkPressure', uiText('Записывать нажим пера в громкость мазка'), ink.pressure)}
    ${check('inkMonitor', uiText('Слушать во время рисования'), ink.monitor)}
    <small>${uiText('Колесо прокручивает холст. ⌘ или Ctrl меняет масштаб X, Alt — Y, обе клавиши — Z. Кнопка 0 показывает всю партию.')}</small>`,
    () => {
      ink.showX = $('#inkX').checked;
      ink.showY = $('#inkY').checked;
      ink.showZ = $('#inkZ').checked;
      $('#grid').value = $('#inkDivision').value;
      $('#grid').dispatchEvent(new Event('change'));
      ink.spacing = +$('#inkSpacing').value;
      ink.zStep = +$('#inkZStep').value;
      ink.smooth = +$('#inkSmooth').value;
      ink.monitor = $('#inkMonitor').checked;
      ink.blend = $('#inkBlend').checked;
      ink.pressure = $('#inkPressure').checked;
      paint();
    },
    460,
  );
  $('#inkDivision').value = grid();
}
function inkAssist() {
  const none = !selected.size;
  menu(
    uiText('Помощники для мазков'),
    [
      ['ribbon', uiText('Точные координаты'), '⌥6', inkExact],
      [
        'intervals',
        uiText('Подстроить края к басу'),
        '±22 ¢',
        () => inkAlign('bass'),
        none || !p.tracks.some((t) => t !== current() && !t.mute && t.notes.length),
      ],
      ['steps', uiText('Притянуть опоры к ладу'), '65%', () => inkAlign('soft'), none],
      ['keys', uiText('Выстроить по ладу'), gridName(), () => inkAlign('scale'), none],
      [
        'snapX',
        uiText('Выровнять края по времени'),
        $('#grid').selectedOptions[0].text,
        () => inkAlign('time'),
        none,
      ],
      [
        'volume',
        selNotes().every((n) => n.modulation?.blend) && !none
          ? uiText('Отключить защиту унисонов')
          : uiText('Смягчить унисоны'),
        '20 ¢',
        () => inkAlign('blend'),
        none,
      ],
      null,
      ['keys', uiText('Пять нот'), '', () => fivePanel(), p.edo < 5],
      ['right', uiText('Следующая нота'), '', () => nextNotePanel()],
      ['intervals', uiText('Карта созвучий'), '⌥J', toggleIntervals],
      ['variations', uiText('Вариации'), '', () => variationPanel(), !canVary()],
      ['curve', uiText('Фразировка'), '', shapePanel],
      ['more', uiText('Все команды'), '⌘K', () => commandPanel()],
    ],
    440,
  );
}
async function inkRouting() {
  if (!routedAxis()) return;
  const id = vstUnit.id,
    axis = ink.axis,
    i = depthNames.indexOf(axis);
  const unit = await rpc('vstDepth', { id });
  if (!routedAxis() || vstUnit.id !== id || axis !== ink.axis) return;
  const initial = unit.depth[i];
  const choices = [
    { id: -2, name: uiText('Стереовыход') },
    { id: -1, name: 'MIDI · CC' + [11, 80, 81, 82, 83][i] },
    ...unit.targets,
  ];
  form(
    depthLabels[axis] + ' · ' + vstUnit.name,
    `
    <small>${uiText('Стереовыход и параметры VST3 общие для всех голосов. Для отдельных голосов используйте MIDI, если инструмент поддерживает управление по каналам.')}</small>
    <input id="inkFilter" type="search" placeholder="${uiText('Найти параметр')}" aria-label="${uiText('Найти параметр')}">
    <select id="inkParam" aria-label="${uiText('Выход')}" size="8"></select>
    <small>${uiText('Значения 0…127 соответствуют всему диапазону параметра. Начните с тихой громкости.')}</small>`,
    async () => {
      const sel = $('#inkParam').value;
      if (sel === '' || !routedAxis() || vstUnit.id !== id) return false;
      const depth = unit.depth.slice();
      depth[i] = Number(sel);
      const result = await rpc('vstDepth', { id, depth });
      if (vstUnit.id === id) {
        vstUnit.depth = result.depth;
        inkControls();
      }
    },
    480,
  );
  function filter() {
    const search = $('#inkFilter').value.toLowerCase();
    const matches = choices.filter(
      (t) => !search || t.name.toLowerCase().includes(search) || String(t.id) === search,
    );
    $('#inkParam').innerHTML = matches
      .map((t) => opt(t.id, (t.id >= 0 ? '#' + t.id + '  ' : '') + t.name, t.id === initial))
      .join('');
    $('#form [type=submit]').disabled = !matches.length;
    if (matches.length && $('#inkParam').selectedIndex < 0) $('#inkParam').selectedIndex = 0;
  }
  $('#inkFilter').oninput = filter;
  filter();
}

// Keyboard equivalent to placing a brush or cutting a plane through the score.
// This also covers one-tick events which cannot be targeted at a wide zoom.
function inkExact() {
  const notes = selNotes(),
    axis = ink.active && ink.axis;
  const slice = axis && ink.scope === 'slice';
  if (axis && !slice && !notes.length) return toast(uiText('Сначала выделите мазки'));
  const anchor = notes[0],
    tick = clamp(Math.round(estimated()), 0, tickTotal() - 1);
  const start = axis && !slice && anchor ? clamp(tick, anchor.start, anchor.start + anchor.duration) : tick;
  const end = axis ? start : Math.min(tickTotal(), start + noteLen());
  const amount =
    axis && anchor ? inkZAt(anchor, clamp((start - anchor.start) / anchor.duration, 0, 1), axis) : neutralValue(axis);
  const y = axis ? inkRound(inkUnits(axis,amount)) : inkRound(ink.active ? ink.center : stepCents(centerStep));
  const a = axis ? axis==='pan'?-100:0 : -6000,
    b = axis ? axis==='pan'?100:127 : 4800;
  const title = axis
    ? (slice ? uiText('Срез') : uiText('Выбор')) + ' · ' + depthLabels[axis]
    : uiText('Новый мазок');
  const label = axis ? uiText('Значение') : uiText('Центы от A4');
  form(
    title,
    `<div class="inkCoords">
      ${num('inkFrom', uiText('От тика'), start, 0, tickTotal() - (axis ? 0 : 1))}
      ${num('inkTo', uiText('До тика'), end, axis ? 0 : 1, tickTotal())}
      ${num('inkFromValue', label, y, a, b, 'any')}
      ${num('inkToValue', label, y, a, b, 'any')}
    </div>
    <output id="inkPair" class="number"></output>
    ${axis ? '' : num('inkStrength', uiText('Сила'), 96, 1, 127)}
    <small>${
      axis
        ? uiText(
            'Совпадающие границы ставят точку с первым значением. Разные границы меняют только интервал между ними.',
          )
        : uiText('960 тиков составляют четверть. Одинаковая высота на концах даёт ровный тон.')
    }</small>`,
    async () => {
      const [from, to, l, r] = read();
      if (to < from || (!axis && to === from)) throw Error(uiText('Проверьте границы мазка'));
      const points =
        from === to
          ? [[from, l]]
          : [
              [from, l],
              [to, r],
            ];
      if (axis) {
        const ids = slice ? undefined : notes.map((n) => n.id);
        return edit(title, [{ op: 'depth', track: trackID, axis, ids, points:points.map(([t,v])=>[t,inkNative(axis,v)]) }]);
      }
      await inkApply(
        title,
        [{ op: 'stroke', track: trackID, points, blend: ink.blend, velocity: +$('#inkStrength').value }],
        [],
        true,
      );
      if (
        ink.active &&
        (from < scrollXTick || to > scrollXTick + span || inkY(l) <= TOP || inkY(l) >= BOTTOM)
      )
        focusNotes(true);
    },
    430,
  );
  function read() {
    return ['inkFrom', 'inkTo', 'inkFromValue', 'inkToValue'].map((id) => Number($('#' + id).value));
  }
  function update() {
    const [from, to, l, r] = read();
    const text = (c) => (axis ? inkValueText(axis, inkNative(axis,c)) : fmt(toHz(0, c), 2) + uiText(' Гц'));
    $('#inkToValue').disabled = !!axis && from === to;
    $('#inkPair').textContent =
      timeAt(from) + ' · ' + text(l) + (from === to ? '' : '   →   ' + timeAt(to) + ' · ' + text(r));
  }
  $('#form').oninput = update;
  update();
  $('#inkFrom').focus();
  $('#inkFrom').select();
}
