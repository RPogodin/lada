// Exercise a real transaction in both host languages. Keep a separate
// workspace for the native plug-in scan and editor tests.
const assert = require('node:assert/strict');
module.exports = async function checkStudio(page, shot) {
  shot ??= async (name) => {
    if (!process.env.LADA_PICTURES) return;
    const en = await page.evaluate(() => uiEnglish);
    const target = ['wave', 'effects'].includes(name) ? page.locator('dialog[open]') : page;
    await target.screenshot({ path: 'output/playwright/' + (en ? 'en/' : '') + name + '.png' });
  };
  const done = () => page.waitForFunction(() => !pending && !dialog.open);
  await page.evaluate(async () => {
    if (dialog.open) dialog.close();
    if (ink.active) toggleContinuum();
    await replaceProject('demo');
    select([current().notes[0].id]);
    focusNotes(true);
  });
  const rev = await page.evaluate(() => revision);
  await page.click('#rackOpen');
  await page.dblclick('[data-unit="lada-wave"]');
  await page.waitForSelector('#waveDesk');
  await page.waitForFunction(
    () => $('#shape_a').width > 20 && $('#shape_a').getContext('2d').getImageData(1, 1, 1, 1).data[3],
  );
  await page.uncheck('#labAuto');
  await page.selectOption('#waveGroup', 'interval');
  await page.click('[data-voice="193"]');
  await page.click('#waveTune');
  await page.click('#waveHold');
  await page.keyboard.press('z');
  await page.check('#labAuto');
  await page.mouse.move(0, 0);
  await page.waitForFunction(() => $('#waveRatio').value === '3:2' && $('#waveName').value === 'Twin Pines');
  await shot('wave');
  await page.click('#waveHold');
  await page.uncheck('#labAuto');
  await page.click('#waveTabs [data-tab="0"]');
  await page.selectOption('#waveGroup', '');
  await page.click('[data-voice="1"]');
  await require('./qa-wave.cjs')(page);
  await page.uncheck('#labAuto');
  assert.equal(await page.locator('#waveResults [data-voice]').count(), 208);
  await page.selectOption('#waveGroup', 'bass');
  assert.equal(await page.locator('#waveResults [data-voice]').count(), 24);
  await page.fill('#waveFind', 'carbon');
  await page.click('[data-voice="8"]');
  await page.selectOption('#wave_a', '15');
  const box = await page.locator('#waveDraw').boundingBox();
  await page.mouse.move(box.x + box.width * 0.15, box.y + 13);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.7, box.y + 90, { steps: 10 });
  await page.mouse.up();
  // Native file panels return a WAV in the temporary workspace.
  await page.selectOption('#wave_b', '16');
  await page.selectOption('#waveSize', '128');
  await page.click('#loadWave_b');
  await page.waitForFunction(() => $('#wave_b').value === '16' && $('#wave_to_b').value === '16');
  assert.match(await page.textContent('#waveTip'), /· 2/);
  await page.selectOption('#wave_to_b', '8');
  for (const tab of [1, 2]) await page.click('#waveTabs [data-tab="' + tab + '"]');
  await page.selectOption('#wave_sync', '3');
  assert(await page.isDisabled('#val_speed'));
  await page.selectOption('#wave_lfo', '1');
  const cycle = await page.locator('#waveCycle').boundingBox();
  await page.mouse.move(cycle.x + cycle.width / 4, cycle.y + cycle.height - 8);
  await page.mouse.down();
  await page.mouse.move(cycle.x + cycle.width * 0.75, cycle.y + 8, { steps: 10 });
  await page.mouse.up();
  assert.equal(await page.inputValue('#wave_lfo'), '5');
  await page.click('#waveTabs [data-tab="4"]');
  await page.selectOption('#wave_division', '4');
  await page.fill('#val_punch', '733');
  await page.locator('#val_punch').press('Enter');
  await page.click('#waveTabs [data-tab="0"]');
  await page.fill('#val_tune', '1200.5');
  await page.locator('#val_tune').press('Enter');
  await page.selectOption('#labMode', 'note');
  const pitch = await page.textContent('#wavePitch');
  await page.click('#waveHigher');
  assert.notEqual(await page.textContent('#wavePitch'), pitch);
  await page.click('#waveLower');
  assert.equal(await page.textContent('#wavePitch'), pitch);
  await page.waitForTimeout(100);
  if (await page.locator('#labPlay.on').count()) await page.click('#labPlay');
  for (const id of ['#labPlay', '#labOriginal']) {
    await page.click(id);
    await page.waitForTimeout(140);
    assert.equal(await page.isVisible('#dialogError'), false, await page.textContent('#dialogError'));
  }
  assert.equal(await page.evaluate(() => revision), rev);
  await page.click('#labApply');
  await done();
  const t = await page.evaluate(() => current());
  assert.equal(t.wave.tune, 1200.5);
  assert.equal(t.wave.a, 15);
  assert.equal(t.wave.to_b, 8);
  assert.equal(t.wave.b, 16);
  assert.equal(t.wave.morph_b, 50);
  assert.equal(Buffer.from(t.wave.table_b, 'base64').length, 1 + 2 * 64 * 4);
  assert.equal(t.wave.division, 4);
  assert.equal(t.wave.punch, 733);
  assert.equal(t.wave.lfo, 5);
  assert(t.wave.cycle[4] < -70 && t.wave.cycle[12] > 70);
  assert(t.wave.draw[4] > 40);
  assert.equal(t.patch_name, 'Carbon 808');
  assert.equal(await page.evaluate(() => revision), rev + 1);
  await page.click('#fxOpen');
  await page.uncheck('#labAuto');
  const field = async (key, value) => {
    const el = page.locator('#val_' + key);
    await el.fill(String(value));
    await el.press('Enter');
  };
  await field('mid', 4);
  await field('q', 2.4);
  await page.click('#fxTargets [data-scope="1"]');
  await field('cut', 72);
  await field('low', 3);
  await field('mid', -4.5);
  await field('high', 5.2);
  await field('ratio', 2.5);
  const curve = await page.locator('#eqPlot').boundingBox();
  const midX = curve.x + 35 + ((curve.width - 53) * Math.log(60)) / Math.log(1000);
  const midY = curve.y + 12 + ((curve.height - 39) * 22.5) / 36;
  await page.mouse.move(midX, midY);
  await page.mouse.down();
  await page.mouse.move(midX - 46, midY + 9, { steps: 6 });
  await page.mouse.up();
  await page.waitForTimeout(180);
  await shot('effects');
  await page.click('#fxTargets [data-scope="2"]');
  await field('width', 114);
  await page.click('#fxBypass');
  await page.click('#labApply');
  await done();
  const result = await page.evaluate(() => [
    revision,
    current().fx,
    p.fx,
    current().notes[0].modulation.fx,
    current().notes[1].modulation?.fx,
  ]);
  assert.equal(result[0], rev + 2);
  assert.equal(result[1].ratio, 2.5);
  assert(result[1].mid_hz < 1200);
  assert.equal(result[2].width, 114);
  assert.equal(result[2].bypass, true);
  assert.equal(result[3].mid, 4);
  assert(!result[4]);
  await page.evaluate(async () => {
    await historyStep(false);
    await historyStep(false);
  });
  assert.equal(await page.evaluate(() => !!current().wave || !!p.fx), false);
  await page.evaluate(() => historyStep(true));
  await page.evaluate(() =>
    edit('Routing', [
      {
        op: 'write',
        track: current().id,
        notes: [{ start: current().notes[0].start, step: 0, duration: 480, bend: [{ at: 0.8, cents: 800 }] }],
      },
    ]),
  );
  await page.click('#rackOpen');
  await page.waitForSelector('#rackSheet');
  await page
    .locator('#rackList')
    .getByText(/Lada\.app.*VST3/)
    .waitFor();
  await page.selectOption('#rackType', 'VST3');
  assert(!(await page.isVisible('#rackMidi')), 'Hide MIDI settings when no plug-in matches');
  // The headless CLI cannot enumerate system plug-ins. Rescan against a
  // single discovery result, leaving the real routing plan and UI intact.
  await page.evaluate(() => {
    const saved = rpc;
    rpc = (method, args) => {
      if (method !== 'rackList') return saved(method, args);
      rpc = saved;
      return Promise.resolve({list:[
        {id:'v3-fixture',name:'Test VST3'},
        {id:'v3-music.lada.rift.vst3/Lada Rift',name:'VST3 Rift'},
      ]});
    };
  });
  await page.click('#rackScan');
  await page.waitForSelector('[data-unit="v3-fixture"]');
  assert(await page.isVisible('#rackFit'));
  await page.click('#rackUse');
  assert.equal(await page.inputValue('#rackBend'), '4');
  assert(+(await page.inputValue('#rackChannels')) >= 2);
  assert(!(await page.isVisible('#rackFit')));
  await page.click('[data-unit="v3-music.lada.rift.vst3/Lada Rift"]');
  assert(!(await page.isVisible('#rackMidi')), 'Lada track sync needs no manual routing');
  assert.equal(await page.inputValue('#rackBend'),'4');
  assert.equal(await page.inputValue('#rackChannels'),'16');
  await page.click('#rackRouting');
  assert(await page.isVisible('#rackMidi'));
  assert(!(await page.isVisible('#rackTip')));
  await page.click('[data-unit="v3-fixture"]');
  assert(await page.isVisible('#rackTip'));
  await page.click('#closeDialog');
  await page.evaluate(async () => {
    await newProject();
    addTrack();
    await queue;
  });
  assert.deepEqual(await page.evaluate(() => p.tracks.map((t) => !!t.wave)), [true, true]);
  console.log(
    'Wave • 208 presets, harmonic drawing, WAV import, fractional tuning, dry-run A/B, three FX scopes and undo',
  );
};
module.exports.table = (dir) => {
  const dest = require('node:path').join(dir, 'table.wav');
  const buf = Buffer.alloc(44 + 512);
  buf.write('RIFF');
  buf.writeUInt32LE(buf.length - 8, 4);
  buf.write('WAVEfmt ', 8);
  buf.writeUInt32LE(16, 16);
  buf.writeUInt16LE(1, 20);
  buf.writeUInt16LE(1, 22);
  buf.writeUInt32LE(44100, 24);
  buf.writeUInt32LE(88200, 28);
  buf.writeUInt16LE(2, 32);
  buf.writeUInt16LE(16, 34);
  buf.write('data', 36);
  buf.writeUInt32LE(512, 40);
  for (let i = 0; i < 256; i++)
    buf.writeInt16LE(22000 * Math.sin((i * Math.PI) / (i < 128 ? 64 : 32)), 44 + i * 2);
  require('node:fs').writeFileSync(dest, buf);
  return dest;
};
