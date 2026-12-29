// Checkpoints and portable projects share the same audition and extraction
// path. Nothing is written to the score while selecting a passage.
async function versionsPanel(highlight = '') {
  const names = await rpc('versions');
  const suffix = ' v' + revision;
  const base = Array.from(
    p.title
      .replace(/[/:\\]/g, '–')
      .replace(/^\.+/, '')
      .trim() || uiText('Версия'),
  )
    .slice(0, 96 - suffix.length)
    .join('');
  modal(
    uiText('Именованные версии'),
    uiText`<div class="stack" id="versionHome">
    <p>Сохраните мелодию вместе с записями WAV. Из любой версии можно взять одну партию или открыть проект целиком.</p>
    <div class="row"><input aria-label="Имя версии" id="name" maxlength="96" style="flex:1" value="${esc(base + suffix)}"><button id="checkpoint" class="primary big">Сохранить</button></div>
    <div class="row"><input type="search" id="versionFilter" placeholder="Найти версию" aria-label="Найти версию" autocomplete="off"><button type="button" class="action" id="partFromDisk">${icon('open', 16)}Из файла .lada</button></div>
    <div class="list" id="versionList"></div>
  </div>`,
    612,
  );
  const home = $('#versionHome'),
    list = $('#versionList'),
    filter = $('#versionFilter');
  function show() {
    const term = filter.value.trim().toLowerCase();
    list.innerHTML =
      names
        .map((n, i) =>
          n.toLowerCase().includes(term)
            ? uiText`<button data-take="${i}" class="${n === highlight ? 'on' : ''}">${icon('clock', 16)}<b>${esc(n)}</b><span>Послушать →</span></button>`
            : '',
        )
        .join('') ||
      `<small>${names.length ? uiText('Версий с таким именем нет') : uiText('Сохранённых версий пока нет')}</small>`;
  }
  show();
  list.querySelector('.on')?.scrollIntoView({ block: 'nearest' });
  filter.oninput = show;
  $('#checkpoint').onclick = async (e) => {
    const button = e.currentTarget;
    const name = $('#name').value.trim();
    button.disabled = true;
    try {
      await rpc('checkpoint', { revision, name });
      if (home.isConnected && dialog.open) await versionsPanel(name);
    } catch (err) {
      if (home.isConnected) fail(err);
    } finally {
      button.disabled = false;
    }
  };
  list.onclick = (e) => {
    const row = e.target.closest('[data-take]');
    if (row) openPart(names[+row.dataset.take]);
  };
  $('#partFromDisk').onclick = () => openPart();
}
let partRequest = 0;
async function openPart(name) {
  const n = ++partRequest;
  const origin = dialog.open ? $('#dialogBody').firstElementChild : null;
  if (armed) finishRecord();
  await queue;
  try {
    if (playing) await transport('pause');
    const src = name ? await rpc('versionSource', { name }) : await rpc('partFile', { format: 'lada' });
    if (!src) return;
    if (n !== partRequest || (origin && (!origin.isConnected || !dialog.open)) || (!origin && dialog.open)) {
      await rpc('partClose', { id: src.id });
      return;
    }
    sourcePanel(src, name);
  } catch (e) {
    if (n === partRequest) fail(e);
  }
}
function sourcePanel(src, name) {
  const rev = revision,
    id = src.id,
    cursor = Math.floor(estimated());
  const sourceBar = src.beats * ppq,
    destinationBar = p.beats_per_bar * ppq;
  let active = src.tracks.find((t) => t.notes.length) || src.tracks[0];
  const trackName = (t) => (t.wav ? 'WAV × ' + t.wav : t.pure ? uiText('Синус') : bank[t.instrument - 1].name);
  const play = (mode, text) =>
    `<button type="button" class="action" data-part-listen="${mode}">${icon('play', 13, true)}${text}</button>`;
  modal(
    name ? uiText('Версия · ') + name : uiText('Партия из файла'),
    uiText`<div id="partSheet">
    <div class="row partSummary">
      <strong title="${esc(src.title)}">${esc(src.title)}</strong><small>${src.edo} EDO · A4 = ${fmt(src.reference_hz, 2)} Гц · ${fmt(src.bpm, 1)} BPM${src.tempo_changes ? '…' : ''} · ${src.beats}/4 · ${src.bars} такт.</small>
    </div>
    <div class="partBody">
      <div id="partTracks" class="list" aria-label="Дорожки источника">${src.tracks
        .map(
          (
            t,
          ) => `<button type="button" data-part-track="${t.id}" aria-pressed="false" style="--ink:${color(t)}">
        <i></i><div><b>${esc(t.name)}</b><small>${esc(trackName(t))} · ${t.notes.length}</small></div></button>`,
        )
        .join('')}</div>
      <div class="stack tight">
        <canvas id="partPlot" title="Протяните по тактам для выбора фрагмента. Двойной щелчок — вся партия." aria-label="Выбранная партия по тактам"></canvas>
        <div class="partBounds">
          ${num('partFirst', uiText('С такта'), 1, 1, src.bars)}
          ${num('partLast', uiText('По такт'), src.bars, 1, src.bars)}
          <button type="button" class="action" id="partAll">Вся партия</button>
          <span class="spacer"></span><small id="partLength"></small>
        </div>
        <div class="row">${play('original', uiText('Все дорожки'))}${play('source', uiText('Только партия'))}<button id="partStop" type="button" aria-label="Остановить прослушивание" title="Остановить">${icon('stop', 15, true)}</button></div>
        <hr>
        <div class="row"><b class="destination">В текущую мелодию · ${gridName()}</b><small>${p.beats_per_bar}/4</small></div>
        <div class="partTargets">
          <label>Высота<select id="partTune">${opt('keep', uiText('Сохранить точно'))}${opt('snap', uiText('По сетке ') + gridName())}</select></label>
          ${num('partAt', uiText('В такт'), 1, 1, 512)}
          <button type="button" class="action" id="partCursor" title="Вставить с позиции курсора · ${esc(timeAt(cursor))}">От курсора</button>
        </div>
        <p id="partReport" aria-live="polite"></p>
        <div class="row">${play('solo', uiText('После переноса'))}${play('mix', uiText('Вместе с проектом'))}</div>
      </div>
    </div>
    <div class="row partFooter">
      <button id="partBack" class="action" type="button">Версии</button>
      <button id="partWhole" class="action" type="button" title="Заменить текущий проект. Действие можно отменить.">Открыть целиком</button>
      <span class="spacer"></span><button id="partCancel" type="button" class="action">Отмена</button>
      <button id="partAdd" type="button" class="primary big" disabled>Добавить дорожку</button>
    </div>
  </div>`,
    904,
  );
  const host = $('#partSheet'),
    plot = $('#partPlot'),
    first = $('#partFirst'),
    last = $('#partLast'),
    dest = $('#partAt'),
    cursorButton = $('#partCursor'),
    tuning = $('#partTune'),
    report = $('#partReport');
  let byCursor = false,
    pass = 0,
    mode = '',
    timer,
    serial = 0,
    waiting = false,
    busy = false,
    pointer = null;
  const live = () => host.isConnected && dialog.open;
  const currentPart = () => ({
    track: active.id,
    from: (+first.value - 1) * sourceBar,
    to: +last.value * sourceBar,
    at: byCursor ? cursor : (+dest.value - 1) * destinationBar,
    snap: tuning.value === 'snap',
  });
  const arg = () => ({ id, revision: rev, part: currentPart() });
  const listeners = [...host.querySelectorAll('[data-part-listen]')];
  function lights(next) {
    mode = next;
    for (const button of listeners) button.classList.toggle('on', button.dataset.partListen === mode);
  }
  function stop() {
    ++serial;
    clearTimeout(timer);
    if (mode || waiting) rpc('off', { token: 9816 }).catch(fail);
    waiting = false;
    lights('');
  }
  function draw() {
    const width = plot.clientWidth,
      height = plot.clientHeight;
    if (!width || !height) return;
    const scale = window.devicePixelRatio || 1;
    plot.width = Math.round(width * scale);
    plot.height = Math.round(height * scale);
    const ctx = plot.getContext('2d');
    ctx.scale(scale, scale);
    const { from, to } = currentPart(),
      unit = width / (src.bars * sourceBar);
    const ink = color(active);
    ctx.fillStyle = ink + '13';
    ctx.fillRect(from * unit, 0, (to - from) * unit, height);
    let stride = 1;
    while ((src.bars * 38) / stride > width) stride *= 2;
    ctx.font = '10px Menlo,monospace';
    ctx.textBaseline = 'top';
    for (let i = 0; i < src.bars; i += stride) {
      const x = Math.floor(i * sourceBar * unit);
      ctx.fillStyle = '#35383f';
      ctx.fillRect(x, 0, 1, height);
      ctx.fillStyle = '#adb5c2';
      ctx.fillText(String(i + 1), x + 5, 6);
    }
    let lo = Infinity,
      hi = -Infinity;
    for (const note of active.notes) {
      lo = Math.min(lo, note[2]);
      hi = Math.max(hi, note[2]);
    }
    const dy = (height - 35) / Math.max(1, hi - lo);
    for (const [t, length, step] of active.notes) {
      ctx.fillStyle = ink + '52';
      const y = hi === lo ? height * 0.59 : 23 + dy * (hi - step);
      const h = clamp(dy * 0.8, 1.3, 4);
      ctx.fillRect(t * unit, y, Math.max(1, length * unit - 1), h);
      const a = Math.max(t, from),
        b = Math.min(t + length, to);
      if (a < b) {
        ctx.fillStyle = ink;
        ctx.fillRect(a * unit, y, Math.max(1, (b - a) * unit - 1), h);
      }
    }
    ctx.fillStyle = ink;
    ctx.fillRect(from * unit, 0, 2, height);
    ctx.fillRect(to * unit - 2, 0, 2, height);
    if (!active.notes.length) {
      ctx.fillStyle = '#a5adb8';
      ctx.textAlign = 'center';
      ctx.font = '13px -apple-system,sans-serif';
      ctx.fillText(uiText('На этой дорожке нет нот'), width / 2, height / 2);
    }
  }
  function updated(canRead, canAdd) {
    for (const b of listeners) {
      const mode = b.dataset.partListen;
      b.disabled =
        busy ||
        !canRead ||
        (['solo', 'mix'].includes(mode) && !canAdd) ||
        (mode === 'source' && !active.notes.length);
    }
    $('#partAdd').disabled = busy || !canAdd;
  }
  async function plan() {
    stop();
    draw();
    const ticket = ++pass;
    const valid = first.checkValidity() && last.checkValidity() && +first.value <= +last.value;
    const available = active.notes.filter(
      ([t, d]) => t < +last.value * sourceBar && t + d > (+first.value - 1) * sourceBar,
    ).length;
    $('#partLength').textContent = valid ? uiText('Нот · ') + available : '';
    cursorButton.classList.toggle('on', byCursor);
    cursorButton.setAttribute('aria-pressed', String(byCursor));
    dest.title = byCursor ? uiText('Точная позиция · ') + timeAt(cursor) : '';
    updated(valid, false);
    report.classList.remove('warn');
    if (pointer !== null) return;
    if (!valid || !dest.checkValidity()) {
      report.textContent = valid ? uiText('Выберите такт от 1 до 512') : uiText('Проверьте границы фрагмента');
      return;
    }
    try {
      const data = await rpc('partPlan', arg());
      if (ticket !== pass || !live()) return;
      const drift = data.snap
        ? uiText('Макс. сдвиг ') + fmt(data.max_error_cents, 2) + ' ¢'
        : uiText('Высота сохранена · поправка до ') + fmt(data.max_fine_cents, 2) + ' ¢';
      const clipping = data.clipped ? uiText(' · у границ обрезано нот ') + data.clipped : '';
      const duration = fmt(data.source_seconds, 2) + ' → ' + fmt(data.seconds, 2) + uiText(' с');
      report.textContent =
        drift + uiText('\nНачало ') + timeAt(data.at) + ' · ' + duration + clipping + (data.solo ? uiText(' · Соло') : '');
      updated(true, true);
    } catch (err) {
      if (ticket !== pass || !live()) return;
      report.textContent = err.message;
      report.classList.add('warn');
    }
  }
  const choose = (t) => {
    active = t;
    for (const b of host.querySelectorAll('[data-part-track]')) {
      const yes = +b.dataset.partTrack === active.id;
      b.setAttribute('aria-pressed', String(yes));
      b.classList.toggle('on', yes);
    }
    plan();
  };
  $('#partTracks').onclick = (e) => {
    const row = e.target.closest('[data-part-track]');
    if (row && !busy) choose(src.tracks.find((t) => t.id === +row.dataset.partTrack));
  };
  for (const input of [first, last, tuning, dest])
    input.oninput = () => {
      if (input === dest) byCursor = false;
      plan();
    };
  cursorButton.onclick = () => {
    byCursor = !byCursor;
    dest.value = Math.floor(cursor / destinationBar) + 1;
    plan();
  };
  const full = () => {
    first.value = 1;
    last.value = src.bars;
    plan();
  };
  $('#partAll').onclick = plot.ondblclick = full;
  const barAt = (e) => {
    const box = plot.getBoundingClientRect();
    return clamp(1 + Math.floor(((e.clientX - box.left) * src.bars) / box.width), 1, src.bars);
  };
  plot.onpointerdown = (e) => {
    if (e.button !== 0 || busy) return;
    pointer = { bar: barAt(e), id: e.pointerId };
    plot.setPointerCapture(e.pointerId);
    plot.onpointermove(e);
  };
  plot.onpointermove = (e) => {
    if (e.pointerId !== pointer?.id) return;
    first.value = Math.min(pointer.bar, barAt(e));
    last.value = Math.max(pointer.bar, barAt(e));
    plan();
  };
  plot.onpointerup =
    plot.onpointercancel =
    plot.onlostpointercapture =
      (e) => {
        if (pointer?.id !== e.pointerId) return;
        pointer = null;
        plan();
      };
  listeners.forEach(
    (button) =>
      (button.onclick = async () => {
        const kind = button.dataset.partListen;
        if (mode === kind) {
          stop();
          return;
        }
        stop();
        const run = ++serial;
        waiting = true;
        try {
          const info = await rpc('partPlay', { ...arg(), mode: kind });
          if (run !== serial || !live()) return;
          waiting = false;
          lights(kind);
          timer = setTimeout(() => lights(''), info.seconds * 1000);
        } catch (err) {
          if (run === serial && live()) {
            waiting = false;
            fail(err);
          }
        }
      }),
  );
  const apply = async (whole) => {
    if (busy) return;
    if (rev !== revision) {
      fail(uiText('Партитура обновлена. Откройте источник заново.'));
      return;
    }
    busy = true;
    stop();
    const args = { ...arg(), whole };
    host.inert = true;
    try {
      await enqueue(async () => {
        const { state, part } = await rpc('partApply', args);
        selected.clear();
        localStep = null;
        trackID = part?.track ?? state.p.tracks[0].id;
        scrollXTick = 0;
        span = 16 * ppq;
        playState(false, part?.at || 0);
        applyState(state);
        if (part) select(current().notes.map((n) => n.id));
        focusNotes(!!part);
        if (live()) close();
        toast(
          part
            ? uiText('Добавлена дорожка «') + current().name + '» · ' + part.notes + uiText(' нот')
            : uiText('Открыта мелодия «') + p.title + '»',
        );
      });
    } catch {
      // The serialized edit queue reports the error and refreshes the state.
      if (live()) {
        busy = false;
        host.inert = false;
      }
    }
  };
  $('#partStop').onclick = stop;
  $('#partAdd').onclick = () => apply(false);
  $('#partWhole').onclick = () => apply(true);
  $('#partBack').onclick = () => {
    close();
    versionsPanel(name);
  };
  $('#partCancel').onclick = close;
  choose(active);
  const observer = new ResizeObserver(draw);
  observer.observe(plot);
  whenPanelCloses(() => {
    ++serial;
    observer.disconnect();
    clearTimeout(timer);
    rpc('partClose', { id }).catch(fail);
  });
}
