let lastMaster = null;
function masterMessage(summary) {
  const { input, output } = summary;
  const reason = summary.reached
    ? ''
    : summary.peak_constrained
      ? uiText(' · ограничено пиками')
      : uiText(' · цель не достигнута');
  return `${fmt(input.integrated_lufs, 2)} → ${fmt(output.integrated_lufs, 2)} LUFS · ${fmt(output.true_peak_dbtp, 2)} dBTP${reason}`;
}
function masterDetails(job) {
  if (!job) return '';
  const info = job.master;
  return uiText`<details id="masterReport"><summary>Последний WAV　${esc(pathName(job.path))} · v${job.revision}</summary>
    <div>${esc(masterMessage(info))}</div>
    <small>Цель ${fmt(info.target.lufs, 1)} LUFS, до ${fmt(info.target.peak, 1)} dBTP · усиление ${signed(fmt(info.gain_db, 2))} дБ</small>
    <small>${info.reduction_db > 0 ? uiText('Ослабление до ') + fmt(info.reduction_db, 2) + uiText(' дБ · ') + fmt(info.reduced_ms / 1000, 3) + uiText(' с') : uiText('Динамика сохранена')}</small>
    <button class="action" id="sameMaster" type="button">Повторить настройки</button></details>`;
}
async function saveFile(format, opts = {}) {
  if (armed) finishRecord();
  await queue;
  const r = await rpc('save', { revision, title: p.title, format, ...opts });
  if (r?.job) renderProgress(r.job);
  else if (r) toast(uiText('Сохранено · ') + pathName(r.path));
}
function renderProgress(job) {
  $('#rendering').hidden = job.done;
  if (job.done) {
    if (job.error) toast(job.error + (job.stems ? uiText(' · готовые файлы сохранены') : ''), !job.cancelled);
    else if (job.master) {
      lastMaster = job;
      if ($('#lastMaster')) showMasterReport();
      toast(uiText('Сохранено · ') + pathName(job.path) + '\n' + masterMessage(job.master), false, 7200);
    } else toast(uiText('Сохранено · ') + pathName(job.path));
    return;
  }
  $('#jobTitle').textContent =
    (job.stems ? uiText('Дорожки') : uiText('Экспорт')) + ' · v' + job.revision + ' · ' + job.percent + '%';
  $('#jobProgress').value = job.percent;
}
function showMasterReport() {
  $('#lastMaster').innerHTML = masterDetails(lastMaster);
  if (!lastMaster) return;
  $('#sameMaster').onclick = () => {
    const settings = lastMaster.master.target;
    $('#normalize').checked = true;
    $('#targetLufs').value = settings.lufs;
    $('#targetPeak').value = settings.peak;
    $('#targetLimit').value = settings.limit_db;
    $('#normalize').onchange();
    $('#masterReport').open = false;
  };
}
// The cursor and selection are captured on opening. Project changes are
// rejected by the form's revision check. Marker ranges stop at the next marker.
function exportRanges() {
  const spans = new Map([
    ['all', [uiText('Весь проект'), 0, tickTotal()]],
    ['loop', [uiText('Только петля'), p.loop_start, p.loop_end]],
  ]);
  const sel = selNotes();
  if (sel.length)
    spans.set('selection', [
      uiText('Время выделения'),
      Math.min(...sel.map((n) => n.start)),
      Math.max(...sel.map((n) => n.start + n.duration)),
    ]);
  const pos = Math.floor(estimated());
  if (pos > 0 && pos < tickTotal()) spans.set('cursor', [uiText('От курсора до конца'), pos, tickTotal()]);
  const bar = p.beats_per_bar * ppq;
  const markers = p.markers.slice().sort((a, b) => a.bar - b.bar);
  for (const [i, m] of markers.entries()) {
    const next = markers[i + 1]?.bar ?? p.bars + 1;
    if (next > m.bar)
      spans.set('mark-' + m.bar, [m.bar + ' · ' + m.name, (m.bar - 1) * bar, (next - 1) * bar]);
  }
  return spans;
}
function exportPanel() {
  const ranges = exportRanges();
  form(
    uiText('Экспорт'),
    uiText`${window.LADA_VST ? uiText('<small id="pluginExportHint">Для WAV с выбранным инструментом используйте File → Export в FL Studio. Проект .lada переносит ноты и строй. Патч синтезатора хранится в проекте FL.</small>') : ''}
    <label>Формат<select id="format">
    ${window.LADA_VST ? '' : opt('wav', uiText('WAV · стерео, 48 кГц, 24 бита')) + opt('stems', uiText('Дорожки в отдельных WAV'))}
    ${opt('mid1', uiText('MIDI · именованные дорожки, тип 1'))}
    ${opt('mid', uiText('MIDI · общий поток, тип 0'))}
    ${opt('midstems', uiText('Дорожки в отдельных MIDI'))}
    ${opt('mpe', uiText('MPE · отдельный канал на ноту'))}
    ${opt('scala', uiText('MIDI со строем · TUN или Scala'))}
    ${opt('tun', uiText('Клавиши C–C · .tun для Omnisphere'))}
    ${opt('scl', uiText('Scala · шкала .scl'))}
    ${opt('kbm', uiText('Scala · клавиатура .kbm'))}
    ${opt('lada', window.LADA_VST ? uiText('Lada · ноты и строй') : uiText('Lada · проект со звуками'))}</select></label>
    <div class="fields" id="scope"><label>Дорожки<select id="stem">${opt('', uiText('Весь микс'))}${p.tracks.map((t) => opt(t.id, t.name)).join('')}</select></label>
    <label>Участок<select id="range">${[...ranges].map(([id, [label]]) => opt(id, label)).join('')}</select></label></div>
    <small id="exportLength"></small>
    <div id="cycleBox" class="stack">
    ${check('cycle', uiText('Один оборот участка для повтора без паузы'), false)}
    <small id="cycleHint" hidden></small></div>
    <div id="wavSettings" class="stack">
    ${check('normalize', uiText('Задать громкость WAV'), false)}
    <div id="normalizeBox" class="stack" hidden>
      <div class="fields three">${num('targetLufs', uiText('Цель, LUFS'), -16, -36, -8, 0.1)}${num('targetPeak', uiText('Предел, dBTP'), -1, -6, -0.5, 0.1)}
        <label>Ослабить пики<select id="targetLimit">${opt(0, uiText('Не ослаблять'))}${[1, 2, 3, 4, 5, 6].map((db) => opt(db, uiText('До ') + db + uiText(' дБ'))).join('')}</select></label>
      </div>
      <small id="masterHint"></small>
    </div>
    <div id="lastMaster"></div>
    </div>
    <p id="formatNote"></p>`,
    async () => {
      const format = $('#format').value;
      const opts = {};
      if (['wav', 'mid', 'mid1', 'stems', 'midstems', 'mpe', 'scala'].includes(format)) {
        if (!format.endsWith('stems') && $('#stem').value) opts.track = +$('#stem').value;
        if ($('#range').value !== 'all') {
          const [, from, to] = ranges.get($('#range').value);
          Object.assign(opts, { from, to });
        }
        if (['wav', 'stems'].includes(format) && $('#cycle').checked) opts.cycle = true;
        if (format === 'wav' && $('#normalize').checked) {
          opts.master = {
            lufs: +$('#targetLufs').value,
            peak: +$('#targetPeak').value,
            limit_db: +$('#targetLimit').value,
          };
        }
      }
      close();
      await saveFile(format, opts);
    },
    544,
    uiText('Выбрать файл'),
  );
  const showKeyboard = octavePanel($('#formatNote'));
  function info() {
    const f = $('#format').value;
    if (window.LADA_VST) $('#pluginExportHint').hidden = f === 'tun' || f === 'scala';
    showKeyboard(f === 'tun');
    $('#scope').hidden = ['lada', 'tun', 'scl', 'kbm'].includes(f);
    $('#exportLength').hidden = $('#scope').hidden;
    const [, from, to] = ranges.get($('#range').value);
    const audio = ['wav', 'stems'].includes(f);
    const cycle = audio && $('#cycle').checked;
    const frame = (tick) => Math.round(tempoClock().seconds(tick) * 48000);
    const frames = frame(to) - frame(from) + (audio && !cycle ? 144000 : 0);
    const duration = frames / 48000;
    $('#exportLength').textContent =
      uiText`${timeAt(from)} → ${timeAt(to)}　${fmt(duration, cycle ? 3 : 2)} с${audio ? ' · ' + fmt((frames * 6 + 44) / 1048576, 1) + uiText(' МиБ') + (f === 'stems' ? uiText(' на партию') : '') : ''}`;
    $('#cycleBox').hidden = !audio;
    $('#cycleHint').hidden = !cycle;
    $('#wavSettings').hidden = f !== 'wav';
    const normalize = f === 'wav' && $('#normalize').checked;
    const invalid = cycle && (to - from < ppq / 16 || (normalize && frames < 19200));
    $('#cycleHint').textContent = invalid
      ? to - from < ppq / 16
        ? uiText('Выберите участок длиной от 60 тиков.')
        : uiText('Для LUFS нужно от 0,4 с. Отключите настройку громкости или выберите участок длиннее.')
      : uiText`${frames} кадров, без хвоста. ${f === 'wav' ? uiText('Эхо и реверберация переносятся через стык.') : uiText('Все партии начинаются и заканчиваются синхронно.')}`;
    $('#form [type="submit"]').disabled = invalid;
    $('#normalizeBox').hidden = !normalize;
    for (const control of $$('#normalizeBox input,#normalizeBox select')) control.disabled = !normalize;
    $('#masterHint').textContent =
      (+$('#targetLimit').value
        ? uiText('Короткие пики можно сгладить в обоих каналах одновременно. ')
        : uiText('Одинаковое усиление всего файла сохраняет динамику. ')) +
      uiText('Приоритет у предела пиков. Итоговый уровень может оказаться ниже цели.');
    $('#stem').disabled = f.endsWith('stems');
    if (f.endsWith('stems')) $('#stem').value = '';
    $('#form [type="submit"]').textContent =
      f.endsWith('stems') || f === 'scala' || f === 'mpe' ? uiText('Выбрать папку') : uiText('Выбрать файл');
    $('#stem option').textContent =
      f === 'scala' || f === 'mpe' || f.endsWith('stems') ? uiText('Все партии') : uiText('Весь микс');
    $('#formatNote').textContent = {
      wav:
        uiText('В миксе учитываются M и S. У отдельной дорожки они игнорируются.') +
        (cycle ? '' : uiText(' Для затухания добавляются 3 секунды.')),
      stems:
        uiText('В выбранной папке появится новая папка с WAV одной длины. Включаются все партии с нотами на этом участке, даже заглушённые. Без эха и реверберации, панорама по центру, громкость 100%.'),
      mid: uiText('Требуется поддержка Pitch Bend и диапазона RPN. Для нот с изгибами, давлением или яркостью выделяются отдельные каналы, до 15 одновременно. Тембры заменяются ближайшими General MIDI.'),
      mid1: uiText('Один файл с отдельными партиями, названиями и метками. Каждая дорожка получает собственные каналы из 15 доступных. Требуется поддержка Pitch Bend и RPN.'),
      mpe: uiText('Каждой партии свой файл MIDI. В синтезаторе включите нижнюю зону MPE и диапазон ноты ±48 полутонов. До 14 одновременных нот на партию. Канал 10 свободен от нот.'),
      midstems:
        uiText('Каждая партия с нотами получит свой файл MIDI типа 0 и до 15 каналов. Включаются заглушённые партии. Загружайте файлы на отдельные многоканальные инструменты.'),
      scala:
        uiText('К каждому MIDI загрузите .tun или пару .scl и .kbm с тем же номером Map. Включены и заглушённые партии. Pitch Bend передаёт только поправки и изгибы.'),
      tun:
        octaveHint() + ' ' +
        uiText('Загрузите .tun в синтезатор и играйте напрямую. С Lada Roll или обычным MIDI из Lada получится двойная настройка.'),
      scl: uiText('Шкала задаёт деления октавы. Загрузите к ней клавиатуру .kbm или задайте частоту A4 на инструменте.'),
      kbm: uiText('Линейная карта для шкалы текущего EDO. Клавиша MIDI 69 соответствует опорной A4, соседние клавиши идут через один шаг. Для переноса самой мелодии выберите комплект с MIDI.'),
      lada: uiText('Файл содержит всю мелодию и WAV-инструменты. История изменений хранится в рабочей папке.'),
    }[f];
  }
  for (const id of ['format', 'range', 'cycle', 'normalize', 'targetLimit']) $('#' + id).onchange = info;
  showMasterReport();
  info();
}
