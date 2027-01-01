// An inbox review should let the musician examine and change a copy
// without inadvertently accepting it or touching the submitted variants.
const assert = require('node:assert/strict');
module.exports = async function reviewRift(page, mcp, shot) {
  const base = await page.evaluate(() => ({
    revision,
    track: current().id,
    count: current().notes.length,
    rift: !!current().rift,
  }));
  const current = mcp('collaboration', {}).review;
  const search = mcp('instruments', { source: 'rift', id: 10 });
  assert.equal(search.instruments[0].name, 'Cut Crystal');
  const review = mcp('propose', {
    revision: base.revision,
    review_id: current.id,
    takes: [1, 10].map((preset, i) => ({
      name: ['A · Rift', 'B · Glass'][i],
      description: 'Test <' + i + '>',
      edits: [{ op: 'rift', track: base.track, preset }],
    })),
  });
  assert.equal(review.takes[1].rift_track, base.track);
  await page.waitForFunction((id) => lastReview === id, review.id);
  await page.evaluate(() => mcpPanel());
  await page.waitForSelector('[data-wave-review="1"]');
  assert.equal(await page.locator('[data-offer="-1"] .riftOffer svg').count(), Number(base.rift));
  assert.equal(await page.locator('.riftOffer svg').count(), 2 + Number(base.rift));
  if (shot) await shot('rift-offers');
  await page.click('[data-hear="0"]');
  await page.waitForSelector('[data-hear="0"][aria-pressed="true"]');
  await page.click('#stopCompare');
  await page.fill('#feedback', 'A · сохранить');
  await page.click('[data-wave-review="1"]');
  await page.waitForSelector('#riftDesk [data-voice="take-1"].on');
  assert.equal(await page.inputValue('#riftName'), 'Cut Crystal');
  await page.click('[data-voice="take-0"]');
  await page.click('#riftReverse');
  await page.waitForFunction(() => !document.querySelector('#riftReset')?.disabled);
  await page.click('#labApply');
  await page.waitForFunction(() => document.querySelector('#feedback')?.value === 'A · сохранить');
  assert.equal(await page.evaluate(() => revision), base.revision);
  await page.click('[data-accept="0"]');
  await page.waitForFunction(() => !dialog.open && !pending);
  const applied = await page.evaluate(() => ({
    name: current().patch_name,
    first: current().rift?.path[0],
    count: current().notes.length,
  }));
  assert.deepEqual(applied, { name: 'Event Horizon', first: [94, 68], count: base.count });
  console.log('Rift · comparison, editable private copy and original proposal acceptance OK');
};
