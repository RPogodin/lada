// Internally share the pitch editor's relative coordinates. Conversions
// here keep MIDI's neutral slide at 64 and pressure at zero.
const touchNames = ['pressure', 'slide'];
const depthNames = ['level','low','high','compress','drive',...touchNames,'pan'];
const controlMax = axis => axis==='level' ? 127*127/80 : 127;
const neutralValue = (name) => name==='level' ? 127 : ['slide','low','high','pan'].includes(name) ? 64 : 0;
const relativeCurve = (points, name) =>
  (points || []).map((b) => ({ at: b.at, cents: b.value - neutralValue(name) }));
const absoluteCurve = (points, name) =>
  (points || []).map((b) => ({ at: b.at, value: clamp(b.cents + neutralValue(name), 0, controlMax(name)) }));
function mapControls(modulation, transform) {
  if (!modulation) return;
  const result = {};
  if (modulation.fx) result.fx={...modulation.fx};
  if (modulation.blend) result.blend=true;
  for (const axis of depthNames) {
    if (!modulation[axis]?.length) continue;
    const curve = transform(relativeCurve(modulation[axis], axis));
    if (curve?.length) result[axis] = absoluteCurve(curve, axis);
  }
  return Object.keys(result).length ? result : undefined;
}
function auditionControls(n, modulation = n?.modulation) {
  return mapControls(modulation, (line) => auditionCurve(n, line));
}
function recordedControls(info, elapsed, from = 0, to = 1) {
  if (!info.touchMoves) return;
  const result = {};
  for (const [i, axis] of touchNames.entries()) {
    const raw = wheelCurve(info, elapsed, info.touchMoves[i]);
    if (raw?.length)
      result[axis] = absoluteCurve(from === 0 && to === 1 ? raw : curveSlice(raw, from, to), axis);
  }
  return Object.keys(result).length ? result : undefined;
}
const midiTouch = Array.from({ length: 16 }, () => [0, 64]);
function combinedTouch(channel) {
  const local = midiTouch[channel],
    manager = managerChannel();
  if (manager < 0 || manager === channel) return [...local];
  const global = midiTouch[manager];
  return [Math.min(127, local[0] + global[0]), clamp(local[1] + global[1] - 64, 0, 127)];
}
function pushGlides() {
  if (!pendingWheels) {
    pendingWheels = true;
    setTimeout(sendGlides, 5);
  }
}
function changeTouch(channel, index, value, now = performance.now()) {
  if (midiTouch[channel][index] === value) return;
  midiTouch[channel][index] = value;
  const master = managerChannel();
  for (const entry of held.values()) {
    if (entry.channel === undefined || entry.released || (entry.channel !== channel && channel !== master))
      continue;
    const merged = combinedTouch(entry.channel);
    if (merged[index] === entry.touch[index]) continue;
    entry.touch = merged;
    if (entry.entry || entry.record)
      recordWheel(
        entry,
        merged[index] - (index ? 64 : 0),
        entry.touchMoves[index],
        Math.max(0, now - entry.time),
      );
    pushGlides();
  }
}
function resetTouch(channel, now = performance.now()) {
  changeTouch(channel, 0, 0, now);
  changeTouch(channel, 1, 64, now);
}
