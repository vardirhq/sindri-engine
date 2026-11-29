// Records where Chromium lays out every element of inventory.html that has
// an id, at 1280x720, as chromium-boxes.json: what `sindri import html`
// must reproduce within a pixel (tests/html_import.rs).
//
//   mkdir -p fonts && cp ../../../../../game/assets/fonts/Alegreya*.ttf fonts/
//   NODE_PATH=$(npm root -g) node record.js
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.goto('file://' + path.join(__dirname, 'inventory.html'));
  await page.evaluate(() => document.fonts.ready);
  const boxes = await page.evaluate(() => {
    const out = {};
    for (const element of document.querySelectorAll('[id]')) {
      const r = element.getBoundingClientRect();
      out[element.id] = [r.x, r.y, r.width, r.height].map((n) => Math.round(n * 100) / 100);
    }
    return out;
  });
  const lines = Object.entries(boxes).map(([id, box]) => `  ${JSON.stringify(id)}: [${box.join(', ')}]`);
  fs.writeFileSync(path.join(__dirname, 'chromium-boxes.json'), `{\n${lines.join(',\n')}\n}\n`);
  await browser.close();
})();
