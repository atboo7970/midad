// The playground page, run in a real browser.
//
// `check.mjs` proves the module answers; this proves the page works: it serves
// the built site, opens /docs/playground/ in headless Chrome, presses Run, reads
// what appeared in the output pane, and takes a picture of it. A build that
// compiles is not a working playground.
//
//   node website/playground/check-page.mjs [dist-dir] [screenshot.png]
//
// Chrome is expected at google-chrome; set CHROME to override. The screenshot
// defaults to /tmp/playground.png.

import fs from 'node:fs';
import path from 'node:path';
import http from 'node:http';
import { spawn } from 'node:child_process';

const dir = path.resolve(process.argv[2] || 'website/app/dist/app/browser');
const shot = path.resolve(process.argv[3] || '/tmp/playground.png');
const PORT = 8973;
const DEBUG_PORT = 9335;
const CHROME = process.env.CHROME || 'google-chrome';
const ROUTE = '/docs/playground/';

const types = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.mjs': 'text/javascript',
  '.css': 'text/css', '.json': 'application/json', '.svg': 'image/svg+xml',
  '.png': 'image/png', '.webp': 'image/webp', '.ico': 'image/x-icon',
  '.wasm': 'application/wasm', '.txt': 'text/plain; charset=utf-8',
  '.xml': 'application/xml', '.woff2': 'font/woff2',
};

const server = http.createServer((req, res) => {
  const p = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  let file = path.join(dir, p);
  if (p.endsWith('/')) file = path.join(file, 'index.html');
  else if (!path.extname(file) && fs.existsSync(file + '.html')) file += '.html';
  fs.readFile(file, (err, body) => {
    if (err) { res.writeHead(404); res.end('not found'); return; }
    res.writeHead(200, { 'content-type': types[path.extname(file)] || 'application/octet-stream' });
    res.end(body);
  });
});

await new Promise((r) => server.listen(PORT, '127.0.0.1', r));
const origin = 'http://127.0.0.1:' + PORT;

const chrome = spawn(CHROME, [
  '--headless=new', '--no-sandbox', '--disable-gpu', '--hide-scrollbars',
  '--remote-debugging-port=' + DEBUG_PORT, '--user-data-dir=/tmp/check-playground-profile',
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
  console.error('check-page: chrome did not start (' + CHROME + ')');
  console.error(chromeLog.split('\n').slice(-3).join('\n'));
  stop(1);
}

const tab = await (await fetch('http://127.0.0.1:' + DEBUG_PORT + '/json/new?about:blank', { method: 'PUT' })).json();
const ws = new WebSocket(tab.webSocketDebuggerUrl);
let id = 0;
const pending = new Map();
const consoleErrors = [];
ws.addEventListener('message', (e) => {
  const m = JSON.parse(e.data);
  if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
  if (m.method === 'Runtime.exceptionThrown') {
    consoleErrors.push(m.params.exceptionDetails.text + ' ' + (m.params.exceptionDetails.exception?.description || ''));
  }
  if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error') {
    consoleErrors.push(m.params.args.map((a) => a.value ?? a.description ?? '').join(' '));
  }
});
await new Promise((r) => ws.addEventListener('open', r));
const send = (method, params = {}) => new Promise((res) => {
  const i = ++id; pending.set(i, res); ws.send(JSON.stringify({ id: i, method, params }));
});
const evaluate = async (expression) => {
  const r = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
  if (r.result?.exceptionDetails) {
    throw new Error(r.result.exceptionDetails.exception?.description || 'evaluate failed');
  }
  return r.result?.result?.value;
};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function waitFor(expression, what, limitMs = 20000, stepMs = 150) {
  let waited = 0;
  while (waited < limitMs) {
    const value = await evaluate(expression);
    if (value) return value;
    await sleep(stepMs);
    waited += stepMs;
  }
  throw new Error(`timed out waiting for ${what}`);
}

const failures = [];
let checks = 0;
function check(name, condition, detail) {
  checks += 1;
  if (condition) {
    console.log(`ok   ${name}`);
  } else {
    failures.push(`${name}: ${detail}`);
    console.log(`FAIL ${name}: ${detail}`);
  }
}

/** Put a program in the editor and press Run. */
const setProgram = (code) => evaluate(`(() => {
  const editor = document.querySelector('.pg-editor');
  editor.value = ${JSON.stringify(code)};
  editor.dispatchEvent(new Event('input', { bubbles: true }));
  return editor.value.length;
})()`);
const press = (selector) => evaluate(`document.querySelector('${selector}').click(), true`);
const status = () => evaluate(`document.querySelector('.pg-status')?.textContent?.trim() || ''`);
const output = () => evaluate(`document.querySelector('.pg-out')?.textContent || ''`);
const errors = () => evaluate(`document.querySelector('.pg-error')?.textContent?.trim() || ''`);
const diags = () => evaluate(`[...document.querySelectorAll('.pg-diags li')].map((li) => li.textContent.trim())`);

await send('Runtime.enable');
await send('Page.enable');
await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 1000, deviceScaleFactor: 1, mobile: false });

const loaded = new Promise((resolve) => {
  const onMessage = (e) => {
    const m = JSON.parse(e.data);
    if (m.method === 'Page.loadEventFired') { ws.removeEventListener('message', onMessage); resolve(); }
  };
  ws.addEventListener('message', onMessage);
});
await send('Page.navigate', { url: origin + ROUTE });
await loaded;
await waitFor(`!!document.querySelector('.pg-run')`, 'the playground to hydrate');

// 1. The page opens on a program, not an empty box.
const opening = await evaluate(`document.querySelector('.pg-editor').value`);
check('the editor opens with a program', opening.includes('print("hello from midad")'), JSON.stringify(opening.slice(0, 60)));

// 2. Run it, and read what the output pane says.
await press('.pg-run');
const firstStatus = await waitFor(
  `(() => { const s = document.querySelector('.pg-status').textContent; return s.startsWith('Ran in') || s.includes('Stopped') ? s : ''; })()`,
  'the first run to finish',
);
const firstOutput = await output();
check('the first program runs', firstStatus.startsWith('Ran in'), `status is ${JSON.stringify(firstStatus)}`);
check('the first program prints what it should', firstOutput.trim() === 'hello from midad', JSON.stringify(firstOutput));
check('no error is shown', (await errors()) === '', await errors());

// 3. The example picker loads a program from the language's own tutorial.
await evaluate(`(() => {
  const pick = document.querySelector('.pg-field select');
  pick.value = '1';
  pick.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
const picked = await evaluate(`document.querySelector('.pg-editor').value`);
check('the example picker loads a program', picked.includes('function square(n: number)'), JSON.stringify(picked.slice(0, 40)));

// 4. A second program: functions from the tutorial.
await setProgram(`---
midad: "0.1"
module: functions
---

\`\`\`fn
function square(n: number): number {
  return n * n;
}
\`\`\`

\`\`\`exec
print(str(square(7)));
\`\`\`
`);
await press('.pg-run');
await waitFor(`document.querySelector('.pg-status').textContent.startsWith('Ran in')`, 'the second run');
const secondOutput = await output();
check('a second program runs', secondOutput.trim() === '49', JSON.stringify(secondOutput));

// 5. A check error is reported at the line the visitor wrote, not silently.
await setProgram('```exec\nprint(str(1 +));\n```\n');
await press('.pg-run');
await waitFor(`document.querySelector('.pg-status').textContent.includes('Stopped')`, 'the refused run');
const placed = await diags();
check('a check error is placed on a line', placed.some((d) => d.startsWith('2:')), JSON.stringify(placed));

// 6. A runaway program is stopped by the wall clock, and the page stays usable.
await setProgram('```exec\nlet i = 0;\nwhile (true) {\n  i = i + 1;\n}\n```\n');
await press('.pg-run');
await waitFor(`document.querySelector('.pg-status').textContent.includes('Stopped')`, 'the runaway run to stop', 30000);
const runaway = await errors();
check('a runaway program stops', /budget|step|Stopped/i.test(runaway + (await status())), JSON.stringify(runaway));

// 7. Stop ends a run that is still going. The status is read while the worker is
// alive rather than after a sleep: a loop this size reaches the step budget in
// about 400 ms, so the window to press Stop is short and the poll has to be too.
await setProgram('```exec\nlet i = 0;\nwhile (true) {\n  i = i + 1;\n}\n```\n');
await press('.pg-run');
await waitFor(`document.querySelector('.pg-status').textContent === 'Running...'`, 'the run to start', 10000, 25);
await press('.pg-stop');
await sleep(200);
check('Stop ends a run', (await status()) === 'Stopped.', JSON.stringify(await status()));

// 8. The page is usable again after all that.
await setProgram('```exec\nprint("still here");\n```\n');
await press('.pg-run');
await waitFor(`document.querySelector('.pg-status').textContent.startsWith('Ran in')`, 'the last run');
check('the page still runs programs', (await output()).trim() === 'still here', JSON.stringify(await output()));

check('no uncaught page errors', consoleErrors.length === 0, JSON.stringify(consoleErrors.slice(0, 3)));

// The picture: the opening program, its output, and the page around it. The
// example is loaded through the picker, so the label above the box and what the
// box holds are the same program - a shot where they disagree is a lie about
// the page.
await evaluate(`(() => {
  const pick = document.querySelector('.pg-field select');
  pick.value = '0';
  pick.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await setProgram(`---
midad: "0.1"
module: hello
---

# Hello

\`\`\`exec
print("hello from midad");
\`\`\`
`);
await press('.pg-run');
await waitFor(`document.querySelector('.pg-status').textContent.startsWith('Ran in')`, 'the screenshot run');
await evaluate(`document.querySelector('.pg').scrollIntoView({ block: 'center' })`);
await sleep(400);
const picture = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
fs.mkdirSync(path.dirname(shot), { recursive: true });
fs.writeFileSync(shot, Buffer.from(picture.result.data, 'base64'));
console.log(`screenshot: ${shot}`);

ws.close();
if (failures.length) {
  for (const failure of failures) console.error(`FAIL ${failure}`);
  console.error(`check-page: ${failures.length} of ${checks} checks failed`);
  stop(1);
}
console.log(`check-page: ${checks} checks passed`);
stop(0);
