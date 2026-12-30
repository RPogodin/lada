// Free pitch gestures use the current vertical projection, including the
// visible rows of a folded scale. Rust quantizes in musical coordinates.
function contourPitch(y) {
  if(ink.active)return rowAtCents(inkCents(y));
  const pos = clamp(topIndex + 0.5 - (y - TOP) / rowHeight, 0, rows.length - 1);
  const a = Math.floor(pos),
    b = Math.min(rows.length - 1, a + 1);
  return Math.round((rows[a] + (pos - a) * (rows[b] - rows[a])) * 1e5) / 1e5;
}
function contourY(s) {
  if(ink.active){
    const lo=Math.floor(s);
    return inkY(stepCents(lo)+(s-lo)*(stepCents(lo+1)-stepCents(lo)));
  }
  let lo = 0,
    hi = rows.length - 1;
  if (s <= rows[lo]) return yAt(rows[lo]) + rowHeight / 2;
  if (s >= rows[hi]) return yAt(rows[hi]) + rowHeight / 2;
  while (hi - lo > 1) {
    const m = (hi + lo) >> 1;
    if (rows[m] > s) hi = m;
    else lo = m;
  }
  return TOP + rowHeight * (topIndex + 0.5 - lo - (s - rows[lo]) / (rows[hi] - rows[lo]));
}
function drawGesture(line, ink) {
  if (!line?.length) return;
  ctx.save();
  ctx.beginPath();
  for (const [tick, s] of line) ctx.lineTo(xAt(tick), contourY(s));
  ctx.lineWidth = 5;
  ctx.strokeStyle = '#12191bd1';
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  ctx.stroke();
  ctx.lineWidth = 2.5;
  ctx.strokeStyle = ink;
  ctx.stroke();
  for (const [tick, s] of [line[0], line.at(-1)]) {
    ctx.fillStyle = ink;
    ctx.beginPath();
    ctx.arc(xAt(tick), contourY(s), 3.7, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.restore();
}
function contourPoints(note) {
  return withEnds(note.bend || []).map((b) => [
    note.start + b.at * note.duration,
    rowAtCents(stepCents(note.step) + (note.fine || 0) + b.cents),
  ]);
}
function startGesture(d) {
  d.kind = 'contour';
  const start = clamp(snap(d.originTick, 'floor'), 0, tickTotal() - 1);
  d.path = [[start, d.step]];
  d.anchor = start;
  d.pathOffset = d.originTick - start;
  d.channel = trackID;
  d.revision = revision;
  d.centerY = d.y - yAt(d.step) - rowHeight / 2;
  d.snapshot = selNotes().map((n) => n.id);
  preview(d.step);
  paint();
}
function moveGesture(d) {
  if (!d.moved) return;
  const x = clamp(Math.round(tickAt(d.x) - d.pathOffset), d.anchor + 1, tickTotal());
  const y = contourPitch(clamp(d.y - d.centerY, TOP, BOTTOM - 1));
  while (d.path.length > 1 && d.path.at(-1)[0] >= x) d.path.pop();
  if (d.path.length === 4096) d.path = d.path.filter((v, i) => !(i % 2));
  d.path.push([x, y]);
  $('#hover').textContent = uiText`${timeAt(x)}  ·  ${signed(fmt(y, 2))} шага  ·  ${fmt(toHz(y), 2)} Гц`;
}
function finishGesture(d) {
  if (!d.moved || d.path.length < 2) {
    toast(uiText('Проведите линию вправо по нотной сетке'));
    return paint();
  }
  const end = clamp(
    Math.max(d.anchor + (grid() === 1 ? 1 : grid()), snap(d.path.at(-1)[0])),
    d.anchor + 1,
    tickTotal(),
  );
  const scale = (end - d.anchor) / (d.path.at(-1)[0] - d.anchor);
  const points = [d.path[0]];
  for (const [t, y] of d.path.slice(1)) {
    const tick = d.anchor + Math.round((t - d.anchor) * scale);
    if (tick === d.anchor) continue;
    if (tick === points.at(-1)[0]) points.pop();
    points.push([tick, y]);
  }
  paint();
  contourPanel(d, points);
}

let contourPrefs = { mode: 'free', tolerance: 2, gate: 90, velocity: 96 };
async function contourPanel(d, initial) {
  if (armed) finishRecord();
  await queue;
  if (d.revision !== revision || d.channel !== trackID) return fail(uiText('Дорожка или партитура изменилась'));
  if (playing) await transport('pause');
  const rev = revision,
    id = trackID,
    source = current(),
    first = p.next_note;
  const from = initial[0][0],
    to = initial.at(-1)[0],
    height = initial.map((q) => q[1]);
  const margin = Math.max(2, Math.ceil((Math.max(...height) - Math.min(...height)) * 0.12));
  const lo = Math.max(-5 * p.edo, Math.floor(Math.min(...height)) - margin);
  const hi = Math.min(4 * p.edo, Math.ceil(Math.max(...height)) + margin);
  const validScale = p.scale.length > 0;
  let mode = !validScale && contourPrefs.mode === 'scale' ? 'notes' : contourPrefs.mode;
  const gridUnit = grid() === 1 ? 240 : grid();
  modal(
    uiText('Линия мелодии · ') + gridName(),
    uiText`
  <div id="sketchPanel" class="stack">
    <div class="row">
      <div id="sketchModes">
        ${[uiText('Глиссандо'), uiText('По ступеням'), uiText('По ладу')].map((name, i) => `<button class="action" data-sketch="${['free', 'notes', 'scale'][i]}" ${i === 2 && !validScale ? uiText('disabled title="Сначала выберите лад"') : ''}>${name}</button>`).join('')}
      </div>
      <span class="spacer"></span><small class="number">${timeAt(from)} — ${timeAt(to)}</small>
    </div>
    <div class="stack tight">
      <canvas id="sketchPlot" aria-label="Нарисованная линия и ноты результата"></canvas>
      <div class="row"><small>Проведите по графику, чтобы исправить часть линии</small>
        <span class="spacer"></span><span class="number" id="sketchCoord"></span>
        <button class="action" id="sketchUndo" disabled>${icon('undo', 14)}Штрих</button>
      </div>
    </div>
    <div class="row sketchFields">
      <label>Дорожка<select id="sketchDestination">
        ${opt('append', uiText('Текущая · ') + source.name)}
        ${p.tracks.length < 32 ? opt('layer', uiText('Копия тембра на новой')) : ''}
        ${d.snapshot.length ? opt('replace', uiText('Заменить выделение · ') + d.snapshot.length) : ''}
      </select></label>
      <label id="sketchUnitField">Шаг<select id="sketchUnit">${[...$('#grid').options]
        .filter((o) => +o.value !== 1)
        .map((o) => opt(o.value, o.label, +o.value === gridUnit))
        .join('')}</select></label>
      ${num('sketchGate', uiText('Длина, %'), contourPrefs.gate, 5, 100)}
      ${num('sketchTolerance', uiText('Допуск, ¢'), contourPrefs.tolerance, 0, 25, 0.5)}
      ${num('sketchVelocity', uiText('Сила'), contourPrefs.velocity, 1, 127)}
    </div>
    <small id="sketchInfo" role="status"></small>
    <div class="row">
      <button type="button" class="action" id="sketchSolo" disabled>${icon('play', 14)}Линия</button>
      <button type="button" class="action" id="sketchMix" disabled>${icon('play', 14)}В миксе</button>
      <button type="button" class="action" id="sketchStop" aria-label="Остановить">${icon('stop', 14)}</button>
      <span class="spacer"></span>
      <button type="button" class="action" id="sketchCopy" title="Скопировать аргументы edit с dry_run" disabled>${icon('plug', 14)}MCP</button>
      <button type="button" class="primary" id="sketchInsert" disabled>Вставить</button>
    </div>
  </div>`,
    760,
  );
  const sheet = $('#sketchPanel'),
    graph = $('#sketchPlot'),
    target = $('#sketchDestination');
  const insert = $('#sketchInsert'),
    solo = $('#sketchSolo'),
    mix = $('#sketchMix'),
    copy = $('#sketchCopy');
  const info = $('#sketchInfo'),
    undo = $('#sketchUndo'),
    coord = $('#sketchCoord');
  const live = () => dialog.open && sheet.isConnected;
  let points = initial,
    history = [],
    stroke = null,
    token = 0,
    timer,
    audioTimer,
    verified,
    playingNow = false,
    answer = null;
  function paintSketch() {
    if (!live()) return;
    const w = graph.clientWidth,
      h = graph.clientHeight,
      dpr = Math.min(2, window.devicePixelRatio || 1);
    if (!w || !h) return;
    const c = graph.getContext('2d');
    graph.width = Math.round(w * dpr);
    graph.height = Math.round(h * dpr);
    c.scale(dpr, dpr);
    const x = (t) => 68 + ((w - 82) * (t - from)) / (to - from),
      y = (s) => h - 18 - ((h - 39) * (s - lo)) / (hi - lo);
    c.fillStyle = '#181a1e';
    c.fillRect(0, 0, w, h);
    c.font = '11px "SF Mono",Menlo,monospace';
    c.textBaseline = 'middle';
    let prev = Infinity;
    for (let s = lo; s <= hi; s++) {
      const row = Math.round(y(s));
      if (prev - row < 18 && mod(s - p.tonic, p.edo)) continue;
      c.fillStyle = mod(s - p.tonic, p.edo) ? '#ffffff11' : '#87e3bf38';
      c.fillRect(63, row, w - 77, 1);
      if (prev - row < 17) continue;
      prev = row;
      c.fillStyle = inScale(s) ? '#bec8d2' : '#848e9c';
      c.fillText(spelled(s).name, 9, row, 50);
    }
    const bar = ppq * p.beats_per_bar,
      step = Math.max(1, Math.ceil((to - from) / ppq / 15)) * ppq;
    c.font = '10px "SF Mono",Menlo,monospace';
    c.textBaseline = 'top';
    for (let t = Math.ceil(from / step) * step; t < to; t += step) {
      c.fillStyle = t % bar === 0 ? '#ffffff2c' : '#ffffff0d';
      c.fillRect(Math.floor(x(t)), 16, 1, h - 25);
      c.fillStyle = '#8c95a3';
      c.fillText(1 + Math.floor(t / bar) + '.' + (1 + Math.floor((t % bar) / ppq)), x(t) + 3, 4);
    }
    function path(line, color, width) {
      c.strokeStyle = color;
      c.lineWidth = width;
      c.lineCap = 'round';
      c.lineJoin = 'round';
      c.beginPath();
      for (const [t, s] of line) c.lineTo(x(t), y(s));
      c.stroke();
    }
    const output = answer?.contour.notes;
    path(points, output ? '#f4c58e96' : '#f4c58e', mode === 'free' ? 6 : 2);
    if (output)
      for (const n of output) {
        const adjusted = contourPoints(n);
        path(adjusted, '#7be0bc', mode === 'free' ? 2.4 : 5);
        const [t, s] = adjusted[0];
        c.beginPath();
        c.arc(x(t), y(s), 3.7, 0, 2 * Math.PI);
        c.fillStyle = '#e2fff0';
        c.fill();
      }
  }
  function stop() {
    if (playingNow) rpc('off', { token: 9818 }).catch(fail);
    playingNow = false;
    clearTimeout(audioTimer);
    solo.classList.remove('on');
    mix.classList.remove('on');
  }
  function actions() {
    if (!live() || rev !== revision) throw Error(uiText('Партитура изменилась. Проведите линию заново'));
    if ($$('#sketchPanel input').some((i) => !i.parentElement.hidden && !i.checkValidity()))
      throw Error(uiText('Проверьте значения полей'));
    const edits = [];
    if (target.value === 'replace') edits.push({ op: 'delete', track: id, ids: d.snapshot });
    const layer = target.value === 'layer';
    if (layer) edits.push({ op: 'clone_track', track: id, empty: true });
    const controls =
      mode === 'free'
        ? { tolerance: +$('#sketchTolerance').value }
        : { unit: +$('#sketchUnit').value, scale: mode === 'scale', gate: +$('#sketchGate').value / 100 };
    edits.push({
      op: 'contour',
      track: layer ? p.next_track : id,
      points,
      velocity: +$('#sketchVelocity').value,
      ...controls,
    });
    return edits;
  }
  function invalidate() {
    token++;
    stop();
    clearTimeout(timer);
    verified = answer = null;
    solo.disabled = mix.disabled = copy.disabled = insert.disabled = true;
  }
  function previewLine() {
    invalidate();
    const serial = token;
    for (const button of $$('[data-sketch]')) {
      const on = mode === button.dataset.sketch;
      button.classList.toggle('on', on);
      button.setAttribute('aria-pressed', String(on));
    }
    $('#sketchUnitField').hidden = $('#sketchGate').parentElement.hidden = mode === 'free';
    $('#sketchTolerance').parentElement.hidden = mode !== 'free';
    insert.textContent = target.value === 'replace' ? uiText('Заменить') : uiText('Вставить');
    info.textContent = uiText('Подбираю ноты…');
    info.classList.remove('problem');
    paintSketch();
    timer = setTimeout(async () => {
      if (!live() || token !== serial) return;
      try {
        const edits = actions();
        const result = await rpc('typePhrase', { revision: rev, edits });
        if (!live() || serial !== token || rev !== revision) return;
        verified = edits;
        answer = result;
        solo.disabled = copy.disabled = insert.disabled = false;
        mix.disabled = !result.audible;
        const count = result.notes.length;
        const detail = mode === 'free' && count > 1 ? uiText(' · с повторной атакой на стыках') : '';
        const shorten = to > result.preview_to ? uiText(' · слушать до 45 с') : '';
        info.textContent = uiText`Нот ${count} · ${fmt(result.seconds, 2)} с · отклонение от линии до ${fmt(result.contour.max_error_cents, 2)} ¢${detail}${shorten}`;
        paintSketch();
      } catch (error) {
        if (!live() || serial !== token) return;
        info.textContent = String(error?.message || error);
        info.classList.add('problem');
      }
    }, 45);
  }
  async function play(which) {
    if (!verified || window.LADA_AUDIO) return;
    stop();
    playingNow = true;
    const serial = token;
    const r = await rpc('typePhrase', { revision: rev, edits: verified, listen: which });
    if (serial !== token || !live() || !playingNow) return;
    (which === 'solo' ? solo : mix).classList.add('on');
    audioTimer = setTimeout(stop, 1000 * r.preview_seconds + 100);
  }
  function coordinate(e) {
    const rect = graph.getBoundingClientRect();
    const u = clamp((e.clientX - rect.left - 68) / (rect.width - 82), 0, 1);
    const v = clamp((rect.height - 18 - (e.clientY - rect.top)) / (rect.height - 39), 0, 1);
    const t = from + Math.round(u * (to - from));
    const s = Math.round((lo + (hi - lo) * v) * 1e5) / 1e5;
    coord.textContent = uiText`${timeAt(t)} · ${fmt(toHz(s), 1)} Гц`;
    return [t, s];
  }
  function touch(e) {
    const sample = coordinate(e);
    if (!stroke || stroke.id !== e.pointerId) return;
    const a = sample[0],
      b = stroke.last ?? a;
    const keep = points.filter(([t]) => t < Math.min(a, b) || t > Math.max(a, b) || (t === b && a !== b));
    points = [...keep, sample].sort(([x], [y]) => x - y);
    if (points.length > 4096) points = points.filter((_, i) => !(i % 2) || i === points.length - 1);
    stroke.last = a;
    paintSketch();
  }
  graph.onpointerdown = (e) => {
    if (e.button !== 0 || stroke) return;
    e.preventDefault();
    graph.setPointerCapture(e.pointerId);
    stroke = { id: e.pointerId, prior: points };
    invalidate();
    info.textContent = uiText('Исправление линии');
    touch(e);
  };
  graph.onpointermove = touch;
  graph.onpointerleave = () => (coord.textContent = '');
  graph.onpointerup = (e) => {
    if (stroke?.id !== e.pointerId) return;
    touch(e);
    history.push(stroke.prior);
    if (history.length > 48) history.shift();
    stroke = null;
    undo.disabled = false;
    previewLine();
  };
  graph.onlostpointercapture = graph.onpointercancel = (e) => {
    if (stroke?.id !== e.pointerId) return;
    points = stroke.prior;
    stroke = null;
    previewLine();
  };
  undo.onclick = () => {
    if (!history.length) return;
    points = history.pop();
    undo.disabled = !history.length;
    previewLine();
  };
  for (const button of $$('[data-sketch]'))
    button.onclick = () => {
      mode = button.dataset.sketch;
      previewLine();
    };
  for (const el of $$('#sketchPanel input, #sketchPanel select')) el.oninput = previewLine;
  solo.onclick = () => play('solo');
  mix.onclick = () => play('mix');
  $('#sketchStop').onclick = stop;
  copy.onclick = async () => {
    if (!verified || rev !== revision) return;
    const text = JSON.stringify({ revision: rev, edits: verified, dry_run: true });
    if (text.length > 65536) return fail(uiText('Сократите линию для буфера обмена'));
    if (await rpc('copySetup', { text })) toast(uiText('Скопирована команда edit для проверки'));
    else fail(uiText('Не удалось скопировать команду'));
  };
  insert.onclick = async () => {
    const edits = verified;
    if (!edits || insert.disabled) return;
    if (rev !== revision) return fail(uiText('Партитура изменилась'));
    stop();
    insert.disabled = true;
    await enqueue(async () => {
      if (!live() || edits !== verified) return;
      const fresh = await rpc('edit', { revision: rev, label: uiText('Линия мелодии'), edits });
      if (live()) {
        contourPrefs = {
          mode,
          tolerance: +$('#sketchTolerance').value,
          gate: +$('#sketchGate').value,
          velocity: +$('#sketchVelocity').value,
        };
        close();
      }
      applyState(fresh);
      selectTrack(edits.at(-1).track);
      select(
        current()
          .notes.filter((n) => n.id >= first)
          .map((n) => n.id),
      );
      paint();
    });
  };
  sheet.onkeydown = (e) => {
    if (e.code === 'Enter' && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      insert.click();
    }
  };
  window.addEventListener('resize', paintSketch);
  whenPanelCloses(() => {
    window.removeEventListener('resize', paintSketch);
    invalidate();
  });
  previewLine();
}
