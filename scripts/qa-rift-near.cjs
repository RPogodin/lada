// A custom hybrid is a good blind check for the attack/hold rankings.
const assert = require('node:assert/strict');

module.exports = async function checkRelated(page, shot) {
  const part = (id) => page.click(`#riftParts [data-part=${id}]`);
  const title = () => page.inputValue('#riftName');
  const select = (id) => page.click(`#waveResults [data-voice="${id}"]`);
  const ids = () =>
    page.locator('#waveResults [data-voice]').evaluateAll((list) => list.map((b) => +b.dataset.voice));
  const ready = () => page.waitForSelector('#riftSimilar[aria-pressed=true]:not([aria-busy])');
  const idle = () =>
    page.evaluate(async () => {
      if (typeof unitRequest === 'function') await writing;
    });
  const hz = () => page.textContent('#wavePitch');
  await part('all');
  await page.selectOption('#waveGroup', 'blast');
  assert.equal((await ids()).length, 12);
  await select(73);
  await part('hold');
  await page.selectOption('#waveGroup', 'weightless');
  assert.equal((await ids()).length, 12);
  await select(65);
  await page.selectOption('#waveGroup', '');
  await page.waitForFunction(() => document.querySelector('#riftName').value === 'Reactor → Star Chart');
  await idle();
  const pitch = await hz();
  await page.click('#riftSimilar');
  await ready();
  assert.equal((await ids())[0], 65);
  await part('attack');
  await ready();
  assert.equal((await ids())[0], 73);
  await part('all');
  await ready();
  const order = await ids();
  assert.equal(order.length, 100);
  assert.notDeepEqual(order.slice(0, 4), [1, 2, 3, 4]);
  if (shot) await shot('rift-near');
  await select(49);
  await idle();
  assert.equal(await title(), 'Underpass');
  assert.equal(await hz(), pitch);
  assert.deepEqual(await ids(), order);
  await page.click('#riftReference');
  await idle();
  assert.equal(await title(), 'Reactor → Star Chart');
  assert.equal(await page.inputValue('#rift_family'), 'flux');
  assert.equal(await page.inputValue('#rift_arrival'), 'prism');
  await page.click('#riftSimilar');
  assert.deepEqual((await ids()).slice(0, 4), [1, 2, 3, 4]);
  await select(1);
  await page.click('#riftSimilar');
  await ready();
  const withoutSelf = await ids();
  assert.equal(withoutSelf.length, 99);
  assert(!withoutSelf.includes(1));
  assert.equal(await title(), 'Event Horizon');
  await page.click('#riftSimilar');
  assert.equal((await ids()).length, 100);
  console.log('Rift · search by sound, independent halves, pinned reference and pitch OK');
};
