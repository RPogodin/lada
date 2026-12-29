// Blind choices never leave this panel. The audio thread sees a normal A/B
// selection and advances the same sample cursor for both versions.
let listenerView = null,
  listenSerial = 0;

function listeningGraph(canvas, info, range, clock) {
  const px = Math.min(2, window.devicePixelRatio || 1);
  const w = canvas.clientWidth,
    h = canvas.clientHeight;
  if (!w || !h) return;
  canvas.width = Math.round(w * px);
  canvas.height = Math.round(h * px);
  const g = canvas.getContext('2d');
  g.setTransform(px, 0, 0, px, 0, 0);
  const { peaks, shifts, seconds } = info;
  const pitchLine = h - 5,
    peakHeight = (h - 52) / 2,
    center = 17 + peakHeight;
  const scale = Math.max(info.stats.limit_cents || 50, ...shifts);
  const [, from, to] = range;
  const bar = p.beats_per_bar * ppq;
  g.font = '11px -apple-system, sans-serif';
  let prev = -80;
  for (let i = Math.ceil(from / bar) * bar; i < to; i += bar) {
    const x = Math.floor((w * clock.between(from, i)) / seconds);
    if (x - prev < 40) continue;
    g.fillStyle = '#353b42';
    g.fillRect(x, 0, 1, h);
    g.fillStyle = '#9ea8b5';
    g.fillText(String(1 + i / bar), x + 6, 13);
    prev = x;
  }
  g.fillStyle = '#47535a';
  g.fillRect(0, center, w, 1);
  const dx = w / peaks.length;
  for (const [i, level] of peaks.entries()) {
    const dy = (level / 255) ** 0.78 * peakHeight;
    g.fillStyle = '#8cbdaf';
    g.fillRect(Math.floor(i * dx), center - dy, Math.max(1, dx - 0.7), 2 * dy);
    const shift = shifts[i];
    if (shift < 0.1) continue;
    g.fillStyle = shift >= scale / 2 ? '#eda968' : '#967854';
    const dh = (shift / scale) * 22;
    g.fillRect(Math.floor(i * dx), pitchLine - dh, Math.max(1, dx - 0.4), dh);
  }
}
async function listeningPanel(suggested, solo = null, balancing = false) {
  if (window.LADA_VST && !balancing) return tuningPanel(suggested);
  if (armed) finishRecord();
  await queue;
  if (!p.tracks.some((t) => t.notes.length)) return toast(uiText('Для сравнения добавьте ноты'));
  if (comparing) {
    comparing = false;
    await transport('stop');
  }
  if (playing) await transport('pause');
  const rev = revision,
    source = p.edo,
    clock = tempoClock(),
    baseRanges = exportRanges();
  const fallback = source === 12 ? 19 : 12;
  const initial =
    Number.isInteger(suggested) && suggested >= 2 && suggested <= 600 && suggested !== source
      ? suggested
      : fallback;
  const list = [...tune.quick, ...tune.popular].filter((n) => n !== source).sort((a, b) => a - b);
  modal(
    balancing ? uiText('Интонация фразы · ') + gridName() : uiText('Сравнить строи на слух'),
    uiText`<div id="abBox" class="${balancing ? 'balancing' : ''}">
    ${
      balancing
        ? balanceControls()
        : uiText`<div class="abSetup">
      <label>Дорожки<select id="abTrack">${opt('', uiText('Весь микс'), !solo)}${p.tracks.map((t) => opt(t.id, t.name, solo === t.id)).join('')}</select></label>
      <label>Строй B<select id="abTarget">${list.map((n) => opt(n, n + ' EDO', n === initial)).join('')}${opt('own', uiText('Свой EDO'), !list.includes(initial))}</select></label>
      <label id="abCustom" hidden>Делений<input id="abNumber" type="number" step="1" min="2" max="600" required value="${initial}"></label>
      <label>Фрагмент<select id="abRange"></select></label>
    </div>`
    }
    <div class="row"><small id="abRegion"></small><span class="spacer"></span><small id="abChange"></small></div>
    <div id="abMonitor"><canvas id="abCanvas" aria-label="Громкость и величина сдвига высот"></canvas>
      <div id="abCursor" hidden></div><div id="abStatus" role="status">Подготовка сравнения…</div>
      <input type="range" min="0" max="1" step="1" id="abSeek" aria-label="Позиция в обеих версиях" disabled>
    </div>
    <div class="row abTransport">
      <button class="action" id="abStart" title="В начало" aria-label="В начало" disabled>${icon('left')}</button>
      <button class="action" id="abPlay" title="Играть или приостановить · Пробел" aria-label="Играть или приостановить" disabled>${icon('play', 15, true)}</button>
      <span class="number" id="abPosition">00,0</span><span class="spacer"></span>
      ${check('abLoop', uiText('Повтор'), true)}${check('abMatch', uiText('Выровнять громкость'), true)}
    </div>
    <div id="abChoices">
      <button id="abA" data-side="a" aria-pressed="true" disabled><b>A</b><span>${gridName()}<small id="abBefore">Оригинал</small></span></button>
      <button id="abB" data-side="b" aria-pressed="false" disabled><b>B</b><span><span id="abOther">${balancing ? uiText('С поправкой') : initial + ' EDO'}</span><small id="abAfter"></small></span></button>
      <button id="abX" data-side="x" aria-pressed="false" disabled><b>X</b><span>Слепая проба<small id="abHidden">Случайно A или B</small></span></button>
    </div>
    <div id="abTrial" class="row">
      <span id="abQuestion" aria-live="polite">Слушайте A и B. Нажмите X и определите, что звучит.</span>
      <span class="spacer"></span><button class="action" id="abGuessA" hidden>Это A</button><button class="action" id="abGuessB" hidden>Это B</button><button class="action" id="abAgain" hidden>Ещё раз</button><span class="number" id="abScore"></span>
    </div>
    <div class="row abFooter"><small id="abNote">${balancing ? '' : uiText('Вариант B сохраняет изгибы, ритм и тембры. Партитура не меняется.')}</small>
      <span class="spacer"></span><button class="${balancing ? 'primary' : 'action'}" id="abOpen">${balancing ? uiText('Применить B') : uiText('Открыть настройку B')}</button></div>
    ${balancing ? '<details hidden id="abDetails"></details>' : ''}
    </div>`,
    826,
  );
  const host = $('#abBox'),
    range = $('#abRange'),
    target = $('#abTarget'),
    number = $('#abNumber'),
    track = $('#abTrack');
  const status = $('#abStatus'),
    seek = $('#abSeek'),
    play = $('#abPlay'),
    match = $('#abMatch'),
    loop = $('#abLoop'),
    cursor = $('#abCursor');
  const choices = $$('#abChoices button'),
    plot = $('#abCanvas'),
    first = $('#abStart'),
    question = $('#abQuestion');
  const alive = () => dialog.open && host.isConnected;
  let token = 0,
    ranges,
    span,
    active = false,
    info = null,
    timer,
    ready = false,
    choice = 'a',
    secret = null,
    attempts = 0,
    hits = 0,
    answered = false,
    dragging = false,
    started = false,
    stale = false;
  const session = { current: null, poll };
  listenerView = session;
  const targetEdo = () => +(target.value === 'own' ? number.value : target.value);
  const canCompare = ([, from, to]) => clock.between(from, to) >= 0.05 && clock.between(from, to) <= 75;
  function refreshSide() {
    for (const button of choices) button.setAttribute('aria-pressed', String(button.dataset.side === choice));
    $('#abHidden').textContent =
      secret === null ? uiText('Случайно A или B') : answered ? uiText('Звучал ') + secret.toUpperCase() : uiText('Та же запись X');
    $('#abGuessA').hidden = $('#abGuessB').hidden = secret === null || answered;
    $('#abAgain').hidden = !answered;
    match.disabled = secret !== null && !answered;
    $('#abScore').textContent = attempts ? uiText('Верно ') + hits + ' / ' + attempts : '';
  }
  function position(frame) {
    if (!info) return;
    const value = clamp(frame, 0, info.frames - 1);
    cursor.style.left = (100 * value) / info.frames + '%';
    if (!dragging) seek.value = value;
    $('#abPosition').textContent = fmt(frame / info.rate, 1) + ' / ' + fmt(info.seconds, 1) + uiText(' с');
    seek.setAttribute('aria-valuetext', fmt(frame / info.rate, 1) + uiText(' с'));
  }
  function playingNow(value) {
    if (value === active) return;
    active = value;
    play.innerHTML = icon(active ? 'pause' : 'play', 15, true);
    play.classList.toggle('on', active);
  }
  function reset() {
    info = null;
    ready = false;
    secret = null;
    choice = 'a';
    hits = attempts = 0;
    answered = false;
    dragging = false;
    started = false;
    first.disabled = play.disabled = seek.disabled = true;
    for (const b of choices) b.disabled = true;
    question.textContent = uiText('Слушайте A и B. Нажмите X и определите, что звучит.');
    $('#abPosition').textContent = '—';
    $('#abBefore').textContent = uiText('Оригинал');
    $('#abAfter').textContent = balancing ? uiText('Та же сетка') : uiText('Ближайшие ступени');
    if (balancing) {
      $('#abOpen').disabled = true;
      $('#abNote').textContent =
        uiText('Одна поправка на ноту. Опора и ноты, пересекающие границы фразы, сохраняют высоту.');
      $('#abDetails').open = false;
      $('#abDetails').hidden = true;
    }
    $('#abChange').textContent = '';
    cursor.hidden = true;
    refreshSide();
    playingNow(false);
  }
  function disconnect() {
    clearTimeout(timer);
    ++token;
    const id = session.current;
    session.current = null;
    if (id !== null) rpc('listenClose', { id }).catch(fail);
  }
  function show(message) {
    status.hidden = false;
    status.textContent = message;
  }
  function stopWith(message) {
    disconnect();
    if (!alive()) return;
    reset();
    show(message);
  }
  function command(control) {
    if (!ready || session.current === null) return;
    const id = session.current;
    rpc('listenControl', { revision: rev, id, control }).catch((e) => {
      if (id === session.current) stopWith(e.message || String(e));
    });
  }
  function choose(side) {
    if (!ready || window.LADA_AUDIO) {
      if (window.LADA_AUDIO) fail(uiText('Проверьте устройство вывода звука'));
      return;
    }
    if (side === 'x') {
      if ($('#abX').disabled) return;
      if (secret === null || answered) {
        secret = Math.random() < 0.5 ? 'a' : 'b';
        answered = false;
        question.textContent = uiText('Какая запись скрыта за X? Можно переключаться сколько угодно.');
      }
    }
    choice = side;
    refreshSide();
    playingNow(true);
    command({
      b: (side === 'x' ? secret : side) === 'b',
      playing: true,
      matched: match.checked,
      repeat: loop.checked,
    });
  }
  function answer(guess) {
    if (secret === null || answered || !ready) return;
    answered = true;
    ++attempts;
    if (guess === secret) ++hits;
    question.textContent =
      (guess === secret ? uiText('Верно. ') : uiText('В этот раз иначе. ')) + uiText('X повторял ') + secret.toUpperCase() + '.';
    refreshSide();
  }
  function controls() {
    const labels = ['#abBefore', '#abAfter'];
    if (!info) return;
    labels.forEach((id, i) => {
      const level = info.levels[i] + (match.checked ? info.trim[i] : 0);
      $(id).textContent =
        (i ? (balancing ? uiText('Фраза') : uiText('По сетке')) : uiText('Оригинал')) + ' · ' + fmt(level, 1) + ' ' + info.unit;
    });
  }
  function poll(id, result, nextRevision, songPlaying) {
    if (!alive()) return;
    if (stale) return;
    if ((nextRevision && nextRevision !== rev) || revision !== rev) {
      stale = true;
      target.disabled = number.disabled = track.disabled = range.disabled = $('#abOpen').disabled = true;
      if (balancing) $('#abBass').disabled = $('#abStrength').disabled = true;
      return stopWith(uiText('Проект изменился. Откройте сравнение заново'));
    }
    if (!id || session.current !== id) return;
    if (!result || result.id !== id) {
      if (started && songPlaying)
        return stopWith(uiText('Началось воспроизведение партитуры. Выберите фрагмент заново'));
      if (ready || started) return stopWith(uiText('Сравнение остановлено. Выберите фрагмент заново'));
      return;
    }
    if (result.error) return stopWith(result.error);
    if (result.data) {
      info = result.data;
      ready = true;
      status.hidden = true;
      cursor.hidden = false;
      first.disabled = play.disabled = seek.disabled = false;
      for (const b of choices) b.disabled = false;
      seek.max = info.frames - 1;
      const stats = info.stats;
      $('#abChange').textContent =
        uiText('Сдвиг от 1 ¢ у ') +
        stats.moved +
        uiText(' из ') +
        stats.notes +
        uiText(' нот · максимум ') +
        fmt(stats.max_cents, 1) +
        ' ¢';
      if (balancing) phraseReport(stats);
      if (stats.max_cents < 0.001) {
        $('#abX').disabled = true;
        question.textContent = balancing
          ? uiText('Варианты совпадают. Можно выбрать другую фразу.')
          : uiText('Все базовые высоты совпадают. Выберите другой строй или фрагмент.');
      }
      listeningGraph(plot, info, span, clock);
      controls();
      command({ matched: match.checked, repeat: loop.checked });
      if (document.activeElement === dialog) play.focus();
    }
    if (!ready) {
      show(uiText('Готовим две версии · ') + result.percent + '%');
      return;
    }
    if (!dragging) position(result.at);
    playingNow(result.playing);
  }
  async function prepare() {
    disconnect();
    reset();
    const epoch = token;
    span = ranges.get(range.value);
    const [, from, to] = span;
    $('#abRegion').textContent =
      timeAt(from) + ' → ' + timeAt(to) + ' · ' + fmt(clock.between(from, to), 2) + uiText(' с');
    if (!canCompare(span)) return show(uiText('Выберите участок от 50 мс до 75 секунд'));
    if (revision !== rev) return show(uiText('Проект изменился. Откройте сравнение заново'));
    show(uiText('Готовим две версии…'));
    const id = ++listenSerial;
    session.current = id;
    try {
      const request = balancing
        ? { id, target: source, from, to, track: null, balance: phraseOptions() }
        : { id, target: targetEdo(), from, to, track: +track.value || null };
      await rpc('listenStart', {
        revision: rev,
        request,
      });
      if (token === epoch) started = true;
    } catch (e) {
      if (token === epoch) stopWith(e.message || String(e));
    }
  }
  async function setup() {
    if (balancing) {
      ranges = phraseRanges(baseRanges, clock);
      return prepare();
    }
    disconnect();
    reset();
    const epoch = token;
    const n = targetEdo();
    $('#abCustom').hidden = target.value !== 'own';
    $('#abOpen').disabled = true;
    range.disabled = true;
    if (!Number.isInteger(n) || n < 2 || n > 600 || n === source)
      return show(uiText('Выберите другой строй от 2 до 600 EDO'));
    $('#abOther').textContent = n + ' EDO';
    show(uiText('Ищем фрагменты с наибольшей разницей…'));
    try {
      const data = await rpc('contrast', { revision: rev, target: n, track: +track.value || null });
      if (!alive() || token !== epoch) return;
      $('#abOpen').disabled = false;
      if (!data.notes) return show(uiText('В выбранных дорожках нет слышимых нот'));
      const before = range.value;
      const options = data.passages.map((s, i) => [
        'passage' + i,
        [
          uiText('Т. ') +
            s.bar +
            (s.last_bar !== s.bar ? '–' + s.last_bar : '') +
            uiText(' · сдвиг ') +
            fmt(s.weighted_rms_cents, 1) +
            ' ¢',
          s.from,
          s.to,
        ],
      ]);
      ranges = new Map([...options, ...baseRanges]);
      if (![...ranges.values()].some(canCompare)) {
        const end = Math.min(tickTotal(), Math.max(1, Math.floor(clock.after(0, 10))));
        ranges.set('short', [uiText('Первые 10 секунд'), 0, end]);
      }
      const preferred =
        before && ranges.has(before) && canCompare(ranges.get(before))
          ? before
          : ranges.has('selection') && canCompare(ranges.get('selection'))
            ? 'selection'
            : [...ranges.keys()].find((id) => canCompare(ranges.get(id)));
      range.innerHTML = [...ranges]
        .map(([key, s]) =>
          opt(key, s[0] + ' · ' + fmt(clock.between(s[1], s[2]), 1) + uiText(' с'), key === preferred),
        )
        .join('');
      range.disabled = false;
      await prepare();
    } catch (e) {
      if (token === epoch) stopWith(e.message || String(e));
    }
  }
  target.onchange = track.onchange = balancing ? prepare : setup;
  number.oninput = () => {
    disconnect();
    reset();
    $('#abOpen').disabled = true;
    if (balancing) {
      $('#abPercent').textContent = $('#abStrength').value + '%';
      show(uiText('Настраиваем фразу…'));
      timer = setTimeout(prepare, 250);
      return;
    }
    range.disabled = true;
    show(uiText('Выбор строя…'));
    timer = setTimeout(setup, 280);
  };
  if (balancing) {
    $('#abStrength').oninput = number.oninput;
    $('#abBass').onchange = prepare;
  }
  range.onchange = prepare;
  for (const b of choices) b.onclick = () => choose(b.dataset.side);
  $('#abGuessA').onclick = () => answer('a');
  $('#abGuessB').onclick = () => answer('b');
  $('#abAgain').onclick = () => choose('x');
  seek.oninput = () => {
    dragging = true;
    position(+seek.value);
  };
  seek.onchange = () => {
    dragging = false;
    command({ seek: +seek.value });
  };
  seek.onpointercancel = () => {
    dragging = false;
  };
  first.onclick = () => {
    command({ seek: 0 });
    position(0);
  };
  play.onclick = () => {
    if (!active) return choose(choice);
    playingNow(false);
    command({ playing: false });
  };
  match.onchange = () => {
    controls();
    command({ matched: match.checked });
  };
  loop.onchange = () => command({ repeat: loop.checked });
  $('#abOpen').onclick = () => {
    if (balancing) {
      if (!ready || !info?.stats.changed || rev !== revision || !session.current) return;
      const id = session.current;
      $('#abOpen').disabled = true;
      return enqueue(async () => {
        if (!alive() || session.current !== id) return;
        const fresh = await rpc('listenApply', { revision: rev, id });
        if (alive()) close();
        applyState(fresh);
      });
    }
    const n = targetEdo();
    disconnect();
    close();
    tuningPanel(n);
  };
  const key = (e) => {
    if (!alive() || e.metaKey || e.ctrlKey || e.altKey || e.target.matches?.('input[type=number],select'))
      return;
    if (['KeyA', 'KeyB', 'KeyX', 'Space'].includes(e.code)) {
      e.preventDefault();
      e.stopPropagation();
      if (e.repeat || !ready) return;
      if (e.code === 'Space') play.click();
      else choose(e.code.slice(3).toLowerCase());
    }
  };
  const redraw = () => {
    if (alive() && info) listeningGraph(plot, info, span, clock);
  };
  dialog.addEventListener('keydown', key);
  window.addEventListener('resize', redraw);
  whenPanelCloses(() => {
    if (listenerView === session) listenerView = null;
    disconnect();
    dialog.removeEventListener('keydown', key);
    window.removeEventListener('resize', redraw);
  });
  await setup();
}
