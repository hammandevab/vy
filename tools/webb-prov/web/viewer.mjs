// The web view (W2, docs/webb/W2.md): one of the site's own pages, shown
// in the browser from the address /webb/<page>. vy-serve serves this file
// with the HTML around it, only for the pages the web view can run; the
// page and the core run in a Worker (vy-webb.mjs, openWorkerParts), and
// this thread passes the keyboard, the pointer and the window to it and
// puts what comes back on the canvas. A page that draws with the 3D layer
// (W3, docs/webb/W3.md) has the canvas moved to the Worker, where the core
// draws it with WebGL 2; nothing comes back to put on it.
//
// The mouse lock and sound (W3, steps 2 and 3; SPEC-7.2.4, SPEC-7.2.5):
// the core keeps the client's rules for the page, and this thread does
// what the window's process does. It asks the browser for its Pointer Lock
// only after its own checks (SPEC-E.2.7), and says on the row above the
// canvas, where the page cannot draw, that Escape lets go. It plays the
// core's mix with Web Audio, started at the first press in the canvas,
// heard only while the tab is shown and the document has the focus, and
// the row says when the page sounds, with a button that silences it.
//
// The page's name comes from this document's own address and nowhere
// else: there is no parameter, and the package and the key file are
// fetched from this origin only, without following a redirect
// (docs/reviews/hotanalys-webbvisning.md, "W2: vad sajten serverar").
// Every page runs in the web view's mode (SPEC-7.2.3): no capability is
// granted but `net` to its own rooms on this origin, to a signed page, and
// `ime` (W4, stage B, docs/webb/W4.md) and `storage`, which the page's
// Worker keeps in the browser (SPEC-7.2.8), and this thread makes its requests
// (pageFetch). On a site that is its own ID service and says so in this
// page (`<meta name="vy-id">`), a page that asks for `identity` may know
// who the user is once this browser is paired with the user's account
// from VyberWeb (W4, step C, SPEC-7.2.7): this thread keeps the browser's
// web key (webId), asks the user in the row, and signs; no password and
// no identity key are ever here.

import {
  openWorkerParts, readCapped, physical, Stopped, OverBudget,
  MAX_MANIFEST_BYTES, MAX_KEY_FILE_BYTES, MIX_RATE, lockRules, audioGesture, audioOut,
  textOf, pageFetch, modeText, webId, idbStore, idRules, E_DENIED, CODE_MS, PAIR_POLL_MS, YES_AFTER_MS,
} from './vy-webb.mjs';

/** The media type of a page's bare manifest (SPEC-7.2.1). */
const MEDIA_MANIFEST = 'application/vy-manifest+cbor';
/** A part of the page that has not sent a byte for so long is asked for again. */
const PART_STALLS_MS = 15000;
/** Where the web view lives on the site. */
const PREFIX = '/webb/';
/**
 * The most physical pixels the canvas is drawn at: past it the page is
 * told a smaller scale (never below 1, never above the screen's) and the
 * browser stretches the canvas. vy-render draws every pixel on one thread
 * here, and Hopp redraws the whole window each frame.
 */
const MAX_PIXELS = 1_600_000;
/** How long a page rests after its forced vy_suspend (SPEC-11.3.10). */
const REST_MS = 250;
/** How often the mix is fed while something sounds, in ms. */
const PUMP_MS = 20;
/** The mark of a page that sounds stays this long after its last sound (SPEC-11.3.6). */
const MARK_HOLD_MS = 1500;

const canvas = document.getElementById('vy');
const status = document.getElementById('vy-status');

/** Say `text` on the row above the canvas; `state` for the stylesheet and the tests. */
// Shown again from the browser's back/forward cache: its Worker ended when
// it was put aside (vy-webb.mjs), so the page is loaded anew.
window.addEventListener('pageshow', (e) => {
  if (e.persisted) location.reload();
});

function say(text, state) {
  status.textContent = text;
  document.body.dataset.state = state;
}

/** The page's name: what follows /webb/ in this document's path, as served. */
function pageName() {
  const path = location.pathname;
  if (!path.startsWith(PREFIX)) return null;
  const rest = path.slice(PREFIX.length);
  // vy-serve refuses empty segments, so `//` never reaches here; the
  // check keeps the fetch below on this origin whatever it is given.
  if (rest === '' || rest.startsWith('/') || rest.includes('\\')) return null;
  return rest;
}

/** `path` on this origin, or an error. */
function here(path) {
  const url = new URL(path, location.origin);
  if (url.origin !== location.origin) throw new Error(`${path} is not on this site`);
  return url;
}

/** GET `path` on this origin, following no redirect; the body up to `cap` + 1 bytes. */
async function fetchHere(path, cap, accept) {
  const r = await fetch(here(path), {
    headers: accept ? { Accept: accept } : {},
    credentials: 'omit',
    redirect: 'error',
    cache: 'no-cache',
  });
  if (r.status !== 200) throw new Error(`${path}: status ${r.status}`);
  return readCapped(r, cap);
}

/**
 * A part of the page (`{hash, size}`), by its hash: from the browser's own
 * cache when it has been here before, for the server says it never changes
 * (SPEC-7.3.1), and past it when `again`. `came` is told of its bytes.
 */
async function fetchPart(part, again, came) {
  const stop = new AbortController();
  let clock = null;
  const waits = () => {
    clearTimeout(clock);
    clock = setTimeout(() => stop.abort(new Error('nätet svarar inte')), PART_STALLS_MS);
  };
  try {
    waits();
    const r = await fetch(here(`/_vy/${part.hash}`), {
      credentials: 'omit', redirect: 'error', cache: again ? 'reload' : 'default', signal: stop.signal,
    });
    if (r.status !== 200) {
      const e = new Error(`/_vy/${part.hash.slice(0, 8)}: status ${r.status}`);
      e.gone = r.status === 404;
      throw e;
    }
    return await readCapped(r, part.size, (n) => { waits(); came(n); });
  } finally {
    clearTimeout(clock);
  }
}

/**
 * What fetchParts needs of this browser. The row says how much of the page
 * is here while the parts it starts with come; `gone` is called for a part
 * the site no longer has, for it has another version of the page.
 */
function fetching(gone) {
  let all = 0;
  let here = 0;
  const mb = (n) => (n / 1e6).toFixed(all < 10e6 ? 1 : 0).replace('.', ',');
  return {
    told: (parts) => { all = parts.reduce((n, p) => n + p.size, 0); },
    get: async (part, again) => {
      let came = 0;
      try {
        return await fetchPart(part, again, (n) => {
          came += n;
          here += n;
          if (all > 1e6 && document.body.dataset.state === 'fetching') say(`Laddar … ${mb(Math.min(here, all))} av ${mb(all)} MB`, 'fetching');
        });
      } catch (e) {
        here -= came;
        if (e.gone) gone();
        throw e;
      }
    },
    wait: (ms) => new Promise((done) => { setTimeout(done, ms); }),
  };
}

/** The core: vy-webb.wasm beside this file, compiled. */
async function compileCore() {
  const url = new URL('./vy-webb.wasm', import.meta.url);
  if (url.origin !== location.origin) throw new Error('the core is not on this site');
  const r = await fetch(url, { credentials: 'omit', redirect: 'error' });
  if (r.status !== 200) throw new Error(`the core: status ${r.status}`);
  return WebAssembly.compileStreaming(r);
}

/** The canvas's size in logical pixels and the scale it is drawn at. */
function measure() {
  const w = Math.max(1, Math.floor(canvas.clientWidth));
  const h = Math.max(1, Math.floor(canvas.clientHeight));
  const dpr = devicePixelRatio || 1;
  const fit = Math.sqrt(MAX_PIXELS / (w * h));
  const scale = Math.min(dpr, Math.max(1, Math.floor(fit * 4) / 4));
  const [pw, ph] = physical(w, h, scale);
  return { w, h, scale, pw, ph };
}

/**
 * Function keys and chords with Ctrl, Alt or Meta stay the browser's too.
 * With `lock` (the mouse is locked, or a Ctrl key is held since it was
 * let go) a chord with Ctrl alone is the page's, as the core gives it
 * (SPEC-F.3.1, SPEC-11.3.7), but Ctrl+M, which silences the page; the
 * browser never lets a page have some of them (Ctrl+W, Ctrl+T, Ctrl+N).
 */
function browsers(e, lock = false) {
  if (/^F\d+$/.test(e.code) || e.metaKey) return true;
  if (lock && e.ctrlKey && !e.altKey) return e.code === 'KeyM';
  return e.ctrlKey || e.altKey;
}

async function main() {
  // The script runs: the server's "loading" (and the line the stylesheet
  // shows if it stays) gives way.
  document.body.dataset.state = 'starting';
  // The way out, as this computer says it: Cmd+L on a Mac.
  const exit = document.getElementById('vy-exit');
  const mac = /Mac|iPhone|iPad/.test(navigator.userAgentData?.platform ?? navigator.platform ?? '');
  if (exit) exit.textContent = `F6 eller ${mac ? 'Cmd+L' : 'Ctrl+L'} tar dig ut ur sidan`;
  const name = pageName();
  if (name === null) {
    say('Ingen sida i adressen.', 'failed');
    return;
  }
  say('Laddar …', 'fetching');
  // W4, step C: the site pairs browsers when its page says so, for this
  // very host; then what this browser can give a page of `identity`: 1
  // when it is paired (the user is asked first), 2 when the user said yes
  // here before, 0 otherwise.
  const idHost = document.querySelector('meta[name="vy-id"]')?.content ?? null;
  const id = idHost !== null && idHost === location.host && globalThis.crypto?.subtle
    && typeof indexedDB !== 'undefined'
    ? webId({ origin: location.origin, host: idHost, store: idbStore() })
    : null;
  let offer = 0;
  if (id) {
    try {
      const kept = await id.record();
      if (kept?.cert) {
        const state = await id.renew();
        if (state === 'paired' || state === 'net') offer = kept.yes ? 2 : 1;
      }
    } catch {
      // No IndexedDB here (a private window may have none): a guest.
      offer = 0;
    }
  }
  let page;
  // What the page asks of the browser (the lock, sound, its requests):
  // what it asks before this thread is ready for it (a request in its
  // vy_init, say) waits, and is taken when it is.
  const early = [];
  let hostSaid = (h) => early.push(h);
  // The site no longer has a part of this page: it has published another.
  let replaced = () => {};
  try {
    const [core, manifest, keys] = await Promise.all([
      compileCore(),
      fetchHere(`/${name}`, MAX_MANIFEST_BYTES, MEDIA_MANIFEST),
      // The site's key file, or none: the core says what that means.
      fetchHere('/.well-known/vy-key', MAX_KEY_FILE_BYTES).catch(() => null),
    ]);
    page = await openWorkerParts(core, manifest, keys, fetching(() => replaced()), {
      live: true, onHost: (h) => hostSaid(h), site: { origin: location.origin, page: name }, id: offer, keeps: true,
    });
  } catch (e) {
    say(`Webbvisningen kan inte öppna sidan: ${e.message.replace(/^refused: /, '')}`, 'failed');
    return;
  }
  // What loading the page took in the Worker, for the tests (W4):
  // the core's check and rewrite, the browser's compiling, instantiating.
  const load = page.loadMs ?? {};
  canvas.dataset.loadMs = ['rewrite', 'compile', 'instantiate'].map((k) => (load[k] ?? 0).toFixed(0)).join(',');
  const t0 = performance.now();
  const clock = () => performance.now() - t0;
  let size = measure();
  // W3: the 3D layer is drawn by the GPU, in the Worker, or not at all.
  const gpu = page.scene === true;
  if (gpu) {
    canvas.width = size.pw;
    canvas.height = size.ph;
    try {
      if (typeof canvas.transferControlToOffscreen !== 'function') {
        throw new Error('this browser cannot draw a canvas in a Worker');
      }
      canvas.dataset.gpu = await page.gpu(canvas.transferControlToOffscreen());
    } catch (e) {
      page.close();
      say(`Sidan ritar i 3D och behöver WebGL 2, som webbläsaren inte gav här (${e.message}). Öppna den i VyberWeb.`, 'failed');
      return;
    }
  }
  let stopped = false;
  const stop = (e) => {
    if (stopped) return;
    stopped = true;
    page.close();
    // A page that has stopped holds no lock and plays nothing (SPEC-E.2.4, SPEC-F.2.6).
    if (document.pointerLockElement === canvas) document.exitPointerLock();
    silenceAll();
    const why = e instanceof Stopped ? 'den svarade inte i tid och stoppades'
      : e instanceof OverBudget ? 'den gick över sin tid och stoppades'
        : `den stoppades: ${e.message}`;
    say(`Sidan körs inte längre: ${why}.`, 'stopped');
  };
  // Every call goes to the Worker in order; one that fails stops the page.
  const send = (p) => p.catch(stop);
  // Set with the sound below; until then there is nothing to silence.
  let silenceAll = () => {};

  try {
    const init0 = performance.now();
    await page.init(size.w, size.h, size.scale);
    canvas.dataset.initMs = (performance.now() - init0).toFixed(0);
  } catch (e) {
    stop(e);
    return;
  }
  // The web view's mode (SPEC-7.2.3), and what the page has in it.
  let running = modeText(page.package ?? {});
  say(running, 'running');
  // Why the web view cannot confirm the page's key, as VyberWeb's address
  // field says why it restricts a page (SPEC-7.4.3).
  if (page.package?.reason) status.title = `Webbvisningen: ${page.package.reason}`;
  // The most bytes of an answer the page may be given (SPEC-5.2.7).
  const fetchCap = page.package?.net ? await page.fetchCap() : 0;
  if (!gpu) {
    canvas.width = size.pw;
    canvas.height = size.ph;
  }
  const ctx = gpu ? null : canvas.getContext('2d');
  let frames = 0;
  /** What the row says while the mouse is not locked. */
  let rowText = running;
  /** The checks before the user is asked who they are (W4, step C). */
  const idr = idRules();
  /** What the drawing of the last frames took in the Worker (W3), at most DRAWS. */
  const draws = [];
  /** What the page's last frames took in the core (W4), at most DRAWS. */
  const frameTimes = [];
  const DRAWS = 30;

  // ---- frames: one tick in flight at a time ----------------------------------
  let busy = false;
  let resting = false;
  const loop = async () => {
    if (stopped) return;
    requestAnimationFrame(loop);
    if (busy || resting) return;
    busy = true;
    try {
      const now = measure();
      if (now.w !== size.w || now.h !== size.h || now.scale !== size.scale) {
        size = now;
        await page.resize(size.w, size.h, size.scale);
        // The Worker sizes a canvas it draws (W3).
        if (!gpu) {
          canvas.width = size.pw;
          canvas.height = size.ph;
        }
      }
      const { pw, ph } = size;
      const r = await page.tick(clock(), pw, ph, size.scale);
      if (r?.resting) {
        resting = true;
        setTimeout(() => {
          resting = false;
          send(page.wake(clock()));
        }, REST_MS);
      } else if (r) {
        if (r.rect && !gpu && canvas.width === pw && canvas.height === ph) {
          const [x, y, w, h] = r.rect;
          ctx.putImageData(new ImageData(r.pixels, w, h), x, y);
        }
        frames++;
        canvas.dataset.frames = String(frames);
        canvas.dataset.frameLastMs = r.frameMs.toFixed(1);
        frameTimes.push(r.frameMs);
        if (frameTimes.length > DRAWS) frameTimes.shift();
        const middle = [...frameTimes].sort((a, b) => a - b);
        canvas.dataset.frameMs = middle[middle.length >> 1].toFixed(1);
        // W3: what the drawing takes in the Worker.
        if (r.gpu) {
          // The middle of the last frames' times, which one slow frame
          // does not move.
          draws.push(r.drawMs);
          if (draws.length > DRAWS) draws.shift();
          const sorted = [...draws].sort((a, b) => a - b);
          canvas.dataset.drawMs = sorted[sorted.length >> 1].toFixed(1);
          canvas.dataset.drawnBy = r.byGpu ? 'gpu' : 'cpu';
        }
        if (r.noLayer) {
          rowText = 'Webbvisningens läge. Grafikkortet här ritar inte 3D-lagret, så sidan ritas utan det. VyberWeb kan.';
          if (!rules.held()) say(rowText, 'running');
          status.title = `3D-lagret: ${r.noLayer}`;
        }
      }
    } catch (e) {
      stop(e);
    } finally {
      busy = false;
    }
  };
  requestAnimationFrame(loop);

  // What the page started without comes while it runs (SPEC-7.3.3). It is
  // asked for until it is here; the page is told nothing but that it is
  // not (SPEC-M.4.4), and the user when it will not come.
  replaced = () => {
    if (stopped) return;
    rowText = 'Sidan har fått en ny version på sajten. Ladda om för att hämta resten.';
    if (!rules.held()) say(rowText, 'running');
  };
  send(page.fetchRest());

  // ---- the keyboard --------------------------------------------------------
  const held = new Set();
  const ctrlDown = () => held.has('ControlLeft') || held.has('ControlRight');
  const key = (e, down) => {
    if (stopped || e.isComposing) return;
    // Escape under the lock is the user's way out, and its repeats and its
    // release are held from the page until a new Escape (SPEC-E.2.4), as
    // vy-shell holds them (lockRules in vy-webb.mjs).
    const what = rules.key(e.code, down, e.repeat);
    if (what !== 'page') {
      e.preventDefault();
      if (what === 'release' && document.pointerLockElement === canvas) document.exitPointerLock();
      return;
    }
    // Under the lock, and with a Ctrl held since it was let go, a chord
    // with Ctrl is the page's (SPEC-F.3.1, SPEC-11.3.7), as the core says.
    const underLock = rules.underLock();
    // Tab is the host's focus (SPEC-10.3.1); a key the page is given is
    // not the browser's too, but its own keys and chords are. Of those,
    // the core gives the page none of the client's own shortcuts and F6
    // (F6, Ctrl+L and Cmd+L are the way out of the canvas, F12 the
    // browser's tools), as the client keeps its shortcuts.
    const pages = !browsers(e, underLock);
    if (e.code === 'Tab' || pages) e.preventDefault();
    // Ctrl+M silences the page and lets it sound again (SPEC-F.2.8), as
    // in the client, with the lock or without: the core does not give it.
    // With Shift it says how the user listens (SPEC-11.3.15).
    if (down && !e.repeat && e.code === 'KeyM' && e.ctrlKey && !e.altKey && !e.metaKey) {
      e.preventDefault();
      if (e.shiftKey) setListening(listening + 1);
      else setMuted(!muted);
    }
    // A press, for the lock (SPEC-E.2.1); and a gesture the browser lets
    // sound start in, which Escape is not (audioGesture).
    if (down && !e.repeat && pages) {
      rules.pressed(clock());
      idr.pressed(clock());
    }
    if (down && pages && audioGesture('keydown', e)) audio.gesture();
    if (down) held.add(e.code);
    else held.delete(e.code);
    rules.ctrl(ctrlDown());
    send(page.key({
      code: e.code, down, repeat: e.repeat, ms: clock(),
      shiftKey: e.shiftKey, ctrlKey: e.ctrlKey, altKey: e.altKey, metaKey: e.metaKey,
    }));
    // The text the key gives, after it, for a page with `ime` (SPEC-7.2.6):
    // one character, never a paste or a composition (textOf).
    const text = down && pages && page.package?.ime ? textOf(e) : null;
    if (text !== null) send(page.text(text, clock()));
  };
  canvas.addEventListener('keydown', (e) => key(e, true));
  canvas.addEventListener('keyup', (e) => key(e, false));
  // Keys held when the canvas loses the keyboard are let go for the page
  // (SPEC-5.2.6), as the client does when its window loses the focus, and
  // a Ctrl held from the lock with them, as the core forgets it.
  const letGo = () => {
    for (const code of held) send(page.key({ code, down: false, ms: clock() }));
    held.clear();
    rules.blurred();
  };
  canvas.addEventListener('blur', letGo);

  // ---- the mouse lock (W3, step 2; SPEC-7.2.4) ----------------------------------
  // The core has the client's rules for the page (SPEC-E.2.1 to E.2.6): it
  // says when the page asks for the lock or lets go (page.host()), and
  // gives the page only what answers what it knows. This thread does what
  // the window's process does (lockRules in vy-webb.mjs, SPEC-E.2.7): it
  // asks the browser only after a press it gave the page within 1 s and
  // after the last release by the user or the browser, while the tab is
  // shown and the document has the focus.
  const rules = lockRules();
  /** The viewer let go of the lock for the page: the browser's release that follows is no news. */
  let ours = false;
  /** The request is answered by its promise, not by pointerlockerror. */
  let byPromise = false;
  const shownWithFocus = () => document.visibilityState === 'visible' && document.hasFocus();
  const lockRow = () => {
    say(rules.held() ? 'Musen är låst. Escape släpper den.' : rowText, 'running');
    document.body.dataset.lock = rules.held() ? 'held' : '';
  };
  const refuse = (why) => {
    rules.refused();
    canvas.dataset.lockRefused = String(why);
    send(page.lock(false, why, clock()));
  };
  /**
   * Ask the browser: with unadjustedMovement, the mouse's own movement
   * without the system's acceleration as the window has it (SPEC-11.3.5),
   * where the browser has that, and the browser's movement where it says
   * it has not (NotSupportedError).
   */
  const request = () => {
    const once = (raw) => canvas.requestPointerLock(raw ? { unadjustedMovement: true } : undefined);
    const r = once(true);
    byPromise = typeof r?.then === 'function';
    if (!byPromise) return;
    r.then(() => { canvas.dataset.lockRaw = '1'; }, (e) => {
      if (e?.name !== 'NotSupportedError') {
        refuse(3);
        return;
      }
      const again = once(false);
      if (typeof again?.then !== 'function') {
        byPromise = false;
        return;
      }
      again.then(() => { canvas.dataset.lockRaw = '0'; }, () => refuse(3));
    });
  };
  const askLock = () => {
    const answer = rules.ask(clock(), {
      supported: typeof canvas.requestPointerLock === 'function',
      visible: document.visibilityState === 'visible',
      focused: document.hasFocus(),
      // No lock while the row asks the user something (SPEC-11.3.8).
      asking: idr.asking(),
    });
    if (answer !== 'ask') {
      refuse(answer);
      return;
    }
    try {
      request();
    } catch {
      refuse(3);
    }
  };
  const letGoOfLock = () => {
    rules.letGo();
    if (document.pointerLockElement === canvas) {
      ours = true;
      document.exitPointerLock();
    }
  };
  document.addEventListener('pointerlockchange', () => {
    if (stopped) return;
    if (document.pointerLockElement === canvas) {
      const got = rules.granted({ asking: idr.asking() });
      if (got === 'refuse') {
        // Given while the row asks the user something: let go at once, and
        // the page is refused (SPEC-11.3.8).
        document.exitPointerLock();
        canvas.dataset.lockRefused = '3';
        send(page.lock(false, 3, clock()));
        return;
      }
      if (got !== 'keep') {
        // A lock the page no longer asks for.
        ours = true;
        document.exitPointerLock();
        return;
      }
      delta.x = 0;
      delta.y = 0;
      lockRow();
      send(page.lock(true, 0, clock()));
      return;
    }
    if (!rules.held()) return;
    const wasOurs = ours;
    ours = false;
    // The user's Escape, or the browser taking the mouse back: a new lock
    // needs a new press, and an Escape held now is not the page's
    // (SPEC-E.2.4).
    rules.released(wasOurs, ctrlDown());
    lockRow();
    if (!wasOurs) send(page.lock(false, shownWithFocus() ? 1 : 2, clock()));
  });
  document.addEventListener('pointerlockerror', () => {
    // A browser whose request has no promise says it here.
    if (!stopped && !byPromise) refuse(3);
  });
  // Leaving the page while the mouse is locked, or while a Ctrl held since
  // it was let go is down, is asked about first: the browser's question
  // stands in for the client's second Ctrl+W (SPEC-11.3.7), so that a
  // player who ducks with Ctrl and steps with W closes no tab. Without the
  // lock nothing is asked.
  // What the page has saved is written before the browser leaves it.
  window.addEventListener('beforeunload', (e) => {
    if (!stopped && page.package?.storage) page.keep().catch(() => {});
    if (stopped || !rules.underLock()) return;
    e.preventDefault();
    e.returnValue = '';
  });
  // The locked mouse's movement, summed while the one before it is on its
  // way: none is lost, and the core sums it until the next frame
  // (SPEC-E.2.3).
  const delta = { x: 0, y: 0, sending: false, last: null };
  const sendDelta = () => {
    if (delta.sending || stopped || (delta.x === 0 && delta.y === 0)) return;
    const e = { ...delta.last, dx: delta.x, dy: delta.y, ms: clock() };
    delta.x = 0;
    delta.y = 0;
    delta.sending = true;
    page.delta(e).catch(stop).finally(() => {
      delta.sending = false;
      sendDelta();
    });
  };

  // ---- who the user is (W4, step C; SPEC-7.2.7) ------------------------------
  // The page asks for an assertion (SPEC-G.2.2); this thread does what the
  // window's process does (SPEC-G.2.5): with the user's yes for the site
  // kept, it signs with the web key at once; otherwise it asks in the row,
  // only right after a press it gave the page, with the tab shown, the
  // document focused and no other question standing (idRules), after it
  // has let go of the mouse lock for the page with b = 2, and counts a yes
  // only once the question has stood 0.7 s (SPEC-11.3.8).
  let grant = page.package?.id === 'on' ? 2 : page.package?.id === 'ask' ? 1 : 0;
  const idBox = document.createElement('span');
  idBox.id = 'vy-id';
  document.getElementById('vy-exit')?.before(idBox);
  const button = (text, onClick) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = text;
    b.addEventListener('click', onClick);
    return b;
  };
  /** The row's words for who the user is, and its buttons. */
  const idRow = (label, ...buttons) => {
    idBox.replaceChildren(...(label ? [Object.assign(document.createElement('span'), { textContent: label })] : []), ...buttons);
  };
  let pairing = null;
  const login = async () => {
    canvas.dataset.idState = 'begun';
    idRow('', button('Avbryt', cancel));
    let begun;
    try {
      begun = await id.begin();
    } catch {
      begun = { code: null, status: 0 };
    }
    if (!begun.code) {
      canvas.dataset.idState = 'refused';
      rowText = begun.status === 0
        ? 'Webbläsaren kan inte göra en nyckel här, så sidan körs som gäst. VyberWeb kan.'
        : 'Sajten gav ingen kod just nu. Sidan körs som gäst.';
      lockRow();
      idRow('', button('Logga in', login));
      return;
    }
    const code = `${begun.code.slice(0, 4)} ${begun.code.slice(4)}`;
    canvas.dataset.idCode = begun.code;
    canvas.dataset.idState = 'waiting';
    rowText = `Godkänn koden ${code} i VyberWeb på vy://${idHost}/koppla inom fem minuter.`;
    lockRow();
    const until = Date.now() + CODE_MS;
    pairing = setInterval(async () => {
      // webb-wait while the code waits, by a limit of its own at the
      // service; the certificate once it is approved.
      let state = await id.wait(begun.code).catch(() => 'net');
      if (state === 'approved') state = await id.poll().catch(() => 'net');
      if (state === 'paired') {
        clearInterval(pairing);
        canvas.dataset.idState = 'paired';
        // The page starts again, paired: it asks, and is asked.
        location.reload();
      } else if (state === 'gone' || Date.now() > until) {
        clearInterval(pairing);
        canvas.dataset.idState = 'expired';
        rowText = 'Koden gick ut. Sidan körs som gäst.';
        lockRow();
        idRow('', button('Logga in', login));
      }
    }, PAIR_POLL_MS);
  };
  const cancel = async () => {
    clearInterval(pairing);
    canvas.dataset.idState = '';
    await id.end().catch(() => {});
    rowText = running;
    lockRow();
    idRow('', button('Logga in', login));
  };
  const logout = async () => {
    await id.end().catch(() => {});
    // Every page of the site forgets who the user is (SPEC-G.2.6): this one starts again.
    location.reload();
  };
  if (id && page.package?.id === 'off') {
    idRow('', button('Logga in', login));
  } else if (id && grant !== 0) {
    // Not awaited: nothing is to wait between the handlers above and the
    // sound below, which they use.
    id.who().catch(() => null).then((who) => {
      if (!idr.asking()) idRow(who ? `Inloggad som ${who.name}` : 'Inloggad', button('Logga ut', logout));
    });
  }
  let questionTimer = null;
  /** Where the pointer last was in the document (SPEC-11.3.8). */
  let pointerAt = null;
  /** Tillåt is a button that answers only once a yes would count. */
  const yesReady = () => {
    const yes = idBox.querySelector('button[data-yes]');
    if (yes) yes.disabled = !idr.yesCounts(clock());
    canvas.dataset.idNeedsMove = idr.needsMove() ? '1' : '';
  };
  window.addEventListener('pointermove', (e) => {
    pointerAt = { x: e.clientX, y: e.clientY };
    if (idr.asking()) {
      idr.moved(e.clientX, e.clientY);
      yesReady();
    }
  }, { capture: true, passive: true });
  /**
   * The question stands from now: Tillåt counts after YES_AFTER_MS, and,
   * when the question came under the pointer (in the row), once the
   * pointer has moved too (SPEC-11.3.8).
   */
  const questionShown = () => {
    const bar = document.querySelector('.bar')?.getBoundingClientRect();
    const under = pointerAt && bar && pointerAt.x >= bar.left && pointerAt.x < bar.right
      && pointerAt.y >= bar.top && pointerAt.y < bar.bottom ? { ...pointerAt } : null;
    idr.shown(clock(), { under });
    yesReady();
    clearTimeout(questionTimer);
    questionTimer = setTimeout(() => {
      if (document.visibilityState === 'visible') yesReady();
    }, YES_AFTER_MS);
  };
  const answerId = async (r) => {
    if (stopped) return;
    if (!id || grant === 0) {
      send(page.signed(r.id, E_DENIED));
      return;
    }
    if (grant === 2) {
      const made = await id.assert(r.challenge);
      if (made.status === E_DENIED) {
        // The service no longer has this browser: what the page had is taken back.
        grant = 0;
        send(page.identity(0));
      }
      if (!stopped) send(page.signed(r.id, made.status, made.bytes));
      return;
    }
    const may = r.pressed && idr.ask(clock(), {
      visible: document.visibilityState === 'visible',
      focused: document.hasFocus(),
    });
    if (!may) {
      send(page.signed(r.id, E_DENIED));
      return;
    }
    // The lock first: let go for the page with b = 2 (SPEC-E.2.4), before
    // the question stands, and none while it does.
    if (rules.held()) {
      rules.released(false, ctrlDown());
      ours = true;
      document.exitPointerLock();
      send(page.lock(false, 2, clock()));
    }
    const who = await id.who().catch(() => null);
    const before = rowText;
    const restore = () => {
      clearTimeout(questionTimer);
      document.body.dataset.asking = '';
      canvas.dataset.idState = '';
      rowText = before;
      lockRow();
      idRow(who ? `Inloggad som ${who.name}` : 'Inloggad', button('Logga ut', logout));
    };
    const yes = button('Tillåt', async () => {
      if (!idr.yesCounts(clock())) return;
      idr.answered();
      restore();
      await id.remember().catch(() => {});
      grant = 2;
      send(page.identity(2));
      const made = await id.assert(r.challenge);
      if (!stopped) send(page.signed(r.id, made.status, made.bytes));
      canvas.focus();
    });
    yes.dataset.yes = '1';
    const no = button('Neka', () => {
      idr.answered();
      restore();
      grant = 0;
      send(page.idGrant(0));
      send(page.signed(r.id, E_DENIED));
      canvas.focus();
    });
    document.body.dataset.asking = '1';
    document.body.dataset.lock = '';
    canvas.dataset.idState = 'asking';
    rowText = `${idHost} vill veta vem du är. Den får ditt namn (${who?.name ?? '?'}), ditt kontonummer och din ID-tjänst (${idHost}).`;
    say(rowText, 'running');
    idRow('', yes, no);
    questionShown();
  };

  // ---- sound (W3, step 3; SPEC-7.2.5) ----------------------------------------
  // The core mixes what the page plays with the window's mixer; this
  // thread plays the mix (audioOut in vy-webb.mjs), and holds the page to
  // its silence and to the client's loudness itself.
  const makeContext = () => {
    if (typeof AudioContext !== 'function') return null;
    let ctx;
    try {
      ctx = new AudioContext({ sampleRate: MIX_RATE, latencyHint: 'interactive' });
    } catch {
      try {
        ctx = new AudioContext({ latencyHint: 'interactive' });
      } catch {
        return null;
      }
    }
    canvas.dataset.audio = ctx.state;
    ctx.onstatechange = () => { canvas.dataset.audio = ctx.state; };
    return ctx;
  };
  const audio = audioOut({ make: makeContext, page, clock });
  let muted = false;
  let sounding = false;
  // Its sound list goes on, heard or not (SPEC-M.3.7).
  let going = false;
  let timer = null;
  let pumping = false;
  const soundButton = document.createElement('button');
  soundButton.type = 'button';
  soundButton.id = 'vy-sound';
  soundButton.hidden = true;
  document.getElementById('vy-exit')?.before(soundButton);
  // How the user listens (SPEC-11.3.15): a browser does not say what its
  // output is, so the user does, here or with Ctrl+Shift+M, and it is kept.
  const ways = ['speakers', 'headphones', 'mono'];
  let listening = 0;
  try { listening = Math.max(0, ways.indexOf(localStorage.getItem('vy-listening'))); } catch {}
  const listeningButton = document.createElement('button');
  listeningButton.type = 'button';
  listeningButton.id = 'vy-listening';
  listeningButton.hidden = true;
  soundButton.after(listeningButton);
  function setListening(way) {
    listening = way % ways.length;
    try { localStorage.setItem('vy-listening', ways[listening]); } catch {}
    listeningButton.textContent = `Ljud: ${['högtalare', 'hörlurar', 'mono'][listening]}`;
    canvas.dataset.listening = ways[listening];
    send(page.listening(listening));
  }
  setListening(listening);
  listeningButton.addEventListener('click', () => {
    setListening(listening + 1);
    canvas.focus();
  });
  // How much of the page the user hears (SPEC-11.3.6), as long as it is open.
  const volume = document.createElement('input');
  Object.assign(volume, { type: 'range', id: 'vy-volume', min: 0, max: 100, step: 5, value: 100, hidden: true });
  volume.setAttribute('aria-label', 'Sidans ljudvolym');
  soundButton.after(volume);
  volume.addEventListener('input', () => send(page.volume(+volume.value)));
  let markTimer = null;
  /** The mark: while the page sounds, MARK_HOLD_MS after, and always while it is silenced (SPEC-F.2.8). */
  const mark = (on) => {
    clearTimeout(markTimer);
    markTimer = null;
    // A page's sound list goes on unheard (SPEC-M.3.7), without a mark.
    on &&= canvas.dataset.heard === '1';
    soundButton.hidden = !on && !muted;
    listeningButton.hidden = volume.hidden = soundButton.hidden;
    soundButton.textContent = muted ? 'Tystad: slå på ljudet' : 'Sidan hörs: tysta';
    soundButton.setAttribute('aria-pressed', muted ? 'true' : 'false');
    canvas.dataset.sound = muted ? 'muted' : soundButton.hidden ? '' : 'sounding';
  };
  /** What the tests read of the output. */
  const told = () => {
    const s = audio.state();
    canvas.dataset.audioFrames = String(s.frames);
    canvas.dataset.audioPeak = String(s.peak);
    canvas.dataset.audioQueued = String(s.queued);
  };
  function setMuted(on) {
    muted = on;
    audio.muted(on);
    send(page.mute(on));
    told();
    mark(sounding);
  }
  soundButton.addEventListener('click', () => {
    setMuted(!muted);
    canvas.focus();
  });
  const pump = async () => {
    if (pumping || stopped) return;
    pumping = true;
    try {
      // Nothing sounds or goes on: what is queued plays out, and no silence is
      // queued after it.
      if (sounding || going) await audio.pump();
      told();
      if (!sounding && !going && audio.queued() === 0) {
        clearInterval(timer);
        timer = null;
      }
    } catch (e) {
      stop(e);
    } finally {
      pumping = false;
    }
  };
  const hear = () => {
    const heard = shownWithFocus();
    if (!audio.heard(heard)) return;
    canvas.dataset.heard = heard ? '1' : '0';
    send(page.audible(heard));
    told();
    if (!heard) {
      // What sounded was cut off, not ended: the mark goes at once.
      sounding = false;
      mark(false);
    } else {
      mark(sounding);
    }
  };
  /** What the page asked of the browser, with each answer from the Worker (page.host()). */
  hostSaid = (h) => {
    // The browser stopped taking what the page saves, or takes it again.
    if (h.keeps !== undefined) {
      const was = running;
      running = modeText({ ...page.package, storage: h.keeps ? true : 'full' });
      if (rowText === was) rowText = running;
      if (!rules.held() && !stopped) say(rowText, 'running');
      return;
    }
    // The requests of its own rooms (W4, stage B, SPEC-7.2.6), made here
    // with the browser's fetch and answered as they come.
    for (const req of h.fetches ?? []) {
      pageFetch(req, { origin: location.origin, page: name, cap: fetchCap, identity: grant !== 0 })
        .then(({ status, body }) => { if (!stopped) send(page.fetched(req.id, status, body)); });
    }
    for (const r of h.ids ?? []) answerId(r);
    if (h.wants) page.wants(h.wants);
    if (h.lock === 'ask') askLock();
    else if (h.lock === 'release') letGoOfLock();
    going = h.going;
    if ((h.sounding || going) && !timer) timer = setInterval(pump, PUMP_MS);
    if (h.sounding !== sounding) {
      sounding = h.sounding;
      if (h.sounding) mark(true);
      else markTimer = setTimeout(() => mark(false), MARK_HOLD_MS);
    }
  };
  silenceAll = () => {
    clearInterval(timer);
    timer = null;
    audio.silence();
  };
  for (const h of early.splice(0)) hostSaid(h);
  hear();
  window.addEventListener('focus', hear);
  window.addEventListener('blur', () => {
    // A window without the focus has no lock (SPEC-E.2.4) and is not heard (SPEC-F.2.6).
    if (rules.held()) document.exitPointerLock();
    hear();
  });

  // ---- the pointer ---------------------------------------------------------
  const at = (e) => {
    const r = canvas.getBoundingClientRect();
    return {
      x: e.clientX - r.left, y: e.clientY - r.top, button: e.button, buttons: e.buttons,
      shiftKey: e.shiftKey, ctrlKey: e.ctrlKey, altKey: e.altKey, metaKey: e.metaKey, ms: clock(),
    };
  };
  // Moves wait for the one before them: the last one counts.
  let moving = false;
  let nextMove = null;
  const move = (m) => {
    if (moving) {
      nextMove = m;
      return;
    }
    moving = true;
    page.pointer('move', m).catch(stop).finally(() => {
      moving = false;
      const n = nextMove;
      nextMove = null;
      if (n && !stopped) move(n);
    });
  };
  canvas.addEventListener('pointermove', (e) => {
    if (stopped) return;
    if (rules.held()) {
      // The locked mouse: its movement, not where the pointer is.
      delta.x += e.movementX;
      delta.y += e.movementY;
      delta.last = at(e);
      sendDelta();
      return;
    }
    move(at(e));
  });
  canvas.addEventListener('pointerdown', (e) => {
    if (stopped) return;
    canvas.focus();
    rules.pressed(clock());
    idr.pressed(clock());
    if (audioGesture('pointerdown', e)) audio.gesture();
    send(page.pointer('down', at(e)));
  });
  canvas.addEventListener('pointerup', (e) => {
    if (stopped) return;
    // A finger or a pen lifted is the browser's gesture, not its touch.
    if (audioGesture('pointerup', e)) audio.gesture();
    send(page.pointer('up', at(e)));
  });
  canvas.addEventListener('pointerleave', () => {
    if (stopped || rules.held()) return;
    nextMove = null;
    send(page.pointer('leave', { ms: clock() }));
  });
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  canvas.addEventListener('wheel', (e) => {
    if (stopped) return;
    e.preventDefault();
    const page_ = e.deltaMode === 2 ? canvas.clientHeight : 1;
    send(page.wheel({
      dx: e.deltaX * page_, dy: e.deltaY * page_, lines: e.deltaMode === 1, ms: clock(),
      shiftKey: e.shiftKey, ctrlKey: e.ctrlKey, altKey: e.altKey, metaKey: e.metaKey,
    }));
  }, { passive: false });

  // ---- the window ------------------------------------------------------------
  // A hidden tab holds no keys, its page may put its state away
  // (vy_suspend, SPEC-5.1.5) and gets no frames (SPEC-6.2.1); the core
  // does it in the client's order.
  document.addEventListener('visibilitychange', () => {
    if (stopped) return;
    const shown = document.visibilityState === 'visible';
    if (!shown) letGo();
    // A question that was hidden counts its 0.7 s again (SPEC-11.3.8).
    if (idr.asking()) {
      if (shown) questionShown();
      else idr.broken();
    }
    // Hidden, the core lets go of the lock for the page (SPEC-E.2.4) and
    // silences it (SPEC-F.2.6); shown, it is heard again when the
    // document has the focus.
    send(page.visibility(shown, clock()));
    hear();
  });
  canvas.focus();
}

main();
