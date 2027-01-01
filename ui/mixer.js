// Temporary faders are a local draft. The audio thread interpolates to
// each new target. Only "Apply" commits a single undoable operation.
let mixView = null,
  mixSequence = 0;
async function mixPanel() {
  if (window.LADA_VST) return vstPanel();
  if (armed) finishRecord();
  await queue;
  if (dialog.open) return;
  const score = p,
    base = revision,
    clock = tempoClock(score),
    length = tickTotal(),
    wasPlaying = playing,
    origin = clamp(Math.round(estimated()), 0, length - 1),
    chosen = selNotes(),
    hasNotes = score.tracks.some((t) => t.notes.length);
  const snapshot = () => ({
    master: score.master,
    space: score.space,
    echo: score.echo,
    tracks: score.tracks.map(({ id, gain, pan, mute, solo }) => ({ id, gain, pan, mute, solo })),
  });
  const original = snapshot(),
    draft = snapshot();
  const sections = [{ name: uiText('Весь проект'), from: 0, to: length }];
  const useLoop = score.loop_on && (score.loop_start !== 0 || score.loop_end !== length);
  if (score.loop_start !== 0 || score.loop_end !== length)
    sections.push({ name: uiText('Петля проекта'), from: score.loop_start, to: score.loop_end });
  if (origin > 0) sections.push({ name: uiText('С курсора'), from: origin, to: length });
  if (chosen.length)
    sections.push({
      name: uiText('Выделение'),
      from: Math.min(...chosen.map((n) => n.start)),
      to: Math.max(...chosen.map((n) => n.start + n.duration)),
    });
  const bar = score.beats_per_bar * ppq,
    markers = score.markers || [];
  markers.forEach((v, i) =>
    sections.push({
      name: v.bar + ' · ' + v.name,
      from: (v.bar - 1) * bar,
      to: markers[i + 1] ? (markers[i + 1].bar - 1) * bar : length,
    }),
  );
  let region = sections[useLoop ? 1 : 0],
    cursor = origin >= region.from && origin < region.to ? origin : region.from;
  let before = false,
    listening = false,
    awaiting = 0,
    frame = 0,
    cancelled = false,
    pendingJob = 0,
    auto,
    loaded = null;
  const cache = new Map();
  const mix = () => (before ? original : draft);
  const key = () => JSON.stringify([region.from, region.to, mix()]);
  function operations() {
    const edits = [];
    const changes = (a, b, fields) =>
      Object.fromEntries(fields.filter((k) => a[k] !== b[k]).map((k) => [k, b[k]]));
    const bus = changes(original, draft, ['master', 'space', 'echo']);
    if (Object.keys(bus).length) edits.push({ op: 'settings', ...bus });
    draft.tracks.forEach((v, i) => {
      const part = changes(original.tracks[i], v, ['gain', 'pan', 'mute', 'solo']);
      if (Object.keys(part).length) edits.push({ op: 'track', track: v.id, ...part });
    });
    return edits;
  }
  const fader = (field, label, idx = -1) => uiText`<div class="mxFader">
     <input type="range" min="${field === 'pan' ? -100 : 0}" max="${field === 'gain' ? 150 : 100}" data-mx="${field}" data-row="${idx}" aria-label="${esc(label)}" title="${esc(label)} · двойной щелчок для сброса">
     <output></output></div>`;
  const bus = (name, field) => `<div><div>${name}</div>${fader(field, name)}</div>`;
  const strips = score.tracks
    .map((t, i) => {
      const inst = bank[t.instrument - 1],
        family =
          t.external?.name || t.patch_name || t.sample?.name ||
          (t.tone.pure ? uiText('Синус') : inst.registers ? inst.name.split(' · ')[0] : inst.family);
      const auto = !!(t.automation?.expression?.length || t.automation?.pan?.length);
      return uiText`<div class="mxRow" data-mix-track="${t.id}" style="--fill:${color(t)}">
      <div class="mxName" title="${esc(t.name + ' · ' + family)}"><span>${bars(t.instrument, 22)}</span><div><b>${esc(t.name)}</b><small>${esc(family)}${auto ? uiText(' · авто') : ''}</small></div></div>
      <div class="mxSwitch">
        <button type="button" class="icon mute" aria-label="Заглушить ${esc(t.name)}" title="Заглушить">M</button>
        <button type="button" class="icon solo" aria-label="Соло ${esc(t.name)}" title="Соло · ⌥ для одиночного соло">S</button>
      </div>
      ${fader('gain', t.name + uiText(' · громкость'), i)}
      ${fader('pan', t.name + uiText(' · панорама'), i)}
      <div class="mxLed" title="Сигнал после автоматизации до мастера и эффектов"><i></i></div>
    </div>`;
    })
    .join('');
  form(
    uiText('Микшер'),
    uiText`
    <div id="mixRack">
      <div id="mxTransport" class="row">
        <div class="bendGroup">
          <button type="button" class="icon action" id="mxPlay" aria-label="Слушать микс" title="Воспроизведение · Пробел">${icon('play', 16)}</button>
          <button type="button" class="icon" id="mxStop" title="В начало фрагмента" aria-label="В начало фрагмента">${icon('stop', 16)}</button>
          <button type="button" class="icon" id="mxRepeat" title="Повторять фрагмент" aria-label="Повторять фрагмент">${icon('loop', 16)}</button>
        </div>
        <span id="mxTime"></span>
        <select id="mxRegion" aria-label="Фрагмент для прослушивания и измерения">${sections.map((s, i) => opt(i, s.name, s === region)).join('')}</select>
        <span class="spacer"></span>
        <div class="bendGroup" id="mxCompare">
          <button class="action" type="button" id="mxA">До</button>
          <button class="action" type="button" id="mxB">Мой микс</button>
        </div>
      </div>
      <div class="mxRow mxHead">
        <span>Дорожки · ${score.tracks.length}</span><button type="button" id="mxAll" title="Снять все M и S">Все</button>
        <span>Громкость</span><span>Панорама</span><span>Сигнал</span>
      </div>
      <div id="mxStrips" tabindex="0" role="group" aria-label="Дорожки микшера">${strips}</div>
      <div id="mxBus">${bus(uiText('Мастер'), 'master')}${bus(uiText('Реверберация'), 'space')}${bus(uiText('Эхо'), 'echo')}
        <div><div>Выход</div><div id="mxOutput"><div class="mxLed"><i></i></div><div class="mxLed"><i></i></div></div></div>
      </div>
      <div id="mxAnalysis">
        <div id="mxChart" role="slider" tabindex="0" aria-label="Позиция в миксе. Стрелки перемещают курсор по долям." title="Нажмите для перехода к нужному месту">
          <canvas width="868" height="144"></canvas><i></i>
        </div>
        <div id="mxStats" aria-live="polite">
          <div title="Интегральная громкость по всему фрагменту"><strong id="mxLoud">—</strong><small>LUFS</small></div>
          <div title="Максимальный межотсчётный пик при четырёхкратном повышении частоты"><strong id="mxPeak">—</strong><small>dBTP</small></div>
          <div title="Чем ближе к +1, тем сильнее совпадают левый и правый каналы"><strong id="mxCorr">—</strong><small>Корреляция</small></div>
        </div>
      </div>
      <div class="row" id="mxFooter"><small id="mxHint"></small>
        <button type="button" class="action" id="mxScan">${icon('chart', 16)}Измерить</button>
      </div>
    </div>`,
    async () => {
      const changes = operations();
      if (!changes.length) return;
      stop();
      return edit(uiText('Микшер'), changes);
    },
    865,
    uiText('Применить микс'),
  );
  const rack = $('#mixRack'),
    pane = $('#form'),
    rows = $$('#mxStrips .mxRow'),
    inputs = $$('#mixRack [data-mx]'),
    canvas = $('#mxChart canvas'),
    ctx = canvas.getContext('2d'),
    needle = $('#mxChart i'),
    chart = $('#mxChart'),
    ok = $('#form [type="submit"]'),
    scan = $('#mxScan'),
    hint = $('#mxHint'),
    play = $('#mxPlay'),
    levels = $$('#mxStrips .mxLed i'),
    master = $$('#mxOutput .mxLed i'),
    repeat = $('#mxRepeat');
  let looping = score.loop_on;
  const valid = () => dialog.open && rack.isConnected && !cancelled && revision === base;
  const active = (btn, state) => {
    btn.classList.toggle('on', state);
    btn.setAttribute('aria-pressed', String(state));
  };
  function playback() {
    active(play, listening);
    play.innerHTML = icon(listening ? 'pause' : 'play', 16);
    play.setAttribute('aria-label', listening ? uiText('Пауза') : uiText('Слушать микс'));
  }
  function position() {
    $('#mxTime').textContent = timeAt(Math.min(cursor, length - 1));
    chart.setAttribute('aria-valuemin', region.from);
    chart.setAttribute('aria-valuemax', region.to - 1);
    chart.setAttribute('aria-valuenow', Math.min(cursor, region.to - 1));
    chart.setAttribute('aria-valuetext', timeAt(Math.min(cursor, length - 1)));
    const duration = clock.between(region.from, region.to);
    const total = duration + (loaded ? 3 : 0);
    needle.style.left = clamp(clock.between(region.from, cursor) / total, 0, 1) * 100 + '%';
  }
  const db = (v) => (v == null ? '—' : fmt(v, 1).replace('-', '−'));
  let inspectX = null;
  function graph() {
    const w = 434,
      h = 72,
      duration = clock.between(region.from, region.to);
    const timeline = loaded?.timeline;
    const total = duration + (loaded ? 3 : 0);
    ctx.setTransform(2, 0, 0, 2, 0, 0);
    ctx.clearRect(0, 0, w, h);
    const y = (v) => h - 4 - clamp((v + 54) / 54, 0, 1) * (h - 9);
    const x = (t) => (clock.between(region.from, t) / total) * w;
    if (loaded) {
      ctx.fillStyle = '#ffffff08';
      ctx.fillRect(x(region.to), 0, w - x(region.to), h);
    }
    ctx.lineWidth = 1;
    ctx.strokeStyle = '#353841';
    for (let i = 0; i < 4; i++) {
      ctx.beginPath();
      ctx.moveTo(0, y(-12 * i));
      ctx.lineTo(w, y(-12 * i));
      ctx.stroke();
    }
    const step = bar * Math.max(1, Math.ceil((region.to - region.from) / (bar * 32)));
    for (let t = Math.ceil(region.from / step) * step; t < region.to; t += step) {
      ctx.beginPath();
      ctx.moveTo(x(t), 1);
      ctx.lineTo(x(t), h - 1);
      ctx.stroke();
    }
    if (timeline) {
      const size = (timeline.step_seconds / total) * w;
      ctx.fillStyle = '#457869';
      timeline.peak_dbfs.forEach((v, i) => {
        if (v != null) ctx.fillRect(i * size, y(v), Math.max(0.7, size - 0.65), h - y(v) - 3);
      });
      ctx.beginPath();
      ctx.lineWidth = 1.6;
      ctx.strokeStyle = '#a1f0d0';
      let seen = false;
      timeline.momentary_max_lufs.forEach((v, i) => {
        if (v == null) {
          seen = false;
          return;
        }
        const x = i * size;
        if (!seen) ctx.moveTo(x, y(v));
        else ctx.lineTo(x, y(v));
        seen = true;
      });
      ctx.stroke();
    } else {
      const dy = (h - 14) / rows.length;
      score.tracks.forEach((t, i) => {
        ctx.fillStyle = color(t) + '84';
        for (const n of t.notes) {
          if (n.start >= region.to || n.start + n.duration <= region.from) continue;
          const a = x(Math.max(region.from, n.start)),
            b = x(Math.min(region.to, n.start + n.duration));
          ctx.fillRect(a, 7 + i * dy, Math.max(1, b - a - 0.8), Math.max(1, dy - 1));
        }
      });
    }
    for (const mark of markers) {
      const tick = (mark.bar - 1) * bar;
      if (tick > region.from && tick < region.to) {
        ctx.fillStyle = '#e7e8eea3';
        ctx.fillRect(x(tick), 1, 1.3, 6);
      }
    }
    if (inspectX !== null) {
      const px = inspectX * w;
      const seconds = inspectX * total;
      const at = seconds >= duration
        ? uiText('послезвучие')
        : timeAt(clock.after(region.from, seconds));
      let label = at;
      if (timeline) {
        const i = Math.floor(seconds / timeline.step_seconds);
        label += '   ' + db(timeline.peak_dbfs[i]) + ' dBFS   ' + db(timeline.momentary_max_lufs[i]) + ' LUFS';
      }
      ctx.fillStyle = '#d1dce4aa';
      ctx.fillRect(Math.floor(px), 0, 1, h);
      plotReadout(ctx, w, h, px, 3, label, '#eff7ff');
    }
    position();
  }
  function showReport(r) {
    loaded = r;
    $('#mxLoud').textContent = db(r?.integrated_lufs);
    $('#mxPeak').textContent = db(r?.true_peak_dbtp);
    $('#mxPeak').classList.toggle('mxHot', r?.true_peak_dbtp != null && r.true_peak_dbtp >= 0);
    $('#mxCorr').textContent =
      r?.stereo_correlation == null ? '—' : signed(fmt(r.stereo_correlation, 2)).replace('-', '−');
    const duration = clock.between(region.from, region.to);
    const section = fmt(duration, 1) + uiText(' с · ');
    if (r?.peak_dbfs != null) {
      const loud = r.loudest_400ms_start_seconds;
      const where =
        loud == null ? '' : loud >= duration ? uiText('послезвучие') : timeAt(clock.after(region.from, loud));
      hint.textContent =
        section +
        uiText('пик ') +
        db(r.peak_dbfs) +
        ' dBFS' +
        (where ? uiText(' · максимум за 400 мс ') + db(r.momentary_max_lufs) + uiText(' LUFS в ') + where : '');
      hint.title = uiText`RMS слева ${db(r.rms_lr_dbfs[0])}, справа ${db(r.rms_lr_dbfs[1])} dBFS. Максимум за 3 с ${db(r.short_term_max_lufs)} LUFS. С учётом 3 с послезвучия.`;
    } else {
      hint.title = '';
      hint.textContent =
        section +
        (r
          ? uiText('Тишина. Проверьте громкость и кнопки M и S.')
          : uiText('Измерение охватывает весь фрагмент и 3 с послезвучия.'));
    }
    scan.innerHTML = icon('chart', 16) + (r ? uiText('Обновить') : uiText('Измерить'));
    graph();
  }
  function stopScan() {
    clearTimeout(auto);
    if (pendingJob) rpc('mixCancel').catch(fail);
    pendingJob = 0;
  }
  function scanNow() {
    clearTimeout(auto);
    if (!valid()) return;
    if (pendingJob) {
      stopScan();
      showReport(null);
      return;
    }
    pendingJob = ++mixSequence;
    const id = pendingJob;
    scan.textContent = uiText('Отменить · 0%');
    rpc('mixLevels', { id, revision: base, mix: mix(), from: region.from, to: region.to }).catch((e) => {
      if (!valid() || pendingJob !== id) return;
      pendingJob = 0;
      showReport(null);
      fail(e);
    });
  }
  function updateReport(immediate = false) {
    stopScan();
    const found = cache.get(key()) || null;
    if (loaded !== found || !loaded) showReport(found);
    if (!found && hasNotes && clock.between(region.from, region.to) <= 45 && score.tracks.length <= 16)
      auto = setTimeout(scanNow, immediate ? 150 : 950);
  }
  function stop() {
    cancelAnimationFrame(frame);
    frame = 0;
    if (listening) rpc('off', { token: 9815 }).catch(fail);
    listening = false;
    awaiting = 0;
    playback();
  }
  async function hear() {
    if (!valid() || !hasNotes) return;
    if (window.LADA_AUDIO) return fail(uiText('Аудиовыход недоступен'));
    if (cursor >= region.to) cursor = region.from;
    listening = true;
    awaiting = performance.now() + 1200;
    playback();
    try {
      await rpc('mixPreview', {
        revision: base,
        mix: mix(),
        from: region.from,
        to: region.to,
        at: cursor,
        repeat: looping,
      });
    } catch (e) {
      if (valid()) {
        stop();
        fail(e);
      }
    }
  }
  function jump(tick) {
    cursor = clamp(Math.round(tick), region.from, region.to - 1);
    position();
    if (listening) hear();
  }
  function reflect(input) {
    const i = +input.dataset.row,
      field = input.dataset.mx;
    const value = (i < 0 ? mix() : mix().tracks[i])[field];
    input.disabled = before;
    const n = Math.round(value * 100);
    input.value = String(n);
    const pct = ((n - input.min) / (input.max - input.min)) * 100;
    input.style.setProperty('--pct', pct + '%');
    const txt = field === 'pan' ? (n === 0 ? uiText('Центр') : (n < 0 ? uiText('Л ') : uiText('П ')) + Math.abs(n)) : n + '%';
    input.nextElementSibling.textContent = txt;
    input.setAttribute('aria-valuetext', txt);
  }
  function redraw() {
    inputs.forEach(reflect);
    const solo = mix().tracks.some((t) => t.solo);
    rows.forEach((row, i) => {
      const t = mix().tracks[i];
      row.classList.toggle('mxMuted', t.mute || (solo && !t.solo));
      for (const field of ['mute', 'solo']) {
        const b = row.querySelector('.' + field);
        b.disabled = before;
        active(b, t[field]);
      }
    });
    active($('#mxA'), before);
    active($('#mxB'), !before);
    active(repeat, looping);
    $('#mxAll').disabled = before || !mix().tracks.some((t) => t.mute || t.solo);
    $('#mxRepeat').disabled = region.to - region.from < ppq / 16;
    ok.disabled = before || !operations().length;
    ok.title = before ? uiText('Переключитесь на «Мой микс», чтобы применить изменения') : '';
  }
  function change(input) {
    if (!valid()) return;
    if (input) {
      reflect(input);
      ok.disabled = !operations().length;
    } else redraw();
    if (listening && !frame)
      frame = requestAnimationFrame(() => {
        frame = 0;
        if (valid() && listening) rpc('mixChange', { revision: base, mix: mix() }).catch(fail);
      });
    if (pendingJob) {
      stopScan();
      scan.innerHTML = icon('chart', 16) + uiText('Измерить');
    }
    if (loaded || !input) updateReport();
    else {
      clearTimeout(auto);
      auto = setTimeout(() => {
        if (valid()) updateReport(true);
      }, 520);
    }
  }
  inputs.forEach((input) => {
    const i = +input.dataset.row,
      field = input.dataset.mx;
    input.oninput = () => {
      if (before) return;
      const target = i < 0 ? draft : draft.tracks[i];
      target[field] = +input.value / 100;
      change(input);
    };
    input.ondblclick = () => {
      if (before) return;
      const value = field === 'pan' ? 0 : (i < 0 ? original : original.tracks[i])[field];
      (i < 0 ? draft : draft.tracks[i])[field] = value;
      change(input);
    };
  });
  rows.forEach((row, i) => {
    for (const field of ['mute', 'solo'])
      row.querySelector('.' + field).onclick = (e) => {
        if (before) return;
        const t = draft.tracks[i];
        if (field === 'solo' && e.altKey) {
          for (const v of draft.tracks) v.solo = false;
        }
        t[field] = !t[field];
        if (field === 'solo' && t.solo) t.mute = false;
        if (field === 'mute' && t.mute) t.solo = false;
        change();
      };
  });
  $('#mxAll').onclick = () => {
    if (before) return;
    for (const v of draft.tracks) {
      v.mute = false;
      v.solo = false;
    }
    change();
  };
  $('#mxA').onclick = () => {
    before = true;
    change();
  };
  $('#mxB').onclick = () => {
    before = false;
    change();
  };
  scan.onclick = scanNow;
  const toggle = () => (listening ? stop() : hear());
  play.onclick = toggle;
  $('#mxStop').onclick = () => {
    stop();
    jump(region.from);
  };
  $('#mxRegion').onchange = (e) => {
    region = sections[+e.currentTarget.value];
    cursor = region.from;
    if (region.to - region.from < ppq / 16) looping = false;
    redraw();
    updateReport(true);
    if (listening) hear();
  };
  repeat.onclick = () => {
    looping = !looping;
    active(repeat, looping);
    if (listening) hear();
  };
  chart.onpointermove = (e) => {
    const rect = chart.getBoundingClientRect();
    inspectX = clamp((e.clientX - rect.left) / rect.width, 0, .99999);
    graph();
  };
  chart.onpointerleave = () => {
    inspectX = null;
    graph();
  };
  chart.onpointerdown = (e) => {
    const r = chart.getBoundingClientRect();
    const seconds = clock.between(region.from, region.to) + (loaded ? 3 : 0);
    jump(clock.after(region.from, ((e.clientX - r.left) / r.width) * seconds));
  };
  chart.onkeydown = (e) => {
    const dir = { ArrowLeft: -1, ArrowRight: 1 }[e.code];
    if (dir || e.code === 'Home' || e.code === 'End') {
      e.preventDefault();
      jump(dir ? cursor + dir * (e.shiftKey ? bar : ppq) : e.code === 'Home' ? region.from : region.to - 1);
    }
  };
  pane.onkeydown = (e) => {
    if (e.code === 'Space' && !e.target.matches('button,select')) {
      e.preventDefault();
      if (!e.repeat) toggle();
    }
  };
  const lost = () => {
    stop();
    stopScan();
    cancelled = true;
    for (const b of pane.querySelectorAll('button,input,select')) b.disabled = b.id !== 'cancel';
    fail(uiText('Партитура обновлена. Откройте микшер заново.'));
  };
  const led = (el, v) => {
    const pct = clamp(100 + (20 * Math.log10(Math.max(0.001, v)) * 100) / 54, 0, 100);
    el.style.transform = 'scaleX(' + pct / 100 + ')';
  };
  function update(report, job, peaks) {
    if (!valid()) {
      if (!cancelled && rack.isConnected && dialog.open) lost();
      return;
    }
    if (job && job.id === pendingJob) {
      if (job.done) {
        pendingJob = 0;
        if (job.error) {
          showReport(null);
          fail(job.error);
        } else {
          if (cache.size >= 8) cache.delete(cache.keys().next().value);
          cache.set(key(), job.levels);
          showReport(job.levels);
        }
      } else scan.textContent = uiText('Отменить · ') + job.percent + '%';
    }
    if (!report) return;
    if (listening && report.playing) {
      awaiting = 0;
      cursor = clamp(report.at, region.from, region.to);
      position();
    } else if (listening && performance.now() > awaiting) {
      listening = false;
      cursor = region.from;
      position();
      playback();
    }
    levels.forEach((el, i) => led(el, listening ? report.peaks[i] || 0 : 0));
    master.forEach((el, i) => led(el, listening ? peaks[i] : 0));
  }
  const stripsBox = $('#mxStrips'),
    count = $('.mxHead span');
  function showRange() {
    const height = rows[0].offsetHeight;
    if (!height) return;
    const first = 1 + Math.round(stripsBox.scrollTop / height);
    const n = Math.round(stripsBox.clientHeight / height);
    count.textContent =
      uiText('Дорожки · ') +
      (n >= rows.length ? rows.length : uiText`${first}–${Math.min(rows.length, first + n - 1)} из ${rows.length}`);
  }
  function fitRows() {
    if (!rack.isConnected) return;
    const height = rows[0].offsetHeight;
    if (!height) return;
    const body = $('#dialogBody');
    const fixed =
      dialog.offsetHeight - stripsBox.clientHeight + Math.max(0, body.scrollHeight - body.clientHeight);
    const visible = clamp(Math.floor((window.innerHeight * 0.92 - fixed - 2) / height), 2, 9);
    stripsBox.style.maxHeight = visible * height + 'px';
    showRange();
  }
  stripsBox.onscroll = showRange;
  window.addEventListener('resize', fitRows);
  mixView = update;
  whenPanelCloses(() => {
    if (mixView === update) mixView = null;
    window.removeEventListener('resize', fitRows);
    cancelled = true;
    stopScan();
    stop();
  });
  play.disabled = scan.disabled = !hasNotes;
  redraw();
  updateReport(true);
  fitRows();
  if (wasPlaying && hasNotes) hear();
}
