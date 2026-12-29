// A lane is a full proposed score. The human chooses a track from each
// score, then paints non-overlapping intervals. Rust owns every audio event.
let assemblyHead = null;
function updateAssemblyHead() {
  if (!assemblyHead?.isConnected) return;
  const fraction =
    (at - Number(assemblyHead.dataset.from)) /
    (Number(assemblyHead.dataset.to) - Number(assemblyHead.dataset.from));
  assemblyHead.hidden = !playing || !comparing || !dialog.open || fraction < 0 || fraction >= 1;
  if (!assemblyHead.hidden) assemblyHead.style.left = fraction * 100 + '%';
}

function paintSpan(spans, index, source, from, to) {
  const result = [];
  for (const s of spans) {
    if (s.to <= from || s.from >= to) {
      result.push(s);
      continue;
    }
    if (s.from < from) result.push({ ...s, to: from });
    if (s.to > to) result.push({ ...s, from: to });
  }
  if (index >= 0) result.push({ take_index: index, source_track: source, from, to });
  result.sort((a, b) => a.from - b.from);
  const merged = [];
  for (const s of result) {
    const last = merged.at(-1);
    if (
      last &&
      last.to === s.from &&
      last.take_index === s.take_index &&
      last.source_track === s.source_track
    )
      last.to = s.to;
    else merged.push({ ...s });
  }
  return merged;
}
async function assemblyPanel(review, feedback) {
  if (armed) finishRecord();
  await queue;
  if (playing || comparing) {
    comparing = false;
    await transport('stop');
  }
  const keys = { revision: review.revision, id: review.id };
  const { versions, from, to } = await rpc('assemblyOpen', keys);
  if (!dialog.open || !$('#agentBody')) {
    await rpc('assemblyClose', keys);
    return;
  }
  const choices = review.takes,
    source = review.track || trackID,
    beat = ppq,
    bar = p.beats_per_bar * beat,
    total = to - from;
  const ink = ['#8cdea9', '#c8aeff', '#f4be84', '#89bef9'];
  const sourceName = (i) => (i < 0 ? uiText('Оригинал') : choices[i].name);
  const preferred = versions.map(
    (v) =>
      v.tracks.find((t) => t.track === source)?.track ??
      v.tracks.find((t) => t.notes)?.track ??
      v.tracks[0].track,
  );
  const title = (i) => esc(sourceName(i));
  const lane = (i, select) => uiText`<div class="asRow" style="--ink:${i < 0 ? '#abbbc7' : ink[i]}">
    <div><b title="${title(i)}">${title(i)}</b>${select}</div>
    <canvas data-as-lane="${i}" tabindex="0" aria-label="${title(i)} · выбрать часть такта" title="Протяните мышью или используйте стрелки и Enter"></canvas>
    <button class="action" data-as-all="${i}" title="${i < 0 ? uiText('Вернуть весь исходный фрагмент') : uiText('Взять весь фрагмент из «') + title(i) + '»'}">${i < 0 ? uiText('Сброс') : uiText('Всё')}</button>
    </div>`;
  modal(
    uiText('Собрать партию из вариантов'),
    uiText`
    <div id="assembly">
    <div class="row asSetup">
      <label>Куда<select id="asDest">
       ${p.tracks.map((t) => opt(t.id, '#' + t.id + ' ' + t.name, t.id === source)).join('')}
       ${p.tracks.length < 32 ? opt('', uiText('Новая дорожка')) : ''}
      </select></label>
      <label>Шаг выделения<select id="asUnit">
        ${[
          [bar, uiText('Такт')],
          [beat, '1/4'],
          [beat / 2, '1/8'],
          [beat / 3, uiText('1/8 триоль')],
          [beat / 4, '1/16'],
          [beat / 8, '1/32'],
        ]
          .map(([n, s]) => opt(n, s, n === beat))
          .join('')}
      </select></label>
      <label>Высота<select id="asPitch">${opt('exact', uiText('Точно')) + opt('snap', uiText('К сетке ') + gridName())}</select></label>
      <button class="action" id="asUndo" title="Отменить выделение" aria-label="Отменить выделение" disabled>${icon('undo', 16)}</button>
    </div>
    <div class="row"><small>Ведите по варианту, чтобы взять ноты. По оригиналу — чтобы их вернуть.</small><span class="spacer"></span><small class="number" id="asRange"></small></div>
    <section id="asLanes">
      ${lane(-1, '<small id="asOriginal"></small>')}
      ${versions.map((v, i) => lane(i, uiText`<select data-as-source="${i}" aria-label="Дорожка · ${title(i)}">${v.tracks.map((t) => opt(t.track, '#' + t.track + ' ' + t.name + ' · ' + t.notes, t.track === preferred[i])).join('')}</select>`)).join('')}
      <div class="asRow asResult"><div><b>Ваша партия</b><small id="asCount"></small></div>
        <canvas id="asResult" aria-label="Ноты собранной партии"></canvas><span></span></div>
      <div class="asCursor"><i id="asHead" data-from="${from}" data-to="${to}" hidden></i></div>
    </section>
    <div class="row asMonitor">
      <button type="button" class="action" id="asBefore" disabled>${icon('play', 14)}Оригинал</button>
      <button type="button" class="action" id="asAfter" disabled>${icon('play', 14)}Сборка</button>
      <button type="button" class="action" id="asStop" title="Стоп" aria-label="Стоп">${icon('stop', 14)}</button>
      ${check('asSolo', uiText('Соло'), false)}<span class="spacer"></span>
      <small id="asReport" role="status"></small>
    </div>
    <small id="asPolicy"></small>
    <details id="asDetail"><summary>Точные границы и отзыв</summary>
      <div class="row asExact">
       <select id="asPick" aria-label="Вариант для точного выделения">${[-1, ...versions.keys()].map((i) => opt(i, sourceName(i), i === 0)).join('')}</select>
       <label>С тика<input id="asFrom" type="number" min="${from}" max="${to - 1}" step="1" value="${from}"></label>
       <label>До тика<input id="asTo" type="number" min="${from + 1}" max="${to}" value="${to}" step="1"></label>
       <button class="action" id="asPut">Выделить</button>
      </div>
      <label>Комментарий для агента<textarea maxlength="1200" id="asFeedback">${esc(feedback)}</textarea></label>
    </details>
    <div class="actions"><button id="asBack" type="button">К вариантам</button><button type="button" id="asCommit" class="primary" disabled>Применить партию</button></div>
    </div>`,
    940,
  );
  const root = $('#assembly'),
    dest = $('#asDest'),
    unit = $('#asUnit'),
    pitch = $('#asPitch'),
    solo = $('#asSolo');
  const apply = $('#asCommit'),
    report = $('#asReport'),
    before = $('#asBefore'),
    after = $('#asAfter'),
    result = $('#asResult');
  assemblyHead = $('#asHead');
  const lanes = $$('[data-as-lane]');
  let spans = [],
    history = [],
    pointer = null,
    prepared = null,
    request = 0,
    cell = from,
    active = null;
  const connected = () => root.isConnected && dialog.open;
  const destination = () => (dest.value ? +dest.value : null);
  const track = () => p.tracks.find((t) => t.id === destination());
  const selection = () => versions.map((v, i) => v.tracks.find((t) => t.track === preferred[i]));
  const original = () => {
    const notes = track()?.notes.filter((n) => n.start < to && n.start + n.duration > from) || [];
    const skip = Math.max(1, Math.ceil(notes.length / 8192));
    return {
      notes: notes.length,
      points: notes
        .filter((_, i) => !(i % skip))
        .map((n) => [
          Math.max(from, n.start),
          Math.min(to, n.start + n.duration),
          Math.round(1200 * Math.log2(toHz(n.step, n.fine) / 440)),
          n.velocity,
        ]),
    };
  };
  const display = (a, b) => ($('#asRange').textContent = timeAt(a) + ' — ' + timeAt(b));
  function paint(show = spans) {
    const first = original(),
      rows = [first, ...selection()],
      output = prepared?.row || (!show.length ? first : null);
    if (output) rows.push(output);
    let lo = Infinity,
      hi = -Infinity;
    for (const row of rows)
      for (const e of row.points) {
        lo = Math.min(lo, e[2]);
        hi = Math.max(hi, e[2]);
      }
    if (lo === Infinity) lo = hi = 0;
    lo -= 90;
    hi += 90;
    const points = rows.map((row) => row.points);
    function draw(canvas, i, data, isResult = false) {
      const w = canvas.clientWidth,
        h = canvas.clientHeight,
        scale = Math.min(2, window.devicePixelRatio || 1);
      if (!w || !h) return;
      canvas.width = Math.round(w * scale);
      canvas.height = Math.round(h * scale);
      const c = canvas.getContext('2d'),
        x = (t) => (w * (t - from)) / total;
      c.scale(scale, scale);
      const tint = isResult ? '#95e4c5' : i < 0 ? '#abbbc7' : ink[i];
      c.fillStyle = isResult ? '#192823' : '#191b20';
      c.fillRect(0, 0, w, h);
      if (i < 0 && !isResult) {
        c.fillStyle = '#abbbc712';
        c.fillRect(0, 0, w, h);
      }
      for (const s of show) {
        if (i !== s.take_index && i >= 0 && !isResult) continue;
        const a = x(s.from),
          width = x(s.to) - a;
        c.fillStyle = isResult ? ink[s.take_index] + '17' : i < 0 ? '#121418' : tint + '32';
        c.fillRect(a, 0, width, h);
        if (i >= 0 || isResult) {
          c.fillStyle = ink[s.take_index];
          c.fillRect(a, 0, width, 3);
          c.fillRect(a, 0, 1.2, h);
        }
      }
      const step = total / beat > 100 ? bar * Math.max(1, Math.ceil(total / bar / 48)) : beat;
      for (let t = Math.ceil(from / step) * step; t < to; t += step) {
        const bx = Math.floor(x(t));
        c.fillStyle = t % bar === 0 ? '#ffffff30' : '#ffffff0d';
        c.fillRect(bx, 3, 1, h - 3);
      }
      for (const [a, b, pitch, v] of data) {
        const y = 5 + ((hi - pitch) / (hi - lo)) * (h - 12);
        c.fillStyle = tint;
        c.globalAlpha = 0.46 + v * 0.0042;
        c.fillRect(x(a), Math.round(y), Math.max(1, x(b) - x(a) - 1), 3);
      }
      c.globalAlpha = 1;
      if (!data.length) {
        c.fillStyle = '#a5adb7';
        c.font = '11px -apple-system,sans-serif';
        c.fillText(isResult && !prepared && show.length ? '…' : uiText('Пауза'), 12, h / 2 + 4);
      }
    }
    lanes.forEach((canvas, i) => draw(canvas, i - 1, points[i]));
    draw(result, -1, output?.points || [], true);
    $('#asOriginal').textContent = track()?.name || uiText('Пустая партия');
    $('#asCount').textContent = output ? uiText('Нот · ') + output.notes : '…';
    $('#asUndo').disabled = !history.length;
    $('[data-as-all="-1"]').disabled = !show.length;
  }
  function controls() {
    before.disabled = !prepared || (solo.checked && !destination());
    after.disabled = !prepared;
    apply.disabled = !prepared?.changed;
    $('#asPolicy').textContent =
      (destination()
        ? uiText('В выделенных местах заменятся только ноты, включая паузы. Тембр и автоматизация сохранятся.')
        : uiText('Создастся дорожка с тембром первого по времени фрагмента. Остальные партии сохранятся.')) +
      (versions.some((v) => v.stride > 1) ? uiText(' Показана часть нот.') : '');
    if (prepared && !prepared.audible) $('#asPolicy').textContent += uiText(' В миксе партия заглушена.');
  }
  async function stop() {
    if (active !== null || comparing) {
      comparing = false;
      active = null;
      before.classList.remove('on');
      after.classList.remove('on');
      await transport('stop');
    }
  }
  async function prepare() {
    const seq = ++request;
    prepared = null;
    controls();
    paint();
    report.textContent = spans.length ? uiText('Собираю…') : uiText('Выберите участки');
    await stop();
    if (!spans.length || seq !== request || !connected()) return;
    try {
      const current = await rpc('assemblyPlan', {
        ...keys,
        plan: { track: destination(), spans, snap: pitch.value === 'snap' },
      });
      if (!connected() || seq !== request) return;
      prepared = current;
      const r = current.report;
      report.textContent = !current.changed
        ? uiText('Совпадает с оригиналом')
        : !r.source_notes
          ? uiText('Выбраны паузы. Ноты в этих местах сотрутся.')
          : uiText`Участков ${spans.length} · обрезано нот ${r.clipped} · сдвиг до ${fmt(r.max_error_cents, 2)} ¢`;
      paint();
      controls();
    } catch (error) {
      if (seq === request && connected()) report.textContent = String(error?.message || error);
    }
  }
  function remember() {
    history.push({ spans, tracks: [...preferred] });
    if (history.length > 80) history.shift();
  }
  function assign(i, a, b) {
    if (!Number.isInteger(a) || !Number.isInteger(b) || a < from || a >= b || b > to)
      return fail(uiText('Укажите границы внутри фрагмента'));
    const next = paintSpan(spans, i, preferred[i], a, b);
    if (next.length > 128) {
      paint();
      return fail(uiText('В одной сборке до 128 участков'));
    }
    display(a, b);
    cell = a;
    $('#asFrom').value = a;
    $('#asTo').value = b;
    $('#asPick').value = i;
    if (JSON.stringify(next) === JSON.stringify(spans)) return paint();
    remember();
    spans = next;
    prepare();
  }
  async function listen(original) {
    if (!prepared) return;
    if (window.LADA_AUDIO) return fail(uiText('Аудиовыход недоступен'));
    if (active === original && playing) return stop();
    const proof = prepared.token;
    await rpc('assemblyListen', { ...keys, token: proof, original, solo: solo.checked });
    if (!connected() || prepared?.token !== proof) {
      await transport('stop');
      return;
    }
    comparing = true;
    active = original;
    before.classList.toggle('on', original);
    after.classList.toggle('on', !original);
  }
  function range(a, b) {
    const step = +unit.value,
      left = Math.floor(Math.min(a, b) / step) * step;
    const right = Math.max(left + step, Math.ceil(Math.max(a, b) / step) * step);
    return [Math.max(from, left), Math.min(to, right)];
  }
  for (const canvas of lanes) {
    const index = +canvas.dataset.asLane;
    const tick = (e) => {
      const r = canvas.getBoundingClientRect();
      return clamp(Math.round(from + (total * (e.clientX - r.left)) / r.width), from, to - 1);
    };
    canvas.onpointerdown = (e) => {
      if (e.button !== 0 || pointer) return;
      canvas.setPointerCapture(e.pointerId);
      pointer = { id: e.pointerId, x: tick(e), index };
      e.preventDefault();
    };
    canvas.onpointermove = (e) => {
      if (pointer && pointer.id !== e.pointerId) return;
      const [a, b] = range(pointer?.x ?? tick(e), tick(e));
      display(a, b);
      if (pointer) paint(paintSpan(spans, index, preferred[index], a, b));
    };
    canvas.onpointerup = (e) => {
      if (!pointer || pointer.id !== e.pointerId) return;
      const bounds = range(pointer.x, tick(e));
      pointer = null;
      assign(index, ...bounds);
    };
    canvas.onlostpointercapture = canvas.onpointercancel = (e) => {
      if (pointer?.id === e.pointerId) {
        pointer = null;
        paint();
        display(from, to);
      }
    };
    canvas.onkeydown = (e) => {
      if (!['ArrowLeft', 'ArrowRight', 'Enter', ' ', 'Home', 'End'].includes(e.key)) return;
      e.stopPropagation();
      e.preventDefault();
      const step = +unit.value;
      if (e.key === 'Home') cell = from;
      if (e.key === 'End') cell = to - 1;
      if (e.key === 'ArrowRight') cell = Math.min(to - 1, (Math.floor(cell / step) + 1) * step);
      if (e.key === 'ArrowLeft') cell = Math.max(from, (Math.floor(cell / step) - 1) * step);
      const bounds = range(cell, cell);
      display(...bounds);
      if (e.key === 'Enter' || e.key === ' ') assign(index, ...bounds);
    };
  }
  $$('[data-as-all]').forEach((b) => (b.onclick = () => assign(+b.dataset.asAll, from, to)));
  $$('[data-as-source]').forEach(
    (el, i) =>
      (el.onchange = () => {
        remember();
        preferred[i] = +el.value;
        spans = spans.map((s) => (s.take_index === i ? { ...s, source_track: preferred[i] } : s));
        prepare();
      }),
  );
  $('#asUndo').onclick = () => {
    const old = history.pop();
    if (!old) return;
    spans = old.spans;
    $$('[data-as-source]').forEach((el, i) => {
      preferred[i] = old.tracks[i];
      el.value = preferred[i];
    });
    display(from, to);
    prepare();
  };
  $('#asPut').onclick = () => assign(+$('#asPick').value, +$('#asFrom').value, +$('#asTo').value);
  pitch.onchange = dest.onchange = prepare;
  solo.onchange = () => {
    stop();
    controls();
  };
  before.onclick = () => listen(true);
  after.onclick = () => listen(false);
  $('#asStop').onclick = stop;
  $('#asBack').onclick = async () => {
    const memo = $('#asFeedback').value;
    await stop();
    if (!connected()) return;
    close();
    await mcpPanel();
    if ($('#feedback')) $('#feedback').value = memo;
  };
  apply.onclick = async () => {
    if (!prepared?.changed) return;
    const {
      token,
      report: { track: id },
    } = prepared;
    apply.disabled = true;
    try {
      const data = await rpc('assemblyCommit', { ...keys, token, feedback: $('#asFeedback').value.trim() });
      active = null;
      comparing = false;
      if (connected()) close();
      applyState(data);
      selectTrack(id);
      focusNotes(false);
      toast(uiText('Партия собрана · отменить ⌘Z'));
    } catch (error) {
      if (connected()) {
        controls();
        fail(error);
      }
    }
  };
  const resized = () => {
    if (connected()) paint();
  };
  window.addEventListener('resize', resized);
  whenPanelCloses(() => {
    window.removeEventListener('resize', resized);
    request++;
    if (assemblyHead && !assemblyHead.isConnected) assemblyHead = null;
    rpc('assemblyClose', keys).catch(fail);
  });
  display(from, to);
  prepare();
}
