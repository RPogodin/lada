// A temporary 48 kHz sheet belongs to this modal and revision. Until
// confirmation even auditions are built from transient audio in Rust.
async function registerPanel(file, settings) {
  if (armed) finishRecord();
  await queue;
  if (playing) await transport('pause');
  await rpc('off', { token: 9804 });
  const base = settings.revision,
    track = settings.track,
    opener = $('#splitInput');
  if (!opener || base !== revision) return fail(uiText('Откройте настройки звука заново'));
  let session;
  opener.disabled = true;
  opener.textContent = uiText('Измеряю…');
  try {
    session = await rpc(file ? 'registerInbox' : 'registerFile', {
      file,
      format: 'wav',
      revision: base,
      track,
    });
  } finally {
    opener.textContent = uiText('Нарезать WAV');
    opener.disabled = false;
  }
  if (!session) return;
  const call = (command, data = {}) => rpc('register' + command, { revision: base, id: session.id, ...data });
  if (!dialog.open || !opener.isConnected || base !== revision) return call('Close');
  const source = current(),
    prev = source.sample ? 1 + (source.zones || []).length : 0,
    min = 1440,
    rate = session.scan.rate,
    frames = session.scan.frames;
  const heading = uiText('Регистры из WAV · ') + gridName();
  const first = selNotes()[0]?.start;
  const viewAll = { from: 0, to: frames, data: session.wave };
  const sounding = [
    ...new Set(
      [-2, -1, 0, 1, 2]
        .map((n) => n * p.edo)
        .concat(
          selNotes()
            .slice(0, 8)
            .map((n) => n.step),
        ),
    ),
  ].sort((a, b) => a - b);
  close();
  modal(
    heading,
    uiText`
  <div id="sliceSheet" class="stack">
    <div class="row">
      <h3 title="${esc(session.name)}.wav">${esc(session.name)}.wav</h3>
      <small>${fmt(frames / rate, 2)} с</small>
      <span class="spacer"></span>
      <label class="sliceCtl">Порог, дБ <input id="sliceFloor" type="number" min="-66" max="-12" step="1" value="-36"></label>
      <label class="sliceCtl">Пауза, мс <input id="sliceGap" type="number" min="25" max="500" step="5" value="100"></label>
      <button class="action" id="sliceScan" title="Заново определить границы и высоту">Найти ноты</button>
    </div>
    <div class="stack tight">
      <div id="sliceFrame">
        <canvas id="sliceGraph" tabindex="0" aria-label="Границы записей. Стрелки вправо и влево выбирают ноту. Пробел проигрывает её."></canvas>
      </div>
      <div id="slicePicks" role="group" aria-label="Выбрать регистр"></div>
      <div class="row" id="sliceTools">
        <small id="sliceTips">Тяните край ноты или выделите новый участок в паузе.</small>
        <span class="spacer"></span>
        <button id="sliceZoom" class="action">Увеличить</button>
        <button id="sliceDivide" class="action" title="Разрезать текущий регистр пополам">Разделить</button>
        <button id="sliceDrop" title="Убрать выбранный регистр" aria-label="Убрать регистр">${icon('trash', 16)}</button>
        <button id="sliceUndo" title="Отменить последнее изменение разметки" aria-label="Отменить изменение разметки">${icon('undo', 16)}</button>
      </div>
    </div>
    <div id="sliceEdit">
      <div id="sliceTimes">
        ${num('sliceStart', uiText('Начало, с'), 0, 0, frames / rate, 'any')}
        ${num('sliceEnd', uiText('Конец, с'), 0, 0, frames / rate, 'any')}
        <label>Опора, Гц<input id="slicePitch" type="number" min="20" max="5000" step="any"></label>
        <button id="sliceAuto" class="action" title="Вернуть измеренную частоту">Авто</button>
        <span class="spacer"></span>
        <button id="sliceHear" class="action withText">${icon('play', 14)}Запись</button>
        <button id="sliceStop" title="Остановить звук" aria-label="Остановить звук">${icon('stop', 14)}</button>
      </div>
      <small id="sliceInfo" role="status"></small>
    </div>
    <div id="sliceParam">
      ${field('sliceName', uiText('Имя инструмента'), session.name)}
      ${prev ? uiText`<label>Записи дорожки<select id="sliceMode">${opt('replace', uiText('Заменить все'), !settings.append)}${opt('add', uiText('Добавить к ') + prev, settings.append)}</select></label>` : ''}
      ${check('sliceLoop', uiText('Зациклить середину'), settings.looped)}
    </div>
    <div class="actions">
      <select id="sliceKey" aria-label="Что послушать">${opt('', source.notes.length ? uiText('Моя партия') : uiText('A4 · опорная нота')) + sounding.map((k) => opt(k, spelled(k).name + ' · ' + fmt(toHz(k), 1) + uiText(' Гц'))).join('')}</select>
      <button id="sliceTry" class="action withText">${icon('play', 14)}С инструментом</button>
      <span class="spacer"></span>
      <button id="sliceBack" class="action">Назад</button>
      <button id="sliceApply" class="primary">Применить</button>
    </div>
    <small id="sliceStatus" role="status"></small>
  </div>`,
    852,
  );
  const el = (id) => $('#slice' + id),
    sheet = el('Sheet'),
    canvas = el('Graph'),
    ctx = canvas.getContext('2d'),
    undo = [],
    original = session.scan;
  let zones = original.registers.map((r) => ({ ...r, manual: null })),
    index = 0,
    zoom = 0,
    view = viewAll,
    drag = null,
    busy = false,
    fresh = original.detected,
    play = 0,
    playStamp = 0,
    playback = null;
  const pick = () => zones[index];
  const pitch = (z) => z.manual ?? z.root_hz;
  const needs = (z) => pitch(z) == null || (z.manual == null && z.check_pitch);
  const stale = () => !sheet.isConnected || !dialog.open;
  const snap = () => ({ zones: zones.map((z) => ({ ...z })), index, fresh });
  const store = (state = snap()) => {
    undo.push(state);
    if (undo.length > 48) undo.shift();
  };
  const restore = (state) => {
    zones = state.zones;
    index = state.index;
    fresh = state.fresh;
  };
  const clean = () => {
    $('#dialogError').hidden = true;
  };
  const seconds = (t) => +(t / rate).toFixed(6);
  const msg = (why) => {
    el('Info').textContent = why;
  };
  const leftOf = (i) => zones[i - 1]?.to ?? 0;
  const rightOf = (i) => zones[i + 1]?.from ?? frames;
  const label = (z) =>
    pitch(z) == null ? '?' : spelled(Math.round(p.edo * Math.log2(pitch(z) / p.reference_hz))).name;
  function paint() {
    if (stale()) return;
    const w = canvas.clientWidth,
      h = canvas.clientHeight,
      d = window.devicePixelRatio || 1;
    if (!w || !h) return;
    const width = Math.round(w * d),
      height = Math.round(h * d);
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
    }
    ctx.setTransform(d, 0, 0, d, 0, 0);
    ctx.fillStyle = '#14171a';
    ctx.fillRect(0, 0, w, h);
    const x = (t) => Math.round(((t - view.from) * w) / (view.to - view.from));
    const top = 25,
      mid = top + (h - top) / 2;
    const gap = (view.to - view.from) / rate;
    const unit =
      [0.002, 0.005, 0.01, 0.025, 0.05, 0.1, 0.2, 0.5, 1, 2, 5, 10, 20, 30, 60].find(
        (v) => v >= (gap * 75) / w,
      ) || 60;
    ctx.font = '10px Menlo,monospace';
    for (let i = Math.ceil(view.from / rate / unit); i * unit * rate <= view.to; i++) {
      const u = x(i * unit * rate);
      ctx.fillStyle = '#272b31';
      ctx.fillRect(u, 0, 1, h);
      ctx.fillStyle = '#9da7b3';
      ctx.fillText(fmt(i * unit, unit < 0.01 ? 3 : unit < 0.1 ? 2 : unit < 1 ? 1 : 0) + uiText(' с'), u + 5, 16);
    }
    ctx.fillStyle = '#384048';
    ctx.fillRect(0, mid, w, 1);
    zones.forEach((z, i) => {
      const a = x(z.from),
        b = x(z.to);
      if (b < 0 || a > w) return;
      ctx.fillStyle = i === index ? '#23413b' : i % 2 ? '#202931' : '#252d38';
      ctx.fillRect(a, top, b - a, h - top);
    });
    function wave(color) {
      ctx.fillStyle = color;
      const col = w / view.data.length;
      view.data.forEach(([l, r], i) => {
        const a = mid - (r / 32768) * (h - top) * 0.47,
          b = mid - (l / 32768) * (h - top) * 0.47;
        ctx.fillRect(i * col, a, Math.max(1 / d, col), Math.max(1, b - a));
      });
    }
    wave('#657180');
    zones.forEach((z, i) => {
      const a = x(z.from),
        b = x(z.to);
      if (b < 0 || a > w) return;
      const col = needs(z) ? '#ffcd8b' : i === index ? '#8ce9c5' : '#9ab6dc';
      ctx.save();
      ctx.beginPath();
      ctx.rect(a, top, b - a, h - top);
      ctx.clip();
      wave(col);
      ctx.fillStyle = col;
      ctx.fillRect(a, top, b - a, i === index ? 3 : 1);
      if (b - a > 22) {
        ctx.font = '600 11px -apple-system, sans-serif';
        const tag = String(i + 1) + (b - a > 62 ? '   ' + label(z) : '');
        const left = Math.max(a, 0) + 7;
        ctx.fillStyle = i === index ? '#19322c' : '#212931';
        ctx.fillRect(left - 3, top + 4, ctx.measureText(tag).width + 8, 15);
        ctx.fillStyle = col;
        ctx.fillText(tag, left, top + 16);
      }
      ctx.restore();
      ctx.fillStyle = col;
      for (const edge of [a, b]) {
        const u = clamp(edge, 1, w - 1);
        if (edge < 0 || edge > w) continue;
        ctx.fillRect(u - 1, top, i === index ? 2 : 1, h - top);
        if (i === index) ctx.fillRect(clamp(u - 3, 0, w - 6), mid - 10, 6, 20);
      }
    });
    if (drag?.side === 'draw') {
      const a = x(drag.a),
        b = x(drag.b);
      ctx.fillStyle = '#99ecc44f';
      ctx.fillRect(a, top, b - a, h - top);
    }
    if (playback) {
      const t = playback.from + ((performance.now() - playStamp) * rate) / 1000;
      if (t < playback.to) {
        ctx.fillStyle = '#f6f7f9';
        ctx.fillRect(x(t), 1, 1.5, h);
      } else playback = null;
    }
  }
  function status() {
    const total = zones.length + (el('Mode')?.value === 'add' ? prev : 0);
    let issue = '';
    if (!zones.length) issue = uiText('Выделите участок звука мышью или измените порог и паузу.');
    else if (total > 16) issue = uiText('Больше 16 регистров. Выберите замену или уберите лишние ноты.');
    else if (!el('Name').value.trim()) issue = uiText('Укажите имя инструмента.');
    else
      for (const [i, z] of zones.entries()) {
        const f = pitch(z);
        if (!Number.isFinite(f) || f < 20 || f > 5000) {
          issue = uiText`Для регистра ${i + 1} укажите опору от 20 до 5000 Гц.`;
          break;
        }
        if (zones.slice(0, i).some((n) => Math.abs(pitch(n) - f) < 0.000001)) {
          issue = uiText`Опора регистра ${i + 1} уже занята. Проверьте частоту.`;
          break;
        }
      }
    const warn = zones.flatMap((z, i) => (needs(z) ? [i + 1] : []));
    const check = warn.length ? uiText('Проверьте высоту · ') + warn.join(', ') : uiText('Дорожка · ') + source.name;
    el('Status').classList.toggle('warn', !!issue || !!warn.length || fresh > 16);
    el('Status').textContent =
      issue ||
      (fresh > 16 ? uiText`Найдено ${fresh} нот, взяты первые 16. ` : '') +
        check +
        uiText('   ·   Регистров ') +
        total +
        uiText(' из 16');
    el('Apply').disabled = el('Try').disabled = busy || !!issue;
  }
  function present(force = false) {
    index = clamp(index, 0, Math.max(0, zones.length - 1));
    const z = pick();
    el('Picks').innerHTML = zones
      .map(
        (r, i) =>
          `<button data-segment="${i}" class="${needs(r) ? 'warn' : ''}" aria-pressed="${index === i}" title="${pitch(r) ? fmt(pitch(r), 3) + uiText(' Гц') : uiText('Проверьте высоту')}"><span>${i + 1}</span>${esc(label(r))}</button>`,
      )
      .join('');
    for (const id of ['Zoom', 'Start', 'End', 'Pitch', 'Auto', 'Hear', 'Drop']) el(id).disabled = !z || busy;
    el('Divide').disabled = busy || !z || z.to - z.from < 2 * min || zones.length >= 16;
    el('Undo').disabled = busy || !undo.length;
    el('Scan').disabled = busy;
    el('Zoom').textContent = view === viewAll ? uiText('Увеличить') : uiText('Вся запись');
    if (force || document.activeElement !== el('Start')) el('Start').value = z ? seconds(z.from) : '';
    if (force || document.activeElement !== el('End')) el('End').value = z ? seconds(z.to) : '';
    if (force || document.activeElement !== el('Pitch'))
      el('Pitch').value = z && pitch(z) != null ? +pitch(z).toFixed(5) : '';
    if (z) {
      const f = pitch(z);
      const note =
        f > 0
          ? spelled(clamp(Math.round(p.edo * Math.log2(f / p.reference_hz)), -p.edo * 5, p.edo * 4)).name
          : '?';
      const drift = z.drift_cents == null ? '' : uiText('   ·   Разброс ') + fmt(z.drift_cents, 1) + ' ¢';
      const peak = z.peak > 0 ? uiText('   ·   Пик ') + fmt(20 * Math.log10(z.peak), 1) + uiText(' дБ') : '';
      const result = z.root_hz
        ? uiText('Измерено ') + fmt(z.root_hz, 2) + uiText(' Гц') + drift
        : uiText('Не удалось определить высоту');
      msg(
        uiText`${index + 1} / ${zones.length}   ·   ${note}   ·   ${fmt((z.to - z.from) / rate, 3)} с   ·   ${result}${peak}${z.manual != null ? uiText('   ·   Вручную') : ''}`,
      );
    } else msg(uiText('Выберите звук длительностью от 30 мс.'));
    status();
    paint();
  }
  function freeze(s) {
    busy = s;
    for (const node of [...sheet.children]) node.inert = s;
  }
  async function job(fn) {
    if (busy || stale()) return;
    if (base !== revision) return fail(uiText('Проект изменился. Откройте запись заново'));
    clean();
    freeze(true);
    try {
      await fn();
    } catch (e) {
      if (!stale()) fail(e);
    } finally {
      freeze(false);
      if (!stale()) present(true);
    }
  }
  function stopHead() {
    cancelAnimationFrame(play);
    playback = null;
    paint();
  }
  function startHead(z) {
    stopHead();
    playback = { from: z.from, to: z.to };
    playStamp = performance.now();
    const update = () => {
      if (!stale() && playback) {
        paint();
        play = requestAnimationFrame(update);
      }
    };
    update();
  }
  function resetView() {
    zoom++;
    view = viewAll;
  }
  function select(i) {
    if (busy || !zones[i]) return;
    clean();
    index = i;
    if (pick().from < view.from || pick().to > view.to) resetView();
    present(true);
  }
  function setPitch(value) {
    const z = pick();
    if (!z || busy || z.manual === value) return;
    clean();
    store();
    z.manual = value;
    present(true);
  }
  async function updateBounds(z, from, to) {
    const manual = z.manual;
    const updated = await call('Measure', { from, to });
    if (!stale()) Object.assign(z, updated, { manual });
  }
  async function recount(original, changed) {
    await job(async () => {
      try {
        msg(uiText('Измеряю опорную частоту…'));
        for (const z of changed) await updateBounds(z, z.from, z.to);
        store(original);
        fresh = 0;
      } catch (e) {
        restore(original);
        throw e;
      }
    });
  }
  function numeric(id, side) {
    const field = el(id),
      z = pick();
    if (!z || busy) return;
    const val = Math.round(+field.value * rate);
    const lo = side === 'from' ? leftOf(index) : z.from + min,
      hi = side === 'to' ? rightOf(index) : z.to - min;
    if (!field.value || !Number.isFinite(val) || val < lo || val > hi) {
      field.value = seconds(z[side]);
      return fail(
        uiText('От ') + fmt(lo / rate, 4) + uiText(' до ') + fmt(hi / rate, 4) + uiText(' с. Соседние ноты не должны пересекаться.'),
      );
    }
    if (z[side] === val) return;
    const before = snap();
    z[side] = val;
    paint();
    recount(before, [z]);
  }
  el('Start').onchange = () => numeric('Start', 'from');
  el('End').onchange = () => numeric('End', 'to');
  el('Pitch').onchange = (e) => {
    const v = e.target.value;
    if (v !== '' && (+v < 20 || +v > 5000 || !Number.isFinite(+v))) {
      present(true);
      return fail(uiText('Опора должна быть от 20 до 5000 Гц.'));
    }
    setPitch(v === '' ? null : +v);
  };
  el('Auto').onclick = () => setPitch(null);
  el('Picks').onclick = (e) => {
    const b = e.target.closest('[data-segment]');
    if (b) select(+b.dataset.segment);
  };
  el('Undo').onclick = () => {
    if (!undo.length || busy) return;
    clean();
    restore(undo.pop());
    resetView();
    present(true);
  };
  el('Scan').onclick = () =>
    job(async () => {
      msg(uiText('Ищу ноты между паузами…'));
      const data = await call('Scan', { floor_db: +el('Floor').value, gap_ms: +el('Gap').value });
      if (stale()) return;
      store();
      index = 0;
      zones = data.registers.map((r) => ({ ...r, manual: null }));
      fresh = data.detected;
      resetView();
    });
  el('Drop').onclick = () => {
    if (!pick() || busy) return;
    clean();
    store();
    zones.splice(index, 1);
    fresh = 0;
    resetView();
    present(true);
  };
  el('Divide').onclick = () => {
    const z = pick();
    if (!z || busy || z.to - z.from < 2 * min || zones.length >= 16) return;
    const before = snap();
    const center = Math.round((z.to + z.from) / 2);
    const other = { ...z, from: center, manual: null };
    z.to = center;
    zones.splice(index + 1, 0, other);
    recount(before, [z, other]);
  };
  el('Zoom').onclick = async () => {
    if (!pick()) return;
    if (view !== viewAll) {
      resetView();
      present(true);
      return;
    }
    const token = ++zoom,
      z = pick();
    const pad = Math.max(3600, Math.round((z.to - z.from) * 0.25)),
      from = Math.max(0, z.from - pad),
      to = Math.min(frames, z.to + pad);
    const data = await call('Detail', { from, to });
    if (stale() || token !== zoom || pick() !== z) return;
    view = { from, to, data };
    present(true);
  };
  const time = (e) => {
    const b = canvas.getBoundingClientRect();
    return Math.round(view.from + (view.to - view.from) * clamp((e.clientX - b.left) / b.width, 0, 1));
  };
  function nearest(t) {
    const threshold = ((view.to - view.from) * 7) / canvas.clientWidth;
    let d = threshold,
      found = null;
    for (const [i, z] of zones.entries())
      for (const side of ['from', 'to']) {
        const delta = Math.abs(z[side] - t);
        if (delta < d || (delta === d && i === index)) {
          found = { i, side };
          d = delta;
        }
      }
    return found;
  }
  canvas.onpointerdown = (e) => {
    if (e.button !== 0 || busy || drag) return;
    const t = time(e);
    const hit = nearest(t);
    if (hit) {
      select(hit.i);
      drag = { before: snap(), side: hit.side, pointer: e.pointerId };
    } else {
      const i = zones.findIndex((z) => t >= z.from && t < z.to);
      if (i !== -1) {
        select(i);
        canvas.focus();
        return;
      }
      if (zones.length >= 16) return fail(uiText('На дорожке может быть до 16 регистров'));
      const place = zones.filter((z) => t >= z.to).length;
      drag = { before: snap(), side: 'draw', a: t, b: t, place, pointer: e.pointerId };
    }
    canvas.focus();
    canvas.setPointerCapture(e.pointerId);
  };
  canvas.onpointermove = (e) => {
    const t = time(e);
    if (!drag) {
      canvas.style.cursor = nearest(t)
        ? 'ew-resize'
        : zones.some((z) => t >= z.from && t < z.to)
          ? 'pointer'
          : 'crosshair';
      return;
    }
    if (e.pointerId !== drag.pointer) return;
    if (drag.side === 'draw') {
      const i = drag.place;
      drag.b = clamp(t, leftOf(i), zones[i]?.from ?? frames);
    } else {
      const z = pick();
      if (drag.side === 'from') z.from = clamp(t, leftOf(index), z.to - min);
      else z.to = clamp(t, z.from + min, rightOf(index));
      el('Start').value = seconds(z.from);
      el('End').value = seconds(z.to);
    }
    paint();
  };
  canvas.onpointerup = (e) => {
    if (!drag || drag.pointer !== e.pointerId) return;
    const { side, a, b, place, before } = drag;
    drag = null;
    canvas.releasePointerCapture(e.pointerId);
    if (side === 'draw') {
      if (Math.abs(b - a) < min) {
        paint();
        return fail(uiText('Выделите участок от 30 мс'));
      }
      const z = { from: Math.min(a, b), to: Math.max(a, b), manual: null };
      zones.splice(place, 0, z);
      index = place;
    } else if (pick()[side] === before.zones[index][side]) {
      return;
    }
    paint();
    recount(before, [pick()]);
  };
  canvas.onpointercancel = canvas.onlostpointercapture = () => {
    if (!drag) return;
    restore(drag.before);
    drag = null;
    present(true);
  };
  canvas.onkeydown = (e) => {
    if (!['ArrowLeft', 'ArrowRight', ' ', 'Backspace', 'Delete'].includes(e.key)) return;
    e.preventDefault();
    e.stopPropagation();
    if (drag || busy) return;
    if (e.key === 'ArrowLeft') select(index - 1);
    else if (e.key === 'ArrowRight') select(index + 1);
    else if (e.key === ' ' && !e.repeat) el('Hear').click();
    else if (e.key === 'Delete' || e.key === 'Backspace') el('Drop').click();
  };
  if (el('Mode')) el('Mode').onchange = status;
  el('Name').oninput = status;
  el('Stop').onclick = () => {
    stopHead();
    return call('Stop');
  };
  el('Hear').onclick = async () => {
    const z = pick();
    if (!z) return;
    await call('Play', { from: z.from, to: z.to });
    if (!stale()) startHead(z);
  };
  const options = () => ({
    name: el('Name').value.trim(),
    append: el('Mode')?.value === 'add',
    looped: el('Loop').checked,
    slices: zones.map((z) => [z.from, z.to, z.manual]),
  });
  el('Try').onclick = () =>
    job(async () => {
      stopHead();
      const key = el('Key').value;
      await call('Try', { ...options(), from: first, step: key === '' ? null : +key });
    });
  el('Apply').onclick = () =>
    job(async () => {
      const r = await call('Commit', options());
      if (!stale()) close();
      applyState(r.state);
      toast(uiText('Инструмент сохранён на дорожке · регистров ') + r.report.register_count);
    });
  el('Back').onclick = async () => {
    close();
    await soundPanel();
  };
  const resize = new ResizeObserver(paint);
  resize.observe(canvas);
  whenPanelCloses(() => {
    resize.disconnect();
    stopHead();
    call('Close').catch(fail);
  });
  present(true);
}
