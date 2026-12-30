// Delegate the ruler, keyboard, velocity, automation and overview to roll.js.
// A gesture belongs to the plane where it started, even on pointer capture.
function inkInside(x, y) {
  return x >= KEYS && x < W - 9 && y >= TOP && y < BOTTOM;
}
function inkKeys(e) {
  if (e.ctrlKey || e.metaKey) return false;
  const code = e.code;
  if (code === 'Digit6' && e.altKey && !e.shiftKey) {
    e.preventDefault();
    if (!e.repeat) inkExact();
    return true;
  }
  if (code === 'Digit6' && !keysOpen && !e.altKey && !e.shiftKey) {
    e.preventDefault();
    if (!e.repeat) toggleContinuum();
    return true;
  }
  if (!ink.active || !ink.axis || drag) return false;
  if (code === 'Escape') {
    e.preventDefault();
    chooseDepth('');
    return true;
  }
  if (code === 'Delete' || code === 'Backspace') {
    e.preventDefault();
    if (!e.repeat) inkReset([...selected]);
    return true;
  }
  if (code === 'KeyH' && !e.shiftKey && !e.altKey && !keysOpen) {
    e.preventDefault();
    if (!e.repeat) bendPanel(ink.axis);
    return true;
  }
  if (code.startsWith('Arrow')) {
    e.preventDefault();
    const dir = code === 'ArrowUp' || code === 'ArrowRight' ? 1 : -1;
    if (code === 'ArrowLeft' || code === 'ArrowRight')
      transport('seek', clamp(estimated() + dir * noteLen(), 0, tickTotal() - 1));
    else if (selected.size) {
      const amount = dir * (e.altKey ? 0.1 : e.shiftKey ? 8 : ink.zStep || 1);
      const notes = selNotes().map((n) => {
        const values = n.modulation?.[ink.axis];
        const src = values?.length ? values : [{ at: 0, value: neutralValue(ink.axis) }];
        const line = src.map((b) => ({ ...b, value: clamp(inkRound(b.value + amount), 0, 127) }));
        return { ...n, modulation: { ...n.modulation, [ink.axis]: line } };
      });
      revise(notes, depthLabels[ink.axis]);
    } else inkZoomBy('Z', dir === 1 ? 0.9 : 1.1);
    return true;
  }
  return false;
}
function inkHover(e, x, y) {
  if (!inkInside(x, y) || intervalGuide.listen || tool === 'contour') {
    if (ink.hover) {
      ink.hover = null;
      paint();
    }
    return false;
  }
  const pick = inkHits(x, y)[0];
  const pos =
    pick ||
    inkProjected(inkTick(tickAt(x), ink.time && !e.altKey), inkPitchAt(inkCents(y), ink.pitch, e.altKey), 0);
  ink.hover = pos;
  hoverStep = nearestRow(pos.cents);
  if (intervalGuide.open) updateIntervalInfo(pos.bx, pos.by);
  const z = ink.axis;
  roll.style.cursor =
    tool === 'hand'
      ? 'grab'
      : tool === 'erase'
        ? 'cell'
        : tool === 'select' || e.shiftKey
          ? pick
            ? !z && noteEdge(pick.n, x)
              ? 'ew-resize'
              : z
                ? 'pointer'
                : 'move'
            : 'crosshair'
          : z
            ? pick || ink.scope !== 'one'
              ? 'ns-resize'
              : 'default'
            : 'crosshair';
  $('#hover').textContent =
    (z && pick ? depthLabels[z] + ' · ' + inkValueText(z, pos.z) + '  ·  ' : '') +
    pitchReadout(hoverStep, pos.cents - stepCents(hoverStep), '  ·  ' + timeAt(pos.tick));
  paint();
  return true;
}
function inkDown(e) {
  const { x, y } = point(e);
  if (
    !inkInside(x, y) ||
    (tool === 'contour' && !e.shiftKey && e.button === 0) ||
    (intervalGuide.open && intervalGuide.listen && e.button === 0)
  )
    return false;
  if (ink.tween) {
    inkStopTilt();
    draw();
  }
  e.preventDefault();
  roll.focus();
  roll.setPointerCapture(e.pointerId);
  const hits = inkHits(x, y),
    hit = hits[0],
    n = hit?.n;
  const d = (drag = {
    ink: true,
    initial: new Set(selected),
    x0: x,
    y0: y,
    x,
    y,
    kind: 'none',
    n,
    hits,
    snapTime: ink.time && !e.altKey,
    track: trackID,
    rev: revision,
    pointerId: e.pointerId,
    start: inkTick(tickAt(x), false),
    add: e.shiftKey,
    copy: e.altKey,
  });
  if (e.button === 1 || tool === 'hand') {
    d.kind = 'inkPan';
    d.left = scrollXTick;
    d.center = ink.center;
    ink.hover = null;
    roll.style.cursor = 'grabbing';
    return true;
  }
  if (tool === 'erase' || e.button === 2) {
    if (ink.axis) {
      if ((!n && ink.scope === 'one') || (!selected.size && ink.scope === 'selected')) return true;
      d.kind = 'depth';
      d.rub = true;
      d.axis = ink.axis;
      d.ids = ink.scope === 'one' ? new Set([n.id]) : ink.scope === 'selected' ? new Set(selected) : null;
      d.start = inkTick(hit?.tick ?? tickAt(x), d.snapTime);
      if (ink.scope === 'one') d.start = clamp(d.start, n.start, n.start + n.duration);
      d.z0 = neutralValue(d.axis);
      d.cents = hit?.cents ?? inkCents(y);
      d.path = [[d.start, d.z0]];
      d.line = true;
      d.ordered = d.path;
      return true;
    }
    d.kind = 'eraseInk';
    d.erased = new Set();
    if (n) d.erased.add(n.id);
    paint();
    return true;
  }
  if (!ink.axis && n && (e.ctrlKey || e.metaKey)) {
    d.kind = 'splitInk';
    d.start = inkTick(hit.tick, d.snapTime);
    return true;
  }
  if (e.shiftKey || tool === 'select') {
    if (!n) {
      d.kind = 'inkBox';
      if (!e.shiftKey) select([]);
      return true;
    }
    if (e.shiftKey) {
      d.kind = 'pickInk';
      return true;
    }
    if (!selected.has(n.id)) select([n.id]);
    d.ns = selNotes();
    if (ink.axis) {
      d.kind = 'pickInk';
      return true;
    }
    d.edge = noteEdge(n, x);
    d.kind = d.edge ? 'stretch' : 'translate';
    d.fixed = e.altKey;
    d.copy = e.altKey && !d.edge;
    d.minStart = Math.min(...d.ns.map((v) => v.start));
    d.maxEnd = Math.max(...d.ns.map((v) => v.start + v.duration));
    d.minLength = Math.min(...d.ns.map((v) => v.duration));
    d.anchor = hit.cents;
    d.tone = inkCents(y);
    return true;
  }
  if (ink.axis) {
    if (ink.scope === 'one' && !n) {
      select([]);
      return true;
    }
    if (ink.scope === 'selected' && !selected.size) {
      if (n) select([n.id]);
      else {
        toast(uiText('Сначала выделите мазки'));
        return true;
      }
    }
    d.ids = ink.scope === 'one' ? new Set([n.id]) : ink.scope === 'selected' ? new Set(selected) : null;
    if (ink.scope === 'one') select([n.id]);
    d.kind = 'depth';
    d.axis = ink.axis;
    const pos = hit && (!d.ids || d.ids.has(n.id)) ? hit : null;
    d.start = inkTick(pos?.tick ?? tickAt(x), d.snapTime);
    if (ink.scope === 'one') d.start = clamp(d.start, n.start, n.start + n.duration);
    const anchor =
      pos?.n ||
      notesBetween(current(), d.start, d.start).find(
        (v) => (!d.ids || d.ids.has(v.id)) && v.start <= d.start && v.start + v.duration > d.start,
      );
    d.cents = anchor ? inkAt(anchor, clamp((d.start - anchor.start) / anchor.duration, 0, 1)) : inkCents(y);
    d.z0 = anchor
      ? inkZAt(anchor, clamp((d.start - anchor.start) / anchor.duration, 0, 1))
      : neutralValue(ink.axis);
    d.path = [[d.start, inkZValue(d.z0, e.altKey)]];
    d.ordered = d.path;
    ink.hover = inkProjected(d.start, d.cents, d.z0);
    paint();
    return true;
  }
  if (ink.nib === 'cut' || ink.nib === 'shape') {
    if (!n) {
      toast(uiText('Начните на линии мазка'));
      return true;
    }
    select([n.id]);
    d.start = hit.tick;
    if (ink.nib === 'cut') {
      d.kind = 'cut';
      d.from = d.to = inkTick(d.start, d.snapTime);
      return true;
    }
    d.kind = 'reshape';
  } else d.kind = 'stroke';
  d.line = ink.nib === 'line';
  const c = inkPitchAt(inkCents(y), ink.pitch, e.altKey);
  d.path = [[d.start, c]];
  d.velocity =
    e.pointerType === 'pen' && e.pressure > 0 ? clamp(Math.round(42 + 85 * e.pressure), 1, 127) : 96;
  if (ink.pressure && e.pointerType === 'pen' && d.kind === 'stroke') {
    d.velocity = 105;
    d.pen = { path: [[d.start, inkRound(127 * clamp(e.pressure, 0, 1))]] };
  }
  ink.hover = inkProjected(d.start, c, 0);
  if (!n) inkMonitor(d, c);
  paint();
  return true;
}
function inkMonitor(d, c) {
  if (!ink.monitor || playing || window.LADA_AUDIO || armed) return;
  const now = performance.now();
  if (d.voice && (window.LADA_VST || Math.abs(c - d.reference) < 1199) && now - d.onset < 27000) {
    if (now - d.lastSound >= 16) {
      d.lastSound = now;
      if (window.LADA_VST) rpc('brush', { cents: c }).catch(fail);
      else rpc('glides', { values: [[d.voice, c - d.reference, 0, 64]] }).catch(fail);
    }
    return;
  }
  if (d.voice) inkOff(d);
  const step = nearestRow(c),
    fine = c - stepCents(step);
  d.voice = 8999;
  d.reference = c;
  d.lastSound = d.onset = now;
  preview(step, {
    token: d.voice,
    seconds: 30,
    velocity: d.velocity,
    fine: clamp(fine, -100, 100),
    wheel: fine - clamp(fine, -100, 100),
  });
}
function inkOff(d) {
  if (d.voice) rpc('off', { token: d.voice }).catch(fail);
  d.voice = null;
}
function inkBrushSample(e, d, x, y) {
  let t = inkTick(tickAt(clamp(x, KEYS, KEYS + viewWidth())), false);
  if (d.kind === 'reshape') t = clamp(t, d.n.start, d.n.start + d.n.duration);
  const c = inkPitchAt(inkCents(y), ink.pitch, e.altKey);
  inkAppend(d, [t, c]);
  inkPenPressure(d, e, t);
  ink.hover = inkProjected(t, c, 0);
}
function inkMarqueeInside(l, r, left, right, top, bottom) {
  let lo = 0,
    hi = 1;
  for (const [a, b, min, max] of [
    [l.x, r.x, left, right],
    [l.y, r.y, top, bottom],
  ]) {
    if (a === b) {
      if (a < min || a > max) return false;
      continue;
    }
    const start = (min - a) / (b - a),
      end = (max - a) / (b - a);
    lo = Math.max(lo, Math.min(start, end));
    hi = Math.min(hi, Math.max(start, end));
    if (lo > hi) return false;
  }
  return true;
}
// Continue painting across a screen boundary after a short dwell. This does
// not change the fixed start time or re-use old screen coordinates as ticks.
function inkEdgeScroll(d, e) {
  d.modifiers = { altKey: e.altKey, shiftKey: e.shiftKey };
  if (d.scrollFrame || d.kind !== 'stroke' || d.line) return;
  function followEdge(now) {
    d.scrollFrame = 0;
    if (drag !== d) return;
    const speed = d.x > KEYS + viewWidth() - 8 ? 1 : d.x < KEYS + 8 ? -1 : 0;
    if (!speed || (speed === 1 && scrollXTick + span >= tickTotal()) || (speed === -1 && scrollXTick <= 0)) {
      d.edgeTime = 0;
      return;
    }
    if (!d.edgeTime) {
      d.edgeTime = now;
      d.lastFrame = now;
    }
    if (now - d.edgeTime >= 170) {
      scrollXTick += (speed * Math.min(45, now - d.lastFrame) * span) / 2300;
      geometry();
      inkBrushSample(d.modifiers, d, clamp(d.x, KEYS, KEYS + viewWidth()), d.y);
      paint();
    }
    d.lastFrame = now;
    d.scrollFrame = requestAnimationFrame(followEdge);
  }
  d.scrollFrame = requestAnimationFrame(followEdge);
}

function inkMove(e) {
  const d = drag;
  if (d.pointerId !== e.pointerId) return;
  const { x, y } = point(e);
  d.x = x;
  d.y = y;
  d.moved ||= Math.abs(x - d.x0) + Math.abs(y - d.y0) > 3;
  if (!d.moved) return;
  if (d.kind === 'inkPan') {
    scrollXTick = d.left - ((x - d.x0) * span) / viewWidth();
    ink.center = d.center + ((y - d.y0) * ink.range) / inkH();
    geometry();
  } else if (d.kind === 'inkBox') {
    const a = Math.min(x, d.x0),
      b = Math.max(x, d.x0),
      top = Math.min(y, d.y0),
      bottom = Math.max(y, d.y0);
    const ids = d.add ? new Set(d.initial) : new Set();
    for (const { n, path } of ink.shapes) {
      for (let j = 1; j < path.length; j++) {
        const l = path[j - 1],
          r = path[j];
        if (inkMarqueeInside(l, r, a, b, top, bottom)) {
          ids.add(n.id);
          break;
        }
      }
    }
    select(ids);
  } else if (d.erased) {
    const hit = inkHits(x, y)[0];
    if (hit) d.erased.add(hit.n.id);
  } else if (d.kind === 'cut') {
    d.to = clamp(inkTick(tickAt(x), d.snapTime), d.n.start, d.n.start + d.n.duration);
    d.from = clamp(d.from, d.n.start, d.n.start + d.n.duration);
  } else if (d.kind === 'stroke' || d.kind === 'reshape') {
    for (const sample of e.getCoalescedEvents?.() || []) {
      const pt = point(sample);
      inkBrushSample(sample, d, pt.x, pt.y);
    }
    inkBrushSample(e, d, x, y);
    inkEdgeScroll(d, e);
    const { cents, tick } = ink.hover;
    inkMonitor(d, cents);
    const step = nearestRow(cents);
    showRollHint(
      x,
      y,
      fmt(toHz(0, cents), 2) + uiText(' Гц') + '   ' + signed(fmt(cents - stepCents(step), 2)) + ' ¢',
      timeAt(tick),
    );
  } else if (d.kind === 'depth') {
    const step = Math.abs(x - d.x0) < 3 ? 0 : Math.round(((x - d.x0) * span) / viewWidth());
    let t = inkTick(d.start + step, false);
    if (ink.scope === 'one') t = clamp(t, d.n.start, d.n.start + d.n.duration);
    const val = d.rub
      ? d.z0
      : inkZValue(d.z0 - (((y - d.y0) * 127) / Math.max(1, inkDY())) * (e.shiftKey ? 0.15 : 1), e.altKey);
    inkAppend(d, [t, val]);
    d.ordered = inkOrdered(d.path);
    const c =
      d.n && t >= d.n.start && t <= d.n.start + d.n.duration
        ? inkAt(d.n, (t - d.n.start) / d.n.duration)
        : d.cents;
    ink.hover = inkProjected(t, c, val);
    showRollHint(x, y, depthLabels[d.axis] + '   ' + inkValueText(d.axis, val), timeAt(t));
  } else if (d.kind === 'stretch') {
    const base = d.n.start + (d.edge === 'end' ? d.n.duration : 0);
    const move = inkTick(base + tickAt(x) - tickAt(d.x0), d.snapTime) - base;
    const l = d.edge === 'start' ? clamp(move, -d.minStart, d.minLength - 1) : 0;
    const r = d.edge === 'end' ? clamp(move, 1 - d.minLength, tickTotal() - d.maxEnd) : 0;
    d.draft = d.ns.map((n) => resizedNote(n, l, r, d.fixed));
    showRollHint(x, y, tickText(d.n.duration + r - l));
  } else if (d.kind === 'translate') {
    const dt = inkTick(d.n.start + tickAt(x) - tickAt(d.x0), d.snapTime) - d.n.start;
    const dc = inkPitchAt(d.anchor + inkCents(y) - d.tone, ink.pitch, e.altKey) - d.anchor;
    d.delta = clamp(dt, -d.minStart, tickTotal() - d.maxEnd);
    d.cents = dc;
    d.draft = d.ns.map((n) => ({ ...n, start: n.start + d.delta, fine: n.fine + dc }));
    showRollHint(x, y, signed(fmt(dc, 2)) + ' ¢', timeAt(d.n.start + d.delta));
  }
  paint();
}
function inkPick(d) {
  if (!d.n) return;
  if (d.add) {
    const ids = new Set(d.initial);
    if (!ids.delete(d.n.id)) ids.add(d.n.id);
    select(ids);
    return;
  }
  // Successive taps at a crossing cycle the coincident voices.
  const hits = d.hits.filter((h) => h.dist <= d.hits[0].dist + 1.25).sort((a, b) => a.n.id - b.n.id);
  const index = hits.findIndex((h) => d.initial.has(h.n.id));
  const n = hits[(index + 1) % hits.length].n;
  select([n.id]);
  if (ink.monitor && !playing) previewMove(n, [n]);
}
function inkCut(d) {
  const n = d.n,
    end = n.start + n.duration;
  if (d.from === d.to) {
    if (d.from > n.start && d.from < end) splitNotes(d.from, [n]);
    return;
  }
  const a = Math.min(d.from, d.to),
    b = Math.max(d.from, d.to);
  const parts = [];
  if (a > n.start) parts.push(resizedNote(n, 0, a - end, true));
  if (b < end) parts.push(resizedNote(n, b - n.start, 0, true));
  if (!parts.length) return remove([n.id]);
  const edits = [{ op: 'revise', track: trackID, notes: [parts[0]] }];
  if (parts.length === 2) edits.push({ op: 'write', track: trackID, notes: [bare(parts[1])] });
  edit(uiText('Вырезать участок'), edits, () =>
    select(parts.length === 2 ? [n.id, p.next_note - 1] : [n.id]),
  );
}
function inkApply(label, edits, ids = [], audition = false) {
  const first = p.next_note,
    track = trackID;
  return edit(label, edits, () => {
    if (track !== trackID) return;
    for (let i = first; i < p.next_note; i++) ids.push(i);
    select(ids);
    if (!matchMedia('(prefers-reduced-motion: reduce)').matches)
      ink.wet = { ids: new Set(ids), start: performance.now() };
    if (audition && ink.monitor && !playing && !armed) {
      const notes = selNotes();
      if (notes.length === 1) previewMove(notes[0], notes);
    }
  });
}
function inkTranslate(d) {
  // Horizontal moves retain sub-tick relative curves, even for imported notes.
  if (Math.abs(d.cents) < 0.00001) {
    if (d.copy) return writeNotes(d.draft);
    return revise(d.draft);
  }
  const edits = d.ns.map((n) => ({
    op: 'stroke',
    track: trackID,
    velocity: n.velocity,
    replace: d.copy ? undefined : n.id,
    modulation: n.modulation,
    blend: !!n.modulation?.blend,
    tolerance: 0,
    points: [...new Map(inkPath(n).map(([t, c]) => [t + d.delta, clamp(c + d.cents, -6000, 4800)]))],
  }));
  inkApply(uiText('Переместить мазки'), edits, d.copy ? [] : d.ns.map((n) => n.id));
}
// A four-second preview of an eight-bar note would compress the gesture
// and make it hard to hear the edited detail. Keep local tempo and include
// a little of the sound before the first changed handle.
function inkAuditionWindow(n, tick) {
  if (noteSeconds(n) <= 2.5) return n;
  const after = window.LADA_VST ? (t, seconds) => t + (seconds * ppq * hostTempo()) / 60 : tempoClock().after;
  const end = n.start + n.duration;
  const from = clamp(Math.floor(after(tick, -0.35)), n.start, end - 1);
  const to = clamp(Math.ceil(after(from, 2.5)), from + 1, end);
  return resizedNote(n, from - n.start, to - end, true);
}
function finishInk(e, cancel) {
  const d = drag;
  if (
    !cancel &&
    e &&
    (d.x !== e.clientX - roll.getBoundingClientRect().left ||
      d.y !== e.clientY - roll.getBoundingClientRect().top)
  )
    inkMove(e);
  drag = null;
  if (d.scrollFrame) cancelAnimationFrame(d.scrollFrame);
  inkOff(d);
  ink.hover = null;
  $('#hint').hidden = true;
  $('#hover').textContent = '';
  roll.style.cursor = tool === 'hand' ? 'grab' : 'crosshair';
  paint();
  if (cancel || d.track !== trackID || d.rev !== revision) {
    if (d.track === trackID) select(d.initial);
    return;
  }
  if (d.kind === 'eraseInk') return remove([...d.erased]);
  if (d.kind === 'cut') return inkCut(d);
  if (d.kind === 'splitInk') return splitNotes(d.start, [d.n]);
  if (d.kind === 'depth') {
    if (d.rub && (!d.moved || d.path.length === 1)) {
      // Only a direct tap on a single stroke clears a whole lane. A slice
      // eraser changes just this moment, just like placing a neutral handle.
      if (d.ids && ink.scope === 'one') return inkReset([...d.ids]);
      return edit(depthLabels[d.axis], [
        {
          op: 'depth',
          track: trackID,
          ids: d.ids ? [...d.ids] : undefined,
          axis: d.axis,
          points: [[d.start, d.z0]],
        },
      ]);
    }
    if (!d.moved) return inkPick(d);
    const points = inkReduce(inkEdges(d.ordered, d.snapTime), 0.25, 56);
    const ids = d.ids ? [...d.ids] : undefined;
    return edit(depthLabels[d.axis], [{ op: 'depth', track: trackID, ids, axis: d.axis, points }], () => {
      if (ink.monitor && !playing && !armed && d.ids?.size === 1 && d.track === trackID) {
        const note = current().notes.find((n) => d.ids.has(n.id));
        if (note) {
          const short = inkAuditionWindow(note, points[0][0]);
          previewMove(short, [short]);
        }
      }
    });
  }
  if (!d.moved && d.n) return inkPick(d);
  if (d.kind === 'stretch' && d.draft) return revise(d.draft);
  if (d.kind === 'translate' && d.draft) return inkTranslate(d);
  if (d.kind === 'stroke' || d.kind === 'reshape') {
    const n = d.kind === 'reshape' ? d.n : null;
    const op = inkOperation(n, inkPitchPath(d));
    if (!n) op.velocity = d.velocity;
    const level = inkPenCurve(d);
    if (!n && level) op.modulation = { level };
    return inkApply(n ? uiText('Правка мазка') : uiText('Новый мазок'), [op], n ? [n.id] : [], !d.moved);
  }
}
