// An independent draft per scope. Changing the tab alone must never replace
// the effects of another selected note. Apply commits all changes together.
async function effectsPanel() {
  const ctx = await studioContext(),
    { t, notes, data } = ctx;
  const labels = [
    lab('Notes', 'Ноты') + (notes.length ? ' · ' + notes.length : ''),
    lab('Track', 'Дорожка'),
    lab('Master', 'Мастер'),
  ];
  const drafts = [notes[0]?.modulation?.fx, t.fx, p.fx].map((v) => ({ ...data.strip, ...v }));
  const mixed = notes.some(
    (n) => JSON.stringify({ ...data.strip, ...n.modulation?.fx }) !== JSON.stringify(drafts[0]),
  );
  const edited = new Set(),
    ranges = { low: [40, 800], mid: [80, 12000], high: [1000, 18000] };
  let scope = notes.length ? 0 : 1,
    settings,
    gainControls,
    shape = [],
    grab,
    hovered,
    version = 0,
    pending = false;
  const db = lab('dB', 'дБ'),
    hz = lab('Hz', 'Гц'),
    ms = lab('ms', 'мс');
  const families = [
    ['low', lab('Low shelf', 'Низкие'), '#93bfff'],
    ['mid', lab('Bell', 'Середина'), '#84e9bd'],
    ['high', lab('High shelf', 'Высокие'), '#ffbd89'],
  ];
  modal(
    lab('Effects', 'Обработка') + '  ·  ' + t.name,
    `<div id="fxDesk" class="studio">
    <div class="fxBody">
      <div class="row"><div id="fxTargets" class="studioTabs">
      ${labels.map((v, i) => `<button data-scope="${i}" ${!i && !notes.length ? 'disabled' : ''}>${v}</button>`).join('')}</div>
      <div class="spacer"></div><button id="fxBypass" class="action">${lab('Bypass', 'Обход')}</button>
      <button id="fxReset" class="action">${lab('Reset', 'Сброс')}</button></div>
      <small id="fxHint"></small>
      <canvas id="eqPlot" aria-label="${lab('Drag the EQ points to change gain and frequency', 'Перемещайте точки для настройки частот и усиления')}"></canvas>
      <div class="labColumns"><div>
        <h3>${lab('Equalizer', 'Эквалайзер')}</h3>
        <div id="eqSet"></div>
      </div><div>
        <h3>${lab('Compressor & output', 'Компрессор и выход')}</h3>
        <div id="dynSet"></div>
      </div></div>
    </div>
    ${studioFooter(ctx)}
  </div>`,
    814,
  );
  const el = $('#eqPlot');
  const changes = () =>
    [...edited].map((i) => ({
      op: 'effects',
      settings: drafts[i],
      ...(i < 2 ? { track: t.id } : {}),
      ...(i === 0 ? { ids: notes.map((n) => n.id) } : {}),
    }));
  const ses = studioSession(ctx, changes, lab('Effects', 'Обработка'));
  const position = (w, h) => ({
    x: (f) => 35 + ((w - 53) * Math.log(f / 20)) / Math.log(1000),
    y: (v) => 12 + ((18 - v) * (h - 39)) / 36,
    freq: (x) => 20 * 1000 ** ((x - 35) / (w - 53)),
    db: (y) => 18 - ((y - 12) * 36) / (h - 39),
  });
  function paintEQ() {
    if (!el.isConnected) return;
    const plot = studioCanvas(el);
    if (!plot) return;
    const { w, h, c } = plot,
      { x, y } = position(w, h);
    c.fillStyle = '#14171c';
    c.fillRect(0, 0, w, h);
    c.fillStyle = '#9ca5b3';
    c.font = '11px Menlo, monospace';
    c.textAlign = 'center';
    for (const f of [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000]) {
      studioPath(
        c,
        [
          [x(f), 8],
          [x(f), h - 21],
        ],
        '#282e36',
        1,
      );
      c.fillText(f >= 1000 ? f / 1000 + 'k' : String(f), x(f), h - 6);
    }
    for (const level of [-18, -9, 0, 9, 18]) {
      studioPath(
        c,
        [
          [32, y(level)],
          [w - 12, y(level)],
        ],
        level ? '#2a3039' : '#556372',
        1,
      );
      c.fillText((level > 0 ? '+' : '') + level, 16, y(level) + 4);
    }
    if (!settings) return;
    if (shape.length) {
      const path = shape.map((v, i) => [35 + ((w - 53) * i) / (shape.length - 1), clamp(y(v), 1, h - 21)]);
      studioPath(c, path, settings.bypass ? '#79818b' : '#e1e9f1', 1.8);
      c.lineTo(w - 18, y(0));
      c.lineTo(35, y(0));
      c.closePath();
      c.fillStyle = '#99c4ff15';
      c.fill();
    }
    if (settings.cut > 20) {
      c.setLineDash([3,3]);
      studioPath(c, [[x(settings.cut), 8], [x(settings.cut), h - 21]], '#adbac2a1', 1);
      c.setLineDash([]);
    }
    const hot = grab || hovered;
    for (const [key, , color] of families) {
      const center = x(settings[key + '_hz']),
        z = y(settings[key]);
      c.beginPath();
      c.arc(center, z, hot === key ? 8 : 6.5, 0, 2 * Math.PI);
      c.fillStyle = settings.bypass ? '#87929d' : color;
      c.fill();
      c.strokeStyle = '#14171c';
      c.lineWidth = 2;
      c.stroke();
    }
    if (hot) {
      const [, title, color] = families.find(([key]) => key === hot);
      const f = settings[hot + '_hz'];
      plotReadout(c, w, h, x(f), y(settings[hot]),
        title + '  ' + f + ' ' + hz + '  ' + signed(fmt(settings[hot], 1)) + ' ' + db, color);
    }
  }
  function eq() {
    version++;
    paintEQ();
    if (pending) return;
    pending = true;
    requestAnimationFrame(async () => {
      if (!el.isConnected) return;
      const v = version;
      try {
        const reply = await rpc('eqCurve', { settings });
        if (v === version) {
          shape = reply;
          paintEQ();
        }
      } finally {
        pending = false;
        if (el.isConnected && v !== version) eq();
      }
    });
  }
  function change(k, done = false) {
    edited.add(scope);
    if (!['trim', 'drive', 'width', 'threshold', 'ratio', 'attack', 'release'].includes(k)) eq();
    if (done) ses.audition(145);
  }
  function show(i) {
    scope = i;
    hovered = grab = null;
    settings = drafts[i];
    $$('#fxTargets button').forEach((b) => b.setAttribute('aria-pressed', String(+b.dataset.scope === i)));
    $('#fxHint').textContent = [
      mixed
        ? lab(
            'The selected notes differ. Editing here gives them the same settings.',
            'У нот разные настройки. Изменения в этой вкладке применятся ко всему выделению.',
          )
        : t.external
          ? lab(
              'On a shared plug-in output, the latest note controls the return.',
              'На общем выходе плагина обработкой управляет последняя нота.',
            )
          : lab(
              'Processing is applied to each selected voice before it reaches the track.',
              'Каждая выбранная нота обрабатывается отдельно до сведения на дорожке.',
            ),
      lab(
        'Drag the three points to shape the track. Cut at 0 Hz leaves the bass intact.',
        'Потяните за точки на графике. Срез на 0 Гц отключён.',
      ),
      lab(
        'The master affects every track. Use In the mix to hear the result.',
        'Мастер обрабатывает сумму дорожек. Для проверки выберите «В миксе».',
      ),
    ][i];
    if (window.LADA_VST && !t.wave && !t.rift && !t.external && window.ladaMenu && typeof vstUnit !== 'undefined') {
      if (vstUnit?.id === 'midi') {
        $('#fxHint').textContent = lab(
          'MIDI does not carry audio effects. Use Wave or VST3 / AU on this track to hear them.',
          'MIDI не передаёт обработку звука. Выберите Wave или VST3 / AU на дорожке, чтобы её услышать.',
        );
      } else if (i < 2 && /^(au-|v3-)/.test(vstUnit?.id)) {
        $('#fxHint').textContent = lab(
          'Use VST3 / AU on this track for individual effects. Only Master affects the shared instrument.',
          'Для отдельной обработки выберите VST3 / AU на дорожке. На общий синтезатор действует только мастер.',
        );
      }
    }
    $('#labMode').value =
      scope === 2 && p.tracks.some((x) => x.notes.length) ? 'mix' : t.notes.length ? 'track' : 'note';
    $('#fxBypass').setAttribute('aria-pressed', String(settings.bypass));
    on('#fxBypass', settings.bypass);
    gainControls = studioSliders(
      '#eqSet',
      [
        ['cut', lab('Low cut', 'Срез НЧ'), 0, 2000, 1, hz, true],
        ...families.flatMap(([k, title]) => [
          [k, title, -18, 18, 0.1, db],
          [k + '_hz', lab('Frequency', 'Частота'), ...ranges[k], 1, hz, true],
          ...(k === 'mid' ? [['q', lab('Bell Q', 'Добротность'), 0.2, 8, 0.01, '', true]] : []),
        ]),
      ],
      settings,
      data.strip,
      change,
    );
    studioSliders(
      '#dynSet',
      [
        ['threshold', lab('Threshold', 'Порог'), -60, 0, 0.1, db],
        ['ratio', lab('Ratio', 'Степень'), 1, 20, 0.1, lab('×', '×'), true],
        ['attack', lab('Attack', 'Атака'), 0.1, 200, 0.1, ms, true],
        ['release', lab('Release', 'Отпускание'), 10, 1200, 1, ms, true],
        ['drive', lab('Drive', 'Драйв')],
        ['width', lab('Stereo width', 'Стереобаза'), 0, 200],
        ['trim', lab('Output', 'Выход'), -24, 12, 0.1, db],
      ],
      settings,
      data.strip,
      change,
    );
    eq();
  }
  $('#fxTargets').onclick = (e) => {
    if (e.target.dataset.scope) show(+e.target.dataset.scope);
  };
  $('#fxBypass').onclick = () => {
    settings.bypass = !settings.bypass;
    show(scope);
    change('bypass', true);
  };
  $('#fxReset').onclick = () => {
    Object.assign(settings, data.strip);
    show(scope);
    change('reset', true);
  };
  function bandAt(e) {
    let candidate = null;
    const r = el.getBoundingClientRect(),
      { x, y } = position(r.width, r.height);
    let distance = Infinity;
    for (const [k] of families) {
      const d = Math.hypot(x(settings[k + '_hz']) + r.left - e.clientX, y(settings[k]) + r.top - e.clientY);
      if (d < distance) {
        candidate = k;
        distance = d;
      }
    }
    return distance > 24 ? null : candidate;
  }
  el.onpointerdown = (e) => {
    grab = bandAt(e);
    if (!grab) return;
    el.setPointerCapture(e.pointerId);
    paintEQ();
  };
  el.onpointerleave = () => {
    if (!grab && hovered) {
      hovered = null;
      paintEQ();
    }
  };
  el.onpointermove = (e) => {
    if (!grab) {
      const band = bandAt(e);
      if (hovered !== band) {
        hovered = band;
        el.style.cursor = hovered ? 'move' : 'default';
        paintEQ();
      }
      return;
    }
    const r = el.getBoundingClientRect(),
      { freq, db } = position(r.width, r.height);
    settings[grab] = clamp(Math.round(db(e.clientY - r.top) * 10) / 10, -18, 18);
    settings[grab + '_hz'] = clamp(Math.round(freq(e.clientX - r.left)), ...ranges[grab]);
    gainControls(grab);
    gainControls(grab + '_hz');
    change(grab);
  };
  el.onpointercancel = el.onpointerup = () => {
    if (grab) {
      const k = grab;
      grab = hovered = null;
      change(k, true);
    }
  };
  const observer = new ResizeObserver(paintEQ);
  observer.observe(el);
  whenPanelCloses(() => observer.disconnect());
  show(scope);
}
