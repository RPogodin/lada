// Jump without ever editing the score. Dialog actions use the same handlers as
// the toolbar. Commands that immediately replace music, paste or delete do not
// belong in the search results.
function commandActions() {
  const panelActions = [
    ['steps', uiText('Деление октавы и строй'), 'EDO', tuningPanel, false, uiText('настройка ретюнинг tuning temperament')],
    ['keys', uiText('Лад и тоника'), '', scalePanel, false, uiText('ступени scale mos')],
    ['keys', uiText('Пять нот'), '', fivePanel, p.edo < 5, uiText('пентатоника простой режим five notes easy pentatonic')],
    ['side', sideAction(), '⌘B', toggleTracks, false, 'focus sidebar tracks фокус панель дорожек'],
    ['fit', lab('Show the whole timeline', 'Показать весь проект по времени'), '⇧⌘0', fullTimeline, false, 'overview zoom обзор масштаб'],
    ['ribbon','Continuum Roll','6',toggleContinuum,false,'brush depth paint Z кисть глубина мазок холст'],
    ['ribbon',lab('Lada Rift · Draw a sound','Lada Rift · Нарисовать звук'),'',riftPanel,false,'synth preset gesture timbre trajectory синтезатор звук жест тембр пресеты'],
    ['wave',lab('Lada Wave · Edit synth','Lada Wave · Синтезатор'),'',wavePanel,false,'synth preset oscillator гармоники осциллятор тембр пресеты'],
    ['wave',lab('Track instrument · VST3 / AU','Инструмент дорожки · VST3 / AU'),'⇧I',rackPanel,false,'Omnisphere plugin host audio unit плагин синтезатор'],
    ['wave',lab('FX · Notes, track and master','FX · Ноты, дорожка и мастер'),'',effectsPanel,false,'EQ equalizer compressor insert mix stereo эквалайзер компрессор обработка стерео'],
    ['depth',uiText('Параметры мазков'),'',()=>{if(!ink.active)toggleContinuum();inkSettings();},false,'continuum sound snap settings'],
    ['variations',uiText('Помощники для мазков'),'',inkAssist,false,'continuum assist align'],
    [
      'variations',
      uiText('Варианты фразы'),
      '',
      () => variationPanel(),
      !canVary(),
      uiText('сравнить терции септимы сравнение вариации подъезд compare thirds sevenths variation approach scoop'),
    ],
    [
      'contour',
      uiText('Линия мелодии'),
      '5',
      () => setTool('contour'),
      false,
      uiText('контур рисунок глиссандо перо дуга contour glide sketch'),
    ],
    [
      'wave',
      lab('Sound library','Банк звуков'),
      '',
      instrumentPanel,
      false,
      uiText('библиотека тембр патч поиск похожие инструмент акустика избранное sounds patch instrument'),
    ],
    [
      'volume',
      uiText('Микшер'),
      '⇧M',
      mixPanel,
      false,
      uiText('громкость панорама сигнал уровень плейбек сведение loudness levels mix lufs dbtp'),
    ],
    [
      'wave',
      uiText('Мои инструменты'),
      '',
      presetPanel,
      false,
      uiText('свой пресет сохранить тембр загрузить копировать из файла патч sample preset library saved voice'),
    ],
    ['layers', uiText('Дорожка и её параметры'), '', trackPanel, false, uiText('название цвет track партия')],
    [
      'wave',
      uiText('Звучание инструмента'),
      '⇧T',
      timbrePanel,
      !!current().sample,
      uiText('характер тембр синтез вибрато обертоны частичные гармоники к сетке timbre synth oscillator adsr partials'),
    ],
    ['chart', uiText('Анализ интервалов и строев'), '', analyzePanel, false, uiText('гармония statistics analyze tuning')],
    ['keys', uiText('Игровая клавиатура'), '', toggleKeyDock, false, uiText('играть keyboard isomorphic изоморфная')],
    ['plug', uiText('Предложения агентов MCP'), '', mcpPanel, false, uiText('llm ии ai помощник прослушать')],
    ['plug', uiText('Подключение MCP'), '', connectMcp, false, uiText('codex llm конфигурация сервер')],
    [
      'wave',
      uiText('Обмен с ChatGPT Sound'),
      'WAV',
      soundPanel,
      false,
      uiText('аудио сэмплы семплы библиотека импорт образцы sample нарезать нарезка регистры multisample slices'),
    ],
    ['help', uiText('Руководство с поиском'), '⌘F', guidePanel, false, uiText('справка помощь книга help manual')],
    [
      'play',
      uiText('Слушать фразу соло'),
      uiText('⇧Пробел'),
      hearSolo,
      !current().notes.length,
      uiText('выделение прослушивание партия play preview selection solo audition'),
    ],
    [
      'play',
      uiText('Слушать фразу в миксе'),
      uiText('⌥⇧Пробел'),
      hearMix,
      !current().notes.length,
      uiText('выделение прослушивание партия mix audition'),
    ],
    [
      'loop',
      uiText('Повторять фразу соло'),
      '⌥L',
      hearRepeat,
      !current().notes.length,
      uiText('выделение прослушивание петля loop repeat audition'),
    ],
    [
      'fit',
      uiText('Показать все ноты или выделение'),
      '0',
      () => focusNotes(true),
      false,
      uiText('масштаб границы zoom fit'),
    ],
    ['fold', uiText('Свернуть или развернуть сетку'), 'F', toggleFold, false, uiText('fold скрыть ступени')],
  ];
  const aliases = new Map([
    [nextNotePanel, uiText('продолжить мелодию окончание фразы подсказка next note continue melody')],
    [
      shiftPanel,
      uiText('сдвиг поднять понизить перенести изменить высоту время тики шаги ступени лада транспозиция на интервал дробь центы relative shift nudge transpose'),
    ],
    [
      repeatPanel,
      uiText('повторы припев мелодия фраза тема повторения совпадения поиск найти хук мотив припевы hook motif repeat search'),
    ],
    [glidePanel, uiText('портаменто переходы скольжение атаки легато glide portamento slide tie')],
    [shapePanel, uiText('живая игра легато тайминг phrasing legato timing')],
    [typingPanel, uiText('текст ноты диез бемоль строка набор phrase text notation ввод')],
    [morphPanel, uiText('переход настройка морфинг morph edo')],
    [harmonyPanel, uiText('аккорды гармония harmonize harmony chord')],
    [
      toggleIntervals,
      uiText('отношения высоты карта чистые интервалы гармония сетка подсветка опора harmony map intervals guide'),
    ],
    [intonationPanel, uiText('чистые отношения intonation ratio')],
    [balancePanel, uiText('опора отношения подстройка фразы intonation tuning balance')],
    [bendPanel, uiText('кривые pitch bend mpe slide pressure cc74 glissando глиссандо')],
    [counterPanel, uiText('контрапункт контрголос counterline')],
    [laneMenu, uiText('автоматизация automation pan expression громкость')],
    [tempoPanel, uiText('темп скорость bpm tempo')],
    [pianoPanel, uiText('метки цвета клавиши обозначения piano roll')],
    [arrangePanel, uiText('вставить такты аранжировка маркеры метки arrange bars markers')],
    [versionsPanel, uiText('история копия восстановить снимок партии versions checkpoint')],
    [dawPanel, uiText('выход midi трек daw mpe')],
    [monitorPanel, uiText('отсчет запись метроном metronome count in')],
    [projectSettings, uiText('название длина такты размер частота a4 bpm мастер проект settings')],
    [exportPanel, uiText('экспорт рендер wav midi mpe scala stems сохранение export bounce')],
    [etudePanel, uiText('примеры сравнить этюд 12 edo')],
    [listeningPanel, uiText('abx a/b слепая проба сравнение на слух слушать разница тест строи')],
    [motifPanel, uiText('ответ развитие темы motif')],
  ]);
  panelActions.push([
    'duplex',
    uiText('Живой обмен звуком по MCP'),
    'PCM',
    duplexPanel,
    false,
    uiText('поток live duplex sound возврат подключить клиент'),
  ]);
  const edits = new Set([
    nextNotePanel,
    shiftPanel,
    playChoices,
    repeatPanel,
    glidePanel,
    notePanel,
    typingPanel,
    bendPanel,
    harmonyPanel,
    toggleIntervals,
    counterPanel,
    motifPanel,
    morphPanel,
    intonationPanel,
    balancePanel,
    shapePanel,
    laneMenu,
    swingPanel,
    loopPanel,
    pianoPanel,
  ]);
  const projects = projectItems(false).filter((x) => x && x[3] !== commandPanel);
  if (window.LADA_VST)
    panelActions.unshift([
      'plug',
      uiText('Синтезатор и MIDI'),
      '',
      vstPanel,
      false,
      uiText('omnisphere au vst3 bend каналы патч инструмент'),
    ]);
  const hidden = window.LADA_VST
    ? [instrumentPanel, mixPanel, presetPanel, timbrePanel, mcpPanel, connectMcp, soundPanel, duplexPanel]
    : [];
  return [...panelActions, ...projects, ...editItems().filter((x) => x && edits.has(x[3]))]
    .filter((x) => !hidden.includes(x[3]))
    .map(([symbol, title, detail, run, blocked, words]) => ({
      symbol,
      title,
      detail,
      run,
      blocked,
      words: words || aliases.get(run) || '',
    }));
}
function revealTrack(id) {
  selectTrack(id);
  $('#tracks .chosen')?.scrollIntoView({ block: 'nearest' });
}
async function seekFromSearch(tick) {
  // Playing from beyond the active loop would send the cursor back to its start.
  const afterLoop = p.loop_on && tick >= p.loop_end;
  if (playing && afterLoop) await transport('pause');
  await transport('seek', tick);
  scrollXTick = clamp(tick - span * 0.22, 0, Math.max(0, tickTotal() - span));
  paint();
  updateHead();
  if (afterLoop) toast(uiText('Курсор за петлёй. Чтобы играть отсюда, отключите повтор клавишей L'));
}
function jumpAction(q) {
  const order = (title, detail, run, symbol = 'follow') => ({ symbol, title, detail, run });
  const unavailable = (title) => ({ symbol: 'follow', title, blocked: true });
  const pos = (tick) => order(uiText('Перейти к ') + timeAt(tick), tickText(tick), () => seekFromSearch(tick));
  let m = /^(?:(?:такт|bar)\s*)?(\d+)(?:\.(\d+)(?:\.(\d+))?)?$/.exec(q);
  if (m) {
    const [, bar, beat = 1, part = 1] = m.map((x) => (x === undefined ? undefined : Number(x)));
    if (bar < 1 || bar > p.bars) return unavailable(uiText('Выберите такт от 1 до ') + p.bars);
    if (beat < 1 || beat > p.beats_per_bar) return unavailable(uiText('Доля от 1 до ') + p.beats_per_bar);
    if (part < 1 || part > 4) return unavailable(uiText('Номер шестнадцатой от 1 до 4'));
    return pos(((bar - 1) * p.beats_per_bar + beat - 1 + (part - 1) / 4) * ppq);
  }
  m = /^(?:тик|tick|@)\s*(\d+)$/.exec(q);
  if (m)
    return +m[1] < tickTotal() ? pos(+m[1]) : unavailable(uiText('Допустимые тики от 0 до ') + (tickTotal() - 1));
  m = /^(?:(?:edo|эдо|строй)\s*(\d+)|(\d+)\s*(?:edo|эдо))$/.exec(q);
  if (m) {
    const n = +(m[1] || m[2]);
    return n >= 2 && n <= 600
      ? order(uiText('Примерить ') + n + ' EDO', fmt(1200 / n, 2) + ' ¢', () => tuningPanel(n), 'steps')
      : unavailable(uiText('Деление октавы от 2 до 600'));
  }
  m = /^(?:тембр|инструмент|instrument|patch)\s*#?(\d+)$/.exec(q);
  if (m) {
    const n = +m[1];
    return bank[n - 1]
      ? order(bank[n - 1].name, uiText('Тембр ') + n, () => instrumentPanel(n), 'wave')
      : unavailable(uiText('Выберите тембр от 1 до ') + bank.length);
  }
  if (/^(?:#|нота\s+|ноты\s+|notes?\s+|ids?\s+)\s*#?\d+(?:[ ,]+\s*#?\d+)*$/.test(q)) {
    const ids = new Set(q.match(/\d+/g).map(Number));
    for (const t of p.tracks) {
      const notes = t.notes.filter((n) => ids.has(n.id));
      if (!notes.length) continue;
      if (notes.length !== ids.size) return unavailable(uiText('Укажите существующие ноты одной дорожки'));
      const first = notes.reduce((a, b) => (a.start <= b.start ? a : b));
      const what = notes.length === 1 ? uiText('Нота #') + first.id : uiText('Выделить нот · ') + ids.size;
      return order(
        what + ' · ' + t.name,
        timeAt(first.start),
        () => {
          revealTrack(t.id);
          select([...ids]);
          focusNotes(notes.length > 1);
          return seekFromSearch(first.start);
        },
        'note',
      );
    }
    return unavailable(uiText('Нет нот с этими номерами'));
  }
}
function commandPanel(initial = '') {
  if (armed) {
    finishRecord();
    return queue.then(() => commandPanel(initial));
  }
  const started = revision;
  const actions = commandActions();
  const markers = p.markers.map((m) => ({
    symbol: 'follow',
    title: m.name,
    detail: uiText('Такт ') + m.bar,
    words: uiText('метка раздел marker'),
    run: () => seekFromSearch((m.bar - 1) * ppq * p.beats_per_bar),
  }));
  const tracks = p.tracks.map((t, i) => ({
    symbol: 'layers',
    title: t.name,
    detail: uiText('Дорожка ') + (i + 1),
    words: uiText('дорожка ') + (i + 1) + uiText(' трек партия track ') + t.id,
    run: () => revealTrack(t.id),
    color: color(t),
  }));
  const items = [...actions.slice(0, 4), ...markers, ...tracks, ...actions.slice(4)];
  modal(
    uiText('Найти команду или перейти'),
    uiText`<div id="commandBox" class="stack">
  <div class="row">${icon('search')}<input id="commandQuery" type="text" role="combobox" aria-controls="commandList" aria-expanded="true" aria-autocomplete="list" aria-label="Команда, метка, дорожка или позиция" maxlength="512" placeholder="Команда, метка, дорожка или позиция" autocomplete="off" spellcheck="false"><kbd>⌘K</kbd></div>
  <div id="jumpExamples"><button data-eg="3.2.1">Такт 3.2.1</button><button data-eg="тик 960">Тик 960</button><button data-eg="#1">Нота #1</button><button data-eg="31 EDO">31 EDO</button><button data-eg="тембр 305">Тембр 305</button></div>
  <div id="commandList" role="listbox" aria-label="Результаты поиска"></div>
  <div class="row"><small id="commandCount" aria-live="polite"></small><span class="spacer"></span><small>↑ ↓ Выбор　↵ Открыть　Esc Отмена</small></div></div>`,
    610,
  );
  const input = $('#commandQuery'),
    list = $('#commandList');
  let active = 0,
    results = [];
  const clean = (s) => s.toLowerCase().replaceAll('ё', 'е').trim();
  function rank(x, q, tokens) {
    const name = clean(x.title),
      hint = clean(x.words || ''),
      all = name + ' ' + hint + ' ' + clean(x.detail || '');
    if (!tokens.every((w) => all.includes(w))) return 0;
    return name === q
      ? 9
      : name.startsWith(q)
        ? 8
        : name.includes(q)
          ? 7
          : hint === q
            ? 6
            : tokens.every((w) => name.includes(w))
              ? 5
              : hint.startsWith(q)
                ? 4
                : 3;
  }
  function mark(index) {
    list.querySelector('[aria-selected=true]')?.setAttribute('aria-selected', 'false');
    active = index;
    const row = list.children[index];
    if (!row) {
      input.removeAttribute('aria-activedescendant');
      return;
    }
    row.setAttribute('aria-selected', 'true');
    input.setAttribute('aria-activedescendant', row.id);
    row.scrollIntoView({ block: 'nearest' });
  }
  function update() {
    const q = clean(input.value);
    const jump = jumpAction(q);
    const tokens = q.split(/\s+/);
    results = jump
      ? [jump]
      : !q
        ? items
        : items
            .map((x) => [x, rank(x, q, tokens)])
            .filter((x) => x[1])
            .sort((a, b) => b[1] - a[1])
            .map((x) => x[0]);
    list.innerHTML =
      results
        .map(
          (x, i) =>
            `<button role="option" aria-selected="false" tabindex="-1" id="cmdRow${i}" data-row="${i}" ${x.blocked ? 'disabled' : ''}>${icon(x.symbol, 17)}<span>${esc(x.title)}</span><small>${esc(x.detail || '')}</small></button>`,
        )
        .join('') || uiText('<p>Ничего не найдено. Попробуйте «Микшер» или «3.1.1».</p>');
    for (const [i, r] of results.entries())
      if (r.color) list.children[i].style.setProperty('--track', r.color);
    $('#commandCount').textContent = jump
      ? jump.blocked
        ? uiText('Проверьте ввод')
        : uiText('Переход')
      : uiText('Найдено · ') + results.length;
    list.scrollTop = 0;
    mark(results.findIndex((x) => !x.blocked));
  }
  function run(i) {
    const x = results[i];
    if (!x || x.blocked) return;
    if (started !== revision) return fail(uiText('Проект изменился. Откройте поиск заново'));
    close();
    Promise.resolve(x.run()).catch(fail);
  }
  input.oninput = update;
  input.onkeydown = (e) => {
    if (e.isComposing || !['ArrowUp', 'ArrowDown', 'Enter'].includes(e.key)) return;
    e.preventDefault();
    if (e.key === 'Enter') return run(active);
    if (active < 0) return;
    let next = active;
    do next = mod(next + (e.key === 'ArrowDown' ? 1 : -1), results.length);
    while (results[next].blocked);
    mark(next);
  };
  list.onclick = (e) => {
    const row = e.target.closest('button');
    if (row) run(+row.dataset.row);
  };
  for (const b of $$('#jumpExamples button'))
    b.onclick = () => {
      input.value = b.dataset.eg;
      update();
      input.select();
      input.focus();
    };
  input.value = typeof initial === 'string' ? initial : '';
  update();
  input.focus();
  input.select();
}
