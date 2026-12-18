// What both tests of W0 need: the repository's paths, the conformance
// cases W0 can run, the golden images, the client's own fuel numbers, and
// a small file server for the browser.

import { readFileSync, existsSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { Readable, pipeline } from 'node:stream';
import { createServer } from 'node:http';
import { execFileSync } from 'node:child_process';
import { inflateSync } from 'node:zlib';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const prov = resolve(dirname(fileURLToPath(import.meta.url)), '..');
export const root = resolve(prov, '../..');
// Where cargo puts what it builds: $CARGO_TARGET_DIR when it is set, and
// otherwise each workspace's own target. build.sh builds the core in the
// prov's workspace, and vy-cli is built in the root's.
const provTarget = process.env.CARGO_TARGET_DIR ?? join(prov, 'target');
const rootTarget = process.env.CARGO_TARGET_DIR ?? join(root, 'target');
export const coreWasm = process.env.VY_WEBB_CORE
  ?? join(provTarget, 'wasm32-unknown-unknown/release/vy_webb_prov.wasm');
export const vyCli = process.env.VY_CLI ?? join(rootTarget, 'debug/vy-cli');
export const pageWasm = (module) => join(root, 'target/wasm', `${module}.wasm`);

/**
 * The packages vy-proto's test `webb_w1_the_web_view_reads_a_package_as_the_client_does`
 * writes: signed and tampered with, the site's key file, and what the
 * client's Fetcher said about each (expected.json).
 */
export const packagesDir = join(root, 'target/webb-packages');

/** expected.json of packagesDir, or an exit with what to run. */
function expectedPackages() {
  const file = join(packagesDir, 'expected.json');
  if (!existsSync(file)) {
    console.error(`missing: ${file}\nrun cargo test -p vy-proto webb_w1`);
    process.exit(2);
  }
  return JSON.parse(readFileSync(file, 'utf8'));
}

/**
 * A padded package as vy-proto's test made it (`padded` in
 * webb_package.rs): the package `from` and a zstd skippable frame of zeros
 * after it, `total` bytes in all. The test writes how to make it and the
 * hash of the bytes it compared, not the bytes (granskning 0128).
 */
export function paddedBytes(from, total) {
  const out = new Uint8Array(total);
  out.set(paddingHead(from, total), 0);
  return out;
}

/** `from` and the skippable frame's header: magic, then the zeros' length. */
function paddingHead(from, total) {
  const head = new Uint8Array(from.length + 8);
  head.set(from, 0);
  const header = new DataView(head.buffer, from.length, 8);
  header.setUint32(0, 0x184d2a50, true);
  header.setUint32(4, total - from.length - 8, true);
  return head;
}

/** The same bytes as paddedBytes, as a stream that never holds them all. */
function paddedStream(from, total) {
  return Readable.from((function* chunks() {
    yield paddingHead(from, total);
    const zeros = new Uint8Array(1 << 16);
    for (let left = total - from.length - 8; left > 0; left -= zeros.length) {
      yield left >= zeros.length ? zeros : zeros.subarray(0, left);
    }
  })());
}

/**
 * The cases of packagesDir, each with its bytes, or an exit with what to
 * run. A padded case's bytes are made here and held to the hash of those
 * vy-proto's test gave the client and package.rs.
 */
export function packageCases() {
  const cases = expectedPackages();
  return Object.entries(cases).map(([name, c]) => {
    let bytes;
    if (c.padded) {
      bytes = paddedBytes(readFileSync(join(packagesDir, `${c.padded.from}.vyp`)), c.padded.total);
      const hash = createHash('sha256').update(bytes).digest('hex');
      if (hash !== c.padded.sha256) throw new Error(`${name}: made ${hash}, vy-proto compared ${c.padded.sha256}`);
    } else {
      bytes = new Uint8Array(readFileSync(join(packagesDir, `${name}.vyp`)));
    }
    return { name, ...c, bytes };
  });
}

/**
 * A key file of the packages' cases, by its name there (`vy-key` is the
 * one the site serves at /.well-known/vy-key): its bytes, as served.
 */
export const packageKeyFile = (name) => new Uint8Array(readFileSync(join(packagesDir, name)));

/** Exit with a message unless the files the tests need are built. */
export function needBuilt(modules) {
  const missing = [coreWasm, ...modules.map(pageWasm)].filter((p) => !existsSync(p));
  if (missing.length) {
    console.error(`missing: ${missing.join(', ')}\nrun tools/webb-prov/build.sh`);
    process.exit(2);
  }
}

// --- conformance/cases.toml, the subset the file uses -----------------------

function tokens(text) {
  const out = [];
  let i = 0;
  while (i < text.length) {
    const ch = text[i];
    if (/\s/.test(ch)) { i++; continue; }
    if (ch === '#') { while (i < text.length && text[i] !== '\n') i++; continue; }
    if ('[]{},='.includes(ch)) { out.push(ch); i++; continue; }
    if (ch === '"' || ch === "'") {
      const end = text.indexOf(ch, i + 1);
      out.push({ s: text.slice(i + 1, end) });
      i = end + 1;
      continue;
    }
    let j = i;
    while (j < text.length && !/[\s\[\]{},=#]/.test(text[j])) j++;
    out.push({ w: text.slice(i, j) });
    i = j;
  }
  return out;
}

function value(ts) {
  const t = ts.shift();
  if (t === '[') {
    const arr = [];
    while (ts[0] !== ']') {
      arr.push(value(ts));
      if (ts[0] === ',') ts.shift();
    }
    ts.shift();
    return arr;
  }
  if (t === '{') {
    const obj = {};
    while (ts[0] !== '}') {
      const k = ts.shift().w;
      ts.shift(); // =
      obj[k] = value(ts);
      if (ts[0] === ',') ts.shift();
    }
    ts.shift();
    return obj;
  }
  if (t.s !== undefined) return t.s;
  if (t.w === 'true') return true;
  if (t.w === 'false') return false;
  return Number(t.w);
}

/** Every [[case]] of conformance/cases.toml as an object. */
export function allCases() {
  const ts = tokens(readFileSync(join(root, 'conformance/cases.toml'), 'utf8'));
  const cases = [];
  while (ts.length) {
    const t = ts.shift();
    if (t === '[' && ts[0] === '[' && ts[1]?.w === 'case') {
      ts.splice(0, 4); // [ case ] ]
      cases.push({});
      continue;
    }
    if (t.w !== undefined && ts[0] === '=') {
      ts.shift();
      cases[cases.length - 1][t.w] = value(ts);
    }
  }
  return cases;
}

const KEYS = new Set(['name', 'module', 'width', 'height', 'scale', 'frames', 'semantic', 'events']);
const TAB = 43;

/** Why W0 cannot run a case, or null. */
export function unsupported(kase, extra = []) {
  for (const k of Object.keys(kase)) if (!KEYS.has(k) && !extra.includes(k)) return `key ${k}`;
  for (const e of kase.events ?? []) {
    if (e.after_frames !== undefined) return 'after_frames';
    if (!['pointer_move', 'pointer_leave', 'scroll', 'key_down', 'key_up'].includes(e.kind)) {
      return `event ${e.kind}`;
    }
    if (e.code === TAB) return 'Tab (the host\'s focus)';
  }
  return null;
}

/**
 * The cases of these modules W0 cannot run, each with why: what a test
 * that runs `cases(modules, extra)` says it skipped.
 */
export function skippedCases(modules, extra = []) {
  return allCases()
    .filter((c) => modules.includes(c.module))
    .map((c) => ({ name: c.name, why: unsupported(c, extra) }))
    .filter((c) => c.why !== null);
}

/** One line for skipped cases ({name, why}): how many, which and why. */
export function skippedLine(skipped) {
  if (!skipped.length) return 'skipped: none';
  return `skipped ${skipped.length}: ${skipped.map((c) => `${c.name} (${c.why})`).join(', ')}`;
}

/**
 * The cases of these modules W0 can run, with the manifest's memory_max.
 * `extra`: keys the caller handles, as `resources` for a page read from
 * its package, which carries them.
 */
export function cases(modules, extra = []) {
  return allCases()
    .filter((c) => modules.includes(c.module) && !unsupported(c, extra))
    .map((c) => {
      const manifest = JSON.parse(readFileSync(join(root, 'conformance/manifests', `${c.module}.json`), 'utf8'));
      return { scale: 1, ...c, memoryMax: manifest.memory_max ?? 256 };
    });
}

// --- the client's numbers ----------------------------------------------------

/**
 * `vy-cli conformance --stats` for these case names: per case its frames,
 * costliest frame (number, from 1) and fuel, and last frame's fuel, as the
 * client counted them.
 */
export function clientStats(names) {
  if (!existsSync(vyCli)) {
    console.error(`no ${vyCli}: build it with cargo build -p vy-cli (or set VY_CLI)`);
    process.exit(2);
  }
  const prefixes = [...new Set(names.map((n) => n.split('-')[0]))];
  let text;
  try {
    text = execFileSync(vyCli, ['conformance', '--stats', '--root', root, ...prefixes], { encoding: 'utf8' });
  } catch (e) {
    text = e.stdout ?? '';
  }
  const stats = {};
  let current = null;
  for (const line of text.split('\n')) {
    const head = line.match(/^(ok|FAIL)\s+(\S+)/);
    if (head) { current = head[2]; continue; }
    const m = line.match(/frames\s+(\d+)\s+costliest\s+(\d+) fuel \(frame (\d+),.*last\s+(\d+)/);
    if (m && current) {
      stats[current] = { frames: +m[1], costliest: +m[2], costliestFrame: +m[3], last: +m[4] };
    }
  }
  return stats;
}

/** The same summary of a run's frame fuel (vy-cli `CaseStats::of`). */
export function summary(frames) {
  let best = 0;
  frames.forEach((f, i) => { if (f > frames[best]) best = i; });
  return { frames: frames.length, costliest: frames[best], costliestFrame: best + 1, last: frames[frames.length - 1] };
}

// --- golden images -----------------------------------------------------------

/** An 8-bit RGB or RGBA PNG without interlacing, as RGBA. */
export function decodePng(bytes) {
  const be = (i) => bytes.readUInt32BE(i);
  let width = 0, height = 0, type = 0;
  const idat = [];
  for (let i = 8; i < bytes.length;) {
    const n = be(i);
    const kind = bytes.toString('latin1', i + 4, i + 8);
    const data = bytes.subarray(i + 8, i + 8 + n);
    if (kind === 'IHDR') {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      type = data[9];
      if (data[8] !== 8 || data[12] !== 0 || ![2, 6].includes(type)) throw new Error('PNG kind not in W0');
    }
    if (kind === 'IDAT') idat.push(data);
    i += 12 + n;
  }
  const bpp = type === 6 ? 4 : 3;
  const raw = inflateSync(Buffer.concat(idat));
  const stride = width * bpp;
  const px = new Uint8Array(stride * height);
  for (let y = 0; y < height; y++) {
    const f = raw[y * (stride + 1)];
    const line = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
    for (let x = 0; x < stride; x++) {
      const a = x >= bpp ? px[y * stride + x - bpp] : 0;
      const b = y > 0 ? px[(y - 1) * stride + x] : 0;
      const c = x >= bpp && y > 0 ? px[(y - 1) * stride + x - bpp] : 0;
      let v = line[x];
      if (f === 1) v += a;
      else if (f === 2) v += b;
      else if (f === 3) v += (a + b) >> 1;
      else if (f === 4) {
        const p = a + b - c;
        const pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
        v += pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
      }
      px[y * stride + x] = v & 255;
    }
  }
  if (bpp === 4) return { width, height, data: px };
  const rgba = new Uint8Array(width * height * 4);
  for (let i = 0, j = 0; i < px.length; i += 3, j += 4) {
    rgba[j] = px[i]; rgba[j + 1] = px[i + 1]; rgba[j + 2] = px[i + 2]; rgba[j + 3] = 255;
  }
  return { width, height, data: rgba };
}

/** The case's golden image. */
export function golden(name) {
  return decodePng(readFileSync(join(root, 'conformance/golden', `${name}.png`)));
}

/** Pixels that differ in any channel, as vy_render::diff_ratio counts them. */
export function differing(a, golden) {
  let n = 0;
  for (let i = 0; i < golden.data.length; i += 4) {
    if (a[i] !== golden.data[i] || a[i + 1] !== golden.data[i + 1]
      || a[i + 2] !== golden.data[i + 2] || a[i + 3] !== golden.data[i + 3]) n++;
  }
  return n;
}

// --- a file server for the page ----------------------------------------------

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.mjs': 'text/javascript',
  '.wasm': 'application/wasm',
  '.json': 'application/json',
  // The client's media type for a package (SPEC-7.2.1), and the key file.
  '.vyp': 'application/vy-package+zstd',
  '': 'text/plain; charset=utf-8',
};

/** Serve the web view on 127.0.0.1: web/, the core, pages, manifests, packages and the key file. */
export function serve(port = 0) {
  const route = (url) => {
    const path = decodeURIComponent(new URL(url, 'http://x').pathname);
    if (path === '/' || path === '/index.html') return join(prov, 'web/index.html');
    if (path === '/vy-webb.mjs') return join(prov, 'web/vy-webb.mjs');
    if (path === '/vy-webb-worker.mjs') return join(prov, 'web/vy-webb-worker.mjs');
    if (path === '/vy_webb_prov.wasm') return coreWasm;
    if (path === '/.well-known/vy-key') return join(packagesDir, 'vy-key');
    // The cases' other key files, for the tests only (index.html's
    // vyWebb.packages): the glue reads them as it reads the site's.
    let k = path.match(/^\/keys\/(vy-key[a-z0-9-]*)$/);
    if (k) return join(packagesDir, k[1]);
    let m = path.match(/^\/pages\/([a-z0-9]+)\.wasm$/);
    if (m) return pageWasm(m[1]);
    m = path.match(/^\/packages\/([a-z0-9-]+)\.vyp$/);
    if (m) return join(packagesDir, `${m[1]}.vyp`);
    m = path.match(/^\/manifests\/([a-z0-9]+)\.json$/);
    if (m) return join(root, 'conformance/manifests', `${m[1]}.json`);
    return null;
  };
  // A padded package is made as it is sent, from the valid one: the
  // server never holds it, and stops when the reader does.
  const padded = existsSync(join(packagesDir, 'expected.json')) ? expectedPackages() : {};
  const server = createServer((req, res) => {
    const m = new URL(req.url, 'http://x').pathname.match(/^\/packages\/([a-z0-9-]+)\.vyp$/);
    const p = m && padded[m[1]]?.padded;
    if (p) {
      res.writeHead(200, { 'content-type': TYPES['.vyp'], 'cache-control': 'no-store' });
      pipeline(paddedStream(readFileSync(join(packagesDir, `${p.from}.vyp`)), p.total), res, () => {});
      return;
    }
    const file = route(req.url);
    if (!file || !existsSync(file)) {
      res.writeHead(404).end();
      return;
    }
    const base = file.slice(file.lastIndexOf('/') + 1);
    const ext = base.includes('.') ? base.slice(base.lastIndexOf('.')) : '';
    res.writeHead(200, { 'content-type': TYPES[ext] ?? 'application/octet-stream', 'cache-control': 'no-store' });
    res.end(readFileSync(file));
  });
  return new Promise((ok) => server.listen(port, '127.0.0.1', () => ok(server)));
}

// --- a WebAssembly module, written out ---------------------------------------

export const I32 = 0x7f;
export const F32 = 0x7d;
export const uleb = (n) => {
  const out = [];
  do {
    let b = n & 0x7f;
    n >>>= 7;
    if (n) b |= 0x80;
    out.push(b);
  } while (n);
  return out;
};
export const sleb = (n) => {
  const out = [];
  for (;;) {
    const b = n & 0x7f;
    n >>= 7;
    if ((n === 0 && !(b & 0x40)) || (n === -1 && b & 0x40)) {
      out.push(b);
      return out;
    }
    out.push(b | 0x80);
  }
};
export const name = (s) => [...uleb(s.length), ...Buffer.from(s)];
export const vec = (items) => [...uleb(items.length), ...items.flat()];
export const section = (id, body) => [id, ...uleb(body.length), ...body];
export const op = {
  i32: (v) => [0x41, ...sleb(v)],
  f32bits: (bits) => [0x43, bits & 0xff, (bits >>> 8) & 0xff, (bits >>> 16) & 0xff, bits >>> 24],
  call: (f) => [0x10, ...uleb(f)],
  drop: [0x1a],
  fill: [0xfc, 0x0b, 0x00],
  get: (l) => [0x20, ...uleb(l)],
  set: (l) => [0x21, ...uleb(l)],
  tee: (l) => [0x22, ...uleb(l)],
};

/**
 * A page: `imports` from `vy` (name and [params, results]), the six
 * exports with empty bodies but `frame`'s (the body of vy_frame, which
 * returns 0 after it), a memory of `pages`, optional data at an offset,
 * and `extra` to break it on purpose (`imports` of another kind, a start
 * function, a body of vy_init, `i32` locals for vy_frame, globals).
 */
export function page({ imports = [], frame = [], pages = 1, data = null, extra = {} }) {
  const types = [];
  const type = (params, results) => {
    const key = JSON.stringify([params, results]);
    let i = types.findIndex((t) => t.key === key);
    if (i < 0) {
      i = types.length;
      types.push({ key, bytes: [0x60, ...vec(params.map((p) => [p])), ...vec(results.map((r) => [r]))] });
    }
    return i;
  };
  const imps = imports.map(([n, params, results]) => [...name('vy'), ...name(n), 0x00, ...uleb(type(params, results))]);
  for (const raw of extra.imports ?? []) imps.push(raw(type));
  const fn = imps.length;
  const exports = [
    ['vy_init', [I32, I32, I32, F32], [I32], extra.init ?? op.i32(0)],
    ['vy_frame', [I32], [I32], [...frame, ...op.i32(0)]],
    ['vy_event', [I32, I32, I32, I32, I32], [I32], op.i32(0)],
    ['vy_resize', [I32, I32, F32], [], []],
    ['vy_suspend', [], [I32], op.i32(0)],
    ['vy_alloc', [I32], [I32], op.i32(0)],
  ];
  const funcs = exports.map(([, p, r]) => uleb(type(p, r)));
  const bodies = exports.map(([n, , , code]) => {
    const locals = n === 'vy_frame' && extra.frameLocals ? [0x01, ...uleb(extra.frameLocals), I32] : [0x00];
    const body = [...locals, ...code, 0x0b];
    return [...uleb(body.length), ...body];
  });
  const out = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
  out.push(...section(1, vec(types.map((t) => t.bytes))));
  if (imps.length) out.push(...section(2, vec(imps)));
  out.push(...section(3, vec(funcs)));
  out.push(...section(5, vec([[0x00, ...uleb(pages)]])));
  if (extra.globals) out.push(...section(6, vec(extra.globals)));
  out.push(...section(7, vec([
    ...exports.map(([n], i) => [...name(n), 0x00, ...uleb(fn + i)]),
    [...name('memory'), 0x02, 0x00],
  ])));
  if (extra.start) out.push(...section(8, uleb(fn)));
  out.push(...section(10, vec(bodies)));
  if (data) {
    const [at, bytes] = data;
    out.push(...section(11, vec([[0x00, ...op.i32(at), 0x0b, ...uleb(bytes.length), ...bytes]])));
  }
  return new Uint8Array(out);
}
