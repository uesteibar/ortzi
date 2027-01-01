import { chromium, webkit } from '@playwright/test';
import { spawn } from 'node:child_process';
export async function core() {
  const child = spawn('../../target/debug/ortzi', ['serve', '--port', '0'], { stdio: ['ignore', 'pipe', 'inherit'] });
  const address = await new Promise((done) => { let out = ''; child.stdout.on('data', (d) => { out += d; const f = /listening on (ws:\/\/\S+)/.exec(out); if (f) done(f[1]); }); });
  return { address, stop: () => child.kill() };
}
export async function open(site, opts = {}) {
  const c = await core();
  const browser = await (opts.webkit ? webkit : chromium).launch();
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, reducedMotion: opts.reduced ? 'reduce' : 'no-preference', ...(opts.video ? { recordVideo: { dir: opts.video, size: { width: 1440, height: 900 } } } : {}) });
  const page = await context.newPage();
  page.on('pageerror', (e) => console.log('pageerror:', e.message));
  page.on('console', (m) => m.type() === 'error' && console.log('console:', m.text()));
  await page.goto(`${site}/?bridge=${encodeURIComponent(c.address)}`);
  await page.waitForSelector('.composer textarea');
  const close = async () => { await context.close(); await browser.close(); c.stop(); };
  return { page, close, context };
}
export const arm = (page, sel, ms) => page.evaluate(([sel, ms]) => { window.__rec = new Promise((done) => {
  const out = []; const t0 = performance.now();
  const tick = () => { const els = [...document.querySelectorAll(sel)]; out.push([Math.round(performance.now()-t0), ...els.map(e => `${Math.round(e.getBoundingClientRect().height)}/${(+getComputedStyle(e).opacity).toFixed(2)}${e.dataset.leaving!==undefined?'L':''}`)].join(' '));
    if (performance.now() - t0 < ms) requestAnimationFrame(tick); else done(out.filter((_, i) => i % 3 === 0).join('\n')); };
  tick(); }); }, [sel, ms]);
export const rec = (page) => page.evaluate(() => window.__rec);
