// Real editor/Rust RPC. Work only in a disposable project.
const assert = require('node:assert/strict');

module.exports = async function riftGestures(page, shot) {
  const revisionAtOpen = await page.evaluate(async () => {
    if (dialog.open) dialog.close();
    if (ink.active) toggleContinuum();
    await replaceProject('demo');
    return revision;
  });
  const old = page.viewportSize();
  const open = async () => {
    await page.evaluate(() => document.activeElement?.blur());
    await page.keyboard.press('Shift+KeyI');
    await page.waitForSelector('#rackFind');
    await page.fill('#rackFind', 'rift');
    await page.waitForSelector('[data-unit="lada-rift"][aria-pressed="true"]');
    await page.fill('#rackFind', 'Lada');
    await page.waitForSelector('#rackScan:not(:disabled)');
    await page.keyboard.press('ArrowDown');
    assert.equal(await page.getAttribute('#rackList [aria-pressed=true]', 'data-unit'), 'lada-wave');
    await page.keyboard.press('ArrowUp');
    assert.equal(await page.getAttribute('#rackList [aria-pressed=true]', 'data-unit'), 'lada-rift');
    assert(await page.isHidden('#rackMidi'));
    await page.keyboard.press('Enter');
    await page.waitForSelector('#riftDesk [data-voice="1"]');
    await page.waitForFunction(() => document.querySelector('.riftPoint').title.length > 5);
  };
  await open();
  const point = page.locator('.riftPoint').nth(2);
  const path = () => page.evaluate(() => Array.from(document.querySelectorAll('.riftPoint'), (b) => b.title));
  if (shot) await shot('rift');
  await page.uncheck('#labAuto');
  await require('./qa-sound-drop.cjs')(page, 'rift');
  const presetName = await page.inputValue('#riftName');
  await page.selectOption('#waveGroup', 'forPart');
  await page.waitForFunction(() => document.querySelectorAll('#waveResults [data-voice]').length === 8);
  assert.equal(await page.inputValue('#riftName'), presetName);
  const suggested = page.locator('#waveResults [data-voice]').first();
  const id = +(await suggested.getAttribute('data-voice'));
  const original = await page.evaluate(async (id) => (await rpc('riftList')).find((x) => x.id === id), id);
  await suggested.click();
  await page.waitForSelector('#riftFit[aria-pressed=true]');
  assert.equal(await page.inputValue('#riftName'), original.name);
  const fitted = await page.inputValue('#rift_bloom');
  await page.click('#riftFit');
  assert.equal(+(await page.inputValue('#rift_bloom')), original.patch.bloom);
  await page.click('#riftFit');
  await page.waitForSelector('#riftFit[aria-pressed=true]');
  assert.equal(await page.inputValue('#rift_bloom'), fitted);
  await page.selectOption('#waveGroup', '');
  await page.click('[data-voice="1"]');
  assert.equal(await page.evaluate(() => revision), revisionAtOpen);
  await require('./qa-rift-near.cjs')(page, shot);
  await page.click('#riftFile');
  await page.waitForSelector('#riftFile.hasTimbre');
  assert.match(await page.inputValue('#riftName'), /^WAV · /);
  await require('./qa-rift-drop.cjs')(page);
  await page.click('#riftPlain');
  await page.waitForSelector('#riftFile:not(.hasTimbre)');
  await page.click('#waveUndo');
  await page.waitForSelector('#riftFile.hasTimbre');
  if (shot) await shot('rift-imprint');
  await page.click('[data-voice="1"]');
  await page.click('#riftParts [data-part=hold]');
  await page.click('#riftFile');
  await page.waitForSelector('#riftFile.hasTimbre');
  assert.equal(await page.inputValue('#rift_family'), 'strike');
  assert.equal(+(await page.inputValue('#rift_punch')), 89);
  await page.click('#riftParts [data-part=all]');
  await page.click('[data-voice="1"]');
  assert(await page.isHidden('#riftPlain'));
  const charge = page.locator('#riftCharge');
  assert.equal(await charge.getAttribute('aria-pressed'), 'true');
  await charge.click();
  assert.equal(await charge.getAttribute('aria-pressed'), 'false');
  await page.click('#waveUndo');
  assert.equal(await charge.getAttribute('aria-pressed'), 'true');
  for (const [mode, count] of [
    ['riff', 10],
    ['chords', 8],
    ['burst', 10],
  ]) {
    const recorded = await page.evaluate(async (selected) => {
      const saved = rpc;
      try {
        const result = new Promise((resolve, reject) => {
          rpc = (method, args) => {
            const call = saved(method, args);
            if (method === 'hearSound') call.then(resolve, reject);
            return call;
          };
        });
        $('#labMode').value = selected;
        $('#labMode').dispatchEvent(new Event('change'));
        return await result;
      } finally {
        rpc = saved;
      }
    }, mode);
    assert.equal(recorded.riftNotes.length, count);
    assert(recorded.seconds > 0 && recorded.riftNotes.at(-1)[1] > 1000);
    await page.click('#labPlay');
    assert.equal(await page.evaluate(() => revision), revisionAtOpen);
  }
  await page.evaluate(() => {
    $('#labMode').value = 'note';
  });
  await page.selectOption('#waveGroup', 'object');
  assert.deepEqual(
    await page.locator('#waveResults [data-voice]').evaluateAll((list) => list.map((x) => +x.dataset.voice)),
    [97, 98, 99, 100],
  );
  await page.selectOption('#waveGroup', '');
  for (const query of [
    'выстрел',
    'blast',
    'невесомость',
    'weightless',
    'предметы',
    'object',
    'бокал',
    'накал',
    'charge',
    'космос металл',
    'space metal',
    'призма',
    'поток',
    'шёпот',
    'шепот',
  ]) {
    await page.fill('#waveFind', query);
    await page.waitForSelector('#waveResults [data-voice]');
  }
  await page.fill('#waveFind', '');
  await page.waitForFunction(() => document.querySelectorAll('#waveResults [data-voice]').length === 100);
  for (const [width, height] of [
    [740, 500],
    [860, 560],
    [1200, 780],
  ]) {
    await page.setViewportSize({ width, height });
    await page.waitForTimeout(100);
    const issues = await page.evaluate(() => {
      const keys = [
        '#riftDesk',
        '.riftBody',
        '.riftMain',
        '.riftTitle',
        '.riftNudges',
        '#riftMacros',
        '.studioFoot',
      ];
      return keys.filter((k) => {
        const el = document.querySelector(k);
        return (
          el.scrollWidth > el.clientWidth + 2 ||
          el.scrollHeight > el.clientHeight + 3 ||
          el.getBoundingClientRect().right > innerWidth
        );
      });
    });
    assert.deepEqual(issues, []);
  }
  await page.setViewportSize(old);
  await page.waitForTimeout(120);
  await require('./qa-rift-pad.cjs')(page, shot);
  const start = await path();
  await page.selectOption('#rift_family', 'glass');
  await page.selectOption('#rift_arrival', 'choir');
  await page.click('#riftReverse');
  await page.waitForFunction(
    () => $('#rift_family').value === 'choir' && $('#rift_arrival').value === 'glass',
  );
  await page.click('#waveUndo');
  assert.equal(await page.inputValue('#rift_family'), 'glass');
  await page.click('#riftReset');
  assert.equal(await page.inputValue('#rift_family'), 'strike');
  await page.waitForTimeout(100);
  await page.click('#riftFit');
  await page.waitForSelector('#riftFit[aria-pressed="true"]');
  assert.notEqual(+(await page.inputValue('#rift_bloom')), 56);
  await page.click('#riftFit');
  assert.equal(+(await page.inputValue('#rift_bloom')), 56);
  await point.focus();
  await point.press('Shift+ArrowUp');
  await page.waitForTimeout(90);
  assert.notDeepEqual(await path(), start);
  await page.click('#waveUndo');
  await page.waitForTimeout(100);
  assert.deepEqual(await path(), start);
  await page.click('#waveRedo');
  await page.click('#riftReset');
  await page.waitForTimeout(100);
  assert.deepEqual(await path(), start);
  const canvas = await page.locator('#riftStage').boundingBox();
  const cursor = (x, y, n = 1) =>
    page.mouse.move(canvas.x + canvas.width * x, canvas.y + canvas.height * y, { steps: n });
  await cursor(0.14, 0.68);
  await page.mouse.down();
  await cursor(0.39, 0.17, 9);
  await cursor(0.61, 0.78, 9);
  await cursor(0.92, 0.29, 9);
  await page.mouse.up();
  await page.waitForTimeout(100);
  const drawn = await path();
  assert.notDeepEqual(drawn, start);
  assert.equal(await page.locator('#waveUndo').isDisabled(), false);
  if (shot) await shot('rift-draw');
  await page.click('#waveUndo');
  await page.waitForTimeout(90);
  assert.deepEqual(await path(), start);
  await page.click('#waveRedo');
  await page.waitForTimeout(90);
  assert.deepEqual(await path(), drawn);
  await page.click('#waveTakes button:nth-of-type(2)');
  await page.click('#riftReverse');
  await page.waitForTimeout(90);
  assert.notDeepEqual(await path(), drawn);
  await page.click('#waveTakes button:nth-of-type(1)');
  await page.waitForTimeout(90);
  assert.deepEqual(await path(), drawn);
  await page.click('#riftDesk [data-direction="longer"]');
  await page.waitForFunction(() => +document.querySelector('#rift_bloom').value > 56);
  await page.click('[data-star="9"]');
  await page.click('#waveStars');
  assert.equal(await page.locator('#waveResults [data-voice]').count(), 1);
  await page.click('#waveStars');
  await page.click('[data-voice="9"]');
  assert.equal(await page.inputValue('#riftName'), 'Liquid Lens');
  await page.check('#labAuto');
  await page.locator('#waveHold').click();
  await page.keyboard.press('z');
  await page.keyboard.press('x');
  assert.equal(await page.locator('#waveKeys .pressed').count(), 2);
  await page.locator('#rift_punch').press('ArrowRight');
  await page.waitForTimeout(140);
  await page.keyboard.press('h');
  assert.equal(await page.locator('#waveKeys .pressed').count(), 0);
  assert(await page.isHidden('#dialogError'));
  await page.uncheck('#labAuto');
  await page.click('#waveSave');
  await page.fill('#waveSaveName', 'Smoke / Rift');
  await page.click('#waveCopy');
  await page.waitForSelector('#waveMine[aria-pressed="true"]');
  await page.click('#waveFactory');
  await page.click('[data-voice="50"]');
  await page.click('#waveMine');
  await page.click('#waveResults [data-voice]');
  assert.equal(await page.inputValue('#riftName'), 'Smoke / Rift');
  await page.click('#waveSave');
  await page.click('#wavePlugin');
  await page.waitForSelector('#waveSaveAs', { state: 'hidden' });
  await page.click('#waveFactory');
  await page.click('[data-voice="28"]');
  await page.click('#waveMine');
  await page.click('#waveOpenSound');
  await page.waitForFunction(() => $('#riftName').value === 'Smoke / Rift');
  assert.equal(await page.evaluate(() => revision), revisionAtOpen);
  await page.click('#labApply');
  await page.waitForFunction(() => !dialog.open && current().rift);
  const saved = await page.evaluate(() => current());
  assert.equal(saved.rift.family, 'glass');
  assert(Math.abs(saved.rift.punch - 58.1) < 1e-4);
  assert.equal(saved.wave, undefined);
  assert.equal(saved.patch_name, 'Smoke / Rift');
  await page.click('#choose');
  await page.waitForSelector('#riftDesk [data-voice="1"]');
  assert.equal(await page.inputValue('#riftName'), 'Smoke / Rift');
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => !dialog.open);
  await page.click('#undo');
  await page.waitForFunction(() => !current().rift);
  await page.evaluate(() => replaceProject('demo', { rift: true }));
  assert.deepEqual(await page.evaluate(() => [p.edo, p.tracks.length, p.tracks.every((t) => !!t.rift)]), [
    24,
    6,
    true,
  ]);
  console.log(
    'Rift · instrument chooser, path, fit, history, chord, named copy, portable VST3 sound, atomic apply and undo OK',
  );
};
