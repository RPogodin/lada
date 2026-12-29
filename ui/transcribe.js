// Local monophonic WAV import. A scan is an editable proposal. Only the
// form's Apply action sends its validated edits to the project.
function plotTranscription(canvas, report, edo) {
  const notes = report.edits.at(-1).notes;
  const w = canvas.clientWidth,
    h = canvas.clientHeight,
    s = window.devicePixelRatio || 1;
  canvas.width = Math.round(w * s);
  canvas.height = Math.round(h * s);
  const c = canvas.getContext('2d');
  c.scale(s, s);
  c.fillStyle = '#181a1f';
  c.fillRect(0, 0, w, h);
  const uncertain = new Set(report.uncertain_indices);
  const row = (n, cents = 0) => n.step + (((n.fine || 0) + cents) * edo) / 1200;
  let lo = Infinity,
    hi = -Infinity;
  for (const n of notes) {
    for (const delta of [0, ...(n.bend || []).map((b) => b.cents)]) {
      lo = Math.min(lo, row(n, delta));
      hi = Math.max(hi, row(n, delta));
    }
  }
  const span = Math.max(3, hi - lo);
  const x = (t) => 43 + ((w - 55) * (t - report.at)) / (report.to - report.at);
  const y = (k) => h / 2 - ((k - (lo + hi) / 2) / span) * (h - 34);
  c.font = '11px "SF Mono", Menlo, monospace';
  c.textBaseline = 'middle';
  const unit = Math.max(1, Math.ceil(span / 5));
  for (let k = Math.floor(lo); k <= Math.ceil(hi); k += unit) {
    const n = y(k);
    if (n < 6 || n > h - 6) continue;
    c.fillStyle = '#9ca3af';
    c.fillText(signed(k), 7, n);
    c.fillStyle = '#ffffff0f';
    c.fillRect(42, n, w - 54, 1);
  }
  const beat = ppq * Math.max(1, Math.ceil((report.to - report.at) / (ppq * 40)));
  for (let t = report.at; t < report.to; t += beat) {
    c.fillStyle = '#ffffff12';
    c.fillRect(Math.round(x(t)), 8, 1, h - 16);
  }
  notes.forEach((n, i) => {
    const col = uncertain.has(i) ? '#fac385' : '#87e3bf',
      left = x(n.start),
      right = x(n.start + n.duration);
    const top = y(row(n));
    c.fillStyle = col;
    c.fillRect(left, top - 3, Math.max(1.5, right - left - 1), 6);
    if (n.bend?.length) {
      c.strokeStyle = '#e8f5fb';
      c.lineWidth = 1.6;
      c.beginPath();
      for (const b of n.bend) c.lineTo(left + (right - left) * b.at, y(row(n, b.cents)));
      c.stroke();
    }
  });
}

async function transcribePanel(file = '') {
  if (armed) finishRecord();
  await queue;
  if (playing) await transport('pause');
  const base = revision,
    source = current(),
    pos = clamp(Math.round(at), 0, tickTotal() - 1);
  const metadata = await rpc(file ? 'inboxPhrase' : 'readPhrase', { revision: base, file, format: 'wav' });
  if (!metadata) return;
  if (dialog.open) close();
  const canAdd = p.tracks.length < 32;
  const jump = +clamp((0.61 * 1200) / p.edo, 3, 58).toFixed(2);
  form(
    uiText('Ноты из WAV · ') + p.edo + ' EDO',
    uiText`
    <div class="stack tight">
      <div class="row"><h3 id="phraseSource">${esc(metadata.name)}</h3><small>${fmt(metadata.seconds, 2)} с</small></div>
      <canvas id="phraseMap" aria-label="Ноты распознанной фразы по времени и ступеням"></canvas>
      <small id="detectSummary" role="status">Измеряю высоту…</small>
    </div>
    <div class="fields three tight">
      ${num('phraseOffset', uiText('Начать с, с'), 0, 0, Math.max(0, metadata.seconds - 0.1), 'any')}
      ${num('phraseSeconds', uiText('Длительность, с'), Math.min(30, Math.max(0.1, +metadata.seconds.toFixed(3))), 0.1, 30, 'any')}
      ${num('phraseAt', uiText('Вставить с тика'), pos, 0, tickTotal())}
      <label>Высота<select id="phrasePitch">
        ${opt('snap', uiText('Ступени ') + p.edo + ' EDO')}${opt('pitch', uiText('С поправкой, ¢'))}${opt('curve', uiText('С изгибами'))}
      </select></label>
      <label>Ритм<select id="phraseGrid">${opt(0, uiText('Как в записи'))}${[...$('#grid').options]
        .filter((o) => +o.value > 1)
        .map((o) => opt(o.value, o.textContent))
        .join('')}</select></label>
      <label>Дорожка<select id="phraseDest">${canAdd ? opt('new', uiText('Новая дорожка')) : ''}${p.tracks.map((t) => opt(t.id, t.name, !canAdd && t.id === source.id)).join('')}</select></label>
    </div>
    <details id="phraseDetails"><summary>Чувствительность и паузы</summary>
      <div class="fields three">${num('phraseJump', uiText('Смена ноты, ¢'), jump, 1, 400, 'any')}
      ${num('phraseFloor', uiText('Порог, дБ'), -34, -65, -12)}
      ${num('phraseMin', uiText('Мин. длина, мс'), 70, 40, 500)}</div>
      ${check('phraseLead', uiText('Сохранить паузу в начале'), false)}
    </details>
    <div class="row toneFlex">
      <button id="phraseOriginal" class="action" type="button">${icon('play', 14)}Запись</button>
      <button id="phraseResult" class="action" type="button">${icon('play', 14)}Ноты</button>
      <button id="phraseStop" class="action" type="button" aria-label="Остановить">${icon('stop', 14)}</button>
      ${check('phraseMix', uiText('В миксе'), false)}
      <span class="spacer"></span><small>${p.tempo?.length ? uiText('По карте темпа') : fmt(p.bpm, 1) + ' BPM'}</small>
    </div>
    <small>Для одного голоса без сопровождения. Сверьте результат на слух. Оранжевым помечены менее уверенные ноты. Существующие партии сохранятся.</small>`,
    async () => {
      if (!result || appliedKey !== JSON.stringify(read())) throw Error(uiText('Дождитесь обновления разбора'));
      const report = result;
      const first = p.next_note;
      stop();
      await edit(uiText('Ноты из WAV'), report.edits, () => {
        selectTrack(report.track);
        select(Array.from({ length: report.notes }, (_, i) => first + i));
        focusNotes(true);
      });
      toast(uiText('Добавлено нот · ') + report.notes);
    },
    660,
    uiText('Добавить ноты'),
  );
  const map = $('#phraseMap'),
    summary = $('#detectSummary'),
    ok = $('#form [type="submit"]');
  const selectors = [
    '#phraseOffset',
    '#phraseSeconds',
    '#phraseAt',
    '#phrasePitch',
    '#phraseGrid',
    '#phraseDest',
    '#phraseJump',
    '#phraseFloor',
    '#phraseMin',
    '#phraseLead',
  ];
  let seq = 0,
    live = true,
    timer,
    hideTimer,
    result = null,
    appliedKey = '',
    side = '';
  function read() {
    const dest = $('#phraseDest').value;
    return {
      revision: base,
      offset: +$('#phraseOffset').value,
      seconds: +$('#phraseSeconds').value,
      options: {
        ...(dest === 'new' ? { instrument: source.instrument } : { track: +dest }),
        at: +$('#phraseAt').value,
        mode: $('#phrasePitch').value,
        grid: +$('#phraseGrid').value,
        threshold_cents: +$('#phraseJump').value,
        floor_db: +$('#phraseFloor').value,
        min_ms: +$('#phraseMin').value,
        keep_silence: $('#phraseLead').checked,
      },
    };
  }
  function mark(which = '') {
    side = which;
    if (!map.isConnected) return;
    on('#phraseOriginal', side === 'original');
    on('#phraseResult', side === 'result');
  }
  function stop() {
    clearTimeout(hideTimer);
    mark();
    rpc('off', { token: 9809 }).catch(fail);
  }
  async function analyze(play) {
    clearTimeout(timer);
    const query = read(),
      request = ++seq;
    $('#dialogError').hidden = true;
    try {
      const data = await rpc('phraseNotes', { ...query, play, mix: $('#phraseMix').checked });
      if (!live || request !== seq || !map.isConnected) return;
      if (play) {
        const seconds = play === 'original' ? data.seconds : tempoClock().between(data.at, data.to);
        clearTimeout(hideTimer);
        mark(play);
        hideTimer = setTimeout(() => mark(), seconds * 1000);
      }
      if (play === 'original') {
        if (!result) timer = setTimeout(() => analyze(), 40);
        return;
      }
      result = data;
      appliedKey = JSON.stringify(query);
      plotTranscription(map, data, p.edo);
      summary.textContent =
        uiText`Нот ${data.notes} · проверить ${data.uncertain_indices.length} · до сетки в среднем ${fmt(data.mean_grid_distance_cents)} ¢` +
        (data.bars > p.bars ? uiText(' · проект до ') + data.bars + uiText(' тактов') : '') +
        (data.clipped_curves ? uiText(' · ограничено изгибов ') + data.clipped_curves : '');
      ok.disabled = $('#phraseResult').disabled = false;
    } catch (error) {
      if (!live || request !== seq || !map.isConnected) return;
      if (!play) {
        result = null;
        ok.disabled = $('#phraseResult').disabled = true;
        map.getContext('2d').clearRect(0, 0, map.width, map.height);
        summary.textContent = error.message;
      } else fail(error);
    }
  }
  function schedule() {
    ++seq;
    clearTimeout(timer);
    if (side) stop();
    ok.disabled = $('#phraseResult').disabled = true;
    result = null;
    summary.textContent = uiText('Измеряю высоту…');
    timer = setTimeout(() => analyze(), 110);
  }
  for (const selector of selectors) $(selector).oninput = schedule;
  $('#phraseOriginal').onclick = () => analyze('original');
  $('#phraseResult').onclick = () => analyze('result');
  $('#phraseMix').onchange = () => {
    if (side === 'result') analyze('result');
  };
  $('#phraseStop').onclick = () => {
    seq++;
    stop();
    if (!result) schedule();
  };
  whenPanelCloses(() => {
    live = false;
    clearTimeout(timer);
    clearTimeout(hideTimer);
    rpc('clearPhrase').catch(fail);
  });
  schedule();
}
