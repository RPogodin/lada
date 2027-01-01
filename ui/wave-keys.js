// Listen to the current draft. Transport, recording and DAW MIDI stay separate.
let waveMidi = null;
function synthMidiKey(step) {
  return clamp(69 + step - (p.transpose ?? 0), 0, 127);
}
function waveKeyControls() {
  const scale = p.scale.length && p.scale.length < p.edo;
  return `${scale ? `<button type="button" class="action" id="waveScale" aria-pressed="false" title="${lab('Play only the project scale · S', 'Играть по ступеням лада · S')}">${lab('Scale', 'По ладу')}</button>` : ''}
    <button type="button" class="action" id="waveHold" aria-pressed="false" title="${lab('Latch a chord · H. Press the same key to release it.', 'Удерживать аккорд · H. Повторное нажатие отпустит ноту.')}">${lab('Latch', 'Фиксация')}<span></span></button>`;
}
function waveKeys({ t, notes, rev, rift = false, device = false, onStrike, onLift }, session, initial, draft, onPitch) {
  const panel = $(rift ? '#riftDesk' : '#waveDesk'),
    piano = $('#waveKeys'),
    hold = $('#waveHold'),
    scale = $('#waveScale'),
    auto = $('#labAuto'),
    heldKeys = new Map(),
    pedals = new Set(),
    labels = 'ZXCVBNM,./QWERTYUIOP';
  let low, high, all;
  function setRange(){
    low = device ? Math.max(-69 + p.transpose, -5 * p.edo) : -5 * p.edo;
    high = device ? Math.min(58 + p.transpose, 4 * p.edo) : 4 * p.edo;
    all = Array.from({ length: high - low + 1 }, (_, i) => low + i);
  }
  setRange();
  let limited = false,
    rows = all;
  let manual = null,
    first,
    latch = false,
    pointer = null,
    last,
    timer,
    sent = false;
  const active = () => panel.isConnected && dialog.open;
  // A single short message covers all held keys. Wait for the previous RPC
  // before sending more and never copy an imported wavetable during a drag.
  const continuous = [
    'mix',
    'morph_a',
    'morph_b',
    'sub',
    'noise',
    'fm',
    'drive',
    'cutoff',
    'res',
    'movement',
    'scan',
    'vibrato',
    'drift',
    'sustain',
    'sweep',
    'output',
    'tune',
  ];
  let dirty = false,
    inFlight = false,
    wake,
    lastSent = -Infinity;
  function cancelSweep() {
    clearTimeout(wake);
    wake = null;
    dirty = false;
  }
  async function flush() {
    if (wake || inFlight || !dirty || !active() || !auto.checked || !heldKeys.size || revision !== rev)
      return;
    const wait = 25 - (performance.now() - lastSent);
    if (wait > 1) {
      wake = setTimeout(() => {
        wake = null;
        flush();
      }, wait);
      return;
    }
    const patch = draft();
    const values = Object.fromEntries(continuous.map((k) => [k, patch[k]]));
    values.snap_b = !!patch.snap_b;
    dirty = false;
    inFlight = true;
    lastSent = performance.now();
    try {
      await rpc('waveSweep', rift ? { revision: rev, rift: patch } : { revision: rev, values });
    } catch (e) {
      if (active()) fail(e);
    } finally {
      inFlight = false;
      if (dirty) flush();
    }
  }
  function sweep(key) {
    if(device)return !!heldKeys.size;
    if ((!rift && !continuous.includes(key)) || !auto.checked || !heldKeys.size || revision !== rev) return false;
    dirty = true;
    flush();
    // Latch retriggers on release so a short pluck can be compared again.
    // Physically held notes keep their attack and their original lifetime.
    return !latch;
  }
  function nearest(step) {
    if (!limited || inScale(step)) return step;
    const cents = stepCents(step);
    return rows.reduce((a, b) => (Math.abs(stepCents(b) - cents) < Math.abs(stepCents(a) - cents) ? b : a));
  }
  const selected = () => nearest(clamp(manual ?? initial(), low, high));
  function paint() {
    if (!active()) return;
    const step = selected();
    const voices = [...heldKeys.values()];
    const key = voices.findLast((v) => v.step === step);
    const offset = (key?.fine ?? 0) + (key?.wheel ?? 0);
    onPitch(step, offset);
    const { name, cents } = pitch(step, offset);
    $('#waveNote').textContent = name + (cents ? ' ' + signed(cents) + '¢' : '');
    $('#wavePitch').textContent = fmt(toHz(step, offset), 1) + lab(' Hz', ' Гц');
    for (const button of piano.children) {
      const row = +button.dataset.tone;
      const pressed = voices.some((v) => v.step === row);
      button.classList.toggle('on', row === step);
      button.classList.toggle('pressed', pressed);
      button.tabIndex = row === step ? 0 : -1;
      button.setAttribute('aria-pressed', String(pressed));
    }
    hold.classList.toggle('on', latch);
    hold.setAttribute('aria-pressed', String(latch));
    hold.firstElementChild.textContent = voices.length ? ' · ' + voices.length : '';
  }
  function show(start) {
    if (!active()) return;
    const index = rows.indexOf(selected());
    const count = Math.min(rows.length, labels.length);
    if (
      start === undefined &&
      (first === undefined || index < first || index >= first + count || manual === null)
    )
      start = index;
    if (start !== undefined) {
      const next = clamp(start, 0, rows.length - count);
      if (next !== first) {
        first = next;
        piano.innerHTML = rows
          .slice(first, first + count)
          .map((k, i) => {
            const code = labels[i],
              root = mod(k - p.tonic, p.edo) === 0;
            const title =
              code + (device ? ' · MIDI ' + synthMidiKey(k) : '') + ' · ' + lab('Step ', 'Шаг ') + signed(k) + ' · ' + fmt(toHz(k), 2) + lab(' Hz', ' Гц');
            return `<button type="button" data-tone="${k}" title="${title}" class="${root ? 'root' : p.scale.length && !limited && inScale(k) ? 'inKey' : ''}" aria-label="${title}"><kbd>${code}</kbd><span>${p.edo === 12 && !tune.preset ? pitch(k).name : mod(k, p.edo)}</span></button>`;
          })
          .join('');
      }
    }
    paint();
  }
  function clear(v) {
    clearTimeout(v.timeout);
    heldKeys.delete(v.source);
    if (!device) onLift?.(v.slot);
    if (!heldKeys.size) cancelSweep();
  }
  function up(v) {
    clear(v);
    rpc('waveKeyUp', { slot: v.slot }).catch((e) => {
      if (active()) fail(e);
    });
    paint();
  }
  let gestureTimer;
  function quiet() {
    clearTimeout(gestureTimer);
    gestureTimer = null;
    cancelSweep();
    clearTimeout(timer);
    pointer = null;
    pedals.clear();
    for (const v of heldKeys.values()) clear(v);
    if (sent)
      rpc('waveQuiet').catch((e) => {
        if (active()) fail(e);
      });
    sent = false;
    paint();
  }
  function sound(v) {
    sent = true;
    clearTimeout(v.timeout);
    // Match the audio engine's upper bound even if the browser misses keyup.
    v.timeout = setTimeout(() => {
      up(v);
    }, 30000);
    if (!device) onStrike?.(v.velocity, v.slot);
    rpc('waveKey', {
      slot: v.slot,
      track: t.id,
      id: notes[0]?.id,
      revision: rev,
      step: v.step,
      velocity: v.velocity,
      fine: v.fine,
      wheel: v.wheel,
      touch: v.touch,
      [rift ? 'rift' : 'patch']: draft(),
    }).catch((e) => {
      if (heldKeys.get(v.source) === v) up(v);
      if (active()) fail(e);
    });
  }
  function down(source, step, velocity = 106, channel, fine = 0, wheel = 0) {
    if (!active() || step === undefined || step < low || step > high) return;
    if (revision !== rev) return studioStale();
    session.stop();
    manual = step;
    const match = [...heldKeys.values()].find((v) => v.step === step && v.channel === channel);
    if (match && latch) {
      up(match);
      show();
      return;
    }
    const old = heldKeys.get(source) ?? match;
    if (old) up(old);
    if (heldKeys.size === 8) up(heldKeys.values().next().value);
    let slot = 0;
    for (const v of [...heldKeys.values()].sort((a, b) => a.slot - b.slot)) if (v.slot === slot) slot++;
    const v = { source, step, slot, velocity, channel, fine, wheel };
    if (channel !== undefined) {
      v.bias = wheel - combinedWheel(channel);
      v.wheel = limitedWheel(wheel);
      v.touch = combinedTouch(channel);
    }
    heldKeys.set(source, v);
    show();
    sound(v);
  }
  function release(source) {
    const v = heldKeys.get(source);
    if (!v || latch) return;
    if (v.channel !== undefined && (pedals.has(v.channel) || pedals.has(managerChannel()))) {
      v.deferred = true;
      if (managerChannel() >= 0 && v.channel !== managerChannel()) v.frozen = midiWheel[v.channel];
    } else up(v);
  }
  function tap(step) {
    const source = 'tap:' + step;
    down(source, step);
    const v = heldKeys.get(source);
    if (v && !latch)
      setTimeout(() => {
        if (heldKeys.get(source) === v) up(v);
      }, 420);
  }
  function transpose(delta) {
    const step = nearest(clamp(selected() + delta, low, high));
    const start = first + rows.indexOf(step) - rows.indexOf(selected());
    manual = step;
    show(start);
    if (!heldKeys.size) session.hear(false, false, manual);
  }
  if (scale)
    scale.onclick = () => {
      quiet();
      limited = !limited;
      rows = limited ? all.filter(inScale) : all;
      first = undefined;
      manual = nearest(manual ?? initial());
      scale.classList.toggle('on', limited);
      scale.setAttribute('aria-pressed', String(limited));
      show();
    };
  $('#waveLower').onclick = () => transpose(-p.edo);
  $('#waveHigher').onclick = () => transpose(p.edo);
  hold.onclick = () => {
    latch = !latch;
    if (!latch) quiet();
    else paint();
  };
  piano.onkeydown = (e) => {
    if (!['ArrowLeft', 'ArrowRight'].includes(e.key)) return;
    e.preventDefault();
    const step =
      rows[clamp(rows.indexOf(selected()) + (e.key === 'ArrowRight' ? 1 : -1), 0, rows.length - 1)];
    if (latch) {
      manual = step;
      show();
    } else tap(step);
    piano.querySelector('.on').focus({ preventScroll: true });
  };
  piano.onclick = (e) => {
    const button = e.target.closest('button');
    if (button && e.detail === 0) tap(+button.dataset.tone);
  };
  function drag(e) {
    if (pointer !== e.pointerId) return;
    const k = document.elementFromPoint(e.clientX, e.clientY)?.closest('[data-tone]');
    if (!k || !piano.contains(k) || last === +k.dataset.tone) return;
    if (last !== null) release('mouse:' + last);
    last = +k.dataset.tone;
    down('mouse:' + last, last);
  }
  piano.onpointerdown = (e) => {
    if (e.button !== 0 || pointer !== null || !e.target.closest('button')) return;
    e.preventDefault();
    pointer = e.pointerId;
    last = null;
    piano.setPointerCapture(pointer);
    e.target.closest('button').focus({ preventScroll: true });
    drag(e);
  };
  piano.onpointermove = drag;
  piano.onpointerup =
    piano.onpointercancel =
    piano.onlostpointercapture =
      (e) => {
        if (pointer === e.pointerId) {
          pointer = null;
          release('mouse:' + last);
        }
      };
  const keydown = (e) => {
    if (!active() || e.isComposing || e.metaKey || e.altKey || e.ctrlKey || e.defaultPrevented) return;
    if ($('#waveSaveAs')?.open || e.target.closest('textarea,select,input:not([type=checkbox],[type=range])'))
      return;
    const index = pianoCodes.indexOf(e.code);
    if (
      index < 0 &&
      e.code !== 'KeyH' &&
      !(scale && e.code === 'KeyS') &&
      !(e.key === 'Escape' && heldKeys.size)
    )
      return;
    e.preventDefault();
    if (e.repeat) return;
    if (index >= 0) down(e.code, rows[first + index], e.shiftKey ? 74 : 106);
    else if (e.code === 'KeyS') scale.click();
    else if (e.code === 'KeyH') hold.click();
    else quiet();
  };
  const keyup = (e) => {
    if (pianoCodes.includes(e.code)) release(e.code);
  };
  // roll.js updates the shared wheel and touch state after delivering the
  // raw message. Merge events for 5 ms, then address only these draft slots.
  function glides() {
    gestureTimer = null;
    if (!active() || revision !== rev) return;
    const values = [];
    for (const v of heldKeys.values()) {
      if (v.channel === undefined) continue;
      const wheel = limitedWheel(combinedWheel(v.channel, v.frozen) + v.bias);
      const touch = v.deferred ? v.touch : combinedTouch(v.channel);
      if (wheel === v.wheel && touch[0] === v.touch[0] && touch[1] === v.touch[1]) continue;
      v.wheel = wheel;
      v.touch = touch;
      values.push([v.slot, wheel, ...touch]);
    }
    if (!values.length) return;
    paint();
    rpc('waveGlides', { revision: rev, values }).catch((e) => {
      if (active()) fail(e);
    });
  }
  function midi(channel, type, key, velocity) {
    if (!active() || ($('#waveSaveAs')?.open && type === 9 && velocity)) return;
    if (!gestureTimer && (type === 14 || type === 13 || (type === 11 && [74, 121].includes(key)))) {
      gestureTimer = setTimeout(glides, 5);
    }
    const source = 'midi:' + channel + ':' + key;
    if (type === 8 || (type === 9 && !velocity)) release(source);
    else if (type === 9) {
      let step = midiStep(key),
        fine = 0,
        wheel = combinedWheel(channel);
      if (midiMode === 'hz') {
        const target = (key - 69 + 12 * midiOctave) * 100 + 1200 * Math.log2(440 / p.reference_hz) + wheel;
        step = nearestRow(target);
        fine = clamp(target - stepCents(step), -100, 100);
        wheel = target - stepCents(step) - fine;
      }
      if (step < low || step > high) return;
      if (limited) down(source, nearest(step), velocity, channel);
      else down(source, step, velocity, channel, fine, wheel);
    }
    if (type !== 11) return;
    const all = channel === managerChannel();
    if (key === 64 && velocity >= 64) pedals.add(channel);
    else if ([64, 120, 121, 123].includes(key)) {
      if (all && key !== 64) pedals.clear();
      else pedals.delete(channel);
      for (const v of heldKeys.values()) {
        if (v.channel === undefined) continue;
        if ((key === 120 || key === 123) && (all || v.channel === channel)) up(v);
        else if (v.deferred && !pedals.has(v.channel) && !pedals.has(managerChannel())) up(v);
      }
    }
  }
  waveMidi = midi;
  dialog.addEventListener('keydown', keydown, true);
  window.addEventListener('keyup', keyup);
  window.addEventListener('blur', quiet);
  whenPanelCloses(() => {
    if (waveMidi === midi) waveMidi = null;
    dialog.removeEventListener('keydown', keydown, true);
    window.removeEventListener('keyup', keyup);
    window.removeEventListener('blur', quiet);
    quiet();
  });
  return {
    sweep,
    show,
    resetKeys:(step=null)=>{
      quiet();
      setRange();
      rows=all;
      manual=step === null ? null : clamp(step,low,high);
      first=undefined;
      show();
    },
    quiet,
    step: () => manual,
    previewStep:selected,
    audition: (delay = 85) => {
      cancelSweep();
      clearTimeout(timer);
      if (!heldKeys.size) return session.audition(delay);
      if (auto.checked)
        timer = setTimeout(() => {
          if (active() && auto.checked) for (const v of heldKeys.values()) sound(v);
        }, delay);
    },
  };
}
