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
async function rackPanel() {
  const ctx = await studioContext(),
    { rev, t } = ctx,
    plan = await rpc('rackPlan', { revision: rev, track: t.id }),
    ext = t.external,
    live = ext?.connected;
  const format = (id) => (id.startsWith('v3-') ? 'VST3' : 'AU');
  const fallback = window.LADA_VST
    ? lab('Use main output', 'На общий выход')
    : lab('Use library sound', 'Вернуть звук из банка');
  const label = live
    ? ext.name
    : ext
      ? ext.name + '  ·  ' + lab('Offline', 'Отключён')
      : t.wave
        ? t.patch_name || 'Lada Wave'
        : window.LADA_VST
          ? lab('Main output', 'Общий выход')
          : t.sample?.name || t.patch_name || bank[t.instrument - 1].name;
  modal(
    lab('Track instrument', 'Инструмент дорожки') + '  ·  ' + t.name,
    `<div id="rackSheet" class="stack">
    <div class="row"><strong class="rackName">${esc(label)}</strong>
      <button id="rackEdit" class="action" ${live ? '' : 'hidden'}>${lab('Open editor', 'Окно плагина')}</button>
      <button id="rackBack" class="action" ${ext || (window.LADA_VST && t.wave) ? '' : 'hidden'}>${fallback}</button></div>
    <div class="row"><input type="search" id="rackFind" placeholder="${lab('Find a synth, e.g. Omnisphere', 'Найти синтезатор, например Omnisphere')}">
      <select id="rackType" aria-label="${lab('Format', 'Формат')}">${opt('', 'VST3 + AU')}${opt('VST3', 'VST3')}${opt('AU', 'Audio Unit')}</select>
      <button id="rackScan" class="action">${lab('Rescan', 'Обновить')}</button></div>
    <div id="rackList"></div>
    <div class="fields">
      ${num('rackBend', lab('Pitch bend ± semitones', 'Pitch Bend ± полутонов'), ext?.bend || 2, 1, 24)}
      ${num('rackChannels', lab('MIDI channels from 1', 'MIDI-каналы с первого'), ext?.channels || 1, 1, 16)}
    </div>
    <div class="row" id="rackFit" hidden><small id="rackAdvice" role="status"></small>
      <button id="rackUse" class="action">${lab('Use in Lada', 'Задать в Lada')}</button></div>
    <small>${lab(
      'Match the pitch bend range in your synth. For independent bends, load the same patch on every receiving channel.',
      'В синтезаторе задайте тот же диапазон Pitch Bend. Для независимых изгибов назначьте один тембр на каждый принимающий канал.',
    )}</small>
    <small id="rackHelp">${lab('Double-click an installed instrument to use it on this track.', 'Дважды нажмите на инструмент, чтобы подключить его к дорожке.')}</small>
    <div class="row"><button id="rackFresh" class="action" hidden>${lab('Load without preset', 'Без пресета')}</button>
      <div class="spacer"></div><button id="rackLink" class="primary" disabled></button></div>
  </div>`,
    640,
  );
  const el = $('#rackSheet'),
    link = $('#rackLink'),
    find = $('#rackFind'),
    list = $('#rackList'),
    help = $('#rackHelp');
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
  let chosen = ext?.id,
    units = [],
    busy = false,
    loading = false;
  const choose = (id) => {
    chosen = id;
    $$('#rackList button').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.unit === id)));
    const same = ext && chosen === ext.id;
    link.disabled = busy || !chosen || (!same && !units.some((x) => x.id === chosen));
    link.textContent =
      same && live
        ? lab('Save patch & routing', 'Запомнить звук и каналы')
        : same
          ? lab('Reconnect', 'Подключить снова')
          : lab('Connect & open', 'Подключить и открыть');
    $('#rackFresh').hidden = !(same && ext.stored && !live);
    if (same && live)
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
    else
      help.textContent = lab(
        'Open an installed instrument on this track. Only load plug-ins and projects you trust.',
        'Инструмент будет подключён к этой дорожке. Открывайте только доверенные плагины и проекты.',
      );
  };
  function render() {
    const terms = find.value.toLowerCase().trim().split(/\s+/),
      f = $('#rackType').value;
    const matches = units.filter(
      (x) => (!f || format(x.id) === f) && terms.every((s) => x.name.toLowerCase().includes(s)),
    );
    list.innerHTML =
      matches
        .map(
          (u) =>
            `<button data-unit="${esc(u.id)}"><span>${esc(u.name.replace(/ · VST3$/, ''))}</span><small>${format(u.id)}</small></button>`,
        )
        .join('') ||
      `<p>${
        units.length
          ? lab('No matches', 'Совпадений нет')
          : lab(
              'No instruments found. Install a 64-bit VST3 or Audio Unit instrument and rescan.',
              'Не найдены инструменты. Установите 64-битный VST3 или Audio Unit и обновите список.',
            )
      }</p>`;
    choose(
      matches.some((x) => x.id === chosen) || (!find.value && !f && chosen === ext?.id && ext)
        ? chosen
        : matches[0]?.id,
    );
    $('#rackList [aria-pressed=true]')?.scrollIntoView({ block: 'nearest' });
  }
  async function scan() {
    if (loading || busy) return;
    loading = true;
    list.textContent = lab('Scanning instruments…', 'Поиск инструментов…');
    try {
      const data = await rpc('rackList');
      if (!el.isConnected) return;
      units = data.list.sort(
        (a, b) => a.name.localeCompare(b.name) || format(b.id).localeCompare(format(a.id)),
      );
      render();
    } catch (e) {
      if (el.isConnected) {
        list.textContent = e.message;
        choose(ext?.id);
      }
    } finally {
      loading = false;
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
      if (!$('#rackBend').reportValidity() || !$('#rackChannels').reportValidity()) return;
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
    if (chosen === ext?.id && live && !fresh) return run('rackStore');
    return run('rackConnect', { id: chosen, show: true, fresh });
  }
  link.onclick = () => connect();
  list.onclick = (e) => {
    const b = e.target.closest('button');
    if (b) choose(b.dataset.unit);
  };
  list.ondblclick = (e) => {
    const b = e.target.closest('button');
    if (b) {
      choose(b.dataset.unit);
      if (chosen === ext?.id && live) run('rackShow');
      else connect();
    }
  };
  find.onkeydown = (e) => {
    if (e.key === 'Enter' && !link.disabled) connect();
  };
  $('#rackBack').onclick = () => run(ext ? 'rackRemove' : 'fallback');
  $('#rackEdit').onclick = () => run('rackShow');
  $('#rackFresh').onclick = () => connect(true);
  $('#rackScan').onclick = scan;
  find.oninput = $('#rackType').onchange = render;
  find.focus();
  choose(chosen);
  await scan();
}
