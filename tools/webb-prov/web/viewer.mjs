// The web view (W2, docs/webb/W2.md): one of the site's own pages, shown
// in the browser from the address /webb/<page>. vy-serve serves this file
// with the HTML around it, only for the pages the web view can run; the
// page and the core run in a Worker (vy-webb.mjs, openWorkerPackage), and
// this thread passes the keyboard, the pointer and the window to it and
// puts what comes back on the canvas. A page that draws with the 3D layer
// (W3, docs/webb/W3.md) has the canvas moved to the Worker, where the core
// draws it with WebGL 2; nothing comes back to put on it.
//
// The page's name comes from this document's own address and nowhere
// else: there is no parameter, and the package and the key file are
// fetched from this origin only, without following a redirect
// (docs/reviews/hotanalys-webbvisning.md, "W2: vad sajten serverar").
// Every page runs in restricted mode: no capability is granted.

import {
  openWorkerPackage, readCapped, physical, Stopped, OverBudget,
  MAX_PACKAGE_DOWNLOAD_BYTES, MAX_KEY_FILE_BYTES,
} from './vy-webb.mjs';

/** The client's media type for a package (SPEC-7.2.1). */
const MEDIA_PACKAGE = 'application/vy-package+zstd';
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

const canvas = document.getElementById('vy');
const status = document.getElementById('vy-status');

/** Say `text` on the row above the canvas; `state` for the stylesheet and the tests. */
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

/** Function keys and chords with Ctrl, Alt or Meta stay the browser's too. */
function browsers(e) {
  return e.ctrlKey || e.altKey || e.metaKey || /^F\d+$/.test(e.code);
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
  let page;
  try {
    const [core, bytes, keys] = await Promise.all([
      compileCore(),
      fetchHere(`/${name}`, MAX_PACKAGE_DOWNLOAD_BYTES, MEDIA_PACKAGE),
      // The site's key file, or none: the core says what that means.
      fetchHere('/.well-known/vy-key', MAX_KEY_FILE_BYTES).catch(() => null),
    ]);
    page = await openWorkerPackage(core, bytes, keys, { live: true });
  } catch (e) {
    say(`Webbvisningen kan inte öppna sidan: ${e.message.replace(/^refused: /, '')}`, 'failed');
    return;
  }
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
    const why = e instanceof Stopped ? 'den svarade inte i tid och stoppades'
      : e instanceof OverBudget ? 'den gick över sin tid och stoppades'
        : `den stoppades: ${e.message}`;
    say(`Sidan körs inte längre: ${why}.`, 'stopped');
  };
  // Every call goes to the Worker in order; one that fails stops the page.
  const send = (p) => p.catch(stop);

  try {
    await page.init(size.w, size.h, size.scale);
  } catch (e) {
    stop(e);
    return;
  }
  say('Begränsat läge: sidan får inga behörigheter här och sparar inget.', 'running');
  // Why the client would have run it in restricted mode too, as its
  // address field says (SPEC-7.4.3).
  if (page.package?.reason) status.title = `Begränsat läge: ${page.package.reason}`;
  if (!gpu) {
    canvas.width = size.pw;
    canvas.height = size.ph;
  }
  const ctx = gpu ? null : canvas.getContext('2d');
  let frames = 0;
  /** What the drawing of the last frames took in the Worker (W3), at most DRAWS. */
  const draws = [];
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
          say('Begränsat läge. Grafikkortet här ritar inte 3D-lagret, så sidan ritas utan det. VyberWeb kan.', 'running');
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

  // ---- the keyboard --------------------------------------------------------
  const held = new Set();
  const key = (e, down) => {
    if (stopped || e.isComposing) return;
    // Tab is the host's focus (SPEC-10.3.1); a key the page is given is
    // not the browser's too, but its own keys and chords are. Of those,
    // the core gives the page none of the client's own shortcuts and F6
    // (F6, Ctrl+L and Cmd+L are the way out of the canvas, F12 the
    // browser's tools), as the client keeps its shortcuts.
    if (e.code === 'Tab' || !browsers(e)) e.preventDefault();
    if (down) held.add(e.code);
    else held.delete(e.code);
    send(page.key({
      code: e.code, down, repeat: e.repeat, ms: clock(),
      shiftKey: e.shiftKey, ctrlKey: e.ctrlKey, altKey: e.altKey, metaKey: e.metaKey,
    }));
  };
  canvas.addEventListener('keydown', (e) => key(e, true));
  canvas.addEventListener('keyup', (e) => key(e, false));
  // Keys held when the canvas loses the keyboard are let go for the page
  // (SPEC-5.2.6), as the client does when its window loses the focus.
  const letGo = () => {
    for (const code of held) send(page.key({ code, down: false, ms: clock() }));
    held.clear();
  };
  canvas.addEventListener('blur', letGo);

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
    if (!stopped) move(at(e));
  });
  canvas.addEventListener('pointerdown', (e) => {
    if (stopped) return;
    canvas.focus();
    send(page.pointer('down', at(e)));
  });
  canvas.addEventListener('pointerup', (e) => {
    if (!stopped) send(page.pointer('up', at(e)));
  });
  canvas.addEventListener('pointerleave', () => {
    if (stopped) return;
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
    send(page.visibility(shown, clock()));
  });
  canvas.focus();
}

main();
