// Track instruments are resolved by the native catalog. No path or arbitrary
// state from the web view is passed to the plug-in loader.
function showOfflineTracks(resume) {
  const solo = p.tracks.some((t) => t.solo);
  const offline = p.tracks.filter(
    (t) => t.external && !t.external.connected && t.notes.length && !t.mute && (!solo || t.solo),
  );
  if (!offline.length) return false;
  const rev = revision;
  modal(
    lab('Reconnect instruments', 'Подключить инструменты'),
    `<div class="stack" id="rackResume">
    <small>${lab(
      'These tracks need installed instruments. Only open plug-ins and projects you trust.',
      'Для этих дорожек нужны установленные инструменты. Открывайте только доверенные проекты и плагины.',
    )}</small>
    ${offline
      .map(
        (t) => `<div class="row"><button class="action" data-choose="${t.id}">${esc(t.name)}</button>
      <span class="rackName">${esc(t.external.name)}</span><small data-state="${t.id}">${t.external.id.startsWith('v3-') ? 'VST3' : 'AU'}</small></div>`,
      )
      .join('')}
    <small>${lab('Click a track to change the instrument, or mute it to skip it.', 'Нажмите на дорожку, чтобы заменить инструмент. Заглушённые дорожки можно пропустить.')}</small>
    <div class="row"><div class="spacer"></div><button id="resumePlay" class="primary">${lab('Connect & play', 'Подключить и играть')}</button></div>
    </div>`,
    580,
  );
  const panel = $('#rackResume'),
    link = $('#resumePlay');
  for (const btn of panel.querySelectorAll('button[data-choose]'))
    btn.onclick = () => {
      if (revision !== rev) return studioStale();
      close();
      selectTrack(+btn.dataset.choose);
      rackPanel().catch(fail);
    };
  link.onclick = async () => {
    panel.inert = true;
    $('#dialogError').hidden = true;
    try {
      for (const t of offline) {
        if (!panel.isConnected || !dialog.open) return;
        if (revision !== rev) return studioStale();
        if (p.tracks.find((x) => x.id === t.id)?.external?.connected) continue;
        const state = panel.querySelector('[data-state="' + t.id + '"]');
        state.textContent = '…';
        try {
          const reply = await rpc('rackResume', { track: t.id, revision: rev });
          applyState(reply.state);
          state.textContent = '✓';
        } catch (e) {
          state.textContent = '!';
          throw Error(t.name + ' · ' + e.message);
        }
      }
      if (panel.isConnected && dialog.open && revision === rev) {
        close();
        await resume();
      }
    } catch (e) {
      if (panel.isConnected) fail(e);
    } finally {
      panel.inert = false;
    }
  };
  return true;
}
async function openTrackSound() {
  const t = current();
  if (t.rift) return riftPanel();
  if (t.wave) return wavePanel();
  if (t.external?.connected) return rpc('rackShow', { track: t.id, revision });
  if (t.external) return rackPanel();
  return instrumentPanel();
}
async function rackPanel() {
  const ctx = await studioContext(false),
    { rev, t } = ctx,
    plan = await rpc('rackPlan', { revision: rev, track: t.id }),
    ext = t.external,
    live = ext?.connected;
  if (rev !== revision || current().id !== t.id) return studioStale();
  const local = [
    {
      id: 'lada-rift',
      name: 'Lada Rift',
      icon: 'ribbon',
      detail: lab('Draw a sound · 100 scenes', 'Нарисовать звук · 100 сцен'),
      open: riftPanel,
    },
    {
      id: 'lada-wave',
      name: 'Lada Wave',
      icon: 'wave',
      detail: lab('Wavetable synth · 208 presets', 'Табличный синтезатор · 208 пресетов'),
      open: wavePanel,
    },
  ];
  if (!window.LADA_VST)
    local.push({
      id: 'lada-library',
      name: lab('Sound library', 'Банк звуков'),
      icon: 'keys',
      detail: lab('1,024 instruments and your own sounds', '1 024 инструмента и свои тембры'),
      open: instrumentPanel,
    });
  const builtIn = (id) => local.find((u) => u.id === id);
  const format = (id) => (builtIn(id) ? 'Lada' : id.startsWith('v3-') ? 'VST3' : 'AU');
  const localTrack = !!(t.rift || t.wave);
  const currentId =
    ext?.id || (t.rift ? 'lada-rift' : t.wave ? 'lada-wave' : window.LADA_VST ? undefined : 'lada-library');
  const fallback = window.LADA_VST
    ? lab('Use main output', 'На общий выход')
    : lab('Use library sound', 'Вернуть звук из банка');
  const label = live
    ? ext.name
    : ext
      ? ext.name + '  ·  ' + lab('Offline', 'Отключён')
      : localTrack
        ? (t.rift ? 'Lada Rift' : 'Lada Wave') + ' · ' + (t.patch_name || 'Init')
        : window.LADA_VST
          ? lab('Main output', 'Общий выход')
          : t.sample?.name || t.patch_name || bank[t.instrument - 1].name;
  modal(
    lab('Track instrument', 'Инструмент дорожки') + '  ·  ' + t.name,
    `<div id="rackSheet" class="stack">
    <div class="row"><strong class="rackName">${esc(label)}</strong>
      <button id="rackEdit" class="action" ${live || localTrack ? '' : 'hidden'}>${lab('Open editor', 'Открыть редактор')}</button>
      <button id="rackBack" class="action" ${ext || (window.LADA_VST && localTrack) ? '' : 'hidden'}>${fallback}</button></div>
    <div class="row"><input type="search" id="rackFind" aria-label="${lab('Search instruments', 'Найти инструмент')}" aria-controls="rackList" placeholder="${lab('Find a synth, e.g. Omnisphere', 'Найти синтезатор, например Omnisphere')}">
      <select id="rackType" aria-label="${lab('Format', 'Формат')}">${opt('', lab('All formats', 'Все форматы'))}${opt('Lada', lab('Built in', 'Встроенные'))}${opt('VST3', 'VST3')}${opt('AU', 'Audio Unit')}</select>
      <button id="rackScan" class="action">${lab('Rescan', 'Обновить')}</button></div>
    <div id="rackList" role="group" aria-label="${lab('Instruments', 'Инструменты')}"></div>
    <div id="rackMidi" class="stack"><div class="fields">
      ${num('rackBend', lab('Pitch bend ± semitones', 'Pitch Bend ± полутонов'), ext?.bend || 2, 1, 24)}
      ${num('rackChannels', lab('MIDI channels from 1', 'MIDI-каналы с первого'), ext?.channels || 1, 1, 16)}
    </div>
    <div class="row" id="rackFit" hidden><small id="rackAdvice" role="status"></small>
      <button id="rackUse" class="action">${lab('Use in Lada', 'Задать в Lada')}</button></div>
    <small id="rackTip">${lab(
      'Match the pitch bend range in your synth. For independent bends, load the same patch on every receiving channel.',
      'В синтезаторе задайте тот же диапазон Pitch Bend. Для независимых изгибов назначьте один тембр на каждый принимающий канал.',
    )}</small></div>
    <small id="rackHelp">${lab('Double-click an installed instrument to use it on this track.', 'Дважды нажмите на инструмент, чтобы подключить его к дорожке.')}</small>
    <div class="row"><button id="rackRouting" class="action" aria-controls="rackMidi" aria-expanded="false" hidden>${lab('MIDI routing', 'Каналы MIDI')}</button>
      <button id="rackFresh" class="action" hidden>${lab('Load without preset', 'Без пресета')}</button>
      <div class="spacer"></div><button id="rackLink" class="primary" disabled></button></div>
  </div>`,
    640,
  );
  const el = $('#rackSheet'),
    link = $('#rackLink'),
    find = $('#rackFind'),
    list = $('#rackList'),
    help = $('#rackHelp'),
    routing = $('#rackRouting'),
    midi = $('#rackMidi');
  routing.onclick = () => {
    midi.hidden = !midi.hidden;
    routing.setAttribute('aria-expanded', String(!midi.hidden));
    if (!midi.hidden) $('#rackBend').focus();
  };
  const bend = $('#rackBend'),
    count = $('#rackChannels');
  function advise() {
    const box = $('#rackFit'),
      use = $('#rackUse');
    if (!bend.checkValidity() || !count.checkValidity()) {
      box.hidden = true;
      return;
    }
    const channels = plan.shared && +count.value === 1 ? 1 : plan.simultaneous;
    const issues = [];
    if (+bend.value < plan.bend) issues.push('Pitch Bend ±' + plan.bend);
    if (+count.value < channels) issues.push(lab('Channels', 'Каналы') + ' · ' + channels);
    box.hidden = !issues.length;
    const impossible = plan.bend > 24 || channels > 16;
    use.hidden = impossible;
    $('#rackAdvice').textContent =
      lab('This part needs ', 'Для партии нужно ') +
      issues.join('  /  ') +
      (impossible ? lab('. Split the part or try Wave.', '. Разделите партию или выберите Wave.') : '');
    use.onclick = () => {
      bend.value = Math.max(plan.bend, +bend.value);
      count.value = Math.max(channels, +count.value);
      advise();
      count.focus();
    };
  }
  bend.oninput = count.oninput = advise;
  advise();
  let chosen = currentId,
    notice = '',
    units = [...local],
    busy = false,
    loading = false;
  const choose = (id) => {
    const changed = chosen !== id;
    chosen = id;
    $$('#rackList button').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.unit === id)));
    const same = ext && chosen === ext.id;
    link.disabled = busy || !chosen || (!same && !units.some((x) => x.id === chosen));
    const builtin = builtIn(chosen);
    const own = same && live ? ext.track_pitch : /^v3-music\.lada\.(wave|rift)\.vst3\//.test(chosen);
    if (changed && chosen && !builtin) {
      bend.value = same ? ext.bend : own ? Math.min(24, Math.max(2, plan.bend)) : 2;
      count.value = same ? ext.channels : own ? 16 : 1;
      advise();
    }
    $('#rackTip').hidden = !!own;
    routing.hidden = !own;
    if (changed || !chosen || !own || !routing.hasAttribute('data-ready')) {
      midi.hidden = !!builtin || !chosen || (!!own && $('#rackFit').hidden);
      routing.setAttribute('aria-expanded', String(!midi.hidden));
      routing.dataset.ready = 'true';
    }
    link.textContent = builtin
      ? lab('Open', 'Открыть')
      : same && live
        ? lab('Save patch & routing', 'Запомнить звук и каналы')
        : same
          ? lab('Reconnect', 'Подключить снова')
          : lab('Connect & open', 'Подключить и открыть');
    $('#rackFresh').hidden = !(same && ext.stored && !live);
    const paired = (id, kind) => id?.startsWith('v3-music.lada.' + kind + '.vst3/');
    if (!chosen) help.textContent = '';
    else if (builtin && live && ext.track_pitch && paired(ext.id, chosen.slice(5))) {
      help.textContent = lab(
        'Start with the current VST3 sound. Apply to switch to the built-in instrument.',
        'Откроется текущий звук VST3. Нажмите «Применить», чтобы перейти на встроенный инструмент.',
      );
    } else if (own && ((t.rift && paired(chosen, 'rift')) || (t.wave && paired(chosen, 'wave')))) {
      help.textContent = lab(
        'Open this sound in the VST3. The preview keyboard starts in the project tuning.',
        'Перенести текущий звук в VST3. Клавиатура плагина откроется в строе проекта.',
      );
    } else if (builtin) {
      help.textContent =
        chosen === 'lada-library'
          ? lab('Choose a factory sound or a saved preset.', 'Выберите заводской или сохранённый звук.')
          : lab(
              'Follows the project tuning directly. Preview a sound before applying it to the track.',
              'Играет в строе проекта. Можно послушать звук, прежде чем применить его к дорожке.',
            );
    } else if (same && live && own)
      help.textContent = lab(
        'Lada tunes this track. Your project saves the plug-in sound with it.',
        'Строй задаёт дорожка Lada. Звук плагина сохранится вместе с проектом.',
      );
    else if (same && live)
      help.textContent = lab(
        'Save after changing the patch in the plug-in editor. Saving a .lada file also captures its current state.',
        'После настройки плагина запомните его звук здесь. При сохранении в .lada состояние тоже запишется.',
      );
    else if (same)
      help.textContent = ext.stored
        ? lab(
            'Reconnect to restore the saved patch from this project.',
            'Подключите инструмент, чтобы восстановить его настройки из проекта.',
          )
        : lab(
            'There is no saved patch. The instrument will open with its defaults.',
            'В проекте нет пресета. Инструмент откроется с исходными настройками.',
          );
    else if (own)
      help.textContent = lab(
        'Opens a live VST3 editor. Lada sets the tuning and routes each voice automatically.',
        'Откроется окно VST3. Lada настроит строй и распределит голоса по каналам.',
      );
    else
      help.textContent = lab(
        'Open an installed instrument on this track. Only load plug-ins and projects you trust.',
        'Инструмент будет подключён к этой дорожке. Открывайте только доверенные плагины и проекты.',
      );
  };
  function render() {
    const focusList = list.contains(document.activeElement);
    const terms = find.value.toLowerCase().trim().split(/\s+/),
      f = $('#rackType').value;
    const matches = units.filter(
      (x) =>
        (!f || format(x.id) === f) &&
        terms.every((s) => (x.name + ' ' + (x.detail || '') + ' ' + format(x.id)).toLowerCase().includes(s)),
    );
    list.innerHTML =
      matches
        .map(
          (u) =>
            `<button data-unit="${esc(u.id)}" class="${u.open ? 'rackLocal' : ''}" ${u.id === currentId ? 'aria-current="true"' : ''}>
             ${icon(u.icon || 'plug', 18)}<span>${esc(u.name.replace(/ · VST3$/, ''))}${u.detail ? '<small>' + esc(u.detail) + '</small>' : ''}</span>
             ${u.id === currentId ? '<b>' + lab('Current', 'Сейчас') + '</b>' : ''}<small>${u.open ? lab('Built in', 'Встроенный') : format(u.id)}</small></button>`,
        )
        .join('') ||
      `<p>${
        units.length > local.length || find.value || f === 'Lada'
          ? lab('No matches', 'Совпадений нет')
          : lab(
              'No instruments found. Install a 64-bit VST3 or Audio Unit instrument and rescan.',
              'Не найдены инструменты. Установите 64-битный VST3 или Audio Unit и обновите список.',
            )
      }</p>`;
    if (notice && f !== 'Lada')
      list.insertAdjacentHTML('beforeend', `<p class="rackNotice">${esc(notice)}</p>`);
    choose(
      matches.some((x) => x.id === chosen) || (!find.value && !f && chosen === ext?.id && ext)
        ? chosen
        : matches[0]?.id,
    );
    const active = $('#rackList [aria-pressed=true]');
    if (focusList) (active || find).focus({ preventScroll: true });
    active?.scrollIntoView({ block: 'nearest' });
  }
  async function scan() {
    if (loading || busy) return;
    loading = true;
    $('#rackScan').disabled = true;
    $('#rackScan').textContent = lab('Scanning…', 'Поиск…');
    try {
      const data = await rpc('rackList');
      if (!el.isConnected) return;
      notice = data.offline
        ? lab(
            'Open Lada.app or Lada Roll with VST3 support for installed instruments.',
            'Для внешних инструментов откройте Lada.app или Lada Roll с поддержкой VST3.',
          )
        : '';
      units = local.concat(
        data.list.sort((a, b) => a.name.localeCompare(b.name) || format(b.id).localeCompare(format(a.id))),
      );
      render();
    } catch (e) {
      if (el.isConnected) {
        notice = e.message;
        render();
      }
    } finally {
      loading = false;
      if (el.isConnected) {
        $('#rackScan').disabled = false;
        $('#rackScan').textContent = lab('Rescan', 'Обновить');
      }
    }
  }
  async function run(op, extra = {}) {
    if (busy) return;
    if (revision !== rev) return studioStale();
    const settings = {
      track: t.id,
      revision: rev,
      bend: +$('#rackBend').value,
      channels: +$('#rackChannels').value,
      ...extra,
    };
    if (op === 'rackStore' || op === 'rackConnect') {
      if (!bend.checkValidity() || !count.checkValidity()) {
        if (midi.hidden) routing.click();
        if (bend.reportValidity()) count.reportValidity();
        return;
      }
    }
    busy = true;
    link.disabled = true;
    el.inert = true;
    $('#dialogError').hidden = true;
    try {
      if (op === 'rackShow') {
        await rpc(op, settings);
        return;
      }
      if (op === 'fallback') await setTrack({ instrument: t.instrument }, fallback, t.id);
      else {
        const response = await enqueue(async () => {
          if (revision !== rev) throw Error(uiText('Партитура обновлена. Откройте настройки заново'));
          const r = await rpc(op, settings);
          applyState(r.state);
          return r;
        });
        if (response.notice) toast(response.notice, false, 6000);
      }
      if (el.isConnected) close();
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
      el.inert = false;
      if (el.isConnected) choose(chosen);
    }
  }
  function connect(fresh = false) {
    if (!chosen || busy) return;
    if (revision !== rev) return studioStale();
    const builtin = builtIn(chosen);
    if (builtin) {
      close();
      return builtin.open().catch(fail);
    }
    if (chosen === ext?.id && live && !fresh) return run('rackStore');
    return run('rackConnect', { id: chosen, show: true, fresh });
  }
  link.onclick = () => connect();
  list.onclick = (e) => {
    const b = e.target.closest('button');
    if (b) choose(b.dataset.unit);
  };
  function openSelected() {
    if (link.disabled) return;
    if (chosen === ext?.id && live) run('rackShow');
    else connect();
  }
  list.ondblclick = (e) => {
    const b = e.target.closest('button');
    if (b) {
      choose(b.dataset.unit);
      openSelected();
    }
  };
  find.onkeydown = list.onkeydown = (e) => {
    if (busy || e.isComposing || e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return;
    const search = e.target === find;
    if (e.key === 'Enter' || (!search && e.key === ' ')) {
      e.preventDefault();
      if (e.repeat) return;
      if (!search) choose(e.target.closest('button')?.dataset.unit);
      openSelected();
      return;
    }
    const rows = $$('#rackList button');
    if (!rows.length) return;
    let index = rows.findIndex((b) => b.dataset.unit === chosen);
    if (e.key === 'ArrowDown') index = Math.min(rows.length - 1, index + 1);
    else if (e.key === 'ArrowUp') index = index < 0 ? rows.length - 1 : Math.max(index - 1, 0);
    else if (!search && e.key === 'Home') index = 0;
    else if (!search && e.key === 'End') index = rows.length - 1;
    else return;
    e.preventDefault();
    const row = rows[index];
    choose(row.dataset.unit);
    if (!search) row.focus({ preventScroll: true });
    row.scrollIntoView({ block: 'nearest' });
  };
  $('#rackBack').onclick = () => run(ext ? 'rackRemove' : 'fallback');
  $('#rackEdit').onclick = () => {
    if (!localTrack) return run('rackShow');
    close();
    openTrackSound().catch(fail);
  };
  $('#rackFresh').onclick = () => connect(true);
  $('#rackScan').onclick = scan;
  find.oninput = $('#rackType').onchange = render;
  find.focus();
  render();
  await scan();
}
