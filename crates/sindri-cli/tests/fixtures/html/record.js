// Records where Chromium lays out every element with an id in each screen
// here (`<screen>/page.html`), at 1280x720, as `<screen>/chromium-boxes.json`:
// what `sindri import html` must reproduce within a pixel
// (tests/html_import.rs). Pass screen names to record only those.
//
//   NODE_PATH=$(npm root -g) node record.js [screen...]
//
// Fonts a page loads from `fonts/` are linked in from fixtures/causeway/assets/fonts.
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');

const fonts = path.join(__dirname, '../../../../../fixtures/causeway/assets/fonts');
const screens = process.argv.slice(2).length
  ? process.argv.slice(2)
  : fs.readdirSync(__dirname).filter((name) => fs.existsSync(path.join(__dirname, name, 'page.html')));

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  for (const screen of screens) {
    const folder = path.join(__dirname, screen);
    const linked = path.join(folder, 'fonts');
    if (!fs.existsSync(linked)) fs.symlinkSync(fonts, linked);
    await page.goto('file://' + path.join(folder, 'page.html'));
    await page.evaluate(() => document.fonts.ready);
    const boxes = await page.evaluate(() => {
      const out = {};
      for (const element of document.querySelectorAll('[id]')) {
        const r = element.getBoundingClientRect();
        out[element.id] = [r.x, r.y, r.width, r.height].map((n) => Math.round(n * 100) / 100);
      }
      return out;
    });
    fs.unlinkSync(linked);
    const lines = Object.entries(boxes).map(([id, box]) => `  ${JSON.stringify(id)}: [${box.join(', ')}]`);
    fs.writeFileSync(path.join(folder, 'chromium-boxes.json'), `{\n${lines.join(',\n')}\n}\n`);
    console.log(`${screen}: ${lines.length} boxes`);
  }
  await browser.close();
})();
