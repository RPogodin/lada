const assert = require('node:assert/strict');

module.exports = async function checkNext(page) {
  const size = page.viewportSize();
  const en = await page.evaluate(() => uiEnglish);
  const title = en ? 'Next note' : 'Следующая нота';
  const score = () => page.evaluate(() => ({ rev: revision, p }));
  const idle = () => page.waitForFunction(() => !pending && !dialog.open);
  await page.setViewportSize({ width: 840, height: 500 });
  await page.evaluate(async () => {
    if (dialog.open) dialog.close();
    await newProject();
    await settings({ edo: 24, tonic: 0, scale: [], bars: 1 });
    await writeNotes(
      [0, 4, 7].map((step, i) => ({
        step,
        start: 2400 + i * 480,
        duration: 390,
        velocity: 85 + i,
        ...(i === 2 ? { fine: 7, bend: [{ at: 0.75, cents: 31 }] } : {}),
      })),
    );
    const action = commandActions().find((a) => a.run === nextNotePanel);
    if (!action || action.blocked || action.detail !== '⌥N') throw Error('Missing continuation command');
  });
  await idle();
  const original = await score();
  await page.keyboard.press('Alt+n');
  await page.waitForSelector('[data-next=color]');
  assert.equal(await page.innerText('#modalName'), title + ' · 24 EDO');
  if (en) assert.doesNotMatch(await page.innerText('#dialog'), /[а-яё]/i);
  assert.equal(await page.isDisabled('#form [type=submit]'), true);
  assert.equal(await page.locator('#nextChoices button').count(), 4);
  assert.equal(await page.locator('[data-next]').first().getAttribute('data-next'), 'up');
  assert.match(await page.innerText('#nextAt'), /002\.1/);
  const fits = () =>
    page.evaluate(() => {
      const d = $('#dialogBody');
      return [d, ...d.querySelectorAll('button')].every(
        (b) => b.scrollWidth <= b.clientWidth + 1 && b.scrollHeight <= b.clientHeight + 1,
      );
    });
  assert.equal(await fits(), true);
  await page.keyboard.press('1');
  await page.waitForSelector('[data-next=up][aria-pressed=true]');
  await page.keyboard.press('2');
  await page.waitForSelector('[data-next=down][aria-pressed=true]');
  await page.keyboard.press('3');
  await page.waitForSelector('[data-next=color][aria-pressed=true]');
  const checkPitch = await page.evaluate(() => ({
    text: $('[data-next=color] .nextDelta').textContent,
    f: $('[data-next=color] small').textContent,
    key: pickPlayback?.key,
  }));
  assert.ok(checkPitch.key);
  await page.click('#nextMix');
  await page.waitForFunction((k) => pickPlayback?.mix && pickPlayback.key !== k, checkPitch.key);
  await page.keyboard.press('0');
  await page.waitForFunction(() => !pickPlayback);
  assert.deepEqual(await score(), original);
  assert.equal(await fits(), true);
  if (process.env.LADA_PICTURES)
    await page
      .locator('#dialog')
      .screenshot({
        path: (en ? 'output/playwright/en' : 'output/playwright') + '/next-note.png',
        animations: 'disabled',
      });
  await page.keyboard.press('Escape');
  await idle();
  assert.deepEqual(await score(), original);
  await page.evaluate(() => editPanel());
  await page.getByRole('button', { name: new RegExp(title) }).click();
  await page.waitForSelector('[data-next=color]');
  await page.keyboard.press('3');
  await page.waitForSelector('[data-next=color][aria-pressed=true]');
  await page.keyboard.press('Enter');
  await idle();
  const after = await score();
  const n = after.p.tracks[0].notes.at(-1);
  assert.equal(after.rev, original.rev + 1);
  assert.equal(after.p.bars, 2);
  assert.deepEqual([n.start, n.velocity, n.duration], [3840, 87, 390]);
  assert.equal(Math.abs(n.step % 2), 1);
  assert.equal(parseFloat(checkPitch.text.replace(',', '.')), n.step * 50 - 388);
  assert.ok(
    Math.abs(parseFloat(checkPitch.f.replace(',', '.')) - after.p.reference_hz * 2 ** (n.step / 24)) < 0.006,
  );
  assert.deepEqual(await page.evaluate(() => [...selected]), [n.id]);
  await page.evaluate(() => historyStep(false));
  await idle();
  assert.deepEqual((await score()).p, original.p);
  await page.evaluate(() => {
    select([1]);
    nextNotePanel();
  });
  await page.waitForSelector('#dialogError:not([hidden])');
  assert.equal(await page.isDisabled('#form [type=submit]'), true);
  assert.equal(
    await page.innerText('#dialogError'),
    en
      ? 'Another note is in the way. Select the end of the phrase'
      : 'После выделения уже есть нота. Выберите конец фразы',
  );
  await page.click('#cancel');
  await idle();
  assert.deepEqual((await score()).p, original.p);
  await page.setViewportSize(size);
  console.log('Next note · Solo, mix, exact bend and rhythm, no write on cancel, one undo including length');
};
