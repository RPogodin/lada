// Compare a fixed oscillator interval with the project's nearest interval.
function waveIntervalName(ratio) {
  return {
    '1:2': lab('Octave ↓', 'Октава ↓'),
    '2:3': lab('Fifth ↓', 'Квинта ↓'),
    '3:4': lab('Fourth ↓', 'Кварта ↓'),
    '1:1': lab('Unison', 'Унисон'),
    '9:8': lab('Tone', 'Тон'),
    '7:6': lab('7-limit 3rd', 'Узкая терция'),
    '6:5': lab('Minor 3rd', 'Мал. терция'),
    '5:4': lab('Major 3rd', 'Бол. терция'),
    '4:3': lab('Fourth', 'Кварта'),
    '11:8': lab('Harmonic 11', 'Гармоника 11'),
    '3:2': lab('Fifth', 'Квинта'),
    '8:5': lab('Minor 6th', 'Мал. секста'),
    '5:3': lab('Major 6th', 'Бол. секста'),
    '7:4': lab('Harmonic 7', 'Гармоника 7'),
    '2:1': lab('Octave', 'Октава'),
    '3:1': lab('Twelfth', 'Дуодецима'),
  }[ratio];
}

// The score stores cents. Recover a readable small fraction after Undo,
// after changing presets or when reopening the editor.
function waveFraction(cents) {
  const ratio = 2 ** (cents / 1200);
  for (let d = 1; d <= 128; d++) {
    const n = Math.round(d * ratio);
    if (n > 0 && Math.abs(1200 * Math.log2(n / d) - cents) < 0.0003) return n + ':' + d;
  }
  return '';
}

// Match Patch::interval_cents, including negative half-step ties in EDO.
// Only the interval follows the grid. A bend or wheel acts on both voices.
function wavePairPitch(step, target) {
  const root = tune?.preset ? mod(step, p.edo) : 0;
  const start = stepCents(root);
  const cents = Math.fround(target);
  const row = !tune?.preset && cents < 0 ? -nearestRow(-cents) : nearestRow(start + cents);
  return { steps: row - root, cents: stepCents(row) - start };
}

function waveInterval(patch, { init, intervals }, change) {
  const hint = lab('Enter a ratio from 1:4 to 4:1', 'Введите отношение от 1:4 до 4:1');
  const fixed = lab('Fixed', 'Точно');
  const snap = lab('Nearest project interval for each key', 'Ближайший интервал строя для каждой клавиши');
  const step = lab('Steps', 'Шаги');
  const rowButton = (id, glyph, label) =>
    `<button type="button" class="icon" id="${id}" aria-label="${label}" title="${label}">${icon(glyph, 16)}</button>`;
  $('#wavePage').innerHTML = `<div class="waveInterval">
    <div class="waveTuning">
      <div class="waveModes" role="group" aria-label="${lab('B tuning', 'Строй B')}">
        <button id="waveExact" title="${lab('Keep the same interval on every key', 'Одинаковый интервал для всех клавиш')}"><span>${fixed}</span><b></b></button>
        <button id="waveSnap" title="${snap}"><span>${esc(gridName())}</span><b></b></button>
      </div>
      <div class="waveListen">
      <output id="wavePairPitch" aria-live="polite">
        <span>A <b id="waveHzA"></b></span>${icon('right', 14)}<span>B <b id="waveHzB"></b></span><span id="waveDifference"></span>
      </output>
      <button id="waveEnableB" type="button" class="action" hidden>${lab('Hear both · B blend 35%', 'Оба тона · Доля B 35%')}</button>
      </div>
      <div id="wavePairFaders"></div>
    </div>
    <div class="waveHarmonics">
      <div class="waveStepBar">
        <label for="waveRatio">B / A</label>
        <input id="waveRatio" aria-label="${hint}" placeholder="3:2" title="${hint}" autocomplete="off" spellcheck="false" maxlength="17">
        ${rowButton('wavePin', 'pin', lab('Keep the B interval when browsing factory sounds', 'Закрепить интервал B при смене заводских пресетов'))}
        <div class="waveSteps">
          ${rowButton('waveStepDown', 'minus', lab('One grid step down', 'На шаг ниже'))}
          <output id="waveStep"></output>
          ${rowButton('waveStepUp', 'plus', lab('One grid step up', 'На шаг выше'))}
        </div>
      </div>
      <div class="waveRatios">${intervals.map(([ratio, cents]) => `<button type="button" data-ratio="${ratio}" title="${waveIntervalName(ratio)} · ${fmt(cents, 2)} ¢"><b>${ratio}</b><span>${waveIntervalName(ratio)}</span></button>`).join('')}</div>
    </div>
    </div>`;
  const input = $('#waveRatio'),
    exact = $('#waveExact'),
    grid = $('#waveSnap');
  const previous = $('#waveStepDown'),
    next = $('#waveStepUp');
  const buttons = $$('.waveRatios button');
  const centsText = (c) => signed(fmt(Math.abs(c) < 0.005 ? 0 : c, 2)) + ' ¢';
  const hz = (f) => fmt(f, f < 1000 ? 2 : 1) + lab(' Hz', ' Гц');
  let root = 0,
    fine = 0,
    choice;
  const offset = (delta) => stepCents(root + choice.steps + delta) - stepCents(root);
  function paint(note = root, amount = fine) {
    root = note;
    fine = amount;
    choice = wavePairPitch(root, patch.tune);
    const snapped = !!patch.snap_b;
    $('#waveEnableB').hidden = patch.mix > 0 && patch.mix < 100;
    exact.setAttribute('aria-pressed', String(!snapped));
    grid.setAttribute('aria-pressed', String(snapped));
    exact.lastElementChild.textContent = centsText(patch.tune);
    grid.lastElementChild.textContent = centsText(choice.cents);
    const cents = snapped ? choice.cents : patch.tune;
    $('#waveHzA').textContent = hz(toHz(root, fine));
    $('#waveHzB').textContent = hz(toHz(root, fine + cents));
    $('#waveDifference').textContent = 'Δ ' + centsText(choice.cents - patch.tune);
    $('#waveDifference').title = lab('Grid minus fixed target', 'Строй минус точный интервал');
    $('#waveStep').textContent = step + ' ' + signed(choice.steps);
    previous.disabled = offset(-1) < -2400.00001;
    next.disabled = offset(1) > 2400.00001;
    if (document.activeElement !== input) {
      input.value =
        waveFraction(patch.tune) || intervals.find(([, v]) => Math.abs(v - patch.tune) < 0.005)?.[0] || '';
      input.placeholder = '—';
    }
    for (const [i, button] of buttons.entries()) {
      button.setAttribute('aria-pressed', String(Math.abs(intervals[i][1] - patch.tune) < 0.005));
    }
  }
  const refresh = studioSliders(
    '#wavePairFaders',
    [
      ['tune', lab('B target', 'Цель B'), -2400, 2400, 0.01, '¢'],
      ['mix', lab('B blend', 'Доля B')],
    ],
    patch,
    init,
    (key, done) => {
      paint();
      change(key, done);
    },
  );
  function set(cents, snapB = patch.snap_b) {
    patch.tune = clamp(cents, -2400, 2400);
    if (snapB) patch.snap_b = true;
    else delete patch.snap_b;
    refresh();
    paint();
    change('tune');
  }
  $('#waveEnableB').onclick = () => {
    patch.mix = 35;
    refresh('mix');
    paint();
    change('mix');
    $('#lab_mix').focus({ preventScroll: true });
  };
  exact.onclick = () => set(patch.tune, false);
  grid.onclick = () => set(patch.tune, true);
  buttons.forEach((b, i) => (b.onclick = () => set(intervals[i][1])));
  previous.onclick = () => set(offset(-1), true);
  next.onclick = () => set(offset(1), true);
  let entered = false;
  input.onfocus = () => {
    entered = false;
    input.select();
  };
  input.oninput = () => {
    entered = true;
    input.setCustomValidity('');
    input.removeAttribute('aria-invalid');
  };
  input.onkeydown = (e) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      entered = false;
      input.blur();
    }
    if (e.key !== 'Enter') return;
    e.preventDefault();
    if (readRatio() === null) {
      input.setCustomValidity(hint);
      input.setAttribute('aria-invalid', 'true');
      input.reportValidity();
      return;
    }
    input.blur();
  };
  function readRatio() {
    const m = input.value.trim().match(/^(\d{1,7})\s*[:/]\s*(\d{1,7})$/);
    if (!m) return null;
    const cents = 1200 * Math.log2(+m[1] / +m[2]);
    return Math.abs(cents) <= 2400 ? cents : null;
  }
  input.onblur = () => {
    input.setCustomValidity('');
    input.removeAttribute('aria-invalid');
    const cents = entered ? readRatio() : null;
    if (cents !== null && Math.fround(cents) !== Math.fround(patch.tune)) set(cents);
    else paint();
  };
  return paint;
}
