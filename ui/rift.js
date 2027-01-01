// Rift shares the keybed, audition, A/B snapshots and library with Wave.
// The score receives a single edit only after Apply.
const riftSymbol = `<svg aria-hidden="true" width="30" height="24" viewBox="0 0 30 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round">
 <path d="M1 17C8 17,5 4,12 4S17 20,23 20"/><path d="M3 19C10 19,8 2,15 2S20 18,26 18"/>
 <path d="M1 12C3 12,5 7,7 6M5 21C12 21,12 7,16 7S19 16,28 13"/></svg>`;
function riftPartButtons() {
  const description = lab('What to take from each sound', 'Что брать из пресета');
  const modes = [
    ['all', lab('Whole', 'Целиком'), lab('Load the full sound', 'Брать весь звук')],
    [
      'attack',
      lab('Attack', 'Атака'),
      lab('Take the onset, Punch and Charge', 'Заменить начало, удар и накал'),
    ],
    [
      'hold',
      lab('Hold', 'Удержание'),
      lab('Keep the attack, replace the rest', 'Оставить атаку и заменить остальное'),
    ],
  ];
  return `<div id="riftParts" role="group" aria-label="${description}">${modes
    .map(
      ([id, text, hint]) =>
        `<button type="button" data-part="${id}" aria-pressed="${id === 'all'}" title="${hint}">${text}</button>`,
    )
    .join('')}</div>`;
}
function riftImprintBar() {
  const hint = lab(
    'Open a WAV or drop one here. Take the whole gesture, just the attack or just the hold.',
    'Откройте WAV или перетащите его сюда. Можно взять весь жест, только атаку или удержание.',
  );
  const clear = lab(
    'Remove the WAV colour, keep the drawing and controls',
    'Убрать окраску WAV, оставив рисунок и настройки',
  );
  return `<div class="riftImprint">
    <button id="riftFile" type="button" class="action" title="${hint}">${icon('wave', 16)}<span>${lab('Sound from WAV…', 'Тембр из WAV…')}</span></button>
    <button id="riftPlain" type="button" class="icon" title="${clear}" aria-label="${clear}" hidden>${icon('close', 14)}</button>
    </div>`;
}
// Hold onto the sound and register that started a search. Moving through
// the list must not move the reference or resort under the pointer.
function riftNeighbours(root, snapshot, recall, refresh) {
  const count = $('#waveCount'),
    caption = $('#waveCaption');
  const match = $('#riftSimilar'),
    home = $('#riftReference');
  const idle = lab('Similar sounds', 'Похожие звуки');
  const help = lab(
    'Find sounds with a similar tone and envelope. Choose Attack or Hold to compare just that part.',
    'Подобрать по окраске и динамике. Выберите «Атака» или «Удержание», чтобы сравнить только эту часть.',
  );
  const overlap =
    '<svg viewBox="0 0 20 16" width="18" height="16" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><circle cx="7" cy="8" r="5.6"/><circle cx="13" cy="8" r="5.6"/></svg>';
  let anchor,
    rank,
    serial = 0,
    factory = true;
  function paint() {
    caption.hidden = factory;
    count.hidden = !!anchor;
    home.hidden = !anchor;
    match.hidden = !factory;
    match.title = anchor ? lab('Return to the full bank', 'Вернуться к обычному списку') : help;
    match.setAttribute('aria-pressed', String(!!anchor));
    match.setAttribute('aria-label', anchor ? match.title : idle);
    match.innerHTML = anchor ? icon('close', 16) : overlap + '<span>' + idle + '</span>';
    if (anchor) {
      home.title = lab('Play the reference again', 'Вернуться к исходному звуку') + ' · ' + anchor.name;
      home.setAttribute('aria-label', home.title);
      home.innerHTML = icon('undo', 14) + '<span>' + esc(anchor.name) + '</span>';
    }
  }
  function stop(update = true) {
    ++serial;
    rank = anchor = null;
    match.removeAttribute('aria-busy');
    paint();
    if (update) refresh();
  }
  async function sort() {
    if (!anchor) return;
    const token = ++serial;
    const part = root.dataset.borrow;
    match.setAttribute('aria-busy', 'true');
    try {
      const data = await rpc('riftSimilar', {
        patch: anchor.patch,
        part: part === 'attack' || part === 'hold' ? part : null,
      });
      if (!root.isConnected || token !== serial) return;
      rank = new Map(data.ids.map((id, i) => [id, i]));
      rank.delete(data.same);
      refresh();
      $('#waveResults').scrollTop = 0;
    } catch (e) {
      if (token === serial && root.isConnected) {
        stop();
        fail(e);
      }
    } finally {
      if (token === serial) match.removeAttribute('aria-busy');
    }
  }
  match.onclick = () => {
    if (anchor) {
      stop();
      return;
    }
    anchor = studioCopy(snapshot());
    paint();
    sort();
  };
  home.onclick = () => {
    if (anchor) recall(studioCopy(anchor));
  };
  return {
    key: () => anchor?.key,
    part: sort,
    filter: (items) =>
      rank ? items.filter((s) => rank.has(s.id)).sort((a, b) => rank.get(a.id) - rank.get(b.id)) : items,
    factory(value) {
      factory = value;
      stop(false);
    },
    close: () => {
      if (anchor) stop();
    },
  };
}

// A quiet thumbnail of the same path as the main surface. The two
// endpoints show what will be borrowed, even in a filtered list.
function riftThumbnail(sound) {
  const path = sound.patch.path;
  const xy = ([x, y]) => [(3 + 0.32 * x).toFixed(1), (19 - 0.16 * y).toFixed(1)];
  const points = Array.from({ length: 21 }, (_, i) => xy(riftAt(path, i / 20)).join(',')).join(' ');
  const [a, b] = xy(path[0]),
    [x, y] = xy(path[4]);
  return `<svg class="riftMini" viewBox="0 0 38 22" width="38" height="22" aria-hidden="true">
     <polyline points="${points}" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round"/>
     <circle cx="${a}" cy="${b}" r="2" fill="#ff9966"/>
     <path d="M${x} ${y}m0 -2.35 2.35 2.35 -2.35 2.35 -2.35 -2.35z" fill="#8fd3f9"/></svg>`;
}

async function riftPanel() {
  const ctx = await synthContext('rift');
  ctx.scenes = await rpc('riftList');
  return riftEditor(ctx);
}
async function riftEditor(ctx) {
  const { t, scenes } = ctx;
  ctx.rift = true;
  const recordings = {
    97: lab('Keys striking metal', 'Звон связки ключей'),
    98: lab('Struck steel cable', 'Удар по стальному тросу'),
    99: lab('Crystal glass rim', 'Звон хрустального бокала'),
    100: lab('Airlock latch', 'Засов шлюза'),
  };
  const presets = scenes.map((v) => ({ ...v, group: v.patch.family, origin: recordings[v.id] }));
  ctx.data = { presets };
  const groups = {
    strike: lab('Strike', 'Импульс'),
    glass: lab('Glass', 'Стекло'),
    pluck: lab('Pluck', 'Струны'),
    brass: lab('Brass', 'Медь'),
    choir: lab('Choir', 'Голоса'),
    pad: lab('Pad', 'Пэды'),
    bass: lab('Bass', 'Бас'),
    lead: lab('Lead', 'Лиды'),
    prism: lab('Prism', 'Призма'),
    flux: lab('Flux', 'Поток'),
    arc: lab('Arc', 'Разряд'),
    tide: lab('Tide', 'Прилив'),
  };
  const materials = {
    ...groups,
    pluck: lab('Pluck', 'Струна'),
    choir: lab('Choir', 'Хор'),
    pad: lab('Pad', 'Пэд'),
    lead: lab('Lead', 'Лид'),
  };
  function material(id, label, tip, linked = false) {
    return `<span class="riftMaterial" title="${tip}"><small>${label}</small>
       <select id="rift_${id}" aria-label="${label}">
         ${linked ? opt('', lab('As attack', 'Как атака')) : ''}
         ${Object.entries(materials)
           .map(([k, v]) => opt(k, v))
           .join('')}
       </select></span>`;
  }
  const names = {
    punch: [
      lab('Punch', 'Удар'),
      lab('From a soft entrance to a hard impact', 'От мягкого входа до резкой атаки'),
    ],
    bloom: [
      lab('Bloom', 'Раскрытие'),
      lab('Time to cross the drawing and fade after release', 'Время прохода по рисунку и длина затухания'),
    ],
    motion: [
      lab('Motion', 'Движение'),
      lab('From still to a pulse in time with the song', 'От ровного звука до пульса в темпе трека'),
    ],
    space: [
      lab('Space', 'Пространство'),
      lab('From up close to wide, reflected sound', 'От близкого звука до широкого объёма с отражениями'),
    ],
  };
  const chargeHint = lab(
    'Quick notes build brighter harmonics. Pause to cool down. Choose Burst to compare.',
    'Быстрые ноты разогревают тембр. Пауза сбрасывает накал. Для сравнения послушайте «Серию».',
  );
  const ways = [
    ['warmer', lab('Warmer', 'Теплее')],
    ['brighter', lab('Brighter', 'Ярче')],
    ['tighter', lab('Shorter', 'Короче')],
    ['longer', lab('Longer', 'Дольше')],
    ['closer', lab('Closer', 'Ближе')],
    ['wider', lab('Wider', 'Шире')],
  ];
  const stars = new Set(await rpc('riftFavorites'));
  if (revision !== ctx.rev || (!ctx.proposals && current().id !== t.id)) return studioStale();
  if (ctx.proposals && (!dialog.open || !$('#agentBody'))) return;
  const button = waveButton;
  const how = lab('Drag a point or draw a new path', 'Двигайте точки или нарисуйте новый путь');
  const pathHint = lab(
    'Draw from attack to hold. Click to hear. Use arrows to move a focused point, Shift for bigger steps.',
    'Рисуйте от атаки к удержанию. Щелчок — послушать. Стрелки перемещают выбранную точку. С Shift шаг больше.',
  );
  modal(
    'Lada Rift · ' + t.name,
    `<div id="riftDesk" class="studio riftDesk" tabindex="-1">
    <div class="riftTools">${waveCompare(button)}${ctx.device ? '' : waveSaveControls()}</div>
    <div class="riftBody">
      ${waveBankMarkup(ctx, groups, button)}
      <section class="riftMain">
        <div class="riftTitle">
          ${button('wavePrev', 'left', lab('Previous sound · ↑', 'Предыдущий звук · ↑'))}
          ${button('waveNext', 'right', lab('Next sound · ↓', 'Следующий звук · ↓'))}
          <input id="riftName" autocomplete="off" spellcheck="false" maxlength="96" aria-label="${lab('Sound name', 'Имя звука')}">
          <button id="riftReset" title="${lab('Restore this sound', 'Вернуть исходный звук')}">${icon('undo', 14)}${lab('Reset', 'Сброс')}</button>
          <div class="riftLegend">
            ${material('family', lab('Attack', 'Атака'), lab('What you hear on a tap', 'Звук при коротком нажатии'))}
            <i></i>
            ${material('arrival', lab('Hold', 'Удержание'), lab('How a held note sounds when it reaches the diamond', 'Как зазвучит удерживаемая нота, когда дойдёт до ромба'), true)}
          </div>
        </div>
        <div id="riftStage" tabindex="-1" aria-label="${pathHint}" role="group">
          <canvas class="riftPlate" aria-hidden="true"></canvas>
          <canvas class="riftSparks" aria-hidden="true"></canvas>
          <span class="air">${lab('Air', 'Воздух')}</span>
          <span class="weight">${lab('Weight', 'Плотность')}</span>
          <span class="dark">${lab('Dark', 'Темнее')}</span>
          <span class="bright">${lab('Bright', 'Ярче')}</span>
          ${Array.from({ length: 5 }, (_, i) => `<button type="button" class="riftPoint" data-point="${i}" aria-keyshortcuts="ArrowLeft ArrowRight ArrowDown ArrowUp"></button>`).join('')}
        </div>
        <div class="riftGesture">
          <button type="button" id="riftTry" aria-pressed="false" title="${lab('Play with the pointer without changing the sound', 'Сыграть мышью без изменения настроек звука')}">${icon('play', 13)}<span>${lab('Play pad', 'Играть')}</span></button>
          <span id="riftHelp" title="${pathHint}">${icon('pencil', 14)}${how}</span>
          <span id="riftReadout" hidden></span>
          <div class="spacer"></div>
          <button id="riftReplay" hidden disabled>${icon('play', 13)}${lab('Hear path', 'Послушать')}</button>
          <button id="riftKeep" hidden disabled>${icon('check', 14)}${lab('Keep path', 'Оставить')}</button>
          <button id="riftFit" aria-pressed="false">${icon('pulse', 15)}<span></span></button>
          <button id="riftReverse" data-direction="reverse" title="${lab('Swap the attack and hold parts of the path', 'Поменять местами начало и конец пути')}">
          ${icon('duplex', 15)}${lab('Reverse', 'Развернуть')}</button>
        </div>
        <div id="riftMacros">${Object.entries(names)
          .map(
            ([k, [caption, hint]]) => `<label class="riftMacro" for="rift_${k}" title="${hint}">
          <span>${caption}<output for="rift_${k}"></output></span>
          <div><svg aria-hidden="true" viewBox="0 0 160 36" preserveAspectRatio="none"></svg>
          <input type="range" min="0" max="100" step="0.1" id="rift_${k}" aria-label="${caption}"></div></label>`,
          )
          .join('')}</div>
        <div class="riftNudges">
          <span>${lab('Make it', 'Сделать')}</span>
          ${ways.map(([d, label]) => `<button data-direction="${d}">${label}</button>`).join('')}
          <button type="button" id="riftCharge" aria-pressed="false" title="${chargeHint}" aria-description="${chargeHint}">
            <i aria-hidden="true"><b></b><b></b><b></b><b></b></i>${lab('Charge', 'Накал')}
          </button>
        </div>
        ${waveManual(button)}
      </section>
    </div>
    ${studioFooter(ctx, waveKeyControls())}
  </div>`,
    1112,
  );
  $('#modalName').innerHTML =
    `${riftSymbol}<b>Lada Rift</b><span>${esc(t.name)}</span><small>${esc(gridName())}</small>`;
  const root = $('#riftDesk'),
    name = $('#riftName');
  root.focus({ preventScroll: true });
  const first =
    ctx.chosen ??
    (t.rift
      ? { ...presets.find((v) => v.name === t.patch_name), name: t.patch_name || 'Lada Rift', patch: t.rift }
      : presets[0]);
  let voice = first,
    patch = studioCopy(first.patch),
    version = 0;
  name.value = voice.name;
  let similar;
  const previewKey = () => voice.key ?? (['bass', 'flux', 'arc'].includes(patch.family) ? 36 : 60);
  const initial = () => ctx.notes[0]?.step ?? nearestRow(((similar?.key() ?? previewKey()) - 69) * 100);
  const title = () => name.value.trim() || 'Lada Rift';
  const macros = Object.keys(names);
  const original = () => voice.patch;
  let borrow = 'all';
  let beforeFit = null,
    phraseCount = ctx.device ? 0 : ctx.notes.length || t.notes.length,
    fitLabel = '';
  const fit = $('#riftFit'),
    fitTitle = ctx.device
      ? lab(
          'Use the last phrase you played. Only the four macros change.',
          'Учесть последнюю сыгранную фразу. Меняются только четыре макропараметра.',
        )
      : lab(
          'Adapt to the register, durations and spacing of your notes',
          'Учесть регистр, длину и расстояние между нотами',
        );
  const fitUI = () => {
    fit.disabled = !phraseCount;
    $('#waveGroup [value="forPart"]').disabled = !phraseCount;
    fit.setAttribute('aria-pressed', String(!!beforeFit));
    fit.title = !phraseCount
      ? ctx.device
        ? lab('Play and release a few notes first', 'Сначала сыграйте и отпустите несколько нот')
        : lab('Add notes to this track first', 'Сначала добавьте ноты на дорожку')
      : fitTitle;
    fit.querySelector('span').textContent = beforeFit
      ? lab('Before fit', 'До подбора')
      : !ctx.device && ctx.notes.length
        ? lab('Fit selection', 'Под выделение')
        : lab('Fit to part', 'Под партию');
    const info = $('#riftHelp');
    const tip =
      borrow === 'attack'
        ? lab('Pick a sound for the first two points', 'Выберите звук для первых двух точек')
        : borrow === 'hold'
          ? lab('Pick a sound for the final three points', 'Выберите звук для последних трёх точек')
          : how;
    info.lastChild.textContent = beforeFit ? fitLabel : tip;
  };
  ctx.phrase = (count) => {
    if (phraseCount !== count) {
      phraseCount = count;
      fitUI();
    }
  };
  const fitRequest = (shortlist) =>
    rpc('riftFit', {
      patch: shortlist ? undefined : patch,
      shortlist,
      track: t.id,
      revision: ctx.rev,
      ids: ctx.notes.length ? ctx.notes.map((n) => n.id) : undefined,
    });
  const fitSummary = (stats) =>
    lab('Notes ', 'Нот ') +
    stats.notes +
    '  ·  ' +
    stats.duration_ms +
    lab(' ms', ' мс') +
    '  ·  ' +
    Math.round(stats.centre_hz) +
    lab(' Hz', ' Гц');
  ctx.data.forPart = async () => {
    const { profile, choices } = await fitRequest(true);
    const fitInfo = fitSummary(profile);
    return choices.map(({ id, patch }) => ({ ...presets.find((s) => s.id === id), patch, fitInfo }));
  };
  fit.onclick = async () => {
    if (beforeFit) {
      patch = beforeFit;
      beforeFit = null;
      changed('fit');
      return;
    }
    const id = ++version;
    try {
      const data = await fitRequest(false);
      if (!root.isConnected || id !== version) return;
      fitLabel = fitSummary(data.profile);
      beforeFit = patch;
      patch = data.patch;
      changed('fit');
    } catch (e) {
      if (root.isConnected) fail(e);
    }
  };
  const stage = riftStage(
    $('#riftStage'),
    () => patch,
    (points, done) => {
      patch.path = points;
      changed('path', done);
    },
    () => ses.hear(false, true),
    () => original().path,
  );
  ctx.onStrike = stage.hit;
  ctx.onLift = stage.lift;
  ctx.onPhrase = stage.phrase;
  if (ctx.device) ctx.onCursors = stage.cursors;
  const ses = studioSession(
    ctx,
    () => [{ op: 'rift', track: t.id, name: title(), patch }],
    'Lada Rift',
    () => keyboard.step() ?? initial(),
    () => keyboard.quiet(),
  );
  const keyboard = waveKeys(
    ctx,
    ses,
    initial,
    () => patch,
    () => {},
  );
  ctx.keyboard = keyboard;
  const perform = riftPerformer(
    ctx,
    stage,
    keyboard,
    ses,
    () => patch,
    (take) => {
      patch = { ...patch, ...take };
      changed('performance');
    },
  );
  similar = riftNeighbours(
    root,
    () => ({ id: voice.id, name: title(), patch, blend: voice.blend, key: previewKey() }),
    (v) => load(v),
    () => library.search(),
  );
  const library = waveLibrary(ctx, groups, [], stars, () => ({ name: name.value, patch }), browse, similar);
  const history = waveHistory(
    () => ({ id: voice.id, name: name.value, patch, blend: voice.blend }),
    (v) => load(v, true, true),
    !!ctx.proposals,
  );
  // One switch changes what browsing does. Its setting is local to this
  // window. The resulting sound is an ordinary self-contained patch.
  const partButtons = $$('#riftParts button');
  function setPart(which) {
    const changed = borrow !== which;
    borrow = which;
    for (const b of partButtons) b.setAttribute('aria-pressed', String(b.dataset.part === borrow));
    root.dataset.borrow = borrow;
    if (changed) similar.part();
    fitUI();
  }
  for (const button of partButtons)
    button.onclick = () => {
      ++version;
      library.cancel();
      perform.exit();
      setPart(button.dataset.part);
    };
  async function browse(v, play = true) {
    if (!play || borrow === 'all') {
      if (!play) setPart('all');
      load(v, play);
      return;
    }
    const requested = ++version;
    const names = voice.blend ? [...voice.blend.names] : [title(), title()];
    const key = voice.key;
    names[borrow === 'attack' ? 0 : 1] = v.name;
    const result = await rpc('riftBorrow', { patch, other: v.patch, part: borrow });
    if (!root.isConnected || requested !== version) return;
    const shorten = (x) => Array.from(x).slice(0, 45).join('');
    const combined = names[0] === names[1] ? names[0] : names.map(shorten).join(' → ');
    load({ id: v.id, name: combined, patch: result, blend: { names, key, initial: result, name: combined } });
  }
  const sourceFile = $('#riftFile'),
    plain = $('#riftPlain');
  const imprintIcon = sourceFile.querySelector('svg');
  const idleIcon = imprintIcon.innerHTML,
    fileTip = sourceFile.title;
  let lastBands = '';
  function colour() {
    const imprint = patch.imprint,
      key = JSON.stringify(imprint ?? null);
    if (key === lastBands) return;
    lastBands = key;
    plain.hidden = !imprint;
    sourceFile.classList.toggle('hasTimbre', !!imprint);
    const source =
      imprint && presets.find((v) => v.origin && JSON.stringify(v.patch.imprint) === key)?.origin;
    sourceFile.title = source ? source + ' · ' + fileTip : fileTip;
    if (!imprint) {
      imprintIcon.innerHTML = idleIcon;
      imprintIcon.setAttribute('viewBox', '0 0 24 24');
      return;
    }
    imprintIcon.setAttribute('viewBox', '0 0 35 20');
    const line = (bands, sign) =>
      bands
        .slice(0, 12)
        .map((v, i) => `M${3 * i + 1} 10 v${sign * (1.3 + (v + 128) * 0.031)}`)
        .join('');
    imprintIcon.innerHTML = `<path stroke="#ff9966" d="${line(imprint[0], -1)}"/><path stroke="#8fd3f9" d="${line(imprint[1], 1)}"/>`;
  }
  function readRecording(file) {
    return new Promise((resolve, reject) => {
      if (file.size > 4 * 1024 * 1024) {
        reject(
          new Error(
            lab(
              'For WAVs over 4 MiB use Sound from WAV instead.',
              'Для файлов больше 4 МиБ нажмите «Тембр из WAV».',
            ),
          ),
        );
        return;
      }
      const reader = new FileReader();
      reader.onload = () => resolve(reader.result.slice(reader.result.indexOf(',') + 1));
      reader.onerror = reader.onabort = () =>
        reject(new Error(lab('Could not read the WAV.', 'Не удалось прочитать WAV.')));
      reader.readAsDataURL(file);
    });
  }
  async function importRecording(file) {
    if (sourceFile.disabled) return;
    const token = ++version;
    library.cancel();
    perform.exit();
    ses.stop();
    keyboard.quiet();
    sourceFile.disabled = true;
    sourceFile.setAttribute('aria-busy', 'true');
    try {
      const data = file
        ? await rpc('riftBytes', { wav: await readRecording(file) })
        : await rpc('riftFile', { format: 'wav' });
      if (!root.isConnected || token !== version || !data) return;
      const incoming = data.patch;
      const words = [materials[incoming.family]];
      if (incoming.arrival) words.push(materials[incoming.arrival]);
      const name = 'WAV · ' + words.join(' → ');
      similar.close();
      await browse({ patch: incoming, name });
    } catch (e) {
      if (root.isConnected) fail(e);
    } finally {
      sourceFile.disabled = false;
      sourceFile.removeAttribute('aria-busy');
    }
  }
  sourceFile.onclick = () => importRecording();
  waveDrops(root, library, importRecording);
  plain.onclick = () => {
    delete patch.imprint;
    delete patch.ringing;
    changed('imprint');
  };
  waveShortcuts(root, library, ses, history.pick, () => voice);
  if (ctx.proposals) {
    const back = $('#labApply');
    back.textContent = lab('Back to MCP', 'Назад к MCP');
    back.onclick = close;
    whenPanelCloses(() => {
      if (!dialog.open && root.isConnected) ctx.back().catch(fail);
    });
  }
  const startMaterial = $('#rift_family'),
    endMaterial = $('#rift_arrival');
  startMaterial.onchange = () => {
    patch.family = startMaterial.value;
    changed('family');
  };
  endMaterial.onchange = () => {
    if (endMaterial.value) patch.arrival = endMaterial.value;
    else delete patch.arrival;
    changed('arrival');
  };
  const charge = $('#riftCharge');
  charge.onclick = () => {
    patch.charge = !patch.charge;
    changed('charge');
  };
  function controls() {
    charge.setAttribute('aria-pressed', String(!!patch.charge));
    startMaterial.value = patch.family;
    endMaterial.value = patch.arrival || '';
    for (const k of macros) {
      const input = $('#rift_' + k),
        slider = input.parentElement;
      const v = patch[k] / 100;
      input.value = patch[k];
      const ms = riftMs(patch);
      const text =
        k === 'bloom'
          ? ms >= 1000
            ? fmt(ms / 1000, 2) + lab(' s', ' с')
            : Math.round(ms) + lab(' ms', ' мс')
          : Math.round(patch[k]);
      slider.previousElementSibling.querySelector('output').textContent = text;
      if (slider.dataset.at === String(patch[k])) continue;
      slider.dataset.at = String(patch[k]);
      input.setAttribute('aria-valuetext', text);
      slider.style.setProperty('--pos', patch[k] + '%');
      const path = Array.from({ length: 41 }, (_, j) => {
        const x = j / 40;
        const height = {
          punch: Math.exp(-x * 4.5) * (1 - Math.exp((-x * 10) / (1.04 - 0.99 * v))) * (0.6 + 0.65 * v) + 0.1,
          bloom: Math.sin(Math.PI * x ** (1.7 * v + 0.18)) ** 0.8 * (0.75 + 0.18 * v),
          motion: 0.46 + (0.047 + v * 0.39) * Math.sin(2 * Math.PI * x * (1 + 4 * v)),
          space: Math.exp(-x * (6 - 4.9 * v)) * (0.66 + 0.3 * Math.cos(21 * x) ** 3),
        }[k];
        return `M${j * 4} 34v-${(2 + 29 * height).toFixed(1)}`;
      }).join('');
      slider.querySelector('svg').innerHTML = `<path d="${path}" stroke="currentColor" stroke-width="1.4"/>`;
    }
  }
  function mark() {
    const source = original();
    colour();
    const modified =
      JSON.stringify(patch.ringing) !== JSON.stringify(source.ringing) ||
      JSON.stringify(patch.imprint) !== JSON.stringify(source.imprint) ||
      name.value !== voice.name ||
      ['arrival', 'family', 'charge', ...macros].some((k) => source[k] !== patch[k]) ||
      JSON.stringify(patch.path) !== JSON.stringify(source.path);
    $('#riftReset').disabled = !modified;
    name.classList.toggle('modified', modified);
    name.title = title();
  }
  function sync(k) {
    if (k !== 'fit') beforeFit = null;
    fitUI();
    if (k !== 'path') controls();
    stage.refresh();
    mark();
  }
  function changed(k, done = true) {
    perform.exit();
    version++;
    library.cancel();
    sync(k);
    ctx.changed?.(patch, title(), done);
    const held = keyboard.sweep(k);
    if (done) {
      history.save();
      if (!held) keyboard.audition(45);
    }
  }
  function load(v, play = true, restoring = false, fromHost = false) {
    perform.exit();
    version++;
    library.cancel();
    if (fromHost) {
      similar.close();
      setPart('all');
    }
    voice = v.blend
      ? { ...v, name: v.blend.name, key: v.blend.key, patch: v.blend.initial }
      : (library.original(v.id) ?? { ...v, patch: studioCopy(v.patch) });
    name.value = v.name;
    patch = studioCopy(v.patch);
    library.highlight(voice.id ?? null);
    if (v.fitInfo) {
      beforeFit = studioCopy(voice.patch);
      fitLabel = v.fitInfo;
      sync('fit');
    } else sync();
    keyboard.show();
    if (!restoring) history.save();
    if (!fromHost) ctx.changed?.(patch, title(), true);
    if (play) keyboard.audition(35);
  }
  ctx.retuned = () => perform.exit();
  ctx.sync = (incoming, label, automation) => {
    if (
      automation &&
      label === name.value &&
      incoming.family === patch.family &&
      incoming.arrival === patch.arrival
    ) {
      patch = studioCopy(incoming);
      sync();
    } else
      load({ ...presets.find((v) => v.name === label), name: label, patch: incoming }, false, false, true);
  };
  for (const k of macros) {
    const input = $('#rift_' + k);
    input.oninput = () => {
      patch[k] = +input.value;
      changed(k, false);
    };
    input.onchange = () => changed(k);
    input.ondblclick = () => {
      patch[k] = original()[k];
      changed(k);
    };
  }
  $('#riftReset').onclick = () => load(voice);
  name.onchange = () => {
    name.value = title();
    ctx.changed?.(patch, title(), true);
    mark();
    history.save();
  };
  name.onkeydown = (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      root.focus();
    }
  };
  for (const b of root.querySelectorAll('[data-direction]')) {
    b.onclick = async () => {
      const direction = b.dataset.direction,
        id = ++version;
      try {
        const result = await rpc('riftDirection', {
          patch,
          direction,
          amount: direction === 'reverse' ? 100 : 30,
        });
        if (id !== version || !root.isConnected) return;
        patch = result;
        changed('path+macros');
      } catch (e) {
        if (root.isConnected) fail(e);
      }
    };
  }
  await library.start();
  load(first, false, false, true);
}
