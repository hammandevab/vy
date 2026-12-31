// Where a person logs in in a browser, and what their account has
// (docs/identitet/README.md, "I webbläsaren"; SPEC-7.2.11, SPEC-7.2.12):
// /logga-in and /konto on the site that has the accounts.
//
// No password is typed here. An account is opened with a passkey, which
// the browser uses for this host and no other, or by a code approved in
// VyberWeb. Another site that takes this service's accounts sends the
// person here with a code of its own; they say yes once for each site, and
// go back with a pass that is good for that site, that code and two
// minutes.
//
// What does not need a page is exported, and tried in konto-prov.mjs.

import { webId, idbStore, certOf, hexOf, PAIR_POLL_MS, CODE_MS, YES_AFTER_MS } from './vy-webb.mjs';

const utf8 = (t) => new TextEncoder().encode(t);
const joined = (...parts) => {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
};
const b8 = (bytes) => joined(Uint8Array.of(bytes.length), bytes);
const b16 = (bytes) => joined(Uint8Array.of(bytes.length & 0xff, bytes.length >> 8), bytes);
const bytesOf = (b) => (b instanceof Uint8Array ? b : new Uint8Array(b));

/** Base64 for URLs: how a pass travels, and a JWK's numbers. */
export const toUrl = (bytes) => btoa(String.fromCharCode(...bytes)).replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '');
export const fromUrl = (text) => Uint8Array.from(atob(text.replaceAll('-', '+').replaceAll('_', '/')), (c) => c.charCodeAt(0));

/** Whether a site is on this computer, where browsers do without TLS. */
const local = (host) => /^(localhost|[a-z0-9-]+\.localhost|127\.0\.0\.1)(:|$)/.test(host);

/**
 * What a site that sent the person here asks for, from the address: the
 * site's host, the code of the browser there and where to go back to; null
 * when it is no such thing. Nothing of it is trusted: the host is shown, a
 * pass is good for it alone, and the way back is always to it.
 */
export function askedBy(search, here) {
  const q = new URLSearchParams(search);
  const [site, code, back] = [q.get('sajt') ?? '', q.get('kod') ?? '', wayBack(q.get('till'))];
  const host = /^(?=.{1,200}$)[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)*(:[1-9][0-9]{0,4})?$/;
  // To the web view and nowhere else: it takes the pass out of the address (granskning 0206, fynd 10).
  if (!host.test(site) || site === here || !/^[A-Z2-9]{8}$/.test(code) || !back?.startsWith('/webb/')) return null;
  return { site, code, back: `${local(site) ? 'http' : 'https'}://${site}${back}` };
}

/** A path on a site, and nothing that could lead off it; or null. */
export function wayBack(path) {
  return typeof path === 'string' && /^\/(?!\/)[\w~./-]{0,200}$/.test(path) && !path.includes('//')
    // `/webb/../` is `/` to a browser (granskning 0206, fynd 22).
    && !path.split('/').some((p) => p === '.' || p === '..') ? path : null;
}

/** The public half of a new passkey as the service takes it: its kind, and the point or the modulus and exponent. */
export async function publicOf(alg, spki, subtle = globalThis.crypto.subtle) {
  if (alg === -7) {
    const key = await subtle.importKey('spki', spki, { name: 'ECDSA', namedCurve: 'P-256' }, true, ['verify']);
    return joined(Uint8Array.of(1), b16(bytesOf(await subtle.exportKey('raw', key))), b16(new Uint8Array(0)));
  }
  if (alg === -257) {
    const key = await subtle.importKey('spki', spki, { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' }, true, ['verify']);
    const { n, e } = await subtle.exportKey('jwk', key);
    return joined(Uint8Array.of(2), b16(fromUrl(n)), b16(fromUrl(e)));
  }
  return null;
}

/**
 * What a person does with passkeys: `id` is the browser's web key and its
 * pairing (webId), `host` the service's, `credentials` the browser's. Each
 * answers { ok: true }, or { ok: false, why } with one of 'avbrutet' (the
 * person said no, or has none here), 'upptaget', 'namnet', 'vänta', 'färsk'
 * (log in again first), 'kod' (the same, with a code from VyberWeb),
 * 'ny' (the passkey is not a day old), 'annans' (another account's passkey), 'bytt' (somebody else has logged in
 * here since), 'finns' (this device has one), 'sista' (the only way in, or
 * one too many), 'nekad' and 'nätet'.
 */
export function passkeys({ id, host, credentials = globalThis.navigator?.credentials, subtle = globalThis.crypto?.subtle }) {
  const rpId = host.split(':')[0];
  const no = (why) => ({ ok: false, why });
  const of = (status, more = {}) => no(more[status] ?? { 401: 'färsk', 403: 'nekad', 410: 'nekad', 412: 'bytt', 425: 'ny', 429: 'vänta' }[status] ?? 'nätet');
  const asked = async (f) => {
    try {
      return (await f()) ?? null;
    } catch {
      return null;
    }
  };
  /** A new passkey for the account `uid`, as the service takes one, or why there is none. */
  const make = async (uid, name, have = []) => {
    let why = 'avbrutet';
    const made = await asked(() => credentials.create({
      publicKey: {
        rp: { id: rpId, name: 'Vy-ID' },
        user: { id: uid, name, displayName: name },
        challenge: globalThis.crypto.getRandomValues(new Uint8Array(32)),
        pubKeyCredParams: [{ type: 'public-key', alg: -7 }, { type: 'public-key', alg: -257 }],
        authenticatorSelection: { residentKey: 'required', requireResidentKey: true, userVerification: 'required' },
        attestation: 'none',
        excludeCredentials: have.map((c) => ({ type: 'public-key', id: c })),
        timeout: 120_000,
      },
    }).catch((e) => {
      // Only after the person has said yes there, so it tells no page anything.
      if (e?.name === 'InvalidStateError') why = 'finns';
      return null;
    }));
    const spki = made?.response?.getPublicKey?.();
    const key = spki && await asked(() => publicOf(made.response.getPublicKeyAlgorithm(), spki, subtle));
    return key ? { passkey: joined(b16(bytesOf(made.rawId)), key) } : { why };
  };
  const opened = async () => ((await id.poll()) === 'paired' ? { ok: true } : no('nätet'));
  return {
    /** A new account: the name is held first, so that no passkey is made for one somebody has. */
    async register(name) {
      const n = b8(utf8(name));
      const held = await id.ask('pk-name', 'vy-id passkey name 1\0', { before: n, make: true });
      if (held.status !== 200) return of(held.status, { 400: 'namnet', 409: 'upptaget' });
      const { passkey, why } = await make(held.body.slice(1), name);
      if (!passkey) return no(why);
      const r = await id.ask('pk-register', 'vy-id passkey register 1\0', { before: n, after: passkey });
      return r.status === 200 ? opened() : of(r.status, { 409: 'upptaget' });
    },
    /**
     * Open the account of whichever passkey the person chooses; with `uid`,
     * that account and no other, with one of the passkeys `only`.
     */
    async login({ uid = new Uint8Array(16), only = [] } = {}) {
      const { pub, nonce, status } = await id.fresh();
      if (!nonce) return of(status);
      const allowCredentials = only.map((c) => ({ type: 'public-key', id: c }));
      const got = await asked(() => credentials.get({
        publicKey: { rpId, challenge: joined(nonce, pub), userVerification: 'required', allowCredentials, timeout: 120_000 },
      }));
      if (!got) return no('avbrutet');
      const { authenticatorData, clientDataJSON, signature } = got.response;
      const parts = [got.rawId, authenticatorData, clientDataJSON, signature].map((b) => b16(bytesOf(b)));
      const r = await id.ask('pk-login', 'vy-id passkey login 1\0', { before: uid, after: joined(...parts), given: nonce });
      return r.status === 200 ? opened() : of(r.status, { 409: 'annans' });
    },
    /** The account that is open, shown to be the person's once more: with a passkey of its own. */
    async again() {
      const who = await id.who();
      const has = await this.list();
      if (!who || has.status !== 200) return of(has.status);
      return has.passkeys.length ? this.login({ uid: who.uid, only: has.passkeys.map((k) => k.raw) }) : no('kod');
    },
    /** Do `act`, which may need a login of moments ago: when it does, the passkey first. */
    async sure(act) {
      const r = await act();
      if (r?.why !== 'färsk') return r;
      const again = await this.again();
      return again.ok ? act() : again;
    },
    /** One more passkey for the account that is open. */
    async add() {
      const who = await id.who();
      if (!who) return no('nekad');
      // One a device, or the new one would be written over the old there.
      const has = await this.list();
      if (has.status !== 200) return of(has.status);
      // Whether it will be taken is asked first: making one may take a while, with another telephone.
      const may = await id.mine('pk-adding', 'vy-id passkey adding 1\0');
      if (may.status !== 200) return of(may.status);
      const { passkey, why } = await make(who.uid, who.name, has.passkeys.map((k) => k.raw));
      if (!passkey) return no(why);
      const r = await id.mine('pk-add', 'vy-id passkey add 1\0', { before: passkey });
      return r.status === 200 ? { ok: true } : of(r.status, { 409: 'sista' });
    },
    /** What the account has, or null: its passkeys and the browsers that are open. */
    async list() {
      const r = await id.mine('pk-list', 'vy-id passkey list 1\0');
      if (r.status !== 200) return { status: r.status };
      const v = new DataView(r.body.buffer, r.body.byteOffset, r.body.byteLength);
      const time = (at) => Number(v.getBigUint64(at, true)) * 1000;
      let at = 3;
      const some = (size, f) => Array.from({ length: v.getUint8(at++) }, () => {
        const row = f(at);
        at += size + (row.raw ? 2 + row.raw.length : 0);
        return row;
      });
      /** A credential's id, its length first. */
      const raw = (i) => r.body.slice(i + 2, i + 2 + v.getUint16(i, true));
      return {
        status: 200,
        password: v.getUint8(1) === 1,
        fresh: v.getUint8(2) === 1,
        passkeys: some(16, (i) => ({ id: r.body.slice(i, i + 8), added: time(i + 8), raw: raw(i + 16) })),
        browsers: some(25, (i) => ({ id: r.body.slice(i, i + 8), opened: time(i + 8), ends: time(i + 16), here: v.getUint8(i + 24) === 1 })),
      };
    },
    /** Remove a passkey (0), a browser (1) or every other browser (2). */
    async remove(what, which = new Uint8Array(8)) {
      const r = await id.mine('pk-remove', 'vy-id passkey remove 1\0', { before: joined(Uint8Array.of(what), which) });
      return r.status === 200 ? { ok: true } : of(r.status, { 409: 'sista' });
    },
    /** A code the program VyberWeb takes this account with, or why not. */
    async code() {
      const r = await id.mine('pk-code', 'vy-id passkey code 1\0');
      return r.status === 200 ? { ok: true, code: new TextDecoder().decode(r.body.slice(1)) } : of(r.status);
    },
    /** The account, and all that sites keep for it here. */
    async destroy() {
      const r = await id.mine('pk-delete', 'vy-id passkey delete 1\0');
      return r.status === 200 ? { ok: true } : of(r.status);
    },
  };
}

/** The sites a person has said yes to, in this browser, each for the account it was said for. */
export function saidYes(storage = globalThis.localStorage) {
  const KEPT = 'vy-id-sajter';
  const all = () => {
    try {
      const kept = JSON.parse(storage.getItem(KEPT) ?? '{}');
      return kept && typeof kept === 'object' && !Array.isArray(kept) ? kept : {};
    } catch {
      return {};
    }
  };
  const keep = (sites) => {
    try { storage.setItem(KEPT, JSON.stringify(sites)); } catch {}
  };
  return {
    has: (site, uid) => Object.hasOwn(all(), site) && all()[site] === hexOf(uid),
    add: (site, uid) => keep({ ...all(), [site]: hexOf(uid) }),
    drop: (site) => keep(Object.fromEntries(Object.entries(all()).filter(([s]) => s !== site))),
    of: (uid) => Object.entries(all()).filter(([, u]) => u === hexOf(uid)).map(([s]) => s).sort(),
  };
}

// ---- the page ----------------------------------------------------------------------

/** What the site's own pages ask it for (crates/vy-serve/src/connect.rs), by its byte. */
export const ASK = { look: 1, allow: 2, deny: 3, key: 4, state: 5, dropAssistant: 6, dropPage: 7, dropKey: 8, all: 9, writeIn: 10, strike: 11 };
/**
 * Ask the site for something in the name of who is logged in here: `named`
 * is 16 bytes that name what it is about, `text` a name. The answer, or
 * { ok: false, why } as with the passkeys.
 */
export async function askSite(id, what, { named = new Uint8Array(16), text = '' } = {}) {
  const arg = new Uint8Array(16);
  arg.set(named.slice(0, 16));
  const r = await id.mine('/_vy/sidor/browser', 'vy-id site 1\0', { before: joined(Uint8Array.of(what), arg, b8(utf8(text))) });
  if (r.status === 200) return { ok: true, ...JSON.parse(new TextDecoder().decode(r.body)) };
  const why = { 400: 'adressen', 401: 'färsk', 403: 'nej', 404: 'borta', 409: 'många', 410: what === ASK.state ? 'nekad' : 'begäran', 412: 'bytt' }[r.status] ?? 'nätet';
  return { ok: false, why, status: r.status };
}
/** The assistants a person may know, by the host and the place there that their tokens go to; null for another. */
export function known(client, at) {
  if (/^claude\.(ai|com)$/.test(client) && at === '/api/mcp/auth_callback') return 'Claude';
  if (client === 'chatgpt.com' && /^\/(connector_platform_oauth_redirect|connector\/oauth\/[\w-]+)$/.test(at)) return 'ChatGPT';
  if (/^(localhost|127\.0\.0\.1|\[?::1\]?)$/.test(client)) return 'Ett program på den här datorn';
  return null;
}
/** The request of an assistant that is in the address, as its 16 bytes; or null. */
export function assistantIn(search) {
  const h = new URLSearchParams(search).get('assistent') ?? '';
  return /^[0-9a-f]{32}$/.test(h) ? Uint8Array.from(h.match(/../g), (x) => parseInt(x, 16)) : null;
}

export const WHY = {
  avbrutet: 'Det avbröts, eller så finns ingen passnyckel för Vy-ID här.',
  upptaget: 'Namnet är upptaget. Välj ett annat.',
  namnet: 'Namnet ska vara 3 till 20 tecken: a till z, siffror och _, och börja med en bokstav.',
  vänta: 'Det blev för många försök. Vänta en stund och försök igen.',
  färsk: 'Logga in en gång till först, så att vi vet att det är du.',
  kod: 'Det var ett tag sedan du loggade in. Logga ut här, och logga in igen med en ny kod från VyberWeb.',
  ny: 'Passnyckeln är för ny. Det här går med en som har funnits på kontot i ett dygn.',
  annans: 'Passnyckeln hör till ett annat konto. Inget har ändrats. Välj den som hör till det här kontot.',
  bytt: 'Någon annan har loggat in här under tiden. Inget har ändrats. Ladda om sidan.',
  finns: 'Den här enheten har redan en passnyckel för kontot. Välj en annan telefon eller dator.',
  sista: 'Det går inte: antingen är det enda vägen in i kontot, eller så har kontot redan så många det får.',
  nekad: 'Det gick inte. Passnyckeln hör inte till något konto här.',
  nej: 'Kontot får inte publicera här.',
  borta: 'Det finns inte längre.',
  adressen: 'Det är ingen adress. Den börjar med https:// eller vy://, som https://spel.example/webb/natt.',
  många: 'Kontot har redan så många assistenter och nycklar det får. Ta bort en först.',
  begäran: 'Assistentens begäran gäller inte längre. Börja om i assistenten.',
  nätet: 'Tjänsten svarade inte. Försök igen om en stund.',
};

export const element = (tag, more = {}, ...inside) => {
  const e = Object.assign(document.createElement(tag), more);
  e.append(...inside.filter((i) => i !== null));
  return e;
};

/** What a page of the account's does with its words and its buttons, in `main`. */
export function frame(main) {
  const said = document.getElementById('vad');
  const h1 = main.querySelector('h1');
  const say = (text, bad = false) => {
    said.textContent = text;
    said.dataset.bad = bad ? '1' : '';
  };
  const show = (...parts) => {
    main.replaceChildren(h1, said, ...parts.filter(Boolean));
  };
  /** A button that does one thing at a time, and says what went wrong. */
  const button = (text, act, className = 'button') => {
    const b = element('button', { type: 'button', textContent: text, className });
    b.addEventListener('click', async () => {
      if (b.disabled) return;
      const all = [...main.querySelectorAll('button')].filter((o) => !o.disabled);
      for (const o of all) o.disabled = true;
      try {
        const r = await act();
        if (r && !r.ok) say(WHY[r.why] ?? WHY.nätet, true);
      } catch {
        say(WHY.nätet, true);
      } finally {
        for (const o of all) o.disabled = false;
      }
    });
    return b;
  };
  /**
   * Not at once: a press that was on its way to something else is no yes
   * (SPEC-11.3.8). The time is the time the question has been seen in, in a
   * window that is used: it begins anew when that changes, so that a page
   * that opens or uncovers this one under a double click gets nothing
   * (granskning 0206, fynd 4).
   */
  const later = (b) => {
    let timer = 0;
    const count = () => {
      clearTimeout(timer);
      b.disabled = true;
      if (document.visibilityState === 'visible' && document.hasFocus()) timer = setTimeout(() => { b.disabled = false; }, YES_AFTER_MS);
    };
    document.addEventListener('visibilitychange', count);
    for (const when of ['focus', 'blur', 'pageshow', 'resize']) window.addEventListener(when, count);
    count();
    return b;
  };
  return { h1, say, show, button, later };
}

/** The account's service here, and what the browser does with it; null where there is none. */
export function here() {
  const host = document.querySelector('meta[name="vy-id"]')?.content ?? '';
  if (host !== location.host || !globalThis.isSecureContext || !globalThis.crypto?.subtle) return { host, id: null };
  const id = webId({ origin: location.origin, host, store: idbStore() });
  return { host, id, keys: passkeys({ id, host }) };
}

async function start() {
  const main = document.getElementById('konto');
  const { h1, say, show, button, later } = frame(main);
  const { host, id, keys } = here();
  if (!id) {
    say(`Inloggningen finns på ${host}.`, true);
    return;
  }
  const yes = saidYes();
  const asked = askedBy(location.search, host);
  const assistant = assistantIn(location.search);
  const back = wayBack(new URLSearchParams(location.search).get('till'));

  // ---- nobody is logged in ----
  const waitForCode = async () => {
    const begun = await id.begin();
    if (!begun.code) return { ok: false, why: begun.status === 429 ? 'vänta' : 'nätet' };
    main.dataset.code = begun.code;
    say(`Öppna vy://${host}/koppla i VyberWeb och skriv koden inom fem minuter.`);
    let on = true;
    show(
      element('p', { className: 'code', textContent: `${begun.code.slice(0, 4)} ${begun.code.slice(4)}` }),
      button('Avbryt', async () => { on = false; await id.end().catch(() => {}); loggedOut(); }, 'plain'),
    );
    const until = Date.now() + CODE_MS;
    while (on && Date.now() < until) {
      await new Promise((r) => { setTimeout(r, PAIR_POLL_MS); });
      if (!on) return null;
      let state = await id.wait(begun.code).catch(() => 'net');
      if (state === 'approved') state = await id.poll().catch(() => 'net');
      if (state === 'paired') return loggedIn();
      if (state === 'gone') break;
    }
    if (on) {
      loggedOut();
      say('Koden gick ut.', true);
    }
    return null;
  };
  const loggedOut = () => {
    main.dataset.state = 'ute';
    main.dataset.code = '';
    h1.textContent = 'Logga in med Vy-ID';
    say(assistant ? 'En assistent vill bygga och publicera sidor åt dig. Logga in först.'
      : asked ? `${asked.site} vill veta vem du är. Logga in här, så kommer du tillbaka dit.` : 'Ett konto för alla sidor som använder Vy-ID.');
    const name = element('input', {
      id: 'namn', name: 'username', autocomplete: 'off', autocapitalize: 'none', spellcheck: false, maxLength: 20,
      placeholder: 'till exempel ada_l',
    });
    const make = button('Skapa konto', async () => {
      const wanted = name.value.trim().toLowerCase();
      if (!/^[a-z][a-z0-9_]{2,19}$/.test(wanted)) return { ok: false, why: 'namnet' };
      say('Följ det som din telefon eller dator frågar.');
      const r = await keys.register(wanted);
      return r.ok ? loggedIn() : r;
    });
    name.addEventListener('keydown', (e) => { if (e.key === 'Enter') make.click(); });
    if (!globalThis.PublicKeyCredential) {
      show(
        element('p', { textContent: 'Den här webbläsaren har inga passnycklar. Har du VyberWeb kan du logga in med en kod därifrån.' }),
        button('Logga in med en kod från VyberWeb', waitForCode),
      );
      return;
    }
    show(
      element('section', {}, button('Logga in med passnyckel', async () => {
        say('Följ det som din telefon eller dator frågar.');
        const r = await keys.login();
        return r.ok ? loggedIn() : r;
      })),
      element('section', { className: 'new' },
        element('h2', { textContent: 'Ny här?' }),
        element('p', {}, element('label', { htmlFor: 'namn', textContent: 'Välj ett namn. Det syns för andra och går inte att byta.' })),
        element('p', { className: 'row' }, name, make),
        element('p', { className: 'fine', textContent: 'Du får en passnyckel i stället för ett lösenord: ditt ansikte, ditt finger eller kodlåset. Den sparas i telefonen eller webbläsaren och fungerar bara här.' })),
      element('p', { className: 'fine' }, 'Har du redan ett konto i VyberWeb? ', button('Logga in med en kod därifrån', waitForCode, 'link')),
    );
  };

  // ---- somebody is ----
  const goBack = async (who) => {
    // The question was about this account, whoever has logged in in another tab since.
    if (hexOf((await id.who())?.uid ?? new Uint8Array(0)) !== hexOf(who.uid)) return { ok: false, why: 'bytt' };
    const pass = await id.pass(asked.site, asked.code);
    if (!pass) return { ok: false, why: 'nätet' };
    yes.add(asked.site, who.uid);
    location.replace(`${asked.back}#vy-pass=${toUrl(pass)}`);
    return null;
  };
  /** A no stays here: the site was named by a link, and gets nobody it has not got (granskning 0206, fynd 11). */
  const refused = async () => {
    main.dataset.state = 'nej';
    h1.textContent = 'Du sa nej';
    say(`${asked.site} fick inte veta vem du är.`);
    show(element('p', {}, element('a', { href: `${asked.back}#vy-nej`, rel: 'noreferrer', textContent: `Tillbaka till ${asked.site}` })));
    return null;
  };
  /** An assistant asks to build and publish for the person (docs/bygg/README.md, "En länk och en nyckel"). */
  const assists = async (who) => {
    const it = await askSite(id, ASK.look, { named: assistant });
    main.dataset.state = 'assistent';
    if (!it.ok) {
      if (it.why === 'nekad') return loggedOut();
      h1.textContent = 'Koppla en assistent';
      show(element('p', {}, element('a', { href: '/bygg', textContent: 'Bygg en egen' })));
      say(WHY[it.why] ?? WHY.nätet, true);
      return null;
    }
    const name = known(it.client, it.at);
    h1.textContent = name && !/^Ett program/.test(name) ? `Koppla ${name}?` : 'Koppla en assistent?';
    say(`${name ?? it.client} vill bygga och publicera sidor åt dig.`);
    const answers = (what) => async () => {
      // Whoever only borrows the computer connects nothing: the passkey again.
      const r = await keys.sure(() => askSite(id, what, { named: assistant }));
      if (!r.ok) return r;
      say('Klart. Du skickas tillbaka.');
      location.replace(r.to);
      return null;
    };
    show(
      element('p', { textContent: `Den får bygga sidor och lägga ut dem som ${who.name}, och ta bort dem. Alla på nätet kan öppna sidorna. Den kan inte logga in som du eller göra något annat i ditt namn, och du kan ta bort den när du vill.` }),
      name ? null : element('p', { className: 'warn', textContent: `Vi känner inte igen ${it.client}. Tillåt bara om du själv började det här därifrån.` }),
      element('p', { className: 'fine', textContent: `Svaret går till ${it.client}. Har du inte själv bett en assistent koppla sig, tryck Nej.` }),
      element('p', { className: 'row' }, later(button('Tillåt', answers(ASK.allow))), button('Nej', answers(ASK.deny), 'plain')),
      element('p', { className: 'fine' }, `Inloggad som ${who.name}. `, button('Logga ut', async () => { await id.end().catch(() => {}); loggedOut(); }, 'link')),
    );
    return null;
  };
  const loggedIn = async () => {
    const who = await id.who();
    if (!who) return loggedOut();
    main.dataset.state = 'inne';
    main.dataset.name = who.name;
    id.speaksFor(who.uid);
    if (assistant) return assists(who);
    if (asked) {
      if (yes.has(asked.site, who.uid) && document.visibilityState === 'visible') {
        say(`Loggar in dig på ${asked.site} …`);
        const r = await goBack(who);
        if (r) say(WHY[r.why], true);
        return null;
      }
      main.dataset.state = 'frågar';
      h1.textContent = 'Fortsätt till sajten?';
      say(`${asked.site} vill veta vem du är.`);
      show(
        element('p', { textContent: `Sajten får ditt namn, ${who.name}, och ditt kontonummer, samma som andra sajter du säger ja till. Den kan inte logga in som du någon annanstans.` }),
        element('p', { className: 'row' },
          later(button(`Fortsätt som ${who.name}`, () => goBack(who))),
          button('Nej', refused, 'plain')),
        element('p', { className: 'fine' }, 'Inte du? ', button('Logga ut', async () => { await id.end().catch(() => {}); loggedOut(); }, 'link')),
      );
      return null;
    }
    if (back && back !== '/konto') {
      location.replace(back);
      return null;
    }
    return account(who);
  };

  const day = (ms) => new Date(ms).toLocaleDateString('sv-SE', { day: 'numeric', month: 'long', year: 'numeric' });
  const account = async (who, code = null) => {
    const has = await keys.list();
    if (has.status === 410) return loggedOut();
    if (has.status !== 200) return { ok: false, why: 'nätet' };
    h1.textContent = who.name;
    say(`Du är inloggad med ditt Vy-ID på ${host}.`);
    /** What needs a login of moments ago: with the passkey first, when it was longer since. */
    const fresh = (act) => async () => {
      const r = await keys.sure(act);
      return r.ok ? account(who) : r;
    };
    const row = (text, note, act) => element('li', {}, element('span', { textContent: text }), element('span', { className: 'fine', textContent: note }), act);
    const others = has.browsers.filter((b) => !b.here);
    /** The code for the program: shown until something else is done here. */
    const programme = async () => {
      const r = await keys.sure(() => keys.code());
      return r.ok ? account(who, r.code) : r;
    };
    const sites = yes.of(who.uid);
    show(
      element('section', {},
        element('h2', { textContent: 'Passnycklar' }),
        has.passkeys.length ? element('ul', {}, ...has.passkeys.map((k) => row('Passnyckel', `tillagd ${day(k.added)}`,
          button('Ta bort', fresh(() => keys.remove(0, k.id)), 'link')))) : element('p', { textContent: 'Du har ingen passnyckel. Med en kan du logga in här utan VyberWeb.' }),
        button('Lägg till en passnyckel', fresh(() => keys.add()), 'plain'),
        has.passkeys.length === 1 && !has.password ? element('p', { className: 'fine', textContent: 'Lägg till en på en annan telefon eller dator också. Försvinner din enda passnyckel, och du inte har valt ett lösenord i programmet, går kontot inte att öppna igen.' }) : null),
      element('section', {},
        element('h2', { textContent: 'Här är du inloggad' }),
        element('ul', {}, ...has.browsers.map((b) => row(b.here ? 'Den här webbläsaren' : 'En annan webbläsare', `sedan ${day(b.opened)}, till ${day(b.ends)}`,
          b.here ? button('Logga ut', async () => { await id.end().catch(() => {}); loggedOut(); }, 'link')
            : button('Logga ut', async () => { const r = await keys.remove(1, b.id); return r.ok ? account(who) : r; }, 'link')))),
        others.length > 1 ? button('Logga ut överallt utom här', async () => { const r = await keys.remove(2); return r.ok ? account(who) : r; }, 'plain') : null),
      element('section', {},
        element('h2', { textContent: 'I programmet VyberWeb' }),
        code ? element('p', { textContent: 'Öppna VyberWeb, tryck på Logga in och skriv det här som namn. Välj ett lösenord som du bara använder där, och tryck Skapa konto. Det gäller i tio minuter.' })
          : element('p', { textContent: has.password
            ? has.passkeys.length
              ? 'Kontot har ett lösenord för programmet. Har du glömt det, eller tror du att någon annan har det, så väljer du ett nytt. Då loggas kontot ut på alla andra ställen. Ta först bort de passnycklar du inte känner igen: de fungerar annars fortfarande.'
              : 'Kontot har ett lösenord för programmet. Lägg till en passnyckel, så kan du välja ett nytt lösenord här om du glömmer det. Det går när passnyckeln har funnits i ett dygn.'
            : 'Använd samma konto i programmet på datorn. Du väljer ett lösenord där, och det fungerar sedan också om passnyckeln försvinner.' }),
        code ? element('p', { className: 'code small', textContent: `${who.name}+${code}` }) : null,
        has.password && !has.passkeys.length ? null : button(code ? 'Ny kod' : has.password ? 'Byt lösenord' : 'Använd kontot i programmet', programme, 'plain')),
      sites.length ? element('section', {},
        element('h2', { textContent: 'Sajter som får veta vem du är' }),
        element('ul', {}, ...sites.map((s) => row(s, 'loggar in dig utan att fråga', button('Fråga mig igen', async () => { yes.drop(s); return account(who); }, 'link')))),
        element('p', { className: 'fine', textContent: 'Det gäller i den här webbläsaren. Logga ut på själva sajten för att avsluta där.' })) : null,
      element('section', {},
        element('details', {},
          element('summary', { textContent: 'Ta bort kontot' }),
          element('p', { textContent: 'Namnet går aldrig att använda igen, och det som sidor här har sparat åt dig försvinner. Det går inte att ångra.' }),
          button('Ta bort kontot för alltid', async () => {
            const r = await keys.sure(() => keys.destroy());
            if (!r.ok) return r;
            await id.forget();
            loggedOut();
            say('Kontot är borttaget.');
            return null;
          }, 'danger'))),
    );
    main.dataset.state = 'konto';
    return null;
  };

  // The certificate is a day's; the pairing behind it may have ended elsewhere.
  const kept = await id.record();
  const state = kept?.cert ? await id.poll().catch(() => 'net') : 'gone';
  if (state === 'gone' || state === 'waiting') loggedOut();
  else await loggedIn();
}

if (globalThis.document?.getElementById('konto')) {
  start().catch(() => {
    document.getElementById('vad').textContent = 'Något gick fel. Ladda om sidan.';
  });
}

export { certOf };
