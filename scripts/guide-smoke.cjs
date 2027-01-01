// Check the exact standalone artifact with no application or network access.
const assert = require('node:assert/strict');
const { pathToFileURL } = require('node:url');
const path = require('node:path');
const playwright = require(process.env.LADA_PW || 'playwright');
const source = pathToFileURL(path.resolve(process.argv[2] || 'dist/Lada-guide.html')).href;
async function check() {
  require('node:fs').mkdirSync('output/playwright', { recursive: true });
  const browser = await playwright[process.env.ENGINE || 'webkit'].launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1280, height: 840 } });
    page.setDefaultTimeout(5000);
    const errors = [],
      requests = [];
    page.on('pageerror', (err) => errors.push(err.message));
    page.on('request', (req) => {
      if (req.url() !== source && !req.url().startsWith('data:')) requests.push(req.url());
    });
    await page.route(/https?:.*/, (route) => route.abort());
    await page.goto(source);
    await page.waitForSelector('#bookSearch');
    const english = (await page.locator('html').getAttribute('lang')) === 'en';
    const expression = english ? /Pitch, pressure and brightness/ : /характер/;
    const pages = await page.locator('#bookList button').count();
    assert.ok(pages > 48);
    const examples = await page.evaluate(async () => {
      const docs = [...document.querySelectorAll('#bookList button')];
      const result = { images: 0, commands: 0, code: 0, links: 0, errors: [] };
      for (const doc of docs) {
        doc.click();
        const article = document.querySelector('#bookArticle');
        if (
          article.scrollWidth > article.clientWidth + 1 ||
          !article.querySelector('h2') ||
          article.textContent.length < 40
        )
          result.errors.push(doc.textContent);
        result.images += article.querySelectorAll('.bookImage').length;
        const img = article.querySelector('.bookImage img');
        if (img) {
          await Promise.resolve();
          await img.decode();
          if (!img.naturalWidth) result.errors.push(doc.textContent);
        }
        result.code += article.querySelectorAll('pre').length;
        result.links += article.querySelectorAll('[data-doc]').length;
        if (!document.querySelector('#bookRoute').hidden) result.commands++;
      }
      docs[0].click();
      return result;
    });
    assert.equal(examples.images, 36);
    assert.ok(examples.code >= 10 && examples.links >= 4);
    assert.equal(examples.commands, 0);
    assert.deepEqual(examples.errors, []);
    await page.waitForFunction(() => document.querySelector('.bookImage img').naturalWidth === 1366);
    await page.screenshot({ path: 'output/playwright/guide-offline.png' });
    for (const [query, title] of [
      [english ? 'Lada Wave unison' : 'Lada Wave унисон', /^Lada Wave$/],
      [english ? 'Rift ribbon' : 'Rift лента', /^Lada Rift$/],
      ['Lada Wave VST3 DAW', /^Lada Wave VST3$/],
      [english ? 'FX equalizer compressor' : 'FX эквалайзер компрессор', english ? /^Effects$/ : /^Обработка$/],
      [english ? 'brush depth' : 'кисть глубина', /^Continuum Roll$/],
      [english ? 'piano QWERTY' : 'пианино QWERTY', english ? /piano shape/i : /Пианино/],
      [english ? 'controller octave' : 'контроллер октава', english ? /MIDI keyboard/ : /MIDI-клавиатуру/],
      ['AnaMark', /Omnisphere/],
      [english ? 'tuner interval' : 'тюнер разница', english ? /first two pitches/ : /Проверка двух нот/],
    ]) {
      await page.fill('#bookSearch', query);
      assert.match(await page.textContent('#bookArticle h2'), title);
      await page.waitForFunction(() => document.querySelector('.bookImage img')?.naturalWidth > 0);
    }
    await page.fill('#bookSearch', english ? 'pressure brightness' : 'давление яркость');
    await page.waitForSelector('#bookArticle mark');
    assert.match(await page.textContent('#bookArticle h2'), expression);
    await page.keyboard.press('ArrowDown');
    assert.doesNotMatch(await page.textContent('#bookArticle h2'), expression);
    await page.keyboard.press('ArrowUp');
    assert.match(await page.textContent('#bookArticle h2'), expression);
    await page.keyboard.press('Escape');
    assert.equal(await page.inputValue('#bookSearch'), '');
    await page.fill('#bookSearch', english ? 'Worked example' : 'Проверяемый пример');
    assert.ok((await page.locator('#bookArticle pre').count()) > 2);
    await page.setViewportSize({ width: 390, height: 768 });
    await page.fill('#bookSearch', 'MCP');
    assert.ok(
      await page.evaluate(
        () =>
          document.documentElement.scrollWidth <= window.innerWidth &&
          document.documentElement.scrollHeight <= window.innerHeight + 1,
      ),
    );
    await page.screenshot({ path: 'output/playwright/guide-small.png' });
    assert.deepEqual(requests, []);
    assert.deepEqual(errors, []);
    console.log(
      `Offline HTML · ${pages} articles, ${examples.images} images, ${examples.links} internal links, ${examples.code} code blocks, no external requests`,
    );
  } finally {
    await browser.close();
  }
}
check().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
