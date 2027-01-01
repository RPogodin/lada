// English UI coverage and repeatable documentation screenshots. Like ui-smoke,
// this uses the shipped HTML and the real Rust process in a new workspace.
const fs = require('node:fs');
const qaTones = require('./qa-tones.cjs');
const { tmpdir } = require('node:os');
const { spawn, execFileSync } = require('node:child_process');
const { createInterface } = require('node:readline');
const path = require('node:path');
const assert = require('node:assert/strict');
const pw = require(process.env.LADA_PW || 'playwright');
const bin = path.resolve(process.argv[2] || 'target/debug/edo');
const work = fs.mkdtempSync(path.join(tmpdir(), 'lada-english-'));
const args = ['--workspace', work];
const dest = 'output/playwright/en';
const env = { ...process.env, LADA_LANG: 'en' };
fs.mkdirSync(dest, { recursive: true });
const html = execFileSync(bin, [...args, 'ui-html'], { encoding: 'utf8', env, maxBuffer: 4 * 1024 ** 2 });
const editor = spawn(bin, [...args, 'ui-stdio'], { env, stdio: ['pipe', 'pipe', 'inherit'] });
const mcp = (name, params = {}) => {
  const result = JSON.parse(
    execFileSync(bin, [...args, 'mcp'], {
      env,
      encoding: 'utf8',
      input:
        JSON.stringify({
          jsonrpc: '2.0',
          id: 10,
          method: 'tools/call',
          params: { name, arguments: params },
        }) + '\n',
    }),
  ).result;
  assert.equal(result.isError, false, result.content[0].text);
  return result.structuredContent;
};
const pending = new Map();
createInterface({ input: editor.stdout }).on('line', (line) => {
  const reply = JSON.parse(line);
  pending.get(reply.id)?.(reply);
  pending.delete(reply.id);
});
async function check() {
  const browser = await pw.webkit.launch();
  try {
    const page = await browser.newPage({ locale: 'en-US', viewport: { width: 1366, height: 840 } });
    page.setDefaultTimeout(7500);
    const errors = [],
      missing = new Set();
    let nextLanguage;
    page.on('pageerror', (err) => {
      errors.push(err.message);
      console.error(err.message);
    });
    await page.exposeFunction(
      'editorRequest',
      (req) =>
        new Promise((resolve) => {
          if ((req.args?.wave||req.args?.rift) && ['save', 'partFile'].includes(req.method))
            req.path = path.join(work,req.args.rift?'rift.ladasynth':'wave-sound.lada');
          if (req.method === 'riftFile') req.path = require('./qa-rift-sample.cjs')(work);
          if (req.method === 'waveFile') req.path = require('./qa-studio.cjs').table(work);
          if (req.method === 'setLanguage') {
            nextLanguage = req.args.language;
            resolve({ id: req.id, value: true });
            return;
          }
          if (req.method === 'midiDevices' || req.method === 'midiConnect') {
            resolve({ id: req.id, value: { devices: [], selected: 0 } });
            return;
          }
          pending.set(req.id, resolve);
          editor.stdin.write(JSON.stringify(req) + '\n');
        }),
    );
    await page.evaluate(() => {
      window.webkit = {
        messageHandlers: {
          lada: {
            postMessage(req) {
              window.editorRequest(req).then((r) => window.ladaReply(r));
            },
          },
        },
      };
    });
    await page.setContent(html);
    await page.waitForSelector('.track.chosen');
    const read = () => JSON.parse(fs.readFileSync(path.join(work, 'active.json'), 'utf8'));
    const ready = async () => page.waitForFunction(() => !pending && !polling);
    const shot = async (name) => {
      await page.waitForTimeout(140);
      const issues = await page.evaluate(() => {
        const view = dialog.open ? dialog : document.body;
        const labels = [
          view.innerText,
          ...[...view.querySelectorAll('[title],[aria-label],[placeholder]')]
            .filter((el) => el.offsetWidth && el.id !== 'language')
            .map((el) => [el.title, el.getAttribute('aria-label'), el.placeholder].join('\n')),
        ];
        const ru = labels
          .join('\n')
          .split('\n')
          .map((l) => l.trim())
          .filter((l) => /[а-яё]/i.test(l));
        const overflow = ['header', '.toolbar', 'footer', ...(dialog.open ? ['#dialogBody'] : [])].filter(
          (q) => $(q).scrollWidth > $(q).clientWidth + 2,
        );
        return { ru, overflow };
      });
      for (const text of issues.ru) missing.add(name + ' ' + text.slice(0, 125));
      if (issues.overflow.length) errors.push(name + ' overflow ' + issues.overflow.join(' '));
      if (process.env.LADA_PICTURES) await page.screenshot({ path: dest + '/' + name + '.png' });
    };
    const open = async (key) => {
      const known = await page.evaluate((k) => window.ladaMenu(k), key);
      assert.ok(known, key);
      await page.waitForSelector('#dialog[open]');
    };
    const close = async () => {
      await page.locator('#closeDialog').click();
      await page.waitForSelector('#dialog[open]', { state: 'detached' });
    };
    assert.equal(await page.locator('html').getAttribute('lang'), 'en');
    assert.equal(await page.locator('#title').innerText(), 'Warm Current');
    assert.equal(await page.locator('#language').inputValue(), 'en');
    assert.equal(await page.evaluate(() => bank.length), 1024);
    const badBank = await page.evaluate(() =>
      bank.filter((b) => /[а-яё]/i.test(b.family + b.name + b.engine)).map((b) => b.name),
    );
    if (badBank.length) errors.push('Untranslated patches ' + badBank.length + ': ' + badBank.slice(0, 4));
    await shot('editor');
    await require('./qa-workspace.cjs')(page);
    for (const width of [900, 960, 1081, 1220, 1366]) {
      await page.setViewportSize({ width, height: width < 1080 ? 620 : 840 });
      await page.evaluate(() =>
        select(
          current()
            .notes.slice(0, 7)
            .map((n) => n.id),
        ),
      );
      await shot('selection-' + width);
    }
    await page.evaluate(() => select([]));
    for (const name of [
      'tuning',
      'scale',
      'instruments',
      'piano',
      'commands',
      'settings',
      'tempoMap',
      'arrange',
      'versions',
      'etudes',
      'monitor',
      'midi',
      'export',
      'sound',
      'presets',
      'connect',
      'mcp',
      'help',
      'mixer',
      'analyze',
      'daw',
      'timbre',
      'typing',
      'listen',
    ]) {
      await open(name);
      if (name === 'tuning') {
        assert.equal(await page.locator('[data-edo]').count(), 24);
        assert.equal(await page.locator('[data-grid]').count(), 5);
        await page.locator('[data-grid="pelog"]').click();
        await page.waitForFunction(() => $('#hearNew').innerText.includes('Pelog'));
      }
      if (name === 'instruments') await page.locator('[data-family="Acoustic"]').click();
      if (name === 'commands') await page.fill('#commandQuery', 'tuning');
      if (name === 'listen' || name === 'mixer') await page.waitForTimeout(750);
      await shot(name);
      await close();
    }
    const picked = async (count) =>
      page.evaluate(
        (n) =>
          select(
            current()
              .notes.slice(0, n)
              .map((x) => x.id),
          ),
        count,
      );
    await picked(1);
    await open('bend');
    await page.click('#bendUp');
    await page.click('[data-curve="pressure"]');
    await page.click('#curveWave');
    await shot('bend');
    await close();
    await picked(7);
    for (const name of [
      'notes',
      'glide',
      'nudge',
      'shape',
      'balance',
      'counterline',
      'harmony',
      'motif',
      'morph',
      'repeats',
      'intonation',
    ]) {
      await open(name);
      await page.waitForTimeout(320);
      await shot(name);
      await close();
    }
    await picked(0);
    for (const name of ['keyboard', 'intervals']) {
      await page.evaluate((key) => window.ladaMenu(key), name);
      await page.waitForTimeout(300);
      await shot(name);
      await page.keyboard.press(name === 'keyboard' ? 'Backquote' : 'Alt+j');
    }
    await page.keyboard.press('5');
    await page.waitForSelector('[data-tool="contour"].on');
    const { x, y, w, h } = await page.evaluate(() => {
      const { x, y } = roll.getBoundingClientRect();
      return { x: x + KEYS + 55, y: y + TOP + (BOTTOM - TOP) * 0.61, w: viewWidth() * 0.61, h: rowHeight };
    });
    await page.mouse.move(x, y);
    await page.mouse.down();
    for (let i = 1; i <= 38; i++) {
      const u = i / 38;
      await page.mouse.move(
        x + w * u,
        y - h * (5 * Math.sin(Math.PI * 2 * u) + 1.2 * Math.sin(Math.PI * 6 * u) + u * 4),
      );
    }
    await page.mouse.up();
    await page.waitForSelector('#sketchInsert:enabled');
    await page.click('[data-sketch="notes"]');
    await page.selectOption('#sketchUnit', '480');
    await page.click('[data-sketch="scale"]');
    await page.selectOption('#sketchDestination', 'layer');
    await page.waitForSelector('#sketchInsert:enabled');
    await shot('contour');
    await close();
    await page.keyboard.press('1');
    mcp('sound_receive', { file: 'Harmonics', wav_base64: qaTones().toString('base64') });
    await open('sound');
    await page.selectOption('#incoming', 'Harmonics');
    await page.click('#splitInput');
    await page.waitForSelector('#sliceGraph');
    await page.click('[data-segment="2"]');
    await page.fill('#sliceName', 'Glass breath');
    await shot('register-sheet');
    await close();
    await ready();
    if (process.env.LADA_GUIDE) {
      await open('guide');
      await page.waitForSelector('#bookArticle img');
      await shot('guide');
      await page.fill('#bookSearch', 'pressure brightness');
      await page.waitForSelector('#bookArticle mark');
      await close();
    }
    const before = read();
    // Build four temporary proposals in the same workspace to cover comping.
    const next = before.project.next_track;
    mcp('propose', {
      revision: before.revision,
      review_id: mcp('collaboration').review.id,
      from: 0,
      to: 3840,
      takes: [
        [0, 4, 8, 7, 10, 8, 4, 2],
        [13, 10, 7, 6, 4, 3, 7, 10],
        [4, 2, 0, -3, 0, 2, 3, 5],
        [-5, 0, 0, 5, 8, 3, 2, 0],
      ].map((steps, i) => ({
        name: ['Call and response', 'High entry', 'Return', 'Late answer'][i],
        description: 'Alternative ending',
        edits: [
          { op: 'add_track', name: 'Reply', instrument: 201 + i * 50 },
          { op: 'phrase', at: 0, track: next, steps, unit: 480, gate: 0.87 },
        ],
      })),
    });
    await page.waitForSelector('#mcp.on');
    await page.click('#mcp');
    await page.click('#makeAssembly');
    await page.waitForSelector('#asDest');
    await page.selectOption('#asDest', '');
    for (let i = 0; i < 4; i++) await page.selectOption('[data-as-source="' + i + '"]', String(next));
    await page.click('[data-as-all="0"]');
    await page.waitForSelector('#asCommit:enabled');
    const lane = await page.locator('[data-as-lane="1"]').boundingBox();
    await page.mouse.move(lane.x + lane.width * 0.52, lane.y + 10);
    await page.mouse.down();
    await page.mouse.move(lane.x + lane.width * 0.97, lane.y + 10, { steps: 10 });
    await page.mouse.up();
    await page.waitForSelector('#asCommit:enabled');
    await shot('assembly');
    await close();
    await require('./qa-five.cjs')(page);
    await require('./qa-variations.cjs')(page);
    await require('./qa-next.cjs')(page);
    await require('./qa-chords.cjs')(page);
    await require('./qa-answers.cjs')(page);
    await require('./qa-pitch.cjs')(page, mcp);
    await require('./qa-octave.cjs')(page, mcp);
    await require('./qa-rift.cjs')(page);
    await require('./qa-rift-review.cjs')(page,mcp);
    await require('./qa-studio.cjs')(page);
    await require('./qa-wave-review.cjs')(page, mcp);
    await require('./qa-continuum.cjs')(page);
    await page.evaluate(async () => {
      await settings({ title: 'Дорожка' }, 'Rename');
      await queue;
    });
    assert.equal(await page.innerText('#title'), 'Дорожка');
    const saved = read();
    await page.selectOption('#language', 'ru');
    await page.waitForTimeout(150);
    assert.equal(nextLanguage, 'ru');
    assert.deepEqual(read(), saved);
    console.log('English UI · 1,024 sounds, 29 tuning buttons, dialogs, user text and language preference');
    if (missing.size) console.log([...missing].join('\n'));
    assert.equal(missing.size, 0, 'Unexpected Cyrillic in English interface');
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
}
check()
  .catch((e) => {
    console.error(e);
    process.exitCode = 1;
  })
  .finally(() => {
    editor.stdin.end();
    editor.on('close', () => fs.rmSync(work, { force: true, recursive: true }));
  });
