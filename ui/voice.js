// Track-local synthesis controls. The renderer returns the actual coefficients
// shown here, including any attack or release limits applied to the patch.
const neutralTone = {
  brightness: 0,
  attack: 100,
  release: 100,
  vibrato: 100,
  width: 100,
  partial_tuning: 0,
  pure: false,
};
const customTone = (tone) =>
  Object.keys(neutralTone).some((k) => (tone[k] ?? neutralTone[k]) !== neutralTone[k]);
function plotPartials(canvas, info, accent, focus = -1) {
  const w = canvas.clientWidth,
    h = canvas.clientHeight,
    scale = window.devicePixelRatio || 1;
  canvas.width = Math.round(w * scale);
  canvas.height = Math.round(h * scale);
  const c = canvas.getContext('2d');
  c.scale(scale, scale);
  c.fillStyle = '#181a1f';
  c.fillRect(0, 0, w, h);
  if (info.registers) {
    const zones = info.registers,
      stride = (w - 16) / zones.length;
    c.font = '11px "SF Mono",Menlo,monospace';
    c.textAlign = 'center';
    const top = Math.max(...zones.map((z) => z.duration_ms));
    for (const [i, z] of zones.entries()) {
      const mid = Math.round(8 + (i + 0.5) * stride);
      const height = Math.round(((h - 55) * z.duration_ms) / top);
      c.fillStyle = '#ffffff10';
      c.fillRect(Math.round(mid - stride * 0.38), 22, Math.floor(stride * 0.76), h - 47);
      c.fillStyle = accent;
      c.fillRect(mid - 4, h - 25 - height, 8, height);
      c.fillStyle = '#bdc5cc';
      c.fillText(fmt(z.duration_ms / 1000, 1), mid, 15);
      c.fillText(Math.round(z.root_hz), mid, h - 7);
    }
    return;
  }
  const fields = [info.onset_partials, info.held_partials];
  const peak = Math.max(0.001, ...fields.flat());
  c.font = '11px "SF Mono",Menlo,monospace';
  c.textAlign = 'center';
  for (let i = 0; i < 4; i++) {
    c.fillStyle = '#ffffff10';
    c.fillRect(8, Math.round(h - 23 - ((h - 33) * i) / 3), w - 16, 1);
  }
  const stride = (w - 20) / 16,
    bar = Math.min(11, Math.floor(stride / 3));
  for (let i = 0; i < 16; i++) {
    const x = Math.floor(10 + stride * (i + 0.5));
    const tuning = info.partial_tuning,
      shift = tuning?.partials[i][1] || 0;
    if (i === focus) {
      c.fillStyle = '#ffcb8414';
      c.fillRect(Math.floor(x - stride * 0.46), 3, Math.floor(stride * 0.92), h - 6);
    }
    c.fillStyle = i === focus ? '#ffcb84' : '#a1a8b4';
    c.fillText(i + 1, x, h - 7);
    for (const j of [0, 1]) {
      const extent = Math.round((h - 33) * Math.sqrt(fields[j][i] / peak));
      c.fillStyle = j ? accent : '#8b94ac';
      c.fillRect(j ? x + 1 : x - bar - 1, h - 23 - extent, bar, extent);
    }
    if (tuning?.percent) {
      const offset = ((shift * tuning.edo) / 600) * stride * 0.4;
      c.fillStyle = '#ffd197';
      c.fillRect(x, h - 22, offset, 1);
      c.beginPath();
      c.arc(x + offset, h - 22, 1.9, 0, Math.PI * 2);
      c.fill();
    }
  }
}

async function timbrePanel() {
  if (current().rift) return riftPanel();
  if (current().wave) return wavePanel();
  if (current().external) return rackPanel();
  if (window.LADA_VST) return vstPanel();
  if (armed) finishRecord();
  await queue;
  if (current().sample) return toast(uiText('Настройка импортированных записей доступна в Sound'));
  if (playing) await transport('pause');
  const source = current(),
    base = revision,
    choice = bank[source.instrument - 1],
    selection = selNotes();
  const loop =
    p.loop_on && source.notes.some((n) => n.start < p.loop_end && n.start + n.duration > p.loop_start);
  const start = selection.length ? selection[0].start : loop ? p.loop_start : (source.notes[0]?.start ?? 0);
  const last = selection.length
    ? Math.max(...selection.map((n) => n.start + n.duration))
    : loop
      ? p.loop_end
      : tickTotal();
  const end = Math.min(last, Math.floor(tempoClock().after(start, 12) + 1e-7));
  const setup = [
    ['brightness', uiText('Яркость'), -100, 100],
    ['attack', uiText('Атака'), 10, 400],
    ['release', uiText('Затухание'), 10, 400],
    ['vibrato', uiText('Вибрато'), 0, 200],
    ['width', uiText('Расстройка'), 0, 200],
    ['partial_tuning', uiText`К сетке ${p.edo} EDO`, 0, 100],
  ];
  if (choice.registers) setup.splice(3);
  let timer,
    hideTimer,
    audition = 0,
    modeId = 0;
  form(
    uiText('Звучание · ') + choice.name,
    uiText`
    <div class="stack tight">
      <div class="row"><small id="toneEngine"></small><small id="toneLegend"></small></div>
      <canvas id="toneGraph" aria-label="Относительные уровни гармоник генератора при атаке и удержании"></canvas>
      <small id="toneInfo"></small>
      ${choice.registers ? '' : '<small id="tonePartialInfo"></small>'}
    </div>
    <div class="stack tight">${setup.map(([id, text, min, max]) => `<div class="ctl toneCtl"><label for="tone_${id}">${text}</label><input id="tone_${id}" type="range" min="${min}" max="${max}" step="1"><output></output></div>`).join('')}</div>
    <div class="row toneFlex">
      ${check('tonePure', uiText('Чистый синус'), source.tone.pure)}
      <span class="spacer"></span>
      <button id="toneStable" type="button" class="action">Без колебаний</button>
      <button id="toneReset" type="button" class="action">Заводской звук</button>
    </div>
    <div class="row toneFlex">
       <select id="toneMode" aria-label="Прослушиваемый фрагмент">
         <option value="note">Одна нота</option>
         <option value="track" ${source.notes.length ? '' : 'disabled'}>Партия соло</option>
         <option value="mix" ${source.notes.length ? '' : 'disabled'}>В миксе</option>
       </select>
       <span class="spacer"></span>
       <button id="toneBefore" type="button" class="action">${icon('play', 14)}До</button>
       <button id="toneAfter" type="button" class="action">${icon('play', 14)}После</button>
       <button id="toneStop" type="button" class="action" aria-label="Остановить">${icon('stop', 14)}</button>
    </div>`,
    async () => {
      // Do not request coefficients for the old revision while the editor
      // is committing the new one. The dialog closes after the commit.
      ++modeId;
      clearTimeout(timer);
      stop();
      await setTrack({ tone: value() }, uiText('Настройка тембра'), source.id);
    },
    630,
  );
  const ctrls = setup.map(([id]) => $('#tone_' + id));
  $('#toneStable').hidden = !!choice.registers;
  const graph = $('#toneGraph'),
    pure = $('#tonePure'),
    mode = $('#toneMode');
  let latest = null,
    focus = 2;
  function showPartial(i) {
    if (!latest) return;
    const tuning = latest.partial_tuning;
    focus = Math.min(15, Math.max(0, i));
    plotPartials(graph, latest, color(source), tuning ? focus : -1);
    const text = $('#tonePartialInfo');
    if (!text) return;
    if (!tuning) {
      text.textContent = uiText('У синуса одна частота. Настройка обертонов отключена.');
      return;
    }
    const [step, shift, ratio] = tuning.partials[focus];
    text.textContent = uiText`Частичный тон №${focus + 1}　×${fmt(ratio, 4)}　${signed(fmt(shift, 2))} ¢　·　ближайшая ступень +${step}`;
  }
  if (!choice.registers) {
    graph.tabIndex = 0;
    graph.setAttribute('aria-describedby', 'tonePartialInfo');
    graph.title =
      uiText('Наведите на столбец или выберите обертон стрелками ← →. Точка показывает сдвиг к сетке строя.');
    graph.onpointermove = (e) => {
      if (!latest?.partial_tuning) return;
      const i = Math.floor(((e.offsetX - 10) * 16) / (graph.clientWidth - 20));
      if (i !== focus) showPartial(i);
    };
    graph.onkeydown = (e) => {
      if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
        e.preventDefault();
        e.stopPropagation();
        showPartial(focus + (e.key === 'ArrowRight' ? 1 : -1));
      }
    };
    $('#tone_partial_tuning').title =
      uiText('Сдвиг обертонов к ближайшим ступеням строя. Основная высота и ноты сохраняются.');
  }
  function value() {
    return {
      ...neutralTone,
      ...Object.fromEntries(setup.map(([k], i) => [k, +ctrls[i].value])),
      pure: pure.checked,
    };
  }
  function mark(side) {
    if (!graph.isConnected) return;
    on('#toneBefore', side === 'before');
    on('#toneAfter', side === 'after');
  }
  function stop() {
    ++audition;
    clearTimeout(hideTimer);
    mark('');
    rpc('off', { token: 9806 }).catch(fail);
  }
  async function listen(side) {
    if (window.LADA_AUDIO) return fail(uiText('Аудиовыход недоступен'));
    const seq = ++audition,
      note = selection[0];
    try {
      const data = await rpc('tryPatch', {
        track: source.id,
        revision: base,
        mode: mode.value,
        from: start,
        to: end,
        step: note?.step ?? 0,
        fine: note?.fine ?? 0,
        velocity: note?.velocity ?? 104,
        bend: note?.bend ?? [],
        modulation: note?.modulation,
        tone: side === 'before' ? source.tone : value(),
        seconds: 1.55,
      });
      if (!graph.isConnected || !dialog.open || seq !== audition) return;
      mark(side);
      clearTimeout(hideTimer);
      hideTimer = setTimeout(() => mark(''), data.seconds * 1000);
    } catch (error) {
      if (seq === audition) fail(error);
    }
  }
  function sync() {
    const seq = ++modeId;
    ctrls.forEach((v, i) => {
      v.nextElementSibling.textContent = (i ? v.value : signed(+v.value)) + '%';
      v.disabled = pure.checked;
    });
    sliders();
    clearTimeout(timer);
    timer = setTimeout(async () => {
      if (!graph.isConnected || !dialog.open) return;
      try {
        const data = await rpc('voiceInfo', { revision: base, track: source.id, tone: value() });
        if (!graph.isConnected || !dialog.open || seq !== modeId) return;
        latest = data;
        showPartial(focus);
        const env = uiText`Атака ${fmt(data.attack_ms, 1)} мс · затухание ${fmt(data.release_ms, 0)} мс`;
        if (data.registers) {
          $('#toneEngine').textContent = uiText('VSCO 2 CE · регистров ') + data.registers.length;
          $('#toneLegend').textContent = uiText('Длина, с　/　Высота, Гц');
          graph.setAttribute('aria-label', uiText('Длительность и опорная частота записей инструмента'));
          $('#toneInfo').textContent =
            env + (data.registers[0].looped ? uiText(' · удержание с петлёй') : uiText(' · естественное окончание'));
        } else {
          $('#toneEngine').textContent = data.engine + uiText(' · спектр');
          $('#toneLegend').textContent =
            uiText('Серый · атака　 Цвет · удержание') + (data.partial_tuning?.percent ? uiText('　 • сдвиг') : '');
          graph.setAttribute('aria-label', uiText('Относительные уровни гармоник генератора при атаке и удержании'));
          $('#toneInfo').textContent =
            env + uiText` · вибрато ${fmt(data.vibrato_cents)} ¢ · расстройка ${fmt(data.unison_cents)} ¢`;
        }
      } catch (error) {
        if (seq === modeId && graph.isConnected && dialog.open) fail(error);
      }
    }, 35);
  }
  function loadTone(tone) {
    setup.forEach(([key], i) => (ctrls[i].value = tone[key] ?? neutralTone[key]));
    pure.checked = tone.pure;
    sync();
  }
  for (const slider of ctrls) {
    slider.oninput = sync;
    slider.onchange = () => listen('after');
  }
  pure.onchange = () => {
    sync();
    listen('after');
  };
  mode.onchange = () => listen('after');
  $('#toneStable').onclick = () => {
    loadTone({ ...value(), width: 0, vibrato: 0, pure: false });
    listen('after');
  };
  $('#toneReset').onclick = () => {
    loadTone(neutralTone);
    listen('after');
  };
  $('#toneBefore').onclick = () => listen('before');
  $('#toneAfter').onclick = () => listen('after');
  $('#toneStop').onclick = stop;
  whenPanelCloses(() => {
    ++modeId;
    clearTimeout(timer);
    stop();
  });
  loadTone(source.tone);
}
