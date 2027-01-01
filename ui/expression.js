// Relative pitch gestures. Time runs from 0 to 1 so resizing or moving a
// note cannot leave an automation point behind.
function bendAt(points, pos) {
  let a = { at: 0, cents: 0 };
  for (const b of points) {
    if (b.at > pos) return a.cents + (b.cents - a.cents) * clamp((pos - a.at) / (b.at - a.at), 0, 1);
    a = b;
  }
  return a.cents;
}
function withEnds(points) {
  const copy = points.slice();
  if (!copy.length || copy[0].at > 0) copy.unshift({ at: 0, cents: 0 });
  if (copy.at(-1).at < 1) copy.push({ at: 1, cents: copy.at(-1).cents });
  return copy;
}
function reverseBend(points) {
  return points?.length
    ? withEnds(points)
        .reverse()
        .map((b) => ({ at: 1 - b.at, cents: b.cents }))
    : undefined;
}
function bendThumbnail(c, points, x, y, w, h) {
  const range = Math.max(15, ...points.map((b) => Math.abs(b.cents)));
  c.beginPath();
  for (const b of withEnds(points)) c.lineTo(x + b.at * w, y + h / 2 - (b.cents / range) * h * 0.42);
  c.lineWidth = 1.5;
  c.strokeStyle = '#132620db';
  c.stroke();
}
function bendPanel(initialAxis='pitch') {
  const notes = selNotes(),
    n = notes[0];
  if (!n) return toast(uiText('Выберите ноту для редактирования кривых'));
  const origin = stepCents(n.step);
  const step = stepCents(n.step + 1) - origin;
  const down = origin - stepCents(n.step - 1);
  const offsets = () => {
    const values = [];
    for (let i = n.step - p.edo; i <= n.step + p.edo; i++) {
      const delta = stepCents(i) - origin;
      if (Math.abs(delta) <= range + 1e-8) values.push(delta);
    }
    return values;
  };
  const next = current().notes.find((m) => m.start >= n.start + n.duration);
  const target = next
    ? stepCents(next.step) - origin + next.fine - n.fine + bendAt(next.bend || [], 0)
    : Infinity;
  let points = (n.bend || []).map((b) => ({ ...b })),
    pick = points.length - 1,
    dragging = null;
  const lines = {
    pitch: points,
    ...Object.fromEntries(depthNames.map(name=>[name,relativeCurve(n.modulation?.[name],name)])),
  };
  const changed = new Set();
  let axis = 'pitch';
  const pitch = () => axis === 'pitch';
  const base = () => neutralValue(axis);
  const low = ()=>axis==='pan'?-100:0;
  const high = ()=>axis==='pan'?100:127;
  const shown = b => inkUnits(axis,b.cents+base());
  const native = v => inkNative(axis,v)-base();
  const accent = () => (pitch() ? color(current()) : axis === 'pressure' ? '#9dbaff' : '#f6b3db');
  const editedControls = () => {
    lines[axis] = points;
    return Object.fromEntries(depthNames.map(key=>[key,absoluteCurve(lines[key],key)]));
  };
  const choices = [30, 50, 100, 200, 400, 700, 1200];
  const extent = () => choices.find((c) => c >= Math.max(0, ...points.map((b) => Math.abs(b.cents)))) || 1200;
  let range = Math.max(extent(), step <= 100 ? 100 : 200);
  const disabled = Math.abs(target) > 1200 || Math.abs(target) < 0.01 ? 'disabled' : '';
  form(
    uiText('Кривые ноты · ') + gridName(),
    uiText`<div class="stack tight">
    <div class="row" id="curveTabs">
    <button type="button" class="action on" data-curve="pitch">Высота</button>
    <button type="button" class="action" data-curve="pressure">Давление</button>
    <button type="button" class="action" data-curve="slide">Яркость</button>
    <select id="curveOther" aria-label="${uiText('Звук ноты')}">${opt('',uiText('Ещё…'))}${depthNames.filter(k=>!touchNames.includes(k)).map(key=>opt(key,depthLabels[key])).join('')}</select>
    <span class="spacer"></span><button id="bendBefore" class="action" type="button">Было</button>
    <button id="bendPlay" class="withText action" type="button">${icon('play', 14)}Слушать</button>
    <button id="bendStop" type="button" aria-label="Остановить" title="Остановить">${icon('stop', 14)}</button>
    </div>
    <small id="curveHint"></small>
    <div class="bendGroup">
      <button id="bendUp" class="action" type="button">+1 шаг</button><button id="bendDown" class="action" type="button">−1 шаг</button>
      <button id="bendNext" class="action" type="button" ${disabled} title="До первой следующей ноты в пределах октавы">К следующей</button>
      <button id="vibrato" class="action" type="button">Вибрато</button>
      <button id="curveRise" class="action" type="button" hidden>Нарастание</button>
      <button id="curveFall" class="action" type="button" hidden>Спад</button>
      <button id="curveWave" class="action" type="button" hidden>Волна</button>
      <button id="bendClear" type="button">Очистить</button>
      <span class="spacer"></span><select id="bendRange" aria-label="Диапазон высоты">${choices.map((c) => opt(c, '±' + c + ' ¢', c === range)).join('')}</select>
    </div>
    <canvas id="bendEditor" aria-label="Кривая высоты. Выберите точку в списке ниже для ввода с клавиатуры."></canvas>
    <small>Нажмите на график, чтобы добавить точку. Перетаскивайте мышью. Правая кнопка удаляет точку. Зажмите Shift для точной настройки.</small>
    <div class="bendFields"><label>Точка<select id="bendIndex"></select></label>
      ${num('bendTime', uiText('Время, %'), 0, 0, 100, 'any')}${num('bendValue', uiText('Высота, ¢'), 0, -1200, 1200, 'any')}
      <button type="button" id="bendAdd" data-key="add" class="action" title="Добавить точку">${icon('plus')}</button>
      <button type="button" id="bendDelete" class="action" title="Удалить точку">${icon('trash')}</button>
    </div>
    <div class="row">${check('bendSnap', uiText('Привязка к шагам ') + gridName(), true)}<small id="touchHint" hidden></small><span id="bendReadout" class="number"></span></div>
  </div>`,
    async () => {
      readFields();
      if (!changed.size) return true;
      const data=editedControls();
      const revised=notes.map(note=>{
        const modulation={...note.modulation};
        for(const name of depthNames) if(changed.has(name))modulation[name]=data[name];
        return {...note,bend:changed.has('pitch')?lines.pitch:note.bend,modulation};
      });
      return revise(revised,uiText('Кривые ноты'));
    },
    690,
  );
  const canvas = $('#bendEditor'),
    c = canvas.getContext('2d');
  const sw = 620,
    sh = 226,
    left = 55,
    right = sw - 14,
    top = 16,
    bottom = sh - 25;
  const scale = Math.min(3, window.devicePixelRatio || 1);
  canvas.width = sw * scale;
  canvas.height = sh * scale;
  c.scale(scale, scale);
  const x = (b) => left + b.at * (right - left);
  const y = (b) =>
    pitch()
      ? (top + bottom) / 2 - (b.cents * (bottom - top)) / (2 * range)
      : bottom - (bottom-top)*(shown(b)-low())/(high()-low());
  const decimals = (x, n = 4) => Number(x.toFixed(n));
  const inside = () => points.filter((b) => b.at > 0 && b.at < 1).length;
  const controls = () => {
    $('#bendIndex').innerHTML =
      points.map((b, i) => opt(i, i + 1 + ' / ' + points.length, i === pick)).join('') ||
      opt(-1, uiText('Нет точек'));
    for (const id of ['#bendTime', '#bendValue', '#bendDelete', '#bendIndex']) $(id).disabled = pick < 0;
    $('#bendAdd').disabled = inside() >= 64;
    const b = points[pick] || { at: 0, cents: 0 };
    $('#bendTime').value = decimals(b.at * 100, 6);
    $('#bendValue').value = decimals(shown(b),6);
    $('#bendReadout').textContent = pitch()
      ? fmt(toHz(n.step, n.fine + b.cents), 2) +
        uiText(' Гц · ') +
        signed(fmt(rowAtCents(origin + b.cents) - n.step, 3)) +
        uiText(' шага')
      : axis === 'pressure'
        ? uiText('Усиление ×') + fmt(1 + (0.75 * b.cents) / 127, 2)
        : inkValueText(axis,b.cents+base());
    $('#bendReadout').style.color = accent();
    for (const button of $$('[data-curve]'))
      button.classList.toggle('edited', changed.has(button.dataset.curve));
    $('#bendRange').value = range;
    $$('#bendRange option').forEach((o) => (o.disabled = +o.value < extent()));
  };
  let inspection = null;
  function draw(sync = true) {
    c.fillStyle = '#14171c';
    c.fillRect(0, 0, sw, sh);
    c.font = fs();
    c.textBaseline = 'middle';
    function line(x1, y1, x2, y2, stroke) {
      c.beginPath();
      c.moveTo(x1, y1);
      c.lineTo(x2, y2);
      c.strokeStyle = stroke;
      c.lineWidth = 1;
      c.stroke();
    }
    const marks = offsets();
    const lines =
      $('#bendSnap').checked && marks.length > 1 && marks.length < 19
        ? marks
        : Array.from({ length: 9 }, (_, i) => ((i - 4) * range) / 4);
    c.textAlign = 'right';
    if (!pitch()) {
      for (const v of axis==='pan'?[-100,-75,-50,-25,0,25,50,75,100]:[0, 16, 32, 48, 64, 80, 96, 112, 127]) {
        const pos = y({ cents: native(v) });
        line(left, pos, right, pos, v === inkUnits(axis,base()) ? '#737f91' : '#31353d');
        c.fillStyle = v === inkUnits(axis,base()) ? '#ffffff' : '#acb4c3';
        c.fillText(v, left - 7, pos);
      }
    } else
      for (const v of lines) {
        const i = v === 0 ? 0 : 1,
          pos = y({ cents: v });
        line(left, pos, right, pos, i === 0 ? '#69717e' : '#31353d');
        c.fillStyle = i === 0 ? '#e4edf0' : '#a3abb9';
        c.fillText(signed(Math.round(v * 10) / 10) + '¢', left - 6, pos);
      }
    c.textAlign = 'center';
    for (let i = 0; i <= 16; i++) {
      const pos = left + ((right - left) * i) / 16;
      line(pos, top, pos, bottom, i % 4 === 0 ? '#414650' : '#24272d');
      if (i % 4 === 0) {
        c.fillStyle = '#acb4c3';
        c.fillText((i * 100) / 16 + '%', pos, sh - 10);
      }
    }
    c.strokeStyle = accent();
    c.lineWidth = 2.2;
    c.beginPath();
    for (const b of withEnds(points)) c.lineTo(x(b), y(b));
    c.stroke();
    const baseline = pitch() || axis === 'pan' ? y({cents: 0}) : bottom;
    c.lineTo(right, baseline);
    c.lineTo(left, baseline);
    c.closePath();
    c.fillStyle = accent() + '1b';
    c.fill();
    for (const [i, b] of points.entries()) {
      c.beginPath();
      c.arc(x(b), y(b), i === pick ? 5.8 : 4.3, 0, Math.PI * 2);
      c.fillStyle = i === pick ? '#fff' : accent();
      c.fill();
      c.strokeStyle = '#131b1c';
      c.lineWidth = 1.5;
      c.stroke();
    }
    const marker = dragging !== null ? points[pick] : inspection;
    if (marker) {
      const px = x(marker), py = y(marker);
      c.setLineDash([3, 3]);
      line(px, top, px, bottom, '#c1d5e577');
      line(left, py, right, py, '#c1d5e555');
      c.setLineDash([]);
      c.beginPath();
      c.arc(px, py, 4, 0, Math.PI * 2);
      c.fillStyle = '#13171a';
      c.fill();
      c.strokeStyle = accent();
      c.lineWidth = 1.6;
      c.stroke();
      const value = pitch() ? signed(fmt(marker.cents, 1)) + ' ¢' : inkValueText(axis, marker.cents + base());
      plotReadout(c, sw, sh, px, py, fmt(marker.at * 100, 1) + '%  ·  ' + value, accent());
    }
    if (sync) controls();
  }
  function position(e) {
    const r = canvas.getBoundingClientRect();
    return [((e.clientX - r.left) * sw) / r.width, ((e.clientY - r.top) * sh) / r.height];
  }
  function pointAt(e) {
    const [px, py] = position(e);
    let at = clamp((px - left) / (right - left), 0, 1);
    if (!e.shiftKey && Math.abs(at * 16 - Math.round(at * 16)) < 0.14) at = Math.round(at * 16) / 16;
    if (!pitch()) {
      const value = clamp(low()+(high()-low())*(bottom-py)/(bottom-top),low(),high());
      return { at: decimals(at, 6), cents: native(e.shiftKey ? decimals(value, 4) : Math.round(value)) };
    }
    let cents = (1 - (2 * (py - top)) / (bottom - top)) * range;
    if ($('#bendSnap').checked && !e.shiftKey) {
      const keys = offsets();
      if (keys.length > 1)
        cents = keys.reduce((a, b) => (Math.abs(b - cents) <= Math.abs(a - cents) ? b : a));
    } else if (!e.shiftKey) cents = Math.round(cents);
    return { at: decimals(at, 6), cents: clamp(cents, -range, range) };
  }
  function change(b) {
    if (pick < 0) return;
    const a = points[pick - 1],
      z = points[pick + 1];
    const min = a ? Math.min(points[pick].at, a.at + 1e-6) : 0,
      max = z ? Math.max(points[pick].at, z.at - 1e-6) : 1;
    changed.add(axis);
    points[pick] = {
      at: clamp(b.at, min, max),
      cents: pitch() ? clamp(b.cents, -1200, 1200) : clamp(b.cents, -base(), controlMax(axis)-base()),
    };
    if (pitch()) range = Math.max(range, extent());
    draw();
  }
  function readFields() {
    const a = $('#bendTime'),
      b = $('#bendValue');
    if (
      pick >= 0 &&
      a.checkValidity() &&
      b.checkValidity() &&
      (decimals(points[pick].at * 100, 6) !== +a.value ||
        decimals(shown(points[pick]),6) !== +b.value)
    )
      change({ at: +a.value / 100, cents: native(+b.value) });
  }
  function insert(b) {
    const near = points.findIndex((p) => Math.abs(p.at - b.at) < 1e-6);
    if (near >= 0) {
      pick = near;
      change(b);
      return true;
    }
    if (inside() >= 64) {
      fail(uiText('Предел в 64 внутренние точки. Сначала удалите одну.'));
      return false;
    }
    changed.add(axis);
    points.push(b);
    points.sort((a, b) => a.at - b.at);
    pick = points.indexOf(b);
    draw();
    return true;
  }
  function erase() {
    changed.add(axis);
    if (pick >= 0) points.splice(pick, 1);
    pick = Math.min(pick, points.length - 1);
    draw();
  }
  function preset(list) {
    changed.add(axis);
    points = list;
    pick = points.length - 1;
    if (pitch()) range = Math.max(50, extent());
    draw();
  }
  canvas.oncontextmenu = (e) => e.preventDefault();
  canvas.onpointerdown = (e) => {
    e.preventDefault();
    inspection = null;
    const [px, py] = position(e);
    const id = points.findIndex((b) => Math.hypot(x(b) - px, y(b) - py) < 9);
    if (e.button === 2) {
      if (id >= 0) {
        pick = id;
        erase();
      }
      return;
    }
    if (id === -1 && !insert(pointAt(e))) return;
    if (id !== -1) pick = id;
    canvas.setPointerCapture(e.pointerId);
    dragging = e.pointerId;
    draw();
  };
  canvas.onpointermove = (e) => {
    if (dragging === e.pointerId) change(pointAt(e));
    else if (dragging === null) {
      const [px, py] = position(e);
      const near = points.find(b => Math.hypot(x(b)-px, y(b)-py) < 9);
      inspection = near || pointAt(e);
      canvas.style.cursor = near ? 'move' : 'crosshair';
      draw(false);
    }
  };
  canvas.onpointerleave = () => {
    inspection = null;
    draw(false);
  };
  canvas.onpointerup =
    canvas.onlostpointercapture =
    canvas.onpointercancel =
      () => {
        dragging = null;
        draw(false);
      };
  function switchAxis(name) {
    if (dragging !== null) return;
    if (name !== axis) {
      readFields();
      lines[axis] = points;
      axis = name;
      points = lines[axis];
      pick = points.length - 1;
    }
    for (const button of $$('[data-curve]')) {
      const active = button.dataset.curve === axis;
      button.classList.toggle('on', active);
      button.setAttribute('aria-pressed', String(active));
    }
    for (const id of ['#bendRange', '#bendUp', '#bendDown', '#bendNext', '#vibrato']) $(id).hidden = !pitch();
    for (const id of ['#curveRise', '#curveFall', '#curveWave', '#touchHint']) $(id).hidden = pitch();
    $('#bendSnap').parentElement.hidden = !pitch();
    const label = pitch() ? uiText('Высота, ¢') : depthLabels[axis];
    $('#curveOther').value=depthNames.filter(k=>!touchNames.includes(k)).includes(axis)?axis:'';
    on('#curveOther',!!$('#curveOther').value);
    const value = $('#bendValue');
    value.min = pitch() ? -1200 : low();
    value.max = pitch() ? 1200 : high();
    value.parentElement.firstChild.textContent = label;
    canvas.setAttribute('aria-label', label + uiText('. Выберите точку ниже для ввода с клавиатуры.'));
    $('#curveHint').textContent =
      (notes.length > 1 ? uiText('Выбрано нот ') + notes.length + uiText('. Переносятся только изменённые кривые. ') : '') +
      (pitch()
        ? tune.preset
          ? '↑ ' + fmt(step, 1) + ' ¢  ↓ ' + fmt(down, 1) + ' ¢'
          : uiText('Шаг ') + fmt(step, 2) + ' ¢'
        : axis === 'pressure'
          ? uiText('Давление усиливает голос до 175%')
          : axis==='slide' ? uiText('Яркость смягчает или подчёркивает верхние частоты')
          : depthLabels[axis]+'  ·  '+low()+'…'+high()) +
      ' · ' +
      fmt(noteSeconds(n), 2) +
      uiText(' с');
    $('#touchHint').textContent =
      axis === 'pressure' ? uiText('0 сохраняет силу ноты') : axis==='slide' ? uiText('64 сохраняет исходный тембр') :
      uiText('Без обработки')+' · '+inkUnits(axis,base());
    draw();
  }
  $$('[data-curve]').forEach((button) => (button.onclick = () => switchAxis(button.dataset.curve)));
  function contour(pressure, slide) {
    preset((axis === 'pressure' ? pressure : slide).map(([at, value]) => ({ at, cents: native(axis==='pan'?value*200/127-100:value) })));
  }
  $('#curveRise').onclick = () =>
    contour(
      [
        [0, 0],
        [0.65, 98],
        [1, 127],
      ],
      [
        [0, 14],
        [0.7, 91],
        [1, 127],
      ],
    );
  $('#curveFall').onclick = () =>
    contour(
      [
        [0, 124],
        [0.25, 99],
        [1, 0],
      ],
      [
        [0, 122],
        [0.35, 77],
        [1, 7],
      ],
    );
  $('#curveWave').onclick = () =>
    contour(
      [
        [0, 0],
        [0.2, 38],
        [0.6, 127],
        [0.85, 52],
        [1, 0],
      ],
      [
        [0, 64],
        [0.24, 121],
        [0.65, 8],
        [1, 64],
      ],
    );
  let ticket = 0,
    timer;
  function highlight(sel) {
    if (!canvas.isConnected) return;
    for (const id of ['#bendBefore', '#bendPlay']) {
      on(id, sel === id);
      $(id).setAttribute('aria-pressed', String(sel === id));
    }
  }
  function stop() {
    ticket++;
    clearTimeout(timer);
    highlight();
    return rpc('off', { token: 9801 }).catch(fail);
  }
  async function hear(before) {
    readFields();
    const seq = ++ticket;
    if (playing) await transport('pause');
    await rpc('off', { token: 9801 });
    if (seq !== ticket || !canvas.isConnected || !dialog.open) return;
    const seconds = clamp(noteSeconds(n), 0.18, 12);
    const touch = editedControls();
    preview(n.step, {
      velocity: n.velocity,
      fine: n.fine,
      bend: auditionCurve(n, before ? n.bend || [] : lines.pitch),
      modulation: auditionControls(n, before ? n.modulation : touch),
      seconds,
      token: 9801,
    });
    highlight(before ? '#bendBefore' : '#bendPlay');
    clearTimeout(timer);
    timer = setTimeout(() => highlight(), seconds * 1000);
  }
  $('#bendBefore').onclick = () => hear(true).catch(fail);
  $('#bendPlay').onclick = () => hear(false).catch(fail);
  $('#bendStop').onclick = stop;
  whenPanelCloses(stop);
  $('#bendUp').onclick = () =>
    preset([
      { at: 0.55, cents: 0 },
      { at: 1, cents: step },
    ]);
  $('#bendDown').onclick = () =>
    preset([
      { at: 0.55, cents: 0 },
      { at: 1, cents: -down },
    ]);
  $('#bendNext').onclick = () =>
    preset([
      { at: 0.68, cents: 0 },
      { at: 1, cents: target },
    ]);
  $('#vibrato').onclick = () => {
    const cycles = clamp(Math.round(noteSeconds(n) * 4.8), 1, 12);
    const amplitude = Math.min(step * 0.36, 22);
    preset(
      Array.from({ length: cycles * 4 + 1 }, (_, i) => ({
        at: i / (cycles * 4),
        cents: [0, 1, 0, -1][i % 4] * amplitude * Math.min(1, i / 4),
      })),
    );
  };
  $('#bendClear').onclick = () => preset([]);
  $('#bendSnap').onchange = draw;
  $('#bendRange').onchange = (e) => {
    range = +e.target.value;
    draw();
  };
  $('#bendIndex').onchange = (e) => {
    pick = +e.target.value;
    draw();
  };
  $('#bendTime').onchange = $('#bendValue').onchange = readFields;
  $('#bendDelete').onclick = erase;
  $('#bendAdd').onclick = () => {
    const times = [0, ...points.map((b) => b.at), 1];
    let span = 0,
      at = 0;
    for (let i = 1; i < times.length; i++) {
      const d = times[i] - times[i - 1];
      if (d > span) {
        span = d;
        at = times[i] - d / 2;
      }
    }
    insert({ at, cents: bendAt(points, at) });
  };
  $('#curveOther').onchange=e=>switchAxis(e.target.value||'pitch');
  switchAxis('pitch');
  if(depthNames.includes(initialAxis))switchAxis(initialAxis);
}

function degreeList() {
  const raw = $('#degrees').value.trim(),
    values = raw ? raw.split(/[\s,;]+/).map(Number) : [];
  if (values.some((x) => !Number.isInteger(x) || x < 0 || x >= p.edo))
    throw Error(uiText('Нужны целые ступени от 0 до ') + (p.edo - 1));
  if (values.length && !values.includes(0)) throw Error(uiText('Добавьте тонику, ступень 0'));
  return [...new Set(values)].sort((a, b) => a - b);
}
function scaleControls() {
  const ed = p.edo,
    scaleMenu = $('#mode'),
    strip = $('#degreeStrip'),
    input = $('#degrees'),
    tonic = $('#tonic'),
    base = revision;
  function refresh(match) {
    let degrees;
    try {
      degrees = degreeList();
    } catch (e) {
      $('#scaleInfo').textContent = e.message;
      return;
    }
    if (match) {
      const ix = tune.scales.findIndex((s) => s.steps.join() === degrees.join());
      scaleMenu.value = degrees.length ? (ix < 0 ? -2 : ix) : -1;
    }
    const idx = +scaleMenu.value,
      s = tune.scales[idx];
    $('#scaleInfo').textContent = s?.generator
      ? uiText`Генератор ${s.generator} шагов · L = ${s.large}, s = ${s.small}`
      : uiText`Ступеней в октаве · ${degrees.length || ed}`;
    $('#modeLeft').disabled = $('#modeRight').disabled = degrees.length < 2;
    const cols = ed <= 19 ? ed : ed <= 36 ? Math.ceil(ed / 2) : ed % 12 === 0 ? 12 : 16;
    strip.style.setProperty('--cols', cols);
    strip.innerHTML = Array.from({ length: ed }, (_, i) => {
      const active = !degrees.length || degrees.includes(i);
      return `<button type="button" class="degree${i === 0 ? ' root' : ''}" data-degree="${i}" aria-pressed="${active}" title="${fmt(stepCents(+tonic.value + i) - stepCents(+tonic.value), 2)} ¢">${i}</button>`;
    }).join('');
  }
  strip.onclick = (e) => {
    const cell = e.target.closest('[data-degree]');
    if (!cell) return;
    const i = +cell.dataset.degree;
    let s = +tonic.value;
    if (s > ed / 2) s -= ed;
    preview(s + i);
    if (!i) return;
    const values = degreeList();
    const set = new Set(values.length ? values : [0]);
    if (set.has(i)) set.delete(i);
    else set.add(i);
    input.value = [...set].sort((a, b) => a - b).join(' ');
    refresh(true);
  };
  scaleMenu.onchange = (e) => {
    const i = +e.target.value;
    if (i !== -2) input.value = i === -1 ? '' : tune.scales[i].steps.join(' ');
    refresh(false);
    if (i === -2) input.focus();
  };
  input.oninput = () => refresh(true);
  tonic.onchange = () => refresh(false);
  function rotate(reverse) {
    const steps = degreeList();
    if (steps.length < 2) return;
    const offset = reverse ? steps.at(-1) : steps[1];
    input.value = steps
      .map((s) => mod(s - offset, ed))
      .sort((a, b) => a - b)
      .join(' ');
    refresh(true);
  }
  $('#modeLeft').onclick = () => rotate(true);
  $('#modeRight').onclick = () => rotate(false);
  $('#hearScale').onclick = async () => {
    try {
      await rpc('scalePreview', { track: trackID, revision: base, scale: degreeList(), tonic: +tonic.value });
    } catch (error) {
      fail(error);
    }
  };
  whenPanelCloses(() => rpc('off', { token: 9802 }).catch(fail));
  refresh(false);
}

// One harmonization operation is shared with MCP and the piano roll. Audition
// uses that same operation on a temporary score containing only the first root.
function harmonyPanel() {
  const notes = selNotes(),
    n = notes[0];
  if (!n) return toast(uiText('Выберите исходные ноты'));
  const source = trackID,
    base = revision,
    ed = p.edo;
  const intervals = tune.ratios.filter((r) => r.ratio !== '1/1');
  const groups = [
    [uiText('Мажор'), ['5/4', '3/2']],
    [uiText('Минор'), ['6/5', '3/2']],
    [uiText('Нейтральное'), ['11/9', '3/2']],
    [uiText('Гармоники 4–7'), ['5/4', '3/2', '7/4']],
    [uiText('Гармоники 8–11'), ['9/8', '5/4', '11/8']],
  ];
  let picked = new Set(['11/9', '3/2']);
  form(
    uiText('Созвучия · ') + ed + ' EDO',
    uiText`<div class="stack tight">
    <div class="row"><small>От шага ${signed(n.step)} · ${fmt(toHz(n.step, n.fine), 2)} Гц · исходных нот ${notes.length}</small>
      <button id="chordListen" class="action withText" type="button">${icon('play', 14)}Слушать</button></div>
    <div class="bendGroup">${groups.map(([name], i) => `<button type="button" class="action" data-chord="${i}">${name}</button>`).join('')}
      <button type="button" id="chordClear">Сброс</button></div>
    <div id="intervalList"></div>
    <small>Выберите до восьми интервалов. Под каждой дробью указаны шаги и ошибка округления в центах. Для сравнения нажмите «Слушать».</small>
    <div class="fields three">
      <label>Высота<select id="chordMode">${opt('steps', uiText('Ступени ') + ed + ' EDO')}${opt('exact', uiText('Чистые отношения'))}</select></label>
      <label>Положение<select id="chordDirection">${opt(1, uiText('Выше'))}${opt(-1, uiText('Ниже'))}</select></label>
      <label>Дорожка<select id="chordDest">${p.tracks.map((t) => opt(t.id, t.name, t.id === source)).join('')}${p.tracks.length < 32 ? opt('new', uiText('Новая дорожка')) : ''}</select></label>
    </div>
    <div class="row"><small id="chordInfo"></small><small>Сила новых голосов −12</small></div>
  </div>`,
    async () => {
      const dest = $('#chordDest').value;
      const ops = operations(notes.map((n) => n.id));
      const total = picked.size * notes.length;
      return edit(uiText('Созвучия'), ops, () => {
        const id = dest === 'new' ? p.next_track - 1 : +dest;
        if (id !== trackID) selectTrack(id);
        select(Array.from({ length: total }, (_, i) => p.next_note - total + i));
        focusNotes(false);
      });
    },
    740,
    uiText('Добавить голоса'),
  );
  const below = () => $('#chordDirection').value === '-1';
  const exact = () => $('#chordMode').value === 'exact';
  const ratio = (r) => (below() ? r.split('/').reverse().join('/') : r);
  function operations(ids) {
    if (!picked.size) throw Error(uiText('Выберите хотя бы один интервал'));
    const dest = $('#chordDest').value,
      ops = [];
    if (dest === 'new')
      ops.push(
        { op: 'clone_track', track: source, empty: true },
        { op: 'track', track: p.next_track, name: uiText('Созвучия'), mute: false },
      );
    ops.push({
      op: 'harmonize',
      track: source,
      ids,
      ratios: [...picked].map(ratio),
      exact: exact(),
      destination: dest === 'new' ? p.next_track : +dest,
    });
    return ops;
  }
  function listen() {
    if (!picked.size) {
      rpc('off', { token: 9803 }).catch(fail);
      return;
    }
    $('#dialogError').hidden = true;
    return rpc('voicingPreview', {
      revision: base,
      id: n.id,
      track: source,
      edits: operations([n.id]),
    }).catch(fail);
  }
  function show() {
    const dir = below() ? -1 : 1;
    $('#intervalList').innerHTML = intervals
      .map(
        (r) => `<button type="button" data-ratio="${r.ratio}" aria-pressed="${picked.has(r.ratio)}">
      <b>${ratio(r.ratio)}</b><small>${signed(dir * r.steps)} · ${signed(fmt(dir * r.error, 1))} ¢</small></button>`,
      )
      .join('');
    $('#chordInfo').textContent =
      uiText`Добавится нот · ${picked.size * notes.length}${exact() ? uiText(' · с поправками в центах') : ''}`;
    $('#form [type="submit"]').disabled = !picked.size;
  }
  $('#intervalList').onclick = (e) => {
    const b = e.target.closest('[data-ratio]');
    if (!b) return;
    const r = b.dataset.ratio;
    if (picked.has(r)) picked.delete(r);
    else if (picked.size === 8) return fail(uiText('Одновременно можно добавить восемь голосов'));
    else picked.add(r);
    show();
    listen();
  };
  $$('[data-chord]').forEach(
    (b) =>
      (b.onclick = () => {
        picked = new Set(groups[+b.dataset.chord][1]);
        show();
        listen();
      }),
  );
  $('#chordClear').onclick = () => {
    picked.clear();
    show();
    listen();
  };
  $('#chordMode').onchange =
    $('#chordDirection').onchange =
    $('#chordDest').onchange =
      () => {
        show();
        listen();
      };
  $('#chordListen').onclick = listen;
  whenPanelCloses(() => rpc('off', { token: 9803 }).catch(fail));
  show();
}

async function intonationPanel() {
  if (armed) finishRecord();
  await queue;
  if (playing) await transport('pause');
  const first = selNotes()[0];
  const base = revision;
  const tick = clamp(Math.round(first?.start ?? at), 0, tickTotal() - 1);
  const alsoMuted = !!first && (current().mute || (!current().solo && p.tracks.some((t) => t.solo)));
  let anchor = first?.id ?? null,
    answer = null,
    request = 0,
    selection = null,
    listening = 0;
  modal(
    uiText('Интонация аккорда · ') + gridName(),
    uiText`<div class="stack" id="chordLens">
    <div class="row intoneTools">
      <div class="actions">
        <button id="intonePrev" class="action" title="Предыдущая атака" aria-label="Предыдущая атака">${icon('left')}</button>
        <input id="intoneTick" type="number" min="0" max="${tickTotal() - 1}" value="${tick}" aria-label="Позиция в тиках">
        <button id="intoneNext" class="action" title="Следующая атака" aria-label="Следующая атака">${icon('right')}</button>
      </div>
      <small id="intoneTime"></small><span class="spacer"></span>
      <button class="action" id="intonePhrase">Настроить фразу</button>
      ${check('intoneMuted', uiText('Включая заглушённые'), alsoMuted)}
    </div>
    <div class="row intoneTools"><span>Опора</span><select id="intoneRoot" aria-label="Опорная нота"></select>
      <span class="spacer"></span><span>Поправка</span>
      <input id="intoneAmount" type="range" min="0" max="100" step="1" value="100" aria-label="Доля поправки">
      <b class="number" id="intonePercent">100%</b>
    </div>
    <div id="intoneTable">
      <div class="intoneRow"><small>Нота</small><small>Частота</small><small>Отношение</small><small>Ошибка</small><small title="Расчётное расхождение ближайших совпадающих гармоник">Разница</small><small>Поправка</small></div>
      <div id="intoneRows"></div>
    </div>
    <div class="stack tight">
      <small>Ошибка измерена от выбранного отношения с учётом октавы. Разница показывает расхождение расчётных гармоник. Знак «+» у ошибки означает, что голос выше цели.</small>
      <small id="intoneResult" aria-live="polite"></small>
    </div>
    <div class="row intoneTools">
      <button class="action big" id="intoneOriginal">${icon('play', 14)}Оригинал</button>
      <button class="action big" id="intoneTuned">${icon('play', 14)}С поправкой</button>
      <button id="intoneStop" class="big" aria-label="Остановить" title="Стоп">${icon('stop', 14)}</button>
      <span class="spacer"></span>
      <button id="intoneCancel" class="big">Отмена</button>
      <button id="intoneApply" class="primary big" disabled>Применить</button>
    </div>
  </div>`,
    824,
  );
  const panel = $('#chordLens'),
    position = $('#intoneTick'),
    amount = $('#intoneAmount'),
    rowsEl = $('#intoneRows');
  const query = () => ({
    revision: base,
    at: +position.value,
    anchor,
    targets: selection,
    strength: +amount.value / 100,
    include_muted: $('#intoneMuted').checked,
  });
  const signedCents = (v) => (Math.abs(v) < 0.005 ? '0 ¢' : (v > 0 ? '+' : '') + fmt(v, 2) + ' ¢');
  function valid() {
    if (revision !== base) {
      fail(uiText('Партитура обновлена. Откройте настройки аккорда заново'));
      return false;
    }
    if (!position.value || !position.checkValidity()) {
      fail(uiText('Укажите позицию в тиках в пределах проекта'));
      return false;
    }
    return true;
  }
  function mark(id) {
    clearTimeout(listening);
    if (!panel.isConnected) return;
    for (const key of ['#intoneOriginal', '#intoneTuned']) on(key, id === key);
  }
  function stop() {
    mark();
    rpc('off', { token: 9807 }).catch(fail);
  }
  async function refresh() {
    const n = ++request;
    $('#intoneApply').disabled = true;
    $('#intoneTuned').disabled = $('#intoneOriginal').disabled = true;
    if (!valid()) return;
    $('#dialogError').hidden = true;
    const r = await rpc('intonation', query());
    if (n !== request || !panel.isConnected || !dialog.open) return;
    answer = r;
    anchor = r.anchor;
    $('#intoneTime').textContent = timeAt(r.at) + uiText(' · тики');
    $('#intonePrev').disabled = r.previous === null;
    $('#intoneNext').disabled = r.next === null;
    $('#intoneRoot').innerHTML =
      r.voices
        .map((v) => opt(v.note, v.name + ' · ' + signed(v.step) + ' · ' + fmt(v.hz, 2) + uiText(' Гц'), v.anchor))
        .join('') || opt('', uiText('Пауза'));
    $('#intoneRoot').disabled = !r.voices.length;
    const y = rowsEl.scrollTop;
    rowsEl.innerHTML =
      r.voices
        .map(
          (
            v,
          ) => uiText`<div class="intoneRow" data-voice="${v.note}" style="--vc:${color(p.tracks.find((t) => t.id === v.track))}">
      <label class="check" title="${esc(v.name)} · нота #${v.note}">
      <input type="checkbox" ${v.selected ? 'checked' : ''} ${v.anchor ? 'disabled' : ''}>
      <span>${esc(v.name)}<small>${signed(v.step)} · ${v.anchor ? uiText('Опора') : '#' + v.note}${v.curved ? '  ∿' : ''}</small></span></label>
      <b>${fmt(v.hz, 2)} Гц</b>
      ${v.anchor ? '<span>1/1</span>' : uiText`<select aria-label="Отношение для ноты ${v.note}" title="Итоговое отношение ${v.frequency_ratio}">${tune.ratios.map((item) => opt(item.ratio, item.ratio, item.ratio === v.ratio)).join('')}</select>`}
      <b>${v.anchor ? '—' : signedCents(v.error_cents)}</b>
      <span>${v.anchor || v.partial_gap_hz === null ? '—' : fmt(v.partial_gap_hz, 2) + uiText(' Гц')}</span>
      <b class="adjustment" title="${v.corrected_hz ? fmt(v.corrected_hz, 3) + uiText(' Гц') : ''}">${v.anchor || !v.selected ? '—' : v.possible ? signedCents(v.correction_cents) : uiText('Вне сетки')}</b>
    </div>`,
        )
        .join('') || uiText('<p>Здесь пауза. Перейдите к соседним нотам кнопками со стрелками.</p>');
    rowsEl.scrollTop = y;
    $('#intoneResult').textContent = r.blocked
      ? uiText('За пределами возможностей строя — ') + r.blocked + uiText('. Уменьшите поправку или исключите эти ноты.')
      : r.voices.length === 1
        ? uiText('Здесь звучит только опорная нота.')
        : uiText('В прослушивании аккорд удерживается две секунды. Поправка сдвинет каждую отмеченную ноту целиком, сохранив её изгиб. Будет изменено нот — ') +
          r.changed +
          '.';
    $('#intoneApply').disabled = !r.changed || !!r.blocked;
    $('#intoneOriginal').disabled = !r.voices.length;
    $('#intoneTuned').disabled = !r.changed || !!r.blocked;
  }
  function reset() {
    anchor = null;
    selection = null;
    stop();
    return refresh();
  }
  position.onchange = reset;
  $('#intoneMuted').onchange = reset;
  $('#intonePrev').onclick = () => {
    position.value = answer.previous;
    reset();
  };
  $('#intoneNext').onclick = () => {
    position.value = answer.next;
    reset();
  };
  $('#intoneRoot').onchange = (e) => {
    anchor = +e.target.value;
    selection = null;
    stop();
    refresh();
  };
  amount.oninput = () => {
    $('#intonePercent').textContent = amount.value + '%';
    refresh();
  };
  rowsEl.onchange = (e) => {
    if (e.target.matches('select')) e.target.closest('[data-voice]').querySelector('input').checked = true;
    selection = $$('[data-voice]')
      .filter((r) => r.querySelector('input').checked)
      .map((r) => ({ note: +r.dataset.voice, ratio: r.querySelector('select').value }));
    stop();
    refresh();
  };
  async function hear(corrected) {
    if (!valid()) return;
    if (window.LADA_AUDIO) return fail(uiText('Аудиовыход недоступен'));
    await rpc('hearIntonation', { query: query(), corrected });
    if (!panel.isConnected) return;
    mark(corrected ? '#intoneTuned' : '#intoneOriginal');
    listening = setTimeout(() => mark(), 2000);
  }
  $('#intoneOriginal').onclick = () => hear(false);
  $('#intonePhrase').onclick = () => {
    stop();
    close();
    balancePanel();
  };
  $('#intoneTuned').onclick = () => hear(true);
  $('#intoneCancel').onclick = close;
  $('#intoneStop').onclick = stop;
  $('#intoneApply').onclick = async () => {
    if (!valid() || !answer?.edits.length) return;
    $('#intoneApply').disabled = true;
    await edit(uiText('Интонация аккорда'), answer.edits);
    if (panel.isConnected) close();
  };
  whenPanelCloses(stop);
  await refresh();
}

function drawPhrasing(canvas, report, accent) {
  const d = window.devicePixelRatio || 1,
    w = canvas.clientWidth,
    h = canvas.clientHeight;
  canvas.width = Math.round(w * d);
  canvas.height = Math.round(h * d);
  const c = canvas.getContext('2d');
  c.scale(d, d);
  c.fillStyle = '#181a1f';
  c.fillRect(0, 0, w, h);
  c.font = '10px "SF Mono",Menlo,monospace';
  c.textBaseline = 'middle';
  const x = (t) => 32 + ((w - 43) * (t - report.from)) / (report.end - report.from);
  const y = (v) => h - 12 - (v * (h - 25)) / 127;
  for (const v of [127, 96, 64, 32, 1]) {
    c.fillStyle = '#949aa6';
    c.fillText(v, 6, y(v));
    c.fillStyle = '#ffffff11';
    c.fillRect(32, y(v), w - 43, 1);
  }
  for (const side of [0, 1]) {
    for (const entry of report.rows) {
      const [start, duration, velocity] = entry[side],
        left = x(start),
        top = y(velocity),
        right = x(start + duration);
      c.fillStyle = side ? accent + '29' : '#8e96ad15';
      c.fillRect(left, top, 1, h - top - 11);
      c.fillStyle = side ? accent : '#8b94a8';
      c.fillRect(left, top - 1, Math.max(1, right - left - 1), side ? 3 : 2);
      c.fillRect(left, top - 2, 2, 5);
    }
  }
  if (report.to < report.end) {
    c.fillStyle = '#00000043';
    c.fillRect(x(report.to), 0, w - x(report.to), h);
    c.fillStyle = '#c7ccd5';
    c.fillRect(x(report.to), 0, 1, h);
  }
}

async function shapePanel() {
  if (armed) finishRecord();
  await queue;
  if (!current().notes.length) return toast(uiText('Добавьте ноты на выбранную дорожку'));
  if (playing) await transport('pause');
  const track = trackID,
    base = revision,
    accent = color(current()),
    ids = selected.size ? [...selected] : undefined;
  const presets = [
    [uiText('Нарастание'), [-22, 0, 14, 100, 0, 0], false],
    [uiText('Дуга'), [-12, 16, -14, 98, 8, 4], false],
    [uiText('Стаккато'), [0, 0, 0, 48, 0, 0], false],
    [uiText('Легато'), [0, 0, 0, 100, 0, 0], true],
    [uiText('Свободнее'), [0, 4, -3, 98, 24, 7], false],
    [uiText('Сброс'), [0, 0, 0, 100, 0, 0], false],
  ];
  const controls = [
    [uiText('Начало'), -60, 60, ''],
    [uiText('Середина'), -60, 60, ''],
    [uiText('Конец'), -60, 60, ''],
    [uiText('Длина'), 5, 200, '%'],
    [uiText('Сдвиг атаки'), 0, 120, tickText],
    [uiText('Разброс силы'), 0, 32, ''],
  ];
  let seed = 1,
    request = 0,
    timer,
    audioTimer,
    live = true,
    playingSide = '';
  form(
    uiText('Фразировка · ') + (ids ? uiText('выбрано ') + ids.length : uiText('вся дорожка')),
    uiText`<div class="stack tight" id="shapeControls">
    <div class="bendGroup">${presets.map(([name], i) => `<button class="action" type="button" data-shape="${i}">${name}</button>`).join('')}</div>
    <canvas id="shapeGraph" aria-label="Длина и сила нот до и после фразировки"></canvas>
    <div class="row"><small id="shapeReport">Проверяю фразу…</small><small>Серый · исходные ноты</small></div>
    </div>
    <div class="fields three">${controls
      .map(
        (
          [name, min, max],
          i,
        ) => `<label class="shapeControl"><span>${name}<output id="shapeVal${i}"></output></span>
       <input id="shapeCtrl${i}" aria-label="${name}" type="range" min="${min}" max="${max}" step="1"></label>`,
      )
      .join('')}</div>
    <div class="row">${check('shapeLegato', uiText('Длина до следующей атаки'), false)}
     <button id="shapeSeed" class="action" type="button">Вариант 1</button></div>
    <div class="row">
      <div class="bendGroup">
        <button id="shapeBefore" class="action withText" type="button">${icon('play', 14)}До</button>
        <button id="shapeAfter" class="action withText" type="button">${icon('play', 14)}После</button>
        <button id="shapeOff" class="action" type="button" title="Остановить" aria-label="Остановить">${icon('stop', 13)}</button>
        ${check('shapeMix', uiText('В миксе'), false)}
      </div>
      <small id="shapeTime"></small>
    </div>`,
    async () => {
      stop();
      await edit(uiText('Фразировка'), [{ op: 'shape', ...value() }]);
    },
    680,
  );
  const refs = controls.map((_, i) => $('#shapeCtrl' + i));
  const graph = $('#shapeGraph'),
    ok = $('#form [type="submit"]');
  const value = () => ({
    track,
    ids,
    dynamics: refs.slice(0, 3).map((e) => +e.value),
    gate: +refs[3].value / 100,
    legato: $('#shapeLegato').checked,
    timing: +refs[4].value,
    touch: +refs[5].value,
    seed,
  });
  function mark(side) {
    playingSide = side;
    if (!graph.isConnected) return;
    on('#shapeBefore', side === 'before');
    on('#shapeAfter', side === 'after');
  }
  function stop() {
    clearTimeout(audioTimer);
    mark('');
    rpc('off', { token: 9808 }).catch(fail);
  }
  async function refresh(play) {
    clearTimeout(timer);
    if (!live || !graph.isConnected) return;
    const seq = ++request;
    $('#dialogError').hidden = true;
    try {
      const data = await rpc('shapePreview', {
        revision: base,
        shape: value(),
        play,
        mix: $('#shapeMix').checked,
      });
      if (seq !== request || !live || !graph.isConnected) return;
      drawPhrasing(graph, data, accent);
      $('#shapeReport').textContent =
        uiText`Изменится ${data.changed} из ${data.total} · сила ${data.lowest}–${data.highest}`;
      $('#shapeTime').textContent = (data.to < data.end ? uiText('Первые ') : '') + fmt(data.seconds) + uiText(' с');
      ok.disabled = !data.changed;
      if (play) {
        clearTimeout(audioTimer);
        mark(play);
        audioTimer = setTimeout(() => mark(''), data.seconds * 1000 + 400);
      }
    } catch (error) {
      if (seq === request && live && graph.isConnected) {
        ok.disabled = true;
        fail(error);
      }
    }
  }
  function adjust(active = -1) {
    request++;
    clearTimeout(timer);
    ok.disabled = true;
    if (playingSide) stop();
    controls.forEach(([, , , unit], i) => {
      const n = +refs[i].value;
      $('#shapeVal' + i).textContent = typeof unit === 'function' ? unit(n) : (i < 3 ? signed(n) : n) + unit;
    });
    $$('#shapeControls [data-shape]').forEach((b, i) => b.classList.toggle('on', i === active));
    $('#shapeSeed').disabled = !(+refs[4].value || +refs[5].value);
    sliders();
    timer = setTimeout(() => refresh(), 65);
  }
  function preset(i) {
    const [, numbers, legato] = presets[i];
    refs.forEach((f, j) => (f.value = numbers[j]));
    $('#shapeLegato').checked = legato;
    adjust(i);
  }
  refs.forEach((e) => (e.oninput = () => adjust()));
  $('#shapeLegato').onchange = () => adjust();
  $('#shapeBefore').onclick = () => refresh('before');
  $('#shapeAfter').onclick = () => refresh('after');
  $('#shapeOff').onclick = () => {
    stop();
    refresh();
  };
  $('#shapeMix').onchange = () => {
    if (playingSide) refresh(playingSide);
  };
  $('#shapeSeed').onclick = () => {
    $('#shapeSeed').textContent = uiText('Вариант ') + ++seed;
    adjust();
  };
  $$('[data-shape]').forEach((b, i) => (b.onclick = () => preset(i)));
  dialog.addEventListener('close', function end() {
    if (dialog.open && graph.isConnected) return;
    dialog.removeEventListener('close', end);
    live = false;
    clearTimeout(timer);
    stop();
  });
  preset(1);
}
