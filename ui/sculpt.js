// Sample each affected curve in the neutral plane. Rebuild from the
// unmodified score on every move so pointer event frequency has no effect.
function inkSetRadius(v) {
  const el = $('#inkRadius');
  ink.radius = clamp(Math.round(v), +el.min, +el.max);
  el.value = ink.radius;
  $('#inkRadiusBox output').value = ink.radius;
  el.style.setProperty('--pct', ((ink.radius - el.min) * 100) / (el.max - el.min) + '%');
  paint();
}
function reliefPoint(x, y, pick, snapTime) {
  const at = pick || reliefUnproject(x, y),
    n = pick?.n;
  let tick = inkTick(at.tick, snapTime);
  if (n) tick = clamp(tick, n.start, n.start + n.duration);
  if (!n)
    return reliefProject(
      tick,
      clamp(at.cents, ink.center - ink.range / 2, ink.center + ink.range / 2),
      neutralValue(ink.axis),
    );
  const phase = (tick - n.start) / n.duration;
  return { ...reliefProject(tick, inkAt(n, phase), inkZAt(n, phase)), n };
}
function reliefDown(e, d, hit) {
  if ((e.ctrlKey || e.metaKey) && e.button !== 1) {
    d.kind = 'orbit';
    d.yaw = ink.yaw;
    d.elevation = ink.elevation;
    roll.style.cursor = 'grabbing';
    ink.hover = null;
    paint();
    return true;
  }
  if (e.button === 1 || tool === 'hand') {
    d.kind = 'reliefPan';
    d.left = scrollXTick;
    d.center = ink.center;
    d.anchor = reliefUnproject(d.x0, d.y0);
    roll.style.cursor = 'grabbing';
    ink.hover = null;
    paint();
    return true;
  }
  const rub = tool === 'erase' || e.button === 2;
  if (!rub && (e.shiftKey || tool === 'select')) {
    d.kind = d.n ? 'pickInk' : 'inkBox';
    if (!d.n && !e.shiftKey) select([]);
    ink.hover = null;
    paint();
    return true;
  }
  if (ink.scope === 'one' && !d.n) {
    select([]);
    return true;
  }
  if (ink.scope === 'selected' && !selected.size) {
    if (d.n) select([d.n.id]);
    else {
      toast(uiText('Сначала выделите мазки'));
      return true;
    }
  }
  if (ink.scope === 'one') select([d.n.id]);
  d.kind = 'sculpt';
  d.rub = rub;
  d.axis = ink.axis;
  d.scope = ink.scope;
  d.radius = ink.radius;
  d.ids = d.scope === 'one' ? new Set([d.n.id]) : d.scope === 'selected' ? new Set(selected) : null;
  const anchor = reliefPoint(d.x0, d.y0, hit, d.snapTime);
  d.anchor = anchor;
  d.start = anchor.tick;
  d.camera = reliefCamera();
  ink.hover = anchor;
  if (rub) sculpt(d, e);
  paint();
  return true;
}
function reliefMotion(d, e) {
  const dx = d.x - d.x0,
    dy = d.y - d.y0;
  if (d.kind === 'orbit') {
    ink.yaw = clamp(d.yaw + dx * 0.2, -52, 52);
    ink.elevation = clamp(d.elevation - dy * 0.23, 14, 74);
    showRollHint(
      d.x,
      d.y,
      Math.round(ink.yaw) + '°  /  ' + Math.round(ink.elevation) + '°',
      lab('View', 'Вид'),
    );
  } else if (d.kind === 'reliefPan') {
    const a = reliefUnproject(d.x, d.y);
    scrollXTick = d.left - (a.u - d.anchor.u) * span;
    ink.center = d.center - (a.v - d.anchor.v) * ink.range;
    geometry();
  } else sculpt(d, e);
  paint();
}
function sculpt(d, e) {
  const cam = d.camera,
    axis = d.axis,
    base = d.anchor,
    radius = d.radius;
  const min = axis === 'pan' ? -100 : 0,
    max = axis === 'pan' ? 100 : 127;
  // A vertical movement sculpts a single spot. Pulling across the screen
  // extends its footprint in time, without changing the note pitches.
  const dx = d.x - d.x0,
    end = inkTick(base.tick + (Math.abs(dx) < 4 ? 0 : (span * dx) / cam.xx), d.snapTime);
  const a = Math.min(base.tick, end),
    b = Math.max(base.tick, end);
  const ref = inkUnits(axis, base.z),
    neutral = inkUnits(axis, neutralValue(axis));
  const delta = ((d.y0 - d.y + ((end - base.tick) / span) * cam.xy) * (max - min)) / Math.max(1, cam.height);
  const target = d.rub ? neutral : clamp(inkZValue(ref + delta, e.altKey), min, max);
  const tickRadius = (radius * span) / cam.rx,
    affected = [];
  for (const n of notesBetween(current(), a - tickRadius, b + tickRadius)) {
    if (d.ids && !d.ids.has(n.id)) continue;
    const L = Math.max(n.start, a - tickRadius),
      R = Math.min(n.start + n.duration, b + tickRadius);
    if (L > R) continue;
    const at = (t) => clamp((t - n.start) / n.duration, 0, 1);
    const line = n.modulation?.[axis] || [];
    const phases = new Set([0, 1, at(a), at(b), at(L), at(R)]);
    for (const pt of line) phases.add(pt.at);
    for (const pt of n.bend || []) if (pt.at > at(L) && pt.at < at(R)) phases.add(pt.at);
    for (const center of [a, b])
      for (let i = -12; i <= 12; i++) phases.add(at(center + (tickRadius * i) / 12));
    const segments = Math.min(192, Math.ceil((R - L) / Math.max(0.001, tickRadius / 8)));
    for (let i = 1; i < segments; i++) phases.add(at(L + ((R - L) * i) / segments));
    let changed = false;
    const samples = [];
    for (const f of [...phases].sort((a, b) => a - b)) {
      if (samples.length && f - samples.at(-1)[0] < 1e-10) {
        if (f === 1) samples.pop();
        else continue;
      }
      const tick = n.start + f * n.duration;
      const u = Math.max(a - tick, tick - b, 0) / tickRadius;
      const v =
        d.scope === 'area' || d.scope === 'selected'
          ? ((inkAt(n, f) - base.cents) * cam.ry) / (ink.range * radius)
          : 0;
      const dist = Math.hypot(u, v);
      const old = inkZAt(n, f, axis);
      let value = old;
      if (dist < 1) {
        const weight = 0.5 + 0.5 * Math.cos(Math.PI * dist);
        const here = inkUnits(axis, old);
        const change = d.rub ? neutral - here : target - ref;
        value = inkNative(axis, clamp(here + change * weight, min, max));
        if (Math.abs(value - old) > 0.0001) changed = true;
      }
      samples.push([f, value]);
    }
    if (!changed) continue;
    const points = inkReduce(samples, 0.095, 66);
    const modulation = { ...n.modulation };
    if (points.every(([, v]) => Math.abs(v - neutralValue(axis)) < 1e-7)) delete modulation[axis];
    else modulation[axis] = points.map(([at, value]) => ({ at, value }));
    affected.push({ ...n, modulation });
  }
  d.draft = affected;
  ink.hover = reliefProject(end, base.cents, inkNative(axis, target));
  showRollHint(
    d.x,
    d.y,
    depthLabels[axis] + '  ' + inkValueText(axis, ink.hover.z),
    timeAt(end) + '  ·  ' + lab('Strokes ', 'Мазков ') + affected.length,
  );
}
function finishRelief(d) {
  if (d.kind !== 'sculpt') return;
  if (!d.moved && !d.rub) return inkPick(d);
  if (!d.draft?.length) return;
  const changes = d.draft;
  return edit(depthLabels[d.axis], [{ op: 'revise', track: d.track, notes: changes }], () => {
    if (trackID !== d.track) return;
    if (d.scope !== 'selected') select(changes.map((n) => n.id));
    if (ink.monitor && !playing && !armed && changes.length === 1) {
      const short = inkAuditionWindow(changes[0], d.anchor.tick);
      previewMove(short, [short]);
    }
  });
}
