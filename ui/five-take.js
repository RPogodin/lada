// A short, panel-local history of the six buttons. Store positions rather
// than pitches, so a change of scale preserves the rhythm and fingering.
function fiveTake(track, base, field, choice, stopKeys) {
  const panel = $('#fiveTake'),
    hint = $('#fiveHint'),
    original = hint.textContent,
    graph = $('#fiveContour'),
    play = $('#fiveReplay'),
    clear = $('#fiveClear'),
    insert = $('#fiveInsert'),
    submit = $('#form [type=submit]');
  const start = clamp(Math.round(at), 0, tickTotal() - 1);
  const live = () => panel.isConnected && dialog.open;
  const now = () => Math.round(performance.now());
  let taps = [],
    sent = false,
    replaying = false,
    busy = false,
    version = 0,
    timer;
  insert.textContent = uiText('Вставить') + ' · ' + timeAt(start);

  function keys() {
    const first = taps[0].down;
    const time = now();
    return taps.map(({ slot, down, up }) => [
      slot,
      down - first,
      clamp((up ?? time) - down, 120, 30000) + down - first,
    ]);
  }
  function show() {
    panel.hidden = !taps.length;
    $('#fiveTip').hidden = !panel.hidden;
    hint.textContent = taps.length
      ? uiText('Нажмите на строку, чтобы услышать свой мотив в этом ладу.')
      : original;
    if (panel.hidden) return;
    play.innerHTML =
      icon(replaying ? 'stop' : 'play', 14) + (replaying ? uiText('Стоп') : uiText('Мой мотив'));
    play.disabled = insert.disabled = busy || !choice();
    clear.disabled = busy;
    const phrase = keys();
    const degrees = choice()?.cents;
    const length = Math.max(500, ...phrase.map((n) => n[2]));
    graph.replaceChildren();
    for (const [i, [slot, from, to]] of phrase.entries()) {
      const again = phrase.slice(i + 1).find((key) => key[0] === slot);
      const line = document.createElement('i');
      line.style.left = (100 * from) / length + '%';
      line.style.width = (100 * (Math.min(to, again?.[1] ?? to) - from)) / length + '%';
      line.style.bottom = 2 + (degrees?.[slot] ?? 1200) / 48 + 'px';
      graph.append(line);
    }
  }
  function begin(slot) {
    const tap = { slot, down: now() };
    // A rest separates ideas on the *next* attack. Waiting to choose a
    // different scale or a root leaves the last phrase available to insert.
    if (taps.every((k) => k.up != null && tap.down - k.up > 2000)) taps = [];
    taps = taps.filter((k) => tap.down - k.down <= 12000).slice(-15);
    taps.push(tap);
    show();
    return tap;
  }
  function end(tap) {
    if (tap.up != null) return;
    tap.up = now();
    if (live()) show();
  }
  function stop() {
    version++;
    clearTimeout(timer);
    if (sent) rpc('off', { token: 9826 }).catch(fail);
    sent = replaying = false;
    if (live()) show();
  }
  function request(listen) {
    return rpc('fiveTake', {
      revision: base,
      track,
      at: start,
      tonic: +field.value,
      choice: choice().id,
      keys: keys(),
      listen,
    });
  }
  async function replay() {
    stopKeys();
    if (!choice() || !taps.length || busy) return;
    const id = ++version;
    sent = replaying = true;
    show();
    try {
      const result = await request(true);
      // Only the button uses a UI timer. The host can suspend its audio
      // clock or change tempo. Never cut the sound based on wall time.
      if (id === version && live())
        timer = setTimeout(
          () => {
            replaying = false;
            if (live()) show();
          },
          result.seconds * 1000 + 300,
        );
    } catch (error) {
      if (id !== version || !live()) return;
      stop();
      fail(error);
    }
  }
  clear.onclick = () => {
    stopKeys();
    taps = [];
    show();
  };
  play.onclick = () => (replaying ? stop() : replay());
  insert.onclick = async () => {
    if (busy || !choice() || !taps.length || submit.disabled) return;
    if (base !== revision) return fail(uiText('Партитура обновлена. Откройте настройки заново'));
    busy = field.disabled = true;
    stopKeys();
    submit.disabled = true;
    try {
      const { edits } = await request(false);
      if (!live()) return;
      await enqueue(async () => {
        if (!live()) return;
        const first = p.next_note;
        const fresh = await rpc('edit', { revision: base, label: uiText('Мой мотив'), edits });
        if (live()) close();
        applyState(fresh);
        selectTrack(track);
        select(
          current()
            .notes.filter((n) => n.id >= first)
            .map((n) => n.id),
        );
        focusNotes(true);
      });
    } catch (error) {
      if (live()) fail(error);
    } finally {
      busy = field.disabled = false;
      if (live()) {
        submit.disabled = !choice();
        show();
      }
    }
  };
  return { begin, end, stop, replay, hasKeys: () => !!taps.length, busy: () => busy };
}
