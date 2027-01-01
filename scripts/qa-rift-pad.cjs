// Run against the same surface in the editor and an instrument WebView.
// The performance alone must not change the stored sound or DAW controls.
const assert = require('node:assert/strict');

module.exports = async function playSurface(page, shot) {
  const read = () =>
    page.evaluate(async () => {
      if (typeof unitRequest === 'function') {
        await writing;
        return unitRequest('state');
      }
      return { revision, sound: current().rift || null };
    });
  // Move between source sounds and keep the first two points intact.
  const part = (name) => page.click(`#riftParts [data-part="${name}"]`);
  const preset = (id) => page.click(`#waveResults [data-voice="${id}"]`);
  await page.uncheck('#labAuto');
  await part('attack');
  await preset(73);
  await page.waitForFunction(() => $('#riftName').value === 'Reactor → Event Horizon');
  assert.equal(await page.inputValue('#rift_family'), 'flux');
  assert.equal(await page.inputValue('#rift_arrival'), 'choir');
  await part('hold');
  await preset(65);
  await page.waitForFunction(() => $('#riftName').value === 'Reactor → Star Chart');
  assert.equal(await page.inputValue('#rift_family'), 'flux');
  assert.equal(await page.inputValue('#rift_arrival'), 'prism');
  assert.equal(+(await page.inputValue('#rift_punch')), 93);
  assert.equal(+(await page.inputValue('#rift_bloom')), 66);
  const combo = await read();
  if (combo.format) {
    assert.equal(combo.name, 'Reactor → Star Chart');
    assert.deepEqual(combo.rift.path, [
      [95, 73],
      [60, 16],
      [30, 55],
      [53, 94],
      [72, 80],
    ]);
  }
  if (shot) await shot('rift-borrow');
  await page.click('#waveUndo');
  await page.waitForFunction(() => $('#riftName').value === 'Reactor → Event Horizon');
  await page.click('#waveRedo');
  await page.waitForFunction(() => $('#riftName').value === 'Reactor → Star Chart');
  assert.deepEqual(await read(), combo);
  await part('all');
  await preset(1);
  await page.waitForFunction(() => $('#riftName').value === 'Event Horizon');
  const canvas = await page.locator('#riftStage').boundingBox();
  const cursor = (x, y, n = 1) =>
    page.mouse.move(canvas.x + canvas.width * x, canvas.y + canvas.height * y, { steps: n });
  const path = () => page.evaluate(() => Array.from(document.querySelectorAll('.riftPoint'), (b) => b.title));
  const baseline = await read(),
    initial = await path();
  const perform = async () => {
    await page.click('#riftTry');
    await page.waitForSelector('#riftDesk.performing');
    await cursor(0.15, 0.7);
    await page.mouse.down();
    await cursor(0.48, 0.22, 6);
    await page.waitForTimeout(100);
    await cursor(0.83, 0.63, 7);
    await page.mouse.up();
    await page.waitForFunction(() => !document.getElementById('riftKeep').disabled);
    await page.waitForFunction(() => !document.querySelector('.riftPoint').title.includes('NaN'));
    assert.equal(await page.isHidden('#dialogError'), true);
    assert.deepEqual(await read(), baseline);
    await page.click('#riftReplay');
    assert.equal(await page.getAttribute('#riftReplay', 'aria-pressed'), 'true');
  };
  await perform();
  if (shot) await shot('rift-perform');
  await page.keyboard.press('Escape');
  await page.waitForSelector('#riftTry[aria-pressed=false]');
  await page.waitForTimeout(150);
  assert.deepEqual(await read(), baseline);
  assert.deepEqual(await path(), initial);
  await perform();
  await page.click('#riftKeep');
  await page.waitForSelector('#riftTry[aria-pressed=false]');
  await page.waitForTimeout(150);
  assert.notDeepEqual(await path(), initial);
  const updated = await read();
  if (baseline.format) assert.notDeepEqual(updated.rift.path, baseline.rift.path);
  else assert.deepEqual(updated, baseline);
  await page.click('#waveUndo');
  await page.waitForTimeout(150);
  assert.deepEqual(await path(), initial);
  assert.deepEqual(await read(), baseline);
  console.log('Rift · perform, preview, discard, keep and undo OK');
};
