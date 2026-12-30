// An audition runs on the real transport. Its interval and highlights are
// independent of both the saved loop and changes to the current selection.
let pickPlayback = null;

function showPick(state) {
  const same = (pickPlayback?.key ?? null) === (state?.key ?? null);
  if (same && pickPlayback?.variant === state?.variant) return;
  const stop = $('#varStop');
  const next = $('#nextStop');
  if (next) next.disabled = !state || state.key !== next.dataset.key;
  if (stop) {
    stop.disabled = !state || state.key !== stop.dataset.key;
    const ab = !stop.disabled && typeof state.variant === 'boolean';
    $('#varSide').textContent = ab ? state.variant ? 'B · ' + uiText('Вариант') : 'A · ' + uiText('Оригинал') : '';
  }
  if (same) {
    pickPlayback.variant = state.variant;
    return;
  }
  pickPlayback = state ? { ...state, ids: new Set(state.ids) } : null;
  const button = $('#playPick');
  const label = state ? (state.repeat ? uiText('Повтор') : uiText('Проба')) + (state.mix ? uiText(' в миксе') : uiText(' соло')) : uiText('Слушать');
  button.innerHTML = icon(state ? 'stop' : 'play', 14) + esc(label);
  button.title = state
    ? label + '　· ' + timeAt(state.from) + ' – ' + timeAt(state.to) + uiText('\nЗакончить и вернуть курсор · Esc')
    : uiText('Выбранные ноты · ⇧Пробел\nВ миксе · ⌥⇧Пробел\nПовтор соло · ⌥L');
  button.setAttribute('aria-label', state ? uiText('Остановить пробу и вернуть курсор') : uiText('Слушать выбранные ноты'));
  button.hidden = !state && !selected.size;
  on('#playPick', !!state);
  $('#play').classList.toggle('audition', !!state);
  paint();
}

async function hearPicked(mix = false, repeat = false) {
  if (armed) return toast(uiText('Сначала завершите запись'));
  if (pending) await queue;
  if (armed || !current()?.notes.length) return toast(uiText('Выберите дорожку с нотами'));
  if (repeat && pickPlayback?.repeat && mix === pickPlayback.mix) return transport('pause');
  await transport('audition', undefined, {
    track: trackID,
    ids: selected.size ? [...selected] : undefined,
    mix,
    repeat,
  });
}
function hearSolo() {
  return hearPicked();
}
function hearMix() {
  return hearPicked(true);
}
function hearRepeat() {
  return hearPicked(false, true);
}
function togglePicked() {
  return pickPlayback ? transport('pause') : hearSolo();
}
function playChoices() {
  const phrase = selected.size ? uiText('выделение') : uiText('партию');
  const empty = !current().notes.length;
  menu(
    uiText('Слушать фразу'),
    [
      ...(pickPlayback ? [['stop', uiText('Завершить пробу'), 'Esc', togglePicked], null] : []),
      ['play', uiText('Слушать ') + phrase + uiText(' соло'), uiText('⇧Пробел'), hearSolo, empty],
      ['wave', uiText('Слушать в миксе'), uiText('⌥⇧Пробел'), hearMix, empty],
      ...(selected.size ? [['plus', uiText('Следующая нота'), '⌥N', nextNotePanel]] : []),
      ...(canVary()
        ? [['variations', uiText('Варианты фразы'), '', () => variationPanel()]]
        : []),
      ['loop', uiText('Повторять соло'), '⌥L', hearRepeat, empty],
      ['loop', uiText('Повторять в миксе'), '', () => hearPicked(true, true), empty],
      null,
      ['loop', uiText('Задать петлю по выделению'), '⇧L', loopSelection, !selected.size],
      ['settings', uiText('Границы петли'), '', loopPanel],
    ],
    430,
  );
}

function pickBounds(snapped) {
  const notes = selNotes();
  if (!notes.length) return null;
  let from = notes[0].start,
    to = from;
  for (const n of notes) {
    from = Math.min(from, n.start);
    to = Math.max(to, n.start + n.duration);
  }
  if (snapped) {
    from = snap(from, 'floor');
    to = Math.min(tickTotal(), snap(to, 'ceil'));
  }
  to = Math.min(tickTotal(), Math.max(to, from + 60));
  return [Math.min(from, to - 60), to];
}
async function loopSelection() {
  if (armed) return toast(uiText('Сначала завершите запись'));
  if (pending) await queue;
  const range = pickBounds(true);
  if (!range) return toast(uiText('Выделите фразу, чтобы задать петлю'));
  const [loop_start, loop_end] = range;
  const startRevision = revision;
  if (pickPlayback) await transport('pause');
  if (revision !== startRevision) return;
  const s = await settings({ loop_on: true, loop_start, loop_end }, uiText('Петля по выделению'));
  if (s && s.revision === revision) await transport('seek', loop_start);
}
