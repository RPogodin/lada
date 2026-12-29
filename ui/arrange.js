// Sections use one-based bar numbers, just like the editor ruler. Keep
// a single snapshot while previewing or preparing a cross-track edit.
async function arrangePanel() {
  if (armed) finishRecord();
  await queue;
  if (playing) await transport('pause');
  const doc = p,
    base = revision,
    unit = doc.beats_per_bar * ppq,
    marks = doc.markers,
    covered = selNotes(),
    position = clamp(1 + Math.floor(at / unit), 1, doc.bars);
  let first = 1,
    bars = doc.bars,
    chosen = trackID;
  if (covered.length) {
    first = 1 + Math.floor(Math.min(...covered.map((n) => n.start)) / unit);
    bars = Math.ceil(Math.max(...covered.map((n) => n.start + n.duration)) / unit) - first + 1;
  } else if (marks.length) {
    first = marks.filter((m) => m.bar <= position).at(-1)?.bar ?? 1;
    bars = (marks.find((m) => m.bar > position)?.bar ?? doc.bars + 1) - first;
  } else if (doc.loop_on) {
    first = 1 + Math.floor(doc.loop_start / unit);
    bars = Math.ceil(doc.loop_end / unit) - first + 1;
  }
  modal(
    uiText('Разделы и дорожки'),
    uiText`<div class="stack" id="arrangePanel">
    <div class="row arrTools">
      <button class="action" id="arrPlay">${icon('play', 16)} Слушать</button>
      <button class="action" id="arrLoop">${icon('loop', 16)} В петлю</button>
      <button class="action" id="arrOpen">${icon('fit', 16)} Открыть в сетке</button>
      <div class="spacer"></div><small id="arrTime"></small>
    </div>
    <div class="stack tight">
      <div class="arrScroll"><canvas id="arrMap" aria-label="Обзор всех дорожек. Выделите один или несколько тактов мышью"></canvas></div>
      <div class="row" id="arrMarks"><button id="arrAll">Все такты</button>${marks.map((m, i) => `<button data-mark="${i}">${m.bar} · ${esc(m.name)}</button>`).join('')}</div>
    </div>
    <div class="arrFields">
      ${num('arrFirst', uiText('С такта'), first, 1, doc.bars)}
      ${num('arrBars', uiText('Тактов'), bars, 1, doc.bars)}
      <label id="arrCaption">Метка на первом такте<input id="arrName" maxlength="40" placeholder="Например, припев"></label>
      <button class="action big" id="arrMark">Поставить метку</button>
    </div>
    <hr>
    <div class="arrFields arrEdit"><label>На всех дорожках<select id="arrAction">
      ${opt('copy', uiText('Копировать такты'))}${opt('insert', uiText('Вставить тишину'))}${opt('delete', uiText('Удалить такты'))}</select></label>
      ${num('arrBefore', uiText('Перед тактом'), first + bars, 1, doc.bars + 1)}
      ${num('arrCopies', uiText('Копий'), 1, 1, 16)}
      ${num('arrTranspose', uiText('Сдвиг в шагах'), 0, -9 * doc.edo, 9 * doc.edo)}
    </div>
    <div class="row arrTools"><small id="arrHint" class="spacer" aria-live="polite"></small><button class="primary big" id="arrApply">Вставить копию</button></div>
  </div>`,
    880,
  );
  const scope = $('#arrangePanel'),
    map = $('#arrMap'),
    g = map.getContext('2d'),
    firstField = $('#arrFirst'),
    lengthField = $('#arrBars'),
    nameField = $('#arrName'),
    action = $('#arrAction'),
    before = $('#arrBefore'),
    copies = $('#arrCopies'),
    transpose = $('#arrTranspose'),
    apply = $('#arrApply'),
    mark = $('#arrMark'),
    play = $('#arrPlay'),
    loop = $('#arrLoop'),
    open = $('#arrOpen');
  let prior = -1,
    dragStart = null,
    running = false,
    seq = 0,
    stopTimer = null,
    busy = false;
  const left = 141,
    top = 31,
    h = 35,
    height = top + doc.tracks.length * h;
  let width = 0,
    size = 1;
  const px = (bar) => left + (bar - 1) * size;
  const solo = doc.tracks.some((t) => t.solo);
  const extent = doc.tracks.map((t) => {
    let lo = Infinity,
      hi = -Infinity;
    for (const n of t.notes) {
      lo = Math.min(lo, n.step);
      hi = Math.max(hi, n.step);
    }
    return { lo, hi };
  });
  const canvas = document.createElement('canvas');
  function layout() {
    const dpr = window.devicePixelRatio || 1;
    width = map.clientWidth;
    if (!width) return;
    map.style.height = height + 'px';
    map.width = canvas.width = Math.ceil(width * dpr);
    map.height = canvas.height = Math.ceil(height * dpr);
    size = (width - left - 2) / doc.bars;
    const c = canvas.getContext('2d');
    c.scale(dpr, dpr);
    c.textBaseline = 'middle';
    c.font = '11px Menlo,monospace';
    c.fillStyle = '#17191e';
    c.fillRect(0, 0, width, height);
    c.fillStyle = '#21242a';
    c.fillRect(0, 0, width, top);
    c.fillStyle = '#a8aeb9';
    c.fillText(doc.bars + uiText(' т. / ') + gridName(), 14, top / 2);
    const skip = Math.max(1, 2 ** Math.ceil(Math.log2(33 / size)));
    for (let b = 1; b <= doc.bars; b++) {
      const x = Math.round(px(b));
      if ((b - 1) % skip === 0) {
        c.fillStyle = '#cbd0d9';
        c.fillText(String(b), x + 6, top / 2);
      }
      if (size > 7 || (b - 1) % skip === 0) {
        c.fillStyle = (b - 1) % skip === 0 ? '#3c3f49' : '#2e3138';
        c.fillRect(x, 0, 1, height);
      }
    }
    doc.tracks.forEach((t, i) => {
      const y = top + i * h;
      c.fillStyle = '#2d3138';
      c.fillRect(0, y, width, 1);
      const muted = t.mute || (!t.solo && solo);
      c.globalAlpha = muted ? 0.4 : 1;
      c.fillStyle = color(t);
      c.save();
      c.beginPath();
      c.rect(8, y, left - 18, h);
      c.clip();
      c.font = '500 13px -apple-system,sans-serif';
      c.fillText(t.name, 14, y + h / 2);
      c.restore();
      const { hi, lo } = extent[i];
      for (const n of t.notes) {
        const x = px(1 + n.start / unit),
          w = Math.max(1, (n.duration * size) / unit - 0.85),
          line = hi === lo ? 0.5 : (hi - n.step) / (hi - lo);
        c.fillRect(x, y + 5 + line * (h - 12), w, 2.4);
      }
      c.globalAlpha = 1;
    });
    for (const m of marks) {
      c.fillStyle = '#87e3bf';
      c.fillRect(Math.round(px(m.bar)), 0, Math.min(17, size), 2.5);
    }
    draw();
  }
  function draw() {
    const ratio = window.devicePixelRatio || 1;
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.drawImage(canvas, 0, 0);
    g.scale(ratio, ratio);
    const y = top + doc.tracks.findIndex((t) => t.id === chosen) * h;
    g.fillStyle = '#ffffff0b';
    g.fillRect(0, y, left, h);
    g.fillStyle = color(doc.tracks.find((t) => t.id === chosen));
    g.fillRect(3, y + 6, 3, h - 12);
    if (!(first >= 1 && first <= doc.bars + 1 && bars >= 1)) return;
    if (action.value === 'copy' && before.validity.valid) {
      const x = Math.min(width - 2, Math.round(px(+before.value)));
      g.fillStyle = '#f8c283';
      g.fillRect(x, 1, 2, height);
      g.beginPath();
      g.moveTo(x - 6, 1);
      g.lineTo(x + 6, 1);
      g.lineTo(x, 8);
      g.fill();
    }
    const a = px(first),
      b = Math.min(px(first + bars), width - 2);
    if (action.value === 'insert') {
      g.fillStyle = '#87e3bf';
      g.fillRect(a - 1, 0, 3, height);
      return;
    }
    const del = action.value === 'delete';
    g.fillStyle = del ? '#f68c8c20' : '#87e3bf20';
    g.fillRect(a, 0, b - a, height);
    g.strokeStyle = del ? '#f68c8c' : '#87e3bf';
    g.lineWidth = 1.5;
    g.strokeRect(a + 0.75, 0.75, Math.max(1, b - a - 1.5), height - 1.5);
  }
  function stop() {
    ++seq;
    clearTimeout(stopTimer);
    if (running) rpc('off', { token: 9810 }).catch(fail);
    running = false;
    play.innerHTML = icon('play', 16) + uiText(' Слушать');
    play.classList.remove('on');
  }
  function update(resetDest = false) {
    stop();
    first = firstField.valueAsNumber;
    bars = lengthField.valueAsNumber;
    const op = action.value,
      copy = op === 'copy',
      del = op === 'delete',
      insert = op === 'insert';
    firstField.max = doc.bars + (insert ? 1 : 0);
    lengthField.max = insert ? 512 : Math.max(1, doc.bars - first + 1);
    const valid = firstField.validity.valid && lengthField.validity.valid;
    if (resetDest && valid && copy) before.value = first + bars;
    if (first !== prior) {
      nameField.value = marks.find((m) => m.bar === first)?.name ?? '';
      prior = first;
    }
    const marker = marks.find((m) => m.bar === first);
    mark.textContent = marker
      ? nameField.value.trim()
        ? uiText('Переименовать')
        : uiText('Снять метку')
      : uiText('Поставить метку');
    mark.disabled =
      !firstField.validity.valid || first > doc.bars || (marker?.name ?? '') === nameField.value.trim();
    for (const el of [before, copies, transpose]) el.parentElement.hidden = !copy;
    const within = valid && first + bars <= doc.bars + 1;
    play.disabled = open.disabled = loop.disabled = !within;
    for (const b of scope.querySelectorAll('[data-mark]')) {
      const i = +b.dataset.mark;
      b.classList.toggle(
        'on',
        marks[i].bar === first && (marks[i + 1]?.bar ?? doc.bars + 1) === first + bars,
      );
    }
    const clock = tempoClock(doc),
      start = (first - 1) * unit;
    const seconds = insert
      ? bars * unit * clock.segment(Math.max(0, start - 1)).perTick
      : clock.between(start, start + bars * unit);
    $('#arrTime').textContent = valid
      ? (insert ? uiText('Вставка · ') + bars + uiText(' т.') : first + ' – ' + (first + bars - 1) + uiText(' т.')) +
        '  ·  ' +
        fmt(seconds) +
        uiText(' с')
      : uiText('Проверьте границы');
    const total = doc.bars + (del ? -bars : copy ? bars * copies.valueAsNumber : bars);
    const ok = valid && (!copy || [before, copies, transpose].every((el) => el.validity.valid));
    const validLength = total > 0 && total <= 512;
    apply.disabled = busy || !ok || !validLength;
    apply.className = (del ? 'danger action' : 'primary') + ' big';
    apply.textContent = del
      ? uiText('Удалить такты')
      : insert
        ? uiText('Вставить тишину')
        : +copies.value > 1
          ? uiText('Вставить копии')
          : uiText('Вставить копию');
    const dest = copy ? +before.value : first;
    const desc = del
      ? uiText('Сдвинуть следующие такты влево')
      : dest === doc.bars + 1
        ? uiText('В конец проекта')
        : uiText('Перед тактом ') + dest;
    $('#arrHint').textContent = !ok
      ? uiText('Проверьте границы и параметры раздела')
      : !validLength
        ? uiText('В проекте должно остаться от 1 до 512 тактов')
        : desc +
          '  ·  ' +
          doc.bars +
          ' → ' +
          total +
          uiText(' т.  ·  ') +
          fmt(clock.seconds(doc.bars * unit) + seconds * (del ? -1 : copy ? copies.valueAsNumber : 1)) +
          uiText(' с');
    draw();
  }
  function pick(start, count) {
    firstField.value = start;
    lengthField.value = count;
    update(true);
  }
  function barAt(e) {
    return clamp(1 + Math.floor((e.clientX - map.getBoundingClientRect().left - left) / size), 1, doc.bars);
  }
  map.onpointerdown = (e) => {
    if (e.button !== 0) return;
    const r = map.getBoundingClientRect();
    if (e.clientX - r.left < left) {
      const t = doc.tracks[Math.floor((e.clientY - r.top - top) / h)];
      if (t) {
        chosen = t.id;
        draw();
      }
      return;
    }
    map.setPointerCapture(e.pointerId);
    dragStart = barAt(e);
    pick(dragStart, 1);
  };
  map.onpointermove = (e) => {
    if (dragStart === null) return;
    const end = barAt(e);
    pick(Math.min(end, dragStart), 1 + Math.abs(end - dragStart));
  };
  map.onpointerup =
    map.onlostpointercapture =
    map.onpointercancel =
      () => {
        dragStart = null;
      };
  $('#arrAll').onclick = () => pick(1, doc.bars);
  scope.querySelectorAll('[data-mark]').forEach(
    (b) =>
      (b.onclick = () => {
        const i = +b.dataset.mark;
        pick(marks[i].bar, (marks[i + 1]?.bar ?? doc.bars + 1) - marks[i].bar);
      }),
  );
  for (const el of [firstField, lengthField, before, copies, transpose, nameField, action]) {
    el.oninput = () => update(el === firstField || el === lengthField || el === action);
  }
  function fresh() {
    if (revision !== base) {
      fail(uiText('Партитура обновлена. Откройте разделы заново'));
      return false;
    }
    return true;
  }
  play.onclick = async () => {
    if (running) {
      stop();
      return;
    }
    if (!fresh()) return;
    running = true;
    play.classList.add('on');
    play.innerHTML = icon('stop', 16) + uiText(' Стоп');
    const id = ++seq;
    try {
      const data = await rpc('hearSection', { revision: base, first, bars });
      if (id === seq) stopTimer = setTimeout(stop, data.seconds * 1000 + 650);
    } catch (error) {
      if (id === seq) {
        stop();
        fail(error);
      }
    }
  };
  function jump(start, count) {
    close();
    selectTrack(chosen);
    select([]);
    scrollXTick = (clamp(start, 1, p.bars) - 1) * unit;
    span = count * unit;
    geometry();
    paint();
    transport('seek', scrollXTick);
  }
  open.onclick = () => {
    if (fresh()) jump(first, bars);
  };
  async function commit(title, operation, after) {
    if (busy || !fresh()) return;
    busy = true;
    stop();
    scope.inert = true;
    try {
      await edit(title, [operation]);
      if (scope.isConnected && dialog.open) after();
    } catch (error) {
      fail(error);
    } finally {
      busy = false;
      scope.inert = false;
    }
  }
  mark.onclick = () =>
    commit(uiText('Метка раздела'), { op: 'marker', bar: first, name: nameField.value.trim() || null }, close);
  nameField.onkeydown = (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      mark.click();
    }
  };
  loop.onclick = () =>
    commit(
      uiText('Петля раздела'),
      { op: 'settings', loop_on: true, loop_start: (first - 1) * unit, loop_end: (first - 1 + bars) * unit },
      () => jump(first, bars),
    );
  apply.onclick = () => {
    const op = { op: 'section', action: action.value, first, bars };
    if (op.action === 'copy')
      Object.assign(op, { before: +before.value, copies: +copies.value, transpose: +transpose.value });
    const label = { copy: uiText('Повтор раздела'), insert: uiText('Вставлены такты'), delete: uiText('Удалены такты') }[op.action];
    commit(label, op, () => jump(op.before ?? op.first, op.bars * (op.copies ?? 1)));
  };
  const observer = new ResizeObserver(layout);
  observer.observe(map);
  whenPanelCloses(() => {
    observer.disconnect();
    stop();
  });
  layout();
  update();
}
