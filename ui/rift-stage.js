// Landmarks are evenly spaced in time, not pixels. Match Patch::at in rift.rs.
function riftAt(points, progress) {
  const q = clamp(progress, 0, 1) * 4;
  if (q >= 4) return [...points[4]];
  const i = Math.min(3, Math.floor(q)),
    x = q - i;
  const slope = (a, b) => (a * b <= 0 ? 0 : (2 * a * b) / (a + b));
  return [0, 1].map((j) => {
    const at = (k) => points[k][j];
    const d = at(i + 1) - at(i);
    const u = i === 0 ? d : slope(at(i) - at(i - 1), d);
    const v = i === 3 ? d : slope(d, at(i + 2) - at(i + 1));
    return at(i) + x * (u + x * (3 * d - 2 * u - v + x * (u + v - 2 * d)));
  });
}
const riftMs = (patch) => 65 * 2 ** (patch.bloom * 0.055);

// Coordinates match Voice::tune. A held key only moves its own light.
function riftTouch([x, y], pressure, slide) {
  const room = slide >= 0 ? 100 - x : x;
  return [x + room * 0.68 * slide, y * (1 - pressure * 0.62)];
}

function riftDepth(note, now) {
  const points = note.curve;
  if (!points?.length) return [0, 0];
  const age = Math.min(now, note.end) - note.start;
  while (note.next < points.length && points[note.next][0] <= age) note.next++;
  const [at, p, s] = points[note.next - 1];
  if (note.next >= points.length) return [p, s];
  const [end, pressure, slide] = points[note.next],
    t = clamp((age - at) / (end - at), 0, 1);
  return [p + (pressure - p) * t, s + (slide - s) * t];
}

// Distribute the landmarks by arc length. Cursor event frequency and pauses
// while drawing should never compress part of a gesture into one sample.
function riftSample(trace) {
  let segment = 1;
  return Array.from({ length: 5 }, (_, i) => {
    const t = (trace.at(-1)[2] * i) / 4;
    while (segment < trace.length - 1 && trace[segment][2] < t) segment++;
    const a = trace[segment - 1],
      b = trace[segment];
    const u = (t - a[2]) / Math.max(0.001, b[2] - a[2]);
    return [0, 1].map((j) => a[j] + (b[j] - a[j]) * u);
  });
}

function riftStage(root, read, change, audition, reset) {
  const plate = root.querySelector('.riftPlate'),
    sparks = root.querySelector('.riftSparks');
  const g = plate.getContext('2d', { alpha: false }),
    pen = sparks.getContext('2d');
  const arc = Math.PI * 2,
    reduced = matchMedia('(prefers-reduced-motion: reduce)');
  const dots = [...root.querySelectorAll('button')];
  let candidate = null,
    performancePath = null,
    live = [];
  let w = 0,
    h = 0,
    ratio = 1,
    left = 0,
    top = 0,
    dx = 1,
    dy = 1,
    drag,
    frame = 0,
    deferred = 0,
    repaint = true,
    impulses = [];
  const loc = ([x, y]) => [left + x * dx, top + (100 - y) * dy];
  function resize() {
    w = root.clientWidth;
    h = root.clientHeight;
    if (!w || !h) return;
    const dpr = clamp(devicePixelRatio, 1, 2);
    ratio = dpr;
    for (const canvas of [plate, sparks]) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
      canvas.getContext('2d').setTransform(dpr, 0, 0, dpr, 0, 0);
    }
    left = w >= 510 ? 54 : 39;
    top = 32;
    dx = (w - 2 * left) / 100;
    dy = (h - 2 * top) / 100;
    // A DAW can attach while its WebView is occluded. Draw once without
    // waiting for an animation frame so the very first snapshot is complete.
    repaint = true;
    cancelAnimationFrame(frame);
    paint(performance.now());
  }
  function line(ctx, points) {
    ctx.beginPath();
    for (const [x, y] of points) ctx.lineTo(x, y);
  }
  function grid() {
    g.fillStyle = '#0c0e11';
    g.fillRect(0, 0, w, h);
    const offset = 0.5 / ratio;
    const align = (x) => Math.round(x * ratio) / ratio + offset;
    // The tiny crosses at the centre lines and the ticks use the same
    // transform as the handles, so 50 really is the centre on either axis.
    for (let i = 0; i <= 40; i++) {
      const [x, y] = loc([i * 2.5, i * 2.5]);
      const len = i % 10 === 0 ? 7 : i % 2 === 0 ? 4 : 2;
      g.fillStyle = i % 10 === 0 ? '#68717b' : '#353b40';
      if (i < 14 || i > 26) {
        g.fillRect(x, 10, 1, len);
        g.fillRect(x, h - 10 - len, 1, len);
      }
      if (i % 2 === 0) {
        g.fillRect(10, y, len, 1);
        g.fillRect(w - 10 - len, y, len, 1);
      }
      if (i % 2) continue;
      for (let j = 0; j <= 10; j++) {
        const py = align(loc([0, j * 10])[1]);
        const l = i % 10 === 0 && (j === 0 || j === 5 || j === 10);
        g.fillStyle = l ? '#485059' : j === 5 || i === 20 ? '#39404a' : '#2a2f36';
        if (l) {
          g.fillRect(align(x) - 2, py, 5, 1);
          g.fillRect(align(x), py - 2, 1, 5);
        } else g.fillRect(align(x), py, 1, 1);
      }
    }
  }

  // A ruled surface swept along the audible path. Modelling the sections
  // once keeps note animations independent of the much heavier engraving.
  const sides = 44;
  const trig = Array.from({ length: sides + 1 }, (_, i) => [
    Math.cos((arc * i) / sides),
    Math.sin((arc * i) / sides),
  ]);
  function section(p, t) {
    const [x, y] = loc(riftAt(p.path, t));
    const a = p.punch * 0.01,
      b = p.bloom * 0.01,
      m = p.motion * 0.01,
      s = p.space * 0.01;
    const theta = arc * (0.105 - 0.34 * t + 0.133 * Math.cos(arc * (t * (0.65 + m * 0.65) + 0.5 * b)));
    const ca = Math.cos(theta),
      sa = Math.sin(theta);
    const size = Math.min(h * 0.32, w * 0.13) * (0.31 + 0.46 * s + 0.27 * b + 0.22 * a * (1 - t));
    const wave = arc * (t * (1.15 + m * 1.25) + 0.13 * a + 0.2);
    const wide =
      size * (0.87 + 0.16 * Math.cos(wave * 1.5)) * (0.15 + 0.97 * Math.pow(Math.sin(Math.PI * t), 0.55));
    const narrow = wide * (0.13 + 0.39 * Math.abs(Math.sin(wave * 0.67)));
    // Ease the ornament into the frame while leaving the sound's exact
    // coordinates untouched. The axis labels always have their own margin.
    const inset = (k, size) =>
      k < 29
        ? 29 - 6 * Math.tanh((29 - k) / 6)
        : k > size - 29
          ? size - 29 + 6 * Math.tanh((k - size + 29) / 6)
          : k;
    return trig.map(([u, v]) => {
      const rib = wide * u;
      const cross = narrow * v + wide * (0.14 + 0.15 * m) * Math.sin(3 * u + wave);
      return [inset(x + rib * ca - cross * sa, w), inset(y + rib * sa + cross * ca, h)];
    });
  }
  function etch(p) {
    const palettes = {
      strike: [
        [255, 108, 53],
        [144, 207, 249],
      ],
      glass: [
        [114, 196, 255],
        [184, 236, 206],
      ],
      pluck: [
        [240, 150, 84],
        [243, 200, 163],
      ],
      brass: [
        [255, 89, 61],
        [242, 180, 69],
      ],
      choir: [
        [192, 148, 245],
        [253, 168, 132],
      ],
      pad: [
        [76, 201, 187],
        [172, 163, 252],
      ],
      bass: [
        [255, 109, 66],
        [201, 103, 166],
      ],
      lead: [
        [241, 188, 77],
        [163, 225, 171],
      ],
      prism: [
        [121, 222, 238],
        [246, 135, 202],
      ],
      flux: [
        [246, 71, 39],
        [146, 114, 252],
      ],
      arc: [
        [255, 202, 79],
        [82, 173, 255],
      ],
      tide: [
        [62, 168, 240],
        [126, 241, 203],
      ],
    };
    const colors = palettes[p.family].slice();
    if (p.arrival && p.arrival !== p.family) {
      const other = palettes[p.arrival];
      colors[1] = other[0].map((c, i) => Math.round(0.74 * c + 0.26 * other[1][i]));
    }
    const distance = p.path.slice(1).reduce((a, q, i) => {
      const x = p.path[i];
      return a + Math.hypot((q[0] - x[0]) * dx, (q[1] - x[1]) * dy);
    }, 0);
    const count = Math.floor(clamp(distance * 0.54, 155, drag ? 195 : 470));
    const sections = [];
    for (let i = 0; i <= count; i++) {
      const t = i / count,
        outline = section(p, t);
      sections.push(outline);
      line(g, outline);
      g.closePath();
      g.fillStyle = 'rgba(6,10,14,.077)';
      g.fill();
      const f = clamp(t * 1.6 - 0.32, 0, 1);
      const c = colors[0].map((x, j) => Math.round(x + (colors[1][j] - x) * f));
      const lit =
        0.58 + 0.27 * Math.cos(arc * (t * (1.3 + p.motion * 0.027) + 0.15)) + 0.15 * Math.sin(arc * t * 8);
      g.strokeStyle = `rgba(${c},${0.21 + 0.53 * lit})`;
      g.lineWidth = i % 8 ? 0.78 : 1.2;
      g.stroke();
    }
    // Light catching the folds and edges.
    g.globalCompositeOperation = 'lighter';
    for (let i = 0; i < sides; i++) {
      line(
        g,
        sections.map((row) => row[i]),
      );
      const edge = Math.abs(Math.cos((i / sides) * arc));
      const light = 0.038 + 0.185 * edge ** 23;
      g.strokeStyle = `rgba(234,223,204,${light})`;
      g.lineWidth = i % 11 === 0 ? 1.35 : 0.7;
      g.stroke();
    }
    g.globalCompositeOperation = 'source-over';
    line(
      g,
      Array.from({ length: 161 }, (_, i) => loc(riftAt(p.path, i / 160))),
    );
    g.strokeStyle = 'rgba(5,7,9,.84)';
    g.lineWidth = 3.4;
    g.stroke();
    g.strokeStyle = '#faf1df';
    g.lineWidth = 1.35;
    g.stroke();
  }
  function handles(p) {
    dots.forEach((b, i) => {
      const [x, y] = loc(p.path[i]);
      b.style.transform = `translate3d(${x - 13}px,${y - 13}px,0)`;
      const label =
        i === 0
          ? lab('Attack', 'Атака')
          : i === 4
            ? lab('Hold', 'Удержание')
            : lab('Point ', 'Точка ') + (i + 1);
      b.title =
        label +
        ' · ' +
        Math.round((riftMs(p) * i) / 4) +
        lab(' ms', ' мс') +
        lab(' · Brightness ', ' · Яркость ') +
        fmt(p.path[i][0], 0) +
        lab(' · Air ', ' · Воздух ') +
        fmt(p.path[i][1], 0);
      b.setAttribute('aria-label', b.title);
    });
  }
  function paint(now) {
    frame = 0;
    clearTimeout(deferred);
    deferred = 0;
    if (!root.isConnected || !w || !h) return;
    const p = candidate ?? read();
    if (repaint) {
      repaint = false;
      grid();
      etch(p);
      handles(p);
    }
    pen.clearRect(0, 0, w, h);
    if (performancePath?.length) {
      pen.save();
      const last = performancePath.at(-1)[0];
      const draw = (pts, color, size) => {
        line(pen, pts);
        pen.strokeStyle = color;
        pen.lineWidth = size;
        pen.stroke();
      };
      pen.lineCap = pen.lineJoin = 'round';
      const trail = performancePath.map(([, x, y]) => loc([x, y]));
      draw(trail, 'rgba(249,185,123,.75)', 1.5);
      draw(trail.slice(performancePath.findIndex((t) => last - t[0] <= 140)), '#fff2cd', 2.2);
      const [x, y] = trail.at(-1);
      const glow = pen.createRadialGradient(x, y, 0, x, y, 42);
      glow.addColorStop(0, 'rgba(255,176,101,.66)');
      glow.addColorStop(1, 'rgba(240,130,54,0)');
      pen.fillStyle = glow;
      pen.fillRect(x - 42, y - 42, 84, 84);
      pen.strokeStyle = '#ffdfb4';
      pen.lineWidth = 1.5;
      pen.beginPath();
      pen.arc(x, y, 12, 0, arc);
      pen.stroke();
      pen.fillStyle = '#ffebcc';
      pen.beginPath();
      pen.arc(x, y, 4.5, 0, arc);
      pen.fill();
      pen.restore();
      return;
    }
    if (drag?.trace?.length > 1) {
      line(pen, drag.trace);
      pen.strokeStyle = '#ffaf78';
      pen.lineWidth = 1;
      pen.stroke();
    }
    if (reduced.matches || document.hidden) return;
    // Merge simultaneous voices at a single cross-section. A dense chord
    // should read as one stronger pulse instead of a white flash.
    const marks = [];
    function add(t, level, pressure = 0, slide = 0) {
      if (level < 0.025) return;
      const at = marks.find(
        (m) =>
          Math.abs(m.t - t) < 0.022 &&
          Math.abs(m.pressure - pressure) < 0.035 &&
          Math.abs(m.slide - slide) < 0.035,
      );
      if (at) at.gain = Math.min(1, Math.hypot(at.gain, level));
      else marks.push({ t, gain: level, pressure, slide });
    }
    let moving = false,
      heat = 0;
    for (const v of live) {
      const elapsed = clamp((now - v.at) / 24, 0, 1);
      const ease = (a, b) => a + (b - a) * elapsed;
      add(ease(v.previous, v.position), v.gain, ease(v.fromP, v.pressure), ease(v.fromS, v.slide));
      if (elapsed < 1 && (v.previous !== v.position || v.fromP !== v.pressure || v.fromS !== v.slide))
        moving = true;
    }
    impulses = impulses.filter((v) => now < v.end + v.fade);
    for (const v of impulses) {
      if (now < v.start) {
        moving = true;
        continue;
      }
      heat = Math.max(heat, v.charge * (1 - (now - v.start) / 720));
      const t = clamp((now - v.start) / v.duration, 0, 1);
      add(t, v.level * clamp(1 - (now - v.end) / v.fade, 0, 1) ** 2, ...riftDepth(v, now));
      if (t < 1 || Number.isFinite(v.end)) moving = true;
    }
    if (!deviceMeter) {
      intensity(heat);
      if (heat > 0.14) moving = true;
    }
    const visible = marks.sort((a, b) => b.gain - a.gain).slice(0, 8);
    pen.globalCompositeOperation = 'lighter';
    for (const { t, gain, pressure, slide } of visible) {
      const centre = riftAt(p.path, t);
      const [x, y] = loc(riftTouch(centre, pressure, slide));
      const origin = loc(centre);
      const moved = Math.hypot(origin[0] - x, origin[1] - y) > 3;
      if (moved) {
        pen.globalAlpha = gain * 0.72;
        line(pen, [origin, [x, y]]);
        pen.strokeStyle = '#ffbf8f';
        pen.lineWidth = 1;
        pen.stroke();
        pen.beginPath();
        pen.arc(x, y, 5 + pressure * 3, 0, arc);
        pen.stroke();
      }
      const size = 16 + 14 * gain;
      const shine = pen.createRadialGradient(x, y, 0, x, y, size);
      shine.addColorStop(0, '#fff9e7');
      shine.addColorStop(0.14, '#ffc794');
      shine.addColorStop(1, 'rgba(240,130,54,0)');
      pen.globalAlpha = gain;
      pen.fillStyle = shine;
      pen.fillRect(x - size, y - size, size * 2, size * 2);
      if (moved) pen.globalAlpha = gain * 0.52;
      line(pen, section(p, t));
      pen.strokeStyle = '#ffdeae';
      pen.lineWidth = 0.85 + gain * 0.85;
      pen.stroke();
    }
    pen.globalCompositeOperation = 'source-over';
    pen.globalAlpha = 1;
    if (moving) frame = requestAnimationFrame(paint);
  }
  // The plug-in reports the instrument's actual energy once per poll. For
  // a local score, draw it from the timed preview markers, including chords.
  let keyboardHeat,
    hotBars = -1,
    deviceMeter = false;
  const bars = $$('#riftCharge b');
  function intensity(value) {
    const count =
      !read().charge || reduced.matches ? 0 : value > 0.77 ? 4 : value > 0.43 ? 3 : value > 0.15 ? 2 : 0;
    if (count === hotBars) return;
    hotBars = count;
    bars.forEach((b, i) => b.classList.toggle('hot', i < count));
  }
  function chargeAt(prev, start, velocity) {
    const gain = clamp(velocity / 127, 0, 1) ** 1.33;
    const d = prev ? (start - prev.at) / 1000 : 1;
    if (d >= 0.72) return { at: start, level: 0, gain };
    if (d < 0.035) return { ...prev, gain: Math.max(prev.gain, gain) };
    const near = Math.max(0, 1 - d / 0.62);
    const level = Math.min(
      1,
      prev.level * Math.exp(-2.6 * d) + (0.18 + 0.41 * Math.sqrt(prev.gain)) * near * near,
    );
    return { at: start, level, gain };
  }
  function light() {
    if (!frame && root.isConnected) frame = requestAnimationFrame(paint);
  }
  // Fade a released finger, even when it was latched for a long time.
  function lift(slot) {
    for (const v of impulses) if (v.slot === slot) v.end = Math.min(v.end, performance.now());
    light();
  }
  function phrase(notes) {
    impulses = impulses.filter((v) => !v.phrase);
    if (!reduced.matches && !document.hidden) {
      const now = performance.now(),
        duration = riftMs(candidate ?? read());
      let prev;
      for (const [start, end, velocity, curve] of notes) {
        prev = chargeAt(prev, Math.max(0, start), velocity);
        impulses.push({
          phrase: true,
          charge: prev.level,
          start: now + start,
          end: now + end,
          duration,
          curve,
          next: 1,
          fade: 220,
          level: clamp(velocity / 115, 0.24, 1),
        });
      }
    }
    light();
  }
  function cursors(notes, heat = 0) {
    deviceMeter = true;
    intensity(heat);
    if (reduced.matches || document.hidden) notes = [];
    if (
      live.length === notes.length &&
      live.every(
        (v, i) =>
          v.id === notes[i][0] &&
          v.position === notes[i][1] &&
          v.gain === notes[i][2] &&
          v.pressure === notes[i][3] &&
          v.slide === notes[i][4],
      )
    )
      return;
    const at = performance.now();
    const prior = new Map(live.map((v) => [v.id, v]));
    live = notes.map(([id, position, gain, pressure = 0, slide = 0]) => {
      const before = prior.get(id);
      return {
        id,
        position,
        gain,
        at,
        pressure,
        slide,
        previous: Math.min(before?.position ?? position, position),
        fromP: before?.pressure ?? pressure,
        fromS: before?.slide ?? slide,
      };
    });
    light();
  }
  function refresh() {
    repaint = true;
    if (!frame) frame = requestAnimationFrame(paint);
    if (!deferred)
      deferred = setTimeout(() => {
        cancelAnimationFrame(frame);
        paint(performance.now());
      }, 100);
  }
  function hit(velocity = 106, slot) {
    if (reduced.matches || document.hidden) return;
    const start = performance.now(),
      duration = riftMs(candidate ?? read());
    const end = slot == null ? start + duration : Infinity;
    keyboardHeat = chargeAt(keyboardHeat, start, velocity);
    impulses.push({
      slot,
      charge: keyboardHeat.level,
      start,
      duration,
      end,
      fade: 220,
      level: clamp(velocity / 115, 0.24, 1),
    });
    light();
  }
  function fromScreen([x, y]) {
    const value = (v) => Math.round(clamp(v, 0, 100) * 10) / 10;
    return [value((x - left) / dx), value(100 - (y - top) / dy)];
  }
  function position(e) {
    const box = root.getBoundingClientRect();
    return [e.clientX - box.left - root.clientLeft, e.clientY - box.top - root.clientTop];
  }
  function move(e) {
    if (!drag || drag.pointer !== e.pointerId) return;
    const [x, y] = position(e);
    const [x0, y0] = drag.last;
    const length = Math.hypot(x - x0, y - y0);
    if (length < (drag.edited ? 0.5 : 3)) return;
    drag.last = [x, y];
    drag.edited = true;
    if (drag.index >= 0) {
      const xy = loc(drag.before[drag.index]);
      const path = studioCopy(drag.before);
      path[drag.index] = fromScreen([xy[0] + x - drag.start[0], xy[1] + y - drag.start[1]]);
      change(path, false);
    } else {
      const trace = drag.trace;
      trace.push([x, y, trace.at(-1)[2] + length]);
      if (trace.length > 2048) drag.trace = trace.filter((_, i) => !(i % 2) || i === trace.length - 1);
      change(riftSample(drag.trace).map(fromScreen), false);
    }
  }
  function finish(cancel) {
    const action = drag;
    drag = null;
    if (!action) return;
    root.classList.remove('dragging');
    if (root.hasPointerCapture(action.pointer)) root.releasePointerCapture(action.pointer);
    if (action.edited) change(cancel ? action.before : read().path, true);
    else if (!cancel) audition();
  }
  root.onpointerdown = (e) => {
    if (e.button !== 0 || drag) return;
    e.preventDefault();
    const start = position(e);
    let index = e.altKey ? -1 : dots.indexOf(e.target.closest('button'));
    if (!e.altKey && index < 0) {
      // Nearest landmark wins where two hit targets overlap.
      const distance = read().path.map((q) => {
        const xy = loc(q);
        return Math.hypot(xy[0] - start[0], xy[1] - start[1]);
      });
      const d = Math.min(...distance);
      if (d < 15) index = distance.indexOf(d);
    }
    drag = {
      pointer: e.pointerId,
      index,
      start,
      last: start,
      trace: [[...start, 0]],
      before: studioCopy(read().path),
    };
    root.classList.add('dragging');
    (dots[index] || root).focus({ preventScroll: true });
    root.setPointerCapture(e.pointerId);
  };
  root.onpointermove = move;
  root.onpointerup = (e) => {
    if (e.pointerId !== drag?.pointer) return;
    move(e);
    finish(false);
  };
  root.onlostpointercapture = root.onpointercancel = (e) => {
    if (drag?.pointer === e.pointerId) finish(true);
  };
  root.onkeydown = (e) => {
    if (e.key === 'Escape' && drag) {
      e.preventDefault();
      e.stopPropagation();
      finish(true);
    }
    const i = dots.indexOf(e.target);
    if (i < 0 || drag || e.metaKey || e.ctrlKey) return;
    const direction = { ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowDown: [0, -1], ArrowUp: [0, 1] }[e.key];
    if (!direction) return;
    e.preventDefault();
    e.stopPropagation();
    const path = studioCopy(read().path);
    path[i] = path[i].map((v, j) => clamp(v + direction[j] * (e.shiftKey ? 5 : 1), 0, 100));
    change(path, true);
  };
  dots.forEach((b, i) => {
    b.ondblclick = () => {
      const path = studioCopy(read().path);
      path[i] = reset()[i];
      change(path, true);
    };
    b.onclick = (e) => {
      if (e.detail === 0) audition();
    };
  });
  const observer = new ResizeObserver(resize);
  observer.observe(root);
  resize();
  whenPanelCloses(() => {
    observer.disconnect();
    clearTimeout(deferred);
    cancelAnimationFrame(frame);
  });
  return {
    hit,
    lift,
    phrase,
    cursors,
    refresh,
    cancel: () => finish(true),
    point: (e) => fromScreen(position(e)),
    path: (patch, points = null) => {
      const changed = candidate !== patch;
      candidate = patch;
      performancePath = points;
      if (!points || points.length === 1) impulses = [];
      if (changed) refresh();
      else if (!frame) frame = requestAnimationFrame(paint);
    },
  };
}
