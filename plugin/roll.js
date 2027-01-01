// Loaded after the same editor scripts as Lada.app, before DOMContentLoaded.
window.LADA_VST = true;
let vstStatus,
  vstUnit,
  vstUnits = [],
  vstBusy = false;
let vstEntrySerial = 1;
let vstHeldSteps = [];
let vstTestState = null;
function vstClearTest() {
  if (!vstTestState) return;
  clearTimeout(vstTestState.timeout);
  const btn = $('#lrTest');
  if (btn) {
    btn.title = uiText('Проверка строя. Опора, затем одна ступень вверх');
    on('#lrTest', false);
  }
  if (vstTestState.table?.isConnected) $('#toast').hidden = true;
  vstTestState = null;
}
function vstTestLabel(test, line, pending = false) {
  const hz = (from, to) => fmt(from, 2) + ' → ' + fmt(to, 2) + uiText(' Гц');
  const cents = (d) => fmt(Math.abs(d) < 0.05 ? 0 : d, 1) + ' ¢';
  const rows = [[uiText('Цель'), hz(test.from, test.to), cents(test.cents)]];
  let hint = '';
  if (line.state === 'measured') {
    const heard = 1200 * Math.log2(line.to / line.from);
    rows.push([uiText('Выход'), hz(line.from, line.to), cents(heard)]);
    const delta = heard - test.cents;
    const sign = delta < -0.05 ? '−' : delta > 0.05 ? '+' : '';
    rows.push([uiText('Разница интервалов'), sign + cents(Math.abs(delta))]);
    if (Math.abs(delta) > 10) hint = uiText('Сверьте диапазон Bend в Lada и синтезаторе.');
  } else {
    hint = {
      checking: uiText('Измеряю звук инструмента…'),
      midi: uiText('Проверьте звук тюнером на канале-приёмнике MIDI.'),
      busy: uiText('Для замера остановите транспорт и отпустите клавиши.'),
      quiet: uiText('Слишком тихо. Проверьте громкость инструмента.'),
      unstable: uiText('Нет устойчивой высоты. Выберите простой звук без вибрато.'),
      timeout: uiText('Нет ответа. Проверьте, обрабатывает ли хост звук.'),
      unsupported: uiText('Для замера нужна частота дискретизации 24–192 кГц.'),
    }[line.state];
  }
  const lines = rows.map((row) => row.join('   '));
  if (hint) lines.push(hint);
  test.text = lines.join('\n');
  $('#lrTest').title = test.text;
  on('#lrTest', pending);
  toast(test.text, false, pending ? 4100 : 6900);
  const table = document.createElement('table');
  table.className = 'lrReading';
  for (const [label, ...values] of rows) {
    const row = table.insertRow();
    const head = document.createElement('th');
    head.scope = 'row';
    head.colSpan = 3 - values.length;
    head.textContent = label;
    row.append(head);
    for (const value of values) row.insertCell().textContent = value;
  }
  if (hint) {
    const cell = table.insertRow().insertCell();
    cell.colSpan = 3;
    cell.textContent = hint;
  }
  $('#toast').replaceChildren(table);
  test.table = table;
}
async function vstTestPair() {
  vstClearTest();
  const step = Math.min(4 * p.edo - 1, selNotes()[0]?.step ?? 0);
  const test = { unit: vstUnit?.id, rev: revision, track: trackID };
  vstTestState = test;
  const measure = test.unit !== 'midi';
  try {
    const answer = await rpc('vstTest', { revision, track: trackID, step, measure });
    if (vstTestState !== test) return;
    Object.assign(test, answer);
    if (answer.ticket == null) return vstTestLabel(test, { state: measure ? 'busy' : 'midi' });
    vstTestLabel(test, { state: 'checking' }, true);
    test.timeout = setTimeout(() => {
      if (vstTestState === test) {
        test.ticket = null;
        vstTestLabel(test, { state: 'timeout' });
      }
    }, 4000);
  } catch (e) {
    if (vstTestState === test) {
      vstClearTest();
      fail(e);
    }
  }
}
function vstAcceptsKeys() {
  const run = vstStatus?.options.run;
  return run === 'keys' || run === 'octave';
}
function vstEntryTarget() {
  if (!stepEntry || !vstAcceptsKeys() || playing || dialog.open) return 0;
  const o = vstStatus.options;
  if (!current().wave && !current().rift && !current().external && o.routing === 'tracks' && o.first + p.tracks.indexOf(current()) > 16) return 0;
  return vstEntrySerial;
}
function vstResetEntry(cancel = false) {
  vstEntrySerial = (vstEntrySerial + 1) >>> 0 || 1;
  vstHeldSteps = [];
  rpc('vstStep', { target: cancel ? 0 : vstEntryTarget(), track: trackID }).catch(fail);
}
function vstWriteChords(batch) {
  if (!batch || batch.target !== vstEntryTarget()) return;
  if (batch.lost) return toast(uiText('Слишком много MIDI-событий. Повторите последний аккорд.'), true);
  for (const chord of batch.chords) {
    const start = stepCursor ?? at;
    const duration = Math.min(noteLen(), tickTotal() - start);
    if (!stepEntry || duration <= 0) break;
    // FL already played these through the synth. Only write the notes.
    writeNotes(chord.map(([step, velocity]) => ({ step, velocity, start, duration })), uiText('Пошаговый ввод'));
    stepForward();
  }
}
function vstBoot(info) {
  vstStatus = info.plugin;
  $('#mixer').onclick = vstPanel;
  $('#mixer').title = uiText('Синтезатор и маршрутизация');
  $('#play').title = uiText('Прослушать партию. Во время воспроизведения FL Studio отключает или возвращает партию.');
  $('#stop').title = uiText('Остановить прослушивание. Транспорт FL продолжит идти.');
  $('#save').title = uiText('Сохранить отдельную копию .lada. Состояние синтезатора сохраняет FL Studio.');
  $('#gain').title = uiText('Множитель силы нажатия. При 80% передаётся исходная динамика.');
  $('label[for=gain]').textContent = uiText('Сила нот');
  $('#channel').insertAdjacentHTML('beforeend', `<div id="lrTrack"></div>`);
  $('.services').insertAdjacentHTML(
    'afterbegin',
    uiText`<button id="lrHelp" class="withText">${icon('plug', 16)}${uiEnglish ? 'Routing' : 'Подключение'}</button>`,
  );
  $('header').insertAdjacentHTML(
    'afterend',
    uiText`
    <section id="lrBar" aria-label="Синтезатор и MIDI">
    <div class="lrInstrument">${icon('wave', 18)}
      <button id="lrLocal" hidden></button>
      <select id="lrDest" aria-label="Выход инструмента"><option>Инструмент…</option></select>
    </div>
    <button id="lrShow" class="action" disabled title="Открыть редактор синтезатора">Окно синта</button>
    <span class="lrDivider"></span>
    <button id="lrRun" class="withText" title="Источник запуска">${icon('play', 13)}<span></span></button>
    <button id="lrOptions" class="withText" title="Каналы и диапазон Pitch Bend">${icon('layers', 15)}<span></span></button>
    <button id="lrBend" title="Pitch Bend в полутонах"></button>
    <span class="spacer"></span><button id="lrWarn" hidden></button>
    <button id="lrTest" class="withText" title="Проверка строя. Опора, затем одна ступень вверх">${icon('note', 14)}Тест</button>
    <button id="lrPanic" class="withText" title="Снять все ноты и сбросить предупреждения">${icon('stop', 13)}Стоп MIDI</button>
    </section>`,
  );
  $('#lrDest').onchange = async (e) => {
    if (vstBusy || !vstUnit) return;
    const field = e.target;
    vstBusy = true;
    field.disabled = true;
    try {
      vstSetUnit(await rpc('vstChoose', { id: field.value }));
    } catch (error) {
      field.value = vstUnit.id;
      rpc('vstUnits').then(vstSetUnit).catch(fail);
      fail(error);
    } finally {
      vstBusy = false;
      field.disabled = false;
    }
  };
  $('#lrLocal').onclick = () => rackPanel().catch(fail);
  $('#lrShow').onclick = () => {
    const t=current();
    if(t.rift)return riftPanel().catch(fail);
    if(t.wave)return wavePanel().catch(fail);
    if(t.external)return t.external.connected?
      rpc('rackShow',{track:t.id,revision}).catch(fail):rackPanel().catch(fail);
    return rpc('vstShow').then(vstSetUnit).catch(fail);
  };
  for (const id of ['lrRun', 'lrOptions', 'lrBend', 'lrHelp', 'lrWarn']) $('#' + id).onclick = vstPanel;
  for (const id of ['lrOptions','lrBend'])$('#'+id).onclick=()=>current().external?rackPanel():current().rift?riftPanel():current().wave?wavePanel():vstPanel();
  $('#lrPanic').onclick = () => {
    vstClearTest();
    releaseKeys(true);
    rpc('vstPanic')
      .then(() => toast(uiText('Ноты сняты')))
      .catch(fail);
  };
  $('#lrTest').onclick = vstTestPair;
  $('#bpm').title = uiText('Темп задаётся в FL Studio');
  $('#bpm').readOnly = true;
  rpc('vstUnits').then(vstSetUnit).catch(fail);
}
function vstSetUnit(unit) {
  if (vstTestState && unit.id !== vstTestState.unit) vstClearTest();
  if (unit.list) vstUnits = unit.list;
  if (!vstUnit || vstUnit.id !== unit.id || unit.list) {
    const select = $('#lrDest');
    const list = [...vstUnits];
    list.sort(
      (a, b) =>
        Number(b.name.includes('Omnisphere')) - Number(a.name.includes('Omnisphere')) ||
        a.name.localeCompare(b.name),
    );
    if (/^(au|v3)-/.test(unit.id) && !list.some((v) => v.id === unit.id))
      list.unshift({ id: unit.id, name: unit.name });
    const options = (prefix, name) => {
      const items = list.filter((v) => v.id.startsWith(prefix));
      return items.length
        ? `<optgroup label="${name}">${items.map((v) => opt(v.id, v.name)).join('')}</optgroup>`
        : '';
    };
    select.innerHTML =
      opt('monitor', uiText('Контрольный тон')) +
      opt('midi', uiText('MIDI → канал FL')) +
      options('au-', uiText('Инструменты Audio Unit')) +
      options('v3-', uiText('VST3 · выберите инструмент'));
    select.value = unit.id;
    select.title = unit.name;
    $('#lrShow').disabled = !/^(au|v3)-/.test(unit.id) || !!unit.error;
    $('#lrShow').textContent = unit.id.startsWith('au-')
      ? uiText('Окно AU')
      : unit.id.startsWith('v3-')
        ? uiText('Окно VST3')
        : uiText('Окно синта');
  }
  vstUnit = unit;
  if(ink.active)inkControls();
  vstLabels();
}
function vstRoutingText(w) {
  const reason = {
    bend: uiText('Нотам нужен разный Pitch Bend на одном канале. Одна из них оборвётся.'),
    gesture: uiText('Изгибу или экспрессии нужен отдельный канал. Одна из нот оборвётся.'),
    key: uiText('Один MIDI-номер звучит дважды на одном канале. Вторая нота прервёт первую.'),
    channels: uiText('Одновременных нот больше, чем выделенных каналов. Один из голосов оборвётся.'),
    capacity: uiText('Звучит больше 32 нот. Уменьшите число одновременных голосов.'),
  }[w.reason];
  return uiText('Такт ') + w.bar + '.' + w.beat + ' · ' + reason;
}
function vstRoutingPanel(w, first) {
  if (!w) return '';
  const title = esc(vstRoutingText(w));
  if (!w.suggestion) return `<small class="lrWarning">${title} ${vstRoutingHint(w)}</small>`;
  const name = w.suggestion === 'tracks' ? uiText('Канал на дорожку') : uiText('Канал на голос');
  const channels = first + '–' + (first + w.count - 1);
  return `<div id="lrAdvice">
    <small class="lrWarning">${title}</small>
    <button class="action" type="button" id="lrFit">${name} · ${channels}</button>
    <small id="lrCheck" hidden>${uiText('Настройте приём в синтезаторе на каналах')} ${channels}.</small>
  </div>`;
}
function vstRoutingHint(w) {
  if (w.suggestion) return uiText('Выберите независимые каналы в настройках MIDI.');
  return w.count > 16
    ? uiText('Сократите перекрытие нот или разнесите партии по экземплярам Lada Roll.')
    : uiText('Выберите меньший номер первого канала или сократите перекрытие нот.');
}
function vstWarning() {
  const o = vstStatus,
    u = vstUnit;
  if (!o || !u) return '';
  if (u.error) return u.error;
  if (u.auError) return uiText('Ошибка инструмента ') + u.auError;
  if (u.notice) return u.notice;
  if (u.lost) return uiText('FL не приняла события MIDI · ') + u.lost;
  if (o.missing) return uiText('Нет канала для нот · ') + o.missing;
  if (o.clipped) return uiText('Не хватает Bend · ') + o.clipped;
  if (o.steals && !o.warning) return uiText('Снято голосов · ') + o.steals;
  return '';
}
function vstLabels() {
  if (!vstStatus || !$('#lrBar')) return;
  const o = vstStatus.options;
  const label = (css, text) => {
    if ($(css).textContent !== text) $(css).textContent = text;
  };
  label('#lrRun span', {
    song: uiText('FL · т. ') + o.bar,
    gate: uiText('Триггер'),
    keys: uiText('Клавиши'),
    octave: 'C – C',
  }[o.run]);
  on('#lrRun', vstStatus.host);
  label(
    '#lrOptions span',
    {
      single: uiText('Канал ') + o.first,
      voices: uiText('Голоса ') + o.first + '–' + (o.first + o.channels - 1),
      tracks: uiText('По дорожкам'),
    }[o.routing],
  );
  label('#lrBend', 'Bend ±' + o.bend);
  if (vstStatus.bpm > 0 && $('#bpm').value !== String(vstStatus.bpm)) $('#bpm').value = vstStatus.bpm;
  const warn = vstWarning();
  const issue = vstStatus.warning;
  const badge = warn || (issue ? uiText('Обрыв · ') + issue.bar + '.' + issue.beat : '');
  const alert = $('#lrWarn');
  if (alert.hidden !== !badge) alert.hidden = !badge;
  label('#lrWarn', badge);
  const detail = issue ? vstRoutingText(issue) : '';
  const title = [warn, detail].filter(Boolean).join(' ');
  if (alert.title !== title) {
    alert.title = title;
    alert.setAttribute('aria-label', title);
  }
  vstTracks();
}
function vstNoun(n) {
  return n % 100 >= 11 && n % 100 <= 14
    ? uiText('нот')
    : n % 10 === 1
      ? uiText('нота')
      : n % 10 >= 2 && n % 10 <= 4
        ? uiText('ноты')
        : uiText('нот');
}
function vstTracks() {
  if (!p || !vstStatus || !$('#lrTrack')) return;
  const o = vstStatus.options;
  const track=current(),local=!!(track.external||track.wave||track.rift), ext=track.external;
  const text=(s,value)=>{const el=$(s);if(el.textContent!==value)el.textContent=value;};
  $('#lrLocal').hidden=!local;
  $('#lrDest').hidden=local;
  $('#channel').classList.toggle('hasInstrument',local);
  text('label[for=gain]',local?uiText('Громкость'):uiText('Сила нот'));
  $('#gain').title=local?uiText('Громкость'):uiText('Множитель силы нажатия. При 80% передаётся исходная динамика.');
  if (local) {
    text('#lrLocal',(ext?.name||(track.rift?'Rift · ':'Wave · ')+(track.patch_name||'Init'))+
      (ext&&!ext.connected?lab(' · Offline',' · Отключён'):''));
    $('#lrLocal').title=lab('Change this track’s instrument or use the main output','Сменить инструмент дорожки или вернуться к общему выходу');
    $('#lrShow').disabled=false;
    text('#lrShow',ext?ext.connected?uiText('Окно синта'):lab('Reconnect','Подключить'):track.rift?lab('Edit Rift','Окно Rift'):lab('Edit Wave','Окно Wave'));
    text('#lrOptions span',ext?uiText('Канал ')+'1'+(ext.channels>1?'–'+ext.channels:''):lab('Direct Hz','Частота, Гц'));
    if(ext)text('#lrBend','Bend ±'+ext.bend);
  } else if(vstUnit){
    $('#lrShow').disabled=!/^(au|v3)-/.test(vstUnit.id)||!!vstUnit.error;
    text('#lrShow',vstUnit.id.startsWith('au-')?uiText('Окно AU'):vstUnit.id.startsWith('v3-')?uiText('Окно VST3'):uiText('Окно синта'));
  }
  $('#lrBend').hidden=!!(track.wave||track.rift);
  const channel = (i) =>
    p.tracks[i]?.external?.name || ((p.tracks[i]?.wave || p.tracks[i]?.rift) && (p.tracks[i].patch_name || (p.tracks[i].rift?'Lada Rift':'Lada Wave'))) ||
    (o.routing === 'voices'
      ? uiText`Каналы ${o.first}–${o.first + o.channels - 1}`
      : o.routing === 'tracks' && i + o.first > 16
        ? uiText('Вне диапазона')
        : uiText`Канал ${o.first + (o.routing === 'tracks' ? i : 0)}`);
  $$('.trackSound').forEach((el, i) => {
    const text = channel(i) + ' · ' + p.tracks[i].notes.length + ' ' + vstNoun(p.tracks[i].notes.length);
    if (el.textContent !== text) el.textContent = text;
  });
  const help = channel(p.tracks.indexOf(current())) + (current().wave||current().rift||current().external ? '' : ' · ' + (vstUnit?.name || 'VST3'));
  if ($('#lrTrack').textContent !== help) $('#lrTrack').textContent = help;
}
function vstUpdate(data) {
  if (!data.plugin) return;
  const previousTempo = vstStatus?.bpm;
  vstStatus = data.plugin;
  if (previousTempo !== vstStatus.bpm && !data.restored && selected.size && !lastDoc?.supports_variations) {
    $('#varButton').hidden = !canVary();
  }
  const held = vstEntryTarget() ? data.held_steps || [] : [];
  if (held.join() !== vstHeldSteps.join()) {
    vstHeldSteps = held;
    paint();
  }
  if (data.unit) vstSetUnit(data.unit);
  else vstLabels();
  const test=vstTestState;
  if (test) {
    const result=data.tuning_test;
    if (data.restored || test.rev!==revision || test.track!==trackID) vstClearTest();
    else if (test.ticket!=null && result?.ticket===test.ticket) {
      clearTimeout(test.timeout);
      test.ticket=null;
      if (result.state==='cancelled') vstClearTest();
      else vstTestLabel(test,result);
    }
  }
  if (data.restored) {
    releaseKeys(false);
    selected.clear();
    if (dialog.open) dialog.close();
    rpc('refresh')
      .then((state) => {
        applyState(state);
        focusNotes(false);
      })
      .catch(fail);
  } else if (!data.playing && !data.state) {
    vstWriteChords(data.entry);
  }
}
function vstPanel() {
  const o = vstStatus.options;
  const issue = vstStatus.warning;
  const select = (id, label, pairs, chosen) =>
    `<label>${label}<select id="${id}">${pairs.map(([v, n]) => opt(v, n, chosen === v)).join('')}</select></label>`;
  const warn = vstWarning();
  form(
    uiText('Синтезатор и MIDI'),
    uiText`
    <div class="lrCurrent">${icon('wave', 20)}<b>${esc(vstUnit?.name || 'Lada Roll')}</b><span>${gridName()}</span></div>
    ${warn ? uiText`<small class="lrWarning">${esc(warn)}. Проверьте диапазон изгиба и количество независимых каналов. Сброс счётчика по кнопке «Стоп MIDI».</small>` : ''}
    ${vstRoutingPanel(issue, o.first)}
    <div class="fields">
    ${select(
      'lrMode',
      uiText('Запуск'),
      [
        ['song', uiText('Вместе с FL Studio')],
        ['gate', uiText('Пока удерживается нота')],
        ['keys', uiText('Только живые клавиши')],
        ['octave', uiText('Клавиши · C–C по ладу')],
      ],
      o.run,
    )}
    ${num('lrBarNo', uiText('Первый такт в FL'), o.bar, 1, 4096)}
    ${select(
      'lrRoute',
      uiText('Распределение'),
      [
        ['single', uiText('Один канал')],
        ['voices', uiText('Канал на голос')],
        ['tracks', uiText('Канал на дорожку')],
      ],
      o.routing,
    )}
    ${num('lrRange', uiText('Pitch Bend ± полутонов'), o.bend, 1, 24)}
    ${num('lrFirst', uiText('Первый MIDI-канал'), o.first, 1, 16)}
    ${num('lrCount', uiText('Каналов для голосов'), o.channels, 1, 16)}
    </div>
    <small id="lrModeText"></small><small id="lrRouteText"></small>
    <details class="lrInstructions"><summary>Как подключить Omnisphere или другой синтезатор</summary><b>Omnisphere внутри Lada</b>
    <p>Выберите Omnisphere в полосе над сеткой, откройте «Окно AU» и выберите патч. В MAIN задайте одинаковые BEND UP и DOWN по модулю. Значение должно совпадать с Bend здесь. Оставьте обычный строй, A4 = 440 Гц.</p>
    <b>Инструмент VST3</b><p>Выберите его в группе VST3, откройте «Окно VST3». Lada использует основной стереовыход. Если синтезатор не принимает изгибы, проверьте его версию Audio Unit.</p>\n    <b>Другой канал FL</b>
    <p>Выберите «MIDI → канал FL». В обёртке Lada задайте MIDI Output port, в обёртке синтезатора тот же Input port. Проверьте кнопку «Тест». Если FL отбрасывает Pitch Bend, используйте AU внутри Lada.</p>
    </details>`,
    async () => {
      vstStatus = await rpc('vstOptions', {
        run: $('#lrMode').value,
        routing: $('#lrRoute').value,
        bend: +$('#lrRange').value,
        first: +$('#lrFirst').value,
        channels: +$('#lrCount').value,
        bar: +$('#lrBarNo').value,
      });
      vstLabels();
    },
    590,
  );
  const showOctave = octavePanel($('#lrModeText'));
  function details() {
    const mode = $('#lrMode').value,
      route = $('#lrRoute').value;
    $('#lrBarNo').disabled = mode !== 'song';
    $('#lrCount').disabled = route !== 'voices';
    showOctave(mode === 'octave');
    $('#lrModeText').textContent = {
      song: uiText('Партия следует позиции и темпу FL. Такты отсчитываются от начала песни в размере Lada. Кнопка петли повторяет выделенный на линейке участок.'),
      gate: uiText('Поставьте длинную ноту в паттерне FL. Она запускает партию с начала и глушит её при отпускании.'),
      keys: uiText('Входные клавиши FL играют ступени подряд. MIDI 69 соответствует опоре. Кнопка ▶ в Lada запускает локальную партию.'),
      octave: octaveHint(),
    }[mode];
    $('#lrRouteText').textContent = {
      single:
        uiText('Для мелодии достаточно первого Part. Одновременные ноты с разными изгибами на одном канале сменяют друг друга.'),
      voices:
        uiText('Для аккордов задайте одинаковый патч и диапазон Bend на независимых Part, каждый на своём канале. В Omnisphere доступно до восьми Part.'),
      tracks:
        uiText('Порядок дорожек задаёт последовательные MIDI-каналы. Назначьте соответствующие Part в синтезаторе. Разные изгибы требуют разных каналов.'),
    }[route];
    if ($('#lrFit')) {
      const current = +$('#lrFirst').value === o.first && +$('#lrRange').value === o.bend;
      const fits = route === issue.suggestion && (route !== 'voices' || +$('#lrCount').value >= issue.count);
      $('#lrAdvice').hidden = !current || (route !== o.routing && !fits);
      $('#lrFit').hidden = fits;
      $('#lrAdvice .lrWarning').hidden = fits;
      $('#lrCheck').hidden = !fits;
    }
  }
  $('#lrMode').onchange = $('#lrRoute').onchange = details;
  for (const id of ['lrFirst', 'lrRange', 'lrCount']) $('#' + id).oninput = details;
  if ($('#lrFit')) {
    $('#lrFit').onclick = () => {
      $('#lrRoute').value = issue.suggestion;
      if (issue.suggestion === 'voices') $('#lrCount').value = issue.count;
      details();
      $('#lrRoute').focus();
    };
  }
  details();
}
