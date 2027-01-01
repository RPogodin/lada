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
    if (drag && h > 44) {
      const [x, yy] = handles[drag.i];
      const unit = drag.i === 2 ? '%' : lab(' ms',' мс');
      plotReadout(c, w, h, x, yy, 'ADSR'[drag.i] + '  ' + fmt(patch[drag.k], 1) + unit, '#a2f5d1');
    }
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
    update(drag.k, false);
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
          update(k, false);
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
    const refresh = x.refreshValue;
    x.refreshValue = () => {refresh();paint(k);};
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

// The first jump to take 2 copies the current sound, including its tables.
// Subsequent browsing, undo and redo are independent until the panel closes.
function waveHistory(read, restore, reviewing) {
  const undo = $('#waveUndo'),
    redo = $('#waveRedo'),
    picks = $$('#waveTakes button');
  const takes = [{ states: [], pos: -1 }, null];
  let selected = 0;
  function refresh() {
    const { states, pos } = takes[selected];
    undo.disabled = pos < 1;
    redo.disabled = pos === states.length - 1;
    picks.forEach((b, i) => {
      const t = takes[i];
      const label = lab('Take ', 'Вариант ') + (i + 1);
      const note = t
        ? label + ' · ' + (t.name || 'Lada Wave')
        : lab(
            'Copy take 1 to take 2 and edit it separately',
            'Скопировать первый вариант и править второй отдельно',
          );
      b.setAttribute('aria-pressed', String(i === selected));
      b.setAttribute('aria-label', note);
      b.classList.toggle('empty', !t);
      b.title = note + ' · ' + (i + 1);
    });
    if (!reviewing && $('#labApply'))
      $('#labApply').title = lab(
        'Use take ' + (selected + 1) + '. Save the other sound first to keep both.',
        'Применить вариант ' +
          (selected + 1) +
          '. Чтобы оставить оба, сначала сохраните другой вариант отдельно.',
      );
  }
  function save() {
    const value = read(),
      next = JSON.stringify(value);
    const t = takes[selected];
    if (next === t.states[t.pos]) return;
    t.name = value.name;
    t.states.splice(t.pos + 1, t.states.length, next);
    if (t.states.length > 65) t.states.shift();
    t.pos = t.states.length - 1;
    refresh();
  }
  function move(delta) {
    const t = takes[selected],
      target = t.pos + delta;
    if (!t.states[target]) return;
    t.pos = target;
    const value = JSON.parse(t.states[t.pos]);
    t.name = value.name;
    restore(value);
    refresh();
  }
  function pick(index) {
    if (index === selected) return;
    save();
    const t = takes[selected];
    takes[index] ??= { states: [t.states[t.pos]], pos: 0, name: t.name };
    selected = index;
    move(0);
  }
  picks.forEach((b, i) => (b.onclick = () => pick(i)));
  undo.onclick = () => move(-1);
  redo.onclick = () => move(1);
  refresh();
  return { save, pick };
}

// Base response of voice.rs::Filter at the 48 kHz reference rate. The
// state-variable filter runs twice per sample. Its integrators use tan(w/2).
// The graph excludes the pitch, velocity, envelope and LFO offsets per note.
function waveFilterGain({ filter, cutoff, res }, hz) {
  if (filter === 4) return 1;
  const k = 1.48 - (1.29 * res) / 100;
  const x = Math.tan((Math.PI * hz) / 96000) / Math.tan((Math.PI * cutoff) / 96000);
  const a = 1 - x * x;
  const numerator = filter === 0 ? 1 : filter === 1 ? x * x : filter === 2 ? x : Math.abs(a);
  return numerator / Math.hypot(a, k * x);
}

function waveFilter(el, patch, refresh, update) {
  const off = patch.filter === 4;
  const label = off
    ? lab('Filter off', 'Фильтр выключен')
    : lab(
        'Base response at 48 kHz · Drag sideways for cutoff and vertically for resonance · Shift for fine adjustment',
        'Базовая АЧХ при 48 кГц · Влево и вправо — частота, вверх и вниз — резонанс · Shift для точной настройки',
      );
  el.title = label;
  el.setAttribute('aria-label', label);
  el.setAttribute('aria-disabled', String(off));
  const span = Math.log(20000 / 30),
    position = (hz) => Math.log(hz / 30) / span,
    frequency = (x) => 30 * Math.exp(span * x);
  let drag;
  el.paintFilter = () => {
    const canvas = studioCanvas(el);
    if (!canvas) return;
    const { w, h, c } = canvas;
    const y = (gain) => h * clamp((20 - 20 * Math.log10(gain)) / 54, 0, 1);
    const x = (freq) => 6 + (w - 12) * position(freq);
    const cx = x(patch.cutoff);
    c.fillStyle = '#14171c';
    c.fillRect(0, 0, w, h);
    c.textAlign = 'center';
    c.font = '10px Menlo, monospace';
    for (const freq of [100, 1000, 10000]) {
      const col = x(freq);
      studioPath(
        c,
        [
          [col, 0],
          [col, h],
        ],
        '#30353f',
        1,
      );
      if (h >= 46 && Math.abs(col - cx) > 18) {
        c.fillStyle = '#9fa9ba';
        c.fillText(freq < 1000 ? '100' : freq / 1000 + 'k', col, h - 5);
      }
    }
    const zero = y(1);
    studioPath(
      c,
      [
        [0, zero],
        [w, zero],
      ],
      '#565e6a',
      1,
    );
    if (off) {
      c.fillStyle = '#b7c1d1';
      c.font = '12px system-ui, sans-serif';
      c.fillText(label, w / 2, zero + 15);
      return;
    }
    // Always include the exact center of a notch, even between pixels.
    const point = (hz) => [x(hz), y(waveFilterGain(patch, hz))];
    const curve = [];
    for (let i = 0; i <= w - 12; i++) {
      if (i === Math.ceil(cx - 6)) curve.push(point(patch.cutoff));
      curve.push(point(frequency(i / (w - 12))));
    }
    studioPath(c, curve, '#96bfff', 1.8);
    c.lineTo(w - 6, h);
    c.lineTo(6, h);
    c.closePath();
    c.fillStyle = '#96bfff19';
    c.fill();
    // A notch has zero transfer at its center. Keep the handle on the
    // damping reference used by the other three modes.
    const cy = y(1 / (1.48 - (1.29 * patch.res) / 100));
    studioPath(
      c,
      [
        [cx, 0],
        [cx, h],
      ],
      '#96bfffa8',
      1,
    );
    c.beginPath();
    c.arc(cx, clamp(cy, 5, h - 5), 4.5, 0, 2 * Math.PI);
    c.fillStyle = drag ? '#ffffff' : '#96bfff';
    c.fill();
    c.lineWidth = 1.5;
    c.strokeStyle = '#10213b';
    c.stroke();
    if (drag && h > 42) {
      const label = patch.cutoff + lab(' Hz', ' Гц') + '  ·  ' + fmt(patch.res, 1) + '%';
      plotReadout(c, w, h, cx, clamp(cy, 4, h - 4), label, '#bddeff');
    }
  };
  el.paintFilter();
  if (off) return;
  function set(cutoff, res) {
    if (patch.cutoff === cutoff && patch.res === res) return;
    patch.cutoff = cutoff;
    patch.res = res;
    refresh('cutoff');
    refresh('res');
    update('cutoff', false);
  }
  el.onpointerdown = (e) => {
    if (e.button || drag) return;
    el.setPointerCapture(e.pointerId);
    const { cutoff, res } = patch;
    const x = e.clientX - el.getBoundingClientRect().left - 6;
    const width = el.clientWidth - 12;
    const aim =
      e.shiftKey || Math.abs(x - width * position(cutoff)) < 9 ? position(cutoff) : clamp(x / width, 0, 1);
    drag = { id: e.pointerId, x: e.clientX, y: e.clientY, cutoff, res, aim, amount: res };
    set(Math.round(frequency(aim)), res);
    el.paintFilter();
  };
  el.onpointermove = (e) => {
    if (e.pointerId !== drag?.id) return;
    const speed = e.shiftKey ? 0.1 : 1;
    drag.aim = clamp(drag.aim + (speed * (e.clientX - drag.x)) / (el.clientWidth - 12), 0, 1);
    drag.amount = clamp(
      drag.amount + (speed * (drag.y - e.clientY) * 100) / Math.max(100, el.clientHeight),
      0,
      100,
    );
    drag.x = e.clientX;
    drag.y = e.clientY;
    set(Math.round(frequency(drag.aim)), Math.round(drag.amount * 10) / 10);
  };
  el.onpointerup =
    el.onpointercancel =
    el.onlostpointercapture =
      (e) => {
        if (e.pointerId !== drag?.id) return;
        const { cutoff, res } = drag;
        drag = null;
        if (e.type === 'pointercancel') set(cutoff, res);
        else if (patch.cutoff !== cutoff || patch.res !== res) update('cutoff');
        el.paintFilter();
      };
}
