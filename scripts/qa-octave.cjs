// The native CoreMIDI device picker is stubbed by each WebKit driver.
// Notes and controller messages enter through the normal delivery function.
const assert = require('node:assert/strict');

module.exports = async function checkOctave(page, mcp) {
  const size = page.viewportSize();
  const en = await page.evaluate(() => uiEnglish);
  const click = (q) => page.locator(q).click();
  const idle = () => page.waitForFunction(() => !pending && !dialog.open);
  const fits = () =>
    page.evaluate(() => {
      const body = $('#dialogBody');
      return body.scrollHeight <= body.clientHeight + 1 && body.scrollWidth <= body.clientWidth + 1;
    });
  const scale = [0, 7, 10, 14, 20];
  await page.evaluate(async (scale) => {
    await newProject();
    await settings({ edo: 24, tonic: 0, scale });
    await midiPanel();
  }, scale);
  const original = await page.evaluate(() => revision);
  await page.selectOption('#midiMode', 'octave');
  assert.equal(await page.locator('#octaveKeys button').count(), 13);
  assert.equal(await page.locator('#octaveKeys button:not(.repeat)').count(), 6);
  assert.equal(await page.innerText('#octaveShape'), 'C  D  E  G  A');
  const label = await page.locator('#octaveKeys').getAttribute('aria-label');
  assert.equal(label, en ? 'Play this layout' : 'Послушать раскладку');
  assert.match(
    await page.locator('#octaveKeys [data-key="63"]').getAttribute('title'),
    en ? /repeats/ : /повтор/,
  );
  const key = (number) => page.locator('#octaveKeys [data-key="' + number + '"]');
  await key(60).focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  assert.equal(await page.evaluate(() => document.activeElement.dataset.key), '62');
  await page.keyboard.press('Enter');
  assert.match(await page.innerText('#octavePitch'), en ? /269\.29 Hz/ : /269,29 Гц/);
  if (en) assert.doesNotMatch(await page.innerText('#dialog'), /[а-яё]/i);
  if (process.env.LADA_PICTURES) {
    await key(62).hover();
    await page.locator('#dialog').screenshot({
      path: (en ? 'output/playwright/en' : 'output/playwright') + '/octave.png',
      animations: 'disabled',
    });
  }
  await page.keyboard.press('End');
  assert.equal(await page.evaluate(() => document.activeElement.dataset.key), '72');
  await page.keyboard.press('Tab');
  assert.equal(await page.evaluate(() => document.activeElement.id), 'cancel');
  await page.setViewportSize({ width: 840, height: 500 });
  await page.selectOption('#midiRouting', 'lower');
  assert.equal(await page.inputValue('#midiMode'), 'octave');
  assert.equal(await fits(), true);
  await page.selectOption('#midiRouting', 'midi');
  await page.fill('#midiOct', '1');
  await key(60).click();
  assert.match(await page.innerText('#octavePitch'), /440/);
  await page.fill('#midiOct', '0');
  await click('#form [type=submit]');
  await idle();
  assert.equal(await page.evaluate(() => revision), original);
  await click('#export');
  await page.selectOption('#format', 'tun');
  assert.ok(await page.locator('#scope').isHidden());
  assert.equal(await fits(), true);
  assert.match(await page.innerText('#formatNote'), en ? /twice/ : /двойная настройка/);
  await key(62).click();
  assert.match(await page.innerText('#octavePitch'), en ? /269\.29 Hz/ : /269,29 Гц/);
  if (process.env.LADA_PICTURES) {
    await page.locator('#dialog').screenshot({
      path: (en ? 'output/playwright/en' : 'output/playwright') + '/tun.png',
      animations: 'disabled',
    });
  }
  await page.selectOption('#format', 'scala');
  assert.ok(await page.locator('#octavePanel').isHidden());
  assert.ok(await page.locator('#scope').isVisible());
  assert.match(await page.innerText('#formatNote'), /\.tun/);
  await click('#cancel');
  await idle();
  assert.equal(await page.evaluate(() => revision), original);
  const map = mcp('tuning', { octave: true, revision: original }).octave;
  const actual = await page.evaluate(() =>
    Array.from({ length: 128 }, (_, k) => {
      const step = midiStep(k);
      return step >= -5 * p.edo && step <= 4 * p.edo ? step : null;
    }),
  );
  assert.deepEqual(actual, map.keys);
  assert.deepEqual(actual.slice(60, 73), [-24, -24, -17, -17, -14, -14, -14, -10, -10, -4, -4, -4, 0]);
  assert.equal(map.revision, original);
  assert.deepEqual(
    await page.evaluate(() => {
      if (!stepEntry) toggleStepEntry();
      window.ladaMidi(0xb0, 64, 127);
      for (const k of [60, 62, 72]) window.ladaMidi(0x90, k, 100 + (k % 5));
      for (const k of [62, 72, 60]) window.ladaMidi(0x80, k, 0);
      const count = held.size;
      window.ladaMidi(0xb0, 64, 0);
      return [count, held.size];
    }),
    [3, 0],
  );
  await page.waitForFunction(() => current().notes.length === 3 && !pending);
  assert.deepEqual(
    await page.evaluate(() =>
      current()
        .notes.map((n) => n.step)
        .sort((a, b) => a - b),
    ),
    [-24, -17, 0],
  );
  await page.evaluate(() => {
    toggleStepEntry();
    if (!keysOpen) toggleKeyDock();
  });
  await page.waitForFunction(() => !!keyMap);
  await page.selectOption('#keyLayout', 'piano');
  await page.waitForFunction(() => keyMap?.layout.mode === 'piano');
  await click('#keyOrigin');
  await page.waitForFunction(() => keyMap.origin === -24);
  const keyboard = await page.evaluate(() => keyMap);
  assert.deepEqual(keyboard, mcp('tuning', { keyboard: { mode: 'piano' } }).keyboard);
  assert.equal(await page.locator('#keyBoard button').count(), 34);
  assert.equal(await page.locator('#keyBoard [data-slot="10"]').count(), 0);
  await page.keyboard.down('KeyX');
  await page.keyboard.down('KeyQ');
  assert.deepEqual(await page.evaluate(() => [...held.values()].map((v) => v.step)), [-17, 0]);
  await page.waitForSelector('#keyBoard [data-slot="1"].sounding');
  assert.ok(
    await page.evaluate(() => {
      const notice = $('#toast');
      return (
        notice.hidden || notice.getBoundingClientRect().bottom <= $('#keyDock').getBoundingClientRect().top
      );
    }),
  );
  if (process.env.LADA_PICTURES) {
    const pictures = en ? 'output/playwright/en' : 'output/playwright';
    await page
      .locator('#keyDock')
      .screenshot({ path: pictures + '/qwerty-small.png', animations: 'disabled' });
    await page.setViewportSize({ width: 1366, height: 840 });
    await page.locator('#keyDock').screenshot({ path: pictures + '/qwerty.png', animations: 'disabled' });
    await page.setViewportSize({ width: 840, height: 500 });
  }
  await page.keyboard.up('KeyQ');
  await page.keyboard.up('KeyX');
  assert.deepEqual(
    await page.evaluate(() => {
      const press = (type) =>
        roll.dispatchEvent(
          new KeyboardEvent(type, { bubbles: true, cancelable: true, code: 'KeyZ', key: 'я' }),
        );
      press('keydown');
      const steps = [...held.values()].map((v) => v.step);
      press('keyup');
      return [steps, held.size];
    }),
    [[-24], 0],
  );
  await page.keyboard.press('BracketRight');
  await page.waitForFunction(() => keyMap.origin === 0);
  await page.keyboard.press('KeyD');
  assert.equal(await page.evaluate(() => stepEntry), false);
  await page.keyboard.press('Alt+KeyD');
  assert.equal(await page.evaluate(() => stepEntry), true);
  await click('#hideKeys');
  await page.keyboard.press('KeyD');
  assert.equal(await page.evaluate(() => stepEntry), false);
  await page.evaluate(async () => {
    await settings({ scale: [] });
    await midiPanel();
  });
  assert.match(await page.innerText('#midiHint'), en ? /Five notes/ : /Пять нот/);
  await page.selectOption('#midiMode', 'steps');
  assert.equal(await page.locator('#octavePanel').isVisible(), false);
  await click('#form [type=submit]');
  await idle();
  assert.equal(await page.evaluate(() => midiStep(69)), 0);
  for (const width of [840, 1366]) {
    await page.setViewportSize({ width, height: 600 });
    const gaps = await page.evaluate(() => {
      resizeRoll();
      const old = keyboardMode;
      const fill = ctx.fillText;
      const measurements = {};
      let edges;
      try {
        ctx.fillText = function (text, x, y, ...rest) {
          if (y === TOP / 2 && x < KEYS && text) {
            const w = this.measureText(text).width;
            if (this.textAlign === 'right') edges.right = x - w;
            if (this.textAlign === 'left') edges.left = x + w;
          }
          return fill.call(this, text, x, y, ...rest);
        };
        for (const mode of ['spelling', 'pitch', 'ratio', 'input', 'degree']) {
          keyboardMode = mode;
          edges = { left: 0 };
          draw();
          measurements[mode] = edges.right - edges.left;
        }
      } finally {
        ctx.fillText = fill;
        keyboardMode = old;
        draw();
      }
      return measurements;
    });
    for (const [mode, gap] of Object.entries(gaps)) {
      assert.ok(gap >= 7, `${mode} headings at ${width}px, gap ${gap}`);
    }
  }
  await page.setViewportSize(size);
  console.log('C to C · 128 keys vs MCP, keyboard focus, previews, MPE, octave shift and sustained chord');
};
