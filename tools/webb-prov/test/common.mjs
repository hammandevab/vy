// What both tests of W0 need: the repository's paths, the conformance
// cases W0 can run, the golden images, the client's own fuel numbers, and
// a small file server for the browser.

import {
  readFileSync, existsSync, mkdtempSync, mkdirSync, copyFileSync, writeFileSync, rmSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { createHash } from 'node:crypto';
import { Readable, pipeline } from 'node:stream';
import { createServer } from 'node:http';
import { execFileSync, spawn } from 'node:child_process';
import { inflateSync, gzipSync, zstdCompressSync, zstdDecompressSync } from 'node:zlib';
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
// W2: the site's tools, as `cargo build -p vy-publish -p vy-serve` builds them.
export const vyPublish = process.env.VY_PUBLISH ?? join(rootTarget, 'debug/vy-publish');
export const vyServe = process.env.VY_SERVE ?? join(rootTarget, 'debug/vy-serve');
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
  // Arena's room module beside it (W4, stage B), as build_modules.sh builds both.
  const rooms = modules.includes('arena') ? [join(root, 'target/rooms/arena.wasm')] : [];
  const missing = [coreWasm, ...modules.map(pageWasm), ...rooms].filter((p) => !existsSync(p));
  if (missing.length) {
    console.error(`missing: ${missing.join(', ')}\nrun tools/webb-prov/build.sh (and tools/build_modules.sh arena for its room)`);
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
const EVENTS = ['pointer_move', 'pointer_down', 'pointer_up', 'pointer_leave', 'scroll', 'key_down', 'key_up'];

/**
 * Why the web view's runner (vy-webb.mjs, runCase) cannot run a case, or
 * null. Since W2 it runs Tab and presses (the host's focus, in the core)
 * and `after_frames`.
 */
export function unsupported(kase, extra = []) {
  for (const k of Object.keys(kase)) if (!KEYS.has(k) && !extra.includes(k)) return `key ${k}`;
  for (const e of kase.events ?? []) {
    if (!EVENTS.includes(e.kind)) return `event ${e.kind}`;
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

/** A frame of the 3D layer's facit (docs/3d-lager/facit), which the owner has seen. */
export function facit(name) {
  return decodePng(readFileSync(join(root, 'docs/3d-lager/facit', name)));
}

/**
 * The share of the pixels of `a` (RGBA, as `want` is sized) that differ
 * from `want` by more than `step` in some colour channel: the measure
 * the facit holds a GPU to (crates/vy-cli/src/koncept3d_tests.rs,
 * LOOK_STEP 16 and LOOK_LIMIT 0.5 %, as SPEC-11.3.3 says for a GPU path).
 * 1 when the sizes differ.
 */
export function lookDiffers(a, want, step = 16) {
  if (a.width !== want.width || a.height !== want.height) return 1;
  let n = 0;
  for (let i = 0; i < want.data.length; i += 4) {
    if (Math.abs(a.data[i] - want.data[i]) > step || Math.abs(a.data[i + 1] - want.data[i + 1]) > step
      || Math.abs(a.data[i + 2] - want.data[i + 2]) > step) n++;
  }
  return n / (want.width * want.height);
}

/**
 * The figure (the robot) in each frame of the facit: a box around it, in
 * pixels (left, top, right, bottom), read off the pinned frames.
 */
export const FIGURE = { 'hopp.png': [606, 456, 674, 554], 'nara.png': [538, 236, 748, 588] };

/**
 * `img` as a path that lost the figure would draw it: in the figure's box
 * of the facit frame `want`, each pixel that is not grass there (green
 * over red by more than 30, and not below blue by more than 10) is
 * replaced by the pixel `dx` to its left, beside the box. In Hopp's frame
 * that is 2 646 pixels; by lookDiffers the facit without them is 0.255 %
 * from itself, and the near frame 3.5 %.
 */
export function withoutFigure(img, want, [x0, y0, x1, y1], dx = x1 - x0 + 12) {
  const out = { width: img.width, height: img.height, data: new Uint8Array(img.data) };
  for (let y = y0; y < y1; y++) {
    for (let x = x0; x < x1; x++) {
      const i = (y * want.width + x) * 4;
      const [r, g, b] = want.data.subarray(i, i + 3);
      if (g > r + 30 && g >= b - 10) continue;
      const j = (y * img.width + x - dx) * 4;
      out.data.set(img.data.subarray(j, j + 4), (y * img.width + x) * 4);
    }
  }
  return out;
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
    if (path === '/vy-webb-gl.mjs') return join(prov, 'web/vy-webb-gl.mjs');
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
  f32: (v) => {
    const b = Buffer.alloc(4);
    b.writeFloatLE(v);
    return [0x43, ...b];
  },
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
 * function, a body of vy_init or vy_alloc, `i32` locals for vy_frame, globals).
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
    ['vy_event', [I32, I32, I32, I32, I32], [I32], extra.event ?? op.i32(0)],
    ['vy_resize', [I32, I32, F32], [], []],
    ['vy_suspend', [], [I32], extra.suspend ?? op.i32(0)],
    ['vy_alloc', [I32], [I32], extra.alloc ?? op.i32(0)],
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

// --- W2: a site served by vy-serve, with the web view -----------------------

/** The viewer's files beside the core, as tools/publish_site.sh copies them. */
export const WEBB_FILES = ['viewer.mjs', 'vy-webb.mjs', 'vy-webb-worker.mjs', 'vy-webb-gl.mjs', 'webb.css', 'konto.mjs', 'konto.css', 'bygg.mjs'];

/**
 * A site as tools/publish_site.sh makes one, in a new directory: the
 * conformance drafts `names` signed with their modules from target/wasm,
 * `extra` pages ({ name, draft (an object), wasm (bytes) }) signed the
 * same way, the key file, and the web view's files under webb/ (the core
 * as vy-webb.wasm), each with its gzip. The key is made for the run and kept outside the site.
 * `close()` removes both.
 */
export function servedSite(names, extra = [], { origin = null, rooms = {} } = {}) {
  for (const tool of [vyPublish, vyServe]) {
    if (!existsSync(tool)) {
      console.error(`${tool} is not built: cargo build -p vy-publish -p vy-serve`);
      process.exit(2);
    }
  }
  const dir = mkdtempSync(join(tmpdir(), 'vy-webb-site-'));
  const work = mkdtempSync(join(tmpdir(), 'vy-webb-key-'));
  const key = join(work, 'site.key');
  const run = (...args) => execFileSync(vyPublish, args, { stdio: ['ignore', 'ignore', 'pipe'] });
  run('keygen', '--out', key);
  run('pubkey', '--key', key, '--out', join(dir, 'dev.key.pub'));
  for (const name of names) {
    // A page that finds its server at an address written into it (Arena)
    // gets the site's, as tools/publish_site.sh gives it (W4, stage B).
    const fit = origin && readFileSync(pageWasm(name)).includes('VY-SITE-ORIGIN ') ? ['--origin', origin] : [];
    mkdirSync(dirname(join(dir, `${name}.vyp`)), { recursive: true });
    run('build', '--manifest', join(root, 'conformance/manifests', `${name}.json`), '--module', pageWasm(name),
      ...fit, '--key', key, '--out', join(dir, `${name}.vyp`));
  }
  // Room modules beside their pages (docs/multiplayer/README.md).
  for (const [name, path] of Object.entries(rooms)) copyFileSync(path, join(dir, `${name}.room.wasm`));
  const publish = ({ name, draft, wasm, files = {} }) => {
    // A page in a directory (granskning 0145, fynd 1).
    for (const d of [dir, work]) mkdirSync(dirname(join(d, `${name}.vyp`)), { recursive: true });
    for (const [file, bytes] of Object.entries(files)) writeFileSync(join(work, file), bytes);
    writeFileSync(join(work, `${name}.json`), JSON.stringify(draft));
    writeFileSync(join(work, `${name}.wasm`), wasm);
    run('build', '--manifest', join(work, `${name}.json`), '--module', join(work, `${name}.wasm`),
      '--key', key, '--out', join(dir, `${name}.vyp`));
  };
  extra.forEach(publish);
  mkdirSync(join(dir, 'webb'));
  for (const f of WEBB_FILES) copyFileSync(join(prov, 'web', f), join(dir, 'webb', f));
  copyFileSync(coreWasm, join(dir, 'webb/vy-webb.wasm'));
  copyFileSync(join(prov, '../../crates/vy-audio/LICENSE-SADIE-II'), join(dir, 'webb/LICENSE-SADIE-II.txt'));
  // Each with its gzip, as publish_site.sh writes them.
  for (const f of [...WEBB_FILES, 'vy-webb.wasm', 'LICENSE-SADIE-II.txt']) {
    writeFileSync(join(dir, 'webb', `${f}.gz`), gzipSync(readFileSync(join(dir, 'webb', f)), { level: 9 }));
  }
  return {
    dir,
    /** Another page, or a new version of one, as in `extra`. */
    publish,
    close() {
      rmSync(dir, { recursive: true, force: true });
      rmSync(work, { recursive: true, force: true });
    },
  };
}

/** The entries of `vyp`, a package vy-publish built: the name and the bytes of each, the manifest first. */
export function unpacked(vyp) {
  const tar = zstdDecompressSync(vyp);
  const field = (h, from, to) => Buffer.from(h.subarray(from, to)).toString('latin1').replace(/[\0 ].*$/s, '');
  const entries = [];
  for (let at = 0; at + 512 <= tar.length;) {
    const h = tar.subarray(at, at + 512);
    if (h.every((b) => b === 0)) break;
    const size = parseInt(field(h, 124, 136), 8);
    entries.push([field(h, 0, 100), new Uint8Array(tar.subarray(at + 512, at + 512 + size))]);
    at += 512 + Math.ceil(size / 512) * 512;
  }
  if (entries[0]?.[0] !== 'manifest.cbor') throw new Error('repacked: no manifest first');
  return entries;
}

/**
 * `vyp`, a package vy-publish built, with its manifest's canonical CBOR
 * given to `edit` and the bytes it returns put in its place, packed again
 * as vy-manifest's `tar_write` and `pack` pack one: packages vy-publish
 * does not make, for the signature's part in the web view's grant
 * (granskning 0145, fynd 4).
 */
export function repacked(vyp, edit) {
  const entries = unpacked(vyp);
  entries[0][1] = edit(entries[0][1]);
  const out = [];
  for (const [name, data] of entries) {
    const h = new Uint8Array(512);
    const put = (at, text) => h.set(Buffer.from(text, 'latin1'), at);
    const octal = (at, width, value) => put(at, `${value.toString(8).padStart(width - 1, '0')}\0`);
    put(0, name);
    octal(100, 8, 0o644);
    octal(108, 8, 0);
    octal(116, 8, 0);
    octal(124, 12, data.length);
    octal(136, 12, 0);
    put(148, '        ');
    put(156, '0');
    put(257, 'ustar\0');
    put(263, '00');
    octal(329, 8, 0);
    octal(337, 8, 0);
    put(148, `${h.reduce((a, b) => a + b, 0).toString(8).padStart(6, '0')}\0 `);
    out.push(h, data, new Uint8Array((512 - (data.length % 512)) % 512));
  }
  out.push(new Uint8Array(1024));
  return new Uint8Array(zstdCompressSync(Buffer.concat(out)));
}

/** Where `pattern` first is in `bytes`, or an error. */
function find(bytes, pattern) {
  for (let i = 0; i + pattern.length <= bytes.length; i++) {
    if (pattern.every((b, j) => bytes[i + j] === b)) return i;
  }
  throw new Error('the manifest has no signature where vy-manifest puts it');
}

const ascii = (text) => [...Buffer.from(text, 'latin1')];

/**
 * A manifest's signature with one bit changed (`sig.bytes`, 64 bytes in
 * the map under `sig`): it no longer holds, as vy-proto's case
 * `bad_signature` (webb_package.rs).
 */
export function badSignature(cbor) {
  const at = find(cbor, [0x65, ...ascii('bytes'), 0x58, 0x40]) + 8;
  const out = cbor.slice();
  out[at] ^= 0x01;
  return out;
}

/**
 * A manifest without its `sig`: the bytes it was signed as (vy-manifest's
 * `signed_bytes`), as vy-proto's case `unsigned`. `sig` is a map of
 * `bytes` (64) and `key_id` (text), in the manifest's map of under 24
 * fields.
 */
export function withoutSignature(cbor) {
  const at = find(cbor, [0x63, ...ascii('sig'), 0xa2]);
  let end = at + 5;
  if (find(cbor.subarray(end), [0x65, ...ascii('bytes'), 0x58, 0x40]) !== 0) throw new Error('sig: no bytes first');
  end += 8 + 64;
  if (find(cbor.subarray(end), [0x66, ...ascii('key_id')]) !== 0) throw new Error('sig: no key_id after the bytes');
  end += 7;
  const head = cbor[end];
  if (head >= 0x60 && head < 0x78) end += 1 + head - 0x60;
  else if (head === 0x78) end += 2 + cbor[end + 1];
  else throw new Error('sig: a key_id over 255 bytes');
  if (cbor[0] <= 0xa0 || cbor[0] >= 0xb8) throw new Error('the manifest is not a short map');
  const out = new Uint8Array(cbor.length - (end - at));
  out.set(cbor.subarray(0, at));
  out.set(cbor.subarray(end), at);
  out[0] -= 1;
  return out;
}

/**
 * vy-serve on 127.0.0.1 with `site` (servedSite), on a free port: its
 * origin, what it printed when it started, and close().
 */
export async function startServe(site, port = 0, { idDir = null, webbKey = null, hostName = null, trust = null, owners = null, args = [] } = {}) {
  // W4, step C: an ID service in `idDir`, signing as `hostName`, with the
  // web issuer's key `webbKey` (64 hex digits, made by the test) given as
  // the operator gives it, in the environment.
  const id = idDir ? ['--id-dir', idDir] : [];
  const named = hostName ? ['--host-name', hostName] : [];
  const env = { ...process.env };
  delete env.VY_WEBB_ISSUER_KEY;
  delete env.VY_ID_TRUST;
  // The line of another service's /.well-known/vy-id: its accounts are the site's (SPEC-7.2.12).
  if (trust) env.VY_ID_TRUST = trust;
  if (webbKey) env.VY_WEBB_ISSUER_KEY = webbKey;
  // The accounts that see the register, at /alla (docs/registret/README.md).
  if (owners) env.VY_SIDOR_OWNERS = owners;
  const child = spawn(vyServe, [
    '--dir', site.dir, '--bind', '127.0.0.1', '--port', String(port), '--public-key', join(site.dir, 'dev.key.pub'),
    ...id, ...named, ...args, '--quiet',
  ], { stdio: ['ignore', 'ignore', 'pipe'], env });
  let said = '';
  const listening = await new Promise((ok, fail) => {
    const timer = setTimeout(() => fail(new Error(`vy-serve did not start:\n${said}`)), 30000);
    child.stderr.on('data', (d) => {
      said += d;
      const m = said.match(/ on 127\.0\.0\.1:(\d+) /);
      if (m) { clearTimeout(timer); ok(Number(m[1])); }
    });
    child.on('exit', (code) => fail(new Error(`vy-serve exited with ${code}:\n${said}`)));
  });
  // The rest of what it says at the start (the web view's line among it).
  await new Promise((ok) => setTimeout(ok, 200));
  return {
    origin: `http://127.0.0.1:${listening}`,
    said: () => said,
    // SIGTERM, and SIGKILL if it has not ended in 5 s, so that a server
    // that does not end can never hold the test.
    close: () => new Promise((ok) => {
      if (child.exitCode !== null || child.signalCode !== null) return ok();
      const kill = setTimeout(() => child.kill('SIGKILL'), 5000);
      child.on('exit', () => { clearTimeout(kill); ok(); });
      child.kill('SIGTERM');
    }),
  };
}

/**
 * `vy-cli id <args>` (W4, step C): an account at a local ID service, made
 * and used as a client without a window does, with the password in the
 * environment. What it printed.
 */
export function vyId(args, password = 'en lång fras om älgar') {
  if (!existsSync(vyCli)) {
    console.error(`${vyCli} is not built: cargo build -p vy-cli`);
    process.exit(2);
  }
  return execFileSync(vyCli, ['id', ...args], {
    env: { ...process.env, VY_ID_PASSWORD: password },
    stdio: ['ignore', 'pipe', 'pipe'],
  }).toString();
}

/** What VyberWeb's page `koppla` does for `code`: a nonce, the identity's assertion over it, webb-approve. */
export async function approveAsVyberWeb(origin, host, file, code, verb = 'webb-approve') {
  const nonce = new Uint8Array(await (await fetch(`${origin}/_vy/id/nonce`, { method: 'POST', body: Uint8Array.of(1) })).arrayBuffer()).slice(1, 89);
  const hex = Buffer.from(nonce).toString('hex');
  const assertion = Buffer.from(vyId(['assert', `vy://${host}`, hex, '--file', file]).trim(), 'hex');
  const head = typeof code === 'string' ? new TextEncoder().encode(code) : code;
  const body = new Uint8Array([1, ...head, ...nonce, ...assertion]);
  const r = await fetch(`${origin}/_vy/id/${verb}`, { method: 'POST', body });
  return { status: r.status, body: new Uint8Array(await r.arrayBuffer()) };
}

/**
 * A page that shows on its canvas the last event it was given: from the
 * top left, a red bar as wide in pixels as the event's `a` (a key's HID
 * code), a green one as wide as its kind, and a blue one as wide as its
 * `b` (the modifier bits) times ten, and a red one as wide as its `c` (a
 * button, a repeat) times ten. Each bar is 10 pixels high, 20 apart.
 * A fifth bar, green, is as wide as the kind of the last event before the
 * last vy_suspend, plus 100. `lockOnKey`: a key going down also asks for
 * the mouse lock, and a seventh bar, red, 40 pixels below the fifth, is
 * ten times as wide as the last POINTER_LOCK the page got, a × 10 + b + 1
 * (110 for a lock, 20 for Escape, 40 for refused now), whatever came
 * after it (granskning 0144, fynd 1); and an eighth, green, 20 pixels
 * lower, is as wide as the last key event's a, plus 300 for a KEY_UP and
 * 600 for a repeat (41 for Escape down, 341 up, 641 repeated). `soundOnKey` (W3, step 3): vy_init makes SOUND, and a
 * press (a key or a button going down) plays it at full strength; a sixth
 * bar, blue, 20 pixels lower, is as wide as what the last snd_play
 * returned, plus 60 (60 for 0, 20 for E_GESTURE), none before one.
 * `lockOnPress` (W6): as `lockOnKey`, with the lock asked for by a pointer
 * going down; with `idSign` a pointer going down under the lock asks who
 * the user is instead, as the key I does.
 */
export function eventPage({ lockOnKey = false, lockOnPress = false, soundOnKey = false, idSign = false } = {}) {
  const f32 = (v) => {
    const b = Buffer.alloc(4);
    b.writeFloatLE(v);
    return [0x43, ...b];
  };
  const load = (offset) => [0x41, 0x00, 0x28, 0x02, ...uleb(offset), 0xb2]; // i32.load, f32.convert_i32_s
  const bar = (y, offset, times, rgba) => [
    ...f32(0), ...f32(y), ...load(offset), ...f32(times), 0x94, ...f32(10), ...f32(0), ...op.i32(rgba | 0),
    ...op.call(2), ...op.drop,
  ];
  const store = (local, offset) => [0x41, 0x00, ...op.get(local), 0x36, 0x02, ...uleb(offset)];
  const imports = [
    ['dl_begin', [], [I32]], ['dl_end', [], [I32]], ['dl_rect', [F32, F32, F32, F32, F32, I32], [I32]],
    ...(lockOnKey || lockOnPress ? [['pointer_lock', [I32], [I32]]] : []),
    ...(soundOnKey ? [['snd_sample', [I32, I32, I32], [I32]], ['snd_play', [I32, I32, I32, I32], [I32]]] : []),
    ...(idSign ? [['id_sign', [I32, I32], [I32]]] : []),
  ];
  const fn = (n) => imports.findIndex(([name_]) => name_ === n);
  // With lockOnKey, a KEY_DOWN also asks for the mouse lock (ABI 1.2);
  // with idSign, not the key I (HID 12), which asks who the user is.
  const notI = idSign ? [...op.get(1), ...op.i32(12), 0x47, 0x71] : [];
  const lock = lockOnKey
    ? [...op.get(0), ...op.i32(5), 0x46, ...notI, 0x04, 0x40, ...op.i32(1), ...op.call(fn('pointer_lock')), ...op.drop, 0x0b]
    : [];
  // With lockOnPress, a POINTER_DOWN while the last POINTER_LOCK, kept at
  // 24 as below, is not the lock itself (11), or is.
  const pressed = (locked) => [...op.get(0), ...op.i32(2), 0x46, 0x41, 0x00, 0x28, 0x02, 0x18, ...op.i32(11), locked ? 0x46 : 0x47, 0x71];
  const lockPressed = lockOnPress
    ? [...pressed(false), 0x04, 0x40, ...op.i32(1), ...op.call(fn('pointer_lock')), ...op.drop, 0x0b]
    : [];
  // With idSign (W4, step C): the key I asks id_sign for ID_CHALLENGE (at
  // 160), and what it returned plus 100 is kept at 36; an ID_SIGNED's b
  // plus 100 at 40 and its d at 44; a CAPABILITY 7's b plus 1 at 48.
  const ask = idSign
    ? [...op.get(0), ...op.i32(5), 0x46, ...op.get(1), ...op.i32(12), 0x46, 0x71,
      ...(lockOnPress ? [...pressed(true), 0x72] : []), 0x04, 0x40,
      0x41, 0x00, ...op.i32(160), ...op.i32(ID_CHALLENGE.length), ...op.call(fn('id_sign')), ...op.i32(100), 0x6a,
      0x36, 0x02, ...uleb(36), 0x0b,
      ...op.get(0), ...op.i32(21), 0x46, 0x04, 0x40,
      0x41, 0x00, ...op.get(2), ...op.i32(100), 0x6a, 0x36, 0x02, ...uleb(40),
      0x41, 0x00, ...op.get(4), 0x36, 0x02, ...uleb(44), 0x0b,
      ...op.get(0), ...op.i32(32), 0x46, ...op.get(1), ...op.i32(7), 0x46, 0x71, 0x04, 0x40,
      0x41, 0x00, ...op.get(2), ...op.i32(1), 0x6a, 0x36, 0x02, ...uleb(48), 0x0b]
    : [];
  // With lockOnKey, a POINTER_LOCK is kept at 24 as a × 10 + b + 1, and
  // a KEY_DOWN or KEY_UP at 28 as a + 300 for an up + 600 for a repeat.
  const lockSeen = lockOnKey || lockOnPress
    ? [...op.get(0), ...op.i32(11), 0x46, 0x04, 0x40, 0x41, 0x00, ...op.get(1), ...op.i32(10), 0x6c,
      ...op.get(2), 0x6a, ...op.i32(1), 0x6a, 0x36, 0x02, 0x18, 0x0b,
      ...op.get(0), ...op.i32(5), 0x46, ...op.get(0), ...op.i32(6), 0x46, 0x72, 0x04, 0x40,
      0x41, 0x00, ...op.get(1), ...op.get(0), ...op.i32(6), 0x46, ...op.i32(300), 0x6c, 0x6a,
      ...op.get(3), ...op.i32(600), 0x6c, 0x6a, 0x36, 0x02, 0x1c, 0x0b]
    : [];
  // With soundOnKey, a KEY_DOWN or a POINTER_DOWN plays the sound whose
  // id vy_init kept at 32 (ABI 1.3), and what snd_play returned, plus 60,
  // is kept at 20.
  const play = soundOnKey
    ? [...op.get(0), ...op.i32(5), 0x46, ...op.get(0), ...op.i32(2), 0x46, 0x72, 0x04, 0x40,
      0x41, 0x00, 0x41, 0x00, 0x28, 0x02, 0x20, ...op.i32(1000), ...op.i32(1000), ...op.i32(1000),
      ...op.call(fn('snd_play')), ...op.i32(60), 0x6a, 0x36, 0x02, 0x14, 0x0b]
    : [];
  const init = soundOnKey
    ? [0x41, 0x00, ...op.i32(SOUND_AT), ...op.i32(SOUND.length), ...op.i32(SOUND_RATE),
      ...op.call(fn('snd_sample')), 0x36, 0x02, 0x20, ...op.i32(0)]
    : undefined;
  return page({
    imports,
    frame: [
      ...op.call(0), ...op.drop,
      ...bar(0, 4, 1, 0xff0000ff),
      ...bar(20, 0, 1, 0x00ff00ff),
      ...bar(40, 8, 10, 0x0000ffff),
      ...bar(60, 12, 10, 0xff0000ff),
      ...bar(80, 16, 1, 0x00ff00ff),
      ...(soundOnKey ? bar(100, 20, 1, 0x0000ffff) : []),
      ...(lockOnKey || lockOnPress ? [...bar(120, 24, 10, 0xff0000ff), ...bar(140, 28, 1, 0x00ff00ff)] : []),
      ...(idSign ? [...bar(160, 36, 1, 0x0000ffff), ...bar(180, 40, 1, 0x0000ffff), ...bar(200, 44, 1, 0x0000ffff),
        ...bar(220, 48, 1, 0x0000ffff)] : []),
      ...op.call(1), ...op.drop,
    ],
    data: soundOnKey ? [SOUND_AT, SOUND] : idSign ? [160, [...ID_CHALLENGE]] : null,
    extra: {
      init,
      // Text is written at 4096 (SPEC-5.1.6), an assertion too.
      ...(idSign ? { alloc: op.i32(4096) } : {}),
      event: [...store(0, 0), ...store(1, 4), ...store(2, 8), ...store(3, 12), ...lock, ...lockPressed, ...play, ...lockSeen, ...ask, ...op.i32(1)],
      // vy_suspend: the kind of the last event before it, plus 100.
      suspend: [0x41, 0x00, 0x41, 0x00, 0x28, 0x02, 0x00, ...op.i32(100), 0x6a, 0x36, 0x02, 0x10, ...op.i32(0)],
    },
  });
}

/**
 * The sound of eventPage({ soundOnKey: true }): two seconds of a square
 * wave at 400 Hz, 8 000 samples a second, ±SOUND_LOUD, as snd_sample
 * takes it (16 bits signed, little-endian), kept at SOUND_AT. The
 * window's mixer plays it at full strength as about ±SOUND_LOUD / 2
 * (soundsAsLoud): its own loudness is half the output's full swing
 * (SPEC-11.3.6).
 */
export const SOUND_RATE = 8000;
export const SOUND_LOUD = 8000;
/**
 * Whether `peak` is what that sound is mixed as. At six times its own rate
 * a wave with corners is read through a filter, which swings past them
 * between the wave's own samples: by a little over a quarter when it is
 * exact.
 */
export const soundsAsLoud = (peak) => peak >= SOUND_LOUD / 2 && peak <= SOUND_LOUD / 2 * 1.3;
const SOUND_AT = 1024;
const SOUND = (() => {
  const b = Buffer.alloc(2 * 2 * SOUND_RATE);
  for (let i = 0; i < b.length / 2; i++) b.writeInt16LE((i % 20) < 10 ? SOUND_LOUD : -SOUND_LOUD, 2 * i);
  return [...b];
})();

/** A port on 127.0.0.1 that nothing listens on now, for a server a site is published for. */
export async function freePort() {
  const { createServer } = await import('node:net');
  return new Promise((ok, fail) => {
    const server = createServer();
    server.on('error', fail);
    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address();
      server.close(() => ok(port));
    });
  });
}

/** The room module a page has, as tools/build_modules.sh builds it. */
export const roomWasm = (module) => join(root, 'target/rooms', `${module}.wasm`);

/**
 * A page that asks its server for `urls` (W4, stage B): a key from 1 to
 * 9 (USB HID 30 to 38) going down makes a POST with `fetch_begin` to the
 * URL of that number, with no body. It shows on its canvas, from the top
 * left, red bars 10 pixels high and 20 apart: what `fetch_begin` returned
 * plus 100 (a request id, or 70 for E_ORIGIN, 99 for E_DENIED), the
 * status of its last FETCH_DONE plus 100 (300 for 200, 99 for E_DENIED,
 * 69 for E_NET), the length of that answer, the first byte of the last
 * TEXT_INPUT and its length. With `idSign` (W4, step C): the key 0
 * (HID 39) asks `id_sign` for the 16 bytes of ID_CHALLENGE, and four more
 * bars below: what `id_sign` returned plus 100, `b` of the last
 * ID_SIGNED plus 100, its length (`d`), and `b` of the last CAPABILITY 7
 * plus 1.
 */
export const ID_CHALLENGE = new TextEncoder().encode('en fraga fran 45');
export function netPage(urls, { idSign = false } = {}) {
  const enc = new TextEncoder();
  const table = 64;
  const data = 256;
  const bytes = new Uint8Array(data + urls.reduce((n, u) => n + enc.encode(u).length, 0));
  bytes.set(ID_CHALLENGE, 160);
  let at = data;
  const view = new DataView(bytes.buffer);
  urls.forEach((u, i) => {
    const b = enc.encode(u);
    view.setUint32(table + 8 * i, at, true);
    view.setUint32(table + 8 * i + 4, b.length, true);
    bytes.set(b, at);
    at += b.length;
  });
  const bar = (y, offset) => [
    ...op.f32(0), ...op.f32(y), 0x41, 0x00, 0x28, 0x02, ...uleb(offset), 0xb2, ...op.f32(10), ...op.f32(0),
    ...op.i32(0xff0000ff | 0), ...op.call(2), ...op.drop,
  ];
  const store = (offset, value) => [0x41, 0x00, ...value, 0x36, 0x02, ...uleb(offset)];
  // i = a - 30, the URL's number from 0; its (ptr, len) at table + 8i.
  const entry = (k) => [0x41, 0x00, ...op.get(1), ...op.i32(30), 0x6b, ...op.i32(8), 0x6c, 0x6a, 0x28, 0x02, ...uleb(table + k)];
  return page({
    imports: [
      ['dl_begin', [], [I32]], ['dl_end', [], [I32]], ['dl_rect', [F32, F32, F32, F32, F32, I32], [I32]],
      ['fetch_begin', [I32, I32, I32, I32, I32], [I32]],
      ...(idSign ? [['id_sign', [I32, I32], [I32]]] : []),
    ],
    frame: [...op.call(0), ...op.drop, ...bar(0, 16), ...bar(20, 20), ...bar(40, 24), ...bar(60, 28), ...bar(80, 32),
      ...(idSign ? [...bar(100, 36), ...bar(120, 40), ...bar(140, 44), ...bar(160, 48)] : []), ...op.call(1), ...op.drop],
    data: [0, [...bytes]],
    extra: {
      // Text is written at 4096 (SPEC-5.1.6).
      alloc: op.i32(4096),
      event: [
        // KEY_DOWN of 1 to the number of URLs: fetch_begin(POST, url, no body).
        ...op.get(0), ...op.i32(5), 0x46, ...op.get(1), ...op.i32(30), 0x4e, 0x71,
        ...op.get(1), ...op.i32(30 + urls.length), 0x48, 0x71, 0x04, 0x40,
        ...store(16, [...op.i32(1), ...entry(0), ...entry(4), ...op.i32(0), ...op.i32(0), ...op.call(3), ...op.i32(100), 0x6a]),
        0x0b,
        // FETCH_DONE: its status plus 100 and its length.
        ...op.get(0), ...op.i32(20), 0x46, 0x04, 0x40,
        ...store(20, [...op.get(2), ...op.i32(100), 0x6a]), ...store(24, op.get(3)),
        0x0b,
        // TEXT_INPUT: its first byte and its length.
        ...op.get(0), ...op.i32(7), 0x46, 0x04, 0x40,
        ...store(28, [...op.get(1), 0x2d, 0x00, 0x00]), ...store(32, op.get(2)),
        0x0b,
        ...(idSign ? [
          // KEY_DOWN of 0 (HID 39): id_sign(ID_CHALLENGE), plus 100.
          ...op.get(0), ...op.i32(5), 0x46, ...op.get(1), ...op.i32(39), 0x46, 0x71, 0x04, 0x40,
          ...store(36, [...op.i32(160), ...op.i32(ID_CHALLENGE.length), ...op.call(4), ...op.i32(100), 0x6a]),
          0x0b,
          // ID_SIGNED: b plus 100, and d.
          ...op.get(0), ...op.i32(21), 0x46, 0x04, 0x40,
          ...store(40, [...op.get(2), ...op.i32(100), 0x6a]), ...store(44, op.get(4)),
          0x0b,
          // CAPABILITY 7: b plus 1.
          ...op.get(0), ...op.i32(32), 0x46, ...op.get(1), ...op.i32(7), 0x46, 0x71, 0x04, 0x40,
          ...store(48, [...op.get(2), ...op.i32(1), 0x6a]),
          0x0b,
        ] : []),
        ...op.i32(1),
      ],
    },
  });
}

/**
 * The bars of netPage in RGBA rows `width` wide: [fetch_begin + 100,
 * status + 100, length, text byte, text length], and with `idSign`
 * [id_sign + 100, ID_SIGNED's b + 100, its length, CAPABILITY 7's b + 1].
 */
export function netBars(rgba, width) {
  const run = (y) => {
    let n = 0;
    while (n < width && rgba[(y * width + n) * 4] > 200 && rgba[(y * width + n) * 4 + 1] < 50) n++;
    return n;
  };
  return [5, 25, 45, 65, 85, 105, 125, 145, 165].map(run);
}

/**
 * The bars of eventPage in RGBA rows `width` wide: [a, kind, b, c,
 * suspended, played, last lock, last key], and with idSign [id_sign + 100,
 * ID_SIGNED's b + 100, its length, CAPABILITY 7's b + 1].
 */
export function eventBars(rgba, width) {
  const run = (y, channel) => {
    let n = 0;
    while (n < width) {
      const at = (y * width + n) * 4;
      const on = rgba[at + channel] > 200 && rgba[at + (channel + 1) % 3] < 50;
      if (!on) break;
      n++;
    }
    return n;
  };
  return [run(5, 0), run(25, 1), Math.round(run(45, 2) / 10), Math.round(run(65, 0) / 10), run(85, 1), run(105, 2),
    Math.round(run(125, 0) / 10), run(145, 1), run(165, 2), run(185, 2), run(205, 2), run(225, 2)];
}

/**
 * A page that counts the keys it was given and keeps the count with
 * `state_put` under the key "n" (SPEC-5.2.9), Backspace with
 * `state_delete`; X stops it with a trap. Red bars from the top left, 20 apart: the count plus 10,
 * what `state_get` returned in vy_init plus 50, and what the last
 * `state_put` or `state_delete` returned plus 50.
 */
export function keptPage() {
  const load = (at) => [0x41, 0x00, 0x28, 0x02, ...uleb(at)];
  const bar = (i, at, more) => [
    ...op.f32(0), ...op.f32(i * 20), ...load(at), ...op.i32(more), 0x6a, 0xb2, ...op.f32(10), ...op.f32(0),
    ...op.i32(0xff0000ff | 0), ...op.call(5), ...op.drop,
  ];
  const count = 16;
  const got = 20;
  const put = 24;
  const key = (hid, then) => [...op.get(0), ...op.i32(5), 0x46, ...op.get(1), ...op.i32(hid), 0x46, 0x71, 0x04, 0x40, ...then, 0x0b];
  const other = (hid, then) => [...op.get(0), ...op.i32(5), 0x46, ...op.get(1), ...op.i32(hid), 0x47, 0x71, 0x04, 0x40, ...then, 0x0b];
  return page({
    imports: [['state_put', [I32, I32, I32, I32], [I32]], ['state_get', [I32, I32, I32, I32], [I32]],
      ['state_delete', [I32, I32], [I32]],
      ['dl_begin', [], [I32]], ['dl_end', [], [I32]], ['dl_rect', [F32, F32, F32, F32, F32, I32], [I32]]],
    frame: [...op.call(3), ...op.drop, ...bar(0, count, 10), ...bar(1, got, 50), ...bar(2, put, 50), ...op.call(4), ...op.drop],
    data: [8, [...Buffer.from('n')]],
    extra: {
      init: [
        0x41, 0x00, ...op.i32(8), ...op.i32(1), ...op.i32(count), ...op.i32(4), ...op.call(1), 0x36, 0x02, ...uleb(got),
        ...op.i32(0),
      ],
      event: [
        ...key(27, [0x00]),
        // Backspace (HID 42) lets the key go; every other key counts one up.
        ...key(42, [
          0x41, 0x00, ...op.i32(8), ...op.i32(1), ...op.call(2), 0x36, 0x02, ...uleb(put),
          0x41, 0x00, ...op.i32(0), 0x36, 0x02, ...uleb(count),
        ]),
        ...other(42, [
          0x41, 0x00, ...load(count), ...op.i32(1), 0x6a, 0x36, 0x02, ...uleb(count),
          0x41, 0x00, ...op.i32(8), ...op.i32(1), ...op.i32(count), ...op.i32(4), ...op.call(0), 0x36, 0x02, ...uleb(put),
        ]),
        ...op.i32(1),
      ],
    },
  });
}

/** What keptPage drew, from RGBA rows `width` wide: [count, got, put]. */
export function keptBars(rgba, width) {
  const run = (y) => {
    let n = 0;
    while (n < width && rgba[(y * width + n) * 4] > 200 && rgba[(y * width + n) * 4 + 1] < 50) n++;
    return n;
  };
  return [run(5) - 10, run(25) - 50, run(45) - 50];
}

/**
 * A page that draws its first four `random` bytes (SPEC-5.2.11) as four
 * red bars from the top left, as wide in pixels as each byte, 20 apart.
 */
export function randomPage() {
  const bar = (i) => [
    ...op.f32(0), ...op.f32(i * 20), 0x41, 0x00, 0x2d, 0x00, ...uleb(16 + i), 0xb3, ...op.f32(10), ...op.f32(0),
    ...op.i32(0xff0000ff | 0), ...op.call(3), ...op.drop,
  ];
  return page({
    imports: [['random', [I32, I32], [I32]], ['dl_begin', [], [I32]], ['dl_end', [], [I32]],
      ['dl_rect', [F32, F32, F32, F32, F32, I32], [I32]]],
    frame: [
      ...op.i32(16), ...op.i32(4), ...op.call(0), ...op.drop,
      ...op.call(1), ...op.drop, ...bar(0), ...bar(1), ...bar(2), ...bar(3), ...op.call(2), ...op.drop,
    ],
  });
}

/** The four bytes randomPage drew, from RGBA rows `width` wide, as "a,b,c,d". */
export function randomBars(rgba, width) {
  const run = (y) => {
    let n = 0;
    while (n < width && rgba[(y * width + n) * 4] > 200 && rgba[(y * width + n) * 4 + 1] < 50) n++;
    return n;
  };
  return [0, 1, 2, 3].map((i) => run(i * 20 + 5)).join(',');
}

/**
 * A page whose first resource is here from the start and whose second, an
 * image of 2 x 2, and third come later (SPEC-M.4.1): each frame it asks of
 * the three and draws a bar for each, 20 long and 60 when it is here, and
 * one as long when dl_image takes the image. `files` are its resources,
 * the third `end`, for `servedSite`'s `extra`.
 */
export function latePage(name, end, capabilities = {}) {
  const rest = [...op.i32(40), 0x6c, ...op.i32(20), 0x6a, 0xb2, ...op.f32(10), ...op.f32(0), ...op.i32(0xff0000ff | 0), ...op.call(3), ...op.drop];
  const bar = (i, here) => [...op.f32(0), ...op.f32(i * 20), ...here, ...rest];
  const image = [...op.f32(200), ...op.f32(0), ...op.f32(2), ...op.f32(2), ...op.i32(2), ...op.i32(0), ...op.call(4), 0x45];
  const wasm = page({
    imports: [['res_ready', [I32], [I32]], ['dl_begin', [], [I32]], ['dl_end', [], [I32]],
      ['dl_rect', [F32, F32, F32, F32, F32, I32], [I32]], ['dl_image', [F32, F32, F32, F32, I32, I32], [I32]],
      ['request_frame', [], []]],
    frame: [
      ...op.call(1), ...op.drop, ...[1, 2, 3].flatMap((id) => bar(id - 1, [...op.i32(id), ...op.call(0)])), ...bar(3, image),
      ...op.call(2), ...op.drop, ...op.call(5),
    ],
  });
  const draft = {
    abi: '1.10', name: 'Sent', summary: 'Filer som kommer medan sidan körs.', lang: 'sv', memory_max: 2, published: '2026-12-25',
    capabilities, later: 2, resources: [{ path: 'here.bin' }, { path: 'late.png' }, { path: 'end.bin' }],
  };
  // 2 x 2, green.
  const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAEUlEQVR4nGNQOODwH4QZYAwASDQIfe+/dvIAAAAASUVORK5CYII=', 'base64');
  return { name, draft, wasm, files: { 'here.bin': new Uint8Array(1000).fill(1), 'late.png': png, 'end.bin': end } };
}

/** The bars latePage drew, from RGBA rows `width` wide: 1 for each that is long (the ground is white). */
export const lateBars = (rgba, width) => [0, 1, 2, 3].map((i) => +(rgba[((i * 20 + 5) * width + 40) * 4 + 1] < 50)).join('');
