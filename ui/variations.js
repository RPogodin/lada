// In coarse grids a bend can work even when no shift fits on the grid.
// Rust checks overlap, existing curves, small intervals and project limits.
function canVary(notes = selNotes()) {
  return (
    notes.length > 0 &&
    (lastDoc.supports_variations ||
      (lastDoc.supports_neighbors && notes.length >= 3) ||
      notes.some((n) => !n.bend?.length && noteSeconds(n) + 1e-9 >= 0.12))
  );
}

// The root in this panel is a listening reference. Applying a variation
// or adding a second statement leaves the scale and root alone.
function variationPanel(root = p.tonic) {
  if (armed) return toast(uiText('Сначала завершите запись'));
  if (!selected.size) return toast(uiText('Выделите ноты мелодии'));
  const base = revision;
  // Keep the offered bend and the audition identical, even if FL moves
  // on to another tempo while this comparison is open.
  let host_bpm;
  const notes = selNotes();
  const first = notes.reduce((a, n) => Math.min(a, n.start), Infinity);
  const last = notes.reduce((b, n) => Math.max(b, n.start + n.duration), 0);
  const distance = snap(last - first, 'ceil');
  const at = first + distance;
  const approachHint = uiText('Для подъезда выберите отдельную ноту от 120 мс без изгиба.');
  if (!canVary(notes)) return toast(approachHint);
  const part = current();
  const selection = { track: part.id, ids: notes.map((n) => n.id) };
  const solo = p.tracks.some((t) => t.solo);
  const audible = !part.mute && (part.solo || !solo);
  const bassTracks = p.tracks.filter(
    (t) =>
      t.id !== part.id &&
      !t.mute &&
      (!solo || t.solo) &&
      t.gain > 0 &&
      t.notes.some((n) => n.start < last && n.start + n.duration > first),
  );
  const roots = fiveRoots(root);
  const options = bassTracks.length
    ? uiText`<optgroup label="По басу">${bassTracks
        .map((t) => opt('bass-' + t.id, p.tracks.indexOf(t) + 1 + ' · ' + t.name))
        .join('')}</optgroup><optgroup label="Тоника">${roots}</optgroup>`
    : roots;
  const title = uiText('Варианты фразы');
  let initialHint = '';
  let load = 0,
    play = 0,
    chosen = null,
    transaction = null,
    key = null;
  form(
    title + ' · ' + gridName(),
    uiText`<div class="row fiveHead">
      <label for="varRoot">${bassTracks.length ? uiText('Опора') : uiText('Тоника')}</label>
      <select id="varRoot">${options}</select>
      <span class="spacer"></span>
      <label class="check" title="Оставить оригинал и поставить выбранный вариант следом, как при дублировании">
        <input type="checkbox" id="varAfter">Вставить следом
      </label>
      <label class="check" ${last - first < ppq / 16 ? 'hidden' : ''}>
        <input type="checkbox" id="varLoop">Повтор
      </label>
      <label class="check" title="Одна доля до и после выделения. В соло звучат только выбранные ноты.">
        <input type="checkbox" id="varMix" ${audible ? 'checked' : ''}>В миксе
      </label>
    </div>
    <div class="stack tight">
      <div class="row varHead">
        <small>Вариант</small>
        <div id="varScope" class="row" hidden>
          <label class="check" title="Оставить всю фразу для сравнения и менять только одну ноту.">
            <input id="varOne" type="checkbox">Одна нота
          </label>
          <div class="row" id="varFocus" hidden>
            <button type="button" class="icon" id="varPrev" aria-label="Предыдущая нота" aria-keyshortcuts="ArrowLeft" title="Предыдущая нота">${icon('left', 14)}</button>
            <output id="varAt"></output>
            <button type="button" class="icon" id="varNext" aria-label="Следующая нота" aria-keyshortcuts="ArrowRight" title="Следующая нота">${icon('right', 14)}</button>
          </div>
        </div>
        <small>Изменено</small>
      </div>
      <div id="variations" role="group" aria-label="Сравнить на слух"></div>
    </div>
    <p id="varHint" aria-live="polite"></p>`,
    async () => {
      if (!transaction) return false;
      const { edits, copy, note } = transaction;
      const label = copy ? uiText('Вставить следом') : title;
      await enqueue(async () => {
        const s = await rpc('edit', { revision: base, label, edits });
        applyState(s);
        if (copy) {
          if (at < scrollXTick || last + distance > scrollXTick + span) {
            scrollXTick = Math.max(first, Math.min(at, last + distance - span));
            geometry();
          }
          select(notes.map((_, i) => p.next_note - notes.length + i));
        } else if (note != null) select([note]);
      });
      key = null;
    },
    600,
  );
  const field = $('#varRoot');
  const one = $('#varOne');
  const prev = $('#varPrev');
  const next = $('#varNext');
  let focus, slots;
  const referenceLabel = $('label[for=varRoot]');
  const defaultLabel = referenceLabel.textContent;
  function reference(note = one.checked ? focus?.note : undefined) {
    const bass = field.value.startsWith('bass-');
    return {
      tonic: bass ? root : +field.value,
      selection: { ...selection, focus_id: note, bass_track: bass ? +field.value.slice(5) : undefined },
    };
  }
  if (!lastDoc.supports_variations) {
    field.hidden = true;
    referenceLabel.hidden = true;
  }
  const list = $('#variations');
  const hint = $('#varHint');
  const compareText = uiText('Сравните с оригиналом. Изменится только высота отмеченных нот.');
  const bendText = uiText('Подъезд плавно ведёт к высоте одной ноты. Ритм останется прежним.');
  const neighborText = uiText('Из трёх одинаковых нот сдвинется только средняя.');
  const hints = { approach: bendText, neighbor: neighborText };
  const labels = { ...fiveLabels, approach: uiText('Подъезд'), neighbor: uiText('Соседняя нота') };
  const mix = $('#varMix');
  const loop = $('#varLoop');
  const after = $('#varAfter');
  const conflict = part.notes.find((n) => n.start < last + distance && n.start + n.duration > at);
  const afterHint =
    uiText('Оригинал останется на месте. Ответ начнётся с ') + timeAt(at) + ' · ' + tickText(at);
  const submit = $('#form [type=submit]');
  submit.disabled = true;
  $('#form .actions').insertAdjacentHTML(
    'afterbegin',
    uiText`<div class="row varListen">
      <button type="button" class="withText action" id="varStop" aria-keyshortcuts="0" disabled>${icon('stop', 14)}Стоп <kbd>0</kbd></button>
      <label class="check" hidden title="Чередовать оригинал и выбранный вариант на каждом повторе">
        <input type="checkbox" id="varAB" aria-label="Чередовать оригинал и выбранный вариант на каждом повторе">A/B
      </label>
      <span id="varSide"></span>
    </div>`,
  );
  const stop = $('#varStop');
  const alternate = $('#varAB');
  const active = () => field.isConnected && dialog.open;
  const finish = (key) => rpc('finishExcerpt', { key }).catch(fail);
  function pause() {
    play++;
    stop.disabled = true;
    delete stop.dataset.key;
    $('#varSide').textContent = '';
    if (key) finish(key);
    key = null;
  }
  stop.onclick = pause;
  function unavailable(message) {
    pause();
    for (const b of list.children) b.setAttribute('aria-pressed', false);
    hint.textContent = message;
    hint.classList.add('error');
  }
  function shortcuts(e) {
    if (!active() || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || e.target === field) return;
    if (one.checked && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
      e.preventDefault();
      e.stopPropagation();
      (e.key === 'ArrowLeft' ? prev : next).click();
      return;
    }
    const digit = /^(?:Digit|Numpad)([0-9])$/.exec(e.code);
    if (!digit) return;
    const index = Number(digit[1]);
    const button = index === 0 ? stop : list.children[index - 1];
    if (!button) return;
    e.preventDefault();
    e.stopPropagation();
    if (!e.repeat) {
      if (index === 0) pause();
      else button.click();
    }
  }
  dialog.addEventListener('keydown', shortcuts);
  whenPanelCloses(() => {
    dialog.removeEventListener('keydown', shortcuts);
    pause();
  });

  async function hear(option) {
    const stamp = ++play;
    hint.classList.remove('error');
    chosen = option;
    transaction = null;
    submit.disabled = true;
    if (window.LADA_AUDIO) {
      return fail(
        uiText('Не удалось открыть аудиовыход macOS. Проверьте устройство вывода и перезапустите Lada'),
      );
    }
    const copy = after.checked;
    if (copy && conflict && revision === base) {
      const where = timeAt(Math.max(at, conflict.start));
      unavailable(
        uiText`Место занято · ${where} · #${conflict.id}. Снимите «Вставить следом» или освободите место для ответа.`,
      );
      return;
    }
    const { tonic, selection } = reference();
    const choice = option.id;
    try {
      const result = await rpc('fivePlay', {
        revision: base,
        host_bpm,
        tonic,
        selection,
        choice,
        after: copy ? at : undefined,
        mix: mix.checked,
        repeat: loop.checked,
        alternate: !copy && loop.checked && alternate.checked,
      });
      if (!active() || stamp !== play) {
        finish(result.audition.key);
        return;
      }
      $('#dialogError').hidden = true;
      key = result.audition.key;
      stop.dataset.key = key;
      hint.textContent = copy ? afterHint : chosen.edits ? hints[chosen.id] || compareText : initialHint;
      if (window.LADA_VST && result.routing_warning) {
        hint.textContent =
          vstRoutingText(result.routing_warning) + ' ' + vstRoutingHint(result.routing_warning);
      }
      for (const b of list.children) b.setAttribute('aria-pressed', b.dataset.variation === option.id);
      const edits = copy ? [{ op: 'repeat', ...selection, at, choice, tonic, host_bpm }] : chosen.edits;
      if (edits) transaction = { edits, copy, note: selection.focus_id ?? chosen.note };
      submit.disabled = !transaction;
      stop.disabled = false;
      playState(result.playing, result.at, 0, result.audition);
    } catch (e) {
      if (active() && stamp === play) {
        unavailable(e.message);
      }
    }
  }

  async function populate(target, replay = false) {
    hint.classList.remove('error');
    const stamp = ++load;
    const resume = replay && !stop.disabled ? chosen?.id : null;
    pause();
    const stopped = play;
    prev.disabled = next.disabled = true;
    chosen = null;
    transaction = null;
    submit.disabled = true;
    list.replaceChildren();
    hint.textContent = '';
    try {
      const {
        variations,
        approach,
        neighbor,
        bass,
        focus: offered,
        host_bpm: offeredTempo,
      } = await rpc('fiveNotes', {
        revision: base,
        ...reference(target),
      });
      if (stamp !== load || !active()) return;
      host_bpm = offeredTempo;
      focus = offered;
      $('#varScope').hidden = !focus || (focus.count < 2 && !one.checked);
      $('#varFocus').hidden = !one.checked;
      if (one.checked && focus) {
        const note = notes.find((n) => n.id === focus.note);
        $('#varAt').textContent = timeAt(note.start);
        $('#varAt').title = '#' + note.id + ' · ' + focus.index + ' / ' + focus.count;
        prev.disabled = focus.previous == null;
        next.disabled = focus.next == null;
      }
      referenceLabel.textContent = bass ? uiText('Бас') : defaultLabel;
      field.title = field.selectedOptions[0]?.textContent || '';
      $('#dialogError').hidden = true;
      const offeredRows = [{ id: 'original', changed: 0, intervals: [] }, ...variations];
      if (approach) offeredRows.push({ id: 'approach', changed: 1, intervals: [], ...approach });
      if (neighbor) offeredRows.push({ id: 'neighbor', changed: 1, intervals: [], ...neighbor });
      // Keep each shortcut and the arrows under the same finger when a
      // different note only accepts a subset of the available changes.
      if (!one.checked) slots = [];
      for (const { id } of offeredRows) if (!slots.includes(id)) slots.push(id);
      const all = slots.map((id) => offeredRows.find((v) => v.id === id) || { id, unavailable: true });
      list.innerHTML = all
        .map((v, i) => {
          if (v.unavailable) {
            const name = labels[v.id];
            const tip = uiText('Для этой ноты вариант недоступен');
            return `<button type="button" data-variation="${v.id}" disabled title="${tip}" aria-label="${name} · ${tip}">
              <kbd aria-hidden="true">${i + 1}</kbd>
              <span></span><span>${name}</span>
              <canvas width="536" height="76" aria-hidden="true"></canvas>
              <b>—</b>
            </button>`;
          }
          const asCents = (n) => fmt(n, 1).replace(/[.,]0$/, '');
          const lines = v.intervals.map(([a, b]) => asCents(a) + ' → ' + asCents(b) + ' ¢');
          const label = lines.length
            ? (bass ? uiText('Интервалы от баса') : uiText('Интервалы от тоники')) + ' · ' + lines.join(', ')
            : uiText('Оригинал');
          // A dense grid can contain many neighbouring thirds. Keep at most
          // two visible rows, with all precise source intervals in the title.
          const groups = new Map();
          for (const [from, to] of v.intervals) {
            if (!groups.has(to)) groups.set(to, []);
            groups.get(to).push(from);
          }
          const summary = [...groups].map(([to, sources]) => {
            if (sources.length === 1) return asCents(sources[0]) + ' → ' + asCents(to) + ' ¢';
            return Math.round(sources[0]) + '–' + Math.round(sources.at(-1)) + ' → ' + asCents(to) + ' ¢';
          });
          if (summary.length > 2) {
            const extra = summary.length - 1;
            summary.splice(1, extra, uiText('Другие интервалы') + ' · ' + extra);
          }
          let title = label;
          if (v.id === 'approach') {
            summary.push(labels.approach);
            summary.push(signed(asCents(v.start_cents)) + ' ¢ · ' + Math.round(v.arrival_ms) + uiText(' мс'));
            title = uiText('Плавный вход в одну ноту. После применения нажмите H, чтобы править изгиб.');
          } else if (v.id === 'neighbor') {
            summary.push(labels.neighbor, '0 → ' + signed(asCents(v.cents)) + ' → 0 ¢');
            title = neighborText;
          }
          return `<button type="button" data-variation="${v.id}" aria-pressed="false" aria-keyshortcuts="${i + 1}" title="${esc(title)}">
          <kbd aria-hidden="true">${i + 1}</kbd>
          ${icon('play', 14)}
          <span>${summary.length ? summary.join('<br>') : uiText('Оригинал')}</span>
          <canvas width="536" height="76" aria-hidden="true"></canvas>
          <b>${v.changed} / ${notes.length}</b>
        </button>`;
        })
        .join('');
      for (const [i, button] of [...list.children].entries()) {
        if (!all[i].unavailable) button.onclick = () => hear(all[i]);
        drawVariation(button.querySelector('canvas'), notes, all[i].edits, one.checked ? focus.note : null);
      }
      if (variations.length) initialHint = compareText;
      else if (neighbor) initialHint = neighborText;
      else if (approach) initialHint = bendText;
      else
        initialHint = lastDoc.supports_variations
          ? uiText('Сдвигов нет. Выберите другую тонику или выделите одну мелодическую линию без аккордов.')
          : lastDoc.supports_neighbors
            ? uiText('Выделите три повтора одной ноты без изгиба или одну ноту от 120 мс.')
            : approachHint;
      if (bass) {
        const coverage =
          notes.length === 1
            ? uiText('Бас звучит всю ноту.')
            : uiText`Бас звучит под ${bass.covered} из ${notes.length} нот.`;
        initialHint = bass.covered
          ? coverage +
            ' ' +
            (variations.length || approach || neighbor
              ? uiText('Сравните с оригиналом.')
              : uiText('Подходящих сдвигов нет.'))
          : uiText('Выберите дорожку, где одна нижняя нота звучит от начала до конца ноты мелодии.');
      }
      hint.textContent = after.checked ? afterHint : initialHint;
      const repeat = all.find((v) => v.id === resume);
      if (repeat && !repeat.unavailable && play === stopped) hear(repeat);
    } catch (e) {
      if (active() && stamp === load) fail(e);
    }
  }
  field.onchange = () => {
    one.checked = false;
    $('#varScope').hidden = true;
    populate();
  };
  // Keep the note the player just heard when narrowing the comparison.
  one.onchange = () => populate(one.checked ? (chosen?.note ?? focus.note) : undefined, true);
  prev.onclick = () => populate(focus.previous, true);
  next.onclick = () => populate(focus.next, true);
  mix.onchange =
    loop.onchange =
    alternate.onchange =
    after.onchange =
      () => {
        hint.classList.remove('error');
        alternate.parentNode.hidden = !loop.checked || after.checked;
        submit.textContent = after.checked ? uiText('Вставить') : uiText('Применить');
        hint.textContent = after.checked ? afterHint : initialHint;
        if (chosen) hear(chosen);
      };
  populate();
}

function drawVariation(canvas, notes, edits = [], focusID = null) {
  const shift = new Map();
  const bends = new Map();
  for (const edit of edits)
    for (const id of edit.ids) {
      if (edit.op === 'bend') bends.set(id, edit.points);
      else shift.set(id, edit.steps);
    }
  const c = canvas.getContext('2d');
  const w = canvas.width,
    h = canvas.height;
  let from = Infinity,
    to = 0,
    low = Infinity,
    high = -Infinity;
  for (const n of notes) {
    from = Math.min(from, n.start);
    to = Math.max(to, n.start + n.duration);
    const pitch = stepCents(n.step) + (n.fine || 0);
    low = Math.min(low, pitch);
    high = Math.max(high, pitch);
  }
  // One fixed scale for every row, with room for a semitone either side.
  const x = w / (to - from);
  const y = (h - 34) / (high - low + 200);
  const top = (pitch) => Math.round((high + 100 - pitch) * y + 13);
  if (focusID != null) {
    const n = notes.find((v) => v.id === focusID);
    const width = Math.max(6, Math.round(n.duration * x));
    const left = Math.min(w - width, Math.round((n.start - from) * x));
    c.fillStyle = '#7ce4bd1f';
    c.fillRect(left, 0, width, h);
    c.fillStyle = '#7ce4bd';
    c.fillRect(left, h - 3, width, 3);
  }
  for (const n of notes) {
    const dx = Math.min(w - 2, Math.round((n.start - from) * x));
    const width = Math.max(2, Math.round(n.duration * x) - 3);
    const delta = shift.get(n.id) || 0;
    const fine = n.fine || 0;
    if (bends.has(n.id)) {
      const points = bends.get(n.id);
      const mid = top(stepCents(n.step) + fine) + 4;
      const span = Math.min(width, Math.max(12, width * points.at(-1).at));
      // Exaggerate the small vertical motion so that its direction remains
      // legible even when the phrase spans several octaves.
      c.beginPath();
      for (const point of points) {
        c.lineTo(
          dx + (point.at / points.at(-1).at) * span,
          mid - (point.cents * 12) / Math.abs(points[0].cents),
        );
      }
      c.lineTo(dx + width, mid);
      c.strokeStyle = '#7ce4bd';
      c.lineWidth = 7;
      c.stroke();
      continue;
    }
    if (delta) {
      c.fillStyle = '#555e67';
      c.fillRect(dx, top(stepCents(n.step) + fine), width, 8);
    }
    c.fillStyle = delta ? '#7ce4bd' : '#afb6c0';
    const row = top(stepCents(n.step + delta) + fine);
    c.fillRect(dx, row, width, 8);
    if (delta && width >= 14) {
      // The direction remains legible in grayscale, even for one EDO step.
      const mid = dx + Math.round(width / 2);
      const edge = delta > 0 ? row - 4 : row + 12;
      c.beginPath();
      c.moveTo(mid - 7, edge);
      c.lineTo(mid, edge - 8 * Math.sign(delta));
      c.lineTo(mid + 7, edge);
      c.fill();
    }
  }
}
