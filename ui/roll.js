// Piano roll coordinates remain in ticks and integer EDO steps throughout a gesture.
const ctx = roll.getContext('2d', { alpha: false });
let W = 0,
  H = 0,
  KEYS = 112,
  TOP = 40,
  BOTTOM = 0,
  VEL = 88,
  END = 0;
let rows = [],
  inputRows = [],
  indexes = new Map(),
  topIndex = 0,
  centerStep = 0,
  rowHeight = 22;
let span = 15360,
  scrollXTick = 0,
  drag = null,
  hoverStep = null,
  repaint = 0,
  clipboard = [],
  lastPoint = null;
let keyboardMode = 'pitch',
  stepEntry = false,
  chord = [];
// Project snapshots are immutable. Index one sorted track per snapshot,
// including notes that start before the viewport and sustain into it.
const spanIndices = new WeakMap();
function notesBetween(t, start, end) {
  const raw = t.notes;
  if (!raw.length) return raw;
  let index = spanIndices.get(raw);
  if (!index) {
    const notes = raw.some((n, i) => i && n.start < raw[i - 1].start)
      ? raw.slice().sort((a, b) => a.start - b.start)
      : raw;
    const maxEnd = new Uint32Array(notes.length);
    let tail = 0;
    for (let i = 0; i < notes.length; i++) {
      tail = Math.max(tail, notes[i].start + notes[i].duration);
      maxEnd[i] = tail;
    }
    index = { notes, maxEnd };
    spanIndices.set(raw, index);
  }
  const { notes, maxEnd } = index;
  let a = 0,
    b = notes.length;
  while (a < b) {
    const m = (a + b) >> 1;
    if (maxEnd[m] < start) a = m + 1;
    else b = m;
  }
  const lo = a;
  b = notes.length;
  while (a < b) {
    const m = (a + b) >> 1;
    if (notes[m].start <= end) a = m + 1;
    else b = m;
  }
  return notes.slice(lo, a);
}
const visibleNotes = (t) => notesBetween(t, tickAt(KEYS - 8), tickAt(W + 3));
// A small overlay keeps playback independent of the cost of redrawing the
// visible score. The pitch readout follows bends, the keys show written rows.
let liveKeyStamp = '',
  liveReadoutTime = 0;
function illuminatePlayback(tick) {
  const t = current();
  const solo = pickPlayback && !pickPlayback.mix;
  const active =
    playing &&
    !counting() &&
    p.master > 0 &&
    t.gain > 0 &&
    (!pickPlayback || tick < pickPlayback.to) &&
    (solo ? t.id === pickPlayback.track : !t.mute && (t.solo || !p.tracks.some((v) => v.solo)));
  const notes = active
    ? notesBetween(t, tick, tick).filter(
        (n) => n.start <= tick && n.start + n.duration > tick && (!solo || pickPlayback.ids.has(n.id)),
      )
    : [];
  if (!notes.length && !liveKeyStamp) return;
  const stamp = notes.length
    ? [
        revision,
        t.id,
        W,
        BOTTOM,
        rowHeight,
        topIndex,
        scrollXTick,
        span,
        keysOpen, ink.active,
        ...notes.map((n) => n.id),
      ].join('/')
    : '';
  const changed = stamp !== liveKeyStamp;
  if (changed) {
    liveKeyStamp = stamp;
    const layer = $('#playLights'),
      lit = new Set();
    layer.replaceChildren();
    const rect = (x, y, w, h, key) => {
      const el = document.createElement('i');
      if (key) el.className = 'playingKey';
      el.style.cssText = `left:${x}px;top:${y}px;width:${w}px;height:${h}px`;
      layer.append(el);
    };
    for (const n of notes) {
      if(ink.active){
        const el=document.createElement('i');
        el.inkNote=n;el.className='inkLight';layer.append(el);lit.add(n.step);
        continue;
      }
      const y = yAt(n.step);
      if (Number.isFinite(y) && y >= TOP && y < BOTTOM) {
        if (!lit.has(n.step)) rect(0, y, KEYS - 1, rowHeight - 1, true);
        const x = xAt(n.start) + 1;
        const left = Math.max(KEYS, x),
          right = Math.min(W - 9, x + noteWidth(n));
        if (right > left) rect(left, y + 2, right - left, rowHeight - 4, false);
      }
      lit.add(n.step);
    }
    if (keysOpen && keyMap)
      for (const cell of $('#keyBoard').children)
        cell.classList.toggle('playingKey', lit.has(keyMap.steps[+cell.dataset.slot]));
  }
  const now = performance.now();
  if (changed || (now - liveReadoutTime > 65 && notes.some((n) => n.bend?.length))) {
    const pitch = $('#playingPitch');
    liveReadoutTime = now;
    if (!notes.length) {
      pitch.textContent = '';
      return;
    }
    const n = notes.at(-1),
      cents = n.fine + (n.bend?.length ? bendAt(n.bend, (tick - n.start) / n.duration) : 0);
    pitch.textContent = uiText`♪ ${signed(n.step)} · ${fmt(toHz(n.step, cents), 2)} Гц${notes.length > 1 ? uiText(' · ещё ') + (notes.length - 1) : ''}`;
  }
}
function intervalName(s) {
  const ref = selNotes()[0]?.step ?? p.tonic;
  const delta = s - ref,
    offset = mod(delta, p.edo);
  const nearest = tune.preset
    ? null
    : tune.ratios.filter((r) => r.steps === offset).sort((a, b) => Math.abs(a.error) - Math.abs(b.error))[0];
  return { delta, nearest };
}
function cycleKeys() {
  keyboardMode = { spelling: 'pitch', pitch: 'ratio', ratio: 'input', input: 'degree', degree: 'spelling' }[
    keyboardMode
  ];
  if (!stepEntry) rememberPiano({ labels: keyboardMode });
  toast(
    {
      spelling: spellingHint(),
      pitch: uiText('Ближайшая нота и отклонение от 12-EDO'),
      ratio: uiText('Отношения частот от первой выбранной ноты или тоники'),
      input: uiText('Компьютерная клавиатура и частота'),
      degree: uiText('Метки и ступени от тоники · ⌥F для настройки'),
    }[keyboardMode],
  );
  paint();
}
function toggleDegree(step) {
  const key = mod(step - p.tonic, p.edo);
  if (key === 0) return toast(uiText('Тоника всегда входит в лад'));
  const scale = new Set(p.scale.length ? p.scale : [0]);
  if (scale.has(key)) scale.delete(key);
  else scale.add(key);
  settings({ scale: [...scale].sort((a, b) => a - b) }, uiText('Ступени лада'));
}
const viewWidth = () => Math.max(1,W - KEYS - 9 - (ink.active ? inkDX() : 0));
const xAt = (tick) => KEYS + ((tick - scrollXTick) / span) * viewWidth();
const tickAt = (x) => scrollXTick + ((x - KEYS) * span) / viewWidth();
const yAt = (step) => ink.active ? inkY(stepCents(step))-rowHeight/2 : TOP + (topIndex - indexes.get(step)) * rowHeight;
const stepAt = (y) => ink.active ? nearestRow(inkCents(y)) : rows[clamp(topIndex - Math.floor((y - TOP) / rowHeight), 0, rows.length - 1)];
const noteWidth = (n) => Math.max(4, (n.duration / span) * viewWidth() - 1.6);
const inScale = (step) => !p.scale.length || p.scale.includes(mod(step - p.tonic, p.edo));
const fs = (size = 11) => size + 'px "SF Mono",Menlo,monospace';
const pSteps = () => Math.max(1, Math.floor((BOTTOM - TOP) / rowHeight));
function closestIndex(step) {
  if (indexes.has(step)) return indexes.get(step);
  const i = rows.findIndex((s) => s > step);
  if (i < 0) return rows.length - 1;
  return i > 0 && step - rows[i - 1] < rows[i] - step ? i - 1 : i;
}
function geometry() {
  if(ink.active)return inkGeometry();
  const desired = laneSpace(H < 630 ? 76 : 100);
  BOTTOM = laneSizes.piano === null && END - TOP - desired >= rowHeight
    ? TOP + Math.floor((END - desired - TOP) / rowHeight) * rowHeight
    : Math.max(TOP + 1, Math.round(END - desired));
  VEL = END - BOTTOM;
  const count = pSteps();
  topIndex = clamp(
    closestIndex(centerStep) + Math.floor(count / 2),
    Math.min(rows.length - 1, count - 1),
    rows.length - 1,
  );
  centerStep = rows[Math.max(0, topIndex - Math.floor(count / 2))] ?? 0;
  span = clamp(span, Math.min(2 * ppq, tickTotal()), tickTotal());
  scrollXTick = clamp(scrollXTick, 0, tickTotal() - span);
}
function rebuild() {
  if (playing) liveKeyStamp = '~';
  const keep = new Set(p.tracks.flatMap((t) => t.notes.map((n) => n.step)));
  rows = [];
  for (let s = -5 * p.edo; s <= 4 * p.edo; s++) {
    if (
      (!fold && !fiveGuide) ||
      keep.has(s) ||
      (fiveGuide ? inScale(s) : pianoAnchors.has(mod(s - p.tonic, p.edo))) ||
      (!fiveGuide && localStep !== null && Math.abs(localStep - s) <= pianoPrefs.radius)
    )
      rows.push(s);
  }
  indexes = new Map(rows.map((s, i) => [s, i]));
  inputRows = fiveGuide ? rows.filter(inScale) : rows;
  on('#fold', fold || !!fiveGuide);
  $('#fold').title = fiveGuide
    ? uiText('Вернуть сетку · F')
    : uiText('Свернуть сетку · F. Сетка и клавиши · ⌥F или правая кнопка');
  showScaleName();
  showFiveButton();
  geometry();
  paint();
}
function resizeRoll() {
  rollPreview = null;
  const rect = roll.getBoundingClientRect();
  const dpr = window.devicePixelRatio || 1;
  W = Math.round(rect.width);
  H = Math.round(rect.height);
  KEYS = W < 800 ? 92 : 112;
  TOP = 40;
  END = H - (H >= 520 ? 40 : H >= 340 ? 30 : 22);
  $('#canvasArea').style.setProperty('--map-height', H - END + 'px');
  VEL = H < 630 ? 76 : 100;
  BOTTOM = END - VEL;
  // Assigning a backing size clears every pixel, even if the dimension did
  // not change. WKWebView may defer rAF while opening or unoccluding a window.
  const width = Math.round(W * dpr),
    height = Math.round(H * dpr);
  if (roll.width !== width) roll.width = width;
  if (roll.height !== height) roll.height = height;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  if (!p || !W || !H || !rows.length) return;
  geometry();
  draw();
}
function focusNotes(all = false) {
  if(ink.active)return inkFit(all);
  const n = selected.size ? selNotes() : current().notes;
  if (!n.length) {
    centerStep = 0;
    if (all) {
      span = Math.min(16 * ppq, tickTotal());
      scrollXTick = 0;
    }
  } else {
    const pitches = n.map((v) => indexes.get(v.step));
    const lo = Math.min(...pitches),
      hi = Math.max(...pitches);
    centerStep = rows[Math.round((lo + hi) / 2)];
    if (all || rowHeight * (hi - lo + 3) > BOTTOM - TOP)
      rowHeight = clamp(Math.floor((BOTTOM - TOP) / (hi - lo + 5)), 10, 32);
    if (all) {
      const measure = ppq * p.beats_per_bar;
      scrollXTick = Math.floor(Math.min(...n.map((v) => v.start)) / measure) * measure;
      span = Math.ceil(Math.max(...n.map((v) => v.start + v.duration)) / measure) * measure - scrollXTick;
    }
  }
  geometry();
  paint();
}
function zoom(factor, x = KEYS + viewWidth() / 2) {
  const where = tickAt(x);
  span = clamp(span * factor, Math.min(ink.active ? 24 : 2 * ppq, tickTotal()), tickTotal());
  scrollXTick = where - ((x - KEYS) / viewWidth()) * span;
  geometry();
  paint();
}
function panRows(delta, start = closestIndex(centerStep)) {
  if(ink.active)ink.center+=delta*ink.range*.08;
  centerStep = rows[clamp(start + delta, 0, rows.length - 1)];
  geometry();
  paint();
}
function paint() {
  if (!repaint)
    repaint = requestAnimationFrame(() => {
      repaint = 0;
      if (p && W) draw();
    });
}
function box(x, y, w, h, fill, r = 0) {
  ctx.fillStyle = fill;
  if (r > 0) {
    ctx.beginPath();
    ctx.roundRect(x, y, w, h, r);
    ctx.fill();
  } else ctx.fillRect(x, y, w, h);
}
function label(t, x, y, fill, font = fs(), align = 'left', maxWidth) {
  ctx.textAlign = align;
  ctx.textBaseline = 'middle';
  ctx.font = font;
  ctx.fillStyle = fill;
  if (maxWidth === undefined) ctx.fillText(t, x, y);
  else ctx.fillText(t, x, y, maxWidth);
}
function line(x1, y1, x2, y2, c, width = 1) {
  ctx.strokeStyle = c;
  ctx.lineWidth = width;
  ctx.beginPath();
  ctx.moveTo(x1, y1);
  ctx.lineTo(x2, y2);
  ctx.stroke();
}
function crop(x, y, w, h) {
  ctx.save();
  ctx.beginPath();
  ctx.rect(x, y, w, h);
  ctx.clip();
}
function draw() {
  const t = current(),
    accent = color(t),
    bar = p.beats_per_bar * ppq;
  box(0, 0, W, H, '#14171c');
  box(0, 0, W, TOP, '#1b1f26');
  box(0, BOTTOM, W, VEL, '#14171d');
  box(0, BOTTOM, KEYS, VEL, '#1b1f26');
  const heldSteps = new Set([...held.values()].map((v) => v.step));
  if (window.LADA_VST) for (const step of vstHeldSteps) heldSteps.add(step);
  if (keysOpen) illuminateBoard(heldSteps);
  if(ink.active && ink.face) inkFloor(accent,heldSteps);
  else if(ink.active) inkBackdrop(t,accent,heldSteps);
  else drawStepRows(t,accent,heldSteps);
  laneHeader(accent);
  crop(KEYS, 0, viewWidth() + 1, END);
  if (intervalGuide.open) drawIntervals();
  if (p.loop_on) {
    const l = xAt(p.loop_start),
      r = xAt(p.loop_end);
    box(l, 0, r - l, TOP, '#212e2e');
    box(l, 0, r - l, 3, '#77caaa');
    box(l, 0, Math.min(7, r - l), 8, '#87e3bf');
    box(r - 7, 0, 7, 8, '#87e3bf');
  }
  if (pickPlayback) {
    const l = xAt(pickPlayback.from),
      r = xAt(pickPlayback.to);
    box(l, 0, r - l, TOP, '#493724');
    box(l, 0, r - l, 3, '#ffca88');
  }
  const gridTop=ink.active ? ink.showX&&!ink.face ? TOP : BOTTOM : TOP;
  let unit = grid() === 1 ? 240 : grid();
  while ((unit * viewWidth()) / span < 6 && unit < ppq) unit *= 2;
  for (let tick = Math.floor(scrollXTick / unit) * unit; tick <= scrollXTick + span; tick += unit) {
    const x = Math.round(xAt(tick));
    if (tick % ppq !== 0) box(x, gridTop, 1, END - gridTop, '#ffffff08');
  }
  const pixels = (ppq * viewWidth()) / span;
  const rulerY = p.markers.length ? 28 : TOP / 2 + 2;
  for (const [i, marker] of p.markers.entries()) {
    const x = Math.round(xAt((marker.bar - 1) * bar));
    const end = p.markers[i + 1]?.bar ?? p.bars + 1;
    const width = Math.round(xAt((end - 1) * bar)) - x;
    if (x > W || x + width < KEYS) continue;
    box(x + 2, 7, 2, 9, '#87e3bf');
    if (width < 29) continue;
    crop(x + 7, 4, width - 10, 15);
    label(marker.name, x + 9, 12, '#a2e3cc', '560 11px -apple-system,sans-serif');
    ctx.restore();
  }
  const skip = Math.max(1, 2 ** Math.ceil(Math.log2(52 / (pixels * p.beats_per_bar))));
  for (let b = Math.floor(scrollXTick / ppq); b <= (scrollXTick + span) / ppq; b++) {
    const x = Math.round(xAt(b * ppq)),
      measure = b % p.beats_per_bar === 0;
    if (measure || pixels > 9) box(x, gridTop, 1, END - gridTop, measure ? '#505866' : '#333944');
    if (measure && gridTop < BOTTOM && ((b / p.beats_per_bar) % 2 === 1) && pixels * p.beats_per_bar > 34)
      box(x + 1, gridTop, Math.round(pixels * p.beats_per_bar) - 1, END - gridTop, '#b7caff06');
    if (measure && (b / p.beats_per_bar) % skip === 0) {
      label(1 + b / p.beats_per_bar, x + 8, rulerY, '#e1e6ed', fs(12));
      box(x, TOP - 9, 1, 9, '#767e88');
    } else if (!measure && pixels >= 42) {
      const beat = (b % p.beats_per_bar) + 1;
      const count = Math.floor(b / p.beats_per_bar) + 1;
      label(count + '.' + beat, x + 6, rulerY, '#9ca9b9', fs(10));
      box(x, TOP - 6, 1, 6, '#626974');
    }
  }
  for (const u of [0.25, 0.5, 0.75]) box(KEYS, Math.round(BOTTOM + VEL * u), W, 1, '#ffffff09');
  box(KEYS, TOP - 1, W, 1, '#3b4048');
  box(KEYS, BOTTOM, W, 1, '#3b4048');
  if (drag?.kind === 'loop') {
    const [start, end] = loopBounds();
    box(xAt(start), 0, xAt(end) - xAt(start), TOP, '#87e3bf40');
  }
  ctx.restore();
  const drafts = drag?.draft;
  const mutedIDs = drafts ? new Set(drafts.map((n) => n.id)) : null;
  const visible = visibleNotes(t);
  const ns = drafts ? [...visible.filter((n) => !mutedIDs.has(n.id)), ...drafts] : visible;
  crop(KEYS, TOP, W-KEYS-9, BOTTOM - TOP);
  const dense = ns.length > viewWidth() / 3;
  if(ink.active) inkScene(t,accent,ns,dense);
  else drawStepNotes(t,accent,ns,dense);
  ctx.restore();
  crop(KEYS, BOTTOM + 1, viewWidth(), VEL - 1);
  if (lowerLane !== 'velocity') drawLane(accent);
  else if (dense) drawVelocityRange(ns, accent);
  else drawVelocityNotes(ns, accent);
  ctx.restore();
  paintLaneGrip();
  box(KEYS - 1, 0, 1, H, '#454952');
  box(W - 9, TOP, 9, BOTTOM - TOP, '#15171a');
  const thumb = Math.max(24, (BOTTOM - TOP) * Math.min(1, ink.active ? ink.range/10800 : pSteps() / rows.length));
  const pos = ink.active ? (4800-ink.center-ink.range/2)/Math.max(1,10800-ink.range) : (rows.length - 1 - topIndex) / Math.max(1, rows.length - pSteps());
  box(W - 7, TOP + pos * (BOTTOM - TOP - thumb), 5, thumb, '#535965', 2);
  paintOverview(t);
  updateHead();
}
// Summarize velocity inside a narrow column using its range and mean.
// The unrounded tick positions remain available to zoom and editing gestures.
function drawVelocityRange(notes, accent) {
  const stride = 3,
    columns = new Array(Math.ceil(viewWidth() / stride));
  for (const n of notes) {
    const index = Math.floor((xAt(n.start) - KEYS) / stride);
    if (index < 0 || index >= columns.length) continue;
    const col = (columns[index] ??= { lo: 128, hi: 0, total: 0, count: 0, sel: false });
    col.lo = Math.min(col.lo, n.velocity);
    col.hi = Math.max(col.hi, n.velocity);
    col.total += n.velocity;
    col.count++;
    col.sel ||= selected.has(n.id);
  }
  const y = (v) => Math.round(END - 6 - ((VEL - 18) * v) / 127);
  columns.forEach(({ lo, hi, total, count, sel }, i) => {
    const x = KEYS + stride * i,
      bottom = y(lo),
      top = y(hi);
    box(x, bottom, 2, END - 6 - bottom, accent + '42');
    box(x, top, 2, Math.max(1, bottom - top), accent + '9d');
    box(x, y(total / count) - 1, 2, 2, sel ? '#ffffff' : accent);
  });
}
function drawNote(n, t, ghost, recording = false) {
  const x = xAt(n.start) + 1,
    y = yAt(n.step) + 2,
    w = noteWidth(n),
    h = rowHeight - 4;
  if (!Number.isFinite(y) || y < TOP - h || y >= BOTTOM || x + w < KEYS || x > W) return;
  const c = recording ? '#ff949a' : color(t),
    sel = !ghost && selected.has(n.id),
    hot = !ghost && !drag && !recording && rollPreview?.id === n.id,
    r = Math.min(2.6, w / 2, h / 2);
  if (ghost) {
    box(x, y, w, h, c + '21', r);
    box(x + 1, y + h - 2, w - 2, 1, c + '79');
    return;
  }
  box(x, y, w, h, sel ? '#f4fcff' : c, r);
  if (!sel) box(x, y, w, h, 'rgba(11,14,18,' + 0.34 * (1 - n.velocity / 127) + ')', r);
  if (sel && w > 6) box(x + 2, y + 2, w - 4, h - 4, c, Math.max(1, r - 1));
  if (hot) box(x, y, w, h, tool === 'erase' ? '#fa736fce' : '#ffffff43', r);
  if (!sel && w > 8 && h > 6) {
    box(x + 1, y + 1, w - 2, 1, '#ffffff38');
    box(x + 1, y + h - 1, w - 2, 1, '#11171d33');
  }
  const text =
    keyboardMode === 'degree'
      ? degreeName(n.step)
      : keyboardMode === 'spelling'
        ? spelled(n.step).name
        : signed(n.step);
  const titleWidth = Math.max(29, Math.ceil(text.length * 6.1) + 11);
  if (hasExpression(n) && w > 8 && h > 5) {
    const offset = w > titleWidth + 28 && h > 13 ? titleWidth : 0;
    if (offset) label(text, x + 6, y + h / 2, '#152927', fs(10), 'left', offset - 7);
    if (n.modulation) {
      const l = x + offset + 3,
        span = w - offset - 7;
      for (const axis of depthNames) {
        const curve = n.modulation[axis];
        if (!curve?.length) continue;
        ctx.beginPath();
        for (const b of withEnds(relativeCurve(curve, axis))) {
          const magnitude = (b.cents + neutralValue(axis)) / 127;
          ctx.lineTo(l + span * b.at, y + h - 2 - (h - 4) * magnitude);
        }
        ctx.lineWidth = 1.1;
        ctx.strokeStyle = axis === 'pressure' ? '#113f8bb0' : '#782965b0';
        ctx.stroke();
      }
    }
    if (n.bend?.length) bendThumbnail(ctx, n.bend, x + offset + 3, y + 1, w - offset - 7, h - 2);
  } else if (w > titleWidth - 3 && h > 12) {
    const fine = n.fine ? ' ' + signed(fmt(n.fine, 1)) + '¢' : '';
    const display = fine && w > titleWidth + fine.length * 7 ? text + fine : text;
    label(display, x + 5, y + h / 2, '#101e25', fs(h >= 16 ? 11 : 10), 'left', w - 10);
  }
  if (hot && rollPreview.edge)
    box(rollPreview.edge === 'start' ? x : x + w - 3, y, 3, h, '#f8fafc', 1);
  if (w > 18 && h > 10 && (sel || drag?.id === n.id)) {
    box(x + 3, y + 3, 1.5, h - 6, '#1126279c');
    box(x + w - 4.5, y + 3, 1.5, h - 6, '#1126279c');
  }
}

function point(e) {
  const r = roll.getBoundingClientRect();
  return { x: e.clientX - r.left, y: e.clientY - r.top };
}
function hit(x, y) {
  if(ink.active)return inkInside(x,y) ? inkHits(x,y)[0]?.n : undefined;
  if (x < KEYS || y < TOP || y >= BOTTOM) return;
  const step = stepAt(y);
  return notesBetween(current(), tickAt(x - 8), tickAt(x + 1)).findLast(
    (n) => n.step === step && x >= xAt(n.start) && x <= xAt(n.start) + noteWidth(n) + 2,
  );
}
function snap(tick, mode = 'round') {
  return Math[mode](tick / grid()) * grid();
}
// Keep a usable move target on short notes. Zoom in to edit both edges.
function noteEdge(n, x) {
  const width = noteWidth(n),
    dx = x - xAt(n.start);
  if (width >= 14 && dx < Math.min(7, width * 0.26)) return 'start';
  return width - dx < Math.min(7, width * (width >= 14 ? 0.26 : 0.37)) ? 'end' : null;
}
function resizedNote(n, left, right, fixed) {
  const out = { ...n, start: n.start + left, duration: n.duration + right - left };
  if (!fixed || (!left && !right)) return out;
  const lo = left / n.duration,
    hi = 1 + right / n.duration;
  out.modulation = mapControls(n.modulation, (line) => curveSlice(withEnds(line), lo, hi));
  if (!n.bend?.length) return out;
  const points = [{ at: 0, cents: bendAt(n.bend, clamp(lo, 0, 1)) }];
  for (const b of withEnds(n.bend)) {
    const at = (b.at - lo) / (hi - lo);
    if (at > 1e-10 && at < 1 - 1e-10) points.push({ at, cents: b.cents });
  }
  points.push({ at: 1, cents: bendAt(n.bend, clamp(hi, 0, 1)) });
  out.bend = points;
  return out;
}
function select(ids) {
  selected = new Set(ids);
  selectionInfo();
  paint();
}
function bare({ step, start, duration, velocity, fine = 0, bend, modulation }) {
  return { step, start, duration, velocity, fine, bend, modulation };
}
function eraseAt(x, y) {
  const n = hit(x, y);
  if (n) {
    drag.erased.add(n.id);
    selected = new Set(drag.erased);
    paint();
  }
}
function velocityAt(x, y) {
  const d = drag,
    dx0 = d.last || d.x0;
  let changed = false;
  for (const n of notesBetween(current(), tickAt(Math.min(x, dx0) - 10), tickAt(Math.max(x, dx0) + 10))) {
    if (d.limit && !selected.has(n.id)) continue;
    const px = xAt(n.start) + 3;
    if (px < Math.min(x, dx0) - 6 || px > Math.max(x, dx0) + 6) continue;
    const v = clamp(Math.round(((END - y - 6) / (VEL - 18)) * 127), 1, 127);
    d.changes.set(n.id, { ...n, velocity: v });
    changed = true;
  }
  d.last = x;
  if (changed) {
    d.draft = [...d.changes.values()];
    paint();
  }
}
function loopBounds() {
  if (drag.edge === 'start') return [clamp(snap(tickAt(drag.x)), 0, p.loop_end - 60), p.loop_end];
  if (drag.edge === 'end') return [p.loop_start, clamp(snap(tickAt(drag.x)), p.loop_start + 60, tickTotal())];
  const l = clamp(snap(tickAt(Math.min(drag.x0, drag.x))), 0, tickTotal() - 60);
  const r = clamp(snap(tickAt(Math.max(drag.x0, drag.x))), l + 60, tickTotal());
  return [l, r];
}
function loopEdge(x) {
  if (!p.loop_on) return null;
  const a = Math.abs(xAt(p.loop_start) - x),
    b = Math.abs(xAt(p.loop_end) - x);
  if (Math.min(a, b) > 7) return null;
  return a <= b ? 'start' : 'end';
}
function moveGroup(ns, timeDelta, stepDelta) {
  const lo = Math.min(...ns.map((n) => n.start)),
    hi = Math.max(...ns.map((n) => n.start + n.duration));
  const indices = ns.map((n) => indexes.get(n.step));
  const dt = clamp(timeDelta, -lo, tickTotal() - hi);
  const ds = clamp(stepDelta, -Math.min(...indices), rows.length - 1 - Math.max(...indices));
  return ns.map((n, i) => ({ ...n, start: n.start + dt, step: rows[indices[i] + ds] }));
}
function edgeScroll(d) {
  if (
    !['draw', 'resize', 'move', 'marquee', 'loop', 'automation', 'contour'].includes(d.kind) ||
    d.scrollFrame ||
    !d.moved
  )
    return;
  const xSpeed = clamp((d.x - (W - 25)) / 20, 0, 1) - clamp((KEYS + 18 - d.x) / 20, 0, 1);
  const ySpeed = ['move', 'marquee', 'draw', 'contour'].includes(d.kind)
    ? clamp((TOP + 10 - d.y) / 13, 0, 1) - clamp((d.y - (BOTTOM - 10)) / 13, 0, 1)
    : 0;
  if (!xSpeed && !ySpeed) return;
  d.scrollFrame = requestAnimationFrame((time) => {
    d.scrollFrame = 0;
    if (drag !== d) return;
    const ms = clamp(time - (d.lastFrame ?? time - 16), 1, 45);
    d.lastFrame = time;
    const old = scrollXTick,
      row = topIndex;
    scrollXTick += (xSpeed * ms * span) / 720;
    d.rowShift = (d.rowShift ?? 0) + (ySpeed * ms) / 62;
    const n = Math.trunc(d.rowShift);
    d.rowShift -= n;
    if (n) centerStep = rows[clamp(closestIndex(centerStep) + n, 0, rows.length - 1)];
    geometry();
    if (old !== scrollXTick || row !== topIndex) {
      d.x0 = xAt(d.originTick);
      if (d.kind !== 'loop' && d.kind !== 'automation') d.y0 = yAt(d.step) + d.offset;
      const rect = roll.getBoundingClientRect();
      moveDrag({ clientX: d.x + rect.left, clientY: d.y + rect.top, altKey: d.copy });
    } else if (ySpeed && !n) edgeScroll(d);
  });
}
function fineAtPointer(n, x) {
  const at = n?.bend?.length ? clamp((tickAt(x) - n.start) / n.duration, 0, 1) : 0;
  return (n?.fine || 0) + (n?.bend?.length ? bendAt(n.bend, at) : 0);
}

function pitchReadout(step, fine, position) {
  const key = pitch(step, fine);
  const hz = fmt(toHz(step, fine), 2);
  const interval = keyboardMode === 'ratio' ? intervalName(step) : null;
  return interval?.nearest
    ? uiText`${interval.nearest.ratio} · ${fmt(interval.nearest.error, 2)} ¢ · ${hz} Гц`
    : uiText`${key.name} ${signed(key.cents)} ¢  ·  ${hz} Гц  ·  ${signed(step)}${position}`;
}

function showRollHint(x, y, value, change = '') {
  const hint = $('#hint');
  $('#pitchChange').textContent = change;
  $('#hintValue').textContent = value;
  // Place the label on the other side near the right edge. No layout
  // measurement is needed for either language during a fast drag.
  const left = x > Math.max(W / 2, W - 312);
  hint.style.left = left ? 'auto' : x + 12 + 'px';
  hint.style.right = left ? W - x + 12 + 'px' : 'auto';
  hint.style.top = clamp(y - 34, 4, H - 35) + 'px';
  hint.hidden = false;
}

function moveDrag(e) {
  if(drag?.ink)return inkMove(e);
  const pt = point(e),
    x = clamp(pt.x, 0, W),
    y = clamp(pt.y, 0, H);
  lastPoint = { x, y };
  if(!drag && ink.active && inkHover(e,x,y))return;
  const d = drag;
  const oldHover = hoverStep;
  hoverStep = y >= TOP && y < BOTTOM ? stepAt(y) : null;
  if (!d) {
    const n = hit(x, y);
    updateRollPreview(e, x, y, n);
    if (fiveGuide && hoverStep !== null && x >= KEYS && x < W - 9 && !n && tool === 'draw'
      && !e.shiftKey && !e.metaKey && !e.ctrlKey && !intervalGuide.listen && !e.altKey)
      hoverStep = pencilStep(hoverStep);
    let cursor = { draw: 'crosshair', select: 'default', erase: 'cell', hand: 'grab', contour: 'crosshair' }[
      tool
    ];
    const wasGrip = roll.style.cursor === 'row-resize';
    if (laneGrip(y)) cursor = 'row-resize';
    else if (y >= END) cursor = x < KEYS ? 'pointer' : mapEdge(x) ? 'ew-resize' : 'grab';
    else if (x >= W - 9) cursor = 'grab';
    else if (y >= BOTTOM)
      cursor =
        x < KEYS
          ? 'pointer'
          : lowerLane === 'velocity'
            ? 'ns-resize'
            : nearControl(x, y)
              ? 'move'
              : 'crosshair';
    else if (y < TOP && x >= KEYS && loopEdge(x)) cursor = 'ew-resize';
    else if (x < KEYS || y < TOP) cursor = 'pointer';
    else if (n && tool !== 'erase' && tool !== 'hand' && tool !== 'contour')
      cursor = noteEdge(n, x) ? 'ew-resize' : 'move';
    if (intervalGuide.open) {
      updateIntervalInfo(x, y);
      if (ink.active && inkInside(x,y))return;
    if (intervalGuide.listen && x >= KEYS && x < W - 9 && y >= TOP && y < BOTTOM) cursor = 'pointer';
    }
    roll.style.cursor = cursor;
    if (hoverStep !== null) {
      const step = hoverStep;
      const position = x >= KEYS ? '  ·  ' + timeAt(Math.max(0, tickAt(x))) : '';
      $('#hover').textContent = pitchReadout(step, fineAtPointer(n, x), position);
      if (n && cursor === 'ew-resize')
        $('#hover').textContent =
          (noteEdge(n, x) === 'start' ? uiText('Начало') : uiText('Конец')) + uiText(' ноты · ⌥ сохранить время кривых');
      if (x < KEYS)
        $('#hover').textContent =
          uiText`${spelled(step).name} · ${signed(step)}　${fmt(toHz(step), 2)} Гц · ⇧ соседи · ⌥ лад · ПКМ метка`;
    } else if (rollPreview?.velocity && y >= BOTTOM && y < END) {
      $('#hover').textContent = timeAt(rollPreview.start) + '  ·  ' + uiText('Сила ') + rollPreview.velocity;
    } else if (y >= END) {
      $('#hover').textContent = x < KEYS
        ? lab('Show the whole timeline · ⇧⌘0', 'Показать весь проект по времени · ⇧⌘0')
        : lab('Drag to pan · Drag edges to zoom · Double-click to fit', 'Тяните за центр для сдвига, за края для масштаба · Двойной щелчок покажет всё');
    } else if (x < KEYS && y < TOP) $('#hover').textContent = uiText('Щелчок · подписи клавиш　⌥F · сетка и метки');
    else if (y >= BOTTOM && y < END && x >= KEYS && lowerLane !== 'velocity') {
      const tick = clamp(Math.round(tickAt(x)), 0, tickTotal());
      $('#hover').textContent = timeAt(tick) + ' · ' + laneLabel(laneValue(lanePoints(), tick));
    } else $('#hover').textContent = '';
    if (laneGrip(y))
      $('#hover').textContent = lab('Drag to resize · Double-click to reset', 'Тяните для изменения высоты · Двойной щелчок для сброса');
    if (oldHover !== hoverStep || wasGrip !== laneGrip(y)) paint();
    return;
  }
  d.x = x;
  d.y = y;
  d.copy = !!e.altKey;
  const moved = Math.abs(x - d.x0) + Math.abs(y - d.y0) > 3;
  d.moved ||= moved;
  edgeScroll(d);
  if (d.kind === 'contour') moveGesture(d);
  if (d.kind === 'erase') eraseAt(x, y);
  if (d.kind === 'velocity') velocityAt(x, y);
  if (d.kind === 'automation') moveControl(d, e);
  if (d.kind === 'pan') {
    scrollXTick = d.left - ((x - d.x0) * span) / viewWidth();
    panRows(Math.round((y - d.y0) / rowHeight), d.center);
  }
  if (d.kind === 'overview') moveMap(d, x);
  if (d.kind === 'laneHeight' && d.moved) changeLaneHeight(d.size + d.y0 - y);
  if (d.kind === 'scroll') {
    const index = Math.round((1 - (y - TOP) / (BOTTOM - TOP)) * (rows.length - 1));
    centerStep = rows[clamp(index, 0, rows.length - 1)];
    if(ink.active)ink.center=4800-(y-TOP)*10800/(BOTTOM-TOP);
    geometry();
  }
  const step = stepAt(clamp(y, TOP, BOTTOM - 1));
  if (d.kind === 'key' && d.step !== step) {
    d.step = step;
    rpc('off', { token: 9000 });
    preview(step, { seconds: 30, token: 9000 });
  }
  if (d.kind === 'draw' && d.moved) {
    const n = d.draft[0];
    hoverStep = pencilStep(step);
    n.duration = clamp(snap(tickAt(x)) - n.start, grid() === 1 ? 10 : grid(), tickTotal() - n.start);
    if (hoverStep !== n.step) {
      n.step = hoverStep;
      preview(hoverStep);
    }
  }
  if (d.kind === 'marquee') {
    const xMin = Math.min(x, d.x0),
      xMax = Math.max(x, d.x0),
      yMin = Math.min(y, d.y0),
      yMax = Math.max(y, d.y0);
    const add = notesBetween(current(), tickAt(xMin), tickAt(xMax)).filter(
      (n) =>
        yAt(n.step) < yMax &&
        yAt(n.step) + rowHeight > yMin &&
        xAt(n.start) < xMax &&
        xAt(n.start + n.duration) > xMin,
    );
    selected = new Set([...d.previous, ...add.map((n) => n.id)]);
    selectionInfo();
  }
  if ((d.kind === 'move' || d.kind === 'resize') && d.moved) {
    const dt = snap(((x - d.x0) * span) / viewWidth());
    if (d.kind === 'resize') {
      const start = d.edge === 'start',
        delta = clamp(dt, d.minDelta, d.maxDelta);
      d.leftMove = start ? delta : 0;
      d.rightMove = start ? 0 : delta;
      d.fixed = !!e.altKey;
      d.draft = d.ns.map((n) => resizedNote(n, d.leftMove, d.rightMove, d.fixed));
    } else {
      d.draft = moveGroup(d.ns, dt, indexes.get(step) - indexes.get(d.step));
      const note = d.draft.find((n) => n.id === d.id);
      if (note.step !== d.played) {
        previewMove(note, d.draft);
        d.played = note.step;
      }
    }
  }
  if (d.draft?.length) {
    const n = d.draft.find((n) => n.id === d.id) || d.draft.at(-1);
    if (d.kind === 'resize') {
      showRollHint(x, y, timeAt(n.start) + ' · ' + tickText(n.duration) + (d.fixed ? ' · ⌥' : ''));
    } else if (d.kind === 'velocity') {
      showRollHint(x, y, uiText('Сила ') + n.velocity);
    } else {
      const cents = d.kind === 'move' ? stepCents(n.step) - stepCents(d.originalStep) : 0;
      const change = cents ? 'Δ ' + signed(fmt(cents).replace(/[.,]0$/, '')) + ' ¢' : '';
      const fine = fineAtPointer(n, x);
      $('#hover').textContent = pitchReadout(n.step, fine, '  ·  ' + timeAt(n.start));
      showRollHint(x, y, uiText`${signed(n.step)} · ${fmt(toHz(n.step, fine), 2)} Гц · ${tickText(n.duration)}`, change);
    }
  }
  paint();
}
// Only preview a chord when its attacks are actually simultaneous.
// The first tone is also the fallback if the MIDI route cannot carry it.
function previewMove(note, group) {
  if (window.LADA_AUDIO) return;
  const tones = [note];
  for (const n of group) {
    if (n.id !== note.id && n.start === note.start) tones.push(n);
    if (tones.length > 16) break;
  }
  if (tones.length <= 16 && !tones.some(hasExpression)) {
    rpc('previewChord', {
      track: trackID,
      notes: tones.map(({ step, fine, velocity }) => ({ step, fine, velocity })),
    }).catch(fail);
    return;
  }
  // Keep the entire gesture on the focused note, including pressure.
  rpc('off', { token: 9824 }).catch(fail);
  preview(note.step, {
    token: 9824,
    velocity: note.velocity,
    fine: note.fine,
    bend: auditionCurve(note, note.bend),
    modulation: auditionControls(note),
    seconds: hasExpression(note) ? clamp(noteSeconds(note), 0.08, 4) : undefined,
  });
}

function pointerDown(e) {
  if (drag || !p || e.button > 2) return;
  rollPreview = null;
  if(ink.active && inkDown(e))return;
  e.preventDefault();
  roll.focus();
  roll.setPointerCapture(e.pointerId);
  const { x, y } = point(e),
    step = stepAt(y),
    n = hit(x, y);
  drag = {
    x0: x,
    y0: y,
    x,
    y,
    step,
    left: scrollXTick,
    originTick: tickAt(x),
    offset: y - yAt(step),
    center: closestIndex(centerStep),
    initial: new Set(selected),
  };
  const d = drag;
  if (x < KEYS && y < BOTTOM && e.button === 2) {
    d.kind = 'piano';
    d.pick = y < TOP ? null : step;
    return;
  }
  if (x < KEYS && y < TOP) {
    d.kind = 'none';
    cycleKeys();
    return;
  }
  if (y >= END) {
    if (x < KEYS) {
      d.kind = 'showTimeline';
      return;
    }
    startMapDrag(d, x);
    moveDrag(e);
    return;
  }
  if (y < TOP) {
    d.kind = 'loop';
    d.edge = loopEdge(x);
    return;
  }
  if (laneGrip(y)) {
    d.kind = 'laneHeight';
    d.size = VEL;
    d.previousSize = laneSizes[laneProjection()];
    roll.style.cursor = 'row-resize';
    paint();
    return;
  }
  if (x >= W - 9) {
    d.kind = 'scroll';
    moveDrag(e);
    return;
  }
  if (y >= BOTTOM) {
    if (x < KEYS) {
      d.kind = y < END ? 'laneMenu' : 'none';
      return;
    }
    if (lowerLane !== 'velocity') {
      startControl(d, e);
      return;
    }
    d.kind = 'velocity';
    d.changes = new Map();
    d.limit = e.shiftKey && selected.size > 0;
    velocityAt(x, y);
    return;
  }
  if (x < KEYS) {
    if (e.shiftKey) {
      d.kind = 'none';
      expandRows(step);
      return;
    }
    if (e.altKey) {
      d.kind = 'none';
      toggleDegree(step);
      return;
    }
    d.kind = 'key';
    preview(step, { seconds: 30, token: 9000 });
    return;
  }
  if (intervalGuide.open && e.button === 0 && (intervalGuide.listen || (e.altKey && !n && tool === 'draw'))) {
    d.kind = 'none';
    hearInterval(x, step);
    return;
  }
  if (tool === 'hand' || e.button === 1) {
    d.kind = 'pan';
    roll.style.cursor = 'grabbing';
    return;
  }
  if (tool === 'erase' || e.button === 2) {
    d.kind = 'erase';
    d.erased = new Set();
    eraseAt(x, y);
    return;
  }
  if (tool === 'contour' && !e.shiftKey && !e.metaKey && !e.ctrlKey) {
    startGesture(d);
    return;
  }
  if (n) {
    if ((e.metaKey || e.ctrlKey) && tool === 'draw') {
      d.kind = 'none';
      splitNotes(snap(tickAt(x)), [n]);
      return;
    }
    if (e.shiftKey && selected.has(n.id)) {
      d.kind = 'none';
      selected.delete(n.id);
      selectionInfo();
      paint();
      return;
    }
    if (!selected.has(n.id)) {
      if (!e.shiftKey) selected.clear();
      selected.add(n.id);
    }
    d.edge = noteEdge(n, x);
    d.kind = d.edge ? 'resize' : 'move';
    d.id = n.id;
    d.originalStep = n.step;
    d.ns = selNotes();
    if (d.edge) {
      const shortest = Math.min(...d.ns.map((v) => v.duration));
      d.minDelta = d.edge === 'start' ? -Math.min(...d.ns.map((v) => v.start)) : 1 - shortest;
      d.maxDelta =
        d.edge === 'start' ? shortest - 1 : tickTotal() - Math.max(...d.ns.map((v) => v.start + v.duration));
    }
    d.played = n.step;
    previewMove(n, d.ns);
    selectionInfo();
    paint();
    return;
  }
  if (tool === 'select' || e.shiftKey || e.metaKey || e.ctrlKey) {
    d.kind = 'marquee';
    d.previous = e.shiftKey ? [...selected] : [];
    select(d.previous);
    return;
  }
  d.kind = 'draw';
  d.draft = [pencilNote(x, step)];
  preview(d.draft[0].step);
  select([]);
}
function endDrag(e, cancel = false) {
  if(drag?.ink)return finishInk(e,cancel);
  if (!drag) return;
  const d = drag;
  if (d.scrollFrame) cancelAnimationFrame(d.scrollFrame);
  const bounds = d.kind === 'loop' ? loopBounds() : null;
  drag = null;
  $('#hint').hidden = true;
  if (d.kind === 'overview') {
    if (cancel) {
      scrollXTick = d.left;
      span = d.initialSpan;
      geometry();
    }
    roll.style.cursor = d.edge ? 'ew-resize' : 'grab';
    paint();
    return;
  }
  if (d.kind === 'laneHeight') {
    if (cancel) changeLaneHeight(d.previousSize);
    roll.style.cursor = 'default';
    paint();
    return;
  }
  if (d.kind === 'showTimeline' && !cancel && !d.moved) fullTimeline();
  if (d.kind === 'key') rpc('off', { token: 9000 });
  if (cancel) {
    $('#hover').textContent = '';
    select(d.initial);
    return;
  }
  if (d.kind === 'loop') {
    if (d.moved) settings({ loop_on: true, loop_start: bounds[0], loop_end: bounds[1] }, uiText('Границы петли'));
    else transport('seek', clamp(snap(tickAt(d.x)), 0, tickTotal() - 1));
  }
  if (d.kind === 'draw') writeNotes(d.draft, uiText('Добавлена нота'));
  if (d.kind === 'contour') finishGesture(d);
  if (d.kind === 'laneMenu' && !d.moved) laneMenu();
  if (d.kind === 'piano' && !d.moved) pianoPanel(d.pick);
  if (d.kind === 'automation' && d.changed) {
    edit(laneLabels[d.lane], [{ op: 'automation', track: d.channel, lane: d.lane, points: d.nodes }]);
  }
  if (d.kind === 'erase' && d.erased.size) remove([...d.erased]);
  if (d.kind === 'resize' && (d.leftMove || d.rightMove)) {
    edit(d.edge === 'start' ? uiText('Начало нот') : uiText('Конец нот'), [
      {
        op: 'resize',
        track: trackID,
        ids: d.ns.map((n) => n.id),
        left: d.leftMove,
        right: d.rightMove,
        fixed_bend: d.fixed,
      },
    ]);
  }
  if (['move', 'velocity'].includes(d.kind) && d.draft?.length) {
    if (d.kind === 'move' && e.altKey) writeNotes(d.draft, uiText('Копия нот'));
    else revise(d.draft, d.kind === 'velocity' ? uiText('Сила нот') : uiText('Перенос нот'));
  }
  paint();
}
function bindRoll() {
  new ResizeObserver(resizeRoll).observe($('#canvasArea'));
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) resizeRoll();
  });
  window.addEventListener('focus', resizeRoll);
  roll.addEventListener('pointerdown', pointerDown);
  roll.addEventListener('pointermove', moveDrag);
  roll.addEventListener('pointerup', (e) => endDrag(e));
  roll.addEventListener('pointercancel', (e) => endDrag(e, true));
  roll.addEventListener('lostpointercapture', (e) => {
    if (drag) endDrag(e, true);
  });
  roll.addEventListener('pointerleave', () => {
    if(!drag)ink.hover=null;
    if (!drag && roll.style.cursor === 'row-resize') roll.style.cursor = 'default';
    rollPreview = null;
    hoverStep = null;
    if (intervalGuide.open) updateIntervalInfo();
    $('#hover').textContent = '';
    paint();
  });
  roll.oncontextmenu = (e) => e.preventDefault();
  roll.addEventListener('dblclick', (e) => {
    const { x, y } = point(e);
    if (intervalGuide.listen && x >= KEYS && y >= TOP && y < BOTTOM) return;
    if (y >= END) return fullTimeline();
    if (laneGrip(y)) return changeLaneHeight(null);
    if (y < TOP && x >= KEYS) {
      settings({ loop_start: 0, loop_end: tickTotal() }, uiText('Вся петля'));
      return;
    }
    const n = hit(x, y);
    if (n && tool !== 'erase') {
      select([n.id]);
      notePanel();
    }
  });
  let wheel = 0;
  roll.addEventListener(
    'wheel',
    (e) => {
      e.preventDefault();
      if (drag) return;
      if(ink.active)return inkWheel(e);
      const { x } = point(e);
      if (e.altKey) {
        heightBy(-Math.sign(e.deltaY) * 2);
        return;
      }
      if (e.metaKey || e.ctrlKey) {
        zoom(Math.exp(clamp(e.deltaY, -80, 80) * 0.008), clamp(x, KEYS, W - 9));
        return;
      }
      if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) {
        scrollXTick += ((e.shiftKey && !e.deltaX ? e.deltaY : e.deltaX) * span) / viewWidth();
        geometry();
        paint();
      } else {
        wheel += e.deltaY * (e.deltaMode === 1 ? rowHeight : 1);
        const n = Math.trunc(wheel / rowHeight);
        wheel -= n * rowHeight;
        if (n) panRows(-n);
      }
    },
    { passive: false },
  );
}

function writeNotes(notes, label = uiText('Добавлены ноты')) {
  if (!notes.length) return;
  const id = trackID;
  return edit(label, [{ op: 'write', track: id, notes: notes.map(bare) }], () => {
    if (id === trackID)
      select(Array.from({ length: notes.length }, (_, i) => p.next_note - notes.length + i));
  });
}
function revise(ns, label = uiText('Изменены ноты')) {
  if (ns.length) return edit(label, [{ op: 'revise', track: trackID, notes: ns }]);
}
function remove(ids = [...selected]) {
  if (ids.length) return edit(uiText('Удалены ноты'), [{ op: 'delete', track: trackID, ids }], () => select([]));
}
function splitNotes(tick = Math.round(estimated()), notes = selected.size ? selNotes() : current().notes) {
  const ids = notes.filter((n) => n.start < tick && n.start + n.duration > tick).map((n) => n.id),
    id = trackID;
  if (!ids.length) return fail(uiText('Поставьте курсор внутри разделяемой ноты'));
  return edit(uiText('Разделение нот'), [{ op: 'split', track: id, ids, at: tick }], () => {
    if (id === trackID) select([...ids, ...ids.map((_, i) => p.next_note - ids.length + i)]);
  });
}
function joinNotes() {
  const ns = selNotes(),
    id = trackID;
  if (ns.length < 2) return fail(uiText('Выделите несколько нот на одной высоте'));
  return edit(uiText('Объединение нот'), [{ op: 'join', track: id, ids: ns.map((n) => n.id) }], () => {
    if (id === trackID) select([ns[0].id]);
  });
}
function duplicate() {
  const ns = selNotes();
  if (!ns.length) return;
  const start = Math.min(...ns.map((n) => n.start)),
    end = Math.max(...ns.map((n) => n.start + n.duration));
  const dist = snap(end - start, 'ceil');
  if (end + dist > tickTotal()) return fail(uiText('Не хватает места. Увеличьте число тактов'));
  return writeNotes(
    ns.map((n) => ({ ...n, start: n.start + dist })),
    uiText('Дубликат'),
  );
}
function copySelection(cut = false) {
  const ns = selNotes();
  if (!ns.length) return;
  const start = Math.min(...ns.map((n) => n.start));
  clipboard = ns.map((n) => ({
    ...bare(n),
    start: n.start - start,
    edo: p.edo,
    pitchCents: stepCents(n.step),
  }));
  if (cut) remove();
  else toast(uiText('Скопировано нот · ') + ns.length);
}
function pasteSelection() {
  if (!clipboard.length) return fail(uiText('Сначала скопируйте ноты'));
  const start = snap(estimated());
  const notes = clipboard.map((n) => ({
    ...n,
    step: nearestRow(n.pitchCents ?? (n.step * 1200) / n.edo),
    start: n.start + start,
  }));
  if (notes.some((n) => n.start + n.duration > tickTotal()))
    return fail(uiText('Для вставки нужен более длинный проект'));
  writeNotes(notes, uiText('Вставка'));
}
function inField() {
  return dialog.open || ['INPUT', 'TEXTAREA', 'SELECT'].includes(document.activeElement?.tagName);
}
function clipboardEvent(e) {
  if (inField()) return;
  e.preventDefault();
  if (e.type === 'paste') pasteSelection();
  else {
    copySelection(e.type === 'cut');
    if (e.clipboardData && clipboard.length) e.clipboardData.setData('text/plain', JSON.stringify(clipboard));
  }
}
function quantize(swing = 0, snapScale = false) {
  return edit(uiText('Квантование'), [
    {
      op: 'quantize',
      track: trackID,
      unit: grid(),
      swing,
      snap_scale: snapScale,
      ids: selected.size ? [...selected] : undefined,
    },
  ]);
}
function invertSelection(reverse = false) {
  const ns = selNotes();
  if (!ns.length) return;
  const a = Math.min(...ns.map((n) => n.start)),
    b = Math.max(...ns.map((n) => n.start + n.duration));
  const axis = ns[0].step;
  return revise(
    ns.map((n) =>
      reverse
        ? {
            ...n,
            start: a + b - n.start - n.duration,
            bend: reverseBend(n.bend),
            modulation: mapControls(n.modulation, reverseBend),
          }
        : {
            ...n,
            step: 2 * axis - n.step,
            fine: -n.fine,
            bend: n.bend?.map((b) => ({ ...b, cents: -b.cents })),
          },
    ),
    reverse ? uiText('Ракоход') : uiText('Инверсия'),
  );
}
function firstInputRow() {
  if (!fiveGuide) return closestIndex(baseOctave * p.edo);
  return Math.max(0, inputRows.indexOf(fiveRootStep(p.tonic) + baseOctave * p.edo));
}
const pianoCodes = [
  'KeyZ',
  'KeyX',
  'KeyC',
  'KeyV',
  'KeyB',
  'KeyN',
  'KeyM',
  'Comma',
  'Period',
  'Slash',
  'KeyQ',
  'KeyW',
  'KeyE',
  'KeyR',
  'KeyT',
  'KeyY',
  'KeyU',
  'KeyI',
  'KeyO',
  'KeyP',
];
function toggleRecord() {
  if (armed) {
    if (counting()) transport('pause');
    finishRecord();
    return;
  }
  if (stepEntry) toggleStepEntry();
  if (window.LADA_AUDIO) return fail(uiText('Аудиовыход недоступен'));
  if (!held.size && !scheduledMidi.length) midiEpoch = null;
  captureFrom = performance.now();
  armed = true;
  recorded = [];
  on('#record', true);
  updateSaveBadge();
  toast(
    !keysOpen
      ? uiText('Запись · Z–/ и Q–P. Пробел завершает запись')
      : keyMap?.midi_keys
        ? uiText('Запись · пианино. Пробел завершает запись')
        : uiText('Запись · 40 клавиш. Пробел завершает запись'),
  );
  takeStarted = captureFrom;
  takeOrigin = playing
    ? estimated()
    : p.loop_on && (at < p.loop_start || at >= p.loop_end)
      ? p.loop_start
      : at >= tickTotal()
        ? 0
        : at;
  if (!playing) {
    waitingForCount = monitorSettings.count_bars > 0;
    transport('record', takeOrigin);
  }
}
function toggleStepEntry() {
  if (armed) finishRecord();
  if (playing) transport('pause');
  stepEntry = !stepEntry;
  chord = [];
  on('#stepEntry', stepEntry);
  keyboardMode = stepEntry ? 'input' : pianoPrefs.labels;
  if (window.LADA_VST) {
    vstResetEntry();
    if (stepEntry && vstAcceptsKeys() && !playing && !vstEntryTarget()) {
      paint();
      return toast(uiText('У этой дорожки нет MIDI-канала. Уменьшите номер первого канала.'), true);
    }
  }
  toast(
    stepEntry
      ? window.LADA_VST && vstAcceptsKeys()
        ? uiText('Остановите FL и сыграйте аккорд. Отпустите все клавиши для следующего шага.')
        : keysOpen
          ? uiText('По шагам · ⌥D для выхода')
          : uiText('По шагам · Z–/ и Q–P. Клавиша D для выхода')
      : uiText('Пошаговый ввод выключен'),
  );
  paint();
}
let stepCursor = null;
function stepForward() {
  const next = (stepCursor ?? at) + noteLen();
  if (next >= tickTotal()) {
    stepEntry = false;
    if (window.LADA_VST) vstResetEntry(true);
    keyboardMode = pianoPrefs.labels;
    on('#stepEntry', false);
    toast(uiText('Конец проекта'));
    return;
  }
  stepCursor = next;
  transport('seek', next).finally(() => {
    if (stepCursor === next) stepCursor = null;
  });
}
function keepTake(take, edo) {
  const start = Math.min(...take.map((n) => n.start));
  clipboard = take.map((n) => ({ ...bare(n), start: n.start - start, edo, pitchCents: stepCents(n.step) }));
  toast(uiText('Дубль оставлен в буфере Lada. Вставить в выбранную дорожку — ⌘V'), true);
}
function interruptTake() {
  if (!armed) {
    releaseKeys(false);
    return false;
  }
  releaseKeys(true);
  armed = false;
  on('#record', false);
  const take = recorded;
  recorded = [];
  if (take.length) keepTake(take, p.edo);
  updateSaveBadge();
  paint();
  return take.length > 0;
}
function finishRecord() {
  if (!armed) return;
  releaseKeys(true);
  armed = false;
  on('#record', false);
  if (recorded.length) {
    const take = recorded,
      edo = p.edo;
    recorded = [];
    writeNotes(take, uiText('Запись с клавиатуры')).then(
      () => toast(uiText('Записано нот · ') + take.length),
      () => keepTake(take, edo),
    );
  }
  updateSaveBadge();
  paint();
}
function release(code, save = true, when = performance.now()) {
  const info = held.get(code);
  if (!info) return;
  held.delete(code);
  rpc('off', { token: info.token }).catch(fail);
  if (save && info.entry && stepEntry && !playing && info.track === trackID) {
    const elapsed = Math.max(0, when - info.time);
    chord.push({
      step: info.step,
      velocity: info.velocity,
      fine: info.fine || 0,
      start: stepCursor ?? at,
      duration: Math.min(noteLen(), tickTotal() - (stepCursor ?? at)),
      bend: wheelCurve(info, elapsed),
      modulation: recordedControls(info, elapsed),
    });
    if (!held.size) {
      const notes = chord;
      chord = [];
      writeNotes(notes, uiText('Пошаговый ввод'));
      stepForward();
    }
  }
  if (save && info.record && armed && trackID === info.track) {
    recorded.push(...recordParts(info, true, Math.max(0, when - info.time)));
    updateSaveBadge();
  }
  paint();
}
function releaseKeys(save = true) {
  flushMidiPackets();
  keyPointers.clear();
  if (!save && stepEntry && window.LADA_VST) vstResetEntry(true);
  if (!save) chord = [];
  for (const code of [...held.keys()]) release(code, save);
  pedal.clear();
  deferredKeys.clear();
}
function keyUp(e) {
  release(e.code, true, inputTime(e));
}
function keyDown(e) {
  if (!p || e.defaultPrevented || inField() || e.target.matches?.('input,textarea,select')) return;
  if(inkKeys(e))return;
  const modKey = e.metaKey || e.ctrlKey,
    code = e.code;
  const key = code.replace('Key', '');
  if (e.key === 'Escape') {
    if (drag) endDrag(e, true);
    else if (pickPlayback) transport('pause');
    else if (intervalGuide.listen) listenIntervals(false);
    else if (armed) {
      if (counting()) transport('pause');
      recorded = [];
      releaseKeys(false);
      finishRecord();
    } else if (stepEntry) toggleStepEntry();
    else if (keysOpen) toggleKeyDock();
    else if (localStep !== null) expandRows(null);
    else select([]);
    return;
  }
  if (modKey) {
    const actions = {
      Z: () => historyStep(e.shiftKey),
      Y: () => historyStep(true),
      A: () => select(current().notes.map((n) => n.id)),
      C: () => copySelection(),
      X: () => copySelection(true),
      V: pasteSelection,
      D: duplicate,
      F: guidePanel,
      K: commandPanel,
      S: () => saveFile('lada'),
      O: openProject,
      E: exportPanel,
      N: newProject,
      Equal: () => zoom(1 / 1.3),
      Minus: () => zoom(1.3),
      B: toggleTracks,
      Digit0: () => e.shiftKey ? fullTimeline() : focusNotes(true),
    };
    if (actions[key]) {
      e.preventDefault();
      if (!e.repeat) actions[key]();
    }
    return;
  }
  if (code === 'Space' || code === 'Enter') {
    if (e.target.closest?.('#keyBoard button')) return;
    e.preventDefault();
    if (e.repeat) return;
    if (code === 'Enter') transport('stop');
    else if (e.shiftKey) hearPicked(e.altKey);
    else playPause();
    return;
  }
  if (code === 'Backspace' || code === 'Delete') {
    e.preventDefault();
    remove();
    return;
  }
  if (code.startsWith('Arrow')) {
    e.preventDefault();
    const ns = selNotes();
    const dir = ['ArrowUp', 'ArrowRight'].includes(code) ? 1 : -1;
    const vert = ['ArrowUp', 'ArrowDown'].includes(code);
    if (!ns.length) {
      if (vert) panRows(dir);
      else transport('seek', clamp(at + dir * noteLen(), 0, tickTotal() - 1));
    } else nudgeNotes(vert, dir, e.shiftKey, e.altKey);
    return;
  }
  if (code === 'KeyN' && e.altKey) {
    e.preventDefault();
    if (!e.repeat) nextNotePanel();
    return;
  }
  if (code === 'KeyR' && e.altKey) {
    e.preventDefault();
    if (!e.repeat) repeatPanel();
    return;
  }
  if (code === 'KeyH' && e.altKey) {
    e.preventDefault();
    if (!e.repeat) glidePanel();
    return;
  }
  if (code === 'KeyJ' && e.altKey) {
    e.preventDefault();
    if (!e.repeat) toggleIntervals();
    return;
  }
  if (code === 'KeyB' && e.altKey) {
    e.preventDefault();
    if (!e.repeat) listeningPanel();
    return;
  }
  if (code === 'KeyI' && e.altKey) {
    e.preventDefault();
    if (!e.repeat) typingPanel();
    return;
  }
  if (code === 'KeyM' && e.altKey) {
    e.preventDefault();
    if (!e.repeat) monitorPanel();
    return;
  }
  if (code === 'KeyM' && e.shiftKey && !keysOpen) {
    e.preventDefault();
    if (!e.repeat) mixPanel();
    return;
  }
  if (keyboardInput(e)) return;
  if (e.repeat) return;
  if (e.key === '?' || (code === 'Slash' && e.shiftKey)) {
    e.preventDefault();
    helpPanel();
    return;
  }
  if (code === 'KeyI' && e.shiftKey) {
    instrumentPanel();
    return;
  }
  if (code === 'KeyT' && e.altKey) {
    e.preventDefault();
    tempoPanel();
    return;
  }
  if (code === 'KeyT' && e.shiftKey) {
    timbrePanel();
    return;
  }
  if (/^Digit[1-5]$/.test(code)) {
    setTool(['draw', 'select', 'erase', 'hand', 'contour'][+code.at(-1) - 1]);
    return;
  }
  if (code === 'Digit0') {
    focusNotes(true);
    return;
  }
  if (code === 'KeyF') {
    if (e.altKey) {
      e.preventDefault();
      pianoPanel();
    } else if (e.shiftKey) arrangePanel();
    else toggleFold();
    return;
  }
  if (code === 'KeyG') {
    if (e.altKey) {
      e.preventDefault();
      morphPanel();
    } else if (e.shiftKey) motifPanel();
    else toggleGhosts();
    return;
  }
  if (code === 'KeyL') {
    e.preventDefault();
    if (e.repeat) return;
    if (e.altKey) hearRepeat();
    else if (e.shiftKey) loopSelection();
    else settings({ loop_on: !p.loop_on }, uiText('Петля'));
    return;
  }
  if (code === 'KeyK') {
    if (e.shiftKey) shapePanel();
    else quantize();
    return;
  }
  if (code === 'KeyS') {
    e.preventDefault();
    if (e.altKey) {
      if (!e.repeat) shiftPanel();
    } else if (e.shiftKey) joinNotes();
    else splitNotes();
    return;
  }
  if (code === 'KeyH') {
    if (e.shiftKey) counterPanel();
    else bendPanel();
    return;
  }
  if (code === 'KeyJ') {
    if (e.shiftKey) intonationPanel();
    else harmonyPanel();
    return;
  }
  if (code === 'KeyA') {
    if (e.shiftKey && !drag) {
      const lanes = Object.keys(laneLabels);
      pickLane(lanes[(lanes.indexOf(lowerLane) + 1) % lanes.length]);
    } else if (!e.shiftKey) toggleRecord();
    return;
  }
  if (code === 'KeyD') {
    toggleStepEntry();
    return;
  }
  if (stepEntry && code === 'Backslash') {
    stepForward();
    return;
  }
  if (['BracketLeft', 'BracketRight'].includes(code)) {
    // A root previewed below A4 runs out of room one octave sooner.
    const bottom = fiveGuide && fiveRootStep(p.tonic) < 0 ? -4 : -5;
    baseOctave = clamp(baseOctave + (code === 'BracketRight' ? 1 : -1), bottom, 3);
    if (fiveGuide) {
      const step = inputRows[firstInputRow()];
      toast('Z · ' + spelled(step).name + ' · ' + fmt(toHz(step), 1) + uiText(' Гц'));
    } else toast(uiText('Клавиатура · A') + (4 + baseOctave));
    paint();
    return;
  }
  const i = pianoCodes.indexOf(code);
  if (i >= 0 && !held.has(code)) {
    e.preventDefault();
    const step = inputRows[firstInputRow() + i];
    if (step === undefined) return;
    beginKey(code, 100 + i, step, e.shiftKey ? 122 : 96, inputTime(e));
  }
}

// CoreMIDI sends MIDI 1.0 channel messages through the native adapter. Incoming
// key numbers are mapped to integer EDO steps before either preview or recording.
let midiRouting = 'midi',
  midiMode = 'steps',
  midiOctave = 0,
  midiRange = 2;
const midiWheel = new Array(16).fill(0);
function wheelCurve(info, elapsed = performance.now() - info.time, motion = info.motion) {
  if (!motion || motion.every((p) => p.cents === 0)) return undefined;
  const duration = Math.max(0.001, elapsed);
  const ticks = info.record ? Math.max(1e-8, playedTicks(info, duration)) : 1;
  const out = [];
  for (const { time, cents } of motion) {
    const at = clamp(info.record ? playedTicks(info, time) / ticks : time / duration, 0, 1);
    if (out.length && out.at(-1).at >= at) out.at(-1).cents = cents;
    else out.push({ at, cents });
  }
  return out;
}
function recordWheel(info, cents, a = info.motion, time = performance.now() - info.time) {
  const last = a.at(-1);
  if (last.cents === cents) return;
  if (time - last.time < 1) {
    last.cents = cents;
    return;
  }
  if (time - last.time > 45) a.push({ time: time - 8, cents: last.cents });
  a.push({ time, cents });
  // Keep the attacks and extremes. Discard the point whose removal gives
  // the smallest pitch change, bounding storage even for dense MIDI streams.
  while (a.length > 62) {
    let best = Infinity,
      index = 1;
    for (let i = 1; i < a.length - 1; i++) {
      const b = a[i - 1],
        m = a[i],
        e = a[i + 1];
      const error = Math.abs(
        m.cents - b.cents - ((e.cents - b.cents) * (m.time - b.time)) / (e.time - b.time),
      );
      if (error < best) {
        best = error;
        index = i;
      }
    }
    a.splice(index, 1);
  }
}
let voiceSerial = 0,
  pendingWheels = false,
  clippedAt = -Infinity;
function managerChannel() {
  return midiRouting === 'lower' ? 0 : midiRouting === 'upper' ? 15 : -1;
}
function midiVoiceId() {
  // Avoid the touch, computer and vertical keyboard token ranges.
  const playing = new Set([...held.values()].map((v) => v.token));
  for (let i = 0; i < 2400; i++) {
    const token = 6600 + (voiceSerial++ % 2399);
    if (!playing.has(token)) return token;
  }
  return null;
}
function combinedWheel(channel, frozen) {
  const manager = managerChannel();
  return (frozen ?? midiWheel[channel]) + (manager >= 0 && channel !== manager ? midiWheel[manager] : 0);
}
function limitedWheel(cents) {
  if (Math.abs(cents) > 1200.001 && performance.now() - clippedAt > 5000) {
    clippedAt = performance.now();
    toast(uiText('Изгиб внутри ноты ограничен одной октавой в обе стороны'), true);
  }
  return clamp(cents, -1200, 1200);
}
function sendGlides() {
  pendingWheels = false;
  const values = [...held.values()]
    .filter((v) => v.channel !== undefined && v.token >= 6600 && v.token < 9000)
    .slice(-24)
    .map((v) => [v.token, v.wheel, ...v.touch]);
  if (values.length) rpc('glides', { values }).catch(fail);
}
function changeWheel(channel, cents, when = performance.now()) {
  if (midiWheel[channel] === cents) return;
  midiWheel[channel] = cents;
  const manager = managerChannel();
  let live = false;
  for (const entry of held.values()) {
    if (entry.channel === undefined || (entry.channel !== channel && channel !== manager)) continue;
    const value = limitedWheel(combinedWheel(entry.channel, entry.frozen) + entry.bias);
    if (value === entry.wheel) continue;
    entry.wheel = value;
    live = true;
    if (entry.record || entry.entry) recordWheel(entry, value, entry.motion, Math.max(0, when - entry.time));
  }
  if (live) pushGlides();
}
const pedal = new Set(),
  deferredKeys = new Set();
const sustained = (channel) => pedal.has(channel) || pedal.has(managerChannel());
function midiStep(key) {
  const half = key - 69;
  if (midiMode === 'octave') return octaveStep(key, midiOctave);
  if (midiMode === 'near') return nearestRow(half * 100) + midiOctave * p.edo;
  if (midiMode === 'scale' && p.scale.length) {
    const len = p.scale.length;
    return p.tonic + p.edo * (Math.floor(half / len) + midiOctave) + p.scale[mod(half, len)];
  }
  return half + midiOctave * p.edo;
}
window.ladaMidi = (status, key, velocity, when = performance.now()) => {
  const channel = status & 15,
    type = status >> 4,
    manager = managerChannel();
  if ((channel === 9 && manager < 0) || !p) return;
  if (dialog.open) waveMidi?.(channel, type, key, velocity);
  const code = 'midi' + channel + '-' + key;
  if (type === 13) return changeTouch(channel, 0, key, when);
  if (type === 11 && key === 74) return changeTouch(channel, 1, velocity, when);
  if (type === 14) {
    const range = channel === manager ? 2 : midiRange;
    changeWheel(channel, ((velocity * 128 + key - 8192) / 8192) * range * 100, when);
    return;
  }
  if (type === 11) {
    if (key === 64 || key === 121) {
      if (key === 64 && velocity >= 64) pedal.add(channel);
      else {
        if (channel === manager && key === 121) pedal.clear();
        else pedal.delete(channel);
        for (const k of [...deferredKeys]) {
          const v = held.get(k);
          if (!v || !sustained(v.channel)) {
            deferredKeys.delete(k);
            release(k, true, when);
          }
        }
      }
    }
    if (key === 121) {
      if (channel === manager)
        for (let c = 0; c < 16; c++)
          if (c !== manager) {
            changeWheel(c, 0, when);
            resetTouch(c, when);
          }
      changeWheel(channel, 0, when);
      resetTouch(channel, when);
    }
    if (key === 120 || key === 123) {
      for (const [k, v] of [...held])
        if (v.channel !== undefined && (v.channel === channel || channel === manager)) {
          release(k, true, when);
          deferredKeys.delete(k);
        }
      if (channel === manager) pedal.clear();
      else pedal.delete(channel);
    }
    return;
  }
  if (type === 8 || (type === 9 && !velocity)) {
    const v = held.get(code);
    if (!v) return;
    v.released = true;
    if (!sustained(channel)) release(code, true, when);
    else if (manager >= 0 && channel !== manager) {
      // A member is free to carry a different note while the pedal rings.
      // Freeze its per-note bend, but keep listening to the manager.
      v.frozen = midiWheel[channel];
      held.delete(code);
      const ringing = 'ring' + v.token;
      held.set(ringing, v);
      deferredKeys.add(ringing);
    } else deferredKeys.add(code);
    return;
  }
  if (type !== 9 || dialog.open) return;
  const initial = combinedWheel(channel);
  let step = midiStep(key),
    fine = 0,
    bias = 0;
  if (midiMode === 'hz') {
    const target = (key - 69 + 12 * midiOctave) * 100 + 1200 * Math.log2(440 / p.reference_hz) + initial;
    step = nearestRow(target);
    const residual = target - stepCents(step);
    fine = clamp(residual, -100, 100);
    bias = residual - fine - initial;
  }
  if (step < -5 * p.edo || step > 4 * p.edo) return;
  if (held.has(code)) release(code, true, when);
  deferredKeys.delete(code);
  const token = midiVoiceId();
  if (token === null) {
    toast(uiText('Отпустите педаль для следующей группы нот'), true);
    return;
  }
  const wheel = limitedWheel(initial + bias);
  const touch = combinedTouch(channel);
  const attack = takeTick(when);
  held.set(code, {
    token,
    step,
    fine,
    bias,
    channel,
    wheel,
    record: canRecordAttack(when),
    entry: stepEntry && !playing,
    at: attack,
    recordAt: armed ? recordTime(attack, when) : attack,
    track: trackID,
    time: when,
    velocity,
    motion: [{ time: 0, cents: wheel }],
    touch,
    touchMoves: touch.map((value, i) => [{ time: 0, cents: value - (i ? 64 : 0) }]),
  });
  preview(step, { token, velocity, seconds: 30, wheel, fine, touch });
  paint();
};
function drawStepRows(t,accent,heldSteps) {
  const baseKey = firstInputRow();
  const ref = selNotes()[0]?.step ?? p.tonic;
  const ratios = new Map();
  for (const ratio of tune.ratios) {
    const current = ratios.get(ratio.steps);
    if (!current || Math.abs(ratio.error) < Math.abs(current.error)) ratios.set(ratio.steps, ratio);
  }
  crop(0, TOP, W, BOTTOM - TOP);
  for (let r = 0; r <= pSteps(); r++) {
    const s = rows[topIndex - r];
    if (s === undefined) continue;
    const y = TOP + r * rowHeight,
      rel = mod(s - p.tonic, p.edo),
      key = pitch(s);
    const tonic = rel === 0,
      anchor = mod(s, p.edo) === 0;
    const highlight = inScale(s);
    const guide = pianoMarks.get(rel),
      custom = guide ? palette[guide.color] : null;
    const nearby = localStep !== null && Math.abs(s - localStep) <= pianoPrefs.radius;
    const mark = tonic || anchor || !!guide;
    const plain = p.scale.length
      ? !highlight
      : keyboardMode === 'spelling'
        ? !spelled(s).natural
        : Math.abs(key.cents) > 20 || key.name.includes('♯');
    box(0, y, W, rowHeight, plain ? '#15181e' : '#1d2129');
    if (tonic) box(0, y, W, rowHeight, accent + '10');
    if (guide) box(KEYS, y, W - KEYS, rowHeight, custom + '0e');
    if (s === hoverStep || heldSteps.has(s)) box(0, y, W, rowHeight, accent + '10');
    box(0, y, KEYS, rowHeight, plain ? '#22262d' : '#343a44');
    if (tonic) box(0, y, KEYS, rowHeight, accent + '20');
    if (guide) box(0, y, KEYS, rowHeight, custom + '1e');
    if (heldSteps.has(s) || s === hoverStep) box(0, y, KEYS, rowHeight, accent + '24');
    if (mark || (highlight && p.scale.length))
      box(0, y + 1, 3, rowHeight - 2, custom || (tonic ? accent : '#798894'));
    if (nearby) box(KEYS - 4, y, 3, rowHeight, s === localStep ? '#fac385' : '#fac38580');
    box(0, y + rowHeight - 1, W, 1, tonic ? accent + '45' : '#101319');
    const ink = custom || (mark ? accent : plain ? '#a1a8b4' : '#e0e3e7');
    const mid = y + rowHeight / 2;
    if (rowHeight >= 15 || mark || s % 2 === 0) {
      const relStep = s - ref;
      if (keyboardMode === 'ratio') {
        const ratio = tune.preset ? null : ratios.get(mod(relStep, p.edo));
        label(signed(relStep), 9, mid, ratio ? accent : ink, fs(rowHeight < 16 ? 10 : 11));
        label(
          ratio?.ratio || fmt(stepCents(s) - stepCents(s - relStep), 0) + '¢',
          KEYS - 9,
          mid,
          ratio ? accent : '#b1b8c2',
          fs(11),
          'right',
        );
      } else if (keyboardMode === 'spelling') {
        const k = spelled(s);
        const both = k.flat && KEYS > 100;
        label(signed(s), 9, mid, ink, fs(11), 'left', 35);
        if (both) label(k.name, 49, mid, ink, fs(11), 'left', 27);
        label(both ? k.flat : k.name, KEYS - 9, mid, ink, fs(11), 'right', both ? 27 : KEYS - 54);
      } else if (keyboardMode === 'degree') {
        label(signed(s), 8, mid, ink, fs(10));
        const width = KEYS - 52;
        const name = degreeName(s);
        ctx.font = fs(11);
        const font = ctx.measureText(name).width > width ? fs(9) : fs(11);
        ctx.font = font;
        ctx.fillStyle = ink;
        ctx.textAlign = 'right';
        ctx.fillText(name, KEYS - 8, mid, width);
      } else if (keyboardMode === 'input') {
        const index = fiveGuide ? inputRows.indexOf(s) : indexes.get(s);
        const letter = keysOpen ? boardLetter(s) : 'ZXCVBNM,./QWERTYUIOP'[index - baseKey];
        label(letter || '·', 12, mid, letter ? accent : ink, fs(11));
        label(fmt(toHz(s), 1), KEYS - 9, mid, ink, fs(11), 'right');
      } else if (KEYS > 100 && rowHeight >= 16) {
        label(signed(s), 10, mid, ink, fs());
        label(key.name, 52, mid, ink, fs());
        label(key.cents ? signed(key.cents) : '·', KEYS - 9, mid, mark ? accent : '#9ca3af', fs(10), 'right');
      } else {
        label(signed(s), 10, mid, ink, fs(10));
        label(key.name, KEYS - 9, mid, ink, fs(10), 'right');
      }
    }
  }
  ctx.restore();
  const firstHeading = { ratio: uiText('Δ шаг'), input: uiText('Клав.') }[keyboardMode] || uiText('Шаг');
  const secondHeading = {
    spelling: gridName(),
    pitch: KEYS > 100 ? uiText('Нота  ¢') : uiText('Нота'),
    ratio: uiText('Дробь'),
    input: uiText('Гц'),
    degree: uiText('Метка'),
  }[keyboardMode];
  const headingFont = '11px -apple-system,sans-serif';
  ctx.font = headingFont;
  // At plug-in width a three-digit EDO can run into “Step”. Keep the
  // pitch label legible and leave room for the drop-down indicator.
  const fits = (name) =>
    ctx.measureText(firstHeading).width + ctx.measureText(name + ' ▾').width + 26 <= KEYS;
  const heading = keyboardMode === 'spelling' && !fits(secondHeading) ? uiText('Нота') : secondHeading;
  const leftHeading = fits(heading) ? firstHeading : keyboardMode === 'ratio' ? 'Δ' : '';
  label(leftHeading, 10, TOP / 2, '#c7cdd6', headingFont);
  label(heading + ' ▾', KEYS - 8, TOP / 2, '#c7cdd6', headingFont, 'right');
}
function drawStepNotes(t,accent,ns,dense) {
  if (ghosts)
    for (const other of p.tracks)
      if (other !== t) for (const n of visibleNotes(other)) drawNote(n, other, true);
  drawPencilPreview(accent);
  if (drag?.copy && drag.kind === 'move') for (const n of drag.ns) drawNote(n, t, true);
  for (const n of ns) {
    if (dense && (n.duration * viewWidth()) / span < 4) {
      // The usual four-pixel mouse target would hide rests at overview zoom.
      const y = yAt(n.step);
      if (!Number.isFinite(y) || y + rowHeight < TOP || y >= BOTTOM) continue;
      const x = Math.round(xAt(n.start)),
        w = Math.max(1, Math.round(xAt(n.start + n.duration)) - x);
      box(x, y + 2, w, rowHeight - 4, selected.has(n.id) ? accent : accent + 'a0');
      if (selected.has(n.id)) box(x, y + 1, w, 1, '#ffffff');
    } else drawNote(n, t, false);
  }
  if (armed) {
    for (const n of recorded) drawNote(n, t, false, true);
    for (const info of held.values())
      if (info.record && info.track === trackID) {
        for (const live of recordParts(info, false)) drawNote(live, t, false, true);
      }
  }
  if (drag?.kind === 'marquee') {
    const { x, y, x0, y0 } = drag;
    box(x0, y0, x - x0, y - y0, '#87e3bf18');
    ctx.strokeStyle = '#87e3bf';
    ctx.lineWidth = 1;
    ctx.strokeRect(x0, y0, x - x0, y - y0);
  }
  if (!dense && (tool === 'contour' || selected.size)) {
    for (const n of ns)
      if (n.bend?.length && (tool === 'contour' || selected.has(n.id)))
        drawGesture(contourPoints(n), '#f8cb91');
  }
  if (drag?.kind === 'contour') drawGesture(drag.path, accent);
}
