// A knob for moving a phrase between two grids. Rust chooses each note's
// destination once and returns the signed offset used by the lower chart.
function morphPanel() {
  const score = p,
    base = revision,
    track = current(),
    chosen = selNotes(),
    clock = tempoClock(score);
  if (!score.tracks.some((t) => t.notes.length)) return toast(uiText('Добавьте ноты в проект'));
  const first = chosen[0] ?? track.notes[0],
    startTarget = score.edo === 12 ? 19 : 12;
  let points = [],
    stepIndex = 0,
    from = 0,
    to = 0,
    cursor = 0,
    sample = [],
    report = null,
    gesture = null;
  let alive = true,
    seq = 0,
    timer,
    playback = '',
    frame,
    serial = 0;
  form(
    uiText`Переход между строями · ${gridName()}`,
    uiText`
    <div id="mhTop">
      <label>Ноты<select id="mhScope">
      ${chosen.length ? opt('selected', uiText('Выделено · ') + chosen.length, true) : ''}
      ${track.notes.length ? opt('track', uiText('Вся дорожка')) : ''}
      ${opt('all', uiText('Все дорожки'))}</select></label>
      <label>Опора<select id="mhAnchor">
        ${opt(score.tonic, uiText('Тоника · ') + signed(score.tonic), true)}
        ${score.tonic ? opt(0, 'A4 · 0') : ''}
        ${first && first.step !== score.tonic && first.step !== 0 ? opt(first.step, uiText('Первая нота · ') + signed(first.step)) : ''}</select></label>
      ${num('mhGrid', uiText('Второй строй, EDO'), startTarget, 2, 600)}
    </div>
    <div class="row mhControls">
      <select id="mhPreset" aria-label="Форма перехода">
        <option value="back">К исходным нотам</option>
        <option value="forward">Ко второму строю</option>
        <option value="arch">Туда и обратно</option>
        <option value="hold">Второй строй целиком</option>
        <option value="custom" disabled>Свой переход</option>
      </select>
      <span class="spacer"></span>
      <div class="bendGroup" id="mhTargets">${[12, 17, 19, 22, 24, 31, 53, 72].map((n) => `<button type="button" class="action" data-grid="${n}">${n}</button>`).join('')}</div>
    </div>
    <div class="stack tight">
      <div class="row"><small id="mhCaption"></small><small id="mhPosition"></small></div>
      <div id="mhStage">
        <canvas id="mhChart" tabindex="0" role="group" aria-label="Доля второго строя и изменение высоты нот. Стрелки вправо и влево выбирают точку, вверх и вниз меняют долю. Delete удаляет точку."></canvas>
        <div id="mhBar" hidden></div>
      </div>
      <div class="row"><small id="mhStats" aria-live="polite"></small><small id="mhMerged"></small></div>
    </div>
    <div id="mhFields">
      <label>Точка<select id="mhIndex"></select></label>
      ${num('mhTick', uiText('Время, тики'), 0, 0, tickTotal())}
      ${num('mhAmount', uiText('Доля, %'), 100, 0, 100)}
      <button class="action" type="button" id="mhAdd" title="Добавить точку" aria-label="Добавить точку">${icon('plus')}</button>
      <button class="action" type="button" id="mhDelete" title="Убрать точку" aria-label="Убрать точку">${icon('trash')}</button>
    </div>
    <div class="row">
      <div class="bendGroup">
        <button type="button" id="mhBefore" class="action">${icon('play', 14)}До</button>
        <button type="button" id="mhAfter" class="action">${icon('play', 14)}После</button>
        <button type="button" id="mhStop" title="Остановить" aria-label="Остановить">${icon('stop', 14)}</button>
        ${check('mhMix', uiText('В миксе'), true)}
      </div>
      <small id="mhDuration"></small>
    </div>
    <small>0% оставляет исходную ноту, 100% ведёт к ближайшей ступени второго строя. Щёлкните вверху графика для новой точки или внизу, чтобы слушать с этого места. Сохраняются поправки и изгибы нот. Сетка проекта останется ${gridName()}.</small>
    `,
    async () => {
      if (!report?.changed) return false;
      stop();
      return edit(uiText('Переход между строями'), [{ op: 'morph', ...plan() }]);
    },
    750,
    uiText('Применить'),
  );
  const canvas = $('#mhChart'),
    ctx = canvas.getContext('2d'),
    scope = $('#mhScope'),
    anchor = $('#mhAnchor'),
    gridInput = $('#mhGrid'),
    preset = $('#mhPreset'),
    mix = $('#mhMix'),
    amount = $('#mhAmount'),
    tick = $('#mhTick'),
    selector = $('#mhIndex'),
    add = $('#mhAdd'),
    remove = $('#mhDelete'),
    before = $('#mhBefore'),
    after = $('#mhAfter'),
    needle = $('#mhBar'),
    ok = $('#form [type="submit"]');
  const w = 700,
    h = 224,
    left = 54,
    right = w - 19,
    top = 16,
    bottom = 116,
    zero = 175,
    range = 33;
  const scale = Math.min(3, window.devicePixelRatio || 1);
  canvas.width = w * scale;
  canvas.height = h * scale;
  ctx.scale(scale, scale);
  const x = (t) => left + ((right - left) * (t - from)) / (to - from),
    y = (v) => bottom - (bottom - top) * v;
  const plan = () => ({
    tracks: scope.value === 'all' ? score.tracks.filter((t) => t.notes.length).map((t) => t.id) : [track.id],
    ...(scope.value === 'selected' ? { ids: chosen.map((n) => n.id) } : {}),
    target_edo: +gridInput.value,
    anchor: +anchor.value,
    points,
  });
  const val = (t) => {
    let a = points[0];
    if (t <= a.tick) return a.value;
    for (const b of points.slice(1)) {
      if (t <= b.tick) return a.value + ((b.value - a.value) * (t - a.tick)) / (b.tick - a.tick);
      a = b;
    }
    return a.value;
  };
  function spanOfNotes() {
    const notes =
      scope.value === 'selected'
        ? chosen
        : scope.value === 'all'
          ? score.tracks.flatMap((t) => t.notes)
          : track.notes;
    from = Math.min(...notes.map((n) => n.start));
    to = Math.max(...notes.map((n) => n.start + n.duration));
    cursor = from;
    mix.disabled = scope.value === 'all';
    if (mix.disabled) mix.checked = true;
    if (preset.value === 'custom') preset.value = 'back';
    preset.querySelector('[value="arch"]').disabled = to - from < 2;
    if (to - from < 2 && preset.value === 'arch') preset.value = 'forward';
    setPreset();
  }
  function setPreset() {
    const d = preset.value;
    points =
      d === 'hold'
        ? [{ tick: from, value: 1 }]
        : d === 'arch'
          ? [
              { tick: from, value: 0 },
              { tick: Math.floor((from + to) / 2), value: 1 },
              { tick: to, value: 0 },
            ]
          : [
              { tick: from, value: d === 'back' ? 1 : 0 },
              { tick: to, value: d === 'back' ? 0 : 1 },
            ];
    stepIndex = 0;
    update(false);
  }
  function path(vertices, color, width = 1, fill = null) {
    ctx.beginPath();
    for (const [x, y] of vertices) ctx.lineTo(x, y);
    ctx.strokeStyle = color;
    ctx.lineWidth = width;
    ctx.stroke();
    if (fill) {
      ctx.lineTo(right, bottom);
      ctx.lineTo(left, bottom);
      ctx.closePath();
      ctx.fillStyle = fill;
      ctx.fill();
    }
  }
  function drawChart() {
    ctx.fillStyle = '#17191d';
    ctx.fillRect(0, 0, w, h);
    ctx.font = fs(11);
    ctx.textBaseline = 'middle';
    ctx.textAlign = 'right';
    for (const v of [0, 0.5, 1]) {
      const at = Math.round(y(v)) + 0.5;
      path(
        [
          [left, at],
          [right, at],
        ],
        '#383c43',
      );
      ctx.fillStyle = '#adb5c2';
      ctx.fillText(v * 100 + '%', left - 10, at);
    }
    const bar = score.beats_per_bar * ppq;
    let stride = to - from <= bar * 2 ? ppq : bar;
    while ((stride * (right - left)) / (to - from) < 58) stride *= 2;
    for (let i = Math.ceil(from / stride) * stride; i <= to; i += stride) {
      const tx = Math.round(x(i)) + 0.5;
      path(
        [
          [tx, top],
          [tx, h - 10],
        ],
        '#ffffff0e',
      );
      ctx.fillStyle = '#949ca9';
      ctx.textAlign = 'center';
      ctx.fillText(
        1 + Math.floor(i / bar) + (i % bar ? '.' + (1 + Math.floor((i % bar) / ppq)) : ''),
        tx,
        bottom + 13,
      );
    }
    path(
      [[left, y(val(from))], ...points.map((pt) => [x(pt.tick), y(pt.value)]), [right, y(val(to))]],
      '#87e3bf',
      2.2,
      '#87e3bf18',
    );
    points.forEach((pt, i) => {
      ctx.beginPath();
      ctx.arc(x(pt.tick), y(pt.value), i === stepIndex ? 6 : 4, 0, Math.PI * 2);
      ctx.fillStyle = i === stepIndex ? '#f4fcff' : '#87e3bf';
      ctx.fill();
      ctx.lineWidth = 1.5;
      ctx.strokeStyle = '#263f3a';
      ctx.stroke();
    });
    let maximum = 1;
    for (const n of sample) maximum = Math.max(maximum, Math.abs(n.offset));
    const max = Math.ceil(maximum / 5) * 5;
    path(
      [
        [left, zero + 0.5],
        [right, zero + 0.5],
      ],
      '#5a626b',
    );
    ctx.fillStyle = '#b9c1cc';
    ctx.textAlign = 'right';
    ctx.font = fs(10);
    for (const v of [-1, 0, 1]) ctx.fillText(signed(v * max) + '¢', left - 10, zero - v * range);
    for (const n of sample) {
      const a = Math.max(from, n.start),
        b = Math.min(to, n.end);
      if (a >= b) continue;
      const pos = (t) => zero - (range * n.offset * val(t)) / max;
      const list = [[x(a), pos(a)]];
      for (const pt of points) if (pt.tick > a && pt.tick < b) list.push([x(pt.tick), pos(pt.tick)]);
      list.push([Math.max(x(a) + 1.4, x(b) - 1), pos(b)]);
      path(list, palette[n.color] + 'cf', 2.6);
    }
    path(
      [
        [x(cursor), 2],
        [x(cursor), h - 7],
      ],
      '#fac385',
      1.2,
    );
    $('#mhDuration').textContent =
      uiText`С ${timeAt(cursor)} · ${fmt(Math.min(15, clock.between(cursor, to)), 1)} с`;
    $('#mhPosition').textContent =
      `${timeAt(points[stepIndex].tick)} · ${Math.round(100 * points[stepIndex].value)}%`;
  }
  function stop() {
    ++serial;
    cancelAnimationFrame(frame);
    if (playback) rpc('off', { token: 9814 }).catch(fail);
    playback = '';
    needle.hidden = true;
    before.classList.remove('on');
    after.classList.remove('on');
  }
  async function hear(side) {
    if (!report) return;
    const wasPlaying = playback === side;
    stop();
    if (wasPlaying) return;
    playback = side;
    const request = ++serial;
    (side === 'before' ? before : after).classList.add('on');
    try {
      const data = await rpc('morphPreview', {
        revision: base,
        plan: plan(),
        play: side,
        from: cursor,
        mix: mix.checked,
      });
      if (!alive || request !== serial) return;
      const start = performance.now(),
        origin = clock.seconds(data.from);
      needle.hidden = false;
      function animate() {
        const elapsed = (performance.now() - start) / 1000;
        if (elapsed >= data.seconds + 0.3) return stop();
        needle.style.left = (100 * x(Math.min(data.to, clock.tick(origin + elapsed)))) / w + '%';
        frame = requestAnimationFrame(animate);
      }
      animate();
    } catch (e) {
      if (request === serial) {
        stop();
        fail(e);
      }
    }
  }
  function controls() {
    selector.innerHTML = points
      .map((pt, i) => opt(i, i + 1 + ' / ' + points.length, stepIndex === i))
      .join('');
    const a = points[stepIndex];
    tick.min = stepIndex ? points[stepIndex - 1].tick + 1 : from;
    tick.max = stepIndex + 1 < points.length ? points[stepIndex + 1].tick - 1 : to;
    tick.value = a.tick;
    amount.value = Math.round(100 * a.value);
    add.disabled = points.length >= Math.min(16, to - from + 1);
    remove.disabled = points.length <= 1;
    drawChart();
  }
  function update(custom = true) {
    if (custom) preset.value = 'custom';
    stop();
    controls();
    report = null;
    before.disabled = after.disabled = ok.disabled = true;
    $('#mhStats').textContent = uiText('Расчёт…');
    $('#mhMerged').textContent = '';
    $('#dialogError').hidden = true;
    $('#mhCaption').textContent = uiText`Доля ${gridInput.value || '…'} EDO и сдвиг нот в центах`;
    for (const b of $$('#mhTargets [data-grid]'))
      b.classList.toggle('on', +b.dataset.grid === +gridInput.value);
    const id = ++seq;
    clearTimeout(timer);
    timer = setTimeout(async () => {
      if (!gridInput.validity.valid) return;
      try {
        const data = await rpc('morphPreview', { revision: base, plan: plan() });
        if (id !== seq || !alive) return;
        report = data;
        sample = data.sample;
        before.disabled = false;
        after.disabled = ok.disabled = !data.changed;
        $('#mhStats').textContent =
          uiText`Изменится ${data.changed} из ${data.total} нот · до ${fmt(data.max_cents, 2)} ¢`;
        $('#mhMerged').textContent = data.merged_onsets
          ? uiText`Совпадений при атаке · ${data.merged_onsets}`
          : data.total > sample.length
            ? uiText`На графике · ${sample.length}`
            : '';
        drawChart();
      } catch (e) {
        if (id === seq && alive) {
          $('#mhStats').textContent = uiText('Проверьте параметры');
          fail(e);
        }
      }
    }, 90);
  }
  function erase() {
    if (points.length === 1) return;
    points.splice(stepIndex, 1);
    stepIndex = Math.min(stepIndex, points.length - 1);
    update();
  }
  function insert(at, v) {
    if (points.length >= 16 || points.some((pt) => pt.tick === at)) return false;
    points.push({ tick: at, value: v });
    points.sort((a, b) => a.tick - b.tick);
    stepIndex = points.findIndex((p) => p.tick === at);
    update();
    return true;
  }
  add.onclick = () => {
    const times = [from - 1, ...points.map((pt) => pt.tick), to + 1];
    let best = 0;
    for (let i = 1; i < times.length - 1; i++)
      if (times[i + 1] - times[i] > times[best + 1] - times[best]) best = i;
    const t = Math.floor((times[best] + times[best + 1]) / 2);
    insert(t, Math.round(val(t) * 100) / 100);
  };
  remove.onclick = erase;
  tick.onchange = () => {
    if (!tick.validity.valid) {
      controls();
      return;
    }
    points[stepIndex].tick = +tick.value;
    update();
  };
  amount.onchange = () => {
    if (!amount.validity.valid) {
      controls();
      return;
    }
    points[stepIndex].value = +amount.value / 100;
    update();
  };
  selector.onchange = () => {
    stepIndex = +selector.value;
    controls();
  };
  gridInput.oninput = () => update(false);
  anchor.onchange = () => update(false);
  scope.onchange = spanOfNotes;
  preset.onchange = setPreset;
  mix.onchange = stop;
  $('#mhTargets').onclick = (e) => {
    const b = e.target.closest('button');
    if (b) {
      gridInput.value = b.dataset.grid;
      update(false);
    }
  };
  before.onclick = () => hear('before');
  after.onclick = () => hear('after');
  $('#mhStop').onclick = stop;
  function location(e) {
    const box = canvas.getBoundingClientRect();
    const u = ((e.clientX - box.left) * w) / box.width,
      v = ((e.clientY - box.top) * h) / box.height;
    const exact = from + ((to - from) * (u - left)) / (right - left);
    const unit = e.altKey || to - from < 2 * grid() ? 1 : grid();
    return {
      u,
      v,
      t: clamp(Math.round(exact / unit) * unit, from, to),
      value: clamp(Math.round((100 * (bottom - v)) / (bottom - top)) / 100, 0, 1),
    };
  }
  canvas.oncontextmenu = (e) => e.preventDefault();
  canvas.onpointerdown = (e) => {
    const { u, v, t, value } = location(e);
    canvas.focus();
    if (v > bottom + 9) {
      stop();
      cursor = Math.min(to - 1, t);
      drawChart();
      return;
    }
    const found = points.findIndex((pt) => Math.hypot(u - x(pt.tick), v - y(pt.value)) < 11);
    if (found >= 0) {
      stepIndex = found;
      if (e.button === 2) {
        erase();
        return;
      }
      controls();
    } else {
      if (e.button === 2) return;
      if (!insert(t, value)) {
        const exists = points.findIndex((pt) => pt.tick === t);
        if (exists < 0) return;
        stepIndex = exists;
        points[stepIndex].value = value;
        update();
      }
    }
    gesture = e.pointerId;
    canvas.setPointerCapture(gesture);
  };
  canvas.onpointermove = (e) => {
    if (gesture !== e.pointerId) return;
    const { t, value } = location(e);
    points[stepIndex] = { tick: clamp(t, +tick.min, +tick.max), value };
    update();
  };
  canvas.onpointercancel =
    canvas.onlostpointercapture =
    canvas.onpointerup =
      () => {
        gesture = null;
      };
  canvas.onkeydown = (e) => {
    const key = e.code;
    if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Backspace', 'Delete', 'Space'].includes(key))
      return;
    e.preventDefault();
    e.stopPropagation();
    if (key === 'Space') {
      if (!e.repeat) hear('after');
      return;
    }
    if (key === 'Delete' || key === 'Backspace') return erase();
    if (key === 'ArrowLeft' || key === 'ArrowRight') {
      stepIndex = clamp(stepIndex + (key === 'ArrowLeft' ? -1 : 1), 0, points.length - 1);
      controls();
      return;
    }
    const level = points[stepIndex];
    level.value =
      clamp(Math.round(level.value * 100) + (key === 'ArrowUp' ? 1 : -1) * (e.shiftKey ? 10 : 1), 0, 100) /
      100;
    update();
  };
  whenPanelCloses(() => {
    alive = false;
    clearTimeout(timer);
    stop();
  });
  spanOfNotes();
}
