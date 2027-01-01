// Run in a new, disposable workspace before testing the combined studio edits.
const assert = require('node:assert/strict');

module.exports = async function waveGestures(page) {
  const size = page.viewportSize();
  const field = (key) => page.locator('#val_' + key);
  const number = async (key) => Number(await field(key).inputValue());
  const tab = (i) => page.click('#waveTabs [data-tab="' + i + '"]');
  const dialog = page.locator('dialog[open]');
  const draw = async (target, dx, dy) => {
    const b = await page.locator(target).boundingBox();
    const x = b.x + b.width / 2,
      y = b.y + b.height / 2;
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + dx, y + dy, { steps: 6 });
    await page.mouse.up();
  };
  const initial = await page.evaluate(() => revision);
  await page.uncheck('#labAuto');
  await require('./qa-sound-drop.cjs')(page,'wave');
  for (const [width, height] of [
    [840, 500],
    [1024, 720],
    [1366, 840],
  ]) {
    await page.setViewportSize({ width, height });
    for (const i of [1, 2, 3, 4, 5, 0]) {
      await tab(i);
      const overflow = await page.evaluate(() => {
        const issues = [];
        for (const selector of [
          '#dialogBody',
          '.waveMain',
          '#wavePage',
          '#waveTabs',
          '.waveManual',
          '#waveDesk',
        ]) {
          const el = $(selector);
          if (el.scrollWidth > el.clientWidth + 1 || el.scrollHeight > el.clientHeight + 1)
            issues.push([selector, el.scrollWidth - el.clientWidth, el.scrollHeight - el.clientHeight]);
        }
        return issues;
      });
      if (i === 1) {
        const clear = await page.evaluate(() =>
          [
            ['#waveEnv', '#lab_attack'],
            ['#waveFilter', '#wave_filter'],
          ].every(([graph, row]) => {
            const box = $(graph).getBoundingClientRect();
            return box.height >= 35 && box.bottom <= $(row).getBoundingClientRect().top + 1;
          }),
        );
        assert(clear, width + '×' + height + ' graphs must clear the controls');
      }
      assert.deepEqual(overflow, [], width + '×' + height + ' page ' + i + ' ' + JSON.stringify(overflow));
    }
  }
  await page.setViewportSize(size);
  await tab(1);
  const cutoff = await number('cutoff'),
    res = await number('res');
  await draw('#waveFilter', 18, -14);
  assert.notEqual(await number('cutoff'), cutoff);
  assert(Math.abs((await number('res')) - res - 14) < 0.2);
  await page.click('#waveUndo');
  assert.equal(await number('cutoff'), cutoff);
  assert.equal(await number('res'), res);
  await page.selectOption('#wave_filter', '4');
  assert.equal(await page.getAttribute('#waveFilter', 'aria-disabled'), 'true');
  await draw('#waveFilter', -22, 24);
  assert.equal(await number('cutoff'), cutoff);
  assert.equal(await number('res'), res);
  await page.click('#waveUndo');
  assert.equal(await page.getAttribute('#waveFilter', 'aria-disabled'), 'false');
  const old = await number('sustain');
  const env = await page.locator('#waveEnv').boundingBox();
  const attack = await number('attack'),
    decay = await number('decay'),
    release = await number('release');
  const scale = (env.width - 96) / Math.max(800, attack + decay + 1450 + release);
  const x = env.x + 66 + scale * (attack + decay + 450);
  const y = env.y + env.height - 10 - (old * (env.height - 20)) / 100;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - 8, { steps: 4 });
  await page.mouse.up();
  assert((await number('sustain')) > old);
  await page.click('#waveUndo');
  assert.equal(await number('sustain'), old);
  await tab(0);
  const start = await number('mix');
  await draw('#lab_mix', 0, -32);
  assert(Math.abs((await number('mix')) - start - 20) < 0.2);
  assert.equal(await page.isEnabled('#waveUndo'), true);
  await page.click('#waveUndo');
  assert.equal(await number('mix'), start);
  await page.click('#waveRedo');
  assert(Math.abs((await number('mix')) - start - 20) < 0.2);
  await page.keyboard.down('Shift');
  await draw('#lab_mix', 0, 36);
  await page.keyboard.up('Shift');
  assert(Math.abs((await number('mix')) - start - 18) < 0.2);
  await draw('#shape_a', 0, 0);
  assert(Math.abs((await number('morph_a')) - 50) < 0.5);
  await page.fill('#waveName', 'Patch 01');
  await page.locator('#waveName').press('Enter');
  await page.click('#waveNext');
  assert.notEqual(await page.inputValue('#waveName'), 'Patch 01');
  await page.click('#waveUndo');
  assert.equal(await page.inputValue('#waveName'), 'Patch 01');
  assert(Math.abs((await number('morph_a')) - 50) < 0.5);
  await page.click('#waveInit');
  assert.equal(await page.inputValue('#waveName'), 'Init');
  await page.click('#waveUndo');
  assert.equal(await page.inputValue('#waveName'), 'Patch 01');
  const step = await page.locator('#waveKeys .on').getAttribute('data-tone');
  await page.locator('#waveKeys .on').press('ArrowRight');
  assert.equal(+(await page.locator('#waveKeys .on').getAttribute('data-tone')), +step + 1);
  assert.match(await page.textContent('#waveNote'), /¢/);
  if (await page.locator('#labPlay.on').count()) await page.click('#labPlay');
  assert(!(await page.isVisible('#dialogError')));
  await page.waitForTimeout(450);
  await require('./qa-wave-keys.cjs')(page);
  await require('./qa-wave-library.cjs')(page);
  await require('./qa-wave-interval.cjs')(page);
  await page.fill('#waveFind', 'carbon 808');
  await page.locator('#waveFind').press('Enter');
  await page.click('[data-star="8"]');
  await page.click('#waveStars');
  await page.fill('#waveFind', '');
  assert.equal(await page.locator('#waveResults [data-voice]').count(), 1);
  assert.deepEqual(await page.evaluate(() => rpc('waveFavorites')), [8]);
  await page.click('[data-star="8"]');
  await page.click('#waveResetSearch');
  assert.equal(await page.locator('#waveResults [data-voice]').count(), 208);
  await page.click('#closeDialog');
  await dialog.waitFor({ state: 'hidden' });
  assert.equal(await page.evaluate(() => revision), initial);
  await page.evaluate(() => connectMcp());
  await page.selectOption('#mcpAccess', 'wave-review');
  await page.click('[data-setup="json"]');
  const config = JSON.parse(await page.textContent('#mcpText')).mcpServers['lada-wave'];
  assert.deepEqual(config.args.slice(0, 4), ['mcp', '--wave', '--review-only', '--workspace']);
  await page.selectOption('#mcpAccess', 'wave');
  await page.click('[data-setup="codex"]');
  const command = await page.textContent('#mcpText');
  assert.match(command, /mcp add lada-wave .* mcp --wave --workspace /);
  assert(!command.includes('--review-only'));
  await page.click('[data-setup="task"]');
  assert.match(await page.textContent('#mcpText'), /wave_patch/);
  await page.click('#closeDialog');
  assert.equal(await page.evaluate(() => revision), initial);
  await page.click('#rackOpen');
  await page.dblclick('[data-unit="lada-wave"]');
  await page.waitForSelector('#waveDesk');
  console.log(
    'Wave • six pages at three sizes, dial precision, morph, local history, stars and both Wave MCP modes',
  );
};
