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
  assert.equal(await page.locator('#variations button').count(), 4);
  assert.match(await page.innerText(picker + 'approach]'), en ? /Pitch approach/ : /Подъезд/);
  assert.equal(await page.locator('#varMix').isChecked(), true);
  assert.equal(await page.locator('#varLoop').isChecked(), false);
  assert.equal(await page.locator('#varAB').isVisible(), false);
  assert.equal(await page.locator(picker + 'original]').getAttribute('aria-keyshortcuts'), '1');
  await page.keyboard.press('1');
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
  await click('#varLoop');
  await page.keyboard.press('3');
  await page.waitForSelector('[data-variation=low][aria-pressed=true]');
  await page.waitForFunction(() => pickPlayback?.repeat && !pickPlayback.mix);
  assert.equal(await page.locator('#varAB').isVisible(), true);
  assert.equal(await page.locator('#varAB').isChecked(), false);
  await click('#varAB');
  await page.waitForFunction(() => pickPlayback?.variant === false);
  assert.equal(await page.innerText('#varSide'), en ? 'A · Original' : 'A · Оригинал');
  const loopKey = await page.evaluate(() => pickPlayback.key);
  const applyAt = await page.locator('#form [type=submit]').boundingBox();
  await page.waitForFunction(() => pickPlayback?.variant === true);
  assert.equal(await page.innerText('#varSide'), en ? 'B · Version' : 'B · Вариант');
  assert.equal(await page.evaluate(() => pickPlayback.key), loopKey);
  assert.equal(await page.evaluate(() => pickPlayback.ids.size), 8);
  assert.deepEqual(await page.locator('#form [type=submit]').boundingBox(), applyAt);
  assert.equal(await page.locator('#form [type=submit]').isDisabled(), false);
  assert.equal(await page.locator('[aria-pressed=true][data-variation]').getAttribute('data-variation'), 'low');
  assert.equal(
    await page.evaluate(() => {
      const b = $('#dialogBody');
      return b.scrollWidth <= b.clientWidth + 1 && b.scrollHeight <= b.clientHeight + 1;
    }),
    true,
  );
  assert.deepEqual(await score(), original);
  await page.keyboard.press('0');
  await page.waitForFunction(() => !pickPlayback);
  assert.equal(await page.innerText('#varSide'), '');
  await page.keyboard.press('1');
  await page.waitForFunction(() => pickPlayback?.repeat);
  assert.equal(await page.innerText('#varSide'), '');
  assert.equal(await page.locator('#form [type=submit]').isDisabled(), true);
  await click('#cancel');
  await idle();
  await page.waitForFunction(() => !pickPlayback);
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
  await page.evaluate(() => select(current().notes.map((n) => n.id)));
  await click('#varButton');
  await page.waitForSelector(picker + 'approach]');
  await page.keyboard.press('4');
  await page.waitForSelector('[data-variation=approach][aria-pressed=true]');
  assert.match(await page.innerText('#varHint'), en ? /rhythm/ : /Ритм/);
  assert.deepEqual((await score()).p, original.p);
  await click('#form [type=submit]');
  await idle();
  const entered = (await score()).p;
  const last = entered.tracks[0].notes.at(-1);
  assert.deepEqual(await page.evaluate(() => [...selected]), [last.id]);
  await page.keyboard.press('h');
  await page.waitForSelector('#bendEditor');
  await click('#cancel');
  await idle();
  assert.equal(last.bend.length, 5);
  assert.equal(last.bend[0].cents, 50);
  assert.equal(last.bend.at(-1).cents, 0);
  assert.ok(last.bend.at(-1).at <= 0.25000001);
  delete last.bend;
  assert.deepEqual(entered, original.p);
  await page.evaluate(() => historyStep(false));
  assert.deepEqual((await score()).p, original.p);
  // Target one late third while retaining every note of the audition.
  await page.evaluate(() => select(current().notes.map((n) => n.id)));
  await page.setViewportSize({ width: 840, height: 500 });
  await click('#varButton');
  await page.waitForSelector('#varScope:not([hidden])');
  assert.match(await page.innerText('#varScope'), en ? /One note/ : /Одна нота/);
  await click('#varOne');
  await page.waitForFunction(() => $('#varAt')?.title.startsWith('#7 '));
  const anchor = (await page.locator('#varNext').boundingBox()).y;
  assert.equal(await page.innerText('#varAt'), '002.1.1');
  assert.match(await page.innerText(picker + 'lift] b'), /1 \/ 8/);
  assert.equal(
    await page.evaluate(() => {
      const d = $('#dialogBody');
      return d.scrollWidth <= d.clientWidth + 1 && d.scrollHeight <= d.clientHeight + 1;
    }),
    true,
  );
  await click('#varMix');
  await click('#varLoop');
  await click(picker + 'lift]');
  await page.waitForFunction(() => pickPlayback?.repeat && !pickPlayback.mix && pickPlayback.ids.size === 8);
  assert.deepEqual((await score()).p, original.p);
  if (process.env.LADA_PICTURES) {
    await page.locator('#dialog').screenshot({
      path: (en ? 'output/playwright/en' : 'output/playwright') + '/one-note.png',
      animations: 'disabled',
    });
  }
  await page.keyboard.press('ArrowRight');
  await page.waitForFunction(() => $('#varAt')?.title.startsWith('#8 ') && !pickPlayback);
  assert.equal(await page.locator('#varNext').isDisabled(), true);
  assert.equal((await page.locator('#varNext').boundingBox()).y, anchor);
  assert.equal(await page.locator(picker + 'lift]').isDisabled(), true);
  assert.equal(await page.locator(picker + 'approach]').getAttribute('aria-keyshortcuts'), '4');
  await page.keyboard.press('2');
  assert.equal(await page.evaluate(() => pickPlayback), null);
  assert.equal(await page.locator('#form [type=submit]').isDisabled(), true);
  await click('#varPrev');
  await page.waitForFunction(() => $('#varAt')?.title.startsWith('#7 '));
  await click(picker + 'approach]');
  await page.waitForFunction(() => pickPlayback?.repeat);
  const oldKey = await page.evaluate(() => pickPlayback.key);
  await page.keyboard.press('ArrowLeft');
  await page.waitForFunction(
    (key) => $('#varAt')?.title.startsWith('#6 ') && pickPlayback?.repeat && pickPlayback.key !== key,
    oldKey,
  );
  await page.keyboard.press('0');
  await page.waitForFunction(() => !pickPlayback);
  await page.keyboard.press('ArrowRight');
  await page.waitForFunction(() => $('#varAt')?.title.startsWith('#7 '));
  assert.equal(await page.evaluate(() => pickPlayback), null);
  await click(picker + 'lift]');
  await page.waitForSelector('[data-variation=lift][aria-pressed=true]');
  await click('#form [type=submit]');
  await idle();
  const localized = JSON.parse(JSON.stringify(original.p));
  localized.tracks[0].notes[6].step++;
  assert.deepEqual((await score()).p, localized);
  assert.deepEqual(await page.evaluate(() => [...selected]), [7]);
  await page.evaluate(() => historyStep(false));
  assert.deepEqual((await score()).p, original.p);
  // Dense grids have many candidate thirds. Keep all six rows within
  // a small plug-in window and leave a new root local to this comparison.
  await page.evaluate(async () => {
    await newProject();
    await settings({ edo: 159, tonic: 0, scale: [] });
    await writeNotes(
      [0, 0, 0, 40, 67, 41, 67, 43, 67, 47, 67, 49, 67, 51, 67, 130, 93, 134].map((step, i) => ({
        step,
        start: i * 240,
        duration: i === 6 ? 240 : 180,
        velocity: 86,
      })),
    );
  });
  await idle();
  await page.setViewportSize({ width: 840, height: 500 });
  await click('#varButton');
  await page.waitForSelector(picker + 'low]');
  assert.equal(await page.locator('#variations button').count(), 6);
  const repeated = (await score()).p;
  const neighbor = page.locator('[data-variation=neighbor]');
  assert.match(await neighbor.innerText(), en ? /Neighbor tone/ : /Соседняя нота/);
  assert.match(await neighbor.innerText(), /0 → \+52[.,]8 → 0 ¢/);
  await click('#varLoop');
  await page.keyboard.press('6');
  await page.waitForSelector('[data-variation=neighbor][aria-pressed=true]');
  assert.match(await page.innerText('#varHint'), en ? /middle note/ : /средняя/);
  assert.deepEqual((await score()).p, repeated);
  if (process.env.LADA_PICTURES) {
    await page.locator('#dialog').screenshot({
      path: (en ? 'output/playwright/en' : 'output/playwright') + '/approach-small.png',
      animations: 'disabled',
    });
  }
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
  await page.setViewportSize({ width: 840, height: 601 });
  assert.ok(await page.evaluate(() => $('#dialogBody').scrollHeight <= $('#dialogBody').clientHeight + 1));
  await click('#varOne');
  await page.waitForFunction(() => $('#varAt')?.title.startsWith('#2 '));
  await page.waitForSelector('[data-variation=neighbor][aria-pressed=true]');
  assert.equal(await neighbor.getAttribute('aria-keyshortcuts'), '6');
  await click('#form [type=submit]');
  await idle();
  const moved = JSON.parse(JSON.stringify(repeated));
  moved.tracks[0].notes[1].step += 7;
  assert.deepEqual((await score()).p, moved);
  assert.deepEqual(await page.evaluate(() => [...selected]), [moved.tracks[0].notes[1].id]);
  await page.evaluate(() => historyStep(false));
  assert.deepEqual((await score()).p, repeated);
  await page.setViewportSize({ width: 840, height: 500 });
  await page.evaluate(() => select(current().notes.map((n) => n.id)));
  await click('#varButton');
  await page.waitForSelector(picker + 'neighbor]');
  await page.selectOption('#varRoot', '40');
  await click('#cancel');
  await idle();
  assert.equal(await page.evaluate(() => p.tonic), 0);
  await page.evaluate(async () => {
    await settings({ edo: 9, tonic: 0, scale: [] });
    select([current().notes[0].id]);
  });
  assert.equal(await page.locator('#varButton').isVisible(), false);
  await page.evaluate(() => select([current().notes[6].id]));
  await click('#varButton');
  await page.waitForSelector(picker + 'approach]');
  assert.ok(await page.locator('#varRoot').isHidden());
  assert.equal(await page.locator('#variations button').count(), 2);
  await click('#cancel');
  await idle();
  // These short notes cannot take a bend. Their unequal tuning has a
  // small local step below A4 even though no third or seventh can move.
  await page.evaluate(async () => {
    await settings({ edo: 7, temperament: 'pythagorean', tonic: 0, scale: [] });
    select(current().notes.slice(0, 3).map((n) => n.id));
  });
  assert.ok(await page.locator('#varButton').isVisible());
  await click('#varButton');
  await page.waitForSelector(picker + 'neighbor]');
  assert.match(await neighbor.innerText(), /[−-]90[.,]2 → 0 ¢/);
  assert.equal(await page.locator('#variations button').count(), 2);
  await click('#cancel');
  await idle();
  await page.setViewportSize(size);
  await require('./qa-bass.cjs')(page);
  console.log(title + ' · preview, mix, solo, compact UI, selected-only shift, expression and undo');
};
