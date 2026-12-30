// Both hosts receive one physical octave from Rust. MIDI 72 is the tonic.
// The input octave offset is applied before the editor's range check.
function octaveStep(key, shift = 0) {
  const map = lastDoc.octave;
  return map.steps[key % 12] + (Math.floor(key / 12) - 6 + shift) * map.rows_per_octave;
}

function octaveHint() {
  const { degrees, steps } = lastDoc.octave;
  const plain =
    degrees > 12 && steps.every((s, k) => Math.abs(stepCents(s) - stepCents(p.tonic) - k * 100) < 0.01);
  if (plain) return uiText('C играет тонику. Сейчас интервалы совпадают с 12 EDO. Попробуйте «Пять нот».');
  if (degrees < 12) return uiText('C играет тонику. Приглушённые клавиши повторяют ноту слева.');
  return uiText('C играет тонику. Нажмите на клавиши, чтобы услышать строй.');
}

function octavePanel(parent, offset) {
  const base = revision;
  const token = 9825;
  let listening = false;
  const stop = () => {
    if (listening) rpc('off', { token }).catch(fail);
    listening = false;
  };
  whenPanelCloses(stop);
  parent.insertAdjacentHTML(
    'afterend',
    uiText`<div id="octavePanel" hidden>
    <div id="octaveKeys" role="toolbar" aria-label="Послушать раскладку"></div>
    <div class="row"><small id="octaveShape"></small><small id="octavePitch"></small></div>
  </div>`,
  );
  const panel = $('#octavePanel');
  const keys = $('#octaveKeys');
  const pitchInfo = $('#octavePitch');
  const names = ['C', 'C♯', 'D', 'D♯', 'E', 'F', 'F♯', 'G', 'G♯', 'A', 'A♯', 'B', 'C'];
  const draw = () => {
    if (panel.hidden || base !== revision) return;
    stop();
    const shift = offset ? Math.trunc(clamp(Number(offset.value) || 0, -4, 4)) : 0;
    const { degrees, steps } = lastDoc.octave;
    const primary = names.slice(0, 12).filter((_, k) => k === 0 || steps[k] !== steps[k - 1]);
    $('#octaveShape').textContent =
      degrees < 12
        ? primary.join('  ')
        : degrees === 12
          ? uiText('Все 12 ступеней')
          : uiEnglish
            ? '12 of ' + degrees + ' steps'
            : '12 из ' + degrees + ' ступеней';
    keys.replaceChildren();
    let whites = 0;
    const buttons = [];
    names.forEach((name, k) => {
      const key = 60 + k,
        step = octaveStep(key, shift),
        black = name.includes('♯');
      const repeat = k && step === octaveStep(key - 1, shift);
      const button = document.createElement('button');
      button.type = 'button';
      button.tabIndex = -1;
      button.dataset.key = key;
      button.textContent = name;
      button.style.gridColumn = 2 * whites + (black ? 0 : 1) + ' / span 2';
      if (!black) whites++;
      button.classList.toggle('sharp', black);
      button.classList.toggle('repeat', !!repeat);
      button.disabled = step < -5 * p.edo || step > 4 * p.edo;
      const label =
        name +
        ' · MIDI ' +
        key +
        ' → ' +
        (button.disabled
          ? uiText('Вне диапазона')
          : spelled(step).name + ' · ' + fmt(toHz(step), 2) + uiText(' Гц'));
      button.title = label + (repeat ? ' · ' + uiText('повтор предыдущей ноты') : '');
      button.setAttribute('aria-label', button.title);
      button.onpointerenter = () => (pitchInfo.textContent = label);
      button.onfocus = () => {
        for (const other of buttons) other.tabIndex = other === button ? 0 : -1;
        pitchInfo.textContent = label;
      };
      button.onclick = () => {
        if (revision !== base) return fail(uiText('Партитура обновлена. Откройте настройки заново'));
        pitchInfo.textContent = label;
        listening = true;
        preview(step, { token, seconds: 0.55 });
      };
      keys.appendChild(button);
      if (!button.disabled) buttons.push(button);
    });
    buttons[0].tabIndex = 0;
    pitchInfo.textContent = buttons[0].title;
    keys.onkeydown = (event) => {
      const k = buttons.indexOf(event.target);
      const target = { Home: 0, End: buttons.length - 1, ArrowLeft: k - 1, ArrowRight: k + 1 }[event.key];
      if (target === undefined) return;
      event.preventDefault();
      buttons[clamp(target, 0, buttons.length - 1)].focus();
    };
  };
  if (offset) offset.oninput = draw;
  return (visible) => {
    if (panel.hidden === !visible) return;
    panel.hidden = !visible;
    if (visible) draw();
    else stop();
  };
}
