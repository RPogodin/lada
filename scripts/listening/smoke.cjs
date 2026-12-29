// Check the local file in real WebKit with the final output muted by the harness.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const playwright = require(process.env.LADA_PW || 'playwright');
async function run() {
  const browser = await playwright[process.env.ENGINE || 'webkit'].launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1366, height: 840 }, acceptDownloads: true });
    const errors = [],
      network = [];
    page.setDefaultTimeout(60000);
    page.on('pageerror', (err) => {
      errors.push(err.message);
      console.error(err.message);
    });
    page.on('request', (req) => {
      if (/^https?:/.test(req.url())) network.push(req.url());
    });
    await page.route(/https?:.*/, (route) => route.abort());
    await page.addInitScript(() => {
      const connect = AudioNode.prototype.connect;
      AudioNode.prototype.connect = function (destination, ...args) {
        if (destination === this.context.destination) {
          const mute = this.context.createGain();
          mute.gain.value = 0;
          connect.call(mute, destination);
          return connect.call(this, mute, ...args);
        }
        return connect.call(this, destination, ...args);
      };
    });
    await page.goto(pathToFileURL(path.resolve(process.argv[2] || 'dist/Lada-listen.html')).href);
    const count = await page.locator('#list button').count();
    assert.equal(count, Number(process.argv[3] || 21), String(errors));
    const report = [];
    const loaded = async () => {
      await page.waitForFunction(() => players.length === 2 || !running);
      const ok = await page.evaluate(() => players.length === 2 && context.state === 'running');
      assert.ok(ok, (await page.textContent('#status')) + String(errors));
    };
    await page.click('#play');
    console.log(
      'Audio start',
      await page.evaluate(() => [
        typeof players,
        typeof running,
        document.querySelector('#status').textContent,
        typeof context === 'undefined' ? null : context?.state,
      ]),
    );
    await loaded();
    await page.click('#cue');
    await page.waitForFunction(() => byId('bar').textContent.startsWith('Bar 24'));
    await page.screenshot({ path: 'output/playwright/listen.png' });
    const downloaded = await Promise.all([page.waitForEvent('download'), page.click('#download')]);
    assert.equal(downloaded[0].suggestedFilename(), 'While the Window Glows.lada');
    const data = fs.readFileSync(await downloaded[0].path());
    assert.equal(data.toString('base64'), await page.evaluate(() => active().score));
    const widths = [320, 375, 390, 550, 551, 800, 801, 820, 960, 1021, 1280, 1440];
    for (const width of widths) {
      await page.setViewportSize({ width, height: 808 });
      const overflow = await page.evaluate(() =>
        [document, byId('compare'), document.querySelector('.controls')].some((item) => {
          if (item === document) item = document.documentElement;
          return item.scrollWidth > item.clientWidth + 1;
        }),
      );
      assert.equal(overflow, false, 'overflow at ' + width);
      if (width === 390) await page.screenshot({ path: 'output/playwright/listen-small.png' });
    }
    for (let i = 0; i < count; i++) {
      if (i) {
        await page.locator('#list button').nth(i).click();
        await loaded();
      }
      const info = await page.evaluate(() => {
        window.first = players[0][0];
        const peaks = buffers.flatMap((buf) =>
          Array.from({ length: buf.numberOfChannels }, (_, ch) => {
            const channel = buf.getChannelData(ch);
            let peak = 0;
            for (let j = 0; j < channel.length; j++) peak = Math.max(peak, Math.abs(channel[j]));
            return peak;
          }),
        );
        function correlation(start, end) {
          const [a, b] = buffers.map((buf) => buf.getChannelData(0));
          const at = (bar) => Math.round(active().bars[bar - 1] * buffers[0].sampleRate);
          let xx = 0,
            yy = 0,
            xy = 0;
          for (let j = at(start); j < at(end); j++) {
            xx += a[j] * a[j];
            yy += b[j] * b[j];
            xy += a[j] * b[j];
          }
          return xy / Math.sqrt(xx * yy);
        }
        return {
          name: active().name,
          edo: active().p.edo,
          peaks,
          first: buffers[0].duration,
          second: buffers[1].duration,
          frames: active().pair[0].frames,
          intro: index === 0 ? correlation(1, 5) : null,
          chorus: index === 0 ? correlation(24, 26) : null,
        };
      });
      assert.ok(
        info.peaks.length === 4 && info.peaks.every((p) => p > 0.015 && p < 1.01),
        JSON.stringify(info),
      );
      assert.ok(Math.abs(info.first - info.frames / 48000) < 0.1, JSON.stringify(info));
      assert.equal(info.first, info.second);
      if (i === 0) {
        console.log('Decoded AAC correlation before and after the retuning', info.intro, info.chorus);
        assert.ok(info.intro > 0.98 && info.chorus < 0.95);
      }
      await page.keyboard.press('b');
      assert.ok(await page.evaluate(() => mode === 1 && players[0][0] === window.first));
      await page.keyboard.press('a');
      assert.ok(await page.evaluate(() => mode === 0 && players[0][0] === window.first));
      report.push(info);
      if (i === 7) {
        await page.evaluate(() => position(active().duration - 0.1));
        await page.waitForFunction(() => time() < 2);
        await page.screenshot({ path: 'output/playwright/listen-study.png' });
      }
    }
    await page.click('#play');
    assert.ok(await page.evaluate(() => !running && players.length === 0));
    await page.evaluate(() => {
      select(0);
      position(active().duration - 0.2);
    });
    await page.click('#play');
    await loaded();
    await page.waitForFunction(() => !running && offset === 0);
    assert.equal(new Set(report.slice(1).map((item) => item.edo)).size, count - 1);
    assert.deepEqual(network, []);
    assert.deepEqual(errors, []);
    console.log(
      'Longest duration discrepancy (ms)',
      Math.max(...report.map((r) => Math.abs(r.first - r.frames / 48000) * 1000)),
    );
    console.log(
      'Offline listening ·',
      count,
      'paired projects · matched durations · 12 widths ·',
      report.reduce((n, r) => n + 2 * r.frames, 0),
      'PCM frames · A/B without restarts · download identical · no network',
    );
  } finally {
    await browser.close();
  }
}
run().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
