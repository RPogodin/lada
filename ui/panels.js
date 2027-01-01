// Dialog content is constructed from local controls. Escape all project text.
function modal(title, content, width = 480) {
  if (armed) finishRecord();
  else releaseKeys(false);
  $('#modalName').textContent = title;
  dialog.style.width = width + 'px';
  $('#dialogBody').innerHTML = content;
  if (!$('#dialogError'))
    dialog.insertAdjacentHTML('beforeend', '<div id="dialogError" role="alert" hidden></div>');
  $('#dialogError').hidden = true;
  if (!dialog.open) dialog.showModal();
  $('#dialogBody').scrollTop = 0;
}
const close = () => dialog.close();
// A close event from a menu may arrive after the next panel has already
// opened. Only detach that panel's listeners when its own content is gone.
function whenPanelCloses(stop) {
  const owner = $('#dialogBody').firstElementChild;
  dialog.addEventListener('close', function end() {
    if (dialog.open && owner?.isConnected) return;
    dialog.removeEventListener('close', end);
    stop();
  });
}
const num = (id, label, v, min, max, step = 1) =>
  `<label>${label}<input required type="number" step="${step}" min="${min}" max="${max}" id="${id}" value="${v}"></label>`;
const field = (id, label, v, max = 96) =>
  `<label>${label}<input required id="${id}" maxlength="${max}" value="${esc(v)}"></label>`;
const check = (id, label, flag) =>
  `<label class="check"><input type="checkbox" id="${id}" ${flag ? 'checked' : ''}>${label}</label>`;
const applyButtons = (label = uiText('Применить')) =>
  uiText`<div class="actions"><button type="button" class="action" id="cancel">Отмена</button><button class="primary" type="submit">${label}</button></div>`;
function form(title, content, submit, width = 480, ok = uiText('Применить')) {
  const started = revision;
  modal(title, `<form class="stack" id="form">${content}${applyButtons(ok)}</form>`, width);
  $('#cancel').onclick = close;
  $('#form').onsubmit = async (e) => {
    e.preventDefault();
    if (started !== revision) {
      fail(uiText('Партитура обновлена. Откройте настройки заново'));
      return;
    }
    const b = e.currentTarget.querySelector('[type=submit]');
    b.disabled = true;
    try {
      const r = await submit();
      if (r !== false && b.isConnected && dialog.open) close();
    } catch (e) {
      fail(e);
    } finally {
      b.disabled = false;
    }
  };
}
function menu(title, items, width = 400) {
  const middle = Math.ceil(items.length / 2);
  const columns = items.length > 14;
  const lines = items.map((item, i) =>
    item
      ? `<button data-index="${i}" ${item[4] ? 'disabled' : ''}>${icon(item[0])}${esc(item[1])}<span>${esc(item[2])}</span></button>`
      : '<hr>',
  );
  modal(
    title,
    columns
      ? `<div class="menuPair"><div class="list">${lines.slice(0, middle).join('')}</div><div class="list">${lines.slice(middle).join('')}</div></div>`
      : `<div class="list">${lines.join('')}</div>`,
    columns ? 792 : width,
  );
  $$('[data-index]').forEach(
    (b) =>
      (b.onclick = () => {
        const action = items[b.dataset.index][3];
        close();
        action();
      }),
  );
}
function projectPanel() {
  menu(p.title, projectItems());
}
function projectItems(showExamples = true) {
  return [
    ['settings', uiText('Параметры проекта'), '', projectSettings],
    ['arrange', uiText('Разделы и дорожки'), '⇧F', arrangePanel],
    ['clock', uiText('Карта темпа'), '⌥T', tempoPanel],
    ['wave', uiText('Сравнить строи на слух'), '⌥B', listeningPanel],
    ['plus', uiText('Новая мелодия'), '⌘N', newProject],
    ['open', uiText('Открыть проект'), '⌘O', openProject],
    ['layers', uiText('Взять партию из файла'), '.lada', () => openPart()],
    ['note', uiText('Импортировать MIDI'), '.mid', importMidi],
    ['steps', uiText('Открыть шкалу Scala'), '.scl', scalaPanel],
    ['wave', uiText('Ноты из WAV'), '.wav', () => transcribePanel()],
    ['plug', uiText('MIDI-клавиатура'), 'CoreMIDI', midiPanel],
    ['wave', uiText('Выход MPE в DAW'), 'CoreMIDI', dawPanel],
    ['pulse', uiText('Запись и метроном'), '⌥M', monitorPanel],
    ['save', uiText('Сохранить копию'), '⌘S', () => saveFile('lada')],
    ['clock', uiText('Именованные версии'), '', versionsPanel],
    ['export', uiText('Экспортировать'), '⇧⌘E', exportPanel],
    ...(showExamples
      ? [
          null,
          ['note', uiText('Открыть пример'), '19 EDO', () => replaceProject('demo')],
          ['wave', uiText('Радиотень') + ' · Rift', '24 EDO', () => replaceProject('demo', {rift:true})],
          ['wave', lab('Warm Current · Wave','Тёплое течение · Wave'), '19 EDO', () => replaceProject('demo', {wave:true})],
          ['wave', uiText('Акустический квартет'), '19 EDO', () => replaceProject('demo', { acoustic: true })],
          ['layers', uiText('Пока горит окно'), '12 → 31 EDO', () => replaceProject('demo', { window: true })],
        ]
      : []),
    ['steps', uiText('Этюды для 20 строев'), 'A / B', etudePanel],
    ['search', uiText('Найти команду или перейти'), '⌘K', commandPanel],
    ['help', uiText('Справка и клавиши'), '?', helpPanel],
  ].filter(
    (x) =>
      !window.LADA_VST ||
      !x ||
      ![midiPanel, dawPanel, monitorPanel, tempoPanel, listeningPanel].includes(x[3]),
  );
}
async function replaceProject(method, args = {}) {
  if (playing) await transport('stop');
  return enqueue(async () => {
    const state = await rpc(method, { revision, ...args });
    if (!state) return;
    fiveGuide = null;
    selected.clear();
    trackID = state.p.tracks[0].id;
    scrollXTick = 0;
    span = 16 * ppq;
    localStep = null;
    playState(false, 0);
    applyState(state);
    focusNotes(false);
  });
}
function newProject() {
  return replaceProject('new',{wave:!window.LADA_VST});
}
function openProject() {
  return replaceProject('open', { format: 'lada' });
}
function importMidi() {
  form(
    uiText('Импорт MIDI'),
    uiText`<p>Открыть мелодические партии в ${gridName()}. Распознаются настройки зон MPE. Вне зон канал 10 пропускается.</p>
    <label>Высота нот<select id="midiMode"><option value="keep">Сохранить с поправкой в центах</option><option value="snap">Округлить до ступеней</option></select></label>
    ${check('importMpe', uiText('Для MIDI без настройки зоны задать MPE · 1–16'), false)}
    <small>Переносятся карта темпа, размер с четвертями, изгибы до октавы, давление, яркость CC74, динамика CC11 и панорама CC10. Педаль CC64 удлиняет ноты. Изменения размера и громкости CC7 пропускаются. Текущая сессия заменится, действие можно отменить.</small>`,
    async () => {
      const keep = $('#midiMode').value === 'keep';
      const mpe = $('#importMpe').checked;
      close();
      const r = await rpc('midiImport', { revision, keep, mpe, format: 'mid' });
      if (!r) return false;
      selected.clear();
      trackID = r.state.p.tracks[0].id;
      scrollXTick = 0;
      span = 16 * ppq;
      playState(false, 0);
      applyState(r.state);
      focusNotes(false);
      const stats = r.report;
      const lines = [
        [uiText('Нот'), stats.notes],
        [uiText('Дорожек'), stats.tracks],
        [uiText('Пропущено ударных'), stats.skipped_drums],
        [uiText('Настроек MPE'), stats.mpe_configurations],
        [uiText('За диапазоном'), stats.out_of_range],
        [uiText('Нот с изгибами'), stats.curved_notes],
        [uiText('Нот с давлением или яркостью'), stats.modulated_notes],
        [uiText('Удлинено педалью'), stats.sustained_notes],
        [uiText('Дорожек с автоматизацией'), stats.automated_tracks],
        [uiText('Объединено разных значений CC'), stats.mixed_controllers],
        [uiText('Ограничено до октавы'), stats.ignored_bends],
        [uiText('Упрощено кривых'), stats.simplified_curves],
        [uiText('Изменений темпа'), stats.tempo_changes],
        [uiText('Пропущенных размеров'), stats.meter_changes],
        [uiText('Продлено до конца'), stats.unclosed],
      ];
      modal(
        uiText('MIDI импортирован'),
        `<div class="sheet">${lines
          .filter((x) => x[1])
          .map(([label, v]) => `<div class="row"><span>${label}</span><b>${v}</b></div>`)
          .join('')}</div>`,
      );
      return false;
    },
    500,
    uiText('Выбрать MIDI'),
  );
}
function projectSettings() {
  form(
    uiText('Параметры проекта'),
    uiText`${field('name', uiText('Название'), p.title)}
    <div class="fields">${num('tempo', window.LADA_VST ? uiText('Темп файла .lada') : uiText('Начальный темп'), p.bpm, 20, 400, 'any')}${num('reference', uiText('Опорная A4, Гц'), p.reference_hz, 380, 500, 0.01)}
    ${num('bars', uiText('Тактов'), p.bars, 1, 512)}${num('beats', uiText('Четвертей в такте'), p.beats_per_bar, 1, 16)}</div>
    ${window.LADA_VST ? uiText('<small>В плагине темп задаёт FL Studio. Темп файла используется при обмене MIDI и открытии в Lada.app.</small>') : ''}
    <small>При смене размера ноты остаются на своих долях, метки следуют номерам тактов. Для сокращения проекта с нотами или метками за новой границей используйте разделы (⇧F).</small>`,
    () =>
      settings({
        title: $('#name').value.trim(),
        bpm: +$('#tempo').value,
        bars: +$('#bars').value,
        beats_per_bar: +$('#beats').value,
        reference_hz: +$('#reference').value,
      }),
  );
}
function trackPanel() {
  const t = current();
  let choice = t.color;
  form(
    uiText('Дорожка'),
    uiText`${field('name', uiText('Название'), t.name)}
    <div class="swatches">${palette.map((c, i) => uiText`<button type="button" aria-label="Цвет ${i + 1}" class="${i === choice ? 'on' : ''}" style="background:${c}" data-color="${i}"></button>`).join('')}</div>
    <div class="row"><button id="duplicateTrack" type="button" class="action" ${p.tracks.length === 32 ? 'disabled' : ''}>${icon('copy')}Копия дорожки</button><button class="danger" id="deleteTrack" type="button" ${p.tracks.length === 1 ? 'disabled' : ''}>${icon('trash')}Удалить</button></div>`,
    () => setTrack({ name: $('#name').value.trim(), color: choice }, uiText('Параметры дорожки'), t.id),
  );
  $$('[data-color]').forEach(
    (b) =>
      (b.onclick = () => {
        choice = +b.dataset.color;
        $$('[data-color]').forEach((s) => s.classList.toggle('on', s === b));
      }),
  );
  $('#deleteTrack').onclick = () => {
    close();
    edit(uiText('Удалена дорожка'), [{ op: 'remove_track', track: t.id }]);
  };
  $('#duplicateTrack').onclick = () => {
    const id = p.next_track;
    close();
    if (t.external?.connected) {
      return enqueue(async () => {
        const next = p.next_track;
        applyState(await rpc('rackCopy', {revision, track: t.id}));
        selectTrack(next);
      });
    }
    return edit(uiText('Копия дорожки'), [{ op: 'clone_track', track: t.id }], () => selectTrack(id));
  };
}
let favorites = new Set();
async function instrumentPanel(suggested) {
  if (window.LADA_VST) return vstPanel();
  if (armed) finishRecord();
  await queue;
  const t = current(),
    selection = selNotes(),
    started = revision,
    families = [...new Set(bank.filter((i) => !i.registers).map((i) => i.family))];
  const familySizes = new Map();
  for (const patch of bank) familySizes.set(patch.family, (familySizes.get(patch.family) || 0) + 1);
  familySizes.set(uiText('Все'), bank.length);
  const loop = p.loop_on && t.notes.some((n) => n.start < p.loop_end && n.start + n.duration > p.loop_start);
  const from = selection.length
    ? Math.min(...selection.map((n) => n.start))
    : loop
      ? p.loop_start
      : (t.notes[0]?.start ?? 0);
  const to = selection.length
    ? Math.max(...selection.map((n) => n.start + n.duration))
    : loop
      ? p.loop_end
      : Math.min(tickTotal(), from + 4 * p.beats_per_bar * ppq);
  const original = t.external?.name || t.patch_name || t.sample?.name || (t.tone.pure ? uiText('Синус') : bank[t.instrument - 1].name);
  const passage = selection.length ? uiText('Выделение') : loop ? uiText('Петля') : uiText('Начало партии');
  const suggestedPatch = Number.isInteger(suggested) && bank[suggested - 1];
  let category = !suggestedPatch && bank[t.instrument - 1].registers && !t.sample ? uiText('Акустика') : uiText('Все'),
    choice = suggestedPatch ? suggested : t.instrument,
    session = 0,
    timer;
  modal(
    uiText('Инструменты'),
    uiText`<div class="stack">
    <div class="row"><input id="search" type="search" placeholder="Найти тембр, семейство или номер" aria-label="Поиск по инструментам" autocomplete="off">
    <select id="libOrder" aria-label="Сортировка по звучанию" disabled>
      ${opt('number', uiText('По номеру'))}${opt('similar', uiText('Похожие на текущий'))}${opt('contrast', uiText('Контраст к текущему'))}
      <option value="pinned" disabled hidden>Как выбранный</option>
      ${opt('bright', uiText('Сначала яркие'))}${opt('dark', uiText('Сначала тёмные'))}${opt('fast', uiText('Быстрая атака'))}${opt('slow', uiText('Плавная атака'))}
      ${opt('long', uiText('Держат звук'))}${opt('short', uiText('Быстро затихают'))}
    </select>
    <button class="action big" id="libLike" title="Показать весь банк по близости к выбранному тембру">Как выбранный</button>
    <small id="found"></small></div>
    <div class="library"><div class="list" id="categories"></div><div id="sounds" class="list"></div></div>
    <div class="row" id="libStats"><small id="libRef"></small><small id="libMeasure"></small></div>
    <div class="row libOptions">
      <select id="libMode" aria-label="Режим прослушивания">
        <option value="note">Одна нота</option>
        <option value="track" ${t.notes.length ? '' : 'disabled'}>Партия соло</option>
        <option value="mix" ${t.notes.length ? '' : 'disabled'}>В миксе</option>
      </select>
      <small id="libRange"></small><span class="spacer"></span><small>↑ ↓ Тембр　 ↵ Выбрать</small>
      <button id="mySounds" class="action">Мои инструменты</button>
    </div>
    <div class="row"><span id="libPick"></span><span class="spacer"></span>
      <button class="action big" id="auditionCurrent" title="${esc(original)}">${icon('play', 14)}Текущий</button>
      <button class="action big" id="audition">${icon('play', 14)}Выбранный</button>
      <button class="big" id="libStop" title="Остановить прослушивание" aria-label="Остановить прослушивание">${icon('stop', 14)}</button>
      <button class="primary big" id="usePatch">Выбрать</button>
    </div>
    </div>`,
    838,
  );
  const mode = $('#libMode'),
    order = $('#libOrder');
  let listening,
    pinned,
    currentTests,
    testRequest = 0;
  const scoreOf = (id) => listening?.scores[id - 1];
  const metrics = (m) =>
    uiText`Атака ${m.rise_ms} мс　Через 1 с ${m.held_percent}%　Яркость ×${fmt(m.centroid_ratio, 2)}`;
  function reference() {
    const ref = $('#libRef'),
      label = $('#libMeasure');
    if (!listening) {
      ref.textContent = uiText('Измеряю звучание…');
      return;
    }
    if (['pinned', 'similar', 'contrast'].includes(order.value)) {
      const target = pinned ? bank[pinned - 1].name : original;
      ref.textContent = (order.value === 'contrast' ? uiText('Контраст с «') : uiText('Близость к «')) + target + '»';
    } else {
      ref.textContent =
        (listening.notes ? passage + uiText(' · нот ') + listening.notes : uiText('Одна нота · A4')) +
        uiText('　/　спектр по регистрам');
    }
    ref.title =
      ref.textContent +
      uiText('\nВес по длительности в партии　') +
      listening.pitches_hz
        .map((hz, i) => hz + uiText(' Гц ') + Math.round(listening.weights[i] * 100) + '%')
        .join(' · ');
    label.textContent = metrics(scoreOf(choice));
    label.title =
      uiText('Атака до половины пикового уровня. Удержание к концу первой секунды. Яркость по центру спектра относительно частоты ноты. Уровень после отпускания ') +
      scoreOf(choice).tail_percent +
      '%.';
  }
  async function measure(like = null) {
    const request = ++testRequest;
    order.disabled = true;
    try {
      const result =
        like || !currentTests
          ? await rpc('timbres', { revision: started, track: t.id, from, to, like })
          : currentTests;
      if (!mode.isConnected || !dialog.open || request !== testRequest) return;
      if (!like) currentTests = result;
      listening = result;
      pinned = like;
      if (like) {
        category = uiText('Все');
        $('#search').value = '';
        order.querySelector('[value="pinned"]').textContent = uiText('Похожие на № ') + like;
        order.value = 'pinned';
      }
      order.disabled = false;
      show();
      if (like) {
        $('#sounds').scrollTop = 0;
        $('#search').focus();
      }
    } catch (e) {
      if (!mode.isConnected || !dialog.open || request !== testRequest) return;
      order.disabled = !listening;
      $('#libRef').textContent = String(e);
    }
  }
  function key(id) {
    const m = scoreOf(id);
    switch (order.value) {
      case 'pinned':
      case 'similar':
        return m.distance;
      case 'contrast':
        return -m.distance;
      case 'bright':
        return -m.centroid_ratio;
      case 'dark':
        return m.centroid_ratio;
      case 'fast':
        return m.rise_ms;
      case 'slow':
        return -m.rise_ms;
      case 'long':
        return -m.held_percent;
      case 'short':
        return m.held_percent;
      default:
        return id;
    }
  }
  function glyph(id) {
    const m = scoreOf(id);
    if (!m) return '';
    const value =
      order.value === 'bright' || order.value === 'dark'
        ? '×' + fmt(m.centroid_ratio, 2)
        : order.value === 'fast' || order.value === 'slow'
          ? m.rise_ms + uiText(' мс')
          : order.value === 'long' || order.value === 'short'
            ? m.held_percent + '%'
            : '';
    const path = m.bands
      .map((v, i) => 'M' + (2 + i * 5) + ' 21v-' + Math.max(1, Math.round(20 * Math.sqrt(v / 100))))
      .join('');
    return `<i class="libBands" title="${metrics(m)}">${value}<svg width="64" height="22" aria-hidden="true"><path d="${path}" stroke="currentColor" stroke-width="3"/></svg></i>`;
  }
  $('#libLike').onclick = () => measure(choice);
  order.onchange = async () => {
    if (pinned) await measure();
    else show();
    if (mode.isConnected) {
      $('#sounds').scrollTop = 0;
      $('#search').focus();
    }
  };
  function mark(selector) {
    if (!mode.isConnected) return;
    for (const id of ['#audition', '#auditionCurrent']) {
      on(id, id === selector);
      $(id).setAttribute('aria-pressed', String(id === selector));
    }
    $('#libRange').textContent =
      mode.value === 'note'
        ? selection[0]
          ? uiText('Нота из выделения')
          : 'A4'
        : passage + ' · ' + fmt(tempoClock().between(from, to)) + uiText(' с');
  }
  function stop() {
    session++;
    clearTimeout(timer);
    mark();
    rpc('off', { token: 9806 }).catch(fail);
  }
  async function audition(useOriginal = false) {
    if (window.LADA_AUDIO) return fail(uiText('Аудиовыход недоступен'));
    const request = ++session;
    if (playing) await transport('pause');
    if (session !== request || !mode.isConnected) return;
    const note = selection[0];
    const res = await rpc('tryPatch', {
      track: t.id,
      mode: mode.value,
      revision: started,
      from,
      to,
      instrument: useOriginal ? null : choice,
      step: note?.step ?? 0,
      fine: note?.fine ?? 0,
      velocity: note?.velocity ?? 104,
      bend: note?.bend ?? [],
      modulation: note?.modulation,
      seconds: 0.92,
    });
    if (session !== request || !mode.isConnected) return;
    clearTimeout(timer);
    mark(useOriginal ? '#auditionCurrent' : '#audition');
    timer = setTimeout(() => mark(), res.seconds * 1000);
  }
  whenPanelCloses(stop);
  mode.onchange = () => audition();
  mark();
  function pick() {
    if (revision !== started) return fail(uiText('Партитура обновлена. Откройте библиотеку заново'));
    if (!t.sample && !t.wave && !t.rift && !t.external && !t.patch_name && choice === t.instrument && !customTone(t.tone)) return close();
    setTrack({ instrument: choice }, uiText('Тембр'), t.id);
    close();
  }
  function choose(row) {
    choice = +row.dataset.patch;
    $('#sounds .on')?.classList.remove('on');
    row.classList.add('on');
    $('#libPick').textContent = bank[choice - 1].name;
    reference();
    row.scrollIntoView({ block: 'nearest' });
  }
  function show(scroll = false) {
    const text = $('#search').value.toLowerCase().trim();
    const sounds = bank.filter(
      (i) =>
        (category === uiText('Все') || (category === uiText('Избранное') ? favorites.has(i.id) : category === i.family)) &&
        (text.split(/\s+/).every((w) => (i.name + ' ' + i.tags).toLowerCase().includes(w)) ||
          String(i.id) === text),
    );
    if (listening && order.value !== 'number') sounds.sort((a, b) => key(a.id) - key(b.id) || a.id - b.id);
    $('#found').textContent = sounds.length + uiText(' из ') + bank.length;
    familySizes.set(uiText('Избранное'), favorites.size);
    $('#categories').innerHTML = [uiText('Все'), uiText('Избранное'), uiText('Акустика'), ...families]
      .map(
        (s) =>
          `<button data-family="${esc(s)}" aria-pressed="${category === s}" class="${category === s ? 'on' : ''}"><span>${esc(s)}</span>${s === uiText('Акустика') ? '<small>VSCO</small>' : ''}<i>${familySizes.get(s) || 0}</i></button>`,
      )
      .join('');
    $('#sounds').innerHTML =
      sounds
        .map(
          (i) =>
            uiText`<div data-patch="${i.id}" class="soundRow ${choice === i.id ? 'on' : ''}"><button><small>${pad(i.id, 3)}</small><span class="patchTitle" title="${esc(i.name)}">${esc(i.name)}</span>${i.registers ? uiText`<span class="registerRange" title="Опорные частоты записей до транспонирования">${i.registers} WAV　${i.range_hz.map(Math.round).join('–')} Гц</span>` : ''}${glyph(i.id)}</button><button title="В избранное" aria-label="${uiText('В избранное')} · ${esc(i.name)}" aria-pressed="${favorites.has(i.id)}" class="icon ${favorites.has(i.id) ? 'fav' : ''}">${icon('star', 16, favorites.has(i.id))}</button></div>`,
        )
        .join('') || uiText('<p>Подходящих тембров нет</p>');
    $('#libPick').textContent = bank[choice - 1].name;
    reference();
    if (scroll) $('#sounds .on')?.scrollIntoView({ block: 'center' });
  }
  $('#search').oninput = () => {
    show();
    $('#sounds').scrollTop = 0;
  };
  $('#search').onkeydown = (e) => {
    if (!['ArrowDown', 'ArrowUp', 'Enter'].includes(e.key)) return;
    e.preventDefault();
    const rows = $$('#sounds .soundRow');
    if (!rows.length) return;
    const index = rows.findIndex((r) => +r.dataset.patch === choice);
    if (e.key === 'Enter') {
      if (index === -1) choose(rows[0]);
      return pick();
    }
    const delta = e.key === 'ArrowDown' ? 1 : -1;
    choose(rows[index === -1 ? (delta > 0 ? 0 : rows.length - 1) : mod(index + delta, rows.length)]);
    audition();
  };
  $('#categories').onclick = (e) => {
    const b = e.target.closest('button');
    if (b) {
      category = b.dataset.family;
      $('#search').value = '';
      show();
      $('#sounds').scrollTop = 0;
    }
  };
  $('#sounds').onclick = (e) => {
    const row = e.target.closest('[data-patch]');
    if (!row) return;
    const id = +row.dataset.patch;
    if (e.target.closest('.icon')) {
      if (favorites.has(id)) favorites.delete(id);
      else favorites.add(id);
      rpc('favorites', { values: [...favorites] }).catch(fail);
      show();
      return;
    }
    choose(row);
    if (e.detail === 2) pick();
    else audition();
  };
  $('#audition').onclick = () => audition();
  $('#auditionCurrent').onclick = () => audition(true);
  $('#libStop').onclick = stop;
  $('#usePatch').onclick = pick;
  $('#mySounds').onclick = () => {
    stop();
    close();
    presetPanel();
  };
  show(true);
  measure();
  $('#search').focus();
}

function tuningPanel(suggested) {
  const initial = p.edo;
  const track = trackID;
  const empty = p.tracks.every((t) => !t.notes.length);
  let preset = Number.isInteger(suggested) ? null : tune.preset;
  const picked = selNotes(),
    rev = revision;
  const from = picked.length ? Math.min(...picked.map((n) => n.start)) : p.loop_start;
  const to = picked.length ? Math.max(...picked.map((n) => n.start + n.duration)) : p.loop_end;
  form(
    uiText('Строй и интервалы'),
    uiText`<div id="edoList">${[...tune.quick, ...tune.popular]
      .sort((a, b) => a - b)
      .map(
        (n) =>
          `<button type="button" data-edo="${n}"><b>${n} EDO</b><small>${fmt(1200 / n, 2)} ¢</small></button>`,
      )
      .join('')}</div>
    <div class="unequal">${tune.presets.map((t) => `<button type="button" data-grid="${t.id}" title="${esc(t.about)}">${esc(t.name)}</button>`).join('')}</div>
    <div id="gridDetail" hidden><small></small><div class="unequal"></div></div>
    <div class="fields">${num('edo', uiText('Свой строй · 2–600 EDO'), Number.isInteger(suggested) ? suggested : initial, 2, 600)}
    <label ${empty ? 'hidden' : ''}>Существующие ноты<select id="remap">${opt('nearest', uiText('К ближайшей ступени'))}${opt('exact', uiText('Сохранить высоту'))}</select></label></div>
    <div class="row" id="tuneCompare" ${empty ? 'hidden' : ''}><small>${picked.length ? uiText('Выделение') : uiText('Петля')}</small><div class="actions">
      <button type="button" class="action" id="hearOld">${icon('play', 14)}Оригинал</button>
      <button type="button" class="action" id="hearNew">${icon('play', 14)}<span></span></button>
      <button type="button" id="tuneStop" title="Стоп">${icon('stop', 14)}</button>
      <button type="button" class="action" id="tuneListen">Сравнить A/B</button>
    </div></div>
    <div class="ratios" id="ratios"></div>
    <small>Нажмите интервал, чтобы услышать его от A4. Знак показывает отклонение от чистого интервала. При сохранении высоты добавится поправка в центах.</small>`,
    async () => {
      const edo = +$('#edo').value;
      stopStep();
      const changed = edo !== initial || preset?.id !== p.temperament;
      await settings(
        { edo, temperament: preset?.id, keep_pitch: $('#remap').value === 'exact' },
        uiText('Смена строя'),
      );
      if (changed) {
        focusNotes(false);
      }
    },
    640,
  );
  $('#cancel').insertAdjacentHTML(
    'beforebegin',
    uiText`<button type="button" class="action" id="hearStep" title="Слушать A4, ступень выше и снова A4">
      ${icon('play', 14)}Один шаг<span></span>
    </button>`,
  );
  const step = $('#hearStep');
  let stepActive = false;
  function stopStep() {
    if (stepActive) rpc('off', { token: 9802 }).catch(fail);
    stepActive = false;
  }
  whenPanelCloses(stopStep);
  step.onclick = () => {
    if (comparing) $('#tuneStop').click();
    stepActive = true;
    rpc('scalePreview', {
      revision: rev,
      track,
      edo: +$('#edo').value,
      temperament: preset?.id,
      scale: [],
      tonic: 0,
      one_step: true,
    }).catch(fail);
  };
  const listen = async (edo, temperament) => {
    stopStep();
    await rpc('tryTuning', {
      edo,
      temperament,
      revision: rev,
      from,
      to,
      keep: $('#remap').value === 'exact',
    });
    comparing = true;
  };
  $('#hearOld').onclick = () => listen(initial, p.temperament);
  $('#hearNew').onclick = () => listen(+$('#edo').value, preset?.id);
  $('#tuneListen').onclick = () => {
    stopStep();
    listeningPanel(+$('#edo').value);
  };
  $('#tuneStop').onclick = () => {
    stopStep();
    transport('stop');
    comparing = false;
  };
  async function info() {
    stopStep();
    const n = +$('#edo').value;
    const invalid = n < 2 || n > 600 || !Number.isInteger(n);
    step.disabled = $('#hearNew').disabled = $('#tuneListen').disabled = invalid;
    $('#hearStep span').textContent = invalid ? '' : ' · ' + fmt(preset?.cents[1] ?? 1200 / n, 2) + ' ¢';
    $('#hearNew span').textContent = preset?.name || n + ' EDO';
    $('#tuneListen').hidden = !!(preset || tune.preset || window.LADA_VST);
    $('#gridDetail').hidden = !preset;
    function mark(b, active) {
      b.classList.toggle('on', active);
      b.setAttribute('aria-pressed', active);
    }
    $$('[data-grid]').forEach((b) => mark(b, b.dataset.grid === preset?.id));
    if (preset) {
      $('#gridDetail small').textContent = preset.about;
      $('#gridDetail div').innerHTML = preset.cents
        .map((c, i) => `<button type="button" data-cents="${i}">${fmt(c, 1)} ¢</button>`)
        .join('');
      $$('[data-cents]').forEach(
        (b) =>
          (b.onclick = () => preview(+b.dataset.cents, { edo: n, temperament: preset.id, seconds: 0.7 })),
      );
    }
    $$('[data-edo]').forEach((b) => mark(b, !preset && +b.dataset.edo === n));
    $('#ratios').replaceChildren();
    if (invalid) return;
    const temperament = preset?.id;
    const r = await rpc('tuning', { edo: n, temperament });
    if (!step.isConnected || +$('#edo').value !== n || temperament !== preset?.id) return;
    // All six detuning markers use the same zero and the same cents scale.
    const ratios = r.ratios.filter(x => ['6/5', '5/4', '4/3', '3/2', '7/4', '11/8'].includes(x.ratio));
    const spread = Math.max(25, ...ratios.map(x => Math.abs(x.error)));
    $('#ratios').innerHTML = ratios
      .map(
        (x) =>
          uiText`<button type="button" data-interval="${x.steps}"><span><b>${x.ratio} · ${x.steps} ст.</b>${x.error >= 0 ? '+' : ''}${fmt(x.error, 1)} ¢<i class="detuneAxis" aria-hidden="true" style="--error:${50 + (x.error / spread) * 47}%"></i></span></button>`,
      )
      .join('');
    $$('[data-interval]').forEach(
      (b) =>
        (b.onclick = () => {
          stopStep();
          preview(0, { edo: n, temperament, seconds: 0.9 });
          preview(+b.dataset.interval, { edo: n, temperament, seconds: 0.9 });
        }),
    );
  }
  $$('[data-edo]').forEach(
    (b) =>
      (b.onclick = () => {
        preset = null;
        $('#edo').value = b.dataset.edo;
        info();
      }),
  );
  $$('[data-grid]').forEach(
    (b) =>
      (b.onclick = () => {
        preset = tune.presets.find((t) => t.id === b.dataset.grid);
        $('#edo').value = preset.rows;
        info();
      }),
  );
  $('#edo').oninput = () => {
    preset = null;
    info();
  };
  info();
}
function scalePanel({ scale = p.scale, tonic = p.tonic } = {}) {
  const ix = tune.scales.findIndex((s) => s.steps.join() === scale.join());
  form(
    uiText('Лад и тоника'),
    uiText`<div class="fields">
    <label>Лад<select id="mode">${opt(-1, uiText('Все ступени'), !scale.length)}${tune.scales.map((s, i) => opt(i, s.name, ix === i)).join('')}${opt(-2, uiText('Свой лад'), ix === -1 && scale.length)}</select></label>
    <label>Тоника<select id="tonic">${Array.from({ length: p.edo }, (_, s) => {
      const k = pitch(s);
      return opt(s, `${s} · ${spelled(s).name} · ${k.name} ${signed(k.cents)} ¢`, tonic === s);
    }).join('')}</select></label></div>
    <div class="stack tight">
      <div id="degreeStrip" aria-label="Ступени лада"></div>
      <div class="row"><small id="scaleInfo" class="spacer"></small><button type="button" class="withText action" id="scaleImport">${icon('open', 14)}Scala</button><button type="button" class="withText action" id="hearScale">${icon('play', 14)}Слушать лад</button></div>
    </div>
    <label>Ступени от тоники<input id="degrees" value="${scale.join(' ')}" placeholder="Все ступени"></label>
    <div class="row"><button id="modeLeft" type="button" class="action withText">${icon('left')}Предыдущий оборот</button>
    <button id="modeRight" type="button" class="action withText">Следующий оборот${icon('right')}</button></div>
    ${check('foldMode', uiText('Свернуть сетку по настройкам клавиш'), fold)}
    <p>Укажите шаги от 0 до ${p.edo - 1} через пробел. Подсветка не меняет ноты. При пустом списке свёрнутая сетка показывает ближайшие опоры 12-EDO.</p>`,
    async () => {
      const scale = degreeList();
      const next = $('#foldMode').checked;
      await settings({ scale, tonic: +$('#tonic').value }, uiText('Лад и тоника'));
      fiveGuide = null;
      fold = next;
      localStep = null;
      rememberPiano({ folded: fold });
      rebuild();
      focusNotes(false);
    },
    600,
  );
  scaleControls();
  if (p.edo >= 5) {
    $('#form .actions').insertAdjacentHTML(
      'afterbegin',
      uiText`<button id="tryFive" type="button" class="action withText">${icon('keys')}Пять нот</button>`,
    );
    $('#tryFive').onclick = () => fivePanel(+$('#tonic').value);
  }
  $('#scaleImport').onclick = scalaPanel;
}
function notePanel() {
  const ns = selNotes();
  if (!ns.length) return;
  const n = ns[0],
    one = ns.length === 1;
  form(
    one ? uiText('Нота · ') + fmt(toHz(n.step, n.fine), 2) + uiText(' Гц') : uiText('Выбрано нот · ') + ns.length,
    uiText`<div class="fields">${num('step', one ? uiText('Ступень от A4') : uiText('Сдвиг в шагах'), one ? n.step : 0, -5 * p.edo, 4 * p.edo)}
    ${num('fine', one ? uiText('Поправка, ¢') : uiText('Сдвиг, ¢'), one ? Number(n.fine.toFixed(5)) : 0, -100, 100, 'any')}
    ${num('start', one ? uiText('Начало, тики') : uiText('Сдвиг, тики'), one ? n.start : 0, one ? 0 : -tickTotal(), tickTotal() - 1)}
    ${num('duration', one ? uiText('Длительность, тики') : uiText('Длительность, %'), one ? n.duration : 100, 1, one ? tickTotal() : 1600)}
    ${num('velocity', one ? uiText('Сила') : uiText('Изменить силу на'), one ? n.velocity : 0, one ? 1 : -126, 127)}
    <label>Дорожка<select id="dest">${p.tracks.map((t) => opt(t.id, t.name, t.id === trackID)).join('')}</select></label></div>
    <small>960 тиков на четверть. Нулевая ступень соответствует A4 · ${p.reference_hz} Гц.</small>`,
    async () => {
      const notes = ns.map((v) => ({
        ...v,
        step: (one ? 0 : v.step) + Number($('#step').value),
        start: (one ? 0 : v.start) + Number($('#start').value),
        fine: (one ? 0 : v.fine) + Number($('#fine').value),
        velocity: clamp((one ? 0 : v.velocity) + Number($('#velocity').value), 1, 127),
        duration: one
          ? +$('#duration').value
          : Math.max(1, Math.round((v.duration * $('#duration').value) / 100)),
      }));
      const dest = +$('#dest').value;
      if (dest === trackID) return revise(notes);
      await edit(uiText('Перемещение на дорожку'), [
        { op: 'delete', track: trackID, ids: ns.map((v) => v.id) },
        { op: 'write', track: dest, notes: notes.map(bare) },
      ]);
      selectTrack(dest);
      select(notes.map((_, i) => p.next_note - notes.length + i));
    },
  );
}
function editPanel() {
  menu(uiText('Правка нот'), editItems());
}
function editItems() {
  const empty = !selected.size;
  return [
    ['note', uiText('Параметры нот'), '', notePanel, empty],
    ['plus', uiText('Следующая нота'), '⌥N', nextNotePanel, empty],
    ['play', uiText('Слушать фразу'), uiText('⇧Пробел'), playChoices, !current().notes.length],
    ['steps', uiText('Сдвиг нот'), '⌥S', shiftPanel, !current().notes.length],
    ['keys', uiText('Набрать фразу'), '⌥I', typingPanel],
    ['curve', uiText('Высота, давление и яркость'), 'H', bendPanel, empty],
    [
      'curve',
      uiText('Скольжение между нотами'),
      '⌥H',
      glidePanel,
      (empty ? current().notes.length : selected.size) < 2,
    ],
    ['layers', uiText('Созвучия'), 'J', harmonyPanel, empty],
    ['intervals', intervalGuide.open ? uiText('Скрыть карту созвучий') : uiText('Карта созвучий'), '⌥J', toggleIntervals],
    ['layers', uiText('Второй голос'), '⇧H', counterPanel, !current().notes.length],
    ['search', uiText('Найти повторы мотива'), '⌥R', repeatPanel, current().notes.length < 2],
    ['note', uiText('Варианты мотива'), '⇧G', motifPanel, (empty ? current().notes.length : selected.size) < 2],
    ['steps', uiText('Переход между строями'), '⌥G', morphPanel, !p.tracks.some((t) => t.notes.length)],
    ['steps', uiText('Интонация аккорда'), '⇧J', intonationPanel],
    ['steps', uiText('Интонация фразы'), 'A/B', balancePanel, !p.tracks.some((t) => t.notes.length)],
    ['wave', uiText('Фразировка'), '⇧K', shapePanel, !current().notes.length],
    ['curve', uiText('Динамика и панорама'), '⇧A', laneMenu],
    ['select', uiText('Выделить все'), '⌘A', () => select(current().notes.map((n) => n.id))],
    ['copy', uiText('Дублировать'), '⌘D', duplicate, empty],
    ['cut', uiText('Разделить у курсора'), 'S', splitNotes],
    ['layers', uiText('Объединить ноты'), '⇧S', joinNotes, selected.size < 2],
    ['grid', uiText('Квантовать по сетке'), 'K', () => quantize()],
    ['steps', uiText('Привязать к ладу и сетке'), '', () => quantize(0, true), !p.scale.length],
    ['wave', uiText('Свинг'), '', swingPanel],
    ['fold', uiText('Инверсия от первой ноты'), '', () => invertSelection(false), empty],
    ['loop', uiText('Ракоход'), '', () => invertSelection(true), empty],
    ['trash', uiText('Удалить'), '⌫', () => remove(), empty],
    null,
    ['settings', uiText('Границы петли'), '', loopPanel],
    ['keys', uiText('Сетка и клавиши'), '⌥F', pianoPanel],
    ['plus', uiText('Увеличить высоту рядов'), uiText('⌥ + колесо'), () => heightBy(2)],
    ['minus', uiText('Уменьшить высоту рядов'), uiText('⌥ + колесо'), () => heightBy(-2)],
  ];
}
function swingPanel() {
  form(
    uiText('Свинг'),
    uiText`${num('swing', uiText('Задержка каждой второй позиции, %'), 24, 0, 75)}
    <p>Применяется к ${selected.size ? uiText('выделенным нотам') : uiText('текущей дорожке')} по сетке ${esc($('#grid').selectedOptions[0].textContent)}.</p>`,
    () => quantize(+$('#swing').value / 100),
  );
}
function loopPanel() {
  const exact = pickBounds(false),
    rounded = pickBounds(true);
  form(
    uiText('Границы петли'),
    uiText`<div class="fields">${num('from', uiText('Начало, тики'), p.loop_start, 0, tickTotal() - 60)}${num('to', uiText('Конец, тики'), p.loop_end, 60, tickTotal())}</div>
    ${exact ? uiText('<div class="row"><button id="lpExact" type="button" class="action">Точно по нотам</button><button id="lpGrid" type="button" class="action">Расширить до сетки</button></div>') : ''}
    <small>Одна четверть равна 960 тикам. Минимальный интервал — 60 тиков. Границы можно также протянуть мышью по линейке тактов.</small>`,
    () => settings({ loop_on: true, loop_start: +$('#from').value, loop_end: +$('#to').value }, uiText('Петля')),
  );
  if (exact) {
    function setRange([from, to]) {
      $('#from').value = from;
      $('#to').value = to;
    }
    $('#lpExact').onclick = () => setRange(exact);
    $('#lpGrid').onclick = () => setRange(rounded);
  }
}
async function analyzePanel() {
  const report = await rpc('analyze', { track: trackID });
  if (!report.notes) return toast(uiText('Добавьте ноты на дорожку'));
  const range = report.hz_range.map((x) => fmt(x, 2)).join(' – ');
  const intervals = Object.entries(report.melodic_steps)
    .sort((a, b) => b[1] - a[1])
    .slice(0, 8);
  const targets = report.retune_to_grid.filter(t => t.edo !== p.edo).sort((a,b) => a.rms_cents - b.rms_cents);
  const ceiling = Math.max(1, ...targets.map(t => t.rms_cents));
  const compare = lab('Compare by ear', 'Сравнить на слух');
  modal(
    uiText('Анализ · ') + current().name,
    uiText`<div class="stack" id="trackAnalysis" style="--track:${color(current())}">
    <div class="sheet">${[
      [uiText('Диапазон'), range + uiText(' Гц')],
      [uiText('Нот вне лада'), report.outside_highlight + uiText(' из ') + report.notes],
      [uiText('Пиковое многоголосие'), report.peak_polyphony],
      [uiText('Пересечения ближе 40 ¢'), report.overlapping_unisons_or_close_pairs],
      [uiText('Среднее отклонение от 12-EDO'), fmt(report.mean_distance_to_12edo_cents, 2) + ' ¢'],
    ]
      .map(([l, v]) => `<div class="row"><span>${l}</span><b>${v}</b></div>`)
      .join('')}</div>
    <div class="fields">
    <button class="action big" id="openIntonation">${icon('steps', 16)}Интонация аккорда · ⇧J</button>
    <button class="action big" id="analyzeListen">${icon('wave', 16)}Сравнить строи на слух</button></div>
    <h3>Частые переходы в шагах</h3><div id="moveCounts">${intervals.map(([s, n]) => `<div><b>${signed(+s)}</b><i style="--ratio:${100 * n / intervals[0][1]}%" aria-hidden="true"></i>${n}×</div>`).join('') || uiText('<small>Нет последовательных одиночных нот</small>')}</div>
    <h3>При смене строя</h3><p>Среднеквадратичная ошибка высоты при округлении до ступени. Меньшее значение означает более близкое звучание.</p>
    <div id="retuneChart" style="--rows:${Math.max(1, Math.ceil(targets.length / 2))}">${targets
      .map(t => `<button type="button" data-compare-edo="${t.edo}" title="${compare} · ${t.edo} EDO">
        <b>${t.edo} EDO</b><i style="--ratio:${100 * t.rms_cents / ceiling}%" aria-hidden="true"></i>
        <span>${fmt(t.rms_cents, 2)} ¢</span>${icon('right', 14)}</button>`)
      .join('')}</div>
  </div>`,
    786,
  );
  $$('#retuneChart button').forEach(button => {
    button.onclick = () => listeningPanel(Number(button.dataset.compareEdo), trackID);
  });
  $('#openIntonation').onclick = intonationPanel;
  $('#analyzeListen').onclick = () => listeningPanel(report.contrast.to_edo, trackID);
}

function inboxNotice({ all, added }) {
  if (dialog.open && $('#incoming')) {
    const list = $('#incoming'),
      chosen = list.value;
    list.innerHTML = opt('', uiText('Выберите WAV')) + all.map((s) => opt(s, s + '.wav')).join('');
    list.value = all.includes(chosen) ? chosen : added[0] || '';
    if (list.value !== chosen) list.dispatchEvent(new Event('change'));
    if (added.length) $('#wavReport').textContent = uiText('Получено WAV · ') + added.length;
  } else if (added.length) {
    on('#sound', true);
    toast(uiText('Новый WAV в Sound · ') + added[0]);
  }
}
async function soundPanel() {
  on('#sound', false);
  const t = current(),
    track = t.id,
    base = revision,
    folder = await rpc('inbox');
  const sample = t.sample,
    job = folder.request?.selection;
  const registers = sample ? [sample, ...(t.zones || [])] : [];
  const sorted = registers.map((s, index) => ({ ...s, index })).sort((a, b) => a.root_hz - b.root_hz);
  modal(
    uiText('Sound и сэмплы'),
    uiText`<div class="stack">
    <div class="row"><h3>${esc(t.name)} · ${sample ? esc(sample.name) : uiText('Импорт инструмента')}</h3><small>${registers.length} из 16 регистров</small>
    ${sample ? uiText('<button id="mySoundWav" class="action">Мои инструменты</button>') : ''}</div>
    ${
      sample
        ? uiText`<div class="stack tight">
      <div class="row">
        <select id="regSelect" aria-label="Регистр WAV">${sorted.map((s) => opt(s.index, s.name + ' · ' + fmt(s.root_hz, 2) + uiText(' Гц'), s.index === 0)).join('')}</select>
        <button id="regHear" class="action withText">${icon('play', 14)}Опора</button>
        <button id="regRemove" title="Убрать выбранный регистр с дорожки" aria-label="Убрать регистр">${icon('trash', 15)}</button>
      </div>
      <small id="regRegion"></small>
      <div class="row" id="regSettings">
        <input id="regHz" type="number" step="any" min="20" max="5000" aria-label="Опора регистра в герцах"><small>Гц</small>
        ${check('regLoop', uiText('Петля'), sample.looped)}
        <span class="spacer"></span><button id="sampleTune" class="action">Обновить настройку</button>
      </div>
    </div><hr>`
        : ''
    }
    <p>Откройте WAV одной ноты или нарежьте запись с паузами на регистры. До 180 с и 80 МиБ. Для каждой клавиши берётся ближайшая запись по высоте.</p>
    <div class="fields">
      <label>Основная частота, Гц<input type="number" step="any" min="20" max="5000" id="sampleHz" placeholder="Определить автоматически"></label>
      <label>Из входящих<select id="incoming">${opt('', uiText('Выберите WAV'))}${folder.wav_stems.map((s) => opt(s, s + '.wav')).join('')}</select></label>
    </div>
    <div class="row">${check('looped', uiText('Зациклить середину ноты'), sample?.looped)}
       ${sample ? uiText`<select id="regAction" aria-label="Импорт записи"><option value="add" ${registers.length >= 16 ? 'disabled' : ''}>Добавить регистр</option><option value="replace">Заменить все записи</option></select>` : ''}
    </div>
    <div class="row"><button id="listenWav" class="withText action" disabled>${icon('play', 14)}Слушать партию</button>
      <button id="stopWav" title="Остановить прослушивание" disabled>${icon('stop', 14)}</button><small id="wavReport">Выберите входящий WAV</small></div>
    <div class="actions"><button id="phraseInput" class="action">Ноты из WAV</button><button id="splitInput" class="action" title="Открыть запись или взять выбранный входящий WAV">Нарезать WAV</button><span class="spacer"></span><button id="attach" class="action" disabled>Применить входящий</button><button id="sample" class="primary">Открыть WAV</button></div>
    <hr><div class="row"><h3>Запрос агенту с ChatGPT Sound</h3><span class="spacer"></span><button class="action" id="wireOpen">${icon('duplex', 16)} Живой обмен по MCP</button></div>
    <p>Запрос остаётся на этом Mac. Агент с доступом к Sound может прочитать его через MCP и вернуть WAV. Потоковой связи с Sound нет.</p>
    <label>Описание звука<textarea id="brief" maxlength="500" placeholder="Например, прозрачная флейта с мягким началом">${esc(job?.description || '')}</textarea></label>
    <div class="fields">
    <label>Запросить<select id="soundTarget">${opt('tone', uiText('Один протяжный звук'), !job?.target || job.target === 'tone')}${opt('registers', uiText('Ноты в разных октавах'), job?.target === 'registers')}${opt('melody', uiText('Одноголосную мелодию'), job?.target === 'melody')}</select></label>
    <label>Опорная нота<select id="sampleStep">${opt(0, 'A4 · ' + fmt(p.reference_hz, 2) + uiText(' Гц'))}${[
      ...new Set(selNotes().map((n) => n.step)),
    ]
      .filter((s) => s && toHz(s) >= 20 && toHz(s) <= 5000)
      .slice(0, 32)
      .map((s) => opt(s, uiText('Шаг ') + signed(s) + ' · ' + fmt(toHz(s), 2) + uiText(' Гц'), s === job?.step))
      .join('')}</select></label></div>
    <small id="melodyHint" hidden>Длина берётся из выделения, петли или первых двух тактов. Полученную фразу можно разобрать кнопкой «Ноты из WAV».</small>
    <small id="registerHint" hidden>Попросим отдельные ноты одного инструмента с паузами. Затем выберите «Нарезать WAV» и проверьте высоту каждой записи.</small>
    <div class="actions"><button class="action" id="copyBrief">Скопировать для ChatGPT</button><span class="spacer"></span>${job ? uiText('<button class="action" id="cancelRequest">Убрать</button>') : ''}<button class="action" id="soundRequest">${job ? uiText('Обновить запрос') : uiText('Оставить запрос агенту')}</button></div>
    <small id="soundStatus" role="status">${job ? uiText('Есть запрос · дорожка ') + job.track + ' · v' + job.revision : uiText('В буфер попадут только описание и длительность')}</small>
    <small>Папка для WAV</small><pre>${esc(folder.directory)}</pre>
  </div>`,
    662,
  );
  $('#wireOpen').onclick = duplexPanel;
  if (sample)
    $('#mySoundWav').onclick = () => {
      close();
      presetPanel();
    };
  const params = () => ({
    revision: base,
    track,
    root_hz: $('#sampleHz').value ? +$('#sampleHz').value : null,
    looped: $('#looped').checked,
    append: $('#regAction')?.value === 'add',
  });
  const apply = async (method, extra) => {
    const args = { ...params(), ...extra };
    const r = await rpc(method, args);
    if (!r) return;
    close();
    applyState(r.state);
    toast(uiText('Регистр настроен · ') + fmt(r.report.root_hz, 2) + uiText(' Гц'));
    await rpc('playZone', { revision, track, index: Math.max(0, r.report.register_count - 1), after: true });
  };
  $('#sample').onclick = () => apply('sample', { format: 'wav' });
  $('#phraseInput').onclick = () => transcribePanel($('#incoming').value);
  $('#splitInput').onclick = () => registerPanel($('#incoming').value, params());
  const stop = () => rpc('off', { token: 9804 }).catch(fail);
  whenPanelCloses(stop);
  $('#incoming').onchange = (e) => {
    stop();
    $('#wavReport').textContent = '';
    $('#attach').disabled = $('#listenWav').disabled = !e.target.value;
  };
  $('#stopWav').onclick = stop;
  $('#listenWav').onclick = async () => {
    const { revision, ...wav } = params();
    const b = $('#listenWav'),
      text = $('#wavReport');
    $('#dialogError').hidden = true;
    b.disabled = true;
    text.textContent = uiText('Измеряю высоту…');
    try {
      const report = await rpc('soundPreview', {
        revision,
        wav: { ...wav, file: $('#incoming').value },
        from: selNotes()[0]?.start,
      });
      if (!$('#stopWav')) return;
      $('#stopWav').disabled = false;
      text.textContent =
        uiText('Опора ') +
        fmt(report.root_hz, 2) +
        uiText(' Гц · ') +
        (report.measured_hz ? uiText('измерено ') + fmt(report.measured_hz, 2) + uiText(' Гц') : uiText('ручная настройка'));
    } catch (e) {
      text.textContent = '';
      fail(e);
    } finally {
      b.disabled = false;
    }
  };
  $('#attach').onclick = () => apply('attach', { file: $('#incoming').value });
  if (sample) {
    const zone = () => +$('#regSelect').value;
    function showRegister() {
      const selected = registers[zone()],
        i = sorted.findIndex((s) => s.index === zone());
      const lo =
        i > 0 ? fmt(Math.sqrt(sorted[i - 1].root_hz * selected.root_hz), 1) + uiText(' Гц') : uiText('начала диапазона');
      const hi =
        i + 1 < sorted.length
          ? fmt(Math.sqrt(sorted[i + 1].root_hz * selected.root_hz), 1) + uiText(' Гц')
          : uiText('конца диапазона');
      $('#regRegion').textContent = uiText('От ') + lo + uiText(' до ') + hi + ' · ' + fmt(selected.frames / 48000, 2) + uiText(' с');
      $('#regHz').value = +selected.root_hz.toFixed(5);
      $('#regLoop').checked = selected.looped;
    }
    showRegister();
    $('#regSelect').onchange = showRegister;
    $('#regHear').onclick = () => rpc('playZone', { revision: base, track, index: zone() });
    $('#regRemove').onclick = async () => {
      const state = await rpc('sampleRemove', { revision: base, track, index: zone() });
      stop();
      applyState(state);
      await soundPanel();
    };
    $('#sampleTune').onclick = async () => {
      const index = zone();
      const state = await rpc('sampleTune', {
        revision: base,
        track,
        index,
        root_hz: +$('#regHz').value,
        looped: $('#regLoop').checked,
      });
      close();
      applyState(state);
      await rpc('playZone', { revision, track, index, after: true });
    };
  }
  if (job)
    $('#cancelRequest').onclick = async () => {
      await rpc('soundCancel');
      soundPanel();
    };
  $('#soundTarget').onchange = () => {
    const melody = $('#soundTarget').value === 'melody';
    $('#melodyHint').hidden = !melody;
    $('#registerHint').hidden = $('#soundTarget').value !== 'registers';
    $('#brief').placeholder = melody
      ? uiText('Например, короткая тема на флейте с неожиданным окончанием')
      : uiText('Например, прозрачная флейта с мягким началом');
  };
  $('#soundTarget').onchange();
  const jobParams = () => {
    const ns = selNotes(),
      target = $('#soundTarget').value;
    const range =
      target !== 'melody'
        ? {}
        : ns.length
          ? { from: ns[0].start, to: Math.max(...ns.map((n) => n.start + n.duration)) }
          : p.loop_on
            ? { from: p.loop_start, to: p.loop_end }
            : {};
    return {
      revision: base,
      track,
      target,
      ...range,
      step: +$('#sampleStep').value,
      description: $('#brief').value.trim(),
    };
  };
  $('#copyBrief').onclick = async () => {
    const btn = $('#copyBrief');
    $('#dialogError').hidden = true;
    const job = await rpc('soundPrompt', jobParams());
    if (!btn.isConnected) return;
    const request = job.brief.request;
    const text = uiText`Создай с помощью ChatGPT Sound оригинальный фрагмент длительностью ${request.seconds} с. Верни WAV для импорта в Lada.\n\n${request.caption.description}`;
    if (!(await rpc('copySetup', { text }))) return fail(uiText('Не удалось скопировать запрос'));
    if (btn.isConnected)
      $('#soundStatus').textContent = uiText('Скопировано. Вставьте в ChatGPT и сохраните полученный WAV.');
  };
  $('#soundRequest').onclick = async () => {
    await rpc('soundRequest', jobParams());
    close();
    toast(uiText('Запрос доступен агенту через sound_inbox'));
  };
}
let mcpClients = [];
function mcpAccessName(mode) {
  if(mode==='vst')return lab('VST3 · Open instruments','VST3 · Открытые синтезаторы');
  if(mode==='rift-review')return lab('Rift · Proposals only','Rift · Только предложения');
  if(mode==='rift')return lab('Rift · Apply and save','Rift · Применять и сохранять');
  if (mode === 'wave-review') return lab('Wave · Proposals only', 'Wave · Только предложения');
  if (mode === 'wave') return lab('Wave · Apply and save', 'Wave · Применять и сохранять');
  return mode === 'review' ? uiText('Только предложения') : uiText('Прямое редактирование');
}
function drawClients() {
  const target = $('#mcpConnections');
  if (!target) return;
  target.innerHTML = mcpClients.length
    ? mcpClients
        .map(
          (c) =>
            `<div><b>${esc(c.name)}</b><span>${mcpAccessName(c.mode)}</span></div>`,
        )
        .join('')
    : uiText('<small>К этой папке пока никто не подключён</small>');
}
function clientNotice(clients) {
  if (JSON.stringify(mcpClients) === JSON.stringify(clients)) return;
  mcpClients = clients;
  const btn = $('#mcp');
  btn.classList.toggle('connected', clients.length > 0);
  btn.title = clients.length
    ? uiText('Подключены по MCP · ') + clients.map((c) => c.name).join(', ')
    : uiText('Подключить агента по MCP');
  drawClients();
}
function connectMcp() {
  const draft = dialog.open ? $('#direction')?.value : undefined,
    setupRevision = revision;
  const shell = (s) => "'" + s.replaceAll("'", "'\\''") + "'";
  modal(
    uiText('Подключение MCP'),
    uiText`<div class="stack" id="mcpSetup">
    <div class="stack tight">
      <h3>Локальные клиенты</h3>
      <div id="mcpConnections" aria-live="polite"></div>
    </div>
    <div class="stack tight">
      <div class="row"><h3>Новое подключение</h3><select id="mcpAccess" aria-label="Режим нового подключения">
      ${['review','direct','rift-review','rift','wave-review','wave','vst'].map(mode => opt(mode, mcpAccessName(mode))).join('')}</select></div>
      <p id="mcpRights"></p>
    </div>
    <div class="stack tight">
      <div class="row">
        <button data-setup="codex" class="action">Codex CLI</button>
        <button data-setup="json" class="action">JSON</button>
        <button data-setup="task" class="action">Первое задание</button>
        <span class="spacer"></span>
        <button id="copySetup" class="action">${icon('copy', 14)}<span>Скопировать</span></button>
      </div>
      <pre id="mcpText" tabindex="0"></pre>
      <small id="mcpHow"></small>
    </div>
    <div class="row"><small id="mcpFolderNotice">Клиент видит активную мелодию и следующие проекты в этой папке. Настройки уже открытых подключений сохраняются.</small>
      <button id="mcpBack" class="big action">К заданию</button>
    </div>
  </div>`,
    674,
  );
  drawClients();
  const copy = $('#copySetup'),
    output = $('#mcpText'),
    access = $('#mcpAccess');
  let tab = 'codex',
    revert;
  function show() {
    clearTimeout(revert);
    const review = access.value.endsWith('review');
    const wave = access.value.startsWith('wave');
    const rift=access.value.startsWith('rift');
    const vst=access.value==='vst';
    const instrument=vst?'vst':rift?'rift':wave?'wave':'';
    const server=instrument?'lada-'+instrument:'lada';
    const args = vst?['mcp','--vst']:['mcp', ...(instrument ? ['--'+instrument] : []), ...(review ? ['--review-only'] : []), '--workspace', root];
    const config = { mcpServers: { [server]: { command: binary, args } } };
    const captions = {
      codex:
        uiText('Выполните команду в Терминале и запустите новую сессию Codex. Сам редактор не меняет настройки клиента.'),
      json: uiText('Добавьте lada в mcpServers вашего локального клиента с поддержкой stdio. Не затирайте остальные подключения. Затем запустите клиент заново.'),
      task: uiText('После подключения отправьте задание агенту. Для сравнения предложенных вариантов откройте MCP в редакторе.'),
    };
    const texts = {
      codex:
        'codex mcp add ' + server + ' -- ' +
        shell(binary) +
        ' mcp ' +
        (instrument ? '--'+instrument+' ' : '') +
        (review ? '--review-only ' : '') +
        '--workspace ' +
        shell(root),
      json: JSON.stringify(config, null, 2),
      task: uiText`Открой Lada через MCP. Прочитай studio, collaboration и score. Используй моё задание из collaboration, если оно есть. Иначе предложи два коротких ответа на мелодию в другой партии, сохранив ${gridName()}. В одном попробуй интервал около 11/9, в другом — плавный изгиб. Проверь оба через edit с dry_run=true, preview и piano_roll. Пришли оба draft_id через propose для сравнения. Оставь исходный проект без изменений.`,
    };
    $('#mcpRights').textContent = review
      ? uiText('Агент может слушать проект, загружать WAV во входящие и предлагать варианты. Вы решаете, какой вариант попадёт в партитуру.')
      : uiText('Агент может менять и откатывать партитуру, управлять воспроизведением, работать с WAV и сохранять файлы в папке проекта.');
    if (wave) {
      captions.json = lab(
        'Add lada-wave to mcpServers in your local stdio client and restart the client.',
        'Добавьте lada-wave в mcpServers локального клиента с поддержкой stdio и перезапустите его.',
      );
      texts.task = lab(
        'Use lada-wave. Read score, studio and collaboration. Design two sounds for the selected track using wave_search and wave_patch. Keep the notes and tuning intact. Audition each with wave_audition and compare the same phrase with preview if it has notes. Submit both draft IDs via propose for my review.',
        'Подключись к lada-wave. Прочитай score, studio и collaboration. Через wave_search и wave_patch подбери два тембра для выбранной дорожки. Сохрани ноты и строй. Прослушай оба с wave_audition. Если в партии есть ноты, сравни их на одном фрагменте через preview. Пришли оба draft_id через propose на мой выбор.',
      );
      $('#mcpRights').textContent = review
        ? lab('The agent can read the score, audition factory and saved Wave sounds and propose patches. You choose which one to apply.',
          'Агент может читать партитуру, слушать заводские и сохранённые звуки Wave и предлагать патчи. Вы выбираете звук для дорожки.')
        : lab('The agent can audition Wave patches, add copies to My sounds and replace track instruments. Notes and tuning stay intact.',
          'Агент может слушать тембры Wave, добавлять копии в «Мои звуки» и заменять инструменты дорожек. Ноты и строй сохраняются.');
    }
    if(rift){
      captions.json=lab('Add lada-rift to mcpServers in your local stdio client and restart it.',
          'Добавьте lada-rift в mcpServers локального клиента с поддержкой stdio и перезапустите его.');
      texts.task=lab('Use lada-rift. Read score, studio and collaboration. Find a scene with rift_search. Make a clear, close version and a wider alternative using rift_patch. If the track has notes, use rift_fit and preview, otherwise compare with rift_audition. Keep the notes and tuning intact. Propose both drafts and tell me what to listen for.',
        'Подключись к lada-rift. Прочитай score, studio и collaboration. Найди сцену через rift_search и сделай через rift_patch два варианта, близкий и объёмный. Если ноты уже есть, используй rift_fit и preview. Иначе сравни через rift_audition. Сохрани ноты и строй. Пришли оба draft_id через propose и объясни, что послушать.');
      $('#mcpRights').textContent=review?lab('The agent can listen, draw a timbre and propose Rift sounds. You choose which one to keep.','Агент может слушать проект, рисовать тембр и предлагать звуки Rift. Вы выбираете, какой оставить.')
        :lab('The agent can design, save and apply Rift sounds. Notes and tuning stay intact.','Агент может создавать, сохранять и применять звуки Rift. Ноты и строй сохраняются.');
    }
    $('#mcpFolderNotice').hidden=vst;
    if(vst){
      captions.json=lab('Add lada-vst to mcpServers and restart your local client. Then open MCP in a Lada instrument window.',
        'Добавьте lada-vst в mcpServers и перезапустите локальный клиент. Затем откройте MCP в окне синтезатора Lada.');
      texts.codex='codex mcp add lada-vst -- '+shell(binary)+' mcp --vst';
      texts.task=lab('Use lada-vst. Find my shared window with vst_list and capture its sound with vst_capture. If several windows are shared, ask for my code. Make two versions of the sound, one close and one spacious. Compare them on the same keys using vst_audition. Send both with vst_propose for me to choose.',
        'Используй lada-vst. Найди открытое для MCP окно через vst_list, если их несколько, спроси у меня код. Получи звук через vst_capture. Сделай две версии тембра, близкую и объёмную. Сравни их на одних клавишах через vst_audition и пришли обе через vst_propose на мой выбор.');
      $('#mcpRights').textContent=lab('In the Lada Wave or Rift VST3 window, click MCP and share that window. The agent can read its sound and suggest variations. Only you can apply a sound. The score stays private.',
          'В окне VST3 Lada Wave или Rift нажмите MCP и откройте доступ. Агент увидит тембр и сможет прислать варианты. Звук применяете только вы. Партитура остаётся закрытой.');
    }
    output.textContent = texts[tab];
    $('#mcpHow').textContent = captions[tab];
    copy.querySelector('span').textContent = uiText('Скопировать');
    for (const button of $$('[data-setup]')) {
      const active = button.dataset.setup === tab;
      button.classList.toggle('on', active);
      button.setAttribute('aria-pressed', String(active));
    }
  }
  $$('[data-setup]').forEach(
    (b) =>
      (b.onclick = () => {
        tab = b.dataset.setup;
        show();
      }),
  );
  access.onchange = show;
  copy.onclick = async () => {
    const text = output.textContent;
    try {
      const ok = await rpc('copySetup', { text });
      if (!copy.isConnected || output.textContent !== text) return;
      if (!ok) throw Error(uiText('Выделите текст и нажмите ⌘C'));
      copy.querySelector('span').textContent = uiText('Скопировано');
      clearTimeout(revert);
      revert = setTimeout(() => {
        if (copy.isConnected) copy.querySelector('span').textContent = uiText('Скопировать');
      }, 1500);
    } catch (e) {
      fail(e);
    }
  };
  $('#mcpBack').onclick = async () => {
    await mcpPanel();
    if (draft !== undefined && setupRevision === revision && $('#direction')) $('#direction').value = draft;
  };
  show();
}
function helpPanel() {
  const hotkeys = [
    [uiText('Найти команду, ноту, дорожку или такт'), '⌘K'],
    [uiText('Сравнить строи на слух'), '⌥B'],
    [uiText('Играть или приостановить'), uiText('Пробел')],
    [uiText('Остановить и в начало'), 'Enter'],
    [uiText('Запись с клавиатуры'), 'A'],
    [uiText('Карта темпа и изменения скорости'), '⌥T'],
    [uiText('Играть видимые ступени'), 'Z … /  ·  Q … P'],
    [uiText('Игровая клавиатура на 40 клавиш'), uiText('Слева от 1')],
    [uiText('Запись и ввод по шагам при открытой клавиатуре'), '⌥A  ·  ⌥D'],
    [uiText('Сменить октаву'), '[  ]'],
    [uiText('Рисовать, выделять, стирать, двигать сетку'), '1  2  3  4'],
    [uiText('Провести линию мелодии'), '5'],
    [uiText('Пошаговый ввод нот и аккордов'), 'D'],
    [uiText('Набрать фразу текстом'), '⌥I'],
    [uiText('Пауза при пошаговом вводе'), 'Backslash'],
    [uiText('Тип подписей клавиш'), uiText('Нажать «Шаг»')],
    [uiText('Добавить ступень в лад или убрать'), uiText('⌥ + клавиша сетки')],
    [uiText('Выделить рамкой'), uiText('Shift + протянуть')],
    [uiText('Выделить все ноты дорожки'), '⌘A'],
    [uiText('Параметры ноты'), uiText('Двойной щелчок')],
    [uiText('Копия при переносе'), uiText('⌥ + перетащить')],
    [uiText('Вырезать, копировать, вставить у курсора'), '⌘X  ⌘C  ⌘V'],
    [uiText('Дублировать следом'), '⌘D'],
    [uiText('Разделы и дорожки'), '⇧F'],
    [uiText('Подобрать второй голос'), '⇧H'],
    [uiText('Сравнить варианты мотива'), '⇧G'],
    [uiText('Переход между строями'), '⌥G'],
    [uiText('Сила, динамика, панорама'), '⇧A'],
    [uiText('Разделить ноты у курсора'), 'S'],
    [uiText('Объединить ноты одной высоты'), '⇧S'],
    [uiText('Сдвинуть на ряд или по сетке'), uiText('Стрелки')],
    [uiText('Октава или длина'), uiText('⇧ + стрелки')],
    [uiText('Кривые высоты, давления и яркости'), 'H'],
    [uiText('Фразировка, легато и динамика'), '⇧K'],
    [uiText('Настройка звучания инструмента'), '⇧T'],
    [uiText('Подобрать созвучия'), 'J'],
    [uiText('Проверить и настроить аккорд'), '⇧J'],
    [uiText('Отменить, повторить'), '⌘Z  ⇧⌘Z'],
    [uiText('Квантовать по сетке'), 'K'],
    [uiText('Сетка и клавиши · цветные метки'), '⌥F'],
    [uiText('Микшер и громкость в LUFS'), '⇧M'],
    [uiText('Раскрыть соседние ступени'), uiText('⇧ + клавиша слева')],
    [uiText('Свернуть сетку, показать другие партии'), 'F  G'],
    [uiText('Изменить высоту рядов'), uiText('⌥ + колесо')],
    [uiText('Масштаб по времени'), uiText('⌘ + колесо')],
    [uiText('Перемещаться во времени'), uiText('⇧ + колесо')],
    [uiText('Уместить ноты в окне'), '0'],
    [lab('Show the whole timeline', 'Показать весь проект по времени'), '⇧⌘0'],
    [lab('Collapse or expand tracks', 'Свернуть или развернуть дорожки'), '⌘B'],
    [uiText('Петля'), 'L'],
    [uiText('Сдвиг по ладу, шагам, центам и времени'), '⌥S'],
    [uiText('На одну ступень или один тик'), uiText('⌥ + стрелки')],
    [uiText('На один цент'), '⌥⇧ + ↑ / ↓'],
    [uiText('Выделение или партия соло'), uiText('⇧Пробел')],
    [uiText('Время фразы в миксе'), uiText('⌥⇧Пробел')],
    [uiText('Повтор соло до Esc'), '⌥L'],
    [uiText('Задать петлю по выделению'), '⇧L'],
    [uiText('Выбор инструмента'), '⇧I'],
    [uiText('Сохранить копию, открыть'), '⌘S  ⌘O'],
  ];
  modal(
    uiText('Работа с Lada'),
    uiText`<div class="stack"><p>Нажмите свободную ячейку, чтобы добавить ноту. Тяните за правый край для изменения длины. Правая кнопка стирает. Под нотами потяните за столбики силы. Щелчок на линейке ставит курсор, протягивание задаёт петлю.</p>
    <p>Ступень 0 — A4. Слева от сетки указаны шаг, ближайшая нота в 12-EDO и отклонение в центах. Октава занимает ровно ${p.edo} шагов. Цветная полоса отмечает тонику и опоры лада.</p>
    <div class="row"><button id="readGuide" class="action">Руководство с поиском</button><kbd>⌘F</kbd></div>
    <div class="sheet">${hotkeys.map(([text, key]) => `<div class="row"><span>${text}</span><kbd>${key}</kbd></div>`).join('')}</div>
    <p>Автосохранение ведётся в рабочей папке. Для переноса на другой Mac сохраните копию проекта с расширением .lada.</p>
    <pre>${esc(root)}</pre></div>`,
    600,
  );
  $('#readGuide').onclick = guidePanel;
}

let lastReview = '',
  comparing = false;
let reviewCursor = null;
function updateReviewCursor() {
  if (!reviewCursor) return;
  const { head, map, index } = reviewCursor;
  if (!head.isConnected) {
    reviewCursor = null;
    return;
  }
  const progress = (at - map.from) / (map.to - map.from);
  head.hidden =
    !dialog.open ||
    !playing ||
    !comparing ||
    !$('[data-listen="' + index + '"].on') ||
    progress < 0 ||
    progress > 1;
  if (!head.hidden)
    head.style.left =
      (100 * (map.axes.left + (map.axes.right - map.axes.left) * progress)) / map.axes.width + '%';
}
function reviewTuning({ edo, temperament }) {
  return tune.presets.find((t) => t.id === temperament)?.name || edo + ' EDO';
}
function pitchSummary(changes) {
  if (!changes?.count) return '';
  const cents = (n) => fmt(n, Math.abs(n) < 0.01 ? 4 : 2).replace(/0+$/, '').replace(/[.,]$/, '');
  if (changes.count > 3)
    return uiText('Наибольший сдвиг во фрагменте · ') + cents(changes.max_abs_cents) + ' ¢';
  return changes.notes
    .map((n) => {
      const peak = signed(cents(n.peak_delta_cents)) + ' ¢';
      const curved = n.peak_at > 0 || n.attack_delta_cents !== n.base_delta_cents;
      return '#' + n.id + ' ' + (curved ? uiText('пик ') : '') + peak;
    })
    .join(' · ');
}
function describeMap(m) {
  const d = m.changes_in_project;
  if (!d) return uiText('Оригинал · ') + m.notes_in_view + uiText(' нот во фрагменте');
  const differences = [];
  if (d.added) differences.push(uiText('добавлено ') + d.added);
  if (d.removed) differences.push(uiText('удалено ') + d.removed);
  if (d.modified) differences.push(uiText('изменено ') + d.modified);
  const shifts = pitchSummary(m.pitch_changes_in_view);
  if (shifts) differences.push(shifts);
  if (d.tuning)
    differences.push(uiText('строй ') + reviewTuning(m) + ' · A4 ' + fmt(m.reference_hz, 1) + uiText(' Гц'));
  if (d.scale) differences.push(uiText('лад'));
  if (d.time) differences.push(uiText('метр, темп или длина'));
  if (d.loop) differences.push(uiText('петля'));
  if (d.master) differences.push(uiText('общий микс'));
  if (d.title) differences.push(uiText('название проекта'));
  if (d.markers) differences.push(uiText('метки разделов'));
  for (const t of d.tracks) {
    const kinds = [];
    if (t.created) kinds.push(uiText('новая дорожка'));
    if (t.deleted) kinds.push(uiText('удалена дорожка'));
    if (t.patch) kinds.push(uiText('тембр'));
    if (t.mix) kinds.push(uiText('микс'));
    if (t.name_or_color) kinds.push(uiText('имя или цвет'));
    differences.push(kinds.join(', ') + ' #' + t.track);
  }
  if (d.outside_view) differences.push(uiText('вне фрагмента — ') + d.outside_view + uiText(' нот'));
  return differences.length ? differences.join(' · ') : uiText('Высоты и время сохранены');
}
async function mcpPanel(options) {
  const data = await rpc('review'),
    review = data.review,
    st = review.status;
  const ready = st === 'proposed',
    currentRev = revision,
    track = trackID,
    sel = selNotes();
  const decide = async (accepted) => {
    const d = await rpc('decide', {
      revision: review.revision,
      id: review.id,
      accepted,
      feedback: $('#feedback')?.value.trim() || '',
    });
    comparing = false;
    close();
    applyState(d);
    focusNotes(false);
    toast(accepted === null ? uiText('Запрос закрыт') : uiText('Вариант принят'));
  };
  const source = ready && review.takes[0]?.rift_track ? 'rift' : 'wave';
  const soundTrack=ready && review.takes[0]?.[source+'_track'];
  if (soundTrack && !options?.notes && review.takes.every(t=>t[source+'_track']===soundTrack)) {
    if (playing) await transport('pause');
    const bank = await rpc(source+'Review', { revision: review.revision, id: review.id, index: 0 });
    if (revision !== review.revision) return studioStale();
    return waveComparison(review, bank, decide);
  }
  const from = sel.length ? Math.min(...sel.map((n) => n.start)) : p.loop_start;
  const to = sel.length ? Math.max(...sel.map((n) => n.start + n.duration)) : p.loop_end;
  const waitingForTakes = st === 'requested';
  const versions = ready
    ? [{ name: uiText('Оригинал'), description: uiText('Текущая версия'), edo: p.edo, temperament: p.temperament }, ...review.takes]
    : [];
  const compare = ready
    ? uiText`<div id="reviewQuick" role="group" aria-label="Сравнить варианты">
      ${versions
        .map((v, i) => {
          const label = esc(uiText('Прослушать') + ' · ' + v.name);
          return `<button data-hear="${i - 1}" aria-keyshortcuts="${i + 1}" aria-label="${label}" title="${label}">
            <kbd>${i + 1}</kbd>${icon('play', 12)}<span>${esc(v.name)}</span></button>`;
        })
        .join('')}
    </div>`
    : `<h3>${waitingForTakes ? uiText('Ожидается ответ') : uiText('Локальная сессия')}</h3>`;
  const reviewBody = ready
    ? uiText`<div class="stack tight">
    <div class="row"><small>${timeAt(review.from)} — ${timeAt(review.to)} · v${review.revision}</small>
      ${check('reviewAll', uiText('Карта всего проекта'), false)}
      <button class="action" id="makeAssembly">${icon('layers', 14)}Собрать партию</button>
      <button class="action" id="stopCompare" aria-keyshortcuts="0">${icon('stop', 14)}Стоп <kbd>0</kbd></button></div>
    <div id="reviewFigure">
      <img id="reviewGraph" alt="Ноты варианта в центах относительно опоры оригинала">
      <i hidden id="reviewHead"></i>
    </div>
    <small id="reviewKey">Вверх — высота в центах, вправо — такты. Пунктир показывает прежние ноты, белый край — правки.</small>
    <div id="reviewDiff" aria-live="polite"></div>
    ${versions
      .map(
        (t, i) => uiText`
    <div class="take"><button class="action" data-listen="${i - 1}" title="Прослушать">${icon('play', 14)}</button>
    <div><h3>${esc(t.name)} · ${esc(reviewTuning(t))}</h3><small>${esc(t.description)}</small>${t.wav ? uiText`<small>WAV · ${esc(t.wav.instrument)} · ${fmt(t.wav.root_hz, 2)} Гц</small>` : ''}</div>
    <div class="row">
      ${t.rift_track!=null ? `<button type="button" class="action" data-wave-review="${i-1}" title="${lab('Play this sound in Rift before accepting','Сыграть на этом звуке в Rift до принятия')}">${icon('ribbon',14)}Rift</button>` : t.wave_track == null ? '' : `<button type="button" class="action" data-wave-review="${i - 1}" title="${lab('Play this sound in Wave before accepting', 'Сыграть на этом звуке в Wave до принятия')}">${icon('wave', 14)}Wave</button>`}
      <button class="action" data-inspect="${i - 1}">${icon('chart', 14)}Карта</button>
    </div>
    ${i ? uiText`<button class="primary" data-accept="${i - 1}">Принять</button>` : ''}</div>`,
      )
      .join('')}
    <label>Комментарий для агента<textarea id="feedback" maxlength="1200" placeholder="Что оставить, а что изменить"></textarea></label>
    <div class="row"><small>Принятие можно отменить через ⌘Z</small><button class="action" id="decline">Оставить оригинал</button></div>
    </div>`
    : uiText`<div class="stack">
    ${st === 'stale' ? uiText('<div class="message">После запроса партитура изменилась. Отправьте актуальный фрагмент.</div>') : ''}
    ${st === 'accepted' ? uiText('<div class="message">Принят вариант «') + esc(review.takes[review.accepted].name) + '»</div>' : ''}
    ${st === 'assembled' && review.assembly ? uiText('<div class="message">Собрана партия #') + esc(review.assembly.track) + uiText(' · участков из предложений ') + esc(review.assembly.spans.length) + '</div>' : ''}
    <p>${esc(current().name)} · ${timeAt(from)} — ${timeAt(to)} · ${sel.length ? uiText('выбрано нот ') + sel.length : uiText('область петли')}</p>
    <label>Пожелание для агента<textarea id="direction" maxlength="1200" placeholder="Предложи два варианта окончания с нейтральной терцией">${esc(waitingForTakes || st === 'stale' ? review.request : '')}</textarea></label>
    <small>Задание сохраняется здесь и доступно подключённым агентам. Через чат можно вручную обменяться текстом с ChatGPT без подключения MCP.</small>
    <div class="actions">${waitingForTakes ? uiText('<button id="decline">Снять запрос</button>') : ''}<button id="chOpen" class="action">${waitingForTakes ? uiText('Задание и ответ из чата') : uiText('Задание для чата')}</button><button id="ask" class="primary">${waitingForTakes ? uiText('Обновить запрос') : uiText('Оставить запрос')}</button></div></div>`;
  modal(
    ready ? uiText('Сравнить варианты') : uiText('Работа с агентом'),
    uiText`<div class="stack" id="agentBody">
    <div class="row">${compare}
    <button class="action" id="connectMcp">${icon('plug')}Подключение MCP</button></div>${ready ? '' : '<div id="mcpConnections" aria-live="polite"></div>'}${reviewBody}</div>`,
    ready ? 836 : 620,
  );
  drawClients();
  $('#connectMcp').onclick = () => {
    if (comparing) {
      transport('stop');
      comparing = false;
    }
    connectMcp();
  };
  if ($('#chOpen')) {
    const button = $('#chOpen'),
      field = $('#direction'),
      ask = $('#ask');
    const reuse = () => waitingForTakes && field.value.trim() === review.request.trim();
    field.oninput = () => {
      if (waitingForTakes) button.textContent = reuse() ? uiText('Задание и ответ из чата') : uiText('Обновить для чата');
    };
    async function publishRequest(forChat) {
      if (forChat && reuse()) return chatPanel(review);
      if (!field.value.trim()) {
        field.focus();
        return fail(uiText('Напишите, какую мелодию или варианты вы хотите получить'));
      }
      button.disabled = ask.disabled = true;
      try {
        const fresh = await rpc('guardedAsk', {
          expected: review.id,
          request: {
            revision: currentRev,
            track,
            from,
            to,
            selected: sel.map((n) => n.id),
            request: field.value.trim(),
          },
        });
        if (!button.isConnected || !dialog.open) return;
        if (forChat) return chatPanel(fresh);
        close();
        toast(uiText('Запрос доступен через collaboration'));
      } catch (e) {
        if (button.isConnected) {
          button.disabled = ask.disabled = false;
          fail(e);
        }
      }
    }
    ask.onclick = () => publishRequest(false);
    button.onclick = () => publishRequest(true);
  }
  if ($('#decline')) $('#decline').onclick = () => decide(null);
  if (ready) {
    $('#agentBody').dataset.reviewId = review.id;
    $('#makeAssembly').onclick = () => assemblyPanel(review, $('#feedback').value);
    const graph = $('#reviewGraph'),
      head = $('#reviewHead'),
      diff = $('#reviewDiff');
    let active = 0,
      request = 0,
      playback = 0;
    async function inspect(index) {
      active = index;
      const step = ++request;
      head.hidden = true;
      reviewCursor = null;
      const all = $('#reviewAll').checked;
      graph.style.opacity = '0.5';
      diff.textContent = uiText('Строю карту…');
      $$('[data-inspect]').forEach((b) => b.classList.toggle('on', +b.dataset.inspect === index));
      $$('[data-hear]').forEach((b) => b.setAttribute('aria-current', String(+b.dataset.hear === index)));
      const { map, png } = await rpc('reviewMap', {
        revision: review.revision,
        id: review.id,
        index: index < 0 ? null : index,
        all,
      });
      if (step !== request || !graph.isConnected) return;
      const drawn = index < 0 ? uiText('Оригинал') : review.takes[index].name;
      graph.src = 'data:image/png;base64,' + png;
      graph.style.opacity = '1';
      diff.textContent = drawn + '　' + describeMap(map);
      diff.dataset.index = index;
      reviewCursor = { head, map, index };
      updateReviewCursor();
    }
    $('#reviewAll').onchange = () => inspect(active);
    $$('[data-inspect]').forEach((b) => (b.onclick = () => inspect(+b.dataset.inspect)));
    $$('[data-hear]').forEach((b) => (b.onclick = () => $('[data-listen="' + b.dataset.hear + '"]').click()));
    inspect(0);
    $('#stopCompare').onclick = () => {
      playback++;
      transport('stop');
      comparing = false;
      $$('[data-listen]').forEach((e) => e.classList.remove('on'));
      head.hidden = true;
    };
    $$('[data-listen]').forEach(
      (b) =>
        (b.onclick = async () => {
          const pass = ++playback;
          comparing = true;
          await rpc('compare', { id: review.id, index: +b.dataset.listen < 0 ? null : +b.dataset.listen });
          if (pass !== playback || !dialog.open || !b.isConnected) return;
          $$('[data-listen]').forEach((e) => e.classList.toggle('on', e === b));
          if (active !== +b.dataset.listen) inspect(+b.dataset.listen);
        }),
    );
    $$('[data-wave-review]').forEach((b) => {
      b.onclick = async () => {
        if (b.disabled) return;
        b.disabled = true;
        try {
          if (comparing) {
            playback++;
            comparing = false;
            await transport('stop');
          }
          if (b.isConnected && dialog.open) await waveReview(review, +b.dataset.waveReview, b);
        } catch (e) {
          if (b.isConnected) fail(e);
        } finally {
          b.disabled = false;
        }
      };
    });
    $$('[data-accept]').forEach((b) => (b.onclick = () => decide(+b.dataset.accept)));
  }
}
dialog.addEventListener('keydown', (e) => {
  const keys = $('#reviewQuick') || $('#waveOffers');
  if (!keys || !dialog.open || e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
  if (e.target.matches('input,textarea,select') || e.isComposing) return;
  const digit = /^(?:Digit|Numpad)([0-5])$/.exec(e.code);
  if (!digit) return;
  const button = +digit[1] === 0 ? $('#stopCompare') : keys.querySelectorAll('[data-hear]')[+digit[1] - 1];
  if (!button) return;
  e.preventDefault();
  e.stopPropagation();
  if (!e.repeat) button.click();
});

function reviewNotice(id) {
  if (id === lastReview) return;
  lastReview = id;
  on('#mcp', !!id);
  if (id) {
    if ($('#agentBody') && dialog.open) mcpPanel();
    else toast(uiText('MCP · есть варианты для сравнения'));
  }
}
dialog.addEventListener('close', () => {
  if (!dialog.open) reviewCursor = null;
  if (comparing) {
    transport('stop');
    comparing = false;
  }
});

async function midiPanel() {
  const cfg = await rpc('midiDevices');
  form(
    uiText('MIDI-клавиатура'),
    uiText`<div class="fields">
    <label>Вход CoreMIDI<select id="midiSource">${opt(0, uiText('Отключён'), !cfg.selected)}${cfg.devices.map((d) => opt(d.id, d.name, d.id === cfg.selected)).join('')}</select></label>
    <label>Каналы<select id="midiRouting">
    ${opt('midi', uiText('Обычный MIDI · без канала 10'), midiRouting === 'midi')}
    ${opt('lower', uiText('MPE · общий канал 1, ноты 2–16'), midiRouting === 'lower')}
    ${opt('upper', uiText('MPE · общий канал 16, ноты 1–15'), midiRouting === 'upper')}</select></label></div>
    ${cfg.devices.length ? '' : uiText('<p>Источников пока нет. Подключите устройство и откройте это окно снова.</p>')}
    <div class="fields">
    <label>Раскладка<select id="midiMode">
    ${opt('steps', uiText('Клавиша на каждую ступень EDO'), midiMode === 'steps')}
    ${opt('octave', uiText('По ладу · октава C–C'), midiMode === 'octave')}
    ${opt('near', uiText('Ближайшая ступень к ноте 12-EDO'), midiMode === 'near')}
    ${opt('hz', uiText('Точная высота MIDI · A4 = 440 Гц'), midiMode === 'hz')}
    ${p.scale.length ? opt('scale', uiText('Только ступени лада'), midiMode === 'scale') : ''}</select></label>
    <div id="midiLimits">${num('midiOct', uiText('Сдвиг в октавах'), midiOctave, -4, 4)}
    ${num('midiRange', uiText('Pitch Bend, ± полутонов'), midiRange, 1, midiRouting === 'midi' ? 12 : 96)}</div></div>
    <small id="midiHint"></small>
    <small>Записываются сила, длительность с педалью, высота до ±1200 ¢ внутри ноты, давление канала и яркость CC74. Клавиша H открывает кривые. При перезапуске вход выключен.</small>`,
    async () => {
      releaseKeys(false);
      await rpc('midiConnect', { id: +$('#midiSource').value });
      clearMidiState();
      midiRouting = $('#midiRouting').value;
      midiMode = $('#midiMode').value;
      midiOctave = +$('#midiOct').value;
      midiRange = +$('#midiRange').value;
    },
    640,
  );
  const routing = $('#midiRouting'),
    range = $('#midiRange'),
    mode = $('#midiMode'),
    showOctave = octavePanel($('#midiHint'), $('#midiOct'));
  const explain = () => {
    showOctave(mode.value === 'octave');
    const basis =
      mode.value === 'octave'
        ? octaveHint()
        : mode.value === 'hz'
          ? uiText('Высота при нажатии сохраняется с поправкой в центах, включая начальный изгиб.')
          : mode.value === 'scale'
            ? uiText('Клавиша 69 играет тонику лада.')
            : uiText('Клавиша 69 играет A4 проекта.');
    $('#midiHint').textContent =
      basis +
      (routing.value === 'midi'
        ? ''
        : uiText(' В MPE укажите диапазон на ноту как на устройстве. Общий канал использует ±2 полутона.'));
  };
  let wasMpe = routing.value !== 'midi';
  routing.onchange = () => {
    const mpe = routing.value !== 'midi';
    range.max = mpe ? 96 : 12;
    if (mpe !== wasMpe) {
      range.value = mpe ? 48 : 2;
      if (mode.value !== 'octave') mode.value = mpe ? 'hz' : 'steps';
    }
    wasMpe = mpe;
    explain();
  };
  mode.onchange = explain;
  explain();
}

async function etudePanel() {
  const examples = await rpc('etudes'),
    base = revision;
  let timer;
  modal(
    uiText('Этюды для 20 строев'),
    uiText`<div class="stack">
    <p>Послушайте четыре такта в исходном строе и с округлением до 12-EDO. В первом такте звучит указанный интервал от опоры A, иногда в соседней октаве.</p>
    <div class="row"><small id="exampleHint">Выберите вариант для сравнения</small>
    <button class="withText action" id="exampleStop">${icon('stop', 13)}Стоп</button></div>
    <div class="etudes">${examples
      .map(
        (e) => uiText`<div class="example">
      <b>${e.edo} EDO</b><div><h3>${esc(e.title)}</h3><small>${e.bpm} BPM · ${e.meter}/4 · ${esc(bank[e.patch - 1].family)}</small></div>
      <div><b>${e.ratio} · ${e.step} ст.</b><small>${fmt(e.error, 2)} ¢</small></div>
      <button class="withText action" title="Оригинал · ${e.edo} EDO" data-etude="${e.edo}">${icon('play', 13)}${e.edo}</button>
      <button class="withText action" title="Округлить до 12 EDO" data-etude="${e.edo}" data-compare>${icon('play', 13)}12</button>
      <button data-load-study="${e.edo}">Открыть${icon('right', 13)}</button>
    </div>`,
      )
      .join('')}</div>
    <small>При открытии этюд займёт место текущего проекта. Действие можно отменить через ⌘Z.</small>
  </div>`,
    780,
  );
  function reset() {
    $$('[data-etude]').forEach((x) => x.classList.remove('on'));
    if ($('#exampleHint')) $('#exampleHint').textContent = uiText('Выберите вариант для сравнения');
    clearTimeout(timer);
  }
  function stop() {
    reset();
    rpc('off', { token: 9805 }).catch(fail);
  }
  whenPanelCloses(stop);
  $('#exampleStop').onclick = stop;
  $$('[data-etude]').forEach(
    (b) =>
      (b.onclick = async () => {
        if (b.classList.contains('on')) return stop();
        if (playing) await transport('pause');
        const edo = +b.dataset.etude,
          compare = b.hasAttribute('data-compare');
        reset();
        const r = await rpc('hearEtude', { edo, compare });
        if (!b.isConnected) return;
        b.classList.add('on');
        $('#exampleHint').textContent =
          examples.find((e) => e.edo === edo).title + ' · ' + (compare ? 12 : edo) + ' EDO';
        timer = setTimeout(reset, r.seconds * 1000);
      }),
  );
  $$('[data-load-study]').forEach(
    (b) =>
      (b.onclick = () => {
        if (base !== revision) return fail(uiText('Версия изменилась. Откройте список этюдов заново'));
        close();
        replaceProject('etude', { edo: +b.dataset.loadStudy });
      }),
  );
}
