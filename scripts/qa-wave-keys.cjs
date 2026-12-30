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
  await page.uncheck('#labAuto');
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
    'Wave • independent key releases, typing, Hold, preset changes, glissando, MIDI sustain, voice limit and blur',
  );
};
