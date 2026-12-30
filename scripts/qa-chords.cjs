const assert = require('node:assert/strict');

module.exports = async function checkChord(page) {
  const pos = await page.evaluate(async () => {
    if (dialog.open) dialog.close();
    await newProject();
    await settings({ edo: 24, scale: [], tonic: 0 });
    await writeNotes(
      [0, 7, 14, 4].map((step, i) => ({
        step,
        start: i < 3 ? 480 : 1920,
        duration: 840,
        velocity: 75 + i,
        fine: i === 1 ? -5.5 : 0,
      })),
    );
    select(current().notes.map((n) => n.id));
    focusNotes();
    const rect = roll.getBoundingClientRect();
    const saved = rpc;
    window.chordCalls = [];
    rpc = (method, args) => {
      if (method === 'previewChord' || method === 'preview') chordCalls.push([method, args]);
      return saved(method, args);
    };
    window.endChords = () => {
      rpc = saved;
      delete window.chordCalls;
      delete window.endChords;
    };
    return { x: rect.left + xAt(900), y: rect.top + yAt(7) + rowHeight / 2, h: rowHeight, rev: revision };
  });
  const calls = () => page.evaluate(() => chordCalls);
  const read = () => page.evaluate(() => current().notes.map((n) => [n.id, n.step, n.velocity, n.fine]));
  const before = await read();
  try {
    await page.mouse.move(pos.x, pos.y);
    await page.mouse.down();
    await page.mouse.move(pos.x, pos.y - pos.h);
    const start = await calls();
    assert.equal(start.length, 2);
    for (const [i, [kind, args]] of start.entries()) {
      assert.equal(kind, 'previewChord');
      assert.deepEqual(
        args.notes.map((n) => [n.step, n.fine, n.velocity]),
        [
          [7 + i, -5.5, 76],
          [0 + i, 0, 75],
          [14 + i, 0, 77],
        ],
      );
    }
    assert.deepEqual(await read(), before);
    await page.mouse.up();
    await page.waitForFunction((rev) => !pending && revision > rev, pos.rev);
    await page.keyboard.press('Alt+ArrowDown');
    await page.evaluate(() => queue);
    assert.deepEqual(await read(), before);
    const last = (await calls()).at(-1);
    assert.equal(last[0], 'previewChord');
    assert.deepEqual(
      last[1].notes.map((n) => n.step),
      [0, 7, 14],
    );
    await page.evaluate(async () => {
      const [a, b] = current().notes;
      previewMove({ ...b, bend: [{ at: 0, cents: 31 }] }, [a, b]);
      await rpc('poll', { revision });
    });
    const [kind, args] = (await calls()).at(-1);
    assert.equal(kind, 'preview');
    assert.equal(args.step, 7);
    assert.equal(args.bend[0].cents, 31);
    console.log('Chord preview · drag and nudge, focus first, later attacks excluded, bend retained');
  } finally {
    await page.evaluate(() => endChords());
  }
};
