// Run the same A/B gesture in both localized WebKit builds.
const assert = require('node:assert/strict');

module.exports = async function checkVariations(page) {
  const size = page.viewportSize();
  const en = await page.evaluate(() => uiEnglish);
  const title = en ? 'Phrase variations' : 'Варианты фразы';
  const click = (s) => page.locator(s).click();
  const score = () => page.evaluate(() => ({ rev: revision, p }));
  const idle = () => page.waitForFunction(() => !pending && !dialog.open);
  await page.evaluate(async () => {
    if (dialog.open) dialog.close();
    await newProject();
    await settings({ edo: 24, tonic: 0, scale: [] });
    await writeNotes(
      [0, 6, 10, 14, 20, 14, 6, 0].map((step, i) => ({
        step,
        start: 960 + i * 480,
        duration: i === 7 ? 480 : 360,
        velocity: 85 + i,
        fine: i === 1 ? 4.25 : 0,
        ...(i === 1
          ? { bend: [{ at: 0.6, cents: -25 }], modulation: { slide: [{ at: 0.4, value: 77 }] } }
          : {}),
      })),
    );
  });
  await idle();
  const original = await score();
  assert.equal(await page.locator('#varButton').getAttribute('aria-label'), title);
  await click('#varButton');
  await page.waitForSelector('[data-variation=lift]');
  await click('#cancel');
  await idle();
  const picker = '#variations [data-variation=';
  await click('#scale');
  await click('#tryFive');
  await click('#fivePhrase');
  await page.waitForSelector(picker + 'original]');
  assert.equal(await page.locator('#modalName').innerText(), title + ' · 24 EDO');
  assert.equal(await page.locator('#form [type=submit]').isDisabled(), true);
  assert.equal(await page.locator('#variations button').count(), 3);
  assert.equal(await page.locator('#varMix').isChecked(), true);
  await click(picker + 'original]');
  await page.waitForSelector('[data-variation=original][aria-pressed=true]');
  assert.equal(await page.locator('#form [type=submit]').isDisabled(), true);
  await click(picker + 'lift]');
  await page.waitForSelector('[data-variation=lift][aria-pressed=true]');
  assert.match(await page.locator(picker + 'lift]').innerText(), /300 → 350 ¢/);
  assert.match(await page.locator(picker + 'lift] b').innerText(), /2 \/ 8/);
  if (en) assert.doesNotMatch(await page.innerText('#dialog'), /[а-яё]/i);
  else assert.match(await page.innerText('#dialog'), /оригиналом/);
  if (process.env.LADA_PICTURES) {
    await page.locator('#dialog').screenshot({
      path: (en ? 'output/playwright/en' : 'output/playwright') + '/variations.png',
      animations: 'disabled',
    });
  }
  await page.setViewportSize({ width: 840, height: 500 });
  assert.equal(
    await page.evaluate(() => {
      const b = $('#dialogBody');
      return b.scrollWidth <= b.clientWidth + 1 && b.scrollHeight <= b.clientHeight + 1;
    }),
    true,
  );
  await click('#varMix');
  await click(picker + 'low]');
  await page.waitForSelector('[data-variation=low][aria-pressed=true]');
  await click('#varStop');
  await click('#cancel');
  await idle();
  assert.deepEqual(await score(), original);
  await page.setViewportSize(size);
  await click('#commands');
  await page.fill('#commandQuery', title);
  await page.keyboard.press('Enter');
  await page.waitForSelector(picker + 'original]');
  await page.selectOption('#varRoot', '8');
  await page.selectOption('#varRoot', '0');
  await click(picker + 'lift]');
  await page.waitForSelector('[data-variation=lift][aria-pressed=true]');
  await click('#form [type=submit]');
  await idle();
  const expected = JSON.parse(JSON.stringify(original));
  expected.rev++;
  for (const n of expected.p.tracks[0].notes) if (n.step === 6) n.step = 7;
  assert.deepEqual(await score(), expected);
  await page.evaluate(() => historyStep(false));
  assert.deepEqual((await score()).p, original.p);
  // Dense grids have many candidate thirds. Keep the four rows within
  // a small plug-in window and leave a new root local to this comparison.
  await page.evaluate(async () => {
    await newProject();
    await settings({ edo: 159, tonic: 0, scale: [] });
    await writeNotes(
      [0, 40, 67, 41, 67, 43, 67, 47, 67, 49, 67, 51, 67, 130, 93, 134].map((step, i) => ({
        step,
        start: i * 240,
        duration: 180,
        velocity: 86,
      })),
    );
  });
  await idle();
  await page.setViewportSize({ width: 840, height: 500 });
  await click('#varButton');
  await page.waitForSelector(picker + 'low]');
  assert.equal(await page.locator('#variations button').count(), 4);
  assert.equal(
    await page.evaluate(() => {
      const body = $('#dialogBody');
      return (
        body.scrollHeight <= body.clientHeight + 1 &&
        [...document.querySelectorAll('#variations span')].every((el) => el.scrollWidth <= el.clientWidth + 1)
      );
    }),
    true,
  );
  await page.selectOption('#varRoot', '40');
  await click('#cancel');
  await idle();
  assert.equal(await page.evaluate(() => p.tonic), 0);
  await page.evaluate(async () => {
    await settings({ edo: 9, tonic: 0, scale: [] });
    select(current().notes.map((n) => n.id));
  });
  assert.equal(await page.locator('#varButton').isVisible(), false);
  await page.setViewportSize(size);
  console.log(title + ' · preview, mix, solo, compact UI, selected-only shift, expression and undo');
};
