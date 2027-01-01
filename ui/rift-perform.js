'use strict';
// A separate monitor voice follows the hand. A performance becomes part
// of the sound only on Keep. No score, MIDI or host automation is written
// while exploring the surface.
function riftPerformer(ctx, stage, keyboard, session, read, keep) {
  const panel = $('#riftDesk'),
    surface = $('#riftStage'),
    toggle = $('#riftTry');
  const readout = $('#riftReadout'),
    listen = $('#riftReplay'),
    apply = $('#riftKeep');
  const dots = [...surface.querySelectorAll('.riftPoint')];
  let active = false,
    capture,
    candidate,
    generation = 0,
    key,
    timer,
    replaying = false,
    pending = false;
  const connected = () => panel.isConnected && dialog.open;
  const say = (message) => {
    readout.textContent = message;
  };
  function help() {
    const message = candidate
      ? lab('New path', 'Новый путь') + ' · ' + Math.round(riftMs(candidate)) + lab(' ms', ' мс')
      : lab(
          'Hold and drag to play. Release to try the path.',
          'Ведите по холсту. Отпустите, чтобы проверить путь.',
        );
    say(message);
    listen.disabled = apply.disabled = !candidate || pending;
    listen.classList.toggle('on', replaying);
    listen.setAttribute('aria-pressed', String(replaying));
  }
  function stop() {
    clearTimeout(timer);
    if (key !== undefined) {
      const k = key;
      key = undefined;
      const task = ctx.device ? rpc('pad', { key: k, velocity: 0 }) : rpc('waveKeyUp', { pad: true });
      task.catch((e) => {
        if (connected()) fail(e);
      });
    }
    replaying = false;
    listen.classList.remove('on');
    listen.setAttribute('aria-pressed', 'false');
  }
  function monitor(patch, point = null) {
    session.stop();
    stop();
    const step = keyboard.previewStep();
    key = ctx.device ? synthMidiKey(step) : step;
    const id = generation;
    const play = ctx.device
      ? rpc('pad', point ? { key, velocity: 0.84, point } : { key, preview: patch })
      : rpc('waveKey', {
          pad: true,
          track: ctx.t.id,
          revision: ctx.rev,
          step,
          velocity: 107,
          rift: point ? { ...patch, path: Array(5).fill(point) } : patch,
        });
    play.catch((err) => {
      if (generation === id && connected()) {
        end(true);
        stop();
        fail(err);
      }
    });
  }
  function position(point) {
    const patch = read();
    const move = ctx.device
      ? rpc('pad', { point })
      : rpc('waveSweep', { revision: ctx.rev, pad: true, rift: { ...patch, path: Array(5).fill(point) } });
    const id = generation;
    move.catch((err) => {
      if (generation === id && connected()) {
        end(true);
        fail(err);
      }
    });
  }
  function add(e) {
    const v = capture,
      at = clamp(Math.round(performance.now() - v.start), 1, 30000);
    const [x, y] = stage.point(e);
    const prev = v.take.at(-1);
    if (prev[0] === at) {
      v.take[v.take.length - 1] = [at, x, y];
      return;
    }
    if (v.take.length >= 1022) v.take = v.take.filter((_, i) => !(i % 2));
    // A held pointer emits no events. Preserve the still part, then move.
    if (at - prev[0] > 80) v.take.push([at - 16, prev[1], prev[2]]);
    v.take.push([at, x, y]);
    v.last = [x, y];
    v.travel += Math.hypot(x - prev[1], y - prev[2]);
    stage.path(null, v.take);
    if (at > v.sent + 15) {
      position(v.last);
      v.sent = at;
    }
    if (at > v.label + 48) {
      say(Math.min(2942, at) + lab(' ms', ' мс'));
      v.label = at;
    }
  }
  async function end(cancel) {
    if (!capture) return;
    const v = capture;
    capture = null;
    stop();
    if (surface.hasPointerCapture(v.pointer)) surface.releasePointerCapture(v.pointer);
    panel.classList.remove('playingPad');
    const id = ++generation;
    if (cancel || v.take.length < 2 || (v.travel < 1 && v.take.at(-1)[0] < 140)) {
      stage.path(candidate);
      help();
      return;
    }
    pending = true;
    help();
    try {
      const result = await rpc('riftGesture', { patch: read(), stroke: v.take });
      if (generation !== id || !active || !connected()) return;
      candidate = result;
      stage.path(candidate);
    } catch (err) {
      if (generation === id && connected()) {
        stage.path(candidate);
        fail(err);
      }
    } finally {
      if (generation === id) {
        pending = false;
        help();
      }
    }
  }
  function mode(on) {
    if (active === on) return;
    if (on) stage.cancel();
    end(true);
    active = on;
    stop();
    ++generation;
    pending = false;
    candidate = null;
    stage.path(null);
    panel.classList.toggle('performing', active);
    toggle.setAttribute('aria-pressed', String(active));
    const label = active ? lab('Draw', 'Рисовать') : lab('Play pad', 'Играть');
    toggle.querySelector('span').textContent = label;
    toggle.title = active
      ? lab('Return to drawing and discard this take · Esc', 'Вернуться к рисунку и сбросить пробу · Esc')
      : lab('Play with the pointer without changing the sound', 'Сыграть мышью без изменения настроек звука');
    for (const node of [readout, listen, apply]) node.hidden = !on;
    for (const node of [$('#riftHelp'), $('#riftFit'), $('#riftReverse')]) node.hidden = on;
    for (const dot of dots) dot.inert = on;
    surface.setAttribute(
      'aria-label',
      active
        ? lab(
            'Play surface. Hold and drag, then keep or discard the path.',
            'Игровое поле. Ведите мышью, затем сохраните или сбросьте путь.',
          )
        : drawLabel,
    );
    help();
  }
  const drawLabel = surface.getAttribute('aria-label');
  toggle.onclick = () => mode(!active);
  const event = (type, handler) =>
    surface.addEventListener(
      type,
      (e) => {
        if (!active) return;
        e.stopImmediatePropagation();
        if (e.cancelable) e.preventDefault();
        handler(e);
      },
      true,
    );
  event('pointerdown', (e) => {
    if (capture || e.button !== 0) return;
    const point = stage.point(e);
    ++generation;
    pending = false;
    capture = {
      pointer: e.pointerId,
      start: performance.now(),
      take: [[0, ...point]],
      last: point,
      sent: 0,
      label: 0,
      travel: 0,
    };
    panel.classList.add('playingPad');
    surface.focus({ preventScroll: true });
    surface.setPointerCapture(e.pointerId);
    stage.path(null, capture.take);
    monitor(read(), point);
    timer = setTimeout(() => end(false), 29000);
    listen.disabled = apply.disabled = true;
    say(lab('Playing', 'Играю'));
  });
  event('pointermove', (e) => {
    if (capture?.pointer === e.pointerId) add(e);
  });
  event('pointerup', (e) => {
    if (capture?.pointer === e.pointerId) {
      add(e);
      end(false);
    }
  });
  for (const name of ['pointercancel', 'lostpointercapture'])
    event(name, (e) => {
      if (capture?.pointer === e.pointerId) end(true);
    });
  event('dblclick', () => {});
  function escape(e) {
    if (!active || e.key !== 'Escape') return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (capture) end(true);
    else {
      mode(false);
      toggle.focus({ preventScroll: true });
    }
  }
  function blur() {
    end(true);
    stop();
  }
  window.addEventListener('keydown', escape, true);
  window.addEventListener('blur', blur);
  whenPanelCloses(() => {
    window.removeEventListener('keydown', escape, true);
    window.removeEventListener('blur', blur);
    ++generation;
    capture = null;
    stop();
  });
  listen.onclick = () => {
    if (!candidate || pending || capture) return;
    if (replaying) {
      stop();
      help();
      return;
    }
    monitor(candidate);
    replaying = true;
    if (!ctx.device) stage.hit();
    timer = setTimeout(stop, clamp(riftMs(candidate) + 240, 560, 3400));
    help();
  };
  apply.onclick = () => {
    if (!candidate || pending || capture) return;
    const { path, bloom } = candidate;
    mode(false);
    keep({ path, bloom });
  };
  return { exit: () => mode(false) };
}
