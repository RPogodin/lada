// Orthographic projection. Each point has a unique unprojected (time, pitch)
// coordinate. Only the active expression curve supplies the third coordinate.
const inkDY = () => ink.face ? reliefCamera().height : 0;
const inkDX = () => 0;
const inkH = () => Math.max(1, BOTTOM - TOP);
const inkY = (cents) => BOTTOM - (0.5 + (cents - ink.center) / ink.range) * inkH();
const inkCents = (y) => clamp(ink.center + ((BOTTOM - y) / inkH() - 0.5) * ink.range, -6000, 4800);
const inkRound = (value) => Math.round(value * 100) / 100;
const inkTick = (tick, snapTime) => clamp(snapTime ? snap(tick) : Math.round(tick), 0, tickTotal());
const inkBase = (n) => stepCents(n.step) + (n.fine || 0);
const hasExpression = (n) => !!n.bend?.length || depthNames.some((name) => n.modulation?.[name]?.length);
const inkAt = (n, at) => inkBase(n) + bendAt(n.bend || [], at);
const inkPath = (n) =>
  withEnds(n.bend || []).map((b) => [n.start + Math.round(b.at * n.duration), inkBase(n) + b.cents]);
function inkGeometry() {
  VEL = Math.max(24, Math.round(laneSpace(Math.min(64, H * 0.138))));
  BOTTOM = Math.max(TOP + 1, END - VEL);
  ink.center = clamp(ink.center, -6000 + ink.range / 2, 4800 - ink.range / 2);
  centerStep = nearestRow(ink.center);
  topIndex = closestIndex(nearestRow(ink.center + ink.range / 2));
  span = clamp(span, Math.min(24, tickTotal()), tickTotal());
  scrollXTick = clamp(scrollXTick, 0, tickTotal() - span);
}
function inkFit(all) {
  const notes = selected.size ? selNotes() : current().notes;
  if (notes.length) {
    let lo = Infinity,
      hi = -Infinity,
      start = Infinity,
      end = 0;
    for (const n of notes) {
      start = Math.min(start, n.start);
      end = Math.max(end, n.start + n.duration);
      const base = inkBase(n);
      for (const b of withEnds(n.bend || [])) {
        lo = Math.min(lo, base + b.cents);
        hi = Math.max(hi, base + b.cents);
      }
    }
    ink.center = (hi + lo) / 2;
    ink.range = clamp((hi - lo) * 1.3 + 140, 400, 10800);
    if (all) {
      const margin = Math.max(24, (end - start) * 0.07);
      scrollXTick = Math.max(0, start - margin);
      span = Math.max(240, end - scrollXTick + margin);
    }
  } else {
    ink.range = 1200;
    if (all) {
      span = ppq * 16;
      scrollXTick = 0;
      ink.center = 0;
    }
  }
  if (all) ink.zZoom = 1;
  geometry();
  paint();
}
function inkZoomBy(axis, factor, point = {}) {
  if(ink.face && point.x!=null && point.y!=null){
    const pos=inkHits(point.x,point.y)[0]||reliefUnproject(point.x,point.y);
    point={x:xAt(pos.tick),y:inkY(pos.cents)};
  }
  ink.hover=null;
  if (axis === 'X') return zoom(factor, clamp(point.x ?? KEYS + viewWidth() / 2, KEYS, KEYS + viewWidth()));
  if (axis === 'Z') ink.zZoom = clamp(ink.zZoom / factor, 0.4, 2.1);
  if (axis === 'Y') {
    const y = clamp(point.y ?? BOTTOM - inkH() / 2, TOP, BOTTOM);
    const anchor = (BOTTOM - y) / inkH() - 0.5,
      before = ink.range;
    ink.range = clamp(ink.range * factor, 12, 10800);
    ink.center += anchor * (before - ink.range);
  }
  geometry();
  paint();
}
function inkWheel(e) {
  const cmd = e.metaKey || e.ctrlKey,
    speed = e.deltaMode === 1 ? 18 : 1;
  if (cmd || e.altKey) {
    const axis = cmd ? (e.altKey && ink.axis ? 'Z' : 'X') : 'Y';
    inkZoomBy(axis, Math.exp(clamp(e.deltaY * speed, -80, 80) * 0.007), point(e));
  } else {
    scrollXTick += ((e.shiftKey && !e.deltaX ? e.deltaY : e.deltaX) * speed * span) / viewWidth();
    if (!e.shiftKey) ink.center -= (e.deltaY * speed * ink.range) / inkH();
    geometry();
    paint();
  }
}
function inkRows(spacing = 0) {
  const lo = ink.center - ink.range / 2,
    hi = lo + ink.range;
  const visible = [];
  for (const s of rows) {
    const c = stepCents(s);
    if (c < lo || c > hi || (fiveGuide && !inScale(s))) continue;
    if (visible.length && inkY(stepCents(visible.at(-1))) - inkY(c) < spacing) continue;
    visible.push(s);
  }
  return visible;
}
function inkPitchAt(c, mode = ink.pitch, bypass = false) {
  c = clamp(c, -6000, 4800);
  if (bypass || (!fiveGuide && mode === 'free')) return inkRound(c);
  const scale = mode === 'scale' || !!fiveGuide;
  let gap = ink.spacing && !scale ? ink.spacing : 0;
  let target;
  if (gap) target = Math.round(c / gap) * gap;
  else {
    let step = nearestRow(c);
    if (scale && !inScale(step)) {
      let a = step,
        b = step;
      while (a > -5 * p.edo && !inScale(a)) a--;
      while (b < 4 * p.edo && !inScale(b)) b++;
      step = !inScale(a) || (inScale(b) && c - stepCents(a) > stepCents(b) - c) ? b : a;
    }
    target = stepCents(step);
    gap = Math.abs(stepCents(step + (c > target ? 1 : -1)) - target);
  }
  if (mode === 'soft' && !fiveGuide) {
    const phase = clamp((2 * Math.abs(c - target)) / gap, 0, 1);
    target = c + (target - c) * 0.48 * (1 + Math.cos(Math.PI * phase));
  }
  return clamp(inkRound(target), -6000, 4800);
}
function inkZValue(v,free=false) {
  const step = free ? 0 : ink.zStep;
  const max=ink.axis==='pan'?100:127;
  if(step)v=Math.abs(v)>max-Math.min(step/2,8)?Math.sign(v)*max:Math.round(v/step)*step;
  return clamp(inkRound(v),ink.axis==='pan'?-100:0,max);
}
function inkValueText(key, value) {
  // A routed VST control can have arbitrary units, including a logarithmic
  // scale. Show our normalized MIDI value, never a fictitious shelf gain.
  if (key === ink.axis && routedAxis() && vstUnit.depth[depthNames.indexOf(key)] !== -2) return fmt(value, 1);
  if (key === 'level') return fmt(inkUnits(key,value),1);
  if (key === 'pan') {
    const v=inkUnits(key,value);
    return Math.abs(v)<0.05?lab('Center','Центр')+' 0':(v<0?lab('L ','Л '):lab('R ','П '))+fmt(Math.abs(v),1);
  }
  if (key === 'low' || key === 'high')
    return signed(fmt((12 * (value - 64)) / (value < 64 ? 64 : 63), 1)) + ' dB';
  if (key === 'pressure' || key === 'slide') return (key === 'slide' ? 'CC74 · ' : '') + fmt(value, 1);
  return fmt((100 * value) / 127, 1) + '%';
}
function inkZAt(n, at, axis = ink.face) {
  if (!axis) return 0;
  let pos = 0,
    value = neutralValue(axis);
  for (const b of n.modulation?.[axis] || []) {
    if (b.at > at) return value + (b.value - value) * clamp((at - pos) / (b.at - pos), 0, 1);
    pos = b.at;
    value = b.value;
  }
  return value;
}
function inkProjected(tick, cents, z) {
  if(ink.face)return reliefProject(tick,cents,z);
  const x=xAt(tick),y=inkY(cents);
  return {x,y,bx:x,by:y,tick,cents,z};
}
function inkSample(path, t) {
  let lo = 0,
    hi = path.length - 1;
  if (t <= path[0][0]) return path[0][1];
  if (t >= path[hi][0]) return path[hi][1];
  while (hi - lo > 1) {
    const mid = (lo + hi) >> 1;
    if (path[mid][0] < t) lo = mid;
    else hi = mid;
  }
  const a = path[lo],
    b = path[hi];
  return a[1] + ((b[1] - a[1]) * (t - a[0])) / (b[0] - a[0]);
}
// Replace retraced time. A stroke has one value per tick, even when drawn
// backwards or revisited with a coalesced pen event.
function inkAppend(d, point) {
  const path = d.path,
    dt = point[0] - path[0][0];
  if (!dt) {
    d.path = [point];
    return;
  }
  if (d.line || (path.length > 1 && Math.sign(dt) !== Math.sign(path[1][0] - path[0][0]))) path.length = 1;
  while (path.length > 1 && (point[0] - path.at(-1)[0]) * Math.sign(dt) <= 0) path.pop();
  if (path.length === 4096) d.path = path.filter((_, i) => !(i % 2));
  d.path.push(point);
}
// Refine the largest vertical error first. The endpoint pitches and timings
// are fixed. Leave room for the shoulders of a partial depth edit.
function inkReduce(path, tolerance, limit) {
  if (path.length <= 2) return path;
  const kept = [0, path.length - 1];
  const queue = [];
  function consider(l, r) {
    const [a, y] = path[l],
      [b, v] = path[r];
    let worst = tolerance,
      index;
    for (let i = l + 1; i < r; i++) {
      const error = Math.abs(path[i][1] - y - ((v - y) * (path[i][0] - a)) / (b - a));
      if (error > worst) {
        worst = error;
        index = i;
      }
    }
    if (index) queue.push({ l, r, index, worst });
  }
  consider(0, path.length - 1);
  while (queue.length && kept.length < limit) {
    let high = 0;
    for (let i = 1; i < queue.length; i++) if (queue[i].worst > queue[high].worst) high = i;
    const { l, r, index } = queue.splice(high, 1)[0];
    kept.push(index);
    consider(l, index);
    consider(index, r);
  }
  return kept.sort((a, b) => a - b).map((i) => path[i]);
}
function inkOrdered(path) {
  return path[0][0] <= path.at(-1)[0] ? path : path.slice().reverse();
}
function inkEdges(path, snapTime) {
  if (!snapTime || path.length < 2) return path;
  const first = path[0][0],
    last = path.at(-1)[0];
  let left = inkTick(first, true),
    right = inkTick(last, true);
  if (right === left) {
    if (left === tickTotal()) left = Math.max(0, right - grid());
    else right = Math.min(tickTotal(), left + grid());
  }
  const aligned = new Map();
  for (const [t, v] of path)
    aligned.set(left + Math.round(((t - first) * (right - left)) / (last - first)), v);
  aligned.set(left, path[0][1]);
  return [...aligned];
}
// Smooth the pen samples in musical space, using the same result for the
// canvas and score. Monotone cubic tangents avoid overshooting pitch extrema.
function inkSmooth(path) {
  if (
    !ink.smooth ||
    path.length < 3 ||
    path.length > 1500 ||
    fiveGuide ||
    ['steps', 'scale'].includes(ink.pitch)
  )
    return path;
  const amount = ink.smooth === 1 ? 0.23 : ink.smooth === 3 ? 0.45 : 0.7;
  const points = path.map(([tick, value], i) => {
    if (i === 0 || i === path.length - 1) return [tick, value];
    const [a, y] = path[i - 1],
      [b, z] = path[i + 1];
    const correction = y + ((z - y) * (tick - a)) / (b - a) - value;
    return [tick, value + clamp(correction * amount, -ink.smooth * 1.6, ink.smooth * 1.6)];
  });
  const slope = (i) => (points[i + 1][1] - points[i][1]) / (points[i + 1][0] - points[i][0]);
  const m = points.map((_, i) => {
    if (!i) return slope(0);
    if (i === points.length - 1) return slope(i - 1);
    const a = slope(i - 1),
      b = slope(i);
    return a * b > 0 ? (2 * a * b) / (a + b) : 0;
  });
  const samples = [points[0]];
  for (let i = 1; i < points.length; i++) {
    const [x, a] = points[i - 1],
      [end, b] = points[i],
      w = end - x;
    const steps = Math.min(
      w,
      Math.max(1, Math.floor(4095 / path.length)),
      10,
      Math.ceil((w * viewWidth()) / span / 4),
    );
    for (let k = 1; k < steps; k++) {
      const dt = Math.round((w * k) / steps),
        u = dt / w;
      const v = a + (b - a) * u * u * (3 - 2 * u) + w * u * (1 - u) * ((1 - u) * m[i - 1] - u * m[i]);
      samples.push([x + dt, inkRound(v)]);
    }
    samples.push([end, inkRound(b)]);
  }
  return samples;
}
function inkPenPressure(d, e, tick) {
  if (!d.pen || e.pointerType !== 'pen' || !(e.pressure > 0)) return;
  inkAppend(d.pen, [tick, inkRound(127 * e.pressure)]);
}
function inkPenCurve(d) {
  if (!d.pen || d.pen.path.length < 2) return;
  const path = inkOrdered(d.pen.path);
  const a = path[0][0],
    duration = path.at(-1)[0] - a;
  return inkReduce(path, 0.55, 66).map(([tick, value]) => ({ at: (tick - a) / duration, value }));
}

function inkPitchPath(d) {
  let path = inkOrdered(d.path);
  if (!d.line) path = inkSmooth(path);
  if (d.kind === 'reshape') {
    const n = d.n,
      src = inkPath(n);
    const l = path[0][0],
      r = path.at(-1)[0];
    const before = src.filter(([t]) => t < l),
      after = src.filter(([t]) => t > r);
    const pad = Math.max(1, Math.min(Math.round(n.duration * 0.05), 48));
    if (before.length && before.at(-1)[0] < l - pad) before.push([l - pad, inkSample(src, l - pad)]);
    if (after.length && after[0][0] > r + pad) after.unshift([r + pad, inkSample(src, r + pad)]);
    // Keep fine details outside the brush intact. Reserve space for them
    // before simplifying the new part, even with strong smoothing enabled.
    const limit = Math.max(2, 66 - before.length - after.length);
    const middle = inkReduce(path, ink.smooth * 0.55, limit);
    return [...new Map([...before, ...middle, ...after])];
  }
  if (path.length < 2 || !d.moved) {
    const t = clamp(inkTick(path[0][0], d.snapTime), 0, tickTotal() - 1);
    const c = d.path[0][1];
    return [
      [t, c],
      [Math.min(tickTotal(), t + noteLen()), c],
    ];
  }
  return inkEdges(path, d.snapTime);
}
function inkOperation(n, path) {
  return {
    op: 'stroke',
    track: trackID,
    replace: n?.id,
    points: n ? path : inkReduce(path, ink.smooth * 0.55, 66),
    tolerance: 0,
    blend: n ? undefined : ink.blend,
  };
}
function inkReset(ids) {
  if (!ink.axis || !ids.length) return;
  return edit(uiText('Сброс параметра'), [{ op: 'depth', track: trackID, ids, axis: ink.axis, points: [] }]);
}
function inkAlign(mode) {
  const notes = selNotes();
  if (!notes.length) return;
  if (mode === 'blend') {
    const blend = !notes.every((n) => n.modulation?.blend);
    return revise(
      notes.map((n) => ({ ...n, modulation: { ...n.modulation, blend } })),
      blend ? uiText('Смягчить унисоны') : uiText('Отключить защиту унисонов'),
    );
  }
  if (mode === 'bass') {
    const ops = notes.map((n) => ({
      op: 'stroke',
      track: trackID,
      replace: n.id,
      fit_bass: true,
      tolerance: 0,
      points: [...new Map(inkPath(n))],
    }));
    return edit(uiText('Подстроить края к басу'), ops, () => {
      if (ink.monitor && !playing && !armed && !window.LADA_AUDIO) hearPicked(true).catch(fail);
    });
  }
  if (mode === 'time')
    return revise(
      notes.map((n) => {
        const start = clamp(snap(n.start), 0, tickTotal() - 1);
        const end = clamp(
          snap(n.start + n.duration),
          start + Math.min(grid(), tickTotal() - start),
          tickTotal(),
        );
        return { ...n, start, duration: end - start };
      }),
      uiText('Выровнять края по времени'),
    );
  // Anchor the onset and release, preserving the deviations in between.
  const amount = mode === 'soft' ? 0.65 : 1;
  const edits = notes.map((n) => {
    const path = inkPath(n),
      a = path[0][1],
      b = path.at(-1)[1];
    const l = (inkPitchAt(a, 'scale') - a) * amount,
      r = (inkPitchAt(b, 'scale') - b) * amount;
    return {
      op: 'stroke',
      track: trackID,
      replace: n.id,
      tolerance: 0,
      points: [
        ...new Map(
          path.map(([t, c]) => [t, clamp(c + l + ((r - l) * (t - n.start)) / n.duration, -6000, 4800)]),
        ),
      ],
    };
  });
  return edit(uiText('Выстроить по ладу'), edits);
}
