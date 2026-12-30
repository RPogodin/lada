// A 450 ms hold and a second of headroom keep Release away from the edge.
// Invert the horizontal projection when dragging a time handle.
function waveEnvelope(el, patch, refresh, update) {
  const stages = ['attack', 'decay', 'sustain', 'release'];
  const hold = 450,
    margin = 1000;
  let handles, drag;
  el.title = lab(
    'Drag A, D or R horizontally and S vertically · Shift for fine adjustment',
    'Тяните A, D и R в стороны, а S вверх и вниз · Shift для точной настройки',
  );
  el.setAttribute('aria-label', el.title);
  el.paintEnvelope = () => {
    const canvas = studioCanvas(el);
    if (!canvas) return;
    const { w, h, c } = canvas;
    studioLattice(c, w, h);
    const { attack: a, decay: d, release: r, sustain } = patch;
    const level = sustain / 100;
    const y = (v) => h - 10 - v * (h - 20);
    const mx = (w - 96) / (a + d + hold + r + margin);
    const peak = 26 + a * mx,
      fall = peak + 20 + d * mx,
      off = fall + 20 + hold * mx,
      end = off + 20 + r * mx;
    // At least 20 px between handles even on a nearly instant decay.
    const decay = (t) => level + (1 - level) * Math.exp(-4 * t);
    const segment = (x0, x1, f) =>
      Array.from({ length: 49 }, (_, i) => [x0 + ((x1 - x0) * i) / 48, y(f(i / 48))]);
    const pts = [
      ...segment(6, peak, (t) => t * (2 - t)),
      ...segment(peak, fall, decay),
      ...segment(fall, off, (t) => decay(1 + (t * hold) / d)),
      ...segment(off, end, (t) => decay(1 + hold / d) * Math.exp(-8 * t)),
    ];
    studioPath(c, pts, '#87e3bf', 1.8);
    c.lineTo(end, h);
    c.lineTo(6, h);
    c.closePath();
    c.fillStyle = '#87e3bf17';
    c.fill();
    handles = [
      [peak, y(1)],
      [fall, y(decay(1))],
      [off, y(level)],
      [end, y(0)],
    ];
    handles.forEach(([x, yy], i) => {
      c.beginPath();
      c.arc(x, yy, 8, 0, Math.PI * 2);
      c.fillStyle = drag?.i === i ? '#fbfcff' : '#87e3bf';
      c.fill();
      c.fillStyle = '#10241d';
      c.textAlign = 'center';
      c.textBaseline = 'middle';
      c.font = '600 11px Menlo, monospace';
      c.fillText('ADSR'[i], x, yy + 0.5);
    });
  };
  const hit = (e) => {
    const r = el.getBoundingClientRect();
    return (
      handles?.findIndex(([x, y]) => Math.hypot(x - e.clientX + r.left, y - e.clientY + r.top) < 12) ?? -1
    );
  };
  el.onpointerdown = (e) => {
    const i = hit(e);
    if (e.button || drag || i < 0) return;
    el.setPointerCapture(e.pointerId);
    const k = stages[i];
    const { attack, decay, release } = patch;
    const prefix = [0, attack, 0, attack + decay + hold][i];
    const total = attack + decay + release + hold + margin;
    drag = {
      i,
      k,
      x: e.clientX,
      y: e.clientY,
      id: e.pointerId,
      v: patch[k],
      initial: patch[k],
      prefix,
      other: total - patch[k],
      pos: (prefix + patch[k]) / total,
    };
    el.paintEnvelope();
  };
  el.onpointermove = (e) => {
    if (!drag) {
      const closest = hit(e);
      el.style.cursor = closest < 0 ? 'default' : closest === 2 ? 'ns-resize' : 'ew-resize';
      return;
    }
    if (drag.id !== e.pointerId) return;
    const n = $('#val_' + drag.k);
    const precision = e.shiftKey ? 10 : 1;
    if (drag.i === 2) {
      drag.v = clamp(drag.v + ((drag.y - e.clientY) * 100) / ((el.clientHeight - 20) * precision), 0, 100);
    } else {
      const pos = clamp(drag.pos + (e.clientX - drag.x) / ((el.clientWidth - 96) * precision), 0, 0.999);
      drag.v = clamp((pos * drag.other - drag.prefix) / (1 - pos), +n.min, +n.max);
      drag.pos = (drag.prefix + drag.v) / (drag.other + drag.v);
    }
    drag.x = e.clientX;
    drag.y = e.clientY;
    patch[drag.k] = Number((Math.round(drag.v / n.step) * n.step).toFixed(1));
    refresh(drag.k);
    el.paintEnvelope();
  };
  el.onpointercancel =
    el.onlostpointercapture =
    el.onpointerup =
      (e) => {
        if (drag?.id !== e.pointerId) return;
        const { k, initial } = drag;
        drag = null;
        if (e.type === 'pointercancel') {
          patch[k] = initial;
          refresh(k);
        }
        el.paintEnvelope();
        if (patch[k] !== initial) update(k);
      };
  el.paintEnvelope();
}

// Wave's controls share native range inputs with the strip. A knob adds a
// vertical gesture and a readout without losing arrow keys or typed values.
function waveKnobs(root, defs, patch, init, update) {
  const box = $(root);
  box.classList.add('waveDials');
  const paint = (k) => {
    const x = box.querySelector('#lab_' + k);
    const v = (x.valueAsNumber - +x.min) / (+x.max - +x.min);
    const origin = x.min < 0 ? -x.min / (+x.max - +x.min) : 0;
    const knob = x.parentNode;
    knob.parentNode.style.setProperty('--digits', box.querySelector('#val_' + k).value.length);
    knob.style.setProperty('--angle', (v - 0.5) * 270 + 'deg');
    knob.style.setProperty('--start', 225 + Math.min(origin, v) * 270 + 'deg');
    knob.style.setProperty('--length', Math.abs(v - origin) * 270 + 'deg');
  };
  studioSliders(box, defs, patch, init, (k, done) => {
    paint(k);
    update(k, done);
  });
  for (const [k] of defs) {
    const x = box.querySelector('#lab_' + k);
    const arc = document.createElement('span');
    arc.className = 'waveDial';
    x.before(arc);
    arc.append(x);
    paint(k);
    x.title = lab(
      'Drag up or down · Shift for fine adjustment · Double-click to reset',
      'Тяните вверх или вниз · Shift для точной настройки · Двойной щелчок для сброса',
    );
    let drag;
    x.onpointerdown = (e) => {
      if (e.button || drag) return;
      e.preventDefault();
      x.focus({ preventScroll: true });
      x.setPointerCapture(e.pointerId);
      drag = { id: e.pointerId, y: e.clientY, v: x.valueAsNumber, initial: x.value };
    };
    x.onpointermove = (e) => {
      if (drag?.id !== e.pointerId) return;
      const scale = (+x.max - +x.min) / (e.shiftKey ? 1800 : 160);
      drag.v = clamp(drag.v + (drag.y - e.clientY) * scale, +x.min, +x.max);
      drag.y = e.clientY;
      const before = x.value;
      x.value = drag.v;
      if (before !== x.value) x.oninput();
    };
    x.onlostpointercapture = x.onpointerup = (e) => {
      if (drag?.id !== e.pointerId) return;
      const changed = x.value !== drag.initial;
      drag = null;
      if (changed) x.onchange();
    };
    x.onpointercancel = (e) => {
      if (drag?.id !== e.pointerId) return;
      x.value = drag.initial;
      x.oninput();
      drag = null;
    };
  }
}

// Draw the actual single-cycle samples. Indexed positions use the same
// piecewise linear interpolation as wave::tables::Oscillator.
function waveStack(el, frames, amount, color) {
  if (!frames?.length) return;
  const canvas = studioCanvas(el);
  if (!canvas) return;
  const { c, w, h } = canvas,
    count = frames.length;
  const layers = count === 1 ? 0 : Math.max(12, count - 1);
  const x = layers ? w * 0.13 : 0,
    y = layers ? h * 0.3 : 0;
  let peak = 1;
  for (const frame of frames) for (const value of frame) peak = Math.max(peak, Math.abs(value));
  const span = w - x - 24,
    gain = (h - y - 10) / (2 * peak);
  const left = (t) => 12 + t * x;
  const middle = (t) => h / 2 + (0.5 - t) * y;
  const line = (t, active) => {
    const position = t * (count - 1),
      a = Math.floor(position);
    const u = frames[a],
      v = frames[Math.min(a + 1, count - 1)];
    c.beginPath();
    for (let i = 0; i <= u.length; i++) {
      const j = i % u.length;
      const value = u[j] + (v[j] - u[j]) * (position - a);
      c.lineTo(left(t) + (span * i) / u.length, middle(t) - gain * value);
    }
    c.lineWidth = active ? 2 : 1;
    c.lineJoin = 'round';
    c.strokeStyle = active ? color : color + '46';
    c.stroke();
    if (active) {
      c.lineTo(left(t) + span, middle(t));
      c.lineTo(left(t), middle(t));
      c.closePath();
      c.fillStyle = color + '24';
      c.fill();
    }
  };
  c.fillStyle = '#13171b';
  c.fillRect(0, 0, w, h);
  if (layers) {
    for (let i = 0; i <= 8; i++) {
      const s = (i * span) / 8;
      studioPath(
        c,
        [
          [left(0) + s, middle(0)],
          [left(1) + s, middle(1)],
        ],
        '#2b323a',
        1,
      );
    }
    for (let i = layers; i >= 0; i--) if (Math.abs(i / layers - amount) > 0.01) line(i / layers, false);
  }
  const pos = layers ? amount : 0;
  studioPath(
    c,
    [
      [left(pos), middle(pos)],
      [left(pos) + span, middle(pos)],
    ],
    '#46515c',
    1,
  );
  line(pos, true);
}

function waveScrub(el, input) {
  el.title = lab('Drag across the wave to morph', 'Ведите по волне, чтобы менять форму');
  let drag;
  const set = (e) => {
    const rect = el.getBoundingClientRect();
    input.value = 100 * clamp((e.clientX - rect.left) / rect.width, 0, 1);
    input.oninput();
  };
  el.onpointerdown = (e) => {
    if (e.button || drag) return;
    el.setPointerCapture(e.pointerId);
    drag = { id: e.pointerId, initial: input.value };
    set(e);
  };
  el.onpointermove = (e) => {
    if (e.pointerId === drag?.id) set(e);
  };
  el.onlostpointercapture = el.onpointerup = (e) => {
    if (e.pointerId !== drag?.id) return;
    drag = null;
    input.onchange();
  };
  el.onpointercancel = (e) => {
    if (drag?.id !== e.pointerId) return;
    input.value = drag.initial;
    input.oninput();
    drag = null;
  };
}

// A Wave edit is a single project revision. Browsing, Init, WAV import and
// complete gestures are reversible inside that revision, including the name.
function waveHistory(read, restore) {
  const undo = $('#waveUndo'),
    redo = $('#waveRedo');
  const states = [];
  let pos = -1;
  function refresh() {
    undo.disabled = pos < 1;
    redo.disabled = pos === states.length - 1;
  }
  function save() {
    const next = JSON.stringify(read());
    if (next === states[pos]) return;
    states.splice(pos + 1, states.length, next);
    if (states.length > 65) states.shift();
    pos = states.length - 1;
    refresh();
  }
  function move(delta) {
    const target = pos + delta;
    if (!states[target]) return;
    pos = target;
    restore(JSON.parse(states[pos]));
    refresh();
  }
  undo.onclick = () => move(-1);
  redo.onclick = () => move(1);
  refresh();
  return save;
}
