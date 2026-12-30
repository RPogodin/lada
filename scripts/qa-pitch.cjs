const assert = require('node:assert/strict');

module.exports = async function checkReviewPitches(page, mcp) {
  const { en, rev, before } = await page.evaluate(async () => {
    if (dialog.open) dialog.close();
    await newProject();
    await settings({ edo: 7, temperament: 'just', scale: [], tonic: 0 });
    await writeNotes([{ step: 2, start: 0, duration: 960, velocity: 93 }]);
    return { en: uiEnglish, rev: revision, before: p };
  });
  const a = en ? 'Just major' : 'Чистый мажор';
  const b = en ? 'Pythagorean' : 'Пифагорейский';
  mcp('propose', {
    revision: rev,
    review_id: mcp('collaboration', {}).review.id,
    from: 0,
    to: 1920,
    takes: [
      {
        name: en ? 'Brighter third' : 'Выше терция',
        description: '5/4 → 81/64',
        edits: [{ op: 'settings', edo: 7, temperament: 'pythagorean' }],
      },
      {
        name: en ? 'Bend' : 'Изгиб',
        description: en ? 'Hold the attack' : 'Оставить атаку',
        edits: [
          {
            op: 'bend',
            track: 1,
            ids: [1],
            points: [
              { at: 0.25, cents: -50 },
              { at: 0.5, cents: 0 },
            ],
          },
        ],
      },
      ...[-1, 1].map((steps) => ({
        name:
          (en
            ? 'A longer name to test the width of the proposal strip '
            : 'Длинное название для проверки размера кнопки на панели ') + steps,
        description: '',
        edits: [{ op: 'shift', track: 1, ids: [1], steps }],
      })),
    ],
  });
  const current = mcp('collaboration', {}).review;
  assert.equal(current.takes[0].temperament, 'pythagorean');
  const map = (take_index) =>
    mcp('piano_roll', { revision: rev, review_id: current.id, take_index }).pitch_changes_in_view;
  const third = map(0);
  assert.equal(third.count, 1);
  assert.equal(third.notes[0].base_delta_cents, 21.5063);
  assert.equal(third.notes[0].attack_delta_cents, 21.5063);
  const curve = map(1).notes[0];
  assert.deepEqual(
    [curve.base_delta_cents, curve.attack_delta_cents, curve.peak_delta_cents, curve.peak_at],
    [0, 0, -50, 0.25],
  );
  const size = page.viewportSize();
  await page.setViewportSize({ width: 840, height: 500 });
  await page.waitForSelector('#mcp.on');
  await page.click('#mcp');
  await page.waitForSelector('#reviewDiff[data-index="0"]');
  assert.deepEqual(
    (await page.locator('.take h3').allTextContents()).map((s) => s.split(' · ').at(-1)),
    [a, b, a, a, a],
  );
  const label = await page.innerText('#reviewDiff');
  assert.ok(label.includes(b) && label.includes(en ? '#1 +21.51 ¢' : '#1 +21,51 ¢'), label);
  assert.doesNotMatch(await page.innerText('#dialog'), /7 EDO/);
  assert.equal(await page.locator('#reviewQuick button').count(), 5);
  assert.ok(
    await page.evaluate(() => {
      const body = $('#dialogBody');
      const labels = $$('#reviewQuick span');
      return (
        body.scrollWidth <= body.clientWidth + 1 &&
        $('#reviewQuick').getBoundingClientRect().top > 0 &&
        labels[0].clientWidth >= labels[0].scrollWidth &&
        [...labels].every((s) => s.clientWidth >= 28)
      );
    }),
  );
  await page.click('[data-hear="-1"]');
  await page.waitForSelector('#reviewDiff[data-index="-1"]');
  await page.waitForSelector('[data-listen="-1"].on');
  await page.keyboard.press('5');
  await page.waitForSelector('#reviewDiff[data-index="3"]');
  await page.keyboard.press('2');
  await page.keyboard.press('1');
  await page.keyboard.press('3');
  await page.waitForSelector('#reviewDiff[data-index="1"]');
  await page.waitForSelector('[data-hear="1"][aria-current="true"]');
  assert.match(await page.innerText('#reviewDiff'), en ? /#1 peak -50 ¢/ : /#1 пик -50 ¢/);
  await page.keyboard.press('0');
  await page.waitForFunction(() => !comparing && !$('[data-listen].on'));
  await page.locator('#feedback').focus();
  await page.keyboard.type('1230');
  assert.equal(await page.inputValue('#feedback'), '1230');
  assert.equal(await page.evaluate(() => comparing), false);
  assert.equal(await page.locator('#reviewDiff').getAttribute('data-index'), '1');
  await page.click('[data-inspect="-1"]');
  await page.waitForSelector('#reviewDiff[data-index="-1"]');
  assert.doesNotMatch(await page.innerText('#reviewDiff'), /¢/);
  await page.click('#decline');
  await page.waitForFunction(() => !dialog.open);
  await page.setViewportSize(size);
  assert.deepEqual(await page.evaluate(() => p), before);
  console.log('Pitch comparison · unequal presets, 81/80 change, bend peak, shortcuts and text input');
};
