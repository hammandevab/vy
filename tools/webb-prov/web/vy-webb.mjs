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
 * The client's caps on what it downloads, in bytes as they come over the
 * network: a package (vy_proto::fetch::MAX_PACKAGE_DOWNLOAD_BYTES) and the
 * site's /.well-known/vy-key (MAX_KEY_FILE_BYTES). The glue reads a body
 * up to one byte past its cap (readCapped) and the core refuses what is
 * over, with the client's text (granskning 0128, fynd 1). granskning.mjs
 * holds the two to the files vy-proto's test writes from the client's own.
 */
export const MAX_PACKAGE_DOWNLOAD_BYTES = 43057152;
export const MAX_KEY_FILE_BYTES = 16384;

/**
 * The body of `response`, read as it streams in, up to `cap` + 1 bytes:
 * a body over the cap comes back one byte over it, and the rest is never
 * read (the stream is cancelled), so the glue never holds more than the
 * cap plus the last chunk. The core says what is over.
 */
export async function readCapped(response, cap) {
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

const IO_FUEL = 128;
const IO_PAGE_LEN = 136;
const IO_OUT_LEN = 140;
const IO_OUT_PTR = 144;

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
 * Nothing else: the page always runs rewritten, with its fuel counted
 * against the core's hard limit, its NaNs made canonical and its memory
 * held to memory_max.
 */
export async function openPage(core, wasm, options = {}) {
  for (const key of Object.keys(options)) {
    if (key !== 'memoryMax') throw new Error(`openPage: no option ${key}`);
  }
  const memoryMax = options.memoryMax ?? 256;
  return start(core, (x, withBytes) => withBytes(wasm, (p, n) => x.webb_load(p, n, memoryMax)));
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
 * No options: everything comes from the manifest.
 */
export async function openPackage(core, bytes, keyFile, options = {}) {
  for (const key of Object.keys(options)) throw new Error(`openPackage: no option ${key}`);
  if (keyFile !== null && keyFile !== undefined && !(keyFile instanceof Uint8Array)) {
    throw new Error('openPackage: the key file is bytes, as served');
  }
  const keys = keyFile ?? null;
  return start(core, (x, withBytes) => withBytes(bytes, (p, n) => (keys === null
    ? x.webb_load_package(p, n, 0, -1)
    : withBytes(keys, (kp, kn) => x.webb_load_package(p, n, kp, kn)))));
}

/** A page from the core: `load(x, withBytes)` is the core's status for its load. */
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
  const c = await WebAssembly.instantiate(core, {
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

  const t0 = performance.now();
  const status = load(x, withBytes);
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
    /** Frames, clock, raster report and logs. */
    info() {
      x.webb_info();
      return JSON.parse(outText());
    },
  };
}

/** A Worker running `url`, the same in a browser and in Node. */
async function spawnWorker(url) {
  if (typeof Worker !== 'undefined') {
    const w = new Worker(url, { type: 'module' });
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
 *   WATCHDOG_MS for each call, or than LOAD_WATCHDOG_MS for the load
 *   (tests); never a longer one.
 */
export async function openWorkerPage(core, wasm, options = {}) {
  const { memoryMax, ...clocks } = options;
  return startWorker({ op: 'open', core, wasm, options: { memoryMax: memoryMax ?? 256 } }, clocks, 'openWorkerPage');
}

/**
 * openPackage in a Worker of its own, with the clocks of openWorkerPage
 * (options.watchdogMs, options.loadWatchdogMs).
 */
export async function openWorkerPackage(core, bytes, keyFile, options = {}) {
  return startWorker({ op: 'package', core, bytes, keyFile: keyFile ?? null }, options, 'openWorkerPackage');
}

/** A Worker, given its page by `opening`, its clocks from `options`. */
async function startWorker(opening, options, caller) {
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
  const callMs = options.watchdogMs ?? WATCHDOG_MS;
  const loadMs = options.loadWatchdogMs ?? LOAD_WATCHDOG_MS;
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
    const w = waiting.get(m.id);
    if (!w) return;
    waiting.delete(m.id);
    if (m.ok) w.done(m.value);
    else w.fail(m.overBudget ? new OverBudget(m.message) : new Error(m.message));
  }, (e) => stop(new Stopped(`the worker failed: ${e.message}`)));
  const ask = (what, message, ms) => {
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
      worker.post({ id, ...message });
    });
  };
  let loaded;
  try {
    loaded = await ask('loading the page', opening, loadMs);
  } catch (e) {
    // A page the core refused, or any other failed load: the Worker, with
    // the core in it, ends with it (granskning 0126, fynd 3).
    stop(e instanceof Stopped ? e : new Stopped(`loading the page failed: ${e.message}`));
    throw e;
  }
  const call = (method) => (...args) => ask(method, { op: 'call', method, args }, callMs);
  return {
    loadMs: loaded.loadMs,
    rewrittenBytes: loaded.rewrittenBytes,
    package: loaded.package,
    init: call('init'),
    wantsFrame: call('wantsFrame'),
    frame: call('frame'),
    event: call('event'),
    displayList: call('displayList'),
    styles: call('styles'),
    render: call('render'),
    renderOnly: call('renderOnly'),
    info: call('info'),
    /** End the Worker; nothing more is answered. */
    close: () => stop(new Stopped('closed')),
  };
}

/** Physical pixels for a logical size, as vy-cli rounds them. */
export function physical(width, height, scale) {
  return [Math.max(1, Math.round(width * scale)), Math.max(1, Math.round(height * scale))];
}

/** Event kinds (SPEC bilaga A). */
export const KIND = { pointer_move: 1, pointer_up: 3, scroll: 4, key_down: 5, key_up: 6, pointer_leave: 9 };

/**
 * Run a conformance case as vy-cli's runner does: init, frames while the
 * page wants them (at most `frames`, 1 + the events by default), each
 * event followed by the frames it asks for. The fuel of every frame, and
 * the page open after its last frame. `open` is openPage or
 * openWorkerPage.
 */
export async function runCase(core, wasm, kase, open = openPage) {
  const page = await open(core, wasm, { memoryMax: kase.memoryMax });
  const events = kase.events ?? [];
  const cap = kase.frames ?? 1 + events.length;
  const frames = [];
  const t0 = performance.now();
  const initFuel = await page.init(kase.width, kase.height, kase.scale);
  const run = async () => {
    while (frames.length < cap && (await page.wantsFrame())) frames.push(await page.frame());
  };
  await run();
  const x100 = (v) => Math.round(v * 100);
  for (const e of events) {
    switch (e.kind) {
      case 'pointer_move': await page.event(KIND.pointer_move, x100(e.x), x100(e.y), e.buttons ?? 0, e.modifiers ?? 0); break;
      case 'pointer_leave': await page.event(KIND.pointer_leave, 0, 0, 0, 0); break;
      case 'scroll': await page.event(KIND.scroll, x100(e.dx ?? 0), x100(e.dy), e.lines ? 1 : 0, e.modifiers ?? 0); break;
      case 'key_down': await page.event(KIND.key_down, e.code, e.modifiers ?? 0, e.repeat ? 1 : 0, 0); break;
      case 'key_up': await page.event(KIND.key_up, e.code, e.modifiers ?? 0, 0, 0); break;
      default: throw new Error(`event ${e.kind}: not in W0`);
    }
    await run();
  }
  const runMs = performance.now() - t0;
  return { page, initFuel, frames, runMs };
}
