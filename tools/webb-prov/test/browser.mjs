// W0 in a browser without a window: the web view (web/index.html) runs
// each conformance case of the pages W0 runs in Chrome, draws it on a
// canvas, and this test reads the canvas back and compares it with the
// golden image (at most 0.1 % of the pixels may differ, as SPEC-12.2.2
// says for the client), and the frames' fuel with the client's. Then it
// times what question 2 asks about: vy-render in the browser.
//
//   node tools/webb-prov/test/browser.mjs [module...] [--runs N] [--dump DIR] [--json FILE]
//
// Chrome is found as $CHROME, google-chrome, chromium or chromium-browser;
// with none of them the test says so and exits 2. It talks to Chrome over
// the DevTools protocol with Node's own WebSocket: nothing to install.
// --dump writes each case's display list and styles for examples/raster.rs,
// which times the same drawing natively.

import { spawn, execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import {
  cases, golden, differing, needBuilt, serve, summary, clientStats, page, packageCases,
  skippedCases, skippedLine,
} from './common.mjs';
import { MAX_PACKAGE_DOWNLOAD_BYTES } from '../web/vy-webb.mjs';
import { servedViewer } from './served.mjs';

const argv = process.argv.slice(2);
const flag = (name) => {
  const i = argv.indexOf(name);
  if (i < 0) return undefined;
  const v = argv[i + 1];
  argv.splice(i, 2);
  return v;
};
const runs = Number(flag('--runs') ?? 20);
// W2 and W3 alone: the served viewer (served.mjs), without the cases before it.
const servedOnly = argv.includes('--served');
if (servedOnly) argv.splice(argv.indexOf('--served'), 1);
const dump = flag('--dump');
const jsonOut = flag('--json');
const modules = argv.length ? argv : ['hello', 'text', 'dashboard'];

function findChrome() {
  for (const c of [process.env.CHROME, 'google-chrome', 'chromium', 'chromium-browser', 'google-chrome-stable']) {
    if (!c) continue;
    try {
      return execFileSync('which', [c], { encoding: 'utf8' }).trim();
    } catch {}
  }
  return null;
}

const chromePath = findChrome();
if (!chromePath) {
  console.error('no Chrome or Chromium here ($CHROME, google-chrome, chromium): nothing run');
  process.exit(2);
}
// The served viewer alone needs only its site's pages (served.mjs).
// W4, stage B: Arena with its room module (tools/build_modules.sh arena).
const servedPages = ['hopp', 'document', 'chat', 'hopp3d', 'tassar', 'arena'];
needBuilt(servedOnly ? servedPages : [...modules, 'arena', 'sprites', ...servedPages]);
const list = servedOnly ? [] : cases(modules);
// W1, "läsa hela paketet": the signed packages vy-proto's test wrote, and
// the sprites case drawn from the valid one, its sheet from the package.
const packages = servedOnly ? [] : packageCases();
const fromPackage = cases(['sprites'], ['resources']).find((k) => k.name === 'sprites-800x600@1');
let client = null;
if (!servedOnly) {
  // What is not run is said, not skipped in silence (granskning 0128): the
  // cases of these pages W0 cannot run, and of sprites all but the one
  // drawn from its package.
  console.log(`${modules.join(', ')}: ${list.length} cases; ${skippedLine(skippedCases(modules))}`);
  const notFromPackage = cases(['sprites'], ['resources']).filter((k) => k.name !== fromPackage.name)
    .map((k) => ({ name: k.name, why: 'only sprites-800x600@1 is drawn from the package' }));
  console.log(`sprites from its package: 1 case; ${skippedLine([...skippedCases(['sprites'], ['resources']), ...notFromPackage])}`);
  client = clientStats([...list.map((c) => c.name), fromPackage.name]);
}

const server = await serve(0);
const origin = `http://127.0.0.1:${server.address().port}`;
const profile = mkdtempSync(join(tmpdir(), 'vy-webb-chrome-'));
// WebGL 2 for the 3D pages (W3) from Chrome's own SwiftShader, in software:
// no GPU is used, and the picture is the same on every machine.
const chromeArgs = [
  '--headless=new', '--disable-gpu', '--enable-unsafe-swiftshader', '--no-first-run',
  '--no-default-browser-check', '--remote-debugging-port=0', `--user-data-dir=${profile}`, 'about:blank',
];
// Chrome's sandbox does not start as root (as in a container), nor always
// on a CI runner (Ubuntu 24.04 restricts the namespaces it uses). The pages
// are the prov's own, from 127.0.0.1.
if (process.getuid?.() === 0 || process.env.CI === 'true') chromeArgs.unshift('--no-sandbox');
// In a process group of its own, so that the cleanup can wait for every
// process Chrome started, not only the first.
const group = process.platform !== 'win32';
const chrome = spawn(chromePath, chromeArgs, { stdio: ['ignore', 'ignore', 'pipe'], detached: group });
let browserWs = null;
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
/** Wait until `done()` holds, at most `ms`: whether it holds. */
const until = async (done, ms) => {
  for (const end = Date.now() + ms; !done() && Date.now() < end;) await sleep(50);
  return done();
};
const exited = () => chrome.exitCode !== null || chrome.signalCode !== null;
/** Whether a process of Chrome's group is left (its first process, where there are no groups). */
const running = () => {
  if (!group) return !exited();
  try {
    process.kill(-chrome.pid, 0);
    return true;
  } catch (e) {
    return e.code === 'EPERM';
  }
};
const signal = (sig) => {
  try {
    if (group) process.kill(-chrome.pid, sig);
    else chrome.kill(sig);
  } catch {}
};
/**
 * Close Chrome and remove its profile (granskning 0128, fynd 4). First as
 * a user closes it, with Browser.close over its DevTools connection, so
 * that it ends its own processes; then wait for its first process and
 * every process of its group, and signal only those that do not end in
 * time. Its profile is removed after that, with retries. If it still
 * cannot be, that is said and the run's result stands: the exit code is
 * the tests' alone.
 */
const cleanup = async () => {
  if (browserWs && !exited()) {
    await new Promise((ok) => {
      const timer = setTimeout(ok, 5000);
      const done = () => { clearTimeout(timer); ok(); };
      try {
        const ws = new WebSocket(browserWs);
        ws.onopen = () => ws.send(JSON.stringify({ id: 1, method: 'Browser.close' }));
        ws.onmessage = done;
        ws.onclose = done;
        ws.onerror = done;
      } catch {
        done();
      }
    });
  }
  if (!(await until(exited, 10000))) signal('SIGTERM');
  if (!(await until(() => !running(), 10000))) {
    signal('SIGKILL');
    await until(() => !running(), 5000);
  }
  server.close();
  let left = null;
  for (let attempt = 1; attempt <= 10; attempt++) {
    try {
      rmSync(profile, { recursive: true, force: true });
      left = null;
      break;
    } catch (e) {
      left = e;
      await sleep(200 * attempt);
    }
  }
  if (left) {
    console.warn(`warning: Chrome's profile ${profile} is left (${left.code ?? left.message}); the result above stands`);
  }
};

try {
  browserWs = await new Promise((ok, fail) => {
    let err = '';
    const timer = setTimeout(() => fail(new Error(`Chrome did not start:\n${err}`)), 30000);
    chrome.stderr.on('data', (d) => {
      err += d;
      const m = err.match(/DevTools listening on (ws:\/\/\S+)/);
      if (m) { clearTimeout(timer); ok(m[1]); }
    });
  });
  const http = browserWs.replace(/^ws:\/\/([^/]+)\/.*$/, 'http://$1');
  const version = await (await fetch(`${http}/json/version`)).json();
  const target = (await (await fetch(`${http}/json/list`)).json()).find((t) => t.type === 'page');

  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((ok, fail) => { ws.onopen = ok; ws.onerror = fail; });
  let next = 1;
  const waiting = new Map();
  ws.onmessage = (m) => {
    const msg = JSON.parse(m.data);
    if (msg.id && waiting.has(msg.id)) {
      waiting.get(msg.id)(msg);
      waiting.delete(msg.id);
    }
  };
  const send = (method, params = {}) => new Promise((ok, fail) => {
    const id = next++;
    waiting.set(id, (msg) => (msg.error ? fail(new Error(msg.error.message)) : ok(msg.result)));
    ws.send(JSON.stringify({ id, method, params }));
  });
  const evaluate = async (expression) => {
    const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) {
      throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    }
    return r.result.value;
  };

  console.log(`${version.Browser}, headless`);
  // W2: the served viewer, first, on a site of its own (served.mjs).
  const servedFailed = await servedViewer({ send, evaluate });
  if (servedOnly) {
    console.log(servedFailed ? `W2 to W4: ${servedFailed} FAILED` : 'W2 to W4: all held');
    ws.close();
    await cleanup();
    process.exit(servedFailed ? 1 : 0);
  }

  await send('Page.navigate', { url: `${origin}/` });
  for (let i = 0; i < 100 && (await evaluate('typeof window.vyWebb')) !== 'object'; i++) {
    await new Promise((ok) => setTimeout(ok, 100));
  }

  // A first pass for V8 to tier the core's code up, as a page that has been
  // open a while has it; the numbers are from the second.
  for (const kase of list) await evaluate(`vyWebb.runCase(${JSON.stringify(kase)}, ${runs}).then(() => 0)`);
  const results = [];
  let failed = servedFailed ? 1 : 0;
  if (dump) mkdirSync(dump, { recursive: true });
  for (const kase of list) {
    const r = await evaluate(`vyWebb.runCase(${JSON.stringify(kase)}, ${runs})`);
    const pixels = Buffer.from(r.pixels, 'base64');
    const g = golden(kase.name);
    const diff = g.width === r.width && g.height === r.height ? differing(pixels, g) : r.width * r.height;
    const mine = summary(r.frames.map(Number));
    const theirs = client[kase.name];
    const fuelSame = theirs && mine.frames === theirs.frames && mine.costliest === theirs.costliest
      && mine.costliestFrame === theirs.costliestFrame && mine.last === theirs.last;
    const ok = fuelSame && r.canvasEqualsCore && diff <= 0.001 * r.width * r.height;
    if (!ok) failed++;
    if (dump) {
      writeFileSync(join(dump, `${kase.name}.dl`), Buffer.from(r.displayList, 'base64'));
      writeFileSync(join(dump, `${kase.name}.styles`), Buffer.from(r.styles, 'base64'));
      writeFileSync(join(dump, `${kase.name}.size`), `${r.width} ${r.height} ${kase.scale}\n`);
    }
    delete r.pixels;
    delete r.displayList;
    delete r.styles;
    results.push({ ...r, differing: diff, fuel: mine, fuelSameAsClient: !!fuelSame });
    console.log(
      `${kase.name.padEnd(28)} ${String(diff).padStart(4)} px differ  fuel ${fuelSame ? 'as the client' : 'DIFFERS'}`
      + `  draw ${r.firstRenderMs.toFixed(1)} ms first, ${r.renderMedianMs.toFixed(2)} ms warm`
      + `  rewrite ${r.load.rewrite.toFixed(1)} compile ${r.load.compile.toFixed(1)} ms${ok ? '' : '  FAIL'}`,
    );
  }

  const ops = await evaluate(`vyWebb.ops2000(${Math.max(runs, 100)})`);
  console.log(`ops-2000 (SPEC-13.2.1) at 1280x800: ${ops.firstMs.toFixed(1)} ms first, ${ops.medianMs.toFixed(2)} ms median, ${ops.bestMs.toFixed(2)} ms best`);

  // Frames in a row, as a page always runs since W1: its fuel counted and
  // its NaNs made canonical. What the rewrite as a whole costs, and the
  // NaN rewrite alone, is measured in docs/webb/W0.md; since granskning
  // 0125 the glue has no way to leave either out.
  const overhead = [];
  for (const name of ['text-800x600@1', 'dashboard-1280x800@1']) {
    const kase = list.find((c) => c.name === name);
    if (!kase) continue;
    const row = { case: name };
    row['fuel+nan'] = await evaluate(`vyWebb.frames(${JSON.stringify(kase)}, 300)`);
    overhead.push(row);
    console.log(`${name}: ms per frame ${row['fuel+nan'].msPerFrame.toFixed(3)}`);
  }

  // W1, "läsa hela paketet": each package read in Chrome as the client's
  // Fetcher read it (the core's text for a refusal, the reason for a
  // restriction), and the sprites case from the signed package: the golden
  // image and the client's fuel.
  // The glue reads each through fetch, to the client's cap plus one byte
  // (granskning 0128, fynd 1): the package with 50 MiB of padding comes in
  // one byte over the cap, not whole. The name and key id the core
  // reports are the package's, a key id with quotes in it too (fynd 2).
  const said = await evaluate(`vyWebb.packages(${JSON.stringify(packages.map((c) => ({ name: c.name, keyFile: c.keyFile })))})`);
  const wrong = said.filter((s) => {
    const c = packages.find((p) => p.name === s.name);
    const page = s.kind === 'restricted' ? { name: s.page, keyId: s.keyId } : null;
    const read = Math.min(c.bytes.length, MAX_PACKAGE_DOWNLOAD_BYTES + 1);
    return s.kind !== c.webView.kind || s.what !== c.webView.what
      || JSON.stringify(page) !== JSON.stringify(c.page) || s.bytes !== read;
  });
  const far = said.find((s) => s.name === 'padded-50-mib');
  if (wrong.length) failed++;
  const fromPkg = await evaluate(`vyWebb.runCase(${JSON.stringify(fromPackage)}, 3, 'valid')`);
  const pkgDiff = differing(Buffer.from(fromPkg.pixels, 'base64'), golden(fromPackage.name));
  const pkgMine = summary(fromPkg.frames.map(Number));
  const pkgTheirs = client[fromPackage.name];
  const pkgFuel = pkgTheirs && pkgMine.frames === pkgTheirs.frames && pkgMine.costliest === pkgTheirs.costliest
    && pkgMine.last === pkgTheirs.last;
  const pkgOk = pkgFuel && fromPkg.canvasEqualsCore && pkgDiff <= 0.001 * fromPkg.width * fromPkg.height
    && fromPkg.package?.restriction === 'not_confirmed';
  if (!pkgOk) failed++;
  console.log(
    `packages: ${said.length - wrong.length} of ${said.length} read as the client read them${wrong.length ? `  FAIL ${JSON.stringify(wrong)}` : ''} `
    + `(of padded-50-mib the glue read ${far?.bytes} bytes); `
    + `${fromPackage.name} from its package: ${pkgDiff} px differ, fuel ${pkgFuel ? 'as the client' : 'DIFFERS'}, begränsat läge: ${fromPkg.package?.reason}${pkgOk ? '' : '  FAIL'}`,
  );

  // W1 punkt 7: the page and the core run in a Worker. A page that loops
  // for ever, its frame held to a clock of 20 ms, and Arena's rewrite, its
  // load held to 50 ms, are both stopped by the clock, and the tab's main
  // thread runs all the while (it is never still for 50 ms).
  const forever = Buffer.from(page({ frame: [0x03, 0x40, 0x0c, 0x00, 0x0b] })).toString('base64');
  const guard = await evaluate(`vyWebb.watchdog(${JSON.stringify(forever)})`);
  const guarded = guard.loop.stopped && guard.rewrite.stopped && guard.loop.gapMs < 50
    && guard.rewrite.gapMs < 50 && guard.rewrite.rewriteMs > 50;
  if (!guarded) failed++;
  console.log(
    `watchdog: a page that loops for ever stopped after ${guard.loop.afterMs?.toFixed(0)} ms, the main thread's longest pause ${guard.loop.gapMs.toFixed(1)} ms; `
    + `Arena's load stopped after ${guard.rewrite.afterMs?.toFixed(0)} ms (the rewrite takes ${guard.rewrite.rewriteMs.toFixed(0)} ms), longest pause ${guard.rewrite.gapMs.toFixed(1)} ms${guarded ? '' : '  FAIL'}`,
  );

  // The first image of a page in a fresh navigation: fetching and
  // compiling the core, the page, its first frame, drawing.
  const first = [];
  for (const kase of ['hello-800x600@1', 'text-800x600@1', 'dashboard-1280x800@1'].map((n) => list.find((c) => c.name === n)).filter(Boolean)) {
    await send('Page.navigate', { url: `${origin}/?page=${kase.module}&w=${kase.width}&h=${kase.height}&scale=${kase.scale}` });
    let f = null;
    for (let i = 0; i < 200 && !f; i++) {
      await new Promise((ok) => setTimeout(ok, 50));
      f = await evaluate('window.vyFirst ?? null').catch(() => null);
    }
    first.push(f);
    if (f) {
      console.log(`first image of ${f.page}: ${f.sinceNavigationMs.toFixed(0)} ms after the navigation began; core ${f.coreMs.toFixed(0)} ms (compile ${f.coreCompileMs.toFixed(0)}), page ${f.pageMs.toFixed(1)}, draw ${f.drawMs.toFixed(1)}`);
    }
  }

  // The web view itself on a package: `?package=valid` reads the signed
  // package and the site's key file, and says why it is restricted.
  await send('Page.navigate', { url: `${origin}/?package=valid&w=800&h=600&scale=1` });
  let viewed = null;
  for (let i = 0; i < 200 && !viewed; i++) {
    await new Promise((ok) => setTimeout(ok, 50));
    viewed = await evaluate('window.vyFirst ?? null').catch(() => null);
  }
  const viewedOk = viewed?.package?.restriction === 'not_confirmed';
  if (!viewedOk) failed++;
  console.log(`first image of the package valid: ${viewed ? `${viewed.sinceNavigationMs.toFixed(0)} ms; ${viewed.package?.name}, begränsat läge: ${viewed.package?.reason}` : 'none'}${viewedOk ? '' : '  FAIL'}`);
  first.push(viewed);

  if (jsonOut) {
    writeFileSync(jsonOut, JSON.stringify({ browser: version.Browser, results, ops2000: ops, overhead, packages: said, watchdog: guard, first }, null, 2));
  }
  console.log(`${list.length + 5 - failed} of ${list.length + 5}: the cases with the golden image on the canvas and the client's fuel, the packages, the case from its package, the watchdog, the viewer on a package, and the served viewer (W2 and W3)`);
  ws.close();
  await cleanup();
  process.exit(failed ? 1 : 0);
} catch (e) {
  await cleanup();
  throw e;
}
