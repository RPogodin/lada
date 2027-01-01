// The same synthesized strike enters through WebKit and the native chooser.
const assert = require('node:assert/strict');
module.exports = async (page) => {
  const label = await page.inputValue('#riftName');
  const path = await page.evaluate(() => $$('.riftPoint').map((el) => el.title));
  await page.click('[data-voice="2"]');
  await page.waitForSelector('#riftFile:not(.hasTimbre)');
  const gesture = await page.evaluate((encoded) => {
    const f = new File([Uint8Array.from(atob(encoded), (c) => c.charCodeAt(0))], 'steel.WAV', {
      type: 'audio/wav',
    });
    const dt = new DataTransfer();
    dt.items.add(f);
    const fire = (type) =>
      $('#riftStage').dispatchEvent(
        new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: dt }),
      );
    const cancelled = !fire('dragover');
    const text = $('#riftStage').dataset.drop;
    return cancelled && text?.includes('WAV') && !fire('drop') && !$('#riftStage').hasAttribute('data-drop');
  }, require('./qa-rift-sample.cjs')().toString('base64'));
  assert(gesture);
  await page.waitForSelector('#riftFile.hasTimbre');
  assert.equal(await page.inputValue('#riftName'), label);
  assert.deepEqual(await page.evaluate(() => $$('.riftPoint').map((el) => el.title)), path);
};
