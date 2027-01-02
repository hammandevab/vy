// The web view's host for one Vy page, written by hand (W0 and W1 of
// docs/webb).
//
// The browser runs the page's module with its own WebAssembly. Everything
// the client decides is in the core module, vy_webb_prov.wasm: the ABI
// check, the rewrite that counts fuel (W0, question 1), the client's rules
// for the imports and the order it calls a page in (vy-runtime without
// wasmtime, W1), and vy-render (question 2). This file is what is between
// them: it gives the page its imports, each a call of its rule in the core,
// and calls the page's exports when the core's call order asks for one. It
// keeps no state of the page's but its fuel counter. It runs the same in a
// page and in Node; drawing on a canvas is the caller's (index.html).
//
// openPage runs the page on the thread that calls it. The web view calls
// openWorkerPage, which runs openPage in a Worker (vy-webb-worker.mjs) and
// stops the Worker when a call does not come back in time (W1 punkt 7):
// the tab's main thread never runs the core or the page.
//
// A page that draws with the 3D layer is drawn by the window's GPU path on
// WebGL 2 (W3, docs/webb/W3.md): page.gpu(canvas) gives the core the
// canvas, moved to the Worker, and the core makes every GL call through
// vy-webb-gl.mjs.
//
// A live page's mouse lock and sound (W3, steps 2 and 3): page.host() says
// what the page asked of the browser, page.lock() and page.delta() bring
// the browser's lock and movement back, and page.mix() gives the core's
// mix for the browser's Web Audio. Which of them the browser gives is the
// main thread's to decide (viewer.mjs); nothing here asks the browser.
//
// W4, stage B (docs/webb/W4.md): a page that asks for `net` to the web
// view's own origin, opened with options.site, may reach its own rooms
// there. page.host() hands out its requests, the main thread makes them
// with pageFetch() and brings the answers back with page.fetched(); text
// a key gives (textOf()) reaches a page with `ime` through page.text().
//
// W4, step C (docs/webb/W4.md, SPEC-7.2.7): a page that asks for
// `identity` on a site that is its own ID service, opened with
// options.id (what the main thread can give: 1 ask, 2 the user said yes),
// may also reach the service's nonce and its own keeping. page.host()
// hands out its requests for an assertion; the main thread asks the user,
// signs with the browser's web key (webId()) and brings the answer back
// with page.signed(); page.identity() and page.idGrant() change what it
// may ask.

import { cardClock, cardName, cardQueue, webglImports, openGl } from './vy-webb-gl.mjs';

/** A call stopped at the hard limit. */
export class OverBudget extends Error {}

/** A Worker stopped by its clock, or a page closed: no call is answered. */
export class Stopped extends Error {}

/**
 * How long the main thread waits for one call of a page in its Worker, and
 * for the page to be checked, rewritten, compiled and started. The fuel
 * stops a page at 64 ms of logical time; the clock is the last guard, for
 * work the fuel does not measure and for a fault in the core.
 */
export const WATCHDOG_MS = 2000;
export const LOAD_WATCHDOG_MS = 10000;
/**
 * The same once the core draws with the browser's GPU: a graphics driver
 * may take ten seconds and more to compile the 3D layer's shaders, the
 * first time a page is seen, and the browser holds the Worker meanwhile.
 */
export const GPU_WATCHDOG_MS = 30000;

/**
 * The client's caps on what it downloads, in bytes as they come over the
 * network: a package (vy_proto::fetch::MAX_PACKAGE_DOWNLOAD_BYTES) and the
 * site's /.well-known/vy-key (MAX_KEY_FILE_BYTES). The glue reads a body
 * up to one byte past its cap (readCapped) and the core refuses what is
 * over, with the client's text (granskning 0128, fynd 1). granskning.mjs
 * holds the two to the files vy-proto's test writes from the client's own.
 */
export const MAX_PACKAGE_DOWNLOAD_BYTES = 210829312;
export const MAX_KEY_FILE_BYTES = 16384;
/** The most bytes of a manifest (vy_manifest::MAX_MANIFEST_BYTES, SPEC-4.1.3). */
export const MAX_MANIFEST_BYTES = 65536;

/**
 * The body of `response`, read as it streams in, up to `cap` + 1 bytes:
 * a body over the cap comes back one byte over it, and the rest is never
 * read (the stream is cancelled), so the glue never holds more than the
 * cap plus the last chunk. The core says what is over. `came`, if given,
 * is told the length of each chunk as it comes.
 */
export async function readCapped(response, cap, came = null) {
  if (response.body === null) return new Uint8Array(0);
  const reader = response.body.getReader();
  const chunks = [];
  let total = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    const take = Math.min(value.length, cap + 1 - total);
    chunks.push(take === value.length ? value : value.subarray(0, take));
    total += take;
    came?.(take);
    if (total > cap) {
      await reader.cancel();
      break;
    }
  }
  const out = new Uint8Array(total);
  let at = 0;
  for (const c of chunks) {
    out.set(c, at);
    at += c.length;
  }
  return out;
}

/** Parts fetched at a time, and how many times one is asked for before the page is given up. */
export const PARTS_AT_ONCE = 8;
export const PART_TRIES = 6;
/** Those the page has started without: fewer at a time, for the page's own requests go beside them. */
export const LATE_AT_ONCE = 4;
/** The longest wait before a part is asked for again. */
const PART_WAIT_MS = 15000;

/**
 * Fetch `parts` (`{hash, size}`, the core's list of a manifest's), taken
 * off the front of the list, and give each to the core: `get(part, again)`
 * is its bytes, `again` true when what came before was not the part (then
 * no cache may answer), and `give(hash, bytes)` throws when the core
 * refuses them. A part that does not come, or is not what the manifest
 * says, is asked for again after a while, `tries` times in
 * all; then the first error stops them all. Those after it do not wait for
 * it (granskning 0200, fynd 3). `wait(ms)` is the clock, and nothing more
 * is asked for once `goes()` is false.
 */
export async function fetchParts(parts, { get, give, wait, goes = () => true, tries = PART_TRIES, atOnce = PARTS_AT_ONCE }) {
  let failed = null;
  const had = new Map();
  // How many are to be asked for again, and what tells that one now is.
  let aside = 0;
  let ring = () => {};
  let rung = new Promise((done) => { ring = done; });
  const rings = () => {
    ring();
    rung = new Promise((done) => { ring = done; });
  };
  const some = async () => {
    while (!failed && goes()) {
      const part = parts.shift();
      if (part === undefined) {
        if (aside === 0) return;
        await rung;
        continue;
      }
      const its = had.get(part) ?? { tried: 0, again: false };
      try {
        const bytes = await get(part, its.again);
        if (failed || !goes()) return;
        its.again = true;
        await give(part.hash, bytes);
      } catch (e) {
        its.tried++;
        if (e instanceof Stopped || its.tried >= tries) {
          failed ??= e;
          rings();
          return;
        }
        had.set(part, its);
        aside++;
        wait(Math.min(250 * 2 ** its.tried, PART_WAIT_MS)).then(() => {
          aside--;
          // First among those left: it was asked for before them.
          parts.unshift(part);
          rings();
        });
      }
    }
  };
  await Promise.all(Array.from({ length: atOnce }, some));
  if (failed) throw failed;
}

const IO_FUEL = 128;
const IO_PAGE_LEN = 136;
const IO_OUT_LEN = 140;
const IO_OUT_PTR = 144;

/** Samples a second of the core's mix, for each of its two channels (vy_audio::RATE). */
export const MIX_RATE = 48000;

/** The page's exports, by the number the core's engine calls them by. */
const EXPORTS = [
  ['vy_init', 'iiif'],
  ['vy_frame', 'i'],
  ['vy_event', 'iiiii'],
  ['vy_resize', 'iif'],
  ['vy_suspend', ''],
  ['vy_alloc', 'i'],
];

/**
 * Open a page.
 * core: the compiled core module (WebAssembly.Module).
 * wasm: the page's module, bytes.
 * options.memoryMax: the manifest's memory_max in pages; the core refuses
 *   what the client refuses (SPEC-8.1.3).
 * options.live: as for openPackage (W2).
 * Nothing else: the page always runs rewritten, with its fuel counted
 * against the core's hard limit, its NaNs made canonical and its memory
 * held to memory_max.
 */
export async function openPage(core, wasm, options = {}) {
  for (const key of Object.keys(options)) {
    if (key !== 'memoryMax' && key !== 'live') throw new Error(`openPage: no option ${key}`);
  }
  const memoryMax = options.memoryMax ?? 256;
  return start(core, (x, withBytes) => {
    if (options.live === true) live(x, withBytes);
    return withBytes(wasm, (p, n) => x.webb_load(p, n, memoryMax));
  });
}

/**
 * Make the next page the core loads a live one (W2): 32 bytes from the
 * browser's CSPRNG key its `random`, the client's ChaCha20, as the client
 * keys it from the system for every page (SPEC-5.2.11). There is no
 * fallback: without crypto.getRandomValues no page is shown live.
 */
function live(x, withBytes) {
  if (typeof globalThis.crypto?.getRandomValues !== 'function') {
    throw new Error('no CSPRNG here (crypto.getRandomValues) for the page\'s random');
  }
  const key = globalThis.crypto.getRandomValues(new Uint8Array(32));
  try {
    if (withBytes(key, (p, n) => x.webb_live(p, n)) !== 0) throw new Error('the core refused the key');
  } finally {
    key.fill(0);
  }
}

/**
 * The web view's own origin (location.origin) and the page's name in its
 * address, for the package loaded next (W4, stage B, SPEC-7.2.6): the page
 * runs in the web view's mode. A signed page whose `net` names this origin
 * and no other may reach its own rooms there, and one that asks for `ime`
 * gets the text a key gives. The core refuses neither: an origin or a name
 * that gives no rooms means only that the page runs without `net`
 * (granskning 0145, fynd 1).
 */
function site(x, withBytes, { origin, page }) {
  const enc = new TextEncoder();
  withBytes(enc.encode(String(origin)), (op, on) =>
    withBytes(enc.encode(String(page)), (pp, pn) => x.webb_site(op, on, pp, pn)));
}

/**
 * Open a signed package as the client does (W1, "läsa hela paketet"):
 * the core reads it with the client's vy-manifest and judges its
 * signature against `keyFile`, the bytes of the site's own
 * /.well-known/vy-key as served (null when it could not be fetched). Both
 * are the bytes readCapped gave: the core refuses a package over the
 * client's cap, and reads the key file as the client does. A package the
 * client refuses is refused with the client's text; one it loads runs
 * with what its manifest says (ABI, memory_max, resources) and, as every
 * page in the web view, in restricted mode: `page.package` says why.
 * Everything comes from the manifest. One option: options.live, for the
 * web view (W2), runs the page on the browser's clock (page.tick) and its
 * CSPRNG, and answers its mouse lock and sound as the web view does;
 * without it the page runs on the headless clock and the seeded
 * generator, as vy-cli runs the conformance cases.
 */
export async function openPackage(core, bytes, keyFile, options = {}) {
  const withKeys = opening('openPackage', keyFile, options);
  return start(core, (x, withBytes) => withBytes(bytes, (p, n) =>
    withKeys(x, withBytes, (kp, kn) => x.webb_load_package(p, n, kp, kn))));
}

/**
 * The same from the page's bare manifest (SPEC-7.2.1), its bytes as the
 * site served them, and its parts by hash (SPEC-7.3.1):
 * `gather(parts, give)` is given the parts to fetch (`{hash, size, later}`),
 * gives the core the bytes of each with give(hash, bytes), which throws
 * when they are not what the manifest says, and is done when all are given
 * but those that say `later`: the page starts without them (SPEC-7.3.3) and
 * is given each with page.part(hash, bytes) when it comes.
 */
export async function openParts(core, manifest, gather, keyFile, options = {}) {
  const withKeys = opening('openParts', keyFile, options);
  return start(core, async (x, withBytes, outText, begins) => {
    if (withBytes(manifest, (p, n) => x.webb_manifest(p, n)) !== 0) return -1;
    await gather(JSON.parse(outText()), giver(x, withBytes, outText));
    begins();
    return withKeys(x, withBytes, (kp, kn) => x.webb_load_parts(kp, kn));
  });
}

/** give(hash, bytes) of the core: a part of the page's package, or an error when it is not one. */
function giver(x, withBytes, outText) {
  return (hash, bytes) => {
    const of = Uint8Array.from(hash.match(/../g), (h) => parseInt(h, 16));
    const status = withBytes(of, (hp) => withBytes(bytes, (p, n) => x.webb_part(hp, p, n)));
    if (status !== 0) throw new Error(outText());
  };
}

/**
 * openPackage's options and key file, checked; then, for a core about to
 * load the page, `load(ptr, len)` with the key file, after what the options
 * say of the page.
 */
function opening(caller, keyFile, options) {
  for (const key of Object.keys(options)) {
    if (!['live', 'site', 'id', 'kept'].includes(key)) throw new Error(`${caller}: no option ${key}`);
  }
  if (keyFile !== null && keyFile !== undefined && !(keyFile instanceof Uint8Array)) {
    throw new Error(`${caller}: the key file is bytes, as served`);
  }
  return (x, withBytes, load) => {
    // W2: shown in a browser, on its clock and its CSPRNG (webb_live).
    if (options.live === true) live(x, withBytes);
    // W4, stage B: the web view's own origin and the page's name in its
    // address, which decide what the page may reach (webb_site).
    if (options.site) site(x, withBytes, options.site);
    // W4, step C: what the main thread can give of `identity` (webb_id_offer).
    if (options.id !== undefined) x.webb_id_offer(options.id | 0);
    // What the browser keeps for this origin, for a page with `storage`
    // (SPEC-7.2.8); without it no page has `storage`.
    if (options.kept) withBytes(options.kept, (p, n) => x.webb_kept(p, n));
    return keyFile ? withBytes(keyFile, load) : load(0, -1);
  };
}

/**
 * A core that runs no page and only decodes images, for a page whose own core
 * is at work (vy-webb-worker.mjs): the pixels of `bytes` as `decoded` takes
 * them, or null when they are no image.
 */
export async function decoder(core) {
  const none = {};
  for (const { module, name } of WebAssembly.Module.imports(core)) (none[module] ??= {})[name] = () => 0;
  const x = (await WebAssembly.instantiate(core, none)).exports;
  const io = x.webb_io();
  return (bytes) => {
    const ptr = x.webb_alloc(bytes.length);
    new Uint8Array(x.memory.buffer, ptr, bytes.length).set(bytes);
    const s = x.webb_decode(ptr, bytes.length);
    x.webb_free(ptr, bytes.length);
    if (s !== 0) return null;
    const v = new DataView(x.memory.buffer);
    return new Uint8Array(x.memory.buffer, v.getUint32(io + IO_OUT_PTR, true), v.getUint32(io + IO_OUT_LEN, true)).slice();
  };
}

/**
 * A page from the core: `load(x, withBytes, outText, begins)` is the core's
 * status for its load, which is timed from begins() if it is called.
 */
async function start(core, load) {
  let hardLimit = 0n;
  let page = null;
  let fuel = null;
  let limit = null;
  let x = null;
  let io = 0;
  const view = () => new DataView(x.memory.buffer);
  /** Fuel each export used the last time the core called it. */
  const used = new Map();
  let trap = null;
  // The page's WebGL 2 context, once page.gpu() is given its canvas (W3).
  const gpu = { gl: null, canvas: null, toldNoLayer: false };
  // Whether something of the page sounded when host() last said (W3).
  let sounded = false;
  const c = await WebAssembly.instantiate(core, {
    webgl: webglImports(gpu, () => x.memory.buffer),
    webb: {
      page_in(ptr, len, dst) {
        new Uint8Array(x.memory.buffer, dst, len).set(
          new Uint8Array(page.exports.memory.buffer, ptr, len));
      },
      page_out(src, ptr, len) {
        new Uint8Array(page.exports.memory.buffer, ptr, len).set(
          new Uint8Array(x.memory.buffer, src, len));
      },
      page_size() {
        return page.exports.memory.buffer.byteLength;
      },
      // One of the six exports, as the core's call order asks for it:
      // the arguments as bits, fuel for the hard limit, the fuel it used.
      page_call(code) {
        const [name, kinds] = EXPORTS[code];
        let v = view();
        const args = [...kinds].map((k, i) =>
          k === 'f' ? v.getFloat32(io + 8 * i, true) : v.getInt32(io + 8 * i, true));
        const start = fuel.value;
        limit.value = start + hardLimit;
        let status = 0;
        let result = 0;
        try {
          result = page.exports[name](...args) ?? 0;
        } catch (e) {
          status = e instanceof OverBudget || fuel.value - start >= hardLimit ? 1 : 2;
          if (status === 2) trap = e;
        }
        const spent = fuel.value - start;
        used.set(name, spent);
        v = view();
        v.setInt32(io, result, true);
        v.setBigUint64(io + IO_FUEL, spent, true);
        return status;
      },
    },
  });
  x = c.exports;
  io = x.webb_io();
  hardLimit = x.webb_hard_limit();
  const outBytes = () => {
    const v = view();
    const len = v.getUint32(io + IO_OUT_LEN, true);
    const ptr = v.getUint32(io + IO_OUT_PTR, true);
    return new Uint8Array(x.memory.buffer, ptr, len).slice();
  };
  const outText = () => new TextDecoder().decode(outBytes());
  const withBytes = (bytes, f) => {
    const ptr = x.webb_alloc(bytes.length);
    new Uint8Array(x.memory.buffer, ptr, bytes.length).set(bytes);
    try {
      return f(ptr, bytes.length);
    } finally {
      x.webb_free(ptr, bytes.length);
    }
  };
  /** A call of the core's call order: its status, or the error it gave. */
  const checked = (what, status) => {
    if (status === -2) throw new OverBudget(`${what}: ${outText()}`);
    if (status < 0) {
      const why = trap ? `${outText()}: ${trap.message}` : outText();
      trap = null;
      throw new Error(`${what}: ${why}`);
    }
    return status;
  };

  let t0 = performance.now();
  const status = await load(x, withBytes, outText, () => { t0 = performance.now(); });
  if (status !== 0) throw new Error(`refused: ${outText()}`);
  const rewritten = outBytes();
  x.webb_package_info();
  const packageInfo = JSON.parse(outText());
  const t1 = performance.now();
  const module = await WebAssembly.compile(rewritten);
  const t2 = performance.now();

  // The page's imports: each one a call of its rule in the core.
  const imports = { vy: {} };
  const enc = new TextEncoder();
  for (const imp of WebAssembly.Module.imports(module)) {
    const index = withBytes(enc.encode(imp.name), (p, n) => x.webb_import(p, n));
    if (index === -1) throw new Error(`no rule for ${imp.module}.${imp.name}`);
    const [params, result] = outText().split('>');
    imports.vy[imp.name] = (...args) => {
      let v = view();
      for (let i = 0; i < params.length; i++) {
        const at = io + 8 * i;
        switch (params[i]) {
          case 'i': v.setUint32(at, args[i] >>> 0, true); v.setUint32(at + 4, 0, true); break;
          // The rewrite passes an f32 as its bits (instrument::for_web).
          case 'f': v.setUint32(at, args[i] >>> 0, true); v.setUint32(at + 4, 0, true); break;
          case 'I': v.setBigInt64(at, args[i], true); break;
        }
      }
      // The rule sees the fuel left and may take some for host work.
      let left = limit.value - fuel.value;
      if (left < 0n) left = 0n;
      v.setBigUint64(io + IO_FUEL, left, true);
      v.setUint32(io + IO_PAGE_LEN, page.exports.memory.buffer.byteLength, true);
      const s = x.webb_call(index);
      v = view();
      fuel.value = limit.value - v.getBigUint64(io + IO_FUEL, true);
      if (s === 1) throw new OverBudget(`${imp.name}: all fuel consumed`);
      if (s !== 0) throw new Error(`${imp.name}: ${outText()}`);
      switch (result) {
        case 'i': return v.getInt32(io, true);
        case 'I': return v.getBigInt64(io, true);
        default: return undefined;
      }
    };
  }
  page = await WebAssembly.instantiate(module, imports);
  const t3 = performance.now();
  fuel = page.exports.vy_fuel;
  limit = page.exports.vy_fuel_limit;

  return {
    /** Milliseconds: core check and rewrite, compiling the page, instantiating. */
    loadMs: { rewrite: t1 - t0, compile: t2 - t1, instantiate: t3 - t2 },
    rewrittenBytes: rewritten.length,
    /** For a package: its name, identity, key and why it is restricted; null for a module. */
    package: packageInfo,
    /** True when the page draws with the 3D layer: it is drawn with WebGL 2 (gpu()). */
    scene: x.webb_scene() === 1,
    /**
     * Draw this page with the window's GPU path on `canvas`'s WebGL 2 (W3):
     * an OffscreenCanvas, from then on drawn by tick() and by nothing else.
     * The context the path was built on, or an error: no WebGL 2 here, or
     * a path that could not be built on it.
     */
    gpu(canvas) {
      if (gpu.gl) throw new Error('the page is drawn with WebGL 2 already');
      const gl = openGl(canvas);
      if (!gl) throw new Error('this browser gives no WebGL 2');
      gpu.gl = gl;
      gpu.canvas = canvas;
      gpu.queue = cardQueue(gl);
      if (x.webb_gpu_start(1) !== 0) {
        gpu.gl = null;
        throw new Error(outText());
      }
      x.webb_gpu_info();
      return JSON.parse(outText()).version;
    },
    /**
     * From now on tick() says what it asked of the card and how long that
     * took (`?fart`). The card's name; null for a page without WebGL 2.
     */
    measure() {
      if (!gpu.gl) return null;
      gpu.clock ??= cardClock(gpu.gl);
      return cardName(gpu.gl);
    },
    /** After a tick() whose `behind` is true: when it is time for the next (cardQueue). */
    ready: () => gpu.queue?.ready(),
    /** How the last frame was drawn with WebGL 2 (webb_gpu_info), or null. */
    gpuInfo() {
      if (!gpu.gl) return null;
      x.webb_gpu_info();
      return JSON.parse(outText());
    },
    /** A part the page started without (openParts), or an error when it is not one. */
    part: giver(x, withBytes, outText),
    /** The images the page has not drawn, each its id and a copy of its bytes: for `decoder`. */
    undrawn() {
      x.webb_undrawn();
      return JSON.parse(outText()).map(([id, ptr, len]) => [id, new Uint8Array(x.memory.buffer, ptr, len).slice()]);
    },
    /** What `decoder` made of image `id`. */
    decoded(id, bytes) {
      withBytes(bytes, (p, n) => x.webb_decoded(id, p, n));
    },
    /** vy_init (SPEC-5.1.1); the fuel it used. */
    init(width, height, scale) {
      checked('vy_init', x.webb_init(width, height, scale));
      return used.get('vy_init');
    },
    /** True when the page wants a frame (SPEC-6.2.1). */
    wantsFrame: () => x.webb_wants_frame() === 1,
    /** vy_frame with the headless clock's dt_ms; the fuel it used. */
    frame() {
      checked('vy_frame', x.webb_frame());
      return x.webb_frame_fuel();
    },
    /** vy_event through the client's call order; true when the page wants a frame. */
    event(kind, a, b, cc, d) {
      return checked(`event ${kind}`, x.webb_event(kind, a, b, cc, d)) === 1;
    },
    /**
     * The user touched the gamepad the web view draws (SPEC-7.2.10): the
     * page is told of it, by event(PAD, ...), though no button was pressed.
     */
    padDrawn() {
      x.webb_pad_drawn();
    },
    /**
     * A finger's tap beside the drawn gamepad's buttons at `x`, `y` in
     * logical pixels (SPEC-7.2.10), `down` and then not: a click for the
     * page, in its middle, or there when its manifest says `taps`.
     */
    tap(down, { x: at, y: over, ms } = {}) {
      if (ms !== undefined) x.webb_set_clock(ms);
      return checked('tap', x.webb_tap(down ? 1 : 0, at, over)) === 1;
    },
    /**
     * A key of the browser's keyboard (W2): `e` has the KeyboardEvent's
     * code, repeat and modifier keys, `down`, and for a live page `ms`,
     * the browser's clock as tick() takes it. The core looks the code
     * up in the client's table and delivers it as the client does (Tab
     * moves the focus). True when the page wants a frame, false when not,
     * null for a key no page is given: one the client has no code for,
     * and the client's own shortcuts and F6, which the browser keeps.
     */
    key(e) {
      if (e.ms !== undefined) x.webb_set_clock(e.ms);
      const mods = x.webb_modifiers(+!!e.shiftKey, +!!e.ctrlKey, +!!e.altKey, +!!e.metaKey);
      const code = enc.encode(String(e.code));
      const s = withBytes(code, (p, n) => x.webb_key(p, n, +!!e.down, +!!e.repeat, mods));
      // -3: no key of the client's; -4: one the browser keeps, as the
      // client keeps its shortcuts. Neither reaches the page.
      return s === -3 || s === -4 ? null : checked(`key ${e.code}`, s) === 1;
    },
    /**
     * The browser's pointer (W2): `what` is 'move', 'down', 'up' or
     * 'leave'; `e` has the PointerEvent's button, buttons and modifier
     * keys, and x, y in logical pixels from the page's top left. As key().
     */
    pointer(what, e = {}) {
      if (e.ms !== undefined) x.webb_set_clock(e.ms);
      const kinds = { move: 0, down: 1, up: 2, leave: 3 };
      if (!(what in kinds)) throw new Error(`pointer: no ${what}`);
      const mods = x.webb_modifiers(+!!e.shiftKey, +!!e.ctrlKey, +!!e.altKey, +!!e.metaKey);
      const arg = what === 'move' ? e.buttons | 0 : e.button | 0;
      const s = x.webb_pointer(kinds[what], +e.x || 0, +e.y || 0, arg, mods);
      return s === -3 ? null : checked(`pointer ${what}`, s) === 1;
    },
    /** The browser's wheel (W2): dx, dy in logical pixels, or lines when `lines`. */
    wheel(e) {
      if (e.ms !== undefined) x.webb_set_clock(e.ms);
      const mods = x.webb_modifiers(+!!e.shiftKey, +!!e.ctrlKey, +!!e.altKey, +!!e.metaKey);
      return checked('wheel', x.webb_wheel(+e.dx || 0, +e.dy || 0, +!!e.lines, mods)) === 1;
    },
    /**
     * The end of a rest (SPEC-11.3.10): the page runs again and is given
     * what came meanwhile. True when it wants a frame.
     */
    wake(ms) {
      if (ms !== undefined) x.webb_set_clock(ms);
      return checked('wake', x.webb_wake()) === 1;
    },
    /**
     * The tab hidden or shown (W2), at the browser's clock `ms`: hidden,
     * vy_suspend and then VISIBILITY 0, as the client does (SPEC-5.1.5);
     * shown, VISIBILITY 1. True when the page wants a frame.
     */
    visibility(shown, ms) {
      return checked('visibility', x.webb_visibility(shown ? 1 : 0, ms)) === 1;
    },
    /**
     * What the page asked of the browser since this was last asked (W3,
     * steps 2 and 3): `lock` is 'ask' when it asks for the mouse lock,
     * 'release' when it let go of the lock or the core took it back
     * (Escape, a hidden tab), null otherwise; `sounding` is true while
     * anything it plays sounds, heard or silenced, and `going` while its
     * sound list goes on though nothing of it is heard. Null when there is
     * nothing to say: no lock asked or let go, and nothing sounds or goes on now or
     * did when it was last said.
     */
    host() {
      const bits = x.webb_host();
      const sounding = (bits & 4) !== 0;
      const going = (bits & 32) !== 0;
      const lock = bits & 1 ? 'ask' : bits & 2 ? 'release' : null;
      // W4, stage B: the requests of its rooms the page made, each with its
      // id, method, URL and body, for the main thread to make (pageFetch).
      const fetches = [];
      for (let id = x.webb_fetch_next(); id !== -1; id = x.webb_fetch_next()) {
        const bytes = outBytes();
        const urlLen = new DataView(bytes.buffer).getUint32(0, true);
        fetches.push({
          id,
          method: view().getInt32(io + 8, true),
          url: new TextDecoder().decode(bytes.subarray(4, 4 + urlLen)),
          body: bytes.slice(4 + urlLen),
        });
      }
      // W4, step C: its requests for an assertion, each with its id, its
      // challenge and whether the page had a press when it asked.
      const ids = [];
      for (let id = x.webb_id_next(); id !== -1; id = x.webb_id_next()) {
        ids.push({ id, challenge: outBytes(), pressed: view().getInt32(io + 8, true) === 1 });
      }
      // The parts it waits for, to be fetched first (SPEC-M.4.3).
      const wants = x.webb_wants() > 0 ? JSON.parse(outText()) : [];
      const none = fetches.length === 0 && ids.length === 0 && wants.length === 0;
      if (lock === null && !sounding && !going && !sounded && none) return null;
      sounded = sounding || going;
      const said = { lock, sounding, going };
      if (fetches.length) said.fetches = fetches;
      if (ids.length) said.ids = ids;
      if (wants.length) said.wants = wants;
      return said;
    },
    /**
     * The answer to the page's request `id` for an assertion (W4, step C,
     * SPEC-G.2.3): `status` 0 with the assertion's bytes, or a code
     * (E_DENIED, E_NET). True when the page wants a frame.
     */
    signed(id, status, bytes) {
      const b = bytes instanceof Uint8Array ? bytes : new Uint8Array(0);
      return checked('signed', withBytes(b, (p, n) => x.webb_id_done(id | 0, status | 0, p, n))) === 1;
    },
    /**
     * What the page may ask of `identity` from now on, told to it with
     * CAPABILITY 7 (SPEC-G.2.6): 2 after the user's yes, 0 when the browser
     * was unpaired. True when the page wants a frame.
     */
    identity(grant) {
      return checked('identity', x.webb_identity(grant | 0)) === 1;
    },
    /** The same without telling the page: after a no, for this visit (SPEC-G.2.2). */
    idGrant(grant) {
      x.webb_id_grant(grant | 0);
    },
    /**
     * The browser's answer to the page's request `id` (W4, stage B):
     * `status` the HTTP status, or a negative code (E_NET when there was
     * no answer), and the body's bytes. True when the page wants a frame.
     */
    fetched(id, status, body) {
      const bytes = body instanceof Uint8Array ? body : new Uint8Array(0);
      return checked('fetched', withBytes(bytes, (p, n) => x.webb_fetch_done(id | 0, status | 0, p, n))) === 1;
    },
    /** The most bytes of a response the page may be given; pageFetch reads one more. */
    fetchCap: () => x.webb_fetch_cap() >>> 0,
    /**
     * Text a key gave (W4, stage B): one character, as textOf() takes it,
     * for a page with `ime`; dropped otherwise. True when the page wants
     * a frame.
     */
    text(t, ms) {
      if (ms !== undefined) x.webb_set_clock(ms);
      return checked('text', withBytes(new TextEncoder().encode(String(t)), (p, n) => x.webb_text(p, n))) === 1;
    },
    /**
     * The browser's answer to the page's mouse lock (W3, step 2): `locked`
     * true when the canvas has the pointer, or false with `why`, b of
     * POINTER_LOCK (SPEC-E.2.2: 1 Escape, 2 the browser took it back,
     * 3 refused now, 4 never here), at the browser's clock `ms`. The core
     * gives the page only what answers what it knows. True when the page
     * wants a frame.
     */
    lock(locked, why, ms) {
      return checked('lock', x.webb_lock(locked ? 1 : 0, locked ? 0 : why | 0, +ms || 0)) === 1;
    },
    /**
     * The locked mouse moved (W3, step 2): `e` has dx, dy (the browser's
     * movementX and movementY, in CSS pixels), its buttons and modifier
     * keys, and `ms`. As pointer().
     */
    delta(e) {
      if (e.ms !== undefined) x.webb_set_clock(e.ms);
      const mods = x.webb_modifiers(+!!e.shiftKey, +!!e.ctrlKey, +!!e.altKey, +!!e.metaKey);
      return checked('delta', x.webb_delta(+e.dx || 0, +e.dy || 0, e.buttons | 0, mods)) === 1;
    },
    /** Whether the page is heard: its tab shown, the document with the focus (W3, step 3). */
    audible(on) {
      x.webb_audible(on ? 1 : 0);
    },
    /** The user listens to speakers (0), in headphones (1) or in mono (2) (SPEC-11.3.15). */
    listening(way) {
      x.webb_listening(way);
    },
    /** The user hears `percent` hundredths of the page (SPEC-11.3.6). */
    volume(percent) {
      x.webb_volume(percent);
    },
    /** The user silences the page, or lets it sound again (SPEC-F.2.8). */
    mute(on) {
      x.webb_mute(on ? 1 : 0);
    },
    /**
     * The next `frames` frames of the page's mix (at most MIX_RATE), as
     * the window mixes them: an Int16Array, left and right in turn.
     */
    mix(frames) {
      const n = x.webb_mix(Math.max(0, Math.min(MIX_RATE, frames | 0)));
      const bytes = outBytes();
      return new Int16Array(bytes.buffer, bytes.byteOffset, 2 * n);
    },
    /** Let `frames` of the mix go by unheard, where the browser plays none of it (SPEC-F.2.8). */
    skip(frames) {
      x.webb_skip(Math.max(0, frames | 0));
    },
    /** vy_resize (SPEC-5.1.4): the window's new logical size and pixel ratio. */
    resize(width, height, scale) {
      checked('vy_resize', x.webb_resize(width, height, scale));
    },
    /**
     * One turn of the web view's loop (W2): the browser's clock, in ms
     * since the page was opened, then a frame if the page wants one,
     * drawn at width × height physical pixels as the client's window
     * draws it (the core's webb_present: only what changed). The frame's
     * fuel, the changed rectangle `rect` ([x, y, width, height]) and its
     * RGBA `pixels`, or rect null when nothing changed (and `gpu` true
     * when the frame is on the canvas already, W3); null when the page
     * wanted no frame; `{ resting: true }` while it rests after its forced
     * vy_suspend (SPEC-5.3.3), until wake().
     */
    tick(ms, width, height, scale) {
      x.webb_set_clock(ms);
      if (x.webb_suspended() === 1) return { resting: true };
      if (x.webb_wants_frame() !== 1) return null;
      // What the page's frame takes here, through the core's call order,
      // before it is drawn (W4: Arena's frame time in the web core).
      const t0 = performance.now();
      checked('vy_frame', x.webb_frame());
      const frameMs = performance.now() - t0;
      const fuel = x.webb_frame_fuel();
      if (gpu.gl) {
        // W3: the canvas is drawn here, at the size the window asks for.
        if (gpu.canvas.width !== width) gpu.canvas.width = width;
        if (gpu.canvas.height !== height) gpu.canvas.height = height;
        const { calls, triangles } = gpu.drew;
        const t = performance.now();
        const present = () => x.webb_present_gl(width, height, scale);
        if ((gpu.clock ? gpu.clock.around(present) : present()) !== 1) throw new Error(outText());
        // What the drawing took on this thread: the GL calls, and any
        // wait for the GPU they make.
        const drawMs = performance.now() - t;
        const behind = gpu.queue.drew(t0);
        x.webb_gpu_info();
        const info = JSON.parse(outText());
        // `byGpu` false: the frame was drawn by the CPU and uploaded, as
        // the window draws one the GPU path does not.
        const r = { fuel, frameMs, gpu: true, byGpu: info.gpu, drawMs, behind, rect: null, pixels: null };
        if (gpu.clock) {
          r.measured = { calls: gpu.drew.calls - calls, triangles: gpu.drew.triangles - triangles, cardMs: gpu.clock.ms() };
        }
        // Once: a GPU that cannot draw the 3D layer (no float framebuffers,
        // say) has the CPU draw it only when it is light, as the window
        // does (SPEC-11.3.4), and the viewer says so.
        if (!gpu.toldNoLayer && info.layer3d_failed) {
          gpu.toldNoLayer = true;
          r.noLayer = info.layer3d_failed;
        }
        return r;
      }
      const drawn = x.webb_present(width, height, scale);
      if (drawn < 0) throw new Error(outText());
      if (drawn === 0) return { fuel, frameMs, rect: null, pixels: null };
      const v = view();
      const rect = [0, 1, 2, 3].map((i) => v.getUint32(io + 8 * i, true));
      const [rx, ry, rw, rh] = rect;
      const whole = new Uint8ClampedArray(x.memory.buffer, x.webb_present_pixels(), width * height * 4);
      let pixels;
      if (rx === 0 && rw === width) {
        pixels = whole.slice(ry * width * 4, (ry + rh) * width * 4);
      } else {
        pixels = new Uint8ClampedArray(rw * rh * 4);
        for (let row = 0; row < rh; row++) {
          const from = ((ry + row) * width + rx) * 4;
          pixels.set(whole.subarray(from, from + rw * 4), row * rw * 4);
        }
      }
      return { fuel, frameMs, rect, pixels };
    },
    /** The last frame's display list. */
    displayList() {
      x.webb_display_list();
      return outBytes();
    },
    /** The text styles the page registered (16 bytes each, lib.rs webb_styles). */
    styles() {
      x.webb_styles();
      return outBytes();
    },
    /** Draw the last frame; RGBA bytes of width × height (a copy). */
    render(width, height, scale) {
      if (x.webb_render(width, height, scale) !== 0) throw new Error(outText());
      return new Uint8ClampedArray(x.memory.buffer, x.webb_pixels(), width * height * 4).slice();
    },
    /** Draw the last frame, without copying the pixels out. */
    renderOnly(width, height, scale) {
      if (x.webb_render(width, height, scale) !== 0) throw new Error(outText());
    },
    /** How many times the page has changed its storage (SPEC-7.2.8). */
    storageRevision() {
      return x.webb_storage_revision();
    },
    /** The page's storage as `keptOf` reads it. */
    storage() {
      x.webb_storage();
      return outBytes();
    },
    /** Frames, clock, raster report and logs. */
    info() {
      x.webb_info();
      return JSON.parse(outText());
    },
  };
}

/** The Trusted Types policy for the Worker's address, made once. */
let workerPolicy = null;

/**
 * `url` as the Worker constructor takes it. Where the page demands
 * Trusted Types for scripts (the web view's CSP, W2), the one policy,
 * `vy-webb`, lets through the address of vy-webb-worker.mjs beside this
 * file and nothing else.
 */
export function workerScript(url) {
  if (!globalThis.trustedTypes?.createPolicy) return url;
  const own = new URL('./vy-webb-worker.mjs', import.meta.url).href;
  workerPolicy ??= globalThis.trustedTypes.createPolicy('vy-webb', {
    createScriptURL: (u) => {
      if (u !== own) throw new TypeError(`not the web view's worker: ${u}`);
      return u;
    },
  });
  return workerPolicy.createScriptURL(url.href);
}

/** A Worker running `url`, the same in a browser and in Node. */
async function spawnWorker(url) {
  if (typeof Worker !== 'undefined') {
    const w = new Worker(workerScript(url), { type: 'module' });
    return {
      post: (m, transfer) => w.postMessage(m, transfer),
      listen: (onMessage, onError) => {
        w.onmessage = (e) => onMessage(e.data);
        w.onerror = (e) => onError(new Error(e.message ?? 'the worker failed'));
      },
      terminate: () => w.terminate(),
    };
  }
  const { Worker: NodeWorker } = await import('node:worker_threads');
  // The Worker takes none of the parent's flags: `--input-type`, say,
  // which a script given with `-e` has, stops a Worker from starting.
  const w = new NodeWorker(url, { execArgv: [] });
  return {
    post: (m, transfer) => w.postMessage(m, transfer),
    listen: (onMessage, onError) => {
      w.on('message', onMessage);
      w.on('error', onError);
    },
    terminate: () => w.terminate(),
  };
}

/**
 * Open a page in a Worker of its own (W1 punkt 7). The same as openPage,
 * but every method returns a promise, and a call that is not answered in
 * time stops the Worker: the call, and every one after it, fails with
 * Stopped. close() ends the Worker.
 * core: the compiled core module; wasm: the page's bytes.
 * options.memoryMax: as for openPage.
 * options.watchdogMs, options.loadWatchdogMs: a shorter clock than
 *   WATCHDOG_MS for each call, or than LOAD_WATCHDOG_MS for the load and
 *   GPU_WATCHDOG_MS for the calls once the page is drawn with WebGL 2
 *   (tests); never a longer one.
 */
export async function openWorkerPage(core, wasm, options = {}) {
  const { memoryMax, ...clocks } = options;
  return startWorker({ op: 'open', core, wasm, options: { memoryMax: memoryMax ?? 256 } }, clocks, 'openWorkerPage');
}

/**
 * openPackage in a Worker of its own, with the clocks of openWorkerPage
 * (options.watchdogMs, options.loadWatchdogMs) and openPackage's
 * options.live. options.onHost, a function, is given what the page asked
 * of the browser (page.host()) whenever a call's answer brings it, before
 * the call's own promise is settled (W3).
 */
export async function openWorkerPackage(core, bytes, keyFile, options = {}) {
  const [opening, clocks] = workerOpening('openWorkerPackage', { op: 'package', core, bytes, keyFile }, options);
  return startWorker(opening, clocks, 'openWorkerPackage', options.onHost);
}

/**
 * openParts in a Worker, as openWorkerPackage: `fetching.get` and
 * `fetching.wait` as fetchParts has them, and `fetching.told(parts)`, if
 * given, is told what there is to fetch before the page starts. The parts
 * are fetched here, on the main thread, and moved to the Worker one by one,
 * so that no clock runs for the network and none is held twice. The page
 * has fetchRest(), which fetches what it started without, for as long as
 * that takes, and wants(hashes), which moves what it waits for to the front
 * (what onHost is told as `wants`).
 */
export async function openWorkerParts(core, manifest, keyFile, fetching, options = {}) {
  const { get, wait, told } = fetching;
  const [opening, clocks] = workerOpening('openWorkerParts', { op: 'manifest', core, manifest, keyFile }, options);
  let give = null;
  let rest = [];
  const page = await startWorker(opening, clocks, 'openWorkerParts', options.onHost, async (parts, ask) => {
    give = (hash, bytes, ms) => ask('taking a part of the page', { op: 'part', hash, bytes }, [bytes.buffer], ms);
    rest = parts.filter((p) => p.later);
    const first = parts.filter((p) => !p.later);
    told?.([...first]);
    await fetchParts(first, { get, give, wait });
    return ask('loading the page', { op: 'opened' });
  });
  return {
    ...page,
    // While the page runs a part waits behind its calls, and has the clock
    // they have: the browser may hold the Worker while its GPU draws
    // (granskning 0200, fynd 2). None is asked for once the page is gone.
    fetchRest: () => fetchParts(rest, {
      get, wait, tries: Infinity, atOnce: LATE_AT_ONCE,
      give: (hash, bytes) => give(hash, bytes, page.clock()),
      goes: () => !page.gone(),
    }),
    wants: (hashes) => {
      const named = new Set(hashes);
      rest.sort((a, b) => named.has(b.hash) - named.has(a.hash));
    },
  };
}

/** What a Worker is told to open a page with, and the clocks among `options`. */
function workerOpening(caller, opening, options) {
  const { live, onHost, site: own, id, keeps, ...clocks } = options;
  if (onHost !== undefined && typeof onHost !== 'function') throw new Error(`${caller}: onHost is a function`);
  const given = live === true ? { live } : {};
  if (own) given.site = { origin: String(own.origin), page: String(own.page) };
  if (id !== undefined) given.id = id | 0;
  // The Worker keeps the page's storage in the browser itself (SPEC-7.2.8).
  // For a page somebody has published on the site, the account's own.
  if (keeps === true || typeof keeps === 'string') given.keeps = keeps;
  return [{ ...opening, keyFile: opening.keyFile ?? null, options: given }, clocks];
}

/**
 * A Worker, given its page by `opening`, its clocks from `options`; `rest`,
 * if given, is what is left to do with its first answer, by
 * ask(what, message, transfer), for the page to be open.
 */
async function startWorker(opening, options, caller, onHost = null, rest = null) {
  const clocks = { watchdogMs: WATCHDOG_MS, loadWatchdogMs: LOAD_WATCHDOG_MS };
  for (const key of Object.keys(options)) {
    if (!(key in clocks)) throw new Error(`${caller}: no option ${key}`);
  }
  for (const [key, most] of Object.entries(clocks)) {
    const ms = options[key];
    if (ms !== undefined && !(ms > 0 && ms <= most)) {
      throw new Error(`${caller}: ${key} ${ms} is not in 1..${most}`);
    }
  }
  let callMs = options.watchdogMs ?? WATCHDOG_MS;
  const loadMs = options.loadWatchdogMs ?? LOAD_WATCHDOG_MS;
  const gpuMs = options.loadWatchdogMs ?? GPU_WATCHDOG_MS;
  const worker = await spawnWorker(new URL('./vy-webb-worker.mjs', import.meta.url));
  const waiting = new Map();
  let next = 0;
  let dead = null;
  const stop = (why) => {
    if (dead) return;
    dead = why;
    worker.terminate();
    for (const w of waiting.values()) w.fail(why);
    waiting.clear();
  };
  worker.listen((m) => {
    // What the Worker says without being asked: whether the page's storage
    // is kept (SPEC-7.2.8).
    if (m.id === null) {
      if (m.host && onHost && !dead) onHost(m.host);
      return;
    }
    const w = waiting.get(m.id);
    if (!w) return;
    waiting.delete(m.id);
    if (m.host && onHost && !dead) onHost(m.host);
    if (m.ok) w.done(m.value);
    else w.fail(m.overBudget ? new OverBudget(m.message) : new Error(m.message));
  }, (e) => stop(new Stopped(`the worker failed: ${e.message}`)));
  // A browser that puts the page aside to show it again (its back/forward
  // cache) freezes the Worker in what it was doing. One that was creating
  // the database held its name until the page was thrown away, so that no
  // page of the site could keep anything (Chrome 153): the Worker ends
  // with the page, and viewer.mjs loads the page again if it is shown.
  globalThis.addEventListener?.('pagehide', (e) => {
    if (e.persisted) stop(new Stopped('the tab went on to another page'));
  });
  const ask = (what, message, ms, transfer = []) => {
    if (dead) return Promise.reject(dead);
    const id = next++;
    return new Promise((done, fail) => {
      const t0 = performance.now();
      const clock = setTimeout(() => {
        stop(new Stopped(`${what}: no answer from the worker in ${ms} ms; it was stopped`));
      }, ms);
      waiting.set(id, {
        done: (v) => { clearTimeout(clock); done(v); },
        fail: (e) => {
          clearTimeout(clock);
          if (e instanceof Stopped) e.afterMs = performance.now() - t0;
          fail(e);
        },
      });
      worker.post({ id, ...message }, transfer);
    });
  };
  let loaded;
  try {
    loaded = await ask('loading the page', opening, loadMs);
    if (rest) loaded = await rest(loaded, (what, message, transfer = [], ms = loadMs) => ask(what, message, ms, transfer));
  } catch (e) {
    // A page the core refused, or any other failed load: the Worker, with
    // the core in it, ends with it (granskning 0126, fynd 3).
    stop(e instanceof Stopped ? e : new Stopped(`loading the page failed: ${e.message}`));
    throw e;
  }
  const call = (method) => (...args) => ask(method, { op: 'call', method, args }, callMs);
  return {
    /** The longest a part may take now, and whether the page has stopped. */
    clock: () => Math.max(callMs, loadMs),
    gone: () => dead !== null,
    loadMs: loaded.loadMs,
    rewrittenBytes: loaded.rewrittenBytes,
    package: loaded.package,
    scene: loaded.scene,
    /**
     * Give the page its canvas, an OffscreenCanvas, moved to the Worker
     * (W3): the core draws it with WebGL 2 from then on. Its clock is
     * GPU_WATCHDOG_MS: the path compiles its shaders and checks its fill
     * first.
     */
    //
    // From then on every call has that clock too. The browser holds
    // the Worker back while its GPU has not drawn the frames before (in
    // software, as Chrome without a graphics card draws WebGL, that is
    // seconds), and a call waits behind it: that is not the page's time,
    // which its fuel holds.
    gpu: async (canvas) => {
      const drawnWith = await ask('starting WebGL 2', { op: 'call', method: 'gpu', args: [canvas] }, gpuMs, [canvas]);
      callMs = Math.max(callMs, gpuMs);
      return drawnWith;
    },
    gpuInfo: call('gpuInfo'),
    measure: call('measure'),
    ready: call('ready'),
    init: call('init'),
    wantsFrame: call('wantsFrame'),
    frame: call('frame'),
    event: call('event'),
    padDrawn: call('padDrawn'),
    tap: call('tap'),
    key: call('key'),
    pointer: call('pointer'),
    wheel: call('wheel'),
    resize: call('resize'),
    tick: call('tick'),
    wake: call('wake'),
    visibility: call('visibility'),
    /** Writes what the page has saved: the tab is about to leave it (SPEC-7.2.8). */
    keep: () => ask('keeping the storage', { op: 'keep' }, Math.max(callMs, loadMs)),
    lock: call('lock'),
    delta: call('delta'),
    fetched: call('fetched'),
    fetchCap: call('fetchCap'),
    text: call('text'),
    signed: call('signed'),
    identity: call('identity'),
    idGrant: call('idGrant'),
    audible: call('audible'),
    mute: call('mute'),
    listening: call('listening'),
    volume: call('volume'),
    mix: call('mix'),
    skip: call('skip'),
    displayList: call('displayList'),
    styles: call('styles'),
    render: call('render'),
    renderOnly: call('renderOnly'),
    info: call('info'),
    /** End the Worker; nothing more is answered. */
    close: () => stop(new Stopped('closed')),
  };
}

// ---- the main thread's half of the lock and of sound (W3, steps 2 and 3) ------------
//
// What the window's process does in the client, kept apart from the
// browser so that granskning.mjs can try it in Node (granskning 0144,
// fynd 5): viewer.mjs gives these the browser's events and does what they
// say.

/** A press opens the mouse lock this long (SPEC-E.2.1, SPEC-E.2.7). */
export const GESTURE_MS = 1000;

/**
 * The main thread's rules for the mouse lock (SPEC-7.2.4). Its own check
 * before the browser is asked (SPEC-E.2.7); Escape, which is the user's way
 * out under the lock and is held from the page, its repeats and its
 * release, as vy-shell holds it (`escape_held`, SPEC-E.2.4); and a Ctrl key
 * held since the lock was let go (SPEC-11.3.7).
 */
export function lockRules() {
  const s = {
    pressMs: null,
    // Presses the page has not answered yet: a busy Worker may take one
    // later than GESTURE_MS, and what it asks then is asked in that press.
    onTheWay: 0,
    pressSinceRelease: false,
    asked: false,
    held: false,
    escapeHeld: false,
    ctrlFromLock: false,
  };
  return {
    /**
     * The viewer gave the page a press at `ms` (SPEC-E.2.1). With `given`,
     * the promise of the page's answer, the press has not reached the page
     * until that is settled.
     */
    pressed(ms, given = null) {
      s.pressMs = ms;
      s.pressSinceRelease = true;
      if (given === null) return;
      s.onTheWay += 1;
      const there = () => { s.onTheWay -= 1; };
      given.then(there, there);
    },
    /**
     * The press was let go at `ms`: a button does what it says as it is let
     * go, and a click is one press. Within GESTURE_MS of the press it is not
     * answered until the page has answered this too, however long that takes
     * a slow machine; held longer than that it is as if it had never been.
     */
    lifted(ms, given) {
      if (s.pressMs === null || ms < s.pressMs || ms - s.pressMs > GESTURE_MS) return;
      s.onTheWay += 1;
      const there = () => { s.onTheWay -= 1; };
      given.then(there, there);
    },
    /**
     * The page asks for the lock at `ms`: 'ask' when the browser may be
     * asked now, or `b` of the POINTER_LOCK the page gets instead: 4 where
     * the browser has no Pointer Lock, 3 when this check refuses it (no
     * press within GESTURE_MS, a release by the user or the browser since
     * the last press, a hidden tab, a document without the focus, the lock
     * held or a request with the browser already, or the viewer asking the
     * user something in its row: SPEC-11.3.8, W4 step C).
     */
    ask(ms, { supported, visible, focused, asking = false }) {
      if (!supported) return 4;
      const recent = s.pressMs !== null && ms >= s.pressMs && (s.onTheWay > 0 || ms - s.pressMs <= GESTURE_MS);
      if (s.asked || s.held || !recent || !s.pressSinceRelease || !visible || !focused || asking) return 3;
      s.asked = true;
      return 'ask';
    },
    /** The browser refused the request. */
    refused() {
      s.asked = false;
    },
    /** The page let go before the browser answered: a lock that comes now is let go at once. */
    letGo() {
      s.asked = false;
    },
    /**
     * The canvas has the pointer: 'keep' when the page asked for it and has
     * not let go since; 'let go' when it has, and the viewer lets go of it
     * at once; 'refuse' when the viewer asks the user something in its row
     * (`asking`), and lets go of it at once with b = 3 for the page: no
     * page has the mouse locked while a question stands (SPEC-11.3.8,
     * granskning 0146, fynd 4), even one the browser gave late.
     */
    granted({ asking = false } = {}) {
      const wanted = s.asked;
      s.asked = false;
      if (asking) return wanted ? 'refuse' : 'let go';
      s.held = true;
      s.ctrlFromLock = false;
      return wanted ? 'keep' : 'let go';
    },
    /** granted() without a question: true for 'keep'. */
    locked() {
      return this.granted() === 'keep';
    },
    /**
     * The browser let go of the lock, with a Ctrl key down or not. `ours`
     * when the viewer let go for the page, which knows (b = 0). Otherwise
     * it was the user's Escape or the browser: a new lock needs a new
     * press (SPEC-E.2.4), and an Escape that is down now is held from the
     * page until it is up.
     */
    released(ours, ctrlHeld) {
      s.held = false;
      s.ctrlFromLock = ctrlHeld;
      if (!ours) {
        s.pressSinceRelease = false;
        s.escapeHeld = true;
      }
    },
    /**
     * What becomes of a key of the browser's keyboard, `code` its
     * KeyboardEvent.code: 'page' when it goes on as any key; 'release' for
     * Escape going down under the lock, which the viewer lets go of as the
     * user's (b = 1) and which reaches nothing; 'drop' for that Escape's
     * repeats and its release, until a new Escape that is no repeat
     * (SPEC-E.2.4). The browser takes an Escape under the lock itself, so
     * after a release by the browser the same holds.
     */
    key(code, down, repeat) {
      if (code !== 'Escape') return 'page';
      if (s.held && down) {
        if (s.escapeHeld && repeat) return 'drop';
        s.escapeHeld = true;
        return 'release';
      }
      if (!s.escapeHeld) return 'page';
      if (down && !repeat) {
        s.escapeHeld = false;
        return 'page';
      }
      if (!down) s.escapeHeld = false;
      return 'drop';
    },
    /** After a key: whether a Ctrl key is still down. A Ctrl let up ends SPEC-11.3.7's hold. */
    ctrl(stillDown) {
      if (!stillDown) s.ctrlFromLock = false;
    },
    /** The canvas lost the keyboard: its keys are let go, and a Ctrl from the lock with them. */
    blurred() {
      s.ctrlFromLock = false;
    },
    /** Keys with Ctrl are the page's now (SPEC-F.3.1, SPEC-11.3.7). */
    underLock: () => s.held || s.ctrlFromLock,
    /** The canvas has the pointer. */
    held: () => s.held,
  };
}

// ---- the gamepad (SPEC appendix L.33, SPEC-7.2.9, SPEC-7.2.10) ------------------------
//
// The browser's own gamepads, and the one the web view draws on a touch
// screen, as the page is told of them: kept apart from the browser, as the
// lock's rules are, so that pad.mjs can try them in Node. viewer.mjs reads
// the browser's gamepads and fingers, and draws.

/** The event a page of ABI 1.9 is told of a gamepad with (SPEC-L.33.1). */
export const PAD = 13;
/** The first minor ABI that has it. */
export const PAD_ABI = 9;
/** The buttons, in the order of the event's bits, which is the browser's own but for its triggers. */
export const PAD_BITS = Object.freeze({
  A: 1, B: 1 << 1, X: 1 << 2, Y: 1 << 3, LB: 1 << 4, RB: 1 << 5, SELECT: 1 << 6, START: 1 << 7,
  LS: 1 << 8, RS: 1 << 9, UP: 1 << 10, DOWN: 1 << 11, LEFT: 1 << 12, RIGHT: 1 << 13,
});
/** The browser's standard layout: the button of its own number, and the triggers among them. */
const STANDARD = ['A', 'B', 'X', 'Y', 'LB', 'RB', null, null, 'SELECT', 'START', 'LS', 'RS', 'UP', 'DOWN', 'LEFT', 'RIGHT'];
/** The client's own measures (SPEC-11.3.14), as vy-pad has them. */
const PAD_FULL = 32767;
const PAD_STEPS = 127;
const STICK_REST = 0.15;
const TRIGGER_REST = 0.05;
/** How many of the user's gamepads are looked at. */
export const PADS = 4;

const between = (v, low, high) => Math.min(high, Math.max(low, v));
/** A part of the way, −1 to 1, in the client's steps. */
const padPart = (v) => Math.sign(v) * Math.round((Math.round(Math.abs(v) * PAD_STEPS) * PAD_FULL) / PAD_STEPS);
const padPair = (first, second) => (first & 0xffff) | (second << 16);

/** A stick at x, y (−1 to 1, y down) as `b` or `c` of a PAD: without the way nearest the middle. */
export function padStick(x, y) {
  const far = Math.hypot(x, y);
  if (!(far > STICK_REST)) return 0;
  const to = (Math.min(far, 1) - STICK_REST) / (1 - STICK_REST) / far;
  return padPair(padPart(x * to), padPart(y * to));
}

/** The triggers, 0 to 1 each, as `d` of a PAD. */
export function padTriggers(left, right) {
  const way = (v) => padPart(between((v - TRIGGER_REST) / (1 - TRIGGER_REST), 0, 1) || 0);
  return padPair(way(left), way(right));
}

/** One of the browser's gamepads as the four numbers of a PAD, or null when its layout is not the standard one. */
export function padOf(gamepad) {
  if (!gamepad || gamepad.connected === false || gamepad.mapping !== 'standard') return null;
  const { buttons, axes } = gamepad;
  let bits = 0;
  STANDARD.forEach((name, i) => {
    if (name && buttons[i]?.pressed) bits |= PAD_BITS[name];
  });
  const at = (i) => between(Number(axes[i]) || 0, -1, 1);
  return [bits, padStick(at(0), at(1)), padStick(at(2), at(3)), padTriggers(buttons[6]?.value ?? 0, buttons[7]?.value ?? 0)];
}

/**
 * Which gamepad the page is told of, and what it is told next. A turn begins
 * when the page is shown in a document with the focus and nothing is asked
 * of the user, and ends with rest() (SPEC-L.33.4). In a turn the gamepad
 * whose button was last pressed is the page's (SPEC-L.33.3): a button held
 * since before the turn is no press. The browser shows a gamepad only once
 * one of its buttons is pressed, so one that appears during a turn with a
 * button down was pressed in it.
 */
export function padWatch() {
  let held = null;
  let who = null;
  let now = [0, 0, 0, 0];
  let pressed = 0;
  let told = [0, 0, 0, 0];
  const same = (a, b) => a.every((v, i) => v === b[i]);
  return {
    /**
     * What there is now: a list of `{ id, state, pressed }`, `pressed` the
     * buttons that went down since the last look, for a gamepad that says
     * so itself (the drawn one, a tap on which may be over by now).
     */
    look(pads) {
      const before = held;
      held = new Map();
      for (const p of pads.slice(0, PADS + 1)) {
        const had = before === null ? p.state[0] : before.get(p.id) ?? 0;
        const news = (p.state[0] & ~had) | (p.pressed ?? 0);
        held.set(p.id, p.state[0]);
        if (news !== 0 || p.drawn) {
          if (who !== p.id) pressed = 0;
          who = p.id;
        }
        if (who === p.id) {
          now = p.state;
          pressed |= news;
        }
      }
      if (who !== null && !held.has(who)) {
        who = null;
        now = [0, 0, 0, 0];
      }
    },
    /** The page's turn is over: the pad is at rest, and the next turn begins without a press. */
    rest() {
      held = null;
      who = null;
      now = [0, 0, 0, 0];
      pressed = 0;
    },
    /**
     * The state for the next frame, or null when the page has it. A button
     * that went down and up again since the last one is down in this frame
     * (SPEC-11.3.14).
     */
    next() {
      const state = [now[0] | pressed, now[1], now[2], now[3]];
      pressed = 0;
      if (same(state, told)) return null;
      told = state;
      return state;
    },
    /** The id of the gamepad that is the page's, or null. */
    whose: () => who,
  };
}

/** A mouse's buttons in a PointerEvent's `buttons`, by its `button`. */
const BUTTON_BITS = [1, 4, 2, 8, 16];

/**
 * What a `pointermove` says of a button: 'down' or 'up', or null for one
 * that only moved. A browser says `pointerdown` of the first button alone
 * and `pointerup` of the last; one pressed or let go while another is held
 * is a `pointermove` with that button in `button`, and the page is to hear
 * of each (SPEC-A.2.2). A move has `button` -1.
 */
export function chordOf(e) {
  const bit = BUTTON_BITS[e.button];
  if (bit === undefined) return null;
  return (e.buttons & bit) !== 0 ? 'down' : 'up';
}

/** The keys a whole screen's page has under the lock, that a browser else keeps (SPEC-7.2.15). */
const CHORDS = ['KeyW', 'KeyT', 'KeyN'];

/**
 * Which keys the web view asks the browser for (its Keyboard Lock), or null
 * for none: on the whole screen Escape, so that it lets go of the mouse and
 * does not leave the screen too, and the chords that close a tab or open
 * another, whether the mouse is locked or not: a player presses them in the
 * game's own menu too. Held down Escape leaves the screen all the same.
 * Never Tab or Meta: with them the browser would take the system's own way
 * to another window. While the row asks something the chords are the browser's.
 */
export function keysToKeep({ whole, asking = false }) {
  if (!whole) return null;
  return asking ? ['Escape'] : ['Escape', ...CHORDS];
}

/**
 * Whether the web view goes to the whole screen by itself, on a press of
 * the user's (SPEC-7.2.15): there, and nowhere else, a browser that lends
 * its keys gives Ctrl+W to the game instead of closing it. As the mouse is
 * locked by a page of the site's, not of somebody's account; and for any
 * page on the browser's own whole screen (F11), which the user went to and
 * which lends no keys. Not for one who has left the whole screen, nor
 * where the browser keeps its keys: then it would change nothing.
 */
export function wholeWithLock({ may, lends, whole, own, left, locked, f11 }) {
  return may && lends && !whole && !left && (f11 || (locked && own));
}

/** How far a finger goes from where it was laid to the end of the drawn stick, in CSS pixels. */
export const STICK_REACH = 52;
/** A finger laid on a button turns the view only once it has gone so far. */
const TURNS_AFTER = 12;
/** A touch this short that has not moved is a tap. */
const TAP_MS = 260;
/** How long RB stays for the next button after a tap on it. */
export const ARMED_MS = 3000;
/** How far outside a button's edge a thumb still finds it. */
const NEAR = 8;

/**
 * Where the drawn gamepad's parts are on a page `w` × `h` CSS pixels,
 * inside the screen's safe edges: each button's middle and radius, where
 * the stick rests and where it may be laid. The right thumb has the four
 * buttons in the corner with the shoulder buttons round them, and the cross
 * over them; the middle, where a game has who one is and its own board, is
 * left free. On a small screen all of it is a little smaller, never so that
 * a button of the first row is under 48 pixels across. `only`, when the page
 * says it (`touch`, SPEC-8.1.2), is which of the buttons there are; each is
 * where it always is, for the thumb to find.
 */
export function padLayout(w, h, { left = 0, right = 0, top = 0, bottom = 0 } = {}, only = null) {
  const edge = 10;
  const [x0, x1, y1] = [left + edge, w - right - edge, h - bottom - edge];
  const k = between(Math.min((x1 - x0) / 700, (y1 - top - edge) / 350), 0.86, 1.15);
  const big = 28 * k;
  const off = 53 * k;
  const small = 21 * k;
  const cx = x1 - off - big;
  const cy = y1 - off - big;
  const b = (x, y, r) => ({ x, y, r });
  const row = cy - off - big - small - 14 * k;
  const step = 2 * small + 9 * k;
  const reach = STICK_REACH * k;
  const buttons = {
    A: b(cx, cy + off, big),
    B: b(cx + off, cy, big),
    X: b(cx - off, cy, big),
    Y: b(cx, cy - off, big),
    LB: b(cx - off - big - 32 * k, cy + 10 * k, 25 * k),
    RB: b(cx - off - 34 * k, cy - off - 12 * k, 25 * k),
    LEFT: b(x1 - small - 2 * step, row, small),
    DOWN: b(x1 - small - step, row, small),
    RIGHT: b(x1 - small, row, small),
    UP: b(x1 - small - step, row - step, 17 * k),
    RS: b(x1 - small - 2 * step, row - step, 17 * k),
    LS: b(x0 + small, cy - off - 12 * k, small),
    SELECT: b(x1 - small - 3 * step, row - step, 17 * k),
    START: b(x1 - small, row - step, 17 * k),
  };
  return {
    k,
    buttons: only ? Object.fromEntries(Object.entries(buttons).filter(([name]) => only.includes(name))) : buttons,
    // Where the stick is drawn until a thumb is laid down, and where one may be.
    stick: { x: x0 + reach + 26 * k, y: y1 - reach - 14 * k, r: reach },
    zone: { x0: 0, y0: top + 0.3 * (h - top - bottom), x1: 0.42 * w, y1: h },
  };
}

/** The most a page writes on a button, as the manifest's rule has it (SPEC-8.1.2). */
const SIGN_MAX = 10;
/** What stands on the buttons a page has given no text of its own. */
const PAD_SIGNS = { LEFT: '←', RIGHT: '→', UP: '↑', DOWN: '↓', SELECT: 'Välj', START: 'Meny' };

/**
 * What a page has of the drawn gamepad, from its manifest's `touch`
 * (SPEC-8.1.2) or, without one, all of it: the buttons in PAD_BITS' order
 * with what stands on each, and whether there is a stick and a view.
 */
export function padParts(touch) {
  const given = touch?.buttons ?? {};
  const names = Object.keys(PAD_BITS).filter((name) => !touch || Object.hasOwn(given, name));
  return {
    signs: names.map((name) => [name, (Object.hasOwn(given, name) && [...String(given[name]).trim()].slice(0, SIGN_MAX).join('')) || (PAD_SIGNS[name] ?? name)]),
    only: touch ? names : null,
    noStick: touch?.no_stick === true,
    noLook: touch?.no_look === true,
  };
}

/** How big a sign is written on a button of radius `r`: as big as it fits, and never too small to read. */
export function signSize(sign, r) {
  const n = [...sign].length;
  return n <= 2 ? 0.78 * r : between((1.75 * r) / (0.58 * n), 9, 0.62 * r);
}

/**
 * The drawn gamepad's rules: what each finger does. `lay` with a layout,
 * then the fingers as the browser has them, and take() for what they come
 * to. The thumb in the left zone has the stick, which stands where it is
 * laid and follows one that goes past its end; one on a button holds it, and
 * turns the view when it is drawn on from there; one anywhere else turns the
 * view (`whole`, while the page has the lock) and clicks when it only taps.
 * RB is a button others are pressed with, which one thumb cannot do: tapped,
 * it goes down with the next button too, for ARMED_MS.
 */
export function touchPad({ noStick = false, noLook = false } = {}) {
  let plan = null;
  let whole = true;
  const fingers = new Map();
  let pressed = 0;
  let armed = null;
  let dx = 0;
  let dy = 0;
  const on = (x, y) => {
    let best = null;
    for (const [name, b] of Object.entries(plan.buttons)) {
      const far = Math.hypot(x - b.x, y - b.y) - b.r;
      if (far <= NEAR && (best === null || far < best.far)) best = { name, far };
    }
    return best?.name ?? null;
  };
  const stick = () => [...fingers.values()].find((f) => f.does === 'stick');
  const bits = () => {
    let all = 0;
    for (const f of fingers.values()) if (f.does === 'button') all |= PAD_BITS[f.name] | f.along;
    return all;
  };
  return {
    lay(layout, all = true) {
      plan = layout;
      whole = all;
    },
    /** A finger laid at x, y: 'stick', 'button', 'view', or null when it is not the gamepad's. */
    down(id, x, y, ms) {
      if (!plan) return null;
      const f = { x, y, x0: x, y0: y, ms, moved: false, along: 0 };
      const name = on(x, y);
      const { zone } = plan;
      const ring = Math.hypot(x - plan.stick.x, y - plan.stick.y) <= 1.5 * plan.stick.r;
      if (name) {
        f.does = 'button';
        f.name = name;
        if (name !== 'RB' && armed !== null && ms <= armed) f.along = PAD_BITS.RB;
        pressed |= PAD_BITS[name] | f.along;
        if (name === 'RB') f.disarms = armed !== null && ms <= armed;
        // Whoever holds RB itself has pressed it with another: it is no tap.
        for (const o of fingers.values()) if (o.name === 'RB') o.moved = true;
        armed = null;
      } else if (!noStick && !stick() && (whole ? x >= zone.x0 && x < zone.x1 && y >= zone.y0 && y < zone.y1 : ring)) {
        f.does = 'stick';
      } else if (whole) {
        f.does = 'view';
      } else {
        return null;
      }
      fingers.set(id, f);
      return f.does;
    },
    move(id, x, y) {
      const f = fingers.get(id);
      if (!f) return;
      if (f.does === 'stick') {
        // Past its end the stick comes along, so that it turns at once.
        const { r } = plan.stick;
        const far = Math.hypot(x - f.x0, y - f.y0);
        if (far > r) {
          f.x0 += (x - f.x0) * (1 - r / far);
          f.y0 += (y - f.y0) * (1 - r / far);
        }
      } else if (whole) {
        const far = Math.hypot(x - f.x0, y - f.y0);
        if (!f.turns && far > (f.does === 'button' ? TURNS_AFTER : TURNS_AFTER / 3)) {
          f.turns = true;
          if (f.does === 'view') f.moved = true;
        } else if (f.turns) {
          if (noLook) return;
          dx += x - f.x;
          dy += y - f.y;
        }
      }
      f.x = x;
      f.y = y;
    },
    /** The finger is lifted at `ms`: 'tap' when it only touched where the view is turned. */
    up(id, ms) {
      const f = fingers.get(id);
      if (!f) return null;
      fingers.delete(id);
      const brief = ms - f.ms <= TAP_MS && !f.moved;
      if (f.does === 'button' && f.name === 'RB' && brief) {
        // A second tap takes it back.
        armed = f.disarms ? null : ms + ARMED_MS;
      }
      return f.does === 'view' && brief ? 'tap' : null;
    },
    /** The browser took the finger. */
    lost(id) {
      fingers.delete(id);
    },
    /** All fingers lifted: the gamepad is put away. */
    clear() {
      fingers.clear();
      pressed = 0;
      armed = null;
      dx = 0;
      dy = 0;
    },
    /** What the fingers come to since the last time, the state as a PAD has it. */
    take(ms) {
      if (armed !== null && ms > armed) armed = null;
      const s = stick();
      const { r } = plan?.stick ?? { r: 1 };
      const out = {
        state: [bits(), s ? padStick((s.x - s.x0) / r, (s.y - s.y0) / r) : 0, 0, 0],
        pressed,
        dx,
        dy,
        touched: fingers.size > 0 || pressed !== 0,
      };
      pressed = 0;
      dx = 0;
      dy = 0;
      return out;
    },
    /** What is to be seen of it: the buttons down, whether RB waits for the next, and the stick. */
    shows() {
      const s = stick();
      return { down: bits(), armed: armed !== null, stick: s ? { x: s.x0, y: s.y0, dx: s.x - s.x0, dy: s.y - s.y0 } : null };
    },
  };
}

/**
 * How fine a 3D page is drawn on a touch screen: the most physical pixels,
 * fewer when its pictures come slowly. `ms` is the time since the last
 * picture; the answer is null, or a new number of pixels.
 */
export function finePixels(steps) {
  let at = 0;
  let n = 0;
  let all = 0;
  let slow = 0;
  return {
    pixels: () => steps[at],
    took(ms) {
      // A page that was hidden or waited for something is not slow.
      if (!(ms > 0 && ms < 400)) return null;
      n += 1;
      all += ms;
      if (all < 2000) return null;
      slow = all / n > 28 ? slow + 1 : 0;
      n = 0;
      all = 0;
      if (slow < 2 || at + 1 >= steps.length) return null;
      slow = 0;
      at += 1;
      return steps[at];
    },
  };
}

/**
 * Whether a browser event is a user gesture that lets the browser start
 * sound (W3, step 3): the browser's own rule for user activation. A key
 * going down that is no repeat and not Escape, a mouse button going down,
 * and a finger or a pen lifted. `type` is the event's, with its `code`,
 * `repeat` and `pointerType`.
 */
export function audioGesture(type, { code = '', repeat = false, pointerType = 'mouse' } = {}) {
  if (type === 'keydown') return !repeat && code !== 'Escape';
  if (type === 'pointerdown') return pointerType === 'mouse';
  if (type === 'pointerup') return pointerType !== 'mouse';
  return false;
}

/**
 * The text a key gives a page with `ime` (W4, stage B, SPEC-7.2.6): the
 * KeyboardEvent's `key` when it is one character that is no control
 * character, and the key is pressed without Ctrl, Alt or Meta (AltGr,
 * which is Ctrl and Alt, gives nothing) and is no part of a composition;
 * null otherwise. No paste, no composition, no keyboard on a screen.
 */
export function textOf(e) {
  if (e.ctrlKey || e.altKey || e.metaKey || e.isComposing) return null;
  const chars = [...String(e.key ?? '')];
  if (chars.length !== 1 || /\p{Cc}/u.test(chars[0])) return null;
  return chars[0];
}

/**
 * What the row says the page has in the web view's mode (SPEC-7.2.3), by
 * `page.package`'s `net`, `ime` and `storage` ('full' when the browser did
 * not take what the page last saved): what it was given, plainly,
 * and where it keeps things, or that it keeps nothing (granskning 0145,
 * fynd 3).
 */
export function modeText({ net = false, ime = false, storage = false } = {}) {
  const has = [
    net && 'når bara sina egna rum',
    ime && 'får text från tangentbordet',
  ].filter(Boolean);
  const keeps = storage === 'full' ? 'kan inte spara, webbläsaren tar inte emot det'
    : storage ? 'sparar i den här webbläsaren' : 'sparar inget';
  if (has.length === 0) {
    return storage ? `Webbvisningens läge: sidan ${keeps}.`
      : 'Webbvisningens läge: sidan får inga behörigheter här och sparar inget.';
  }
  return `Webbvisningens läge: sidan ${has.join(' och ')} här, och ${keeps}.`;
}

// ---- what a page keeps in the browser (SPEC-7.2.8) ----------------------------------

/** The most a page's storage holds, a key of it and a value, as `vy_runtime::kept` reads them. */
const MAX_KEPT_BYTES = 16 << 20;
const MAX_KEPT_KEY = 256;
const MAX_KEPT_VALUE = 1 << 20;
/** A key as text, for a Map: one character a byte. */
const keyText = (key) => String.fromCharCode(...key);

/** The entries of `vy_runtime::kept`'s bytes: a Map from the key's text to [key, value]. */
export function keptOf(bytes) {
  const all = new Map();
  const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let at = 0;
  const take = () => {
    const n = v.getUint32(at, true);
    at += 4 + n;
    if (at > bytes.length) throw new RangeError('storage cut short');
    return bytes.slice(at - n, at);
  };
  while (at < bytes.length) {
    const key = take();
    all.set(keyText(key), [key, take()]);
  }
  return all;
}

/** The other way: entries `[key, value]` as `vy_runtime::kept` reads them. */
export function keptBytes(entries) {
  const list = [...entries];
  const out = new Uint8Array(list.reduce((n, [k, v]) => n + 8 + k.length + v.length, 0));
  const v = new DataView(out.buffer);
  let at = 0;
  for (const part of list.flat()) {
    v.setUint32(at, part.length, true);
    out.set(part, at + 4);
    at += 4 + part.length;
  }
  return out;
}

/**
 * The site's IndexedDB, `vy-webb-lager`, store `kept`: a page's key to its
 * value, both bytes. It is the origin's, as in the client (SPEC-9.5.1):
 * every page of the site that asks for `storage` has the same. The pages an
 * `account` has published there (`/~ada/…`) are another origin's in the
 * client, and have a store of their own here, `vy-webb-lager~ada`.
 */
export function keptStore(indexedDB = globalThis.indexedDB, account = null) {
  const NAME = account === null ? 'vy-webb-lager' : `vy-webb-lager~${account}`;
  const open = () => new Promise((done, fail) => {
    const r = indexedDB.open(NAME, 1);
    r.onupgradeneeded = () => r.result.createObjectStore('kept');
    r.onsuccess = () => done(r.result);
    r.onerror = () => fail(r.error);
    r.onblocked = () => fail(new Error('the store is held by another tab'));
  });
  const run = async (mode, f) => {
    const db = await open();
    try {
      return await new Promise((done, fail) => {
        const t = db.transaction('kept', mode);
        const got = f(t.objectStore('kept'));
        t.oncomplete = () => done(got);
        t.onerror = () => fail(t.error);
        t.onabort = () => fail(t.error);
      });
    } finally {
      db.close();
    }
  };
  return {
    read: async () => {
      // A visitor for whom no page has kept anything gets no database of it.
      const all = await indexedDB.databases?.();
      if (all && !all.some((d) => d.name === NAME)) return [];
      const [keys, values] = await run('readonly', (s) => [s.getAllKeys(), s.getAll()]);
      return keys.result.map((k, i) => [new Uint8Array(k), new Uint8Array(values.result[i])]);
    },
    change: (put, drop) => run('readwrite', (s) => {
      for (const key of drop) s.delete(key);
      for (const [key, value] of put) s.put(value, key);
    }),
  };
}

/**
 * Keeps one page's storage in `store`: `load()` gives what the page starts
 * with, and `save(bytes)` writes what the page has changed since, in one
 * transaction, and leaves what another tab of the site has written under
 * other keys as it is.
 */
export function keeper(store) {
  let base = new Map();
  return {
    async load() {
      // What no page can have saved (SPEC-9.3.2, SPEC-5.2.9) is not given
      // to one, and then not taken for deleted either: it stays as it is.
      let total = 0;
      const own = (await store.read()).filter(([k, v]) => {
        const n = k.length + v.length;
        if (k.length > MAX_KEPT_KEY || v.length > MAX_KEPT_VALUE || total + n > MAX_KEPT_BYTES) return false;
        total += n;
        return true;
      });
      base = new Map(own.map((e) => [keyText(e[0]), e]));
      return keptBytes(own);
    },
    async save(bytes) {
      const now = keptOf(bytes);
      const same = (a, b) => a.length === b.length && a.every((v, i) => v === b[i]);
      const put = [...now].filter(([k, [, v]]) => !base.has(k) || !same(base.get(k)[1], v)).map(([, e]) => e);
      const drop = [...base].filter(([k]) => !now.has(k)).map(([, [key]]) => key);
      if (put.length || drop.length) await store.change(put, drop);
      base = now;
    },
  };
}

/** Methods by `vy_abi::method`. */
const METHODS = ['GET', 'POST', 'PUT', 'DELETE'];
/** E_DENIED and E_NET (SPEC bilaga A). */
export const E_DENIED = -1;
export const E_NET = -31;

/**
 * How long a page's request may take, answer and body, before it is given
 * up with E_NET: the client's whole-request timeout (vy-proto's
 * `Options::new`), so that a server that never answers holds one of the
 * page's 64 requests (SPEC-9.3.1) no longer here than there (granskning
 * 0145).
 */
export const FETCH_TIMEOUT_MS = 30_000;

/**
 * Make a page's request of its rooms with the browser's fetch (W4, stage
 * B, SPEC-7.2.6), from the main thread. The core gives only those; this
 * tries again that `req.url` is `origin` + `/_vy/room/<page>/` and one
 * segment of at most 16 lower-case letters, or, with `identity` (W4, step
 * C, SPEC-7.2.7: the page may ask who the user is), the ID service's
 * `/_vy/id/nonce` or `/_vy/keep/<page>/` and such a segment; and makes
 * nothing otherwise (E_DENIED). No cookies, no Referer, no redirect
 * followed (E_NET), not from the cache, the body read to `cap` + 1 bytes,
 * and all of it given up after `timeoutMs` (E_NET). `fetchImpl` is the
 * browser's fetch, or a test's. The status and the body.
 */
export async function pageFetch(req, {
  origin, page, cap, identity = false, fetchImpl = globalThis.fetch, timeoutMs = FETCH_TIMEOUT_MS,
}) {
  const under = (prefix) => req.url.startsWith(prefix) && /^[a-z]{1,16}$/.test(req.url.slice(prefix.length));
  const own = under(`${origin}/_vy/room/${page}/`)
    || (identity === true && (req.url === `${origin}/_vy/id/nonce` || under(`${origin}/_vy/keep/${page}/`)));
  const method = METHODS[req.method];
  if (!own || !method) {
    return { status: E_DENIED, body: new Uint8Array(0) };
  }
  let response;
  try {
    response = await fetchImpl(req.url, {
      method,
      body: method === 'GET' || req.body.length === 0 ? undefined : req.body,
      credentials: 'omit',
      redirect: 'error',
      referrerPolicy: 'no-referrer',
      cache: 'no-store',
      mode: 'same-origin',
      signal: AbortSignal.timeout(timeoutMs),
    });
  } catch {
    return { status: E_NET, body: new Uint8Array(0) };
  }
  try {
    return { status: response.status, body: await readCapped(response, cap) };
  } catch {
    return { status: E_NET, body: new Uint8Array(0) };
  }
}

// ---- the browser's web key and its pairing (W4, step C, SPEC-7.2.7) ----------------
//
// The web view has no identity key and never sees a password. It makes a
// key of its own with WebCrypto, which no script can read out, keeps it in
// the site's IndexedDB, and pairs it with an account through VyberWeb: the
// site's ID service gives a code, the user approves it on the page
// `koppla` in VyberWeb, and the service then gives the browser web
// certificates by an issuer of their own, `webb.<host>`, that hold only at
// that service (vy-id's `service/webb.rs`). What is sent is the service's
// own binary form.

/** The version byte of the service's bodies, and the lengths of their parts. */
const ID_VERSION = 1;
const NONCE_LEN = 88;
/** The letters of a code (vy-id's CODE_LEN). */
export const CODE_LEN = 8;
/** How often the viewer asks whether a code was approved, in ms: the service's limit is 120 a minute. */
export const PAIR_POLL_MS = 3000;
/** How long a code holds at the service (vy-id's CODE_MS). */
export const CODE_MS = 5 * 60 * 1000;
/** A web certificate is renewed before an assertion when it has less than this left, in seconds. */
export const RENEW_AHEAD_S = 3600;
/** A yes counts once the question has stood this long (SPEC-11.3.8). */
export const YES_AFTER_MS = 700;

const ascii = (t) => new TextEncoder().encode(t);
const joined = (...parts) => {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
};
const u8 = (n) => Uint8Array.of(n);
/** Bytes in hex. */
export const hexOf = (bytes) => Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
const str8 = (bytes) => joined(u8(bytes.length), bytes);
const u16le = (n) => Uint8Array.of(n & 0xff, (n >> 8) & 0xff);

/**
 * What a `VYC1` certificate says (SPEC-G.2.4), with nothing checked but
 * its form: its level, account, key, times (seconds), name and issuer;
 * null for bytes that are not one.
 */
export function certOf(bytes) {
  try {
    const b = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
    const v = new DataView(b.buffer, b.byteOffset, b.byteLength);
    if (new TextDecoder().decode(b.subarray(0, 4)) !== 'VYC1') return null;
    let at = 4;
    const level = b[at++];
    const uid = b.slice(at, at += 16);
    const key = b.slice(at, at += 32);
    const issued = Number(v.getBigUint64(at, true));
    const expires = Number(v.getBigUint64(at + 8, true));
    at += 16;
    const name = new TextDecoder('utf-8', { fatal: true }).decode(b.subarray(at + 1, at + 1 + b[at]));
    at += 1 + b[at];
    const issuer = new TextDecoder('utf-8', { fatal: true }).decode(b.subarray(at + 1, at + 1 + b[at]));
    at += 1 + b[at];
    if (at + 64 !== b.length) return null;
    return { level, uid, key, issued, expires, name, issuer };
  } catch {
    return null;
  }
}

/**
 * The bytes an assertion's key signs (SPEC-G.2.4, vy-id's
 * `assert_message`): "vy-id assert 1" and a zero byte, the origin with its
 * length in a byte, the challenge with its length in two, and SHA-256 of
 * the certificate.
 */
export async function assertionMessage(origin, challenge, cert, subtle = globalThis.crypto.subtle) {
  const digest = new Uint8Array(await subtle.digest('SHA-256', cert));
  return joined(ascii('vy-id assert 1\0'), str8(ascii(origin)), u16le(challenge.length), challenge, digest);
}

/** `VYA1`: the certificate with its length in two bytes, and the signature. */
export function assertionOf(cert, sig) {
  return joined(ascii('VYA1'), u16le(cert.length), cert, sig);
}

/**
 * A record kept in memory, for Node and the tests: the same three calls
 * as idbStore().
 */
export function memoryStore() {
  let kept = null;
  return {
    get: async () => kept,
    put: async (record) => { kept = record; },
    clear: async () => { kept = null; },
  };
}

/**
 * The site's IndexedDB, `vy-webb`, store `id`: one record, the web key
 * (a CryptoKey that cannot be read out, kept as the browser keeps one),
 * its public half, the certificate and whether the user said yes.
 */
export function idbStore(indexedDB = globalThis.indexedDB) {
  const open = () => new Promise((done, fail) => {
    const r = indexedDB.open('vy-webb', 1);
    r.onupgradeneeded = () => r.result.createObjectStore('id');
    r.onsuccess = () => done(r.result);
    r.onerror = () => fail(r.error);
  });
  const run = async (mode, f) => {
    const db = await open();
    try {
      return await new Promise((done, fail) => {
        const t = db.transaction('id', mode);
        const r = f(t.objectStore('id'));
        t.oncomplete = () => done(r?.result ?? null);
        t.onerror = () => fail(t.error);
        t.onabort = () => fail(t.error);
      });
    } finally {
      db.close();
    }
  };
  return {
    get: () => run('readonly', (s) => s.get('web')),
    put: (record) => run('readwrite', (s) => s.put(record, 'web')),
    clear: () => run('readwrite', (s) => s.delete('web')),
  };
}

/**
 * The browser's web key and its pairing with the site's ID service (W4,
 * step C, SPEC-7.2.7). `origin` is the site's (location.origin), `host`
 * the host the service signs as (its page's `<meta name="vy-id">`, which
 * is location.host when the web view may pair at all), `store` where the
 * record is kept (idbStore(), or memoryStore()), `subtle` WebCrypto's,
 * `fetchImpl` the browser's fetch and `now` the clock in seconds.
 *
 * The key is made with `extractable` false: the browser signs with it and
 * nothing reads it out. Each request the service is to believe is signed
 * with it over the service's nonce. The answers are the service's: a
 * status, or E_NET when there was none.
 */
export function webId({
  origin, host, store, subtle = globalThis.crypto?.subtle, fetchImpl = globalThis.fetch,
  now = () => Date.now() / 1000,
}) {
  const post = async (verb, body) => {
    try {
      // A verb of the service's, or a path of the site it is the service of.
      const r = await fetchImpl(verb.startsWith('/') ? `${origin}${verb}` : `${origin}/_vy/id/${verb}`, {
        method: 'POST',
        body,
        credentials: 'omit',
        redirect: 'error',
        referrerPolicy: 'no-referrer',
        cache: 'no-store',
        mode: 'same-origin',
        signal: AbortSignal.timeout(FETCH_TIMEOUT_MS),
      });
      return { status: r.status, body: new Uint8Array(await r.arrayBuffer()) };
    } catch {
      return { status: E_NET, body: new Uint8Array(0) };
    }
  };
  /** What the service last answered when it was asked for a nonce: 429 is one who asks too often. */
  let answered = 0;
  const nonce = async () => {
    const r = await post('nonce', u8(ID_VERSION));
    answered = r.status;
    if (r.status !== 200 || r.body.length < 1 + NONCE_LEN) return null;
    return r.body.slice(1, 1 + NONCE_LEN);
  };
  /**
   * The version, the public key, a nonce and the key's signature over the
   * tag, the host and those; with what stands before the key and after it,
   * for the requests that say more.
   */
  const byKey = async (record, verb, tag, { before = new Uint8Array(0), after = new Uint8Array(0), given = null } = {}) => {
    const n = given ?? await nonce();
    if (!n) return { status: answered === 429 ? 429 : E_NET, body: new Uint8Array(0) };
    const body = joined(u8(ID_VERSION), before, record.pub, after, n);
    const sig = new Uint8Array(await subtle.sign('Ed25519', record.priv, joined(ascii(tag), str8(ascii(host)), body)));
    return post(verb, joined(body, sig));
  };
  /** A web certificate for the record, renewed: 'paired', 'waiting', 'gone' or 'net'. */
  const renew = async (record) => {
    const r = await byKey(record, 'webb-cert', 'vy-id webb cert 1\0');
    if (r.status === 200 && r.body[1] === 1) {
      const cert = r.body.slice(2);
      const said = certOf(cert);
      if (!said || said.issuer !== `webb.${host}`) return 'net';
      await store.put({ ...record, cert });
      return 'paired';
    }
    if (r.status === 200 && r.body[1] === 0) return 'waiting';
    // Only the service's word that the browser is not paired ends it here:
    // a nonce that did not hold, or a site without web certificates for a
    // while, is tried again later.
    if (r.status === 410) {
      await store.clear();
      return 'gone';
    }
    return 'net';
  };
  /** The number of the account the page is about; sixteen zeros for whichever is logged in. */
  let account = new Uint8Array(16);
  /** The browser's web key, made when it has none. */
  const own = async () => {
    const kept = await store.get();
    if (kept) return kept;
    const pair = await subtle.generateKey({ name: 'Ed25519' }, false, ['sign']);
    const pub = new Uint8Array(await subtle.exportKey('raw', pair.publicKey));
    const record = { priv: pair.privateKey, pub, cert: null, yes: false };
    await store.put(record);
    return record;
  };
  /** An assertion of the record's over `challenge`, for the service's own site. */
  const signs = async (record, challenge) => {
    const message = await assertionMessage(`vy://${host}`, challenge, record.cert, subtle);
    return assertionOf(record.cert, new Uint8Array(await subtle.sign('Ed25519', record.priv, message)));
  };
  return {
    post,
    /** The web key's public half and a nonce, for a passkey to sign (SPEC-7.2.11). */
    fresh: async () => ({ pub: (await own()).pub, nonce: await nonce(), status: answered }),
    /** From now on this page is about the account `uid`, and does nothing with another's (`mine`). */
    speaksFor(uid) { account = uid.slice(); },
    /** Ask for something that is the account's: 412 when somebody else has logged in here since. */
    async mine(verb, tag, { before = new Uint8Array(0), ...parts } = {}) {
      return this.ask(verb, tag, { ...parts, before: joined(before, account) });
    },
    /** Ask the service `verb`, signed with the web key, over the nonce `given` or a new one: `make` makes a key when there is none. */
    async ask(verb, tag, { make = false, ...parts } = {}) {
      const record = make ? await own() : await store.get();
      return record ? byKey(record, verb, tag, parts) : { status: 410, body: new Uint8Array(0) };
    },
    /**
     * This service's word to the site `site` on who the person is, for the
     * browser there that has the code `code` (SPEC-7.2.12): the pass, or null.
     */
    async pass(site, code) {
      const n = await nonce();
      const record = await store.get();
      if (!n || !record?.cert || (account.some(Boolean) && hexOf(certOf(record.cert).uid) !== hexOf(account))) return null;
      const body = joined(u8(ID_VERSION), str8(ascii(site)), ascii(code), n, await signs(record, n));
      const r = await post('pass', body);
      return r.status === 200 ? r.body.slice(1) : null;
    },
    /** Bring a pass for the code this browser was given here: whether it is paired now. The person said yes where the pass was given. */
    async passIn(pass) {
      const record = await store.get();
      if (!record || pass.length > 1024) return false;
      const r = await post('pass-in', joined(u8(ID_VERSION), record.pub, u16le(pass.length), pass));
      if (r.status !== 200 || (await renew(record)) !== 'paired') return false;
      await store.put({ ...(await store.get()), yes: true });
      return true;
    },
    /** Forget the key here, when the service has forgotten it already. */
    forget: () => store.clear(),
    /** What is kept: the record, or null. */
    record: () => store.get(),
    /** Who the certificate kept says the browser is, or null. */
    async who() {
      const r = await store.get();
      return r?.cert ? certOf(r.cert) : null;
    },
    /**
     * A code for this browser (webb-begin), with a new web key when it
     * has none: the code, or null and the status the service gave.
     */
    async begin() {
      const record = await own();
      const r = await byKey(record, 'webb-begin', 'vy-id webb begin 1\0');
      if (r.status !== 200 || r.body.length !== 1 + CODE_LEN) return { code: null, status: r.status };
      return { code: new TextDecoder().decode(r.body.subarray(1)), status: 200 };
    },
    /** Whether the code was approved: 'paired' (the certificate kept), 'waiting', 'gone' or 'net'. */
    async poll() {
      const record = await store.get();
      return record ? renew(record) : 'gone';
    },
    /**
     * Whether `code` was approved, without a nonce or a signature
     * (`webb-wait`, which the service counts under a limit of its own,
     * granskning 0146, fynd 6): 'waiting', 'approved' (poll() then gets
     * the certificate), 'gone' or 'net'.
     */
    async wait(code) {
      const record = await store.get();
      if (!record) return 'gone';
      const r = await post('webb-wait', joined(u8(ID_VERSION), record.pub, ascii(code)));
      if (r.status === 200 && r.body[1] === 0) return 'waiting';
      if (r.status === 200 && r.body[1] === 1) return 'approved';
      return r.status === 410 ? 'gone' : 'net';
    },
    /**
     * An assertion for a page of the site (SPEC-G.2.4): over `vy://` and
     * the service's host, never anything the page says, and `challenge`;
     * with the certificate renewed first when it has less than
     * RENEW_AHEAD_S left. { status: 0, bytes }, or E_DENIED when the
     * browser is no longer paired, E_NET when no certificate could be had.
     */
    async assert(challenge) {
      let record = await store.get();
      if (!record?.cert) return { status: E_DENIED };
      const said = certOf(record.cert);
      if (!said || said.expires - now() < RENEW_AHEAD_S) {
        const renewed = await renew(record);
        if (renewed === 'gone') return { status: E_DENIED };
        record = await store.get();
        const fresh = record?.cert ? certOf(record.cert) : null;
        if (!fresh || fresh.expires <= now()) return { status: E_NET };
      }
      return { status: 0, bytes: await signs(record, challenge) };
    },
    /** The user said yes for the site (SPEC-G.2.1): kept until the browser is unpaired. */
    async remember() {
      const record = await store.get();
      if (record) await store.put({ ...record, yes: true });
    },
    /** End the pairing here and at the service (webb-end), and forget the key. */
    async end() {
      const record = await store.get();
      if (record) await byKey(record, 'webb-end', 'vy-id webb end 1\0');
      await store.clear();
    },
    renew: async () => {
      const record = await store.get();
      return record ? renew(record) : 'gone';
    },
  };
}

/** So far from where a finger pressed before the question another press is meant for it, in CSS pixels. */
export const FINGER_AWAY = 60;
/** So long before a question a finger's press in the row's place still counts. */
const FINGER_RECENT_MS = 3000;

/**
 * The main thread's checks before the user is asked who they are
 * (SPEC-G.2.5, as the window's process makes them): a press it gave the
 * page within GESTURE_MS that has not led to a question already, the tab
 * shown, the document with the focus, and no other question waiting.
 * And the question's own clock: a yes counts once it has stood
 * YES_AFTER_MS without a break (SPEC-11.3.8).
 */
export function idRules() {
  const s = { pressMs: null, used: true, asking: false, shownAt: null, at: null, fingers: [], places: [] };
  const away = (x, y) => (p) => Math.hypot(x - p.x, y - p.y) >= FINGER_AWAY;
  return {
    /** The viewer gave the page a press at `ms`. */
    pressed(ms) {
      s.pressMs = ms;
      s.used = false;
    },
    /** May the user be asked now? The press is used when they may. */
    ask(ms, { visible, focused }) {
      const recent = s.pressMs !== null && ms >= s.pressMs && ms - s.pressMs <= GESTURE_MS;
      if (!recent || s.used || !visible || !focused || s.asking) return false;
      s.used = true;
      s.asking = true;
      return true;
    },
    /** Whether a question stands: no lock is given meanwhile (SPEC-11.3.8). */
    asking: () => s.asking,
    /**
     * The question is on the row from `ms`, or again after a break (a
     * hidden tab). `under`, the pointer's place when the question came
     * under it: a yes then counts only once the pointer has moved from
     * there (SPEC-11.3.8, granskning 0146, fynd 4).
     */
    shown(ms, { under = null } = {}) {
      s.shownAt = ms;
      s.at = under;
    },
    /** The pointer is at `x`, `y`: when that is not where the question came under it, it has moved. */
    moved(x, y) {
      if (s.at && (x !== s.at.x || y !== s.at.y)) s.at = null;
    },
    /**
     * A finger is laid at `x`, `y` at `ms`, in the row (`inRow`) or not. It
     * goes from place to place through the air, so where it was says
     * nothing of what it means: a question that came where a finger has
     * been pressing waits for a press well away (FINGER_AWAY) from every
     * place in the row or beside it that was pressed shortly before it.
     * Outside the row, the question then stands its time anew. The same
     * place pressed again is never a yes (granskning 0204, fynd 2 and 14).
     */
    finger(x, y, ms, inRow) {
      s.fingers = [...s.fingers.slice(-31), { x, y, ms }];
      if (!s.at || ![s.at, ...s.places].every(away(x, y))) return;
      s.at = null;
      if (!inRow) s.shownAt = ms;
    },
    /** Where a finger last pressed in `row` ({left, top, right, bottom}) or beside it shortly before `ms`, or null; the others are remembered too. */
    pressedIn(row, ms) {
      s.places = s.fingers.filter((f) => ms - f.ms <= FINGER_RECENT_MS
        && Math.hypot(Math.max(row.left - f.x, f.x - row.right, 0), Math.max(row.top - f.y, f.y - row.bottom, 0)) < FINGER_AWAY);
      const last = s.places.at(-1);
      return last ? { x: last.x, y: last.y } : null;
    },
    /** Whether a yes waits for the pointer to move. */
    needsMove: () => s.asking && s.at !== null,
    /** The question went away for a while: its clock begins again when it is back. */
    broken() {
      s.shownAt = null;
    },
    /** Whether a yes at `ms` counts. */
    yesCounts(ms) {
      return s.asking && s.shownAt !== null && s.at === null && ms - s.shownAt >= YES_AFTER_MS;
    },
    /** The user answered, or the question was taken away. */
    answered() {
      s.asking = false;
      s.shownAt = null;
      s.at = null;
    },
  };
}

/** How far ahead of what is heard the mix is queued, in seconds (W3, step 3). */
export const LEAD_S = 0.08;
/** The loudest sample the client plays: its own loudness, half the output's swing (SPEC-11.3.6). */
export const LOUDEST = 16383;

/**
 * The web view's sound output (SPEC-7.2.5): the core's mix queued on a Web
 * Audio context, LEAD_S ahead of what is heard. `make()` makes the context
 * (in a gesture); `page` has mix(frames) and skip(frames), as the Worker
 * gives them; `clock()` is the browser's clock in ms. This is the main
 * thread's half of SPEC-F.2.9, which does not rely on the Worker, where the
 * page runs: it plays nothing while the page is silenced or not heard,
 * stops what is queued at once, drops a block that was on its way when the
 * page stopped being heard, and holds every sample to the client's
 * loudness (SPEC-11.3.6).
 */
export function audioOut({ make, page, clock }) {
  const o = {
    ctx: null, until: 0, sources: new Set(), heard: false, muted: false, generation: 0,
    skipped: null, frames: 0, peak: 0,
  };
  const silence = () => {
    o.generation++;
    for (const source of o.sources) {
      try { source.stop(); } catch {}
      try { source.disconnect(); } catch {}
    }
    o.sources.clear();
    o.until = 0;
  };
  const queue = (pcm) => {
    const ctx = o.ctx;
    const n = pcm.length >> 1;
    const buffer = ctx.createBuffer(2, n, MIX_RATE);
    const left = buffer.getChannelData(0);
    const right = buffer.getChannelData(1);
    let peak = 0;
    for (let i = 0; i < n; i++) {
      const l = Math.max(-LOUDEST - 1, Math.min(LOUDEST, pcm[2 * i]));
      const r = Math.max(-LOUDEST - 1, Math.min(LOUDEST, pcm[2 * i + 1]));
      left[i] = l / 32768;
      right[i] = r / 32768;
      peak = Math.max(peak, Math.abs(l), Math.abs(r));
    }
    const source = ctx.createBufferSource();
    source.buffer = buffer;
    source.connect(ctx.destination);
    source.onended = () => o.sources.delete(source);
    o.sources.add(source);
    source.start(o.until);
    o.until += n / MIX_RATE;
    o.frames += n;
    o.peak = peak;
  };
  return {
    /** A user gesture (audioGesture): the context is made, or resumed while it does not run. */
    gesture() {
      if (!o.ctx) o.ctx = make();
      if (o.ctx && o.ctx.state !== 'running') o.ctx.resume?.()?.catch?.(() => {});
    },
    /** Whether the page is heard: its tab shown, the document with the focus. True when it changed. */
    heard(on) {
      if (on === o.heard) return false;
      o.heard = on;
      if (!on) silence();
      return true;
    },
    /** The user silences the page, or lets it sound again: silenced, nothing is queued. */
    muted(on) {
      o.muted = on;
      if (on) silence();
    },
    /** Stop everything queued: it is not heard, and does not go on later (SPEC-F.2.6). */
    silence,
    /**
     * Feed the output once: a block of the mix while the page is heard
     * and not silenced and the context runs; otherwise the mix's time goes
     * by unheard on the browser's clock (SPEC-F.2.8).
     */
    async pump() {
      const ctx = o.ctx;
      if (ctx && ctx.state === 'running' && o.heard && !o.muted) {
        o.skipped = null;
        const now = ctx.currentTime;
        if (o.until < now + 0.005) o.until = now + 0.02;
        const want = Math.round((now + LEAD_S - o.until) * MIX_RATE);
        if (want < 128) return;
        const generation = o.generation;
        const pcm = await page.mix(want);
        // Silenced, not heard or stopped while the block was on its way:
        // it is dropped (SPEC-F.2.6).
        if (generation !== o.generation || !o.heard || o.muted || ctx.state !== 'running') return;
        queue(pcm);
        return;
      }
      const t = clock();
      const frames = o.skipped === null ? 0 : Math.round((t - o.skipped) * MIX_RATE / 1000);
      o.skipped = t;
      if (frames > 0) await page.skip(Math.min(frames, 0xffffffff));
    },
    /** Blocks queued and not played yet. */
    queued: () => o.sources.size,
    /** For the row and the tests: the context's state, the frames queued so far, the loudest sample of the last block. */
    state: () => ({ output: o.ctx?.state ?? null, frames: o.frames, peak: o.peak, queued: o.sources.size }),
  };
}

/** Physical pixels for a logical size, as vy-cli rounds them. */
export function physical(width, height, scale) {
  return [Math.max(1, Math.round(width * scale)), Math.max(1, Math.round(height * scale))];
}

/** Event kinds (SPEC bilaga A). */
export const KIND = {
  pointer_move: 1, pointer_down: 2, pointer_up: 3, scroll: 4, key_down: 5, key_up: 6, pointer_leave: 9,
};

/**
 * Run a conformance case as vy-cli's runner does: init, frames while the
 * page wants them (at most `frames`, 1 + the events by default), each
 * event followed by the frames it asks for, at most `after_frames` of
 * them before the next event when it says so. Tab and a press move the
 * host's focus in the core, as in the client (SPEC-10.3.1). The fuel of
 * every frame, and the page open after its last frame. `open` is openPage
 * or openWorkerPage.
 */
export async function runCase(core, wasm, kase, open = openPage) {
  const page = await open(core, wasm, { memoryMax: kase.memoryMax });
  const events = kase.events ?? [];
  const cap = kase.frames ?? 1 + events.length;
  const frames = [];
  const t0 = performance.now();
  const initFuel = await page.init(kase.width, kase.height, kase.scale);
  const run = async (most = Infinity) => {
    let ran = 0;
    while (frames.length < cap && ran < most && (await page.wantsFrame())) {
      frames.push(await page.frame());
      ran++;
    }
  };
  const x100 = (v) => Math.round(v * 100);
  for (const e of events) {
    await run(e.after_frames ?? Infinity);
    switch (e.kind) {
      case 'pointer_move': await page.event(KIND.pointer_move, x100(e.x), x100(e.y), e.buttons ?? 0, e.modifiers ?? 0); break;
      case 'pointer_down': await page.event(KIND.pointer_down, x100(e.x), x100(e.y), e.button ?? 1, e.modifiers ?? 0); break;
      case 'pointer_up': await page.event(KIND.pointer_up, x100(e.x), x100(e.y), e.button ?? 1, e.modifiers ?? 0); break;
      case 'pointer_leave': await page.event(KIND.pointer_leave, 0, 0, 0, 0); break;
      case 'scroll': await page.event(KIND.scroll, x100(e.dx ?? 0), x100(e.dy), e.lines ? 1 : 0, e.modifiers ?? 0); break;
      case 'key_down': await page.event(KIND.key_down, e.code, e.modifiers ?? 0, e.repeat ? 1 : 0, 0); break;
      case 'key_up': await page.event(KIND.key_up, e.code, e.modifiers ?? 0, 0, 0); break;
      default: throw new Error(`event ${e.kind}: not in the web view`);
    }
  }
  await run();
  const runMs = performance.now() - t0;
  return { page, initFuel, frames, runMs };
}

/** At least so long between two writes of a page's storage. */
export const KEEP_EVERY_MS = 1000;
/** So long after a write the browser refused it is tried again. */
export const KEEP_AGAIN_MS = 5000;

/**
 * Keeps a page's storage as it changes: the first change at once, for a
 * tab that is reloaded or left ends the Worker before a write that waits
 * (granskning 0189, fynd 1), and then at most once in KEEP_EVERY_MS. A
 * write the browser refused is tried again. `revision()` and `bytes()` are
 * the page's, `save(bytes)` writes them, and `told(ok)` is called when the
 * browser stops taking them, and when it does again: it refuses a write,
 * or has not answered in KEEP_AGAIN_MS.
 */
export function keepsUp({ revision, bytes, save, told = () => {}, later = setTimeout, cancel = clearTimeout, now = () => performance.now() }) {
  let asked = 0;
  let last = -Infinity;
  let soon = null;
  let well = true;
  let saving = Promise.resolve();
  const said = (ok) => {
    if (ok !== well) told(ok);
    well = ok;
  };
  const write = () => {
    cancel(soon);
    soon = null;
    const at = revision();
    if (at === asked) return;
    asked = at;
    last = now();
    const b = bytes();
    saving = saving.then(() => {
      const late = later(() => said(false), KEEP_AGAIN_MS);
      return save(b).finally(() => cancel(late));
    }).then(() => said(true), () => {
      // Not kept: what the page has then is written in a while, or when it
      // changes, or when the tab is hidden.
      asked = -1;
      said(false);
      soon ??= later(write, KEEP_AGAIN_MS);
    });
  };
  return {
    /** After a call of the page. */
    changed() {
      if (soon !== null || revision() === asked) return;
      const wait = last + KEEP_EVERY_MS - now();
      if (wait <= 0) write();
      else soon = later(write, wait);
    },
    /** What the page has now, written: the tab is hidden, or the page has stopped. */
    async flush() {
      write();
      await saving;
    },
  };
}
