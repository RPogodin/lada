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
    await page.locator('#dialog').screenshot({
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
  await page.evaluate(async () => {
    await newProject();
    await settings({ edo: 24, scale: [], tonic: 0 });
    $('#grid').value = '240';
    await writeNotes([0, 2].map((step, i) => ({ step, start: i * 960, duration: 480, velocity: 87 })));
    select([1]);
  });
  await idle();
  const pair = await score();
  await page.locator('#playPick').click({ button: 'right' });
  await page.getByRole('button', { name: new RegExp(title) }).click();
  await page.waitForSelector('[data-next=between]');
  assert.equal(await page.locator('[data-next]').first().getAttribute('data-next'), 'between');
  assert.match(await page.innerText('[data-next=between] span.nextDelta'), /\+50 ¢/);
  assert.match(await page.innerText('[data-next=between] small'), /\+50 ¢/);
  assert.equal(await fits(), true);
  if (en) assert.doesNotMatch(await page.innerText('#dialog'), /[а-яё]/i);
  await page.keyboard.press('1');
  await page.waitForFunction(() => pickPlayback?.ids.size === 3 && !pickPlayback.mix);
  assert.deepEqual(await score(), pair);
  await page.click('#form [type=submit]');
  await idle();
  const bridged = (await score()).p.tracks[0].notes;
  assert.deepEqual(
    bridged.map((n) => [n.start, n.step, n.id]),
    [
      [0, 0, 1],
      [480, 1, 3],
      [960, 2, 2],
    ],
  );
  assert.deepEqual([bridged[0], bridged[2]], pair.p.tracks[0].notes);
  await page.evaluate(() => historyStep(false));
  await idle();
  assert.deepEqual((await score()).p, pair.p);
  // Keep the new note selected across two successive commits. Close a
  // third offer without writing, then undo one step at a time.
  await page.evaluate(async () => {
    select([2]);
    await nextNotePanel();
  });
  await page.click('#nextMix');
  for (const id of [3, 4]) {
    await page.keyboard.press('1');
    await page.waitForSelector('[data-next][aria-pressed=true]');
    assert.match(await page.innerText('#nextHint'), en ? /Insert and continue/ : /Вставить и продолжить/);
    await page.keyboard.press('Shift+Enter');
    await page.waitForFunction(
      (id) =>
        !pending &&
        dialog.open &&
        selected.has(id) &&
        !!$('[data-next]') &&
        !document.querySelector('[data-next][aria-pressed=true]'),
      id,
    );
    assert.equal(await page.isChecked('#nextMix'), true);
    assert.equal(await page.isDisabled('#form [type=submit]'), true);
    assert.equal(await fits(), true);
  }
  await page.keyboard.press('Escape');
  await idle();
  assert.equal((await score()).p.tracks[0].notes.length, 4);
  await page.evaluate(() => historyStep(false));
  await idle();
  assert.equal((await score()).p.tracks[0].notes.length, 3);
  await page.evaluate(() => historyStep(false));
  await idle();
  assert.deepEqual((await score()).p, pair.p);
  await page.setViewportSize(size);
  console.log('Next note · Solo, mix, exact bend and rhythm, no write on cancel, one undo including length');
};
