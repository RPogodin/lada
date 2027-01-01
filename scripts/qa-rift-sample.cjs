// A synthetic glass tap, independent of any factory scene or external file.
module.exports = (dir) => {
  const rate = 24000;
  const frames = rate / 2;
  const data = Buffer.alloc(44 + frames * 2);
  data.write('RIFF');
  data.writeUInt32LE(data.length - 8, 4);
  data.write('WAVEfmt ', 8);
  data.writeUInt32LE(16, 16);
  data.writeUInt16LE(1, 20);
  data.writeUInt16LE(1, 22);
  data.writeUInt32LE(rate, 24);
  data.writeUInt32LE(2 * rate, 28);
  data.writeUInt16LE(2, 32);
  data.writeUInt16LE(16, 34);
  data.write('data', 36);
  data.writeUInt32LE(frames * 2, 40);
  for (let i = 0; i < frames; i++) {
    const t = i / rate;
    const ring = (hz, loss) => Math.sin(Math.PI * 2 * hz * t) * Math.exp(-t * loss);
    const y = 0.4 * ring(648, 5) + 0.4 * ring(1780, 16) + 0.2 * ring(3853, 37);
    data.writeInt16LE(Math.round(31200 * y), 44 + i * 2);
  }
  if (!dir) return data;
  const file = require('node:path').join(dir, 'Цвет.wav');
  require('node:fs').writeFileSync(file, data);
  return file;
};
