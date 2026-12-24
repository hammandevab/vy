// The web view's Worker (W1 punkt 7, docs/reviews/hotanalys-webbvisning.md):
// the core and the page run here, never on the tab's main thread. The main
// thread (vy-webb.mjs, openWorkerPage) sends each call as a message and
// waits for the answer with a clock; when the answer does not come in
// time, it ends this Worker. Nothing here decides anything the core does
// not: a call is one method of openPage's page, by name, from a fixed list.
// It runs the same in a browser and in Node (worker_threads).

import { keeper, keptStore, openPage, openPackage, OverBudget } from './vy-webb.mjs';

/** The page's methods the main thread may call. */
const METHODS = new Set([
  'init', 'frame', 'event', 'wantsFrame', 'displayList', 'styles', 'render', 'renderOnly', 'info',
  'key', 'pointer', 'wheel', 'resize', 'tick', 'wake', 'visibility', 'gpu', 'gpuInfo',
  'lock', 'delta', 'audible', 'mute', 'mix', 'skip', 'fetched', 'fetchCap', 'text',
  'signed', 'identity', 'idGrant',
]);

let send = null;
let page = null;

/** So long after a change the page's storage is kept (SPEC-9.5.4). */
const KEEP_AFTER_MS = 1000;
/** So long the browser has to say what it kept, before the page starts without. */
const KEPT_WITHIN_MS = 2000;

// What the page keeps in the browser (SPEC-7.2.8): this Worker does it,
// for a page that was given `storage`.
let keeping = null;
let kept = 0;
let soon = null;
let saving = Promise.resolve();

/** What the browser kept for the page to start with, or null: it keeps nothing here. */
async function whatWasKept() {
  try {
    keeping = keeper(keptStore());
    let clock = null;
    const late = new Promise((_, fail) => {
      clock = setTimeout(() => fail(new Error('the browser did not say in time what it kept')), KEPT_WITHIN_MS);
    });
    try {
      return await Promise.race([keeping.load(), late]);
    } finally {
      clearTimeout(clock);
    }
  } catch {
    // No IndexedDB here (Node, or a private window that has none).
    keeping = null;
    return null;
  }
}

/** Writes what the page has changed, after what is being written now. */
function keep() {
  clearTimeout(soon);
  soon = null;
  const revision = page.storageRevision();
  if (revision === kept) return;
  const bytes = page.storage();
  kept = revision;
  saving = saving.then(() => keeping.save(bytes)).catch((e) => {
    // It is tried again with the page's next change.
    console.warn(`the page's storage was not kept: ${e?.message ?? e}`);
  });
}

/** After a call of the page: what it changed is kept soon, and at once when the tab is hidden. */
function changed(m) {
  if (!keeping || !page.package?.storage) return;
  if (m.method === 'visibility' && !m.args[0]) keep();
  else if (soon === null && page.storageRevision() !== kept) soon = setTimeout(keep, KEEP_AFTER_MS);
}

async function handle(m) {
  try {
    if (m.op === 'open' || m.op === 'package') {
      if (page) throw new Error('a page is open already');
      if (m.op === 'open') {
        page = await openPage(m.core, m.wasm, m.options);
      } else {
        const { keeps, ...options } = m.options ?? {};
        const start = keeps ? await whatWasKept() : null;
        if (start) options.kept = start;
        page = await openPackage(m.core, m.bytes, m.keyFile, options);
      }
      send({
        id: m.id,
        ok: true,
        value: { loadMs: page.loadMs, rewrittenBytes: page.rewrittenBytes, package: page.package, scene: page.scene },
      });
      return;
    }
    if (m.op !== 'call' || !METHODS.has(m.method)) throw new Error(`no such call: ${m.op} ${m.method}`);
    if (!page) throw new Error('no page is open');
    const value = page[m.method](...m.args);
    changed(m);
    // Pixels, lists and the mix go back without a copy, a tick's image too.
    const transfer = ArrayBuffer.isView(value) ? [value.buffer]
      : ArrayBuffer.isView(value?.pixels) ? [value.pixels.buffer] : [];
    // What the page asked of the browser in the call (W3): the lock and
    // whether it sounds, with the answer.
    const host = page.host();
    send(host ? { id: m.id, ok: true, value, host } : { id: m.id, ok: true, value }, transfer);
  } catch (e) {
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
