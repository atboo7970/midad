// Every page must be visible with scripts on.
//
// The docs are prerendered, so the HTML always has the text. The reveal layer
// then hides a section and brings it back when it scrolls into view, which means
// a page can ship complete and render blank: a fractional IntersectionObserver
// threshold on an element taller than the viewport never fires, the section
// stays at opacity 0, and nothing looks wrong to a build that only reads HTML.
// That is what happened to docs/limits on a phone.
//
// This drives a real browser over the built site at a phone and a desktop
// viewport and fails when the content a reader would see is not visible.
//
//   node website/check_visible.mjs website/app/dist/app/browser
//
// Chrome is expected at google-chrome; set CHROME to override.

import fs from 'node:fs';
import path from 'node:path';
import http from 'node:http';
import { spawn } from 'node:child_process';

const dir = path.resolve(process.argv[2] || 'website/app/dist/app/browser');
const PORT = 8971;
const DEBUG_PORT = 9333;
const VIEWS = [[375, 700], [1440, 900]];
const CHROME = process.env.CHROME || 'google-chrome';
// BASE lets the same check run against the deployed site, not just the build.
const BASE = process.env.BASE || '';

const types = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.mjs': 'text/javascript',
  '.css': 'text/css', '.json': 'application/json', '.svg': 'image/svg+xml',
  '.png': 'image/png', '.jpg': 'image/jpeg', '.webp': 'image/webp', '.ico': 'image/x-icon',
  '.txt': 'text/plain; charset=utf-8', '.xml': 'application/xml', '.woff2': 'font/woff2',
};

const server = http.createServer((req, res) => {
  let p = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  let file = path.join(dir, p);
  if (p.endsWith('/')) file = path.join(file, 'index.html');
  else if (!path.extname(file) && fs.existsSync(file + '.html')) file += '.html';
  fs.readFile(file, (err, body) => {
    if (err) { res.writeHead(404); res.end('not found'); return; }
    res.writeHead(200, { 'content-type': types[path.extname(file)] || 'application/octet-stream' });
    res.end(body);
  });
});

const routes = (() => {
  const sitemap = path.join(dir, 'sitemap.xml');
  if (!fs.existsSync(sitemap)) return null;
  const xml = fs.readFileSync(sitemap, 'utf8');
  return [...xml.matchAll(/<loc>https?:\/\/[^/]+(\/[^<]*)<\/loc>/g)].map((m) => m[1]);
})();

const LIMIT = parseInt(process.env.LIMIT || '0', 10);
const SKIP = parseInt(process.env.SKIP || '0', 10);
let picked = routes.slice(SKIP);
if (LIMIT) picked = picked.slice(0, LIMIT);

if (!routes || !routes.length) {
  console.error('check_visible: no routes in ' + path.join(dir, 'sitemap.xml'));
  process.exit(1);
}

if (BASE) server.close();
else await new Promise((r) => server.listen(PORT, '127.0.0.1', r));
const origin = BASE || ('http://127.0.0.1:' + PORT);

const chrome = spawn(CHROME, [
  '--headless=new', '--no-sandbox', '--disable-gpu', '--hide-scrollbars',
  '--remote-debugging-port=' + DEBUG_PORT, '--user-data-dir=/tmp/check-visible-profile',
  'about:blank',
], { stdio: ['ignore', 'ignore', 'pipe'] });
let chromeLog = '';
chrome.stderr.on('data', (d) => { chromeLog += d.toString(); });

const stop = (code) => {
  try { chrome.kill('SIGKILL'); } catch {}
  try { server.close(); } catch {}
  process.exit(code);
};

let up = false;
for (let i = 0; i < 60; i++) {
  await new Promise((r) => setTimeout(r, 500));
  try {
    const res = await fetch('http://127.0.0.1:' + DEBUG_PORT + '/json/version');
    if (res.ok) { up = true; break; }
  } catch {}
}
if (!up) {
  console.error('check_visible: chrome did not start (' + CHROME + ')');
  console.error(chromeLog.split('\n').slice(-3).join('\n'));
  stop(1);
}

const probe = `(() => {
  const vh = innerHeight;
  const art = document.querySelector('article');
  const inView = [...document.querySelectorAll('[class*=reveal]')]
    .filter((e) => { const r = e.getBoundingClientRect(); return r.top < vh && r.bottom > 0; });
  return JSON.stringify({
    artOp: art ? parseFloat(getComputedStyle(art).opacity) : null,
    artCls: art ? (art.className || '').toString() : null,
    hidden: inView.filter((e) => parseFloat(getComputedStyle(e).opacity) < 0.99)
                 .map((e) => (e.className || '').toString()),
    text: (document.body.innerText || '').trim().length,
  });
})()`;

const failures = [];
let checked = 0;

for (const [w, h] of VIEWS) {
  const tab = await (await fetch('http://127.0.0.1:' + DEBUG_PORT + '/json/new?about:blank', { method: 'PUT' })).json();
  const ws = new WebSocket(tab.webSocketDebuggerUrl);
  let id = 0;
  const pending = new Map();
  ws.addEventListener('message', (e) => {
    const m = JSON.parse(e.data);
    if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
  });
  await new Promise((r) => ws.addEventListener('open', r));
  const send = (method, params = {}) => new Promise((res) => {
    const i = ++id; pending.set(i, res); ws.send(JSON.stringify({ id: i, method, params }));
  });
  await send('Runtime.enable');
  await send('Page.enable');
  await send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: w < 500 });

  for (const route of picked) {
    await send('Page.navigate', { url: origin + route + (BASE ? '?cb=' + Date.now() : '') });
    let val = null;
    let waited = 0;
    while (waited < 4000) {
      await new Promise((r) => setTimeout(r, 200));
      waited += 200;
      const r = await send('Runtime.evaluate', { expression: probe, returnByValue: true });
      val = JSON.parse(r.result.result.value);
      // A page with no <article> (the landing page) is judged on its reveal
      // elements alone, so it must not pass on the first poll before they fire.
      const settled = val.artOp === null
        ? val.hidden.length === 0
        : val.artOp >= 0.99;
      if (val.text >= 200 && settled) break;
    }
    checked++;
    const hidden = (val.artOp !== null && val.artOp < 0.99) || val.hidden.length > 0 || val.text < 200;
    if (hidden) {
      failures.push(`${route} at ${w}x${h}: article opacity ${val.artOp}, class "${val.artCls}", ` +
        `${val.hidden.length} hidden reveal element(s) in view, ${val.text} characters of text`);
    }
  }
  ws.close();
}

console.log(`check_visible: ${checked} page views over ${picked.length} routes at ` +
  VIEWS.map(([w, h]) => `${w}x${h}`).join(' and ') + `, ${failures.length} not visible`);
for (const f of failures.slice(0, 20)) console.log('  ' + f);
if (failures.length) {
  console.error('check_visible: a page whose content is invisible is worse than a missing page, ' +
    'because nothing else notices. Fix the page, do not relax the check.');
  stop(1);
}
stop(0);
