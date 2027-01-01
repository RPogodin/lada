// A portable patch may not change the DAW's keyboard, level, transport or bypass.
const assert = require('node:assert/strict');

module.exports = async (page, instrument, device = false) => {
  const input = '#' + instrument + 'Name';
  const original = await page.inputValue(input);
  const title = 'Проверка · Sound 01';
  const before = await page.evaluate(
    async ({ instrument, device, title }) => {
      const state = device ? await unitRequest('state') : { edo: p.edo, revision };
      const scenes = device
        ? unit.scenes
        : instrument === 'rift'
          ? await rpc('riftList')
          : (await rpc('waveList')).presets;
      const patch = instrument === 'rift' ? scenes.find((s) => s.id === 99).patch : scenes[2].patch;
      const content = {
        name: title,
        format: 1,
        edo: 31,
        reference_hz: 435,
        transpose: 13,
        output: 4,
        bypass: true,
        bend: 17,
        [instrument]: patch,
      };
      const file = new File([JSON.stringify(content)], 'test.LADASYNTH', { type: 'application/json' });
      const dt = new DataTransfer();
      dt.items.add(file);
      const target = instrument === 'rift' ? $('#riftStage') : $('.waveMain');
      const emit = (type) =>
        !target.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: dt }));
      if (
        !emit('dragover') ||
        !target.dataset.drop?.includes('.ladasynth') ||
        !emit('drop') ||
        target.dataset.drop
      )
        throw new Error('Drop feedback missing');
      return state;
    },
    { instrument, device, title },
  );
  await page.waitForFunction(({ input, title }) => document.querySelector(input).value === title, {
    input,
    title,
  });
  if (instrument === 'rift') await page.waitForSelector('#riftFile.hasTimbre');
  const current = await page.evaluate(async (device) => {
    if (!device) return { edo: p.edo, revision };
    await writing;
    return unitRequest('state');
  }, device);
  if (device) {
    for (const field of ['edo', 'reference_hz', 'transpose', 'bend', 'bypass', 'output'])
      assert.equal(current[field], before[field]);
    assert.equal(current.name, title);
    if (instrument === 'rift') assert.equal(current.rift.ringing[0][0][0], 2400);
  } else assert.deepEqual(current, before);
  await page.click('#waveUndo');
  assert.equal(await page.inputValue(input), original);
  if (device)
    await page.evaluate(async () => {
      await writing;
    });
};
