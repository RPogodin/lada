// Physical key names describe positions. The Rust map is shared with MCP.
// Keeping this separate from rows means folding the piano roll cannot change
// the notes under the player's fingers.
let keysOpen = false,
  keyMap = null,
  keyboardSerial = 0,
  pointerSerial = 0;
const keyPointers = new Map(),
  keyIndexes = new Map();
const keyCode = (letter) =>
  /^[0-9]$/.test(letter)
    ? 'Digit' + letter
    : { ',': 'Comma', '.': 'Period', '/': 'Slash', ';': 'Semicolon' }[letter] || 'Key' + letter;

function beginKey(code, token, step, velocity, when = performance.now()) {
  if (held.has(code) || step == null) return;
  const attack = takeTick(when);
  held.set(code, {
    token,
    step,
    record: armed && !counting() && when >= takeStarted,
    entry: stepEntry && !playing,
    at: attack,
    recordAt: armed ? recordTime(attack, when) : attack,
    track: trackID,
    time: when,
    velocity,
  });
  preview(step, { token, velocity, seconds: 30 });
  paint();
}

function showBoardNote(step) {
  if (!keysOpen || !keyMap) return;
  $('#keyReadout').textContent =
    step == null
      ? armed
        ? uiText('Пробел · стоп')
        : stepEntry
          ? uiText('⌥D · по шагам')
          : uiText('⌥A · запись　⌥D · шаг')
      : uiText`${signed(step)}　${fmt(toHz(step), 1)} Гц`;
}

function illuminateBoard(heldSteps) {
  if (!keysOpen || !keyMap) return;
  for (const cell of $('#keyBoard').children) {
    const active = heldSteps.has(keyMap.steps[+cell.dataset.slot]);
    if (cell.getAttribute('aria-pressed') !== String(active)) {
      cell.classList.toggle('sounding', active);
      cell.setAttribute('aria-pressed', String(active));
    }
  }
  showBoardNote([...heldSteps].at(-1));
}
function boardLetter(step) {
  if (!keyMap) return null;
  const upper = keyMap.midi_keys && keyMap.steps[20] != null && step >= keyMap.steps[20];
  const i = keyMap.steps.indexOf(step, upper ? 20 : 0);
  return i < 0 ? null : keyMap.rows[Math.floor(i / 10)][i % 10];
}
function drawBoard() {
  liveKeyStamp = '~';
  const m = keyMap;
  const piano = !!m.midi_keys;
  const physical = m.rows.join('');
  keyIndexes.clear();
  [...physical].forEach((letter, i) => keyIndexes.set(keyCode(letter), i));
  $('#keyTitle').textContent = gridName();
  $('#keyLayout').value = m.layout.mode;
  $('#keyBoard').classList.toggle('pianoKeys', piano);
  const axes = $('#keyAxes');
  axes.textContent = m.scale_degrees
    ? uiText('→ 1　↑ 10 по ладу')
    : `→ ${m.x}　↑ ${m.y}${m.interval && !p.temperament ? '　≈ ' + m.interval : ''}`;
  axes.title = m.scale_degrees
    ? uiText('Переходы по ступеням активного лада. Нажмите для настройки')
    : uiText`От Z вправо ${fmt(stepCents(m.origin + m.x) - stepCents(m.origin))} ¢, вверх ${fmt(stepCents(m.origin + m.y) - stepCents(m.origin))} ¢. Нажмите для настройки`;
  if (piano) {
    axes.textContent = 'Z · ' + spelled(m.origin).name + (m.steps[20] == null ? '' : '   Q · ' + spelled(m.steps[20]).name);
    axes.title = uiText('Z и Q играют тонику в соседних октавах. Нажмите, чтобы сменить лад.');
  }
  $('#keyOrigin').textContent = signed(m.origin);
  $('#keyOrigin').title =
    uiText`Z · ${spelled(m.origin).name} · ${fmt(toHz(m.origin), 1)} Гц. Нажмите для сброса регистра`;
  $('#keyBoard').innerHTML = [3, 2, 1, 0]
    .map((row) =>
      [...m.rows[row]]
        .map((letter, column) => {
          const i = 10 * row + column,
            s = m.steps[i];
          const midi = m.midi_keys?.[i];
          if (piano && midi == null) return '';
          const hint =
            s == null
              ? uiText('За пределами клавиатуры')
              : uiText`${letter} · ${spelled(s).name} · шаг ${signed(s)} · ${pitch(s).name} ${signed(pitch(s).cents)} ¢ · ${fmt(toHz(s), 2)} Гц` +
                (piano ? ' · MIDI ' + midi : '');
          const black = row % 2;
          const place = piano
            ? `style="grid-row:${row < 2 ? 2 : 1};grid-column:${column * 2 + 1 - black} / span 2" data-midi="${midi}"`
            : '';
          const cls =
            piano
              ? (black ? 'sharp ' : '') + (midi % 12 === 0 ? 'rootKey' : s === octaveStep(midi - 1) ? 'repeat' : '')
              : s == null ? '' : mod(s - p.tonic, p.edo) === 0 ? 'isTonic' : inScale(s) ? 'inScale' : '';
          return `<button type="button" class="${cls}" ${place} data-slot="${i}" aria-pressed="false" aria-label="${esc(hint)}" title="${esc(hint)}" ${s == null ? 'disabled' : ''}><b>${letter}</b><small>${s == null ? '·' : signed(s)}</small></button>`;
        })
        .join(''),
    )
    .join('');
  illuminateBoard(new Set([...held.values()].map((v) => v.step)));
  paint();
}
async function refreshKeyboard(layout = null) {
  if (!keysOpen) return;
  const seq = ++keyboardSerial,
    edo = p.edo;
  try {
    const map = await rpc('keyboard', { edo, layout });
    if (seq !== keyboardSerial || !keysOpen || p.edo !== edo) return;
    keyMap = map;
    drawBoard();
  } catch (e) {
    if (seq === keyboardSerial && keysOpen) {
      if (!keyMap || keyMap.edo !== p.edo) toggleKeyDock();
      else drawBoard();
      fail(e);
    }
  }
}
function toggleKeyDock() {
  releaseKeys(true);
  keyPointers.clear();
  keysOpen = !keysOpen;
  ++keyboardSerial;
  keyMap = null;
  $('#keyDock').hidden = !keysOpen;
  $('#keyBoard').replaceChildren();
  $('#playKeys').setAttribute('aria-pressed', String(keysOpen));
  on('#playKeys', keysOpen);
  $('#record').title = keysOpen ? uiText('Запись · ⌥A') : uiText('Запись с клавиатуры · A');
  $('#stepEntry').title = keysOpen ? uiText('Пошаговый ввод · ⌥D') : uiText('Пошаговый ввод с клавиатуры · D');
  if (keysOpen) refreshKeyboard();
  roll.focus();
  resizeRoll();
}
function chooseBoardLayout(layout) {
  releaseKeys(true);
  keyPointers.clear();
  roll.focus();
  return refreshKeyboard(layout);
}
function transposeBoard(amount) {
  if (!keyMap) return;
  if (keyMap.midi_keys && Math.abs(amount) === 1) return toast(uiText('Меняйте октаву клавишами [ и ]'));
  let origin = null;
  if (amount) {
    origin = keyMap.origin + amount;
    if (keyMap.scale_degrees && Math.abs(amount) === 1) {
      while (origin >= -5 * p.edo && origin <= 4 * p.edo && !inScale(origin)) origin += amount;
    }
    if (origin < -5 * p.edo || origin > 4 * p.edo) return toast(uiText('Граница диапазона'));
  }
  return chooseBoardLayout({ ...keyMap.layout, origin });
}
function intervalsPanel() {
  if (!keyMap) return;
  const m = keyMap;
  $('#keyLayout').value = m.layout.mode;
  form(
    uiText('Интервалы клавиатуры · ') + gridName(),
    uiText`<p>Задайте расстояния в шагах строя. Один и тот же рисунок пальцев сохранит интервалы при переносе по клавиатуре.</p>
    <div class="fields two">${num('keyX', uiText('Вправо'), m.x || 1, 1, p.edo)}
    ${num('keyY', uiText('Вверх'), Math.min(p.edo, m.y || p.edo), 1, p.edo)}</div>
    ${num('keyZ', uiText('Нижняя левая клавиша Z'), m.origin, -5 * p.edo, 4 * p.edo)}
    <small>Настройка сохранится для строев с ${p.edo} ступенями в этой рабочей папке.</small>`,
    () =>
      chooseBoardLayout({
        mode: 'custom',
        x: +$('#keyX').value,
        y: +$('#keyY').value,
        origin: +$('#keyZ').value,
      }),
  );
}
function keyboardInput(e) {
  const code = e.code;
  if (code === 'Backquote' || code === 'IntlBackslash') {
    e.preventDefault();
    if (!e.repeat && !drag) toggleKeyDock();
    return true;
  }
  if (!keysOpen) return false;
  if (['BracketLeft', 'BracketRight', 'Minus', 'Equal'].includes(code)) {
    e.preventDefault();
    if (!e.repeat) transposeBoard({ BracketLeft: -p.edo, BracketRight: p.edo, Minus: -1, Equal: 1 }[code]);
    return true;
  }
  if (e.altKey) return false;
  if (!keyMap) {
    // A letter received while the layout is loading must not invoke an
    // editor shortcut (e.g. KeyA starts a recording when the dock is closed).
    if (!/^(Key[A-Z]|Digit[0-9]|Comma|Period|Slash|Semicolon)$/.test(code)) return false;
    e.preventDefault();
    return true;
  }
  if (!keyIndexes.has(code)) return false;
  e.preventDefault();
  if (e.repeat || keyMap.edo !== p.edo) return true;
  const i = keyIndexes.get(code);
  beginKey(code, 5000 + i, keyMap.steps[i], e.shiftKey ? 122 : 96, inputTime(e));
  return true;
}
function bindKeyboard() {
  $('#keyLayout').onchange = (e) => {
    if (!keyMap) return;
    const mode = e.target.value;
    if (mode === 'custom') intervalsPanel();
    else chooseBoardLayout({ mode, origin: keyMap.layout.origin });
  };
  $('#keyAxes').onclick = () => (keyMap?.midi_keys ? scalePanel() : intervalsPanel());
  $('#keyOrigin').onclick = () => transposeBoard(0);
  for (const b of $$('#keyShifts [data-steps], #keyShifts [data-octave]')) {
    b.onclick = () => transposeBoard(b.dataset.octave ? +b.dataset.octave * p.edo : +b.dataset.steps);
  }
  const board = $('#keyBoard');
  const cellAt = (e) =>
    document.elementFromPoint(e.clientX, e.clientY)?.closest('#keyBoard button[data-slot]:enabled');
  function touch(e) {
    const pointer = keyPointers.get(e.pointerId),
      cell = cellAt(e);
    if (!pointer || !cell || !keyMap || keyMap.edo !== p.edo) return;
    const slot = +cell.dataset.slot;
    if (slot === pointer.slot) return;
    release(pointer.code, true, inputTime(e));
    pointer.slot = slot;
    const velocity = e.shiftKey
      ? 122
      : e.pointerType === 'pen'
        ? Math.max(28, Math.round(127 * e.pressure))
        : 96;
    beginKey(pointer.code, pointer.token, keyMap.steps[slot], velocity, inputTime(e));
  }
  board.onpointerdown = (e) => {
    if (e.button !== 0 || !cellAt(e)) return;
    e.preventDefault();
    roll.focus();
    board.setPointerCapture(e.pointerId);
    keyPointers.set(e.pointerId, { code: 'pad-' + e.pointerId, token: 5500 + (pointerSerial++ % 1024) });
    touch(e);
  };
  board.onpointermove = (e) => {
    if (keyPointers.has(e.pointerId)) touch(e);
  };
  board.onpointerup =
    board.onpointercancel =
    board.onlostpointercapture =
      (e) => {
        const pointer = keyPointers.get(e.pointerId);
        if (!pointer) return;
        keyPointers.delete(e.pointerId);
        release(pointer.code, true, inputTime(e));
      };
  board.onclick = (e) => {
    if (e.detail !== 0 || !keyMap) return;
    const b = e.target.closest('button[data-slot]');
    if (!b || b.disabled) return;
    beginKey('assist', 6800, keyMap.steps[+b.dataset.slot], 96);
    setTimeout(() => release('assist'), 270);
  };
}
