// The root in this panel is a listening reference. Applying a variation
// changes only selected pitches, leaving the score's scale and root alone.
function variationPanel(root = p.tonic) {
  if (armed) return toast(uiText('Сначала завершите запись'));
  if (!selected.size) return toast(uiText('Выделите ноты мелодии'));
  if (!lastDoc.supports_variations) {
    return toast(uiText('В этом строе варианты совпадают. Попробуйте более мелкое деление октавы.'));
  }
  const base = revision;
  const notes = selNotes();
  const part = current();
  const selection = { track: part.id, ids: notes.map((n) => n.id) };
  const audible = !part.mute && (part.solo || !p.tracks.some((t) => t.solo));
  const title = uiText('Варианты фразы');
  let load = 0,
    play = 0,
    chosen = null,
    key = null;
  form(
    title + ' · ' + gridName(),
    uiText`<div class="row fiveHead">
      <label for="varRoot">Тоника</label>
      <select id="varRoot">${fiveRoots(root)}</select>
      <span class="spacer"></span>
      <label class="check" title="Одна доля до и после выделения. В соло звучат только выбранные ноты.">
        <input type="checkbox" id="varMix" ${audible ? 'checked' : ''}>В миксе
      </label>
    </div>
    <div class="stack tight">
      <div class="row varHead"><small>Интервалы от тоники</small><span class="spacer"></span><small>Изменено</small></div>
      <div id="variations" role="group" aria-label="Сравнить на слух"></div>
    </div>
    <p id="varHint" aria-live="polite"></p>`,
    async () => {
      if (!chosen?.edits) return false;
      const edits = chosen.edits;
      await enqueue(async () => {
        const s = await rpc('edit', { revision: base, label: title, edits });
        applyState(s);
        selectionInfo();
        paint();
      });
      key = null;
    },
    600,
  );
  const field = $('#varRoot');
  const list = $('#variations');
  const mix = $('#varMix');
  const submit = $('#form [type=submit]');
  submit.disabled = true;
  $('#form .actions').insertAdjacentHTML(
    'afterbegin',
    uiText`<button type="button" class="withText action" id="varStop" disabled>${icon('stop', 14)}Стоп</button>`,
  );
  const stop = $('#varStop');
  const active = () => field.isConnected && dialog.open;
  const finish = (key) => rpc('finishExcerpt', { key }).catch(fail);
  function pause() {
    play++;
    stop.disabled = true;
    if (key) finish(key);
    key = null;
  }
  stop.onclick = pause;
  whenPanelCloses(pause);

  async function hear(option) {
    const stamp = ++play;
    if (window.LADA_AUDIO) {
      return fail(
        uiText('Не удалось открыть аудиовыход macOS. Проверьте устройство вывода и перезапустите Lada'),
      );
    }
    const tonic = +field.value;
    submit.disabled = true;
    try {
      const result = await rpc('fivePlay', {
        revision: base,
        selection,
        tonic,
        choice: option.id,
        mix: mix.checked,
      });
      if (!active() || stamp !== play) {
        finish(result.audition.key);
        return;
      }
      $('#dialogError').hidden = true;
      key = result.audition.key;
      stop.dataset.key = key;
      chosen = option;
      for (const b of list.children) b.setAttribute('aria-pressed', b.dataset.variation === option.id);
      submit.disabled = !chosen.edits;
      stop.disabled = false;
      playState(result.playing, result.at, 0, result.audition);
    } catch (e) {
      if (active() && stamp === play) fail(e);
    }
  }

  async function populate() {
    const stamp = ++load;
    pause();
    chosen = null;
    submit.disabled = true;
    list.replaceChildren();
    $('#varHint').textContent = '';
    try {
      const { choices, variations } = await rpc('fiveNotes', {
        revision: base,
        tonic: +field.value,
        selection,
      });
      if (stamp !== load || !active()) return;
      $('#dialogError').hidden = true;
      const all = [{ id: 'original', changed: 0, intervals: [] }, ...variations];
      list.innerHTML = all
        .map((v) => {
          const asCents = (n) => fmt(n, 1).replace(/[.,]0$/, '');
          const lines = v.intervals.map(([a, b]) => asCents(a) + ' → ' + asCents(b) + ' ¢');
          const label = lines.length ? lines.join(', ') : uiText('Оригинал');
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
          return `<button type="button" data-variation="${v.id}" aria-pressed="false" title="${esc(label)}">
          ${icon('play', 14)}
          <span>${summary.length ? summary.join('<br>') : uiText('Оригинал')}</span>
          <canvas width="536" height="76" aria-hidden="true"></canvas>
          <b>${v.changed} / ${notes.length}</b>
        </button>`;
        })
        .join('');
      for (const [i, button] of [...list.children].entries()) {
        button.onclick = () => hear(all[i]);
        drawVariation(button.querySelector('canvas'), notes, all[i].edits);
      }
      $('#varHint').textContent =
        choices.length < 2
          ? uiText('В этом строе варианты совпадают. Попробуйте более мелкое деление октавы.')
          : variations.length
            ? uiText('Сравните с оригиналом. Изменится только высота отмеченных нот.')
            : uiText(
                'Сдвигов нет. Выберите другую тонику или выделите одну мелодическую линию без аккордов.',
              );
    } catch (e) {
      if (active() && stamp === load) fail(e);
    }
  }
  field.onchange = populate;
  mix.onchange = () => {
    if (chosen) hear(chosen);
  };
  populate();
}

function drawVariation(canvas, notes, edits = []) {
  const shift = new Map();
  for (const edit of edits) for (const id of edit.ids) shift.set(id, edit.steps);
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
  for (const n of notes) {
    const dx = Math.min(w - 2, Math.round((n.start - from) * x));
    const width = Math.max(2, Math.round(n.duration * x) - 3);
    const delta = shift.get(n.id) || 0;
    const fine = n.fine || 0;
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
