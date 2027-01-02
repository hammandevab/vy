// W2 end to end (SPEC-7.2.3, docs/webb/W2.md): a site published as tools/publish_site.sh
// publishes it, served by vy-serve, opened in Chrome at /webb/<page>. Run by
// browser.mjs, with its Chrome; `node browser.mjs --served` runs this alone.
//
// What it shows:
// - vy-serve answers /webb/<page> as the plan says: the viewer's page with
//   its headers for a page the web view runs, why VyberWeb is needed for
//   one that asks for the network or draws with the 3D layer, 404 for a
//   name the site does not publish, and the link only where the viewer
//   runs the page;
// - Hopp, from its signed package through the served viewer, draws the
//   golden image of hopp-1280x800@1 on the canvas, the same with
//   `?package=chat` in the address, and a key press starts its run;
// - a key, the modifier keys, a click and the wheel reach a page as the
//   client gives them, Tab moves no key to the page and keeps the keyboard
//   on the canvas;
// - the page's CSP stops a connection to another site, an inline script,
//   eval and a Worker from anything but the viewer's own file;
// - W3 (docs/webb/W3.md): Hopp 3D runs, its canvas drawn in the Worker
//   with WebGL 2 by the window's GPU path, and its two photos, F and N, are
//   the 3D layer's facit (the_3d_layer_draws_the_facit for the web view),
//   within FACIT_LIMIT, under the limit the facit holds a GPU to; the same
//   photo without its figure is not. Chrome draws WebGL 2 here with its
//   own SwiftShader, in software, the same on every machine;
// - W3, steps 2 and 3 (SPEC-7.2.4, SPEC-7.2.5): on a test page that asks
//   for the mouse lock on a key and plays a sound on a press, no sound
//   output before a press, then the core's mix played by Web Audio and the
//   row's button; the browser's Pointer Lock given on the page's request,
//   the row saying Escape lets go, the movement as POINTER_DELTA, a key
//   with Ctrl the page's under the lock but Ctrl+M, which silences the page
//   as the button does; and Escape letting go without reaching the page;
// - W4, stage B (docs/webb/W4.md, SPEC-7.2.3, SPEC-7.2.6): a test page
//   reaches its own rooms on the site and no other path or origin, and the
//   browser makes no request for those; and Arena, published for this site
//   with its room module, opens at /webb/arena, goes into a room as a guest
//   on Enter, and is played for a moment, with its load and frame times
//   written out.

import { readFileSync, existsSync, readdirSync, statSync, mkdtempSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { randomBytes } from 'node:crypto';
import {
  servedSite, startServe, eventPage, eventBars, randomPage, randomBars, keptPage, keptBars, golden, differing, root,
  decodePng, facit, lookDiffers, withoutFigure, FIGURE, SOUND_LOUD, soundsAsLoud, freePort, roomWasm, netPage, netBars,
  vyId, approveAsVyberWeb, latePage, lateBars,
} from './common.mjs';

/** The row above the canvas, in CSS pixels (web/webb.css). */
const BAR = 44;

/**
 * The share of a photo's pixels that may differ from the facit by more
 * than 16 of 255 here (granskning 0143, fynd 2). A GPU may differ in
 * 0.5 % (SPEC-11.3.3, koncept3d_tests.rs), but SwiftShader draws the same
 * every time: 0.226 % and 0.215 %. The figure alone is 0.255 % of Hopp's
 * frame by this measure, so SwiftShader's photo without it is over 0.4 %:
 * at 0.5 % it could pass, at 0.3 % it does not, and the test shows it.
 */
const FACIT_LIMIT = 0.003;

export async function servedViewer({ send, evaluate }) {
  let failed = 0;
  const check = (ok, what) => {
    if (!ok) failed++;
    console.log(`  ${ok ? 'ok    ' : 'FAILED'} ${what}`);
  };
  const hello = JSON.parse(readFileSync(join(root, 'conformance/manifests/hello.json'), 'utf8'));
  // W4, stage B: the site is published for the address it is served at, as
  // tools/publish_site.sh publishes it for its own, so that Arena finds
  // its rooms there; and a page that asks its server for its own rooms
  // and for what it may not reach.
  const port = await freePort();
  const here = `http://127.0.0.1:${port}`;
  const reaches = [
    `${here}/_vy/room/rum/join`, `${here}/_vy/room/arena/join`, `${here}/_vy/id/nonce`,
    `${here}/_vy/room/rum/../../id/nonce`, `${here}/_vy/room/rum/join?x=1`, `${here}/_vy/room/rum/%6aoin`,
    'https://example.com/_vy/room/rum/join', `http://localhost:${port}/_vy/room/rum/join`, `${here}/hopp`,
  ];
  const site = servedSite(['hopp', 'document', 'chat', 'hopp3d', 'arena'], [{
    name: 'tangenter',
    draft: { ...hello, name: 'Tangenter', summary: 'W2: visar den senaste händelsen som streck.', memory_max: 2 },
    wasm: eventPage(),
  }, {
    name: 'slump',
    draft: { ...hello, name: 'Slump', summary: 'W2: ritar fyra slumpade byte som streck.', memory_max: 2 },
    wasm: randomPage(),
  }, {
    name: 'las',
    draft: {
      // 80 wide letters, the most a name has (SPEC-8.1.1): the row's words
      // about the lock must stay whole beside it (granskning 0144, fynd 2).
      ...hello, abi: '1.3', name: `Lås och ljud ${'W'.repeat(67)}`, memory_max: 2,
      summary: 'W3: ber om låst mus vid en tangent och spelar ett ljud vid ett tryck, och visar den senaste händelsen som streck.',
    },
    wasm: eventPage({ lockOnKey: true, soundOnKey: true }),
  }, {
    // W6: a page of the first ABI with a gamepad, that asks for the lock when it is pressed.
    name: 'tumme',
    draft: {
      ...hello, abi: '1.9', name: 'Tumme', memory_max: 2,
      summary: 'W6: ber om låst mus vid ett tryck, och visar den senaste händelsen som streck.',
    },
    wasm: eventPage({ lockOnPress: true }),
  }, {
    // The same, with things of its own to press beside the buttons (SPEC-7.2.10).
    name: 'tryck',
    draft: {
      ...hello, abi: '1.9', name: 'Tryck', memory_max: 2, touch: { buttons: { A: 'Hoppa' }, taps: true },
      summary: 'W6: ber om låst mus vid ett tryck, och får veta var ett finger trycker.',
    },
    wasm: eventPage({ lockOnPress: true }),
  }, {
    // Granskning 0204: the same, and pressed under the lock it asks who the user is.
    name: 'fingrar',
    draft: {
      ...hello, abi: '1.9', name: 'Fingrar', memory_max: 2, capabilities: { net: { origins: [here] }, identity: {} },
      summary: 'W6: ber om låst mus vid ett tryck, och under låset om vem användaren är.',
    },
    wasm: eventPage({ lockOnPress: true, idSign: true }),
  }, {
    name: 'rum',
    draft: {
      ...hello, name: 'Rum', memory_max: 2, capabilities: { net: { origins: [here] }, ime: {} },
      summary: 'W4: frågar sin server efter sina rum och efter det den inte får nå, och visar svaren som streck.',
    },
    wasm: netPage(reaches),
  }, {
    // Granskning 0145, fynd 1: a page in a directory and a name that is
    // not ASCII open as they did before stage B. The one in a directory
    // asks for its rooms, and runs without them: its name is no single
    // segment (SPEC-7.2.6).
    name: 'docs/intro',
    draft: {
      ...hello, name: 'Intro', memory_max: 2, capabilities: { net: { origins: [here] }, ime: {} },
      summary: '0145: en sida i en katalog, som ber om sina rum.',
    },
    wasm: netPage([`${here}/_vy/room/docs/intro/join`]),
  }, {
    name: 'kåk',
    draft: { ...hello, name: 'Kåk', summary: '0145: ett namn som inte är ASCII.', memory_max: 2 },
    wasm: eventPage(),
  }, {
    // W4, step C: a page that asks who the user is on the key I, and for
    // the mouse lock on any other key; with its own origin under `net`, as
    // `identity` in the web view needs.
    name: 'konto',
    draft: {
      ...hello, abi: '1.4', name: 'Konto', memory_max: 2, capabilities: { net: { origins: [here] }, identity: {} },
      summary: 'W4 C: frågar vem användaren är på tangenten I, och visar svaren som streck.',
    },
    wasm: eventPage({ lockOnKey: true, idSign: true }),
  }, {
    // W5: a page that counts its keys and remembers them (SPEC-7.2.8).
    name: 'minns',
    draft: {
      ...hello, name: 'Minns', memory_max: 2, capabilities: { storage: { quota_kb: 1 } },
      summary: 'W5: räknar tangenter och minns dem till nästa besök.',
    },
    wasm: keptPage(),
  },
  // SPEC-7.3.3: a page two of whose three files come while it runs.
  latePage('sent', new Uint8Array(3000).fill(1))], { origin: here, rooms: { arena: roomWasm('arena') } });
  // W4, step C: the site is its own ID service, signing as the name it is
  // reached by here, with a web issuer key made for this run only.
  const idDir = mkdtempSync(join(tmpdir(), 'vy-webb-id-'));
  const idHost = `127.0.0.1:${port}`;
  const serve = await startServe(site, port, { idDir, webbKey: randomBytes(32).toString('hex'), hostName: idHost });
  const { origin } = serve;
  try {
    console.log(`W2 and W3, the served viewer: vy-serve at ${origin}`);
    const started = serve.said().match(/web view (\w+) under \/webb\/: (.*)/);
    check(started?.[2] === 'arena, docs/intro, document, fingrar, hopp, hopp3d, konto, kåk, las, minns, rum, sent, slump, tangenter, tryck, tumme',
      `vy-serve runs the web view for ${started?.[2]} (not chat: another site on the network; the 3D pages since W3; Arena and Rum, their own rooms, since W4)`);

    // ---- what vy-serve answers ------------------------------------------------
    const get = (path) => fetch(`${origin}${path}`, { headers: { Accept: 'text/html' }, redirect: 'manual' });
    const hopp = await get('/webb/hopp');
    const hoppHtml = await hopp.text();
    const csp = hopp.headers.get('content-security-policy') ?? '';
    check(hopp.status === 200 && csp.includes("script-src 'self' 'wasm-unsafe-eval'")
      && csp.includes("connect-src 'self'") && csp.includes("require-trusted-types-for 'script'")
      && hopp.headers.get('x-content-type-options') === 'nosniff'
      && hopp.headers.get('cross-origin-opener-policy') === 'same-origin',
    `/webb/hopp: ${hopp.status}, ${csp}`);
    const asset = hoppHtml.match(/src="(\/webb\/assets\/[0-9a-f]{16}\/)viewer\.mjs"/)?.[1];
    const core = asset && await fetch(`${origin}${asset}vy-webb.wasm`);
    check(core?.status === 200 && core.headers.get('content-type') === 'application/wasm'
      && core.headers.get('cache-control')?.includes('immutable')
      && core.headers.get('cross-origin-resource-policy') === 'same-origin',
    `the core at ${asset}vy-webb.wasm: ${core?.status}, ${core?.headers.get('cache-control')}`);
    const same = await (await get('/webb/hopp?package=chat&page=tangenter')).text();
    check(same === hoppHtml, '/webb/hopp?package=chat&page=tangenter is /webb/hopp');
    for (const [page, why] of [['chat', 'nätet']]) {
      const r = await get(`/webb/${page}`);
      const html = await r.text();
      check(r.status === 200 && html.includes('Den här sidan behöver VyberWeb') && html.includes(why)
        && !html.includes('<script'), `/webb/${page}: needs VyberWeb (${why}), no script`);
    }
    const missing = await Promise.all(['/webb/nope', '/webb//evil.example/x', '/webb/..%2fhopp', `${asset}index.html`]
      .map(async (p) => [p, (await get(p)).status]));
    check(missing.every(([, s]) => s === 404), `404: ${missing.map(([p, s]) => `${p} ${s}`).join(', ')}`);
    const front = await (await get('/')).text();
    const link = (p) => `<a href="/webb/${p}">Öppna i webbläsaren</a>`;
    check(front.includes(link('hopp')) && front.includes(link('document')) && !front.includes(link('chat'))
      && front.includes(link('hopp3d')), 'the front page links to the web view for the pages it runs, and only those');

    // ---- Hopp in Chrome -----------------------------------------------------------
    await send('Emulation.setDeviceMetricsOverride', { width: 800, height: 600 + BAR, deviceScaleFactor: 1, mobile: false });
    await send('Emulation.setFocusEmulationEnabled', { enabled: true });
    const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
    const state = () => evaluate(`({ state: document.body?.dataset.state ?? null,
      frames: Number(document.getElementById('vy')?.dataset.frames ?? 0),
      status: document.getElementById('vy-status')?.textContent ?? '',
      focused: document.activeElement?.id ?? null })`).catch(() => ({ state: null, frames: 0 }));
    const until = async (f, ms = 20000) => {
      let s = null;
      for (const end = Date.now() + ms; Date.now() < end; await sleep(50)) {
        s = await state();
        if (f(s)) return s;
      }
      return s;
    };
    const open = async (path) => {
      await send('Page.navigate', { url: `${origin}${path}` });
      await sleep(100);
      return until((s) => s.state === 'running' && s.frames >= 1 || s.state === 'failed' || s.state === 'stopped');
    };
    const canvas = async () => {
      const r = await evaluate(`(() => {
        const c = document.getElementById('vy');
        const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
        let s = '';
        for (let i = 0; i < d.length; i += 0x8000) s += String.fromCharCode.apply(null, d.subarray(i, i + 0x8000));
        return { w: c.width, h: c.height, px: btoa(s) };
      })()`);
      return { ...r, px: Buffer.from(r.px, 'base64') };
    };
    /** Wait until the page has drawn a frame past `frames`, and a little more. */
    const after = async (frames) => {
      await until((s) => s.frames > frames, 5000);
      await sleep(150);
      return state();
    };

    // As large as its photo with `storage` (the web view keeps it, SPEC-7.2.8).
    await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800 + BAR, deviceScaleFactor: 1, mobile: false });
    const g = golden('hopp-1280x800@1');
    const databases = () => evaluate('indexedDB.databases().then((all) => all.map((d) => d.name).join())');
    let before5 = null;
    for (const path of ['/webb/hopp', '/webb/hopp?package=chat']) {
      const s = await open(path);
      before5 ??= await databases();
      const c = await canvas();
      const diff = c.w === g.width && c.h === g.height ? differing(c.px, g) : c.w * c.h;
      check(s.state === 'running' && diff <= 0.001 * c.w * c.h,
        `${path}: ${s.status} ${c.w}x${c.h}, ${diff} pixels differ from hopp-1280x800@1, keyboard on ${s.focused}`);
    }
    // The core came gzipped (granskning 0133, fynd 5), and the line for a
    // script that never starts is not shown.
    const core2 = await evaluate(`(() => {
      const e = performance.getEntriesByType('resource').find((r) => r.name.endsWith('/vy-webb.wasm'));
      const stuck = getComputedStyle(document.querySelector('.stuck')).display;
      return e ? { encoded: e.encodedBodySize, decoded: e.decodedBodySize, stuck } : { stuck };
    })()`);
    check(core2.encoded > 0 && core2.encoded < 0.6 * core2.decoded && core2.stuck === 'none',
      `the core came as ${core2.encoded} bytes for ${core2.decoded}; the line for a script that never starts: ${core2.stuck}`);
    // Space starts the run, as in the client.
    const before = await state();
    const key = async (code, key, vk, type, modifiers = 0) => send('Input.dispatchKeyEvent', {
      type, code, key, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk, modifiers,
    });
    await key('Space', ' ', 32, 'rawKeyDown');
    await key('Space', ' ', 32, 'keyUp');
    await sleep(500);
    const ran = await after(before.frames);
    const c = await canvas();
    const moved = differing(c.px, g);
    check(ran.frames > before.frames + 3 && moved > 0.05 * c.w * c.h,
      `Space reached Hopp: ${ran.frames - before.frames} frames since, ${moved} pixels from the title`);
    // SPEC-7.3.1, SPEC-7.3.3: a page comes as its manifest and its files by
    // hash, those its manifest says may wait while it runs. A second visit
    // asks the site for none of the files, and one after a new version for
    // the one file that changed.
    const inParts = async (what, asked) => {
      const s = await open('/webb/sent');
      let bars = '';
      for (const end = Date.now() + 10000; bars !== '1111' && Date.now() < end; await sleep(50)) {
        const c = await canvas();
        bars = lateBars(c.px, c.w);
      }
      const parts = JSON.parse(await evaluate(`JSON.stringify(performance.getEntriesByType('resource')
        .filter((r) => r.name.includes('/_vy/')).map((r) => [r.decodedBodySize, r.transferSize > 0]))`));
      const from = parts.filter(([, net]) => net).map(([size]) => size);
      check(s.state === 'running' && bars === '1111' && parts.length === 4 && from.length === asked,
        `/webb/sent ${what}: ${s.status} the files here ${bars}, ${parts.length} parts, ${from.length} of them from the site (${from.join(', ')} bytes)`);
    };
    await inParts('for the first time', 4);
    await inParts('again', 0);
    site.publish(latePage('sent', new Uint8Array(3000).fill(2)));
    await inParts('in a new version', 1);
    await open('/webb/hopp');
    // How fast it runs here, for the log: frames drawn in 2 s with the
    // right arrow held (no check; the machines differ).
    await key('ArrowRight', 'ArrowRight', 39, 'rawKeyDown');
    const f0 = (await state()).frames;
    const t0 = Date.now();
    await sleep(2000);
    const f1 = (await state()).frames;
    await key('ArrowRight', 'ArrowRight', 39, 'keyUp');
    console.log(`  info   Hopp running at 1280x800 in this Chrome: ${((f1 - f0) * 1000 / (Date.now() - t0)).toFixed(0)} frames a second`);

    await send('Emulation.setDeviceMetricsOverride', { width: 800, height: 600 + BAR, deviceScaleFactor: 1, mobile: false });

    // ---- every kind of input on the event page -------------------------------------
    await open('/webb/tangenter');
    const bars = async () => eventBars((await canvas()).px, 800);
    const step = async (what, f, want) => {
      const s0 = await state();
      await f();
      if (want !== null) await after(s0.frames);
      else await sleep(300);
      const got = await bars();
      const s = await state();
      const ok = want === null ? true : want.every((v, i) => v === null || v === got[i]);
      return { ok, got, s, what };
    };
    const results = [];
    results.push(await step('KeyA down', () => key('KeyA', 'a', 65, 'rawKeyDown'), [4, 5, 0, 0]));
    results.push(await step('KeyA up', () => key('KeyA', 'a', 65, 'keyUp'), [4, 6, 0, 0]));
    results.push(await step('Shift+KeyB', () => key('KeyB', 'B', 66, 'rawKeyDown', 8), [5, 5, 1, 0]));
    results.push(await step('Escape', () => key('Escape', 'Escape', 27, 'rawKeyDown'), [41, 5, 0, 0]));
    results.push(await step('ArrowUp', () => key('ArrowUp', 'ArrowUp', 38, 'rawKeyDown'), [82, 5, 0, 0]));
    const press = (type, button, x, y, extra = {}) => send('Input.dispatchMouseEvent', {
      type, x, y: y + BAR, button, buttons: type === 'mousePressed' ? (button === 'left' ? 1 : 2) : 0,
      clickCount: 1, ...extra,
    });
    // A click at 3, 2 in the canvas: x × 100 in a; y × 100 in b is wider
    // than the canvas, and not read.
    results.push(await step('left button down at 3, 2', () => press('mousePressed', 'left', 3, 2), [300, 2, null, 1]));
    results.push(await step('left button up', () => press('mouseReleased', 'left', 3, 2), [300, 3, null, 1]));
    results.push(await step('right button down', () => press('mousePressed', 'right', 3, 2), [300, 2, null, 2]));
    results.push(await step('wheel', () => press('mouseWheel', 'none', 3, 2, { deltaX: 0, deltaY: 2 }), [0, 4, null, 0]));
    for (const r of results) check(r.ok, `${r.what}: the page got [a, kind, b, c] = [${r.got.join(', ')}]`);
    // Tab is the host's (SPEC-10.3.1): the page is not given it, and the
    // keyboard stays on the canvas (F6 and Ctrl+L are the way out).
    const tabbed = await step('Tab', async () => {
      await key('Tab', 'Tab', 9, 'rawKeyDown');
      await key('Tab', 'Tab', 9, 'keyUp');
    }, null);
    const last = results.at(-1).got;
    check(tabbed.got.join() === last.join() && tabbed.s.focused === 'vy',
      `Tab: the page still shows [${tabbed.got.join(', ')}], the keyboard is on ${tabbed.s.focused}`);
    // The way out and the browser's tools are the browser's, as the
    // client keeps its own shortcuts (granskning 0133, fynd 3): F6,
    // Ctrl+L, Cmd+L and F12 reach no page, pressed or let go. CDP's
    // modifiers: Ctrl 2, Meta 4.
    const kept = await step('F6, Ctrl+L, Cmd+L, F12', async () => {
      for (const [code, name, vk, m] of [['F6', 'F6', 117, 0], ['KeyL', 'l', 76, 2], ['KeyL', 'l', 76, 4], ['F12', 'F12', 123, 0]]) {
        await key(code, name, vk, 'rawKeyDown', m);
        await key(code, name, vk, 'keyUp', m);
      }
    }, null);
    const exit = await evaluate("document.getElementById('vy-exit').textContent");
    check(kept.got.join() === last.join() && exit === 'F6 eller Ctrl+L tar dig ut ur sidan',
      `F6, Ctrl+L, Cmd+L and F12: the page still shows [${kept.got.join(', ')}]; the row says "${exit}"`);

    // ---- random, from the browser's CSPRNG ----------------------------------------
    // Two visits of the same page draw different bytes (granskning 0133,
    // fynd 1, SPEC-5.2.11).
    const drawn = [];
    for (let visit = 0; visit < 2; visit++) {
      await open('/webb/slump');
      drawn.push(randomBars((await canvas()).px, 800));
    }
    check(drawn[0] !== drawn[1] && drawn.every((d) => d !== '0,0,0,0'),
      `two visits of a page drew ${drawn.join(' and ')} from random`);
    await open('/webb/tangenter');

    // ---- what a page keeps in the browser (W5, SPEC-7.2.8) --------------------------
    // Three keys are counted, and the next visit starts with them: also
    // when the tab is left at once, and when the page stops (granskning
    // 0189, fynd 1 and 2). A browser that does not take it is told of
    // in the row, and what was not kept is kept when it does (fynd 3).
    const tap = async (code, k, vk, times = 1) => {
      for (let i = 0; i < times; i++) {
        await key(code, k, vk, 'rawKeyDown');
        await key(code, k, vk, 'keyUp');
      }
    };
    const counts = async () => keptBars((await canvas()).px, 800);
    const row = () => evaluate("document.getElementById('vy-status').textContent");
    await open('/webb/minns');
    const visit1 = await counts();
    // The first key makes the database, and the tab goes on at once: the
    // page put aside must not hold it (its Worker ends with it). That one
    // key may be lost, for making the database takes a while.
    await tap('KeyA', 'a', 65);
    await open('/webb/tangenter');
    await open('/webb/minns');
    const visit0 = await counts();
    await tap('KeyA', 'a', 65, 3);
    await sleep(100);
    const counted = await counts();
    await open('/webb/minns');
    const visit2 = await counts();
    const after5 = await databases();
    check(!before5.includes('vy-webb-lager') && after5.includes('vy-webb-lager'),
      `the browser's databases before a page had kept anything: "${before5}", after: "${after5}"`);
    check(visit1[0] === 0 && visit1[1] === -20 && (visit0[0] === 0 || visit0[0] === 1),
      `a page's storage: first visit [${visit1}], and after a key and another page at once [${visit0}]`);
    check(counted[0] === visit0[0] + 3 && counted[2] === 0 && visit2[1] === 4 && visit2[0] === counted[0],
      `three keys more [${counted}], and the next visit [${visit2}]`);
    const keepsRow = await row();
    check(keepsRow === 'Webbvisningens läge: sidan sparar i den här webbläsaren.', `the row says "${keepsRow}"`);
    // Ten times two keys and the tab on its way at once: the second key
    // waits for its second to pass, and is written as the tab leaves.
    let one = visit2;
    let lost = 0;
    for (let i = 0; i < 10; i++) {
      const had = one[0];
      await tap('KeyA', 'a', 65, 2);
      await open('/webb/minns');
      one = await counts();
      lost += had + 2 - one[0];
    }
    check(lost === 0, `ten times two keys and the tab reloaded at once: ${lost} of 20 keys were lost`);
    // Back to a page the browser put aside: it runs, with what it kept.
    await open('/webb/tangenter');
    await evaluate('history.back()');
    await sleep(1500);
    const back = await until((s) => s.state === 'running' && s.frames >= 1, 10000);
    const backed = await counts();
    check(back.state === 'running' && backed[0] === one[0], `back to the page: ${back.state}, ${backed[0]} of ${one[0]}`);
    await tap('KeyA', 'a', 65, 3);
    await tap('KeyX', 'x', 88);
    const stopped5 = await until((s) => s.state === 'stopped', 5000);
    await open('/webb/minns');
    const stopped6 = await counts();
    check(stopped5.state === 'stopped' && stopped6[0] === one[0] + 3, `a page that stopped had ${one[0] + 3}, and the next visit has ${stopped6[0]}`);
    // The database is made a newer one that the Worker cannot open, as a
    // full disk or a broken database would refuse it, and then taken away.
    const swap = (version) => evaluate(`new Promise((done, fail) => {
      const d = indexedDB.deleteDatabase('vy-webb-lager');
      d.onerror = () => fail(d.error);
      d.onsuccess = () => {
        if (!${version}) { done(true); return; }
        const r = indexedDB.open('vy-webb-lager', ${version});
        r.onerror = () => fail(r.error);
        r.onsuccess = () => { r.result.close(); done(true); };
      };
    })`);
    await swap(2);
    await tap('KeyA', 'a', 65);
    let full = '';
    for (let i = 0; i < 30 && !full.includes('kan inte'); i++) { await sleep(100); full = await row(); }
    await swap(0);
    let room = '';
    for (let i = 0; i < 80 && !room.includes('sparar i'); i++) { await sleep(100); room = await row(); }
    await open('/webb/minns');
    const again5 = await counts();
    check(full === 'Webbvisningens läge: sidan kan inte spara, webbläsaren tar inte emot det.' && room === keepsRow && again5[0] === stopped6[0] + 1,
      `refused by the browser: "${full}"; when it takes it again: "${room}", and the next visit has ${again5[0]} of ${stopped6[0] + 1}`);
    await open('/webb/tangenter');

    // ---- without scripts: the page says what to do after 8 s ------------------------
    await send('Emulation.setScriptExecutionDisabled', { value: true });
    await send('Page.navigate', { url: `${origin}/webb/hopp` });
    await sleep(1000);
    const early = await evaluate("getComputedStyle(document.querySelector('.stuck')).visibility");
    await sleep(8500);
    const late = await evaluate(`({ v: getComputedStyle(document.querySelector('.stuck')).visibility,
      state: document.body.dataset.state, link: document.querySelector('.stuck a')?.getAttribute('href') })`);
    await send('Emulation.setScriptExecutionDisabled', { value: false });
    check(early === 'hidden' && late.v === 'visible' && late.state === 'loading' && late.link === '/hopp',
      `without scripts the line is ${early} at 1 s and ${late.v} at 9.5 s, linking ${late.link}`);
    await open('/webb/tangenter');

    // ---- the page's CSP ---------------------------------------------------------------
    // DevTools may eval in any page unless told not to.
    const strict = async (expression) => {
      const r = await send('Runtime.evaluate', {
        expression, awaitPromise: true, returnByValue: true, allowUnsafeEvalBlockedByCSP: false,
      });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
      return r.result.value;
    };
    const csps = await strict(`(async () => {
      const seen = [];
      document.addEventListener('securitypolicyviolation', (e) => seen.push(e.effectiveDirective));
      const out = {};
      out.fetch = await fetch('https://example.com/').then(() => 'fetched', (e) => e.name);
      try { const s = document.createElement('script'); s.textContent = 'window.inline = 1'; document.body.append(s); out.inline = 'appended'; }
      catch (e) { out.inline = e.name; }
      try { out.eval = String(eval('1 + 1')); } catch (e) { out.eval = e.name; }
      try { new Worker('data:text/javascript,1'); out.worker = 'started'; } catch (e) { out.worker = e.name; }
      await new Promise((ok) => setTimeout(ok, 200));
      out.ranInline = window.inline === 1;
      out.violations = seen;
      return out;
    })()`);
    check(csps.fetch === 'TypeError' && csps.inline === 'TypeError' && csps.eval !== '2'
      && csps.worker === 'TypeError' && !csps.ranInline,
    `the CSP stops another site, an inline script, eval and a foreign Worker: ${JSON.stringify(csps)}`);

    // ---- W3, steps 2 and 3: the mouse lock and sound ------------------------------------
    // The page's name is 80 wide letters, the most a manifest has (SPEC-8.1.1),
    // so that the row's words about the lock are tried against it.
    await open('/webb/las');
    // These look at the row above a page in its window (SPEC-7.2.15 has its own test below).
    await evaluate("localStorage.setItem('vy-window:las', '1')");
    await open('/webb/las');
    const lockState = () => evaluate(`(() => {
      const c = document.getElementById('vy');
      const b = document.getElementById('vy-sound');
      return { audio: c.dataset.audio ?? null, queued: Number(c.dataset.audioFrames ?? 0),
        live: Number(c.dataset.audioQueued ?? 0), peak: Number(c.dataset.audioPeak ?? -1),
        button: b && !b.hidden ? b.textContent : null, locked: document.pointerLockElement === c,
        row: document.getElementById('vy-status').textContent, refused: c.dataset.lockRefused ?? null,
        raw: c.dataset.lockRaw ?? null };
    })()`);
    /**
     * Whether the row's words are on the screen whole (granskning 0144,
     * fynd 2): the row is shown, its text is not cut across or down, and
     * the text lies inside the row and the window.
     */
    const rowShown = () => evaluate(`(() => {
      const s = document.getElementById('vy-status');
      const bar = s.parentElement.getBoundingClientRect();
      const box = s.getBoundingClientRect();
      const range = document.createRange();
      range.selectNodeContents(s);
      const text = range.getBoundingClientRect();
      // The glyphs may stand a pixel over the line's box, not out of the row.
      const across = text.left >= box.left - 0.5 && text.right <= box.right + 0.5;
      const within = text.left >= bar.left - 0.5 && text.right <= bar.right + 0.5 && text.top >= bar.top - 0.5
        && text.bottom <= bar.bottom + 0.5;
      return { text: s.textContent, width: Math.round(text.width), shown: getComputedStyle(s).display !== 'none' && box.width > 0,
        whole: s.scrollWidth <= s.clientWidth + 1 && s.scrollHeight <= s.clientHeight + 1,
        inside: across && within && text.right <= innerWidth + 0.5 };
    })()`);
    /** Whether leaving the page now is asked about first (a beforeunload that is cancelled). */
    const asksToLeave = () => evaluate(`(() => {
      const e = new Event('beforeunload', { cancelable: true });
      window.dispatchEvent(e);
      return e.defaultPrevented;
    })()`);
    const lockBars = async () => {
      const c = await canvas();
      return eventBars(c.px, c.w);
    };
    const quiet = await lockState();
    check(quiet.audio === null && quiet.queued === 0 && quiet.button === null,
      `before a press: no sound output (${quiet.audio}), nothing queued, no mark`);
    // A click is a press: the page plays its sound, and the browser's
    // output starts in the click (SPEC-F.2.5).
    await press('mousePressed', 'left', 100, 100);
    await press('mouseReleased', 'left', 100, 100);
    await sleep(600);
    const heard = await lockState();
    const leaveUnlocked = await asksToLeave();
    const played = (await lockBars())[5];
    check(played === 60 && heard.audio === 'running' && heard.queued > 0 && soundsAsLoud(heard.peak)
      && heard.button === 'Sidan hörs: tysta',
    `a click: snd_play gave ${played - 60}; the output ${heard.audio}, ${heard.queued} frames queued, the loudest ${heard.peak} (the window's mix gives ${SOUND_LOUD / 2}); the row: "${heard.button}"`);
    // The viewer's own check (granskning 0144, fynd 5): in a document
    // without the focus it does not ask the browser, and the page gets
    // POINTER_LOCK 0, 3, though the core let the page ask.
    await evaluate('document.hasFocus = () => false');
    await key('KeyA', 'a', 65, 'rawKeyDown');
    await key('KeyA', 'a', 65, 'keyUp');
    await sleep(400);
    const unfocused = await lockState();
    const unfocusedLock = (await lockBars())[6];
    await evaluate('delete document.hasFocus');
    check(!unfocused.locked && unfocused.refused === '3' && unfocusedLock === 4,
      `without the focus: the canvas has the pointer ${unfocused.locked}, the page's last POINTER_LOCK a × 10 + b + 1 = ${unfocusedLock}, not 4`);
    // A key: the page asks for the lock, and the browser gives it after the
    // viewer's check. The page keeps its last POINTER_LOCK on its seventh
    // bar, so the key's release can come before or after it (fynd 1).
    await key('KeyA', 'a', 65, 'rawKeyDown');
    await key('KeyA', 'a', 65, 'keyUp');
    await sleep(500);
    const locked = await lockState();
    const leaveLocked = await asksToLeave();
    let lastLock = (await lockBars())[6];
    check(locked.locked && locked.row === 'Musen är låst. Escape släpper den.' && lastLock === 11,
      `a key: the canvas has the pointer ${locked.locked}, the page's last POINTER_LOCK a × 10 + b + 1 = ${lastLock}, the row: "${locked.row}"`);
    console.log(`  info   the lock's movement: ${locked.raw === '1' ? 'unadjusted (the mouse\'s own)' : locked.raw === '0' ? 'the browser\'s, with the system\'s acceleration (no unadjustedMovement here)' : 'not said'}`);
    // The row's words about the lock are whole beside a name of 80 wide
    // letters, at 800 pixels and at 480 (fynd 2).
    for (const width of [800, 480]) {
      await send('Emulation.setDeviceMetricsOverride', { width, height: 600 + BAR, deviceScaleFactor: 1, mobile: false });
      await sleep(300);
      const row = await rowShown();
      const still = (await lockState()).locked;
      check(still && row.shown && row.whole && row.inside && row.text === 'Musen är låst. Escape släpper den.',
        `at ${width} pixels, locked ${still}: the row "${row.text}" is ${row.width} pixels of text, whole ${row.whole}, inside the row and the window ${row.inside}`);
    }
    await send('Emulation.setDeviceMetricsOverride', { width: 800, height: 600 + BAR, deviceScaleFactor: 1, mobile: false });
    await sleep(300);
    // The locked mouse's movement, 3 CSS pixels to the right.
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 103, y: 100 + BAR });
    await sleep(300);
    let [la, lkind, lb] = await lockBars();
    check(lkind === 12 && la === 300 && lb === 0, `moved 3 pixels: POINTER_DELTA a ${la} b ${lb} (kind ${lkind}), not 300 and 0`);
    // Under the lock Ctrl+L is the page's; Ctrl+M is not, and silences the
    // page as the row's button does.
    await key('KeyL', 'l', 76, 'rawKeyDown', 2);
    await key('KeyL', 'l', 76, 'keyUp', 2);
    await sleep(300);
    const ctrlL = await lockBars();
    await evaluate("document.getElementById('vy-sound').click()");
    await sleep(200);
    const muted = await lockState();
    await sleep(300);
    const stillMuted = await lockState();
    await key('KeyM', 'm', 77, 'rawKeyDown', 2);
    await key('KeyM', 'm', 77, 'keyUp', 2);
    await sleep(300);
    const unmuted = await lockState();
    const afterM = await lockBars();
    check(ctrlL[1] === 6 && ctrlL[0] === 15 && ctrlL[2] === 2 && afterM.slice(0, 3).join() === ctrlL.slice(0, 3).join() && muted.locked,
      `under the lock Ctrl+L reached the page ([${ctrlL.slice(0, 3).join(', ')}]) and Ctrl+M did not ([${afterM.slice(0, 3).join(', ')}])`);
    // Silenced, the viewer queues nothing and stops what was queued
    // (fynd 6); let sound again, it queues again. (Two or three plays
    // sound by then.)
    check(muted.button === 'Tystad: slå på ljudet' && muted.live === 0 && stillMuted.queued === muted.queued
      && unmuted.queued > stillMuted.queued && unmuted.peak > 0 && unmuted.button === 'Sidan hörs: tysta',
    `the button silenced the page ("${muted.button}", ${muted.live} blocks left, ${stillMuted.queued - muted.queued} frames queued in 300 ms), Ctrl+M let it sound again (${unmuted.queued - stillMuted.queued} frames, the loudest ${unmuted.peak}, "${unmuted.button}")`);
    // Escape held for 700 ms, with repeats (fynd 3): it lets go of the lock,
    // and neither it, its repeats nor its release reach the page (the
    // page's last key stays Ctrl+L's release).
    const keyBefore = afterM[7];
    await key('Escape', 'Escape', 27, 'rawKeyDown');
    for (let i = 0; i < 4; i++) {
      await sleep(150);
      await send('Input.dispatchKeyEvent', {
        type: 'rawKeyDown', code: 'Escape', key: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27, autoRepeat: true,
      });
    }
    await sleep(100);
    await key('Escape', 'Escape', 27, 'keyUp');
    await sleep(300);
    const free = await lockState();
    const leaveFree = await asksToLeave();
    const held7 = await lockBars();
    check(!free.locked && held7[6] === 2 && held7[7] === keyBefore && keyBefore === 315
      && free.row === 'Webbvisningens läge: sidan får inga behörigheter här och sparar inget.',
    `Escape held 700 ms: the canvas has the pointer ${free.locked}, the page's last POINTER_LOCK ${held7[6]} (2 is 0, 1), its last key ${held7[7]} (Ctrl+L's release ${keyBefore}; Escape would be 41, 341 or 641), the row: "${free.row}"`);
    // Leaving is asked about while the mouse is locked, and only then
    // (SPEC-7.2.4: in place of the second Ctrl+W of SPEC-11.3.7).
    check(!leaveUnlocked && leaveLocked && !leaveFree,
      `leaving is asked about first: before the lock ${leaveUnlocked}, under it ${leaveLocked}, after Escape ${leaveFree}`);
    // The next Escape is the page's: a key that is held is not held for ever.
    // This page asks for the lock at every key, and a browser that gives it
    // (1.25 s after the user's Escape, so on a slow machine) takes the
    // release itself: the viewer does not ask one without the focus.
    await evaluate('document.hasFocus = () => false');
    await key('Escape', 'Escape', 27, 'rawKeyDown');
    // Until the page has drawn it: a slow machine takes more than a moment.
    const lastKey = async (want) => {
      let got = null;
      for (let i = 0; i < 25 && got !== want; i += 1) {
        await sleep(200);
        got = (await lockBars())[7];
      }
      return got;
    };
    const nextDown = await lastKey(41);
    await key('Escape', 'Escape', 27, 'keyUp');
    const nextUp = await lastKey(341);
    await evaluate('delete document.hasFocus');
    check(nextDown === 41 && nextUp === 341, `the next Escape reached the page: ${nextDown} and its release ${nextUp} (41 and 341)`);
    // The mark goes 1.5 s after the last sound ends (two seconds each).
    let gone = await lockState();
    for (const end = Date.now() + 8000; gone.button !== null && Date.now() < end; await sleep(250)) gone = await lockState();
    check(gone.button === null && gone.live === 0, `when the sounds have ended the mark goes: "${gone.button}", ${gone.live} blocks queued`);
    // Escape first (fynd 4): it is a press for the page, but not a gesture
    // the browser starts sound in. The output starts at the next click.
    await open('/webb/las');
    await key('Escape', 'Escape', 27, 'rawKeyDown');
    await key('Escape', 'Escape', 27, 'keyUp');
    await sleep(300);
    const afterEscape = await lockState();
    await press('mousePressed', 'left', 100, 100);
    await press('mouseReleased', 'left', 100, 100);
    await sleep(600);
    const afterClick = await lockState();
    check(afterEscape.audio !== 'running' && afterClick.audio === 'running' && afterClick.queued > 0,
      `Escape first: the output ${afterEscape.audio}; then a click: ${afterClick.audio}, ${afterClick.queued} frames queued`);

    // Two buttons at once (SPEC-A.2.2): the browser says the second of a
    // move, and the page hears of each. Without the lock and under it.
    const both = async () => {
      const heard = [];
      for (const [type, button, buttons] of [['mousePressed', 'right', 2], ['mousePressed', 'left', 3], ['mouseReleased', 'right', 1], ['mouseReleased', 'left', 0]]) {
        await send('Input.dispatchMouseEvent', { type, x: 103, y: 100 + BAR, button, buttons, clickCount: 1 });
        await sleep(200);
        const [, kind, , c] = await lockBars();
        heard.push(`${kind}:${c}`);
      }
      return heard.join(' ');
    };
    await open('/webb/las');
    const inWindow = await both();
    await key('KeyA', 'a', 65, 'rawKeyDown');
    await key('KeyA', 'a', 65, 'keyUp');
    await sleep(500);
    const twoLocked = (await lockState()).locked;
    const underLock = await both();
    check(inWindow === '2:2 2:1 3:2 3:1' && twoLocked && underLock === inWindow,
      `right down, left down, right up, left up: the page got ${inWindow}; under the lock (${twoLocked}) ${underLock}`);
    await evaluate('document.exitPointerLock()');
    await sleep(300);

    // The whole screen (SPEC-7.2.15): the page has all of it, the row is
    // behind the corner, and under the lock its words are over the page.
    const screenNow = () => evaluate(`(() => {
      const bar = document.querySelector('.bar');
      const b = bar.getBoundingClientRect();
      const menu = document.getElementById('vy-menu').getBoundingClientRect();
      const status = document.getElementById('vy-status');
      return { full: document.fullscreenElement !== null, said: document.body.dataset.full, bar: getComputedStyle(bar).display,
        page: document.getElementById('vy').clientHeight === innerHeight, corner: menu.width > 0,
        words: status.textContent, whole: status.scrollWidth <= status.clientWidth && b.left >= 0 && b.right <= innerWidth,
        locked: document.pointerLockElement !== null, seen: [...bar.children].filter((e) => e.getClientRects().length > 0).map((e) => e.id).join() };
    })()`);
    await open('/webb/las');
    const [fx, fy] = await evaluate(`(() => { const r = document.getElementById('vy-full').getBoundingClientRect();
      return [r.left + r.width / 2, r.top + r.height / 2]; })()`);
    for (const type of ['mousePressed', 'mouseReleased']) {
      await send('Input.dispatchMouseEvent', { type, x: fx, y: fy, button: 'left', buttons: type === 'mousePressed' ? 1 : 0, clickCount: 1 });
    }
    await sleep(800);
    const wide1 = await screenNow();
    check(wide1.full && wide1.said === '1' && wide1.bar === 'none' && wide1.page && wide1.corner,
      `the whole screen: ${wide1.full}, the row ${wide1.bar}, the page all of it ${wide1.page}, the corner there ${wide1.corner}`);
    await evaluate("document.getElementById('vy-menu').click()");
    const wide2 = await screenNow();
    await evaluate("document.getElementById('vy-menu').click()");
    check(wide2.bar === 'flex' && (await screenNow()).bar === 'none', `the corner brings the row (${wide2.bar}) and takes it away`);
    await key('KeyA', 'a', 65, 'rawKeyDown');
    await key('KeyA', 'a', 65, 'keyUp');
    await sleep(600);
    const wide3 = await screenNow();
    check(wide3.locked && wide3.bar === 'flex' && !wide3.corner && wide3.whole && wide3.page
      && wide3.words === `${new URL(here).host}: Musen är låst. Escape släpper den. Håll den nere för att lämna helskärmen.` && ['vy-status', 'vy-status,vy-sound'].includes(wide3.seen),
      `the lock there: "${wide3.words}", whole ${wide3.whole}, and beside it only the sound's mark: ${wide3.seen}`);
    await key('Escape', 'Escape', 27, 'rawKeyDown');
    await key('Escape', 'Escape', 27, 'keyUp');
    await sleep(400);
    const wide4 = await screenNow();
    check(!wide4.locked && wide4.bar === 'none' && (await lockBars())[6] === 2, `Escape lets go of the mouse: the row ${wide4.bar}, POINTER_LOCK ${(await lockBars())[6]} (2)`);
    console.log(`  info   and the whole screen is there still: ${wide4.full} (the browser's Keyboard Lock)`);
    await evaluate('document.fullscreenElement && document.exitFullscreen()');
    await sleep(500);
    const wide5 = await screenNow();
    check(!wide5.full && wide5.said === '' && wide5.bar === 'flex' && !wide5.corner, `and back: the row ${wide5.bar}, the corner ${wide5.corner}`);

    // A game of the site's goes there by itself with the mouse, so that
    // Ctrl+W is the game's (SPEC-7.2.15), and not once the user has left it.
    const locksIn = async () => {
      // Not from under the lock: the browser would ask first, and wait.
      await evaluate('document.exitPointerLock()');
      await sleep(300);
      await open('/webb/las');
      await key('KeyA', 'a', 65, 'rawKeyDown');
      await key('KeyA', 'a', 65, 'keyUp');
      await sleep(900);
      return screenNow();
    };
    const stays = await locksIn();
    check(stays.locked && !stays.full, `a user who has left the whole screen plays in the window: locked ${stays.locked}, whole ${stays.full}`);
    await evaluate("localStorage.removeItem('vy-window:las')");
    const goes = await locksIn();
    check(goes.locked && goes.full, `and else the game takes it with the mouse: locked ${goes.locked}, whole ${goes.full}`);
    // The browser leaves it for its own question: no wish of the user's.
    const asked = await asksToLeave();
    await evaluate('document.exitFullscreen()');
    await sleep(700);
    check(asked && await evaluate("localStorage.getItem('vy-window:las')") === null, 'the browser leaving it for its question is not remembered');
    await locksIn();
    await evaluate('document.fullscreenElement && document.exitFullscreen()');
    await sleep(700);
    check(await evaluate("localStorage.getItem('vy-window:las')") === '1', 'the user leaving it is remembered');
    // A Ctrl in a page that has had the mouse is a player's, though the page
    // has let go of it: asked about first, and not once it is up (SPEC-7.2.4).
    await locksIn();
    await key('Escape', 'Escape', 27, 'rawKeyDown');
    await key('Escape', 'Escape', 27, 'keyUp');
    await sleep(300);
    const without = await asksToLeave();
    await key('ControlLeft', 'Control', 17, 'rawKeyDown');
    const withCtrl = await asksToLeave();
    await key('ControlLeft', 'Control', 17, 'keyUp');
    const upAgain = await asksToLeave();
    check(!without && withCtrl && !upAgain, `a Ctrl after the lock: leaving asks ${withCtrl}, and without it ${without} and ${upAgain}`);

    // ---- W3: the 3D layer with WebGL 2 ------------------------------------------------
    const w3 = Date.now();
    await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800 + BAR, deviceScaleFactor: 1, mobile: false });
    const gpuOf = () => evaluate("document.getElementById('vy').dataset.gpu ?? null");
    /**
     * The canvas as the screen shows it: a screenshot of its rectangle,
     * taken without the keyboard's focus ring, which is drawn inside it
     * (web/webb.css); the canvas has the keyboard again after.
     */
    const shot = async () => {
      const r = await evaluate(`(() => { document.activeElement?.blur();
        const b = document.getElementById('vy').getBoundingClientRect();
        return { x: b.left, y: b.top, w: b.width, h: b.height }; })()`);
      await sleep(500);
      const { data } = await send('Page.captureScreenshot', {
        format: 'png', clip: { x: r.x, y: r.y, width: r.w, height: r.h, scale: 1 },
      });
      await evaluate("document.getElementById('vy').focus()");
      return decodePng(Buffer.from(data, 'base64'));
    };
    /**
     * Wait until the page has drawn no frame for 6 s, at most `ms`: in
     * software a frame of the 3D layer at 1280 x 800 can take seconds. The
     * page is asked about all the while: headless Chrome lets a page that
     * nothing asks for sit still.
     */
    const settle = async (ms = 300000) => {
      let s = await state();
      let last = s.frames;
      let since = Date.now();
      for (const end = Date.now() + ms; Date.now() < end && s.state === 'running'; await sleep(500)) {
        s = await state();
        if (s.frames !== last) {
          last = s.frames;
          since = Date.now();
        } else if (Date.now() - since >= 6000) {
          break;
        }
      }
      return s;
    };
    const s3 = await open('/webb/hopp3d');
    const drawnWith = await gpuOf();
    check(s3.state === 'running' && typeof drawnWith === 'string' && drawnWith.startsWith('OpenGL ES 3.0'),
      `/webb/hopp3d: ${s3.status} drawn in the Worker by the GPU path on ${drawnWith}`);
    // F from the first frame, as the conformance case presses it: the
    // course and the photo are built together.
    const t3 = Date.now();
    for (const [code, name, vk, frame] of [['KeyF', 'f', 70, 'hopp.png'], ['KeyN', 'n', 78, 'nara.png']]) {
      await key(code, name, vk, 'rawKeyDown');
      await key(code, name, vk, 'keyUp');
      await sleep(300);
      const s = await settle();
      const want = facit(frame);
      const img = s.state === 'running' ? await shot() : null;
      const share = img ? lookDiffers(img, want) : 1;
      const by = await evaluate("document.getElementById('vy').dataset.drawnBy ?? null");
      check(share <= FACIT_LIMIT && by === 'gpu',
        `${code}: ${(share * 100).toFixed(3)} % of the pixels differ from docs/3d-lager/facit/${frame} by more than 16 of 255 (at most ${FACIT_LIMIT * 100} %), drawn by the ${by}; ${s.status}`);
      // The limit tells the photo from the same photo without its figure.
      const lost = img ? lookDiffers(withoutFigure(img, want, FIGURE[frame]), want) : 0;
      check(lost > FACIT_LIMIT, `${code} without its figure: ${(lost * 100).toFixed(3)} % differ, over the limit`);
    }
    // How fast it runs here, for the log (no check: SwiftShader draws on
    // the CPU, and the machines differ): the frames before the photos, and
    // its title drawn over and over.
    const info = await evaluate(`({ frames: Number(document.getElementById('vy').dataset.frames ?? 0),
      drawMs: document.getElementById('vy').dataset.drawMs })`);
    console.log(`  info   Hopp 3D: the photos took ${((Date.now() - t3) / 1000).toFixed(0)} s, ${info.frames} frames; the drawing ${info.drawMs} ms a frame in the Worker (the middle of the last 30)`);
    const st = await open('/webb/hopp3d');
    const t0t = Date.now();
    await sleep(10000);
    const st1 = await state();
    const titleBy = await evaluate("document.getElementById('vy').dataset.drawnBy ?? null");
    check(st1.state === 'running' && st1.frames > st.frames && titleBy === 'gpu',
      `/webb/hopp3d runs, ${st1.frames - st.frames} frames in 10 s, drawn by the ${titleBy}`);
    const titleMs = await evaluate("document.getElementById('vy').dataset.drawMs ?? null");
    console.log(`  info   Hopp 3D at 1280x800 in this Chrome, WebGL 2 on ${await gpuOf()}: ${st1.state}, ${((st1.frames - st.frames) * 1000 / (Date.now() - t0t)).toFixed(1)} frames a second over 10 s, the drawing ${titleMs} ms a frame in the Worker (the middle of the last 30)`);
    console.log(`  info   W3's part of this test took ${((Date.now() - w3) / 1000).toFixed(0)} s`);

    // ---- W6: a gamepad drawn on a touch screen (SPEC-7.2.10) --------------------------
    // The page is told of a gamepad and of a locked mouse, and of nothing
    // else: the fingers are the web view's own.
    const [tw, th] = [844, 390];
    const telephone = async (width, height) => {
      await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: true });
      await send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
    };
    await telephone(tw, th);
    await open('/webb/tumme');
    const fingers = new Map();
    // With touchEnd Chrome is told the finger that is lifted, and else all that are down.
    const touch = async (type, those = [...fingers]) => {
      await send('Input.dispatchTouchEvent', { type, touchPoints: those.map(([id, [x, y]]) => ({ id, x, y })) });
      await sleep(250);
      const c = await canvas();
      return eventBars(c.px, c.w);
    };
    const lay = (id, x, y) => { const was = fingers.has(id); fingers.set(id, [x, y]); return touch(was ? 'touchMove' : 'touchStart'); };
    const lift = (id) => { const at = fingers.get(id); fingers.delete(id); return touch('touchEnd', [[id, at]]); };
    /** The browser takes every finger, as for a gesture of the telephone's own. */
    const taken = () => { fingers.clear(); return touch('touchCancel', []); };
    /** A tap: down and up at once. */
    const fingerTap = async (x, y) => {
      await send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ id: 9, x, y }] });
      return touch('touchEnd', [[9, [x, y]]]);
    };
    const thumbs = () => evaluate(`(() => {
      const c = document.getElementById('vy');
      const at = (e) => { const r = e.getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; };
      const menu = document.getElementById('vy-menu');
      const pad = document.getElementById('vy-pad');
      const [mx, my] = at(menu);
      return { pad: c.dataset.pad, high: c.clientHeight, lock: document.pointerLockElement !== null,
        bar: getComputedStyle(document.querySelector('.bar')).display, menu: [mx, my], out: document.elementFromPoint(mx, my) === menu,
        keys: Object.fromEntries([...pad.querySelectorAll('.key')].map((e) => [e.textContent, at(e)])) };
    })()`);
    let t6 = await thumbs();
    check(t6.pad === '' && t6.bar === 'flex' && t6.high === th - BAR, `a telephone, before the lock: the pad "${t6.pad}", the row ${t6.bar}, the page ${t6.high} high`);
    let tb = await lay(1, 300, 200);
    // The answer to the lock it asks for comes after it, on a slow machine
    // later than this; and on one that is slower still the press does too.
    for (const end = Date.now() + 5000; Date.now() < end && tb[1] !== 2 && tb[1] !== 11; await sleep(100)) {
      const c = await canvas();
      tb = eventBars(c.px, c.w);
    }
    check(tb[1] === 2 || tb[1] === 11, `a finger is the page's pointer: kind ${tb[1]} last (2: down, 11: and the lock)`);
    await lift(1);
    await sleep(400);
    t6 = await thumbs();
    let c6 = await canvas();
    check(t6.pad === '1' && !t6.lock && t6.bar === 'none' && t6.high === th && t6.out && eventBars(c6.px, c6.w)[6] === 11,
      `it asks for the lock: the pad "${t6.pad}", the browser's own lock ${t6.lock}, the row ${t6.bar}, the page ${t6.high} high, the way out on top ${t6.out}, POINTER_LOCK ${eventBars(c6.px, c6.w)[6]}`);
    // The left thumb walks before any button is pressed (SPEC-L.33.3), and
    // the right one presses X meanwhile.
    await lay(1, 100, 280);
    tb = await lay(1, 190, 280);
    check(tb[0] === 0 && tb[1] === 13 && tb[2] > 50, `the left thumb: PAD a ${tb[0]} b over ${tb[2]} (kind ${tb[1]})`);
    tb = await lay(2, ...t6.keys.X);
    check(tb[0] === 4 && tb[1] === 13 && tb[2] > 50, `and X with the other: PAD a ${tb[0]} b over ${tb[2]} (kind ${tb[1]})`);
    tb = await lift(2);
    check(tb[0] === 0 && tb[1] === 13 && tb[2] > 50, `X lifted, and the thumb still walks: PAD a ${tb[0]} b over ${tb[2]} (kind ${tb[1]})`);
    tb = await lift(1);
    check(tb[0] === 0 && tb[1] === 13 && tb[2] === 0, `both lifted: PAD a ${tb[0]} b ${tb[2]} (kind ${tb[1]})`);
    // Granskning 0204, fynd 7: two fingers on one button, and fingers the browser takes.
    const [xx, xy] = t6.keys.X;
    await lay(1, xx - 8, xy);
    await lay(2, xx + 8, xy);
    const oneOf = await lift(1);
    tb = await lift(2);
    check(oneOf[0] === 4 && tb[0] === 0 && tb[1] === 13, `two fingers on X: one lifted a ${oneOf[0]}, both ${tb[0]}`);
    await lay(1, 100, 280);
    await lay(1, 190, 280);
    const beforeTaken = await lay(2, xx, xy);
    tb = await taken();
    check(beforeTaken[0] === 4 && beforeTaken[2] > 50 && tb[0] === 0 && tb[2] === 0 && tb[1] === 13,
      `taken by the browser: PAD a ${beforeTaken[0]} b over ${beforeTaken[2]}, then a ${tb[0]} b ${tb[2]} (kind ${tb[1]})`);
    // A pull where nothing is drawn is the locked mouse's way, 2.6 for each pixel.
    await lay(3, 480, 100);
    await lay(3, 490, 100);
    tb = await lay(3, 491, 100);
    check(tb[1] === 12 && tb[0] === 260, `a pull of one pixel: POINTER_DELTA a ${tb[0]} (kind ${tb[1]}), not 260`);
    tb = await lift(3);
    check(tb[1] === 12, `and no click after it: kind ${tb[1]}`);
    // On a busy machine a tap can come out longer than one is (260 ms).
    let taps = 0;
    do {
      tb = await fingerTap(480, 100);
      taps++;
    } while (tb[1] !== 3 && taps < 5);
    check(tb[1] === 3, `a tap there is a click: kind ${tb[1]} last (3: let go), at tap ${taps}`);
    // The corner lets go of the lock as Escape does, and then brings the row.
    await lay(4, ...t6.menu);
    tb = await lift(4);
    t6 = await thumbs();
    check(tb[6] === 2 && t6.pad === '' && t6.bar === 'none' && t6.high === th,
      `the corner: POINTER_LOCK a × 10 + b + 1 = ${tb[6]} (2: let go by the user); the pad "${t6.pad}", the row ${t6.bar}, the page still ${t6.high} high`);
    await lay(4, ...t6.menu);
    await lift(4);
    t6 = await thumbs();
    check(t6.bar === 'flex' && t6.out, `the corner again: the row ${t6.bar}, the way back on top ${t6.out}`);
    // Granskning 0204, fynd 3: a mouse after the fingers. Its press lets go
    // of the web view's own lock and brings the row back; at the next one
    // the page asks again, and gets the browser's, and the row says so.
    await fingerTap(480, 200);
    t6 = await thumbs();
    const ownBefore = t6.pad === '1' && !t6.lock && t6.bar === 'none';
    const mouseClick = async () => {
      await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: 480, y: 200, button: 'left', buttons: 1, clickCount: 1 });
      await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: 480, y: 200, button: 'left', buttons: 0, clickCount: 1 });
      await sleep(300);
    };
    await mouseClick();
    t6 = await thumbs();
    c6 = await canvas();
    check(ownBefore && t6.pad === '' && !t6.lock && t6.bar === 'flex' && t6.high === th - BAR && eventBars(c6.px, c6.w)[6] === 3,
      `a mouse after the fingers (the own lock before: ${ownBefore}): POINTER_LOCK ${eventBars(c6.px, c6.w)[6]} (3 is b = 2), the pad "${t6.pad}", the row ${t6.bar}`);
    await mouseClick();
    for (const end = Date.now() + 5000; Date.now() < end; await sleep(100)) {
      t6 = await thumbs();
      if (t6.lock) break;
    }
    await sleep(300);
    const mouseRow = (await state()).status;
    c6 = await canvas();
    // With the browser's lock it is a computer's, on the whole screen (SPEC-7.2.15).
    const mouseWhole = await evaluate('document.fullscreenElement !== null');
    check(t6.pad === '' && t6.lock && mouseWhole && t6.bar === 'flex' && mouseRow.includes('Musen är låst') && eventBars(c6.px, c6.w)[6] === 11,
      `and its next press: the pad "${t6.pad}", the browser's lock ${t6.lock}, whole ${mouseWhole}, the row ${t6.bar}: "${mouseRow}"`);
    await evaluate('document.exitFullscreen()');
    await sleep(500);
    await evaluate('document.exitPointerLock()');
    await sleep(300);
    // A page that asked for it is told where the finger was (SPEC-7.2.10),
    // and one that did not gets the middle, as of a locked mouse (SPEC-E.2.3).
    const tapped = [];
    for (const name of ['tumme', 'tryck']) {
      await open(`/webb/${name}`);
      await fingerTap(300, 200);
      await sleep(500);
      let at;
      // On a busy machine a tap can come out longer than one is.
      for (let i = 0; i < 5; i++) {
        at = await fingerTap(5, 90);
        if (at[1] === 3) break;
      }
      tapped.push(at[1] === 3 ? at[0] : `kind ${at[1]}`);
    }
    check(tapped[0] > 800 && tapped[1] === 500, `a tap at x 5: a = ${tapped[0]} as before (the middle, past the canvas), and ${tapped[1]} where it is asked for (500)`);
    // Fynd 9, 8 and 5: with the buttons kept on there is a gamepad without a lock.
    const padsPress = async () => {
      await fingerTap(...await evaluate(`(() => { const r = document.getElementById('vy-pads').getBoundingClientRect();
        return [r.left + r.width / 2, r.top + r.height / 2]; })()`));
      return evaluate("document.getElementById('vy-pads').textContent");
    };
    await open('/webb/tumme');
    const padsOn = await padsPress();
    await sleep(200);
    t6 = await thumbs();
    const ring = await evaluate(`(() => { const r = document.querySelector('#vy-pad .base').getBoundingClientRect();
      return [r.left + r.width / 2, r.top + r.height / 2]; })()`);
    await lay(1, ...ring);
    const steers = await lay(1, ring[0] + 60, ring[1]);
    tb = await lay(2, 480, 200);
    check(padsOn === 'Knappar: på' && t6.pad === '1' && t6.bar === 'flex' && steers[1] === 13 && steers[2] > 50 && tb[6] === 11,
      `"${padsOn}" without a lock: the pad "${t6.pad}", the thumb PAD b over ${steers[2]}, and the next finger is the page's: it asks for the lock (POINTER_LOCK ${tb[6]})`);
    await lift(2);
    await lift(1);
    // Granskning 0205, fynd 1: the widest text a page may write on the
    // smallest button is cut at the button's edge, all around it.
    const wide = await evaluate(`(() => {
      const keys = [...document.querySelectorAll('#vy-pad .key')];
      const key = keys.reduce((a, b) => (b.offsetWidth < a.offsetWidth ? b : a));
      const was = [key.textContent, key.style.fontSize];
      key.textContent = 'WWWWWWWWWW';
      key.style.fontSize = '9px';
      const r = key.getBoundingClientRect();
      const words = document.createRange();
      words.selectNodeContents(key);
      const of = words.getBoundingClientRect();
      const y = r.top + r.height / 2;
      const seen = [r.left - 3, r.right + 3].map((x) => document.elementFromPoint(x, y) === key);
      const inside = document.elementFromPoint(r.left + r.width / 2, y) === key;
      [key.textContent, key.style.fontSize] = was;
      return { button: r.width, text: of.width, seen, inside };
    })()`);
    check(wide.text > wide.button + 6 && wide.inside && !wide.seen.includes(true),
      `ten W are ${Math.round(wide.text)} px on a button of ${Math.round(wide.button)}, and nothing of them is outside it`);
    // The window loses the focus under a short press: the lock ends with
    // b = 2, and the finger's lift is no click in the middle of the page.
    await send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ id: 9, x: 480, y: 100 }] });
    await evaluate("window.dispatchEvent(new Event('blur'))");
    tb = await touch('touchEnd', [[9, [480, 100]]]);
    check(tb[6] === 3 && tb[1] !== 2 && tb[1] !== 3, `the focus lost under a finger: POINTER_LOCK ${tb[6]} (3 is b = 2), and no click (kind ${tb[1]})`);
    const inPlay = await thumbs();
    await fingerTap(...inPlay.menu);
    const padsOff = await padsPress();
    await sleep(200);
    t6 = await thumbs();
    check(inPlay.bar === 'none' && padsOff === 'Knappar: av' && t6.pad === '' && t6.bar === 'flex' && t6.high === th - BAR,
      `"${padsOff}": the row ${inPlay.bar} before, ${t6.bar} after, and the page under it, ${t6.high} high`);
    await evaluate("localStorage.removeItem('vy-pad:tumme')");
    await send('Emulation.setTouchEmulationEnabled', { enabled: false });
    await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800 + BAR, deviceScaleFactor: 1, mobile: false });

    // ---- W4, stage B: its own rooms and nothing else ---------------------------------
    const w4 = Date.now();
    await send('Emulation.setDeviceMetricsOverride', { width: 800, height: 600 + BAR, deviceScaleFactor: 1, mobile: false });
    const rum = await open('/webb/rum');
    const fetched = () => evaluate(`performance.getEntriesByType('resource')
      .filter((e) => e.initiatorType === 'fetch' && e.name.includes('/_vy/')).map((e) => new URL(e.name).pathname)
      // Its own files are the viewer's to fetch (SPEC-7.3.3).
      .filter((path) => !/^\\/_vy\\/[0-9a-f]{64}$/.test(path))`);
    const pressDigit = async (n) => {
      const { frames } = await state();
      await key(`Digit${n}`, String(n), 48 + n, 'rawKeyDown');
      await key(`Digit${n}`, String(n), 48 + n, 'keyUp');
      // The browser may still be drawing the last page's frames in software.
      await until((s) => s.frames > frames, 10000);
      await sleep(400);
      const c = await canvas();
      return netBars(c.px, c.w);
    };
    check(rum.state === 'running' && rum.status === 'Webbvisningens läge: sidan når bara sina egna rum och får text från tangentbordet här, och sparar inget.',
      `/webb/rum: ${rum.state}, the row: "${rum.status}"`);
    // Its own rooms: made, and vy-serve's answer reaches the page (a page
    // without a room module has no rooms: 404).
    let nb = await pressDigit(1);
    for (let i = 0; i < 40 && nb[1] === 0; i++) {
      await sleep(250);
      const c = await canvas();
      nb = netBars(c.px, c.w);
    }
    check(nb[0] > 100 && nb[1] === 100 + 404, `its own rooms: fetch_begin ${nb[0] - 100}, FETCH_DONE ${nb[1] - 100} from vy-serve`);
    // Arena's rooms, the ID service, a way out of its rooms, a query, an
    // escaped letter, and a page of the site: E_DENIED, made by nobody.
    const denied = [];
    for (const n of [2, 3, 4, 5, 6, 9]) {
      nb = await pressDigit(n);
      denied.push(nb[1] === 100 - 1 && nb[2] === 0 ? 'E_DENIED' : `${nb[1] - 100}`);
    }
    check(denied.every((d) => d === 'E_DENIED'), `every other path on the site: ${denied.join(', ')}`);
    const others = [];
    for (const n of [7, 8]) others.push((await pressDigit(n))[0] - 100);
    check(others.every((o) => o === -30), `another origin, and this server by another name: fetch_begin ${others.join(', ')} (E_ORIGIN is -30)`);
    const made = await fetched();
    check(made.length === 1 && made[0] === '/_vy/room/rum/join', `the browser made ${made.length} request(s) under /_vy/: ${made.join(', ')}`);
    // Text: the 1 of a key reached the page as its text, one character.
    nb = await pressDigit(1);
    check(nb[3] === 0x31 && nb[4] === 1, `the text of the key 1 reached the page: byte ${nb[3]}, ${nb[4]} long`);

    // ---- granskning 0145, fynd 1: names that opened before stage B -------------------
    const intro = await open('/webb/docs/intro');
    check(intro.state === 'running'
      && intro.status === 'Webbvisningens läge: sidan får text från tangentbordet här, och sparar inget.',
    `/webb/docs/intro: ${intro.state}, the row: "${intro.status}"`);
    nb = await pressDigit(1);
    check(nb[0] === 100 - 1 && (await fetched()).length === 0,
      `a page in a directory runs without its rooms: fetch_begin ${nb[0] - 100} (E_DENIED is -1)`);
    const kak = await open(`/webb/${encodeURIComponent('kåk')}`);
    check(kak.state === 'running' && kak.status === 'Webbvisningens läge: sidan får inga behörigheter här och sparar inget.',
      `/webb/${encodeURIComponent('kåk')}: ${kak.state}, the row: "${kak.status}"`);

    // ---- W4, stage B: Arena as a guest -----------------------------------------------
    // 640 x 400, for Chrome draws WebGL 2 on the CPU here.
    await send('Emulation.setDeviceMetricsOverride', { width: 640, height: 400 + BAR, deviceScaleFactor: 1, mobile: false });
    const navigated = Date.now();
    await send('Page.navigate', { url: `${origin}/webb/arena` });
    await sleep(100);
    const first = await until((st) => st.state === 'running' && st.frames >= 1 || st.state === 'failed' || st.state === 'stopped', 60000);
    const firstMs = Date.now() - navigated;
    const timing = await evaluate(`(() => { const c = document.getElementById('vy');
      return { load: c.dataset.loadMs, init: c.dataset.initMs, gpu: c.dataset.gpu ?? null }; })()`);
    check(first.state === 'running' && first.status === 'Webbvisningens läge: sidan når bara sina egna rum och får text från tangentbordet här, och sparar i den här webbläsaren.'
      && typeof timing.gpu === 'string',
    `/webb/arena: ${first.state}, drawn on ${timing.gpu}, the row: "${first.status}"`);
    const [rewriteMs, compileMs, instantiateMs] = (timing.load ?? '0,0,0').split(',').map(Number);
    console.log(`  info   Arena's load: the core's check and rewrite ${rewriteMs} ms, the browser's compiling ${compileMs} ms, instantiating ${instantiateMs} ms, vy_init ${timing.init} ms; the first frame ${firstMs} ms after the navigation`);
    check(rewriteMs + compileMs + instantiateMs < 10000, `Arena loads within the Worker's 10 s clock: ${rewriteMs + compileMs + instantiateMs} ms`);
    // The menu over Kanalen, built after 56 frames (the conformance case's
    // "nekad"); then Enter, Spela nu: an open room, as a guest.
    const built = await until((st) => st.frames >= 60 || st.state !== 'running', 240000);
    const players = async () => {
      const t = await (await fetch(`${origin}/_vy/room/arena`)).text();
      return Number(t.match(/players on this server: (\d+)/)?.[1] ?? -1);
    };
    const nobody = await players();
    const menuShot = await shot();
    await key('Enter', 'Enter', 13, 'rawKeyDown');
    await key('Enter', 'Enter', 13, 'keyUp');
    let inRoom = nobody;
    for (const end = Date.now() + 60000; inRoom <= nobody && Date.now() < end; await sleep(500)) inRoom = await players();
    const joined = await fetched();
    check(built.state === 'running' && nobody === 0 && inRoom === 1,
      `Enter in Arena's menu after ${built.frames} frames: players in the server's rooms ${nobody}, then ${inRoom}`);
    check(joined.some((p) => p === '/_vy/room/arena/join') && joined.every((p) => p.startsWith('/_vy/room/arena/')),
      `Arena's requests: ${[...new Set(joined)].join(', ')} (and none of /_vy/id/: it plays as a guest)`);
    // A view of the room, and a moment of play: forward with W.
    const playFrom = (await state()).frames;
    const playAt = Date.now();
    // The page's own frames in the room, through the core (the drawing
    // is SwiftShader's, on the CPU): one reading per frame.
    const roomReadings = new Map();
    const sample = async (ms) => {
      for (const end = Date.now() + ms; Date.now() < end; await sleep(100)) {
        const r = await evaluate(`(() => { const c = document.getElementById('vy');
          return [c.dataset.frames, c.dataset.frameLastMs, c.dataset.drawMs]; })()`);
        roomReadings.set(r[0], [Number(r[1]), Number(r[2])]);
      }
    };
    await key('KeyW', 'w', 87, 'rawKeyDown');
    await sample(3000);
    await key('KeyW', 'w', 87, 'keyUp');
    await sample(4000);
    const playing = await state();
    const roomShot = await shot();
    const changed = lookDiffers(roomShot, menuShot);
    const speed = await evaluate(`(() => { const c = document.getElementById('vy');
      return { frameMs: c.dataset.frameMs, drawMs: c.dataset.drawMs, by: c.dataset.drawnBy }; })()`);
    check(playing.state === 'running' && playing.frames > playFrom && changed > 0.2,
      `in the room: ${playing.frames - playFrom} frames in ${((Date.now() - playAt) / 1000).toFixed(0)} s, ${(changed * 100).toFixed(0)} % of the picture other than the menu's, the row: "${playing.status}"`);
    const roomFrames = [...roomReadings.values()].map(([f]) => f).sort((a, b) => a - b);
    const mid = (v) => (v.length ? v[v.length >> 1] : NaN);
    console.log(`  info   Arena at 640x400 in this Chrome, WebGL 2 on SwiftShader: ${((playing.frames - playFrom) * 1000 / (Date.now() - playAt)).toFixed(1)} frames a second; in the room the page's frame took ${mid(roomFrames)} ms in the core (the middle of ${roomFrames.length}, ${roomFrames[0]} to ${roomFrames.at(-1)} ms), the drawing ${speed.drawMs} ms in the Worker; drawn by the ${speed.by}`);
    console.log(`  info   W4's part of this test took ${((Date.now() - w4) / 1000).toFixed(0)} s`);

    // ---- W4, step C: paired from VyberWeb, asked in the row, kept for the account ----
    // (docs/webb/W4.md, SPEC-7.2.7.) The site is its own ID service here,
    // with a web issuer key this test made; "VyberWeb" is vy-cli id, an
    // identity of that service, and approves the browser's code as the
    // page koppla does.
    const w4c = Date.now();
    // Arena holds the mouse: Escape lets go of it first, or leaving the
    // page would be asked about (beforeunload under the lock, SPEC-11.3.7).
    const unlock = async () => {
      if (await evaluate('document.pointerLockElement === null')) return;
      await key('Escape', 'Escape', 27, 'rawKeyDown');
      await key('Escape', 'Escape', 27, 'keyUp');
      for (const end = Date.now() + 5000; Date.now() < end; await sleep(100)) {
        if (await evaluate('document.pointerLockElement === null')) break;
      }
    };
    await unlock();
    await send('Emulation.setDeviceMetricsOverride', { width: 800, height: 600 + BAR, deviceScaleFactor: 1, mobile: false });
    const idState = () => evaluate(`(() => {
      const c = document.getElementById('vy');
      const b = document.getElementById('vy-id');
      return { id: c?.dataset.idState ?? '', box: b?.textContent ?? '',
        status: document.getElementById('vy-status')?.textContent ?? '',
        buttons: [...(b?.querySelectorAll('button') ?? [])].map((x) => x.textContent) };
    })()`).catch(() => ({ id: '', box: '', status: '', buttons: [] }));
    const waitId = async (f, ms = 20000) => {
      let s = await idState();
      for (const end = Date.now() + ms; !f(s) && Date.now() < end; await sleep(150)) s = await idState();
      return s;
    };
    /** A real click on the row's button `label`: where it was and whether it was disabled, or null. */
    const pressButton = async (label) => {
      const r = await evaluate(`(() => {
        const b = [...document.querySelectorAll('#vy-id button')].find((x) => x.textContent === ${JSON.stringify(label)});
        if (!b) return null;
        const r = b.getBoundingClientRect();
        return { x: r.x + r.width / 2, y: r.y + r.height / 2, disabled: b.disabled };
      })()`);
      if (!r) return null;
      await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: r.x, y: r.y, button: 'left', buttons: 1, clickCount: 1 });
      await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: r.x, y: r.y, button: 'left', buttons: 0, clickCount: 1 });
      return r;
    };
    const webKey = () => evaluate(`new Promise((done) => {
      const r = indexedDB.open('vy-webb');
      r.onerror = () => done(null);
      r.onsuccess = () => {
        let g;
        try { g = r.result.transaction('id').objectStore('id').get('web'); } catch { r.result.close(); done(null); return; }
        g.onsuccess = () => {
          const k = g.result?.priv;
          done(k ? { type: k.type, alg: k.algorithm.name, extractable: k.extractable, cert: g.result.cert?.length ?? 0 } : null);
          r.result.close();
        };
      };
    })`);
    /** What of these is not to be seen whole, and why: nothing, when all is. */
    const notWhole = (parts) => evaluate(`(() => {
      const no = [];
      for (const e of document.querySelectorAll(${JSON.stringify(parts)})) {
        const r = e.getBoundingClientRect();
        const name = e.id || e.textContent;
        const y = (r.top + r.bottom) / 2;
        if (r.width < 1 || r.left < 0 || r.right > innerWidth + 0.5 || r.top < 0 || r.bottom > innerHeight) {
          no.push(name + ' is outside: ' + [r.left, r.top, r.right, r.bottom].map(Math.round));
        } else if (e.scrollHeight > e.clientHeight + 2 || e.scrollWidth > e.clientWidth + 1) {
          no.push(name + ' is cut: ' + [e.scrollWidth, e.scrollHeight, e.clientWidth, e.clientHeight]);
        } else if (![r.left + 3, (r.left + r.right) / 2, r.right - 3].every((x) => document.elementFromPoint(x, y) === e)) {
          no.push(name + ' is covered');
        }
      }
      return no;
    })()`);
    const adaFile = join(idDir, 'ada.identity');
    vyId(['register', idHost, 'ada', '--file', adaFile]);
    const adaUid = vyId(['who', '--file', adaFile]).match(/account ([0-9a-f]{32})/)?.[1];
    const account = () => evaluate(`(() => {
      const m = document.getElementById('konto');
      return { at: location.pathname + location.search, state: m?.dataset.state ?? '', code: m?.dataset.code ?? '',
        said: document.getElementById('vad')?.textContent ?? '', h1: m?.querySelector('h1')?.textContent ?? '',
        buttons: [...(m?.querySelectorAll('button') ?? [])].map((x) => x.textContent) };
    })()`).catch(() => ({ at: '', state: '', code: '', said: '', h1: '', buttons: [] }));
    const waitAccount = async (f, ms = 20000) => {
      let s = await account();
      for (const end = Date.now() + ms; !f(s) && Date.now() < end; await sleep(100)) s = await account();
      return s;
    };
    /** A real click on the login page's button `label`, once it can be pressed. */
    const pressThere = async (label) => {
      const find = `[...document.querySelectorAll('#konto button')].find((x) => x.textContent === ${JSON.stringify(label)} && !x.disabled)`;
      for (const end = Date.now() + 10000; Date.now() < end; await sleep(100)) if (await evaluate(`!!${find}`).catch(() => false)) break;
      const at = await evaluate(`(() => { const b = ${find}; if (!b) return null; b.scrollIntoView({ block: 'center' });
        const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
      if (!at) return false;
      await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: at[0], y: at[1], button: 'left', buttons: 1, clickCount: 1 });
      await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: at[0], y: at[1], button: 'left', buttons: 0, clickCount: 1 });
      return true;
    };
    // SPEC-7.2.7, SPEC-7.2.11: Logga in goes to the page of the site that
    // has the accounts, where a code from VyberWeb is one way in, and comes
    // back to the page it was pressed on.
    const pair = async (what) => {
      await pressButton('Logga in');
      const there = await waitAccount((x) => x.state === 'ute');
      check(there.at === '/logga-in?till=%2Fwebb%2Fkonto' && there.buttons.includes('Logga in med passnyckel') && there.buttons.includes('Skapa konto'),
        `${what}: Logga in went to ${there.at} [${there.buttons.join(', ')}]`);
      await pressThere('Logga in med en kod därifrån');
      const asked = await waitAccount((x) => x.code.length === 8);
      check(/^[A-HJ-NP-Z2-9]{8}$/.test(asked.code) && asked.said.includes(`vy://${idHost}/koppla`),
        `${what}: the code ${asked.code}, and "${asked.said}"`);
      // The code is read whole on a telephone too, upright and lying, and in a narrow window.
      const hidden = [];
      for (const [width, height] of [[360, 640], [390, 844], [667, 375], [844, 390]]) {
        await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
        await sleep(100);
        const text = await evaluate("document.querySelector('#konto .code')?.textContent ?? ''");
        if (text.replace(' ', '') !== asked.code) hidden.push(`${width}: "${text}"`);
        for (const why of await notWhole('#konto .code, #vad, #konto button')) hidden.push(`${width}: ${why}`);
      }
      check(hidden.length === 0, `${what}: the code and its words whole from 360 to 844 px: ${hidden.join('; ') || 'yes'}`);
      await send('Emulation.setDeviceMetricsOverride', { width: 800, height: 600 + BAR, deviceScaleFactor: 1, mobile: false });
      await sleep(100);
      const yes = await approveAsVyberWeb(origin, idHost, adaFile, asked.code);
      check(yes.status === 200, `${what}: VyberWeb approved the code (${yes.status})`);
      // The page asks, gets its certificate and goes back, logged in.
      return waitId((x) => x.box.includes('Inloggad som ada'), 30000);
    };
    let k = await open('/webb/konto');
    let s = await idState();
    check(k.state === 'running' && s.buttons.join() === 'Logga in', `/webb/konto, not paired: ${k.state}, the row's buttons: ${s.buttons.join(', ')}`);
    s = await pair('pairing');
    const key0 = await webKey();
    check(s.buttons.join() === 'Logga ut' && key0?.alg === 'Ed25519' && key0.type === 'private' && key0.extractable === false
      && key0.cert > 0, `paired: the row says "${s.box}"; the web key in IndexedDB: ${JSON.stringify(key0)}`);
    // The question: the mouse locked first (a click, then a key), then the
    // key I asks who the user is. The lock is let go with b = 2 before the
    // question stands.
    k = await open('/webb/konto');
    await press('mousePressed', 'left', 50, 400);
    await press('mouseReleased', 'left', 50, 400);
    await key('KeyA', 'a', 65, 'rawKeyDown');
    await key('KeyA', 'a', 65, 'keyUp');
    let held = null;
    for (const end = Date.now() + 5000; held !== 'vy' && Date.now() < end; await sleep(100)) {
      held = await evaluate('document.pointerLockElement?.id ?? null');
    }
    await key('KeyI', 'i', 73, 'rawKeyDown');
    await key('KeyI', 'i', 73, 'keyUp');
    s = await waitId((x) => x.id === 'asking', 5000);
    // Tillåt at once is no yes (SPEC-11.3.8): pressed as soon as the
    // question is there, it is not yet a button that answers.
    const atOnce = await pressButton('Tillåt');
    const after0 = await evaluate('document.pointerLockElement?.id ?? null');
    let kb = eventBars((await canvas()).px, 800);
    // The question stands before the page has drawn that the lock is gone
    // (11: it still has it): its next picture says so.
    for (const end = Date.now() + 5000; kb[6] === 11 && Date.now() < end; await sleep(50)) {
      kb = eventBars((await canvas()).px, 800);
    }
    check(held === 'vy' && after0 === null && kb[6] === 3 && kb[8] > 100,
      `the lock before the question: ${held}, after it ${after0}; the page's last POINTER_LOCK ${kb[6]} (3 is b = 2); id_sign ${kb[8] - 100}`);
    check(s.id === 'asking' && s.status.includes(`${idHost} vill veta vem du är`) && s.status.includes('(ada)')
      && s.buttons.join() === 'Tillåt,Neka', `the question: "${s.status}" [${s.buttons.join(', ')}]`);
    const stillAsking = await idState();
    check(atOnce?.disabled === true && stillAsking.id === 'asking',
      `Tillåt at once: ${atOnce?.disabled ? 'disabled' : 'counted'}, the row ${stillAsking.id}`);
    // After 0.7 s it is a yes.
    await sleep(800);
    await pressButton('Tillåt');
    s = await waitId((x) => x.id !== 'asking', 5000);
    await sleep(600);
    kb = eventBars((await canvas()).px, 800);
    check(s.box.includes('Inloggad som ada') && kb[11] === 2 && kb[9] === 100 && kb[10] > 150,
      `after Tillåt: CAPABILITY 7 b = ${kb[11] - 1}, then ID_SIGNED b = ${kb[9] - 100}, ${kb[10]} bytes; the row "${s.box}"`);
    // Arena, paired and with the yes kept: no question, and its settings
    // kept under Ada's account, as from VyberWeb.
    await send('Emulation.setDeviceMetricsOverride', { width: 640, height: 400 + BAR, deviceScaleFactor: 1, mobile: false });
    await send('Page.navigate', { url: `${origin}/webb/arena` });
    await sleep(100);
    const arenaC = await until((st) => st.state === 'running' && st.frames >= 60 || st.state === 'failed' || st.state === 'stopped', 240000);
    // Arena asks for its nonce at the start and signs at the first press after it.
    await press('mousePressed', 'left', 5, 5);
    await press('mouseReleased', 'left', 5, 5);
    const keepDir = join(idDir, 'keep', 'arena');
    let saved = [];
    for (const end = Date.now() + 90000; saved.length === 0 && Date.now() < end; await sleep(500)) {
      saved = existsSync(keepDir) ? readdirSync(keepDir).filter((f) => /^[0-9a-f]{32}$/.test(f)) : [];
    }
    const madeC = await fetched();
    s = await idState();
    check(arenaC.state === 'running' && saved.length === 1 && saved[0] === adaUid && statSync(join(keepDir, saved[0])).size > 0
      && s.id !== 'asking' && madeC.includes('/_vy/id/nonce') && madeC.includes('/_vy/keep/arena/open'),
    `Arena kept its settings under Ada's account (${saved.join(', ')}; ${adaUid}), asked nothing (${s.id || 'no question'}), and made ${[...new Set(madeC)].join(', ')}`);
    await unlock();
    // VyberWeb removes the browser: the next visit is a guest's, with Logga in.
    const listed = await approveAsVyberWeb(origin, idHost, adaFile, new Uint8Array(0), 'webb-list');
    const removed = await approveAsVyberWeb(origin, idHost, adaFile, listed.body.slice(2, 10), 'webb-remove');
    await send('Emulation.setDeviceMetricsOverride', { width: 800, height: 600 + BAR, deviceScaleFactor: 1, mobile: false });
    k = await open('/webb/konto');
    s = await idState();
    check(listed.body[1] === 1 && removed.status === 200 && s.buttons.join() === 'Logga in' && await webKey() === null,
      `VyberWeb removed the browser (${listed.body[1]} paired, ${removed.status}): the row's buttons ${s.buttons.join(', ')}`);
    // Paired again, and unpaired from the browser: Logga ut.
    s = await pair('pairing again');
    // Granskning 0204, fynd 1 and 2: the question on a telephone, under the
    // web view's own lock. It is read whole at any width, with its answers. A
    // yes is the whole site's, so this comes before the next one is given,
    // and the browser is paired anew after it.
    const middleOf = (label) => evaluate(`(() => {
      const r = [...document.querySelectorAll('#vy-id button')].find((x) => x.textContent === ${JSON.stringify(label)})?.getBoundingClientRect();
      return r ? [r.left + r.width / 2, r.top + r.height / 2] : null;
    })()`);
    const asksUnder = async (x, y) => {
      await telephone(tw, th);
      await open('/webb/fingrar');
      let seen = await fingerTap(480, 200);
      for (const end = Date.now() + 5000; seen[6] !== 11 && Date.now() < end;) seen = await touch('touchCancel', []);
      const said = [`POINTER_LOCK ${seen[6]}`];
      if (seen[6] !== 11) return { asked: false, said };
      for (let i = 1; i <= 5; i++) {
        seen = await fingerTap(x, y);
        if ((await waitId((q) => q.id === 'asking', 2000)).id === 'asking') return { asked: true, said: `at tap ${i}, ${said}` };
        said.push(`tap ${i} gave kind ${seen[1]}, id_sign ${seen[8] - 100}`);
      }
      return { asked: false, said };
    };
    const asksOnce = await asksUnder(480, 200);
    const unread = [];
    for (const [width, height] of [[360, 740], [390, 844], [667, 375], [760, 390], [844, 390]]) {
      await telephone(width, height);
      await sleep(100);
      for (const why of await notWhole('#vy-status, #vy-id button, #vy-menu')) unread.push(`${width}: ${why}`);
    }
    s = await idState();
    check(asksOnce.asked && unread.length === 0 && s.status.includes('ditt kontonummer') && s.buttons.join() === 'Tillåt,Neka',
      `the question on a telephone, whole from 360 to 844 px: ${unread.join('; ') || 'yes'} (asked: ${asksOnce.said})`);
    const yesAt = await middleOf('Tillåt') ?? [740, 22];
    // A page that has the user tap just there: no such tap is a yes, however long.
    const asksThere = await asksUnder(...yesAt);
    for (let i = 0; i < 8; i++) await fingerTap(yesAt[0] + (i % 3) * 3, yesAt[1]);
    s = await idState();
    check(asksThere.asked && s.id === 'asking' && s.status.includes('Tryck först på ett annat ställe'),
      `the place of Tillåt tapped on and on: asked ${asksThere.said}, the row ${s.id || 'answered'} and says "${s.status.slice(-40)}"`);
    // Tapped outside the row, the question stands its time anew, and is then answered.
    const outside = Date.now();
    await send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ id: 9, x: 480, y: 250 }] });
    await send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [{ id: 9, x: 480, y: 250 }] });
    await send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ id: 9, x: yesAt[0], y: yesAt[1] }] });
    await send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [{ id: 9, x: yesAt[0], y: yesAt[1] }] });
    // Slower than the 0.7 s themselves, it says nothing of them.
    const took = Date.now() - outside;
    await sleep(100);
    const tooSoon = (await idState()).id;
    await sleep(800);
    await fingerTap(...yesAt);
    s = await waitId((x) => x.id !== 'asking', 5000);
    check((tooSoon === 'asking' || took > 600) && s.box.includes('Inloggad som ada'), `then the page tapped, and Tillåt after ${took} ms: ${tooSoon || 'answered'}; after 0.9 s the row "${s.box}"`);
    await send('Emulation.setTouchEmulationEnabled', { enabled: false });
    await send('Emulation.setDeviceMetricsOverride', { width: 800, height: 600 + BAR, deviceScaleFactor: 1, mobile: false });
    await open('/webb/konto');
    await pressButton('Logga ut');
    await waitId((x) => x.buttons.join() === 'Logga in', 20000);
    s = await pair('pairing after that');
    // Granskning 0146, fynd 4 (SPEC-11.3.8): a question that comes under
    // the pointer counts a yes only once the pointer has moved. The
    // pointer stands where Tillåt comes; a press there without a move is
    // no yes, and one after a move of three pixels is.
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: atOnce.x, y: atOnce.y });
    await sleep(100);
    await key('KeyI', 'i', 73, 'rawKeyDown');
    await key('KeyI', 'i', 73, 'keyUp');
    s = await waitId((x) => x.id === 'asking', 5000);
    await sleep(900);
    const under = await evaluate(`(() => { const b = document.querySelector('#vy-id button[data-yes]');
      return { disabled: b?.disabled ?? null, needs: document.getElementById('vy').dataset.idNeedsMove ?? '' }; })()`);
    await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: atOnce.x, y: atOnce.y, button: 'left', buttons: 1, clickCount: 1 });
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: atOnce.x, y: atOnce.y, button: 'left', buttons: 0, clickCount: 1 });
    await sleep(300);
    const unmoved = await idState();
    check(s.id === 'asking' && under.disabled === true && under.needs === '1' && unmoved.id === 'asking',
      `a question under the pointer: Tillåt ${under.disabled ? 'off' : 'on'} after 0.9 s without a move (${under.needs || 'no move needed'}), and a press there ${unmoved.id === 'asking' ? 'is no yes' : 'was a yes'}`);
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: atOnce.x + 3, y: atOnce.y });
    await sleep(200);
    await pressButton('Tillåt');
    s = await waitId((x) => x.id !== 'asking', 5000);
    check(s.box.includes('Inloggad som ada'), `after the pointer moved, Tillåt is a yes: the row "${s.box}"`);
    await pressButton('Logga ut');
    await sleep(500);
    s = await waitId((x) => x.buttons.join() === 'Logga in', 20000);
    const left = await approveAsVyberWeb(origin, idHost, adaFile, new Uint8Array(0), 'webb-list');
    check(s.buttons.join() === 'Logga in' && left.body[1] === 0 && await webKey() === null,
      `Logga ut: the row's buttons ${s.buttons.join(', ')}, ${left.body[1]} browser(s) paired at the service, the key ${await webKey() === null ? 'gone' : 'kept'}`);
    await send('Emulation.setTouchEmulationEnabled', { enabled: false });
    console.log(`  info   W4 step C's part of this test took ${((Date.now() - w4c) / 1000).toFixed(0)} s`);
  } finally {
    // Leave Arena before the next part of the run: the viewer asks before
    // a locked page is left (SPEC-7.2.4), and that question would hold the
    // next Page.navigate. So the lock is let go first, a dialog that comes
    // anyway is answered, and the tab goes to a blank page.
    await evaluate('document.exitPointerLock && document.exitPointerLock()').catch(() => {});
    await send('Page.enable').catch(() => {});
    const answer = setInterval(() => {
      send('Page.handleJavaScriptDialog', { accept: true }).catch(() => {});
    }, 500);
    await Promise.race([
      send('Page.navigate', { url: 'about:blank' }).catch(() => {}),
      new Promise((ok) => setTimeout(ok, 5000)),
    ]);
    clearInterval(answer);
    await send('Emulation.clearDeviceMetricsOverride').catch(() => {});
    await serve.close();
    site.close();
    rmSync(idDir, { recursive: true, force: true });
  }
  return failed;
}
