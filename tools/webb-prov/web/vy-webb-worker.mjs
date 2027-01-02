// The web view's Worker (W1 punkt 7, docs/reviews/hotanalys-webbvisning.md):
// the core and the page run here, never on the tab's main thread. The main
// thread (vy-webb.mjs, openWorkerPage) sends each call as a message and
// waits for the answer with a clock; when the answer does not come in
// time, it ends this Worker. Nothing here decides anything the core does
// not: a call is one method of openPage's page, by name, from a fixed list.
// It runs the same in a browser and in Node (worker_threads).

import { decoder, keeper, keepsUp, keptStore, openPage, openPackage, openParts, OverBudget, workerScript } from './vy-webb.mjs';

/** The page's methods the main thread may call. */
const METHODS = new Set([
  'init', 'frame', 'event', 'wantsFrame', 'displayList', 'styles', 'render', 'renderOnly', 'info',
  'key', 'pointer', 'wheel', 'resize', 'tick', 'wake', 'visibility', 'gpu', 'gpuInfo', 'measure', 'ready',
  'lock', 'delta', 'audible', 'mute', 'listening', 'volume', 'mix', 'skip', 'fetched', 'fetchCap', 'text',
  'signed', 'identity', 'idGrant', 'padDrawn', 'tap',
]);

let send = null;
let page = null;
/** The core the page was opened with. */
let core = null;
/** The page being put together from its parts (openParts): its `give`, `all` when they are here, `page`. */
let parts = null;

/** So long the browser has to say what it kept, before the page starts without. */
const KEPT_WITHIN_MS = 2000;
/** So long a page that has stopped waits for its last write. */
const LAST_WRITE_MS = 500;

// What the page keeps in the browser (SPEC-7.2.8): this Worker does it,
// for a page that was given `storage`.
let store = null;
let keeping = null;

/** What the browser kept for the page to start with, or null: it keeps nothing here. */
async function whatWasKept(account) {
  try {
    store = keeper(keptStore(globalThis.indexedDB, account));
    let clock = null;
    const late = new Promise((_, fail) => {
      clock = setTimeout(() => fail(new Error('the browser did not say in time what it kept')), KEPT_WITHIN_MS);
    });
    try {
      return await Promise.race([store.load(), late]);
    } finally {
      clearTimeout(clock);
    }
  } catch {
    // No IndexedDB here (Node, or a private window that has none).
    store = null;
    return null;
  }
}

/** The page has `storage`: what it saves is kept from here on. */
function keepsStorage() {
  if (!store || !page.package?.storage) return;
  keeping = keepsUp({
    revision: page.storageRevision,
    bytes: page.storage,
    save: store.save,
    told: (ok) => send({ id: null, host: { keeps: ok } }),
  });
}

/** What a page that is hidden or has stopped had saved, before the main thread may end this Worker. */
async function lastWrite() {
  try {
    await Promise.race([keeping?.flush(), new Promise((done) => { setTimeout(done, LAST_WRITE_MS); })]);
  } catch {
    // The core itself stopped: there is nothing more to ask it for.
  }
}

/** The options of a page's opening, with what the browser kept for it. */
async function withKept({ keeps, ...options } = {}) {
  // `keeps` is true, or the account whose page it is.
  const start = keeps ? await whatWasKept(keeps === true ? null : keeps) : null;
  if (start) options.kept = start;
  return options;
}

/** What there is to fetch of the page whose manifest `m` has. */
async function partsOf(m) {
  const options = await withKept(m.options);
  return new Promise((listed, refused) => {
    parts = {};
    parts.page = openParts(m.core, m.manifest, (list, give) => new Promise((all) => {
      Object.assign(parts, { give, all });
      listed(list);
    }), m.keyFile, options);
    parts.page.catch(refused);
  });
}

/** Decodes images and nothing else: the Worker of a Worker (decodeBeside). */
let decode = null;

/**
 * A page in 3D decodes all its images in its first picture, a second's work
 * or two: others do that while it makes its models. What is not done when
 * the page draws it is decoded then, as ever.
 */
function decodeBeside() {
  if (!page.scene || typeof Worker !== 'function') return;
  const left = page.undrawn();
  const helpers = Math.min(left.length, Math.max(1, Math.min(3, (navigator.hardwareConcurrency ?? 2) - 2)));
  for (let k = 0; k < helpers; k++) {
    const helper = new Worker(workerScript(new URL('./vy-webb-worker.mjs', import.meta.url)), { type: 'module' });
    const next = () => {
      const one = left.shift();
      if (one) helper.postMessage({ op: 'decode', core, id: one[0], bytes: one[1] }, [one[1].buffer]);
      else helper.terminate();
    };
    helper.onmessage = ({ data }) => {
      if (data.ok && data.value) page.decoded(data.id, data.value);
      next();
    };
    helper.onerror = () => helper.terminate();
    next();
  }
}

async function handle(m) {
  try {
    core ??= m.core;
    if (m.op === 'manifest') {
      if (page || parts) throw new Error('a page is open already');
      send({ id: m.id, ok: true, value: await partsOf(m) });
      return;
    }
    if (m.op === 'part') {
      const give = page?.part ?? parts?.give;
      if (!give) throw new Error('no manifest is open');
      give(m.hash, m.bytes);
      send({ id: m.id, ok: true });
      return;
    }
    if (m.op === 'open' || m.op === 'package' || m.op === 'opened') {
      if (page) throw new Error('a page is open already');
      if (m.op === 'open') {
        page = await openPage(m.core, m.wasm, m.options);
      } else if (m.op === 'package') {
        page = await openPackage(m.core, m.bytes, m.keyFile, await withKept(m.options));
        keepsStorage();
      } else {
        parts.all();
        page = await parts.page;
        keepsStorage();
      }
      send({
        id: m.id,
        ok: true,
        value: { loadMs: page.loadMs, rewrittenBytes: page.rewrittenBytes, package: page.package, scene: page.scene },
      });
      decodeBeside();
      return;
    }
    if (m.op === 'decode') {
      decode ??= await decoder(core);
      const value = decode(m.bytes);
      send({ id: m.id, ok: true, value }, value ? [value.buffer] : []);
      return;
    }
    if (m.op === 'keep') {
      await lastWrite();
      send({ id: m.id, ok: true });
      return;
    }
    if (m.op !== 'call' || !METHODS.has(m.method)) throw new Error(`no such call: ${m.op} ${m.method}`);
    if (!page) throw new Error('no page is open');
    const made = page[m.method](...m.args);
    // ready() alone is waited for, and the page is told of keys meanwhile.
    const value = made instanceof Promise ? await made : made;
    if (m.method === 'visibility' && !m.args[0]) lastWrite();
    else keeping?.changed();
    // Pixels, lists and the mix go back without a copy, a tick's image too.
    const transfer = ArrayBuffer.isView(value) ? [value.buffer]
      : ArrayBuffer.isView(value?.pixels) ? [value.pixels.buffer] : [];
    // What the page asked of the browser in the call (W3): the lock and
    // whether it sounds, with the answer.
    const host = page.host();
    send(host ? { id: m.id, ok: true, value, host } : { id: m.id, ok: true, value }, transfer);
  } catch (e) {
    if (m.op === 'call') await lastWrite();
    send({ id: m.id, ok: false, overBudget: e instanceof OverBudget, message: e.message });
  }
}

if (typeof WorkerGlobalScope !== 'undefined') {
  send = (message, transfer = []) => self.postMessage(message, transfer);
  self.onmessage = (event) => handle(event.data);
} else {
  const { parentPort } = await import('node:worker_threads');
  send = (message, transfer = []) => parentPort.postMessage(message, transfer);
  parentPort.on('message', handle);
}
