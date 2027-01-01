// Time and pitch share the same stroke geometry in both camera positions.
function inkBackdrop(t, accent, heldSteps) {
  const x = KEYS,
    w = viewWidth(),
    y = TOP;
  box(0, TOP, W, BOTTOM - TOP, '#14171c');
  box(0, TOP, x, BOTTOM - TOP, '#1d2027');
  label('Hz', 10, TOP / 2, '#b3bdc7', fs(11));
  label(
    { pitch: '¢', ratio: 'x:y', input: '⌨', degree: 'Δ', spelling: 'A4' }[keyboardMode] + ' ▾',
    x - 9,
    TOP / 2,
    '#b3bdc7',
    fs(11),
    'right',
  );
  crop(0, TOP, W - 9, BOTTOM - TOP);
  box(x, y, w, inkH(), '#171b21');
  const top = ink.center + ink.range / 2,
    bottom = top - ink.range;
  const drawStep = (s, c, custom = false) => {
    const at = inkY(c);
    const root = !custom && mod(s - p.tonic, p.edo) === 0;
    const active = !custom && (heldSteps.has(s) || hoverStep === s);
    const inKey = !custom && p.scale.length && inScale(s);
    if (active) box(0, at - 8, x, 16, accent + '32');
    if (ink.showY) {
      const col = root ? accent + '51' : inKey ? accent + '21' : custom ? '#aebbcc13' : '#aebbcc1b';
      if (inKey && !root && (inkH() * 1200) / p.edo / ink.range > 18) box(x, at - 3, w, 6, accent + '06');
      line(x, at, x + w, at, active ? accent + '70' : col);
    }
    line(x - 6, at, x, at, active || root ? accent : '#656e78');
    return { s, c, at, root, active, inKey, custom };
  };
  const labels = [];
  if (ink.spacing && !fiveGuide) {
    let unit = ink.spacing;
    while ((unit * inkH()) / ink.range < 5) unit *= 2;
    for (let i = Math.ceil(bottom / unit); i <= top / unit; i++) {
      const c = i * unit;
      labels.push(drawStep(nearestRow(c), c, Math.abs(stepCents(nearestRow(c)) - c) > 0.005));
    }
  } else {
    for (const s of inkRows(4)) labels.push(drawStep(s, stepCents(s)));
  }
  // With a microscope view, keep a calibrated ruler even between two steps.
  if (labels.length < 3) {
    const unit =
      [0.1, 0.2, 0.5, 1, 2, 5, 10, 20, 50, 100, 200, 500].find((v) => (v * inkH()) / ink.range >= 21) || 1000;
    for (let i = Math.ceil(bottom / unit); i <= top / unit; i++) {
      const c = i * unit;
      labels.push(drawStep(nearestRow(c), c, true));
    }
  }
  const visible = [];
  const weight = (r) => (r.active ? 8 : r.root ? 4 : r.inKey ? 3 : r.custom ? 1 : 2);
  for (const r of labels.sort((a, b) => weight(b) - weight(a))) {
    const { s, c, at, root, active, inKey, custom } = r;
    if (at < y + 6 || at > BOTTOM - 6 || visible.some((prev) => Math.abs(prev - at) < 16)) continue;
    visible.push(at);
    const hz = toHz(0, c),
      key = pitch(0, c);
    const text = custom
      ? signed(fmt(c - stepCents(s), ink.range < 30 ? 1 : 0)) + '¢'
      : keyboardMode === 'spelling'
        ? spelled(s).name
        : keyboardMode === 'ratio'
          ? intervalName(s).nearest?.ratio || signed(s)
          : keyboardMode === 'degree'
            ? String(mod(s - p.tonic, p.edo) + 1)
            : keyboardMode === 'input'
              ? pianoCodes[inputRows.indexOf(s) - firstInputRow()]?.replace('Key', '') || signed(s)
              : key.name + (key.cents ? ' ' + signed(key.cents) : '');
    const tint = active || root ? accent : inKey ? '#d2dedc' : '#acb5c3';
    label(fmt(hz, hz >= 1000 ? 0 : 1), 8, at, tint, fs(10), 'left', x * 0.43);
    label(text, x - 10, at, tint, fs(10), 'right', x * 0.43);
  }
  ctx.restore();
}
function inkDot(x, y, r, fill, border) {
  ctx.beginPath();
  ctx.arc(x, y, r, 0, Math.PI * 2);
  ctx.fillStyle = fill;
  ctx.fill();
  if (border) {
    ctx.lineWidth = 1.3;
    ctx.strokeStyle = border;
    ctx.stroke();
  }
}
function inkTrace(path, base, color, width) {
  ctx.beginPath();
  for (const pt of path) ctx.lineTo(base ? pt.bx : pt.x, base ? pt.by : pt.y);
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  ctx.stroke();
}
function inkStrokePoints(n) {
  const keys = new Set([0, 1]);
  for (const b of n.bend || []) keys.add(b.at);
  if (ink.face) for (const b of n.modulation?.[ink.face] || []) keys.add(b.at);
  for (const b of n.modulation?.level || []) keys.add(b.at);
  const pixels = (n.duration * viewWidth()) / span;
  if (pixels > 12) for (const k of [0.04, 0.18, 0.78, 0.96]) keys.add(k);
  return [...keys]
    .sort((a, b) => a - b)
    .map((at) => {
      const pt = inkProjected(n.start + n.duration * at, inkAt(n, at), inkZAt(n, at));
      const level = inkZAt(n, at, 'level') / 127;
      const taper = Math.min(1, 0.27 + at * 7, 0.16 + (1 - at) * 5);
      pt.width = 1.15 + taper * (1 + (4 * n.velocity) / 127) * (0.22 + 0.78 * level);
      return pt;
    });
}
function inkRibbon(path, tint, sel, ghost = false, live = false) {
  const a = path[0],
    b = path.at(-1);
  ctx.save();
  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';
  if (ghost) ctx.globalAlpha = 0.27;
  if (ink.tilt > 0 && !ghost) reliefRidge(path,tint,sel);
  if (!ghost) inkTrace(path, false, '#0e111779', 6);
  // A small taper indicates direction. Only the hairline carries pitch.
  if (path.length > 1 && Math.hypot(b.bx-a.bx,b.by-a.by)>5) {
    const left = [],
      right = [];
    for (let i = 0; i < path.length; i++) {
      const pt = path[i],
        prev = path[Math.max(0, i - 1)],
        next = path[Math.min(path.length - 1, i + 1)];
      const dx = next.x - prev.x,
        dy = next.y - prev.y;
      const scale = pt.width / Math.max(0.0001, Math.hypot(dx, dy));
      left.push([pt.x + dy * scale, pt.y - dx * scale]);
      right.push([pt.x - dy * scale, pt.y + dx * scale]);
    }
    ctx.beginPath();
    for (const [x, y] of [...left, ...right.reverse()]) ctx.lineTo(x, y);
    ctx.closePath();
    // The thin centreline carries pitch. Use a stronger leading edge to
    // make starts legible when strokes overlap in a small viewport.
    ctx.fillStyle = tint + (sel ? 'ee' : live ? 'd4' : 'b9');
    ctx.fill();
    ctx.strokeStyle = tint + (sel ? '99' : '55');
    ctx.lineWidth = 0.85;
    ctx.stroke();
  }
  inkTrace(path, false, sel || live ? '#f5fffb' : tint, sel ? 1.65 : 1.25);
  if (!ghost) {
    inkDot(a.x, a.y, sel ? 3.5 : 2.4, sel ? '#152126' : tint, sel ? '#fff' : '#101820bb');
    if (sel || live) inkDot(b.x, b.y, live ? 3.4 : 2.6, tint, '#f4faf9');
  }
  ctx.restore();
}
function inkScene(t, accent, notes, dense) {
  const d = drag,
    now = performance.now();
  ink.shapes = [];
  function render(n, tint, ghost = false, live = false) {
    if (d?.erased?.has(n.id) || (!ghost && d?.kind === 'reshape' && d.n.id === n.id && d.moved)) return;
    if (n.start + n.duration < scrollXTick || n.start > scrollXTick + span) return;
    const sel = selected.has(n.id) && !ghost;
    const path = inkStrokePoints(n);
    // A tilted projection can bring a pitch outside the visible register
    // back into the canvas, beyond the far edge of the floor.
    if (ink.face && (path.every(pt => pt.cents < ink.center - ink.range / 2)
      || path.every(pt => pt.cents > ink.center + ink.range / 2))) return;
    if (
      !path.some((pt) => pt.y <= BOTTOM && pt.by >= TOP) &&
      (path.every((pt) => pt.y > BOTTOM) || path.every((pt) => pt.by < TOP))
    )
      return;
    if (!ghost && !live) ink.shapes.push({ n, path });
    if (dense && !sel) inkTrace(path, false, tint + (ghost ? '44' : 'bd'), 2.4);
    else inkRibbon(path, tint, sel, ghost, live);
    if (!ghost && !d && !dense && ink.hover?.n?.id === n.id && !ink.axis) {
      const edge = tool === 'erase' ? '#ff9b94' : '#f3fff9';
      inkDot(path[0].x, path[0].y, 3.6, '#14181d', edge);
      inkDot(path.at(-1).x, path.at(-1).y, 3.6, '#14181d', edge);
    }
    if (sel && ink.axis && !dense && !d && tool==='select') {
      for (const b of n.modulation?.[ink.axis] || []) {
        const pt = inkProjected(n.start + n.duration * b.at, inkAt(n, b.at), b.value);
        inkDot(pt.x, pt.y, 2.1, '#19242a', tint);
      }
    }
    if (!ghost && ink.wet?.ids.has(n.id)) {
      const phase = (now - ink.wet.start) / 330;
      if (phase < 1) {
        const pos = 1 - (1 - phase) ** 3,
          p = inkProjected(n.start + n.duration * pos, inkAt(n, pos), inkZAt(n, pos));
        inkDot(p.x, p.y, 2 + 5 * (1 - phase), tint + '55');
        inkDot(p.x, p.y, 2.1, '#fff');
        paint();
      } else ink.wet = null;
    }
  }
  if (ghosts)
    for (const other of p.tracks)
      if (other !== t) for (const n of visibleNotes(other)) render(n, color(other), true);
  if (d?.copy && d.kind === 'translate') for (const n of d.ns) render(n, accent, true);
  for (const n of notes) if (!selected.has(n.id)) render(n, accent);
  for (const n of notes) if (selected.has(n.id)) render(n, accent);
  if (armed) {
    for (const n of recorded) render(n, accent, false, true);
    for (const info of held.values())
      if (info.record && info.track === trackID)
        for (const n of recordParts(info, false)) render(n, accent, false, true);
  }
  if (d?.kind === 'contour') drawGesture(d.path, accent);
  if (d?.ink && d.moved && (d.kind === 'stroke' || d.kind === 'reshape')) {
    const draft = inkPitchPath(d);
    const pressure = d.pen && inkOrdered(d.pen.path);
    const path = draft.map(([t, c], i) => ({
      ...inkProjected(t, c, 0),
      width: pressure ? 1 + inkSample(pressure, t) / 27 : i === 0 || i === draft.length - 1 ? 2 : 4.5,
    }));
    inkRibbon(path, accent, true, false, true);
  }
  if (d?.kind === 'inkBox') {
    box(d.x0, d.y0, d.x - d.x0, d.y - d.y0, accent + '15');
    ctx.strokeStyle = accent;
    ctx.lineWidth = 1;
    ctx.strokeRect(d.x0 + 0.5, d.y0 + 0.5, d.x - d.x0, d.y - d.y0);
  }
  if (d?.kind === 'cut' && d.moved) {
    const a = xAt(d.from),
      w = xAt(d.to) - a;
    box(a, TOP, w, BOTTOM - TOP, '#ffb19a16');
    line(a, TOP, a, BOTTOM, '#ffa987');
    line(a + w, TOP, a + w, BOTTOM, '#ffa987');
  }
  const pos = ink.hover;
  if (pos && (d?.ink || !d) && tool !== 'hand' && !intervalGuide.listen) {
    if (ink.axis) return reliefCursor(pos,accent);
    if (!d || d.kind === 'stroke' || d.kind === 'reshape') {
      line(KEYS, pos.y, pos.x - 5, pos.y, accent + '55');
      line(pos.x, TOP, pos.x, pos.y - 5, accent + '40');
    }
    if (!d || ['stroke', 'reshape'].includes(d.kind)) inkDot(pos.x, pos.y, 4, '#1a2024', '#f4f9fa');
    if (!d && inkH() > 84 && !pos.n && tool === 'draw') {
      const row = nearestRow(pos.cents);
      const diff = pos.cents - stepCents(row);
      const text = fmt(toHz(0, pos.cents), 2) + lab(' Hz', ' Гц') + '  ·  ' +
        lab('Step ', 'Шаг ') + signed(row) + '  ' + signed(fmt(diff, 1)) + ' ¢';
      ctx.save();
      ctx.translate(KEYS, TOP);
      plotReadout(ctx, viewWidth(), inkH(), pos.x - KEYS, pos.y - TOP, text, '#e1eff8');
      ctx.restore();
    }
  }
  if (!notes.length && !t.notes.length && !d && !ink.axis) {
    label(
      uiText('Проведите кистью слева направо'),
      KEYS + viewWidth() / 2,
      TOP + inkH() / 2,
      '#9fadb8',
      '13px -apple-system,sans-serif',
      'center',
    );
  }
}
// Find a position along a projected segment instead of assuming projected X
// is monotone. A fast Z dive can put a later handle left of an earlier one.
function inkHits(x, y, foot = true) {
  const hits = [];
  for (const { n, path } of ink.shapes) {
    const first = path[0].bx,
      last = path.at(-1).bx;
    if (!ink.face&&(x < first - 10 || x > last + 10)) continue;
    let best;
    for (let i = 1; i < path.length; i++) {
      const a = path[i - 1],
        b = path[i];
      for (const base of ink.axis && foot ? [false, true] : [false]) {
        const ax = base ? a.bx : a.x,
          ay = base ? a.by : a.y;
        const dx = (base ? b.bx : b.x) - ax,
          dy = (base ? b.by : b.y) - ay;
        const f = clamp(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1), 0, 1);
        const dist = Math.hypot(ax + f * dx - x, ay + f * dy - y);
        if (dist > 8 || (best && dist >= best.dist)) continue;
        const tick = Math.round(a.tick + f * (b.tick - a.tick));
        const at = clamp((tick - n.start) / n.duration, 0, 1);
        best = { n, dist, base, ...inkProjected(tick, inkAt(n, at), inkZAt(n, at)) };
      }
    }
    if (best) hits.push(best);
  }
  return hits.sort(
    (a, b) =>
      a.dist - b.dist || Number(selected.has(b.n.id)) - Number(selected.has(a.n.id)) || b.n.id - a.n.id,
  );
}
function inkPlayhead(tick) {
  const layer = $('#playLights');
  illuminatePlayback(tick);
  for (const el of layer.children) {
    const n = el.inkNote;
    if (!n) continue;
    const at = clamp((tick - n.start) / n.duration, 0, 1);
    const pt = inkProjected(tick, inkAt(n, at), inkZAt(n, at));
    el.hidden = pt.bx < KEYS || pt.x > W - 9 || pt.y < TOP || pt.y > BOTTOM;
    el.style.transform = 'translate(' + (pt.x - 4) + 'px,' + (pt.y - 4) + 'px)';
  }
}
