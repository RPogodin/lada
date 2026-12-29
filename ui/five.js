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

function fivePanel(root = p.tonic) {
  if (p.edo < 5) return scalePanel();
  const base = revision;
  const track = trackID;
  let choice;
  let request = 0;
  form(
    uiText('Пять нот') + ' · ' + gridName(),
    uiText`<div class="row fiveHead">
      <label for="fiveRoot">Тоника</label>
      <select id="fiveRoot">${fiveRoots(root)}</select>
      <span class="spacer"></span><button type="button" class="action" id="fiveAll">Все лады</button>
    </div>
    <div class="stack tight">
      <small>Нажмите на вариант, чтобы послушать</small>
      <div id="fiveChoices" role="group" aria-label="Сравнить на слух"></div>
    </div>
    <p>Карандаш и клавиши Z–M будут играть по пяти нотам. Написанные ноты останутся на месте. Вернуть сетку можно клавишей F.</p>`,
    async () => {
      if (!choice) return false;
      const tonic = +field.value,
        scale = choice.steps;
      const id = choice.id;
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
  const stop = () => rpc('off', { token: 9802 }).catch(fail);
  whenPanelCloses(stop);
  if (selected.size && lastDoc.supports_variations) {
    $('#fiveAll').insertAdjacentHTML(
      'beforebegin',
      uiText`<button id="fivePhrase" type="button" class="action">На выделении</button>`,
    );
    $('#fivePhrase').onclick = () => {
      stop();
      variationPanel(+field.value);
    };
  }
  $('#fiveAll').onclick = () => {
    stop();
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
    submit.disabled = true;
    list.replaceChildren();
    try {
      const { choices } = await rpc('fiveNotes', { revision: base, tonic });
      if (stamp !== request || !list.isConnected || !dialog.open) return;
      choice =
        choices.find((c) => c.id === keep) ||
        choices.find((c) => c.steps.join() === p.scale.join()) ||
        choices[0];
      const reference = choices[0].steps;
      list.innerHTML = choices
        .map((c) => {
          const name = fiveLabels[c.id];
          const positions = c.cents.map((cents, i) => {
            const moved = c.steps[i] !== reference[i];
            return `<span class="${moved ? 'different' : ''}" style="left:${cents / 12}%">${Math.round(cents)}</span>`;
          });
          return `<button type="button" aria-pressed="${c === choice}" data-five="${c.id}"
          aria-label="${uiText('Слушать')} · ${name} · ${c.cents.map((v) => fmt(v, 1)).join(' / ')} ¢">
          ${icon('play', 14)}<b>${name}</b>
          <span class="fiveLine" aria-hidden="true">${positions.join('')}<span style="left:100%">1200</span></span>
          <span aria-hidden="true">¢</span>
        </button>`;
        })
        .join('');
      for (const button of list.children) {
        button.onclick = () => {
          choice = choices.find((c) => c.id === button.dataset.five);
          for (const row of list.children) row.setAttribute('aria-pressed', row === button);
          rpc('scalePreview', { revision: base, track, tonic, scale: choice.steps }).catch(fail);
        };
      }
      submit.disabled = false;
    } catch (error) {
      if (stamp === request && list.isConnected && dialog.open) fail(error);
    }
  }
  field.onchange = () => {
    stop();
    populate();
  };
  populate();
}
