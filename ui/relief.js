// The score retains MIDI-compatible units and old unity values. The surface
// displays a volume of 80 at unity and signed pan with a true zero.
function inkUnits(axis, v) {
  if (axis === 'level') return (v * 80) / 127;
  if (axis === 'pan') return ((v - 64) * 100) / (v < 64 ? 64 : 63);
  return v;
}
function inkNative(axis, v) {
  if (axis === 'level') return (clamp(v, 0, 127) * 127) / 80;
  if (axis === 'pan') return clamp(64 + (v * (v < 0 ? 64 : 63)) / 100, 0, 127);
  return v;
}
const inkNorm = (axis, z) => (axis === 'level' ? inkUnits(axis, z) / 127 : (inkUnits(axis, z) + 100) / 200);
const reliefZero = () => inkNorm(ink.face, neutralValue(ink.face));
// An orthographic camera makes drawing at the far and near edges identical.
// The two basis vectors and their inverse also drive picking and the brush.
let projection;
function reliefCamera() {
  const w = viewWidth(),
    h = inkH(),
    t = ink.tilt;
  if (
    projection &&
    projection.w === w &&
    projection.h === h &&
    projection.t === t &&
    projection.z === ink.zZoom &&
    projection.yaw === ink.yaw &&
    projection.elevation === ink.elevation &&
    projection.axis === ink.face &&
    projection.top === TOP &&
    projection.keys === KEYS
  )
    return projection;
  const angle = (ink.yaw * Math.PI) / 180,
    tilt = (ink.elevation * Math.PI) / 180,
    c = Math.cos(angle),
    s = Math.sin(angle),
    depth = clamp((h / w) * 1.35, 0.42, 0.86);
  const height = h * (0.11 + 0.38 * Math.cos(tilt)) * ink.zZoom * t;
  const available = Math.max(h * 0.25, h - 42 - Math.min(height * 0.76, h * 0.63)),
    sx = Math.max(40, w - 86) / (c + Math.abs(s) * depth),
    sy = (available * (0.6 + 0.5 * Math.sin(tilt))) / (Math.abs(s) + depth * c);
  const xx = w + (c * sx - w) * t,
    xy = s * sy * t,
    yx = depth * s * sx * t,
    yy = -h + (h - depth * c * sy) * t;
  const cx = KEYS + w / 2 + 8 * t,
    cy = TOP + h / 2 + (0.5 - reliefZero()) * Math.min(height, h * 0.64);
  const det = xx * yy - xy * yx;
  projection = {
    cx,
    cy,
    xx,
    xy,
    yx,
    yy,
    det,
    height,
    w,
    h,
    t,
    z: ink.zZoom,
    yaw: ink.yaw,
    elevation: ink.elevation,
    axis: ink.face,
    top: TOP,
    keys: KEYS,
    rx: Math.hypot(xx, xy),
    ry: Math.hypot(yx, yy) / Math.max(0.35, Math.sin(tilt)),
  };
  return projection;
}
function reliefProject(tick, cents, z, cam = reliefCamera()) {
  const u = (tick - scrollXTick) / span - 0.5,
    v = (cents - ink.center) / ink.range;
  const bx = cam.cx + u * cam.xx + v * cam.yx,
    by = cam.cy + u * cam.xy + v * cam.yy;
  return { x: bx, y: by - (inkNorm(ink.face, z) - reliefZero()) * cam.height, bx, by, tick, cents, z };
}
function reliefUnproject(x, y, cam = reliefCamera()) {
  const dx = x - cam.cx,
    dy = y - cam.cy,
    u = (dx * cam.yy - dy * cam.yx) / cam.det,
    v = (dy * cam.xx - dx * cam.xy) / cam.det;
  return { tick: scrollXTick + span * (0.5 + u), cents: ink.center + ink.range * v, u, v };
}
function reliefPlayhead(tick) {
  const el = $('#reliefHead');
  if (!ink.active || !ink.face || tick < scrollXTick || tick > scrollXTick + span) {
    el.hidden = true;
    return;
  }
  const a = reliefProject(tick, ink.center - ink.range / 2, neutralValue(ink.face)),
    cam = reliefCamera();
  el.hidden = false;
  el.style.width = Math.hypot(cam.yx, cam.yy) + 'px';
  el.style.transform = 'translate(' + a.x + 'px,' + a.y + 'px) rotate(' + Math.atan2(cam.yy, cam.yx) + 'rad)';
}
function reliefLine(a, b, color, width = 1) {
  line(a.x, a.y, b.x, b.y, color, width);
}
function reliefPoly(points, fill, edge, width = 1) {
  ctx.beginPath();
  for (const pt of points) ctx.lineTo(pt.x, pt.y);
  ctx.closePath();
  if (fill) {
    ctx.fillStyle = fill;
    ctx.fill();
  }
  if (edge) {
    ctx.strokeStyle = edge;
    ctx.lineWidth = width;
    ctx.stroke();
  }
}
function inkFloor(accent, heldSteps) {
  const cam = reliefCamera(),
    axis = ink.face,
    zero = neutralValue(axis),
    pan = axis === 'pan';
  const low = ink.center - ink.range / 2,
    high = low + ink.range,
    L = scrollXTick,
    R = L + span;
  const pt = (t, c, z = zero) => reliefProject(t, c, z, cam);
  box(0, TOP, W, BOTTOM - TOP, '#12151b');
  box(0, TOP, KEYS, BOTTOM - TOP, '#1c2026');
  label(depthLabels[axis], KEYS / 2, TOP / 2, accent, fs(11), 'center', KEYS - 8);
  crop(KEYS, TOP, W - KEYS - 9, inkH());
  const a = pt(L, low),
    b = pt(R, low),
    c = pt(R, high),
    d = pt(L, high);
  const bg = ctx.createLinearGradient(0, TOP, 0, BOTTOM);
  bg.addColorStop(0, '#17202c');
  bg.addColorStop(1, '#243039');
  ctx.save();
  ctx.shadowOffsetY = 10;
  ctx.shadowBlur = 27;
  ctx.shadowColor = '#03080cc4';
  reliefPoly([a, b, c, d], bg, '#495d67');
  ctx.restore();
  if (ink.showZ) {
    const ticks = pan ? [-100, -50, 0, 50, 100] : [0, 40, 80, 100, 127];
    ctx.setLineDash([3, 5]);
    for (const z of ticks) {
      const f = inkNative(axis, z);
      if (f === zero) continue;
      const color = f < zero ? '#86acff25' : '#92e2cc33';
      reliefLine(pt(L, high, f), pt(R, high, f), color);
      reliefLine(pt(R, high, f), pt(R, low, f), color);
    }
    ctx.setLineDash([]);
    for (const [tick, cent] of [
      [L, high],
      [R, high],
      [R, low],
    ])
      reliefLine(pt(tick, cent, 0), pt(tick, cent, controlMax(axis)), '#667d894f');
  }
  if (ink.showX) {
    let unit = grid() === 1 ? ppq / 4 : grid();
    while ((unit * cam.rx) / span < 11) unit *= 2;
    const bar = ppq * p.beats_per_bar;
    for (let i = Math.ceil(L / unit); i <= R / unit; i++) {
      const tick = i * unit;
      if (tick % ppq) reliefLine(pt(tick, low), pt(tick, high), '#a7c3d313');
    }
    const skip = Math.max(1, 2 ** Math.ceil(Math.log2((14 * span) / (ppq * cam.rx))));
    for (let i = Math.ceil(L / (skip * ppq)); i <= R / (skip * ppq); i++) {
      const tick = i * skip * ppq,
        q = pt(tick, low),
        major = tick % bar === 0;
      if (major && tick < R && (tick / bar) % 2 === 1) {
        const end = Math.min(tick + bar, R);
        reliefPoly([q, pt(end, low), pt(end, high), pt(tick, high)], '#aac4ff09');
      }
      reliefLine(q, pt(tick, high), major ? '#819ba8b5' : '#8ba4b254', major ? 1.2 : 1);
      if (major || (cam.rx * ppq) / span > 64)
        label(
          major ? 1 + tick / bar : Math.floor(1 + tick / bar) + '.' + (((tick / ppq) % p.beats_per_bar) + 1),
          q.x,
          q.y + 15,
          major ? '#dce4ef' : '#8e9ba8',
          fs(10),
          'center',
        );
    }
  }
  const pitchLine = (cents, step, exact) => {
    const start = pt(L, cents),
      end = pt(R, cents),
      root = exact && mod(step - p.tonic, p.edo) === 0,
      inKey = exact && p.scale.length && inScale(step),
      active = exact && heldSteps.has(step);
    if (ink.showY)
      reliefLine(
        start,
        end,
        active ? accent : root ? accent + '95' : inKey ? accent + '46' : '#a0b7ca20',
        root ? 1.4 : 1,
      );
    return { start, cents, root, active };
  };
  let labels = [];
  if (ink.spacing && !fiveGuide) {
    let unit = ink.spacing;
    while ((unit * Math.abs(cam.yy)) / ink.range < 5) unit *= 2;
    for (let i = Math.ceil(low / unit); i <= high / unit; i++) labels.push(pitchLine(i * unit, 0, false));
  } else {
    let last = -Infinity;
    for (const step of inkRows()) {
      const cents = stepCents(step);
      if (((cents - last) * Math.abs(cam.yy)) / ink.range < 4 && mod(step - p.tonic, p.edo) !== 0) continue;
      labels.push(pitchLine(cents, step, true));
      last = cents;
    }
  }
  if (labels.length < 3)
    labels = [0, 0.25, 0.5, 0.75, 1].map((x) => pitchLine(low + x * ink.range, 0, false));
  let last = Infinity;
  for (const { start, cents, root, active } of labels) {
    if (last - start.y < 19) continue;
    last = start.y;
    label(
      fmt(toHz(0, cents), Math.abs(ink.range) < 80 ? 1 : 0),
      start.x - 7,
      start.y,
      root || active ? accent : '#91a4b8',
      fs(10),
      'right',
      37,
    );
  }
  reliefLine(a, b, '#7b96a2a3', 1.5);
  reliefLine(a, d, '#79929f94', 1.25);
  if (!ink.hover && cam.w > 540 && cam.h > 180)
    label(
      lab(
        'Drag ↕ to sculpt    ·    ⌘ / Ctrl + drag to orbit',
        'Тяните ↕ для рельефа    ·    ⌘ / Ctrl + мышь для поворота',
      ),
      W - 23,
      TOP + 14,
      '#9babbc',
      fs(11),
      'right',
    );
  ctx.restore();
  // A fixed ruler keeps the neutral value visible even at high magnification.
  const pad = Math.min(38, cam.h * 0.17),
    h = cam.h - 2 * pad,
    x = KEYS - 16;
  const scale = (z) => TOP + pad + (1 - inkNorm(axis, z)) * h;
  const mid = scale(zero);
  line(x, TOP + pad, x, mid, accent + 'c0', 1.6);
  line(x, mid, x, BOTTOM - pad, '#91b9ffbf', 1.6);
  const here = ink.hover?.z ?? zero;
  const y = scale(here);
  const ticks = pan ? [-100, -50, 0, 50, 100] : [0, 20, 40, 60, 80, 100, 127];
  for (const v of ticks) {
    const z = inkNative(axis, v),
      q = scale(z);
    if (cam.h < 280 && z !== 0 && z !== zero && z < controlMax(axis)) continue;
    const col = z === zero ? '#f7fafb' : z < zero ? '#94b6ed' : accent;
    line(x - 4, q, x + 4, q, col);
    if (ink.hover && Math.abs(q - y) < 16) continue;
    label(
      pan ? (v < 0 ? lab('L ', 'Л ') : v > 0 ? lab('R ', 'П ') : '') + Math.abs(v) : v,
      x - 9,
      q,
      col,
      fs(11),
      'right',
      KEYS - 25,
    );
  }
  if (ink.hover) label(inkValueText(axis, here), x - 9, y, '#ffffff', fs(11), 'right', KEYS - 25);
  inkDot(x, y, 4, '#fff', '#1b2024');
  if (cam.h > 160)
    label(
      Math.round(ink.yaw) + '° / ' + Math.round(ink.elevation) + '°',
      KEYS / 2,
      BOTTOM - 15,
      '#99a8b7',
      fs(10),
      'center',
      KEYS - 9,
    );
}
// A soft cross-section on either side of the control line gives a mound
// its slope. The shadow is the exact pitch path on the neutral plane.
function reliefRidge(path, tint, sel) {
  const cam = reliefCamera();
  if (!path.some((q) => Math.abs(q.y - q.by) > 0.45)) return;
  const across = Math.min(0.09, 27 / cam.ry);
  inkTrace(path, true, '#090f19bd', 6);
  inkTrace(path, true, tint + '79', 1.25);
  for (const side of [-1, 1]) {
    let prev = path;
    for (let k = 1; k <= 6; k++) {
      const distance = k / 6,
        mix = 0.5 + 0.5 * Math.cos(Math.PI * distance);
      const slice = path.map((q) => ({
        x: q.bx + cam.yx * across * side * distance,
        y: q.by + cam.yy * across * side * distance + (q.y - q.by) * mix,
      }));
      const tone = side === 1 ? '#8aaccb' : tint;
      ctx.globalAlpha = (sel ? 0.56 : 0.4) * (1 - distance * 0.81);
      reliefPoly([...prev, ...slice.slice().reverse()], tone, null);
      ctx.globalAlpha = 1;
      if (k === 3) inkTrace(slice, false, tint + '4a', 0.9);
      prev = slice;
    }
  }
  let last = -Infinity;
  for (const q of path) {
    if (q !== path.at(-1) && Math.abs(q.x - last) < 26) continue;
    if (Math.abs(q.by - q.y) > 3) line(q.bx, q.by, q.x, q.y, tint + '66', 1);
    last = q.x;
  }
}
function reliefCursor(q, accent) {
  if (!q || !ink.axis || drag?.kind === 'orbit') return;
  const cam = reliefCamera(),
    d = drag?.kind === 'sculpt' ? drag : null;
  const tint = d?.rub ? '#ffc38b' : q.z < neutralValue(ink.axis) ? '#9dc4ff' : accent;
  const radius = d?.radius || ink.radius,
    ux = radius / cam.rx,
    vy = radius / cam.ry;
  const point = (u, v) => ({ x: q.bx + u * cam.xx + v * cam.yx, y: q.by + u * cam.xy + v * cam.yy });
  const ellipse = Array.from({ length: 64 }, (_, i) =>
    point(ux * Math.cos((Math.PI * i) / 32), vy * Math.sin((Math.PI * i) / 32)),
  );
  if (ink.scope === 'slice') {
    const edge = (u, v) => point(u, v - (q.cents - ink.center) / ink.range);
    reliefPoly([edge(-ux, -0.5), edge(-ux, 0.5), edge(ux, 0.5), edge(ux, -0.5)], tint + '12', tint + '69');
    reliefLine(edge(0, -0.5), edge(0, 0.5), tint + 'b0');
  } else {
    reliefPoly(ellipse, tint + '13', tint + 'ba', 1.25);
    reliefLine(point(-ux, 0), point(ux, 0), tint + '74');
    reliefLine(point(0, -vy), point(0, vy), tint + '74');
  }
  reliefLine(q, { x: q.bx, y: q.by }, tint, 1.3);
  inkDot(q.bx, q.by, 3, '#151c25', tint);
  inkDot(q.x, q.y, 4, tint, '#ffffff');
  if (cam.h > 96 && q.z != null && !d) {
    ctx.save();
    ctx.translate(KEYS, TOP);
    plotReadout(ctx, cam.w, cam.h, q.x - KEYS, q.y - TOP,
      depthLabels[ink.axis] + '  ' + inkValueText(ink.axis, q.z), tint);
    ctx.restore();
  }
}
