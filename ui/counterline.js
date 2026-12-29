// Compare the very same edit recipes that MCP clients can propose.
async function counterPanel() {
  if (armed) finishRecord();
  await queue;
  if (!current().notes.length) return toast(uiText('Добавьте ноты на выбранную дорожку'));
  if (playing) await transport('pause');
  const doc = p,
    source = current(),
    ids = selected.size ? [...selected] : undefined,
    count = ids?.length ?? source.notes.length,
    base = revision,
    track = source.id,
    unselected = doc.tracks.filter((t) => t.id !== track),
    accent = color(source),
    second = accent === palette[1] ? palette[0] : palette[1];
  if (count > 512) return toast(uiText('Выделите фразу до 512 нот для второго голоса'));
  let result,
    choice,
    request = 0,
    from,
    hover = -1,
    hear = 0,
    timer,
    markerFrame,
    alive = true,
    playingMode,
    delay;
  modal(
    uiText('Второй голос · ') + gridName(),
    uiText`<form class="stack" id="form">
    <div class="fields three">
      <label>Палитра интервалов<select id="cvPalette">
      ${opt('classic', uiText('Терции и сексты'))}${opt('septimal', uiText('Септимальные · 7/6'))}${opt('neutral', uiText('Нейтральные · 11/9'))}${opt('custom', uiText('Свои отношения'))}</select></label>
      <label>Положение<select id="cvSide">${opt('below', uiText('Ниже мелодии'))}${opt('above', uiText('Выше мелодии'))}</select></label>
      <label>Настройка<select id="cvTuning">${opt('grid', uiText('Ступени ') + gridName())}${opt('scale', uiText('Только ступени лада'), false)}${opt('exact', uiText('Чистые отношения'))}</select></label>
    </div>
    <label hidden id="cvRatiosLabel">До 16 интервалов через пробел, от 1/1 до 2/1 без унисона<input id="cvRatios" maxlength="160" value="7/6 11/9 4/3 3/2 7/4"></label>
    <div class="stack tight" id="cvStages">
      <div class="row"><div id="cvOptions" class="bendGroup"></div><small id="cvStats" aria-live="polite"></small></div>
      <div id="cvView">
        <canvas id="cvGraph" aria-label="Высота двух голосов при каждой атаке. Нажмите на ноту для начала прослушивания с неё"></canvas><div id="cvNeedle" hidden></div>
      </div>
      <div class="row cvLegend"><span style="color:${accent}">● &nbsp;${esc(source.name)}</span><span style="color:${second}">● &nbsp;Второй голос</span><div class="spacer"></div><small id="cvHint"></small></div>
    </div>
    <div class="fields three" id="cvRouting">
      <label>Добавить в<select id="cvDest">${doc.tracks.length < 32 ? opt('new', uiText('Новую дорожку')) : ''}${unselected.map((t) => opt(t.id, t.name)).join('')}</select></label>
      <label>Инструмент<select id="cvPatch">
      ${bank.map((v, i) => opt(i + 1, pad(i + 1, 3) + ' · ' + v.name, i === 306)).join('')}</select></label>
      ${num('cvDelta', uiText('Сдвиг силы нажатия'), -16, -126, 126)}
    </div>
    <div class="row">
      <div class="bendGroup">${[
        ['solo', uiText('Второй голос')],
        ['duet', uiText('Дуэт')],
        ['mix', uiText('В миксе')],
      ]
        .map(
          ([mode, name]) =>
            `<button type="button" class="action" data-cvplay="${mode}">${icon('play', 14)}${name}</button>`,
        )
        .join('')}
      <button id="cvStop" class="action" type="button" title="Остановить" aria-label="Остановить">${icon('stop', 13)}</button></div>
      <small id="cvTime"></small>
    </div>${applyButtons(uiText('Добавить голос'))}</form>`,
    820,
  );
  $('#cancel').onclick = close;
  const scope = $('#form'),
    ok = scope.querySelector('[type=submit]'),
    graph = $('#cvGraph'),
    needle = $('#cvNeedle'),
    dest = $('#cvDest'),
    patch = $('#cvPatch'),
    tuning = $('#cvTuning'),
    delta = $('#cvDelta'),
    options = $('#cvOptions'),
    stats = $('#cvStats'),
    hint = $('#cvHint'),
    group = $('#cvPalette'),
    side = $('#cvSide'),
    controls = $$('[data-cvplay]');
  tuning.querySelector('[value=scale]').disabled = !doc.scale.length;
  scope.onsubmit = async (e) => {
    e.preventDefault();
    if (ok.disabled || !result || !choice) return;
    if (base !== revision) return fail(uiText('Партитура обновлена. Откройте второй голос заново'));
    ok.disabled = true;
    stop();
    scope.inert = true;
    const dest = result.destination,
      first = doc.next_note;
    try {
      await edit(uiText('Второй голос'), choice.edits, () => {
        selectTrack(dest);
        select(
          current()
            .notes.filter((n) => n.id >= first)
            .map((n) => n.id),
        );
        focusNotes(true);
      });
      if (scope.isConnected) close();
    } catch (e) {
      fail(e);
    } finally {
      ok.disabled = false;
      scope.inert = false;
    }
  };
  function value() {
    const custom = group.value === 'custom';
    return {
      track,
      ids,
      side: side.value,
      exact: tuning.value === 'exact',
      in_scale: tuning.value === 'scale',
      ...(custom
        ? {
            ratios: $('#cvRatios')
              .value.trim()
              .split(/[\s,]+/)
              .filter(Boolean),
          }
        : { palette: group.value }),
      velocity_delta: delta.valueAsNumber,
      ...(dest.value === 'new' ? { instrument: +patch.value } : { destination: +dest.value }),
    };
  }
  function stop() {
    ++hear;
    clearTimeout(timer);
    cancelAnimationFrame(markerFrame);
    if (playingMode) rpc('off', { token: 9811 }).catch(fail);
    playingMode = null;
    needle.hidden = true;
    needle.style.transition = 'none';
    controls.forEach((b) => b.classList.remove('on'));
  }
  function ready(okay) {
    ok.disabled = !okay;
    controls.forEach((b) => (b.disabled = !okay));
  }
  function time() {
    if (!result) return;
    const seconds = Math.min(12, tempoClock(doc).between(from, result.to));
    $('#cvTime').textContent = timeAt(from) + ' · ' + fmt(seconds) + uiText(' с');
  }
  const pos = (t) => (t - result.from) / (result.to - result.from);
  async function audition(mode) {
    if (!choice) return;
    if (base !== revision) return fail(uiText('Партитура обновлена. Откройте второй голос заново'));
    stop();
    const id = ++hear;
    playingMode = mode;
    controls.forEach((b) => b.classList.toggle('on', b.dataset.cvplay === mode));
    const { op, ...melody } = choice.edits[0];
    try {
      const data = await rpc('hearCounterline', { melody, revision: base, from, mode });
      if (!alive || id !== hear) return;
      needle.hidden = false;
      const started = performance.now(),
        clock = tempoClock(doc);
      const move = () => {
        if (id !== hear || !alive) return;
        const at = Math.min(data.to, clock.after(data.from, (performance.now() - started) / 1000));
        needle.style.left = pos(at) * 100 + '%';
        if (at < data.to) markerFrame = requestAnimationFrame(move);
      };
      move();
      timer = setTimeout(
        () => {
          if (id === hear) stop();
        },
        1000 * data.seconds + 450,
      );
    } catch (error) {
      if (alive && id === hear) {
        stop();
        fail(error);
      }
    }
  }
  function describe() {
    if (!choice) return;
    if (hover < 0) {
      const muted = dest.value !== 'new' && doc.tracks.find((t) => t.id === +dest.value);
      hint.textContent =
        muted && (muted.mute || (!muted.solo && doc.tracks.some((t) => t.solo)))
          ? uiText('В миксе дорожка заглушена')
          : uiText('Щелчок по фразе задаёт начало прослушивания');
    } else {
      const [, ratio, error, step, fine] = choice.intervals[hover];
      hint.textContent =
        timeAt(result.line[hover][0]) +
        ' · ' +
        ratio +
        ' · ' +
        signed(fmt(error)) +
        uiText(' ¢ · шаг ') +
        signed(step) +
        (fine ? ' (' + signed(fmt(fine)) + ' ¢)' : '');
    }
  }
  function draw() {
    const w = graph.clientWidth,
      h = graph.clientHeight,
      scale = window.devicePixelRatio || 1;
    graph.width = w * scale;
    graph.height = h * scale;
    const c = graph.getContext('2d');
    c.scale(scale, scale);
    c.fillStyle = '#15171b';
    c.fillRect(0, 0, w, h);
    if (!choice || !result) return;
    const triples = result.line,
      lows = triples.map((n) => n[2]),
      others = result.variants.flatMap((v) => v.intervals.map((k) => k[0]));
    const low = Math.min(...lows, ...others) - 60,
      high = Math.max(...lows, ...others) + 60;
    const x = (t) => pos(t) * w,
      y = (v) => h - 12 - ((h - 44) * (v - low)) / (high - low);
    const unit = ppq * doc.beats_per_bar,
      stride = (unit * w) / (result.to - result.from);
    c.font = '11px Menlo,monospace';
    for (let i = 0; i < doc.bars; i++) {
      const left = x(i * unit);
      if (left < 0 || left >= w || i % Math.max(1, Math.ceil(34 / stride))) continue;
      c.fillStyle = '#30333a';
      c.fillRect(Math.floor(left), 0, 1, h);
      c.fillStyle = '#a5aab5';
      c.fillText(String(i + 1), left + 7, 17);
    }
    for (let i = Math.ceil(low / 1200); i <= high / 1200; i++) {
      c.fillStyle = '#ffffff12';
      c.fillRect(0, y(i * 1200), w, 1);
    }
    const thickness = Math.min(6, Math.max(2, (h * 60) / (high - low)));
    triples.forEach(([t, d, lead], i) => {
      const [voice, ratio] = choice.intervals[i];
      const width = Math.max(1, x(t + d) - x(t) - 1.5);
      const left = x(t);
      if (i === hover) {
        c.fillStyle = '#ffffff0f';
        c.fillRect(left, 0, width, h);
      }
      for (const [pitch, ink] of [
        [lead, accent],
        [voice, second],
      ]) {
        c.fillStyle = ink;
        c.fillRect(left, y(pitch) - thickness * 0.5, width, thickness);
      }
      if (width > 42 && Math.abs(y(lead) - y(voice)) > 23) {
        c.fillStyle = '#c0c6d0';
        c.fillText(ratio, left + 3, (y(lead) + y(voice)) * 0.5 + 4);
      }
    });
    c.fillStyle = '#f8c283';
    c.fillRect(Math.round(x(from)), 0, 1.5, h);
  }
  function choose(v) {
    choice = v;
    scope
      .querySelectorAll('[data-cvstyle]')
      .forEach((b) => b.classList.toggle('on', b.dataset.cvstyle === choice.style));
    const err = Math.abs(choice.mean_abs_error_cents);
    stats.textContent =
      count +
      uiText(' нот · встречных ходов ') +
      choice.contrary_moves +
      uiText(' · ошибка ') +
      (err < 0.05 ? '0' : fmt(err)) +
      ' ¢';
    stats.title =
      uiText('Среднее абсолютное отклонение от выбранных интервалов. За пределами лада ') +
      choice.outside_scale +
      uiText(' нот');
    time();
    describe();
    draw();
    ready(true);
    if (playingMode) audition(playingMode);
  }
  async function refresh() {
    const rid = ++request;
    const prior = choice?.style;
    stop();
    ready(false);
    result = choice = undefined;
    hover = -1;
    $('#dialogError').hidden = true;
    $('#cvRatiosLabel').hidden = group.value !== 'custom';
    options.replaceChildren();
    stats.textContent = uiText('Подбираю голос…');
    patch.disabled = dest.value !== 'new';
    if (patch.disabled) patch.value = String(doc.tracks.find((t) => t.id === +dest.value).instrument);
    if (!delta.validity.valid) {
      stats.textContent = uiText('Проверьте сдвиг силы');
      draw();
      return;
    }
    try {
      const r = await rpc('counterline', { revision: base, melody: value() });
      if (!alive || rid !== request) return;
      result = r;
      if (from === undefined || from < r.from || from >= r.to) from = r.from;
      options.innerHTML = r.variants
        .map((v) => `<button type="button" class="action" data-cvstyle="${v.style}">${esc(v.name)}</button>`)
        .join('');
      scope.querySelectorAll('[data-cvstyle]').forEach((b, i) => (b.onclick = () => choose(r.variants[i])));
      choose(r.variants.find((v) => v.style === prior) ?? r.variants[0]);
    } catch (error) {
      if (!alive || rid !== request) return;
      stats.textContent = uiText('Нет вариантов');
      hint.textContent = '';
      draw();
      fail(error);
    }
  }
  function under(e) {
    const t =
      result.from +
      ((result.to - result.from) * (e.clientX - graph.getBoundingClientRect().left)) / graph.clientWidth;
    const i = result.line.findIndex((n) => n[0] > t);
    return i < 0 ? result.line.length - 1 : Math.max(0, i - 1);
  }
  graph.onpointermove = (e) => {
    if (result) {
      hover = under(e);
      describe();
      draw();
    }
  };
  graph.onpointerleave = () => {
    hover = -1;
    describe();
    draw();
  };
  graph.onclick = (e) => {
    if (result) {
      from = result.line[under(e)][0];
      time();
      draw();
      if (playingMode) audition(playingMode);
    }
  };
  controls.forEach((b) => (b.onclick = () => audition(b.dataset.cvplay)));
  $('#cvStop').onclick = stop;
  for (const el of [side, group, patch, tuning, dest]) el.onchange = refresh;
  for (const el of [delta, $('#cvRatios')])
    el.oninput = () => {
      stop();
      ready(false);
      ++request;
      clearTimeout(delay);
      delay = setTimeout(refresh, 200);
    };
  const observer = new ResizeObserver(draw);
  observer.observe(graph);
  whenPanelCloses(() => {
    alive = false;
    stop();
    observer.disconnect();
    clearTimeout(delay);
  });
  await refresh();
}
