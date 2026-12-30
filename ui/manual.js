// Trusted bundled documents only. The reader is shared with the single-file
// HTML guide. Every Markdown word, including code blocks, is escaped.
function ladaReader(host, books, api) {
  const q = (sel) => host.querySelector(sel);
  const esc = (text) =>
    String(text).replace(
      /[&<>"']/g,
      (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c],
    );
  const norm = (text) => text.toLowerCase().replaceAll('ё', 'е');
  const slug = (text) =>
    norm(text)
      .replace(/[^a-zа-я0-9]+/g, '-')
      .replace(/^-|-$/g, '');
  const entries = [];
  for (const [group, file, documentText] of books) {
    let entry,
      fence = false;
    for (const line of documentText.split(/\r?\n/)) {
      if (line.startsWith('```')) fence = !fence;
      const title = !fence && line.match(/^#{1,3} (.+)$/);
      if (title) {
        const label = title[1].trim();
        entry = { file, group, label, anchor: slug(label), lines: [] };
        entries.push(entry);
      } else if (entry) {
        // GitHub displays the linked PNG. The reader loads its bundled
        // counterpart on demand and never requests a Markdown image URL.
        if (!fence && /^!\[.*\]\((?:\.\.\/)?figures\/.+\.png\)$/.test(line)) continue;
        entry.lines.push(line);
      }
    }
  }
  const shortcuts = uiEnglish
    ? {
        'Lada Roll for FL Studio on Mac': [null, null, 'roll', 'plugin vst3 fl studio'],
        'Check the first two pitches': [null, null, 'meter', 'test tuner interval difference output pitch bend'],
        'Connect Omnisphere': [null, null, 'routing', 'synth routing AU pitch bend'],
        'Make your first melody': ['help', 'Keyboard shortcuts', 'editor', 'start notes song draw'],
        'Lada Wave': ['wave', 'Lada Wave', 'wave', 'synth oscillators presets unison harmonics envelope wavetable WAV'],
        'Track instruments': ['rack', 'Track instruments', '', 'VST3 Audio Unit plug-in Omnisphere synth editor'],
        'Effects': ['effects', 'Effects', 'effects', 'FX EQ equalizer compressor filter note track master'],
        'Continuum Roll': ['continuum', 'Continuum Roll', 'continuum', 'brush free pitch Z depth stroke expression sound'],
        'Start with five notes': ['fiveNotes', 'Five notes', 'five', 'guide pentatonic neutral third'],
        'Compare a phrase in context': ['variations', 'Phrase variations', 'variations', 'thirds sevenths selection bass pitch approach scoop neighbor tone repeats'],
        'Keep the original and insert an answer': ['variations', 'Phrase variations', 'insert-after', 'insert after duplicate repeat phrase call response copy'],
        'Hear the next note': ['nextNote', 'Next note', 'next-note', 'continue melody suggestions ending up down home color'],
        'Connect two notes': ['nextNote', 'Next note', null, 'between gap passing step rest melody'],
        'Choose a tuning': ['tuning', 'Choose tuning', 'tuning', 'pelog slendro 24 edo'],
        'Compare tunings by ear': ['listen', 'Compare A/B', 'listening', 'abx blind test'],
        'Explore the studies': ['etudes', 'Open études', 'etudes', 'examples 20 tunings'],
        'Find a command or note': ['commands', 'Find commands', 'commands', 'jump tick marker'],
        'Design a keyboard': ['piano', 'Grid and keys', null, 'labels fifths layout'],
        'See intervals on the roll': ['intervals', 'Show intervals', 'intervals', 'ratio consonance map'],
        'Type a phrase': ['typing', 'Type a phrase', 'typing', 'notation rest chord'],
        'Draw a continuous line': ['contour', 'Draw a line', 'contour', 'pitch curve sketch'],
        'Play from the computer keyboard': ['keyboard', 'Show keys', 'keyboard', 'isomorphic'],
        'Play a piano shape on a laptop': ['keyboard', 'Show keys', 'qwerty', 'piano controller C–C QWERTY'],
        'Record with a count-in': ['monitor', 'Recording settings', null, 'latency metronome'],
        'Connect a MIDI keyboard': ['midi', 'MIDI input', 'octave', 'controller C–C octave'],
        'Pitch, pressure and brightness': [
          'bend',
          'Note curves',
          'modulation',
          'pressure brightness vibrato aftertouch',
        ],
        'Glide into a note': ['glide', 'Plan a glide', 'glide', 'portamento legato slide'],
        'Tune a chord': ['intonation', 'Chord tuning', null, 'ratios just'],
        'Tune a phrase': ['balance', 'Phrase tuning', 'balance', 'anchor intonation'],
        'Morph between tunings': ['morph', 'Create a morph', null, 'interpolate bends'],
        'Find repeated motifs': ['repeats', 'Find repeats', null, 'search pattern'],
        'Vary a motif': ['motif', 'Motif variations', null, 'variation'],
        'Add a second voice': ['counterline', 'Second voice', null, 'harmony counterpoint'],
        'Arrange sections': ['arrange', 'Arrange', null, 'move copy bars'],
        'Shape the tempo': ['tempoMap', 'Tempo map', 'tempo', 'ramp bpm'],
        'Choose a sound': ['instruments', 'Instruments', 'bank', 'patches acoustic synthesis'],
        'Save a personal preset': ['presets', 'My instruments', 'presets', 'tags'],
        'Tune the partials': ['timbre', 'Tone controls', 'partials', 'harmonics spectrum'],
        'Build an instrument from WAV': ['sound', 'Sound and WAV', 'registers', 'sample zones'],
        'Transcribe a single voice': ['transcribe', 'Transcribe WAV', null, 'audio to notes'],
        'Mix the tracks': ['mixer', 'Mixer', 'mixer', 'loudness solo mute'],
        'Shape a track over time': ['automation', 'Automation', null, 'pan dynamics'],
        'Play an external synth': ['daw', 'MPE output', 'daw', 'CoreMIDI port'],
        'Save a portable project': ['versions', 'Versions', null, 'restore snapshot'],
        'Export audio': ['export', 'Export', 'master', 'wav lufs true peak stems'],
        'Play a scale in Omnisphere': ['export', 'Export', 'tun', 'TUN AnaMark keyboard C–C'],
        'Transfer a melody to a synth': ['export', 'Export', null, 'TUN Scala SCL KBM MIDI Map'],
        'Connect a local agent': ['connect', 'Connect MCP', null, 'setup'],
        'Build a part from takes': ['mcp', 'Review takes', 'assembly', 'comping phrases variants'],
        'Exchange audio with Sound': ['sound', 'Sound and WAV', null, 'chatgpt wav handoff'],
        'Live PCM exchange': ['live', 'Live audio', null, 'duplex stream invitation'],
        'Import an octave scale': ['scalaImport', 'Open a scale', null, 'scl scala kbm'],
      }
    : {
        'Перейти к ноте или найти команду': [
          'commands',
          'Быстрый переход',
          'commands',
          'поиск нот номер позиция тик метка',
        ],
        'Lada Roll для FL Studio': [null, null, 'roll', 'плагин VST3'],
        'Проверка двух нот': [null, null, 'meter-ru', 'тест тюнер разница интервалов выход pitch bend'],
        'Как правильно настроить Omnisphere': [null, null, 'routing', 'маршрутизация'],
        'Неравномерные строи': [null, null, 'tuning', 'слендро пелог'],
        'Сыграть первую фразу': ['help', 'Клавиши', 'editor', 'первая мелодия начало рисовать курсор'],
        'Начать с пяти нот': ['fiveNotes', 'Пять нот', 'five-ru', 'пентатоника пять нот нейтральная терция'],
        'Lada Wave': ['wave', 'Lada Wave', 'wave-ru', 'синтезатор пресеты осцилляторы гармоники огибающие унисон волновая таблица WAV'],
        'Инструмент дорожки': ['rack', 'Инструмент дорожки', '', 'VST3 Audio Unit плагин Omnisphere редактор синтезатор'],
        'Обработка': ['effects', 'Обработка', 'effects-ru', 'FX EQ эквалайзер компрессор фильтр ноты дорожка мастер'],
        'Continuum Roll': ['continuum', 'Continuum Roll', 'continuum-ru', 'континуум кисть мазок высота звук параметр глубина Z срез'],
        'Сравнить фразу в миксе': ['variations', 'Варианты фразы', 'variations-ru', 'терции септимы выделение бас подъезд вокал соседняя нота повторы'],
        'Вставить ответ после оригинала': ['variations', 'Варианты фразы', 'insert-after-ru', 'вставить следом фраза дубликат копия повтор оригинал'],
        'Подобрать следующую ноту': ['nextNote', 'Следующая нота', 'next-note-ru', 'продолжить мелодию окончание фразы подсказки микротон'],
        'Соединить две ноты': ['nextNote', 'Следующая нота', null, 'между проходящая нота шаг пауза мелодия'],
        'Услышать разницу': ['etudes', 'Этюды для 20 строев', 'etudes', 'слух примеры сравнение A/B'],
        'Сравнить строи на слух': [
          'listen',
          'Сравнение A/B',
          'listening',
          'abx слепая проба разница музыка 12 EDO',
        ],
        'Подстроить обертоны под строй': [
          'timbre',
          'Звучание инструмента',
          'partials',
          'спектр к сетке синтез частичные тоны обертоны тембр биения',
        ],
        'Как устроена высота': ['tuning', 'Выбрать строй', null, 'строй темперация тональность edo'],
        'Как читать названия нот': [
          'piano',
          'Сетка и клавиши',
          null,
          'диез бемоль квинта обозначения нотация стрелки',
        ],
        'Набрать фразу с клавиатуры': [
          'typing',
          'Набрать фразу',
          'typing',
          'ввод текстом строка нотация pitch имена ноты',
        ],
        'Нарисовать линию мелодии': [
          'contour',
          'Линия мелодии',
          'contour',
          'контур штрих рисунок глиссандо лад перо glide',
        ],
        'Скольжение между нотами': [
          'glide',
          'Проверить переходы',
          'glide',
          'легато портаменто изгиб slide glide',
        ],
        'Найти повторы мотива': [
          'repeats',
          'Найти повторы',
          null,
          'припев совпадения перенос поиск зеркальный ход motifs',
        ],
        'Сдвинуть ноты': [
          'nudge',
          'Сдвиг нот',
          null,
          'частота шаг ступень точный интервал дробь центы перенос транспозиция время тики сила shift transpose',
        ],
        'Прослушать выделение': [
          'hear',
          'Слушать фразу',
          null,
          'соло микс партия повтор петля проба выделенные ноты play selection audition',
        ],
        'Своя клавиатура для каждого строя': [
          'piano',
          'Сетка и клавиши',
          null,
          'piano roll ряды цвета метки',
        ],
        'Перейти из 12 EDO в 19 EDO прямо внутри припева': [
          'morph',
          'Переход между строями',
          null,
          'плавный морфинг',
        ],
        'Примерить шкалу Scala': ['scalaImport', 'Открыть шкалу', null, 'scl kbm'],
        'Настроить один аккорд': ['intonation', 'Проверить аккорд', null, 'интонация биения созвучие'],
        'Карта созвучий': [
          'intervals',
          'Показать карту',
          'intervals',
          'подсветка ступени опора дроби интервалы высоты',
        ],
        'Настроить целую фразу': [
          'balance',
          'Интонация фразы',
          'balance',
          'опора отношения подстройка интонация',
        ],
        Управление: ['help', 'Клавиши', null, 'комбинации горячие кнопки shortcuts команды'],
        'Записать фразу с отсчётом': ['monitor', 'Отсчёт и метроном', null, 'запись отсчет задержка latency'],
        'Пианино на клавиатуре ноутбука': ['keyboard', 'Игровая клавиатура', 'qwerty-ru', 'аппликатура пианино C–C QWERTY'],
        'Сыграть аккорд на клавиатуре компьютера': [
          'keyboard',
          'Игровая клавиатура',
          'keyboard',
          'раскладка аппликатура аккорд',
        ],
        'Ускорить фразу и замедлить концовку': ['tempoMap', 'Карта темпа', 'tempo', 'темп скорость bpm'],
        'Придать ноте характер': [
          'bend',
          'Кривые ноты',
          'modulation',
          'mpe pressure cc74 aftertouch slide вибрато изгиб высота давление яркость',
        ],
        'Изменить громкость дорожки по ходу фразы': [
          'automation',
          'Автоматизация',
          null,
          'автоматизация expression панорама',
        ],
        'Развить мотив': ['motif', 'Варианты мотива', null, 'повтор вариации'],
        'Услышать мелодию в два голоса': ['counterline', 'Второй голос', null, 'контрапункт контрмелодия'],
        'Собрать из фразы целую мелодию': [
          'arrange',
          'Разделы и дорожки',
          null,
          'переставить копировать такты',
        ],
        Фразировка: ['shape', 'Фразировка', null, 'легато свинг динамика'],
        'Тембры, звук и запись': [
          'instruments',
          'Инструменты',
          'bank',
          'тембр синтезатор библиотека пресеты сэмплы',
        ],
        'Свести дорожки': ['mixer', 'Микшер', 'mixer', 'микс громкость панорама peak LUFS dBTP'],
        'Мои инструменты': [
          'presets',
          'Мои инструменты',
          'presets',
          'библиотека сохранённые пресеты патчи тембры сохранить инструмент архив из файла',
        ],
        'Использовать тембр музыканта': [
          'presets',
          'Мои инструменты',
          null,
          'source saved preset инструменты mcp',
        ],
        'Подключить MIDI-клавиатуру': [
          'midi',
          'MIDI-вход',
          'octave-ru',
          'миди midi mpe контроллер каналы aftertouch C–C октава',
        ],
        'Сыграть партию через внешний синтезатор': [
          'daw',
          'Выход MPE',
          'daw',
          'DAW виртуальный порт CoreMIDI передать MIDI наружу',
        ],
        'Добавить свои записи': ['sound', 'Sound и WAV', null, 'семпл сэмпл sampler запись'],
        'Нарезать WAV на регистры': [
          'sound',
          'Sound и WAV',
          'registers',
          'регистры импорт нарезка сэмплов мультисэмпл пауза Sound ChatGPT multisample slices',
        ],
        'Несколько регистров в одном WAV': ['sound', 'Sound и WAV', null, 'sound_inbox scan slices WAV'],
        'Перенести мелодию из WAV': [
          'transcribe',
          'Распознать мелодию',
          null,
          'расшифровка транскрипция wav',
        ],
        'Сочинять с агентом': [
          'mcp',
          'Работа с агентом',
          null,
          'ИИ нейросеть нейронка MCP LLM ChatGPT Codex',
        ],
        'Получить варианты через обычный чат': [
          'mcp',
          'Задание для чата',
          null,
          'скопировать вставить ChatGPT обмен JSON без MCP текст нейросеть чат LLM',
        ],
        'Собрать партию из вариантов': [
          'mcp',
          'Работа с агентом',
          'assembly',
          'MCP сравнить дубли фрагмент начало конец объединить ответы',
        ],
        'Взять партию из другой мелодии': [
          'versions',
          'Именованные версии',
          null,
          'перенос импорт из файла фрагмент скопировать дорожку',
        ],
        'Сохранение и экспорт': ['export', 'Экспорт', null, 'сохранить файл wav midi stems'],
        'Сыграть лад в Omnisphere': ['export', 'Экспорт', 'tun-ru', 'TUN AnaMark клавиши C–C'],
        'Перенести мелодию в другой синтезатор': ['export', 'Экспорт', null, 'TUN Scala SCL KBM MIDI Map'],
        'Повторяемый фрагмент для другой программы': [
          'export',
          'Экспорт петли',
          null,
          'WAV оборот цикл стык без хвоста loop',
        ],
        'Задать громкость готового WAV': [
          'export',
          'Экспорт WAV',
          'master',
          'мастеринг нормализация пики LUFS dBTP true peak',
        ],
        'Быстрый выбор строя': ['tuning', 'Выбрать строй', null, 'рейтинг популярность топ 20'],
        'Библиотека акустики': ['instruments', 'Инструменты', null, 'VSCO лицензии'],
        Подключить: ['connect', 'Подключение MCP', null, 'MCP Codex конфигурация установка'],
        'Обмен с Sound': ['sound', 'Sound и WAV', null, 'ChatGPT плагин запрос'],
        'Живой обмен звуком с локальным клиентом': [
          'live',
          'Живой обмен',
          null,
          'дуплекс поток sound_live клиент pcm live mcp приглашение',
        ],
        'Живой обмен PCM': ['live', 'Живой обмен', null, 'дуплекс поток sound_live offer клиент приглашение'],
        'Что сказать агенту': ['mcp', 'Работа с агентом', null, 'промпт задание варианты'],
      };
  if (entries[0].file === 'README.md' && entries[0].label === 'Lada') {
    const about = entries.shift();
    about.label = 'О программе';
    entries.splice(
      entries.findIndex((x) => x.file !== 'README.md'),
      0,
      about,
    );
  }
  entries.forEach((entry, index) => {
    const [command, action, picture, extra = ''] = shortcuts[entry.label] || [];
    entry.index = index;
    entry.command = command;
    entry.action = action;
    entry.picture = picture;
    entry.title = norm(entry.label);
    entry.hints = norm([action, extra].join(' '));
    entry.plain = entry.lines
      .join(' ')
      .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
      .replace(/[`*|]/g, '')
      .replace(/\s+/g, ' ')
      .trim();
    entry.text = norm(entry.plain);
  });
  const button = (attr, label) => `<button type="button" ${attr}>${label}</button>`;
  const svg = (path) =>
    `<svg width="17" height="17" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${path}</svg>`;
  const glass = svg('<circle cx="8.5" cy="8.5" r="5.6"/><path d="M13 13l4 4"/>');
  const arrow = (next) => svg(`<path d="${next ? 'M7 4l6 6-6 6' : 'M13 4l-6 6 6 6'}"/>`);
  host.innerHTML = uiText`<div class="bookTools">
    <div class="bookSearch">${glass}<input type="search" placeholder="Поиск по руководству" aria-label="Найти в руководстве" id="bookSearch" autocomplete="off" spellcheck="false" maxlength="96"></div>
    <div class="bookHeading"><div class="bookSteps">
    ${button(uiText('id="bookPrev" aria-label="Предыдущая статья"'), arrow(false))}
    ${button(uiText('id="bookNext" aria-label="Следующая статья"'), arrow(true))}</div>
    <span id="bookTrail"></span>
    ${button('id="bookRoute" class="bookRoute" hidden', '')}</div>
    </div>
    <div class="bookContent"><div class="bookAside">
    <span id="bookCount" role="status"></span>
    <nav id="bookList" aria-label="Статьи"></nav></div>
    <article id="bookArticle" aria-label="Текст статьи" tabindex="0"></article></div>`;
  const input = q('#bookSearch'),
    list = q('#bookList'),
    page = q('#bookArticle'),
    route = q('#bookRoute');
  let words = [],
    results = entries,
    current = entries.find((x) => x.index === api.initial) || entries[0];
  const mark = (text) => {
    if (!words.length) return esc(text);
    const small = norm(text);
    let out = '',
      pos = 0;
    while (pos < small.length) {
      let next = small.length,
        n = 0;
      for (const w of words) {
        const i = small.indexOf(w, pos);
        if (i !== -1 && (i < next || (i === next && w.length > n))) {
          next = i;
          n = w.length;
        }
      }
      out += esc(text.slice(pos, next));
      if (n) out += '<mark>' + esc(text.slice(next, next + n)) + '</mark>';
      pos = next + n;
    }
    return out;
  };
  function local(href) {
    const [path, fragment] = href.split('#');
    const file = path.split('/').pop() || current.file;
    return entries.find((x) => x.file === file && (!fragment || x.anchor === slug(fragment)));
  }
  function inline(s) {
    let out = '',
      pos = 0;
    for (const token of s.matchAll(/`([^`]+)`|\*\*([^*]+)\*\*|\[([^\]]+)\]\(((?:[^()]|\([^()]*\))+)\)/g)) {
      const [full, code, bold, label, url] = token;
      out += mark(s.slice(pos, token.index));
      if (code) out += '<code>' + mark(code) + '</code>';
      else if (bold) out += '<strong>' + mark(bold) + '</strong>';
      else {
        const target = local(url);
        if (target) out += button(`class="bookLink" data-doc="${target.index}"`, mark(label));
        else if (url.startsWith('https://')) {
          out += api.go
            ? button(
                uiText`class="bookLink" data-address="${esc(url)}" title="Скопировать адрес · ${esc(url)}"`,
                mark(label) + ' ↗',
              )
            : `<a target="_blank" rel="noopener noreferrer" href="${esc(url)}">${mark(label)} ↗</a>`;
        } else out += mark(label) + ' <code>' + mark(url.split('/').pop()) + '</code>';
      }
      pos = token.index + full.length;
    }
    return out + mark(s.slice(pos));
  }
  function blocks(lines) {
    let out = '',
      i = 0;
    const copy = button('class="bookCopy" data-copy', uiText('Копировать'));
    while (i < lines.length) {
      const line = lines[i++].trim();
      if (!line) continue;
      if (line.startsWith('```')) {
        const code = [];
        while (i < lines.length && !lines[i].startsWith('```')) code.push(lines[i++]);
        i++;
        out += `<div class="bookExcerpt"><div>${esc(line.slice(3).toUpperCase())}${copy}</div><pre>${mark(code.join('\n'))}</pre></div>`;
      } else if (line.startsWith('|')) {
        const row = (str, cell) =>
          '<tr>' +
          str
            .trim()
            .slice(1, -1)
            .split('|')
            .map((txt) => `<${cell}>${inline(txt.trim())}</${cell}>`)
            .join('') +
          '</tr>';
        out += '<div class="bookTable"><table><thead>' + row(line, 'th') + '</thead><tbody>';
        if (/^\|[-:| ]+\|$/.test(lines[i])) i++;
        while (i < lines.length && lines[i].startsWith('|')) out += row(lines[i++], 'td');
        out += '</tbody></table></div>';
      } else if (line.startsWith('> ')) {
        out += uiText`<div class="bookExcerpt"><div>Пример${copy}</div><blockquote>${inline(line.slice(2))}</blockquote></div>`;
      } else if (/^(?:\d+\.|-) /.test(line)) {
        const ordered = line[0] !== '-',
          tag = ordered ? 'ol' : 'ul',
          item = ordered ? /^\d+\. / : /^- /;
        out += '<' + tag + '>';
        i--;
        while (i < lines.length && item.test(lines[i]))
          out += '<li>' + inline(lines[i++].replace(item, '')) + '</li>';
        out += '</' + tag + '>';
      } else out += '<p>' + inline(line) + '</p>';
    }
    return out;
  }
  function updateList() {
    let group = '',
      html = '';
    for (const entry of results) {
      if (!words.length && group !== entry.group) {
        group = entry.group;
        html += '<h3>' + esc(group) + '</h3>';
      }
      let extra = '';
      if (words.length) {
        const hit = Math.min(...words.map((w) => entry.text.indexOf(w)).filter((n) => n >= 0));
        if (hit !== Infinity) {
          const a = Math.max(0, hit - 32),
            b = a + 97;
          extra =
            '<small>' +
            (a ? '…' : '') +
            mark(entry.plain.slice(a, b)) +
            (entry.text.length > b ? '…' : '') +
            '</small>';
        }
      }
      html += button(`data-entry="${entry.index}"`, `<span>${mark(entry.label)}</span>${extra}`);
    }
    list.innerHTML =
      html || uiText('<div class="bookEmpty">Попробуйте другое слово или название команды.</div>');
    q('#bookCount').textContent = words.length
      ? uiText('Результаты · ') + results.length
      : uiText('Содержание');
    list.scrollTop = 0;
  }
  function display(entry, moveToHit = false) {
    host.classList.remove('bookZoom');
    q('#bookPrev').disabled = results.indexOf(entry) <= 0;
    q('#bookNext').disabled = !entry || results.indexOf(entry) === results.length - 1;
    route.hidden = true;
    q('#bookTrail').textContent = entry ? entry.group : '';
    if (!entry) {
      page.innerHTML = uiText('<p class="bookEmpty">Нет подходящих статей.</p>');
      return;
    }
    current = entry;
    api.remember?.(entry.index);
    const link = q(`[data-entry="${entry.index}"]`);
    list.querySelector('[aria-current]')?.removeAttribute('aria-current');
    link?.setAttribute('aria-current', 'page');
    link?.scrollIntoView({ block: 'nearest' });
    if (entry.command && api.go) {
      route.hidden = false;
      route.textContent = entry.action + ' →';
      route.onclick = () => api.go(entry.command);
    }
    const figure = entry.picture
      ? uiText`<button type="button" class="bookImage" aria-expanded="false" title="Увеличить снимок" aria-label="Увеличить снимок"><img alt="${esc(entry.label)}"></button>`
      : '';
    const pos = results.indexOf(entry);
    const more = results[pos + 1];
    page.innerHTML =
      '<h2>' +
      mark(entry.label) +
      '</h2>' +
      (!words.length ? figure : '') +
      blocks(entry.lines) +
      (words.length ? figure : '') +
      (more ? button('class="bookMore" data-next', mark(more.label) + ' →') : '');
    page.scrollTop = 0;
    const reveal = () => {
      if (!moveToHit || !words.length) return;
      const first = page.querySelector('mark');
      if (first && !first.closest('h2')) {
        const box = first.getBoundingClientRect();
        const viewport = page.getBoundingClientRect();
        if (box.bottom > viewport.bottom - 35) page.scrollTop += box.top - viewport.top - 54;
      }
    };
    if (figure) {
      const img = q('.bookImage img');
      api
        .picture(entry.picture)
        .then((source) => {
          if (img.isConnected) img.src = source;
        })
        .catch(() => img.parentElement?.remove());
    }
    reveal();
  }
  function jumpTo(index) {
    input.value = '';
    words = [];
    results = entries;
    updateList();
    display(entries[index] || entries[0]);
  }
  function search() {
    words = [...new Set(norm(input.value).trim().split(/\s+/).filter(Boolean))].slice(0, 10);
    if (!words.length) {
      jumpTo(current.index);
      return;
    }
    const weights = new Map();
    for (const entry of entries) {
      let rank = 0;
      for (const w of words) {
        if (entry.title.includes(w)) rank += 8;
        else if (entry.hints.includes(w)) rank += 5;
        else if (entry.text.includes(w)) rank += 1;
        else {
          rank = 0;
          break;
        }
      }
      if (rank) weights.set(entry, rank);
    }
    results = [...weights.keys()].sort((a, b) => weights.get(b) - weights.get(a));
    updateList();
    display(results[0], true);
  }
  function step(delta) {
    const target = results[results.indexOf(current) + delta];
    if (target) display(target, true);
  }
  function focus() {
    input.focus();
    input.select();
  }
  list.onclick = (e) => {
    const button = e.target.closest('[data-entry]');
    if (button) display(entries[Number(button.dataset.entry)], true);
  };
  page.onclick = async (e) => {
    const control = e.target.closest('button');
    if (!control) return;
    if (control.matches('[data-doc]')) jumpTo(Number(control.dataset.doc));
    else if (control.matches('[data-next]')) step(1);
    else if (control.matches('.bookImage')) {
      const large = control.getAttribute('aria-expanded') !== 'true';
      control.setAttribute('aria-expanded', large);
      control.title = large ? uiText('Уменьшить снимок') : uiText('Увеличить снимок');
      control.setAttribute('aria-label', control.title);
      host.classList.toggle('bookZoom', large);
      control.scrollIntoView({ block: 'nearest' });
    } else if (control.matches('[data-copy],[data-address]')) {
      const address = control.dataset.address;
      const text = address || control.closest('.bookExcerpt').lastElementChild.textContent;
      const label = control.innerHTML;
      try {
        control.disabled = true;
        await api.copy(text);
        control.textContent = address ? uiText('Адрес скопирован') : uiText('Скопировано');
      } catch {
        const pick = document.createElement('textarea');
        pick.readOnly = true;
        pick.className = 'bookFallback';
        pick.value = text;
        pick.setAttribute('aria-label', uiText('Выделено для копирования'));
        control.closest('.bookExcerpt')?.querySelector('.bookFallback')?.remove();
        (control.closest('.bookExcerpt') || control.parentElement).append(pick);
        pick.focus();
        pick.select();
        control.textContent = '⌘C / Ctrl+C';
      }
      setTimeout(() => {
        control.innerHTML = label;
        control.disabled = false;
      }, 1600);
    }
  };
  q('#bookPrev').onclick = () => step(-1);
  q('#bookNext').onclick = () => step(1);
  input.oninput = search;
  host.onkeydown = (e) => {
    if ((e.metaKey || e.ctrlKey) && e.code === 'KeyF') {
      e.preventDefault();
      focus();
    } else if (e.key === 'Escape' && host.classList.contains('bookZoom')) {
      e.preventDefault();
      const image = q('.bookImage');
      if (image) image.click();
      else host.classList.remove('bookZoom');
    } else if (e.target === input) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        step(e.key === 'ArrowDown' ? 1 : -1);
      } else if (e.key === 'Enter') {
        e.preventDefault();
        page.focus();
      } else if (e.key === 'Escape' && input.value) {
        e.preventDefault();
        jumpTo(current.index);
      }
    }
  };
  updateList();
  display(current);
  if (api.go) focus();
}
