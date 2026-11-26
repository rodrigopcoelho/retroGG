#!/usr/bin/env node
// UI QA for retroGG at the Steam Deck's 1280x800, driven like a controller (keyboard = D-pad).
// Needs the demo build served: `npm run build && npm run preview` (port 4400).
//   node scripts/qa.mjs [url] [--out .shots]
// Writes screenshots and report.json (console errors, axe violations, focus visibility checks).
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright-core');
const axeSource = fs.readFileSync(require.resolve('axe-core/axe.min.js'), 'utf8');

const args = process.argv.slice(2);
const url = args.find((a) => !a.startsWith('--')) ?? 'http://127.0.0.1:4400/';
const out = path.resolve(args.includes('--out') ? args[args.indexOf('--out') + 1] : '.shots');
fs.mkdirSync(out, { recursive: true });

function findChrome() {
  const roots = [path.join(os.homedir(), 'Library/Caches/ms-playwright'), path.join(os.homedir(), '.cache/ms-playwright')];
  for (const r of roots) {
    if (!fs.existsSync(r)) continue;
    for (const d of fs.readdirSync(r).filter((x) => /^chromium-\d+/.test(x)).sort().reverse()) {
      for (const rel of ['chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing', 'chrome-mac/Chromium.app/Contents/MacOS/Chromium', 'chrome-linux64/chrome', 'chrome-linux/chrome']) {
        const p = path.join(r, d, rel);
        if (fs.existsSync(p)) return p;
      }
    }
  }
  return undefined;
}

const browser = await chromium.launch({ executablePath: findChrome() });
const report = { errors: [], axe: {}, focus: {}, steps: [] };

async function run(name, opts, fn) {
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1, reducedMotion: opts.reduced ? 'reduce' : 'no-preference' });
  const page = await ctx.newPage();
  page.on('console', (m) => { if (m.type() === 'error') report.errors.push(`${name}: ${m.text()}`); });
  page.on('pageerror', (e) => report.errors.push(`${name}: ${e.message}`));
  await page.goto(url + (opts.query ?? ''), { waitUntil: 'networkidle' });
  await page.waitForSelector('#main .view');
  await page.waitForTimeout(900);
  const shot = async (label) => {
    await page.waitForTimeout(700);
    const file = `${name}-${label}.png`;
    await page.screenshot({ path: path.join(out, file) });
    const f = await page.evaluate(() => {
      const el = document.querySelector('.is-focus');
      if (!el) return null;
      const r = el.getBoundingClientRect();
      return { label: el.getAttribute('aria-label') || el.textContent.trim().slice(0, 60), inView: r.top >= 0 && r.bottom <= innerHeight && r.left >= 0 && r.right <= innerWidth, tag: el.tagName };
    });
    report.steps.push({ file, focus: f });
  };
  const key = async (k, n = 1) => { for (let i = 0; i < n; i++) { await page.keyboard.press(k); await page.waitForTimeout(140); } };
  const axe = async (label) => {
    await page.addScriptTag({ content: axeSource });
    const res = await page.evaluate(async () => (await window.axe.run(document, { resultTypes: ['violations'] })).violations.map((v) => ({ id: v.id, impact: v.impact, help: v.help, nodes: v.nodes.slice(0, 4).map((n) => n.target.join(' ') + (n.any?.[0]?.message ? ` — ${n.any[0].message}` : '')) })));
    report.axe[`${name}-${label}`] = res;
  };
  await fn({ page, shot, key, axe });
  await ctx.close();
}

await run('home', {}, async ({ shot, key, axe }) => {
  await shot('01-first-frame');
  await axe('home');
  await key('ArrowDown');
  await key('ArrowRight', 2);
  await shot('02-shelf-focus');
  await key('ArrowDown', 3);
  await shot('03-consoles-strip');
  await key('ArrowLeft', 3);
  await shot('04-rail-focus');
});

await run('game', {}, async ({ page, shot, key, axe }) => {
  await key('ArrowDown');
  await key('ArrowRight');
  await key('Enter');
  await page.waitForTimeout(900);
  await shot('01-page');
  await axe('game');
  await key('ArrowDown', 4);
  await shot('02-achievements');
  await key('ArrowDown', 6);
  await shot('03-saves');
  await page.keyboard.press('m');
  await shot('04-manage-sheet');
  await axe('manage');
  await key('Escape');
  await key('Escape');
  await shot('05-back-to-home');
});

await run('library', {}, async ({ page, shot, key, axe }) => {
  await key('e');
  await page.waitForTimeout(800);
  await shot('01-grid');
  await axe('library');
  await key('ArrowDown', 2);
  await shot('02-grid-focus');
  await page.keyboard.press('v');
  await shot('03-list');
  await page.keyboard.press('/');
  await page.keyboard.type('zelda');
  await shot('04-search');
});

await run('consoles', {}, async ({ page, shot, key, axe }) => {
  await key('e', 2);
  await page.waitForTimeout(800);
  await shot('01');
  await axe('consoles');
});

await run('settings', {}, async ({ page, shot, key, axe }) => {
  await key('q');
  await page.waitForTimeout(800);
  await shot('01-general');
  await axe('settings');
  await key('ArrowDown');
  await key('Enter');
  await page.waitForTimeout(800);
  await shot('02-retroarch');
  await key('ArrowDown', 2);
  await key('Enter');
  await page.waitForTimeout(800);
  await shot('03-achievements');
  await key('ArrowDown');
  await key('Enter');
  await page.waitForTimeout(800);
  await shot('04-library');
  await key('ArrowDown');
  await key('Enter');
  await page.waitForTimeout(1200);
  await shot('05-storage');
});

await run('import', {}, async ({ page, shot, axe }) => {
  await page.click('[data-key="rail-add"]');
  await shot('01-sheet');
  await axe('import');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await page.waitForTimeout(2600);
  await shot('02-report');
});

await run('play', { query: '?stay' }, async ({ page, shot }) => {
  await page.keyboard.press('Enter');
  await page.waitForTimeout(500);
  await shot('01-seat');
  await page.waitForTimeout(2600);
  await shot('02-now-playing');
});

await run('empty', { query: '?empty&nora' }, async ({ shot, axe }) => {
  await shot('01-first-run');
  await axe('first-run');
});

await run('reduced', { reduced: true }, async ({ page, shot, key }) => {
  await shot('01-home');
  await key('ArrowDown');
  await key('Enter');
  await page.waitForTimeout(600);
  await shot('02-game');
});

await run('theme-label', {}, async ({ page, shot }) => {
  await page.evaluate(() => { document.documentElement.dataset.theme = 'label'; });
  await shot('01-home');
});

await run('theme-oled', {}, async ({ page, shot }) => {
  await page.evaluate(() => { document.documentElement.dataset.theme = 'oled'; });
  await shot('01-home');
});

fs.writeFileSync(path.join(out, 'report.json'), JSON.stringify(report, null, 2));
await browser.close();
const ax = Object.entries(report.axe).flatMap(([k, v]) => v.map((x) => `${k}: [${x.impact}] ${x.id} — ${x.help}\n    ${x.nodes.join('\n    ')}`));
console.log(`screens: ${report.steps.length}  console errors: ${report.errors.length}  axe violations: ${ax.length}`);
report.errors.forEach((e) => console.log('ERROR', e));
ax.forEach((a) => console.log('AXE', a));
report.steps.filter((s) => s.focus && !s.focus.inView).forEach((s) => console.log('FOCUS OFFSCREEN', s.file, s.focus.label));
