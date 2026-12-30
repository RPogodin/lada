// The root and degrees belong to the score. The drawing aid is temporary:
// turning it off restores the musician's normal per-grid layout.
let fiveGuide = null;
const fiveLabels = {
  minor: uiText('Основа'),
  lift: uiEnglish ? 'Higher' : 'Выше',
  low: uiEnglish ? 'Lower' : 'Ниже',
};
const fiveRootStep = (s) => (s > p.edo / 2 ? s - p.edo : s);

function fiveRoots(root) {
  return Array.from({ length: p.edo }, (_, s) => {
    const step = fiveRootStep(s);
    return opt(s, spelled(step).name + ' · ' + fmt(toHz(step), 1) + uiText(' Гц'), root === s);
  }).join('');
}

function showScaleName() {
  const scale = tune.scales.find((s) => s.steps.join() === p.scale.join());
  const name = fiveGuide ? uiText('Пять нот') : scale?.name || uiText('Свой лад');
  const root = tune.preset
    ? pitch(p.tonic).name
    : lastDoc.piano?.spelling?.names[p.tonic] || pitch(p.tonic).name;
  $('#scale span').textContent = p.scale.length
    ? root.replace(/-?\d+/, '') + ' · ' + name
    : uiText('Все ступени');
  $('#scale').title = fiveGuide
    ? uiText('Пять нот') + ' · ' + fiveLabels[fiveGuide] + ' · ' + uiText('Вернуть сетку · F')
    : uiText('Лад и тоника · ') + $('#scale span').textContent;
  on('#scale', !!fiveGuide);
}

function showFiveButton() {
  const show = !selected.size && p.edo >= 5 && (fiveGuide || !current().notes.length);
  $('#noteInfo').hidden = !!show;
  $('#fiveNotes').hidden = !show;
  on('#fiveNotes', !!fiveGuide);
  $('#fiveNotes span').textContent = fiveGuide
    ? uiText('Пять нот') + ' · ' + fiveLabels[fiveGuide]
    : uiText('Пять нот');
}

function leaveFive() {
  fiveGuide = null;
  rebuild();
}

// Quantize only a new pencil stroke. Existing off-scale notes keep their
// own row and remain available for selection, resizing and manual moves.
function pencilStep(step) {
  if (!fiveGuide || inScale(step)) return step;
  const cents = stepCents(step);
  let nearest = step;
  let best = Infinity;
  for (const target of inputRows) {
    const distance = Math.abs(stepCents(target) - cents);
    if (distance < best) {
      nearest = target;
      best = distance;
    }
  }
  return nearest;
}

// These six positions stay in the same order as the first laptop octave.
// Route them as previews. No record or step-entry gesture should escape this panel.
function tryFiveKeys(track, base, field, choice, switchTo) {
  const keys = $('#fiveKeys');
  const letters = [...'ZXCVBN'];
  const token = (slot) => 9830 + slot;
  const held = new Map();
  const voices = new Map();
  const take = fiveTake(track, base, field, choice, stop);
  let running = false;
  const active = () => keys.isConnected && dialog.open;
  function stopScale() {
    take.stop();
    if (running) rpc('off', { token: 9802 }).catch(fail);
    running = false;
  }
  function off(slot) {
    const voice = voices.get(slot);
    if (!voice) return;
    clearTimeout(voice.timer);
    voices.delete(slot);
    take.end(voice.tap);
    voice.button.classList.remove('sounding');
    rpc('off', { token: token(slot) }).catch(fail);
  }
  function stop() {
    stopScale();
    held.clear();
    for (const slot of voices.keys()) off(slot);
  }
  function release(source) {
    const slot = held.get(source);
    if (!held.delete(source) || [...held.values()].includes(slot)) return;
    const voice = voices.get(slot);
    take.end(voice.tap);
    // Give even a quick mouse click time to sound in a running audio stream.
    const left = 120 - (performance.now() - voice.start);
    if (left > 0) voice.timer = setTimeout(() => off(slot), left);
    else off(slot);
  }
  function press(slot, source) {
    const button = keys.children[slot];
    if (!active() || !button || held.has(source) || take.busy()) return;
    stopScale();
    const shared = [...held.values()].includes(slot);
    held.set(source, slot);
    if (shared) return;
    off(slot);
    button.classList.add('sounding');
    voices.set(slot, { button, start: performance.now(), tap: take.begin(slot) });
    preview(+button.dataset.step, { track, token: token(slot), seconds: 30 });
  }
  function down(e) {
    if (!active() || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || e.target === field) return;
    const slot = letters.findIndex((letter) => keyCode(letter) === e.code);
    const digit = /^(?:Digit|Numpad)([1-3])$/.exec(e.code);
    if (slot < 0 && !digit) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat || take.busy()) return;
    if (digit) switchTo(+digit[1] - 1);
    else press(slot, e.code);
  }
  const up = (e) => release(e.code);
  dialog.addEventListener('keydown', down);
  dialog.addEventListener('keyup', up);
  window.addEventListener('blur', stop);
  function dispose() {
    stop();
    dialog.removeEventListener('keydown', down);
    dialog.removeEventListener('keyup', up);
    window.removeEventListener('blur', stop);
  }
  whenPanelCloses(dispose);
  function draw(steps) {
    stop();
    const root = fiveRootStep(+field.value);
    keys.replaceChildren();
    if (!steps) return;
    for (const [slot, relative] of [...steps, p.edo].entries()) {
      const step = root + relative;
      const letter = letters[slot];
      const key = document.createElement('button');
      key.type = 'button';
      key.dataset.step = step;
      key.title = spelled(step).name + ' · ' + fmt(toHz(step), 2) + uiText(' Гц');
      key.setAttribute('aria-keyshortcuts', letter);
      key.innerHTML = `<kbd>${letter}</kbd><span>${esc(spelled(step).name)}</span>`;
      key.onpointerdown = (e) => {
        if (e.button !== 0) return;
        key.setPointerCapture(e.pointerId);
        press(slot, e.pointerId);
      };
      key.onpointerup = key.onlostpointercapture = key.onpointercancel = (e) => release(e.pointerId);
      key.onclick = (e) => {
        if (e.detail !== 0) return;
        press(slot, 'click');
        release('click');
      };
      keys.append(key);
    }
  }
  return {
    draw,
    stop,
    dispose,
    busy: take.busy,
    scale(steps) {
      if (take.hasKeys()) return take.replay();
      running = true;
      rpc('scalePreview', { revision: base, track, tonic: +field.value, scale: steps }).catch(fail);
    },
  };
}

function fivePanel(root = p.tonic) {
  if (p.edo < 5) return scalePanel();
  const base = revision;
  const track = trackID;
  let choice, choices;
  let request = 0;
  form(
    uiText('Пять нот') + ' · ' + gridName(),
    uiText`<div class="row fiveHead">
      <label for="fiveRoot">Тоника</label>
      <select id="fiveRoot">${fiveRoots(root)}</select>
      <span class="spacer"></span><button type="button" class="action" id="fiveAll">Все лады</button>
    </div>
    <div class="stack tight">
      <small id="fiveHint">Нажмите на строку, чтобы послушать. Цифры переключают лад.</small>
      <div id="fiveChoices" role="group" aria-label="Сравнить на слух"></div>
      <div id="fiveKeys" role="group" aria-label="Сыграть мотив"></div>
    </div>
    <div id="fiveMemory">
      <p id="fiveTip">Карандаш пишет в ладу. Готовые ноты сохранятся. F — вернуть сетку.</p>
      <div id="fiveTake" class="row" hidden>
        <button type="button" class="action" id="fiveReplay"></button>
        <div id="fiveContour" aria-hidden="true"></div>
        <button type="button" id="fiveClear" title="Забыть мотив и снова слушать гаммы">Очистить</button>
        <button type="button" class="action" id="fiveInsert" title="Добавить ноты к курсору. Лад проекта сохранится."></button>
      </div>
    </div>`,
    async () => {
      if (!choice || keys.busy()) return false;
      const tonic = +field.value,
        scale = choice.steps;
      const id = choice.id;
      keys.stop();
      if (p.tonic !== tonic || p.scale.join() !== scale.join()) {
        await settings({ tonic, scale }, uiText('Пять нот'));
      }
      if (!field.isConnected || p.tonic !== tonic || p.scale.join() !== scale.join()) return false;
      fiveGuide = id;
      localStep = null;
      baseOctave = 0;
      if (keysOpen) toggleKeyDock();
      setTool('draw');
      rebuild();
      if (!current().notes.length) {
        centerStep = fiveRootStep(tonic);
        geometry();
        paint();
      }
    },
    600,
    uiText('Рисовать'),
  );
  const field = $('#fiveRoot');
  const list = $('#fiveChoices');
  const submit = $('#form [type=submit]');
  function selectRow(i, play = false) {
    if (!choices?.[i] || keys.busy()) return;
    choice = choices[i];
    for (const row of list.children) row.setAttribute('aria-pressed', row.dataset.five === choice.id);
    keys.draw(choice.steps);
    if (play) keys.scale(choice.steps);
  }
  const keys = tryFiveKeys(track, base, field, () => choice, selectRow);
  if (canVary()) {
    $('#fiveAll').insertAdjacentHTML(
      'beforebegin',
      uiText`<button id="fivePhrase" type="button" class="action">На выделении</button>`,
    );
    $('#fivePhrase').onclick = () => {
      keys.dispose();
      variationPanel(+field.value);
    };
  }
  $('#fiveAll').onclick = () => {
    keys.dispose();
    scalePanel({ tonic: +field.value, scale: choice?.steps || p.scale });
  };
  if (fiveGuide) {
    $('#form .actions').insertAdjacentHTML(
      'afterbegin',
      uiText`<button id="fiveOff" type="button" class="action">Вернуть сетку · F</button>`,
    );
    $('#fiveOff').onclick = () => {
      leaveFive();
      close();
    };
  }
  async function populate() {
    const stamp = ++request;
    const tonic = +field.value;
    const keep = choice?.id || fiveGuide;
    choice = null;
    choices = null;
    keys.draw();
    submit.disabled = true;
    list.replaceChildren();
    try {
      const reply = await rpc('fiveNotes', { revision: base, tonic });
      if (stamp !== request || !list.isConnected || !dialog.open) return;
      choices = reply.choices;
      choice =
        choices.find((c) => c.id === keep) ||
        choices.find((c) => c.steps.join() === p.scale.join()) ||
        choices[0];
      const reference = choices[0].steps;
      list.innerHTML = choices
        .map((c, i) => {
          const name = fiveLabels[c.id];
          const positions = c.cents.map((cents, i) => {
            const moved = c.steps[i] !== reference[i];
            return `<span class="${moved ? 'different' : ''}" style="left:${cents / 12}%">${Math.round(cents)}</span>`;
          });
          return `<button type="button" aria-pressed="${c === choice}" data-five="${c.id}"
          aria-label="${uiText('Слушать')} · ${name} · ${c.cents.map((v) => fmt(v, 1)).join(' / ')} ¢">
          <kbd aria-hidden="true">${i + 1}</kbd>${icon('play', 14)}<b>${name}</b>
          <span class="fiveLine" aria-hidden="true">${positions.join('')}<span style="left:100%">1200</span></span>
          <span aria-hidden="true">¢</span>
        </button>`;
        })
        .join('');
      for (const [i, button] of [...list.children].entries()) {
        button.setAttribute('aria-keyshortcuts', String(i + 1));
        button.onclick = () => selectRow(i, true);
      }
      keys.draw(choice.steps);
      if (document.activeElement === field) list.querySelector('[aria-pressed=true]').focus();
      submit.disabled = false;
    } catch (error) {
      if (stamp === request && list.isConnected && dialog.open) fail(error);
    }
  }
  field.onchange = populate;
  populate();
}
