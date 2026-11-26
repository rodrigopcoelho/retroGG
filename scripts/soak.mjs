#!/usr/bin/env node
// Leak/soak test for the UI: repeats a realistic browsing loop (home → library → filters →
// search → game pages → consoles → settings → back) with a large synthetic library and records
// JS heap, DOM nodes and event listeners after a forced garbage collection each round.
// Steady numbers across rounds = no leak; numbers that climb every round = a leak.
//   npm run build && npm run preview   (port 4400), then: node scripts/soak.mjs [rounds] [games]
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright-core');
const rounds = Number(process.argv[2] ?? 12);
const games = Number(process.argv[3] ?? 3000);

function findChrome() {
  for (const r of [path.join(os.homedir(), 'Library/Caches/ms-playwright'), path.join(os.homedir(), '.cache/ms-playwright')]) {
    if (!fs.existsSync(r)) continue;
    for (const d of fs.readdirSync(r).filter((x) => /^chromium-\d+/.test(x)).sort().reverse()) {
      for (const rel of ['chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing', 'chrome-mac/Chromium.app/Contents/MacOS/Chromium', 'chrome-linux64/chrome', 'chrome-linux/chrome']) {
        const p = path.join(r, d, rel);
        if (fs.existsSync(p)) return p;
      }
    }
  }
}

const browser = await chromium.launch({ executablePath: findChrome() });
const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
const errors = [];
page.on('pageerror', (e) => errors.push(e.message));
const cdp = await page.context().newCDPSession(page);
await cdp.send('Performance.enable');

const t0 = Date.now();
await page.goto(`http://127.0.0.1:4400/?big=${games}`, { waitUntil: 'load' });
await page.waitForSelector('#main .view');
const firstView = Date.now() - t0;

const metrics = async () => {
  await cdp.send('HeapProfiler.collectGarbage');
  await page.waitForTimeout(200);
  const m = Object.fromEntries((await cdp.send('Performance.getMetrics')).metrics.map((x) => [x.name, x.value]));
  return { heapMB: +(m.JSHeapUsedSize / 1048576).toFixed(1), nodes: m.Nodes, listeners: m.JSEventListeners, docs: m.Documents };
};
const key = async (k, n = 1) => { for (let i = 0; i < n; i++) { await page.keyboard.press(k); await page.waitForTimeout(60); } };
const settle = () => page.waitForTimeout(650);

const rows = [];
rows.push({ round: 0, ...(await metrics()) });
let libraryRender = null;
for (let r = 1; r <= rounds; r++) {
  await key('e'); await settle();                               // Library
  if (r === 1) {
    const t = Date.now();
    await page.evaluate(() => document.querySelector('.field input').focus());
    libraryRender = { cardsInDom: await page.locator('.grid .card').count() };
    libraryRender.ms = Date.now() - t;
  }
  await page.evaluate(() => document.getElementById('main').scrollTo(0, 6000)); await settle(); // paging
  await page.keyboard.press('/'); await page.keyboard.type('game 1'); await settle();
  await page.keyboard.press('Escape'); await settle(); // clears the search, stays on Library
  await page.click('[data-key="fam-Sega"]'); await settle();
  await page.click('[data-key="fam-all"]'); await settle();
  await page.keyboard.press('v'); await settle(); await page.keyboard.press('v'); await settle();
  for (let g = 0; g < 3; g++) {                                 // open and close game pages
    await page.locator('#main [data-game]').nth(g * 3).click(); await settle();
    await key('Escape'); await settle();
  }
  await key('e'); await settle();                               // Consoles
  await key('e'); await settle();                               // Favorites
  await key('e'); await settle();                               // Recently played
  await key('e'); await settle();                               // Settings
  await key('e'); await settle();                               // Home
  rows.push({ round: r, ...(await metrics()) });
}
await browser.close();

const first = rows[1];
const last = rows[rows.length - 1];
const out = { games, rounds, firstViewMs: firstView, libraryFirstPage: libraryRender, rows, errors,
  growthAfterWarmup: { heapMB: +(last.heapMB - first.heapMB).toFixed(1), nodes: last.nodes - first.nodes, listeners: last.listeners - first.listeners } };
fs.mkdirSync('.shots', { recursive: true });
fs.writeFileSync('.shots/soak.json', JSON.stringify(out, null, 2));
console.table(rows);
console.log(JSON.stringify({ firstViewMs: firstView, libraryFirstPage: libraryRender, growthAfterWarmup: out.growthAfterWarmup, errors }, null, 1));
