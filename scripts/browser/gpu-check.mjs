// Check the published GPU test page reaches the right verdict for each kind of
// device: working WebGPU, Compatibility Mode only, WebGL2 only, and nothing.
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { mkdir, readFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { chromium } from 'playwright';

const file = resolve(process.argv[2] || 'site/gpu-check.html');
const captures = resolve(process.argv[3] || 'target/directory-captures');
const server = createServer(async (_, response) => {
  response.writeHead(200, { 'content-type': 'text/html' }).end(await readFile(file));
});
await new Promise((done) => server.listen(0, '127.0.0.1', done));
await mkdir(captures, { recursive: true });
const SOFTWARE = ['--enable-features=Vulkan', '--use-angle=vulkan', '--use-vulkan=swiftshader',
  '--enable-gpu', '--ignore-gpu-blocklist', '--no-sandbox'];

// What each kind of device answers, given a browser where everything works.
// A null core adapter is what a player with a blocked driver gets.
const CASES = {
  flagged: () => {},
  core: () => {
    const has = Object.getOwnPropertyDescriptor(GPUAdapter.prototype, 'features').get;
    Object.defineProperty(GPUAdapter.prototype, 'features', {
      get() { return new Set([...has.call(this)].filter((name) => !name.startsWith('chromium-experimental'))); },
    });
  },
  compatibility: () => {
    const request = GPU.prototype.requestAdapter;
    GPU.prototype.requestAdapter = function (options) {
      return options?.featureLevel === 'compatibility' ? request.call(this, options) : Promise.resolve(null);
    };
  },
  webgl2: () => { GPU.prototype.requestAdapter = () => Promise.resolve(null); },
  none: () => {
    GPU.prototype.requestAdapter = () => Promise.resolve(null);
    const context = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
      return kind === 'webgl2' ? null : context.call(this, kind, ...rest);
    };
  },
};

const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH || undefined,
  args: ['--enable-unsafe-webgpu', ...SOFTWARE],
});
try {
  for (const [expected, arrange] of Object.entries(CASES)) {
    const page = await browser.newPage({ viewport: { width: 360, height: 780 } });
    const errors = [];
    page.on('pageerror', (error) => errors.push(error.message));
    await page.addInitScript(arrange);
    await page.goto(`http://127.0.0.1:${server.address().port}/`);
    await page.waitForFunction(() => document.documentElement.dataset.outcome, null, { timeout: 60000 });
    const report = await page.locator('#report').textContent();
    await page.screenshot({ path: join(captures, `gpu-check-${expected}.png`), fullPage: true });
    assert.equal(await page.evaluate(() => document.documentElement.dataset.outcome), expected, report);
    assert.deepEqual(errors, []);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'page is wider than a phone');
    if (process.env.SINDRI_SHOW_REPORT) console.log(report, '\n');
    console.log(`${expected}: ${await page.locator('#verdict').textContent()}`);
    await page.close();
  }
} finally {
  await browser.close();
  server.close();
}
