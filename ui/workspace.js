// Track strips and the overview use the same time base as the editor. Each
// strip gets its own pitch extent, the overview keeps all parts in register.
function sideAction() {
  return document.body.classList.contains('compactTracks')
    ? lab('Expand tracks', 'Развернуть дорожки')
    : lab('Collapse tracks', 'Свернуть дорожки');
}
function toggleTracks() {
  if (drag) return;
  const compact = document.body.classList.toggle('compactTracks');
  $('#sideToggle').setAttribute('aria-expanded', String(!compact));
  describeTracks();
  resizeRoll();
  $('.track.chosen')?.scrollIntoView({ block: 'nearest' });
}
function describeTracks() {
  const button = $('#sideToggle');
  button.title = sideAction() + ' · ⌘B';
  button.setAttribute('aria-label', button.title);
}
function bindWorkspace() {
  describeTracks();
  // Compact icon controls share the status line with the canvas. Never
  // cover the playing pitch or put an overlay between the tool and a note.
  const status = $('#hover');
  for (const control of $$('header button, .strip button, #inkBar button, .gridControl')) {
    let description;
    const describe = () => {
      if (!control.title || playing || drag || dialog.open) return;
      description = control.title.split('\n')[0];
      status.textContent = description;
    };
    const clear = () => {
      if (status.textContent === description) status.textContent = '';
    };
    control.addEventListener('pointerenter', describe);
    control.addEventListener('pointerleave', clear);
    control.addEventListener('focus', describe);
    control.addEventListener('blur', clear);
  }
  $('#sideToggle').onclick = toggleTracks;
  $('#stepRoll').onclick = () => {
    if (ink.active) toggleContinuum();
    else roll.focus();
  };
  // The pane can change size without a window resize (plug-in or compact mode).
  new ResizeObserver(paintPartPreviews).observe($('#tracks'));
}

const contourCache = new WeakMap();
function partExtent(t) {
  let extent = contourCache.get(t);
  if (!extent) {
    let lo = Infinity,
      hi = -Infinity;
    for (const n of t.notes) {
      const base = inkBase(n);
      lo = Math.min(lo, base);
      hi = Math.max(hi, base);
      for (const pt of n.bend || []) {
        lo = Math.min(lo, base + pt.cents);
        hi = Math.max(hi, base + pt.cents);
      }
    }
    extent = { lo, hi };
    contourCache.set(t, extent);
  }
  return extent;
}
function partTrace(g, t, w, h, range, tint, weight) {
  if (!t.notes.length) return;
  const k = w / tickTotal(),
    mid = (range.lo + range.hi) / 2;
  const v = (h - 5) / Math.max(400, range.hi - range.lo);
  const y = (cents) => h / 2 - (cents - mid) * v;
  g.fillStyle = g.strokeStyle = tint;
  g.lineWidth = weight;
  g.lineJoin = 'round';
  g.beginPath();
  for (const n of t.notes) {
    const left = n.start * k,
      width = n.duration * k,
      base = inkBase(n);
    if (!n.bend?.length || width < 1.5) {
      g.fillRect(left, Math.round(y(base) - weight / 2), Math.max(1, width - 0.45), weight);
      continue;
    }
    g.moveTo(left, y(inkAt(n, 0)));
    for (const point of n.bend) g.lineTo(left + point.at * width, y(base + point.cents));
    g.lineTo(left + width, y(inkAt(n, 1)));
  }
  g.stroke();
}
function paintPartPreviews() {
  if (!p) return;
  const previews = $$('.partPreview');
  if (!previews.length) return;
  const { width: w, height: h } = previews[0].getBoundingClientRect();
  if (!w || !h) return;
  const dpr = window.devicePixelRatio || 1;
  previews.forEach((canvas, i) => {
    const t = p.tracks[i];
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
    const g = canvas.getContext('2d');
    g.scale(dpr, dpr);
    partTrace(g, t, w, h, partExtent(t), color(t), 1.65);
  });
}

function fullTimeline() {
  if (drag) return;
  scrollXTick = 0;
  span = tickTotal();
  geometry();
  paint();
}
const overview = document.createElement('canvas');
let overviewKey = '';
function paintOverview(t) {
  const w = viewWidth(),
    h = H - END;
  const dpr = window.devicePixelRatio || 1;
  const key = [revision, t.id, w, h, ghosts, dpr].join('/');
  if (key !== overviewKey) {
    overviewKey = key;
    overview.width = Math.round(w * dpr);
    overview.height = Math.round(h * dpr);
    const g = overview.getContext('2d');
    g.scale(dpr, dpr);
    const parts = ghosts ? [...p.tracks.filter((other) => other !== t), t] : [t];
    const limits = parts.map(partExtent);
    const range = {
      lo: Math.min(...limits.map((r) => r.lo)),
      hi: Math.max(...limits.map((r) => r.hi)),
    };
    const every = Math.max(1, 2 ** Math.ceil(Math.log2((18 * p.bars) / w)));
    g.fillStyle = '#ffffff10';
    for (let b = every; b < p.bars; b += every) g.fillRect(Math.round((w * b) / p.bars), 0, 1, h);
    for (const part of parts)
      partTrace(g, part, w, h, range, color(part) + (part === t ? 'ff' : '90'), part === t ? 2 : 1.5);
  }
  const k = w / tickTotal(),
    left = KEYS + scrollXTick * k,
    right = left + span * k;
  const accent = color(t);
  box(0, END, W, h, '#12151a');
  label(uiText('Обзор') + '  ↔', 10, END + h / 2, '#c6cdd5', '500 11px -apple-system,sans-serif');
  ctx.drawImage(overview, KEYS, END, w, h);
  box(KEYS, END, left - KEYS, h, '#0a0c124c');
  box(right, END, KEYS + w - right, h, '#0a0c124c');
  if (p.loop_on) box(KEYS + p.loop_start * k, END + 1, (p.loop_end - p.loop_start) * k, 2, '#8cdcbc91');
  const width = Math.max(1, right - left);
  box(left, END + 1, width, h - 2, accent + '16');
  box(left, END + 1, width, 1, accent + '9c');
  box(left, H - 2, width, 1, accent + '9c');
  for (const x of [left, right - 1]) {
    box(x, END + 1, 1, h - 2, accent);
    if (width > 18) box(x - 1, END + h * 0.28, 3, h * 0.44, accent, 1);
  }
  box(0, END, W, 1, '#434852');
}
function mapEdge(x) {
  const k = viewWidth() / tickTotal(),
    width = span * k;
  const offset = x - KEYS - scrollXTick * k;
  // Even a very small window must stay draggable in its centre.
  if (Math.abs(offset) <= 6 && offset <= width * 0.28) return 'start';
  if (Math.abs(offset - width) <= 6 && offset >= width * 0.72) return 'end';
  return '';
}
function startMapDrag(d, x) {
  d.kind = 'overview';
  d.initialSpan = span;
  d.edge = mapEdge(x);
  const tick = ((x - KEYS) / viewWidth()) * tickTotal();
  d.grip = tick >= d.left && tick <= d.left + span ? tick - d.left : span / 2;
}
function moveMap(d, x) {
  const total = tickTotal();
  const minimum = Math.min(total, ink.active ? 24 : 2 * ppq);
  const delta = Math.round(((x - d.x0) / viewWidth()) * total);
  if (d.edge === 'start') {
    const right = d.left + d.initialSpan;
    scrollXTick = clamp(d.left + delta, 0, right - minimum);
    span = right - scrollXTick;
  } else if (d.edge === 'end') {
    span = clamp(d.initialSpan + delta, minimum, total - d.left);
  } else {
    scrollXTick = ((x - KEYS) / viewWidth()) * total - d.grip;
  }
  geometry();
  roll.style.cursor = d.edge ? 'ew-resize' : 'grabbing';
  if (d.moved) showRollHint(x, END, timeAt(scrollXTick) + ' – ' + timeAt(scrollXTick + span));
}

// Preserve time, pitch and the active selection when making room for the
// expression lane. The two projections have different useful defaults.
const laneSizes = { piano: null, continuum: null };
const laneProjection = () => (ink.active ? 'continuum' : 'piano');
function laneSpace(desired) {
  const available = END - TOP;
  return clamp(
    laneSizes[laneProjection()] ?? desired,
    Math.min(42, available * 0.36),
    Math.max(24, available * 0.6),
  );
}
function laneGrip(y) {
  return y >= BOTTOM && y < BOTTOM + 6 && END - TOP >= 100;
}
function changeLaneHeight(height) {
  laneSizes[laneProjection()] = height;
  geometry();
  paint();
}
function paintLaneGrip() {
  const active = drag?.kind === 'laneHeight' || (!drag && roll.style.cursor === 'row-resize');
  const tint = active ? color(current()) : '#667181';
  box(0, BOTTOM, W, 1, active ? tint : '#414956');
  box(Math.round(KEYS + viewWidth() / 2) - 16, BOTTOM + 2, 32, 2, tint, 1);
}

// Use hit testing and the actual pencil quantizer. Nothing is written,
// auditioned or sent to the agent until the pointer goes down.
let rollPreview = null;
function pencilNote(x, step) {
  const start = clamp(snap(tickAt(x), 'floor'), 0, tickTotal() - 1);
  return {
    id: 0,
    step: pencilStep(step),
    start,
    duration: Math.min(noteLen(), tickTotal() - start),
    velocity: 100,
    fine: 0,
  };
}
function updateRollPreview(e, x, y, n) {
  let next = null;
  if (!ink.active && x >= KEYS && x < W - 9 && y >= TOP && y < BOTTOM && !intervalGuide.listen) {
    if (n && !['hand', 'contour'].includes(tool)) {
      next = { id: n.id, edge: tool === 'erase' ? null : noteEdge(n, x) };
    } else if (
      !n &&
      tool === 'draw' &&
      !e.shiftKey &&
      !e.metaKey &&
      !e.ctrlKey &&
      !(e.altKey && intervalGuide.open)
    ) {
      next = pencilNote(x, stepAt(y));
    }
  }
  if (x >= KEYS && x < W - 9 && y >= BOTTOM + 6 && y < END) {
    if (lowerLane === 'velocity') {
      // Chords share an onset. Inspect the nearest handle vertically.
      let best = Infinity;
      for (const note of notesBetween(current(), tickAt(x - 10), tickAt(x + 5))) {
        const dx = x - xAt(note.start) - 3;
        if (Math.abs(dx) > 6) continue;
        const dy = y - (END - 6 - ((VEL - 18) * note.velocity) / 127);
        const distance = Math.hypot(dx, dy);
        if (distance < best) {
          best = distance;
          next = { id: note.id, velocity: note.velocity, start: note.start };
        }
      }
    } else {
      const node = nearControl(x, y);
      if (node) next = { node };
    }
  }
  if (
    next?.node !== rollPreview?.node ||
    next?.id !== rollPreview?.id ||
    next?.edge !== rollPreview?.edge ||
    next?.step !== rollPreview?.step ||
    next?.start !== rollPreview?.start
  )
    paint();
  rollPreview = next;
}
function drawPencilPreview(accent) {
  if (drag || !rollPreview || rollPreview.id !== 0 || tool !== 'draw') return;
  const x = xAt(rollPreview.start) + 1,
    y = yAt(rollPreview.step) + 2;
  const width = noteWidth(rollPreview),
    height = rowHeight - 4;
  if (!Number.isFinite(y)) return;
  box(x, y, width, height, accent + '23', 2);
  ctx.strokeStyle = accent + 'cc';
  ctx.lineWidth = 1;
  ctx.strokeRect(Math.round(x) + 0.5, y + 0.5, Math.max(1, Math.round(width) - 1), height - 1);
}
function drawVelocityNotes(notes, accent) {
  const room = VEL > 72 && notes.length < viewWidth() / 26;
  for (const n of notes) {
    const x = Math.round(xAt(n.start)) + 3;
    if (x < KEYS - 4 || x > W) continue;
    const h = Math.round(((VEL - 18) * n.velocity) / 127);
    const y = END - 6 - h,
      picked = selected.has(n.id);
    const hot = !drag && rollPreview?.id === n.id;
    const c = picked || hot ? '#ffffff' : accent;
    box(x - 2, y, 5, h, c + '27');
    box(x - 1, y, 2, h, c + 'ba');
    box(x - 3, y - 2, 7, 4, c, 1);
    if ((hot || (room && picked && selected.size === 1)) && VEL > 40 && x + 28 < W)
      label(n.velocity, x + 6, clamp(y, BOTTOM + 13, END - 10), c, fs(11));
  }
}

// In-canvas readouts use plot coordinates, so a scaled WKWebView keeps the
// value next to its sample without forcing layout while the pointer moves.
function plotReadout(g, w, h, x, y, text, tint) {
  g.save();
  g.font = fs(11);
  const width = Math.min(w - 8, Math.ceil(g.measureText(text).width) + 18);
  const left = clamp(x - width / 2, 4, w - width - 4);
  const top = clamp(y < 38 ? y + 13 : y - 35, 4, h - 26);
  g.fillStyle = '#0c1016f5';
  g.strokeStyle = '#46515c';
  g.lineWidth = 1;
  g.beginPath();
  g.roundRect(left, top, width, 22, 4);
  g.fill();
  g.stroke();
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  g.fillStyle = tint;
  g.fillText(text, left + width / 2, top + 11, width - 12);
  g.restore();
}
