// Launch the embedded editor in a headless browser, connected to the Rust
// command handler by two local pipes. No web server or mock project.
const { spawn, execFileSync } = require('node:child_process');
process.env.LADA_LANG = 'ru';
const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs');
const { tmpdir } = require('node:os');
const qaTones = require('./qa-tones.cjs');
const { createInterface } = require('node:readline');
const playwright = require(process.env.LADA_PW || 'playwright');
const output = path.resolve('output/playwright');
fs.mkdirSync(output, { recursive: true });
const bin = path.resolve(process.argv[2] || 'target/debug/edo');
const dir = fs.mkdtempSync(path.join(tmpdir(), "lada-ui-Студия 'Ля'-"));
const args = ['--workspace', dir];
const score = () => JSON.parse(fs.readFileSync(path.join(dir, 'active.json'), 'utf8'));
const sendMcp = (name, params) =>
  JSON.parse(
    execFileSync(bin, [...args, 'mcp'], {
      input:
        JSON.stringify({
          jsonrpc: '2.0',
          id: 10,
          method: 'tools/call',
          params: { name, arguments: params },
        }) + '\n',
      encoding: 'utf8',
    }),
  ).result;
function callLive(name, params = {}) {
  return new Promise((resolve, reject) => {
    const proc = spawn(bin, [...args, 'mcp']);
    let output = '';
    proc.stdout.on('data', (d) => (output += d));
    proc.on('error', reject);
    proc.on('close', () => {
      try {
        const r = JSON.parse(output).result;
        if (r.isError) throw Error(r.content[0].text);
        resolve(r.structuredContent);
      } catch (e) {
        reject(e);
      }
    });
    proc.stdin.end(
      JSON.stringify({ jsonrpc: '2.0', id: 10, method: 'tools/call', params: { name, arguments: params } }) +
        '\n',
    );
  });
}
const html = execFileSync(bin, [...args, 'ui-html'], { encoding: 'utf8', maxBuffer: 4 << 20 });
const child = spawn(bin, [...args, 'ui-stdio'], { stdio: ['pipe', 'pipe', 'inherit'] });
const pending = new Map();
createInterface({ input: child.stdout }).on('line', (line) => {
  const res = JSON.parse(line);
  if (pending.has(res.id)) {
    pending.get(res.id)(res);
    pending.delete(res.id);
  }
});
async function run() {
  const browser = await playwright[process.env.ENGINE || 'webkit'].launch({ headless: true });
  let audioClock;
  try {
    const page = await browser.newPage({ locale: 'ru-RU', viewport: { width: 1366, height: 840 } });
    page.setDefaultTimeout(12000);
    const errors = [];
    let expectedError = null;
    let canQuit = null;
    let copiedSetup = '';
    let stallSelection = false;
    const intervalAuditions = [];
    page.on('pageerror', (err) => {
      errors.push(err.message);
      console.error(err.message);
    });
    page.on('console', (m) => {
      if (m.type() === 'error') console.error(m.text());
    });
    await page.exposeFunction(
      'sendToLada',
      (req) =>
        new Promise((resolve) => {
          if (req.method === 'intervalHear') intervalAuditions.push(req.args);
          if (req.method === 'riftFile') req.path = require('./qa-rift-sample.cjs')(dir);
          if (req.method === 'waveFile') req.path = require('./qa-studio.cjs').table(dir);
          if (req.method === 'copySetup') {
            copiedSetup = req.args.text;
            return resolve({ id: req.id, value: true });
          }
          if (req.method === 'midiDevices' || req.method === 'midiConnect') {
            return resolve({
              id: req.id,
              value: { devices: [{ id: 7, name: 'Тестовая MPE' }], selected: req.args?.id || 0 },
            });
          }
          if (req.method === 'quitReady') {
            canQuit = req.args.ok;
            return resolve({ id: req.id, value: true });
          }
          if (
            [
              'open',
              'save',
              'sample',
              'midiImport',
              'readPhrase',
              'scaleFile',
              'partFile',
              'registerFile',
            ].includes(req.method)
          ) {
            req.path = path.join(dir, (req.args.wave||req.args.rift) && ['save','partFile'].includes(req.method)
              ? req.args.rift?'rift.ladasynth':'wave-sound.lada' : 'ui.' + req.args.format);
          }
          pending.set(req.id, (reply) => {
            if (reply.error) {
              const info = req.method + ' · ' + reply.error;
              if (expectedError === info || (expectedError instanceof RegExp && expectedError.test(info)))
                expectedError = null;
              else {
                errors.push(info);
                console.error(info);
              }
            }
            resolve(reply);
          });
          const send = () => child.stdin.write(JSON.stringify(req) + '\n');
          if (stallSelection && req.method === 'poll' && req.args.view.complete_selection) {
            stallSelection = false;
            setTimeout(send, 900);
          } else send();
        }),
    );
    await page.evaluate(() => {
      window.webkit = {
        messageHandlers: {
          lada: {
            postMessage(req) {
              window.sendToLada(req).then((r) => window.ladaReply(r));
            },
          },
        },
      };
    });
    await page.setContent(html);
    await page.waitForSelector('.track.chosen');
    const shot = async (n) => page.screenshot({ path: path.join(output, n + '.png') });
    const keys = (key) => page.keyboard.press(key);
    const close = () => page.locator('#closeDialog').click();
    const click = (sel) => page.locator(sel).click();
    const updated = async (rev) =>
      page.waitForFunction(
        (r) => Number(document.querySelector('#saved').textContent.split('v').at(-1)) > r,
        rev,
      );
    const change = async (fn) => {
      const rev = score().revision;
      await fn();
      await updated(rev);
    };
    const drag = async (x, y, x1, y1) => {
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.mouse.move(x1, y1, { steps: 5 });
      await page.mouse.up();
    };
    if (process.env.LADA_STRESS || process.env.LADA_SIZING) {
      // Changing status text must never move a note under the pointer.
      const widths = [
        900, 960, 961, 1060, 1080, 1081, 1151, 1220, 1221, 1300, 1301, 1366, 1440, 1471, 1570, 1920,
      ];
      const failures = [];
      for (const width of widths) {
        await page.setViewportSize({ width, height: width < 1081 ? 620 : 840 });
        await page.waitForFunction(() => Math.abs(roll.getBoundingClientRect().width - W) < 1);
        const issues = await page.evaluate(() => {
          const errors = new Set();
          const before = roll.getBoundingClientRect(),
            title = $('#title').textContent;
          const key = $('#stepSize').textContent;
          const check = (state) => {
            const rect = roll.getBoundingClientRect();
            if (
              Math.abs(before.width - rect.width) > 0.1 ||
              rect.left !== before.left ||
              rect.top !== before.top
            )
              errors.add(state + '/roll');
            for (const q of ['body', 'footer', '.toolbar', 'header']) {
              const el = document.querySelector(q);
              if (el.scrollWidth > el.clientWidth + 1 || el.getBoundingClientRect().right > innerWidth + 1)
                errors.add(q + '/' + (el.scrollWidth - el.clientWidth));
            }
            if (
              $('#help').getBoundingClientRect().right > innerWidth ||
              $('#export').getBoundingClientRect().right > innerWidth
            )
              errors.add('button');
          };
          $('#title').textContent = 'Очень длинное название проекта с несколькими фразами '.repeat(2);
          $('#stepSize').textContent = '1 шаг = 600,00 ¢';
          select([current().notes[1].id]);
          check('selected');
          for (const text of [
            'Начало ноты · ⌥ сохранить время кривых',
            'F#4 +42 ¢    ·  441,28 Гц   ·   +1555   ·    128.12.4',
            'Метка '.repeat(22),
          ]) {
            $('#hover').textContent = text;
            check('hover');
          }
          $('#hover').textContent = '';
          $('#playingPitch').textContent = '♪ +2400 · 15317,84 Гц · ещё 127';
          check('playing');
          $('#playingPitch').textContent = '';
          $('#title').textContent = title;
          $('#stepSize').textContent = key;
          select([]);
          return [...errors];
        });
        if (issues.length) {
          failures.push([width, issues]);
          if (failures.length <= 3) await shot('sizing-error-' + width);
        }
      }
      assert.deepEqual(failures, [], 'Piano roll layout ' + JSON.stringify(failures));
      await page.setViewportSize({ width: 1366, height: 840 });
      await page.waitForFunction(() => Math.abs(roll.getBoundingClientRect().width - W) < 1);
      console.log(
        'Piano roll geometry · ' + widths.length + ' widths, selection, hover, playback and long title',
      );
      if (process.env.LADA_SIZING) return;
    }
    const snapshot = await page.locator('body').ariaSnapshot();
    assert.ok(snapshot.includes('Тёплое течение'));
    await shot('editor');
    await require('./qa-workspace.cjs')(page);
    if (process.env.LADA_CHAT) {
      const ref = score();
      const requested = ref.project.tracks[0].notes.slice(2, 7);
      await page.evaluate(
        (ids) => select(ids),
        requested.map((n) => n.id),
      );
      await click('#mcp');
      await page.fill(
        '#direction',
        'Предложи два варианта окончания с нейтральной терцией. Оставь место для ответа флейты.',
      );
      await click('#chOpen');
      await page.waitForFunction(() => $('#chPrompt')?.value.includes('length_ticks'));
      const readPrompt = async () => {
        await click('#chCopy');
        await page.waitForFunction(() => $('#chCopy span').textContent === 'Скопировано');
        assert.ok(!copiedSetup.includes(dir));
        assert.ok(!copiedSetup.includes(ref.project.title));
        const [part, template] = copiedSetup
          .split('\n')
          .filter((line) => line.startsWith('{'))
          .map((line) => JSON.parse(line));
        return { part, template };
      };
      const a = await readPrompt();
      assert.equal(a.part.selected, 5);
      assert.ok(a.part.context.every((row) => row[1] === 1));
      assert.equal(a.template.revision, ref.revision);
      assert.equal(a.part.edo, 19);
      assert.equal(
        a.part.length_ticks,
        requested.at(-1).start + requested.at(-1).duration - requested[0].start,
      );
      await page.check('#chBacking');
      await page.waitForFunction(() => !$('#chCopy').disabled);
      await click('#chCopy');
      await page.waitForTimeout(100);
      const full = JSON.parse(copiedSetup.split('\n').find((line) => line.startsWith('{')));
      assert.ok(full.context.some((row) => row[0] === 2));
      await shot('chat-prompt');
      await close();
      await click('#mcp');
      await click('#chOpen');
      await page.waitForFunction(() => !$('#chCopy').disabled);
      const bad = { ...a.template, edits: [{ op: 'delete', track: 1, ids: [1] }] };
      await page.fill('#chAnswer', JSON.stringify(bad));
      expectedError = /^chatResponse · Проверьте JSON.*unknown field .edits./;
      await click('#chSubmit');
      await page.waitForFunction(() => $('#chFeedback').classList.contains('error'));
      assert.equal(expectedError, null);
      assert.ok((await page.textContent('#chFeedback')).includes('JSON'));
      assert.deepEqual(score(), ref);
      const answer = {
        ...a.template,
        takes: [
          {
            name: 'Тень',
            description: 'Цезура после двух атак',
            notes: [
              [0, 220, 4, 91],
              [250, 620, 6, 104, -4.75],
            ],
          },
          {
            name: 'Блик',
            description: 'Длинная первая нота',
            notes: [
              [0, 930, 5, 85],
              [960, 340, 7, 67],
            ],
          },
        ],
      };
      const badNote = JSON.parse(JSON.stringify(answer));
      badNote.takes[1].notes[1][1] = a.part.length_ticks;
      await page.fill('#chAnswer', JSON.stringify(badNote));
      expectedError = /^chatResponse · Вариант 2, нота 2. Проверьте начало и длину/;
      await click('#chSubmit');
      await page.waitForFunction(() => $('#chFeedback').textContent.includes('Вариант 2, нота 2'));
      assert.equal(expectedError, null);
      assert.equal((await callLive('collaboration')).review.status, 'requested');
      await page.fill('#chAnswer', '```json\n' + JSON.stringify(answer, null, 2) + '\n```');
      await page.evaluate(() => ($('#chAnswer').scrollTop = 0));
      await shot('chat-desk');
      await page.setViewportSize({ width: 900, height: 620 });
      await page.waitForTimeout(110);
      await shot('chat-small');
      assert.deepEqual(
        await page.evaluate(() =>
          ['#dialogBody', '#chPair', '#chOptions', '#chatDesk'].filter((sel) => {
            const el = document.querySelector(sel);
            return el.scrollWidth > el.clientWidth + 1;
          }),
        ),
        [],
      );
      await click('#chSubmit');
      await page.waitForSelector('[data-accept="0"]');
      await page.waitForTimeout(300);
      assert.equal((await callLive('collaboration')).review.status, 'proposed');
      assert.deepEqual(score(), ref);
      await click('[data-listen="1"]');
      await click('#stopCompare');
      await change(() => click('[data-accept="0"]'));
      const accepted = score().project;
      assert.equal(accepted.tracks[0].notes.length, ref.project.tracks[0].notes.length - 3);
      assert.deepEqual(ref.project.tracks.slice(1), accepted.tracks.slice(1));
      assert.equal(accepted.tracks[0].notes.find((n) => n.id === ref.project.next_note + 1).fine, -4.75);
      await change(() => click('#undo'));
      assert.deepEqual(score().project, ref.project);
      await page.evaluate(() => select([]));
      await click('#mcp');
      await page.fill('#direction', 'Предложи два сольных ответа');
      await click('#chOpen');
      await page.waitForFunction(() => $('#chPrompt')?.value.includes('length_ticks'));
      assert.ok(await page.isChecked('#chSeparate'));
      const b = await readPrompt();
      assert.notEqual(b.template.id, a.template.id);
      await page.fill('#chAnswer', JSON.stringify(answer));
      expectedError = /^chatResponse · Номер задания или версия партитуры в ответе не совпадает/;
      await click('#chSubmit');
      await page.waitForFunction(() => $('#chFeedback').textContent.includes('не совпадает'));
      assert.equal(expectedError, null);
      await page.fill(
        '#chAnswer',
        JSON.stringify({ ...answer, id: b.template.id, revision: b.template.revision }),
      );
      await click('#chSubmit');
      await page.waitForSelector('[data-accept="1"]');
      await page.waitForTimeout(300);
      await change(() => click('[data-accept="1"]'));
      const newPart = score().project.tracks.at(-1);
      assert.equal(newPart.name, 'Блик');
      assert.equal(newPart.notes.length, 2);
      assert.equal(newPart.instrument, ref.project.tracks[0].instrument);
      assert.deepEqual(score().project.tracks.slice(0, -1), ref.project.tracks);
      assert.deepEqual(errors, []);
      console.log(
        'Chat · minimal context, optional backing, stale answer, invalid data, comparison, undo, new track. No external service.',
      );
      return;
    }
    const initialRevision = score().revision;
    await keys('Alt+KeyJ');
    await page.waitForFunction(() => intervalGuide.packet?.columns.some((c) => c.voices));
    const mapCell = () =>
      page.evaluate(() => {
        const rect = roll.getBoundingClientRect();
        return [rect.left + xAt(181), rect.top + yAt(11) + rowHeight / 2];
      });
    await page.mouse.move(...(await mapCell()));
    assert.match(await page.textContent('#intervalInfo'), /¢/);
    await shot('intervals');
    const hoverGuide = (await callLive('studio')).editor.view.intervals;
    assert.equal(hoverGuide.hover.step, 11);
    const liveRank = await callLive('intonation', {
      revision: initialRevision,
      at: hoverGuide.hover.at,
      track: 1,
      steps: [11],
      prime: hoverGuide.prime,
    });
    assert.deepEqual(
      liveRank.columns[0].rows[0],
      await page.evaluate(() => intervalAt(intervalGuide.x).rows.find((r) => r[0] === 11)),
    );
    await page.selectOption('#intervalSource', 'tonic');
    await page.selectOption('#intervalPrime', '5');
    await page.waitForFunction(
      () => intervalGuide.packet?.prime === 5 && intervalGuide.packet?.columns[0].rows[0][2] === 0,
    );
    await click('#intervalListen');
    await page.mouse.click(...(await mapCell()));
    await keys('Escape');
    await page.waitForFunction(() => !intervalGuide.listen);
    await page.keyboard.down('Alt');
    await page.mouse.click(...(await mapCell()));
    await page.keyboard.up('Alt');
    assert.equal(intervalAuditions.length, 2);
    assert.equal(intervalAuditions[0].steps[0], 11);
    assert.equal(intervalAuditions[0].reference_step, 0);
    await page.evaluate(() => select([current().notes.find((n) => n.step !== 0).id]));
    await click('#intervalPin');
    await page.waitForFunction(
      () =>
        intervalGuide.pin !== null &&
        intervalGuide.packet?.columns[0].rows.find((r) => r[0] === intervalGuide.pin)?.[1] === 100,
    );
    await page.evaluate(() => select([]));
    await page.selectOption('#intervalSource', 't4');
    await page.selectOption('#intervalPrime', '7');
    await page.waitForFunction(() => intervalGuide.packet?.prime === 7);
    for (const width of [1151, 1211, 990, 900]) {
      await page.setViewportSize({ width, height: 620 });
      await page.waitForTimeout(110);
      const clipped = await page.evaluate(() =>
        ['.toolbar', '#intervalBar'].filter((sel) => {
          const el = document.querySelector(sel);
          return el.scrollWidth > el.clientWidth + 1 || el.getBoundingClientRect().right > innerWidth + 1;
        }),
      );
      assert.deepEqual(clipped, [], `interval guide overflow at ${width} px: ${clipped}`);
    }
    await shot('intervals-small');
    await click('#intervalClose');
    await page.setViewportSize({ width: 1366, height: 840 });
    assert.equal(score().revision, initialRevision);
    await page.locator('#roll').focus();
    await keys('Alt+KeyR');
    await page.waitForSelector('#rpGo:enabled');
    await click('#rpBefore');
    await page.waitForSelector('#rpBefore.on');
    await click('#rpAfter');
    await page.waitForSelector('#rpAfter.on');
    await click('#rpStop');
    await page.selectOption('#rpIndex', '3');
    await shot('repeats');
    await click('#rpCopy');
    await page.waitForTimeout(100);
    const repeatArgs = JSON.parse(copiedSetup);
    const repeated = await callLive('motif', repeatArgs);
    assert.equal(repeated.count, 3);
    assert.equal(repeated.matches[0].from, 7680);
    await page.setViewportSize({ width: 900, height: 620 });
    await page.waitForTimeout(120);
    await shot('repeats-small');
    assert.ok(
      await page.evaluate(
        () => $('#rpChart').getBoundingClientRect().bottom + 3 <= $('#rpMetrics').getBoundingClientRect().top,
      ),
    );
    const badRepeats = await page.evaluate(() =>
      ['#dialogBody', '#rpGrid', '#rpResults', '#rpPick', '#rpRight'].filter((sel) => {
        const el = document.querySelector(sel);
        return el.scrollWidth > el.clientWidth + 1;
      }),
    );
    assert.deepEqual(badRepeats, []);
    await click('#rpBatch');
    const expectedIDs = [
      repeated.source.ids[3],
      ...repeated.matches.filter((h) => h.track === 1).map((h) => h.ids[3]),
    ];
    await page.waitForFunction((n) => !dialog.open && selected.size === n, expectedIDs.length);
    assert.deepEqual(await page.evaluate(() => [...selected]), expectedIDs);
    const pickView = (await callLive('studio')).editor.view;
    assert.equal(pickView.selected_count, expectedIDs.length);
    assert.equal(score().revision, initialRevision);
    // Audition the very same ID set. It may have long gaps and must ignore
    // the stored project loop. Stopping returns to the previous position.
    const beforePick = score().project;
    const excerpt = beforePick.tracks[0].notes.filter((n) => expectedIDs.includes(n.id));
    const expectedPick = {
      track: 1,
      from: excerpt[0].start,
      to: Math.max(...excerpt.map((n) => n.start + n.duration)),
      notes: excerpt.length,
      mix: false,
      repeat: false,
    };
    await page.evaluate(async () => await transport('seek', 312));
    await keys('Shift+Space');
    await page.waitForFunction(() => playing && !!pickPlayback);
    assert.deepEqual((await callLive('studio')).editor.audition, expectedPick);
    assert.deepEqual(
      await page.evaluate(() => [...pickPlayback.ids].sort((a, b) => a - b)),
      [...expectedIDs].sort((a, b) => a - b),
    );
    await shot('audition');
    assert.ok(await page.evaluate(() => document.querySelector('footer').scrollWidth <= innerWidth));
    await keys('Shift+Alt+Space');
    await page.waitForFunction(() => pickPlayback?.mix);
    await keys('Escape');
    await page.waitForFunction(() => !pickPlayback && !playing && at === 312);
    assert.equal(await page.evaluate(() => selected.size), expectedIDs.length);
    const agentPick = await callLive('transport', {
      action: 'audition',
      track: 1,
      ids: expectedIDs,
      repeat: true,
      revision: initialRevision,
    });
    assert.ok(agentPick.acknowledged);
    assert.deepEqual(agentPick.editor.audition, { ...expectedPick, repeat: true });
    await page.waitForFunction(() => pickPlayback?.repeat);
    await click('#playPick');
    await page.waitForFunction(() => !playing && at === 312);
    await keys('Alt+KeyL');
    await page.waitForFunction(() => pickPlayback?.repeat);
    await keys('Alt+KeyL');
    await page.waitForFunction(() => !playing && at === 312);
    assert.equal(score().revision, initialRevision);
    await page.locator('#play').click({ button: 'right' });
    await page.getByRole('button', { name: 'Границы петли' }).click();
    await click('#lpExact');
    assert.deepEqual(await page.evaluate(() => [+$('#from').value, +$('#to').value]), [
      expectedPick.from,
      expectedPick.to,
    ]);
    await click('#lpGrid');
    const roundedPick = await page.evaluate(() => [+$('#from').value, +$('#to').value]);
    assert.ok(roundedPick[0] <= expectedPick.from && roundedPick[1] >= expectedPick.to);
    await click('#cancel');
    await page.locator('#roll').focus();
    await change(() => keys('Shift+KeyL'));
    await page.waitForFunction(() => p.loop_on && at === p.loop_start);
    assert.deepEqual([score().project.loop_start, score().project.loop_end], roundedPick);
    await change(() => keys('Meta+z'));
    assert.deepEqual(score().project, beforePick);
    console.log(
      'Selection audition · isolated IDs, mix, loop, return cursor, MCP acknowledgement and reversible project loop',
    );
    await page.evaluate((ids) => select(ids), expectedIDs);
    await page.locator('#roll').focus();
    await keys('Alt+KeyS');
    await page.waitForSelector('#sfPanel');
    await page.fill('#sfTicks', '-999999');
    await page.waitForFunction(() => $('#sfAfter').disabled);
    await page.fill('#sfTicks', '41');
    await page.fill('#sfVelocity', '-6');
    await page.selectOption('#sfRatio', '3/2');
    await page.check('#sfPure');
    await page.waitForFunction(() => !$('#sfAfter').disabled && $('#sfRows').children.length === 4);
    await click('#sfBefore');
    await page.waitForFunction(() => $('#sfBefore').classList.contains('on'));
    await page.check('#sfMix');
    await click('#sfAfter');
    await page.waitForFunction(() => $('#sfAfter').classList.contains('on'));
    await shot('shift-small');
    assert.deepEqual(
      await page.evaluate(() =>
        ['#dialogBody', '#sfPanel', '#sfRows', '#sfRatios'].filter((q) => {
          const el = $(q);
          return el.scrollWidth > el.clientWidth + 1;
        }),
      ),
      [],
    );
    await page.setViewportSize({ width: 1366, height: 840 });
    await page.waitForTimeout(100);
    await shot('shift');
    await click('#sfCopy');
    await page.waitForTimeout(90);
    const shiftArgs = JSON.parse(copiedSetup);
    assert.equal(shiftArgs.edits[0].op, 'shift');
    assert.equal(shiftArgs.edits[0].steps, 11);
    assert.equal(shiftArgs.edits[0].ticks, 41);
    assert.equal(shiftArgs.edits[0].velocity, -6);
    assert.ok(shiftArgs.dry_run);
    assert.ok((await callLive('edit', shiftArgs)).draft_id);
    await change(() => click('#form [type="submit"]'));
    const movedGroup = score().project.tracks[0].notes;
    for (const n of beforePick.tracks[0].notes) {
      const after = movedGroup.find((v) => n.id === v.id);
      if (!expectedIDs.includes(n.id)) {
        assert.deepEqual(after, n);
        continue;
      }
      assert.equal(after.start, n.start + 41);
      assert.equal(after.velocity, n.velocity - 6);
      const ratio = 2 ** ((after.step - n.step) / 19 + (after.fine - n.fine) / 1200);
      assert.ok(Math.abs(ratio - 1.5) < 1e-12);
    }
    await change(() => click('#undo'));
    // Deliver several repeat events before the first workspace write resolves.
    await page.evaluate(async (ids) => {
      select(ids);
      roll.focus();
      for (const [code, altKey, shiftKey] of [
        ['ArrowRight', true, false],
        ['ArrowRight', true, false],
        ['ArrowRight', true, false],
        ['ArrowUp', true, false],
        ['ArrowUp', true, false],
        ['ArrowUp', true, true],
        ['ArrowRight', true, true],
        ['ArrowRight', true, true],
      ]) {
        roll.dispatchEvent(
          new KeyboardEvent('keydown', {
            code,
            key: code,
            altKey,
            shiftKey,
            bubbles: true,
            cancelable: true,
          }),
        );
      }
      await queue;
    }, expectedIDs);
    const burstGroup = score().project.tracks[0].notes;
    for (const n of excerpt) {
      const after = burstGroup.find((v) => v.id === n.id);
      assert.equal(after.start, n.start + 3);
      assert.equal(after.duration, n.duration + 2);
      assert.equal(after.step, n.step + 2);
      assert.equal(after.fine, n.fine + 1);
    }
    await page.evaluate(async () => {
      for (let j = 0; j < 8; j++) await historyStep(false);
    });
    assert.deepEqual(score().project, beforePick);
    console.log(
      'Relative edits · exact 3/2, timing, dynamics, same draft through MCP, 8 queued keystrokes with undo',
    );
    await page.setViewportSize({ width: 1366, height: 840 });
    await page.evaluate(async () => {
      select([]);
      await transport('seek', 0);
      scrollXTick = 0;
      span = 16 * ppq;
      centerStep = 0;
      rowHeight = 20;
      geometry();
      paint();
    });
    await page.locator('#roll').focus();
    const beforeCommands = score();
    const command = async (q) => {
      await keys('Meta+k');
      await page.fill('#commandQuery', q);
      await keys('Enter');
    };
    await click('#commands');
    await shot('commands');
    await keys('ArrowDown');
    assert.match(await page.textContent('#commandList [aria-selected=true]'), /Лад/);
    await keys('ArrowUp');
    await page.fill('#commandQuery', '3.2.5');
    assert.ok(await page.locator('#commandList button').isDisabled());
    await keys('Enter');
    assert.ok(await page.locator('#commandQuery').isVisible());
    await page.fill('#commandQuery', '<img onerror=ignored>');
    assert.equal(await page.locator('#commandList img').count(), 0);
    await keys('Escape');
    await command('3.2.4');
    await page.waitForFunction(() => at === 9360);
    // Hold the pointer across multiple 40 ms transport polls.
    await page.locator('#goTo').click({ position: { x: 51, y: 10 }, delay: 110 });
    assert.equal(await page.locator('#dialog[open] #commandQuery').inputValue(), '003.2.4');
    await page.fill('#commandQuery', 'тик 1507');
    await keys('Enter');
    await page.waitForFunction(() => at === 1507);
    await command('Развитие');
    await page.waitForFunction(() => at === 4 * 3840);
    const targets = beforeCommands.project.tracks[2].notes.slice(0, 2);
    await command(targets.map((n) => '#' + n.id).join(', '));
    await page.waitForFunction(
      (ids) => current().id === 3 && selected.size === 2 && ids.every((x) => selected.has(x)),
      targets.map((n) => n.id),
    );
    await command('Мелодия');
    await page.waitForFunction(() => current().id === 1 && !selected.size);
    await command('41 EDO');
    assert.equal(await page.inputValue('#edo'), '41');
    await close();
    await command('тембр 1017');
    await page.waitForSelector('#sounds [data-patch="1017"].on');
    await close();
    await command('mpe daw');
    await page.waitForSelector('#dawBody');
    await close();
    await command('1');
    await page.waitForFunction(() => !at);
    await page.evaluate(() => {
      span = 16 * ppq;
      scrollXTick = 0;
      rowHeight = 22;
      focusNotes(false);
    });
    await click('#project');
    await shot('project-menu');
    await close();
    assert.equal(score().revision, beforeCommands.revision);
    await keys('Alt+b');
    await page.waitForSelector('#abPlay:enabled');
    assert.equal(await page.inputValue('#abTarget'), '12');
    assert.match(await page.textContent('#abChange'), /сдвиг|Сдвиг/);
    await click('#abA');
    await page.waitForFunction(() => +document.getElementById('abSeek').value > 2400);
    const firstAt = +(await page.inputValue('#abSeek'));
    await keys('b');
    await page.waitForFunction((x) => +document.getElementById('abSeek').value > x, firstAt);
    assert.equal(await page.getAttribute('#abB', 'aria-pressed'), 'true');
    await shot('listening');
    await keys('x');
    assert.equal(await page.getAttribute('#abX', 'aria-pressed'), 'true');
    assert.ok(await page.locator('#abMatch').isDisabled());
    await keys('a');
    await keys('x');
    await click('#abGuessA');
    assert.match(await page.textContent('#abScore'), /[01] \/ 1/);
    await click('#abAgain');
    await click('#abGuessB');
    assert.match(await page.textContent('#abScore'), /[012] \/ 2/);
    await click('#abPlay');
    await page.waitForFunction(() => !document.getElementById('abPlay').classList.contains('on'));
    await page.waitForTimeout(140);
    await click('#abStart');
    await page.waitForFunction(() => +document.getElementById('abSeek').value === 0);
    await page.selectOption('#abTrack', '1');
    await page.selectOption('#abTarget', 'own');
    await page.fill('#abNumber', '159');
    await page.waitForFunction(
      () =>
        document.getElementById('abOther').textContent === '159 EDO' &&
        !document.getElementById('abPlay').disabled,
    );
    await page.selectOption('#abRange', 'mark-5');
    await page.waitForSelector('#abPlay:enabled');
    await page.setViewportSize({ width: 900, height: 620 });
    await click('#abX');
    await shot('listening-small');
    assert.ok(
      await page.evaluate(() =>
        ['#dialogBody', '#abBox', '#abTrial', '#abChoices'].every((id) => {
          const el = document.querySelector(id);
          return el.scrollWidth <= el.clientWidth + 1 && el.scrollHeight <= el.clientHeight + 1;
        }),
      ),
    );
    await click('#abOpen');
    assert.equal(await page.inputValue('#edo'), '159');
    await close();
    await page.waitForFunction(() => !listenerView);
    await page.setViewportSize({ width: 1366, height: 840 });
    assert.equal(score().revision, beforeCommands.revision);
    const channelProc = spawn(bin, [...args, 'mcp', '--review-only']);
    let activeReply,
      channelId = 0;
    createInterface({ input: channelProc.stdout }).on('line', (line) => activeReply(JSON.parse(line)));
    const channelCall = (method, params) =>
      new Promise((resolve, reject) => {
        const id = ++channelId;
        activeReply = (r) => {
          if (r.id !== id || r.error || r.result?.isError) reject(Error(JSON.stringify(r).slice(0, 200)));
          else resolve(r.result.structuredContent ?? r.result);
        };
        channelProc.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n');
      });
    const wire = (arguments_) => channelCall('tools/call', { name: 'sound_live', arguments: arguments_ });
    try {
      await channelCall('initialize', {
        protocolVersion: '2025-11-25',
        capabilities: {},
        clientInfo: { name: 'Клиент <b>Тест</b>', version: '1' },
      });
      const pending = await wire({ action: 'offer' });
      assert.equal(pending.state, 'pending');
      await page.waitForSelector('#wireButton:visible');
      await click('#sound');
      await click('#wireOpen');
      await page.waitForSelector('#wireOffers [data-invite]');
      assert.equal(await page.textContent('#wireOffers strong'), 'Клиент <b>Тест</b>');
      assert.equal(await page.locator('#wireOffers strong b').count(), 0);
      await shot('duplex-invite');
      assert.equal((await wire({ action: 'status' })).state, 'pending');
      await click('[data-invite]');
      await page.waitForSelector('#wireActive:visible');
      const id = pending.id;
      assert.equal((await wire({ id, action: 'status' })).state, 'open');
      const echo = Buffer.alloc(1024 * 24, 7).toString('base64');
      const sent = await wire({ action: 'exchange', id, send_pcm16: echo, read_blocks: 0 });
      assert.equal(sent.accepted_blocks, 24);
      await page.waitForFunction(() => wireState?.returns === 24);
      await page.fill('#wireLevel', '25');
      await page.waitForFunction(() => wireState?.percent === 25);
      const silent = await wire({ action: 'exchange', id, read_blocks: 32 });
      assert.ok(silent.indices.length > 0 && Buffer.from(silent.pcm16, 'base64').every((x) => x === 0));
      assert.equal(silent.indices.length, silent.song_ticks.length);
      assert.ok(silent.song_ticks.every((t) => t === null));
      assert.ok(silent.song_frames.every((t) => t === null));
      assert.equal(fs.readdirSync(path.join(dir, 'inbox')).length, 0);
      await click('#wireArm');
      await page.waitForSelector('#wireCancel:visible');
      await click('#wireCancel');
      await page.waitForSelector('#wireArm:visible');
      assert.equal(fs.readdirSync(path.join(dir, 'inbox')).length, 0);
      await click('#wireArm');
      await page.waitForSelector('#wireCancel:visible');
      const tone = Buffer.alloc(32 * 1024);
      for (let i = 0; i < tone.length / 4; i++) {
        const x = Math.round(15000 * Math.sin((i * 2 * Math.PI * 440) / 48000));
        tone.writeInt16LE(x, 4 * i);
        tone.writeInt16LE(Math.floor(x / 2), 4 * i + 2);
      }
      const liveTake = await wire({
        action: 'exchange',
        id,
        send_pcm16: tone.toString('base64'),
        read_blocks: 32,
      });
      assert.equal(liveTake.accepted_blocks, 32);
      await page.waitForFunction(() => wireState?.recording?.blocks === 32);
      await shot('duplex-recording');
      await click('#wireFinish');
      await page.waitForSelector('#wireTakeNotes:visible');
      const recorded = await page.evaluate(() => wireTake.name);
      assert.deepEqual(fs.readFileSync(path.join(dir, 'inbox', recorded + '.wav')).subarray(44), tone);
      await shot('duplex-connected');
      await click('#wireDone');
      await page.waitForSelector('#wireButton.streaming');
      await click('#play');
      const heard = [];
      for (let i = 0; i < 5; i++) {
        const signal = await wire({ action: 'exchange', id, read_blocks: 32, wait_ms: 65 });
        if (signal.pcm16) heard.push(...Buffer.from(signal.pcm16, 'base64'));
      }
      assert.ok(heard.some((x) => x !== 0));
      await click('#wireButton');
      await page.waitForSelector('#wireActive:visible');
      await click('#wireHead');
      await page.waitForSelector('#wireEmpty');
      assert.equal((await wire({ action: 'status' })).state, 'closed');
      await click('#wireTakeNotes');
      await page.waitForFunction(() =>
        document.querySelector('#detectSummary')?.textContent.includes('Нот 1'),
      );
      assert.match(await page.textContent('#phraseSource'), /Ответ-/);
      await shot('duplex-notation');
      await close();
      await click('#stop');
      await page.waitForFunction(() => !playing && at === 0 && !wireState);
      assert.equal(score().revision, beforeCommands.revision);
    } finally {
      channelProc.stdin.end();
    }
    await page.waitForSelector('#mcp.connected', { state: 'detached' });
    await command('Интонация фразы');
    await page.waitForSelector('#abOpen.primary:enabled');
    assert.match(await page.textContent('#abChange'), /Отклонение/);
    await page.selectOption('#abTrack', '1');
    await page.selectOption('#abBass', '1');
    await page.waitForFunction(() =>
      document.querySelector('#abStatus').textContent.includes('другой дорожке'),
    );
    assert.ok(await page.locator('#abOpen').isDisabled());
    await page.selectOption('#abBass', '3');
    await page.selectOption('#abTarget', '5');
    await page.fill('#abNumber', '8');
    await page.waitForSelector('#abOpen.primary:enabled');
    await click('#abB');
    await page.waitForFunction(() => +document.getElementById('abSeek').value > 2400);
    assert.equal(score().revision, beforeCommands.revision);
    await shot('balance');
    await page.setViewportSize({ width: 900, height: 620 });
    await shot('balance-small');
    assert.ok(
      await page.evaluate(() =>
        ['#dialogBody', '#abBox', '#abTrial', '#abBalance'].every((id) => {
          const el = document.querySelector(id);
          return el.scrollWidth <= el.clientWidth + 1 && el.scrollHeight <= el.clientHeight + 1;
        }),
      ),
    );
    await click('#abDetails summary');
    assert.ok(await page.locator('.abShiftList b').count());
    await change(() => click('#abOpen'));
    const tunedPhrase = score().project;
    assert.notDeepEqual(tunedPhrase.tracks[0].notes, beforeCommands.project.tracks[0].notes);
    assert.deepEqual(tunedPhrase.tracks.slice(1), beforeCommands.project.tracks.slice(1));
    for (const [i, n] of tunedPhrase.tracks[0].notes.entries()) {
      const prev = beforeCommands.project.tracks[0].notes[i];
      assert.equal(n.step, prev.step);
      assert.ok(Math.abs((n.fine || 0) - (prev.fine || 0)) <= 6.40001);
    }
    await change(() => click('#undo'));
    assert.deepEqual(score().project, beforeCommands.project);
    await page.setViewportSize({ width: 1366, height: 840 });
    await keys('Shift+j');
    await click('#intonePhrase');
    await page.waitForSelector('#abOpen.primary:enabled');
    await close();
    await page.waitForFunction(() => !listenerView);
    const oldLine = score();
    assert.deepEqual(await page.evaluate(() => [spelled(6).name, spelled(7).name, spelled(-19).name]), [
      'C♯5',
      'D♭5',
      'A3',
    ]);
    await keys('Alt+i');
    await page.waitForSelector('#typeText');
    expectedError = 'typePhrase · Позиция 1 «A4,0» · Две ноты аккорда попадают на одну ступень';
    await page.fill('#typeText', 'A4,0');
    await page.waitForFunction(() =>
      document.querySelector('#typeMessage').textContent.includes('одну ступень'),
    );
    assert.ok(await page.locator('#typeInsert').isDisabled());
    assert.equal(expectedError, null);
    await page.fill('#typeText', '');
    await click('#typeExample');
    await page.waitForSelector('#typeInsert:enabled');
    await click('#typeDown');
    await click('#typeKeys button[data-tone="-19"]');
    assert.match(await page.inputValue('#typeText'), /A3/);
    await click('#typeUp');
    await page.fill('#typeText', 'A4:2@104 C♯5 D♭5 E5:2 . | C5↑ A4:2 0,7:2@92');
    await page.selectOption('#typeMode', 'layer');
    await page.fill('#typeFrom', '0');
    await page.selectOption('#typeUnit', '480');
    await page.waitForSelector('#typeInsert:enabled');
    await click('#typeSolo');
    await page.waitForSelector('#typeSolo.on');
    await click('#typeMix');
    await page.waitForSelector('#typeMix.on');
    await click('#typeStop');
    await shot('typing');
    await page.setViewportSize({ width: 900, height: 620 });
    await shot('typing-small');
    assert.ok(
      await page.evaluate(() =>
        ['#dialogBody', '#typeSheet', '.typeSetup', '.typeCode'].every((sel) => {
          const el = document.querySelector(sel);
          return el.scrollWidth <= el.clientWidth + 1 && el.scrollHeight <= el.clientHeight + 1;
        }),
      ),
    );
    await click('#typeCopy');
    const argsCopied = JSON.parse(copiedSetup);
    assert.equal(argsCopied.dry_run, true);
    assert.equal(argsCopied.edits[1].steps, await page.inputValue('#typeText'));
    assert.equal(score().revision, oldLine.revision);
    assert.equal(sendMcp('edit', argsCopied).structuredContent.dry_run, true);
    await change(() => click('#typeInsert'));
    assert.equal(score().project.tracks.length, oldLine.project.tracks.length + 1);
    const emitted = score().project.tracks.at(-1).notes;
    assert.deepEqual(
      emitted.map((n) => n.step),
      [0, 6, 7, 11, 6, 0, 0, 7],
    );
    assert.equal(emitted[0].duration, 864);
    assert.equal(emitted.at(-1).velocity, 92);
    await keys('Alt+i');
    await click('#typeReuse');
    await page.selectOption('#typeMode', 'replace');
    await page.fill('#typeText', 'C#5 Db5');
    await page.waitForSelector('#typeInsert:enabled');
    await change(() => keys('Meta+Enter'));
    assert.deepEqual(
      score()
        .project.tracks.at(-1)
        .notes.map((n) => n.step),
      [6, 7],
    );
    await change(() => click('#undo'));
    await change(() => click('#undo'));
    assert.deepEqual(score().project, oldLine.project);
    await page.setViewportSize({ width: 1366, height: 840 });
    await page.evaluate(() => {
      selectTrack(1);
      select([]);
      span = 16 * ppq;
      scrollXTick = 0;
      rowHeight = 22;
      focusNotes(false);
    });
    const gestureBase = score();
    await keys('5');
    await page.waitForSelector('[data-tool="contour"].on');
    const traceXY = await page.evaluate(() => {
      const { x, y } = roll.getBoundingClientRect();
      return { x: x + KEYS + 55, y: y + TOP + (BOTTOM - TOP) * 0.61, w: viewWidth() * 0.61, h: rowHeight };
    });
    const paintLine = async (picture) => {
      const { x, y, w, h } = traceXY;
      await page.mouse.move(x, y);
      await page.mouse.down();
      for (let j = 1; j <= 48; j++) {
        const u = j / 48;
        await page.mouse.move(
          x + w * u,
          y - h * (5 * Math.sin(Math.PI * 2 * u) + 1.2 * Math.sin(Math.PI * 6 * u) + u * 4),
        );
      }
      if (picture) await shot('contour-draw');
      await page.mouse.up();
      await page.waitForSelector('#sketchInsert:enabled');
    };
    await paintLine(true);
    await click('#sketchSolo');
    await page.waitForSelector('#sketchSolo.on');
    await click('#sketchMix');
    await page.waitForSelector('#sketchMix.on');
    await click('#sketchStop');
    await click('#sketchCopy');
    const curveCommand = JSON.parse(copiedSetup);
    assert.equal(curveCommand.edits.at(-1).op, 'contour');
    assert.equal(curveCommand.dry_run, true);
    assert.ok(curveCommand.edits.at(-1).points.length > 20);
    assert.equal(sendMcp('edit', curveCommand).structuredContent.dry_run, true);
    const curveArea = await page.locator('#sketchPlot').boundingBox();
    await drag(curveArea.x + 140, curveArea.y + 70, curveArea.x + 270, curveArea.y + 140);
    await page.waitForSelector('#sketchUndo:enabled');
    await click('#sketchUndo');
    await page.waitForSelector('#sketchInsert:enabled');
    await click('#sketchCopy');
    assert.deepEqual(JSON.parse(copiedSetup), curveCommand);
    await click('[data-sketch="notes"]');
    await page.selectOption('#sketchUnit', '480');
    await click('[data-sketch="scale"]');
    await page.selectOption('#sketchDestination', 'layer');
    await page.waitForSelector('#sketchInsert:enabled');
    await shot('contour');
    await page.setViewportSize({ width: 900, height: 620 });
    await shot('contour-small');
    assert.ok(
      await page.evaluate(() =>
        ['#dialogBody', '#sketchPanel', '.sketchFields'].every((s) => {
          const v = document.querySelector(s);
          return v.scrollWidth <= v.clientWidth + 1 && v.scrollHeight <= v.clientHeight + 1;
        }),
      ),
    );
    await page.setViewportSize({ width: 1366, height: 840 });
    assert.deepEqual(score(), gestureBase);
    await change(() => click('#sketchInsert'));
    const ladder = score().project.tracks.at(-1).notes;
    assert.ok(
      ladder.length > 3 &&
        ladder.every((n) =>
          gestureBase.project.scale.includes((((n.step - gestureBase.project.tonic) % 19) + 19) % 19),
        ),
    );
    await change(() => click('#undo'));
    assert.deepEqual(score().project, gestureBase.project);
    await paintLine(false);
    await click('[data-sketch="free"]');
    await page.selectOption('#sketchDestination', 'layer');
    await page.waitForSelector('#sketchInsert:enabled');
    await change(() => click('#sketchInsert'));
    assert.ok(score().project.tracks.at(-1).notes[0].bend.length > 4);
    await shot('contour-curve');
    await change(() => click('#undo'));
    await keys('1');
    await page.evaluate(() => {
      selectTrack(1);
      select([]);
      focusNotes(false);
    });
    assert.deepEqual(score().project, gestureBase.project);
    const beforeGuide = score();
    await click('#help');
    await click('#readGuide');
    await page.waitForFunction(() => document.querySelector('.bookImage img')?.naturalWidth > 1000);
    assert.ok((await page.locator('#bookList button').count()) > 48);
    await shot('guide');
    await click('.bookImage');
    assert.equal(await page.locator('.bookImage').getAttribute('aria-expanded'), 'true');
    await keys('Escape');
    assert.equal(await page.locator('.bookImage').getAttribute('aria-expanded'), 'false');
    await keys('Meta+f');
    await page.fill('#bookSearch', 'давление яркость');
    assert.match(await page.textContent('#bookArticle h2'), /характер/);
    await page.waitForFunction(() => document.querySelector('.bookImage img')?.naturalWidth > 1000);
    await shot('guide-search');
    await page.fill('#bookSearch', 'Что сказать агенту');
    await click('#bookArticle [data-copy]');
    assert.match(copiedSetup, /studio и score/);
    await page.fill('#bookSearch', '<img onerror=ignored>');
    assert.equal(await page.locator('#bookList img').count(), 0);
    assert.equal(await page.locator('#bookList button').count(), 0);
    await keys('Escape');
    await page.waitForFunction(() => dialog.open && document.getElementById('bookSearch').value === '');
    await close();
    await keys('Meta+f');
    await page.fill('#bookSearch', 'Карта темпа');
    await page.locator('#bookList button').filter({ hasText: 'Ускорить фразу' }).first().click();
    assert.match(await page.textContent('#bookRoute'), /Карта темпа/);
    await click('#bookRoute');
    await page.waitForFunction(() =>
      document.querySelector('#modalName').textContent.includes('Карта темпа'),
    );
    await close();
    assert.deepEqual(score(), beforeGuide);
    await click('#playKeys');
    await page.waitForSelector('#keyBoard [data-slot]');
    await click('#play');
    await page.waitForSelector('#playLights .playingKey');
    await page.waitForSelector('#keyBoard .playingKey');
    assert.ok((await page.locator('#playingPitch').textContent()).includes('Гц'));
    assert.equal(await page.locator('#keyBoard [aria-pressed=true]').count(), 0);
    await shot('playback');
    await click('#stop');
    await page.waitForFunction(
      () => !document.querySelector('#playLights i') && !document.querySelector('#keyBoard .playingKey'),
    );
    await click('#playKeys');
    await page.waitForFunction(() => !keysOpen);
    const dawBefore = score();
    // In the headless harness the virtual mixer advances when Rust receives
    // a line. Keep it ticking during WebKit screenshots, which can suspend
    // the page's poll timer. Real AudioQueue callbacks need no extra clock.
    if (!process.env.LADA_TEST_QUEUE) {
      const tick = JSON.stringify({ id: -10, method: 'exportBusy', args: {} }) + '\n';
      audioClock = setInterval(() => child.stdin.write(tick), 12);
    }
    await page.evaluate(() => window.ladaMenu('daw'));
    await page.waitForSelector('#dawOpen');
    assert.ok(await page.isDisabled('#dawPlay'));
    await click('#dawOpen');
    await page.waitForSelector('#dawPlay:enabled');
    assert.match(await page.textContent('#dawMessage'), /Тестовый/);
    await page.fill('#dawAdjust', '-5');
    await page.check('#dawRepeat');
    await page.selectOption('#dawMonitor', 'mute');
    await click('#dawPlay');
    await page.waitForSelector('#dawStop:enabled');
    await page.waitForFunction(
      () =>
        document.querySelector('#dawMessage').textContent.includes('круг') &&
        parseFloat(document.querySelector('#dawPosition').style.left) > 0,
    );
    assert.ok((await callLive('studio')).editor.view.daw);
    await shot('daw');
    await click('#dawStop');
    await page.waitForSelector('#dawPlay:enabled');
    assert.equal(await page.textContent('#dawMessage'), 'Остановлено');
    await page.selectOption('#dawMonitor', 'others');
    await page.selectOption('#dawTrack', '2');
    await page.setViewportSize({ width: 900, height: 620 });
    await page.waitForTimeout(80);
    await shot('daw-small');
    assert.equal(
      await page.evaluate(
        () =>
          document.querySelector('#dialogBody').scrollWidth <=
          document.querySelector('#dialogBody').clientWidth + 1,
      ),
      true,
    );
    await click('#dawPlay');
    await page.waitForSelector('#dawStop:enabled');
    await click('#dawOpen');
    await page.waitForFunction(() => document.querySelector('#dawLink').textContent.includes('закрыт'));
    assert.ok(await page.isDisabled('#dawPlay'));
    await click('#dawOpen');
    await page.waitForSelector('#dawPlay:enabled');
    await click('#dawPlay');
    await page.waitForSelector('#dawStop:enabled');
    await close();
    await page.waitForFunction(() => !dawView);
    clearInterval(audioClock);
    await page.setViewportSize({ width: 1366, height: 840 });
    assert.deepEqual(score(), dawBefore);
    assert.equal(
      await page.evaluate(async () => (await rpc('poll', { revision, view: { daw: true } })).daw),
      null,
    );
    const mixBefore = score();
    await keys('Shift+m');
    await page.waitForSelector('#mxPlay');
    await click('#mxPlay');
    await page.waitForFunction(() => +document.getElementById('mxChart').getAttribute('aria-valuenow') > 120);
    await page.waitForFunction(() => document.querySelector('#mxLoud').textContent !== '—', null, {
      timeout: 15000,
    });
    assert.ok((await callLive('studio')).editor.view.mixer);
    await shot('mixer');
    const slideMix = async (selector, n) =>
      page.locator(selector).evaluate((el, n) => {
        el.value = n;
        el.dispatchEvent(new Event('input', { bubbles: true }));
      }, n);
    await slideMix('#mxStrips [data-mx=gain][data-row="0"]', 127);
    await slideMix('#mxStrips [data-mx=pan][data-row="1"]', -41);
    await slideMix('#mxBus [data-mx=master]', 76);
    await click('#mxStrips [data-mix-track="1"] .solo');
    await page.waitForSelector('#mxStrips .mxMuted');
    await click('#mxA');
    assert.ok(await page.locator('#mxStrips [data-mx=gain]').first().isDisabled());
    await click('#mxB');
    assert.equal(await page.locator('#mxStrips [data-mx=gain]').first().inputValue(), '127');
    assert.ok(await page.locator('#mxPlay').evaluate((el) => el.classList.contains('on')));
    await click('#mxAll');
    await click('#mxChart');
    await page.waitForFunction(
      () => +document.getElementById('mxChart').getAttribute('aria-valuenow') > 8000,
    );
    await click('#mxStop');
    assert.equal(score().revision, mixBefore.revision);
    await change(() => click('#form [type="submit"]'));
    assert.equal(score().project.tracks[0].gain, 1.27);
    assert.equal(score().project.tracks[1].pan, -0.41);
    assert.equal(score().project.master, 0.76);
    await page.waitForFunction(() => !mixView);
    await change(() => click('#undo'));
    assert.deepEqual(score().project, mixBefore.project);
    for (const [w, h] of [
      [900, 620],
      [1024, 690],
      [1280, 720],
      [1450, 900],
    ]) {
      await page.setViewportSize({ width: w, height: h });
      await page.waitForTimeout(100);
      const bad = await page.evaluate(() =>
        [...document.querySelectorAll('header,.toolbar,aside,footer,#channel,.topsection')]
          .filter((e) => e.scrollWidth > e.clientWidth + 2)
          .map((e) => [e.id || e.className, e.scrollWidth, e.clientWidth]),
      );
      assert.deepEqual(bad, [], 'Control overflow at width ' + w);
    }
    await page.setViewportSize({ width: 1366, height: 840 });
    const monitorRev = score().revision;
    await keys('Alt+m');
    await page.selectOption('#pulseBars', '1');
    await page.fill('#pulseLatency', '35');
    await shot('metronome');
    await click('#form [type="submit"]');
    await page.waitForSelector('#pulse.counted');
    await click('#pulse');
    await page.waitForSelector('#pulse.on');
    assert.equal(score().revision, monitorRev);
    await click('#record');
    await page.waitForSelector('.readout.counting');
    // Sample the live count-in immediately. Encoding a screenshot on a busy
    // machine can take longer than the remaining beats.
    const [monitorState] = await Promise.all([callLive('studio'), keys('z'), shot('count-in')]);
    assert.ok(monitorState.editor.view.counting_in && monitorState.editor.view.metronome,
      JSON.stringify(monitorState.editor.view));
    assert.equal(await page.evaluate(() => recorded.length), 0);
    await page.waitForFunction(() => armed && playing && !counting());
    await page.evaluate(() => {
      window.ladaMidi(0xb0, 64, 127);
      window.ladaMidi(0x90, 69, 101);
      window.ladaMidi(0x80, 69, 0);
    });
    assert.equal(await page.evaluate(() => held.size), 1);
    await page.evaluate(() => window.ladaMidi(0xb0, 121, 0));
    assert.deepEqual(
      await page.evaluate(() => [held.size, pedal.size, deferredKeys.size, recorded.length]),
      [0, 0, 0, 1],
    );
    await change(() => click('#record'));
    await click('#stop');
    await change(() => click('#undo'));
    const captured = await page.evaluate(() => {
      const original = p,
        originalOrigin = takeOrigin;
      try {
        p = {
          ...original,
          loop_on: true,
          loop_start: 960,
          loop_end: 2880,
          bpm: 120,
          tempo: [{ tick: 1920, bpm: 60 }],
        };
        const info = {
          at: 2640,
          recordAt: 2640,
          record: true,
          step: 5,
          velocity: 111,
          touchMoves: [
            [
              { time: 0, cents: 4 },
              { time: 250, cents: 53 },
              { time: 375, cents: 110 },
            ],
            [
              { time: 0, cents: 0 },
              { time: 250, cents: -23 },
              { time: 375, cents: 54 },
            ],
          ],
          motion: [
            { time: 0, cents: 0 },
            { time: 250, cents: 42 },
            { time: 375, cents: 80 },
          ],
        };
        const parts = recordParts(info, true, 375);
        const sustained = recordParts(info, true, 4100);
        takeOrigin = null;
        const delayed = recordTime(2500, performance.now() + 500);
        return { parts, sustained, delayed };
      } finally {
        p = original;
        takeOrigin = originalOrigin;
      }
    });
    assert.deepEqual(
      captured.parts.map((n) => [n.start, n.duration]),
      [
        [2640, 240],
        [960, 240],
      ],
    );
    assert.equal(captured.parts[0].bend.at(-1).cents, 42);
    assert.equal(captured.parts[1].bend[0].cents, 42);
    assert.equal(captured.parts[1].bend.at(-1).cents, 80);
    for (const [axis, value] of [
      ['pressure', 53],
      ['slide', 41],
    ]) {
      assert.equal(captured.parts[0].modulation[axis].at(-1).value, value);
      assert.equal(captured.parts[1].modulation[axis][0].value, value);
    }
    assert.equal(
      captured.sustained.reduce((s, n) => s + n.duration, 0),
      1920,
    );
    assert.ok(Math.abs(captured.delayed - (2500 - 0.035 * 960)) < 1e-6);
    await page.locator('#record').click({ button: 'right' });
    await page.selectOption('#pulseBars', '0');
    await page.fill('#pulseLatency', '0');
    await page.uncheck('#pulseEnabled');
    await page.press('#pulseSnap', 'Home');
    assert.ok(await page.locator('#pulseLengths').isDisabled());
    await shot('free-timing');
    await click('#form [type="submit"]');
    await page.waitForFunction(
      () => !dialog.open && !monitorSettings.enabled && monitorSettings.count_bars === 0,
    );
    await keys('Escape');
    {
      const prior = score().project;
      assert.equal(JSON.parse(fs.readFileSync(path.join(dir, 'monitor.json'), 'utf8')).snap_percent, 0);
      await click('#stop');
      await page.waitForFunction(() => !playing);
      // A key can be timestamped immediately after Record but delivered
      // after the transport reply. Stale input from before Record stays out.
      const firstAttack = await page.evaluate(() => {
        $('#record').click();
        return performance.now();
      });
      await page.waitForFunction(
        () => armed && playing && !counting() && performance.now() - takeStarted > 700,
      );
      const gate = await page.evaluate((stamp) => {
        return [captureFrom - 1, stamp].map((when) => {
          beginKey('KeyB', 104, 0, 96, when);
          window.ladaMidi(0x90, 69, 101, when);
          const flags = [held.get('KeyB').record, held.get('midi0-69').record];
          release('KeyB', false);
          release('midi0-69', false);
          return flags;
        });
      }, firstAttack);
      assert.deepEqual(gate, [
        [false, false],
        [true, true],
      ]);
      const timing = await page.evaluate(() => {
        const now = performance.now(),
          host = 87654321000;
        const start = host + (takeStarted - now) * 1000;
        const msg = (ms, s, k, v) => [Math.round(start + ms * 1000), 0x20000000 | (s << 16) | (k << 8) | v];
        const packets = [
          msg(137.25, 0x90, 69, 101),
          msg(202.25, 0xe0, 0, 96),
          msg(202.25, 0xd0, 113, 0),
          msg(202.25, 0xb0, 74, 108),
          msg(310.5, 0x80, 69, 0),
          msg(312, 0xb0, 121, 0),
          msg(331.25, 0x90, 71, 107),
          msg(378, 0x80, 71, 0),
          msg(460, 0x90, 75, 92),
          msg(585, 0x80, 75, 0),
        ];
        midiClock = Infinity;
        midiEpoch = null;
        syncHostClock(host, now);
        window.ladaMidiPacket(packets.flat(), host);
        const originalSettings = monitorSettings;
        const raw = recorded.map((n) => [n.start, n.duration]);
        const variants = [];
        const info = { at: 134, recordAt: 134, record: true, step: 4, velocity: 113 };
        for (const [snap_percent, snap_lengths] of [
          [0, true],
          [50, true],
          [100, true],
          [100, false],
          [50, false],
        ]) {
          monitorSettings = { ...originalSettings, snap_percent, snap_lengths };
          const n = recordParts(info, true, 173.25)[0];
          variants.push([n.start, n.duration]);
        }
        monitorSettings = originalSettings;
        const c = tempoClock();
        const ideal = [
          [137.25, 173.25],
          [331.25, 46.75],
          [460, 125],
        ].map(([ms, d]) => [
          Math.round(c.tick(c.seconds(takeOrigin) + ms / 1000)),
          Math.round(c.tick(d / 1000)),
        ]);
        return { raw, ideal, variants, grid: grid(), first: recorded[0], tick: playedTicks(info, 173.25) };
      });
      assert.deepEqual(timing.raw, timing.ideal);
      assert.equal(timing.grid, 240);
      const n = timing.tick,
        q = Math.max(240, Math.round(n / 240) * 240);
      assert.deepEqual(timing.variants, [
        [134, Math.round(n)],
        [187, Math.round((q + n) / 2)],
        [240, q],
        [240, Math.round(n)],
        [187, Math.round(n)],
      ]);
      const at = 65 / 173.25;
      const bend = timing.first.bend.find((b) => b.cents === 100);
      assert.ok(Math.abs(bend.at - at) < 1e-7);
      for (const [axis, target] of [
        ['pressure', 113],
        ['slide', 108],
      ]) {
        const point = timing.first.modulation[axis].find((q) => q.value === target);
        assert.ok(Math.abs(point.at - at) < 1e-7);
      }
      await change(() => click('#record'));
      await click('#stop');
      const fresh = score().project.tracks[0].notes.filter((n) => n.id >= prior.next_note);
      assert.deepEqual(
        fresh.map((n) => [n.start, n.duration]),
        timing.raw,
      );
      await change(() => click('#undo'));
      assert.deepEqual(score().project, prior);
      console.log(
        'Free MIDI recording · delayed batch, pitch/pressure/CC74 and 5 snap combinations · ticks',
        JSON.stringify(timing.raw),
      );
      await keys('Alt+m');
      await page.press('#pulseSnap', 'End');
      await click('#form [type="submit"]');
      await page.waitForFunction(() => !dialog.open && monitorSettings.snap_percent === 100);
    }
    const beforeMpe = score().project;
    await page.evaluate(() => window.ladaMenu('midi'));
    await page.selectOption('#midiSource', '7');
    await page.selectOption('#midiRouting', 'lower');
    assert.equal(await page.inputValue('#midiRange'), '48');
    assert.equal(await page.inputValue('#midiMode'), 'hz');
    await shot('mpe');
    await click('#form [type="submit"]');
    await page.waitForFunction(() => !dialog.open && midiRouting === 'lower');
    await keys('d');
    await page.waitForFunction(() => stepEntry);
    await page.evaluate(() => {
      window.ladaMidi(0xb0, 64, 127);
      window.ladaMidi(0xe1, 0, 65);
      window.ladaMidi(0xd1, 50, 0);
      window.ladaMidi(0xb1, 74, 27);
      window.ladaMidi(0x91, 69, 101);
      window.ladaMidi(0x81, 69, 0);
      window.ladaMidi(0xe1, 0, 63);
      window.ladaMidi(0xd1, 10, 0);
      window.ladaMidi(0xb1, 74, 100);
      window.ladaMidi(0x91, 72, 98);
      window.ladaMidi(0x99, 77, 99);
    });
    await page.waitForTimeout(70);
    await page.evaluate(() => {
      window.ladaMidi(0xe0, 0, 96);
      window.ladaMidi(0xd0, 30, 0);
      window.ladaMidi(0xb0, 74, 80);
    });
    await page.waitForTimeout(50);
    assert.deepEqual(
      await page.evaluate(() => [...held.values()].map((v) => Math.round(v.wheel))),
      [100, 100, 100],
    );
    await change(() =>
      page.evaluate(() => {
        window.ladaMidi(0x81, 72, 0);
        window.ladaMidi(0x89, 77, 0);
        window.ladaMidi(0xb0, 64, 0);
      }),
    );
    const mpeNotes = score()
      .project.tracks[0].notes.filter((n) => n.id >= beforeMpe.next_note)
      .sort((a, b) => a.step - b.step);
    assert.equal(mpeNotes.length, 3);
    assert.deepEqual(
      mpeNotes.map((n) => [n.modulation.pressure.at(-1).value, n.modulation.slide.at(-1).value]),
      [
        [50, 27],
        [40, 116],
        [30, 80],
      ],
    );
    for (const [i, n] of mpeNotes.entries()) {
      assert.ok(Math.abs((n.step * 1200) / beforeMpe.edo + n.fine - [75, 225, 800][i]) < 0.00001);
      assert.equal(n.bend[0].cents, 0);
      assert.equal(n.bend.at(-1).cents, 100);
    }
    await keys('d');
    await change(() => click('#undo'));
    assert.deepEqual(score().project, beforeMpe);
    await page.evaluate(() => window.ladaMenu('midi'));
    await page.selectOption('#midiRouting', 'upper');
    await page.selectOption('#midiRouting', 'midi');
    assert.equal(await page.inputValue('#midiRange'), '2');
    await click('#form [type="submit"]');
    await page.waitForFunction(() => !dialog.open && midiRouting === 'midi');
    await keys('Enter');
    await keys('Escape');
    assert.ok(await page.evaluate(() => window.ladaMenu('selectAll')));
    assert.equal(
      (await callLive('studio')).editor.view.selected_count,
      score().project.tracks[0].notes.length,
    );
    await keys('Escape');
    const original = score().project;
    await keys('Alt+g');
    await page.waitForSelector('#mhAfter:enabled');
    assert.equal(await page.inputValue('#mhGrid'), '12');
    await page.selectOption('#mhScope', 'all');
    await page.selectOption('#mhPreset', 'arch');
    await page.waitForSelector('#mhAfter:enabled');
    await click('#mhAdd');
    assert.equal(await page.locator('#mhIndex option').count(), 4);
    await click('#mhDelete');
    assert.equal(await page.locator('#mhIndex option').count(), 3);
    await page.waitForSelector('#mhAfter:enabled');
    await shot('morph');
    const graph = await page.locator('#mhChart').boundingBox();
    const ux = (u) => graph.x + (graph.width * u) / 700,
      vy = (v) => graph.y + (graph.height * v) / 224;
    await page.mouse.click(ux(202), vy(60));
    await page.waitForSelector('#mhAfter:enabled');
    assert.equal(await page.locator('#mhIndex option').count(), 4);
    const pointerLevel = +(await page.inputValue('#mhAmount'));
    assert.ok(Math.abs(pointerLevel - 56) <= 1);
    await keys('ArrowDown');
    assert.equal(+(await page.inputValue('#mhAmount')), pointerLevel - 1);
    await keys('Delete');
    await page.waitForSelector('#mhAfter:enabled');
    await page.mouse.click(ux(280), vy(172));
    await click('#mhBefore');
    await page.waitForSelector('#mhBefore.on');
    await page.waitForTimeout(100);
    await click('#mhAfter');
    await page.waitForSelector('#mhAfter.on');
    await page.waitForTimeout(100);
    await click('#mhStop');
    await page.selectOption('#mhScope', 'track');
    await page.selectOption('#mhPreset', 'hold');
    await page.waitForSelector('#mhAfter:enabled');
    await change(() => click('#form [type="submit"]'));
    const morphed = score().project;
    assert.equal(morphed.edo, original.edo);
    assert.deepEqual(morphed.tracks.slice(1), original.tracks.slice(1));
    assert.ok(morphed.tracks[0].notes.some((n) => Math.abs(n.fine) > 1));
    for (const n of morphed.tracks[0].notes) {
      const base = (12 * n.step) / morphed.edo + n.fine / 100;
      assert.ok(Math.abs(base - Math.round(base)) < 1e-8);
    }
    await change(() => click('#undo'));
    assert.deepEqual(score().project, original);
    const rawScale = '! Lada test\nПять ступеней · чистые интервалы\n5\n9/8\n5/4\n3/2\n7/4\n2/1\n';
    fs.writeFileSync(path.join(dir, 'ui.scl'), rawScale);
    await click('#scale');
    await click('#scaleImport');
    await page.waitForSelector('#scChoices');
    await page.fill('#scGrid', '2');
    await page.waitForFunction(() => document.querySelector('#scSummary').classList.contains('bad'));
    assert.ok(await page.locator('#form [type="submit"]').isDisabled());
    await page.fill('#scGrid', '31');
    await page.waitForFunction(() => document.querySelector('#scApprox span').textContent === '31 EDO');
    await shot('scala');
    await click('#scRaw');
    await page.waitForTimeout(140);
    await click('#scApprox');
    await page.waitForTimeout(120);
    await click('#scStop');
    const approx = (await callLive('tuning', { edo: 31, scl: rawScale })).scala.fit;
    assert.deepEqual(score().project, original);
    await change(() => click('#form [type="submit"]'));
    assert.equal(score().project.edo, 31);
    assert.deepEqual(score().project.scale, approx.steps);
    await change(() => click('#undo'));
    assert.deepEqual(score().project, original);
    await page.evaluate(() => {
      fold = false;
      rebuild();
      focusNotes(false);
    });
    await click('#tempoMap');
    await page.fill('#tcEnd', '144');
    await page.fill('#tcBeats', '8');
    await click('#tcRamp');
    assert.equal(await page.inputValue('#tcBar'), '3');
    assert.equal(await page.inputValue('#tcBpm'), '144');
    const tempoRect = await page.locator('#tcChart').boundingBox();
    const tx = tempoRect.x + 46 + (tempoRect.width - 63) * 0.54;
    await drag(tx, tempoRect.y + 88, tx + 23, tempoRect.y + 116);
    await page.fill('#tcBpm', '90');
    await keys('Tab');
    await click('#tcUndo');
    await click('#tcRedo');
    await page.fill('#tcBeats', '6');
    await page.fill('#tcEnd', '112');
    await click('#tcRamp');
    await shot('tempo');
    await click('#tcBefore');
    await page.waitForTimeout(140);
    await click('#tcAfter');
    await page.waitForTimeout(180);
    await click('#tcStop');
    assert.deepEqual(score().project, original);
    await page.setViewportSize({ width: 900, height: 620 });
    await page.waitForTimeout(130);
    await shot('tempo-small');
    const overflow = await page.evaluate(
      () => document.querySelector('#tcPanel').scrollWidth - document.querySelector('#tcPanel').clientWidth,
    );
    assert.ok(overflow <= 2, 'Tempo panel overflow ' + overflow);
    await page.setViewportSize({ width: 1366, height: 840 });
    await change(() => click('#tcApply'));
    assert.ok(score().project.tempo.length > 32);
    const compareTicks = [0, 24, 239, 240, 359, 7580, 7680, 12421, 16311, 23641, 30720];
    const conductor = await callLive('tempo', { ticks: compareTicks });
    const display = await page.evaluate(
      (ticks) => ticks.map((tick) => tempoClock().seconds(tick)),
      compareTicks,
    );
    conductor.ticks.forEach((row, i) => assert.ok(Math.abs(display[i] - row.seconds) < 1e-8));
    await page.evaluate(() => transport('seek', 8320));
    await page.waitForFunction(() => document.querySelector('#bpm').value === '144');
    await page.fill('#bpm', '137.4');
    await change(() => keys('Enter'));
    assert.equal(score().project.tempo.find((pt) => pt.tick === 7680).bpm, 137.4);
    assert.equal(await page.evaluate(() => at), 8320);
    await change(() => click('#undo'));
    await change(() => click('#undo'));
    await keys('Enter');
    assert.deepEqual(score().project, original);
    await keys('Alt+t');
    await click('#tcCancel');
    await click('#playKeys');
    await page.waitForSelector('#keyBoard button[data-slot="0"]');
    assert.equal(await page.locator('#keyBoard button').count(), 40);
    const activeMap = await page.evaluate(() => keyMap);
    assert.deepEqual((await callLive('tuning', { keyboard: {} })).keyboard, activeMap);
    await page.keyboard.down('KeyZ');
    await page.keyboard.down('KeyA');
    await page.keyboard.down('Digit1');
    await page.waitForSelector('[data-slot="30"].sounding');
    assert.equal(await page.evaluate(() => held.size), 3);
    assert.equal(await page.evaluate(() => armed), false);
    await shot('keyboard');
    await page.keyboard.up('KeyZ');
    await page.keyboard.up('KeyA');
    await page.keyboard.up('Digit1');
    await page.setViewportSize({ width: 900, height: 620 });
    await page.waitForTimeout(100);
    await shot('keyboard-small');
    assert.deepEqual(
      await page.evaluate(() =>
        [...document.querySelectorAll('#keyDock,#keyBoard,#keyControls,#keyBoard button,.toolbar')]
          .filter((e) => e.scrollWidth > e.clientWidth + 2 || e.scrollHeight > e.clientHeight + 2)
          .map((e) => [e.id || e.className, e.scrollWidth, e.clientWidth, e.scrollHeight, e.clientHeight]),
      ),
      [],
    );
    await page.setViewportSize({ width: 1366, height: 840 });
    await page.selectOption('#keyLayout', 'scale');
    await page.waitForFunction(() => keyMap.scale_degrees);
    assert.ok(await page.evaluate(() => keyMap.steps.every((s) => s === null || inScale(s))));
    await page.selectOption('#keyLayout', 'custom');
    await page.fill('#keyX', '2');
    await page.fill('#keyY', '7');
    await page.fill('#keyZ', '-19');
    await click('#form [type="submit"]');
    await page.waitForFunction(() => keyMap.layout.mode === 'custom');
    assert.equal((await callLive('studio')).editor.view.keyboard.y, 7);
    await keys('Alt+d');
    await page.waitForFunction(() => stepEntry);
    const id0 = original.next_note;
    await page.keyboard.down('KeyZ');
    await page.keyboard.down('KeyA');
    await page.keyboard.up('KeyZ');
    await change(() => page.keyboard.up('KeyA'));
    assert.deepEqual(
      score()
        .project.tracks[0].notes.filter((n) => n.id >= id0)
        .map((n) => n.step),
      [-19, -12],
    );
    await change(() => click('[data-slot="2"]'));
    assert.equal(score().project.tracks[0].notes.find((n) => n.id === id0 + 2).step, -15);
    await page.waitForFunction(() => stepCursor === null && at === 480);
    // Queue three chords in a single event-turn before any of the writes
    // return. Their positions must be independent of native round trip time.
    await page.evaluate(() => {
      roll.focus();
      for (let k = 0; k < 3; k++) {
        for (const type of ['keydown', 'keyup']) {
          for (const code of ['KeyZ', 'KeyA', 'KeyQ']) {
            roll.dispatchEvent(new KeyboardEvent(type, { code, bubbles: true, cancelable: true }));
          }
        }
      }
    });
    await page.waitForFunction(() => !pending && stepCursor === null && at === 1200);
    assert.deepEqual(
      score()
        .project.tracks[0].notes.filter((n) => n.id >= id0 + 3)
        .map((n) => n.start),
      [480, 480, 480, 720, 720, 720, 960, 960, 960],
    );
    await keys('Alt+d');
    for (let i = 0; i < 3; i++) await change(() => click('#undo'));
    await change(() => click('#undo'));
    await change(() => click('#undo'));
    assert.deepEqual(score().project, original);
    await keys('Equal');
    await page.waitForFunction(() => keyMap.origin === -18);
    await keys('Backquote');
    await page.waitForFunction(() => !keysOpen);
    await keys('Backquote');
    await page.waitForFunction(() => keyMap && keyMap.origin === -18 && keyMap.y === 7);
    await click('#hideKeys');
    await keys('Enter');
    await click('#arrange');
    assert.equal(await page.inputValue('#arrFirst'), '1');
    assert.equal(await page.inputValue('#arrBars'), '4');
    const sectionMap = await page.locator('#arrMap').boundingBox();
    const sectionSize = (sectionMap.width - 143) / original.bars;
    await drag(
      sectionMap.x + 141 + sectionSize * 4.5,
      sectionMap.y + 60,
      sectionMap.x + 141 + sectionSize * 1.5,
      sectionMap.y + 70,
    );
    assert.equal(await page.inputValue('#arrFirst'), '2');
    assert.equal(await page.inputValue('#arrBars'), '4');
    await click('[data-mark="0"]');
    await page.fill('#arrBefore', '9');
    await page.fill('#arrTranspose', '1');
    await click('#arrPlay');
    await shot('arrange');
    await change(() => click('#arrApply'));
    const longer = score().project;
    assert.equal(longer.bars, 12);
    assert.ok(longer.tracks.every((t, i) => t.notes.length > original.tracks[i].notes.length));
    assert.equal(longer.markers.at(-1).bar, 9);
    await change(() => click('#undo'));
    assert.deepEqual(score().project, original);
    await keys('Shift+f');
    await page.fill('#arrFirst', '2');
    await page.fill('#arrName', 'Ответ');
    await change(() => click('#arrMark'));
    assert.equal(score().project.markers[1].name, 'Ответ');
    await change(() => click('#undo'));
    assert.deepEqual(score().project, original);
    await keys('Enter');
    const harmonyBefore = score().project;
    await keys('Shift+a');
    const lanePoint = async (tick, value) =>
      page.evaluate(
        ([tick, value]) => {
          const rect = roll.getBoundingClientRect();
          return [rect.left + xAt(tick), rect.top + laneY(value)];
        },
        [tick, value],
      );
    assert.equal(await page.evaluate(() => lowerLane), 'expression');
    const startLane = await page.evaluate(() => scrollXTick);
    for (const [pos, val] of [
      [0.08, 0.22],
      [0.36, 0.98],
      [0.62, 0.5],
      [0.8, 0.89],
      [0.97, 0.1],
    ]) {
      const xy = await lanePoint(startLane + pos * 15360, val);
      await change(() => page.mouse.click(...xy));
    }
    assert.equal(score().project.tracks[0].automation.expression.length, 5);
    const pointA = score().project.tracks[0].automation.expression[2];
    const xyz = await lanePoint(pointA.tick, pointA.value);
    await change(() => drag(...xyz, xyz[0] + 37, xyz[1] - 10));
    assert.equal(score().project.tracks[0].automation.expression.length, 5);
    await shot('automation');
    const curve = await callLive('automation', { revision: score().revision, track: 1, lane: 'expression' });
    assert.equal(curve.points.length, 5);
    const eraseAt = await lanePoint(curve.points[2].tick, curve.points[2].value);
    await change(() => page.mouse.click(...eraseAt, { button: 'right' }));
    assert.equal(score().project.tracks[0].automation.expression.length, 4);
    await keys('Shift+a');
    assert.equal(await page.evaluate(() => lowerLane), 'pan');
    const menuAt = await page.evaluate(() => [
      roll.getBoundingClientRect().left + 30,
      roll.getBoundingClientRect().top + BOTTOM + 20,
    ]);
    await page.mouse.click(...menuAt);
    await change(() => page.getByText('Слева направо', { exact: false }).first().click());
    assert.equal(score().project.tracks[0].automation.pan.length, 2);
    for (let i = 0; i < 8; i++) await change(() => click('#undo'));
    assert.deepEqual(score().project, harmonyBefore);
    await keys('Shift+a');
    assert.equal(await page.evaluate(() => lowerLane), 'velocity');
    const motiveIds = harmonyBefore.tracks[0].notes.slice(0, 13).map((n) => n.id);
    await page.evaluate((ids) => select(ids), motiveIds);
    await keys('Alt+KeyH');
    await page.waitForSelector('#glideNew:enabled');
    await click('#glideOld');
    await page.waitForSelector('#glideOld.on');
    await click('#glideTie');
    await page.fill('#glideTime', '181');
    await page.fill('#glideGap', '720');
    await page.waitForSelector('#glideNew:enabled');
    await click('#glideMix');
    await click('#glideNew');
    await page.waitForSelector('#glideNew.on');
    await shot('glide');
    await click('#glideStop');
    await page.locator('#glideGraph').focus();
    await keys('ArrowRight');
    await click('#glideCopy');
    await page.waitForTimeout(60);
    const portamento = JSON.parse(copiedSetup);
    assert.equal(portamento.edits[0].ticks, 181);
    assert.equal(portamento.edits[0].tie, true);
    assert.equal(portamento.edits[0].gap, 720);
    assert.equal(portamento.dry_run, true);
    const glideTrial = await callLive('edit', portamento);
    assert.equal(glideTrial.committed, false);
    await page.setViewportSize({ width: 900, height: 620 });
    await page.waitForTimeout(100);
    assert.ok(await page.evaluate(() => $('#dialogBody').scrollWidth <= $('#dialogBody').clientWidth + 1));
    await shot('glide-small');
    await change(() => click('#form [type="submit"]'));
    await page.waitForSelector('#dialog:not([open])', { state: 'attached' });
    const connected = score().project;
    assert.ok(connected.tracks[0].notes.length < harmonyBefore.tracks[0].notes.length);
    assert.ok(connected.tracks[0].notes[0].bend?.length > 1);
    assert.deepEqual(connected.tracks.slice(1), harmonyBefore.tracks.slice(1));
    await change(() => click('#undo'));
    assert.deepEqual(score().project, harmonyBefore);
    await page.setViewportSize({ width: 1366, height: 840 });
    await page.locator('#roll').focus();
    await page.evaluate((ids) => select(ids), motiveIds);
    await keys('Shift+g');
    await page.waitForSelector('[data-motif="echo"]');
    await click('#mvEnds');
    await page.waitForFunction(() => $('#mvStats')?.textContent.includes('закреплено 2'));
    await page.locator('#mvGraph').focus();
    await keys('ArrowRight');
    await keys('Space');
    await page.waitForFunction(() => $('#mvStats')?.textContent.includes('закреплено 3'));
    await click('#mvShuffle');
    await click('[data-motif="color"]');
    await click('#mvBefore');
    await page.waitForSelector('#mvNeedle:visible');
    await click('#mvAfter');
    await page.waitForSelector('#mvNeedle:visible');
    await shot('motif');
    await click('#mvStop');
    assert.deepEqual(score().project, harmonyBefore);
    const comparison = await callLive('motif', {
      revision: score().revision,
      motif: { track: 1, ids: motiveIds, pin: [motiveIds[0], motiveIds.at(-1), motiveIds[1]], seed: 1 },
    });
    await change(() => click('#form [type="submit"]'));
    assert.deepEqual(
      score()
        .project.tracks[0].notes.slice(0, 13)
        .map((n) => n.step),
      comparison.variants.find((v) => v.style === 'color').steps,
    );
    assert.deepEqual(score().project.tracks[0].notes.slice(13), harmonyBefore.tracks[0].notes.slice(13));
    await change(() => click('#undo'));
    await page.evaluate((ids) => select(ids), motiveIds);
    await keys('Shift+g');
    await page.selectOption('#mvPlace', 'after');
    await page.waitForSelector('#dialogError:visible');
    assert.ok(await page.locator('#form [type="submit"]').isDisabled());
    await page.selectOption('#mvPlace', 'bar');
    assert.equal(await page.inputValue('#mvBar'), '9');
    await page.fill('#mvBar', '1e40');
    await page.waitForSelector('#dialogError:visible');
    await page.fill('#mvBar', '9');
    await page.waitForSelector('#form [type="submit"]:enabled');
    await click('[data-motif="answer"]');
    await change(() => click('#form [type="submit"]'));
    assert.equal(score().project.tracks[0].notes.length, harmonyBefore.tracks[0].notes.length + 13);
    assert.equal(score().project.tracks[0].notes.at(-13).start, 30720);
    await change(() => click('#undo'));
    assert.deepEqual(score().project, harmonyBefore);
    await keys('Escape');
    await keys('Shift+h');
    await page.waitForSelector('[data-cvstyle="smooth"]');
    assert.equal(await page.locator('[data-cvstyle]').count(), 3);
    await page.selectOption('#cvPalette', 'neutral');
    await page.selectOption('#cvTuning', 'exact');
    await click('[data-cvstyle="contrary"]');
    await click('[data-cvplay="duet"]');
    await page.waitForSelector('#cvNeedle:visible');
    await shot('counterline');
    await click('#cvStop');
    await change(() => click('#form [type="submit"]'));
    assert.equal(score().project.tracks[4].notes.length, harmonyBefore.tracks[0].notes.length);
    assert.ok(score().project.tracks[4].notes.some((n) => Math.abs(n.fine) > 1));
    await change(() => click('#undo'));
    assert.deepEqual(score().project, harmonyBefore);
    await keys('Escape');
    await click('#timbre');
    await page.waitForFunction(() => document.querySelector('#toneInfo')?.textContent.includes('мс'));
    await click('#toneStable');
    await page.selectOption('#toneMode', 'mix');
    await click('#toneBefore');
    await page.waitForSelector('#toneBefore.on');
    await click('#toneAfter');
    await page.waitForSelector('#toneAfter.on');
    await shot('tone');
    await slideMix('#tone_partial_tuning', 100);
    await page.waitForFunction(() =>
      document.querySelector('#tonePartialInfo')?.textContent.includes('×2,9875'),
    );
    await page.locator('#toneGraph').focus();
    await page.keyboard.press('ArrowRight');
    assert.match(await page.textContent('#tonePartialInfo'), /№4.+×4,0000/);
    await page.keyboard.press('ArrowLeft');
    await click('#toneAfter');
    await page.waitForSelector('#toneAfter.on');
    await shot('tone-grid');
    await change(() => click('#form [type="submit"]'));
    assert.equal(score().project.tracks[0].tone.partial_tuning, 100);
    assert.deepEqual(score().project.tracks[0].notes, harmonyBefore.tracks[0].notes);
    await change(() => click('#undo'));
    assert.deepEqual(score().project, harmonyBefore);
    await keys('Shift+t');
    await click('#toneStable');
    await click('#tonePure');
    await page.waitForSelector('#tone_partial_tuning:disabled');
    await page.waitForSelector('#tone_brightness:disabled');
    assert.deepEqual(score().project, harmonyBefore);
    await change(() => click('#form [type="submit"]'));
    assert.equal(score().project.tracks[0].tone.pure, true);
    assert.equal(score().project.tracks[0].tone.width, 0);
    assert.equal(await page.locator('#choose b').textContent(), 'Синус');
    await keys('Shift+t');
    await click('#toneReset');
    await change(() => click('#form [type="submit"]'));
    assert.deepEqual(score().project, harmonyBefore);
    await keys('Shift+k');
    await page.waitForSelector('#shapeAfter');
    await click('[data-shape="1"]');
    await page.waitForSelector('#form [type="submit"]:enabled');
    const shapeRevision = score().revision;
    await click('#shapeBefore');
    await page.waitForSelector('#shapeBefore.on');
    await click('#shapeMix');
    await click('#shapeAfter');
    await page.waitForSelector('#shapeAfter.on');
    assert.equal(score().revision, shapeRevision);
    await shot('phrasing');
    await click('#shapeSeed');
    await click('[data-shape="3"]');
    await page.waitForSelector('#form [type="submit"]:enabled');
    await change(() => click('#form [type="submit"]'));
    const shaped = score().project.tracks[0].notes;
    assert.equal(shaped[0].start + shaped[0].duration, shaped[1].start);
    assert.equal(shaped[0].step, harmonyBefore.tracks[0].notes[0].step);
    await change(() => click('#undo'));
    assert.deepEqual(score().project, harmonyBefore);
    await keys('Shift+j');
    await page.waitForSelector('[data-voice]');
    assert.ok((await page.locator('[data-voice]').count()) >= 3);
    await click('#intoneNext');
    await page.waitForFunction(() => +document.querySelector('#intoneTick').value > 0);
    await page.waitForSelector('#intonePrev:enabled');
    await click('#intonePrev');
    await page.waitForFunction(() => +document.querySelector('#intoneTick').value === 0);
    await page.waitForSelector('#intoneApply:enabled');
    await click('#intoneOriginal');
    await page.waitForSelector('#intoneOriginal.on');
    await click('#intoneTuned');
    await page.waitForSelector('#intoneTuned.on');
    await shot('intonation');
    await change(() => click('#intoneApply'));
    assert.notDeepEqual(score().project, harmonyBefore);
    await change(() => click('#undo'));
    assert.deepEqual(score().project, harmonyBefore);
    await click('#choose');
    assert.equal(await page.evaluate(() => window.ladaMenu('selectAll')), false);
    assert.equal(await page.locator('[data-patch]').count(), 1024);
    await page.waitForSelector('#libOrder:enabled');
    const firstSound = () => page.locator('.soundRow').first().getAttribute('data-patch');
    const currentSound = score().project.tracks[0].instrument;
    await page.selectOption('#libOrder', 'similar');
    assert.equal(+(await firstSound()), currentSound);
    await page.selectOption('#libOrder', 'contrast');
    assert.notEqual(+(await firstSound()), currentSound);
    await page.selectOption('#libOrder', 'fast');
    assert.match(await page.locator('.libBands').first().innerText(), /мс/);
    await page.selectOption('#libOrder', 'number');
    await click('[data-family="Акустика"]');
    assert.equal(await page.locator('[data-patch]').count(), 24);
    const beforeAcoustic = score();
    await click('[data-patch="1005"] button:first-child');
    await page.waitForSelector('#audition.on');
    assert.equal(score().revision, beforeAcoustic.revision);
    await shot('acoustic');
    await change(() => click('#usePatch'));
    assert.equal(score().project.tracks[0].instrument, 1005);
    assert.equal(await page.locator('#choose b').textContent(), 'Концертная арфа');
    await click('#timbre');
    await page.waitForFunction(() => document.querySelector('#toneEngine')?.textContent.includes('VSCO'));
    assert.equal(await page.locator('#tone_width').count(), 0);
    await click('#toneAfter');
    await page.waitForSelector('#toneAfter.on');
    await shot('acoustic-tone');
    await click('#tonePure');
    await page.waitForFunction(() => document.querySelector('#toneEngine')?.textContent.includes('Синус'));
    await keys('Escape');
    await change(() => click('#undo'));
    assert.deepEqual(score().project, beforeAcoustic.project);
    await click('#choose');
    await page.fill('#search', 'glass');
    assert.equal(await page.locator('[data-patch]').count(), 50);
    const beforePatch = score().revision;
    await keys('ArrowDown');
    assert.ok(await page.locator('[data-patch="701"].on').isVisible());
    await keys('ArrowDown');
    assert.ok(await page.locator('[data-patch="702"].on').isVisible());
    await keys('ArrowUp');
    await click('#libLike');
    await page.waitForFunction(() => document.querySelector('#libOrder')?.value === 'pinned');
    assert.equal(+(await firstSound()), 701);
    assert.equal(await page.locator('.libBands').count(), 1024);
    assert.match(await page.locator('#libRef').innerText(), /Стекло/);
    await shot('timbres');
    await page.selectOption('#libOrder', 'similar');
    assert.equal(+(await firstSound()), currentSound);
    await page.selectOption('#libOrder', 'bright');
    await page.fill('#search', 'glass');
    assert.equal(await page.locator('[data-patch]').count(), 50);
    await page.selectOption('#libMode', 'track');
    await page.waitForSelector('#audition.on');
    await click('#auditionCurrent');
    await page.waitForSelector('#auditionCurrent.on');
    await page.selectOption('#libMode', 'mix');
    await page.waitForSelector('#audition.on');
    assert.equal(beforePatch, score().revision);
    await shot('library');
    await click('#libStop');
    assert.equal(await page.locator('#audition.on').count(), 0);
    await change(() => click('#usePatch'));
    assert.equal(score().project.tracks[0].instrument, 701);
    await click('#tuning');
    assert.equal(await page.locator('[data-edo]').count(), 24);
    await click('[data-edo="31"]');
    await page.selectOption('#remap', 'exact');
    await click('#hearNew');
    await page.waitForTimeout(140);
    assert.equal(score().project.edo, 19);
    await click('#tuneStop');
    await change(() => click('#form [type="submit"]'));
    assert.equal(score().project.edo, 31);
    await change(() => click('#addTrack'));
    assert.equal(score().project.tracks.length, 5);
    await click('#fit');
    await page.waitForFunction(() => scrollXTick === 0 && span === 16 * ppq);
    const roll = await page.locator('#roll').boundingBox();
    let x = roll.x + 235,
      y = roll.y + 133;
    const viewport = (await callLive('studio')).editor.view;
    await change(async () => {
      await page.mouse.move(roll.x + roll.width - 180, y);
      await page.mouse.down();
      await page.mouse.move(roll.x + roll.width - 3, y, { steps: 4 });
      await page.waitForTimeout(300);
      await page.mouse.up();
    });
    const swept = score().project.tracks[4].notes[0];
    assert.ok(swept.start + swept.duration > viewport.to, 'Drag near the edge must scroll the grid');
    await change(() => click('#undo'));
    await keys('0');
    await page.waitForTimeout(80);
    await change(() => drag(x, y, x + 87, y));
    const added = () => score().project.tracks[4].notes;
    assert.equal(added().length, 1);
    const note = added()[0];
    assert.ok(note.duration >= 480);
    const noteCenter = await page.evaluate(
      (n) => roll.getBoundingClientRect().left + xAt(n.start) + noteWidth(n) / 2,
      note,
    );
    await change(() => drag(noteCenter, y, noteCenter + 60, y + 32));
    assert.notEqual(added()[0].step, note.step);
    await keys('h');
    await click('#bendUp');
    await click('#bendPlay');
    const editor = await page.locator('#bendEditor').boundingBox();
    await drag(editor.x + 164, editor.y + 113, editor.x + 143, editor.y + 155);
    await shot('bends');
    await change(() => click('#form [type="submit"]'));
    assert.equal(added()[0].bend.length, 3);
    assert.ok(added()[0].bend[0].cents < 0);
    const curved = added()[0];
    await keys('h');
    await click('[data-curve="pressure"]');
    await click('#curveWave');
    await page.selectOption('#bendIndex', '2');
    await page.fill('#bendValue', '110');
    await keys('Tab');
    await click('[data-curve="slide"]');
    await click('#curveRise');
    await click('#bendBefore');
    await page.waitForTimeout(100);
    await click('#bendPlay');
    await shot('modulation');
    await click('#bendStop');
    await page.setViewportSize({ width: 900, height: 620 });
    await page.waitForTimeout(100);
    assert.deepEqual(
      await page.evaluate(() =>
        [...document.querySelectorAll('#dialogBody,.bendFields,#curveTabs')]
          .filter((el) => el.clientWidth < el.scrollWidth - 1)
          .map((el) => el.className),
      ),
      [],
    );
    await shot('modulation-small');
    await page.setViewportSize({ width: 1366, height: 840 });
    await page.waitForTimeout(90);
    await change(() => click('#form [type="submit"]'));
    assert.equal(added()[0].modulation.pressure[2].value, 110);
    assert.equal(added()[0].modulation.slide[1].value, 91);
    assert.deepEqual(added()[0].bend, curved.bend);
    await change(() => click('#undo'));
    assert.deepEqual(added()[0], curved);
    const handleNote = async (n, left, dt, fixed = false) => {
      await page.evaluate(() => {
        window.resizeTrace = [];
        const trace = (e) => {
          const box = point(e);
          window.resizeTrace.push({
            type: e.type,
            x: box.x,
            y: box.y,
            kind: drag?.kind,
            edge: drag?.edge,
            hit: hit(box.x, box.y)?.id,
            w: W,
            dom: roll.getBoundingClientRect().width,
            span,
            scrollXTick,
          });
          if (e.type === 'pointerup') {
            for (const type of ['pointermove', 'pointerdown', 'pointerup'])
              roll.removeEventListener(type, trace);
          }
        };
        for (const type of ['pointermove', 'pointerdown', 'pointerup']) roll.addEventListener(type, trace);
      });
      const { x, y, dx } = await page.evaluate(
        ({ n, left, dt }) => {
          const r = roll.getBoundingClientRect();
          return {
            x: r.left + xAt(n.start) + (left ? 2 : noteWidth(n) - 2),
            y: r.top + yAt(n.step) + rowHeight / 2,
            dx: (dt * viewWidth()) / span,
          };
        },
        { n, left, dt },
      );
      await page.mouse.move(x, y);
      assert.equal(await page.locator('#roll').evaluate((el) => el.style.cursor), 'ew-resize');
      if (fixed) await page.keyboard.down('Alt');
      try {
        await change(() => drag(x, y, x + dx, y));
      } finally {
        if (fixed) await page.keyboard.up('Alt');
      }
      if (added().length !== 1 || added()[0].duration !== n.duration + (left ? -dt : dt)) {
        await shot('resize-error');
        console.log(
          'resize failure',
          JSON.stringify({
            n,
            x,
            y,
            dx,
            added: added(),
            trace: await page.evaluate(() => window.resizeTrace),
          }),
        );
      }
    };
    await handleNote(curved, true, 240);
    assert.ok(
      await page.evaluate(() => window.resizeTrace.every(({ w, dom }) => Math.abs(w - dom) < 1)),
      'Pointer and layout coordinates must not diverge',
    );
    let stretched = added()[0];
    assert.equal(stretched.duration, curved.duration - 240);
    assert.equal(stretched.start, curved.start + 240);
    assert.deepEqual(stretched.bend, curved.bend);
    await handleNote(stretched, false, 240);
    assert.equal(added()[0].duration, curved.duration);
    await change(() => click('#undo'));
    await change(() => click('#undo'));
    await handleNote(curved, true, 240, true);
    const cropped = added()[0];
    assert.equal(cropped.duration, curved.duration - 240);
    assert.equal(cropped.start, curved.start + 240);
    const cropError = await page.evaluate(
      ({ before, after }) => {
        let worst = 0;
        for (let t = 0; t <= after.duration; t++)
          worst = Math.max(
            worst,
            Math.abs(
              bendAt(before.bend, (t + 240) / before.duration) - bendAt(after.bend, t / after.duration),
            ),
          );
        return worst;
      },
      { before: curved, after: cropped },
    );
    assert.ok(cropError < 1e-8);
    await change(() => click('#undo'));
    assert.deepEqual(added()[0], curved);
    const splitAt = curved.start + Math.floor(curved.duration / 2);
    const seekSplit = await callLive('transport', {
      action: 'seek',
      at: splitAt,
      revision: score().revision,
    });
    assert.ok(seekSplit.acknowledged);
    await change(() => keys('s'));
    assert.equal(added().length, 2);
    assert.equal(added()[1].start, splitAt);
    await change(() => keys('Shift+s'));
    assert.equal(added().length, 1);
    assert.equal(added()[0].duration, curved.duration);
    assert.equal(added()[0].id, curved.id);
    assert.equal(added()[0].bend.length, curved.bend.length);
    for (const [i, point] of added()[0].bend.entries()) {
      assert.ok(Math.abs(curved.bend[i].at - point.at) < 1e-10);
      assert.ok(Math.abs(curved.bend[i].cents - point.cents) < 1e-8);
    }
    await keys('j');
    await click('[data-chord="3"]');
    await page.selectOption('#chordMode', 'exact');
    await page.selectOption('#chordDest', 'new');
    await click('#chordListen');
    await shot('harmony');
    await change(() => click('#form [type="submit"]'));
    assert.equal(score().project.tracks[5].notes.length, 3);
    assert.ok(score().project.tracks[5].notes.every((n) => n.bend.length === 3));
    await change(() => click('#undo'));
    await click('.track[data-id="5"] .pick');
    await keys('Meta+a');
    await change(() => keys('Meta+d'));
    assert.equal(added().length, 2);
    assert.deepEqual(added()[0].bend, added()[1].bend);
    const studio = await callLive('studio');
    assert.equal(studio.editor.view.track, 5);
    assert.deepEqual(studio.editor.view.selected, [added()[1].id]);
    const distinct = added();
    await keys('h');
    await click('#bendPlay');
    await click('#bendStop');
    await click('#bendUp');
    await change(() => click('#form [type="submit"]'));
    assert.notDeepEqual(added()[0].bend, added()[1].bend);
    const independent = added();
    await keys('Meta+a');
    await keys('h');
    await click('[data-curve="slide"]');
    await click('#curveFall');
    await change(() => click('#form [type="submit"]'));
    assert.deepEqual(
      added().map((n) => n.bend),
      independent.map((n) => n.bend),
    );
    assert.deepEqual(
      added().map((n) => n.modulation.slide[0].value),
      [122, 122],
    );
    await change(() => click('#undo'));
    await change(() => click('#undo'));
    assert.deepEqual(added(), distinct);
    studio.revision = score().revision;
    const ack = await callLive('transport', { action: 'seek', at: 1440, revision: studio.revision });
    assert.ok(ack.acknowledged);
    assert.equal(ack.editor.at, 1440);
    assert.ok((await callLive('transport', { action: 'stop', revision: studio.revision })).acknowledged);
    await click('#scale');
    const mos = await page
      .locator('#mode option')
      .evaluateAll((items) => items.find((x) => x.textContent.startsWith('MOS')).value);
    await page.selectOption('#mode', mos);
    await click('#modeRight');
    await click('#modeLeft');
    await click('#hearScale');
    await shot('scale');
    await close();
    const changed = callLive('studio', { since: studio.cursor, wait_ms: 2500, include_editor: false });
    await change(() => click('#undo'));
    assert.equal((await changed).changed, true);
    assert.equal(added().length, 1);
    await change(() => click('#redo'));
    assert.equal(added().length, 2);
    await click('#play');
    await page.waitForTimeout(180);
    assert.notEqual(await page.locator('#clock').innerText(), '00:00.0');
    await click('#stop');
    await click('#stepEntry');
    await change(() => keys('z'));
    await page.waitForTimeout(90);
    await change(async () => {
      await page.keyboard.down('x');
      await page.keyboard.down('b');
      await page.keyboard.up('x');
      await page.keyboard.up('b');
    });
    assert.equal(added().length, 5);
    const chord = added().filter((n) => n.start === 240);
    assert.equal(chord.length, 2);
    await change(() =>
      page.evaluate(async () => {
        window.ladaMidi(0x99, 70, 95);
        window.ladaMidi(0x89, 70, 0);
        window.ladaMidi(0xb0, 64, 127);
        window.ladaMidi(0x90, 69, 101);
        await new Promise((resolve) => setTimeout(resolve, 30));
        window.ladaMidi(0xe0, 0, 96);
        window.ladaMidi(0xe1, 0, 32);
        window.ladaMidi(0x80, 69, 0);
        await new Promise((resolve) => setTimeout(resolve, 30));
        window.ladaMidi(0xe0, 0, 64);
        window.ladaMidi(0xb0, 64, 0);
      }),
    );
    assert.equal(added().length, 6);
    assert.equal(added().find((n) => n.velocity === 101).step, 0);
    const bent = added()
      .find((n) => n.velocity === 101)
      .bend.map((b) => b.cents);
    assert.equal(Math.max(...bent), 100);
    assert.equal(Math.min(...bent), 0);
    assert.equal(bent.at(-1), 0);
    await click('#stepEntry');
    await change(() => click('.track.chosen .solo'));
    await change(() => click('.track.chosen .mute'));
    await change(() => drag(roll.x + 120, roll.y + 18, roll.x + 500, roll.y + 18));
    assert.ok(score().project.loop_end < 30720);
    const originalLoop = score().project;
    const handle = await page.evaluate(() => xAt(p.loop_end));
    await change(() => drag(roll.x + handle - 3, roll.y + 6, roll.x + handle + 122, roll.y + 6));
    assert.equal(score().project.loop_start, originalLoop.loop_start);
    assert.ok(score().project.loop_end > originalLoop.loop_end);
    await change(() => click('#undo'));
    const rev = score().revision;
    const r = sendMcp('edit', { revision: rev, edits: [{ op: 'settings', title: 'Живой обмен' }] });
    assert.equal(r.isError, false);
    await page.waitForFunction(() => document.querySelector('#title').textContent === 'Живой обмен');
    await click('#mcp');
    await page.fill('#direction', 'Сравнить два строя');
    await click('#connectMcp');
    assert.equal(await page.inputValue('#mcpAccess'), 'review');
    await click('#copySetup');
    await page.waitForFunction(() => document.querySelector('#copySetup').innerText.includes('Скопировано'));
    const shell = (s) => "'" + s.replaceAll("'", "'\\''") + "'";
    const workdir = fs.realpathSync(dir);
    assert.equal(
      copiedSetup,
      'codex mcp add lada -- ' +
        shell(fs.realpathSync(bin)) +
        ' mcp --review-only --workspace ' +
        shell(workdir),
    );
    await click('[data-setup="json"]');
    await click('#copySetup');
    await page.waitForFunction(() => document.querySelector('#copySetup').innerText.includes('Скопировано'));
    const config = JSON.parse(copiedSetup).mcpServers.lada;
    assert.deepEqual(config.args, ['mcp', '--review-only', '--workspace', workdir]);
    const initialized = spawn(config.command, config.args);
    const notice = JSON.stringify({
      jsonrpc: '2.0',
      id: 10,
      method: 'initialize',
      params: { protocolVersion: '2025-11-25', clientInfo: { name: 'Студия <i>Один</i>', version: '1' } },
    });
    try {
      initialized.stdin.write(notice + '\n');
      await page.waitForSelector('#mcp.connected');
      assert.equal(await page.locator('#mcpConnections b').textContent(), 'Студия <i>Один</i>');
      assert.equal(await page.locator('#mcpConnections i').count(), 0);
      assert.equal(await page.locator('#mcpConnections span').textContent(), 'Только предложения');
      await click('[data-setup="codex"]');
      await shot('mcp-setup');
      await page.selectOption('#mcpAccess', 'direct');
      assert.doesNotMatch(await page.innerText('#mcpText'), /--review-only/);
      assert.equal(await page.locator('#mcpConnections span').textContent(), 'Только предложения');
      await click('[data-setup="task"]');
      assert.match(await page.innerText('#mcpText'), /draft_id/);
    } finally {
      initialized.stdin.end();
    }
    await page.waitForSelector('#mcp.connected', { state: 'detached' });
    await click('#mcpBack');
    await page.waitForSelector('#direction');
    assert.equal(await page.inputValue('#direction'), 'Сравнить два строя');
    await click('#ask');
    await page.waitForSelector('#dialog[open]', { state: 'hidden' });
    const review = sendMcp('collaboration', {}).structuredContent.review;
    assert.equal(review.status, 'requested');
    const proposed = sendMcp('propose', {
      revision: score().revision,
      review_id: review.id,
      takes: [
        { name: 'Первая', description: '17', edits: [{ op: 'settings', edo: 17 }] },
        { name: 'Вторая', description: '22', edits: [{ op: 'settings', edo: 22 }] },
      ],
    });
    assert.equal(proposed.isError, false);
    assert.equal(score().project.edo, 31);
    await page.waitForSelector('#mcp.on');
    await click('#mcp');
    await page.waitForSelector('#reviewDiff[data-index="0"]');
    await page.waitForFunction(() => document.querySelector('#reviewGraph').naturalWidth === 1440);
    assert.match(await page.locator('#reviewDiff').innerText(), /17 EDO/);
    await click('[data-listen="0"]');
    await click('[data-inspect="1"]');
    await page.waitForSelector('#reviewDiff[data-index="1"]');
    await page.check('#reviewAll');
    await page.waitForFunction(() => document.querySelector('#reviewDiff').textContent.includes('22 EDO'));
    await click('[data-listen="1"]');
    await page.waitForSelector('[data-listen="1"].on');
    await shot('review');
    await page.fill('#feedback', 'Оставим второй');
    await click('#makeAssembly');
    await page.waitForSelector('#asDest');
    await click('#asBack');
    await page.waitForSelector('#feedback');
    assert.equal(await page.inputValue('#feedback'), 'Оставим второй');
    await change(() => click('[data-accept="1"]'));
    assert.equal(score().project.edo, 22);
    assert.equal(sendMcp('collaboration', {}).structuredContent.review.feedback, 'Оставим второй');
    const compBase = score(),
      dest = compBase.project.next_track;
    const ideas = [
      [0, 4, 8, 7, 10, 8, 4, 2],
      [13, 10, 7, 6, 4, 3, 7, 10],
      [4, 2, 0, -3, 0, 2, 3, 5],
      [-5, 0, 0, 5, 8, 3, 2, 0],
    ];
    const submitted = sendMcp('propose', {
      revision: compBase.revision,
      review_id: sendMcp('collaboration', {}).structuredContent.review.id,
      from: 0,
      to: 3840,
      takes: ideas.map((steps, i) => ({
        name: ['Перекличка', 'От высокого звука', 'Возвращение', 'Пауза перед ответом'][i],
        description: 'Вариант окончания',
        edits: [
          { op: 'settings', title: 'Проба ' + i, bpm: 66 + i },
          { op: 'add_track', name: 'Ответ', instrument: 201 + i * 50 },
          { op: 'phrase', at: 0, track: dest, steps, unit: 480, gate: 0.87 },
        ],
      })),
    });
    assert.equal(submitted.isError, false);
    await page.waitForSelector('#mcp.on');
    await click('#mcp');
    await click('#makeAssembly');
    await page.waitForSelector('#asDest');
    await page.selectOption('#asDest', '');
    for (let i = 0; i < 4; i++) await page.selectOption('[data-as-source="' + i + '"]', String(dest));
    await click('[data-as-all="0"]');
    await page.waitForSelector('#asCommit:enabled');
    const lane = await page.locator('[data-as-lane="1"]').boundingBox();
    await drag(lane.x + lane.width * 0.52, lane.y + 10, lane.x + lane.width * 0.97, lane.y + 10);
    await page.waitForFunction(() => document.querySelector('#asReport').textContent.includes('Участков 2'));
    await click('#asSolo');
    assert.ok(await page.locator('#asBefore').isDisabled());
    await click('#asAfter');
    await page.waitForSelector('#asHead:visible');
    await shot('assembly');
    await click('#asStop');
    await page.setViewportSize({ width: 900, height: 620 });
    await shot('assembly-small');
    await click('#asUndo');
    await page.waitForFunction(() => document.querySelector('#asReport').textContent.includes('Участков 1'));
    await click('#asDetail summary');
    await page.selectOption('#asPick', '1');
    await page.fill('#asFrom', '1920');
    await page.fill('#asTo', '3840');
    await click('#asPut');
    await page.waitForFunction(() => document.querySelector('#asReport').textContent.includes('Участков 2'));
    await page.fill('#asFeedback', 'Собранный ответ');
    assert.deepEqual(score().project, compBase.project);
    await change(() => click('#asCommit'));
    const composed = score().project;
    assert.deepEqual(composed.tracks.slice(0, -1), compBase.project.tracks);
    assert.equal(composed.bpm, compBase.project.bpm);
    assert.equal(composed.title, compBase.project.title);
    assert.deepEqual(
      composed.tracks.at(-1).notes.map((n) => n.step),
      [0, 4, 8, 7, 4, 3, 7, 10],
    );
    assert.equal(composed.tracks.at(-1).instrument, 201);
    const decision = sendMcp('collaboration', {}).structuredContent.review;
    assert.equal(decision.status, 'assembled');
    assert.equal(decision.feedback, 'Собранный ответ');
    assert.equal(decision.assembly.spans[1].take_index, 1);
    await page.setViewportSize({ width: 1366, height: 840 });
    await change(() => click('#undo'));
    assert.deepEqual(score().project, compBase.project);
    await click('.track[data-id="5"] .pick');
    await change(() => click('.track.chosen .mute'));
    const beforeWav = score().revision;
    await click('#sound');
    {
      await page.selectOption('#soundTarget', 'registers');
      await page.fill('#brief', 'Виола с длинным смычком');
      await click('#copyBrief');
      await page.waitForFunction(() =>
        document.querySelector('#soundStatus').textContent.includes('Вставьте'),
      );
      assert.ok(copiedSetup.includes('Виола с длинным смычком'));
      assert.ok(copiedSetup.includes('110.00 Hz') && copiedSetup.includes('1760.00 Hz'));
      assert.ok(!copiedSetup.includes(dir) && !copiedSetup.includes('note_context'));
      assert.equal(sendMcp('sound_inbox', {}).structuredContent.request, null);
      fs.writeFileSync(path.join(dir, 'ui.wav'), qaTones());
      await click('#splitInput');
      await page.waitForSelector('#sliceGraph');
      assert.equal(await page.locator('[data-segment]').count(), 5);
      assert.ok(Math.abs(+(await page.inputValue('#slicePitch')) - 110) < 0.03);
      await click('[data-segment="2"]');
      await page.fill('#sliceName', 'Дыхание стекла');
      await click('#sliceHear');
      await shot('register-sheet');
      await click('#sliceStop');
      await click('#sliceZoom');
      await page.waitForFunction(() => document.querySelector('#sliceZoom').textContent === 'Вся запись');
      await shot('register-zoom');
      await click('#sliceZoom');
      await click('#sliceDivide');
      await page.waitForSelector('[data-segment="5"]');
      await click('#sliceUndo');
      assert.equal(await page.locator('[data-segment]').count(), 5);
      const graph = await page.locator('#sliceGraph').boundingBox();
      const originalEnd = +(await page.inputValue('#sliceEnd'));
      const touch = graph.x + (graph.width * originalEnd) / 6.25;
      await drag(touch, graph.y + 56, touch - 26, graph.y + 56);
      await page.waitForFunction((v) => +document.querySelector('#sliceEnd').value < v - 0.12, originalEnd);
      await click('#sliceUndo');
      assert.equal(+(await page.inputValue('#sliceEnd')), originalEnd);
      await click('#sliceDrop');
      assert.equal(await page.locator('[data-segment]').count(), 4);
      await drag(graph.x + graph.width * 0.41, graph.y + 56, graph.x + graph.width * 0.55, graph.y + 56);
      await page.waitForSelector('[data-segment="4"]');
      assert.ok(Math.abs(+(await page.inputValue('#slicePitch')) - 440) < 0.03);
      await click('#sliceScan');
      await page.waitForFunction(() => +document.querySelector('#slicePitch').value < 112);
      await page.setViewportSize({ width: 900, height: 620 });
      await click('[data-segment="3"]');
      await page.fill('#slicePitch', '887.3');
      await page.press('#slicePitch', 'Tab');
      await page.selectOption('#sliceKey', '0');
      await click('#sliceLoop');
      await click('#sliceTry');
      await page.waitForFunction(() => !document.querySelector('#sliceTry').closest('.actions').inert);
      await shot('register-sheet-small');
      assert.equal(
        await page.evaluate(
          () =>
            document.querySelector('#dialogBody').scrollWidth <=
            document.querySelector('#dialogBody').clientWidth,
        ),
        true,
      );
      await click('#sliceAuto');
      assert.ok(Math.abs(+(await page.inputValue('#slicePitch')) - 880) < 0.06);
      await click('#sliceBack');
      await page.setViewportSize({ width: 1366, height: 840 });
      assert.equal(score().revision, beforeWav);
      assert.equal(fs.readdirSync(path.join(dir, 'samples')).length, 0);
    }
    await page.fill('#brief', 'Звонкая нота');
    await click('#soundRequest');
    await page.waitForSelector('#dialog[open]', { state: 'hidden' });
    const inbox = sendMcp('sound_inbox', {}).structuredContent;
    assert.equal(inbox.request.selection.track, 5);
    const clip = sendMcp('preview', { revision: beforeWav, track: 1, to: 650 }).content[1].data;
    await click('#sound');
    await page.fill('#brief', 'Беречь описание при обновлении');
    const delivery = sendMcp('sound_receive', { file: 'glass', wav_base64: clip });
    assert.equal(delivery.isError, false);
    await page.waitForFunction(() => document.querySelector('#incoming').value === 'glass');
    assert.equal(await page.inputValue('#brief'), 'Беречь описание при обновлении');
    await page.selectOption('#incoming', 'glass');
    await page.fill('#sampleHz', '440');
    await click('#listenWav');
    await page.waitForFunction(() => document.querySelector('#wavReport').textContent.includes('440'));
    await shot('sound');
    await close();
    assert.equal(score().revision, beforeWav);
    assert.equal(fs.readdirSync(path.join(dir, 'samples')).length, 0);
    const latest = sendMcp('collaboration', {}).structuredContent.review;
    assert.equal(
      sendMcp('propose', {
        revision: beforeWav,
        review_id: latest.id,
        takes: [
          { name: 'Чистое стекло', description: 'Сэмпл', wav: { track: 5, file: 'glass', root_hz: 440 } },
        ],
      }).isError,
      false,
    );
    await page.waitForSelector('#mcp.on');
    await click('#mcp');
    await click('[data-listen="0"]');
    await change(() => click('[data-accept="0"]'));
    assert.equal(score().project.tracks[4].sample.name, 'glass');
    assert.equal(sendMcp('sound_inbox', {}).structuredContent.request, null);
    await click('#sound');
    await page.selectOption('#incoming', 'glass');
    assert.equal(await page.inputValue('#regAction'), 'add');
    await page.fill('#sampleHz', '220');
    await change(() => click('#attach'));
    assert.equal(score().project.tracks[4].zones[0].root_hz, 220);
    await click('#sound');
    await page.selectOption('#regSelect', '1');
    await click('#regHear');
    await shot('registers');
    await page.fill('#regHz', '222');
    await change(() => click('#sampleTune'));
    assert.equal(score().project.tracks[4].zones[0].root_hz, 222);
    await click('#sound');
    await page.selectOption('#regSelect', '1');
    await change(() => click('#regRemove'));
    await page.waitForFunction(() => document.querySelector('#regSelect')?.options.length === 1);
    await close();
    assert.equal(score().project.tracks[4].zones, undefined);
    for (let i = 0; i < 3; i++) await change(() => click('#undo'));
    await change(() => click('#undo'));
    assert.equal(score().project.tracks[4].sample, null);
    const preSplit = score().project;
    assert.equal(
      sendMcp('sound_receive', { file: 'Viola', wav_base64: qaTones().toString('base64') }).isError,
      false,
    );
    await click('#sound');
    await page.selectOption('#incoming', 'Viola');
    await click('#splitInput');
    await page.waitForSelector('#sliceGraph');
    await page.fill('#sliceName', 'Виола');
    await page.fill('#sliceEnd', '.875');
    await page.press('#sliceEnd', 'Tab');
    await click('[data-segment="2"]');
    await page.fill('#slicePitch', '441.13');
    await page.press('#slicePitch', 'Tab');
    await click('#sliceTry');
    await change(() => click('#sliceApply'));
    const assembledInstrument = score().project.tracks[4];
    assert.equal(assembledInstrument.sample.name, 'Виола');
    assert.equal(assembledInstrument.zones.length, 4);
    assert.equal(assembledInstrument.zones[1].root_hz, 441.13);
    assert.ok(assembledInstrument.sample.frames <= 42000);
    {
      const base = score().revision;
      await click('#sound');
      await click('#mySoundWav');
      await page.waitForSelector('[data-ps-row="4"]');
      await click('#psCapture');
      await page.fill('#psName', 'Стеклянная виола');
      await page.fill('#psTags', 'без вибрато · пять регистров');
      await click('#psStore');
      await page.waitForSelector('#psPack');
      await click('#psPack');
      await page.waitForFunction(() => document.querySelector('#psSummary').textContent.includes('без нот'));
      const clean = JSON.parse(fs.readFileSync(path.join(dir, 'ui.lada'), 'utf8'));
      assert.equal(Object.keys(clean.pcm16_48k).length, 5);
      assert.equal(clean.project.tracks.length, 1);
      assert.equal(clean.project.tracks[0].notes.length, 0);
      assert.equal(clean.project.tracks[0].patch_name, 'Стеклянная виола');
      assert.equal(clean.project.edo, preSplit.edo);
      for (let i = 0; i < 3; i++) {
        await click('[data-ps-tab="track"]');
        await click('[data-ps-row="' + i + '"]');
        await click('#psKeep');
        await page.fill('#psName', ['Чистая линия', 'Тёплый отклик', 'Рассвет'][i]);
        await page.fill('#psTags', ['лид · близко', 'ответ · щипок', 'длинные ноты'][i]);
        await click('#psStore');
        await page.waitForSelector('#psPack');
      }
      await page.waitForSelector('[data-ps-row="3"]');
      const saved = sendMcp('instruments', { source: 'saved', query: 'виола РЕГИСТРОВ' }).structuredContent;
      assert.equal(saved.total, 1);
      const id = saved.instruments[0].preset;
      const copy = sendMcp('instruments', { preset: id, track: 1, revision: base }).structuredContent;
      assert.equal(copy.committed, false);
      assert.equal(copy.tracks[0].sample.recordings.length, 5);
      assert.equal(copy.tracks[0].sound, 'Стеклянная виола');
      await click('[data-ps-row="3"]');
      await page.selectOption('#psMode', 'mix');
      await click('#psBefore');
      await click('#psAfter');
      await shot('my-instruments');
      await click('#psStop');
      await click('#psHide');
      await page.waitForFunction(() => document.querySelectorAll('[data-ps-row]').length === 3);
      assert.equal(sendMcp('instruments', { preset: id }).isError, true);
      assert.equal(score().revision, base);
      await click('[data-ps-tab="hidden"]');
      await click('#psRevive');
      await page.waitForFunction(() => document.querySelectorAll('[data-ps-row]').length === 0);
      await click('[data-ps-tab="saved"]');
      await page.fill('#psSearch', 'лид');
      await page.waitForFunction(() => document.querySelectorAll('[data-ps-row]').length === 1);
      await page.setViewportSize({ width: 900, height: 620 });
      await shot('my-instruments-small');
      await page.press('#psSearch', 'Enter');
      await page.waitForFunction(() => document.querySelector('#choose b').textContent === 'Чистая линия');
      assert.equal(score().project.tracks[4].sample, null);
      assert.equal(score().project.tracks[4].patch_name, 'Чистая линия');
      assert.deepEqual(score().project.tracks[4].notes, assembledInstrument.notes);
      await change(() => click('#undo'));
      assert.deepEqual(score().project.tracks[4], assembledInstrument);
      await click('#choose');
      await click('#mySounds');
      await click('[data-ps-tab="file"]');
      await page.waitForSelector('#psKeep');
      await click('#psAfter');
      await change(() => click('#psApply'));
      assert.equal(score().project.tracks[4].patch_name, 'Стеклянная виола');
      assert.deepEqual(score().project.tracks[4].zones, assembledInstrument.zones);
      assert.deepEqual(score().project.tracks[4].notes, assembledInstrument.notes);
      await change(() => click('#undo'));
      assert.deepEqual(score().project.tracks[4], assembledInstrument);
      await page.setViewportSize({ width: 1366, height: 840 });
      fs.renameSync(path.join(dir, 'ui.lada'), path.join(dir, 'exported-instrument.lada'));
    }
    await change(() => click('#undo'));
    assert.deepEqual(score().project, preSplit);
    const beforeLine = score();
    await click('#sound');
    await page.selectOption('#soundTarget', 'melody');
    await page.fill('#brief', 'Вопрос и ответ одним голосом');
    await click('#soundRequest');
    await page.waitForSelector('#dialog[open]', { state: 'hidden' });
    const melodyRequest = sendMcp('sound_inbox', {}).structuredContent.request;
    assert.equal(melodyRequest.selection.target, 'melody');
    assert.equal(melodyRequest.brief.target, 'melody');
    assert.match(melodyRequest.brief.next, /sound_transcribe/);
    const lineId = beforeLine.project.next_track;
    const line = sendMcp('preview', {
      revision: beforeLine.revision,
      track: lineId,
      to: 3360,
      edits: [
        { op: 'add_track', name: 'Контрольный голос', instrument: 51 },
        { op: 'track', track: lineId, tone: { pure: true } },
        { op: 'settings', space: 0, echo: 0 },
        { op: 'phrase', track: lineId, unit: 480, at: 0, steps: [-1, 2, 4, null, 0, 9, 10], gate: 0.72 },
      ],
    }).content[1].data;
    assert.equal(sendMcp('sound_receive', { file: 'фраза', wav_base64: line }).isError, false);
    await click('#sound');
    await page.selectOption('#incoming', 'фраза');
    await click('#phraseInput');
    await page.waitForSelector('#phraseResult:enabled');
    await click('#phraseOriginal');
    await page.waitForSelector('#phraseOriginal.on');
    await page.selectOption('#phrasePitch', 'curve');
    await page.fill('#phraseAt', '0');
    await click('#phraseResult');
    await page.waitForSelector('#phraseResult.on');
    await shot('transcription');
    assert.deepEqual(score().project, beforeLine.project);
    await change(() => click('#form [type="submit"]'));
    assert.deepEqual(
      score()
        .project.tracks.at(-1)
        .notes.map((n) => n.step),
      [-1, 2, 4, 0, 9, 10],
    );
    await change(() => click('#undo'));
    assert.deepEqual(score().project, beforeLine.project);
    fs.writeFileSync(path.join(dir, 'ui.wav'), Buffer.from(line, 'base64'));
    await click('#project');
    await page.getByText('Ноты из WAV', { exact: false }).first().click();
    await page.waitForSelector('#phraseResult:enabled');
    assert.match(await page.locator('#detectSummary').textContent(), /Нот 6/);
    await close();
    assert.deepEqual(score().project, beforeLine.project);
    for (const sel of [
      '#sound',
      '#mcp',
      '#meter',
      '#scale',
      '#help',
      '#analyze',
      '#editTrack',
      '#more',
      '#export',
      '#project',
    ]) {
      await click(sel);
      await page.waitForSelector('#dialog[open]');
      await close();
    }
    await click('#save');
    await page.waitForTimeout(200);
    assert.ok(fs.existsSync(path.join(dir, 'ui.lada')));
    for (const format of ['mid1', 'midstems', 'kbm', 'scl', 'tun', 'scala', 'mpe']) {
      await click('#export');
      await page.selectOption('#format', format);
      await click('#form [type="submit"]');
      await page.waitForFunction(
        (ext) => document.querySelector('#toast').textContent.includes('ui.' + ext),
        format,
      );
    }
    assert.equal(fs.readFileSync(path.join(dir, 'ui.mid1')).readUInt16BE(8), 1);
    assert.ok(fs.readdirSync(path.join(dir, 'ui.midstems')).length >= 4);
    assert.ok(fs.readdirSync(path.join(dir, 'ui.mpe')).length >= 4);
    assert.ok(fs.readFileSync(path.join(dir, 'ui.kbm'), 'utf8').includes('linear'));
    assert.ok(fs.readFileSync(path.join(dir, 'ui.tun'), 'ascii').includes('[Exact Tuning]'));
    const mapped = JSON.parse(fs.readFileSync(path.join(dir, 'ui.scala', 'mapping.json'), 'utf8'));
    assert.equal(mapped.edo, score().project.edo);
    assert.ok(mapped.maps[0].keys.length > 1);
    assert.ok(fs.existsSync(path.join(dir, 'ui.scala', mapped.maps[0].tun)));
    await click('#export');
    await page.selectOption('#format', 'stems');
    await page.selectOption('#range', 'loop');
    await click('#cycle');
    const cycleFrames = await page.evaluate(() => {
      const frame = (tick) => Math.round(tempoClock().seconds(tick) * 48000);
      return frame(p.loop_end) - frame(p.loop_start);
    });
    assert.ok((await page.textContent('#cycleHint')).includes(String(cycleFrames)));
    await click('#form [type="submit"]');
    await page.waitForFunction(
      () => document.querySelector('#toast').textContent.includes('ui.stems'),
      null,
      { timeout: 20000 },
    );
    assert.ok(fs.readdirSync(path.join(dir, 'ui.stems')).length >= 4);
    for (const file of fs.readdirSync(path.join(dir, 'ui.stems'))) {
      assert.equal(fs.statSync(path.join(dir, 'ui.stems', file)).size, 44 + cycleFrames * 6);
    }
    assert.equal(await page.locator('#rendering').isVisible(), false);
    await click('#export');
    await click('#form [type="submit"]');
    await page.waitForFunction(() => document.querySelector('#toast').textContent.includes('ui.wav'), null, {
      timeout: 20000,
    });
    assert.equal(fs.readFileSync(path.join(dir, 'ui.wav')).subarray(0, 4).toString(), 'RIFF');
    const exportRevision = score().revision;
    await click('#export');
    assert.ok(!(await page.isChecked('#normalize')));
    await click('#normalize');
    await page.fill('#targetLufs', '-14');
    await page.fill('#targetPeak', '-1.5');
    await page.selectOption('#targetLimit', '3');
    await page.selectOption('#format', 'mid1');
    assert.ok(await page.locator('#targetLufs').isDisabled());
    assert.ok(!(await page.locator('#cycle').isVisible()));
    await page.selectOption('#format', 'wav');
    await page.selectOption('#range', 'loop');
    await shot('master');
    await click('#cycle');
    await shot('cycle');
    await click('#form [type="submit"]');
    await page.waitForFunction(() => lastMaster?.master?.target?.lufs === -14, null, { timeout: 35000 });
    const mastered = await page.evaluate(() => lastMaster.master);
    assert.equal(mastered.target.peak, -1.5);
    assert.equal(mastered.target.limit_db, 3);
    assert.equal(mastered.output.frames, cycleFrames);
    assert.ok(mastered.output.true_peak_dbtp <= -1.5);
    assert.equal(fs.statSync(path.join(dir, 'ui.wav')).size, 44 + mastered.output.frames * 6);
    await click('#export');
    await click('#masterReport summary');
    assert.match(await page.textContent('#masterReport'), /LUFS/);
    await shot('master-report');
    await click('#sameMaster');
    assert.equal(await page.inputValue('#targetPeak'), '-1.5');
    assert.equal(await page.inputValue('#targetLimit'), '3');
    await close();
    assert.equal(exportRevision, score().revision);
    execFileSync(bin, [...args, 'export', path.join(dir, 'ui.mid')]);
    await click('#project');
    await page.getByText('Импортировать MIDI', { exact: false }).first().click();
    await change(() => click('#form [type="submit"]'));
    await page.waitForSelector('#dialog[open]');
    assert.ok(score().project.tracks[0].notes.length > 0);
    await close();
    await click('#project');
    await change(() => page.getByText('Пока горит окно', { exact: false }).first().click());
    assert.equal(score().project.edo, 31);
    assert.equal(score().project.tracks.length, 7);
    await keys('0');
    await shot('arrangement-31');
    await click('#mixer');
    assert.equal(await page.locator('#mxStrips .mxRow').count(), 7);
    await click('#mxScan');
    await page.waitForFunction(() => document.querySelector('#mxLoud').textContent !== '—', null, {
      timeout: 18000,
    });
    const fullLevels = JSON.parse(execFileSync(bin, [...args, 'levels'], { encoding: 'utf8' }));
    assert.ok(Math.abs(fullLevels.integrated_lufs + 19.796) < 0.02 && fullLevels.true_peak_dbtp < -6);
    assert.equal(
      await page.textContent('#mxLoud'),
      fullLevels.integrated_lufs.toFixed(1).replace('.', ',').replace('-', '−'),
    );
    await click('#mxPlay');
    await page.waitForTimeout(300);
    await shot('mixer-31');
    await page.setViewportSize({ width: 900, height: 620 });
    await page.waitForTimeout(100);
    const mixBounds = await page.evaluate(() =>
      [...document.querySelectorAll('#dialogBody,#mxStrips,#mxBus,#mxAnalysis,#mxTransport')]
        .filter((e) => e.scrollWidth > e.clientWidth + 1)
        .map((e) => [e.id, e.scrollWidth, e.clientWidth]),
    );
    assert.deepEqual(mixBounds, []);
    await shot('mixer-small');
    await page.selectOption('#mxRegion', { index: 2 });
    await click('#mxStop');
    await close();
    await page.waitForFunction(() => !mixView);
    const beforeMany = score().project;
    await page.evaluate(() => window.ladaMenu('versions'));
    const snapshotName = 'Флейта · 31 <em> версия';
    await page.fill('#name', snapshotName);
    await click('#checkpoint');
    await page.waitForSelector('#versionList [data-take].on');
    await page.fill('#versionFilter', 'фЛеЙта');
    assert.equal(await page.locator('#versionList em').count(), 0);
    await click('#partFromDisk');
    await page.waitForSelector('#partPlot');
    await click('#partCancel');
    assert.deepEqual(score().project, beforeMany);
    await page.evaluate(() => window.ladaMenu('part'));
    await page.waitForSelector('#partPlot');
    await close();
    await change(() => page.evaluate(() => replaceProject('demo')));
    const demo19 = score().project;
    assert.equal(demo19.edo, 19);
    await page.evaluate(() => window.ladaMenu('versions'));
    await page.locator('#versionList [data-take]').filter({ hasText: snapshotName }).click();
    await click('[data-part-track="2"]');
    const strip = await page.locator('#partPlot').boundingBox();
    await drag(strip.x + strip.width * 0.512, strip.y + 40, strip.x + strip.width * 0.61, strip.y + 60);
    assert.equal(await page.inputValue('#partFirst'), '17');
    assert.equal(await page.inputValue('#partLast'), '20');
    await page.fill('#partAt', '9');
    await page.waitForSelector('#partAdd:enabled');
    assert.ok((await page.textContent('#partReport')).includes('Высота сохранена'));
    await shot('part-small');
    assert.deepEqual(
      await page.evaluate(() =>
        [...document.querySelectorAll('#dialogBody,#partSheet,#partTracks,.partFooter')]
          .filter((e) => e.scrollWidth > e.clientWidth + 1)
          .map((e) => [e.id, e.scrollWidth, e.clientWidth]),
      ),
      [],
    );
    await page.setViewportSize({ width: 1366, height: 840 });
    await page.selectOption('#partTune', 'snap');
    await page.waitForFunction(() =>
      document.querySelector('#partReport').textContent.includes('Макс. сдвиг'),
    );
    await page.selectOption('#partTune', 'keep');
    for (const mode of ['original', 'source', 'solo', 'mix']) {
      await click('[data-part-listen="' + mode + '"]');
      await page.waitForSelector('[data-part-listen="' + mode + '"].on');
    }
    await shot('part');
    await click('#partStop');
    assert.deepEqual(score().project, demo19);
    await change(() => click('#partAdd'));
    const grafted = score().project;
    assert.equal(grafted.bars, 12);
    assert.equal(grafted.edo, 19);
    assert.equal(grafted.tracks.at(-1).name, 'Флейта');
    assert.deepEqual(grafted.tracks.slice(0, -1), demo19.tracks);
    assert.ok(
      grafted.tracks.at(-1).notes.every((n) => n.start >= 8 * 3840 && n.start + n.duration <= 12 * 3840),
    );
    assert.ok(grafted.tracks.at(-1).notes.some((n) => n.modulation?.pressure?.length));
    assert.equal((await callLive('studio')).editor.view.selected_count, grafted.tracks.at(-1).notes.length);
    await change(() => click('#undo'));
    assert.deepEqual(score().project, demo19);
    await page.evaluate(() => window.ladaMenu('versions'));
    await page.locator('#versionList [data-take]').filter({ hasText: snapshotName }).click();
    await change(() => click('#partWhole'));
    assert.deepEqual(score().project, beforeMany);
    await page.setViewportSize({ width: 900, height: 620 });
    await change(() =>
      sendMcp('edit', {
        revision: score().revision,
        edits: Array.from({ length: 25 }, (_, i) => ({
          op: 'add_track',
          name: 'Линия ' + (i + 8) + ' · «Отзвук» <a> ' + 'протяжный голос '.repeat(3),
          instrument: 1000 - i,
        })),
      }),
    );
    await click('#mixer');
    await page.waitForSelector('#mxStrips .mxRow');
    assert.equal(await page.locator('#mxStrips .mxRow').count(), 32);
    assert.equal(await page.locator('#mxStrips a').count(), 0);
    await page.locator('#mxStrips .mxRow').last().scrollIntoViewIfNeeded();
    await page.waitForFunction(() => document.querySelector('.mxHead span').textContent.includes('32 из 32'));
    await shot('mixer-32');
    await click('#mxScan');
    await change(() =>
      sendMcp('edit', { revision: score().revision, edits: [{ op: 'track', track: 2, pan: 0.33 }] }),
    );
    await page.waitForFunction(
      () =>
        document.querySelector('#dialogError').textContent.includes('заново') &&
        document.querySelector('#mxPlay').disabled,
    );
    await close();
    await page.waitForFunction(() => !mixView);
    await change(() => click('#undo'));
    await change(() => click('#undo'));
    assert.deepEqual(score().project, beforeMany);
    await page.setViewportSize({ width: 1366, height: 840 });
    await keys('Space');
    await page.waitForFunction(() => playing);
    await click('#stop');
    await change(() => click('#undo'));
    const savedBeforeStudy = score().revision;
    await click('#project');
    await page.getByText('Этюды для 20 строев', { exact: false }).first().click();
    await page.waitForSelector('[data-load-study]');
    assert.equal(await page.locator('[data-load-study]').count(), 20);
    for (const selector of ['[data-etude="19"]:not([data-compare])', '[data-etude="19"][data-compare]']) {
      await click(selector);
      await page.waitForSelector(selector + '.on');
      assert.equal(await page.locator('[data-etude].on').count(), 1);
    }
    await shot('etudes');
    assert.equal(score().revision, savedBeforeStudy);
    await change(() => click('[data-load-study="159"]'));
    assert.equal(score().project.edo, 159);
    await shot('dense');
    const denseRev = score().revision;
    await keys('Alt+f');
    await page.selectOption('#pianoFill', 'ratio');
    await page.fill('#pianoHeight', '23');
    await page.fill('#pianoRadius', '4');
    await page.fill('#pianoIndex', '93');
    await page.fill('#pianoText', 'Квинта');
    await click('[data-swatch="2"]');
    await click('#pianoHear');
    await shot('piano');
    await click('#form [type="submit"]');
    await page.waitForFunction(() => !dialog.open && keyboardMode === 'degree' && rowHeight === 23);
    const prefs = (await callLive('tuning', { piano: true })).piano;
    assert.equal(prefs.edo, 159);
    assert.ok(prefs.fold_steps.includes(93));
    assert.ok(prefs.layout.folded);
    assert.equal(prefs.layout.radius, 4);
    assert.deepEqual(
      prefs.layout.marks.find((m) => m.step === 93),
      { step: 93, name: 'Квинта', color: 2 },
    );
    assert.equal(score().revision, denseRev);
    const pointerNote = await page.evaluate(() => {
      const rect = roll.getBoundingClientRect();
      const step = rows[topIndex - Math.floor(pSteps() / 2)];
      const missing = Array.from({ length: 9 }, (_, i) => step + i - 4).find((s) => !indexes.has(s));
      return { x: rect.left + 22, y: rect.top + yAt(step) + rowHeight / 2, step, missing };
    });
    assert.ok(Number.isInteger(pointerNote.missing));
    await page.keyboard.down('Shift');
    await page.mouse.click(pointerNote.x, pointerNote.y);
    await page.keyboard.up('Shift');
    await page.waitForFunction((s) => localStep === s, pointerNote.step);
    const view = (await callLive('studio')).editor.view.piano;
    assert.equal(view.expanded, pointerNote.step);
    assert.equal(view.labels, 'degree');
    assert.ok(view.visible_steps.includes(pointerNote.missing));
    await shot('neighbors');
    const target = await page.evaluate((s) => {
      const rect = roll.getBoundingClientRect();
      return [rect.left + xAt(480) + 2, rect.top + yAt(s) + rowHeight / 2];
    }, pointerNote.missing);
    await change(() => page.mouse.click(...target));
    await keys('Escape');
    assert.ok(await page.evaluate((s) => localStep === null && indexes.has(s), pointerNote.missing));
    await change(() => click('#undo'));
    assert.ok(await page.evaluate((s) => !indexes.has(s), pointerNote.missing));
    await page.mouse.click(pointerNote.x, pointerNote.y, { button: 'right' });
    await page.waitForSelector('#pianoIndex');
    assert.equal(
      await page.inputValue('#pianoIndex'),
      String((((pointerNote.step - prefs.tonic) % 159) + 159) % 159),
    );
    await close();
    await change(() => click('#undo'));
    await change(() => click('#redo'));
    assert.ok(
      await page.evaluate(
        () =>
          p.edo === 159 &&
          keyboardMode === 'degree' &&
          pianoMarks.get(93)?.name === 'Квинта' &&
          pianoPrefs.row_height === 23,
      ),
    );
    await change(() => click('#undo'));
    // Test a shared-session update during a take, including an unreleased note.
    await click('#stop');
    const old = score();
    await click('#record');
    await page.waitForSelector('#record.on');
    await keys('z');
    await page.keyboard.down('x');
    await page.waitForTimeout(140);
    await shot('recording');
    assert.equal(score().revision, old.revision);
    const during = sendMcp('edit', {
      revision: old.revision,
      edits: [{ op: 'settings', title: 'Обновление во время записи', edo: 31 }],
    });
    assert.equal(during.isError, false);
    await updated(old.revision);
    await page.keyboard.up('x');
    await page.waitForFunction(() => document.querySelector('#toast').textContent.includes('буфере'));
    assert.ok(!(await page.locator('#record.on').count()));
    await click('#stop');
    assert.equal(score().revision, old.revision + 1);
    assert.equal(score().project.tracks[0].notes.length, old.project.tracks[0].notes.length);
    await change(() => keys('Meta+v'));
    assert.equal(score().project.tracks[0].notes.length, old.project.tracks[0].notes.length + 2);
    // The native quit callback must wait for the take to persist.
    await click('#record');
    await page.keyboard.down('b');
    await page.waitForTimeout(80);
    await page.evaluate(() => window.ladaBeforeClose());
    await page.keyboard.up('b');
    assert.equal(canQuit, true);
    assert.equal(score().project.tracks[0].notes.length, old.project.tracks[0].notes.length + 3);
    if (process.env.LADA_STRESS === '1') {
      await click('#stop');
      page.setDefaultTimeout(20000);
      const empty = sendMcp('new_score', {
        revision: score().revision,
        title: 'Проверка 50 000 нот',
        edo: 600,
        bars: 512,
      });
      assert.equal(empty.isError, false);
      const scoreRev = empty.structuredContent.revision;
      const notes = Array.from({ length: 50000 }, (_, i) => ({
        start: i * 38,
        duration: 31,
        step: (i % 71) - 35,
        velocity: 47 + (i % 73),
      }));
      const full = sendMcp('edit', { revision: scoreRev, edits: [{ op: 'write', track: 1, notes }] });
      assert.equal(full.isError, false);
      await updated(scoreRev);
      assert.equal(score().project.tracks[0].notes.length, 50000);
      const ms = await page.evaluate(() => {
        const start = performance.now();
        for (let i = 0; i < 20; i++) {
          scrollXTick = i * 10000;
          geometry();
          draw();
        }
        return (performance.now() - start) / 20;
      });
      await keys('Meta+a');
      await page.waitForFunction(() => document.querySelector('#noteInfo').textContent.includes('50000'));
      await keys('0');
      await page.waitForTimeout(300);
      await shot('stress');
      const whiteDensity = await page.evaluate(() => {
        const ratio = window.devicePixelRatio || 1;
        const pixels = ctx.getImageData(KEYS * ratio, BOTTOM * ratio, viewWidth() * ratio, VEL * ratio).data;
        let white = 0;
        for (let i = 0; i < pixels.length; i += 4)
          if (pixels[i] > 240 && pixels[i + 1] > 240 && pixels[i + 2] > 240) white++;
        return (white * 4) / pixels.length;
      });
      assert.ok(
        whiteDensity < 0.08 && whiteDensity > 0,
        'Zoomed-out velocity must show range, not a solid block',
      );
      // Reuse a single studio handle in several calls on the same connection.
      const session = spawn(bin, [...args, 'mcp']);
      const lines = createInterface({ input: session.stdout })[Symbol.asyncIterator]();
      let seq = 0;
      const invoke = async (name, params = {}) => {
        session.stdin.write(
          JSON.stringify({
            jsonrpc: '2.0',
            id: ++seq,
            method: 'tools/call',
            params: { name, arguments: params },
          }) + '\n',
        );
        const msg = JSON.parse((await lines.next()).value);
        assert.equal(msg.id, seq);
        assert.equal(msg.result.isError, false, msg.result.content[0].text);
        return msg.result.structuredContent;
      };
      try {
        stallSelection = true;
        const [live, ...otherViews] = await Promise.all([
          invoke('studio'),
          callLive('studio'),
          callLive('studio'),
        ]);
        assert.ok(!stallSelection);
        for (const v of [live, ...otherViews]) {
          assert.ok(v.editor?.view, 'Missing response for 50k-note selection under IPC delay');
          assert.equal(v.editor.view.selected_count, 50000);
          assert.equal(v.editor.view.selected.length, 256);
          assert.match(v.editor.view.selection_id, /^sel_[0-9a-f]{32}$/);
        }
        assert.equal(new Set([live, ...otherViews].map((v) => v.editor.view.selection_id)).size, 3);
        console.log('studio concurrency · 3 independent MCP clients + 900ms delayed complete selection');
        assert.equal(live.editor.view.selected_count, 50000);
        assert.equal(live.editor.view.selected.length, 256);
        const ids = live.editor.view.selection_id,
          revision = live.revision;
        assert.match(ids, /^sel_[0-9a-f]{32}$/);
        await keys('Escape');
        await page.waitForFunction(() => selected.size === 0);
        assert.equal((await invoke('studio')).editor.view.selected_count, 0);
        const pageEnd = await invoke('score', { revision, ids, compact: true, offset: 49998 });
        const listen = await invoke('transport', {
          revision,
          action: 'audition',
          track: 1,
          ids,
          repeat: true,
        });
        assert.ok(listen.acknowledged);
        assert.equal(listen.editor.audition.notes, 50000);
        await page.waitForFunction(() => pickPlayback?.ids.size === 50000);
        assert.equal(await page.evaluate(() => selected.size), 0);
        assert.ok((await invoke('transport', { revision, action: 'pause' })).acknowledged);
        await page.waitForFunction(() => !playing && !pickPlayback);
        assert.equal(pageEnd.matching_notes, 50000);
        assert.equal(pageEnd.notes.length, 2);
        assert.equal(pageEnd.notes[1][0], 50000);
        const resize = await invoke('edit', {
          revision,
          dry_run: true,
          edits: [{ op: 'resize', track: 1, ids, right: 1 }],
        });
        const trial = await invoke('score', {
          revision,
          ids,
          draft_id: resize.draft_id,
          compact: true,
          offset: 49999,
        });
        assert.equal(trial.matching_notes, 50000);
        assert.equal(trial.notes[0][3], 32);
        assert.equal(score().project.tracks[0].notes.at(-1).duration, 31);
        console.log('studio.selection_id · 50k-note snapshot, paged score and reversible resize');
      } finally {
        session.stdin.end();
        await lines.return();
      }
      console.log('50k notes · 600 EDO · 20 visible-range draws mean ' + ms.toFixed(2) + ' ms');
    }
    await require('./qa-five.cjs')(page);
    await require('./qa-variations.cjs')(page);
    expectedError = 'fiveNotes · После выделения уже есть нота. Выберите конец фразы';
    await require('./qa-next.cjs')(page);
    assert.equal(expectedError, null);
    await require('./qa-chords.cjs')(page);
    await require('./qa-answers.cjs')(page);
    await require('./qa-pitch.cjs')(page, (name, args) => sendMcp(name, args).structuredContent);
    await require('./qa-octave.cjs')(page, (name, args) => sendMcp(name, args).structuredContent);
    // Built-in instruments remain available without a native plug-in host.
    await require('./qa-rift.cjs')(page);
    await require('./qa-rift-review.cjs')(page,(name,args)=>sendMcp(name,args).structuredContent);
    await require('./qa-studio.cjs')(page);
    assert.equal(expectedError, null);
    await require('./qa-wave-review.cjs')(page, (name, args) => sendMcp(name, args).structuredContent);
    await require('./qa-continuum.cjs')(page, callLive);
    assert.deepEqual(errors, []);
    console.log(
      'OK: WebKit and Rust, editing, keyboard maps vs MCP, automation, sections, sampled bank, bending, counterline, harmony, MOS, recording, studio, A/B feedback, Sound handoff, save, background stems/WAV, MIDI import',
    );
  } finally {
    clearInterval(audioClock);
    await browser.close();
  }
}
run()
  .catch((e) => {
    console.error(e);
    process.exitCode = 1;
  })
  .finally(() => {
    child.stdin.end();
    child.once('exit', () => fs.rmSync(dir, { recursive: true, force: true }));
  });
