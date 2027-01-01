// Continuous track envelopes share the timeline and snap grid with velocity.
let lowerLane = 'velocity';
const laneLabels = { velocity: uiText('Сила'), expression: uiText('Динамика'), pan: uiText('Панорама') };
const lanePoints = () => current().automation?.[lowerLane] ?? [];
const laneTitle = () => laneLabels[lowerLane];
const laneBase = () => (lowerLane === 'pan' ? 0 : 1);
const laneY = (v) => END - 10 - (VEL - 20) * (lowerLane === 'pan' ? (v + 1) * 0.5 : v);
const laneLabel = (v) =>
  lowerLane === 'pan'
    ? Math.abs(v) < 0.005
      ? uiText('Центр')
      : (v > 0 ? uiText('П ') : uiText('Л ')) + Math.round(Math.abs(v) * 100) + '%'
    : Math.round(v * 100) + '%';
function laneValue(points, tick) {
  let a = 0,
    b = points.length;
  while (a < b) {
    const m = (a + b) >> 1;
    if (points[m].tick <= tick) a = m + 1;
    else b = m;
  }
  const left = points[a - 1] ?? { tick: 0, value: laneBase() },
    right = points[a];
  return right
    ? left.value + ((right.value - left.value) * (tick - left.tick)) / (right.tick - left.tick)
    : left.value;
}
function laneHeader(accent) {
  const vel = lowerLane === 'velocity',
    pan = lowerLane === 'pan';
  label(laneTitle() + ' ▾', 10, BOTTOM + 16, vel ? '#d7dbe1' : accent, '500 12px -apple-system,sans-serif', 'left', KEYS - (vel ? 36 : 16));
  if (VEL < 48) return;
  if (vel) {
    label('127', KEYS - 9, BOTTOM + 16, '#8e95a1', fs(10), 'right');
    label('1', KEYS - 9, END - 10, '#8e95a1', fs(10), 'right');
    const cnt = (current().automation?.pan?.length ?? 0) + (current().automation?.expression?.length ?? 0);
    if (cnt && VEL > 62) label(uiText('Линии · ') + cnt, 10, BOTTOM + 38, accent, fs(10));
    if (VEL >= 72) label('64', KEYS - 9, END - VEL / 2, '#8e95a1', fs(10), 'right');
  } else {
    label(pan ? uiText('П') : '100%', KEYS - 9, BOTTOM + 33, '#a4abb8', fs(10), 'right');
    label(pan ? uiText('Л') : '0%', KEYS - 9, END - 11, '#a4abb8', fs(10), 'right');
    if (VEL > 58) label('⇧A', 10, END - 12, '#9ca7b5', fs(10));
  }
}
function drawLane(accent) {
  const points = drag?.kind === 'automation' ? drag.nodes : lanePoints(),
    lo = scrollXTick,
    hi = Math.min(tickTotal(), lo + span),
    base = laneY(0);
  box(KEYS, base, viewWidth(), 1, '#646b7777');
  const first = laneY(laneValue(points, lo)),
    last = laneY(laneValue(points, hi));
  ctx.beginPath();
  ctx.moveTo(KEYS, first);
  let nearest = -Infinity;
  for (const pt of points) {
    if (pt.tick > hi) break;
    if (pt.tick >= lo) ctx.lineTo(xAt(pt.tick), laneY(pt.value));
  }
  ctx.lineTo(xAt(hi), last);
  ctx.strokeStyle = accent;
  ctx.lineWidth = 1.8;
  ctx.stroke();
  ctx.lineTo(xAt(hi), base);
  ctx.lineTo(KEYS, base);
  ctx.closePath();
  ctx.fillStyle = accent + '18';
  ctx.fill();
  for (const pt of points) {
    if (pt.tick > hi) break;
    if (pt.tick < lo) continue;
    const x = clamp(xAt(pt.tick), KEYS + 3, W - 6),
      y = laneY(pt.value);
    const hot = (drag?.kind === 'automation' && pt === drag.moving) ||
      (!drag && rollPreview?.node === pt);
    if (!hot && x - nearest < 5) continue;
    nearest = x;
    ctx.beginPath();
    ctx.arc(x, y, hot ? 5 : 4, 0, Math.PI * 2);
    ctx.fillStyle = hot ? 'white' : accent;
    ctx.fill();
    ctx.strokeStyle = '#15171a';
    ctx.lineWidth = 1.5;
    ctx.stroke();
    if (hot && !drag && VEL > 50) {
      ctx.save();
      ctx.translate(KEYS, BOTTOM);
      plotReadout(ctx, viewWidth(), VEL, x - KEYS, y - BOTTOM,
        timeAt(pt.tick) + ' · ' + laneLabel(pt.value), accent);
      ctx.restore();
    }
  }
  if (!points.length && VEL > 46)
    label(
      uiText('Щелчок добавляет точку. Правый щелчок удаляет.'),
      KEYS + 16,
      BOTTOM + VEL * (lowerLane === 'pan' ? 0.76 : 0.53),
      '#a4abb8',
      '12px -apple-system,sans-serif',
    );
}
function pickLane(lane) {
  lowerLane = lane;
  rollPreview = null;
  $('#hover').textContent = '';
  roll.focus();
  paint();
}
function laneMenu() {
  const entries = ['velocity', 'expression', 'pan'].map((l) => [
    l === lowerLane ? 'check' : l === 'velocity' ? 'chart' : 'curve',
    laneLabels[l],
    l === 'velocity' ? uiText('По нотам') : l === 'expression' ? uiText('Громкость по времени') : uiText('Смещение'),
    () => pickLane(l),
  ]);
  if (lowerLane !== 'velocity') {
    const pan = lowerLane === 'pan';
    const chosen = selNotes(),
      from = chosen.length ? Math.min(...chosen.map((n) => n.start)) : p.loop_start,
      to = chosen.length ? Math.max(...chosen.map((n) => n.start + n.duration)) : p.loop_end;
    const range = chosen.length ? uiText('Выделение') : uiText('Петля');
    function ramp(values) {
      const simple = values.length === 3 && to - from < 2 ? [values[0], values[2]] : values;
      const points = simple.map((value, i) => ({
        tick: from + Math.round((i * (to - from)) / (simple.length - 1)),
        value,
      }));
      edit(laneTitle(), [{ op: 'automation', track: trackID, lane: lowerLane, from, to, points }]);
    }
    entries.push(
      null,
      ['steps', pan ? uiText('Слева направо') : uiText('Нарастание'), range, () => ramp(pan ? [-0.8, 0.8] : [0.22, 1])],
      ['steps', pan ? uiText('Справа налево') : uiText('Затухание'), range, () => ramp(pan ? [0.8, -0.8] : [1, 0])],
      ['curve', pan ? uiText('Уход и возврат') : uiText('Волна'), range, () => ramp(pan ? [0, 0.86, 0] : [0.45, 1, 0.45])],
      [
        'trash',
        uiText('Убрать линию'),
        uiText('Вся дорожка'),
        () => edit(uiText('Сброс линии'), [{ op: 'automation', track: trackID, lane: lowerLane, points: [] }]),
        !lanePoints().length,
      ],
    );
  }
  menu(uiText('Под сеткой · ⇧A'), entries, 440);
}
function nearControl(x, y) {
  let nearest = null,
    distance = 11;
  for (const pt of lanePoints()) {
    const stepX = xAt(pt.tick);
    if (stepX > x + 12) break;
    const d = Math.hypot(stepX - x, laneY(pt.value) - y);
    if (d < distance) {
      nearest = pt;
      distance = d;
    }
  }
  return nearest;
}
function startControl(d, e) {
  d.kind = 'automation';
  d.channel = trackID;
  d.lane = lowerLane;
  const close = nearControl(d.x, d.y);
  d.originNode = close;
  d.erase = e.button === 2 || tool === 'erase';
  d.nodes = lanePoints().filter((pt) => pt !== close);
  if (d.erase) {
    d.changed = !!close;
    paint();
    return;
  }
  if (close) {
    d.moving = { ...close };
    d.nodes.push(d.moving);
    d.nodes.sort((a, b) => a.tick - b.tick);
  } else moveControl(d, e);
  paint();
}
function moveControl(d, e) {
  if (d.erase) return;
  if (d.moving && !d.moved) return;
  const tick = clamp(e.altKey ? Math.round(tickAt(d.x)) : snap(tickAt(d.x)), 0, tickTotal());
  const unit = clamp((END - 10 - d.y) / (VEL - 20), 0, 1);
  let value = Math.round((lowerLane === 'pan' ? 2 * unit - 1 : unit) * 100) / 100;
  if (lowerLane === 'pan' && Math.abs(value) < 0.035) value = 0;
  d.moving = { tick, value };
  d.nodes = lanePoints().filter((pt) => pt !== d.originNode && pt.tick !== tick);
  d.nodes.push(d.moving);
  d.nodes.sort((a, b) => a.tick - b.tick);
  d.changed = true;
  showRollHint(d.x, d.y, timeAt(tick) + ' · ' + laneLabel(value));
}
