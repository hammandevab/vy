// The web view's host for one Vy page, written by hand (W0 of docs/webb).
//
// The browser runs the page's module with its own WebAssembly. Everything
// the client decides is in the core module, vy_webb_prov.wasm: the ABI
// check, the rewrite that counts fuel (question 1), the rules of the
// imports from crates/vy-runtime/src/host.rs (question 3) and vy-render
// (question 2). This file is what is between them: it gives the page its
// imports, copies the bytes a call names between the two memories, keeps
// the fuel, and calls the page's exports as the client's Runtime does.
// It runs the same in a page and in Node; drawing on a canvas is the
// caller's (index.html).

/** CALL_HARD_LIMIT_FUEL: eight budgets of 8 ms (SPEC-5.3.3). */
export const HARD_LIMIT = 64_000_000n;
/** FRAME_BUDGET_FUEL. */
export const FRAME_BUDGET = 8_000_000n;

/** A call stopped at the hard limit. */
export class OverBudget extends Error {}

const IO_FUEL = 128;
const IO_PAGE_LEN = 136;
const IO_OUT_LEN = 140;
const IO_OUT_PTR = 144;

/**
 * Open a page.
 * core: the compiled core module (WebAssembly.Module).
 * wasm: the page's module, bytes.
 * options.memoryMax: the manifest's memory_max in pages.
 * options.nan: make NaNs canonical as the client does (default true).
 * options.fuel: rewrite the module to count fuel (default true). Without
 *   it the page runs as it is: the count and the limit are gone, and so is
 *   the NaN rewrite. Only for measuring what the rewrite costs.
 */
export async function openPage(core, wasm, options = {}) {
  const memoryMax = options.memoryMax ?? 256;
  const nan = options.nan ?? true;
  const counting = options.fuel ?? true;
  let page = null;
  const c = await WebAssembly.instantiate(core, {
    webb: {
      page_in(ptr, len, dst) {
        new Uint8Array(c.exports.memory.buffer, dst, len).set(
          new Uint8Array(page.exports.memory.buffer, ptr, len));
      },
      page_out(src, ptr, len) {
        new Uint8Array(page.exports.memory.buffer, ptr, len).set(
          new Uint8Array(c.exports.memory.buffer, src, len));
      },
    },
  });
  const x = c.exports;
  const io = x.webb_io();
  const view = () => new DataView(x.memory.buffer);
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

  const t0 = performance.now();
  const status = withBytes(wasm, (p, n) => x.webb_load(p, n, memoryMax, nan ? 1 : 0));
  if (status !== 0) throw new Error(`refused: ${outText()}`);
  const rewritten = outBytes();
  const t1 = performance.now();
  const module = await WebAssembly.compile(counting ? rewritten : wasm);
  const t2 = performance.now();

  // The page's imports: each one a call of its rule in the core.
  let fuel = null;
  let limit = null;
  const imports = { vy: {} };
  const enc = new TextEncoder();
  for (const imp of WebAssembly.Module.imports(module)) {
    const index = withBytes(enc.encode(imp.name), (p, n) => x.webb_import(p, n));
    if (index === -1) throw new Error(`no rule for ${imp.module}.${imp.name}`);
    if (index === -2) throw new Error(`${imp.name}: its memory is not copied in W0`);
    const [params, result] = outText().split('>');
    imports.vy[imp.name] = (...args) => {
      let v = view();
      for (let i = 0; i < params.length; i++) {
        const at = io + 8 * i;
        switch (params[i]) {
          case 'i': v.setUint32(at, args[i] >>> 0, true); v.setUint32(at + 4, 0, true); break;
          case 'f': v.setFloat32(at, args[i], true); v.setUint32(at + 4, 0, true); break;
          case 'I': v.setBigInt64(at, args[i], true); break;
          case 'F': v.setFloat64(at, args[i], true); break;
        }
      }
      // The rule sees the fuel left and may take some (host.rs settle_fuel).
      // Without the rewrite nothing is counted: the rule gets fuel enough.
      let left = 1n << 62n;
      if (fuel) {
        left = limit.value - fuel.value;
        if (left < 0n) left = 0n;
      }
      v.setBigUint64(io + IO_FUEL, left, true);
      v.setUint32(io + IO_PAGE_LEN, page.exports.memory.buffer.byteLength, true);
      const s = x.webb_call(index);
      v = view();
      if (fuel) fuel.value = limit.value - v.getBigUint64(io + IO_FUEL, true);
      if (s === 1) throw new OverBudget(`${imp.name}: all fuel consumed`);
      if (s !== 0) throw new Error(`${imp.name}: ${outText()}`);
      switch (result) {
        case 'i': return v.getInt32(io, true);
        case 'I': return v.getBigInt64(io, true);
        case 'f': return v.getFloat32(io, true);
        case 'F': return v.getFloat64(io, true);
        default: return undefined;
      }
    };
  }
  page = await WebAssembly.instantiate(module, imports);
  const t3 = performance.now();
  if (counting) {
    fuel = page.exports.vy_fuel;
    limit = page.exports.vy_fuel_limit;
  }

  /** Call an export with the hard limit: its result and the fuel it used. */
  const call = (name, ...args) => {
    const start = fuel ? fuel.value : 0n;
    if (fuel) limit.value = start + HARD_LIMIT;
    try {
      const r = page.exports[name](...args);
      return [r, fuel ? fuel.value - start : 0n];
    } catch (e) {
      const used = fuel ? fuel.value - start : 0n;
      if (e instanceof OverBudget || used >= HARD_LIMIT) {
        throw new OverBudget(`${name} stopped after ${used} fuel (SPEC-5.3.3)`);
      }
      throw e;
    }
  };

  return {
    /** Milliseconds: core check and rewrite, compiling the page, instantiating. */
    loadMs: { rewrite: t1 - t0, compile: t2 - t1, instantiate: t3 - t2 },
    rewrittenBytes: rewritten.length,
    /** vy_init (SPEC-5.1.1). */
    init(width, height, scale) {
      const [r, used] = call('vy_init', x.webb_abi_minor(), width, height, scale);
      if (r !== 0) throw new Error(`vy_init returned ${r}`);
      x.webb_after_init();
      return used;
    },
    /** True when the page wants a frame (SPEC-6.2.1). */
    wantsFrame: () => x.webb_wants_frame() === 1,
    /** vy_frame with the headless clock's dt_ms; the fuel it used. */
    frame() {
      const dt = x.webb_frame_begin();
      let ok = 0;
      try {
        const [, used] = call('vy_frame', dt);
        ok = 1;
        return used;
      } finally {
        x.webb_frame_end(ok);
      }
    },
    /** vy_event; true when the page asked for a frame. */
    event(kind, a, b, cc, d) {
      if (x.webb_event_begin(kind, a, cc) !== 0) {
        throw new Error(`event ${kind}: not in W0 (the host's focus)`);
      }
      const [r] = call('vy_event', kind, a, b, cc, d);
      x.webb_event_end(r);
      return r !== 0;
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
 * the page open after its last frame.
 */
export async function runCase(core, wasm, kase, options = {}) {
  const page = await openPage(core, wasm, { memoryMax: kase.memoryMax, ...options });
  const events = kase.events ?? [];
  const cap = kase.frames ?? 1 + events.length;
  const frames = [];
  const t0 = performance.now();
  const initFuel = page.init(kase.width, kase.height, kase.scale);
  const run = () => {
    while (frames.length < cap && page.wantsFrame()) frames.push(page.frame());
  };
  run();
  const x100 = (v) => Math.round(v * 100);
  for (const e of events) {
    switch (e.kind) {
      case 'pointer_move': page.event(KIND.pointer_move, x100(e.x), x100(e.y), e.buttons ?? 0, e.modifiers ?? 0); break;
      case 'pointer_leave': page.event(KIND.pointer_leave, 0, 0, 0, 0); break;
      case 'scroll': page.event(KIND.scroll, x100(e.dx ?? 0), x100(e.dy), e.lines ? 1 : 0, e.modifiers ?? 0); break;
      case 'key_down': page.event(KIND.key_down, e.code, e.modifiers ?? 0, e.repeat ? 1 : 0, 0); break;
      case 'key_up': page.event(KIND.key_up, e.code, e.modifiers ?? 0, 0, 0); break;
      default: throw new Error(`event ${e.kind}: not in W0`);
    }
    run();
  }
  const runMs = performance.now() - t0;
  return { page, initFuel, frames, runMs };
}
