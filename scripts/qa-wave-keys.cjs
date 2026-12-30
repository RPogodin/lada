// Run against the same editor bridge as the rest of the studio checks.
const assert = require('node:assert/strict');

module.exports = async function waveKeys(page) {
  const panel = page.locator('#waveDesk'),
    keys = page.locator('#waveKeys button');
  const held = async (expected) =>
    assert.deepEqual(
      await page
        .locator('#waveKeys .pressed')
        .evaluateAll((nodes) => nodes.map((el) => el.querySelector('kbd').textContent)),
      expected,
    );
  const latch = page.locator('#waveHold');
  const rev = await page.evaluate(() => revision);
  assert.equal(await keys.count(), 20);
  await panel.focus();
  await page.keyboard.press('s');
  assert.equal(await page.getAttribute('#waveScale', 'aria-pressed'), 'true');
  assert(
    await page.evaluate(() =>
      [...document.querySelectorAll('#waveKeys button')].every((b) => inScale(+b.dataset.tone)),
    ),
  );
  await page.keyboard.down('x');
  await held(['X']);
  await page.keyboard.up('x');
  await page.click('#waveScale');
  assert.equal(await page.getAttribute('#waveScale', 'aria-pressed'), 'false');
  await panel.focus();
  await page.keyboard.down('z');
  await page.keyboard.down('v');
  await page.keyboard.down('q');
  await held(['Z', 'V', 'Q']);
  await page.keyboard.up('v');
  await held(['Z', 'Q']);
  await page.keyboard.up('z');
  await page.keyboard.up('q');
  await held([]);
  await page.click('#waveFind');
  await page.keyboard.type('zxq');
  assert.equal(await page.inputValue('#waveFind'), 'zxq');
  await held([]);
  await page.fill('#waveFind', '');
  await panel.focus();
  await page.keyboard.press('h');
  assert.equal(await latch.getAttribute('aria-pressed'), 'true');
  await keys.nth(1).click();
  await page.keyboard.press('v');
  await keys.nth(10).click();
  await held(['X', 'V', 'Q']);
  await page.check('#labAuto');
  await page.click('#waveNext');
  await page.waitForTimeout(150);
  await held(['X', 'V', 'Q']);
  await page.click('#waveUndo');
  await page.waitForTimeout(150);
  await held(['X', 'V', 'Q']);
  await page.keyboard.press('v');
  await held(['X', 'Q']);
  await latch.click();
  await held([]);
  await panel.focus();
  await page.evaluate(() => {
    const bridge = window.webkit.messageHandlers.lada;
    const dispatch = bridge.postMessage;
    window.waveMoves = [];
    window.restoreMoves = () => {
      bridge.postMessage = dispatch;
      delete window.waveMoves;
      delete window.restoreMoves;
    };
    bridge.postMessage = (req) => {
      if (['waveSweep', 'waveKey', 'waveKeyUp', 'waveGlides'].includes(req.method))
        window.waveMoves.push(req);
      dispatch.call(bridge, req);
    };
  });
  await page.keyboard.down('z');
  await page.keyboard.down('v');
  await page.evaluate(() => {
    const x = $('#lab_mix');
    for (let i = 1; i <= 120; i++) {
      x.value = i / 2;
      x.dispatchEvent(new Event('input'));
    }
    x.dispatchEvent(new Event('change'));
  });
  await page.waitForFunction(() =>
    window.waveMoves.some((m) => m.method === 'waveSweep' && m.args.values.mix === 60),
  );
  await page.waitForTimeout(140);
  await held(['Z', 'V']);
  await page.keyboard.up('z');
  await page.keyboard.up('v');
  await held([]);
  const midi = await page.evaluate(() => {
    const prev = { midiMode, midiRange, midiOctave };
    midiMode = 'steps';
    midiRange = 2;
    midiOctave = 0;
    window.ladaMidi(0x91, 69, 97);
    window.ladaMidi(0x92, 72, 81);
    window.ladaMidi(0xe1, 0, 80);
    window.ladaMidi(0xd1, 77, 0);
    window.ladaMidi(0xb1, 74, 103);
    return prev;
  });
  await page.waitForFunction(() => window.waveMoves.some((m) => m.method === 'waveGlides'));
  const motion = await page.evaluate(
    () => window.waveMoves.filter((m) => m.method === 'waveGlides').at(-1).args.values,
  );
  assert.deepEqual(motion, [[0, 50, 77, 103]]);
  await page.evaluate((prev) => {
    window.ladaMidi(0x81, 69, 0);
    window.ladaMidi(0x82, 72, 0);
    window.ladaMidi(0xb1, 121, 0);
    ({ midiMode, midiRange, midiOctave } = prev);
  }, midi);
  await held([]);
  const events = await page.evaluate(() => {
    const result = window.waveMoves;
    window.restoreMoves();
    return result;
  });
  const commands = (method) => events.filter((m) => m.method === method);
  assert.equal(commands('waveKey').length, 4);
  assert.equal(commands('waveKeyUp').length, 4);
  assert(commands('waveSweep').length <= 2);
  assert(commands('waveSweep').every((m) => !m.args.values.table_a && !m.args.values.table_b));
  await page.uncheck('#labAuto');
  await page.click('#waveUndo');
  const position = async (i) => {
    const b = await keys.nth(i).boundingBox();
    return [b.x + b.width / 2, b.y + b.height / 2];
  };
  await page.mouse.move(...(await position(1)));
  await page.mouse.down();
  await held(['X']);
  await page.mouse.move(...(await position(6)), { steps: 6 });
  await held(['M']);
  await page.mouse.up();
  await held([]);
  await page.evaluate(() => {
    window.ladaMidi(0x90, 69, 101);
    window.ladaMidi(0xb0, 64, 127);
    window.ladaMidi(0x80, 69, 0);
  });
  assert.equal(await page.locator('#waveKeys .pressed').count(), 1);
  await page.evaluate(() => window.ladaMidi(0xb0, 64, 0));
  await held([]);
  await latch.click();
  for (const key of 'zxcvbnm,q') await page.keyboard.press(key);
  await held(['X', 'C', 'V', 'B', 'N', 'M', ',', 'Q']);
  await page.keyboard.press('Escape');
  await held([]);
  assert(await panel.isVisible());
  await page.keyboard.press('z');
  await held(['Z']);
  await page.evaluate(() => window.dispatchEvent(new Event('blur')));
  await held([]);
  await latch.click();
  await page.evaluate(() => rpc('ready'));
  assert(!(await page.isVisible('#dialogError')));
  assert.equal(await page.evaluate(() => revision), rev);
  console.log(
    'Wave • independent key releases, typing, Hold, preset changes, glissando, two-channel pitch and touch, MIDI sustain, voice limit, live sweeps and blur',
  );
};
