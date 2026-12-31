// /bygg: from a login to a page of one's own, built by an assistant
// (docs/bygg/README.md, "En länk och en nyckel"). A person gets the link an
// assistant is connected by, or a key for one that takes keys, and sees and
// removes what is theirs. The site does what is asked for a request signed
// by this browser's web key (crates/vy-serve/src/connect.rs).

import { ASK, askSite, element, frame, here, WHY } from './konto.mjs';

/** Something to say to an assistant first. */
const EXAMPLE = 'Bygg ett litet spel åt mig med Vy: en räv som springer genom en skog och samlar lyktor. Visa mig hur det ser ut, och publicera det när det är bra.';
/** Where Claude keeps its connectors. */
const CLAUDE = 'https://claude.ai/customize/connectors';

const hexBytes = (h) => Uint8Array.from(h.match(/../g) ?? [], (x) => parseInt(x, 16));
const day = (s) => new Date(s * 1000).toLocaleDateString('sv-SE', { day: 'numeric', month: 'long', year: 'numeric' });

/** The line that gives Claude Code the link and the key. */
export const commandFor = (link, key) => `claude mcp add --transport http vy ${link} --header "Authorization: Bearer ${key}"`;

async function start() {
  const main = document.getElementById('bygg');
  const { say, show, button } = frame(main);
  const { id, keys, host } = here();
  if (!id) {
    say(`Sidan finns på ${host}.`, true);
    return;
  }
  const what = 'Berätta för Claude vad du vill ha: ett spel, en sida, ett verktyg. Claude bygger det, visar dig hur det ser ut och lägger ut det på en länk du kan skicka till vem som helst.';

  const guest = () => {
    main.dataset.state = 'ute';
    if (document.body.dataset.page === 'alla') {
      say('Här ser sajtens ägare vilka sidor och spel som finns.');
      show(element('p', {}, element('a', { className: 'button', href: '/logga-in?till=/alla', textContent: 'Logga in' })));
      return;
    }
    say(what);
    show(
      element('p', {}, element('a', { className: 'button', href: '/logga-in?till=/bygg', textContent: 'Logga in och hämta din nyckel' })),
      element('p', { className: 'fine', textContent: 'Du behöver ett Vy-ID, som tar ett par sekunder att skapa, och ett konto hos Claude. Du behöver inte installera något.' }),
    );
  };
  /** A text to take along, with a button that copies it. */
  const copied = (text, label) => {
    const code = element('code', { textContent: text });
    const b = element('button', { type: 'button', className: 'plain', textContent: 'Kopiera' });
    b.setAttribute('aria-label', `Kopiera ${label}`);
    b.addEventListener('click', async () => {
      try {
        await navigator.clipboard.writeText(text);
      } catch {
        // No clipboard here: chosen, for the person to copy.
        getSelection().selectAllChildren(code);
        return;
      }
      b.textContent = 'Kopierad';
      setTimeout(() => { b.textContent = 'Kopiera'; }, 2000);
    });
    return element('div', { className: 'copy' }, code, b);
  };
  const shows = (s, made = null) => {
    if (!s.ok) {
      if (s.why === 'nekad') return guest();
      return s;
    }
    main.dataset.state = 'inne';
    main.dataset.name = s.name;
    say(what);
    if (!s.link || !s.may) {
      show(element('p', { className: 'warn', textContent: s.may ? 'Sajten tar inte emot assistenter än.' : 'Kontot får inte publicera här.' }));
      return null;
    }
    const row = (text, note, act) => element('li', {}, text, element('span', { className: 'fine', textContent: note }), act);
    const dropped = (byte, args) => async () => {
      const r = await keys.sure(() => askSite(id, byte, args));
      return r.ok ? shows(r) : r;
    };
    const makes = button(made ? 'Hämta en nyckel till' : 'Hämta min nyckel', async () => {
      const r = await keys.sure(() => askSite(id, ASK.key, { text: 'Claude Code' }));
      return r.ok ? shows(await askSite(id, ASK.state), r.key) : r;
    }, 'plain');
    show(
      s.builds ? null : element('p', { className: 'warn', textContent: 'Byggtjänsten är inte igång just nu. Du kan koppla Claude redan, men bygget får vänta.' }),
      element('section', {},
        element('h2', { textContent: 'I Claude-appen, utan nyckel' }),
        element('ol', { className: 'steps' },
          element('li', {}, 'Öppna ', element('a', { href: CLAUDE, target: '_blank', rel: 'noreferrer', textContent: 'Claudes kopplingar' }), ' och välj Lägg till anpassad koppling (Add custom connector).'),
          element('li', {}, 'Döp den till Vy och klistra in din länk:', copied(s.link, 'länken')),
          element('li', {}, 'Tryck Anslut (Connect) i Claude, och sedan Tillåt här. Klart.')),
        element('p', { textContent: 'Skriv sedan till Claude, till exempel:' }),
        copied(EXAMPLE, 'exemplet')),
      element('section', {},
        element('h2', { textContent: 'Med din nyckel, i Claude Code och andra program' }),
        element('p', { textContent: made ? 'Kör raden i en terminal. Nyckeln visas bara nu; den gäller i ett år, och du kan ta bort den här när du vill.' : 'Claude Code och andra program som tar en nyckel får länken och nyckeln i en enda rad.' }),
        made ? copied(commandFor(s.link, made), 'raden med nyckeln') : null,
        makes),
      element('section', {},
        element('h2', { textContent: 'Dina sidor' }),
        s.pages.length ? element('ul', {}, ...s.pages.map((p) => row(
          element('a', { href: p.at.find((a) => !a.startsWith('vy://')) ?? p.at[0], textContent: p.title || p.name }),
          `utlagd ${day(p.published)}`,
          button('Ta bort', dropped(ASK.dropPage, { text: p.name }), 'link'))))
          : element('p', { className: 'fine', textContent: 'Här hamnar det du bygger.' }),
        element('p', { className: 'fine', textContent: 'Den som har sajten ser vilka sidor som byggs och läggs ut här: vad de heter, vilket konto och när. Inte vad som står i dem, och inte vem som öppnar dem.' }),
        s.pages.length && s.mine?.startsWith('http') ? element('p', { className: 'fine' }, 'Alla på ett ställe: ', element('a', { href: s.mine, textContent: s.mine })) : null),
      s.assistants.length || s.keys.length ? element('section', {},
        element('h2', { textContent: 'Får bygga åt dig' }),
        element('ul', {}, ...s.assistants.map((a) => row(
          element('span', { textContent: a.key ? `Nyckel: ${a.client}` : a.client }),
          a.used ? `använd ${day(a.used)}` : `tillagd ${day(a.created)}`,
          button('Ta bort', dropped(ASK.dropAssistant, { named: hexBytes(a.id) }), 'link'))),
        ...s.keys.map((k) => row(
          element('span', { textContent: 'Publiceringsnyckel från VyberWeb' }),
          k.used ? `använd ${day(k.used)}` : `tillagd ${day(k.created)}`,
          button('Ta bort', dropped(ASK.dropKey, { named: hexBytes(k.id) }), 'link'))))) : null,
      element('p', { className: 'fine' }, `Inloggad som ${s.name}. `, element('a', { href: '/konto', textContent: 'Ditt konto' }),
        ...(s.owner ? [' ', element('a', { href: '/alla', textContent: 'Alla sidor och spel' })] : [])),
    );
    return null;
  };

  /** Every page there has been, for the site's owner (docs/registret/README.md). */
  const everything = (s) => {
    if (!s.ok) {
      if (s.status === 410) return guest();
      if (s.status === 404 && main.dataset.state !== 'alla') {
        main.dataset.state = 'annan';
        say('Den här sidan är för sajtens ägare. Du är inloggad med ett annat konto.', true);
        show(element('p', {}, element('a', { href: '/konto', textContent: 'Ditt konto' })));
        return null;
      }
      return s;
    }
    main.dataset.state = 'alla';
    const said = { sajtens: 'sajtens egen', utlagd: 'utlagd här', byggd: 'byggd, inte utlagd', annanstans: 'på en annan server' };
    const count = (how) => s.pages.filter((p) => p.how === how && !p.gone).length;
    say(`${s.pages.length} sidor och spel: ${count('utlagd')} utlagda här, ${count('annanstans')} på andra servrar, ${count('sajtens')} av sajtens egna, ${count('byggd')} byggda men inte utlagda.${s.full ? ' Registret är fullt: stryk några som är borta, så får nya plats.' : ''}`, Boolean(s.full));
    const field = element('input', { type: 'text', name: 'adress', placeholder: 'https://adress och ett namn', autocomplete: 'off', maxLength: 250 });
    field.setAttribute('aria-label', 'Adressen till en sida på en annan server');
    const ask = (byte, text) => async () => {
      const r = await askSite(id, byte, { text: text() });
      return r.ok ? everything(r) : r;
    };
    const about = (p) => [
      p.who || null, p.gone ? 'borttagen' : said[p.how],
      p.first === p.last ? day(p.last) : `${day(p.first)} – ${day(p.last)}`,
      p.times > 1 ? `${p.times} gånger` : null,
    ].filter(Boolean).join(', ');
    show(
      element('section', {},
        element('ul', {}, ...s.pages.map((p) => element('li', {},
          p.open ? element('a', { href: p.open, textContent: p.title || p.at }) : element('span', { textContent: p.title || p.at }),
          element('span', { className: 'fine', textContent: about(p) }),
          p.how === 'annanstans' || p.gone ? button('Stryk', ask(ASK.strike, () => p.at), 'link') : null)))),
      element('section', {},
        element('h2', { textContent: 'Lägg till en på en annan server' }),
        element('p', {}, field),
        button('Lägg till', ask(ASK.writeIn, () => field.value.trim()), 'plain')),
    );
    return null;
  };

  const kept = await id.record();
  const state = kept?.cert ? await id.poll().catch(() => 'net') : 'gone';
  const who = await id.who();
  if (state === 'gone' || state === 'waiting' || !who) return guest();
  id.speaksFor(who.uid);
  const r = document.body.dataset.page === 'alla' ? everything(await askSite(id, ASK.all)) : shows(await askSite(id, ASK.state));
  if (r) say(WHY[r.why] ?? WHY.nätet, true);
  return null;
}

if (globalThis.document?.getElementById('bygg')) {
  start().catch(() => {
    document.getElementById('vad').textContent = 'Något gick fel. Ladda om sidan.';
  });
}
