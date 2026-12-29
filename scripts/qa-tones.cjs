// Deterministic isolated calibration tones. Two harmonics and an attack,
// decay and release at three levels, resampled from 24 kHz by the editor.
module.exports = function qaTones(roots = [110, 220, 440, 880, 1760]) {
  const rate = 24000;
  const frames = Math.floor(rate * 1.25);
  const output = Buffer.alloc(44 + 2 * frames * roots.length);
  output.write('RIFF', 0);
  output.writeUInt32LE(output.length - 8, 4);
  output.write('WAVEfmt ', 8);
  output.writeUInt32LE(16, 16);
  output.writeUInt16LE(1, 20);
  output.writeUInt16LE(1, 22);
  output.writeUInt32LE(rate, 24);
  output.writeUInt32LE(2 * rate, 28);
  output.writeUInt16LE(2, 32);
  output.writeUInt16LE(16, 34);
  output.write('data', 36);
  output.writeUInt32LE(output.length - 44, 40);
  roots.forEach((f, i) => {
    const level = [17800, 12800, 9500][i % 3];
    for (let k = 0; k < rate; k++) {
      const t = k / rate,
        a = 2 * Math.PI * f * t;
      const x =
        (Math.sin(a) + 0.21 * Math.sin(2 * a) + 0.14 * Math.sin(3 * a)) *
        Math.min(1, t * 18, (1 - t) * 4) *
        Math.exp(-1.3 * t);
      output.writeInt16LE(Math.round(level * x), 44 + 2 * (frames * i + k));
    }
  });
  return output;
};
