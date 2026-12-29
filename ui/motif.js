// Compare the source and pitched alternatives at the same place in the mix.
// A pin always means "keep the source pitch", independent of the chosen style.
async function motifPanel() {
  if (armed) finishRecord();
  await queue;
  if (playing) await transport('pause');
  const doc = p,
    base = revision,
    source = current(),
    track = source.id,
    notes = (selected.size ? selNotes() : source.notes.slice()).sort((a, b) => a.start - b.start),
    ink = color(source);
  if (notes.length < 2 || notes.length > 128) return toast(uiText('Выделите фразу из 2–128 нот одной мелодии'));
  if (notes.some((n, i) => i > 0 && n.start === notes[i - 1].start))
    return toast(uiText('Для мотива выделите по одной ноте на каждое начало'));
  const origin = notes[0].start,
    length = Math.max(...notes.map((n) => n.start + n.duration)) - origin,
    bar = ppq * doc.beats_per_bar,
    nextBar = Math.ceil((origin + length) / bar) + 1,
    clock = tempoClock(doc),
    ids = notes.map((n) => n.id),
    pins = new Set();
  const startOf = (n) => (n - 1) * bar + (origin % bar);
  const occupied = (tick) =>
    notesBetween(source, tick, tick + length).some(
      (n) => n.start < tick + length && n.start + n.duration > tick,
    );
  let freeBar = nextBar;
  while (freeBar <= 512 && occupied(startOf(freeBar))) freeBar++;
  const hasSpace = startOf(freeBar) + length <= 512 * bar;
  let active = 0,
    hover = -1,
    seed = 0,
    style = 'echo',
    choice,
    report,
    request = 0,
    alive = true,
    delayed,
    playSide,
    token = 0,
    move,
    releaseTimer,
    offset = 0;
  modal(
    uiText('Варианты мотива · ') + doc.edo + ' EDO',
    uiText`<form id="form" class="stack">
    <div class="row">
      <div id="mvStyles" class="bendGroup"></div>
      <button type="button" class="action withText" id="mvShuffle" title="Изменить рисунок, сохранив закреплённые ноты">${icon('loop', 14)}<span>Вариант 1</span></button>
    </div>
    <div class="stack tight" id="mvPlot">
      <div class="row"><small id="mvStats" aria-live="polite"></small><small id="mvTuning"></small></div>
      <div id="mvView"><canvas id="mvGraph" tabindex="0" role="group" aria-label="Сравнить высоты мотива. Стрелки выбирают ноту, пробел закрепляет исходную высоту, Enter задаёт начало прослушивания"></canvas><div id="mvNeedle" hidden></div></div>
      <div class="row mvLegend"><span>● &nbsp;Исходные</span><span style="color:${ink}">● &nbsp;Вариант</span><span>◆ &nbsp;Закреплены</span><div class="spacer"></div><small id="mvLabels" aria-live="polite"></small></div>
    </div>
    <div class="row" id="mvParams">
      <label id="mvStrength"><span>Сила изменений <output id="mvAmount">55</output></span><input id="mvLevel" type="range" min="1" max="100" step="1" value="55"></label>
      ${check('mvScale', uiText('Только по ладу'), false)}
      <button type="button" class="action" id="mvEnds">Края</button>
      <button type="button" class="action" id="mvClear" disabled>Снять все</button>
    </div>
    <div class="row">
      <div class="bendGroup">
        <button type="button" class="action withText" id="mvBefore">${icon('play', 14)}Исходный</button>
        <button type="button" class="action withText" id="mvAfter">${icon('play', 14)}Вариант</button>
        <button type="button" class="action" id="mvStop" title="Остановить" aria-label="Остановить">${icon('stop', 13)}</button>
        ${check('mvMix', uiText('В миксе'), true)}
      </div>
      <small id="mvTime"></small>
    </div>
    <hr>
    <div class="row" id="mvApply">
      <div class="bendGroup">
        <select id="mvPlace" aria-label="Куда записать вариант">
          <option value="replace">Заменить на месте</option>
          <option value="after" ${nextBar > 512 ? 'disabled' : ''}>Следом · такт ${nextBar}</option>
          <option value="bar">В другой такт</option>
        </select>
        <input aria-label="Такт назначения" hidden id="mvBar" type="number" step="1" min="1" max="512" value="${hasSpace ? freeBar : 1}">
        <small id="mvDest"></small>
      </div>
      ${applyButtons()}
    </div>
  </form>`,
    780,
  );
  const scope = $('#form'),
    graph = $('#mvGraph'),
    level = $('#mvLevel'),
    needle = $('#mvNeedle'),
    styles = $('#mvStyles'),
    ok = scope.querySelector('[type=submit]'),
    mix = $('#mvMix'),
    place = $('#mvPlace'),
    number = $('#mvBar'),
    scale = $('#mvScale'),
    before = $('#mvBefore'),
    after = $('#mvAfter'),
    clear = $('#mvClear'),
    ends = $('#mvEnds'),
    labels = $('#mvLabels'),
    stats = $('#mvStats'),
    tuning = $('#mvTuning'),
    dest = $('#mvDest'),
    time = $('#mvTime');
  scale.disabled = !doc.scale.length;
  ends.disabled = notes.length < 3;
  const target = () =>
    place.value === 'replace'
      ? origin
      : startOf(place.value === 'bar' ? clamp(number.valueAsNumber, 1, 512) : nextBar);
  function describe() {
    const k = hover === -1 ? (graph === document.activeElement ? active : -1) : hover;
    if (k < 0) {
      labels.textContent = uiText('Нажмите на ноту, чтобы закрепить. На линейку — чтобы слушать отсюда');
    } else {
      const a = notes[k].step,
        b = choice?.steps[k] ?? a;
      labels.textContent =
        (pins.has(ids[k]) ? uiText('Закреплена · ') : '') +
        timeAt((Number.isFinite(target()) ? target() : origin) + notes[k].start - origin) +
        ' · ' +
        signed(a) +
        ' → ' +
        signed(b) +
        ' · ' +
        signed(fmt(stepCents(b) - stepCents(a))) +
        ' ¢';
    }
    const start = target() + offset;
    time.textContent = Number.isFinite(start)
      ? timeAt(start) + ' · ' + fmt(Math.min(12, clock.between(start, target() + length))) + uiText(' с')
      : '';
  }
  function draw() {
    const w = graph.clientWidth,
      h = graph.clientHeight,
      dpr = window.devicePixelRatio || 1;
    graph.width = w * dpr;
    graph.height = h * dpr;
    const c = graph.getContext('2d');
    c.scale(dpr, dpr);
    c.fillStyle = '#15171b';
    c.fillRect(0, 0, w, h);
    const variants = report?.variants.flatMap((v) => v.steps) || [];
    const values = notes.map((n) => n.step).concat(variants);
    const lo = Math.min(...values) - 1,
      hi = Math.max(...values) + 1,
      x = (tick) => (tick * w) / length,
      y = (s) => h - 12 - ((h - 45) * (s - lo)) / (hi - lo),
      size = clamp(((h - 45) / (hi - lo)) * 0.82, 3, 12);
    c.font = '11px Menlo,monospace';
    c.textBaseline = 'middle';
    c.fillStyle = '#202329';
    c.fillRect(0, 0, w, 22);
    const at = Number.isFinite(target()) ? target() : origin;
    let stride = ppq;
    while ((stride * w) / length < 12) stride *= 2;
    const tickStep = stride > bar ? Math.ceil(stride / bar) * bar : ppq;
    for (let beat = Math.floor(at / tickStep) * tickStep; beat <= at + length; beat += tickStep) {
      const left = Math.round(x(beat - at)),
        isBar = beat % bar === 0;
      if (left < 0) continue;
      c.fillStyle = isBar ? '#383b44' : '#24272d';
      c.fillRect(left, 22, 1, h - 22);
      if (isBar && left < w - 21 && Math.floor(beat / bar) % Math.max(1, Math.ceil(39 / x(bar))) === 0) {
        c.fillStyle = '#b4bdc8';
        c.fillText(String(1 + beat / bar), left + 6, 11);
      }
    }
    for (let s = Math.ceil((lo - doc.tonic) / doc.edo) * doc.edo + doc.tonic; s < hi; s += doc.edo) {
      c.fillStyle = '#ffffff12';
      c.fillRect(0, y(s), w, 1);
    }
    const focus = hover < 0 && graph === document.activeElement ? active : hover;
    notes.forEach((n, i) => {
      const s = choice?.steps[i] ?? n.step,
        left = x(n.start - origin),
        width = Math.max(1, x(n.duration) - 1.5),
        mid = left + width / 2,
        y0 = y(n.step),
        y1 = y(s);
      if (focus === i) {
        c.fillStyle = '#ffffff13';
        c.fillRect(left, 0, width, h);
      }
      if (n.step !== s) {
        c.fillStyle = '#818896';
        c.fillRect(left, y0 - size / 2, width, size);
        c.fillStyle = ink + '66';
        c.fillRect(mid, Math.min(y0, y1), 1, Math.abs(y0 - y1));
      }
      c.fillStyle = choice ? ink : '#858b95';
      c.fillRect(left, y1 - size / 2, width, size);
      if (width > 28 && size >= 10) {
        c.fillStyle = '#14201f';
        c.fillText(signed(s), left + 4, y1 + 0.5);
      }
      if (pins.has(n.id)) {
        c.save();
        c.translate(mid, Math.max(28, y1 - size / 2 - 7));
        c.rotate(Math.PI / 4);
        c.fillStyle = '#ffcb85';
        c.fillRect(-3, -3, 6, 6);
        c.restore();
      }
    });
    c.fillStyle = '#efb979';
    c.fillRect(Math.floor(x(offset)), 0, 1.5, h);
  }
  function stop() {
    ++token;
    clearTimeout(releaseTimer);
    cancelAnimationFrame(move);
    if (playSide) rpc('off', { token: 9813 }).catch(fail);
    playSide = null;
    before.classList.remove('on');
    after.classList.remove('on');
    needle.hidden = true;
  }
  async function hear(side) {
    if (!choice) return;
    if (revision !== base) return fail(uiText('Мелодия изменилась. Откройте варианты мотива заново'));
    stop();
    playSide = side;
    const id = ++token;
    (side === 'before' ? before : after).classList.add('on');
    const { op, ...motif } = choice.edits[0];
    try {
      const data = await rpc('hearMotif', {
        revision: base,
        motif,
        from: report.from + offset,
        original: side === 'before',
        mix: mix.checked,
      });
      if (!alive || id !== token) return;
      const began = performance.now();
      needle.hidden = false;
      const tick = () => {
        if (id !== token || !alive) return;
        const now = Math.min(data.to, clock.after(data.from, (performance.now() - began) / 1000));
        needle.style.left = (100 * (now - report.from)) / length + '%';
        if (now < data.to) move = requestAnimationFrame(tick);
      };
      tick();
      releaseTimer = setTimeout(
        () => {
          if (id === token) stop();
        },
        1000 * data.seconds + 500,
      );
    } catch (error) {
      if (alive && id === token) {
        stop();
        fail(error);
      }
    }
  }
  function ready(val) {
    ok.disabled = before.disabled = after.disabled = !val;
  }
  function choose(v) {
    choice = v;
    style = v.style;
    styles.querySelectorAll('button').forEach((b) => b.classList.toggle('on', b.dataset.motif === style));
    stats.textContent = uiText`Изменено ${v.changed} из ${notes.length} · закреплено ${pins.size}`;
    tuning.textContent = uiText('От полутонов в среднем ') + fmt(v.mean_interval_distance_from_12edo_cents) + ' ¢';
    tuning.title =
      uiText('Среднее расстояние между мелодическими интервалами сетки и ближайшим числом полутонов. Индивидуальные поправки и изгибы сюда не входят.');
    dest.textContent = report.bars > doc.bars ? uiText('До ') + report.bars + uiText(' тактов') : '';
    ready(true);
    describe();
    draw();
    if (playSide) hear(playSide);
  }
  function refresh(delay = 0) {
    clearTimeout(delayed);
    stop();
    const id = ++request;
    $('#dialogError').hidden = true;
    $('#mvAmount').value = level.value;
    level.style.setProperty('--pct', ((level.valueAsNumber - 1) / 99) * 100 + '%');
    clear.disabled = !pins.size;
    ends.classList.toggle('on', pins.has(ids[0]) && pins.has(ids.at(-1)));
    number.hidden = number.disabled = place.value !== 'bar';
    ok.textContent = place.value === 'replace' ? uiText('Применить') : uiText('Добавить');
    ready(false);
    choice = report = undefined;
    styles.querySelectorAll('button').forEach((b) => (b.disabled = true));
    stats.textContent = uiText('Подбираю варианты…');
    tuning.textContent = dest.textContent = '';
    describe();
    draw();
    delayed = setTimeout(async () => {
      if (!alive || request !== id) return;
      try {
        if (base !== revision) throw Error(uiText('Мелодия изменилась. Откройте варианты мотива заново'));
        if (!number.disabled && (!number.validity.valid || !number.value))
          throw Error(uiText('Укажите такт от 1 до 512'));
        if (place.value !== 'replace') {
          if (target() + length > 512 * bar) throw Error(uiText('Вариант выходит за пределы 512 тактов'));
          if (occupied(target()))
            throw Error(
              uiText('Это место уже занято. ') +
                (hasSpace
                  ? uiText('Свободное место есть в такте ') + freeBar + uiText('. Выберите «В другой такт».')
                  : uiText('Выберите другой такт или замену на месте.')),
            );
        }
        const motif = {
          track,
          ids,
          pin: [...pins],
          in_scale: scale.checked,
          seed,
          amount: level.valueAsNumber,
          ...(place.value === 'replace' ? {} : { at: target() }),
        };
        const data = await rpc('motif', { motif, revision: base });
        if (!alive || id !== request) return;
        report = data;
        styles.innerHTML = data.variants
          .map((v) => `<button type="button" class="action" data-motif="${v.style}">${esc(v.name)}</button>`)
          .join('');
        styles.querySelectorAll('button').forEach((b, i) => (b.onclick = () => choose(data.variants[i])));
        choose(data.variants.find((v) => v.style === style) || data.variants[0]);
      } catch (error) {
        if (!alive || id !== request) return;
        stats.textContent = uiText('Нет подходящих вариантов');
        fail(error);
      }
    }, delay);
  }
  function pin(i) {
    const id = ids[i];
    if (pins.has(id)) pins.delete(id);
    else if (pins.size === notes.length - 1) return fail(uiText('Оставьте хотя бы одну ноту для изменений'));
    else pins.add(id);
    refresh();
  }
  function under(e) {
    const bounds = graph.getBoundingClientRect();
    const tick = ((e.clientX - bounds.left) / bounds.width) * length + origin;
    let pos = 0;
    for (let i = 1; i < notes.length && notes[i].start <= tick; i++) pos = i;
    return pos;
  }
  function locate(i) {
    offset = notes[i].start - origin;
    describe();
    draw();
    if (playSide) hear(playSide);
  }
  graph.onpointermove = (e) => {
    hover = under(e);
    describe();
    draw();
  };
  graph.onpointerleave = () => {
    hover = -1;
    describe();
    draw();
  };
  graph.onclick = (e) => {
    active = under(e);
    if (e.clientY - graph.getBoundingClientRect().top <= 22 || e.altKey) locate(active);
    else pin(active);
  };
  graph.onfocus = graph.onblur = () => {
    describe();
    draw();
  };
  graph.onkeydown = (e) => {
    if (!['ArrowLeft', 'ArrowRight', 'Enter', ' '].includes(e.key)) return;
    e.preventDefault();
    e.stopPropagation();
    hover = -1;
    if (e.key === ' ') return pin(active);
    if (e.key === 'Enter') return locate(active);
    active = clamp(active + (e.key === 'ArrowRight' ? 1 : -1), 0, notes.length - 1);
    describe();
    draw();
  };
  before.onclick = () => hear('before');
  after.onclick = () => hear('after');
  $('#mvStop').onclick = stop;
  $('#mvShuffle').onclick = () => {
    seed = (seed + 1) >>> 0;
    $('#mvShuffle span').textContent = uiText('Вариант ') + (seed + 1);
    refresh();
  };
  level.oninput = () => refresh(130);
  scale.onchange = place.onchange = () => refresh();
  number.oninput = () => refresh(180);
  mix.onchange = () => {
    if (playSide) hear(playSide);
  };
  clear.onclick = () => {
    pins.clear();
    refresh();
  };
  ends.title = uiText('Закрепить первую и последнюю ноты');
  ends.onclick = () => {
    const a = ids[0],
      b = ids.at(-1);
    if (pins.has(a) && pins.has(b)) {
      pins.delete(a);
      pins.delete(b);
    } else {
      if (new Set([...pins, a, b]).size === notes.length)
        return fail(uiText('Оставьте хотя бы одну ноту для изменений'));
      pins.add(a);
      pins.add(b);
    }
    refresh();
  };
  $('#cancel').onclick = close;
  scope.onsubmit = async (e) => {
    e.preventDefault();
    if (!choice || ok.disabled) return;
    if (base !== revision) return fail(uiText('Мелодия изменилась. Откройте варианты мотива заново'));
    stop();
    scope.inert = true;
    ready(false);
    const append = place.value !== 'replace',
      ops = choice.edits;
    try {
      await edit(uiText('Вариант мотива'), ops, () => {
        selectTrack(track);
        select(
          append
            ? current()
                .notes.filter((n) => n.id >= doc.next_note)
                .map((n) => n.id)
            : ids,
        );
        if (append) focusNotes(true);
      });
      if (scope.isConnected) close();
    } catch (e) {
      fail(e);
    } finally {
      scope.inert = false;
      ready(true);
    }
  };
  const observer = new ResizeObserver(draw);
  observer.observe(graph);
  whenPanelCloses(() => {
    alive = false;
    stop();
    clearTimeout(delayed);
    observer.disconnect();
  });
  refresh();
}
