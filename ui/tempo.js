// The audio thread owns time. The UI uses the same piecewise linear
// conversion between transport polls, in dialogs and for recording.
const scoreClocks = new WeakMap();
function tempoClock(project = p) {
  let clock = scoreClocks.get(project);
  if (clock) return clock;
  const segments = [{ tick: 0, bpm: project.bpm, seconds: 0, perTick: 60 / (project.bpm * ppq) }];
  for (const { tick, bpm } of project.tempo || []) {
    const a = segments.at(-1);
    segments.push({ tick, bpm, seconds: a.seconds + (tick - a.tick) * a.perTick, perTick: 60 / (bpm * ppq) });
  }
  function lookup(key, v) {
    let lo = 0,
      hi = segments.length;
    while (lo + 1 < hi) {
      const mid = (lo + hi) >> 1;
      if (segments[mid][key] <= v) lo = mid;
      else hi = mid;
    }
    return segments[lo];
  }
  const segment = (t) => lookup('tick', t);
  const seconds = (t) => {
    const s = segment(t);
    return s.seconds + (t - s.tick) * s.perTick;
  };
  const tick = (time) => {
    const s = lookup('seconds', time);
    return s.tick + (time - s.seconds) / s.perTick;
  };
  clock = {
    seconds,
    tick,
    segment,
    between: (a, b) => seconds(b) - seconds(a),
    after: (t, d) => tick(seconds(t) + d),
  };
  scoreClocks.set(project, clock);
  return clock;
}
const hostTempo = () => window.LADA_VST ? vstStatus?.bpm || p.bpm : undefined;
const noteSeconds = (n) => window.LADA_VST
  ? (60 * n.duration) / (ppq * hostTempo())
  : tempoClock().between(n.start, n.start + n.duration);

// A single-note audition uses a separate, fixed duration player. Preserve
// the beat positions of its bends when listening outside the project.
function auditionCurve(n, points) {
  if (window.LADA_VST || !points?.length || !p.tempo?.length) return points;
  const clock = tempoClock(),
    span = noteSeconds(n);
  const timed = points.map((b) => ({ ...b }));
  const inside = p.tempo.filter((t) => t.tick > n.start && t.tick < n.start + n.duration * points.at(-1).at);
  const spare = 64 - points.filter((b) => b.at > 0 && b.at < 1).length;
  // Very dense tempo ramps can exceed the audition voice's 64-point cap.
  // Keep the original gesture and distribute the remaining points evenly.
  const count = Math.min(spare, inside.length);
  for (let i = 0; i < count; i++) {
    const t = inside[Math.floor(((i + 0.5) * inside.length) / count)];
    const at = (t.tick - n.start) / n.duration;
    if (!points.some((b) => Math.abs(b.at - at) < 1e-8)) timed.push({ at, cents: bendAt(points, at) });
  }
  timed.sort((a, b) => a.at - b.at);
  const result = [];
  for (const b of timed) {
    const at = clamp(clock.between(n.start, n.start + b.at * n.duration) / span, 0, 1);
    if (result.length && at === result.at(-1).at) result.pop();
    result.push({ at, cents: b.cents });
  }
  return result;
}

let tempoFocus = null;
function tempoHeader(tick) {
  if (window.LADA_VST) return;
  const field = $('#bpm');
  if (document.activeElement === field) return;
  const s = tempoClock().segment(tick);
  const v = String(Math.round(s.bpm * 10) / 10);
  if (field.value !== v) field.value = v;
  const title = uiText('Темп от ') + timeAt(s.tick) + ' · ' + fmt(s.bpm, 2) + ' BPM';
  if (field.title !== title) field.title = title;
}
function bindTempo() {
  const field = $('#bpm');
  field.onfocus = () => {
    tempoFocus = { ...tempoClock().segment(estimated()), revision };
  };
  field.onchange = () => {
    const origin = tempoFocus || { ...tempoClock().segment(estimated()), revision };
    const bpm = field.valueAsNumber;
    if (origin.revision !== revision || !field.validity.valid || !Number.isFinite(bpm)) {
      field.value = origin.bpm;
      return fail(
        origin.revision !== revision ? uiText('Темп изменился. Повторите правку') : uiText('Укажите темп от 20 до 400 BPM'),
      );
    }
    if (bpm !== origin.bpm)
      edit(uiText('Темп'), [
        { op: 'tempo', from: origin.tick, to: origin.tick, points: [{ tick: origin.tick, bpm }] },
      ]);
  };
  field.onkeydown = (e) => {
    if (e.key !== 'Escape' && e.key !== 'Enter') return;
    // Blur commits the input. The same key must not also invoke a transport
    // shortcut after focus has already moved to the document.
    e.stopPropagation();
    e.preventDefault();
    if (e.key === 'Escape') {
      field.value = tempoFocus?.bpm ?? p.bpm;
      field.blur();
    } else field.blur();
  };
  field.onblur = () => {
    tempoFocus = null;
    tempoHeader(estimated());
  };
}

// A local copy makes listening and dragging reversible. Only Apply writes
// to the shared session. Addresses stay in ticks even when zoomed into a loop.
async function tempoPanel() {
  if (window.LADA_VST) return toast(uiText('Темп задаётся в FL Studio'));
  if (armed) finishRecord();
  await queue;
  if (playing) await transport('pause');
  const doc = p,
    base = revision,
    beatCount = doc.beats_per_bar,
    bar = ppq * beatCount,
    length = doc.bars * bar;
  const cursor = clamp(snap(at), 0, length - 1),
    source = [{ tick: 0, bpm: doc.bpm }, ...(doc.tempo || [])];
  const ranges = [
    { label: uiText('Весь проект'), from: 0, to: length },
    {
      label: uiText('Видимая сетка'),
      from: clamp(Math.round(scrollXTick), 0, length - 1),
      to: Math.min(length, Math.round(scrollXTick + span)),
    },
    { label: uiText('Петля'), from: doc.loop_start, to: doc.loop_end },
  ];
  const ns = selNotes();
  if (ns.length)
    ranges.push({
      label: uiText('Выделенные ноты'),
      from: Math.min(...ns.map((n) => n.start)),
      to: Math.max(...ns.map((n) => n.start + n.duration)),
    });
  let points = source.slice(),
    chosen = 0,
    local = doc,
    view = ranges[0],
    low = 20,
    high = 200,
    playingTick,
    left = 46,
    w = 1,
    h = 1,
    hold = null,
    seq = 0,
    anim = 0,
    active = null;
  const history = [],
    future = [];
  function idx(t) {
    let i = 0;
    while (i + 1 < points.length && points[i + 1].tick <= t) i++;
    return i;
  }
  chosen = idx(cursor);
  modal(
    uiText('Карта темпа'),
    uiText`<div class="stack" id="tcPanel">
    <div class="row">
      <button id="tcBefore" class="action">${icon('play', 15)}Было</button>
      <button id="tcAfter" class="action">${icon('play', 15)}Сейчас</button>
      <button id="tcStop" title="Остановить" aria-label="Остановить">${icon('stop', 16)}</button>
      <small id="tcDuration" class="number"></small><span class="spacer"></span>
      <select id="tcScope" aria-label="Участок для редактирования и прослушивания">${ranges.map((r, i) => opt(i, r.label)).join('')}</select>
      <button id="tcUndo" title="Отменить правку темпа" aria-label="Отменить правку темпа">${icon('undo', 16)}</button>
      <button id="tcRedo" title="Повторить правку темпа" aria-label="Повторить правку темпа">${icon('redo', 16)}</button>
    </div>
    <div class="stack tight">
      <canvas id="tcChart" aria-label="График темпа по тактам. Все точки доступны и через поля под графиком"></canvas>
      <div class="row"><small id="tcHint"></small><span class="spacer"></span><small class="number" id="tcPosition"></small></div>
    </div>
    <div class="tcFields">
      <div class="row"><button id="tcPrev" aria-label="Предыдущая точка">${icon('left')}</button>
      <span class="number" id="tcCount"></span>
      <button id="tcNext" aria-label="Следующая точка">${icon('right')}</button></div>
      ${num('tcBar', uiText('Такт'), 1, 1, doc.bars)}${num('tcBeat', uiText('Доля'), 1, 1, beatCount)}${num('tcTick', uiText('Тик в доле'), 0, 0, ppq - 1)}
      ${num('tcBpm', uiText('Темп, BPM'), doc.bpm, 20, 400, 'any')}
      <button class="action" id="tcPut" title="Создать точку на позиции курсора с привязкой к сетке">${icon('plus', 14)}У курсора</button>
      <button class="action" id="tcDelete">Убрать</button>
    </div>
    <hr>
    <div class="tcRamp">
      <div><h3>От выбранной точки</h3><small id="tcRampText"></small></div>
      ${num('tcBeats', uiText('За сколько долей'), Math.max(1, Math.min(4, Math.floor((length - 1 - points[chosen].tick) / ppq))), 0.001, length / ppq, 'any')}
      ${num('tcEnd', uiText('До BPM'), clamp(Math.round(points[chosen].bpm) - 16, 20, 400), 20, 400, 'any')}
      <label>Шаг<select id="tcEvery">${[1, 2, 4, 8, 16].map((k) => opt(ppq / k, '1/' + 4 * k, k === 4)).join('')}</select></label>
      <button class="action" id="tcRamp">Переход</button>
    </div>
    <div class="row"><button id="tcFlat">Оставить начальный темп</button><span class="spacer"></span>
      <button class="action big" id="tcCancel">Отмена</button>
      <button class="primary big" id="tcApply">Применить</button>
    </div></div>`,
    830,
  );
  const scope = $('#tcPanel'),
    canvas = $('#tcChart'),
    g = canvas.getContext('2d'),
    addr = ['#tcBar', '#tcBeat', '#tcTick'].map((id) => $(id)),
    bpm = $('#tcBpm'),
    hint = $('#tcHint'),
    apply = $('#tcApply'),
    stopButton = $('#tcStop'),
    ramp = $('#tcRamp'),
    undo = $('#tcUndo'),
    redo = $('#tcRedo');
  const right = () => left + w,
    x = (t) => left + (w * (t - view.from)) / (view.to - view.from),
    y = (b) => h + 14 - ((b - low) * h) / (high - low);
  const time = (t) => tempoClock(local).seconds(t);
  const mark = (t) => timeAt(t) + '  ·  ' + t + uiText(' т.  ·  ') + fmt(time(t), 2) + uiText(' с');
  function measure() {
    const values = points.map((pt) => pt.bpm);
    low = clamp(Math.floor((Math.min(...values) - 24) / 10) * 10, 20, 330);
    high = clamp(Math.ceil((Math.max(...values) + 24) / 10) * 10, low + 70, 400);
  }
  function draw() {
    const scale = window.devicePixelRatio || 1,
      width = canvas.clientWidth,
      height = canvas.clientHeight;
    if (!width || !height) return;
    w = width - left - 15;
    h = height - 44;
    if (canvas.width !== Math.round(width * scale) || canvas.height !== Math.round(height * scale)) {
      canvas.width = Math.round(width * scale);
      canvas.height = Math.round(height * scale);
    }
    g.setTransform(scale, 0, 0, scale, 0, 0);
    g.fillStyle = '#16191e';
    g.fillRect(0, 0, width, height);
    g.textBaseline = 'middle';
    g.font = '11px "SF Mono",Menlo,monospace';
    g.textAlign = 'right';
    const yUnit = [5, 10, 20, 25, 40, 50, 100].find((f) => (high - low) / f <= 6) || 100;
    for (let b = Math.ceil(low / yUnit) * yUnit; b <= high; b += yUnit) {
      const row = Math.round(y(b));
      g.fillStyle = '#939fac';
      g.fillText(b, left - 10, row);
      g.fillStyle = '#ffffff12';
      g.fillRect(left, row, w, 1);
    }
    const span = view.to - view.from;
    const skip = Math.max(1, 2 ** Math.ceil(Math.log2((span * 46) / bar / w)));
    const unit = (bar * w) / span > 115 ? ppq : bar * skip;
    g.textAlign = 'left';
    for (let t = Math.ceil(view.from / unit) * unit; t < view.to; t += unit) {
      const measure = t % bar === 0;
      const col = Math.round(x(t));
      g.fillStyle = measure ? '#ffffff24' : '#ffffff09';
      g.fillRect(col, 12, 1, h + 6);
      if (measure || (unit * w) / span > 50) {
        g.fillStyle = measure ? '#dce4ec' : '#8693a4';
        g.fillText(measure ? String(1 + t / bar) : '·' + (1 + (t % bar) / ppq), col + 2, height - 13);
      }
    }
    function trace(list, old) {
      const active =
        list.findLast?.((pt) => pt.tick <= view.from) ||
        [...list].reverse().find((pt) => pt.tick <= view.from);
      let prev = active.bpm;
      g.beginPath();
      g.moveTo(left, y(prev));
      for (const pt of list) {
        if (pt.tick <= view.from || pt.tick >= view.to) continue;
        g.lineTo(x(pt.tick), y(prev));
        g.lineTo(x(pt.tick), y(pt.bpm));
        prev = pt.bpm;
      }
      g.lineTo(right(), y(prev));
      g.lineWidth = old ? 1.4 : 2;
      g.strokeStyle = old ? '#728290' : '#87e3bf';
      if (old) g.setLineDash([5, 4]);
      g.stroke();
      g.setLineDash([]);
      if (!old) {
        g.lineTo(right(), h + 14);
        g.lineTo(left, h + 14);
        g.closePath();
        g.fillStyle = '#87e3bf10';
        g.fill();
      }
    }
    g.save();
    g.beginPath();
    g.rect(left - 7, 5, w + 14, h + 17);
    g.clip();
    if (points !== source) trace(source, true);
    trace(points, false);
    const cursorAt = playingTick ?? cursor;
    if (cursorAt >= view.from && cursorAt < view.to) {
      g.fillStyle = playingTick == null ? '#fdc48975' : '#ffc489';
      g.fillRect(Math.round(x(cursorAt)), 8, 1.5, h + 12);
    }
    function dot(i) {
      const pt = points[i];
      if (!pt || pt.tick < view.from || pt.tick >= view.to) return;
      const selected = i === chosen;
      g.fillStyle = selected ? '#fac385' : '#87e3bf';
      g.beginPath();
      g.arc(x(pt.tick), y(pt.bpm), selected ? 5.4 : 3.3, 0, Math.PI * 2);
      g.fill();
      if (selected) {
        g.strokeStyle = '#16191e';
        g.lineWidth = 1.5;
        g.stroke();
      }
    }
    for (let i = 0; i < points.length; i++) if (i !== chosen) dot(i);
    dot(chosen);
    g.restore();
  }
  function stop() {
    ++seq;
    cancelAnimationFrame(anim);
    if (active) rpc('off', { token: 9812 }).catch(fail);
    active?.classList.remove('on');
    active = null;
    playingTick = null;
    stopButton.disabled = true;
    draw();
  }
  async function listen(after) {
    const button = after ? $('#tcAfter') : $('#tcBefore');
    if (button === active) return stop();
    if (base !== revision) return fail(uiText('Проект изменился. Откройте карту темпа заново'));
    stop();
    const id = ++seq,
      c = tempoClock(after ? local : doc);
    active = button;
    button.classList.add('on');
    stopButton.disabled = false;
    try {
      const data = await rpc('hearTempo', {
        revision: base,
        from: view.from,
        to: view.to,
        change: after ? { points } : null,
      });
      if (seq !== id || !scope.isConnected) return;
      const start = performance.now();
      const run = () => {
        if (id !== seq || !scope.isConnected) return;
        const seconds = (performance.now() - start) / 1000;
        if (seconds > data.seconds + 0.45) return stop();
        playingTick = Math.min(data.to, c.after(data.from, seconds));
        draw();
        anim = requestAnimationFrame(run);
      };
      run();
    } catch (error) {
      if (seq === id) {
        stop();
        fail(error);
      }
    }
  }
  function rampInfo() {
    const a = points[chosen],
      beats = $('#tcBeats'),
      b = $('#tcEnd'),
      every = +$('#tcEvery').value;
    const end = a.tick + Math.round(beats.valueAsNumber * ppq);
    const valid = beats.validity.valid && b.validity.valid && end <= length && end > a.tick;
    const to = Math.min(length - 1, end),
      count = Math.ceil((to - a.tick) / every);
    const old = points.filter((pt) => pt.tick > a.tick && pt.tick <= to).length;
    ramp.disabled = !valid || count < 1 || points.length + count - old > 4097;
    $('#tcRampText').textContent = ramp.disabled
      ? uiText('Проверьте длину и шаг')
      : timeAt(to) + uiText(' · смен ') + count + (old ? uiText(' · заменить ') + old : '');
    return { start: a, to, every, endBpm: b.valueAsNumber };
  }
  function refresh(fit = true) {
    if (fit) measure();
    local = { bpm: points[0].bpm, tempo: points.slice(1) };
    const pt = points[chosen];
    const fields = [Math.floor(pt.tick / bar) + 1, Math.floor((pt.tick % bar) / ppq) + 1, pt.tick % ppq];
    addr.forEach((field, i) => {
      field.disabled = chosen === 0;
      field.value = fields[i];
    });
    bpm.value = +pt.bpm.toFixed(5);
    bpm.title = String(pt.bpm);
    $('#tcCount').textContent = chosen + 1 + ' / ' + points.length;
    $('#tcPosition').textContent = mark(pt.tick);
    hint.textContent = uiText('Щелчок добавляет точку, правая кнопка убирает. Shift для точной настройки.');
    const duration = time(view.to) - time(view.from);
    $('#tcDuration').textContent = fmt(duration, 2) + uiText(' с') + (duration > 30 ? uiText(' · слушать 30 с') : '');
    $('#tcPrev').disabled = chosen === 0;
    $('#tcNext').disabled = chosen === points.length - 1;
    $('#tcDelete').disabled = chosen === 0;
    $('#tcFlat').disabled = points.length < 2;
    undo.disabled = !history.length;
    redo.disabled = !future.length;
    apply.disabled =
      points.length === source.length &&
      points.every((pt, i) => pt.tick === source[i].tick && pt.bpm === source[i].bpm);
    rampInfo();
    draw();
  }
  const state = () => ({ points, chosen });
  function put(next, pick, prev = state()) {
    if (next.length > 4097) {
      fail(uiText('До 4096 смен темпа на проект'));
      return;
    }
    stop();
    history.push(prev);
    if (history.length > 60) history.shift();
    future.length = 0;
    points = next;
    chosen = pick;
    refresh();
  }
  function restore(from, to) {
    if (!from.length) return;
    stop();
    to.push(state());
    ({ points, chosen } = from.pop());
    refresh();
  }
  function reveal() {
    if (points[chosen].tick < view.from || points[chosen].tick >= view.to) {
      view = ranges[0];
      $('#tcScope').value = '0';
    }
    refresh();
  }
  function remove(i) {
    if (i <= 0) return;
    put(
      points.filter((_, k) => k !== i),
      i - 1,
    );
  }
  function add(t, b) {
    const i = idx(t);
    if (points[i].tick === t) {
      chosen = i;
      reveal();
      return;
    }
    const next = points.slice();
    next.splice(i + 1, 0, { tick: t, bpm: b });
    put(next, i + 1);
    reveal();
  }
  function fields(e) {
    if (![...addr, bpm].every((f) => f.disabled || f.validity.valid)) {
      refresh();
      return fail(uiText('Проверьте такт, долю, тик и BPM'));
    }
    const t = (+addr[0].value - 1) * bar + (+addr[1].value - 1) * ppq + Number(addr[2].value);
    const b = e.target === bpm ? bpm.valueAsNumber : points[chosen].bpm;
    if (points.some((pt, i) => i !== chosen && pt.tick === t)) {
      refresh();
      return fail(uiText('В этой позиции уже есть смена темпа'));
    }
    const pt = { tick: t, bpm: b };
    const next = points.map((v, i) => (chosen === i ? pt : v)).sort((a, b) => a.tick - b.tick);
    put(next, next.indexOf(pt));
    reveal();
  }
  for (const field of [...addr, bpm]) field.onchange = fields;
  for (const field of [$('#tcEvery'), $('#tcEnd'), $('#tcBeats')]) field.oninput = rampInfo;
  undo.onclick = () => restore(history, future);
  redo.onclick = () => restore(future, history);
  $('#tcScope').onchange = (e) => {
    stop();
    view = ranges[+e.target.value];
    chosen = idx(view.from);
    refresh();
  };
  $('#tcPrev').onclick = () => {
    chosen--;
    reveal();
  };
  $('#tcNext').onclick = () => {
    chosen++;
    reveal();
  };
  $('#tcDelete').onclick = () => remove(chosen);
  $('#tcFlat').onclick = () => put([points[0]], 0);
  $('#tcPut').onclick = () => {
    add(cursor, points[idx(cursor)].bpm);
    bpm.focus();
    bpm.select();
  };
  ramp.onclick = () => {
    const { start, to, every, endBpm } = rampInfo();
    if (ramp.disabled) return;
    const next = points.slice(0, chosen + 1);
    for (let t = start.tick + every; t < to; t += every)
      next.push({ tick: t, bpm: start.bpm + ((endBpm - start.bpm) * (t - start.tick)) / (to - start.tick) });
    const pick = next.length;
    next.push({ tick: to, bpm: endBpm }, ...points.filter((pt) => pt.tick > to));
    put(next, pick);
    reveal();
  };
  function hit(e) {
    const r = canvas.getBoundingClientRect();
    const px = e.clientX - r.left,
      py = e.clientY - r.top;
    const raw = view.from + ((px - left) * (view.to - view.from)) / w;
    const tick = clamp(e.shiftKey ? Math.round(raw) : snap(raw), view.from, view.to - 1);
    const scale = e.shiftKey ? 10 : 1;
    const b = clamp(Math.round((low + ((h + 14 - py) * (high - low)) / h) * scale) / scale, 20, 400);
    let distance = 11,
      index = -1;
    for (let i = 0; i < points.length; i++) {
      const pt = points[i];
      if (pt.tick < view.from || pt.tick >= view.to) continue;
      const d = Math.hypot(x(pt.tick) - px, y(pt.bpm) - py);
      if (d < distance) {
        index = i;
        distance = d;
      }
    }
    return { tick, bpm: b, index };
  }
  canvas.oncontextmenu = (e) => e.preventDefault();
  canvas.onpointerdown = (e) => {
    if (hold) return;
    const pt = hit(e);
    if (e.button === 2 || e.ctrlKey) {
      remove(pt.index);
      return;
    }
    if (e.button !== 0) return;
    e.preventDefault();
    stop();
    const prior = state();
    if (pt.index >= 0) chosen = pt.index;
    else {
      const i = idx(pt.tick);
      if (points[i].tick === pt.tick) {
        chosen = i;
        points = points.map((v, k) => (k === i ? { tick: pt.tick, bpm: pt.bpm } : v));
      } else {
        if (points.length >= 4097) return fail(uiText('До 4096 смен темпа на проект'));
        chosen = i + 1;
        points = points.slice();
        points.splice(chosen, 0, { tick: pt.tick, bpm: pt.bpm });
      }
    }
    hold = { prior, id: e.pointerId, x: e.clientX, y: e.clientY, moved: false };
    canvas.setPointerCapture(e.pointerId);
    refresh(false);
  };
  canvas.onpointermove = (e) => {
    const pt = hit(e);
    if (!hold) {
      hint.textContent = timeAt(pt.tick) + ' · ' + pt.tick + uiText(' тиков · ') + fmt(pt.bpm, 1) + ' BPM';
      return;
    }
    if (hold.id !== e.pointerId) return;
    if (!hold.moved && Math.hypot(e.clientX - hold.x, e.clientY - hold.y) < 3) return;
    hold.moved = true;
    const t =
      chosen === 0
        ? 0
        : clamp(pt.tick, points[chosen - 1].tick + 1, (points[chosen + 1]?.tick ?? length) - 1);
    points = points.map((v, k) => (k === chosen ? { tick: t, bpm: pt.bpm } : v));
    refresh(false);
  };
  function release(e) {
    if (!hold || e.pointerId !== hold.id) return;
    const prior = hold.prior;
    hold = null;
    if (e.type === 'pointercancel') {
      ({ points, chosen } = prior);
      refresh();
    } else if (points !== prior.points) put(points, chosen, prior);
    else refresh();
  }
  canvas.onpointerup = canvas.onpointercancel = canvas.onlostpointercapture = release;
  canvas.onpointerleave = () => {
    if (!hold) refresh(false);
  };
  $('#tcBefore').onclick = () => listen(false);
  $('#tcAfter').onclick = () => listen(true);
  stopButton.onclick = stop;
  $('#tcCancel').onclick = close;
  apply.onclick = async () => {
    if (base !== revision) return fail(uiText('Проект изменился. Откройте карту темпа заново'));
    apply.disabled = true;
    stop();
    try {
      await edit(uiText('Карта темпа'), [{ op: 'tempo', points }]);
      if (scope.isConnected) close();
    } catch (e) {
      apply.disabled = false;
      fail(e);
    }
  };
  const observer = new ResizeObserver(draw);
  observer.observe(canvas);
  whenPanelCloses(() => {
    observer.disconnect();
    stop();
  });
  stopButton.disabled = true;
  refresh();
}
