// Monitor settings never become score edits. Retain the desktop clock through
// count-in and map performed notes across the local tempo/loop timeline.
let monitorSettings = {
    enabled: false,
    level: 45,
    count_bars: 0,
    latency_ms: 0,
    snap_percent: 100,
    snap_lengths: true,
  },
  waitingForCount = false,
  leadUntil = 0,
  takeOrigin = null,
  takeStarted = 0,
  captureFrom = 0;
// Input timestamps can precede the engine's reply, even for an attack made
// after Record was pressed. The reply syncs the clock, not the input gate.
function canRecordAttack(when) {
  return armed && !counting() && when >= captureFrom;
}
function counting() {
  return waitingForCount || leadUntil > performance.now();
}
function updateMonitor() {
  const cfg = monitorSettings,
    b = $('#pulse');
  b.classList.toggle('on', cfg.enabled);
  b.classList.toggle('counted', cfg.count_bars > 0);
  b.setAttribute('aria-pressed', String(cfg.enabled));
  b.title =
    uiText('Тональный метроном · ') +
    (cfg.enabled ? uiText('включён') : uiText('выключен')) +
    ' · ' +
    (cfg.count_bars ? uiText('отсчёт ') + cfg.count_bars + uiText(' такт.') : uiText('без отсчёта')) +
    uiText('\nНастройки записи · ⌥M или правая кнопка');
}
async function setMonitor(cfg) {
  monitorSettings = await rpc('monitor', cfg);
  updateMonitor();
}
function monitorPanel() {
  if (window.LADA_VST) return vstPanel();
  const cfg = monitorSettings;
  form(
    uiText('Запись и метроном'),
    uiText`<div class="stack tight">
     <div class="row">${check('pulseEnabled', uiText('Тон на каждой доле'), cfg.enabled)}
        <small>Только при воспроизведении</small></div>
     <label class="shapeControl"><span>Громкость тона<output id="pulseOut"></output></span>
       <input id="pulseLevel" type="range" min="0" max="100" step="1" value="${cfg.level}"></label>
   </div>
   <div class="fields">
    <label>Отсчёт перед записью<select id="pulseBars">${[uiText('Нет'), uiText('1 такт'), uiText('2 такта')].map((s, i) => opt(i, s, cfg.count_bars === i)).join('')}</select></label>
    ${num('pulseLatency', uiText('Поправка задержки, мс'), cfg.latency_ms, -250, 500)}
   </div>
   <div class="stack tight">
     <label class="shapeControl"><span>Привязка записи к сетке<output id="snapOut"></output></span>
       <input id="pulseSnap" type="range" min="0" max="100" step="1" value="${cfg.snap_percent}"></label>
     ${check('pulseLengths', uiText('Подтягивать и длину нот'), cfg.snap_lengths)}
     <small id="snapTip" role="status"></small>
   </div>
   <p>Если ноты записываются с опозданием, введите положительную поправку. Она применяется до привязки.</p>
   <p>Отсчёт работает при записи с остановки. Можно отключить тон во время игры и оставить его только перед вступлением. В файле WAV и в партии MIDI метронома нет.</p>`,
    async () => {
      await setMonitor({
        enabled: $('#pulseEnabled').checked,
        level: +$('#pulseLevel').value,
        count_bars: +$('#pulseBars').value,
        latency_ms: +$('#pulseLatency').value,
        snap_percent: +$('#pulseSnap').value,
        snap_lengths: $('#pulseLengths').checked,
      });
    },
    500,
    uiText('Сохранить'),
  );
  const level = $('#pulseLevel');
  level.oninput = () => {
    level.style.setProperty('--pct', level.value + '%');
    $('#pulseOut').value = +level.value ? level.value + '%' : uiText('Только на экране');
  };
  level.oninput();
  const quant = $('#pulseSnap');
  quant.oninput = () => {
    const strength = +quant.value;
    quant.style.setProperty('--pct', strength + '%');
    $('#snapOut').value = strength ? strength + '%' : uiText('Свободно');
    $('#pulseLengths').disabled = !strength;
    const length = $('#pulseLengths').checked;
    $('#snapTip').textContent = !strength
      ? uiText('Сохранить ритм исполнения с точностью до тика. Рисование и пошаговый ввод останутся на сетке.')
      : (length ? uiText('Начало и длина') : uiText('Только начало')) +
        ' · ' +
        (strength === 100 ? uiText('точно по сетке') : uiText('на ') + strength + uiText('% ближе к сетке')) +
        ' ' +
        $('#grid').selectedOptions[0].textContent +
        '.';
  };
  $('#pulseLengths').onchange = quant.oninput;
  quant.oninput();
}
function initMonitor(cfg) {
  monitorSettings = cfg || monitorSettings;
  updateMonitor();
  $('#pulse').onclick = (e) =>
    e.altKey
      ? monitorPanel()
      : setMonitor({ ...monitorSettings, enabled: !monitorSettings.enabled }).catch(fail);
  for (const id of ['#pulse', '#record'])
    $(id).oncontextmenu = (e) => {
      e.preventDefault();
      monitorPanel();
    };
}
function cuePosition(left) {
  leadUntil = left ? atTime + left / 48 : 0;
  if (left && armed) captureFrom = takeStarted = leadUntil;
  if (left) atTime = leadUntil;
  $('.readout').classList.toggle('counting', left > 0);
}
function displayLead(now) {
  const remaining = Math.max(0, leadUntil - now);
  const beats = Math.ceil((remaining * tempoClock().segment(at).bpm) / 60000);
  $('#position').textContent = uiText('Отсчёт ') + Math.max(1, beats);
  $('#clock').textContent = '−' + fmt(remaining / 1000) + uiText(' с');
}
// Anchor one take to the monotonic performance clock. This keeps intervals
// between attacks independent of UI refresh and RPC timing. Re-anchor on seek.
function takeTick(now) {
  if (!armed || takeOrigin == null) return estimated();
  const c = tempoClock();
  let time = c.seconds(takeOrigin) + Math.max(0, now - takeStarted) / 1000;
  if (p.loop_on && time >= c.seconds(p.loop_end)) {
    const start = c.seconds(p.loop_start);
    time = start + mod(time - start, c.seconds(p.loop_end) - start);
  }
  return clamp(c.tick(time), 0, tickTotal() - 1);
}
function recordTime(tick, now = performance.now()) {
  const c = tempoClock();
  const shift = monitorSettings.latency_ms / 1000;
  let time = c.seconds(tick) - shift;
  if (p.loop_on && tick >= p.loop_start) {
    const from = c.seconds(p.loop_start),
      to = c.seconds(p.loop_end);
    if (time >= to || (time < from && now - takeStarted > Math.max(0, shift) * 1000 + 5))
      time = from + mod(time - from, to - from);
    time = Math.max(from, time);
  }
  let corrected = c.tick(time);
  if (takeOrigin != null && now - takeStarted < Math.max(0, shift) * 1000 + 5)
    corrected = Math.max(corrected, takeOrigin);
  return clamp(corrected, 0, tickTotal() - 1);
}
// With a running tempo map a sustained note can cross a new segment and
// the loop seam. Unwrap time for pitch interpolation before cutting the note.
function playedTicks(info, elapsed) {
  const c = tempoClock(),
    start = info.recordAt ?? info.at;
  const seconds = c.seconds(start) + Math.max(0, elapsed) / 1000;
  if (!p.loop_on || seconds < c.seconds(p.loop_end)) return c.tick(seconds) - start;
  const left = c.seconds(p.loop_start),
    right = c.seconds(p.loop_end),
    time = seconds - right;
  return (
    p.loop_end -
    start +
    Math.floor(time / (right - left)) * (p.loop_end - p.loop_start) +
    c.tick(left + mod(time, right - left)) -
    p.loop_start
  );
}
function curveSlice(points, a, b) {
  if (!points?.length || b <= a) return undefined;
  const value = (t) => {
    let at = 0,
      cents = 0;
    for (const node of points) {
      if (node.at > t) return cents + ((node.cents - cents) * (t - at)) / (node.at - at);
      at = node.at;
      cents = node.cents;
    }
    return cents;
  };
  const out = [{ at: 0, cents: value(clamp(a, 0, 1)) }];
  for (const node of points)
    if (node.at > a && node.at < b) out.push({ at: (node.at - a) / (b - a), cents: node.cents });
  out.push({ at: 1, cents: value(clamp(b, 0, 1)) });
  return out;
}
function recordParts(info, final, elapsed = performance.now() - info.time) {
  const origin = info.recordAt ?? info.at,
    end = p.loop_on ? p.loop_end : tickTotal();
  const raw = playedTicks(info, elapsed);
  const weight = (monitorSettings.snap_percent ?? 100) / 100;
  const lengthWeight = monitorSettings.snap_lengths !== false ? weight : 0;
  const aimed = Math.max(grid(), snap(raw));
  const quantized = final ? Math.max(1, Math.round(raw + (aimed - raw) * lengthWeight)) : Math.max(1, raw);
  let start = Math.round(origin + (snap(origin) - origin) * weight);
  if (p.loop_on && origin >= p.loop_start) start = Math.max(p.loop_start, start);
  if (start >= end) start = p.loop_on ? p.loop_start : Math.max(0, end - noteLen());
  const cap = p.loop_on ? end - Math.min(start, p.loop_start) : end - start;
  // A note held across several passes represents one sustained pitch in a loop.
  const length = Math.min(cap, quantized);
  if (length <= 0) return [];
  const first = Math.min(end - start, length),
    bend = final ? wheelCurve(info, elapsed) : undefined;
  const note = (start, duration, curve, lo, hi) => ({
    step: info.step,
    start,
    duration,
    velocity: info.velocity,
    fine: info.fine || 0,
    bend: curve,
    modulation: final ? recordedControls(info, elapsed, lo, hi) : undefined,
  });
  const split = first / quantized;
  const items = [note(start, first, split === 1 ? bend : curveSlice(bend, 0, split), 0, split)];
  if (length > first)
    items.push(
      note(
        p.loop_start,
        length - first,
        curveSlice(bend, split, length / quantized),
        split,
        length / quantized,
      ),
    );
  return items;
}
