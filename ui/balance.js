// Phrase fitting shares the two synchronized players and blind choices with
// the tuning comparison. Each refresh owns exactly one prepared candidate.
function balancePanel() {
  return listeningPanel(undefined, null, true);
}
function balanceControls() {
  const hasSolo = p.tracks.some((t) => t.solo);
  const tracks = p.tracks
    .filter((t) => !t.mute && (t.solo || !hasSolo) && t.notes.length)
    .map((t) => opt(t.id, t.name))
    .join('');
  const cap = Math.floor(Math.min(50, 540 / p.edo) * 10) / 10;
  return uiText`<div class="abSetup">
    <label>Какие голоса менять<select id="abTrack">${opt('', uiText('Все звучащие'))}${tracks}</select></label>
    <label>Опора<select id="abBass">${opt('', uiText('Нижние ноты'))}${tracks}</select></label>
    <label>Фрагмент<select id="abRange"></select></label>
  </div>
  <div id="abBalance" class="row">
    <label title="В наборе отношений используются простые множители не выше выбранного числа">Отношения<select id="abTarget">
    ${[
      [3, uiText('3 · квинты')],
      [5, uiText('5 · терции')],
      [7, uiText('7 · септимы')],
      [11, uiText('11 · ундецима')],
      [13, uiText('13 · весь набор')],
    ]
      .map(([n, title]) => opt(n, title, n === 7))
      .join('')}</select></label>
    <label title="Не более 45% шага этого строя">Предел, ¢<input type="number" id="abNumber" step="0.1" min="0.1" max="${cap}" value="${Math.min(12, cap)}" required></label>
    <label class="spacer">Поправка<input type="range" min="0" max="100" step="1" value="80" id="abStrength"></label>
    <output for="abStrength" class="number" id="abPercent">80%</output>
  </div>`;
}
function phraseRanges(spans, clock) {
  const b = ppq * p.beats_per_bar;
  const from = Math.floor(clamp(estimated(), 0, tickTotal() - 1) / b) * b;
  const ranges = new Map(spans);
  for (const n of [1, 2, 4, 8]) {
    const to = Math.min(tickTotal(), from + n * b);
    const first = 1 + from / b,
      last = to / b;
    ranges.set('bars' + n, [uiText('Т. ') + first + (last !== first ? '–' + last : ''), from, to]);
    if (to === tickTotal()) break;
  }
  const prefer = ['selection', 'bars4', 'bars2', 'bars1', 'loop', 'all'];
  const usable = ([, from, to]) => clock.between(from, to) >= 0.05 && clock.between(from, to) <= 75;
  const first =
    prefer.find((key) => ranges.has(key) && usable(ranges.get(key))) ||
    [...ranges.keys()].find((key) => usable(ranges.get(key)));
  $('#abRange').innerHTML = [...ranges]
    .map(([k, s]) => opt(k, s[0] + ' · ' + fmt(clock.between(s[1], s[2]), 1) + uiText(' с'), k === first))
    .join('');
  return ranges;
}
function phraseOptions() {
  const track = +$('#abTrack').value || null;
  const anchor_track = +$('#abBass').value || null;
  const limit = $('#abNumber');
  if (track && track === anchor_track) throw Error(uiText('Выберите опору на другой дорожке'));
  if (!limit.checkValidity()) throw Error(uiText('Предел от 0,1 до ') + fmt(+limit.max, 1) + uiText(' ¢ для этого строя'));
  return {
    track,
    anchor_track,
    prime: +$('#abTarget').value,
    max_cents: +limit.value,
    strength: +$('#abStrength').value / 100,
  };
}
function phraseReport(stats) {
  const detail = $('#abDetails'),
    note = $('#abNote');
  const top = stats.examples;
  const change = $('#abChange');
  change.textContent = stats.pairs
    ? uiText('Отклонение от отношений · ') +
      fmt(stats.before_rms_cents, 2) +
      ' → ' +
      fmt(stats.after_rms_cents, 2) +
      ' ¢'
    : uiText('В этом фрагменте нет подходящих пар');
  $('#abOpen').disabled = !stats.changed;
  detail.hidden = !stats.changed;
  if (!stats.changed) {
    note.textContent = uiText('Ноты не изменились. Проверьте опору, силу поправки и границы фразы.');
    return;
  }
  note.textContent =
    uiText('Поправка у ') +
    stats.changed +
    uiText(' из ') +
    stats.notes +
    uiText(' нот · до ') +
    fmt(stats.max_cents, 2) +
    uiText(' ¢. Ступени и изгибы сохранятся.');
  const signedCents = (v) => (v > 0 ? '+' : '') + fmt(v, 2);
  detail.innerHTML = uiText`<summary>Расчёт и ноты</summary>
    <p>Среднеквадратичное отклонение от выбранных отношений рассчитано по ${stats.pairs} парам с учётом времени, силы нот и номера гармоник. Опора и ноты, выходящие за фрагмент, остаются на месте.</p>
    <div class="abShiftList">
    <small>Дорожка</small><small>Позиция</small><small>ID ноты</small><small>Шаг</small><small>До, ¢</small><small>После, ¢</small><small>Сдвиг, ¢</small>
    ${top.map((c) => `<span>${esc(p.tracks.find((t) => t.id === c.track).name)}</span><span>${timeAt(c.at)}</span><span>#${c.note}</span><span>${c.step}</span><span>${signedCents(c.before)}</span><span>${signedCents(c.after)}</span><b>${signedCents(c.correction_cents)}</b>`).join('')}</div>
    ${stats.changed > top.length ? uiText('<p>Показаны 12 самых больших поправок.</p>') : ''}`;
}
