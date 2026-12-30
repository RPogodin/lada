// End-of-session check shared by the English and Russian WebKit suites.
// Exercise the same pencil, key, undo and preview handlers as a musician.
const assert = require('node:assert/strict');

module.exports = async function checkFive(page) {
  const size = page.viewportSize();
  const en = await page.evaluate(() => uiEnglish);
  const title = en ? 'Five notes' : 'Пять нот';
  const click = (s) => page.locator(s).click();
  const snapshot = () => page.evaluate(() => ({ rev: revision, tracks: p.tracks }));
  const keys = () => page.evaluate(() => $$('#fiveKeys button').map((b) => +b.dataset.step));
  const sounding = () => page.evaluate(() => $$('#fiveKeys .sounding').map((b) => +b.dataset.step));
  const idle = () => page.waitForFunction(() => !pending && !dialog.open);
  await page.evaluate(async () => {
    if (dialog.open) dialog.close();
    await newProject();
  });
  await idle();
  const blank = await snapshot();
  await page.setViewportSize({ width: 840, height: 500 });
  await click('#tuning');
  await page.waitForSelector('#ratios [data-interval]');
  assert.equal(await page.locator('#tuneCompare').isVisible(), false);
  assert.equal(await page.locator('#remap').isVisible(), false);
  assert.equal(
    await page.evaluate(() => {
      const buttons = $$('#edoList button, #edoList + .unequal button');
      const top = $('#dialogBody').getBoundingClientRect().top;
      const bottom = $('#hearStep').parentElement.getBoundingClientRect().top;
      return buttons.filter((b) => {
        const r = b.getBoundingClientRect();
        return r.top >= top && r.bottom <= bottom && r.width >= b.scrollWidth;
      }).length;
    }),
    29,
    'All tunings visible above the action row on a compact screen',
  );
  await click('[data-grid="pelog"]');
  await click('#hearStep');
  assert.match(await page.locator('#hearStep').innerText(), /137[,.]90/);
  await page.fill('#edo', '1');
  assert.equal(await page.locator('#hearStep').isDisabled(), true);
  assert.equal(await page.locator('#ratios button').count(), 0);
  await click('[data-edo="24"]');
  await click('#hearStep');
  assert.match(await page.locator('#hearStep').innerText(), /50[,.]00/);
  assert.equal(await page.locator('#dialogError').isVisible(), false);
  assert.deepEqual(await snapshot(), blank);
  await click('#form [type=submit]');
  await idle();
  assert.equal(await page.evaluate(() => p.edo), 24);
  await page.setViewportSize(size);
  assert.equal(await page.locator('#fiveNotes span').textContent(), title);
  const empty = await snapshot();
  await click('#fiveNotes');
  await click('[data-five="lift"]');
  assert.deepEqual(await keys(), [0, 7, 10, 14, 20, 24]);
  // Give the screenshot a short, visible rhythm on the same live keys.
  if (process.env.LADA_PICTURES) {
    for (const key of ['z', 'c', 'v', 'z']) {
      await page.keyboard.press(key, { delay: 125 });
      await page.waitForTimeout(72);
    }
  }
  await page.keyboard.down('x');
  assert.deepEqual(await sounding(), [7]);
  if (process.env.LADA_PICTURES) {
    const dest = en ? 'output/playwright/en' : 'output/playwright';
    await page.locator('#dialog').screenshot({ path: dest + '/five.png', animations: 'disabled' });
  }
  await page.keyboard.down('n');
  assert.deepEqual(await sounding(), [7, 24]);
  await page.keyboard.press('1');
  assert.deepEqual(await sounding(), []);
  assert.deepEqual(await keys(), [0, 6, 10, 14, 20, 24]);
  await page.keyboard.up('n');
  await page.keyboard.up('x');
  await page.keyboard.press('3');
  assert.deepEqual(await keys(), [0, 5, 10, 14, 19, 24]);
  await page.keyboard.press('2');
  await page.keyboard.down('x');
  assert.deepEqual(await sounding(), [7]);
  await page.evaluate(() => window.dispatchEvent(new Event('blur')));
  assert.deepEqual(await sounding(), []);
  await page.keyboard.up('x');
  await click('#fiveKeys button:nth-child(2)');
  await page.waitForFunction(() => !$('#fiveKeys .sounding'));
  assert.deepEqual(await snapshot(), empty);
  if (en) assert.doesNotMatch(await page.innerText('#dialog'), /[а-яё]/i);
  else assert.match(await page.innerText('#dialog'), /Мой мотив/);
  assert.equal(await page.locator('[aria-pressed=true][data-five]').getAttribute('data-five'), 'lift');
  assert.match(await page.locator('#modalName').innerText(), new RegExp(title + ' · 24 EDO'));
  await page.setViewportSize({ width: 840, height: 500 });
  assert.equal(
    await page.evaluate(() => {
      const body = $('#dialogBody');
      return body.scrollWidth <= body.clientWidth + 1 && body.scrollHeight <= body.clientHeight + 1;
    }),
    true,
    'Guide fits the small plug-in viewport',
  );
  await click('#fiveClear');
  assert.equal(await page.locator('#fiveTake').isVisible(), false);
  assert.equal(await page.locator('#fiveTip').isVisible(), true);
  await page.keyboard.press('v');
  await click('#cancel');
  await idle();
  assert.deepEqual(await snapshot(), empty);
  // The dialog can open with step input already enabled. Releasing a
  // preview key outside the dialog must never commit a note to the score.
  await page.evaluate(() => toggleStepEntry());
  await click('#fiveNotes');
  await page.waitForSelector('#fiveKeys button');
  assert.equal(await page.locator('#fiveTake').isVisible(), false);
  await page.keyboard.down('x');
  assert.deepEqual(await sounding(), [6]);
  await page.keyboard.press('Escape');
  await idle();
  await page.keyboard.up('x');
  assert.equal(await page.evaluate(() => stepEntry && !chord.length && !held.size), true);
  await page.evaluate(() => toggleStepEntry());
  assert.deepEqual(await snapshot(), empty);

  // Play a chord and a single note. Audition two different scales,
  // then carry exactly what was heard past the end of the last bar.
  const before = await page.evaluate(async () => {
    const score = p;
    await transport('seek', tickTotal() - 10);
    window.takeReplies = [];
    window.normalRequest = rpc;
    rpc = async (method, args) => {
      const reply = await window.normalRequest(method, args);
      if (method === 'fiveTake') window.takeReplies.push(reply);
      return reply;
    };
    return score;
  });
  await click('#fiveNotes');
  await page.waitForSelector('#fiveKeys button');
  await page.keyboard.down('x');
  await page.keyboard.press('n');
  await page.keyboard.up('x');
  await page.keyboard.press('v');
  assert.equal(await page.locator('#fiveContour i').count(), 3);
  await click('[data-five="low"]');
  await page.waitForFunction(() => window.takeReplies.length === 1);
  await page.keyboard.press('2');
  await click('#fiveReplay');
  await page.waitForFunction(() => window.takeReplies.length === 2);
  const [low, high] = await page.evaluate(() => window.takeReplies.map((r) => r.edits.at(-1).notes));
  assert.deepEqual(
    low.map((n) => n.step),
    [5, 24, 14],
  );
  assert.deepEqual(
    high.map((n) => n.step),
    [7, 24, 14],
  );
  const timing = (n) => [n.start, n.duration];
  assert.deepEqual(low.map(timing), high.map(timing));
  assert.equal(high[0].start, before.bars * before.beats_per_bar * 960 - 10);
  assert.deepEqual(await snapshot(), empty);
  await click('#fiveInsert');
  await idle();
  const after = await page.evaluate(() => {
    rpc = window.normalRequest;
    delete window.normalRequest;
    delete window.takeReplies;
    return { selected: [...selected], notes: current().notes, p, rev: revision };
  });
  assert.equal(after.rev, empty.rev + 1);
  assert.equal(after.selected.length, 3);
  assert.equal(after.p.bars, before.bars + 1);
  assert.deepEqual(after.p.scale, before.scale);
  assert.deepEqual(
    after.notes
      .sort((a, b) => a.id - b.id)
      .map(({ step, start, duration, velocity }) => ({ step, start, duration, velocity })),
    high,
  );
  await page.evaluate(async () => {
    await historyStep(false);
    await transport('seek', 0);
    // Insertion zoomed to the last bar. Bring the first one back into
    // view before testing the pencil on an existing note.
    focusNotes(true);
  });
  assert.deepEqual(await page.evaluate(() => p), before);
  await page.setViewportSize(size);

  await page.evaluate(async () => {
    // An occupied row must remain editable, without entering the key map.
    await writeNotes([{ start: 0, duration: 480, step: 6, fine: 7, velocity: 80 }]);
    select([]);
  });
  const existing = await snapshot();
  const previous = await page.evaluate(() => ({ fold, rows, pianoPrefs }));
  await click('#scale');
  await click('#tryFive');
  await click('[data-five="low"]');
  await click('[data-five="lift"]');
  assert.equal(await page.locator('#dialogError').isVisible(), false);
  await click('#form [type=submit]');
  await idle();
  const applied = await snapshot();
  assert.deepEqual(existing.tracks, applied.tracks);
  assert.equal(applied.rev, existing.rev + 1);
  assert.deepEqual(await page.evaluate(() => p.scale), [0, 7, 10, 14, 20]);
  assert.equal(await page.evaluate(() => rows.includes(6) && !inputRows.includes(6)), true);
  assert.deepEqual(
    await page.evaluate(() => inputRows.slice(firstInputRow(), firstInputRow() + 6)),
    [0, 7, 10, 14, 20, 24],
  );
  await page.keyboard.down('x');
  assert.equal(await page.evaluate(() => held.get('KeyX')?.step), 7);
  await page.keyboard.up('x');
  const at = await page.evaluate(() => {
    centerStep = 6;
    geometry();
    const area = roll.getBoundingClientRect();
    return { x: area.left + xAt(1350), y: area.top + yAt(6) + rowHeight / 2 };
  });
  await page.mouse.click(at.x, at.y);
  await page.waitForFunction(() => current().notes.length === 2);
  assert.deepEqual(await page.evaluate(() => current().notes.map((n) => n.step)), [6, 7]);
  await page.keyboard.press('f');
  assert.deepEqual(await page.evaluate(() => ({ fold, rows, pianoPrefs })), previous);
  await page.evaluate(async () => {
    await historyStep(false);
    await historyStep(false);
  });
  assert.deepEqual((await snapshot()).tracks, existing.tracks);
  assert.deepEqual(await page.evaluate(() => p.scale), []);

  await click('#commands');
  await page.fill('#commandQuery', title);
  await page.keyboard.press('Enter');
  await page.waitForSelector('#fiveRoot');
  // A root in the top half is previewed below A4. Its Hz label must agree.
  await page.selectOption('#fiveRoot', '18');
  assert.match(await page.locator('#fiveRoot option:checked').textContent(), /370[.,]0/);
  await click('[data-five="lift"]');
  assert.deepEqual(await keys(), [-6, 1, 4, 8, 14, 18]);
  await page.keyboard.down('x');
  assert.deepEqual(await sounding(), [1]);
  await click('#fiveAll');
  await page.keyboard.up('x');
  assert.equal(await page.inputValue('#tonic'), '18');
  assert.equal(await page.inputValue('#degrees'), '0 7 10 14 20');
  await click('#cancel');
  await idle();
  assert.equal(await page.evaluate(() => p.tonic), 0);
  await click('#scale');
  await click('#tryFive');
  await page.selectOption('#fiveRoot', '18');
  await click('[data-five="lift"]');
  await click('#form [type=submit]');
  await idle();
  for (let i = 0; i < 6; i++) await page.keyboard.press('BracketLeft');
  await page.keyboard.down('z');
  assert.equal(await page.evaluate(() => held.get('KeyZ')?.step), 18 - 24 * 5);
  await page.keyboard.up('z');
  await page.keyboard.press('f');
  await page.evaluate(() => settings({ edo: 12, temperament: 'meantone', tonic: 3, scale: [] }));
  await click('#scale');
  await click('#tryFive');
  await page.waitForSelector('[data-five="lift"]');
  const gap = await page.evaluate(() =>
    Math.min(
      ...$$('.fiveLine').flatMap((line) => {
        const positions = [...line.children].map((el) => el.getBoundingClientRect());
        return positions.slice(1).map((rect, i) => rect.left - positions[i].right);
      }),
    ),
  );
  assert.ok(gap > 2, 'Meantone labels too close: ' + gap);
  assert.equal(
    await page.evaluate(() => $$('#fiveKeys span').every((s) => s.clientWidth >= s.scrollWidth)),
    true,
    'Cents must fit on the key',
  );
  await click('#cancel');
  await idle();
  console.log(
    'Five notes · ' +
      title +
      ' · keys, replay, insert, extend, undo, blur, step input, compact layout and pencil',
  );
};
