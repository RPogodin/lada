// Real pointer events against the starter project in both localizations. View
// gestures must never advance the revision or change the note selection.
const assert = require('node:assert/strict');

module.exports = async function workspace(page) {
  const size = page.viewportSize();
  const previous = await page.evaluate(() => ({
    rev: revision,
    ids: [...selected],
    trackID,
    centerStep,
    span,
    scrollXTick,
    rowHeight,
    range: ink.range,
    center: ink.center,
  }));
  const idle = async () =>
    page.waitForFunction(
      () =>
        Math.abs(roll.getBoundingClientRect().width - W) < 1 &&
        Math.abs(roll.getBoundingClientRect().height - H) < 1 &&
        !repaint,
    );
  await idle();
  const layoutErrors = [];
  for (const width of [840, 900, 951, 1000, 1081, 1140, 1211, 1251, 1301, 1330, 1360, 1366, 1440]) {
    await page.setViewportSize({ width, height: width < 1000 ? 500 : 840 });
    await idle();
    const clipped = await page.evaluate(() => {
      return ['header', '.toolbar', 'footer', '#tuning b', '#scale span', 'aside .strip'].filter((s) => {
        const el = $(s);
        return el.scrollWidth > el.clientWidth + 1;
      });
    });
    if (clipped.length) layoutErrors.push([width, clipped]);
  }
  assert.deepEqual(layoutErrors, [], 'Clipped workspace controls ' + JSON.stringify(layoutErrors));
  await page.setViewportSize({ width: 840, height: 500 });
  await page.click('#sideToggle');
  await idle();
  assert.ok(await page.evaluate(() => $('#scale span').scrollWidth <= $('#scale span').clientWidth + 1));
  await page.click('#sideToggle');
  await page.setViewportSize({ width: 1366, height: 840 });
  await idle();
  const w = await page.evaluate(() => W);
  await page.hover('#ghosts');
  assert.equal(await page.textContent('#hover'), await page.getAttribute('#ghosts', 'title'));
  const layered = await page.getAttribute('#ghosts', 'aria-pressed');
  await page.click('#ghosts');
  assert.notEqual(await page.getAttribute('#ghosts', 'aria-pressed'), layered);
  await page.click('#ghosts');
  assert.equal(await page.getAttribute('#ghosts', 'aria-pressed'), layered);
  const initialLabel = await page.locator('#sideToggle').getAttribute('aria-label');
  await page.click('#sideToggle');
  await idle();
  assert.ok(await page.evaluate(() => W > 1200));
  assert.equal(await page.locator('#sideToggle').getAttribute('aria-expanded'), 'false');
  assert.notEqual(await page.locator('#sideToggle').getAttribute('aria-label'), initialLabel);
  await page.locator('.track .pick').nth(1).click();
  assert.notEqual(await page.evaluate(() => trackID), previous.trackID);
  await page.locator('.track .pick').first().click();
  await page.keyboard.press('Meta+b');
  await idle();
  assert.equal(await page.evaluate(() => W), w);
  assert.equal(await page.locator('#sideToggle').getAttribute('aria-label'), initialLabel);
  assert.ok(
    await page.evaluate(() =>
      $$('.partPreview').every((c) =>
        c
          .getContext('2d')
          .getImageData(0, 0, c.width, c.height)
          .data.some((v) => v),
      ),
    ),
  );
  const drag = async (x, y, dx, dy = 0) => {
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + dx, y + dy, { steps: 4 });
    await page.mouse.up();
    await idle();
  };
  for (const continuum of [false, true]) {
    if (continuum) await page.click('#inkToggle');
    await idle();
    assert.equal(await page.locator('#stepRoll').getAttribute('aria-pressed'), String(!continuum));
    const box = await page.evaluate(() => {
      scrollXTick = tickTotal() / 4;
      span = tickTotal() / 2;
      geometry();
      draw();
      const rect = roll.getBoundingClientRect();
      return {
        x: rect.x + KEYS,
        y: rect.y + (END + H) / 2,
        w: viewWidth(),
        total: tickTotal(),
        grip: rect.y + BOTTOM + 3,
        height: VEL,
      };
    });
    const { x, y, w: width, total } = box;
    await page.mouse.move(x + width * 0.75, y);
    await page.mouse.down();
    await page.mouse.move(x + width * 0.6, y);
    await page.waitForSelector('#hint:not([hidden])');
    await page.keyboard.press('Escape');
    await page.mouse.up();
    await idle();
    assert.deepEqual(await page.evaluate(() => [scrollXTick, span]), [total / 4, total / 2]);
    await drag(x + width * 0.4, y, width * 0.1);
    const [pan, visible] = await page.evaluate(() => [scrollXTick, span]);
    assert.ok(Math.abs(pan / total - 0.35) < 0.005, 'Overview must keep the grab offset');
    assert.equal(visible, total / 2);
    await drag(x + width * 0.85, y, -width * 0.15);
    const [left, shrunk] = await page.evaluate(() => [scrollXTick, span]);
    assert.equal(left, pan);
    assert.ok(Math.abs(shrunk / total - 0.35) < 0.005);
    await drag(x + width * 0.35, y, width * 0.12);
    const [moved, final] = await page.evaluate(() => [scrollXTick, span]);
    assert.ok(Math.abs(moved + final - (left + shrunk)) < 0.01);
    assert.ok(Math.abs(final / total - 0.23) < 0.005);
    await page.mouse.dblclick(x + width * 0.6, y);
    await idle();
    assert.deepEqual(await page.evaluate(() => [scrollXTick, span]), [0, total]);
    await drag(x + width * 0.5, box.grip, 0, -36);
    assert.equal(await page.evaluate(() => VEL), box.height + 36);
    await page.mouse.dblclick(x + width * 0.5, box.grip - 36);
    await idle();
    assert.equal(await page.evaluate(() => VEL), box.height);
    if (!continuum) {
      const empty = await page.evaluate(() => {
        for (let y = TOP + rowHeight / 2; y < BOTTOM; y += rowHeight) {
          const x = KEYS + 100;
          if (!hit(x, y))
            return [roll.getBoundingClientRect().left + x, roll.getBoundingClientRect().top + y];
        }
      });
      await page.mouse.move(...empty);
      assert.equal(await page.evaluate(() => rollPreview?.id), 0);
    }
  }
  await page.click('#stepRoll');
  await idle();
  assert.equal(await page.evaluate(() => ink.active), false);
  assert.deepEqual(await page.evaluate(() => [revision, trackID, [...selected]]), [
    previous.rev,
    previous.trackID,
    previous.ids,
  ]);
  await page.click('#analyze');
  await page.waitForSelector('[data-compare-edo="24"]');
  const errors = await page.evaluate(() =>
    $$('#retuneChart i').map((i) => parseFloat(i.style.getPropertyValue('--ratio'))),
  );
  assert.ok(
    errors.length > 10 && errors.every((v, i) => v >= 0 && v <= 100.001 && (!i || v >= errors[i - 1])),
  );
  await page.click('[data-compare-edo="24"]');
  await page.waitForSelector('#abTarget');
  assert.equal(await page.inputValue('#abTarget'), '24');
  await page.click('#closeDialog');
  await page.waitForFunction(() => !dialog.open && !pending);
  assert.equal(await page.evaluate(() => revision), previous.rev);
  await page.setViewportSize(size);
  await idle();
  await page.evaluate((s) => {
    span = s.span;
    scrollXTick = s.scrollXTick;
    centerStep = s.centerStep;
    rowHeight = s.rowHeight;
    ink.center = s.center;
    ink.range = s.range;
    geometry();
    draw();
  }, previous);
  console.log(
    'Workspace · track previews, compact sidebar, roll modes, overview, lane height and pointer preview',
  );
};
