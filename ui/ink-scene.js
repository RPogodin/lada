// The front plane is the unchanged score. The back plane is full-scale Z.
// Keep the camera parallel so equal time and equal cents always look equal.
function inkBackdrop(t, accent, heldSteps) {
  const x = KEYS,
    w = viewWidth(),
    dx = inkDX(),
    dy = inkDY(),
    y = TOP + dy;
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
  if (dy > 0) {
    ctx.beginPath();
    for (const [a, b] of [
      [x, y],
      [x + dx, TOP],
      [x + dx + w, TOP],
      [x + dx + w, BOTTOM - dy],
      [x + w, BOTTOM],
      [x, BOTTOM],
    ])
      ctx.lineTo(a, b);
    ctx.closePath();
    ctx.fillStyle = '#192025';
    ctx.fill();
    if (ink.showZ) {
      let unit = ink.zStep || 32;
      while ((unit * dy) / 127 < 16 && unit < 128) unit *= 2;
      for (let j = unit; j < 124; j += unit) {
        const a = x + (dx * j) / 127,
          top = y - (dy * j) / 127;
        line(a, top, a + w, top, '#4152557d');
        line(a + w, top, a + w, top + inkH(), '#4152557d');
      }
      line(x + dx, TOP + 0.5, x + w + dx, TOP + 0.5, '#47565a');
      line(x + dx + w, TOP, x + dx + w, BOTTOM - dy, '#47565a');
      line(x + w, BOTTOM, x + w + dx, BOTTOM - dy, '#47565a');
      for (let tick = Math.ceil(scrollXTick / ppq) * ppq; tick < scrollXTick + span; tick += ppq) {
        if ((viewWidth() * ppq) / span < 16 && tick % (p.beats_per_bar * ppq)) continue;
        if ((viewWidth() * p.beats_per_bar * ppq) / span < 8) break;
        const a = xAt(tick);
        line(a, y, a + dx, TOP, '#495a5d78');
      }
    }
  }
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
      if (ink.showZ && dy > 0) line(x + w, at, x + w + dx, at - dy, col);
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
  if (dy > 5) {
    ctx.globalAlpha = ink.tilt;
    line(x, y, x + dx, TOP, accent + 'c0', 1.25);
    const showValue = ink.axis && ink.hover && (ink.hover.n || drag?.kind === 'depth');
    const focusY = showValue ? clamp(y - (dy * ink.hover.z) / 127, TOP + 8, y - 7) : 0;
    const percent = inkValueText(ink.face, 127).endsWith('%');
    const middle = percent ? 63.5 : 64;
    for (const j of [0, middle, 127]) {
      const a = x + (dx * j) / 127,
        b = y - (dy * j) / 127;
      if (j === middle && dy < 64) continue;
      line(a - 4, b, a + 4, b, accent);
      const by = clamp(b, TOP + 8, y - 7);
      if (!showValue || Math.abs(by - focusY) > 15)
        label(
          percent ? (100 * j) / 127 + '%' : inkValueText(ink.face, j),
          a - 8,
          by,
          accent,
          fs(10),
          'right',
        );
    }
    if (showValue) {
      const a = x + (dx * ink.hover.z) / 127,
        b = y - (dy * ink.hover.z) / 127;
      inkDot(a, b, 3, accent, '#171b21');
      label(inkValueText(ink.axis, ink.hover.z), a - 8, focusY, '#f4faf9', fs(11), 'right');
    }
    if (x > 88 || dx > 42) label('Z', 10, TOP + 14, accent, fs(12));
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
function inkDepthPreview(n, d) {
  if (!d?.ink || d.kind !== 'depth' || !d.moved || (d.ids && !d.ids.has(n.id))) return n;
  const path = d.ordered,
    left = Math.max(path[0][0], n.start),
    right = Math.min(path.at(-1)[0], n.start + n.duration);
  if (right < left || (right === left && (path.length > 1 || (!d.ids && left === n.start + n.duration))))
    return n;
  const pos = (t) => (t - n.start) / n.duration;
  const curve = n.modulation?.[ink.axis] || [];
  const items = curve.filter((b) => b.at < pos(left) - 1e-10);
  if (left < right && left > n.start && (!items.length || items.at(-1).at < pos(left - 1)))
    items.push({ at: pos(left - 1), value: inkZAt(n, pos(left - 1)) });
  items.push({ at: pos(left), value: inkSample(path, left) });
  if (right > left) {
    for (const [t, v] of path) if (t > left && t < right) items.push({ at: pos(t), value: v });
    items.push({ at: pos(right), value: inkSample(path, right) });
    if (right < n.start + n.duration && !curve.some((b) => b.at > pos(right) && b.at <= pos(right + 1)))
      items.push({ at: pos(right + 1), value: inkZAt(n, pos(right + 1)) });
  }
  items.push(...curve.filter((b) => b.at > pos(right) + 1e-10));
  return { ...n, modulation: { ...n.modulation, [ink.axis]: items } };
}
function inkStrokePoints(original) {
  const n = inkDepthPreview(original, drag);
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
  if (ink.tilt > 0 && !ghost) {
    const paint = ctx.createLinearGradient(0, a.by, inkDX(), a.by - inkDY());
    paint.addColorStop(0, tint + '07');
    paint.addColorStop(1, tint + (sel ? '57' : '32'));
    ctx.beginPath();
    for (const p of path) ctx.lineTo(p.x, p.y);
    for (let i = path.length - 1; i >= 0; i--) ctx.lineTo(path[i].bx, path[i].by);
    ctx.closePath();
    ctx.fillStyle = paint;
    ctx.fill();
    inkTrace(path, true, tint + '73', 1.4);
    let last = -Infinity;
    for (const pt of path) {
      if (pt !== b && pt.bx - last < 38) continue;
      line(pt.bx, pt.by, pt.x, pt.y, tint + (pt === a || pt === b ? '8a' : '33'), 1);
      last = pt.bx;
    }
  }
  if (!ghost) inkTrace(path, false, '#0e111779', 6);
  // A small taper indicates direction. Only the hairline carries pitch.
  if (path.length > 1 && b.bx - a.bx > 5) {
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
    ctx.fillStyle = tint + (sel ? 'ee' : live ? 'cc' : 'a9');
    ctx.fill();
    ctx.strokeStyle = tint + (sel ? '99' : '55');
    ctx.lineWidth = 0.85;
    ctx.stroke();
  }
  inkTrace(path, false, sel || live ? '#f5fffb' : tint, sel ? 1.65 : 1.25);
  if (!ghost) {
    inkDot(a.x, a.y, sel ? 3.5 : 2, sel ? '#152126' : tint, sel ? '#fff' : null);
    if (sel || live) inkDot(b.x, b.y, live ? 3.4 : 2.6, tint, '#f4faf9');
  }
  ctx.restore();
}
function inkSlice(tick, z, accent) {
  const x = xAt(tick),
    y = TOP + inkDY(),
    dx = inkDX(),
    dy = inkDY();
  ctx.beginPath();
  ctx.moveTo(x, y);
  ctx.lineTo(x + dx, TOP);
  ctx.lineTo(x + dx, BOTTOM - dy);
  ctx.lineTo(x, BOTTOM);
  ctx.closePath();
  ctx.fillStyle = accent + '14';
  ctx.fill();
  ctx.lineWidth = 1;
  ctx.strokeStyle = accent + '78';
  ctx.stroke();
  const a = x + (dx * z) / 127,
    b = y - (dy * z) / 127;
  line(a, b, a, b + inkH(), accent + 'cf', 1.25);
  inkDot(a, b, 3, accent);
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
    if (
      !path.some((pt) => pt.y <= BOTTOM && pt.by >= TOP) &&
      (path.every((pt) => pt.y > BOTTOM) || path.every((pt) => pt.by < TOP))
    )
      return;
    if (!ghost && !live) ink.shapes.push({ n, path });
    if (dense && !sel) inkTrace(path, false, tint + (ghost ? '44' : 'bd'), 2.4);
    else inkRibbon(path, tint, sel, ghost, live);
    if (sel && ink.axis && !dense && !d) {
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
  if (pos && ink.axis && ink.scope === 'slice') inkSlice(pos.tick, pos.z, accent);
  if (pos && (d?.ink || !d) && tool !== 'hand' && !intervalGuide.listen) {
    if (ink.axis) {
      line(pos.bx, pos.by, pos.x, pos.y, accent + 'ce', 1.25);
      inkDot(pos.bx, pos.by, 2.4, '#1b2025', accent);
    } else if (!d || d.kind === 'stroke' || d.kind === 'reshape') {
      line(KEYS, pos.y, pos.x - 5, pos.y, accent + '55');
      line(pos.x, TOP, pos.x, pos.y - 5, accent + '40');
    }
    if (!d || ['stroke', 'reshape', 'depth'].includes(d.kind)) inkDot(pos.x, pos.y, 4, '#1a2024', '#f4f9fa');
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
    if (x < first - 10 || x > last + inkDX() + 10) continue;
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
