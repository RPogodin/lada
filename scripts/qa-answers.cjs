const assert = require('node:assert/strict');

module.exports = async function checkAnswers(page) {
  const size = page.viewportSize();
  const en = await page.evaluate(() => uiEnglish);
  const score = () => page.evaluate(() => p);
  const click = (id) => page.locator(id).click();
  const idle = () => page.waitForFunction(() => !pending && !dialog.open);
  await page.setViewportSize({ width: 840, height: 500 });
  await page.evaluate(async () => {
    if (dialog.open) dialog.close();
    await newProject();
    await settings({ bars: 1, edo: 24, scale: [], tonic: 0, loop_on: true, loop_start: 0, loop_end: 3840 });
    $('#grid').value = '240';
    await writeNotes(
      [0, 0, 0].map((step, i) => ({
        step,
        start: 2160 + i * 480,
        duration: 420,
        velocity: 80 + i,
        fine: 2.5,
        modulation: { pressure: [{ at: 0.25, value: 78.5 }] },
      })),
    );
  });
  const original = await score();
  const open = async () => {
    await click('#varButton');
    await page.waitForSelector('[data-variation=neighbor]');
    assert.equal(await page.locator('#varAfter').isChecked(), false);
  };
  await open();
  await click('#varLoop');
  await click('#varAB');
  await click('[data-variation=neighbor]');
  await page.waitForFunction(() => typeof pickPlayback?.variant === 'boolean');
  await click('#varAfter');
  await page.waitForFunction(() => pickPlayback?.notes === 6);
  assert.equal(await page.locator('#varAB').isVisible(), false);
  assert.equal(await page.locator('#form [type=submit]').innerText(), en ? 'Insert' : 'Вставить');
  assert.match(await page.innerText('#varHint'), en ? /3600 ticks/ : /3600 тиков/);
  assert.deepEqual(
    await page.evaluate(() => [
      pickPlayback.from,
      pickPlayback.to,
      pickPlayback.repeat,
      pickPlayback.mix,
      pickPlayback.variant === undefined,
    ]),
    [2160, 5040, true, true, true],
  );
  await click('#varMix');
  await page.waitForFunction(() => pickPlayback && !pickPlayback.mix);
  assert.deepEqual(await page.evaluate(() => [...pickPlayback.ids].sort()), [1, 2, 3, 4, 5, 6]);
  assert.deepEqual(await score(), original);
  await click('#varOne');
  await page.waitForFunction(() => $('#varAt').title.startsWith('#2 ') && pickPlayback?.notes === 6);
  assert.ok(
    await page.evaluate(() => {
      const body = $('#dialogBody');
      return body.scrollHeight <= body.clientHeight + 1 && body.scrollWidth <= body.clientWidth + 1;
    }),
  );
  if (process.env.LADA_PICTURES) {
    await page.locator('#dialog').screenshot({
      path: (en ? 'output/playwright/en' : 'output/playwright') + '/insert-after.png',
      animations: 'disabled',
    });
  }
  await click('#form [type=submit]');
  await idle();
  const result = await score();
  assert.equal(result.bars, 2);
  assert.equal(result.loop_end, 7680);
  assert.deepEqual(result.tracks[0].notes.slice(0, 3), original.tracks[0].notes);
  assert.deepEqual(
    result.tracks[0].notes.slice(3),
    original.tracks[0].notes.map((n, i) => ({
      ...n,
      id: n.id + 3,
      start: n.start + 1440,
      step: i === 1 ? 1 : 0,
    })),
  );
  assert.deepEqual(await page.evaluate(() => [...selected]), [4, 5, 6]);
  await page.evaluate(() => historyStep(false));
  assert.deepEqual(await score(), original);
  await page.evaluate(async () => {
    await writeNotes([{ step: 14, start: 3570, duration: 120, velocity: 75 }]);
    select([1, 2, 3]);
  });
  const busy = await score();
  await open();
  await click('#varAfter');
  await click('[data-variation=neighbor]');
  await page.waitForSelector('#varHint.error');
  assert.match(
    await page.innerText('#varHint'),
    en ? /Notes overlap at 001.4.4 · #4/ : /Место занято · 001.4.4 · #4/,
  );
  assert.ok(await page.locator('#form [type=submit]').isDisabled());
  await click('#varAfter');
  await page.waitForSelector('[data-variation=neighbor][aria-pressed=true]');
  assert.ok(await page.locator('#form [type=submit]').isEnabled());
  await click('#cancel');
  await idle();
  assert.deepEqual(await score(), busy);
  await page.setViewportSize(size);
  console.log('Insert after · A/B to a full pair, solo, focus, extension, expression, undo, occupied range');
};
