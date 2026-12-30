// An agent can propose sounds for an empty, unselected track. Playing a
// proposed sound or saving a personal variation must never accept it.
const assert = require('node:assert/strict');

module.exports = async function waveReview(page, mcp, shot) {
  const size = page.viewportSize();
  const base = await page.evaluate(async () => {
    await newProject();
    await edit('Review', [{ op: 'add_track', name: 'Wave <test>', instrument: 201 }]);
    return { revision, track: current().id, target: p.tracks.find((v) => v.id !== current().id).id };
  });
  const patch = (preset) => ({ op: 'wave', track: base.target, preset });
  const review = mcp('propose', {
    revision: base.revision,
    review_id: mcp('collaboration', {}).review.id,
    takes: [
      { name: '<A> & 1', description: 'Chime', edits: [patch(193)] },
      { name: 'Choice B', description: 'Spring', edits: [patch(197)] },
    ],
  });
  assert.equal(review.takes[0].wave_track, base.target);
  await page.waitForFunction((id) => lastReview === id, review.id);
  await page.evaluate(() => mcpPanel());
  await page.waitForSelector('[data-wave-review="0"]');
  assert.equal(await page.locator('[data-wave-review]').count(), 2);
  await page.waitForFunction(
    () =>
      $$('.waveOffer canvas').length === 4 &&
      $$('.waveOffer canvas').every((el) => el.getContext('2d').getImageData(1, 1, 1, 1).data[3]),
  );
  assert.equal(await page.inputValue('#waveReviewMode'), 'note');
  await page.keyboard.press('2');
  await page.waitForSelector('[data-hear="0"][aria-pressed=true]');
  await page.keyboard.press('3');
  await page.waitForSelector('[data-hear="1"][aria-pressed=true]');
  await page.keyboard.press('0');
  assert.equal(await page.locator('#waveOffers .on').count(), 0);
  const memo = 'Keep <A> · оставить';
  await page.fill('#feedback', memo);
  if (shot) await shot('review-choices');
  await page.click('[data-wave-review="1"]');
  await page.waitForSelector('[data-voice="take-1"].on');
  assert.equal(await page.inputValue('#waveName'), 'Half Moon');
  assert.equal(await page.textContent('[data-voice="take-0"] span'), '<A> & 1');
  assert.equal(await page.getAttribute('#waveProposals', 'aria-pressed'), 'true');
  await page.setViewportSize({ width: 840, height: 500 });
  await page.waitForTimeout(100);
  if (shot) await shot('review-wave');
  assert(
    await page.evaluate(() =>
      $$('.waveSources button, .waveSources, .waveMain, #waveTabs, #wavePage').every(
        (el) => el.clientWidth + 1 >= el.scrollWidth && el.clientHeight + 1 >= el.scrollHeight,
      ),
    ),
  );
  await page.keyboard.press('h');
  await page.keyboard.press('z');
  await page.waitForSelector('#waveKeys .pressed');
  await page.keyboard.press('ArrowUp');
  await page.waitForFunction(() => $('#waveName')?.value === 'Twin Pines');
  await page.click('#waveTune');
  assert.equal(await page.inputValue('#waveRatio'), '3:2');
  await page.click('[data-ratio="7:6"]');
  await page.click('#waveSave');
  await page.fill('#waveSaveName', 'Agent copy');
  await page.click('#waveCopy');
  await page.waitForSelector('#waveMine[aria-pressed="true"]');
  await page.click('#waveProposals');
  await page.click('[data-voice="take-0"]');
  assert.equal(await page.inputValue('#waveRatio'), '3:2');
  await page.click('#labApply');
  await page.waitForFunction(() => $('#feedback')?.value.length);
  assert.equal(await page.inputValue('#feedback'), memo);
  assert.equal(await page.evaluate(() => current().id), base.track);
  assert.equal(await page.evaluate(() => revision), base.revision);
  assert.equal(mcp('collaboration', {}).review.status, 'proposed');
  await page.click('[data-wave-review="0"]');
  await page.waitForSelector('#waveDesk');
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => $('#feedback')?.value.length);
  assert.equal(await page.inputValue('#feedback'), memo);
  await page.click('[data-accept="0"]');
  await page.waitForFunction(() => !dialog.open && !pending);
  const receipt = mcp('collaboration', {}).review;
  assert.equal(receipt.status, 'accepted');
  assert.equal(receipt.feedback, memo);
  assert.equal(
    await page.evaluate((id) => p.tracks.find((t) => t.id === id).patch_name, base.target),
    'Twin Pines',
  );
  await page.setViewportSize(size);
  const mixed = mcp('propose', {
    revision: base.revision + 1,
    review_id: review.id,
    takes: [
      { name: 'Color', description: 'Chime', edits: [patch(197)] },
      {
        name: 'Timing',
        description: 'Also changes the tempo',
        edits: [patch(8), { op: 'settings', bpm: 87 }],
      },
    ],
  });
  assert(!mixed.takes[1].wave_track);
  await page.waitForFunction((id) => lastReview === id, mixed.id);
  await page.evaluate(() => mcpPanel());
  await page.waitForSelector('#reviewGraph');
  assert.equal(await page.locator('[data-wave-review]').count(), 1);
  await page.click('[data-wave-review="0"]');
  await page.waitForSelector('#waveDesk');
  await page.click('#labApply');
  await page.waitForSelector('#reviewGraph');
  await page.click('#decline');
  await page.waitForFunction(() => !dialog.open && !pending);
  const fresh = await page.evaluate(async ({ target }) => {
    await edit('Note on second track', [
      { op: 'write', track: target, notes: [{ start: 0, step: -5, duration: 960 }] },
    ]);
    return revision;
  }, base);
  const variants = mcp('propose', {
    revision: fresh,
    review_id: mixed.id,
    takes: [193, 194, 197, 208].map((preset, i) => ({
      name: 'Variation ' + (i + 1),
      description: 'Try this sound in a phrase',
      edits: [{ ...patch(preset), name: 'New ' + i }],
    })),
  });
  await page.waitForFunction((id) => lastReview === id, variants.id);
  await page.evaluate(() => mcpPanel());
  assert.equal(await page.inputValue('#waveReviewMode'), 'track');
  await page.keyboard.press('5');
  await page.waitForSelector('[data-hear="3"][aria-pressed=true]');
  await page.selectOption('#waveReviewMode', 'mix');
  await page.click('[data-hear="-1"]');
  await page.waitForSelector('[data-hear="-1"][aria-pressed=true]');
  if (shot) await shot('review-four');
  await page.fill('#feedback', memo);
  await page.click('#waveReviewMap');
  await page.waitForSelector('#reviewGraph');
  assert.equal(await page.inputValue('#feedback'), memo);
  await page.click('#decline');
  await page.waitForFunction(() => !dialog.open && !pending);
  assert.equal(await page.evaluate(() => revision), fresh);
  console.log(
    'Wave • keyboard review on a blank second track, edits saved separately, feedback preserved until explicit acceptance',
  );
};
