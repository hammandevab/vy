// Granskning 0120 (docs/reviews/0120-webb-w0.md): one test per finding that
// can be tried here. A test marked `ignore: 'fynd N'` fails until finding N
// is fixed, as `#[ignore = "fynd N"]` does in Rust: it is skipped unless
// `--ignored` is given.
//
//   node tools/webb-prov/test/granskning.mjs              the tests that hold
//   node tools/webb-prov/test/granskning.mjs --ignored    the findings' tests
//
// With CI=true (as in .github/workflows/ci.yml) an ignored test fails.
//
// After tools/webb-prov/build.sh. The pages under test are written here,
// byte by byte (`page` below), so that nothing else needs building.

import { readFileSync, statSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import {
  openPage, openWorkerPage, openPackage, openWorkerPackage, runCase, physical, OverBudget, Stopped,
  readCapped, MAX_PACKAGE_DOWNLOAD_BYTES, MAX_KEY_FILE_BYTES,
} from '../web/vy-webb.mjs';
import {
  coreWasm, pageWasm, needBuilt, prov, I32, F32, uleb, name, op, page,
  packageCases, packageKeyFile, packagesDir, cases, golden, differing,
} from './common.mjs';

needBuilt(['hello', 'arena', 'sprites']);
const core = await WebAssembly.compile(readFileSync(coreWasm));
const hello = readFileSync(pageWasm('hello'));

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

// Granskning 0125, fynd 5: the rewrite's own work grew with locals times
// branches (2.3 GB and 6 s for 8 KB, 5.4 s for 80 KB), and it added four
// locals, so a function with more than 49 996 was refused by the browser
// but taken by the client. The reviewer's two pages, written here: 49 999
// locals, 2 000 br_if back to a loop or 20 000 out of a block. The bound
// on the work itself is asserted in vy-runtime, on the rewrite's counter.
// Since the compile guard (SPEC-9.3.9) a function holds at most 4 096
// branches, so the block page has 4 000 here, and the reviewer's 20 000
// are refused before anything is rewritten, as the client refuses them.
test('0125 fynd 5: the reviewer\'s pages are rewritten, and taken by the browser', async () => {
  const blocks = (n) => [0x02, 0x40, ...Array.from({ length: n }, () => [...op.i32(0), 0x0d, 0x00]).flat(), 0x0b];
  const over = page({ frame: blocks(20000), extra: { frameLocals: 49998 } });
  const refused = await openPage(core, over, { memoryMax: 256 }).then(() => null, (e) => e);
  assert(refused && /SPEC-9\.3\.9/.test(String(refused.message ?? refused)), `20 000 branches taken: ${refused}`);
  for (const [what, back, n, run] of [['loop', true, 2000, true], ['block', false, 4000, false]]) {
    const code = [
      back ? 0x03 : 0x02, 0x40,
      ...Array.from({ length: n }, () => [...op.i32(0), 0x0d, 0x00]).flat(),
      0x0b,
    ];
    const wasm = page({ frame: code, extra: { frameLocals: 49998 } });
    const t = performance.now();
    const p = await openPage(core, wasm, { memoryMax: 256 });
    const ms = performance.now() - t;
    assert(p.loadMs.rewrite < 1000, `${what}: the rewrite took ${p.loadMs.rewrite} ms`);
    if (run) {
      p.init(100, 100, 1);
      assert(p.frame() > 0n, `${what}: no frame`);
    }
    console.log(`    ${what}: ${wasm.length} bytes, rewritten in ${p.loadMs.rewrite.toFixed(0)} ms, loaded in ${ms.toFixed(0)} ms`);
  }
});

/** The longest the main thread went without running, while `f` ran. */
async function mainThreadGap(f) {
  let last = performance.now();
  let most = 0;
  const tick = setInterval(() => {
    const now = performance.now();
    most = Math.max(most, now - last);
    last = now;
  }, 1);
  try {
    const value = await f();
    return { value, gapMs: Math.max(most, performance.now() - last) };
  } finally {
    clearInterval(tick);
  }
}

// W1 punkt 7: the page and the core run in a Worker, and a clock on the
// main thread stops a Worker that does not answer. A page that loops for
// ever is stopped by its fuel at 64 ms of logical time; with the clock at
// 20 ms the clock stops it first, which is the guard working. The main
// thread runs all the while.
test('W1 punkt 7: a page that loops for ever is stopped by the Worker\'s clock', async () => {
  const forever = page({ frame: [0x03, 0x40, 0x0c, 0x00, 0x0b] }); // loop br 0 end
  const p = await openWorkerPage(core, forever, { memoryMax: 256, watchdogMs: 20 });
  await p.init(100, 100, 1);
  const r = await mainThreadGap(() => p.frame().then(() => null, (e) => e));
  const e = r.value;
  assert(e instanceof Stopped, `the frame ended otherwise: ${e?.message ?? 'it returned'}`);
  assert(/no answer from the worker in 20 ms/.test(e.message), e.message);
  let after = null;
  await p.wantsFrame().catch((x) => { after = x; });
  assert(after instanceof Stopped, 'a call after the stop was answered');
  assert(r.gapMs < 50, `the main thread stood still for ${r.gapMs.toFixed(0)} ms`);
  console.log(`    stopped after ${e.afterMs.toFixed(0)} ms; the main thread's longest pause ${r.gapMs.toFixed(1)} ms`);
});

// The same for the load: Arena (7 MB) takes the rewrite some 200 ms; with
// the load's clock at 50 ms, the Worker is stopped while it rewrites, and
// the main thread runs all the while. Without the clock it loads.
test('W1 punkt 7: a rewrite that takes too long is stopped by the Worker\'s clock', async () => {
  const arena = readFileSync(pageWasm('arena'));
  const r = await mainThreadGap(() =>
    openWorkerPage(core, arena, { memoryMax: 256, loadWatchdogMs: 50 }).then(() => null, (e) => e));
  const e = r.value;
  assert(e instanceof Stopped, `the load ended otherwise: ${e?.message ?? 'it loaded'}`);
  assert(/loading the page: no answer/.test(e.message), e.message);
  assert(r.gapMs < 50, `the main thread stood still for ${r.gapMs.toFixed(0)} ms`);
  const p = await openWorkerPage(core, arena, { memoryMax: 256 });
  assert(p.loadMs.rewrite > 50, `the rewrite took only ${p.loadMs.rewrite.toFixed(0)} ms: the test proves nothing`);
  p.close();
  console.log(`    stopped after ${e.afterMs.toFixed(0)} ms (the rewrite alone takes ${p.loadMs.rewrite.toFixed(0)} ms); the main thread's longest pause ${r.gapMs.toFixed(1)} ms`);
});

// Granskning 0126, fynd 3: a page the core refuses while it loads left its
// Worker running, and Node with it. In a process of its own: a refused
// page, a page whose load the clock stopped and a page that loaded and was
// closed; the process must end by itself, which it does only when no
// Worker is left.
test('0126 fynd 3: no Worker is left running when a load is refused or stopped', async () => {
  const script = `
    import { readFileSync, statSync } from 'node:fs';
    import { openWorkerPage } from ${JSON.stringify(join(prov, 'web/vy-webb.mjs'))};
    const core = await WebAssembly.compile(readFileSync(${JSON.stringify(coreWasm)}));
    const hello = readFileSync(${JSON.stringify(pageWasm('hello'))});
    const arena = readFileSync(${JSON.stringify(pageWasm('arena'))});
    const said = [];
    await openWorkerPage(core, hello, { memoryMax: 0 }).then(() => said.push('loaded'), (e) => said.push('refused'));
    await openWorkerPage(core, arena, { memoryMax: 256, loadWatchdogMs: 20 }).then(() => said.push('loaded'), (e) => said.push('stopped'));
    const p = await openWorkerPage(core, hello, { memoryMax: 256 });
    p.close();
    said.push('closed');
    console.log(said.join(' '));
  `;
  const t = performance.now();
  let out = null;
  try {
    out = execFileSync(process.execPath, ['--input-type=module', '-e', script], { encoding: 'utf8', timeout: 10000 }).trim();
  } catch (e) {
    throw new Error(`the process did not end by itself in 10 s (${e.message.split('\n')[0]}): a Worker is left`);
  }
  assert(out === 'refused stopped closed', out);
  console.log(`    ${out}; the process ended by itself after ${(performance.now() - t).toFixed(0)} ms`);
});

test('W1 punkt 7: openWorkerPage takes no longer clock and no option it does not know', async () => {
  for (const options of [{ watchdogMs: 60000 }, { loadWatchdogMs: 0 }, { fuel: false }]) {
    let refused = null;
    await openWorkerPage(core, hello, options).catch((e) => { refused = e; });
    assert(refused !== null, `${JSON.stringify(options)} was taken`);
  }
});

// W1, "läsa hela paketet": the core reads a signed package with the
// client's own vy-manifest. vy-proto's test webb_w1_the_web_view_reads_a_package_as_the_client_does
// gives the same packages to the client's Fetcher, writes them with what
// it said (target/webb-packages), and holds the native reading to it; here
// the core built for wasm32 is held to the same: a byte of the module, a
// resource longer than declared, an unknown capability, a cut zstd
// stream and a package a byte over the client's cap refused with the
// client's text; a changed signature, a key the site does not publish, no
// key file, one after a byte order mark and one a byte over the cap
// restricted for the client's reason; a valid page, which the client
// trusts on loopback, not confirmed: also padded to the cap, and with 200
// bytes in its key file that are not UTF-8. The page's name and key id as
// the core reports them, a key id with quotes in it too. In the thread and
// in a Worker.
test('W1: the core reads each package as the client does', async () => {
  for (const c of packageCases()) {
    const keys = c.keyFile === null ? null : packageKeyFile(c.keyFile);
    for (const [how, open] of [['in the thread', openPackage], ['in a Worker', openWorkerPackage]]) {
      const said = await open(core, c.bytes, keys).then(
        (p) => {
          p.close?.();
          const { restriction, name: page, key_id: keyId } = p.package;
          return { kind: 'restricted', what: restriction, page: { name: page, keyId } };
        },
        (e) => ({ kind: 'refused', what: e.message.replace(/^refused: /, ''), page: null }),
      );
      assert(said.kind === c.webView.kind && said.what === c.webView.what,
        `${c.name} ${how}: ${JSON.stringify(said)}; the client said ${JSON.stringify(c.client)}`);
      assert(JSON.stringify(said.page) === JSON.stringify(c.page),
        `${c.name} ${how}: the core reported ${JSON.stringify(said.page)}, the package has ${JSON.stringify(c.page)}`);
    }
  }
});

// Granskning 0128, fynd 1: the glue reads a body as it streams in and
// stops one byte past the client's cap, so it never holds a package of
// 50 MB; the core refuses what is over. The glue's caps are the client's:
// vy-proto's test describes a package and writes a key file a byte over each.
test('granskning 0128, fynd 1: the glue reads to the cap plus one byte and no further', async () => {
  const overCap = packageCases().find((c) => c.name === 'padded-over-the-cap').padded.total - 1;
  assert(MAX_PACKAGE_DOWNLOAD_BYTES === overCap, `${MAX_PACKAGE_DOWNLOAD_BYTES}, ${overCap}`);
  const overKey = statSync(join(packagesDir, 'vy-key-over-cap')).size - 1;
  assert(MAX_KEY_FILE_BYTES === overKey, `${MAX_KEY_FILE_BYTES}`);
  // A body that never ends, in chunks of 1 000 bytes, read to a cap of
  // 16 384: 16 385 bytes come back, and the stream is cancelled after
  // the chunk that crossed the cap, with at most one more pulled ahead.
  let pulled = 0;
  let cancelled = false;
  const body = new ReadableStream({
    pull(controller) {
      pulled += 1000;
      controller.enqueue(new Uint8Array(1000).fill(7));
    },
    cancel() { cancelled = true; },
  }, { highWaterMark: 1 });
  const got = await readCapped(new Response(body), 16384);
  assert(got.length === 16385 && cancelled, `${got.length} bytes, cancelled ${cancelled}`);
  assert(pulled <= 19000, `${pulled} bytes pulled`);
  // A body under the cap comes back whole, and one at it too.
  for (const n of [0, 5, 16384]) {
    const whole = await readCapped(new Response(new Uint8Array(n).fill(1)), 16384);
    assert(whole.length === n && whole.every((b) => b === 1), `${n}: ${whole.length}`);
  }
  console.log(`    16 385 of a body that never ends, ${pulled} bytes pulled; the caps ${MAX_PACKAGE_DOWNLOAD_BYTES} and ${MAX_KEY_FILE_BYTES}`);
});

// Granskning 0128, fynd 3: where the client would trust the page, or say
// its key is unknown for the site or missing from the key log, the web
// view says that it cannot confirm the key and what it does not check.
test('granskning 0128, fynd 3: the reason says the web view cannot confirm the key', async () => {
  const valid = packageCases().find((c) => c.name === 'valid');
  const p = await openPackage(core, valid.bytes, packageKeyFile('vy-key'));
  const { restriction, reason } = p.package;
  p.close?.();
  assert(restriction === 'not_confirmed', restriction);
  for (const said of ['webbvisningen kan inte bekräfta nyckeln', 'nyckelloggen', 'sparade nycklar', 'DNS']) {
    assert(reason.includes(said), `${JSON.stringify(said)} not in ${JSON.stringify(reason)}`);
  }
  console.log(`    begränsat läge: ${reason}`);
});

// The valid package is the sprites page, its sheet as resource 1: read
// from the package in a Worker, it draws the golden image of its
// conformance case, the image coming from the package's own resource.
test('W1: the signed sprites package draws the golden image from its own resource', async () => {
  const valid = packageCases().find((c) => c.name === 'valid');
  const kase = cases(['sprites'], ['resources']).find((k) => k.name === 'sprites-800x600@1');
  const keys = packageKeyFile('vy-key');
  const r = await runCase(core, valid.bytes, kase, (c, bytes) => openWorkerPackage(c, bytes, keys));
  const [w, h] = physical(kase.width, kase.height, kase.scale);
  const px = await r.page.render(w, h, kase.scale);
  assert(r.page.package.restriction === 'not_confirmed', JSON.stringify(r.page.package));
  r.page.close();
  const g = golden(kase.name);
  const diff = differing(px, g);
  assert(diff <= 0.001 * w * h, `${diff} pixels differ from the golden image`);
  console.log(`    ${r.page.package.name}: ${r.frames.length} frames, ${diff} pixels differ; begränsat läge: ${r.page.package.reason}`);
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
// In CI (GitHub sets CI=true) a test that is skipped fails the run: the
// backlog lives in Rust, where `#[ignore]` is counted.
const strict = process.env.CI === 'true';
let failed = 0;
for (const t of tests) {
  if (t.ignore && !ignored) {
    console.log(`ignored  ${t.title} (${t.ignore})${strict ? '  FAIL: nothing is skipped in CI' : ''}`);
    if (strict) failed++;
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
