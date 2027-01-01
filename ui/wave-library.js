// Share the workspace's My Instruments store with Wave. Plug-in sessions
// are private. Offer a sound for either plug-in and the classic .lada bundle.
const waveMineLabel = () => (window.LADA_VST ? lab('Session', 'Сессия') : lab('My sounds', 'Мои звуки'));
function waveSaveControls() {
  const title = lab('Save sound', 'Сохранить звук');
  return `<button type="button" class="action" id="waveSave" aria-haspopup="dialog">${icon('save', 15)}${title}</button>
    <dialog id="waveSaveAs" aria-labelledby="waveSaveTitle"><form id="waveSaveForm">
      <header><strong id="waveSaveTitle">${title}</strong>
      <button type="button" id="waveSaveClose" class="icon" aria-label="${lab('Cancel', 'Отмена')}">${icon('close', 16)}</button></header>
      <label>${lab('Sound name', 'Имя звука')}<input id="waveSaveName" required maxlength="96" autocomplete="off" spellcheck="false"></label>
      <label>${lab('Library tags · optional', 'Метки в библиотеке · по желанию')}<input id="waveSaveTags" maxlength="120" autocomplete="off" spellcheck="false" placeholder="${lab('soft keys, glass', 'клавиши, стекло')}"></label>
      <p>${
        window.LADA_VST
          ? lab(
              'A session copy lasts until this plug-in instance closes. Export a file to keep the patch.',
              'Копия в сессии доступна, пока открыт этот экземпляр плагина. Чтобы сохранить звук надолго, экспортируйте файл.',
            )
          : lab(
              'Saves a new copy in My sounds and My Instruments. The track stays unchanged.',
              'Новая копия появится в «Моих звуках» и «Моих инструментах». Звук дорожки останется прежним.',
            )
      }</p>
      <div id="waveSaveMessage" role="alert" hidden></div>
      <footer>
        <button id="waveExport" type="button" class="action" title="${lab('Export a one-track project without notes', 'Проект с одним инструментом без нот')}">.lada…</button>
        <button id="wavePlugin" type="button" class="action" title="${lab('Save a .ladasynth file for the VST3. Keeps the target instrument’s tuning and level.', 'Файл .ladasynth для VST3. Строй и громкость при загрузке сохраняются.')}">${icon('export', 15)}VST3…</button>
        <button id="waveCopy" type="submit" class="primary">${window.LADA_VST ? lab('Keep in session', 'В сессию') : lab('Save copy', 'Сохранить копию')}</button>
      </footer>
    </form></dialog>`;
}
function waveLibraryTabs(proposals) {
  return `<div class="waveSources" role="group" aria-label="${lab('Browse sounds', 'Библиотека звуков')}">
    ${proposals ? '<button id="waveProposals" aria-pressed="false">MCP</button>' : ''}
    <button id="waveFactory" aria-pressed="true">${lab('Factory', 'Заводские')}</button>
    <button id="waveMine" aria-pressed="false">${waveMineLabel()}</button>
    </div>`;
}
function waveLibrary(
  { rev, data, proposals, rift = false, device = false },
  groups,
  drawNames,
  stars,
  currentEdit,
  select,
  related,
) {
  const kind = rift ? 'rift' : 'wave';
  const root = $(rift ? '#riftDesk' : '#waveDesk'),
    list = $('#waveResults'),
    find = $('#waveFind'),
    group = $('#waveGroup'),
    factory = $('#waveFactory'),
    mine = $('#waveMine'),
    agent = $('#waveProposals'),
    open = $('#waveOpenSound'),
    vault = $('#waveVault'),
    savePanel = $('#waveSaveAs'),
    copy = $('#waveCopy'),
    write = $('#waveExport'),
    vst = $('#wavePlugin'),
    field = $('#waveSaveName'),
    { presets, shapes } = data;
  const ratio = (v) =>
    v.group === 'interval' ? data.intervals.find(([, cents]) => cents === v.patch.tune)?.[0] : '';
  const active = () => root.isConnected && dialog.open;
  const mineCode = (id) => 'saved-' + id;
  const cached = new Map(presets.map((v) => [v.id, v]));
  for (const v of proposals || []) cached.set(v.id, v);
  let mode = 'factory',
    visible = [],
    favoritesOnly = false,
    archived = false,
    source = [],
    total = 0,
    lookup = 0,
    request = 0,
    delay,
    fileIndex = 0;
  let activeId;
  function highlight(id = activeId) {
    activeId = id;
    for (const b of list.querySelectorAll('[data-voice]')) {
      const selected = String(id) === b.dataset.voice;
      b.classList.toggle('on', selected);
      b.setAttribute('aria-pressed', String(selected));
      b.tabIndex = selected ? 0 : -1;
    }
    const selected = list.querySelector('.on');
    if (selected) {
      selected.scrollIntoView({ block: 'nearest' });
      if (list.contains(document.activeElement)) selected.focus({ preventScroll: true });
    } else {
      const first = list.querySelector('[data-voice]');
      if (first) first.tabIndex = 0;
    }
  }
  function entry(v) {
    if (mode === 'agent') {
      const label = v.take + ' · ' + v.name;
      return `<div class="waveEntry"><button data-voice="${esc(v.id)}" title="${esc(label)}" aria-label="${esc(label)}"><span>${esc(v.take)}</span><small>${esc(v.name)}</small></button></div>`;
    }
    const personal = mode !== 'factory';
    const subtitle = personal ? v.track || v.tags || '' : ratio(v) || groups[v.group];
    const tooltip = [v.name, subtitle, v.origin, personal ? '' : v.id].filter(Boolean).join(' · ');
    // Keep variant names distinguishable even with the long Russian group
    // names. The group is still in the tooltip and can be searched.
    const compact =
      !personal && (rift || v.name.includes(' · ') || v.name.length + (subtitle?.length || 0) > 20);
    const starLabel = lab('Favorite', 'Избранное');
    const action = lab('Move to archive', 'Убрать в архив') + ' · ' + v.name;
    const restore = lab('Restore', 'Вернуть') + ' · ' + v.name;
    if (archived)
      return `<div class="waveEntry"><button data-restore="${v.saved_id}" aria-label="${esc(restore)}" title="${esc(restore)}"><span>${esc(v.name)}</span>${icon('undo', 16)}</button></div>`;
    return `<div class="waveEntry">
      <button data-voice="${v.id}" title="${esc(tooltip)}">${rift && !personal ? riftThumbnail(v) : ''}<span>${esc(v.name)}</span>${compact ? '' : `<small>${esc(subtitle)}</small>`}</button>
      ${mode === 'mine' ? `<button data-archive="${v.saved_id}" aria-label="${esc(action)}" title="${esc(action)}">${icon('archive', 16)}</button>` : ''}
      ${personal ? '' : `<button data-star="${v.id}" tabindex="-1" aria-pressed="${stars.has(v.id)}" aria-keyshortcuts="F" title="${starLabel} · F · ${esc(v.name)}" aria-label="${starLabel} · ${esc(v.name)}">${icon('star', 16, stars.has(v.id))}</button>`}
    </div>`;
  }
  function draw() {
    const file = mode === 'file';
    $('#waveCount').textContent = visible.length + ' / ' + (mode === 'factory' ? presets.length : total);
    $('#waveCaption').textContent = archived
      ? lab('Archive', 'Архив')
      : mode === 'agent'
        ? lab('Agent takes', 'Варианты MCP')
        : file
          ? lab('In file', 'В файле')
          : lab('Presets', 'Пресеты');
    const empty = mode === 'mine' && !find.value.trim();
    const message =
      archived && empty
        ? lab('Your archive is empty', 'Архив пуст')
        : empty
          ? lab(
              'Use Save sound above to keep a patch here.',
              'Нажмите «Сохранить звук», чтобы добавить сюда патч.',
            )
          : mode === 'factory' && favoritesOnly && !stars.size
            ? lab('Star a preset to keep it here', 'Отметьте пресет звёздочкой')
            : lab('No matching sounds', 'Ничего не найдено');
    list.innerHTML =
      visible.map(entry).join('') ||
      `<p>${message}</p>${empty ? '' : `<button id="waveResetSearch" class="action">${lab('Show all', 'Показать все')}</button>`}`;
    if (mode === 'agent' && visible.length)
      list.insertAdjacentHTML(
        'beforeend',
        `<p>${lab('Play a few keys. Save a copy to keep your edits. Accept the submitted sound in MCP.', 'Сыграйте на клавишах. Свои правки можно сохранить в копии. Принять исходный вариант можно в MCP.')}</p>`,
      );
    if (mode === 'mine' && visible.length < total)
      list.insertAdjacentHTML('beforeend', `<button id="waveMore">${lab('Show more', 'Ещё')}</button>`);
    $('#wavePrev').disabled = $('#waveNext').disabled = archived || !visible.length;
    highlight();
  }
  async function fetchSaved(more = false) {
    const id = ++lookup;
    const paging = more ? visible.length : 0;
    const top = more ? list.scrollTop : 0;
    try {
      const result = await rpc(kind + 'Library', {
        revision: rev,
        query: find.value,
        offset: paging,
        hidden: archived,
      });
      if (!active() || id !== lookup) return;
      const batch = result.instruments.map((v) => ({ ...v, id: mineCode(v.saved_id) }));
      visible = more ? visible.concat(batch) : batch;
      total = result.total;
      draw();
      if (!list.querySelector('.on') || more) list.scrollTop = top;
    } catch (e) {
      if (active() && id === lookup) fail(e);
    }
  }
  function search() {
    clearTimeout(delay);
    lookup++;
    request++;
    if (mode === 'mine') {
      visible = [];
      list.replaceChildren();
      $('#wavePrev').disabled = $('#waveNext').disabled = true;
      delay = setTimeout(() => fetchSaved(), 90);
      return;
    }
    const terms = find.value.trim().toLowerCase().replaceAll('ё', 'е').split(/\s+/);
    const isFactory = mode === 'factory';
    const forPart = isFactory && rift && group.value === 'forPart';
    const sounds = forPart
      ? (data.choices ?? [])
      : isFactory
        ? presets
        : mode === 'agent'
          ? proposals
          : source;
    visible = sounds.filter((v) => {
      if (isFactory && favoritesOnly && !stars.has(v.id)) return false;
      if (isFactory && !forPart && group.value && group.value !== v.group) {
        if (!rift || group.value in groups || !v.terms.split(' ').includes(group.value)) return false;
      }
      const keywords = [
        v.name,
        v.take,
        v.group,
        groups[v.group],
        ratio(v),
        !rift ? waveIntervalName(ratio(v)) : '',
        v.tags,
        v.origin,
        v.track,
        ...(rift
          ? [v.terms]
          : ['a', 'b'].flatMap((k) => [shapes[v.patch[k]] ?? 'WAV', drawNames[v.patch[k]]])),
      ]
        .join(' ')
        .toLowerCase()
        .replaceAll('ё', 'е');
      return terms.every((term) => keywords.includes(term) || term === String(v.id));
    });
    if (related && isFactory) visible = related.filter(visible);
    $('#waveStars').setAttribute('aria-pressed', String(favoritesOnly));
    draw();
  }
  async function switchTo(tab, hidden = false) {
    archived = hidden;
    vault.setAttribute('aria-pressed', String(hidden));
    clearTimeout(delay);
    request++;
    lookup++;
    mode = tab;
    const builtIn = tab === 'factory';
    related?.factory(builtIn);
    factory.setAttribute('aria-pressed', String(builtIn));
    mine.setAttribute('aria-pressed', String(tab === 'mine' || tab === 'file'));
    agent?.setAttribute('aria-pressed', String(tab === 'agent'));
    if (tab === 'agent') total = proposals.length;
    if (tab === 'file') total = source.length;
    $('#waveFilters').hidden = !builtIn;
    $('#wavePersonalTools').hidden = builtIn || tab === 'agent';
    open.textContent =
      tab === 'file' || archived ? lab('Back to sounds', 'К звукам') : lab('Open sound…', 'Открыть звук…');
    open.title = tab === 'file' || archived ? open.textContent : '.ladasynth · .lada';
    find.value = '';
    list.scrollTop = 0;
    if (tab === 'mine') {
      visible = [];
      list.replaceChildren();
      await fetchSaved();
    } else search();
  }
  function remember(v) {
    cached.set(v.id, v);
    // Keep at most one extra history's worth of full patches, including tables.
    while (cached.size > presets.length + 65) {
      const key = [...cached.keys()].find((id) => typeof id === 'string');
      cached.delete(key);
    }
    return v;
  }
  async function choose(v) {
    if (!v) return;
    const choice = ++request;
    try {
      // Fitted versions share the factory id and favourite. Keep the
      // untouched scene in the cache so Before fit can recover it.
      let sound = v.fitInfo ? v : cached.get(v.id);
      if (!sound) {
        const full = v.patch ? v : await rpc(kind + 'Recall', { revision: rev, id: v.saved_id });
        if (!active() || choice !== request) return;
        sound = remember({ ...full, tags: v.tags, id: v.id });
      }
      await select(sound);
    } catch (e) {
      if (active()) fail(e);
    }
  }
  async function favorite(id) {
    if (typeof id !== 'number' || mode !== 'factory') return;
    if (stars.has(id)) stars.delete(id);
    else stars.add(id);
    const focus = list.contains(document.activeElement);
    const top = list.scrollTop;
    search();
    list.scrollTop = top;
    if (focus) (list.querySelector('[tabindex="0"]') || $('#waveResetSearch')).focus({ preventScroll: true });
    try {
      await rpc(kind + 'Favorites', { values: [...stars] });
    } catch (e) {
      if (active()) fail(e);
    }
  }
  function next(d) {
    if (archived || !visible.length) return;
    const ix = visible.findIndex((v) => v.id === activeId);
    choose(visible[(ix < 0 ? (d > 0 ? 0 : visible.length - 1) : ix + d + visible.length) % visible.length]);
  }
  $('#wavePrev').onclick = () => next(-1);
  $('#waveNext').onclick = () => next(1);
  $('#waveStars').onclick = () => {
    favoritesOnly = !favoritesOnly;
    search();
  };
  if (agent) agent.onclick = () => switchTo('agent');
  factory.onclick = () => switchTo('factory');
  mine.onclick = () => switchTo('mine');
  vault.onclick = () => switchTo('mine', !archived);
  async function archive(b) {
    const id = b.dataset.archive || b.dataset.restore;
    const hide = !!b.dataset.archive;
    const page = lookup;
    b.disabled = true;
    try {
      await rpc('presetArchive', { revision: rev, id, hide });
      if (!active() || page !== lookup) return;
      if (hide) await fetchSaved();
      else await switchTo('mine');
    } catch (e) {
      if (active()) fail(e);
    } finally {
      b.disabled = false;
    }
  }
  list.onclick = (e) => {
    const b = e.target.closest('button');
    if (!b) return;
    if (b.dataset.archive || b.dataset.restore) return archive(b);
    if (b.dataset.star) return favorite(+b.dataset.star);
    if (b.dataset.voice) return choose(visible.find((v) => String(v.id) === b.dataset.voice));
    if (b.id === 'waveMore') return fetchSaved(true);
    favoritesOnly = false;
    group.value = find.value = '';
    search();
    find.focus();
  };
  open.onclick = async () => {
    if (mode === 'file' || archived) return switchTo('mine');
    const id = ++request;
    try {
      const file = await rpc('partFile', { [kind]: true, format: 'lada', revision: rev });
      if (!active() || id !== request || !file) return;
      if (!file.sounds.length)
        return fail(
          rift
            ? lab('No Rift sounds in this file', 'В файле нет звуков Rift')
            : lab('No Wave sounds in this file', 'В файле нет звуков Wave'),
        );
      $('#dialogError').hidden = true;
      source = file.sounds.map((v) => ({ ...v, id: 'file-' + ++fileIndex }));
      total = source.length;
      await switchTo('file');
      if (source.length === 1) await choose(source[0]);
    } catch (e) {
      if (active()) fail(e);
    }
  };
  find.oninput = search;
  let generation = 0;
  group.onchange = async () => {
    const id = ++generation;
    if (rift && group.value === 'forPart') {
      group.setAttribute('aria-busy', 'true');
      try {
        const choices = await data.forPart();
        if (!active() || generation !== id || group.value !== 'forPart') return;
        // Keep this order while the musician auditions the same phrase.
        data.choices = choices;
      } catch (e) {
        if (!active() || generation !== id) return;
        group.value = '';
        fail(e);
      } finally {
        if (generation === id) group.removeAttribute('aria-busy');
      }
    } else group.removeAttribute('aria-busy');
    search();
  };
  const actions = {
    start: () => switchTo(proposals ? 'agent' : 'factory'),
    search,
    highlight,
    favorite,
    next,
    original: (id) => cached.get(id),
    drop: async (file) => {
      const id = ++request;
      if (!file.size || file.size > 512 * 1024) {
        return fail(lab('Choose a .ladasynth file up to 512 KiB.', 'Выберите файл .ladasynth до 512 КиБ.'));
      }
      try {
        const text = await file.text();
        if (!active() || request !== id) return;
        const patch = await rpc('soundDrop', { text, kind });
        if (!active() || request !== id) return;
        $('#dialogError').hidden = true;
        await select(remember({ ...patch, id: 'file-' + ++fileIndex }));
      } catch (e) {
        if (active() && id === request) fail(e);
      }
    },
    cancel: () => {
      request++;
    },
  };
  whenPanelCloses(() => {
    lookup++;
    request++;
    clearTimeout(delay);
  });
  if (device) {
    mine.hidden = true;
    factory.parentElement.hidden = true;
    return actions;
  }
  const notice = $('#waveSaveMessage');
  if (!window.LADA_VST) {
    $('#waveSave').title = lab('Save a copy · ⌘S', 'Сохранить копию · ⌘S');
    $('#waveSave').setAttribute('aria-keyshortcuts', 'Meta+S');
  }
  $('#waveSave').onclick = () => {
    request++;
    notice.hidden = true;
    field.value = currentEdit().name || (rift ? 'Lada Rift' : 'Lada Wave');
    $('#waveSaveTags').value = cached.get(activeId)?.tags || '';
    savePanel.showModal();
    field.select();
  };
  $('#waveSaveClose').onclick = () => savePanel.close();
  async function store(file) {
    const name = field.value.trim();
    if (copy.disabled) return;
    if (!name) {
      notice.hidden = false;
      notice.textContent = lab('Enter a sound name', 'Введите имя звука');
      field.focus();
      return;
    }
    const patch = studioCopy(currentEdit().patch);
    const tags = $('#waveSaveTags').value.trim();
    copy.disabled = write.disabled = vst.disabled = true;
    try {
      const result = file
        ? await rpc('save', {
            format: file,
            revision: rev,
            title: name.replace(/[\\/:]/g, '-'),
            sound_name: name,
            [kind]: patch,
          })
        : await rpc(kind + 'Store', { revision: rev, name, tags, patch });
      if (!result || !active()) return;
      savePanel.close();
      if (file) return;
      const v = remember({ name, tags, patch, id: mineCode(result.saved_id) });
      await select(v, false);
      if (active()) await switchTo('mine');
    } catch (e) {
      if (!active()) return;
      notice.textContent = e.message || String(e);
      notice.hidden = false;
    } finally {
      copy.disabled = write.disabled = vst.disabled = false;
    }
  }
  $('#waveSaveForm').onsubmit = (e) => {
    e.preventDefault();
    return store(false);
  };
  write.onclick = () => store('lada');
  vst.onclick = () => store('ladasynth');
  return actions;
}

const waveButton = (id, glyph, hint) =>
  `<button type="button" class="icon" id="${id}" aria-label="${hint}" title="${hint}">${icon(glyph, 16)}</button>`;
// Dropping a preset has the same scope as selecting one from the bank.
// Rift also accepts WAVs, including in its Attack and Hold modes.
function waveDrops(root, library, wav) {
  const panel = root.querySelector(wav ? '#riftStage' : '.waveMain');
  const files = (e) => Array.from(e.dataTransfer?.types || []).includes('Files');
  root.ondragover = (e) => {
    if (!files(e)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'copy';
    const action = root.querySelector('#riftParts [aria-pressed="true"]');
    panel.dataset.drop = wav ? 'WAV / .ladasynth · ' + action.textContent : '.ladasynth';
  };
  root.ondragleave = (e) => {
    if (!root.contains(e.relatedTarget)) delete panel.dataset.drop;
  };
  root.ondrop = (e) => {
    if (!files(e)) return;
    e.preventDefault();
    e.stopPropagation();
    delete panel.dataset.drop;
    const items = e.dataTransfer.files;
    if (items.length === 1) {
      if (/[.]ladasynth$/i.test(items[0].name)) return library.drop(items[0]);
      if (wav && /[.]wav$/i.test(items[0].name)) return wav(items[0]);
    }
    fail(
      wav
        ? lab('Drop one WAV or .ladasynth file.', 'Перетащите один файл WAV или .ladasynth.')
        : lab('Drop one .ladasynth file.', 'Перетащите один файл .ladasynth.'),
    );
  };
}

function waveCategories(rift, groups) {
  const options = (data) =>
    Object.entries(data)
      .map(([v, n]) => opt(v, n))
      .join('');
  if (!rift) return options(groups);
  const feel = {
    blast: lab('Blast', 'Выстрел'),
    weightless: lab('Weightless', 'Невесомость'),
    charge: lab('Charge', 'Накал'),
    object: lab('Objects', 'Предметы'),
  };
  return `<option value="forPart" disabled>${lab('For this part', 'Для партии')}</option>
          <optgroup label="${lab('Character', 'Характер')}">${options(feel)}</optgroup>
          <optgroup label="${lab('Attack material', 'Материал атаки')}">${options(groups)}</optgroup>`;
}
function waveBankMarkup(ctx, groups, button) {
  return `<section class="waveBank" aria-label="${lab('Sound library', 'Библиотека звуков')}">
      ${waveLibraryTabs(ctx.proposals)}
      <div class="waveLookup">${icon('search', 16)}
        <input id="waveFind" type="search" autocomplete="off" spellcheck="false" aria-label="${lab('Search presets', 'Поиск пресетов')}" placeholder="${lab('Search sounds', 'Поиск звука')}">
      </div>
      <div class="waveFilters" id="waveFilters">
        <select id="waveGroup" aria-label="${lab('Category', 'Категория')}">${opt('', lab('All sounds', 'Все звуки'))}${waveCategories(ctx.rift, groups)}</select>
        ${button('waveStars', 'star', lab('Favorites only', 'Только избранное'))}
      </div>
      <div id="wavePersonalTools" hidden><button type="button" class="action" id="waveOpenSound"></button>
        ${button('waveVault', 'archive', lab('Archived sounds', 'Архив звуков'))}
      </div>
      <div class="waveBankCaption">${ctx.rift ? '<button type="button" id="riftReference" hidden></button><button type="button" id="riftSimilar"></button>' : ''}<span id="waveCaption">${lab('Presets', 'Пресеты')}</span><output id="waveCount"></output></div>
      ${ctx.rift ? riftPartButtons() : ''}
      <div id="waveResults"></div>
      ${ctx.rift ? riftImprintBar() : ''}
    </section>`;
}
function waveManual(button) {
  return `<div class="waveManual">
        ${button('waveLower', 'minus', lab('Down one octave', 'На октаву вниз'))}
        <div id="waveKeys" role="group" aria-label="${esc(gridName())}"></div>
        ${button('waveHigher', 'plus', lab('Up one octave', 'На октаву вверх'))}
        <div class="waveReadout"><span id="waveNote"></span><output id="wavePitch"></output></div>
      </div>`;
}
function waveCompare(button) {
  return `<div id="waveTakes" role="group" aria-label="${lab('Compare two draft sounds', 'Сравнить два черновика звука')}">
        <span>${lab('Compare', 'Сравнить')}</span>
        <button type="button" aria-keyshortcuts="1">1</button>
        <button type="button" aria-keyshortcuts="2">2</button>
      </div>
      ${button('waveUndo', 'undo', lab('Undo sound edit · ⌘Z', 'Отменить правку · ⌘Z'))}
      ${button('waveRedo', 'redo', lab('Redo sound edit · ⇧⌘Z', 'Вернуть правку · ⇧⌘Z'))}`;
}
function waveShortcuts(root, library, ses, pick, selected) {
  const list = $('#waveResults'),
    find = $('#waveFind');
  root.onkeydown = (e) => {
    if (e.isComposing || e.defaultPrevented || $('#waveSaveAs')?.open) return;
    if (e.key === 'Escape' && e.target === find && find.value) {
      e.preventDefault();
      find.value = '';
      library.search();
      return;
    }
    const editing = e.target.matches('input:not([type=range],[type=checkbox])');
    if (e.metaKey || e.ctrlKey) {
      if (e.code === 'KeyS' && !window.LADA_VST) {
        e.preventDefault();
        if (!e.repeat) $('#waveSave,#unitSave').click();
      } else if (e.code === 'KeyF') {
        e.preventDefault();
        find.focus();
        find.select();
      } else if (!editing && (e.code === 'KeyZ' || e.code === 'KeyY')) {
        e.preventDefault();
        $(e.shiftKey || e.code === 'KeyY' ? '#waveRedo' : '#waveUndo').click();
      }
      return;
    }
    if (e.altKey || e.target.closest('select')) return;
    if (!editing && !e.shiftKey && (e.key === '1' || e.key === '2')) {
      e.preventDefault();
      if (!e.repeat) pick(Number(e.key) - 1);
      return;
    }
    if (e.target.closest('input:not([type=search])')) return;
    if (['ArrowUp', 'ArrowDown'].includes(e.key)) {
      e.preventDefault();
      library.next(e.key === 'ArrowDown' ? 1 : -1);
    }
    if (e.target === find && e.key === 'Enter' && list.querySelector('[data-voice]')) {
      e.preventDefault();
      const selected = list.querySelector('.on') || list.querySelector('[data-voice]');
      selected.click();
      selected.focus();
    }
    if (!editing && e.code === 'KeyF' && selected()?.id && !e.repeat) {
      e.preventDefault();
      library.favorite(selected().id);
    }
    if (e.key === ' ' && !editing && (!e.target.closest('button') || e.target.closest('[data-voice]'))) {
      e.preventDefault();
      if (!e.repeat) ses.hear(false, true);
    }
  };
}
