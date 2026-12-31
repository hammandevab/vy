// One login for every site (docs/identitet/README.md, "I webbläsaren";
// SPEC-7.2.11, SPEC-7.2.12), in Chrome with a passkey device of its own
// (the DevTools protocol's virtual authenticator): an account made in the
// browser on the site that has the accounts, taken along to another site
// with one yes, and what must not work.
//
//   node test/konto.mjs [--dump <dir>]
//
// Needs vy-serve, vy-publish and vy-cli built, and the web view's core.

import { spawn } from 'node:child_process';
import { randomBytes, webcrypto } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import {
  root, freePort, servedSite, startServe, eventPage, eventBars, keptPage, keptBars, vyId,
} from './common.mjs';
import { askedBy, wayBack, publicOf, saidYes, toUrl, fromUrl, known, assistantIn } from '../web/konto.mjs';
import { commandFor } from '../web/bygg.mjs';

const dump = process.argv.includes('--dump') ? process.argv[process.argv.indexOf('--dump') + 1] : null;
let failed = 0;
const check = (ok, what) => {
  if (!ok) failed++;
  console.log(`  ${ok ? 'ok    ' : 'FAIL  '} ${what}`);
};
const sleep = (ms) => new Promise((ok) => { setTimeout(ok, ms); });

// ---- what needs no page ------------------------------------------------------------

{
  const code = 'ABCD2345';
  const to = (q) => askedBy(`?${new URLSearchParams(q)}`, 'www.vyber.se');
  check(to({ sajt: 'spel.example.org', kod: code, till: '/webb/hopp' })?.back === 'https://spel.example.org/webb/hopp'
    && to({ sajt: 'localhost:8080', kod: code, till: '/webb/hopp' })?.back === 'http://localhost:8080/webb/hopp', 'the way back is to the site that is named, over HTTPS but on this computer');
  const no = [
    { sajt: 'spel.example.org/x', kod: code }, { sajt: 'ada@spel.example.org', kod: code }, { sajt: 'spel.example.org#', kod: code },
    { sajt: 'Spel.example.org', kod: code }, { sajt: 'spel..org', kod: code }, { sajt: '', kod: code }, { sajt: 'www.vyber.se', kod: code },
    { sajt: 'spel.example.org', kod: 'abcd2345' }, { sajt: 'spel.example.org', kod: `${code}9` }, { sajt: 'spel.example.org' },
    { sajt: 'spel.example.org:0', kod: code }, { sajt: 'x'.repeat(201), kod: code }, { sajt: 'evil.org\\.example.org', kod: code },
  ].filter((q) => to({ till: '/webb/hopp', ...q }) !== null);
  // Nor one whose way back is not to the web view, which takes the pass out of the address.
  for (const till of ['/', '/webb', '/konto', '//evil.org/webb/', '/webb/../', '/webb/x/../../konto', '/webb/./..', undefined]) if (to({ sajt: 'spel.example.org', kod: code, ...(till && { till }) })) no.push(till);
  check(no.length === 0, `no site at all: ${JSON.stringify(no)}`);
  const off = ['//evil.org', '/\\evil.org', 'https://evil.org', 'javascript:alert(1)', '', '/a//b', '/x?y', '/x#y', '/%2f%2fevil.org', `/${'a'.repeat(201)}`, null]
    .filter((p) => wayBack(p) !== null);
  check(off.length === 0 && wayBack('/webb/hopp') === '/webb/hopp', `a path back that could lead off the site is none: ${JSON.stringify(off)}`);
  const ec = await webcrypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, ['sign', 'verify']);
  const rsa = await webcrypto.subtle.generateKey({ name: 'RSASSA-PKCS1-v1_5', modulusLength: 2048, publicExponent: Uint8Array.of(1, 0, 1), hash: 'SHA-256' }, true, ['sign', 'verify']);
  const spki = async (k) => new Uint8Array(await webcrypto.subtle.exportKey('spki', k.publicKey));
  const [p, r, n] = [await publicOf(-7, await spki(ec), webcrypto.subtle), await publicOf(-257, await spki(rsa), webcrypto.subtle), await publicOf(-8, new Uint8Array(44), webcrypto.subtle)];
  check(p.length === 70 && p[0] === 1 && p[3] === 4 && r[0] === 2 && r[1] + 256 * r[2] === 256 && r.at(-1) === 1 && n === null,
    'a passkey\'s public half: P-256 as its point, RSA as its modulus and exponent, nothing else');
  const kept = new Map();
  const storage = { getItem: (k) => kept.get(k) ?? null, setItem: (k, v) => kept.set(k, v) };
  const yes = saidYes(storage);
  const [ada, bo] = [new Uint8Array(16).fill(1), new Uint8Array(16).fill(2)];
  yes.add('a.example', ada);
  const once = yes.has('a.example', ada) && !yes.has('a.example', bo) && !yes.has('__proto__', ada) && yes.of(ada).join() === 'a.example';
  yes.drop('a.example');
  storage.setItem('vy-id-sajter', '[1');
  check(once && !yes.has('a.example', ada), 'a yes is one account\'s, for one site, and can be taken back');
  const [CLAUDES, OPENAIS] = ['/api/mcp/auth_callback', '/connector_platform_oauth_redirect'];
  check(known('claude.ai', CLAUDES) === 'Claude' && known('claude.com', CLAUDES) === 'Claude' && known('claude.ai.evil.example', CLAUDES) === null
    && known('evilclaude.ai', CLAUDES) === null && known('sidor.claude.ai', CLAUDES) === null && known('claude.ai', '/logout?returnTo=x') === null
    && known('claude.ai', `${CLAUDES}/../x`) === null && known('chatgpt.com', OPENAIS) === 'ChatGPT' && known('chatgpt.com', '/share/x') === null
    && known('localhost', '/x') !== null && known('localhost.evil.example', '/x') === null,
  'an assistant is called by its name only at its own host');
  check(assistantIn(`?assistent=${'0f'.repeat(16)}`)?.length === 16 && assistantIn('?assistent=0f') === null && assistantIn('') === null, 'an assistant\'s request in the address');
  check(commandFor('https://a.example/_vy/mcp', 'vybk_0f') === 'claude mcp add --transport http vy https://a.example/_vy/mcp --header "Authorization: Bearer vybk_0f"', 'the line with the link and the key');
  const bytes = randomBytes(200);
  check(Buffer.compare(Buffer.from(fromUrl(toUrl(new Uint8Array(bytes)))), bytes) === 0, 'base64 for URLs, there and back');
}

// ---- two sites -----------------------------------------------------------------------

const [portA, portB] = [await freePort(), await freePort()];
const [hostA, hostB] = [`localhost:${portA}`, `localhost:${portB}`];
const hello = JSON.parse(readFileSync(join(root, 'conformance/manifests/hello.json')));
const page = (host) => ({
  name: 'fraga',
  draft: {
    ...hello, abi: '1.4', name: 'Fråga', memory_max: 2,
    summary: 'Frågar vem användaren är på tangenten I, och visar svaren som streck.',
    capabilities: { net: { origins: [`http://${host}`] }, identity: {} },
  },
  wasm: eventPage({ idSign: true }),
});
// A page somebody publishes: it counts its keys and remembers them.
const kept = {
  name: 'raknare',
  draft: { ...hello, name: 'Räknare', memory_max: 2, summary: 'Räknar tangenter och minns dem.', capabilities: { storage: { quota_kb: 1 } } },
  wasm: keptPage(),
};
const [siteA, siteB] = [servedSite([], [page(hostA), kept]), servedSite([], [page(hostB)])];
const dirs = [mkdtempSync(join(tmpdir(), 'vy-konto-a-')), mkdtempSync(join(tmpdir(), 'vy-konto-b-'))];
const profile = mkdtempSync(join(tmpdir(), 'vy-konto-chrome-'));
let [serveA, serveB, chrome] = [];
try {
  // It shows people's pages, and its build service does not answer.
  serveA = await startServe(siteA, portA, { idDir: join(dirs[0], 'id'), hostName: hostA, owners: 'ada_l', args: ['--sidor-browser', '--bygg-url', 'http://127.0.0.1:9'] });
  const known = (await (await fetch(`http://127.0.0.1:${portA}/.well-known/vy-id`)).text()).split('\n').find((l) => l.startsWith('vy-id1 '));
  serveB = await startServe(siteB, portB, { idDir: dirs[1], hostName: hostB, trust: known });
  console.log(`the accounts at ${hostA}, another site at ${hostB} that takes them`);

  const args = ['--headless=new', '--disable-gpu', '--no-first-run', '--no-default-browser-check', '--remote-debugging-port=0', `--user-data-dir=${profile}`, 'about:blank'];
  if (process.getuid?.() === 0 || process.env.CI === 'true') args.unshift('--no-sandbox');
  chrome = spawn(process.env.CHROME ?? 'google-chrome', args, { stdio: ['ignore', 'ignore', 'pipe'] });
  const browserWs = await new Promise((ok, fail) => {
    let err = '';
    const timer = setTimeout(() => fail(new Error(`Chrome did not start:\n${err}`)), 30000);
    chrome.stderr.on('data', (d) => {
      err += d;
      const m = err.match(/DevTools listening on (ws:\/\/\S+)/);
      if (m) { clearTimeout(timer); ok(m[1]); }
    });
  });
  const http = browserWs.replace(/^ws:\/\/([^/]+)\/.*$/, 'http://$1');
  const target = (await (await fetch(`${http}/json/list`)).json()).find((t) => t.type === 'page');
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((ok, fail) => { ws.onopen = ok; ws.onerror = fail; });
  let next = 1;
  const waiting = new Map();
  const went = [];
  const requests = [];
  ws.onmessage = (m) => {
    const msg = JSON.parse(m.data);
    waiting.get(msg.id)?.(msg);
    waiting.delete(msg.id);
    if (msg.method === 'Network.requestWillBeSent') requests.push(msg.params.request.url);
    if (msg.method === 'Page.frameNavigated') went.push(msg.params.frame.url + (msg.params.frame.urlFragment ?? ''));
  };
  const send = (method, params = {}) => new Promise((ok, fail) => {
    const id = next++;
    waiting.set(id, (msg) => (msg.error ? fail(new Error(`${method}: ${msg.error.message}`)) : ok(msg.result)));
    ws.send(JSON.stringify({ id, method, params }));
  });
  const evaluate = async (expression) => {
    const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    return r.result.value;
  };
  const BAR = 44;
  await send('Page.enable');
  await send('Emulation.setDeviceMetricsOverride', { width: 800, height: 600 + BAR, deviceScaleFactor: 1, mobile: false });
  await send('Emulation.setFocusEmulationEnabled', { enabled: true });
  await send('WebAuthn.enable');
  const device = (transport) => send('WebAuthn.addVirtualAuthenticator', {
    options: { protocol: 'ctap2', transport, hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true },
  }).then((r) => r.authenticatorId);
  const phone = await device('internal');

  /** What the tab shows: the login and account page, or a page's row. */
  const seen = () => evaluate(`(() => {
    const m = document.getElementById('konto') ?? document.getElementById('bygg');
    const b = document.getElementById('vy-id');
    return { at: location.host + location.pathname, search: location.search, hash: location.hash,
      state: m?.dataset.state ?? document.body?.dataset.state ?? '', h1: m?.querySelector('h1')?.textContent ?? '',
      said: (document.getElementById('vad') ?? document.getElementById('vy-status'))?.textContent ?? '',
      box: b?.textContent ?? '', id: document.getElementById('vy')?.dataset.idState ?? '', text: m?.textContent ?? '',
      buttons: [...((m ?? b)?.querySelectorAll('button') ?? [])].map((x) => x.textContent) };
  })()`).catch(() => ({ at: '', search: '', hash: '', state: '', h1: '', said: '', box: '', id: '', text: '', buttons: [] }));
  const until = async (f, ms = 20000) => {
    let s = await seen();
    for (const end = Date.now() + ms; !f(s) && Date.now() < end; await sleep(60)) s = await seen();
    return s;
  };
  const open = async (url) => {
    await send('Page.navigate', { url });
    await sleep(150);
  };
  const press = async (label) => {
    const find = `[...document.querySelectorAll('main button, #vy-id button, main summary')].find((x) => x.textContent === ${JSON.stringify(label)} && !x.disabled)`;
    for (const end = Date.now() + 10000; Date.now() < end; await sleep(80)) if (await evaluate(`!!${find}`).catch(() => false)) break;
    const at = await evaluate(`(() => { const b = ${find}; if (!b) return null; b.scrollIntoView({ block: 'center' });
      const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
    if (!at) {
      check(false, `there is a button "${label}": ${JSON.stringify(await seen())}`);
      return;
    }
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: at[0] - 5, y: at[1] });
    await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: at[0], y: at[1], button: 'left', buttons: 1, clickCount: 1 });
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: at[0], y: at[1], button: 'left', buttons: 0, clickCount: 1 });
  };
  const type = async (text) => {
    await evaluate("(() => { const n = document.getElementById('namn'); n.focus(); n.select(); })()");
    await send('Input.insertText', { text });
  };
  const picture = async (name) => {
    if (!dump) return;
    mkdirSync(dump, { recursive: true });
    for (const [size, width, height] of [['dator', 1100, 760], ['telefon', 390, 844]]) {
      await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
      await sleep(150);
      writeFileSync(join(dump, `${name}-${size}.png`), Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64'));
    }
    await send('Emulation.setDeviceMetricsOverride', { width: 800, height: 600 + BAR, deviceScaleFactor: 1, mobile: false });
  };
  const inRow = (name) => (s) => s.state === 'running' && s.box.includes(`Inloggad som ${name}`);

  // ---- an account, made in the browser ----
  await open(`http://${hostA}/webb/fraga`);
  let s = await until((x) => x.buttons.includes('Logga in'));
  check(s.buttons.join() === 'Logga in', `a guest on the site with the accounts: ${s.buttons.join(', ')} (${s.state})`);
  await press('Logga in');
  s = await until((x) => x.state === 'ute');
  check(s.at === `${hostA}/logga-in` && s.buttons.includes('Skapa konto'), `Logga in went to ${s.at}: ${s.buttons.join(', ')}`);
  await picture('logga-in');
  await type('9x');
  await press('Skapa konto');
  s = await until((x) => x.said.startsWith('Namnet ska'));
  check(s.said.startsWith('Namnet ska'), `a name that is none: "${s.said}"`);
  await type('Ada_L');
  await press('Skapa konto');
  s = await until(inRow('ada_l'));
  check(s.at === `${hostA}/webb/fraga` && inRow('ada_l')(s), `made, and back on the page: ${s.at}, "${s.box}" ${s.said}`);

  // ---- another site: asked once ----
  await open(`http://${hostB}/webb/fraga`);
  s = await until((x) => x.buttons.includes('Logga in'));
  check(s.at.startsWith(hostB) && s.buttons.join() === 'Logga in', `a guest on the other site: ${s.buttons.join(', ')}`);
  await press('Logga in');
  s = await until((x) => x.state === 'frågar');
  check(s.at === `${hostA}/logga-in` && s.said.includes(hostB) && s.text.includes('ada_l') && s.buttons.slice(0, 2).join() === 'Fortsätt som ada_l,Nej',
    `asked once at ${s.at}: "${s.said}" [${s.buttons.join(', ')}]`);
  await picture('fortsatt');
  went.length = 0;
  await press('Fortsätt som ada_l');
  s = await until(inRow('ada_l'));
  check(s.at === `${hostB}/webb/fraga` && s.hash === '' && inRow('ada_l')(s), `back on ${s.at}${s.hash}: "${s.box}" ${s.said}`);
  const pass = went.map((u) => u.match(/#vy-pass=([\w-]+)/)?.[1]).find(Boolean);

  // ---- its pages may know who the user is: that was the yes ----
  const key = async (type) => send('Input.dispatchKeyEvent', { type, code: 'KeyI', key: 'i', windowsVirtualKeyCode: 73 });
  await key('rawKeyDown');
  await key('keyUp');
  await sleep(1500);
  s = await seen();
  const px = await evaluate(`(() => { const c = document.getElementById('vy'); const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
    let s = ''; for (let i = 0; i < d.length; i += 0x8000) s += String.fromCharCode.apply(null, d.subarray(i, i + 0x8000)); return btoa(s); })()`);
  const bars = eventBars(Buffer.from(px, 'base64'), 800);
  check(bars[9] === 100 && bars[10] > 150 && s.id !== 'asking', `the page there got ID_SIGNED, ${bars[10]} bytes, and nobody was asked again`);

  // ---- the second time nobody is asked ----
  await press('Logga ut');
  await until((x) => x.buttons.join() === 'Logga in');
  went.length = 0;
  await press('Logga in');
  s = await until(inRow('ada_l'));
  check(s.at === `${hostB}/webb/fraga` && inRow('ada_l')(s), `logged out and in again on the other site, with one press: "${s.box}"`);

  // ---- a pass is good once, for one browser and one site ----
  if (pass) {
    await press('Logga ut');
    await until((x) => x.buttons.join() === 'Logga in');
    await open(`http://${hostB}/webb/fraga#vy-pass=${pass}`);
    await evaluate('location.reload()');
    await sleep(1500);
    s = await until((x) => x.state === 'running' && x.buttons.length > 0);
    check(s.buttons.join() === 'Logga in' && s.hash === '', `an old pass in the address logs nobody in: ${s.buttons.join(', ')} ${s.hash}`);
  } else {
    console.log(`  info   the pass was not seen in ${went.length} navigations`);
  }

  // ---- no is no ----
  await open(`http://${hostA}/konto`);
  s = await until((x) => x.state === 'konto' && x.buttons.includes('Fråga mig igen'));
  check(s.h1 === 'ada_l' && s.text.includes(hostB) && s.buttons.includes('Fråga mig igen'), `the account: ${s.buttons.join(', ')}`);
  await picture('konto');
  await press('Fråga mig igen');
  await until((x) => x.state === 'konto' && !x.buttons.includes('Fråga mig igen'));
  await open(`http://${hostB}/webb/fraga`);
  await until((x) => x.buttons.join() === 'Logga in');
  await press('Logga in');
  await until((x) => x.state === 'frågar');
  await press('Nej');
  s = await until((x) => x.state === 'nej');
  check(s.at === `${hostA}/logga-in` && s.said === `${hostB} fick inte veta vem du är.`, `Nej goes nowhere: "${s.said}"`);
  await evaluate("document.querySelector('main a').click()");
  s = await until((x) => x.at === `${hostB}/webb/fraga` && x.state === 'running' && x.buttons.length > 0);
  check(s.at === `${hostB}/webb/fraga` && s.buttons.join() === 'Logga in' && s.hash === '', `Nej: back on ${s.at} as a guest`);

  // ---- a yes to a question that was not seen ----
  // The question under another window, or in a tab behind, and uncovered by
  // the first press of a double click: the second finds no button to press.
  await press('Logga in');
  await until((x) => x.state === 'frågar' && x.buttons.length > 0);
  const yesIs = `[...document.querySelectorAll('main button')].find((b) => b.textContent.startsWith('Fortsätt som')).disabled`;
  await sleep(900);
  const ready = await evaluate(yesIs);
  const covered = await evaluate(`(() => { window.dispatchEvent(new Event('blur')); window.dispatchEvent(new Event('focus')); return ${yesIs}; })()`);
  const hidden = await evaluate(`(async () => {
    Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
    await new Promise((r) => setTimeout(r, 1200));
    const behind = ${yesIs};
    delete document.visibilityState;
    document.dispatchEvent(new Event('visibilitychange'));
    const uncovered = ${yesIs};
    await new Promise((r) => setTimeout(r, 900));
    return [behind, uncovered, ${yesIs}];
  })()`);
  check(ready === false && covered === true && hidden.join() === 'true,true,false', `the yes is off until the question has been seen for 0.7 s: ${ready}, ${covered}, ${hidden}`);

  await open(`http://${hostB}/webb/fraga`);
  await until((x) => x.state === 'running');

  // ---- a site that lies about where it is ----
  const lied = await evaluate(`fetch('http://${hostA}/_vy/id/pass', { method: 'POST', body: new Uint8Array(200) }).then((r) => r.status, () => 'blocked')`);
  check(lied === 'blocked', `another site's page asks for a pass itself: ${lied}`);
  await open(`http://${hostA}/logga-in?sajt=evil.example%2Fx&kod=ABCD2345`);
  s = await until((x) => x.state === 'konto' || x.state === 'frågar');
  check(s.state === 'konto', `a site that is no host is no site: the ${s.state} page`);
  const framed = await fetch(`http://127.0.0.1:${portA}/logga-in`, { headers: { Host: hostA } });
  const csp = framed.headers.get('content-security-policy') ?? '';
  check(csp.includes("frame-ancestors 'none'") && csp.includes("script-src 'self'") && !csp.includes('unsafe-inline')
    && framed.headers.get('cache-control')?.includes('no-cache'), `/logga-in: ${csp}; ${framed.headers.get('cache-control')}`);

  // ---- the link and the key for an assistant ----
  await open(`http://${hostA}/bygg`);
  s = await until((x) => x.state === 'inne');
  check(s.state === 'inne' && s.text.includes(`http://${hostA}/_vy/mcp`) && s.text.includes('Byggtjänsten är inte igång'),
    `/bygg: ${s.state}, the link is there, and that nothing is built just now`);
  await picture('bygg');
  await press('Hämta min nyckel');
  s = await until((x) => /vybk_[0-9a-f]{64}/.test(x.text));
  const made = s.text.match(/vybk_[0-9a-f]{64}/)?.[0] ?? '';
  const mcp = (bearer, body) => fetch(`http://127.0.0.1:${portA}/_vy/mcp`, {
    method: 'POST', headers: { Authorization: `Bearer ${bearer}`, 'Content-Type': 'application/json', Accept: 'application/json, text/event-stream' }, body: JSON.stringify(body),
  });
  const tools = await mcp(made, { jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'prov', version: '1' } } });
  check(tools.status === 200 && (await tools.json()).result?.serverInfo, `an assistant with the key: ${tools.status}`);
  await picture('bygg-nyckel');
  // An assistant that asks, as claude.ai does: from its own page to ours, and back.
  const CALLBACK = 'https://claude.ai/api/mcp/auth_callback';
  const ask = async (callback) => {
    const reg = await (await fetch(`http://127.0.0.1:${portA}/_vy/mcp/register`, { method: 'POST', body: JSON.stringify({ redirect_uris: [callback] }) })).json();
    return `http://${hostA}/_vy/mcp/authorize?${new URLSearchParams({ response_type: 'code', client_id: reg.client_id, redirect_uri: callback, code_challenge: 'E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM', code_challenge_method: 'S256', state: 'x' })}`;
  };
  await open(await ask(CALLBACK));
  s = await until((x) => x.state === 'assistent' && x.buttons.includes('Tillåt'));
  check(s.h1 === 'Koppla Claude?' && s.text.includes('claude.ai') && s.buttons.slice(0, 2).join() === 'Tillåt,Nej', `an assistant asks: "${s.h1}" [${s.buttons.join(', ')}]`);
  await picture('koppla');
  await send('Network.enable');
  await send('Network.setBlockedURLs', { urls: ['https://claude.ai/*'] });
  went.length = 0;
  let asked = null;
  requests.length = 0;
  await press('Tillåt');
  for (const end = Date.now() + 10000; !asked && Date.now() < end; await sleep(100)) asked = requests.find((u) => u.startsWith(CALLBACK));
  check(/[?&]code=vyac_/.test(asked ?? '') && asked.includes('state=x'), `Tillåt: back to ${asked?.split('=')[0]}=… with its state`);
  // claude.ai is not reached from here: its error page is in before the next address, or it takes that one's place.
  for (const end = Date.now() + 5000; Date.now() < end; await sleep(100)) if ((await evaluate('location.protocol').catch(() => '')) === 'chrome-error:') break;
  await sleep(300);
  await open(await ask('https://evil.example/tillbaka'));
  s = await until((x) => x.state === 'assistent' && x.buttons.includes('Tillåt'));
  check(s.h1 === 'Koppla en assistent?' && s.text.includes('Vi känner inte igen evil.example'), `one nobody knows is said to be: "${s.said}" ${s.state} ${s.at}`);
  await open(`http://${hostA}/bygg`);
  s = await until((x) => x.state === 'inne' && x.buttons.includes('Ta bort'));
  check(s.text.includes('claude.ai') && !s.text.includes('evil.example') && s.buttons.filter((b) => b === 'Ta bort').length === 2, `both are listed: ${s.buttons.join(', ')}`);

  // ---- a page somebody has published, in the browser ----
  const file = join(dirs[0], 'bo.identity');
  vyId(['register', hostA, 'bo_ek', '--file', file]);
  const at = (path, body) => fetch(`http://127.0.0.1:${portA}${path}`, { method: 'POST', body }).then(async (r) => ({ status: r.status, body: new Uint8Array(await r.arrayBuffer()) }));
  const nonce = (await at('/_vy/id/nonce', Uint8Array.of(1))).body.slice(1, 89);
  const yes = Buffer.from(vyId(['assert', `vy://${hostA}`, Buffer.from(nonce).toString('hex'), '--file', file]).trim(), 'hex');
  const ticket = (await at('/_vy/sidor/open', new Uint8Array([1, ...nonce, ...yes]))).body.slice(1, 33);
  const token = (await at('/_vy/sidor/create', new Uint8Array([1, ...ticket]))).body.slice(1, 33);
  const key64 = readFileSync(join(siteA.dir, 'dev.key.pub'), 'utf8').match(/[0-9a-f]{64}/)[0];
  const up = await at('/_vy/sidor/upload/raknare', new Uint8Array([1, ...token, ...Buffer.from(key64, 'hex'), ...readFileSync(join(siteA.dir, 'raknare.vyp'))]));
  const link = new TextDecoder().decode(up.body).trim();
  check(up.status === 200 && link === `http://${hostA}/~bo-ek/raknare`, `published: ${up.status} ${link}`);

  // ---- every page there has been, for the site's owner ----
  await open(`http://${hostA}/alla`);
  s = await until((x) => x.state === 'alla');
  check(s.h1 === 'Alla sidor och spel' && s.text.includes('bo_ek, utlagd här') && s.text.includes('sajtens egen'), `/alla: "${s.said}"`);
  await evaluate("document.querySelector('input[name=adress]').value = 'spel.example/natt'");
  await press('Lägg till');
  s = await until((x) => x.said.includes('ingen adress'));
  check(s.said.includes('https://'), `what is no address is told so: "${s.said}"`);
  await evaluate("document.querySelector('input[name=adress]').value = 'https://spel.example/webb/natt Natten'");
  await press('Lägg till');
  s = await until((x) => x.text.includes('Natten') && x.buttons.includes('Stryk'));
  check(s.text.includes('på en annan server'), 'one on another server is written in');
  await picture('alla');
  await press('Stryk');
  s = await until((x) => !x.text.includes('Natten'));
  check(!s.buttons.includes('Stryk'), 'and struck out');
  const pressed = async (code, n) => { for (let i = 0; i < n; i++) { for (const t of ['rawKeyDown', 'keyUp']) await send('Input.dispatchKeyEvent', { type: t, code, key: 'a', windowsVirtualKeyCode: 65 }); } };
  const count = async () => {
    const px2 = await evaluate(`(() => { const c = document.getElementById('vy'); const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
      let s = ''; for (let i = 0; i < d.length; i += 0x8000) s += String.fromCharCode.apply(null, d.subarray(i, i + 0x8000)); return btoa(s); })()`);
    return keptBars(Buffer.from(px2, 'base64'), 800);
  };
  await open(link);
  s = await until((x) => x.state === 'running');
  const by = await evaluate("document.querySelector('.by')?.textContent ?? ''");
  await pressed('KeyA', 3);
  await sleep(1500);
  const first = await count();
  await picture('en-anvandares-sida');
  await open(link);
  await until((x) => x.state === 'running');
  await sleep(500);
  const again = await count();
  await open(`http://${hostA}/webb/raknare`);
  await until((x) => x.state === 'running');
  await sleep(500);
  const sites = await count();
  check(s.state === 'running' && by === 'av bo_ek' && s.buttons.length === 0, `${link}: ${s.state}, "${by}", and no login in its row`);
  check(first[0] === 3 && again[0] === 3 && sites[0] === 0, `it remembers its own (${first} and ${again}), and the site's page of the same name does not have it (${sites})`);

  // ---- one more passkey, and the first removed ----
  await open(`http://${hostA}/konto`);
  await until((x) => x.state === 'konto');
  await press('Lägg till en passnyckel');
  s = await until((x) => x.said.startsWith('Den här enheten har redan'));
  check(s.said.startsWith('Den här enheten har redan'), `the same device again: "${s.said}"`);
  await send('WebAuthn.setAutomaticPresenceSimulation', { authenticatorId: phone, enabled: false });
  const second = await device('usb');
  await press('Lägg till en passnyckel');
  s = await until((x) => x.buttons.filter((b) => b === 'Ta bort').length === 2, 30000);
  check(s.buttons.filter((b) => b === 'Ta bort').length === 2, `two passkeys: ${s.buttons.join(', ')} "${s.said}"`);
  await send('WebAuthn.removeVirtualAuthenticator', { authenticatorId: second });
  await send('WebAuthn.setAutomaticPresenceSimulation', { authenticatorId: phone, enabled: true });

  // ---- somebody else logs in here while the page shows ada_l ----
  const keysHere = await send('WebAuthn.getCredentials', { authenticatorId: phone });
  const became = await evaluate(`(async () => {
    const from = document.querySelector('script[type=module]').src;
    const { passkeys } = await import(from);
    const { webId, idbStore } = await import(new URL('vy-webb.mjs', from));
    const id = webId({ origin: location.origin, host: location.host, store: idbStore() });
    await id.end();
    const made = await passkeys({ id, host: location.host }).register('cia_k');
    return [made.ok, (await id.who())?.name];
  })()`);
  await press('Ta bort kontot');
  await press('Ta bort kontot för alltid');
  s = await until((x) => x.said.startsWith('Någon annan'));
  check(became.join() === 'true,cia_k' && s.h1 === 'ada_l' && s.said.startsWith('Någon annan har loggat in här'), `${became[1]} logged in, and ada_l's page removes nobody: "${s.said}"`);
  await open(`http://${hostA}/konto`);
  s = await until((x) => x.state === 'konto');
  check(s.h1 === 'cia_k', `the account that is open is there still: ${s.h1}`);
  const before = new Set(keysHere.credentials.map((c) => c.credentialId));
  for (const c of (await send('WebAuthn.getCredentials', { authenticatorId: phone })).credentials) {
    if (!before.has(c.credentialId)) await send('WebAuthn.removeCredential', { authenticatorId: phone, credentialId: c.credentialId });
  }

  // ---- logged out, and in with the passkey ----
  await press('Logga ut');
  s = await until((x) => x.state === 'ute');
  check(s.state === 'ute', `logged out: ${s.h1}`);
  await press('Logga in med passnyckel');
  s = await until((x) => x.state === 'konto');
  check(s.state === 'konto' && s.h1 === 'ada_l', `in with the passkey: ${s.h1} "${s.said}"`);
  // The person says no to the device.
  await press('Logga ut');
  await until((x) => x.state === 'ute');
  await send('WebAuthn.setUserVerified', { authenticatorId: phone, isUserVerified: false });
  await press('Logga in med passnyckel');
  s = await until((x) => x.said.startsWith('Det avbröts') || x.state === 'konto', 130000);
  check(s.state === 'ute' && s.said.startsWith('Det avbröts'), `without the person's finger or code: ${s.state}, "${s.said}"`);
  await send('WebAuthn.setUserVerified', { authenticatorId: phone, isUserVerified: true });

  // ---- taken into the program VyberWeb with a code ----
  await press('Logga in med passnyckel');
  await until((x) => x.state === 'konto');
  await press('Använd kontot i programmet');
  s = await until((x) => x.buttons.includes('Ny kod'));
  const written = await evaluate(`document.querySelector('.code')?.textContent ?? ''`);
  await picture('koden');
  check(/^ada_l\+[A-Z2-9]{8}$/.test(written), `the name to write in the program: ${written.replace(/.{4}$/, '....')}`);
  const inProgram = (name) => {
    try {
      return vyId(['register', hostA, name, '--file', join(dirs[1], 'ada.id')]);
    } catch (e) {
      return String(e.stderr);
    }
  };
  const [wrong, right, twice] = [inProgram('ada_l+AAAAAAAA'), inProgram(written), inProgram(written)];
  check(wrong.includes('code') && /ada_l/.test(right) && !right.includes('error') && twice.includes('code'),
    `another code: "${wrong.trim().split('\n')[0]}"; this one: "${right.trim().split('\n')[0]}"; again: "${twice.trim().split('\n')[0]}"`);
  await open(`http://${hostA}/konto`);
  s = await until((x) => x.state === 'konto');
  check(s.h1 === 'ada_l' && s.buttons.includes('Byt lösenord'), `it has a password now, which can be changed: ${s.buttons.join(', ')}`);
  // A new one, for whoever forgot it or lost the identity: the old identity is nobody's.
  await press('Byt lösenord');
  await until((x) => x.buttons.includes('Ny kod'));
  const newer = await evaluate(`document.querySelector('.code')?.textContent ?? ''`);
  const anew = vyId(['register', hostA, newer, '--file', join(dirs[1], 'ada-2.id')], 'en annan fras om björnar');
  const renewed = (file) => {
    try {
      return vyId(['renew', '--file', join(dirs[1], file)]);
    } catch (e) {
      return `error ${e.stderr}`;
    }
  };
  check(/ada_l/.test(anew) && renewed('ada.id').startsWith('error') && !renewed('ada-2.id').startsWith('error'), 'with another password the identity that was before is refused, and the new one is not');
  await press('Logga ut');
  await until((x) => x.state === 'ute');

  // ---- the account is removed ----
  await press('Logga in med passnyckel');
  await until((x) => x.state === 'konto');
  await press('Ta bort kontot');
  await press('Ta bort kontot för alltid');
  s = await until((x) => x.said === 'Kontot är borttaget.');
  check(s.said === 'Kontot är borttaget.' && s.state === 'ute', `removed: "${s.said}"`);
  await press('Logga in med passnyckel');
  s = await until((x) => x.said.includes('hör inte till') || x.state === 'konto');
  check(s.state === 'ute' && s.said.includes('hör inte till'), `its passkey opens nothing: "${s.said}"`);
  await type('ada_l');
  await press('Skapa konto');
  s = await until((x) => x.said.startsWith('Namnet är upptaget') || x.state !== 'ute');
  check(s.said.startsWith('Namnet är upptaget'), `nor is its name anybody's: "${s.said}"`);
  ws.close();
} catch (e) {
  check(false, `it ran to the end: ${e.stack}`);
} finally {
  if (chrome) {
    const gone = new Promise((ok) => { chrome.on('exit', ok); });
    chrome.kill('SIGTERM');
    await Promise.race([gone, sleep(8000)]);
    chrome.kill('SIGKILL');
  }
  await serveA?.close();
  await serveB?.close();
  siteA.close();
  siteB.close();
  await sleep(300);
  for (const d of [...dirs, profile]) {
    try { rmSync(d, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch {}
  }
}
console.log(failed ? `one login: ${failed} FAILED` : 'one login: all held');
process.exit(failed ? 1 : 0);
