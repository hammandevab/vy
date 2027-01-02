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

import { readFileSync, statSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { createHash, randomBytes } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import {
  openPage, openWorkerPage, openPackage, openWorkerPackage, openParts, openWorkerParts, fetchParts,
  PARTS_AT_ONCE, PART_TRIES, runCase, physical, OverBudget, Stopped,
  readCapped, MAX_PACKAGE_DOWNLOAD_BYTES, MAX_KEY_FILE_BYTES, MAX_MANIFEST_BYTES, MIX_RATE,
  lockRules, audioGesture, audioOut, GESTURE_MS, LOUDEST, pageFetch, textOf, E_DENIED, E_NET,
  FETCH_TIMEOUT_MS, modeText, webId, memoryStore, idRules, certOf, assertionMessage, assertionOf,
  YES_AFTER_MS, decoder, keeper, keepsUp, KEEP_EVERY_MS, KEEP_AGAIN_MS, PAD, PAD_BITS, padStick,
} from '../web/vy-webb.mjs';
import { noWebGl } from '../web/vy-webb-gl.mjs';
import {
  coreWasm, pageWasm, needBuilt, prov, root, I32, F32, uleb, name, op, page,
  packageCases, packageKeyFile, packagesDir, cases, golden, differing, eventPage, eventBars,
  randomPage, randomBars, keptPage, keptBars, SOUND_LOUD, soundsAsLoud, netPage, netBars, servedSite, repacked, unpacked, latePage, lateBars, badSignature, withoutSignature,
  ID_CHALLENGE, startServe, freePort, vyId, approveAsVyberWeb,
} from './common.mjs';

const E_RESOURCE = -20;

needBuilt(['hello', 'arena', 'sprites', 'document', 'hopp', 'koppla', 'ljud']);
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
    webgl: noWebGl(),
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
    webgl: noWebGl(),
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

// SPEC-7.2.1, SPEC-7.3.1: the same for a page in parts, its bare manifest
// and each file by its hash. vy-proto's test
// webb_the_web_view_reads_a_page_in_parts_as_the_client_does writes the
// cases and what the native reading said of each, held to the client's.
test('a page in parts is read as the client reads it', async () => {
  const dir = join(packagesDir, 'parts');
  const cases = Object.entries(JSON.parse(readFileSync(join(dir, 'expected.json'), 'utf8')));
  assert(cases.length >= 12, `${cases.length} cases`);
  const over = statSync(join(dir, 'manifest-over-the-cap', 'manifest')).size - 1;
  assert(MAX_MANIFEST_BYTES === over, `${MAX_MANIFEST_BYTES}, ${over}`);
  const keys = packageKeyFile('vy-key');
  const at = (...path) => new Uint8Array(readFileSync(join(dir, ...path)));
  const wait = async () => {};
  for (const [name, expected] of cases) {
    for (const how of ['in the thread', 'in a Worker']) {
      const asked = [];
      const get = async (part) => { asked.push(part.hash); return at(name, part.hash); };
      const manifest = at(name, 'manifest');
      const opened = how === 'in the thread'
        ? openParts(core, manifest, (parts, give) => fetchParts(parts, { get, give, wait }), keys)
        : openWorkerParts(core, manifest, keys, { get, wait });
      const said = await opened.then(
        (p) => { p.close?.(); return { kind: 'restricted', what: p.package.restriction }; },
        (e) => ({ kind: 'refused', what: e.message.replace(/^refused: /, '') }),
      );
      assert(JSON.stringify(said) === JSON.stringify(expected),
        `${name} ${how}: ${JSON.stringify(said)}, natively ${JSON.stringify(expected)}`);
      if (expected.kind === 'restricted') {
        assert(new Set(asked).size === asked.length, `${name} ${how}: a part was asked for twice`);
      }
    }
  }
});

// The network at its worst: a part that does not come, comes cut, or comes
// as something else is asked for again, past the browser's cache once what
// came was wrong, and a page whose part never comes is given up after
// PART_TRIES, with the last reason. At most PARTS_AT_ONCE are on their way.
test('a part that does not come is asked for again', async () => {
  const parts = Array.from({ length: 40 }, (_, i) => ({ hash: `h${i}`, size: i }));
  const tries = new Map();
  const waited = [];
  const given = new Set();
  let now = 0;
  let most = 0;
  await fetchParts(parts, {
    get: async (part, again) => {
      const n = (tries.get(part.hash) ?? 0) + 1;
      tries.set(part.hash, n);
      most = Math.max(most, ++now);
      await new Promise((done) => { setTimeout(done, 1); });
      now--;
      if (part.hash === 'h7' && n < 3) throw new Error('no network');
      if (part.hash === 'h9') {
        assert(again === (n > 1), `h9 try ${n}: past the cache ${again}`);
        return n < 2 ? 'cut' : 'whole';
      }
      return 'whole';
    },
    give: async (hash, bytes) => {
      if (bytes !== 'whole') throw new Error('not what the manifest says');
      assert(!given.has(hash), `${hash} given twice`);
      given.add(hash);
    },
    wait: async (ms) => { waited.push(ms); },
  });
  assert(given.size === 40 && tries.get('h7') === 3 && tries.get('h9') === 2, `${given.size} given`);
  assert(waited.sort((a, b) => a - b).join() === '500,500,1000', waited.join());
  assert(most === PARTS_AT_ONCE, `${most} at once`);
  let asked = 0;
  const why = await fetchParts([{ hash: 'gone', size: 1 }, ...parts], {
    get: async (part) => {
      if (part.hash !== 'gone') return 'whole';
      throw new Error(`status 404, ${++asked}`);
    },
    give: async () => {},
    wait: async () => {},
  }).then(() => 'opened', (e) => e.message);
  assert(why === `status 404, ${PART_TRIES}`, why);
});

// Granskning 0200, fynd 3 and 6: the site has another version of the page
// and four of its files are gone. The others come all the same, and nobody
// asks for the four once the page is closed.
test('one that never comes does not hold the others', async () => {
  const gone = Array.from({ length: 4 }, (_, i) => ({ hash: `gone${i}`, size: 1 }));
  const parts = [...gone, ...Array.from({ length: 20 }, (_, i) => ({ hash: `h${i}`, size: 1 }))];
  const given = [];
  let open = true;
  let asked = 0;
  await fetchParts(parts, {
    get: async (part) => {
      if (!part.hash.startsWith('gone')) return 'whole';
      asked++;
      throw new Error('status 404');
    },
    give: async (hash) => { given.push(hash); },
    wait: () => new Promise((done) => { setTimeout(done, 1); }),
    // Closed when each of the four has been asked for three times.
    goes: () => open && (open = asked < 12),
    tries: Infinity,
    atOnce: 4,
  });
  assert(given.length === 20, `${given.length} came`);
  assert(asked >= 12 && asked < 20, `asked ${asked} times for the four`);
});

// SPEC-7.3.3, SPEC-M.4.1 to M.4.4: a page runs without what its manifest
// says may come later, is told of each when it is here and draws with it,
// and takes nothing the manifest does not say. What it asks about is told
// to the glue, to be fetched first, for a page with `net` to its own origin
// and for no other.
test('SPEC-7.3.3: a page runs while the rest of it comes', async () => {
  const origin = 'https://sidor.example';
  const end = new Uint8Array(3000).fill(9);
  const site = servedSite([], [latePage('sent', end), latePage('sent-net', end, { net: { origins: [origin] } })]);
  try {
    const keyFile = new Uint8Array(readFileSync(join(site.dir, 'dev.key.pub')));
    for (const name of ['sent', 'sent-net']) {
      const [[, manifest], ...files] = unpacked(readFileSync(join(site.dir, `${name}.vyp`)));
      const byHash = new Map(files.map(([, b]) => [createHash('sha256').update(b).digest('hex'), b]));
      const hashOf = (b) => [...byHash].find(([, x]) => x === b)[0];
      const [module, here, png, last] = files.map(([, b]) => b);
      // What comes later is held back until the test lets it go.
      let letGo = null;
      const held = new Promise((done) => { letGo = done; });
      const asked = [];
      const host = [];
      let wrong = true;
      const p = await openWorkerParts(core, manifest, keyFile, {
        told: (parts) => assert(parts.length === 2, `${parts.length} parts before the start`),
        get: async (part, again) => {
          asked.push(part.hash);
          if (part.hash === hashOf(png) || part.hash === hashOf(last)) await held;
          if (part.hash === hashOf(last) && wrong) {
            wrong = false;
            return new Uint8Array(3000).fill(8);
          }
          assert(again === (part.hash === hashOf(last)), `past the cache: ${again}`);
          return byHash.get(part.hash).slice();
        },
        wait: async () => {},
      }, { live: true, site: { origin, page: name }, onHost: (h) => host.push(h) });
      try {
        assert(asked.join() === [module, here].map(hashOf).join(), 'the module and the first resource before the start');
        await p.init(256, 80, 1);
        let ms = 0;
        const bars = async () => {
          await p.tick(ms += 20, 256, 80, 1);
          return lateBars(await p.render(256, 80, 1), 256);
        };
        const first = await bars();
        assert(first === '1000', `the first bar alone is long: ${first}`);
        const wants = host.flatMap((h) => h.wants ?? []);
        const both = [png, last].map(hashOf).join();
        assert(wants.join() === (name === 'sent-net' ? both : ''), `${name} wants ${wants.length}`);
        // What it waits for goes first, whatever the manifest's order.
        p.wants([hashOf(last)]);
        const rest = p.fetchRest();
        assert(await bars() === '1000', 'still on their way');
        letGo();
        await rest;
        assert(await bars() === '1111', 'and all are here');
        const order = [last, png, last].map(hashOf).join();
        assert(asked.slice(2).join() === order, 'the one it waits for first, and again when it was wrong');
        assert(host.flatMap((h) => h.wants ?? []).length === wants.length, 'each asked about once');
      } finally {
        p.close();
      }
      // From a whole package all of it is here from the start.
      const whole = await openPackage(core, new Uint8Array(readFileSync(join(site.dir, `${name}.vyp`))), keyFile, { live: true });
      whole.init(256, 80, 1);
      whole.tick(20, 256, 80, 1);
      assert(lateBars(whole.render(256, 80, 1), 256) === '1111', 'from the package');
    }
  } finally {
    site.close();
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

// A page in 3D has its images decoded by other cores while it starts
// (vy-webb-worker.mjs, decodeBeside): the pixels are its own core's, byte
// for byte, and what is not the image the manifest speaks of is not taken.
test('an image that another core has decoded is drawn as the page\'s own core draws it', async () => {
  const valid = packageCases().find((c) => c.name === 'valid');
  const kase = cases(['sprites'], ['resources']).find((k) => k.name === 'sprites-800x600@1');
  const keys = packageKeyFile('vy-key');
  const [w, h] = physical(kase.width, kase.height, kase.scale);
  const own = (await runCase(core, valid.bytes, kase, (c, bytes) => openPackage(c, bytes, keys))).page;
  assert(own.undrawn().length === 0, 'the page has not drawn its image');
  const decode = await decoder(core);
  assert(decode(new Uint8Array(40)) === null, 'forty zeros are an image');
  const helped = (await runCase(core, valid.bytes, kase, async (c, bytes) => {
    const p = await openPackage(c, bytes, keys);
    const [[id, raw], ...more] = p.undrawn();
    assert(more.length === 0, `${more.length} images too many`);
    const pixels = decode(raw);
    const smaller = pixels.slice(0, 8 + 4);
    new DataView(smaller.buffer).setUint32(0, 1, true);
    new DataView(smaller.buffer).setUint32(4, 1, true);
    for (const wrong of [new Uint8Array(3), pixels.slice(0, 100), smaller]) {
      p.decoded(id, wrong);
      assert(p.undrawn().length === 1, `${wrong.length} bytes were taken for the image`);
    }
    p.decoded(id, pixels);
    assert(p.undrawn().length === 0, 'the image was not taken');
    return p;
  })).page;
  const [a, b] = [helped, own].map((p) => Buffer.from(p.render(w, h, kase.scale)));
  assert(a.length === 4 * w * h && a.equals(b), 'the pictures differ');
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

// --- W2: keys, pointer and focus as the client has them ----------------------------

/** The client's key table, read from crates/vy-keys (the one vy-shell uses). */
function clientKeys() {
  const src = readFileSync(join(root, 'crates/vy-keys/src/lib.rs'), 'utf8');
  const table = src.slice(src.indexOf('pub const KEYS'), src.indexOf('];'));
  return [...table.matchAll(/\("(\w+)", (0x[0-9A-F]+)\)/g)].map((m) => [m[1], Number(m[2])]);
}

/** The event page, live, at 256 × 100: send(f) runs f(page), then what the page last got. */
async function eventProbe() {
  const p = await openPage(core, eventPage(), { memoryMax: 2, live: true });
  p.init(256, 100, 1);
  const shown = () => {
    while (p.wantsFrame()) p.frame();
    return eventBars(p.render(256, 100, 1), 256);
  };
  shown();
  return { page: p, send: (f) => [f(p), shown()] };
}

// W2 (docs/webb/W2.md): the browser's KeyboardEvent.code goes through the
// client's own table, in the core: every key the client gives a page
// reaches it with the client's HID code, and nothing else reaches it.
test('W2: every key of the client\'s table reaches the page with its HID code, and no other key', async () => {
  const keys = clientKeys();
  assert(keys.length === 105, `the table has ${keys.length} keys`);
  const { send } = await eventProbe();
  const wrong = [];
  for (const [code, hid] of keys) {
    // Tab is the host's focus (SPEC-10.3.1): the page never gets it. F5,
    // F6, F11 and F12 are the client's shortcuts and the browser's
    // (0133 fynd 3, below).
    if (['Tab', 'F5', 'F6', 'F11', 'F12'].includes(code)) continue;
    const [r, [a, kind]] = send((p) => p.key({ code, down: true }));
    if (r === null || a !== hid || kind !== 5) wrong.push(`${code}: ${a} kind ${kind}, not ${hid}`);
    send((p) => p.key({ code, down: false }));
  }
  assert(!wrong.length, wrong.join('; '));
  const [, before] = send((p) => p.key({ code: 'KeyA', down: false }));
  for (const code of ['MediaPlayPause', 'SuperLeft', 'OSLeft', 'keya', 'KeyA ', '', 'Fn', 'IntlRo']) {
    const [r, now] = send((p) => p.key({ code, down: true }));
    assert(r === null, `${JSON.stringify(code)} is no key of the client's`);
    assert(JSON.stringify(now) === JSON.stringify(before), `${JSON.stringify(code)} reached the page`);
  }
  const [, tab] = send((p) => p.key({ code: 'Tab', down: true }));
  assert(JSON.stringify(tab) === JSON.stringify(before), 'Tab reached the page');
});

test('W2: the modifier keys, the buttons and the wheel are the client\'s bits', async () => {
  const { send } = await eventProbe();
  const mods = [
    [{ shiftKey: true }, 1], [{ ctrlKey: true }, 2], [{ altKey: true }, 4], [{ metaKey: true }, 8],
    [{ shiftKey: true, ctrlKey: true, altKey: true, metaKey: true }, 15],
  ];
  for (const [m, bits] of mods) {
    // S: no shortcut of the client's with any of them (Ctrl+W would be).
    const [, [a, kind, b]] = send((p) => p.key({ code: 'KeyS', down: true, ...m }));
    assert(a === 0x16 && kind === 5 && b === bits, `${JSON.stringify(m)}: ${a} ${kind} ${b}`);
  }
  // PointerEvent.button 0 main, 1 middle, 2 secondary, 3 back, 4 forward
  // are vy_abi::button 1, 3, 2, 4, 5 (as vy-shell names winit's).
  for (const [button, vy] of [[0, 1], [1, 3], [2, 2], [3, 4], [4, 5]]) {
    const [, [x, kind, , c]] = send((p) => p.pointer('down', { x: 0.5, y: 1, button }));
    assert(kind === 2 && x === 50 && c === vy, `button ${button}: kind ${kind}, x ${x}, button ${c}`);
    const [, [, up, , cu]] = send((p) => p.pointer('up', { x: 0.5, y: 1, button }));
    assert(up === 3 && cu === vy, `button ${button} up: kind ${up}, button ${cu}`);
  }
  // PointerEvent.buttons are the same bits as POINTER_MOVE.c (mask).
  const [, [, move, , held]] = send((p) => p.pointer('move', { x: 1, y: 1, buttons: 1 | 4 }));
  assert(move === 1 && held === 5, `move: kind ${move}, buttons ${held}`);
  const [, [, , , repeat]] = send((p) => p.key({ code: 'KeyW', down: true, repeat: true }));
  assert(repeat === 1, `a key held down repeats: c ${repeat}`);
  const [none] = send((p) => p.pointer('down', { x: 1, y: 1, button: 5 }));
  assert(none === null, 'a sixth button is given to no page');
  const [, [, kind]] = send((p) => p.wheel({ dx: 0, dy: 1, lines: true }));
  assert(kind === 4, `the wheel is SCROLL, not ${kind}`);
});

// SPEC-10.3.1 through the browser's keys: Tab by its name moves the host's
// focus as in the client, and the document's Tab cases draw their golden
// images; Hopp's jump case, its keys given by name, draws its own.
test('W2: Tab by its name moves the focus as in the client, and Hopp jumps on its keys', async () => {
  const names = { 43: 'Tab', 44: 'Space', 82: 'ArrowUp' };
  for (const name of ['document-1280x800@1-tab3', 'document-800x600@1-tab5', 'hopp-800x600@1-jump']) {
    const kase = cases([name.split('-')[0]], ['capabilities']).find((k) => k.name === name);
    const p = await openPage(core, readFileSync(pageWasm(kase.module)), { memoryMax: kase.memoryMax });
    p.init(kase.width, kase.height, kase.scale);
    let frames = 0;
    const run = (most = Infinity) => {
      for (let n = 0; frames < kase.frames && n < most && p.wantsFrame(); n++, frames++) p.frame();
    };
    kase.frames ??= 1 + kase.events.length;
    for (const e of kase.events) {
      run(e.after_frames);
      assert(e.kind === 'key_down' || e.kind === 'key_up', `${name}: ${e.kind}`);
      p.key({ code: names[e.code], down: e.kind === 'key_down', shiftKey: (e.modifiers ?? 0) & 1 });
    }
    run();
    const [w, h] = physical(kase.width, kase.height, kase.scale);
    const diff = differing(p.render(w, h, kase.scale), golden(name));
    assert(diff <= 0.001 * w * h, `${name}: ${diff} pixels differ from the golden image`);
    console.log(`    ${name}: ${frames} frames, ${diff} pixels differ`);
  }
});

// W3, step 2 (SPEC-7.2.4, docs/webb/W3.md): the mouse lock is the
// browser's to give, under the client's rules. The core does not answer a
// live page's request: it tells the glue (page.host()), and gives the page
// what the browser answers (page.lock()), only where it answers what the
// page knows (SPEC-E.2.2). The movement is the browser's, summed into one
// POINTER_DELTA before the frame (SPEC-E.2.3); Escape lets go and never
// reaches the page (SPEC-E.2.4); a key with Ctrl is the page's under the
// lock and while a Ctrl held since is down (SPEC-F.3.1, SPEC-11.3.7), but
// Ctrl+M, which silences the page.
test('W3: a live page\'s mouse lock is the browser\'s to give, under the client\'s rules (SPEC-7.2.4)', async () => {
  const W = 1024;
  const p = await openPage(core, eventPage({ lockOnKey: true }), { memoryMax: 2, live: true });
  p.init(W, 130, 1);
  const shown = () => {
    while (p.wantsFrame()) p.frame();
    return eventBars(p.render(W, 130, 1), W);
  };
  const said = (what) => JSON.stringify(what);
  let ms = 100;
  const key = (code, down, more = {}) => p.key({ code, down, ms: (ms += 10), ...more });
  shown();
  assert(p.host() === null, 'something was asked of the browser before a press');
  // The press asks for the lock in its own call; the core leaves the answer to the browser.
  key('Space', true);
  let h = p.host();
  assert(h?.lock === 'ask', `the request is not the browser's: ${said(h)}`);
  assert(p.host() === null, 'a request is told more than once');
  let [a, kind, b] = shown();
  assert(kind === 5 && a === 0x2c, `the page's last event is not its key: kind ${kind}, a ${a}`);
  p.lock(true, 0, (ms += 10));
  [a, kind] = shown();
  assert(kind === 11 && a === 1, `POINTER_LOCK a ${a} (kind ${kind}), not 1`);
  // The browser's movementX and movementY, in CSS pixels, summed until the frame.
  p.delta({ dx: 1.25, dy: 0.05, ms: (ms += 10) });
  p.delta({ dx: 2, dy: 0.04, ms: (ms += 10) });
  [a, kind, b] = shown();
  assert(kind === 12 && a === 325 && b === 9, `POINTER_DELTA a ${a} b ${b} (kind ${kind}), not 325 and 9`);
  // Under the lock: Ctrl+L is the page's; Ctrl+M (it silences the page),
  // Cmd+L and F6 are the browser's.
  const ctrl = { ctrlKey: true };
  assert(key('KeyL', true, ctrl) !== null, 'Ctrl+L under the lock did not reach the page');
  [a, kind, b] = shown();
  assert(kind === 5 && a === 0x0f && b === 2, `Ctrl+L under the lock: kind ${kind}, a ${a}, b ${b}`);
  key('KeyL', false, ctrl);
  for (const [code, mods] of [['KeyM', ctrl], ['KeyL', { metaKey: true }], ['F6', {}]]) {
    assert(key(code, true, mods) === null && key(code, false, mods) === null,
      `${said(mods)} ${code} under the lock reached the page`);
  }
  // Escape lets go: the page gets POINTER_LOCK 0, 1 and not the key, and
  // the browser is told to let go too.
  key('Escape', true);
  [a, kind, b] = shown();
  assert(kind === 11 && a === 0 && b === 1, `Escape: kind ${kind}, a ${a}, b ${b}, not POINTER_LOCK 0 1`);
  key('Escape', false);
  [, kind] = shown();
  assert(kind === 11, `the Escape's release reached the page: kind ${kind}`);
  h = p.host();
  assert(h?.lock === 'release', `the browser was not told to let go: ${said(h)}`);
  // The browser's own release of the same lock comes after, and is dropped.
  p.lock(false, 1, (ms += 10));
  assert(shown()[1] === 11 && p.host() === null, 'a late release reached the page');
  // Without the lock Ctrl+L is the browser's again.
  assert(key('KeyL', true, ctrl) === null, 'Ctrl+L without the lock reached the page');
  key('KeyL', false, ctrl);
  // A request refused now (the main thread's checks, SPEC-E.2.7), and one
  // where the browser has no lock at all.
  for (const why of [3, 4]) {
    key('Space', true);
    key('Space', false);
    assert(p.host()?.lock === 'ask', `no request to refuse with ${why}`);
    p.lock(false, why, (ms += 10));
    [a, kind, b] = shown();
    assert(kind === 11 && a === 0 && b === why, `refused with ${why}: kind ${kind}, a ${a}, b ${b}`);
  }
  // SPEC-11.3.7: a Ctrl held when the browser let go of the lock (the
  // window lost the focus, say) keeps keys with Ctrl the page's until it
  // is up.
  key('Space', true);
  key('Space', false);
  assert(p.host()?.lock === 'ask', 'no request');
  p.lock(true, 0, (ms += 10));
  key('ControlLeft', true, ctrl);
  p.lock(false, 2, (ms += 10));
  [a, kind, b] = shown();
  assert(kind === 11 && a === 0 && b === 2, `taken back: kind ${kind}, a ${a}, b ${b}`);
  assert(key('KeyW', true, ctrl) !== null, 'Ctrl+W with a Ctrl held from the lock did not reach the page');
  key('KeyW', false, ctrl);
  key('ControlLeft', false);
  assert(key('KeyW', true, ctrl) === null, 'Ctrl+W after the Ctrl was up reached the page');
  key('KeyW', false, ctrl);
  const info = p.info();
  assert(!info.logs.some((l) => /trap/i.test(l)), info.logs.join('; '));
  // Headless, as vy-cli runs the cases, the core leaves the lock to its
  // host (SPEC-E.2.8): nothing is asked of a browser.
  const hl = await openPage(core, eventPage({ lockOnKey: true }), { memoryMax: 2 });
  hl.init(256, 100, 1);
  while (hl.wantsFrame()) hl.frame();
  hl.key({ code: 'Space', down: true });
  while (hl.wantsFrame()) hl.frame();
  const [, hk] = eventBars(hl.render(256, 100, 1), 256);
  assert(hk === 5 && hl.host() === null, `headless, the core leaves the lock to its host: kind ${hk}`);
});

// W6 (SPEC-7.2.9, SPEC-7.2.10, docs/webb/W6.md): the gamepad's state goes
// to a page through the client's own rules (SPEC-L.33): one PAD before a
// frame, none before a button, and none twice; and the one the web view
// draws on a touch screen is the page's from the first touch, with the lock
// the web view gives itself. What the viewer makes of gamepads and fingers
// is tried in pad.mjs, which this file runs too.
test('W6: a live page is told of a gamepad as in the client, and of a drawn one without a button (SPEC-7.2.9, SPEC-7.2.10)', async () => {
  const W = 1024;
  const p = await openPage(core, eventPage({ lockOnKey: true }), { memoryMax: 2, live: true });
  p.init(W, 130, 1);
  const shown = () => {
    while (p.wantsFrame()) p.frame();
    return eventBars(p.render(W, 130, 1), W);
  };
  shown();
  const stick = padStick(1, 0);
  assert(p.event(PAD, 0, stick, 0, 0) === false, 'a stick alone asks for a frame');
  assert(p.event(PAD, PAD_BITS.B, 0, 0, 0) === true, 'a button asks for none');
  assert(p.host() === null, 'a button of a gamepad asked something of the browser (SPEC-L.33.5)');
  let [a, kind] = shown();
  assert(kind === PAD && a === PAD_BITS.B, `kind ${kind}, a ${a}: not the button`);
  assert(p.event(PAD, PAD_BITS.B, 0, 0, 0) === false, 'told again of what it has');
  // Hidden, it is at rest, and nobody's until a button, or a touch.
  p.visibility(false, 200);
  p.visibility(true, 300);
  shown();
  assert(p.event(PAD, 0, padStick(0.5, 0), 0, 0) === false, 'after it was hidden the stick is told of');
  p.padDrawn();
  assert(p.event(PAD, 0, padStick(0, 0.5), 0, 0) === true, 'the drawn one is not told of');
  [a, kind] = shown();
  assert(kind === PAD && a === 0, `kind ${kind}, a ${a}: not the drawn stick`);
  // The web view's own lock is the page's as the browser's is: the finger's
  // way is the mouse's, and the corner's button lets go as Escape does.
  p.key({ code: 'Space', down: true, ms: 400 });
  assert(p.host()?.lock === 'ask', 'no request');
  p.lock(true, 0, 410);
  p.delta({ dx: 3, dy: 0, buttons: 0, ms: 420 });
  [a, kind] = shown();
  assert(kind === 12 && a === 300, `kind ${kind}, a ${a}: not the finger's way`);
  p.lock(false, 1, 430);
  let b;
  [a, kind, b] = shown();
  assert(kind === 11 && a === 0 && b === 1, `kind ${kind}, a ${a}, b ${b}: not let go by the user`);
  execFileSync(process.execPath, [join(prov, 'test/pad.mjs')], { stdio: ['ignore', 'pipe', 'pipe'] });
});

// W3, step 3 (SPEC-7.2.5): what a live page plays is mixed by the window's
// own mixer (vy-audio, SPEC-11.3.6) for the browser's Web Audio. Nothing
// plays before a press (SPEC-F.2.5); the user's silence goes on unheard;
// a page that is not heard falls silent and does not go on, and a play
// meanwhile plays nothing (SPEC-F.2.6); its answers are the same either
// way (SPEC-F.2.7); and time goes by for it where nothing is played
// (SPEC-F.2.8).
test('W3: a live page\'s sound is the window\'s mix, heard only while it may be (SPEC-7.2.5)', async () => {
  const W = 1024;
  const p = await openPage(core, eventPage({ soundOnKey: true }), { memoryMax: 2, live: true });
  p.init(W, 130, 1);
  const shown = () => {
    while (p.wantsFrame()) p.frame();
    return eventBars(p.render(W, 130, 1), W);
  };
  let ms = 100;
  const press = (code) => {
    p.key({ code, down: true, ms: (ms += 10) });
    p.key({ code, down: false, ms: (ms += 10) });
    return shown()[5] - 60;
  };
  const peak = (pcm) => pcm.reduce((m, v) => Math.max(m, Math.abs(v)), 0);
  assert(shown()[5] === 0 && p.host() === null, 'something played before a press');
  p.audible(true);
  assert(press('Space') === 0, 'snd_play after a press did not return 0');
  let h = p.host();
  assert(h?.sounding === true, `nothing sounds after a play: ${JSON.stringify(h)}`);
  const pcm = p.mix(4800);
  const sides = [0, 1].map((side) => pcm.filter((_, i) => i % 2 === side));
  assert(pcm.length === 9600 && soundsAsLoud(peak(pcm)) && sides[0].join() === sides[1].join(),
    `the mix: ${pcm.length} samples, peak ${peak(pcm)} (the window's loudness gives ${SOUND_LOUD / 2}), sides alike ${sides[0].join() === sides[1].join()}`);
  // Silenced by the user, it goes on unheard, and sounds again after.
  // (What was heard fades out in 15 ms, SPEC-11.3.6.)
  p.mute(true);
  p.mix(720);
  assert(peak(p.mix(4800)) === 0 && p.host()?.sounding === true, 'silenced, the page was heard, or stopped');
  p.mute(false);
  assert(soundsAsLoud(peak(p.mix(4800))), 'let sound again, the page was not heard');
  // Not heard: it falls silent, and does not go on when it is heard again.
  p.audible(false);
  assert(p.host()?.sounding === false && p.host() === null, 'not heard, the page still sounds');
  p.audible(true);
  assert(peak(p.mix(4800)) === 0, 'what fell silent went on');
  // A play while the page is not heard plays nothing, and the page is
  // answered as when it is.
  p.audible(false);
  assert(press('KeyA') === 0 && p.host() === null, 'a play unheard was answered otherwise, or sounded');
  // Where nothing plays the mix, its time goes by: a play ends when its
  // two seconds would have (2 * SOUND_RATE samples, 2 * MIX_RATE frames of
  // the mix, and one more for the step the mixer rounds down).
  p.audible(true);
  assert(press('KeyB') === 0 && p.host()?.sounding === true, 'no play');
  p.skip(2 * MIX_RATE - 1);
  assert(p.host()?.sounding === true, 'the play ended before its sound');
  p.skip(2);
  assert(p.host()?.sounding === false, 'the play did not end with its sound');
  // A mix is at most a second, whatever is asked.
  press('KeyC');
  assert(p.mix(10 ** 7).length === 2 * MIX_RATE, 'a mix of more than a second');
  // Hidden, the page is not heard, whatever the glue says next.
  assert(p.host()?.sounding === true, 'no play before hiding');
  p.visibility(false, (ms += 10));
  assert(p.host()?.sounding === false, 'hidden, the page still sounds');
  const info = p.info();
  assert(!info.logs.some((l) => /trap/i.test(l)), info.logs.join('; '));
});

// ABI 1.10 (SPEC-M.2.1, SPEC-M.3.1, SPEC-M.3.7, SPEC-11.3.15): the web core
// has the package's files for its own mixer, as the window has, and a page's
// sound list is heard: otherwise in headphones than in speakers, unheard
// when it is silenced, and going on where it is afterwards.
test('a live page\'s sound list is heard from the package\'s own files (SPEC-M.3.1)', async () => {
  const site = servedSite(['ljud']);
  try {
    const bytes = readFileSync(join(site.dir, 'ljud.vyp'));
    const listen = async (headphones) => {
      const p = await openPackage(core, bytes, null, { live: true });
      p.init(1000, 760, 1);
      p.listening(headphones ? 1 : 0);
      p.audible(true);
      let ms = 0;
      const pcm = [];
      const run = (frames) => {
        const from = pcm.length;
        for (let i = 0; i < frames; i++) {
          p.tick((ms += 20), 1000, 760, 1);
          pcm.push(...p.mix(960));
        }
        return pcm.slice(from).reduce((m, v) => Math.max(m, Math.abs(v)), 0);
      };
      assert(run(3) === 0 && !p.host()?.sounding && !p.host()?.going, 'heard before a press');
      p.key({ code: 'KeyD', down: true, ms: (ms += 10) });
      assert(run(25) > 1000 && p.host()?.sounding === true, 'the list is not heard');
      // Silenced by the user it goes on, and is there again after.
      p.mute(true);
      run(5);
      assert(run(5) === 0 && p.host()?.going === true, 'silenced, the list was heard, or stopped');
      p.mute(false);
      run(5);
      assert(run(5) > 1000, 'let sound again, the list was not heard');
      // How much of it the user hears, and both sides alike (SPEC-11.3.6).
      p.volume(10);
      run(5);
      const quiet = run(25);
      p.volume(100);
      run(5);
      assert(quiet > 0 && quiet < run(25) / 5, 'turned down, the list is as loud');
      p.listening(2);
      run(5);
      const from = pcm.length;
      run(5);
      assert(pcm.slice(from).every((v, i, a) => v === a[i ^ 1]), 'in mono the sides differ');
      // What was sent before the press got E_GESTURE (SPEC-F.2.5).
      const logs = p.info().logs.filter((l) => !l.includes('snd_scene: E_GESTURE'));
      assert(!logs.some((l) => /trap|E_/.test(l)), logs.join('; '));
      return pcm;
    };
    const [speakers, headphones] = [await listen(false), await listen(true)];
    assert(speakers.length === headphones.length && speakers.join() !== headphones.join(),
      'headphones sound as speakers');
  } finally {
    site.close();
  }
});

// Granskning 0144, fynd 5 (SPEC-7.2.4, SPEC-E.2.7): the viewer's own check
// before it asks the browser for the lock, the window's process's in the
// client. An honest core never asks without a press, so no test page
// reaches it; the rules are here without the browser (lockRules), and
// served.mjs shows the viewer goes by them (a document without the focus).
test('granskning 0144, fynd 5: the viewer asks the browser for the lock only after its own check (SPEC-7.2.4)', async () => {
  const shown = { supported: true, visible: true, focused: true };
  let r = lockRules();
  assert(r.ask(0, { ...shown, supported: false }) === 4, 'a browser without Pointer Lock: not b = 4');
  assert(r.ask(0, shown) === 3, 'asked without a press');
  r.pressed(1000);
  assert(r.ask(1000 + GESTURE_MS + 1, shown) === 3, 'asked past the press\'s second');
  assert(r.ask(1500, { ...shown, visible: false }) === 3, 'asked in a hidden tab');
  assert(r.ask(1500, { ...shown, focused: false }) === 3, 'asked in a document without the focus');
  assert(r.ask(1000 + GESTURE_MS, shown) === 'ask', 'not asked within the press\'s second');
  assert(r.ask(1000 + GESTURE_MS, shown) === 3, 'asked again while a request is with the browser');
  assert(r.locked() === true && r.held(), 'the lock the page asked for is not taken');
  assert(r.ask(1500, shown) === 3, 'asked while the lock is held');
  // The user's Escape or the browser let go: a new lock needs a new press.
  r.released(false, false);
  assert(!r.held() && r.ask(1600, shown) === 3, 'asked again after a release without a new press');
  r.pressed(1700);
  assert(r.ask(1800, shown) === 'ask', 'not asked after a new press');
  // The page let go before the browser answered: the lock that comes is let go at once.
  r.letGo();
  assert(r.locked() === false, 'a lock the page let go of is taken');
  // The viewer's own release, for the page, keeps the press.
  r.released(true, false);
  assert(r.ask(1900, shown) === 'ask', 'the page\'s own release cost it its press');
  r.refused();
  assert(r.ask(1950, shown) === 'ask', 'a refusal left the request with the browser');
  // A press a busy page has not taken yet is one, however long it waits,
  // and none past its second once the page has answered it.
  r = lockRules();
  let answer;
  r.pressed(1000, new Promise((done) => { answer = done; }));
  assert(r.ask(9000, shown) === 'ask', 'a press on its way to the page is forgotten');
  r.refused();
  answer();
  await new Promise((done) => { setTimeout(done); });
  assert(r.ask(9000, shown) === 3, 'a press the page has answered counts past its second');
  // A button does what it says as it is let go: a click is one press, however
  // slow the page is to answer its release, and one held for long is none.
  r = lockRules();
  let lifted;
  r.pressed(1000, Promise.resolve());
  await new Promise((done) => { setTimeout(done); });
  r.lifted(1200, new Promise((done) => { lifted = done; }));
  assert(r.ask(9000, shown) === 'ask', 'a click a slow page answers late is forgotten');
  r.refused();
  lifted();
  await new Promise((done) => { setTimeout(done); });
  assert(r.ask(9000, shown) === 3, 'a click the page has answered counts past its second');
  r = lockRules();
  r.pressed(1000);
  r.lifted(1000 + GESTURE_MS + 1, new Promise(() => {}));
  assert(r.ask(2100, shown) === 3, 'a press held for longer than a second counts as it is let go');
  r = lockRules();
  r.lifted(1000, new Promise(() => {}));
  assert(r.ask(1100, shown) === 3, 'a release without a press is a press');
  // A press that goes backwards on the clock is none.
  r = lockRules();
  r.pressed(5000);
  assert(r.ask(4000, shown) === 3, 'a press after the request counts');
});

// Granskning 0144, fynd 3 (SPEC-7.2.4, SPEC-E.2.4): an Escape under the
// lock, its repeats and its release reach nothing, held as vy-shell holds
// them (escape_held) and not for a time; the next Escape is the page's
// again. And fynd 5's other half, the Ctrl kept from the lock (SPEC-11.3.7).
test('granskning 0144, fynd 3: an Escape held from the lock reaches nothing until a new one (SPEC-7.2.4)', async () => {
  const shown = { supported: true, visible: true, focused: true };
  const lockedRules = () => {
    const r = lockRules();
    r.pressed(0);
    assert(r.ask(10, shown) === 'ask' && r.locked(), 'no lock');
    return r;
  };
  // Escape seen under the lock: the viewer lets go, and everything of it is dropped.
  let r = lockedRules();
  assert(r.key('KeyW', true, false) === 'page', 'a key under the lock is not the page\'s');
  assert(r.key('Escape', true, false) === 'release', 'Escape under the lock does not let go');
  assert(r.key('Escape', true, true) === 'drop', 'a repeat under the lock is not dropped');
  r.released(false, false);
  for (let i = 0; i < 20; i++) assert(r.key('Escape', true, true) === 'drop', `repeat ${i} after the release reached the page`);
  assert(r.key('Escape', false, false) === 'drop', 'the release reached the page');
  assert(r.key('Escape', true, false) === 'page' && r.key('Escape', false, false) === 'page',
    'a new Escape after the held one did not reach the page');
  // The browser took the Escape itself: its repeats and its release still reach nothing.
  r = lockedRules();
  r.released(false, false);
  assert(r.key('Escape', true, true) === 'drop' && r.key('Escape', false, false) === 'drop',
    'the browser\'s Escape, held, reached the page');
  assert(r.key('Escape', true, false) === 'page', 'the next Escape did not reach the page');
  // Let go by the browser for another reason (the focus): the next Escape is the page's.
  r = lockedRules();
  r.released(false, false);
  assert(r.key('Escape', true, false) === 'page' && r.key('Escape', false, false) === 'page',
    'an Escape after a release without one did not reach the page');
  // The page let go itself (the viewer's release): nothing is held.
  r = lockedRules();
  r.released(true, false);
  assert(r.key('Escape', true, true) === 'page', 'a key held from the page\'s own release was dropped');
  // SPEC-11.3.7: a Ctrl held when the lock was let go keeps keys with Ctrl
  // the page's until it is up, or until the canvas loses the keyboard (the
  // core forgets it then too).
  r = lockedRules();
  assert(r.underLock(), 'not under the lock');
  r.released(false, true);
  assert(r.underLock(), 'a Ctrl held from the lock is forgotten');
  r.ctrl(false);
  assert(!r.underLock(), 'a Ctrl let up is kept');
  r = lockedRules();
  r.released(false, true);
  r.blurred();
  assert(!r.underLock(), 'a Ctrl from the lock outlived the keyboard');
});

/** A Web Audio context for audioOut, without a browser: what it is asked to do. */
function fakeContext(state = 'running') {
  const ctx = {
    state, currentTime: 0, destination: {}, resumes: 0, started: [],
    resume() {
      ctx.resumes++;
      return Promise.resolve();
    },
    createBuffer(channels, n, rate) {
      const data = Array.from({ length: channels }, () => new Float32Array(n));
      return { n, rate, getChannelData: (i) => data[i] };
    },
    createBufferSource() {
      const source = {
        buffer: null, stopped: false, disconnected: false, onended: null,
        connect() {},
        disconnect() { source.disconnected = true; },
        start(at) { source.at = at; ctx.started.push(source); },
        stop() { source.stopped = true; },
      };
      return source;
    },
  };
  return ctx;
}

// Granskning 0144, fynd 4 and 6 (SPEC-7.2.5): the browser's output is
// made in a gesture the browser takes as one (not Escape, not a finger
// going down), and resumed at the next while it does not run; the main
// thread plays nothing while the page is silenced or not heard, drops a
// block that was on its way when it stopped being heard, stops what is
// queued, and holds every sample to the client's loudness, whatever the
// Worker sends.
test('granskning 0144, fynd 4 and 6: the output starts in a real gesture and holds the page to its silence (SPEC-7.2.5)', async () => {
  const gestures = [
    ['keydown', { code: 'KeyA' }, true], ['keydown', { code: 'Escape' }, false],
    ['keydown', { code: 'KeyA', repeat: true }, false], ['pointerdown', { pointerType: 'mouse' }, true],
    ['pointerdown', { pointerType: 'touch' }, false], ['pointerup', { pointerType: 'touch' }, true],
    ['pointerup', { pointerType: 'pen' }, true], ['pointerup', { pointerType: 'mouse' }, false],
  ];
  for (const [type, e, want] of gestures) {
    assert(audioGesture(type, e) === want, `${type} ${JSON.stringify(e)}: a gesture ${!want}`);
  }
  // Made suspended (the first press was one the browser does not count):
  // the next gesture resumes it.
  let made = 0;
  const ctx = fakeContext('suspended');
  const pcmOf = (n, v) => Int16Array.from({ length: 2 * n }, (_, i) => (i % 2 ? -v : v));
  const asked = { mix: 0, skip: [] };
  let hold = null;
  const page = {
    mix(n) {
      asked.mix++;
      if (hold) return new Promise((ok) => { hold.release = () => ok(pcmOf(n, 30000)); });
      return Promise.resolve(pcmOf(n, 30000));
    },
    skip(n) {
      asked.skip.push(n);
      return Promise.resolve();
    },
  };
  let now = 0;
  const out = audioOut({ make: () => { made++; return ctx; }, page, clock: () => now });
  out.gesture();
  out.gesture();
  assert(made === 1 && ctx.resumes === 2, `made ${made} times, resumed ${ctx.resumes} times: a suspended output is not resumed at the next gesture`);
  ctx.state = 'running';
  out.heard(true);
  // The Worker's samples are held to the client's loudness here too.
  await out.pump();
  const first = ctx.started[0];
  const left = first?.buffer.getChannelData(0);
  const right = first?.buffer.getChannelData(1);
  assert(first && left[0] === LOUDEST / 32768 && right[0] === (-LOUDEST - 1) / 32768 && out.state().peak === LOUDEST + 1,
    `a sample of 30000 was played as ${left?.[0] * 32768} and ${right?.[0] * 32768}, not held to ${LOUDEST}`);
  // Silenced: what is queued stops, and nothing more is mixed; its time goes by.
  out.muted(true);
  assert(first.stopped && first.disconnected && out.queued() === 0, 'silenced, a queued block plays on');
  const mixes = asked.mix;
  now = 0;
  await out.pump();
  now = 100;
  await out.pump();
  assert(asked.mix === mixes && asked.skip.at(-1) === 4800 && ctx.started.length === 1,
    `silenced, the output asked for ${asked.mix - mixes} more blocks, and let ${asked.skip.at(-1)} frames go by`);
  out.muted(false);
  // A block on its way when the page stops being heard is dropped.
  hold = {};
  ctx.currentTime = 1;
  const pumping = out.pump();
  out.heard(false);
  hold.release();
  await pumping;
  assert(ctx.started.length === 1 && out.queued() === 0, 'a block that came after the page stopped being heard was played');
  // Heard again, it plays; not heard, everything queued stops at once.
  hold = null;
  out.heard(true);
  ctx.currentTime = 2;
  await out.pump();
  const second = ctx.started.at(-1);
  assert(ctx.started.length === 2 && out.queued() === 1, 'heard again, nothing was queued');
  out.heard(false);
  assert(second.stopped && second.disconnected && out.queued() === 0, 'not heard, a queued block plays on');
});

// W4, stage B (docs/webb/W4.md, SPEC-7.2.6): the web view grants `net` only to a page
// whose `net` names its own origin and no other, and then the page reaches
// its own rooms there and nothing else: another path, another page's
// rooms, the ID service, a way out by `..`, a query or an escaped letter
// is made by nobody, and the page gets FETCH_DONE with E_DENIED; another
// origin, or the same server by another name, is E_ORIGIN as in the
// client. Text reaches a page with `ime`, one character at a time.
test('W4 stage B: a page reaches its own rooms on the web view\'s origin, and no other path or origin (SPEC-7.2.6)', async () => {
  const origin = 'http://127.0.0.1:9';
  const urls = [
    `${origin}/_vy/room/rum/join`,
    `${origin}/_vy/room/annan/join`,
    `${origin}/_vy/id/nonce`,
    `${origin}/_vy/room/rum/../../id/nonce`,
    `${origin}/_vy/room/rum/join?x=1`,
    `${origin}/_vy/room/rum/%6aoin`,
    'https://example.com/_vy/room/rum/join',
    'http://localhost:9/_vy/room/rum/join',
    `${origin}/rum`,
  ];
  const hello = JSON.parse(readFileSync(join(root, 'conformance/manifests/hello.json'), 'utf8'));
  const draft = (capabilities) => ({ ...hello, name: 'Rum', summary: 'W4: når sina rum.', memory_max: 2, capabilities });
  const site = servedSite([], [
    { name: 'rum', draft: draft({ net: { origins: [origin] }, ime: {} }), wasm: netPage(urls) },
    { name: 'tva', draft: draft({ net: { origins: [origin, 'https://example.com'] } }), wasm: netPage(urls) },
    { name: 'tyst', draft: draft({}), wasm: netPage(urls) },
  ]);
  try {
    const keyFile = new Uint8Array(readFileSync(join(site.dir, 'dev.key.pub')));
    const open = (name, options = {}) => openPackage(core, new Uint8Array(readFileSync(join(site.dir, `${name}.vyp`))),
      keyFile, { live: true, ...options });
    const W = 1024;
    let ms = 100;
    const driven = (p) => {
      p.init(W, 100, 1);
      const shown = () => {
        while (p.wantsFrame()) p.frame();
        return netBars(p.render(W, 100, 1), W);
      };
      const press = (n) => {
        p.key({ code: `Digit${n}`, down: true, ms: (ms += 10) });
        p.key({ code: `Digit${n}`, down: false, ms: (ms += 10) });
        return shown();
      };
      shown();
      return { shown, press };
    };
    const p = await open('rum', { site: { origin, page: 'rum' } });
    assert(p.package.net === true && p.package.ime === true, `net ${p.package.net}, ime ${p.package.ime}`);
    const { shown, press } = driven(p);
    // Its own rooms: the request goes to the main thread, and the answer to the page.
    let bars = press(1);
    const h = p.host();
    const asked = h?.fetches ?? [];
    assert(bars[0] > 100 && asked.length === 1 && asked[0].url === urls[0] && asked[0].method === 1 && asked[0].body.length === 0,
      `its own rooms: fetch_begin ${bars[0] - 100}, handed out ${JSON.stringify(asked)}`);
    p.fetched(asked[0].id, 200, new Uint8Array([1, 2, 3]));
    bars = shown();
    assert(bars[1] === 300 && bars[2] === 3, `the answer reached the page as status ${bars[1] - 100}, ${bars[2]} bytes`);
    // Everything else on the site: an id as in the client, then E_DENIED, and nothing made.
    for (const n of [2, 3, 4, 5, 6, 9]) {
      bars = press(n);
      const more = p.host()?.fetches ?? [];
      assert(bars[0] > 100 && bars[1] === 100 + E_DENIED && bars[2] === 0 && more.length === 0,
        `${urls[n - 1]}: fetch_begin ${bars[0] - 100}, FETCH_DONE ${bars[1] - 100}, handed out ${more.length}`);
    }
    // Another origin, and the same server by another name: E_ORIGIN, as in the client.
    for (const n of [7, 8]) {
      bars = press(n);
      assert(bars[0] === 100 - 30 && (p.host()?.fetches ?? []).length === 0, `${urls[n - 1]}: fetch_begin ${bars[0] - 100}, not E_ORIGIN`);
    }
    // Text: one character at a time, and nothing else.
    p.text('a', (ms += 10));
    bars = shown();
    assert(bars[3] === 97 && bars[4] === 1, `text "a" reached the page as ${bars[3]}, ${bars[4]} bytes`);
    for (const t of ['ab', '\n', '\u0007', '']) p.text(t, (ms += 10));
    assert(shown()[3] === 97, 'more than one character, or a control character, reached the page');
    p.text('å', (ms += 10));
    bars = shown();
    assert(bars[3] === 0xc3 && bars[4] === 2, `text "å" reached the page as ${bars[3]}, ${bars[4]} bytes`);
    // A page that names another origin too, one opened without the web
    // view's origin, and one that asks for nothing: no net, no text.
    for (const [name, options, why] of [
      ['tva', { site: { origin, page: 'tva' } }, 'names another origin too'],
      ['rum', {}, 'is opened without the web view\'s origin'],
      ['tyst', { site: { origin, page: 'tyst' } }, 'asks for no net'],
    ]) {
      const q = await open(name, options);
      const d = driven(q);
      bars = d.press(1);
      q.text('a', (ms += 10));
      const text = d.shown()[3];
      assert(q.package.net === false && bars[0] === 100 + E_DENIED && (q.host()?.fetches ?? []).length === 0
        && text === 0,
      `a page that ${why}: net ${q.package.net}, fetch_begin ${bars[0] - 100}, text ${text}`);
    }
  } finally {
    site.close();
  }
});

// W5 (docs/webb/W5.md, SPEC-7.2.8): what a page keeps in the browser. The
// core starts a signed page that asks for `storage` with what the browser
// kept, and gives back what the page has changed; a page whose signature
// does not hold, one opened where the browser keeps nothing and one that
// does not ask get none, as before.
test('W5: a page keeps its storage in the browser and starts with it again (SPEC-7.2.8)', async () => {
  const origin = 'http://127.0.0.1:9';
  const hello = JSON.parse(readFileSync(join(root, 'conformance/manifests/hello.json'), 'utf8'));
  const draft = (capabilities) => ({ ...hello, name: 'Minns', summary: 'W5: räknar tangenter och minns dem.', memory_max: 2, capabilities });
  const site = servedSite([], [
    { name: 'minns', draft: draft({ storage: { quota_kb: 1 } }), wasm: keptPage() },
    { name: 'fragar-inte', draft: draft({}), wasm: keptPage() },
  ]);
  try {
    const keyFile = new Uint8Array(readFileSync(join(site.dir, 'dev.key.pub')));
    const vyp = (name) => new Uint8Array(readFileSync(join(site.dir, `${name}.vyp`)));
    const W = 256;
    let ms = 100;
    const open = async (name, options, bytes = vyp(name)) => {
      const p = await openPackage(core, bytes, keyFile, { live: true, ...options });
      p.init(W, 80, 1);
      const shown = () => {
        while (p.wantsFrame()) p.frame();
        return keptBars(p.render(W, 80, 1), W);
      };
      shown();
      return {
        p,
        shown,
        press: (code) => {
          p.key({ code, down: true, ms: (ms += 10) });
          p.key({ code, down: false, ms: (ms += 10) });
          return shown();
        },
      };
    };
    // The browser's store, as a Map: every page of the origin has the same.
    const kept = new Map([['x', [new Uint8Array([120]), new Uint8Array([7])]]]);
    const store = {
      writes: 0,
      read: async () => [...kept.values()],
      change: async (put, drop) => {
        store.writes++;
        for (const key of drop) kept.delete(String.fromCharCode(...key));
        for (const e of put) kept.set(String.fromCharCode(...e[0]), e);
      },
    };
    const here = { site: { origin, page: 'minns' } };

    // First visit: nothing under its key; three keys are counted and kept.
    let k = keeper(store);
    let v = await open('minns', { ...here, kept: await k.load() });
    assert(v.p.package.storage === true && v.p.storageRevision() === 0, `storage ${v.p.package.storage}, revision ${v.p.storageRevision()}`);
    assert(v.shown()[1] === E_RESOURCE, `state_get before anything was kept: ${v.shown()[1]}`);
    for (let i = 0; i < 3; i++) v.press('KeyA');
    let bars = v.shown();
    assert(bars[0] === 3 && bars[2] === 0 && v.p.storageRevision() === 3, `three keys: ${bars}, revision ${v.p.storageRevision()}`);
    await k.save(v.p.storage());
    assert(kept.get('n')?.[1][0] === 3 && kept.get('x')?.[1][0] === 7 && store.writes === 1,
      `kept: n ${kept.get('n')?.[1]}, the other key ${kept.get('x')?.[1]}, ${store.writes} writes`);
    // Nothing changed: nothing is written.
    await k.save(v.p.storage());
    assert(store.writes === 1, `an unchanged storage was written: ${store.writes}`);

    // The next visit starts with it, goes on, and leaves what another tab
    // wrote under another key meanwhile.
    k = keeper(store);
    v = await open('minns', { ...here, kept: await k.load() });
    assert(v.shown()[0] === 3 && v.shown()[1] === 4, `the next visit: ${v.shown()}`);
    kept.set('y', [new Uint8Array([121]), new Uint8Array([9])]);
    kept.set('x', [new Uint8Array([120]), new Uint8Array([8])]);
    v.press('KeyA');
    await k.save(v.p.storage());
    assert(kept.get('n')[1][0] === 4 && kept.get('x')[1][0] === 8 && kept.get('y')[1][0] === 9,
      `after another tab wrote: n ${kept.get('n')[1]}, x ${kept.get('x')[1]}, y ${kept.get('y')[1]}`);
    // What the page deletes is gone here too.
    v.press('Backspace');
    await k.save(v.p.storage());
    assert(!kept.has('n') && kept.has('x'), 'a deleted key is still kept');

    // No storage: the browser keeps nothing here, the page does not ask,
    // the page is opened without the web view's origin, and a package
    // whose signature does not hold.
    const some = await keeper(store).load();
    const forged = repacked(vyp('minns'), badSignature);
    for (const [name, options, bytes, why] of [
      ['minns', here, undefined, 'the browser keeps nothing'],
      ['fragar-inte', { site: { origin, page: 'fragar-inte' }, kept: some }, undefined, 'it does not ask'],
      ['minns', { kept: some }, undefined, 'there is no origin'],
      ['minns', { ...here, kept: some }, forged, 'the signature does not hold'],
    ]) {
      const q = await open(name, options, bytes);
      bars = q.press('KeyA');
      assert(q.p.package.storage === false && bars[1] === E_DENIED && bars[2] === E_DENIED && q.p.storageRevision() === 0,
        `${why}: storage ${q.p.package.storage}, state_get ${bars[1]}, state_put ${bars[2]}`);
    }
    // What was kept is for the next page alone, and what does not parse is
    // no storage, as in the client.
    const broken = await open('minns', { ...here, kept: new Uint8Array([255, 255, 255, 255, 1]) });
    assert(broken.p.package.storage === true && broken.shown()[1] === E_RESOURCE, `broken bytes: ${broken.shown()}`);
    // What no page can have saved is not given to one, and is left as it is
    // when the page saves (granskning 0189, fynd 6): a key too long, a value
    // too long, and what is over 16 MB.
    const odd = [[new Uint8Array(257), new Uint8Array(1)], [new Uint8Array([1]), new Uint8Array((1 << 20) + 1)],
      ...Array.from({ length: 17 }, (_, i) => [new Uint8Array([9, i]), new Uint8Array(1 << 20)]), [new Uint8Array([110]), new Uint8Array([5, 0, 0, 0])]];
    const dropped = [];
    const ks = keeper({ read: async () => odd, change: async (put, drop) => { dropped.push(...drop); } });
    const given = await ks.load();
    assert(given.length > 15 << 20 && given.length < 17 << 20, `${given.length} bytes of the odd store were given to a page`);
    const w = await open('minns', { ...here, kept: given });
    assert(w.p.package.storage === true, 'the core did not take what the keeper gave it');
    await ks.save(w.p.storage());
    assert(dropped.length === 0, `${dropped.length} entries no page had seen were deleted`);
  } finally {
    site.close();
  }
});

// Granskning 0189, fynd 1 and 3: the first change is written at once, the
// ones after it at most once a second, and one the browser refused again.
test('W5: a page\'s storage is written at once, at most once a second, and again when it was refused (SPEC-7.2.8)', async () => {
  let ms = 0;
  let revision = 0;
  let refuse = false;
  let hold = null;
  let letGo = null;
  const written = [];
  const told = [];
  const timers = [];
  const k = keepsUp({
    revision: () => revision,
    bytes: () => revision,
    save: async (b) => { await hold; if (refuse) throw new Error('QuotaExceededError'); written.push(b); },
    told: (ok) => told.push(ok),
    later: (f, wait) => { const t = { f, at: ms + wait }; timers.push(t); return t; },
    cancel: (t) => { const i = timers.indexOf(t); if (i >= 0) timers.splice(i, 1); },
    now: () => ms,
  });
  const settle = () => new Promise((done) => { setTimeout(done, 0); });
  const until = async (to) => {
    ms = to;
    for (const t of timers.filter((x) => x.at <= to)) { timers.splice(timers.indexOf(t), 1); t.f(); }
    await settle();
  };
  k.changed();
  await settle();
  assert(written.length === 0 && timers.length === 0, 'an unchanged storage was written');
  // At once, then once a second however often it changes.
  for (revision = 1; revision < 50; revision++) k.changed();
  await settle();
  assert(written.join() === '1' && timers.length === 1, `written ${written}, ${timers.length} waiting`);
  await until(KEEP_EVERY_MS);
  assert(written.join() === '1,50' && timers.length === 0, `after a second: ${written}`);
  // The tab is hidden before the second is out.
  revision = 51;
  k.changed();
  await k.flush();
  assert(written.join() === '1,50,51' && timers.length === 0, `hidden: ${written}`);
  // The browser refuses: it is told once, tried again, and told when it holds.
  refuse = true;
  await until(10000);
  revision = 52;
  k.changed();
  await settle();
  await until(10000 + KEEP_AGAIN_MS);
  assert(written.length === 3 && told.join() === 'false' && timers.length === 1, `refused: ${written}, told ${told}, ${timers.length} waiting`);
  refuse = false;
  await until(10000 + 2 * KEEP_AGAIN_MS);
  assert(written.join() === '1,50,51,52' && told.join() === 'false,true' && timers.length === 0, `taken again: ${written}, told ${told}`);
  // One the browser never answers is told of too, and when it is answered.
  hold = new Promise((done) => { letGo = done; });
  await until(40000);
  revision = 53;
  k.changed();
  await settle();
  await until(40000 + KEEP_AGAIN_MS);
  assert(told.join() === 'false,true,false', `no answer: told ${told}`);
  letGo();
  await settle();
  assert(written.at(-1) === 53 && told.join() === 'false,true,false,true' && timers.length === 0, `answered: ${written}, told ${told}`);
});

// W4, stage B: the main thread makes a page's request of its rooms with the
// browser's fetch, and only that: no cookies, no Referer, no redirect
// followed, not from the cache, and the answer read to the cap and a byte.
// And the text a key gives (textOf): one character, without Ctrl, Alt or
// Meta, never part of a composition.
test('W4 stage B: the main thread makes only the rooms\' requests, without cookies, Referer or redirects (SPEC-7.2.6)', async () => {
  const origin = 'https://www.vyber.se';
  const calls = [];
  const answer = (status, body) => async (url, init) => {
    calls.push({ url, init });
    return new Response(body, { status });
  };
  const failing = async (url, init) => {
    calls.push({ url, init });
    throw new TypeError('Failed to fetch: redirect');
  };
  const req = (url, method = 1, body = new Uint8Array([7])) => ({ id: 1, method, url, body });
  const own = `${origin}/_vy/room/arena/join`;
  let r = await pageFetch(req(own), { origin, page: 'arena', cap: 1000, fetchImpl: answer(200, 'hej') });
  const init = calls[0]?.init ?? {};
  assert(r.status === 200 && new TextDecoder().decode(r.body) === 'hej' && calls[0].url === own,
    `the rooms' answer: ${r.status}, ${r.body?.length} bytes`);
  assert(init.method === 'POST' && init.credentials === 'omit' && init.redirect === 'error'
    && init.referrerPolicy === 'no-referrer' && init.mode === 'same-origin' && init.cache === 'no-store'
    && init.body?.[0] === 7, `made with ${JSON.stringify({ ...init, body: [...(init.body ?? [])] })}`);
  for (const url of [
    `${origin}/_vy/room/annan/join`, `${origin}/_vy/id/nonce`, `${origin}/_vy/room/arena/../../id/nonce`,
    `${origin}/_vy/room/arena/join?x`, `${origin}/_vy/room/arena/%6aoin`, `https://vyber.se/_vy/room/arena/join`,
    `http://www.vyber.se/_vy/room/arena/join`, `${origin}/_vy/room/arena/`, `${origin}/_vy/room/arena/join/`,
  ]) {
    r = await pageFetch(req(url), { origin, page: 'arena', cap: 1000, fetchImpl: answer(200, 'x') });
    assert(r.status === E_DENIED, `${url}: ${r.status}, not E_DENIED`);
  }
  r = await pageFetch(req(own, 9), { origin, page: 'arena', cap: 1000, fetchImpl: answer(200, 'x') });
  assert(r.status === E_DENIED, `method 9: ${r.status}`);
  // W4, step C (SPEC-7.2.6, SPEC-7.2.7): with identity, the ID service's
  // nonce and the page's own keeping too, and nothing else of the service;
  // without it, neither.
  for (const [url, identity, made] of [
    [`${origin}/_vy/id/nonce`, false, false], [`${origin}/_vy/keep/arena/open`, false, false],
    [`${origin}/_vy/id/nonce`, true, true], [`${origin}/_vy/keep/arena/open`, true, true],
    [`${origin}/_vy/keep/arena/save`, true, true], [`${origin}/_vy/keep/annan/open`, true, false],
    [`${origin}/_vy/id/check`, true, false], [`${origin}/_vy/id/nonce/`, true, false],
    [`${origin}/_vy/id/webb-begin`, true, false], [`${origin}/_vy/keep/arena/open?x`, true, false],
    [`https://vyber.se/_vy/id/nonce`, true, false],
  ]) {
    const before = calls.length;
    r = await pageFetch(req(url), { origin, page: 'arena', cap: 1000, identity, fetchImpl: answer(200, 'x') });
    assert((calls.length > before) === made && (r.status === 200) === made,
      `${url} with identity ${identity}: ${r.status}, ${calls.length > before ? 'made' : 'not made'}`);
    calls.length = before;
  }
  assert(calls.length === 1, `${calls.length - 1} requests made that the page may not make`);
  r = await pageFetch(req(own), { origin, page: 'arena', cap: 1000, fetchImpl: failing });
  assert(r.status === E_NET && r.body.length === 0, `no answer (a redirect): ${r.status}`);
  r = await pageFetch(req(own), { origin, page: 'arena', cap: 4, fetchImpl: answer(200, 'abcdefgh') });
  assert(r.body.length === 5, `an answer past the cap was read to ${r.body.length} bytes, not the cap and one`);
  r = await pageFetch(req(own, 0), { origin, page: 'arena', cap: 1000, fetchImpl: answer(204, null) });
  assert(r.status === 204 && calls.at(-1).init.method === 'GET' && calls.at(-1).init.body === undefined, 'a GET with a body');
  // The text of a key.
  for (const [e, want] of [
    [{ key: 'a' }, 'a'], [{ key: 'Å' }, 'Å'], [{ key: ' ' }, ' '], [{ key: '\u{1F600}' }, '\u{1F600}'],
    [{ key: 'Enter' }, null], [{ key: 'Dead' }, null], [{ key: '\u0007' }, null], [{ key: '' }, null],
    [{ key: 'a', ctrlKey: true }, null], [{ key: '@', ctrlKey: true, altKey: true }, null],
    [{ key: 'a', metaKey: true }, null], [{ key: 'a', isComposing: true }, null],
  ]) {
    assert(textOf(e) === want, `${JSON.stringify(e)}: ${JSON.stringify(textOf(e))}, not ${JSON.stringify(want)}`);
  }
});

// Granskning 0145, fynd 1 and 4 (SPEC-7.2.3, SPEC-7.2.6): the web view's
// origin and the page's name in its address decide whether the page
// reaches its rooms, never whether it opens. A page in a directory, a name that is not ASCII or has an
// escaped `/`, the web view over http:// on a local network, or an origin
// that is none: the page opens, with `ime`, without `net`. And `net` needs
// the signature to hold under a key in the site's key file: a badly
// signed package, one signed with a key the site does not publish, one
// without a key file, and an unsigned one (which the client refuses) do
// not reach their rooms.
test('0145 fynd 1 and 4: an origin or a name without rooms, or a signature that does not hold, runs the page without net (SPEC-7.2.3, SPEC-7.2.6)', async () => {
  const origin = 'http://127.0.0.1:9';
  const lan = 'http://192.168.1.5:8080';
  const hello = JSON.parse(readFileSync(join(root, 'conformance/manifests/hello.json'), 'utf8'));
  const draft = (capabilities) => ({ ...hello, name: 'Rum', summary: '0145: når sina rum.', memory_max: 2, capabilities });
  const site = servedSite([], [
    { name: 'rum', draft: draft({ net: { origins: [origin] }, ime: {} }), wasm: netPage([`${origin}/_vy/room/rum/join`]) },
    { name: 'lan', draft: draft({ net: { origins: [lan] }, ime: {} }), wasm: netPage([`${lan}/_vy/room/lan/join`]) },
  ]);
  const elsewhere = servedSite([], []);
  try {
    const keyFile = new Uint8Array(readFileSync(join(site.dir, 'dev.key.pub')));
    const otherKeys = new Uint8Array(readFileSync(join(elsewhere.dir, 'dev.key.pub')));
    const bytes = (name) => new Uint8Array(readFileSync(join(site.dir, `${name}.vyp`)));
    let ms = 100;
    // What the page has: `net` and `ime` as the core says, whether its
    // request was taken (fetch_begin above 100 and handed out), and whether
    // text reached it.
    const tried = (p) => {
      p.init(1024, 100, 1);
      const shown = () => {
        while (p.wantsFrame()) p.frame();
        return netBars(p.render(1024, 100, 1), 1024);
      };
      shown();
      p.key({ code: 'Digit1', down: true, ms: (ms += 10) });
      p.key({ code: 'Digit1', down: false, ms: (ms += 10) });
      const begun = shown()[0] - 100;
      const handed = (p.host()?.fetches ?? []).length;
      p.text('a', (ms += 10));
      const text = shown()[3] === 97;
      return { net: p.package.net, ime: p.package.ime, begun, handed, text, restriction: p.package.restriction };
    };
    const open = async (name, site, { pkg = bytes(name), keys = keyFile } = {}) =>
      tried(await openPackage(core, pkg, keys, { live: true, site }));
    const control = await open('rum', { origin, page: 'rum' });
    assert(control.net && control.ime && control.begun > 0 && control.handed === 1 && control.text,
      `the control does not reach its rooms: ${JSON.stringify(control)}`);
    const without = (got) => got.net === false && got.ime === true && got.begun === E_DENIED && got.handed === 0 && got.text;
    // Fynd 1: every one of these opened before stage B, and opens now.
    for (const [name, where, why] of [
      ['rum', { origin, page: 'docs/intro' }, 'a page in a directory'],
      ['rum', { origin, page: 'k%C3%A5k' }, 'a name that is not ASCII, as the address has it'],
      ['rum', { origin, page: 'kåk' }, 'a name that is not ASCII'],
      ['rum', { origin, page: 'a%2fb' }, 'an escaped /'],
      ['rum', { origin, page: '..' }, 'a name that is ..'],
      ['rum', { origin, page: '' }, 'no name'],
      ['rum', { origin: lan, page: 'rum' }, 'the web view on a local network'],
      ['lan', { origin: lan, page: 'lan' }, 'a page that names the local network'],
      ['rum', { origin: 'null', page: 'rum' }, 'an origin that is none'],
      ['rum', { origin: `${origin}/`, page: 'rum' }, 'an origin with a path'],
    ]) {
      let got;
      try {
        got = await open(name, where);
      } catch (e) {
        assert(false, `${why} (${JSON.stringify(where)}): the page does not open: ${e.message}`);
      }
      assert(without(got), `${why} (${JSON.stringify(where)}): ${JSON.stringify(got)}`);
    }
    // Fynd 4: only a signature that holds under the site's key file.
    const here = { origin, page: 'rum' };
    for (const [why, options, code] of [
      ['a bad signature', { pkg: repacked(bytes('rum'), badSignature) }, 'bad_signature'],
      ['a key the site does not publish', { keys: otherKeys }, 'key_not_published'],
      ['no key file', { keys: null }, 'key_file_unavailable'],
    ]) {
      const got = await open('rum', here, options);
      assert(got.restriction === code && without(got), `${why}: ${JSON.stringify(got)}`);
    }
    const unsigned = repacked(bytes('rum'), withoutSignature);
    let opened = null;
    try {
      opened = await open('rum', here, { pkg: unsigned });
    } catch (e) {
      assert(/sig/i.test(e.message), `the unsigned package was refused for another reason: ${e.message}`);
    }
    assert(opened === null || (opened.restriction === 'unsigned' && without(opened)),
      `an unsigned package: ${JSON.stringify(opened)}`);
    console.log(`    the unsigned package: ${opened === null ? 'refused, as the client refuses it' : 'runs without net'}`);
  } finally {
    site.close();
    elsewhere.close();
  }
});

// Granskning 0145, fynd 3: the row says what the page has, plainly; and
// the page's requests are given up after the client's whole-request
// timeout (vy-proto's `Options::new`), so that a server that never
// answers does not hold one of the page's 64 requests for longer here.
test('0145: the row says what the page has, and a request no one answers is given up as in the client (SPEC-7.2.3, SPEC-7.2.6)', async () => {
  for (const [has, want] of [
    [{}, 'Webbvisningens läge: sidan får inga behörigheter här och sparar inget.'],
    [{ storage: true }, 'Webbvisningens läge: sidan sparar i den här webbläsaren.'],
    [{ storage: 'full' }, 'Webbvisningens läge: sidan kan inte spara, webbläsaren tar inte emot det.'],
    [{ net: true, storage: true }, 'Webbvisningens läge: sidan når bara sina egna rum här, och sparar i den här webbläsaren.'],
    [{ ime: true }, 'Webbvisningens läge: sidan får text från tangentbordet här, och sparar inget.'],
    [{ net: true }, 'Webbvisningens läge: sidan når bara sina egna rum här, och sparar inget.'],
    [{ net: true, ime: true }, 'Webbvisningens läge: sidan når bara sina egna rum och får text från tangentbordet här, och sparar inget.'],
  ]) {
    assert(modeText(has) === want, `${JSON.stringify(has)}: ${modeText(has)}`);
  }
  const fetchRs = readFileSync(join(root, 'crates/vy-proto/src/fetch.rs'), 'utf8');
  const native = fetchRs.match(/timeout: Duration::from_secs\((\d+)\)/);
  assert(native && Number(native[1]) * 1000 === FETCH_TIMEOUT_MS,
    `the client gives a request ${native?.[1]} s, the web view ${FETCH_TIMEOUT_MS / 1000}`);
  const origin = 'https://www.vyber.se';
  const req = { id: 1, method: 1, url: `${origin}/_vy/room/arena/sync`, body: new Uint8Array([1]) };
  const signals = [];
  // A server that never answers, and one that answers and never ends the body.
  const silent = (url, init) => new Promise((ok, fail) => {
    signals.push(init.signal);
    init.signal.addEventListener('abort', () => fail(init.signal.reason));
  });
  const endless = async (url, init) => {
    signals.push(init.signal);
    const body = new ReadableStream({
      start(c) {
        c.enqueue(new Uint8Array([1, 2]));
        init.signal.addEventListener('abort', () => c.error(init.signal.reason));
      },
    });
    return new Response(body, { status: 200 });
  };
  // Node does not wait for AbortSignal.timeout's timer (a browser has no
  // such thing to wait for): this one keeps it running meanwhile.
  const awake = setInterval(() => {}, 1000);
  try {
    for (const [fetchImpl, what] of [[silent, 'no answer'], [endless, 'a body that never ends']]) {
      const t0 = performance.now();
      const r = await pageFetch(req, { origin, page: 'arena', cap: 1000, fetchImpl, timeoutMs: 50 });
      const took = performance.now() - t0;
      assert(r.status === E_NET && r.body.length === 0 && took < 2000, `${what}: ${r.status} after ${took.toFixed(0)} ms`);
    }
  } finally {
    clearInterval(awake);
  }
  assert(signals.every((s) => s instanceof AbortSignal), 'a request was made without a signal');
});

// W4, step C (docs/webb/W4.md, SPEC-7.2.7): `identity` only for a page
// with its own rooms (its own origin and name, a signature that holds)
// and only as the main thread offers it (a site that is its own ID
// service, a paired browser); with it the page also reaches the service's
// nonce and its own keeping, and nothing else of the service. Its request
// for an assertion goes to the main thread with its challenge; a yes is
// CAPABILITY 7 and then the assertion; a no is E_DENIED, and so is every
// request after it in the visit.
test('W4 step C: identity only with its own rooms and the main thread\'s offer, and the nonce and its keeping besides (SPEC-7.2.7)', async () => {
  const origin = 'http://127.0.0.1:9';
  const urls = [
    `${origin}/_vy/room/konto/join`, `${origin}/_vy/id/nonce`, `${origin}/_vy/keep/konto/open`,
    `${origin}/_vy/keep/annan/open`, `${origin}/_vy/id/check`, `${origin}/_vy/id/webb-begin`,
    `${origin}/_vy/keep/konto/open?x`, `${origin}/_vy/id/nonce/`,
  ];
  const hello = JSON.parse(readFileSync(join(root, 'conformance/manifests/hello.json'), 'utf8'));
  const draft = (capabilities) => ({ ...hello, abi: '1.4', name: 'Konto', summary: 'W4 C.', memory_max: 2, capabilities });
  const site = servedSite([], [
    { name: 'konto', draft: draft({ net: { origins: [origin] }, ime: {}, identity: {} }), wasm: netPage(urls, { idSign: true }) },
    { name: 'utan', draft: draft({ net: { origins: [origin] } }), wasm: netPage(urls, { idSign: true }) },
  ]);
  try {
    const keyFile = new Uint8Array(readFileSync(join(site.dir, 'dev.key.pub')));
    let ms = 100;
    const open = async (name, options, bytes = null) => {
      const p = await openPackage(core, bytes ?? new Uint8Array(readFileSync(join(site.dir, `${name}.vyp`))), keyFile,
        { live: true, ...options });
      p.init(1024, 200, 1);
      const shown = () => {
        while (p.wantsFrame()) p.frame();
        return netBars(p.render(1024, 200, 1), 1024);
      };
      const press = (n) => {
        p.key({ code: `Digit${n}`, down: true, ms: (ms += 10) });
        p.key({ code: `Digit${n}`, down: false, ms: (ms += 10) });
        return shown();
      };
      shown();
      return { p, shown, press };
    };
    const { p, shown, press } = await open('konto', { site: { origin, page: 'konto' }, id: 1 });
    assert(p.package.id === 'ask', `offered and asked for: ${p.package.id}`);
    // The nonce and its own keeping are handed out; nothing else of the service.
    const handed = [];
    for (const n of [1, 2, 3, 4, 5, 6, 7, 8]) {
      const bars = press(n);
      const f = p.host()?.fetches ?? [];
      handed.push(f.length ? f[0].url.replace(origin, '') : `${bars[1] - 100}`);
      for (const r of f) p.fetched(r.id, 200, new Uint8Array(0));
    }
    assert(JSON.stringify(handed) === JSON.stringify([
      '/_vy/room/konto/join', '/_vy/id/nonce', '/_vy/keep/konto/open', '-1', '-1', '-1', '-1', '-1',
    ]), `handed out: ${handed.join(', ')}`);
    // A request for an assertion: to the main thread, with its challenge and its press.
    let bars = press(0);
    const asked = p.host()?.ids ?? [];
    assert(bars[5] === 101 && asked.length === 1 && asked[0].id === 1 && asked[0].pressed
      && Buffer.from(asked[0].challenge).equals(Buffer.from(ID_CHALLENGE)), `id_sign ${bars[5] - 100}, ${JSON.stringify(asked)}`);
    // Yes: CAPABILITY 7 first, then the assertion.
    p.identity(2);
    bars = shown();
    assert(bars[8] === 2 && bars[6] === 0, `CAPABILITY 7 b = ${bars[8] - 1}, before any ID_SIGNED (${bars[6]})`);
    p.signed(asked[0].id, 0, new Uint8Array([1, 2, 3]));
    bars = shown();
    assert(bars[6] === 100 && bars[7] === 3, `ID_SIGNED b = ${bars[6] - 100}, ${bars[7]} bytes`);
    // Taken back (unpaired): CAPABILITY 7 b = 0, and the next request is E_DENIED.
    p.identity(0);
    bars = press(0);
    assert(bars[8] === 1 && bars[5] === 99, `taken back: CAPABILITY b = ${bars[8] - 1}, id_sign ${bars[5] - 100}`);
    // A no for the visit: E_DENIED, and every request after it.
    const no = await open('konto', { site: { origin, page: 'konto' }, id: 1 });
    no.press(0);
    const second = no.p.host()?.ids ?? [];
    no.p.idGrant(0);
    no.p.signed(second[0].id, E_DENIED);
    bars = no.shown();
    assert(bars[6] === 99 && bars[8] === 0, `no: ID_SIGNED b = ${bars[6] - 100}, CAPABILITY ${bars[8]}`);
    bars = no.press(0);
    assert(bars[5] === 99, `after a no: id_sign ${bars[5] - 100}`);
    // Nothing offered, an origin or a name without rooms, a page that does not ask, a bad signature:
    // no identity, no nonce, no keeping.
    const bad = repacked(new Uint8Array(readFileSync(join(site.dir, 'konto.vyp'))), badSignature);
    for (const [name, options, want, why, bytes] of [
      ['konto', { site: { origin, page: 'konto' } }, 'off', 'not offered (no pairing)', null],
      ['konto', { site: { origin: 'http://192.168.1.5:8080', page: 'konto' }, id: 2 }, 'none', 'the web view on a local network', null],
      ['konto', { site: { origin, page: 'docs/konto' }, id: 2 }, 'none', 'a page in a directory', null],
      ['utan', { site: { origin, page: 'utan' }, id: 2 }, 'none', 'a page that does not ask for identity', null],
      ['konto', { site: { origin, page: 'konto' }, id: 2 }, 'none', 'a bad signature', bad],
    ]) {
      const q = await open(name, options, bytes);
      const b0 = q.press(0);
      const b2 = q.press(2);
      assert(q.p.package.id === want && b0[5] === 99 && (q.p.host()?.ids ?? []).length === 0
        && (q.p.host()?.fetches ?? []).length === 0, `${why}: id ${q.p.package.id}, id_sign ${b0[5] - 100}, nonce ${b2[0] - 100}`);
    }
  } finally {
    site.close();
  }
});

// W4, step C (SPEC-7.2.7, SPEC-G.2.5, SPEC-11.3.8): the main thread asks the
// user only right after a press it gave the page, once per press, with
// the tab shown and the document focused and no other question standing;
// a yes counts after 0.7 s without a break; and no mouse lock is given
// while it asks.
test('W4 step C: the question needs a press, counts a yes after 0.7 s, and holds the lock back (SPEC-7.2.7)', () => {
  const r = idRules();
  const at = { visible: true, focused: true };
  assert(!r.ask(1000, at), 'asked without a press');
  r.pressed(1000);
  assert(!r.ask(2001, at), 'asked more than a second after the press');
  r.pressed(3000);
  assert(!r.ask(3100, { visible: false, focused: true }) && !r.ask(3100, { visible: true, focused: false }), 'asked hidden or without the focus');
  assert(r.ask(3200, at), 'not asked after a press');
  r.pressed(3300);
  assert(!r.ask(3400, at), 'two questions at once');
  r.shown(3400);
  assert(!r.yesCounts(3400 + YES_AFTER_MS - 1) && r.yesCounts(3400 + YES_AFTER_MS), 'a yes before 0.7 s');
  r.broken();
  assert(!r.yesCounts(5000), 'a yes after a break, before the question was back');
  r.shown(5000);
  assert(r.yesCounts(5000 + YES_AFTER_MS), 'a yes 0.7 s after it was back');
  r.answered();
  assert(!r.ask(5800, at), 'the press that led to a question led to a second');
  r.pressed(6000);
  assert(r.ask(6100, at), 'a new press, and no question');
  const lock = lockRules();
  lock.pressed(7000);
  assert(lock.ask(7100, { supported: true, visible: true, focused: true, asking: true }) === 3, 'a lock while asking');
  assert(lock.ask(7100, { supported: true, visible: true, focused: true }) === 'ask', 'no lock after the question');
  // Granskning 0146, fynd 4: a lock the browser gives while the row asks,
  // for a request made before, is let go at once and refused (b = 3); one
  // the page let go of is let go of; any other is kept.
  assert(lock.granted({ asking: true }) === 'refuse' && !lock.held(), 'a lock given while asking was kept');
  lock.pressed(7200);
  lock.ask(7300, { supported: true, visible: true, focused: true });
  lock.letGo();
  assert(lock.granted({ asking: true }) === 'let go', 'a lock the page let go of, while asking');
  lock.pressed(7400);
  lock.ask(7500, { supported: true, visible: true, focused: true });
  assert(lock.granted({ asking: false }) === 'keep' && lock.held(), 'the lock the page asked for, no question');
  // Granskning 0146, fynd 4: a question that came under the pointer counts
  // a yes only once the pointer has moved from there; the same place again
  // is no move.
  const q = idRules();
  q.pressed(8000);
  q.ask(8100, at);
  q.shown(8100, { under: { x: 600, y: 20 } });
  assert(q.needsMove() && !q.yesCounts(8100 + YES_AFTER_MS), 'a yes under a pointer that did not move');
  q.moved(600, 20);
  assert(!q.yesCounts(8100 + YES_AFTER_MS), 'the same place counted as a move');
  q.moved(603, 20);
  assert(!q.needsMove() && q.yesCounts(8100 + YES_AFTER_MS), 'no yes after the pointer moved');
  q.answered();
  q.pressed(9000);
  q.ask(9100, at);
  q.shown(9100);
  assert(!q.needsMove() && q.yesCounts(9100 + YES_AFTER_MS), 'a question beside the pointer waits for a move');
});

// W4, step C (SPEC-7.2.7), end to end in Node: the browser's web key, made
// with WebCrypto as the web view makes it (not extractable), paired from
// "VyberWeb" (vy-cli id, an identity of the site's own service) at a real
// vy-serve that is an ID service with a web issuer key made here; the web
// view's assertion is the account at the service's check, and only for
// its own origin; renewed, it holds; ended, it is nobody's.
test('W4 step C: a browser paired from VyberWeb is the account at its own service, and only there (SPEC-7.2.7)', async () => {
  const site = servedSite([], []);
  const port = await freePort();
  const host = `127.0.0.1:${port}`;
  const idDir = mkdtempSync(join(tmpdir(), 'vy-webb-id-'));
  const webbKey = randomBytes(32).toString('hex');
  const serve = await startServe(site, port, { idDir, webbKey, hostName: host });
  try {
    assert(!serve.said().includes(webbKey), 'vy-serve printed the web issuer key');
    const file = join(idDir, 'ada.identity');
    vyId(['register', host, 'ada', '--file', file]);
    const id = webId({ origin: serve.origin, host, store: memoryStore() });
    const { code, status } = await id.begin();
    assert(/^[A-HJ-NP-Z2-9]{8}$/.test(code ?? ''), `the code: ${code} (${status})`);
    const record = await id.record();
    let readOut = 'read out';
    try {
      await crypto.subtle.exportKey('pkcs8', record.priv);
    } catch {
      readOut = 'refused';
    }
    assert(record.priv.extractable === false && readOut === 'refused', `the web key: ${record.priv.extractable}, ${readOut}`);
    assert(await id.poll() === 'waiting', 'paired before it was approved');
    // Granskning 0146, fynd 6: waiting without a nonce, by its own limit.
    assert(await id.wait(code) === 'waiting', 'webb-wait before the approval');
    assert(await id.wait('AAAAAAAA') === 'gone', 'webb-wait for another code');
    const approved = await approveAsVyberWeb(serve.origin, host, file, code);
    assert(approved.status === 200, `approved: ${approved.status} ${new TextDecoder().decode(approved.body)}`);
    assert(await id.wait(code) === 'approved', 'webb-wait after the approval');
    assert(await id.poll() === 'paired', 'not paired after the approval');
    const who = await id.who();
    assert(who.name === 'ada' && who.issuer === `webb.${host}` && who.expires - who.issued === 24 * 3600,
      `the web certificate: ${who.name}, ${who.issuer}, ${who.expires - who.issued} s`);
    // The service's check: the account, for its own origin.
    const check = async (assertion, nonce) => {
      const r = await fetch(`${serve.origin}/_vy/id/check`, { method: 'POST', body: new Uint8Array([1, ...nonce, ...assertion]) });
      return { status: r.status, body: new Uint8Array(await r.arrayBuffer()) };
    };
    const nonce = async () => new Uint8Array(await (await fetch(`${serve.origin}/_vy/id/nonce`, { method: 'POST', body: Uint8Array.of(1) })).arrayBuffer()).slice(1, 89);
    let n = await nonce();
    const made = await id.assert(n);
    assert(made.status === 0, `no assertion: ${made.status}`);
    let c = await check(made.bytes, n);
    assert(c.status === 200 && new TextDecoder().decode(c.body.subarray(19, 19 + c.body[18])) === 'ada',
      `check: ${c.status} ${new TextDecoder().decode(c.body)}`);
    // The same key and certificate for another site's origin: nobody here.
    n = await nonce();
    const rec = await id.record();
    const elsewhere = assertionOf(rec.cert, new Uint8Array(await crypto.subtle.sign('Ed25519', rec.priv,
      await assertionMessage('vy://spel.example', n, rec.cert))));
    c = await check(elsewhere, n);
    assert(c.status === 403, `another origin: ${c.status}`);
    // Renewed: a new certificate for the same key, and it holds.
    assert(await id.renew() === 'paired', 'not renewed');
    // Ended: the browser forgets its key, and what it had is nobody's.
    const kept = await id.record();
    await id.end();
    assert(await id.record() === null, 'the key is kept after the end');
    n = await nonce();
    const late = assertionOf(kept.cert, new Uint8Array(await crypto.subtle.sign('Ed25519', kept.priv,
      await assertionMessage(`vy://${host}`, n, kept.cert))));
    c = await check(late, n);
    assert(c.status === 403, `after the end: ${c.status}`);
    assert((await id.assert(n)).status === E_DENIED, 'an assertion after the end');
    assert(certOf(kept.cert)?.name === 'ada', 'certOf');
  } finally {
    await serve.close();
    site.close();
    rmSync(idDir, { recursive: true, force: true });
  }
});

// Granskning 0146, fynd 6: Koppla in the web view says plainly to open it
// in VyberWeb, at once. Published for its site as the image publishes it
// and opened live as the web view opens it, unpaired: the core makes its
// first two requests for nobody (E_DENIED, SPEC-7.2.6), and the page
// draws the conformance case for that, koppla-800x600@1-webbvisning, to
// the pixel.
test('0146 fynd 6: Koppla in the web view says to open it in VyberWeb (SPEC-7.2.7)', async () => {
  const site = servedSite(['koppla'], [], { origin: 'http://localhost:8080' });
  try {
    const keyFile = new Uint8Array(readFileSync(join(site.dir, 'dev.key.pub')));
    const p = await openPackage(core, new Uint8Array(readFileSync(join(site.dir, 'koppla.vyp'))), keyFile,
      { live: true, site: { origin: 'http://localhost:8080', page: 'koppla' } });
    assert(p.package.net === true && p.package.id === 'off', `koppla: net ${p.package.net}, id ${p.package.id}`);
    p.init(800, 600, 1);
    for (let i = 0; i < 4 && p.wantsFrame(); i++) p.frame();
    assert((p.host()?.fetches ?? []).length === 0, 'a request of koppla was handed out');
    const diff = differing(p.render(800, 600, 1), golden('koppla-800x600@1-webbvisning'));
    assert(diff === 0, `${diff} pixels differ from koppla-800x600@1-webbvisning`);
  } finally {
    site.close();
  }
});

// Granskning 0133, fynd 1 (SPEC-5.2.11): a live page's `random` is the
// client's ChaCha20 keyed from the browser's CSPRNG for each page, so two
// visits draw different bytes; a headless run keeps the seeded generator,
// and draws the same bytes every time, so the golden images hold.
test('0133 fynd 1: a live page draws from the browser\'s CSPRNG, a headless one from the seed', async () => {
  const wasm = randomPage();
  const draw = async (options) => {
    const p = await openPage(core, wasm, { memoryMax: 2, ...options });
    p.init(256, 80, 1);
    p.frame();
    return randomBars(p.render(256, 80, 1), 256);
  };
  const [a, b] = [await draw({ live: true }), await draw({ live: true })];
  const [h1, h2] = [await draw({}), await draw({})];
  assert(a !== b, `two live visits drew the same bytes: ${a}`);
  assert(a !== h1 && b !== h1, `a live visit drew the seeded bytes ${h1}`);
  assert(h1 === h2, `two headless runs drew ${h1} and ${h2}`);
  console.log(`    live ${a} and ${b}; headless ${h1} both times`);
  // The key is the browser's: without its CSPRNG no page is shown live.
  const saved = Object.getOwnPropertyDescriptor(globalThis, 'crypto');
  Object.defineProperty(globalThis, 'crypto', { value: undefined, configurable: true });
  try {
    const e = await openPage(core, wasm, { memoryMax: 2, live: true }).then(() => null, (err) => err);
    assert(e && /CSPRNG/.test(e.message), `a live page opened without a CSPRNG: ${e?.message}`);
  } finally {
    Object.defineProperty(globalThis, 'crypto', saved);
  }
});

// Granskning 0133, fynd 2 (SPEC-5.1.5): a hidden tab's page is told as the
// client tells it, on the browser's clock: vy_suspend, then VISIBILITY 0;
// shown again, VISIBILITY 1.
test('0133 fynd 2: hidden, the page gets vy_suspend before VISIBILITY 0, on the browser\'s clock', async () => {
  const { page: p, send } = await eventProbe();
  send((q) => q.key({ code: 'KeyA', down: true }));
  p.visibility(false, 5000);
  assert(p.info().clock_ms === 5000, `hidden, the clock is ${p.info().clock_ms}, not the browser's 5000`);
  assert(!p.wantsFrame(), 'a hidden page is given frames');
  const shown = p.visibility(true, 6000);
  assert(shown && p.info().clock_ms === 6000, `shown: wants a frame ${shown}, clock ${p.info().clock_ms}`);
  // The page draws when it is shown: its last event VISIBILITY 1, and
  // vy_suspend saw the key (kind 5) as the last event before it, so it
  // came before VISIBILITY 0 (which would have made it 130).
  const [, [a, kind, , , suspended]] = send(() => null);
  assert(kind === 30 && a === 1, `shown, the page's last event is ${kind} a ${a}, not VISIBILITY 1`);
  assert(suspended === 105, `vy_suspend came after the event of kind ${suspended - 100}`);
});

// Granskning 0133, fynd 3: the client's own shortcuts and F6 are the
// browser's here, as they are the client's there: the page gets neither
// the press nor its release. Everything else still reaches it, AltGr too.
test('0133 fynd 3: the client\'s shortcuts and F6 reach no page, and their releases neither', async () => {
  const { send } = await eventProbe();
  const kept = [
    ['F6', {}], ['F5', {}], ['F11', {}], ['F12', { shiftKey: true }],
    ['KeyL', { ctrlKey: true }], ['KeyL', { metaKey: true }], ['KeyT', { ctrlKey: true }],
    ['KeyW', { metaKey: true }], ['KeyF', { ctrlKey: true }], ['Tab', { ctrlKey: true }],
    ['KeyM', { ctrlKey: true }], ['Equal', { ctrlKey: true }], ['Minus', { metaKey: true }],
    ['Digit0', { ctrlKey: true }], ['NumpadAdd', { ctrlKey: true }], ['ArrowLeft', { altKey: true }],
    ['ArrowRight', { altKey: true }],
  ];
  const [, before] = send((p) => p.key({ code: 'KeyQ', down: true }));
  for (const [code, m] of kept) {
    const [down, afterDown] = send((p) => p.key({ code, down: true, ...m }));
    // The release comes without the modifier, as when Ctrl goes up first.
    const [up, afterUp] = send((p) => p.key({ code, down: false }));
    assert(down === null && up === null, `${code} ${JSON.stringify(m)}: ${down} ${up}`);
    assert(JSON.stringify(afterDown) === JSON.stringify(before) && JSON.stringify(afterUp) === JSON.stringify(before),
      `${code} ${JSON.stringify(m)} reached the page: ${afterUp}`);
  }
  for (const [code, m, hid] of [
    ['KeyL', {}, 0x0f], ['F7', {}, 0x40], ['KeyL', { ctrlKey: true, altKey: true }, 0x0f],
    ['ArrowLeft', {}, 0x50], ['KeyW', { shiftKey: true }, 0x1a],
  ]) {
    const [r, [a, kind]] = send((p) => p.key({ code, down: true, ...m }));
    assert(r !== null && a === hid && kind === 5, `${code} ${JSON.stringify(m)}: ${a} kind ${kind}`);
    send((p) => p.key({ code, down: false }));
  }
});

// --- run ------------------------------------------------------------------------

// W3 (granskning 0143): the glue's readPixels puts what WebGL read into the
// core's memory wherever the core asks, aligned for the pixels' type or not,
// and the imports it gives are exactly the core's 76.
test('W3: readPixels lands in the core\'s memory at any pointer, and the webgl imports are the core\'s', async () => {
  const { webglImports } = await import('../web/vy-webb-gl.mjs');
  const FLOAT = 0x1406;
  const UNSIGNED_BYTE = 0x1401;
  const RGBA = 0x1908;
  const memory = new ArrayBuffer(256);
  const fake = {
    readPixels(x, y, w, h, format, type, into) {
      assert(into instanceof (type === FLOAT ? Float32Array : Uint8Array), `readPixels got a ${into.constructor.name}`);
      for (let i = 0; i < into.length; i++) into[i] = i + 1.5;
    },
  };
  const gl = webglImports({ gl: fake }, () => memory);
  for (const ptr of [16, 17, 18, 19]) {
    new Uint8Array(memory).fill(0);
    gl.read_pixels(0, 0, 1, 1, RGBA, FLOAT, ptr, 16);
    const got = [...new Float32Array(new Uint8Array(memory, ptr, 16).slice().buffer)];
    assert(got.join() === '1.5,2.5,3.5,4.5', `floats at ${ptr}: ${got.join()}`);
    assert(new Uint8Array(memory)[ptr - 1] === 0 && new Uint8Array(memory)[ptr + 16] === 0, `bytes beside ${ptr} were written`);
  }
  gl.read_pixels(0, 0, 1, 1, RGBA, UNSIGNED_BYTE, 33, 4);
  assert([...new Uint8Array(memory, 33, 4)].join() === '1,2,3,4', 'bytes at 33');
  const names = WebAssembly.Module.imports(core)
    .filter((i) => i.module === 'webgl').map((i) => i.name).sort();
  const given = Object.keys(gl).sort();
  assert(names.length === 78 && names.join() === given.join(), `the core imports ${names.length}, the glue gives ${given.length}`);
});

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
