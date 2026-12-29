// Typed phrases and agent-proposed phrase edits use one Rust parser.
// Keeping the input text separate from the rendered result also lets us
// reject stale auditions without replacing the musician's unfinished text.
let typedLast = null;
function phrasePlot(canvas, data, highlight = -1) {
  const scale = Math.min(2, window.devicePixelRatio || 1);
  const w = canvas.clientWidth,
    h = canvas.clientHeight;
  canvas.width = Math.round(w * scale);
  canvas.height = Math.round(h * scale);
  const g = canvas.getContext('2d');
  g.setTransform(scale, 0, 0, scale, 0, 0);
  const draw = (color, x, y, a, b) => {
    g.fillStyle = color;
    g.fillRect(x, y, a, b);
  };
  g.font = '11px -apple-system,sans-serif';
  if (!data) return;
  const { notes, from, end, cells } = data;
  const interval = end - from,
    margin = 12;
  const xx = (t) => margin + ((w - margin * 2) * (t - from)) / interval;
  const range = notes.map((n) => n[0]);
  const low = Math.min(...range),
    high = Math.max(...range);
  const size = Math.max(1, high - low),
    bar = ppq * p.beats_per_bar;
  let previous = -50;
  if (high === low) {
    draw('#30373d', margin, h / 2 + 5, w - 2 * margin, 1);
  }
  if (high > low) {
    const first = Math.ceil(low / p.edo) * p.edo;
    for (let s = first; s <= high; s += p.edo)
      draw('#30373d', margin, h - 17 - ((s - low) / size) * (h - 43), w - margin * 2, 1);
  }
  for (let i = Math.ceil(from / ppq) * ppq; i < end; i += ppq) {
    const x = xx(i);
    const measure = i % bar === 0;
    if (!measure && (w * ppq) / interval < 7) continue;
    draw(measure ? '#3f484f' : '#272c31', Math.floor(x), 16, 1, h - 20);
    if (measure && x > previous + 34) {
      g.fillStyle = '#9ea8b5';
      g.fillText(uiText('Т. ') + (1 + i / bar), x + 4, 12);
      previous = x;
    }
  }
  if (highlight >= 0) {
    const x = xx(cells[highlight]);
    draw('#84dfbf16', x, 2, xx(cells[highlight + 1] ?? end) - x, h - 4);
  }
  const dh = clamp(((h - 27) / (size + 1)) * 0.82, 2, 13);
  for (const [step, tick, duration, velocity] of notes) {
    const x = xx(tick);
    const y = high > low ? h - 17 - ((step - low) / size) * (h - 43) : h / 2 + 5;
    const width = Math.max(1.6, xx(tick + duration) - x - 1.6);
    const active = tick === cells[highlight];
    g.globalAlpha = active ? 1 : 0.54 + velocity / 280;
    g.beginPath();
    g.roundRect(x, y - dh / 2, width, dh, Math.min(3, dh / 2));
    g.fillStyle = active ? '#e4ffef' : color(current());
    g.fill();
    g.globalAlpha = 1;
    const key = spelled(step).name;
    if (width > key.length * 7 + 9 && dh >= 10) {
      g.fillStyle = '#142824';
      g.fillText(key, x + 4, y + 3.5);
    }
  }
}
async function typingPanel() {
  if (armed) finishRecord();
  await queue;
  if (playing) await transport('pause');
  const rev = revision,
    track = current(),
    gridStep = noteLen(),
    rows = selNotes(),
    edo = p.edo;
  const start = Math.min(tickTotal() - 1, Math.max(0, Math.round(estimated())));
  const old = typedLast?.edo === edo ? typedLast : null;
  const units = Array.from($('#grid').options).filter((o) => o.value !== '1');
  modal(
    uiText('Набрать фразу · ') + edo + ' EDO',
    uiText`<div id="typeSheet">
    <div class="typeSetup">
      <label>Куда<select id="typeMode">${opt('append', track.name)}${p.tracks.length < 32 ? opt('layer', uiText('Копия тембра · новая дорожка')) : ''}${rows.length ? opt('replace', uiText('Заменить выделение · ') + rows.length) : ''}</select></label>
      <label>Начало, тики<input id="typeFrom" type="number" step="1" min="0" max="${tickTotal() - 1}" value="${start}" required></label>
      <label>Единица<select id="typeUnit">${units.map((o) => opt(o.value, o.textContent, +o.value === gridStep)).join('')}</select></label>
      <label>Длина, %<input id="typeGate" type="number" min="5" max="100" step="1" value="90" required></label>
      <label>Сила<input id="typePower" type="number" min="1" max="127" step="1" value="96" required></label>
    </div>
    <div class="row"><small class="spacer" id="typeHint">${esc(spellingHint())}</small>
      ${old ? uiText('<button class="action" id="typeReuse">Вернуть текст</button>') : ''}
      <button class="action" id="typeExample">Пример</button></div>
    <textarea id="typeText" rows="3" maxlength="8192" autocomplete="off" autocapitalize="off" spellcheck="false"
      aria-label="Запись мелодии" placeholder="A4 C5 E5:2 . 0,7@80"></textarea>
    <div class="typeCode"><span><b>0</b> шаг A4</span><span><b>C#5 Db5</b> ♯ и ♭</span>
      <span><b>C5^ D5v</b> ↑ и ↓</span><span><b>A4,E5</b> вместе</span><span><b>.</b> пауза</span><span><b>:2</b> длина</span><span><b>@80</b> сила</span></div>
    <div id="typeBar" class="row">
      <button id="typeDown" title="Октавой ниже" aria-label="Октавой ниже">${icon('left')}</button>
      <div id="typeKeys" role="group" aria-label="Добавить ноту"></div>
      <button id="typeUp" title="Октавой выше" aria-label="Октавой выше">${icon('right')}</button>
    </div>
    <div id="typeGraph"><canvas id="typePlot" aria-label="Фраза до вставки"></canvas><div id="typeMessage" role="status"></div></div>
    <div class="row"><small id="typeStats"></small><span class="spacer"></span><small id="typeCursor"></small></div>
    <div class="row typeBottom">
      <button class="action" id="typeSolo">${icon('play', 14)} Фраза</button>
      <button class="action" id="typeMix">${icon('layers', 14)} С миксом</button>
      <button id="typeStop" aria-label="Остановить" title="Стоп">${icon('stop', 14)}</button>
      <span class="spacer"></span>
      <button class="action" id="typeCopy" title="Скопировать проверенные параметры edit с dry_run">${icon('copy', 14)} Для MCP</button>
      <button class="primary" id="typeInsert" title="Вставить фразу · ⌘Enter">Вставить</button>
    </div>
  </div>`,
    826,
  );
  const panel = $('#typeSheet'),
    source = $('#typeText'),
    target = $('#typeMode'),
    startBox = $('#typeFrom');
  const live = () => dialog.open && panel.isConnected;
  const graph = $('#typePlot'),
    notice = $('#typeMessage'),
    stats = $('#typeStats'),
    cursor = $('#typeCursor');
  const solo = $('#typeSolo'),
    mix = $('#typeMix'),
    insert = $('#typeInsert'),
    copy = $('#typeCopy');
  let version = 0,
    timer,
    playingMode = '',
    handle,
    data = null,
    words = [],
    verified = null,
    layer = 0;
  function show(message = '', error = false) {
    notice.textContent = message;
    notice.hidden = !message;
    notice.classList.toggle('error', error);
  }
  function stop() {
    clearTimeout(handle);
    if (playingMode) rpc('off', { token: 9818 }).catch(fail);
    playingMode = '';
    solo.classList.remove('on');
    mix.classList.remove('on');
  }
  function writeText(text) {
    source.value = text;
    source.focus();
    source.setSelectionRange(text.length, text.length);
    request();
  }
  function keyRow() {
    $('#typeDown').disabled = layer <= -5;
    $('#typeUp').disabled = layer >= 3;
    const strip = $('#typeKeys');
    strip.innerHTML = Array.from({ length: edo + 1 }, (_, i) => {
      const step = layer * edo + i,
        key = spelled(step);
      return uiText`<button data-tone="${step}" class="${key.natural ? 'natural' : ''} ${inScale(step) && p.scale.length ? 'tone' : ''}"
        title="${esc(key.name)} · ${fmt(toHz(step), 2)} Гц"><b>${esc(key.name)}</b><small>${signed(step)}</small></button>`;
    }).join('');
    strip.scrollLeft = 0;
  }
  function build() {
    if (!live() || revision !== rev) throw Error(uiText('Партитура изменилась. Откройте ввод заново'));
    if (!source.value.trim()) return null;
    const invalid = $$('#typeSheet input').find((el) => !el.checkValidity());
    if (invalid) throw Error(uiText('Проверьте поле «') + invalid.parentElement.firstChild.textContent + '»');
    const actions = [];
    if (target.value === 'replace')
      actions.push({ op: 'delete', track: track.id, ids: rows.map((n) => n.id) });
    if (target.value === 'layer') actions.push({ op: 'clone_track', track: track.id, empty: true });
    const id = target.value === 'layer' ? p.next_track : track.id;
    actions.push({
      op: 'phrase',
      track: id,
      at: +startBox.value,
      unit: +$('#typeUnit').value,
      gate: +$('#typeGate').value / 100,
      velocity: +$('#typePower').value,
      steps: source.value.trim(),
    });
    return actions;
  }
  function plot() {
    if (!live()) return;
    if (!data) {
      phrasePlot(graph, null);
      cursor.textContent = '';
      return;
    }
    const at = source.selectionStart;
    const i = words.findIndex((w) => at >= w.index && at <= w.index + w[0].length);
    phrasePlot(graph, data, i);
    cursor.textContent = i < 0 ? '' : i + 1 + ' · ' + timeAt(data.cells[i]);
  }
  function request() {
    stop();
    verified = data = null;
    solo.disabled = mix.disabled = copy.disabled = insert.disabled = true;
    stats.textContent = '';
    clearTimeout(timer);
    const id = ++version;
    plot();
    if (!source.value.trim()) return show(uiText('Вводите ноты через пробел или нажимайте клавиши выше'));
    show(uiText('Проверяем фразу…'));
    timer = setTimeout(async () => {
      if (!live() || version !== id) return;
      try {
        const edits = build();
        const result = await rpc('typePhrase', { revision: rev, edits });
        if (!live() || version !== id || revision !== rev) return;
        data = result;
        verified = edits;
        words = [...source.value.matchAll(/[^\s|]+/gu)];
        show();
        plot();
        solo.disabled = copy.disabled = insert.disabled = false;
        mix.disabled = !result.audible;
        mix.title = result.audible ? uiText('Слушать вместе с проектом') : uiText('Эта партия заглушена в миксе');
        stats.textContent = uiText`${data.notes.length} нот · ${timeAt(data.from)} → ${timeAt(data.end)} · ${fmt(data.seconds, 2)} с${data.end > data.preview_to ? uiText(' · прослушивание до 45 с') : ''}`;
      } catch (e) {
        if (live() && version === id) show(e.message || String(e), true);
      }
    }, 110);
  }
  async function hear(mode) {
    if (!verified || !live() || window.LADA_AUDIO) {
      if (window.LADA_AUDIO) fail(uiText('Проверьте устройство вывода звука'));
      return;
    }
    const last = playingMode;
    stop();
    if (mode === last) return;
    const owner = version;
    playingMode = mode;
    try {
      const answer = await rpc('typePhrase', { revision: rev, edits: verified, listen: mode });
      if (!live() || owner !== version || playingMode !== mode) return;
      (mode === 'mix' ? mix : solo).classList.add('on');
      handle = setTimeout(() => {
        playingMode = '';
        solo.classList.remove('on');
        mix.classList.remove('on');
      }, 1000 * answer.preview_seconds);
    } catch (e) {
      if (live() && owner === version) {
        stop();
        fail(e);
      }
    }
  }
  source.oninput = request;
  source.onselect = source.onkeyup = source.onclick = plot;
  source.onkeydown = (e) => {
    if (e.code === 'Enter' && (e.metaKey || e.ctrlKey)) {
      e.preventDefault();
      e.stopPropagation();
      if (!insert.disabled && !e.repeat) insert.click();
    }
  };
  $('#typeMode').onchange = () => {
    if (target.value === 'replace') startBox.value = Math.min(...rows.map((n) => n.start));
    insert.textContent = target.value === 'replace' ? uiText('Заменить') : uiText('Вставить');
    request();
  };
  for (const el of $$('#typeSheet input, #typeUnit')) el.oninput = request;
  $('#typeExample').onclick = () => {
    const pitches = [0, 5, 7, 12, 10, 7, 3, 0].map((k) => spelled(Math.round((edo * k) / 12)).name);
    pitches[0] += ':2@106';
    pitches[3] += '^';
    pitches[6] += ':2';
    pitches[7] += ':2';
    if (edo === 19 || edo === 17 || edo === 31) {
      pitches[1] = 'C♯5';
      pitches[2] = 'D♭5';
    }
    const example = pitches.slice(0, 4).join(' ') + ' . | ' + pitches.slice(4).join(' ');
    if (!source.value.trim()) writeText(example);
    else writeText(source.value.trimEnd() + ' ' + example);
  };
  if (old) $('#typeReuse').onclick = () => writeText(old.text);
  $('#typeDown').onclick = () => {
    layer--;
    keyRow();
  };
  $('#typeUp').onclick = () => {
    layer++;
    keyRow();
  };
  $('#typeKeys').onclick = (e) => {
    const button = e.target.closest('[data-tone]');
    if (!button) return;
    const step = +button.dataset.tone;
    const before = source.value.slice(0, source.selectionStart);
    const after = source.value.slice(source.selectionEnd);
    const name = spelled(step).name;
    const token =
      (before.length && !/[\s,|]$/.test(before) ? ' ' : '') +
      name +
      (after.length && !/^[\s,:@|]/.test(after) ? ' ' : '');
    if (before.length + after.length + token.length > source.maxLength) return fail(uiText('Сократите текст фразы'));
    source.focus();
    source.setRangeText(token, source.selectionStart, source.selectionEnd, 'end');
    request();
    preview(step);
  };
  graph.onclick = (e) => {
    if (!data) return;
    const rect = graph.getBoundingClientRect();
    const tick =
      data.from + (data.end - data.from) * clamp((e.clientX - rect.left - 12) / (rect.width - 24), 0, 1);
    let i = 0;
    while (i + 1 < data.cells.length && data.cells[i + 1] <= tick) i++;
    const token = words[i];
    if (!token) return;
    source.focus();
    source.setSelectionRange(token.index, token.index + token[0].length);
    plot();
  };
  solo.onclick = () => hear('solo');
  mix.onclick = () => hear('mix');
  $('#typeStop').onclick = stop;
  copy.onclick = async () => {
    if (!verified) return;
    if (rev !== revision) return fail(uiText('Партитура изменилась'));
    const text = JSON.stringify({ revision: rev, dry_run: true, edits: verified });
    if (text.length > 65536) return fail(uiText('Команда с выделением не помещается в буфер. Сократите выделение'));
    try {
      if (!(await rpc('copySetup', { text }))) throw Error(uiText('Не удалось скопировать команду'));
      toast(uiText('Параметры edit для проверки скопированы'));
    } catch (e) {
      fail(e);
    }
  };
  insert.onclick = async () => {
    if (!verified || insert.disabled) return;
    const edits = verified,
      id = edits.at(-1).track;
    const first = p.next_note;
    if (revision !== rev) return fail(uiText('Партитура изменилась. Откройте ввод заново'));
    insert.disabled = true;
    stop();
    await enqueue(async () => {
      if (!live() || verified !== edits) return;
      const fresh = await rpc('edit', { revision: rev, label: uiText('Ввод фразы'), edits });
      if (live()) close();
      applyState(fresh);
      selectTrack(id);
      select(
        current()
          .notes.filter((n) => n.id >= first)
          .map((n) => n.id),
      );
      focusNotes(true);
    });
  };
  keyRow();
  request();
  source.focus();
  window.addEventListener('resize', plot);
  whenPanelCloses(() => {
    if (source.value.trim()) typedLast = { edo, text: source.value };
    version++;
    clearTimeout(timer);
    stop();
    window.removeEventListener('resize', plot);
  });
}
