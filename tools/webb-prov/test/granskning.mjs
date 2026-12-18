// Granskning 0120 (docs/reviews/0120-webb-w0.md): one test per finding that
// can be tried here. A test marked `ignore: 'fynd N'` fails until finding N
// is fixed, as `#[ignore = "fynd N"]` does in Rust: it is skipped unless
// `--ignored` is given.
//
//   node tools/webb-prov/test/granskning.mjs              the tests that hold
//   node tools/webb-prov/test/granskning.mjs --ignored    the findings' tests
//
// After tools/webb-prov/build.sh. The pages under test are written here,
// byte by byte (`page` below), so that nothing else needs building.

import { readFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import { openPage, OverBudget } from '../web/vy-webb.mjs';
import { coreWasm, pageWasm, needBuilt, prov } from './common.mjs';

needBuilt(['hello']);
const core = await WebAssembly.compile(readFileSync(coreWasm));
const hello = readFileSync(pageWasm('hello'));

// --- a WebAssembly module, written out ---------------------------------------

const I32 = 0x7f;
const F32 = 0x7d;
const uleb = (n) => {
  const out = [];
  do {
    let b = n & 0x7f;
    n >>>= 7;
    if (n) b |= 0x80;
    out.push(b);
  } while (n);
  return out;
};
const sleb = (n) => {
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
const name = (s) => [...uleb(s.length), ...Buffer.from(s)];
const vec = (items) => [...uleb(items.length), ...items.flat()];
const section = (id, body) => [id, ...uleb(body.length), ...body];
const op = {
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
function page({ imports = [], frame = [], pages = 1, data = null, extra = {} }) {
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

// --- the core without the glue, to see what a call copies ---------------------

const IO_FUEL = 128;
const IO_PAGE_LEN = 136;
const IO_OUT_LEN = 140;
const IO_OUT_PTR = 144;

/** The core with a page memory of `bytes`, counting what it copies. */
async function bare(wasm, bytes, memoryMax = 256) {
  const memory = new Uint8Array(bytes);
  const seen = { in: 0, out: 0, outside: 0 };
  let x = null;
  const inst = await WebAssembly.instantiate(core, {
    webb: {
      page_in(ptr, len, dst) {
        seen.in += len;
        if (ptr + len > memory.length) seen.outside++;
        new Uint8Array(x.memory.buffer, dst, len).set(memory.subarray(ptr, ptr + len));
      },
      page_out(src, ptr, len) {
        seen.out += len;
        if (ptr + len > memory.length) seen.outside++;
        memory.set(new Uint8Array(x.memory.buffer, src, len), ptr);
      },
      page_size: () => memory.length,
      // The rules are called one by one here; the page never runs.
      page_call: () => 2,
    },
  });
  x = inst.exports;
  const io = x.webb_io();
  const outText = () => {
    const v = new DataView(x.memory.buffer);
    const n = v.getUint32(io + IO_OUT_LEN, true);
    const p = v.getUint32(io + IO_OUT_PTR, true);
    return new TextDecoder().decode(new Uint8Array(x.memory.buffer, p, n));
  };
  const withBytes = (b, f) => {
    const p = x.webb_alloc(b.length);
    new Uint8Array(x.memory.buffer, p, b.length).set(b);
    try {
      return f(p, b.length);
    } finally {
      x.webb_free(p, b.length);
    }
  };
  const loaded = withBytes(wasm, (p, n) => x.webb_load(p, n, memoryMax));
  return {
    loaded,
    why: outText,
    seen,
    /** Call rule `rule` with i32 arguments and `fuel` left: status, result, fuel used. */
    call(rule, args, fuel = 64_000_000n) {
      const index = withBytes(Buffer.from(rule), (p, n) => x.webb_import(p, n));
      if (index < 0) throw new Error(`no rule ${rule}: ${index}`);
      const v = new DataView(x.memory.buffer);
      args.forEach((a, i) => v.setBigUint64(io + 8 * i, BigInt(a >>> 0), true));
      v.setBigUint64(io + IO_FUEL, fuel, true);
      v.setUint32(io + IO_PAGE_LEN, memory.length, true);
      const status = x.webb_call(index);
      const after = new DataView(x.memory.buffer);
      return { status, result: after.getInt32(io, true), used: fuel - after.getBigUint64(io + IO_FUEL, true) };
    },
  };
}

// --- the tests ------------------------------------------------------------------

const tests = [];
const test = (title, opts, fn) => tests.push({ title, ...(fn ? opts : {}), fn: fn ?? opts });
const assert = (ok, message) => {
  if (!ok) throw new Error(message);
};

const MIB = 1 << 20;
const MAX_LOG_BYTES = 4096; // vy_abi::limits
const MAX_MEMORY_PAGES = 4096; // vy_abi::limits

// Fynd 1. host.rs refuses a length over the rule's cap, or a call without
// the capability, before it reads a byte ("nothing copied"). W0's prov copied
// every range a call names before the rule ran, and back after it, cut
// only at the end of the page's memory, and the rule's fuel did not pay
// for it: a call of a few fuel units could make the core copy the whole
// memory. Since W1 the rules read through page::PageMemory, and the core
// copies only the range a rule asks for (src/link.rs).
test('fynd 1: a call copies no more than its rule may read, and nothing when the rule refuses', async () => {
  const c = await bare(hello, 256 * 65536);
  assert(c.loaded === 0, `hello refused: ${c.why()}`);
  const log = c.call('log', [1, 0, 0x7fffffff]);
  const logCopied = c.seen.in + c.seen.out;
  const put = c.call('state_put', [0, 0x7fffffff, 0, 0x7fffffff]);
  const rnd = c.call('random', [0, 0x7fffffff]);
  const note = `log over its cap: ${log.used} fuel, ${logCopied} bytes copied; then state_put without `
    + `storage and random over its cap: ${put.used + rnd.used} fuel, ${c.seen.in + c.seen.out - logCopied} `
    + `bytes copied (page memory ${256 * 65536} bytes)`;
  console.log(`    ${note}`);
  assert(log.status === 0 && log.result < 0, `log should refuse: status ${log.status}, result ${log.result}`);
  assert(c.seen.in + c.seen.out <= MAX_LOG_BYTES, note);
});

// Granskning 0122, fynd 1. A rule that read and then refused paid nothing
// for the read, and here every read is a copy: a sound past the quota
// copied 4 MiB for 0 fuel. Since SPEC-9.3.8 the quota is tried before the
// bytes are read (SPEC-9.3.5, SPEC-F.2.2), and a read before a refusal is
// paid for.
test('granskning 0122, fynd 1: a sound past the quota copies nothing', async () => {
  const c = await bare(hello, 256 * 65536);
  assert(c.loaded === 0, `hello refused: ${c.why()}`);
  const sound = 4 * 1024 * 1024;
  for (let i = 0; i < 4; i++) {
    const r = c.call('snd_sample', [0, sound, 44100]);
    assert(r.status === 0 && r.result > 0, `sound ${i}: status ${r.status}, result ${r.result}`);
  }
  const before = c.seen.in;
  const past = c.call('snd_sample', [0, sound, 44100]);
  assert(past.status === 0 && past.result === -4, `past the quota: status ${past.status}, result ${past.result} (E_QUOTA is -4)`);
  assert(c.seen.in === before, `copied ${c.seen.in - before} bytes for a sound past the quota`);
});

// Fynd 2. vy-runtime's Runtime::load refuses memory_max 0 or over
// MAX_MEMORY_PAGES (SPEC-8.1.3) whatever the manifest says. W0's webb_load
// took what it was given and made it the memory's max; since W1 it loads
// through Runtime::load_with, which refuses before an engine is started.
test('fynd 2: the core refuses memory_max over 4096 pages, as Runtime::load does', async () => {
  for (const pages of [MAX_MEMORY_PAGES + 1, 65536]) {
    const c = await bare(hello, 65536, pages);
    assert(c.loaded !== 0, `memory_max ${pages} pages was taken: the page may grow to ${pages * 64 / 1024} MiB`);
  }
});

// Granskning 0120 (fynd 8) and the threat analysis: openPage({ fuel: false })
// ran the page without the rewrite, so without fuel, memory cap or NaN
// rewrite. The glue has no such way since W1, and takes no option it does
// not know.
test('openPage has no way around the rewrite', async () => {
  let refused = null;
  try {
    await openPage(core, hello, { fuel: false });
  } catch (e) {
    refused = e.message;
  }
  assert(refused !== null && refused.includes('fuel'), `fuel: false was taken (${refused})`);
  // Granskning 0125, fynd 3: nor without the NaN rewrite.
  refused = null;
  try {
    await openPage(core, hello, { nan: false });
  } catch (e) {
    refused = e.message;
  }
  assert(refused !== null && refused.includes('nan'), `nan: false was taken (${refused})`);
  const p = await openPage(core, hello, { memoryMax: 256 });
  p.init(100, 100, 1);
  assert(p.frame() > 0n, 'a frame without fuel counted');
});

test('the core takes memory_max 4096 and refuses 0', async () => {
  assert((await bare(hello, 65536, MAX_MEMORY_PAGES)).loaded === 0, '4096 refused');
  assert((await bare(hello, 65536, 0)).loaded !== 0, '0 taken');
});

// Fynd 3, W0's last caveat on fuel: a NaN with bits of its own that the
// page passes to a rule goes through JavaScript as a Number. The client
// hands the rule the bits as they are and vy-dl writes them into the list
// (vy-runtime `review_0120_nan_argument_bits_reach_the_list`); here a
// signalling NaN came out quiet, so the two lists differed (SPEC §2,
// principle 5). Since W1 the rewrite passes every f32 argument of an
// import as its bits (instrument::for_web).
test('fynd 3: an f32 argument reaches the rule with its bits, NaNs included', async () => {
  const nans = [0x7fc12345, 0x7fa00001, 0xffc00000, 0x7f800001];
  const frame = [...op.call(0), ...op.drop];
  nans.forEach((bits, i) => {
    frame.push(...op.f32bits(bits), ...op.f32bits(0x447a0000 + i), ...op.f32bits(0x3f800000),
      ...op.f32bits(0x3f800000), ...op.f32bits(0), ...op.i32(-1), ...op.call(2), ...op.drop);
  });
  frame.push(...op.call(1), ...op.drop);
  const wasm = page({
    imports: [['dl_begin', [], [I32]], ['dl_end', [], [I32]], ['dl_rect', [F32, F32, F32, F32, F32, I32], [I32]]],
    frame,
  });
  const p = await openPage(core, wasm, { memoryMax: 2 });
  p.init(100, 100, 1);
  p.frame();
  const dl = Buffer.from(p.displayList());
  const got = nans.map((_, i) => {
    const at = dl.indexOf(Buffer.from(new Uint32Array([0x447a0000 + i]).buffer));
    return at < 4 ? null : dl.readUInt32LE(at - 4);
  });
  const hex = (v) => (v === null ? 'none' : `0x${(v >>> 0).toString(16)}`);
  assert(got.every((v, i) => v === nans[i] >>> 0), `sent ${nans.map(hex)}, the list has ${got.map(hex)}`);
});

// Fynd 4. wasmtime checks the fuel after every bulk instruction that is
// not small (post_translate_bulk_op in wasmtime-cranelift 50), so a
// memory.fill that passes the limit stops the page there (vy-runtime
// `review_0120_a_fill_past_the_limit_stops_before_the_next_import`). W0's
// rewrite added the bytes after the fill but checked only at the next
// function entry or loop: the page went on, and its next import ran with
// no fuel left. Since W1 it checks where wasmtime does: after a bulk
// instruction or a grow that succeeded, unless its size is a constant of
// at most 128.
test('fynd 4: no rule runs after a memory.fill has passed the hard limit', async () => {
  const msg = [...Buffer.from('after')];
  const at = 65_100_000;
  const wasm = page({
    imports: [['log', [I32, I32, I32], [I32]]],
    pages: 1000,
    data: [at, msg],
    frame: [...op.i32(0), ...op.i32(0), ...op.i32(65_000_000), ...op.fill,
      ...op.i32(1), ...op.i32(at), ...op.i32(msg.length), ...op.call(0), ...op.drop],
  });
  const p = await openPage(core, wasm, { memoryMax: 1001 });
  p.init(100, 100, 1);
  let stopped = false;
  try {
    p.frame();
  } catch (e) {
    stopped = e instanceof OverBudget;
  }
  const logs = p.info().logs;
  assert(stopped, 'the frame was not stopped');
  assert(!logs.some((l) => l.includes('after')), `log ran after the limit: ${JSON.stringify(logs)}`);
});

// Fynd 5 (holds). A page gets nothing from the glue but its rules: the
// client's ABI check refuses other modules, other kinds of import and a
// start function, and the rewrite refuses exception handling, with which a
// page could catch the glue's OverBudget and run on.
test('the core refuses a page that imports outside vy, imports a memory, starts itself or catches', async () => {
  const cases = {
    'env.x': page({ extra: { imports: [(type) => [...name('env'), ...name('x'), 0x00, ...uleb(type([], []))]] } }),
    'a memory': page({ extra: { imports: [() => [...name('vy'), ...name('m'), 0x02, 0x00, 0x01]] } }),
    'start': page({ extra: { start: true } }),
    'try_table': page({
      imports: [['request_frame', [], []]],
      extra: { init: [0x02, 0x40, 0x1f, 0x40, 0x01, 0x02, 0x00, ...op.call(0), 0x0b, 0x0b, ...op.i32(0)] },
    }),
  };
  for (const [what, wasm] of Object.entries(cases)) {
    const c = await bare(wasm, 65536);
    assert(c.loaded !== 0, `${what}: taken`);
  }
  const ok = await bare(page({ imports: [['request_frame', [], []]] }), 65536);
  assert(ok.loaded === 0, `the plain page was refused: ${ok.why()}`);
});

// Since W1 a range that runs past the end is refused whole, as in the
// client (`slice`), and nothing of it is copied; W0 copied the part inside.
test('a call copies only inside the page memory, and only the ranges it names', async () => {
  const c = await bare(hello, 65536);
  c.call('log', [1, 65536 - 10, 100]);
  c.call('log', [1, 70000, 5]);
  c.call('log', [1, 65536 - 10, 10]);
  c.call('dl_rect', [0, 0, 0, 0, 0, 0]);
  assert(c.seen.outside === 0, 'a copy went outside the page memory');
  assert(c.seen.in === 10 && c.seen.out === 0, `copied ${c.seen.in} in, ${c.seen.out} out`);
});

// Granskning 0125, fynd 1: a size held in a local through br_on_null was
// taken as the constant on the other way, and 12 MiB filled a hundred
// times was charged 5 bytes a time. The client stops such a frame at the
// hard limit; so does the web view.
test('0125 fynd 1: a fill through br_on_null is stopped at the hard limit', async () => {
  const size = 12 * MIB;
  const fill = [
    0x03, 0x40, // loop
    0x02, 0x40, // block
    ...op.i32(size), ...op.set(1),
    0xd0, 0x70, // ref.null func
    0xd5, 0x00, // br_on_null 0
    ...op.drop,
    ...op.i32(5), ...op.set(1),
    0x0b, // end block
    ...op.i32(0), ...op.i32(0), ...op.get(1), ...op.fill,
    ...op.get(2), ...op.i32(1), 0x6a, ...op.tee(2), // i += 1
    ...op.i32(100), 0x49, 0x0d, 0x00, // br_if 0 while i < 100
    0x0b, // end loop
  ];
  const wasm = page({ frame: fill, pages: 200, extra: { frameLocals: 2 } });
  const p = await openPage(core, wasm, { memoryMax: 256 });
  p.init(100, 100, 1);
  let stopped = null;
  try {
    p.frame();
  } catch (e) {
    stopped = e;
  }
  assert(stopped instanceof OverBudget, `the frame ran: ${stopped?.message ?? 'returned'}`);
});

// Granskning 0125, fynd 3: the glue takes the hard limit from the core and
// has no number of its own; an import with f32 parameters named in a
// global's initializer is refused when the page is loaded, as a reference
// to it elsewhere is, instead of trapping when it is called.
test('0125 fynd 3: the hard limit is the core\'s, and an f32 import in a global is refused', async () => {
  const glue = await import('../web/vy-webb.mjs');
  assert(!('HARD_LIMIT' in glue), 'the glue has its own HARD_LIMIT');
  const instance = await WebAssembly.instantiate(core, {
    webb: { page_in() {}, page_out() {}, page_size: () => 0, page_call: () => 2 },
  });
  assert(instance.exports.webb_hard_limit() === 64_000_000n, `hard limit ${instance.exports.webb_hard_limit()}`);
  const rect = ['dl_rect', [F32, F32, F32, F32, F32, I32], [I32]];
  const inGlobal = page({
    imports: [rect],
    extra: { globals: [[0x70, 0x00, 0xd2, 0x00, 0x0b]] }, // (global funcref (ref.func $dl_rect))
  });
  const c = await bare(inGlobal, 65536);
  assert(c.loaded !== 0, 'taken');
  assert(c.why().includes('global'), `refused for another reason: ${c.why()}`);
  const plain = await bare(page({ imports: [rect] }), 65536);
  assert(plain.loaded === 0, `the plain page was refused: ${plain.why()}`);
});

// SPEC-9.3.9 (granskning 0129): the web core loads a page through the
// client's own Runtime::load_with, so the compile guard refuses for it
// what it refuses for the window, before anything is rewritten or
// compiled: a function of 4 097 `loop`s. 4 096 is taken.
test('SPEC-9.3.9: the web core refuses a page over the compile guard, as the client does', async () => {
  const loops = (n) => page({ frame: Array(n).fill([0x03, 0x40, 0x0b]).flat() });
  const at = await bare(loops(4096), 65536);
  assert(at.loaded === 0, `4 096 refused: ${at.why()}`);
  const over = await bare(loops(4097), 65536);
  assert(over.loaded !== 0, '4 097 taken');
  const why = over.why();
  assert(why.includes('refused before compiling') && why.includes('has 4097') && why.includes('SPEC-9.3.9'), why);
});

// Fynd 6. W0.md's way to run the prov: build.sh, then the tests. With no
// CARGO_TARGET_DIR the core is built in the prov's own workspace,
// tools/webb-prov/target, but the tests look for it in the root's target.
test('fynd 6: without CARGO_TARGET_DIR the tests look for the core where build.sh puts it', async () => {
  const env = { ...process.env };
  delete env.CARGO_TARGET_DIR;
  delete env.VY_WEBB_CORE;
  const looked = execFileSync(process.execPath, ['--input-type=module', '-e',
    `import('${join(prov, 'test/common.mjs')}').then((m) => console.log(m.coreWasm))`], { env, encoding: 'utf8' }).trim();
  const built = join(prov, 'target/wasm32-unknown-unknown/release/vy_webb_prov.wasm');
  assert(looked === built, `build.sh writes ${built}, the tests read ${looked}`);
});

// --- run ------------------------------------------------------------------------

const ignored = process.argv.includes('--ignored');
let failed = 0;
for (const t of tests) {
  if (t.ignore && !ignored) {
    console.log(`ignored  ${t.title} (${t.ignore})`);
    continue;
  }
  try {
    await t.fn();
    console.log(`ok       ${t.title}`);
  } catch (e) {
    failed++;
    console.log(`FAILED   ${t.title}\n    ${e.message}`);
  }
}
process.exit(failed ? 1 : 0);
