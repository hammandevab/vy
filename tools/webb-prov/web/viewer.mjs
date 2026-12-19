// The web view (W2, docs/webb/W2.md): one of the site's own pages, shown
// in the browser from the address /webb/<page>. vy-serve serves this file
// with the HTML around it, only for the pages the web view can run; the
// page and the core run in a Worker (vy-webb.mjs, openWorkerPackage), and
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
// Every page runs in restricted mode: no capability is granted.

import {
  openWorkerPackage, readCapped, physical, Stopped, OverBudget,
  MAX_PACKAGE_DOWNLOAD_BYTES, MAX_KEY_FILE_BYTES, MIX_RATE,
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
/** A press opens the mouse lock this long (SPEC-E.2.1, SPEC-E.2.7). */
const GESTURE_MS = 1000;
/** An Escape this soon after the browser let go of the lock was the one that did. */
const ESCAPE_MS = 300;
/** How far ahead of what is heard the mix is queued, in seconds (W3, step 3). */
const LEAD_S = 0.08;
/** How often the mix is fed while something sounds, in ms. */
const PUMP_MS = 20;
/** The mark of a page that sounds stays this long after its last sound (SPEC-11.3.6). */
const MARK_HOLD_MS = 1500;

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
  let page;
  // What the page asks of the browser (the lock, sound), once the page
  // runs; before that there is nothing to give it.
  let hostSaid = () => {};
  try {
    const [core, bytes, keys] = await Promise.all([
      compileCore(),
      fetchHere(`/${name}`, MAX_PACKAGE_DOWNLOAD_BYTES, MEDIA_PACKAGE),
      // The site's key file, or none: the core says what that means.
      fetchHere('/.well-known/vy-key', MAX_KEY_FILE_BYTES).catch(() => null),
    ]);
    page = await openWorkerPackage(core, bytes, keys, { live: true, onHost: (h) => hostSaid(h) });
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
    await page.init(size.w, size.h, size.scale);
  } catch (e) {
    stop(e);
    return;
  }
  const running = 'Begränsat läge: sidan får inga behörigheter här och sparar inget.';
  say(running, 'running');
  // Why the client would have run it in restricted mode too, as its
  // address field says (SPEC-7.4.3).
  if (page.package?.reason) status.title = `Begränsat läge: ${page.package.reason}`;
  if (!gpu) {
    canvas.width = size.pw;
    canvas.height = size.ph;
  }
  const ctx = gpu ? null : canvas.getContext('2d');
  let frames = 0;
  /** What the row says while the mouse is not locked. */
  let rowText = running;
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
          rowText = 'Begränsat läge. Grafikkortet här ritar inte 3D-lagret, så sidan ritas utan det. VyberWeb kan.';
          if (!lock.held) say(rowText, 'running');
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
    // The Escape that let go of the lock is the browser's, and its release
    // too: neither reaches the page (SPEC-E.2.4). One that comes while the
    // canvas still has the pointer goes to the core, which keeps the rule.
    if (e.code === 'Escape' && !lock.held && clock() - lock.releasedAt < ESCAPE_MS) {
      e.preventDefault();
      return;
    }
    // Under the lock, and with a Ctrl held since it was let go, a chord
    // with Ctrl is the page's (SPEC-F.3.1, SPEC-11.3.7), as the core says.
    const underLock = lock.held || lock.ctrlFromLock;
    // Tab is the host's focus (SPEC-10.3.1); a key the page is given is
    // not the browser's too, but its own keys and chords are. Of those,
    // the core gives the page none of the client's own shortcuts and F6
    // (F6, Ctrl+L and Cmd+L are the way out of the canvas, F12 the
    // browser's tools), as the client keeps its shortcuts.
    if (e.code === 'Tab' || !browsers(e, underLock)) e.preventDefault();
    // Ctrl+M silences the page and lets it sound again (SPEC-F.2.8), as
    // in the client, with the lock or without: the core does not give it.
    if (down && !e.repeat && e.code === 'KeyM' && e.ctrlKey && !e.altKey && !e.metaKey) {
      e.preventDefault();
      setMuted(!audio.muted);
    }
    // A press, for the lock and for sound (SPEC-E.2.1): Escape under the
    // lock is none.
    if (down && !e.repeat && !browsers(e, underLock) && !(lock.held && e.code === 'Escape')) pressed();
    if (down) held.add(e.code);
    else held.delete(e.code);
    if (!held.has('ControlLeft') && !held.has('ControlRight')) lock.ctrlFromLock = false;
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

  // ---- the mouse lock (W3, step 2; SPEC-7.2.4) ----------------------------------
  // The core has the client's rules for the page (SPEC-E.2.1 to E.2.6): it
  // says when the page asks for the lock or lets go (page.host()), and
  // gives the page only what answers what it knows. This thread does what
  // the window's process does (SPEC-E.2.7): it asks the browser only
  // after a press it gave the page within 1 s and after the last release
  // by the user or the browser, while the tab is shown and the document
  // has the focus.
  const lock = {
    /** When this thread last gave the page a press (SPEC-E.2.1), on clock(). */
    pressMs: null,
    /** No release by the user or the browser since that press. */
    pressSinceRelease: false,
    /** A request is with the browser. */
    asked: false,
    /** The canvas has the pointer. */
    held: false,
    /** The page let go: the browser's release that follows is no news. */
    ours: false,
    /** A Ctrl key was held when the lock was let go (SPEC-11.3.7). */
    ctrlFromLock: false,
    /** clock() when the browser let go of the lock. */
    releasedAt: -Infinity,
  };
  function pressed() {
    lock.pressMs = clock();
    lock.pressSinceRelease = true;
    // The browser starts no sound without a gesture, and the page none
    // without a press (SPEC-F.2.5): the output is made here, in one.
    startAudio();
  }
  const shownWithFocus = () => document.visibilityState === 'visible' && document.hasFocus();
  const lockRow = () => {
    say(lock.held ? 'Musen är låst. Escape släpper den.' : rowText, 'running');
    document.body.dataset.lock = lock.held ? 'held' : '';
  };
  const refuse = (why) => {
    lock.asked = false;
    canvas.dataset.lockRefused = String(why);
    send(page.lock(false, why, clock()));
  };
  const askLock = () => {
    if (typeof canvas.requestPointerLock !== 'function') {
      refuse(4);
      return;
    }
    const recent = lock.pressMs !== null && clock() - lock.pressMs <= GESTURE_MS;
    if (lock.asked || !recent || !lock.pressSinceRelease || !shownWithFocus()) {
      refuse(3);
      return;
    }
    lock.asked = true;
    try {
      const r = canvas.requestPointerLock();
      if (r && typeof r.catch === 'function') r.catch(() => { if (lock.asked) refuse(3); });
    } catch {
      refuse(3);
    }
  };
  const letGoOfLock = () => {
    lock.asked = false;
    if (document.pointerLockElement === canvas) {
      lock.ours = true;
      document.exitPointerLock();
    }
  };
  document.addEventListener('pointerlockchange', () => {
    if (stopped) return;
    if (document.pointerLockElement === canvas) {
      if (!lock.asked) {
        // A lock the page no longer asks for.
        lock.ours = true;
        lock.held = true;
        document.exitPointerLock();
        return;
      }
      lock.asked = false;
      lock.held = true;
      lock.ctrlFromLock = false;
      delta.x = 0;
      delta.y = 0;
      lockRow();
      send(page.lock(true, 0, clock()));
      return;
    }
    if (!lock.held) return;
    lock.held = false;
    lock.ctrlFromLock = held.has('ControlLeft') || held.has('ControlRight');
    lockRow();
    if (lock.ours) {
      lock.ours = false;
      return;
    }
    // The user's Escape, or the browser taking the mouse back: a new lock
    // needs a new press (SPEC-E.2.4).
    lock.pressSinceRelease = false;
    lock.releasedAt = clock();
    send(page.lock(false, shownWithFocus() ? 1 : 2, clock()));
  });
  document.addEventListener('pointerlockerror', () => {
    if (!stopped && lock.asked) refuse(3);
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

  // ---- sound (W3, step 3; SPEC-7.2.5) ----------------------------------------
  // The core mixes what the page plays with the window's mixer; this
  // thread queues the mix as AudioBuffers, LEAD_S ahead of what is heard.
  const audio = {
    ctx: null,
    /** Where on the output's clock the queued mix ends. */
    until: 0,
    sources: new Set(),
    timer: null,
    pumping: false,
    /** The page is heard: its tab shown, the document with the focus. */
    heard: false,
    muted: false,
    sounding: false,
    /** clock() when the mix last went by unheard. */
    skipped: null,
    /** For the tests: the frames queued. */
    frames: 0,
  };
  const soundButton = document.createElement('button');
  soundButton.type = 'button';
  soundButton.id = 'vy-sound';
  soundButton.hidden = true;
  document.getElementById('vy-exit')?.before(soundButton);
  let markTimer = null;
  /** The mark: while the page sounds, MARK_HOLD_MS after, and always while it is silenced (SPEC-F.2.8). */
  const mark = (on) => {
    clearTimeout(markTimer);
    markTimer = null;
    soundButton.hidden = !on && !audio.muted;
    soundButton.textContent = audio.muted ? 'Tystad: slå på ljudet' : 'Sidan hörs: tysta';
    soundButton.setAttribute('aria-pressed', audio.muted ? 'true' : 'false');
    canvas.dataset.sound = audio.muted ? 'muted' : soundButton.hidden ? '' : 'sounding';
  };
  function setMuted(on) {
    audio.muted = on;
    send(page.mute(on));
    mark(audio.sounding);
  }
  soundButton.addEventListener('click', () => {
    setMuted(!audio.muted);
    canvas.focus();
  });
  function startAudio() {
    if (audio.ctx || typeof AudioContext !== 'function') return;
    try {
      audio.ctx = new AudioContext({ sampleRate: MIX_RATE, latencyHint: 'interactive' });
    } catch {
      try {
        audio.ctx = new AudioContext({ latencyHint: 'interactive' });
      } catch {
        return;
      }
    }
    audio.ctx.resume?.().catch(() => {});
    canvas.dataset.audio = audio.ctx.state;
    audio.ctx.onstatechange = () => { canvas.dataset.audio = audio.ctx.state; };
  }
  /** Stop everything queued: it is not heard, and does not go on later (SPEC-F.2.6). */
  const silence = () => {
    for (const s of audio.sources) {
      try { s.stop(); } catch {}
    }
    audio.sources.clear();
    audio.until = 0;
  };
  const queue = (pcm) => {
    const n = pcm.length / 2;
    const ctx = audio.ctx;
    const buffer = ctx.createBuffer(2, n, MIX_RATE);
    const left = buffer.getChannelData(0);
    const right = buffer.getChannelData(1);
    let peak = 0;
    for (let i = 0; i < n; i++) {
      left[i] = pcm[2 * i] / 32768;
      right[i] = pcm[2 * i + 1] / 32768;
      peak = Math.max(peak, Math.abs(pcm[2 * i]), Math.abs(pcm[2 * i + 1]));
    }
    const source = ctx.createBufferSource();
    source.buffer = buffer;
    source.connect(ctx.destination);
    source.onended = () => audio.sources.delete(source);
    audio.sources.add(source);
    source.start(audio.until);
    audio.until += n / MIX_RATE;
    audio.frames += n;
    canvas.dataset.audioFrames = String(audio.frames);
    canvas.dataset.audioPeak = String(peak);
  };
  const pump = async () => {
    if (audio.pumping || stopped) return;
    audio.pumping = true;
    try {
      const ctx = audio.ctx;
      if (ctx && ctx.state === 'running' && audio.heard) {
        audio.skipped = null;
        const now = ctx.currentTime;
        if (audio.until < now + 0.005) audio.until = now + 0.02;
        const want = Math.round((now + LEAD_S - audio.until) * MIX_RATE);
        if (want >= 128) queue(await page.mix(want));
      } else {
        // Nothing takes the mix: its time goes by on the browser's clock,
        // and a play ends when its sound would have (SPEC-F.2.8).
        const t = clock();
        const frames = audio.skipped === null ? 0 : Math.round((t - audio.skipped) * MIX_RATE / 1000);
        audio.skipped = t;
        if (frames > 0) await page.skip(Math.min(frames, MIX_RATE));
      }
      if (!audio.sounding && audio.sources.size === 0) {
        clearInterval(audio.timer);
        audio.timer = null;
      }
    } catch (e) {
      stop(e);
    } finally {
      audio.pumping = false;
    }
  };
  const hear = () => {
    const heard = shownWithFocus();
    if (heard === audio.heard) return;
    audio.heard = heard;
    canvas.dataset.heard = heard ? '1' : '0';
    send(page.audible(heard));
    if (!heard) {
      silence();
      // What sounded was cut off, not ended: the mark goes at once.
      audio.sounding = false;
      mark(false);
    }
  };
  /** What the page asked of the browser, with each answer from the Worker (page.host()). */
  hostSaid = (h) => {
    if (h.lock === 'ask') askLock();
    else if (h.lock === 'release') letGoOfLock();
    if (h.sounding && !audio.timer) audio.timer = setInterval(pump, PUMP_MS);
    if (h.sounding !== audio.sounding) {
      audio.sounding = h.sounding;
      if (h.sounding) mark(true);
      else markTimer = setTimeout(() => mark(false), MARK_HOLD_MS);
    }
  };
  silenceAll = () => {
    clearInterval(audio.timer);
    audio.timer = null;
    silence();
  };
  hear();
  window.addEventListener('focus', hear);
  window.addEventListener('blur', () => {
    // A window without the focus has no lock (SPEC-E.2.4) and is not heard (SPEC-F.2.6).
    if (lock.held) document.exitPointerLock();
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
    if (lock.held) {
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
    pressed();
    send(page.pointer('down', at(e)));
  });
  canvas.addEventListener('pointerup', (e) => {
    if (!stopped) send(page.pointer('up', at(e)));
  });
  canvas.addEventListener('pointerleave', () => {
    if (stopped || lock.held) return;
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
    // Hidden, the core lets go of the lock for the page (SPEC-E.2.4) and
    // silences it (SPEC-F.2.6); shown, it is heard again when the
    // document has the focus.
    send(page.visibility(shown, clock()));
    hear();
  });
  canvas.focus();
}

main();
