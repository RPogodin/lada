// Optional underlay. The scoring and chord audition live in Rust. Rebuild
// one offscreen layer per viewport, never recompute it on every playhead tick.
const intervalGuide = {
  open: false,
  listen: false,
  pin: null,
  edo: null,
  timer: null,
  choices: '',
  key: null,
  packet: null,
  busy: false,
  pending: null,
  layer: null,
  x: null,
  y: null,
  status: '',
};

function listenIntervals(yes) {
  intervalGuide.listen = yes;
  on('#intervalListen', yes);
  $('#intervalListen').setAttribute('aria-pressed', String(yes));
  if (!yes) rpc('off', { token: 9820 }).catch(fail);
  roll.focus();
  updateIntervalInfo();
}
function toggleIntervals() {
  const g = intervalGuide;
  g.open = !g.open;
  if (g.listen) listenIntervals(false);
  g.key = g.pending = g.packet = g.layer = null;
  clearTimeout(g.timer);
  $('#editor').classList.toggle('hasIntervals', g.open);
  $('#intervalBar').hidden = !g.open;
  on('#intervals', g.open);
  $('#intervals').setAttribute('aria-pressed', String(g.open));
  if (g.open) {
    refreshIntervalMenu();
    if (!$('#intervalSource').value || (p.tracks.length === 1 && $('#intervalSource').value === 'others'))
      $('#intervalSource').value = p.tracks.length === 1 ? 'tonic' : 'others';
    updateIntervalInfo();
  }
  roll.focus();
  paint();
}

function refreshIntervalMenu() {
  const g = intervalGuide,
    source = $('#intervalSource');
  if (g.edo !== p.edo) {
    g.edo = p.edo;
    g.pin = null;
  }
  $('#intervalPin').disabled = !selected.size;
  if (g.choices === revision + '-' + g.pin) return;
  g.choices = revision + '-' + g.pin;
  const prev = source.value;
  source.innerHTML =
    opt('others', uiText('Остальные партии')) +
    opt('tonic', uiText('Тоника · ') + spelled(p.tonic).name) +
    (g.pin === null ? '' : opt('pinned', uiText('Опора · ') + spelled(g.pin).name)) +
    p.tracks.map((t, i) => opt('t' + t.id, i + 1 + ' · ' + t.name + (t.mute ? ' (M)' : ''))).join('');
  source.value = prev;
  if (!source.value) source.value = p.tracks.length === 1 ? 'tonic' : 'others';
}

function intervalParams() {
  const v = $('#intervalSource').value;
  const fixed = v === 'tonic' ? p.tonic : v === 'pinned' ? intervalGuide.pin : null;
  const result = { revision, track: trackID, prime: +$('#intervalPrime').value };
  if (fixed !== null) result.reference_step = fixed;
  else if (v.startsWith('t')) {
    result.anchor_track = Number(v.slice(1));
    // A specifically chosen part serves as a temporary solo reference.
    result.include_muted = true;
  }
  return result;
}

function bindIntervals() {
  $('#intervalClose').onclick = toggleIntervals;
  $('#intervalPin').onclick = () => {
    const n = selNotes()[0];
    if (!n) return;
    intervalGuide.pin = n.step;
    refreshIntervalMenu();
    $('#intervalSource').value = 'pinned';
    roll.focus();
    paint();
  };
  $('#intervalListen').onclick = () => listenIntervals(!intervalGuide.listen);
  for (const id of ['intervalSource', 'intervalPrime'])
    $('#' + id).onchange = () => {
      roll.focus();
      paint();
    };
}
function intervalAt(x) {
  const columns = intervalGuide.packet?.columns;
  if (!columns || x == null || x < KEYS || x >= W - 9) return null;
  const tick = Math.floor(tickAt(x));
  let lo = 0,
    hi = columns.length;
  while (lo < hi) {
    const i = (lo + hi) >>> 1;
    if (columns[i].tick <= tick) lo = i + 1;
    else hi = i;
  }
  return columns[lo - 1] ?? null;
}
function intervalView() {
  const g = intervalGuide;
  if (!g.open) return null;
  const col = g.y >= TOP && g.y < BOTTOM ? intervalAt(g.x) : null;
  return {
    ...intervalParams(),
    sampled: g.packet?.sampled ?? null,
    unit: g.packet?.unit ?? null,
    listen: g.listen,
    hover: col ? { at: col.tick, step: stepAt(g.y) } : null,
  };
}
function updateIntervalInfo(x = null, y = null) {
  const g = intervalGuide;
  if (!g.open) return;
  g.x = x;
  g.y = y;
  const label = $('#intervalInfo');
  const col = y >= TOP && y < BOTTOM ? intervalAt(x) : null;
  const step = col ? stepAt(y) : null;
  const entry = col?.rows.find((r) => r[0] === step);
  let caption = '',
    detail = '';
  if (entry) {
    const [, score, n, a, b, cents, near] = entry;
    const source = n ? '#' + n : uiText('опора');
    caption = `${spelled(step).name}　${a}/${b}　${signed(fmt(cents, 2))} ¢　· ${source}`;
    if (near !== null) caption += uiText('　· близко');
    if (W > 810) caption += `　· ${score}/100`;
    if (W > 1040) caption += uiText`　· тик ${col.tick}`;
    detail = uiText`Шаг ${signed(step)} · тик ${col.tick} · ${score}/100 · голосов ${col.voices}`;
    if (near !== null) detail += near ? uiText(' · рядом #') + near : uiText(' · рядом опора');
  } else if (col) caption = uiText('Пауза в опорной партии');
  else if (g.status) caption = g.status;
  else if (g.listen)
    caption =
      W < 900
        ? uiText('Щелчок · слушать　Esc · правка')
        : uiText('Щёлкните по сетке, чтобы услышать созвучие. Esc для правки');
  else if (g.packet?.sampled) caption = uiText('Приблизьте для точных границ');
  else
    caption =
      W < 900 ? uiText('Мятный · дробь　Янтарный · рядом') : uiText('Мятный · близко к дроби　　 Янтарный · соседняя высота');
  if (label.textContent !== caption) label.textContent = caption;
  label.title =
    detail ||
    uiText('Чем ярче полоса, тем ближе ступень к простым отношениям частот. Янтарным отмечено расстояние от 3 до 40 центов. Попробуйте ⌥ и щелчок по свободному месту карандашом.');
  label.classList.toggle('match', !!entry && entry[6] === null);
  label.classList.toggle('near', !!entry && entry[6] !== null);
}

function hearInterval(x, step) {
  const col = intervalAt(x);
  const point = col?.tick ?? clamp(Math.floor(tickAt(x)), 0, tickTotal() - 1);
  rpc('intervalHear', { ...intervalParams(), at: point, steps: [step] }).catch(fail);
}
function intervalLayer(packet) {
  const layer = document.createElement('canvas'),
    factor = window.devicePixelRatio || 1;
  layer.width = Math.round(viewWidth() * factor);
  layer.height = Math.round((BOTTOM - TOP) * factor);
  const brush = layer.getContext('2d');
  brush.setTransform(factor, 0, 0, factor, 0, 0);
  // Merge visually identical neighbours. This avoids bright hairlines at
  // subpixel boundaries and keeps long sustained intervals easy to follow.
  const beams = new Map();
  function finish(beam, end) {
    if (!beam || end <= beam.x) return;
    const height=ink.active ? clamp(inkH()*1200/ink.range/p.edo,5,21) : rowHeight;
    const y = yAt(beam.step) - TOP+(rowHeight-height)/2;
    const opacity = beam.amber ? 0.22 : 0.034 * beam.strength;
    brush.fillStyle = beam.amber ? 'rgba(246,175,88,.19)' : `rgba(70,199,160,${opacity})`;
    brush.fillRect(beam.x, y + 1, end - beam.x, height - 2);
    if (beam.amber || beam.strength >= 6) {
      brush.fillStyle = beam.amber ? 'rgba(255,198,120,.58)' : 'rgba(125,233,193,.38)';
      brush.fillRect(beam.x, y + height - 3, end - beam.x, 1);
    }
  }
  for (const column of packet.columns) {
    const x = Math.round(xAt(column.tick) - KEYS);
    if (!column.rows.length) {
      for (const b of beams.values()) finish(b, x);
      beams.clear();
      continue;
    }
    for (const [step, score, , , , , near] of column.rows) {
      const amber = near !== null;
      const strength = amber ? 1 : Math.max(0, Math.round((score - 15) * 0.096));
      const prev = beams.get(step);
      if (prev && prev.strength === strength && prev.amber === amber) continue;
      if (prev) finish(prev, x);
      if (!strength) beams.delete(step);
      else beams.set(step, { x, step, strength, amber });
    }
  }
  for (const b of beams.values()) finish(b, viewWidth());
  return layer;
}

async function requestIntervals() {
  const g = intervalGuide;
  if (g.busy || !g.open || !g.pending) return;
  const { key, query } = g.pending;
  g.pending = null;
  g.busy = true;
  try {
    const result = await rpc('intervalMap', query);
    if (!g.open || g.key !== key || result.revision !== revision) return;
    g.packet = result;
    g.layer = intervalLayer(result);
    g.status = result.columns.some((c) => c.voices) ? '' : uiText('Пауза · выберите другую опору');
    updateIntervalInfo(g.x, g.y);
    paint();
  } catch (e) {
    if (g.open && g.key === key) {
      g.status = e.message || String(e);
      updateIntervalInfo();
    }
  } finally {
    g.busy = false;
    if (g.pending) {
      clearTimeout(g.timer);
      g.timer = setTimeout(requestIntervals, 20);
    }
  }
}
function drawIntervals() {
  const g = intervalGuide;
  if (!g.open || viewWidth() < 1 || BOTTOM <= TOP || !rows.length) return;
  refreshIntervalMenu();
  const steps = ink.active ? inkRows(Math.max(5,inkH()/120)) : rows.slice(Math.max(0, topIndex - pSteps() + 1), topIndex + 1);
  if(!steps.length || (ink.active && ink.tween))return;
  const params = intervalParams();
  const unit = Math.max(1, Math.min(noteLen(), ppq / 4));
  const key = [
    W,
    H,
    BOTTOM,
    TOP,
    KEYS,
    rowHeight,
    ink.active ? [ink.range,ink.center,inkDX(),inkDY()] : null,
    window.devicePixelRatio,
    scrollXTick,
    span,
    unit,
    JSON.stringify(params),
    steps.join(),
  ].join('/');
  if (key !== g.key) {
    g.packet = g.layer = null;
    g.key = key;
    g.status = uiText('Расчёт интервалов…');
    updateIntervalInfo(g.x, g.y);
    g.pending = {
      key,
      query: {
        ...params,
        steps,
        unit,
        at: Math.max(0, Math.floor(scrollXTick)),
        to: Math.min(tickTotal(), Math.ceil(scrollXTick + span)),
      },
    };
    clearTimeout(g.timer);
    g.timer = setTimeout(requestIntervals, 28);
  }
  if (g.layer) ctx.drawImage(g.layer, KEYS, TOP, viewWidth(), BOTTOM - TOP);
}
