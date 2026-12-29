// An explicit per-panel port session. Standard Play, remote transports
// and Sound previews can never start the output.
let dawView = null;
async function dawPanel() {
  if (armed) finishRecord();
  await queue;
  if (dialog.open) return;
  if (playing) await transport('pause');
  if (dialog.open) return;
  const score = p,
    base = revision,
    chosen = selNotes(),
    length = tickTotal();
  const bar = score.beats_per_bar * ppq,
    clock = tempoClock(score);
  const position = clamp(Math.round(estimated()), 0, length - 1);
  const ranges = [{ name: uiText('Весь проект'), from: 0, to: length }];
  if (score.loop_start > 0 || score.loop_end < length)
    ranges.push({ name: uiText('Петля'), from: score.loop_start, to: score.loop_end });
  if (position > 0) ranges.push({ name: uiText('С курсора'), from: position, to: length });
  if (chosen.length)
    ranges.push({
      name: uiText('Время выделения'),
      from: Math.min(...chosen.map((n) => n.start)),
      to: Math.max(...chosen.map((n) => n.start + n.duration)),
    });
  const initial = chosen.length ? ranges.length - 1 : score.loop_on && ranges[1]?.name === uiText('Петля') ? 1 : 0;
  modal(
    uiText('Выход MPE в DAW'),
    uiText`<div class="stack" id="dawBody">
    <div class="row dawHead"><i id="dawLamp"></i><strong>Lada MPE</strong>
    <span id="dawLink" role="status">Выход закрыт</span><span class="spacer"></span>
    <button id="dawOpen" class="action">${icon('plug', 16)}Создать выход</button></div>
    <p>Создайте выход и выберите <b>Lada MPE</b> как вход в программе записи. На синтезаторе включите нижнюю зону MPE с общим каналом 1 и диапазоном ноты ±48 полутонов.</p>
    <div class="fields"><label>Передавать дорожку<select id="dawTrack">${score.tracks.map((t, i) => opt(t.id, i + 1 + ' · ' + t.name, t.id === trackID)).join('')}</select></label>
    <label>Участок<select id="dawRange">${ranges.map((r, i) => opt(i, r.name, initial === i)).join('')}</select></label></div>
    <div id="dawScore">
      <canvas id="dawCanvas" role="img" aria-label="Передаваемые ноты"></canvas>
      <i id="dawPosition" hidden></i>
    </div>
    <div class="row dawReadout"><span id="dawAt"></span><small id="dawDuration"></small><span class="spacer"></span>${check('dawRepeat', uiText('Повторять'), false)}</div>
    <div class="fields">
    <label>В колонках Lada<select id="dawMonitor">${opt('others', uiText('Остальные партии')) + opt('all', uiText('Весь микс')) + opt('mute', uiText('Тишина'))}</select></label>
    ${num('dawAdjust', uiText('Задержка MIDI, мс · −10…+50'), 0, -10, 50)}
    </div>
    <small>Передаётся одна партия, даже если на ней включено заглушение. До 14 одновременных нот. Выход виден локальным MIDI-программам до закрытия окна. Выбор тембра и запись выполняются в принимающей программе.</small>
    <div class="row dawActions"><span id="dawMessage" role="status"></span><span class="spacer"></span>
      <button id="dawStop" class="action" disabled>${icon('stop', 13, true)}Стоп</button>
      <button id="dawPlay" class="primary big" disabled>${icon('play', 14, true)}Передать</button>
    </div>
  </div>`,
    675,
  );
  const body = $('#dawBody'),
    open = $('#dawOpen'),
    link = $('#dawLink'),
    lamp = $('#dawLamp'),
    play = $('#dawPlay'),
    stop = $('#dawStop'),
    track = $('#dawTrack'),
    range = $('#dawRange'),
    monitor = $('#dawMonitor'),
    adjust = $('#dawAdjust'),
    repeat = $('#dawRepeat'),
    message = $('#dawMessage'),
    progress = $('#dawPosition'),
    readout = $('#dawAt'),
    canvas = $('#dawCanvas');
  const section = () => ranges[+range.value],
    selectedTrack = () => score.tracks.find((t) => t.id === +track.value);
  const valid = () => dialog.open && body.isConnected;
  let id = '',
    run = '',
    busy = false,
    obsolete = false,
    notes = 0;
  function refresh() {
    const fixed = !!run || busy || obsolete;
    for (const input of [range, monitor, track, adjust]) input.disabled = fixed;
    open.disabled = busy || obsolete;
    const r = section();
    repeat.disabled = fixed || r.to - r.from < ppq / 16;
    play.disabled = !id || fixed || !notes || !adjust.checkValidity();
    stop.disabled = !run || busy;
    lamp.classList.toggle('linked', !!id);
    lamp.classList.toggle('sending', !!run);
    link.textContent = obsolete
      ? uiText('Партитура изменилась')
      : run
        ? uiText('Идёт передача')
        : id
          ? uiText('Выход открыт')
          : uiText('Выход закрыт');
    open.innerHTML = icon('plug', 16) + (id ? uiText('Закрыть выход') : uiText('Создать выход'));
    if (!run) progress.hidden = true;
  }
  function draw() {
    const width = canvas.clientWidth,
      height = canvas.clientHeight,
      scale = window.devicePixelRatio || 1;
    if (!width || !height) return;
    canvas.width = Math.round(width * scale);
    canvas.height = Math.round(height * scale);
    const ctx = canvas.getContext('2d');
    ctx.scale(scale, scale);
    const t = selectedTrack(),
      { from, to } = section(),
      x = (tick) => ((tick - from) * width) / (to - from),
      ink = color(t);
    const ns = t.notes.filter((n) => n.start < to && n.start + n.duration > from);
    notes = ns.length;
    const lo = Math.min(...ns.map((n) => n.step)),
      hi = Math.max(...ns.map((n) => n.step));
    let stride = 1;
    while (((to - from) * 36) / (stride * bar) > width) stride *= 2;
    ctx.fillStyle = '#a1a8b4';
    ctx.font = '10px Menlo,monospace';
    ctx.textBaseline = 'top';
    for (let i = Math.ceil(from / bar / stride) * stride; i * bar < to; i += stride) {
      const left = Math.round(x(i * bar));
      ctx.fillStyle = '#34383e';
      ctx.fillRect(left, 0, 1, height);
      ctx.fillStyle = '#9fa8b4';
      ctx.fillText(String(i + 1), left + 5, 5);
    }
    const dy = (height - 35) / Math.max(1, hi - lo);
    for (const n of ns) {
      ctx.fillStyle = ink;
      ctx.globalAlpha = 0.46 + (0.54 * n.velocity) / 127;
      const a = x(Math.max(from, n.start)),
        b = x(Math.min(to, n.start + n.duration));
      const y = hi === lo ? 0.6 * height : 21 + (hi - n.step) * dy;
      ctx.fillRect(a, y, Math.max(1, b - a - 1), clamp(0.75 * dy, 1.3, 4));
    }
    ctx.globalAlpha = 1;
    if (!notes) {
      ctx.fillStyle = '#b8bec8';
      ctx.textAlign = 'center';
      ctx.font = '13px -apple-system,sans-serif';
      ctx.fillText(uiText('На этом участке дорожка пуста'), width / 2, height / 2);
    }
    canvas.setAttribute('aria-label', t.name + uiText(' · нот ') + notes + ' · ' + timeAt(from) + ' – ' + timeAt(to));
    if (!run) readout.textContent = timeAt(from);
    $('#dawDuration').textContent =
      notes + uiText(' нот · ') + fmt(clock.seconds(to) - clock.seconds(from), 2) + uiText(' с · ') + gridName();
    if (to - from < ppq / 16) repeat.checked = false;
    refresh();
  }
  const positionAt = (tick) => {
    const { from, to } = section();
    readout.textContent = timeAt(tick);
    progress.hidden = false;
    progress.style.left = clamp((100 * (tick - from)) / (to - from), 0, 99.8) + '%';
  };
  const disconnect = async () => {
    const old = id;
    id = '';
    run = '';
    if (old) await rpc('dawClose', { id: old });
  };
  open.onclick = async () => {
    if (busy || obsolete) return;
    busy = true;
    refresh();
    try {
      message.textContent = '';
      $('#dialogError').hidden = true;
      if (id) await disconnect();
      else {
        const port = await rpc('dawOpen', { revision: base });
        if (!valid() || obsolete) {
          await rpc('dawClose', { id: port.id });
          return;
        }
        id = port.id;
        message.textContent = port.virtual
          ? uiText('Выберите вход Lada MPE в DAW')
          : uiText('Тестовый приёмник · без внешней передачи');
      }
    } catch (err) {
      if (valid()) fail(err);
    } finally {
      busy = false;
      if (valid()) refresh();
    }
  };
  play.onclick = async () => {
    if (!id || busy || run || obsolete) return;
    busy = true;
    refresh();
    try {
      $('#dialogError').hidden = true;
      const { from, to } = section();
      const request = {
        track: +track.value,
        from,
        to,
        repeat: repeat.checked,
        monitor: monitor.value,
        adjustment_ms: +adjust.value,
      };
      const data = await rpc('dawPlay', { id, revision: base, request });
      if (!valid() || obsolete) return;
      run = data.run;
      positionAt(from);
      message.textContent = data.notes + uiText(' нот · ') + data.messages + uiText(' сообщений');
    } catch (err) {
      if (valid()) fail(err);
    } finally {
      busy = false;
      if (valid()) refresh();
    }
  };
  stop.onclick = async () => {
    if (!id || busy || obsolete) return;
    busy = true;
    refresh();
    try {
      await rpc('dawStop', { id });
      run = '';
      message.textContent = uiText('Остановлено');
    } catch (err) {
      if (valid()) fail(err);
    } finally {
      busy = false;
      if (valid()) refresh();
    }
  };
  track.onchange = range.onchange = draw;
  adjust.oninput = refresh;
  dawView = (data, nextRevision) => {
    if (!valid() || obsolete) return;
    if (revision !== base || (nextRevision && nextRevision !== base)) {
      obsolete = true;
      disconnect().catch(fail);
      message.textContent = uiText('Откройте выход заново для новой версии');
      refresh();
      return;
    }
    if (!run || busy || !data || data.id !== id) return;
    const stats = data.progress;
    if (!stats) {
      run = '';
      message.textContent = uiText('Остановлено');
      refresh();
      return;
    }
    if (stats.run !== run) return;
    const laps = repeat.checked ? uiText(' · круг ') + (stats.loops + 1) : '';
    message.textContent = stats.messages + uiText(' сообщений') + laps;
    message.title = uiText('Наибольшее опоздание отправки · ') + fmt(stats.late_us / 1000, 2) + uiText(' мс');
    if (stats.playing) positionAt(stats.tick);
    else {
      run = '';
      if (stats.error) fail(stats.error);
      else message.textContent = uiText('Передано сообщений · ') + stats.messages;
      refresh();
    }
  };
  draw();
  const observer = new ResizeObserver(draw);
  observer.observe(canvas);
  whenPanelCloses(() => {
    observer.disconnect();
    dawView = null;
    disconnect().catch(fail);
  });
}
