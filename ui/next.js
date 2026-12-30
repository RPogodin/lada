// Every audition starts from the same few notes. Only Insert writes the
// chosen continuation, on the same revision that supplied the options.
async function nextNotePanel(keepMix) {
  if (armed) return toast(uiText('Сначала завершите запись'));
  if (pending) await queue;
  if (!selected.size) return toast(uiText('Выделите ноты мелодии'));
  const part = current();
  const base = revision;
  const args = {
    revision: base,
    selection: { track: part.id, ids: [...selected] },
    tonic: p.tonic,
    next_unit: grid(),
  };
  const solo = p.tracks.some((t) => t.solo);
  const audible = (t) => !t.mute && (!solo || t.solo) && t.gain > 0;
  const inMix = audible(part) && p.tracks.some((t) => t !== part && audible(t) && t.notes.length);
  const title = uiText('Следующая нота');
  const labels = {
    between: uiText('Между'),
    up: uiText('Вверх'),
    down: uiText('Вниз'),
    color: uiText('Микротон'),
    home: uiText('К тонике'),
  };
  let offer,
    chosen,
    key,
    continueAfterInsert = false,
    playingRequest = 0;
  form(
    title + ' · ' + gridName(),
    uiText`<div class="row fiveHead">
      <span id="nextAt"></span>
      <span class="spacer"></span>
      <label class="check" title="Одна доля до и после выделения. В соло звучат только выбранные ноты.">
        <input type="checkbox" id="nextMix" ${inMix ? 'checked' : ''}>В миксе
      </label>
    </div>
    <div id="nextChoices" role="group" aria-label="Сравнить на слух"></div>
    <p id="nextHint" aria-live="polite"></p>`,
    async () => {
      if (!chosen) return false;
      const note = chosen;
      const again = continueAfterInsert;
      await enqueue(async () => {
        const s = await rpc('edit', { revision: base, label: title, edits: note.edits });
        applyState(s);
        if (offer.at < scrollXTick || offer.at + offer.duration > scrollXTick + span) {
          scrollXTick = Math.max(0, Math.min(offer.at, offer.at + offer.duration - span * 0.85));
        }
        if(ink.active && Math.abs(ink.center-stepCents(note.step))>ink.range*.46) ink.center=stepCents(note.step);
        else if (closestIndex(note.step) > topIndex || closestIndex(note.step) <= topIndex - pSteps())
          centerStep = note.step;
        geometry();
        select([p.next_note - 1]);
      });
      key = null;
      // Reopen with a fresh revision and selection. Closing manually
      // before a slow edit returns must never open another dialog.
      if (again && active()) {
        const keep = mix.checked;
        close();
        await nextNotePanel(keep);
      }
    },
    548,
    uiText('Вставить'),
  );
  const list = $('#nextChoices');
  const mix = $('#nextMix');
  if (typeof keepMix === 'boolean') mix.checked = keepMix;
  const hint = $('#nextHint');
  const insert = $('#form [type=submit]');
  insert.setAttribute('aria-keyshortcuts', 'Enter Shift+Enter');
  const keys = uiText('Enter · Вставить　⇧Enter · Вставить и продолжить');
  insert.title = keys;
  insert.disabled = true;
  $('#form .actions').insertAdjacentHTML(
    'afterbegin',
    uiText`<button type="button" class="withText action" id="nextStop" aria-keyshortcuts="0" disabled>${icon('stop', 14)}Стоп <kbd>0</kbd></button>`,
  );
  const stop = $('#nextStop');
  const active = () => list.isConnected && dialog.open;
  const finish = (k) => rpc('finishExcerpt', { key: k }).catch(fail);
  function pause() {
    playingRequest++;
    stop.disabled = true;
    delete stop.dataset.key;
    if (key) finish(key);
    key = null;
  }
  function shortcuts(e) {
    if (!active() || e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.shiftKey && e.key !== 'Enter') return;
    const digit = /^(?:Digit|Numpad)([0-4])$/.exec(e.code);
    const button = digit
      ? +digit[1] === 0
        ? stop
        : list.children[+digit[1] - 1]
      : e.key === 'Enter' &&
          chosen &&
          (e.target === insert ||
            !e.target.matches('button') ||
            e.target.getAttribute('aria-pressed') === 'true')
        ? insert
        : null;
    if (!button) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat || button.disabled) return;
    continueAfterInsert = button === insert && e.shiftKey;
    button.click();
    continueAfterInsert = false;
  }
  stop.onclick = pause;
  dialog.addEventListener('keydown', shortcuts);
  whenPanelCloses(() => {
    dialog.removeEventListener('keydown', shortcuts);
    pause();
  });
  let guide = uiText('Слушайте конец фразы с каждой нотой. Интервал учитывает изгиб последней ноты.');
  function show(option) {
    chosen = option;
    insert.disabled = !chosen;
    for (const b of list.children) b.setAttribute('aria-pressed', b.dataset.next === chosen?.id);
  }
  async function hear(option) {
    const stamp = ++playingRequest;
    show(null);
    if (window.LADA_AUDIO)
      return fail(
        uiText('Не удалось открыть аудиовыход macOS. Проверьте устройство вывода и перезапустите Lada'),
      );
    try {
      const result = await rpc('fivePlay', { ...args, choice: option.id, mix: mix.checked });
      if (!active() || stamp !== playingRequest) {
        finish(result.audition.key);
        return;
      }
      $('#dialogError').hidden = true;
      key = result.audition.key;
      stop.dataset.key = key;
      stop.disabled = false;
      show(option);
      hint.textContent =
        window.LADA_VST && result.routing_warning
          ? vstRoutingText(result.routing_warning) + ' ' + vstRoutingHint(result.routing_warning)
          : keys;
      playState(result.playing, result.at, 0, result.audition);
    } catch (e) {
      if (active() && stamp === playingRequest) {
        pause();
        fail(e);
      }
    }
  }
  mix.onchange = () => {
    if (chosen) hear(chosen);
  };
  try {
    const data = await rpc('fiveNotes', args);
    if (!active()) return;
    args.host_bpm = data.host_bpm;
    offer = data.next;
    const context = offer.context.map((id) => part.notes.find((n) => n.id === id));
    const last = context.at(-1);
    if (offer.arrival != null) {
      context.push(part.notes.find((n) => n.id === offer.arrival));
      guide = uiText('Зелёная нота встанет в паузу. Справа показан интервал до неё и до следующей ноты.');
    }
    const from = pitch(last.step, (last.fine || 0) + bendAt(last.bend || [], 1));
    $('#nextAt').textContent =
      from.name +
      (from.cents ? ' ' + signed(from.cents) + ' ¢' : '') +
      ' · ' +
      uiText('Начало') +
      ' ' +
      timeAt(offer.at);
    $('#nextAt').title = tickText(offer.at);
    hint.textContent = guide;
    for (const [i, n] of offer.choices.entries()) {
      const delta = signed(fmt(n.cents, 1).replace(/[.,]0$/, '')) + ' ¢';
      const after = n.to_arrival == null ? '' : signed(fmt(n.to_arrival, 1).replace(/[.,]0$/, '')) + ' ¢';
      const freq = fmt(n.hz, 2) + ' ' + uiText('Гц');
      const tip = pitchReadout(n.step, 0, '');
      list.insertAdjacentHTML(
        'beforeend',
        `<button type="button" data-next="${n.id}" title="${esc(tip)}" aria-pressed="false" aria-keyshortcuts="${i + 1}">
        <kbd aria-hidden="true">${i + 1}</kbd>${icon('play', 14)}
        <span>${labels[n.id]}</span>
        <canvas width="360" height="76" aria-hidden="true"></canvas>
        <span class="nextDelta">${delta}</span><small class="${after ? 'nextAfter' : ''}">${after || freq}</small>
      </button>`,
      );
      const b = list.lastElementChild;
      b.onclick = () => {
        b.focus();
        hear(n);
      };
      drawNextNote(b.querySelector('canvas'), context, offer, n);
    }
    if (document.activeElement === $('#closeDialog')) list.firstElementChild.focus();
  } catch (e) {
    if (active()) fail(e);
  }
}

// Match both axes between options. Preserve the final bend, even when
// the source note's pitch at release is far from its attack.
function drawNextNote(canvas, context, offer, option) {
  const c = canvas.getContext('2d');
  const first = context[0].start;
  const end =
    offer.arrival == null ? offer.at + offer.duration : context.at(-1).start + context.at(-1).duration;
  const scale = canvas.width / (end - first);
  const lines = context.map((n) =>
    withEnds(n.bend || []).map((b) => [
      n.start + n.duration * b.at,
      stepCents(n.step) + (n.fine || 0) + b.cents,
    ]),
  );
  const heights = [...offer.choices.map((n) => stepCents(n.step)), ...lines.flat().map((point) => point[1])];
  const high = Math.max(...heights);
  const factor = (canvas.height - 20) / Math.max(200, high - Math.min(...heights));
  const top = (pitch) => 10 + (high - pitch) * factor;
  const x = (t) => (t - first) * scale;
  c.lineWidth = 7;
  c.strokeStyle = '#afb6c0';
  for (const line of lines) {
    c.beginPath();
    for (const [t, h] of line) c.lineTo(x(t), top(h));
    c.stroke();
  }
  c.fillStyle = '#7ce4bd';
  const w = Math.min(canvas.width, Math.max(5, offer.duration * scale - 3));
  const left = Math.min(canvas.width - w, x(offer.at) + 1.5);
  c.fillRect(left, top(stepCents(option.step)) - 5, w, 10);
}
