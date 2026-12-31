// Ctrl+W on every whole screen there is, with real keys in a real window
// (SPEC-7.2.15; granskning 0223). A headless browser has no tabs to close
// and no F11, so this one is run by hand, on a Linux with Xvfb, Python and
// Chrome: node tools/webb-prov/test/tangenter.mjs
// The same environment as browser.mjs (VY_WEBB_CORE and the rest).
import { spawn, execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { root, freePort, servedSite, startServe, eventPage } from './common.mjs';
const hello = JSON.parse(readFileSync(join(root, 'conformance/manifests/hello.json')));
const site = servedSite([], [{ name: 'las', draft: { ...hello, abi: '1.3', name: 'Las', memory_max: 2, summary: 'x' }, wasm: eventPage({ lockOnKey: true }) }]);
const port = await freePort(); const serve = await startServe(site, port);
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const D = ':78'; const x = spawn('Xvfb', [D, '-screen', '0', '1280x800x24'], { stdio: 'ignore' }); await sleep(800);
const env = { ...process.env, DISPLAY: D };
const keys = (...a) => execFileSync('python3', [join(root, 'tools/webb-prov/test/tangent.py'), ...a], { env });
const profile = mkdtempSync(join(tmpdir(), 'cw-'));
const chrome = spawn('google-chrome', ['--no-sandbox', '--no-first-run', '--no-default-browser-check', '--disable-gpu', '--remote-debugging-port=0', `--user-data-dir=${profile}`, '--window-size=1280,800', '--window-position=0,0', 'about:blank'], { env, stdio: ['ignore', 'ignore', 'pipe'] });
const wsUrl = await new Promise((ok) => { let e = ''; chrome.stderr.on('data', (d) => { e += d; const m = e.match(/DevTools listening on (ws:\S+)/); if (m) ok(m[1]); }); });
const http = wsUrl.replace(/^ws:\/\/([^/]+)\/.*$/, 'http://$1');
const pages = async () => (await (await fetch(`${http}/json/list`)).json()).filter((t) => t.type === 'page');
const LOCK = ['klick:600:500', 'vanta:400', 'ned:a', 'upp:a', 'vanta:1800'];
const ESC = ['ned:Escape', 'upp:Escape', 'vanta:900'];
const F11 = ['ned:F11', 'upp:F11', 'vanta:1500'];
let failed = 0;
async function run(what, steps, may = ['stays']) {
  const t = await (await fetch(`${http}/json/new?${encodeURIComponent(`http://127.0.0.1:${port}/webb/las`)}`, { method: 'PUT' })).json(); await sleep(3000);
  const ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise((ok) => { ws.onopen = ok; });
  let n = 0; const waits = new Map(); let asked = false;
  ws.onmessage = (m) => { const v = JSON.parse(m.data); if (v.method === 'Page.javascriptDialogOpening') asked = true; waits.get(v.id)?.(v); };
  const send = (method, params = {}) => new Promise((ok) => { const id = ++n; waits.set(id, ok); ws.send(JSON.stringify({ id, method, params })); setTimeout(() => ok(null), 4000); });
  await send('Page.enable'); await send('Page.bringToFront'); await sleep(500);
  const ev = async (e) => (await send('Runtime.evaluate', { expression: e, returnByValue: true, userGesture: true }))?.result?.result?.value;
  await ev(`localStorage.clear()`);
  if (await ev(`matchMedia('(display-mode: fullscreen)').matches`)) { keys(...F11); await ev(`localStorage.clear()`); }
  for (const s of steps) { if (typeof s === 'string') { await ev(s); await sleep(1200); } else keys(...s); }
  const st = await ev(`JSON.stringify([document.fullscreenElement ? 'element' : matchMedia('(display-mode: fullscreen)').matches ? 'F11' : 'window', document.pointerLockElement ? 'locked' : 'free'])`);
  keys('ned:Control_L', 'vanta:120', 'ned:w', 'vanta:300', 'upp:w', 'upp:Control_L', 'vanta:3000');
  const there = (await pages()).some((p) => p.id === t.id);
  const got = there ? (asked ? 'asks' : 'stays') : 'closed';
  if (!may.includes(got)) failed += 1;
  console.log(`${may.includes(got) ? 'ok    ' : 'FAILED'} ${what.padEnd(26)} ${st} ${got}`);
  if (asked) await send('Page.handleJavaScriptDialog', { accept: true });
  await fetch(`${http}/json/close/${t.id}`).catch(() => {}); await sleep(800); try { ws.close(); } catch {}
}
const BUTTON = "document.getElementById('vy-full').click()";
await run('window, locked', [LOCK]);
await run('button, free', [BUTTON]);
await run('button, locked', [BUTTON, LOCK]);
await run('button, locked, Escape', [BUTTON, LOCK, ESC]);
await run('F11, free', [F11]);
await run('F11, free, a click', [F11, ['klick:600:500', 'vanta:1500']]);
await run('F11, locked', [F11, LOCK]);
await run('locked, F11 out of it', [LOCK, F11], ['asks', 'stays']);
await run('F11, locked, Escape', [F11, LOCK, ESC]);
await run('left once, then in F11', [`localStorage.setItem('vy-window:las', '1')`, F11, `location.reload()`, ['vanta:3000', 'klick:600:500', 'vanta:1500']]);
chrome.kill(); x.kill(); await serve.close(); site.close(); try { rmSync(profile, { recursive: true, force: true, maxRetries: 5 }); } catch {} process.exit(failed ? 1 : 0);
