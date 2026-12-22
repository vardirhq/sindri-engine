// Real keyboard play through the exported shared WebGPU player.
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, normalize, resolve } from 'node:path';
import { chromium } from 'playwright';
import { imageStatistics } from './png.mjs';

const root = resolve(process.argv[2]);
const shot = process.argv[3];
const base = process.env.SINDRI_BASE_PATH || '/';
const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.json': 'application/json' };
const fetched = new Set();
const server = createServer(async (request, response) => {
  const path = normalize(decodeURIComponent(new URL(request.url, 'http://x').pathname));
  if (path === '/favicon.ico') { response.writeHead(204).end(); return; }
  if (!path.startsWith(base)) { response.writeHead(404).end(); return; }
  const file = join(root, path.slice(base.length) || 'index.html');
  try {
    const body = await readFile(file);
    fetched.add(path);
    response.writeHead(200, { 'content-type': types[extname(file)] || 'application/octet-stream' }).end(body);
  } catch { response.writeHead(404).end(); }
});
await new Promise((done) => server.listen(0, '127.0.0.1', done));
const origin = `http://127.0.0.1:${server.address().port}`;
let browser;
try {
  browser = await chromium.launch({
    channel: 'chromium',
    executablePath: process.env.CHROME_PATH || undefined,
    args: ['--enable-unsafe-webgpu', '--enable-features=Vulkan', '--use-angle=vulkan', '--use-vulkan=swiftshader', '--enable-gpu', '--ignore-gpu-blocklist', '--no-sandbox'],
  });
  const page = await browser.newPage({ viewport: { width: 960, height: 540 } });
  const logs = [], errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  page.on('console', (message) => {
    logs.push(message.text());
    if (message.type() === 'error') errors.push(message.text());
  });
  const waitFor = async (words) => {
    for (let i = 0; i < 200 && !logs.some((line) => line.includes(words)); i++) await page.waitForTimeout(100);
    assert(logs.some((line) => line.includes(words)), `missing ${words}: ${logs.slice(-10).join(' | ')}`);
  };
  await page.goto(origin + base);
  const canvas = page.locator('canvas');
  await canvas.click({ position: { x: 200, y: 200 } });
  await page.waitForTimeout(1000);
  // Shift runs, Space clears the log, and the friend waves when met.
  await page.keyboard.down('ShiftLeft');
  await page.keyboard.down('KeyD');
  for (let i = 0; i < 40 && !logs.some((line) => line.includes('Friend waves')); i++) {
    await page.keyboard.press('Space', { delay: 60 });
    await page.waitForTimeout(150);
  }
  await waitFor('Friend waves');
  await page.keyboard.up('KeyD');
  await page.keyboard.up('ShiftLeft');
  assert(logs.some((line) => line.includes('Hiker jumped')), 'Space jumps');
  // A clip only ends if the browser knows how long the model says it is.
  await waitFor('Friend has waved');
  // Nobody moves and the camera has settled, so only a pose can change this.
  await page.waitForTimeout(1500);
  const still = await canvas.screenshot();
  await page.waitForTimeout(600);
  assert(!still.equals(await canvas.screenshot()), 'the figures breathe while they stand');
  const pixels = await page.screenshot(shot ? { path: shot } : {});
  assert(imageStatistics(pixels).colors >= 8, 'the figures and the scene are drawn');
  assert([...fetched].some((path) => path.endsWith('.glb')), 'the model was fetched');
  assert.deepEqual(errors, [], 'no runtime or GPU errors');
  console.log('Model animation: walk, jump, wave and idle clips played');
} finally {
  if (browser) await browser.close();
  await new Promise((done) => server.close(done));
}
