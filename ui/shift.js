// Relative edits keep the original MIDI expression and pitch curves.
// Relative edits keep the original MIDI expression and pitch curves.
// Resolve the IDs inside the command queue. Key repeat can run faster than
// autosave on a large score, so computing absolute coordinates too early
// would repeatedly apply the same move.
function nudgeNotes(vertical, direction, shift, option) {
  const track = trackID,
    edo = p.edo,
    ids = new Set(selected),
    unit = option ? 1 : grid();
  return enqueue(async () => {
    const t = p.tracks.find((t) => t.id === track);
    if (!t || edo !== p.edo) return;
    const ns = t.notes.filter((n) => ids.has(n.id));
    if (ns.length !== ids.size || !ns.length) return;
    let op, label;
    if (vertical && (option || shift)) {
      const cent = option && shift;
      op = {
        op: 'shift',
        track,
        ids: [...ids],
        ...(cent ? { cents: direction } : { steps: direction * (shift ? edo : 1) }),
      };
      label = cent ? uiText('Настройка по центам') : shift ? uiText('Перенос на октаву') : uiText('Шаг строя');
    } else {
      const resize = !vertical && shift;
      const moved = resize
        ? ns.map((n) => ({ ...n, duration: clamp(n.duration + direction * unit, 1, tickTotal() - n.start) }))
        : moveGroup(ns, vertical ? 0 : direction * unit, vertical ? direction : 0);
      if (
        !moved.some(
          (n, i) => n.step !== ns[i].step || n.start !== ns[i].start || n.duration !== ns[i].duration,
        )
      )
        return;
      op = { op: 'revise', track, notes: moved };
      label = resize ? uiText('Длительность') : uiText('Сдвиг');
    }
    const s = await rpc('edit', { revision, label, edits: [op] });
    applyState(s);
    if (trackID !== track || !vertical) return;
    const first = current().notes.find((n) => n.id === ns[0].id);
    if (first) {
      const y = yAt(first.step);
      if (y < TOP || y >= BOTTOM) {
        centerStep = first.step;
        geometry();
        paint();
      }
      rpc('off', { token: 9824 }).catch(fail);
      preview(first.step, { fine: first.fine, velocity: first.velocity, token: 9824 });
    }
  });
}

async function shiftPanel() {
  if (armed) finishRecord();
  await queue;
  if (playing) await transport('pause');
  const doc = p,
    rev = revision,
    track = current(),
    group = selected.size ? selNotes() : track.notes;
  if (!group.length) return toast(uiText('Выберите дорожку с нотами'));
  const ids = group.map((n) => n.id);
  const preset = tune.ratios.filter((r) => r.ratio !== '1/1');
  let ready = null,
    stamp = 0,
    voice = 0,
    timer,
    tick,
    active = true;
  const maxStep = doc.edo * 9;
  form(
    uiText('Сдвиг нот'),
    uiText`
    <div id="sfPanel" class="stack">
      <div class="row"><strong class="sfTitle">${esc(track.name)}　· ${selected.size ? uiText('В выделении') : uiText('Вся партия')}　· нот ${ids.length}</strong><button type="button" class="action withText" id="sfCopy">${icon('copy', 14)}Для MCP</button></div>
      <div class="sfFields">
        ${num('sfSteps', uiText('Шаги ') + doc.edo + ' EDO', 1, -maxStep, maxStep)}
        ${num('sfDegrees', uiText('Ступени лада'), 0, -maxStep, maxStep)}
        ${num('sfCents', uiText('Центы'), 0, -200, 200, 'any')}
        ${num('sfTicks', uiText('Тики'), 0, -tickTotal(), tickTotal())}
        ${num('sfVelocity', uiText('Сила'), 0, -126, 126)}
      </div>
      <div class="row" id="sfRatios">
        <select id="sfRatio" aria-label="Перенести на интервал">
          ${opt('', uiText('Выбрать интервал…'))}
          ${preset.map((r) => opt(r.ratio, r.ratio + '　· ' + r.steps + uiText(' ш.　· ') + signed(fmt(r.error, 2)) + ' ¢')).join('')}
        </select>
        <select id="sfDir" aria-label="Направление переноса">${opt(1, uiText('Вверх'))}${opt(-1, uiText('Вниз'))}</select>
        ${check('sfPure', uiText('Точная дробь'), false)}
        <button type="button" class="action" id="sfClear">Сбросить</button>
      </div>
      <small>Значения прибавляются к исходным. Сдвиг по ладу сохраняет отклонение от ближайшей ступени. При точной дроби остаток попадает в центы.</small>
      <div class="sfColumns" id="sfHeader"><span>Нота</span><span>Тик</span><span>Было → станет</span><span>Сдвиг, ¢</span><span>Атака, Гц</span><span>Сила</span></div>
      <div id="sfRows" tabindex="0" aria-label="Ноты до и после переноса"></div>
      <div id="sfResult" aria-live="polite"></div>
      <div class="row">
        <div class="bendGroup">
          <button type="button" class="action withText" id="sfBefore">${icon('play', 14)}Было</button>
          <button type="button" class="action withText" id="sfAfter">${icon('play', 14)}Сдвиг</button>
          <button type="button" class="action" id="sfStop" aria-label="Остановить пробу">${icon('stop', 13)}</button>
          ${check('sfMix', uiText('В миксе'), false)}
        </div><small id="sfTime"></small>
      </div>
    </div>`,
    async () => {
      if (!active || !ready || rev !== revision) return false;
      const action = ready;
      stop();
      await enqueue(async () => {
        if (!active || ready !== action || revision !== rev)
          throw Error(uiText('Партитура обновлена. Откройте сдвиг заново'));
        const result = await rpc('edit', {
          revision: rev,
          label: uiText('Сдвиг нот'),
          edits: [{ op: 'shift', ...action }],
        });
        applyState(result);
        if (track.id === trackID && selected.size) {
          const note = selNotes()[0];
          if (
            note &&
            (yAt(note.step) < TOP ||
              yAt(note.step) >= BOTTOM ||
              xAt(note.start) < KEYS ||
              xAt(note.start) > W - 10)
          )
            focusNotes(true);
        }
      });
    },
    722,
    uiText('Сдвинуть'),
  );
  const scope = $('#sfPanel'),
    live = () => active && scope.isConnected;
  const fields = {
    steps: $('#sfSteps'),
    degrees: $('#sfDegrees'),
    cents: $('#sfCents'),
    ticks: $('#sfTicks'),
    velocity: $('#sfVelocity'),
  };
  const ratio = $('#sfRatio'),
    dir = $('#sfDir'),
    pure = $('#sfPure'),
    mix = $('#sfMix');
  const rowsEl = $('#sfRows'),
    summary = $('#sfResult'),
    info = $('#sfTime');
  const before = $('#sfBefore'),
    after = $('#sfAfter'),
    copy = $('#sfCopy'),
    submit = $('#form [type="submit"]');
  const locked = (state) => {
    before.disabled = after.disabled = copy.disabled = submit.disabled = state;
  };
  function stop() {
    ++voice;
    clearTimeout(tick);
    before.classList.remove('on');
    after.classList.remove('on');
    rpc('off', { token: 9823 }).catch(fail);
  }
  function message(text, error = false) {
    summary.textContent = text;
    summary.classList.toggle('error', error);
  }
  let exactCents = 0;
  function refresh() {
    clearTimeout(timer);
    const serial = ++stamp;
    ready = null;
    stop();
    locked(true);
    rowsEl.innerHTML = '';
    info.textContent = '';
    if (rev !== revision) return message(uiText('Партитура обновлена. Откройте сдвиг заново'), true);
    const plan = { track: track.id, ids };
    for (const [k, v] of Object.entries(fields)) {
      if (!v.validity.valid)
        return message(uiText('Проверьте значение в поле «') + v.parentElement.textContent.trim() + '»', true);
      const value = k === 'cents' && ratio.value && pure.checked ? exactCents : +v.value;
      if (value) plan[k] = value;
    }
    if (Object.keys(plan).length === 2) return message(uiText('Укажите изменение хотя бы одного параметра'));
    message(uiText('Проверяю ноты…'));
    timer = setTimeout(async () => {
      try {
        const r = await rpc('shiftPlan', { revision: rev, plan });
        if (!live() || serial !== stamp) return;
        if (r.error) return message(r.error, true);
        ready = plan;
        const describe = (v) => signed(fmt(v, 2));
        const movement =
          Math.abs(r.high - r.low) < 0.00001 ? describe(r.low) : describe(r.low) + ' … ' + describe(r.high);
        message(
          uiText('Высота ') +
            movement +
            ' ¢　· ' +
            timeAt(r.from) +
            ' – ' +
            timeAt(r.to) +
            (r.rows.length < r.count ? uiText('　· первые 64 ноты') : ''),
        );
        rowsEl.innerHTML = r.rows
          .map(
            ([id, , oldStep, at, step, fine, hz, delta, vel]) => uiText`
          <div class="sfColumns">
            <span>#${id}</span><span>${at}</span><span title="Поправка ${describe(fine)} ¢">${esc(spelled(oldStep).name)} → <b>${esc(spelled(step).name)}</b></span>
            <span>${describe(delta)}</span><span>${fmt(hz, 2)}</span><span>${vel}</span>
          </div>`,
          )
          .join('');
        info.textContent = r.different_start
          ? uiText('У каждого варианта своё начало')
          : r.limited
            ? uiText('Проба до 30 с')
            : '';
        locked(false);
      } catch (e) {
        if (live() && serial === stamp) message(String(e), true);
      }
    }, 60);
  }
  function interval() {
    const r = preset.find((r) => r.ratio === ratio.value);
    dir.disabled = pure.disabled = !r;
    if (!r) {
      fields.cents.removeAttribute('title');
      return;
    }
    fields.steps.value = +dir.value * r.steps;
    fields.degrees.value = 0;
    exactCents = pure.checked ? -dir.value * r.error : 0;
    fields.cents.value = +exactCents.toFixed(5);
    fields.cents.title = pure.checked ? uiText('Точная поправка ') + signed(fmt(exactCents, 11)) + ' ¢' : '';
    refresh();
  }
  async function hear(original) {
    if (!ready || rev !== revision) return;
    stop();
    const id = voice;
    try {
      const reply = await rpc('shiftPlay', { revision: rev, plan: ready, original, mix: mix.checked });
      if (!live() || id !== voice) return;
      const b = original ? before : after;
      b.classList.add('on');
      tick = setTimeout(() => b.classList.remove('on'), reply.seconds * 1000);
    } catch (e) {
      if (live()) fail(e);
    }
  }
  for (const [k, v] of Object.entries(fields))
    v.oninput = () => {
      if (!['ticks', 'velocity'].includes(k)) {
        ratio.value = '';
        interval();
      }
      refresh();
    };
  $('#sfClear').onclick = () => {
    for (const f of Object.values(fields)) f.value = 0;
    ratio.value = '';
    pure.checked = false;
    dir.value = 1;
    interval();
    refresh();
  };
  ratio.onchange = dir.onchange = pure.onchange = interval;
  before.onclick = () => hear(true);
  after.onclick = () => hear(false);
  $('#sfStop').onclick = mix.onchange = stop;
  copy.onclick = async () => {
    if (!ready || revision !== rev) return;
    const text = JSON.stringify({ revision: rev, dry_run: true, edits: [{ op: 'shift', ...ready }] });
    if (text.length > 65536) return toast(uiText('Для большого выделения передайте агенту selection_id из studio'));
    if (await rpc('copySetup', { text })) toast(uiText('Скопирована команда edit для проверки'));
    else fail(uiText('Не удалось скопировать команду'));
  };
  whenPanelCloses(() => {
    active = false;
    clearTimeout(timer);
    stop();
  });
  interval();
  refresh();
}
