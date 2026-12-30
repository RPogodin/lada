// Choose a reference by track ID. Track names can be long, duplicated or contain markup.
const assert = require('node:assert/strict');

module.exports = async function checkBass(page) {
  const size = page.viewportSize();
  const en = await page.evaluate(() => uiEnglish);
  const title = 'Sub <808> & B — 123456789012345678901234567890';
  await page.evaluate(async (name) => {
    if (dialog.open) dialog.close();
    await newProject();
    await settings({ edo: 24, tonic: 0, scale: [] });
    await edit('Bass test', [
      { op: 'phrase', track: 1, at: 0, unit: 480, steps: [6, 14, 10, 12], gate: 0.9 },
      { op: 'add_track', name, instrument: 2 },
      { op: 'phrase', track: 2, at: 0, unit: 960, steps: [-24, -20], gate: 1 },
    ]);
    selectTrack(1);
    select(current().notes.map((n) => n.id));
  }, title);
  const score = () => page.evaluate(() => p);
  const before = await score();
  const lift = '[data-variation=lift]';
  const root = page.locator('#varRoot');
  await page.setViewportSize({ width: 840, height: 500 });
  await page.click('#varButton');
  await page.waitForSelector(lift);
  assert.equal(await root.inputValue(), '0');
  assert.match(await page.innerText(lift), /1 \/ 4/);
  const track = 'bass-' + before.tracks[1].id;
  await root.selectOption(track);
  await page.waitForFunction(() => /4 (of|из) 4/.test(document.querySelector('#varHint')?.textContent));
  const anchor = page.locator('option[value="' + track + '"]');
  assert.equal(await anchor.textContent(), '2 · ' + title);
  assert.equal(await page.innerText('label[for=varRoot]'), en ? 'Bass' : 'Бас');
  assert.match(await page.innerText(lift), /2 \/ 4/);
  assert.match(await page.innerText('#varHint'), en ? /Steady bass.*notes\./ : /Бас звучит под/);
  assert.match(await page.getAttribute(lift, 'title'), en ? /from bass/ : /от баса/);
  const geometry = await page.evaluate(() => {
    const b = $('#form [type=submit]').getBoundingClientRect();
    const h = $('#varRoot').closest('.row');
    return [
      b.bottom <= innerHeight,
      h.scrollWidth <= h.clientWidth + 1,
      $('#dialogBody').scrollWidth <= $('#dialogBody').clientWidth + 1,
    ];
  });
  assert.deepEqual(geometry, [true, true, true]);
  await page.click(lift);
  await page.waitForSelector(lift + '[aria-pressed=true]');
  assert.deepEqual(await score(), before);
  await page.click('#form [type=submit]');
  await page.waitForFunction(() => !pending && !dialog.open);
  const changed = await score();
  assert.deepEqual(
    changed.tracks[0].notes.map((n) => n.step),
    [7, 14, 11, 12],
  );
  assert.deepEqual(changed.tracks[1], before.tracks[1]);
  assert.equal(changed.tonic, before.tonic);
  await page.evaluate(() => historyStep(false));
  assert.deepEqual(await score(), before);
  await page.setViewportSize(size);
  console.log('Bass reference · compact selector, stable coverage, mix, two different roots and undo');
};
