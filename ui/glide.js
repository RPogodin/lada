let glidePrefs = { ticks: 120, gap: 120, tie: false, linear: false };
async function glidePanel() {
  if (armed) finishRecord();
  await queue;
  if (playing) await transport('pause');
  const doc = p,
    rev = revision,
    track = current(),
    clock = tempoClock(doc);
  const source = (selected.size ? selNotes() : track.notes.slice()).sort((a, b) => a.start - b.start);
  if (source.length < 2 || source.length > 512) return toast(uiText('Выделите фразу из 2–512 нот'));
  if (source.some((n, i) => i && n.start === source[i - 1].start))
    return toast(uiText('Для скольжения выделите одну мелодическую линию без одновременных атак'));
  const ids = source.map((n) => n.id),
    from = source[0].start,
    to = Math.max(...source.map((n) => n.start + n.duration));
  const size = to - from,
    ink = color(track);
  let snapshot,
    playback = 0,
    stamp = 0,
    timer,
    at = from,
    needleFrame,
    active = true;
  const before = source.map((n) => [n.start, n.duration, n.step, n.fine, n.bend]);
  form(
    uiText('Скольжение между нотами'),
    uiText`
    <div class="row" id="glideMode">
      <div class="bendGroup">
        <button type="button" class="action" id="glideSeparate">Все атаки</button>
        <button type="button" class="action" id="glideTie">Одна атака</button>
      </div>
      <small id="glideCount" aria-live="polite"></small>
    </div>
    <div id="glideChart">
      <canvas id="glideGraph" tabindex="0" role="group" aria-label="График скольжения. Щелчок или стрелки выбирают начало прослушивания. Пробел для проверки"></canvas>
      <div id="glideNeedle"></div>
    </div>
    <div class="row" id="glideLegend"><span>Исходные ноты</span><span style="color:${ink}">Новая высота</span><small id="glideAt"></small></div>
    <div class="fields three">
      ${num('glideTime', uiText('Длина, тики'), glidePrefs.ticks, 1, 3840)}
      ${num('glideGap', uiText('Допуск паузы, тики'), glidePrefs.gap, 0, 960)}
      <label>Форма<select id="glideStyle">${opt('smooth', uiText('Плавная'), !glidePrefs.linear)}${opt('linear', uiText('Прямая'), glidePrefs.linear)}</select></label>
    </div>
    <div id="glideHint"><small id="glideModeHint"></small><small id="glideStatus"></small></div>
    <div class="row" id="glidePlayers">
      <div class="bendGroup">
        <button type="button" class="action withText" id="glideOld">${icon('play', 14)}До</button>
        <button type="button" class="action withText" id="glideNew">${icon('play', 14)}После</button>
        <button type="button" class="action" id="glideStop" aria-label="Остановить">${icon('stop', 13)}</button>
        ${check('glideMix', uiText('В миксе'), false)}
      </div>
      <button type="button" class="action withText" id="glideCopy">${icon('copy', 14)}Для MCP</button>
    </div>`,
    async () => {
      if (!snapshot || !active) return false;
      const { plan, report } = snapshot;
      stop();
      await enqueue(async () => {
        if (rev !== revision || !active || plan !== snapshot?.plan)
          throw Error(uiText('Партитура обновлена. Откройте скольжение заново'));
        const fresh = await rpc('edit', {
          revision: rev,
          label: uiText('Скольжение между нотами'),
          edits: [{ op: 'glide', ...plan }],
        });
        if (active) {
          glidePrefs = { ticks: plan.ticks, gap: plan.gap, tie: plan.tie, linear: plan.linear };
          applyState(fresh);
          select(report.ids);
        }
      });
    },
    742,
  );
  const scope = $('#form'),
    graph = $('#glideGraph'),
    cursor = $('#glideNeedle'),
    old = $('#glideOld'),
    next = $('#glideNew'),
    copy = $('#glideCopy'),
    submit = scope.querySelector('[type=submit]'),
    mix = $('#glideMix'),
    status = $('#glideStatus');
  let tie = glidePrefs.tie;
  function showCursor(tick) {
    cursor.style.left = clamp((100 * (tick - from)) / size, 0, 100) + '%';
    $('#glideAt').textContent = timeAt(tick) + '　· ' + fmt(clock.between(tick, to), 2) + uiText(' с');
  }
  function draw() {
    if (!active) return;
    const w = graph.clientWidth,
      h = graph.clientHeight,
      dpr = window.devicePixelRatio || 1;
    graph.width = Math.round(w * dpr);
    graph.height = Math.round(h * dpr);
    const c = graph.getContext('2d');
    c.scale(dpr, dpr);
    const values = ([t, d, s, f, b]) => {
      const pitch = stepCents(s) + f;
      const points = [[t, pitch + bendAt(b || [], 0)]];
      for (const pt of b || []) if (pt.at > 0 && pt.at < 1) points.push([t + d * pt.at, pitch + pt.cents]);
      points.push([t + d, pitch + bendAt(b || [], 1)]);
      return points;
    };
    const a = before.map(values),
      b = (snapshot?.notes || []).map(values);
    let lo = Infinity,
      hi = -Infinity;
    for (const line of [...a, ...b])
      for (const [, pitch] of line) {
        lo = Math.min(lo, pitch);
        hi = Math.max(hi, pitch);
      }
    const shift = 1200 / doc.edo;
    lo -= shift;
    hi += shift;
    const x = (t) => (w * (t - from)) / size,
      y = (v) => h - 12 - ((h - 36) * (v - lo)) / (hi - lo);
    c.font = '10px Menlo, monospace';
    c.textBaseline = 'middle';
    let stride = ppq;
    while ((stride * w) / size < 42) stride *= 2;
    for (let beat = Math.ceil(from / stride) * stride; beat < to; beat += stride) {
      c.fillStyle = '#353841';
      c.fillRect(Math.round(x(beat)), 20, 1, h - 20);
      c.fillStyle = '#9da5b3';
      if (x(beat) < w - 26) c.fillText(timeAt(beat).slice(1, 5), x(beat) + 4, 10);
    }
    const row = (hi - lo) / (h - 36);
    let interval = 1;
    while ((interval * shift) / row < 9) interval *= 2;
    c.fillStyle = '#ffffff0b';
    for (let s = Math.ceil(rowAtCents(lo) / interval) * interval; stepCents(s) <= hi; s += interval)
      c.fillRect(0, Math.round(y(stepCents(s))), w, 1);
    for (const [start, end] of snapshot?.report.ramps || []) {
      c.fillStyle = ink + '0e';
      c.fillRect(x(start), 20, x(end) - x(start), h - 20);
    }
    function paths(lines, color, width) {
      c.strokeStyle = color;
      c.fillStyle = color;
      c.lineWidth = width;
      c.lineCap = 'round';
      c.lineJoin = 'round';
      for (const line of lines) {
        c.beginPath();
        for (const [t, pitch] of line) c.lineTo(x(t), y(pitch));
        c.stroke();
        const [t, pitch] = line[0];
        c.fillRect(x(t), y(pitch) - 4, 2.5, 8);
      }
    }
    paths(a, '#636977', 4);
    paths(b, ink, 2.25);
    for (const [i, n] of source.entries()) {
      const width = x(n.start + n.duration) - x(n.start);
      if (width < 40 || shift / row < 12) continue;
      c.fillStyle = '#b8bec7';
      c.fillText(spelled(n.step).name, x(n.start) + 5, y(a[i][0][1]) - 10, width - 10);
    }
    showCursor(at);
  }
  function stop() {
    playback++;
    cancelAnimationFrame(needleFrame);
    old.classList.remove('on');
    next.classList.remove('on');
    if (active) showCursor(at);
    rpc('off', { token: 9821 }).catch(fail);
  }
  async function hear(original) {
    if (!snapshot || !active || rev !== revision) return;
    stop();
    const turn = playback;
    try {
      const meta = await rpc('glidePlay', {
        revision: rev,
        plan: snapshot.plan,
        from: at,
        original,
        mix: mix.checked,
      });
      if (!active || playback !== turn) return;
      (original ? old : next).classList.add('on');
      const now = performance.now();
      function animate() {
        if (!active || playback !== turn) return;
        const elapsed = (performance.now() - now) / 1000;
        if (elapsed >= meta.seconds) {
          old.classList.remove('on');
          next.classList.remove('on');
          showCursor(at);
          return;
        }
        showCursor(Math.floor(clock.after(meta.from, elapsed)));
        needleFrame = requestAnimationFrame(animate);
      }
      animate();
    } catch (error) {
      if (active) fail(error);
    }
  }
  function refresh(delay = 0) {
    stop();
    clearTimeout(timer);
    const ticket = ++stamp;
    snapshot = null;
    submit.disabled = old.disabled = next.disabled = copy.disabled = true;
    const plan = {
      track: track.id,
      ids,
      ticks: +$('#glideTime').value,
      gap: +$('#glideGap').value,
      tie,
      linear: $('#glideStyle').value === 'linear',
    };
    for (const id of ['glideTie', 'glideSeparate']) {
      const active = (id === 'glideTie') === tie;
      on('#' + id, active);
      $('#' + id).setAttribute('aria-pressed', String(active));
    }
    $('#glideModeHint').textContent = tie
      ? uiText('В каждой связке останется атака и сила первой ноты. На длинной линии звук может затихнуть.')
      : uiText('Каждая нота сохраняет собственную атаку и силу. Высота к началу следующей ноты плавно переходит в её высоту.');
    $('#glideCount').textContent = uiText('Расчёт…');
    status.textContent = uiText('Допуск одинаков для пауз и перекрытий.');
    timer = setTimeout(async () => {
      if (!active || ticket !== stamp) return;
      try {
        if (!scope.checkValidity()) throw Error(uiText('Проверьте длину и допуск'));
        const r = await rpc('glidePlan', { revision: rev, plan });
        if (!active || ticket !== stamp || !scope.isConnected) return;
        if (r.error) throw Error(r.error);
        snapshot = { plan, ...r };
        const v = r.report;
        const parts = [uiText`Переходов ${v.ramps.length}`];
        if (v.separate) parts.push(uiText('пропусков по времени ') + v.separate);
        if (v.limited) parts.push(uiText('за пределами изгиба ') + v.limited);
        if (tie && v.rearticulated) parts.push(uiText('повторных атак ') + v.rearticulated);
        if (v.recentred) parts.push(uiText('смен опоры ') + v.recentred);
        if (clock.between(from, to) > 30) parts.push(uiText('проба до 30 с'));
        $('#glideCount').textContent = uiText`Ноты　${v.input} → ${v.ids.length}`;
        status.textContent = r.changed ? parts.join(' · ') : uiText('Высоты уже совпадают. Изменений нет.');
        submit.disabled = copy.disabled = !r.changed;
        old.disabled = next.disabled = false;
      } catch (err) {
        if (!active || ticket !== stamp) return;
        status.textContent = err.message;
        $('#glideCount').textContent = uiText('Без изменений');
      }
      draw();
    }, delay);
  }
  $('#glideTie').onclick = () => {
    tie = true;
    refresh();
  };
  $('#glideSeparate').onclick = () => {
    tie = false;
    refresh();
  };
  $('#glideStyle').onchange = () => refresh();
  for (const id of ['glideTime', 'glideGap']) $('#' + id).oninput = () => refresh(90);
  graph.onpointerdown = (e) => {
    stop();
    const r = graph.getBoundingClientRect();
    at = clamp(Math.round(from + (size * (e.clientX - r.left)) / r.width), from, to - 1);
    showCursor(at);
  };
  graph.onkeydown = (e) => {
    if (e.code === 'Space') {
      e.preventDefault();
      hear(e.shiftKey);
      return;
    }
    if (!['ArrowLeft', 'ArrowRight', 'Home'].includes(e.code)) return;
    e.preventDefault();
    stop();
    at = e.code === 'Home' ? from : clamp(at + (e.code === 'ArrowRight' ? 1 : -1) * noteLen(), from, to - 1);
    showCursor(at);
  };
  old.onclick = () => hear(true);
  next.onclick = () => hear(false);
  $('#glideStop').onclick = stop;
  mix.onchange = stop;
  copy.onclick = async () => {
    if (!snapshot || rev !== revision) return;
    const text = JSON.stringify({ revision: rev, dry_run: true, edits: [{ op: 'glide', ...snapshot.plan }] });
    if (await rpc('copySetup', { text })) toast(uiText('Скопирована команда edit для проверки'));
    else fail(uiText('Не удалось скопировать команду'));
  };
  const observer = new ResizeObserver(draw);
  observer.observe(graph);
  whenPanelCloses(() => {
    active = false;
    stop();
    clearTimeout(timer);
    observer.disconnect();
  });
  refresh();
}
