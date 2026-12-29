// Locate a phrase without changing any notes. The agent gets the very same
// IDs, ranking, timing and pitch measurements through motif.find.
async function repeatPanel() {
  if (armed) finishRecord();
  await queue;
  if (playing) await transport('pause');
  const doc = p,
    rev = revision,
    source = current(),
    clock = tempoClock(doc);
  let picked = selNotes().sort((a, b) => a.start - b.start);
  const automatic = !picked.length;
  if (automatic) {
    for (const tick of [at, 0]) {
      picked = [];
      for (const n of source.notes) {
        if (n.start < tick) continue;
        if (n.start === picked.at(-1)?.start) picked[picked.length - 1] = n;
        else if (picked.length >= 4) break;
        else picked.push(n);
      }
      if (picked.length >= 2 || !tick) break;
    }
  }
  if (picked.length < 2 || picked.length > 128 || picked.some((n, i) => i && n.start === picked[i - 1].start))
    return toast(uiText('Для поиска выделите 2–128 нот, по одной на каждое начало'));
  const motif = { track: source.id, ids: picked.map((n) => n.id) },
    notes = new Map();
  for (const t of doc.tracks) for (const n of t.notes) notes.set(n.id, n);
  const byTrack = (id) => doc.tracks.find((t) => t.id === id);
  const position = (tick) => uiText`такт ${Math.floor(tick / (ppq * doc.beats_per_bar)) + 1} · тик ${tick}`;
  const sourceName = `${source.name}　· ${position(picked[0].start)}　· ${automatic ? uiText('нот в образце') : uiText('нот в выделении')} ${picked.length}`;
  modal(
    uiText('Найти повторы мотива'),
    uiText`
    <div class="stack" id="repeatPanel">
      <div class="row"><b id="rpSource">${esc(sourceName)}</b><button class="action withText" id="rpCopy">${icon('copy', 14)}Для MCP</button></div>
      <div class="row" id="rpSearch">
        <select id="rpMode" aria-label="Степень совпадения">
          ${opt('similar', uiText('Похожие фразы'))}${opt('transposed', uiText('С переносом'))}${opt('exact', uiText('Точные копии'))}${opt('mirror', uiText('Зеркальный ход'))}
        </select>
        <select id="rpTrack" aria-label="Где искать">${opt('', uiText('Все дорожки'))}${doc.tracks.map((t, i) => opt(t.id, i + 1 + ' · ' + t.name)).join('')}</select>
        ${check('rpStretch', uiText('С растяжением ритма'), true)}
      </div>
      <div class="row" id="rpGrid">
        <div class="stack tight" id="rpLeft">
          <div class="row"><small id="rpCount" aria-live="polite"></small><div class="bendGroup">
            <button id="rpPrev" aria-label="Предыдущая страница">${icon('left', 14)}</button>
            <button id="rpNext" aria-label="Следующая страница">${icon('right', 14)}</button>
          </div></div>
          <div class="list" id="rpResults" aria-label="Найденные мотивы"></div>
        </div>
        <div id="rpRight" class="stack tight">
          <small id="rpCompare">Рисунок фразы</small>
          <div id="rpGraph"><canvas id="rpChart" role="img" aria-label="Сравнение относительных высот и ритма фраз"></canvas></div>
          <div id="rpMetrics"></div>
        </div>
      </div>
      <div class="row" id="rpTransport">
        <div class="bendGroup">
          <button class="action withText" id="rpBefore">${icon('play', 14)}Исходный</button>
          <button class="action withText" id="rpAfter">${icon('play', 14)}Повтор</button>
          <button class="action" id="rpStop" aria-label="Остановить пробу">${icon('stop', 13)}</button>
          ${check('rpMix', uiText('В миксе'), false)}
        </div>
        <small id="rpPlayInfo"></small>
      </div>
      <hr>
      <div class="row" id="rpPick">
        <label>Выделить<select id="rpIndex">
          ${opt('', uiText('Весь мотив'))}${picked.map((n, i) => opt(i, uiText('Нота ') + (i + 1) + ' · ' + spelled(n.step).name)).join('')}
        </select></label>
        ${check('rpOriginal', uiText('Включая исходный'), true)}
        <div class="actions">
          <button id="rpBatch" class="action">Все на дорожке</button>
          <button id="rpGo" class="primary">К повтору</button>
        </div>
      </div>
      <small id="rpHint"></small>
    </div>`,
    868,
  );
  const scope = $('#repeatPanel'),
    list = $('#rpResults'),
    chart = $('#rpChart'),
    go = $('#rpGo'),
    batch = $('#rpBatch'),
    sourceCheck = $('#rpOriginal'),
    index = $('#rpIndex'),
    before = $('#rpBefore'),
    after = $('#rpAfter'),
    mix = $('#rpMix'),
    mode = $('#rpMode'),
    stretch = $('#rpStretch'),
    target = $('#rpTrack'),
    metrics = $('#rpMetrics'),
    count = $('#rpCount'),
    prev = $('#rpPrev'),
    next = $('#rpNext');
  let active = true,
    request = 0,
    token = 0,
    timeout,
    page,
    hit,
    find,
    offset = 0;
  const live = () => active && scope.isConnected && dialog.open;
  const indexValue = () => (index.value === '' ? null : Number(index.value));
  const stop = () => {
    token++;
    clearTimeout(timeout);
    before.classList.remove('on');
    after.classList.remove('on');
    rpc('off', { token: 9822 }).catch(fail);
  };
  const entryPitch = (n) => stepCents(n.step) + n.fine + bendAt(n.bend || [], 0);
  function draw() {
    const width = chart.clientWidth,
      height = chart.clientHeight;
    if (!live() || width < 1 || height < 1) return;
    const dpr = window.devicePixelRatio || 1;
    chart.width = Math.round(width * dpr);
    chart.height = Math.round(height * dpr);
    const c = chart.getContext('2d');
    c.scale(dpr, dpr);
    const base = entryPitch(picked[0]);
    const ink = hit ? color(byTrack(hit.track)) : '#87e3bf';
    const make = (phrase, factor, offset, sign) =>
      phrase.map((n) => [
        (n.start - phrase[0].start) / factor,
        (n.start + n.duration - phrase[0].start) / factor,
        (entryPitch(n) - offset) * sign,
      ]);
    const a = make(picked, 1, base, 1),
      b = hit
        ? make(
            hit.ids.map((id) => notes.get(id)),
            hit.stretch,
            entryPitch(notes.get(hit.ids[0])),
            page.mode === 'mirror' ? -1 : 1,
          )
        : [];
    const lines = [...a, ...b],
      end = Math.max(...lines.map((n) => n[1]));
    const low = Math.min(...lines.map((n) => n[2])) - 1200 / doc.edo,
      high = Math.max(...lines.map((n) => n[2])) + 1200 / doc.edo;
    const x = (t) => 14 + ((width - 28) * t) / end,
      y = (v) => height - 24 - ((height - 37) * (v - low)) / (high - low);
    c.font = '10px Menlo, monospace';
    c.textAlign = 'center';
    for (const [i, n] of a.entries()) {
      const px = x(n[0]);
      const mark = i === indexValue();
      c.fillStyle = mark ? '#f8c679' : '#34383f';
      c.fillRect(Math.round(px), 8, 1, height - 28);
      if (mark || (a.length < 19 && (!i || px - x(a[i - 1][0]) > 18))) {
        c.fillStyle = mark ? '#ffcd8b' : '#9da4b1';
        c.fillText(String(i + 1), px, height - 7);
      }
    }
    function path(line, color, w) {
      if (!line.length) return;
      c.beginPath();
      c.strokeStyle = color;
      c.lineWidth = 1.3;
      c.globalAlpha = 0.7;
      for (const [t, , v] of line) c.lineTo(x(t), y(v));
      c.stroke();
      c.globalAlpha = 1;
      for (const [i, [start, end, pitch]] of line.entries()) {
        c.fillStyle = i === indexValue() ? '#ffc980' : color;
        c.fillRect(x(start), y(pitch) - w / 2, Math.max(1, x(end) - x(start) - 2), w);
        c.beginPath();
        c.arc(x(start), y(pitch), w * 0.75, 0, Math.PI * 2);
        c.fill();
      }
    }
    path(a, '#767e8a', 6);
    path(b, ink, 3.2);
  }
  function details() {
    stop();
    for (const el of list.querySelectorAll('button')) {
      const isCurrent = page?.matches[+el.dataset.place] === hit;
      el.classList.toggle('on', isCurrent);
      el.setAttribute('aria-pressed', String(isCurrent));
    }
    sourceCheck.disabled = hit?.track !== source.id;
    batch.disabled = go.disabled = after.disabled = !hit;
    if (hit) {
      const t = byTrack(hit.track),
        original = t.id === source.id && sourceCheck.checked;
      const n = page.counts_by_track[hit.track] + Number(original);
      batch.textContent = uiText`Все на дорожке · ${n}`;
      const selected = (indexValue() === null ? picked.length : 1) * n;
      $('#rpHint').textContent = uiText`«${t.name}»　· Нот при выборе всех фраз — ${selected}`;
      $('#rpCompare').textContent =
        page.mode === 'mirror'
          ? uiText('Зеркальный ход развёрнут к исходнику')
          : uiText('Сравнение от первой высоты и атаки');
      const steps = (hit.shift_cents * doc.edo) / 1200;
      metrics.innerHTML = uiText`<div><b style="color:${color(t)}">${esc(t.name)}</b> · ${position(hit.from)}</div>
       <div>Перенос ${doc.temperament ? signed(fmt(hit.shift_cents, 1)) + ' ¢' : signed(fmt(steps, 2)) + uiText(' шага')}　· время ×${fmt(hit.stretch, 2)}</div>
       <small>Отклонение высот ${fmt(hit.pitch_rms_cents, 1)} ¢　· ритма ${fmt(hit.rhythm_rms_percent, 1)} %</small>`;
      $('#rpPlayInfo').textContent =
        fmt(clock.between(hit.from, hit.to), 2) + uiText(' с') + (hit.lower ? uiText(' · нижний голос') : '');
    } else {
      metrics.textContent = uiText('Выберите несколько соседних нот или попробуйте другой режим поиска.');
      batch.textContent = uiText('Все на дорожке');
      $('#rpHint').textContent = uiText('Ноты исходника исключены из поиска. Попробуйте сократить фразу.');
      $('#rpPlayInfo').textContent = '';
    }
    draw();
  }
  async function search(start = 0) {
    const stamp = ++request;
    stop();
    page = hit = null;
    offset = start;
    stretch.disabled = mode.value === 'exact';
    find = {
      mode: mode.value,
      stretch: stretch.checked && !stretch.disabled,
      track: target.value ? +target.value : undefined,
      limit: 16,
      offset,
    };
    count.textContent = uiText('Поиск…');
    list.textContent = '';
    prev.disabled = next.disabled = batch.disabled = go.disabled = before.disabled = after.disabled = true;
    try {
      const data = await rpc('repeatPlan', { revision: rev, motif, find });
      if (!live() || request !== stamp) return;
      page = data;
      count.textContent = data.count
        ? uiText`${offset + 1}–${offset + data.matches.length} из ${data.count}`
        : uiText('Повторов нет');
      prev.disabled = !offset;
      next.disabled = data.next_offset === null;
      before.disabled = false;
      list.innerHTML = data.matches
        .map((h, i) => {
          const t = byTrack(h.track);
          return `<button data-place="${i}"><i style="background:${color(t)}"></i><span>${esc(t.name)}</span><small>${timeAt(h.from)}</small><b>${fmt(h.score, 1)}%</b></button>`;
        })
        .join('');
      list.scrollTop = 0;
      if (!data.count) list.innerHTML = uiText('<small>В этом режиме совпадений нет.</small>');
      hit = data.matches[0] ?? null;
      details();
    } catch (error) {
      if (live()) fail(error);
    }
  }
  async function play(original) {
    stop();
    if (revision !== rev || !page) return;
    const phrase = original ? page.source : hit;
    if (!phrase) return;
    const serial = token;
    try {
      const r = await rpc('repeatPlay', {
        revision: rev,
        track: phrase.track,
        ids: phrase.ids,
        mix: mix.checked,
      });
      if (!live() || serial !== token) return;
      const el = original ? before : after;
      el.classList.add('on');
      timeout = setTimeout(() => el.classList.remove('on'), 1000 * r.seconds);
    } catch (error) {
      if (live()) fail(error);
    }
  }
  async function jump(all) {
    if (revision !== rev) return fail(uiText('Партитура обновлена. Откройте поиск снова'));
    const dest = hit;
    if (!dest) return;
    stop();
    const k = indexValue();
    let ids = k === null ? dest.ids : [dest.ids[k]];
    if (all) {
      try {
        const r = await rpc('repeatPick', {
          revision: rev,
          motif,
          find,
          target: dest.track,
          index: k,
          original: sourceCheck.checked,
        });
        if (!live() || dest !== hit || rev !== revision) return;
        ids = r.ids;
      } catch (error) {
        return fail(error);
      }
    }
    close();
    revealTrack(dest.track);
    select(ids);
    await seekFromSearch(notes.get(k === null ? dest.ids[0] : dest.ids[k]).start);
    if (rev === revision) focusNotes(true);
    roll.focus();
  }
  list.onclick = (e) => {
    const button = e.target.closest('button');
    if (!button || !page) return;
    hit = page.matches[Number(button.dataset.place)];
    details();
  };
  for (const control of [mode, stretch, target]) control.onchange = () => search();
  index.onchange = sourceCheck.onchange = details;
  mix.onchange = stop;
  before.onclick = () => play(true);
  after.onclick = () => play(false);
  $('#rpStop').onclick = stop;
  go.onclick = () => jump(false);
  batch.onclick = () => jump(true);
  prev.onclick = () => search(Math.max(0, offset - 16));
  next.onclick = () => search(page.next_offset);
  $('#rpCopy').onclick = async () => {
    if (!live() || !page || rev !== revision) return;
    const text = JSON.stringify({ revision: rev, motif, find });
    if (await rpc('copySetup', { text })) toast(uiText('Скопирована команда поиска для motif'));
    else fail(uiText('Не удалось скопировать команду'));
  };
  const observer = new ResizeObserver(draw);
  observer.observe(chart);
  whenPanelCloses(() => {
    active = false;
    stop();
    observer.disconnect();
  });
  search();
}
