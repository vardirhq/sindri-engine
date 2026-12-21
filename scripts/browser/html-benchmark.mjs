// The HTML import benchmark (docs/html-benchmark.md). Every screen in
// crates/sindri-cli/tests/fixtures/html is drawn by Chromium and, imported
// with `sindri import html`, by Sindri, both at 1280x720. Writes both pictures
// and the scores to site/weave/ for the showcase page:
//
//   cargo build --release -p sindri-cli
//   node scripts/browser/html-benchmark.mjs [target/release/sindri] [screen...]
//
// Scores, per screen:
//   boxes  — elements with an id laid out within 1px of Chromium's box
//   pixels — pixels whose every channel is within 24 of Chromium's
//   detail — the same, counting only edge and text pixels (where either
//            picture differs from its neighbours), so flat panels do not pad it
import { chromium } from 'playwright';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { decodePng } from './png.mjs';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const fixtures = path.join(repo, 'crates/sindri-cli/tests/fixtures/html');
const fonts = path.join(repo, 'fixtures/causeway/assets/fonts');
const out = path.join(repo, 'site/weave');
// The page's images and scores: assets/weave/ once the site is assembled.
const [binary = path.join(repo, 'target/release/sindri'), ...only] = process.argv.slice(2);
const TOLERANCE = 24;
const [WIDTH, HEIGHT] = [1280, 720];

const screens = (only.length ? only : fs.readdirSync(fixtures))
  .filter((name) => fs.existsSync(path.join(fixtures, name, 'page.html')))
  .sort();
fs.mkdirSync(out, { recursive: true });
const resultsFile = path.join(out, 'benchmark.json');
const results = fs.existsSync(resultsFile) ? JSON.parse(fs.readFileSync(resultsFile, 'utf8')) : {};

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: WIDTH, height: HEIGHT } });
for (const screen of screens) {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), `html-${screen}-`));
  const html = fs.readFileSync(path.join(fixtures, screen, 'page.html'), 'utf8');
  fs.mkdirSync(path.join(work, 'page'));
  fs.writeFileSync(path.join(work, 'page/page.html'), html);
  fs.symlinkSync(fonts, path.join(work, 'page/fonts'));

  await page.goto('file://' + path.join(work, 'page/page.html'));
  await page.evaluate(() => document.fonts.ready);
  const chrome = path.join(out, `${screen}-chrome.png`);
  await page.screenshot({ path: chrome });

  const project = path.join(work, 'project');
  const report = JSON.parse(
    execFileSync(binary, ['import', 'html', path.join(work, 'page/page.html'), '--out',
      path.join(project, 'assets'), '--format', 'json'], { encoding: 'utf8' }),
  );
  const include = report.include.map((file) => JSON.stringify(file)).join(', ');
  fs.writeFileSync(path.join(project, 'sindri.toml'),
    `format_version = 1\n\n[project]\nname = "${screen}"\nmain_scene = "assets/page.scene"\n\n[assets]\ninclude = [${include}]\n`);
  const sindri = path.join(out, `${screen}-sindri.png`);
  execFileSync(binary, ['render', 'capture', '.', '--size', `${WIDTH}x${HEIGHT}`, '--out', sindri],
    { cwd: project, stdio: ['ignore', 'ignore', 'inherit'] });

  const expected = JSON.parse(fs.readFileSync(path.join(fixtures, screen, 'chromium-boxes.json'), 'utf8'));
  const track = Object.keys(expected).flatMap((id) => ['--track', id]);
  const run = JSON.parse(execFileSync(binary, ['play', 'run', '.', '--steps', 'wait:0.05', '--size',
    `${WIDTH}x${HEIGHT}`, '--format', 'json', ...track], { cwd: project, encoding: 'utf8', maxBuffer: 1 << 26 }));
  const landed = Object.entries(expected).filter(([id, want]) => {
    const got = run.boxes[id];
    return got && ['x', 'y', 'width', 'height'].every((side, i) => Math.abs(got[side] - want[i]) <= 1);
  }).length;

  results[screen] = {
    title: (html.match(/<title>([^<]*)<\/title>/i) || [, screen])[1].trim(),
    boxes: [landed, Object.keys(expected).length],
    problems: report.problems.length,
    gaps: gaps(path.join(fixtures, screen, 'known-gaps.txt')),
    ...score(decodePng(fs.readFileSync(chrome)), decodePng(fs.readFileSync(sindri))),
  };
  fs.rmSync(work, { recursive: true, force: true });
  const r = results[screen];
  console.log(`${screen}: boxes ${r.boxes[0]}/${r.boxes[1]}, pixels ${r.pixels}%, detail ${r.detail}%, problems ${r.problems}`);
}
await browser.close();
fs.writeFileSync(resultsFile, JSON.stringify(results, null, 2) + '\n');

/// The import problems a screen's known-gaps.txt notes (its `line:N`
/// entries), as their reasons: the causes, where its elements' entries are
/// mostly their consequences.
function gaps(file) {
  if (!fs.existsSync(file)) return [];
  return fs.readFileSync(file, 'utf8').split('\n')
    .map((line) => line.trim())
    .filter((line) => line.startsWith('line:'))
    .map((line) => line.replace(/^\S+\s+/, ''));
}

/// Pixel and detail match of `b` against `a`, in percent to two places.
function score(a, b) {
  const n = a.width * a.height;
  const grey = (img) => {
    const g = new Float32Array(n);
    for (let i = 0; i < n; i++) {
      const p = i * img.channels;
      g[i] = 0.299 * img.data[p] + 0.587 * img.data[p + 1] + 0.114 * img.data[p + 2];
    }
    return g;
  };
  const edges = (g) => {
    const e = new Uint8Array(n);
    for (let y = 1; y < a.height - 1; y++) {
      for (let x = 1; x < a.width - 1; x++) {
        const i = y * a.width + x;
        const d = Math.max(Math.abs(g[i] - g[i - 1]), Math.abs(g[i] - g[i + 1]),
          Math.abs(g[i] - g[i - a.width]), Math.abs(g[i] - g[i + a.width]));
        if (d > 12) e[i] = 1;
      }
    }
    return e;
  };
  const ea = edges(grey(a));
  const eb = edges(grey(b));
  // Widen the edges by two pixels, so a glyph's surroundings count with it.
  const busy = new Uint8Array(n);
  for (let y = 0; y < a.height; y++) {
    for (let x = 0; x < a.width; x++) {
      const i = y * a.width + x;
      if (!ea[i] && !eb[i]) continue;
      for (let dy = -2; dy <= 2; dy++) {
        for (let dx = -2; dx <= 2; dx++) {
          const yy = y + dy, xx = x + dx;
          if (yy >= 0 && yy < a.height && xx >= 0 && xx < a.width) busy[yy * a.width + xx] = 1;
        }
      }
    }
  }
  let match = 0, busyCount = 0, busyMatch = 0;
  for (let i = 0; i < n; i++) {
    const pa = i * a.channels, pb = i * b.channels;
    let d = 0;
    for (let c = 0; c < 3; c++) d = Math.max(d, Math.abs(a.data[pa + c] - b.data[pb + c]));
    const ok = d <= TOLERANCE;
    match += ok;
    if (busy[i]) { busyCount++; busyMatch += ok; }
  }
  const pct = (k, of) => Math.round((k / of) * 10000) / 100;
  return { pixels: pct(match, n), detail: pct(busyMatch, busyCount) };
}
