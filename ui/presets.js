// Save only a voice, including the complete multisample set. A project
// using it owns a snapshot. Later changes to the shelf leave the song alone.
async function presetPanel() {
  if (armed) finishRecord();
  await queue;
  if (playing) await transport('pause');
  const source = current(),
    base = revision,
    track = source.id,
    selection = selNotes(),
    note = selection[0];
  const loop =
    p.loop_on && source.notes.some((n) => n.start < p.loop_end && n.start + n.duration > p.loop_start);
  const from = note?.start ?? (loop ? p.loop_start : (source.notes[0]?.start ?? 0));
  const to = note
    ? Math.max(...selection.map((n) => n.start + n.duration))
    : loop
      ? p.loop_end
      : Math.min(tickTotal(), from + 4 * p.beats_per_bar * ppq);
  const args = { revision: base, track };
  const pageSize = 100;
  const get = (hidden, query, offset) => rpc('presetList', { revision: base, hidden, query, offset });
  let catalog = await get(false, '', 0);
  if (revision !== base) return fail(uiText('Проект изменился, откройте инструменты заново'));
  let file = null,
    tab = catalog.total ? 'saved' : 'track',
    offset = 0,
    total = 0;
  let items = [],
    choice = -1,
    request = 0,
    monitor = 0,
    report = '',
    timeout,
    searchTimer;
  const currentDetails = catalog.tracks.find((row) => row.track === track).voice;
  if (dialog.open) close();
  modal(
    uiText('Мои инструменты'),
    uiText`
  <div id="psSheet" class="stack">
    <div class="row psHere">
       <div><small>На дорожке · ${esc(source.name)}</small><b>${esc(currentDetails.name)}</b></div>
       <button class="action" id="psCapture">Сохранить текущий</button>
    </div>
    <div id="psSaveForm" hidden>
      <label>Имя инструмента<input id="psName" maxlength="96" required autocomplete="off"></label>
      <label>Метки для поиска<input id="psTags" maxlength="120" placeholder="Например, соло флейта воздух"></label>
      <button id="psDismiss" class="action">Отмена</button>
      <button id="psStore" class="primary">Сохранить</button>
    </div>
    <div class="row" id="psTabs">
      <button data-ps-tab="saved">Мои</button>
      <button data-ps-tab="track">Дорожки</button>
      <button data-ps-tab="file" title="Открыть файл .lada и взять только его инструмент">Из файла…</button>
      <button data-ps-tab="hidden">Архив</button>
      <span class="spacer"></span>
      <input type="search" id="psSearch" aria-label="Поиск по инструментам" autocomplete="off" placeholder="Имя, метка или тембр">
    </div>
    <div id="psBrowser">
      <div id="psRows" role="group" aria-label="Выбрать тембр"></div>
      <div id="psDetail"></div>
    </div>
    <div class="row psNote">
       <small id="psSummary" role="status"></small><span class="spacer"></span>
       <button id="psPrev" class="action">Назад</button>
       <button id="psNext" class="action">Дальше</button>
    </div>
    <div class="actions">
      <button class="action" id="psLibrary">Банк тембров</button>
      <span class="spacer"></span>
      <select id="psMode" aria-label="Режим прослушивания">
        ${opt('note', note ? uiText('Первая нота') : uiText('Нота A4'))}
        <option value="track" ${source.notes.length ? '' : 'disabled'}>Партия соло</option>
        <option value="mix" ${source.notes.length ? '' : 'disabled'}>В миксе</option>
      </select>
      <button class="action withText" id="psBefore">${icon('play', 14)}Текущий</button>
      <button class="action withText" id="psAfter">${icon('play', 14)}Выбранный</button>
      <button id="psStop" title="Остановить звук" aria-label="Остановить звук">${icon('stop', 14)}</button>
      <button class="primary" id="psApply">Выбрать</button>
    </div>
  </div>`,
    830,
  );
  const el = (id) => $('#ps' + id),
    sheet = el('Sheet'),
    search = el('Search');
  const active = () => dialog.open && sheet.isConnected;
  const voiceLabel = (i) =>
    i.info.source==='wave'?'Lada Wave':i.info.source==='external'?'VST3 / AU':i.info.source === 'wav'
      ? uiText`WAV · ${i.info.registers} рег.`
      : i.info.source === 'sine'
        ? uiText('Синус')
        : i.info.source === 'acoustic'
          ? uiText`VSCO · ${i.info.registers} рег.`
          : `№ ${i.info.instrument} · ${bank[i.info.instrument - 1].family}`;
  const tabs = () => $$('[data-ps-tab]');
  const check = () => {
    if (base !== revision) throw Error(uiText('Партитура обновлена. Откройте «Мои инструменты» заново.'));
    $('#dialogError').hidden = true;
  };
  function mark(which = '') {
    if (!active()) return;
    for (const id of ['Before', 'After']) {
      on('#ps' + id, id === which);
      el(id).setAttribute('aria-pressed', String(id === which));
    }
  }
  function stop() {
    ++monitor;
    clearTimeout(timeout);
    mark();
    rpc('off', { token: 9806 }).catch(fail);
  }
  whenPanelCloses(() => {
    ++request;
    stop();
    clearTimeout(searchTimer);
    if (file) rpc('partClose', { id: file.id }).catch(fail);
  });
  async function hear(before = false) {
    check();
    const item = items[choice];
    if (!before && (!item || item.archived || item.info.ready === false)) return;
    const token = ++monitor;
    if (playing) await transport('pause');
    if (!active() || monitor !== token) return;
    const data = await rpc('tryPatch', {
      ...args,
      mode: el('Mode').value,
      from,
      to,
      voice: before ? undefined : item.voice,
      step: note?.step ?? 0,
      fine: note?.fine ?? 0,
      velocity: note?.velocity ?? 104,
      bend: note?.bend ?? [],
      modulation: note?.modulation,
      seconds: 1.2,
    });
    if (!active() || monitor !== token) return;
    clearTimeout(timeout);
    mark(before ? 'Before' : 'After');
    timeout = setTimeout(() => mark(), data.seconds * 1000);
  }
  function choose(i, scroll = true) {
    if (!active()) return;
    choice = i;
    const item = items[i],
      detail = el('Detail');
    for (const b of $$('[data-ps-row]')) {
      const on = +b.dataset.psRow === i;
      b.setAttribute('aria-pressed', String(on));
      if (on && scroll) b.scrollIntoView({ block: 'nearest' });
    }
    const canPick = item && !item.archived && item.info.ready !== false;
    el('After').disabled = !canPick;
    el('Apply').disabled = !canPick || (item.voice.kind === 'track' && item.voice.track === track);
    if (!item) {
      detail.innerHTML = `<h3>${tab === 'hidden' ? uiText('Архив') : uiText('Мои инструменты')}</h3>
        <p>${tab === 'hidden' ? uiText('Убранные тембры можно восстановить здесь.') : uiText('Сохраните тембр дорожки вместе с его настройками и записями. Двойной щелчок по строке переносит звук на текущую дорожку.')}</p>`;
      return;
    }
    const info = item.info,
      tone = info.tone,
      pcm = info.source === 'wav',
      synth = info.source === 'synth';
    const roots = [...info.roots_hz].sort((a, b) => a - b);
    const controls = [
      [uiText('Яркость'), signed(tone.brightness), tone.brightness / 200 + 0.5],
      [uiText('Атака'), tone.attack + '%', tone.attack / 400],
      [uiText('Затухание'), tone.release + '%', tone.release / 400],
      [uiText('Вибрато'), tone.vibrato + '%', tone.vibrato / 200],
      [uiText('К сетке'), tone.partial_tuning + '%', tone.partial_tuning / 100],
    ].slice(0, synth ? 5 : 3);
    const instruments = pcm
      ? `<div class="psRoots">${roots.map((hz) => `<span>${fmt(hz, 2)}</span>`).join('')}</div>`
      : `<div class="psTone">${controls.map(([n, v, k]) => `<span>${n}</span><div><i style="width:${100 * k}%"></i></div><b>${v}</b>`).join('')}</div>`;
    detail.innerHTML = `<div class="psHead"><h3>${esc(info.name)}</h3>
      <small>${esc(pcm ? uiText('Опорные частоты, Гц') : info.source === 'sine' ? uiText('Чистый синус') : info.base)}</small></div>
      ${instruments}
      <small class="psLabels">${esc(info.tags || item.extra || '')}</small>
      ${info.ready === false ? uiText('<small>Часть записей недоступна.</small>') : ''}
      <div class="psActions">
       ${
         item.archived
           ? uiText('<button id="psRevive" class="action">Восстановить</button>')
           : item.voice.kind === 'saved'
             ? uiText`<button id="psPack" class="action" title="Сохранить только инструмент, без нот" ${canPick ? '' : 'disabled'}>В файл .lada</button>
            <button id="psHide" class="action">В архив</button>`
             : uiText('<button id="psKeep" class="action">Сохранить в «Мои»</button>')
       }
      </div>`;
    if (el('Keep')) el('Keep').onclick = () => openForm(item);
    const hide = el('Hide') || el('Revive');
    if (hide)
      hide.onclick = async () => {
        check();
        stop();
        hide.disabled = true;
        try {
          await rpc('presetArchive', { ...args, id: item.voice.id, hide: !item.archived });
          if (!active()) return;
          report = item.archived ? uiText('Восстановлено в «Мои»') : uiText('Перемещено в архив');
          await refresh();
        } finally {
          hide.disabled = false;
        }
      };
    if(el('Pack')&&['wave','rift'].includes(info.source)){
      const exportButton=el('Pack').cloneNode();
      exportButton.id='psVst';
      exportButton.title=lab('Save a .ladasynth sound for the plug-in','Сохранить звук .ladasynth для плагина');
      exportButton.textContent='VST3…';
      el('Pack').after(exportButton);
    }
    for (const [button,format] of [[el('Pack'),'lada'],[el('Vst'),'ladasynth']])
      if(button)button.onclick = async () => {
        check();
        const out = await rpc('save', {
          ...args,
          preset: item.voice.id,
          title: info.name.replace(/[\\/:]/g, '-'),
          format,
        });
        if (out && active()) el('Summary').textContent = uiText('Инструмент сохранён без нот · ') + out.path;
      };
  }
  const saved = (item) => ({
    info: item,
    voice: { kind: 'saved', id: item.preset },
    archived: tab === 'hidden',
  });
  async function refresh(id) {
    if (!active()) return;
    const serial = ++request,
      q = search.value.toLowerCase().trim();
    const scroller = el('Rows');
    let skipped = 0;
    if (tab === 'track' || tab === 'file') {
      const input = tab === 'file' ? file.tracks : catalog.tracks;
      items = input
        .map((t) => ({
          info: t.voice,
          extra: t.name,
          voice:
            tab === 'file' ? { kind: 'file', id: file.id, track: t.id } : { kind: 'track', track: t.track },
        }))
        .filter((i) =>
          q
            .split(/\s+/)
            .every((word) => (i.extra + ' ' + i.info.name + ' ' + i.info.base).toLowerCase().includes(word)),
        );
      total = items.length;
    } else {
      const data = await get(tab === 'hidden', q, offset);
      if (!active() || serial !== request) return;
      if (offset && offset >= data.total) {
        offset = Math.max(0, offset - pageSize);
        return refresh(id);
      }
      items = data.instruments.map(saved);
      skipped = data.unreadable;
      total = data.total;
    }
    const n = items.findIndex((i) =>
      id ? i.voice.id === id : i.voice.kind === 'track' && i.voice.track === track,
    );
    scroller.innerHTML =
      items
        .map(
          (i, k) => `<button data-ps-row="${k}">
        ${bars(i.info.instrument, 24)}<span><b>${esc(i.info.name)}</b><small>${esc(i.extra || i.info.tags || voiceLabel(i))}</small></span>
        <small>${esc(i.info.ready === false ? uiText('Нет WAV') : i.extra || i.info.tags ? voiceLabel(i) : i.info.source === 'synth' ? uiText('Синтез') : '')}</small>
      </button>`,
        )
        .join('') ||
      `<p>${q ? uiText('Совпадений нет') : tab === 'hidden' ? uiText('В архиве пока пусто') : uiText('Сохранённых инструментов пока нет')}</p>`;
    el('Prev').hidden = !offset;
    el('Next').hidden = offset + items.length >= total;
    const section = tab === 'file' ? file.title + '   ·   ' : tab === 'track' ? uiText('Из этой мелодии   ·   ') : '';
    el('Summary').textContent =
      (report ? report + '   ·   ' : '') +
      section +
      (total > pageSize ? uiText`${offset + 1}–${offset + items.length} из ${total}` : uiText('Тембров ') + total) +
      (skipped ? uiText('   ·   Пропущено ') + skipped : '');
    report = '';
    scroller.scrollTop = 0;
    choose(n < 0 ? (items.length ? 0 : -1) : n, true);
  }
  function switchTab(next, id) {
    if (!active()) return;
    clearTimeout(searchTimer);
    stop();
    tab = next;
    for (const button of tabs()) {
      button.classList.toggle('on', button.dataset.psTab === tab);
      button.setAttribute('aria-pressed', String(button.dataset.psTab === tab));
    }
    offset = 0;
    search.value = '';
    el('SaveForm').hidden = true;
    return refresh(id);
  }
  el('Tabs').onclick = async (e) => {
    const button = e.target.closest('[data-ps-tab]');
    if (!button) return;
    check();
    const next = button.dataset.psTab;
    if (next === 'file') {
      const src = await rpc('partFile', { format: 'lada', sound:true });
      if (!src) return;
      if (!active()) return rpc('partClose', { id: src.id });
      file = src;
    }
    return switchTab(next);
  };
  let saving;
  function openForm(item) {
    check();
    saving = item.voice;
    el('Name').value = item.info.name;
    el('Tags').value = item.info.tags;
    el('SaveForm').hidden = false;
    el('Name').focus();
    el('Name').select();
  }
  el('Capture').onclick = () => openForm({ info: currentDetails, voice: { kind: 'track', track } });
  el('Dismiss').onclick = () => {
    el('SaveForm').hidden = true;
  };
  el('Store').onclick = async () => {
    check();
    const name = el('Name').value.trim(),
      tags = el('Tags').value.trim(),
      b = el('Store');
    if (!name) return fail(uiText('Укажите имя инструмента'));
    if (b.disabled) return;
    b.disabled = true;
    try {
      const result = await rpc('presetSave', { ...args, voice: saving, name, tags });
      if (!active()) return;
      report = uiText('Сохранено в «Мои»');
      await switchTab('saved', result.preset);
    } finally {
      b.disabled = false;
    }
  };
  el('SaveForm').onkeydown = (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      el('Store').click();
    }
  };
  el('Prev').onclick = () => {
    offset = Math.max(0, offset - pageSize);
    return refresh();
  };
  el('Next').onclick = () => {
    offset += pageSize;
    return refresh();
  };
  el('Before').onclick = () => hear(true);
  el('After').onclick = () => hear();
  el('Mode').onchange = () => hear(!items[choice] || tab === 'hidden');
  el('Stop').onclick = stop;
  el('Apply').onclick = async () => {
    check();
    const item = items[choice],
      b = el('Apply');
    if (!item || b.disabled) return;
    b.disabled = true;
    try {
      const data = await rpc('presetApply', { ...args, voice: item.voice });
      if (active()) close();
      applyState(data);
      toast(uiText('Выбран инструмент · ') + item.info.name);
    } finally {
      b.disabled = false;
    }
  };
  el('Library').onclick = () => {
    stop();
    close();
    instrumentPanel();
  };
  el('Rows').onclick = (e) => {
    const row = e.target.closest('[data-ps-row]');
    if (!row) return;
    choose(+row.dataset.psRow, false);
    if (e.detail === 2) el('Apply').click();
    else hear();
  };
  search.oninput = () => {
    request++;
    clearTimeout(searchTimer);
    offset = 0;
    searchTimer = setTimeout(() => refresh().catch(fail), 100);
  };
  search.onkeydown = (e) => {
    if (!items.length || !['ArrowDown', 'ArrowUp', 'Enter'].includes(e.key)) return;
    e.preventDefault();
    if (e.key === 'Enter') return el('Apply').click();
    choose(mod(choice + (e.key === 'ArrowDown' ? 1 : -1), items.length));
    hear();
  };
  await switchTab(tab);
  if (active()) search.focus();
}
