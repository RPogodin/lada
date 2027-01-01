// Exercise the real WebKit gestures, the score transaction and the shared
// editor snapshot. A view change must leave the score byte-for-byte intact.
const assert = require('node:assert/strict');
module.exports = async function checkContinuum(page, mcp) {
  const size = page.viewportSize();
  const en = await page.evaluate(() => uiEnglish);
  const idle = async () => {
    await page.waitForFunction(() => !pending && !drag && !ink.tween && !repaint && !dialog.open);
  };
  const notes = () => page.evaluate(() => current().notes);
  const click = async (selector) => {
    await page.click(selector);
    await idle();
  };
  const axis = async (value) => {
    await page.selectOption('#inkAxis', value);
    await idle();
  };
  const screen = async (points) =>
    page.evaluate((points) => {
      const rect = roll.getBoundingClientRect();
      return points.map(([t, c, z = 0]) => {
        const pt = inkProjected(t, c, z);
        return [rect.left + pt.x, rect.top + pt.y];
      });
    }, points);
  const brush = async (path) => {
    await page.mouse.move(...path[0]);
    await page.mouse.down();
    for (const pt of path.slice(1)) await page.mouse.move(...pt, { steps: 5 });
    await page.mouse.up();
    await idle();
  };
  const paintLine = async (path) => brush(await screen(path));
  const vertical = async (t, c, z, delta) => {
    const [pt] = await screen([[t, c, z]]);
    const h = await page.evaluate(() => inkDY());
    await brush([pt, [pt[0], pt[1] - (h * delta) / 127]]);
  };
  const fits = async () =>
    assert.deepEqual(
      await page.evaluate(() =>
        ['#inkBar', '.toolbar', '#editor'].filter((id) => {
          const el = $(id);
          return el.scrollWidth > el.clientWidth + 1;
        }),
      ),
      [],
    );
  await page.evaluate(async () => {
    if (dialog.open) dialog.close();
    if (keysOpen) toggleKeyDock();
    if (ink.active) toggleContinuum();
    await newProject();
    await settings({ edo: 24, tonic: 0, scale: [0, 4, 7, 10, 14, 17, 20], bars: 2 });
    select([]);
    roll.focus();
  });
  await page.keyboard.press('6');
  await idle();
  assert.equal(await page.getAttribute('#inkToggle', 'aria-pressed'), 'true');
  await page.evaluate(() => {
    focusNotes(true);
  });
  await idle();
  await fits();
  if (en) assert.doesNotMatch(await page.innerText('#inkBar'), /[а-яё]/i);
  await paintLine([
    [240, -122],
    [630, 130],
    [1050, 58],
    [1390, -20],
    [2050, 90],
    [2540, 248],
    [2930, 155],
  ]);
  const first = (await notes())[0];
  assert.ok(first?.bend?.length >= 3, 'freehand gesture');
  assert.equal(first.modulation.blend, true);
  const cents = (n) => n.step * 50 + n.fine + (n.bend?.[0]?.at === 0 ? n.bend[0].cents : 0);
  assert.ok(Math.abs(cents(first) + 122) < 4);
  assert.ok(Math.abs(cents(first) % 50) > 10);
  await page.selectOption('#inkNib', 'line');
  await paintLine([
    [3450, -340],
    [380, -340],
  ]);
  const pair = await notes();
  assert.equal(pair.length, 2, 'right-to-left stroke');
  assert.ok(Math.abs(cents(pair[1]) + 340) < 4);
  await page.selectOption('#inkNib', 'brush');
  await page.evaluate(() => select([]));
  await axis('level');
  assert.deepEqual(await notes(), pair);
  assert.ok(await page.evaluate(() => inkDY() > 40 && $('#inkXY').hidden));
  assert.deepEqual(await page.locator('#inkAxis option').evaluateAll(nodes=>nodes.map(n=>n.value)),['','level','pan']);
  const angles=()=>page.evaluate(()=>[ink.yaw,ink.elevation]);
  const home=await angles(), [pivot]=await screen([[1950,0,127]]);
  await page.keyboard.down('Control');
  await brush([pivot,[pivot[0]-120,pivot[1]-38]]);
  await page.keyboard.up('Control');
  assert.notDeepEqual(await angles(),home);
  assert.deepEqual(await notes(),pair);
  assert(await page.evaluate(()=>{
    const r=inkProjected(1875,41,127),q=reliefUnproject(r.x,r.y);
    return Math.abs(q.tick-1875)<1e-6&&Math.abs(q.cents-41)<1e-6;
  }));
  await page.keyboard.press('BracketLeft');
  assert.equal(await page.inputValue('#inkRadius'),'48');
  await page.selectOption('#inkScope','one');
  await vertical(1200, -340, 127, -34);
  const one = await notes();
  assert.deepEqual(one[0], pair[0]);
  const curve = one[1].modulation.level;
  assert.ok(curve?.length>=6 && curve.length<=66,'soft brush shoulders');
  assert.ok(Math.abs(Math.min(...curve.map(x=>x.value))*80/127-46)<3);
  assert.equal(curve[0].value,127);
  assert.equal(curve.at(-1).value,127);
  assert.deepEqual({ ...one[1], modulation: pair[1].modulation }, pair[1]);
  await page.click('#inkPoints');
  assert.equal(await page.inputValue('#curveOther'), 'level');
  assert.equal(await page.inputValue('#bendValue'),'80');
  await page.fill('#bendValue', '105.5');
  await page.press('#bendValue', 'Tab');
  await click('#form [type=submit]');
  const numeric = await notes();
  assert.equal(numeric[1].modulation.level.at(-1).value,105.5*127/80);
  await click('#inkCameraHome');
  assert.deepEqual(await angles(),home);
  await axis('pan');
  await page.selectOption('#inkScope','area');
  await vertical(1450,-340,64,-25);
  const area=await notes();
  assert.deepEqual(area[0],numeric[0]);
  assert.ok(Math.min(...area[1].modulation.pan.map(p=>p.value))<48);
  await click('#undo');
  assert.deepEqual(await notes(),numeric);
  await page.selectOption('#inkScope', 'slice');
  await vertical(1450, 300, 64, 34);
  const slice = await notes();
  for (let i = 0; i < 2; i++) {
    const data = slice[i].modulation.pan;
    assert.ok(data?.length>5, 'slice across pitches');
    assert.ok(Math.abs(Math.max(...data.map(x=>x.value)) - 98) < 3);
    assert.deepEqual({ ...slice[i], modulation: numeric[i].modulation }, numeric[i]);
    assert.deepEqual(slice[i].modulation.level, numeric[i].modulation.level);
  }
  await page.waitForTimeout(360);
  if (mcp) {
    const view = (await mcp('studio')).editor.view;
    assert.equal(view.continuum.axis, 'pan');
    assert.equal(view.continuum.scope, 'slice');
  }
  await page.keyboard.press('Escape');
  await idle();
  assert.ok(await page.evaluate(() => !ink.axis && !inkDY() && !$('#inkXY').hidden && $('#inkScope').hidden));
  await click('#inkToggle');
  assert.deepEqual(await notes(), slice);
  await click('#undo');
  assert.deepEqual(await notes(), numeric);
  await click('#redo');
  assert.deepEqual(await notes(), slice);
  await click('#inkToggle');
  await page.evaluate(() => {
    select([]);
    focusNotes(true);
  });
  await idle();
  await page.selectOption('#inkNib', 'shape');
  await paintLine([
    [1020, -340],
    [1250, -253],
    [1520, -310],
  ]);
  const reshaped = await notes();
  assert.notDeepEqual(reshaped[1].bend, slice[1].bend);
  assert.deepEqual(reshaped[1].modulation, slice[1].modulation);
  assert.equal(reshaped[1].id, slice[1].id);
  await page.selectOption('#inkNib', 'cut');
  await paintLine([
    [1980, -340],
    [2200, -340],
  ]);
  const cut = await notes();
  assert.equal(cut.length, 3, 'erase inside a stroke');
  assert.ok(cut[1].start + cut[1].duration < cut[2].start);
  assert.ok(cut[1].modulation.level && cut[2].modulation.level);
  await click('#undo');
  assert.deepEqual(await notes(), reshaped);
  await page.selectOption('#inkNib', 'brush');
  await page.evaluate(() => {
    select([]);
    focusNotes(true);
  });
  await page.setViewportSize({ width: 840, height: 500 });
  await idle();
  await fits();
  await page.click('#inkSettings');
  if (en) assert.doesNotMatch(await page.innerText('#dialog'), /[а-яё]/i);
  await page.selectOption('#inkZStep', '16');
  await page.selectOption('#inkSpacing', '10');
  await click('#form [type=submit]');
  await page.click('#inkAssist');
  if (en) assert.doesNotMatch(await page.innerText('#dialog'), /[а-яё]/i);
  await page.keyboard.press('Escape');
  await idle();
  for (const a of ['X', 'Y', 'Z']) {
    if (a === 'Z') {
      await axis('level');
      await fits();
    }
    await page.selectOption('#inkZoom', a);
    const read = () => page.evaluate(() => [span, ink.range, ink.zZoom]);
    const old = await read();
    await click('#inkPlus');
    const changed = await read();
    assert.deepEqual(
      changed.map((v, i) => Math.abs(v - old[i]) > 0.001),
      ['X', 'Y', 'Z'].map((v) => v === a),
    );
    await click('#inkMinus');
  }
  await click('#inkFlat');
  assert.deepEqual(await notes(), reshaped);
  const original = await notes();
  const [a, b] = await screen([
    [450, 200],
    [1310, 166],
  ]);
  await page.mouse.move(...a);
  await page.mouse.down();
  await page.mouse.move(...b);
  await page.keyboard.press('Escape');
  await page.mouse.up();
  await idle();
  assert.deepEqual(await notes(), original, 'cancel must not add a note');
  // Type a one-tick brush, then place an exact depth point without dragging.
  await page.evaluate(() => {
    ink.monitor = false;
    roll.focus();
  });
  await page.keyboard.press('Alt+6');
  await page.waitForSelector('#inkFrom');
  if (en) assert.doesNotMatch(await page.innerText('#dialog'), /[а-яё]/i);
  await page.fill('#inkFrom', '4100');
  await page.fill('#inkTo', '4101');
  await page.fill('#inkFromValue', '18.75');
  await page.fill('#inkToValue', '42.25');
  await click('#form [type=submit]');
  const exact = (await notes()).at(-1);
  assert.equal(exact.duration, 1);
  assert.equal(cents(exact), 18.75);
  const local = await page.evaluate(() => {
    const n = {
      start: 0,
      duration: 7680,
      step: 0,
      fine: 0,
      bend: [
        { at: 0.1, cents: 0.125 },
        { at: 0.2, cents: 0 },
        { at: 1, cents: 110 },
      ],
      modulation: { drive: [{ at: 1, value: 95 }] },
    };
    const tick = 7040;
    const part = inkAuditionWindow(n, tick);
    const at = (tick - part.start) / part.duration;
    const path = inkPitchPath({
      kind: 'reshape',
      path: [
        [4800, 100],
        [5100, 125],
      ],
      n,
    });
    const op = inkOperation(n, path);
    return [
      noteSeconds(part) <= 2.51 && at > 0 && at < 1,
      inkZAt(n, tick / n.duration, 'drive') - inkZAt(part, at, 'drive'),
      inkAt(n, tick / n.duration) - inkAt(part, at),
      op.points.find(([t]) => t === 768)?.[1],
    ];
  });
  assert.ok(local[0] && Math.abs(local[1]) < 1e-8 && Math.abs(local[2]) < 1e-8);
  assert.equal(local[3], 0.125, 'reshape keeps a small bend outside the brush');
  await axis('level');
  await page.selectOption('#inkScope', 'slice');
  await page.click('#inkPoints');
  await page.fill('#inkFrom', '4100');
  await page.fill('#inkTo', '4100');
  await page.fill('#inkFromValue', '65.75');
  await click('#form [type=submit]');
  assert.equal((await notes()).at(-1).modulation.level[0].value, 65.75*127/80);
  await click('#inkFlat');
  await page.setViewportSize(size);
  await page.evaluate(() => {
    select([]);
    focusNotes(true);
  });
  await idle();
  // Observe all brush pressure events, including zero on pen-up.
  const pen = await page.evaluate(() => {
    let d = { pen: { path: [[0, 63.5]] } };
    for (const [t, pressure] of [
      [120, 0.35],
      [240, 0.85],
      [240, 0],
    ])
      inkPenPressure(d, { pointerType: 'pen', pressure }, t);
    return inkPenCurve(d);
  });
  assert.deepEqual(pen, [
    { at: 0, value: 63.5 },
    { at: 0.5, value: 44.45 },
    { at: 1, value: 107.95 },
  ]);
  await page.selectOption('#inkNib', 'line');
  await paintLine([
    [1000, 250],
    [2500, 250],
  ]);
  const straight = (await notes()).find((n) => Math.abs(cents(n) - 250) < 4);
  assert.ok(straight);
  await axis('pan');
  await page.evaluate(()=>inkSetRadius(30));
  await page.selectOption('#inkScope', 'one');
  await vertical(1490, cents(straight), 64, 33);
  const readHigh = () =>
    page.evaluate((id) => {
      const n = current().notes.find((n) => n.id === id);
      return [1250, 1490, 1730, 2250].map((t) => inkZAt(n, (t - n.start) / n.duration, 'pan'));
    }, straight.id);
  const raised = await readHigh();
  assert.ok(raised[1] > 88);
  await click('[data-tool=erase]');
  await paintLine([
    [1400, cents(straight), raised[1]],
    [1830, cents(straight), raised[2]],
  ]);
  const erased = await readHigh();
  assert.ok(Math.abs(erased[0] - raised[0]) < 0.001 && Math.abs(erased[3] - raised[3]) < 0.001);
  assert.ok(Math.abs(erased[2]-64)<0.2);
  await click('#inkFlat');
  await click('[data-tool=select]');
  await paintLine([
    [1590, cents(straight)],
    [1740, cents(straight) + 37],
  ]);
  const moved = (await notes()).find((n) => n.id === straight.id);
  assert.ok(moved.start > straight.start + 120);
  assert.ok(Math.abs(cents(moved) - cents(straight) - 37) < 3);
  assert.ok(moved.modulation.pan?.length);
  // Each camera turn is a view operation, even with reduced motion.
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const unchanged = await notes();
  for (const key of ['pan', 'level']) {
    await axis(key);
    assert.deepEqual(await page.evaluate(() => [ink.face, ink.axis, ink.tilt, ink.tween]), [key, key, 1, 0]);
    await fits();
  }
  assert.deepEqual(await notes(), unchanged);
  await page.keyboard.press('ArrowUp');
  await idle();
  const afterKey = (await notes()).find((n) => n.id === moved.id);
  assert.equal(afterKey.modulation.level[0].value, 96*127/80);
  assert.deepEqual({ ...afterKey, modulation: moved.modulation }, moved);
  await page.keyboard.press('Backspace');
  await idle();
  assert.deepEqual(await notes(), unchanged);
  await page.keyboard.press('Escape');
  await idle();
  assert.deepEqual(await page.evaluate(() => [ink.face, ink.tilt, ink.tween]), ['', 0, 0]);
  await page.emulateMedia({ reducedMotion: null });
  await page.evaluate(() => {
    ink.monitor = true;
  });
  await click('#inkToggle');
  await page.setViewportSize(size);
  await page.evaluate(() => {
    if (!$('#inkXY').hidden && ink.active) throw Error('Still open');
    roll.focus();
  });
  if (process.env.LADA_PICTURES) {
    await pictures(page, en);
    await page.setViewportSize(size);
  }
  console.log(
    'Continuum · free pitch, strokes, depth slice, handles, trim, undo, cancel and independent XYZ zoom',
  );
};

async function pictures(page, en) {
  const folder = 'output/playwright/' + (en ? 'en/' : '');
  require('node:fs').mkdirSync(folder,{recursive:true});
  // Keep the full-width 3D view inside the offline guide's per-image budget.
  await page.setViewportSize({ width: 1366, height: 790 });
  await page.mouse.move(5, 5);
  await page.evaluate(async () => {
    Object.assign(ink, { spacing: 0, zStep: 0, smooth: 1, zZoom: 1 });
    await newProject();
    await settings({ title: 'Continuum', edo: 24, tonic: 0, scale: [0, 4, 7, 10, 14, 17, 20], bars: 2 });

    const curve = (points) => inkReduce(inkSmooth(points), 0.55, 66);
    const ops = [
      [
        [70, -250],
        [420, 40],
        [760, 142],
        [1220, 160],
        [1750, 80],
        [1940, -30],
        [2100, -62],
        [2600, 185],
        [3060, 250],
      ],
      [
        [220, -550],
        [810, -490],
        [1270, -430],
        [1750, -410],
        [2080, -522],
        [2640, -596],
        [3270, -460],
        [3790, -260],
      ],
      [
        [2040, 352],
        [2380, 463],
        [3020, 300],
        [3420, 434],
        [3660, 479],
        [4190, 371],
      ],
      [
        [3350, 49],
        [3570, 165],
        [3960, 165],
        [4560, -280],
        [5020, -370],
        [5620, -263],
        [6450, 96],
        [7120, 156],
      ],
      [
        [4250, -590],
        [4780, -525],
        [5760, -489],
        [6120, -585],
        [6620, -620],
        [7500, -310],
      ],
      [
        [5210, 325],
        [5530, 400],
        [5850, 518],
        [6170, 404],
        [6560, 397],
        [7040, 532],
        [7330, 500],
      ],
    ].map((points, i) => ({
      op: 'stroke',
      track: trackID,
      points: curve(points),
      velocity: 92 + i * 3,
      modulation: {
        level: curve([
          [0, 127],
          [230, 181 - i * 3],
          [490, 53 + i * 6],
          [817, 162 + i * 3],
          [1000, 127],
        ]).map(([time, value]) => ({ at: time / 1000, value })),
      },
    }));
    await edit('Brush', ops);
    toggleContinuum();
    select([]);
    focusNotes(true);
    select([current().notes[3].id]);
  });
  await page.waitForFunction(() => !repaint && ink.shapes.length === 6);
  await page.screenshot({ path: folder + 'continuum-flat.png' });
  await page.selectOption('#inkAxis', 'level');
  await page.waitForFunction(() => !repaint && !ink.tween && ink.tilt === 1);
  await page.screenshot({ path: folder + 'continuum.png' });
  await page.click('#inkToggle');
}
