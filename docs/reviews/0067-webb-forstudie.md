# PR #20 – Förstudie: Vy i de stora webbläsarna

Granskad: `00da384` på grenen `webb-forstudie`, en commit ovanpå `origin/main`: dokumentet
`docs/webb/README.md` och en rad i `CLAUDE.md`. Jag skrev det inte och har inte ändrat i det. Jag har
läst dokumentets källor och letat efter nyare, och jämfört det som sägs om Vy med specen, koden och
Vy-ID på grenen `vyid1`. Radnummer utan filnamn gäller `docs/webb/README.md`, och K1–K18 är källorna
sist på sidan.

**Kort.** Huvudtanken håller: en webbklient som varje sajt serverar, och ett litet tillägg för
identiteten. Det dokumentet säger om Chromes, Mozillas och Apples regler stämmer med deras egna
texter. Men tre saker är fel i sak och ska rättas i texten före merge:

- **Inloggning utan tillägget ger sajten lösenordet** (fynd 1). Dokumentet låter den som saknar
  tillägget skriva namn och lösenord på varje sajt. I webbklienten är det sajten som har valt
  programmet som tar emot lösenordet, och ur lösenordet räknas nyckeln till hela identiteten.
- **Tillägget kan inte göra `vy://`-länkar klickbara** på det sätt dokumentet säger (fynd 2).
  Varken Firefox eller Chromium låter ett tillägg ta emot `vy://`.
- **Konformanssviten kräver inte samma bränsleräkning** (fynd 3). Dokumentet säger att den gör det.

En sak är dessutom sagd för svagt (fynd 4). I webbklienten väljer sajten själv programmet som ska
kontrollera sajten. Signaturen, nyckeln i DNS, begränsat läge och frågorna om tillstånd skyddar då
inte besökaren. Kvar är webbläsarens eget skydd mellan sajter, alltså en vanlig webbsidas säkerhet.
Det vänder på specens "Allt förtroende sitter i signaturen, aldrig i en server" (`SPEC.md` rad 259).

**Vad ändrades.** Ett nytt dokument och en rad i `CLAUDE.md`:s lista över kataloger. Ingen kod.

**Spec-id som berörs.** Inga ändras. Dokumentet hänvisar till SPEC-5.3.3, SPEC-7.4 (meningarna
7.4.1–7.4.7), SPEC-9.1.1 och SPEC-F.3.1, och de säger det dokumentet säger. Förslaget skulle röra
fler meningar än den enda dokumentet nämner (fynd 8).

**Risk.** Ingen för klienten i dag. Risken är att ägaren beslutar på fel underlag: att plånboken
byggs med en inloggning som lämnar ut lösenord (fynd 1), att W0 mäts mot fel mål (fynd 3 och 6), och
att webbklienten tros vara lika säker som den egna klienten (fynd 4).

**Bevis.** Inget är byggt, så det finns inget att köra. `python3 tools/spec_trace.py` ger 204 av 204.
Raden i `CLAUDE.md` ryms: den största enheten (`vy-shell`) har 41 461 tokens kvar till taket i
SPEC-12.3.1, räknat på testets sätt. Jag har inte kört något med cargo. Källorna lästes 2026-12-10.

**Nya beroenden.** Inga i den här PR:en. Förslaget kräver nya när det byggs (fynd 8).

**Hotbild.** Oförändrad av PR:en. Förslaget ändrar den när det byggs (fynd 1, 4 och 5). W1
(webbklienten) och W4 (plånboken) behöver var sin hotanalys före koden, fast ingen av dem är en ny
ABI-import.

## Fynd

| Nr | Grad | Vad | Belägg |
| --- | --- | --- | --- |
| 1 | måste | Rad 82: "Utan tillägget kan en besökare ändå logga in med namn och lösenord, en sajt i taget." Lösenordet skrivs då i sajtens webbklient, ett program som sajten själv har valt (rad 74). Ur lösenordet räknas nyckeln som låser upp identiteten. En enda ohederlig eller hackad sajt kan alltså sedan vara besökaren på alla sajter. Det bryter Vy-ID:s löfte och meningen närmast före. Stryk meningen, eller låt den som saknar tillägg logga in hos ID-tjänsten, i dess eget fönster. | Rad 74–82. `origin/vyid1:docs/identitet/README.md` rad 24–32: "Ingen sida ser lösenordet eller nyckeln". `origin/vyid1:docs/reviews/hotanalys-identitet.md` rad 25–26. |
| 2 | måste | Rad 14 lovar att tillägget gör `vy://`-länkar klickbara. Rad 110–111 säger att Firefox låter ett tillägg ta emot egna adresstyper ("scheman") och att Chromium gör det bakom en flagga. Båda tar bara namn från en fast lista, eller namn som börjar med `web+` (i Firefox också `ext+`). `vy` går alltså inte i någon webbläsare, inte heller för ett tillägg. Ett tillägg kan i stället skriva om länkarna i varje webbsida, men då måste det få läsa alla sidor (fynd 5). Det enkla sättet nämns inte: den egna klienten anmäler inte `vy://` till operativsystemet i dag. Gör den det frågar varje webbläsare "öppna i Vy?", utan tillägg. | K5, K6. `tools/macos/Info.plist` rad 7: "No URL scheme is declared". |
| 3 | måste | Rad 41–42: att räkna bränslet som klienten "är vad konformanssviten kräver". Det gör den inte. En annan klient ska ge samma bild och samma träd, och får hålla 8 ms med sitt eget mått. Det som talar för samma räkning är princip 5: annars får en sida varningen om budgeten i den ena klienten och inte i den andra, och ritar olika. Skriv det i stället, så att W0 mäts mot rätt sak. | `conformance/README.md` rad 67 och 114: "Another client holds the frames to its own measure of 8 ms." |
| 4 | bör | Rad 74–76: signaturen skyddar "bara mot någon på vägen". Inte det heller. Den som kan byta paketet på vägen kan byta webbklienten med; där är det HTTPS som skyddar. Detsamma gäller nyckeln i DNS, nyckelloggen, begränsat läge och frågorna om tillstånd: sajten väljer programmet som ska hålla dem. Säg det rakt ut. Kontrollen mot DNS (rad 34) behöver dessutom en tredje part, som får veta vilken sajt besökaren öppnar, tvärt emot rad 70. Nämn också vad som skulle ge signaturen värde i en webbläsare: en webbklient som besökaren har fått från någon annan än sajten, till exempel inuti ett tillägg (fynd 9). | `SPEC.md` rad 132–138 och 259. Eget prov 2026-12-10: `cloudflare-dns.com/dns-query` och `dns.google/resolve` svarar en webbsida från vilken sajt som helst. |
| 5 | bör | Rad 84–85: tillägget "ber inte om tillstånd att läsa webbsidor" och är "den sortens tillägg butikerna släpper igenom". Inget av det är visat. (a) I Firefox kan en webbsida inte tala med ett tillägg om inte tillägget kör ett eget skript i sidan. Det kräver lov för alla sajter, eller att besökaren själv klickar på tilläggets knapp på varje sajt. (b) Förebilden gör så: kryptoplånboken MetaMask ber om lov att läsa och ändra alla sidor. (c) Mozillas regler säger att det som känner igen en användare mellan besök inte får lämnas till webbsidor. Plånböcker finns i butiken, så ett uttryckligt ja räcker troligen, men fråga Mozilla före W4. (d) Chrome på Android-telefoner har inga tillägg. Där finns ingen plånbok. (e) En sida kan rita en falsk inloggningsruta. Det hör hemma i hotanalysen för W4. | K8, K9, K10. K3, avsnitt 6.3: "Information that identifies a user across browsing sessions or containers must not be made available to web content." |
| 6 | bör | Bränslet (rad 38–43 och W0) är svårare än det låter. "Klientens räkning" är wasmtimes egen prislista: 1 per instruktion, 0 för några få, och 1 per byte för instruktioner som kopierar eller fyller minne, där antalet byte är känt först när sidan körs. Listan är wasmtimes och inte specens, så den kan ändras när klienten byter version av wasmtime. Ska två klienter räkna lika måste listan låsas i Vy, och det ändrar i den egna klienten. Klienten ser också till att ett ogiltigt tal (NaN) alltid har samma bitar, för determinismens skull. En webbläsare lovar inte det. | `crates/vy-runtime/src/lib.rs` rad 38–45 och 340–347. wasmtime-environ 50.0.1, `src/tunables.rs`: `default_operator_cost` och `VariableOperatorCost`. |
| 7 | bör | Tabellen på rad 22–36 säger "Inget" på fyra ställen där det finns ett glapp, och tre rader saknas. Se tabellen under den här. | Se nedan. |
| 8 | bör | Rad 98–99: "W2 lägger en mening till i specen". Det blir fler, och ett beslut saknas i listan på rad 113–118: ska webbklienten vara en Vy-klient i specens mening (SPEC-12.1.2), eller en reserv som inte behöver hålla allt? Flera meningar är skrivna för den egna klienten och kan inte hållas i en webbläsare: SPEC-9.1.1 (wasmtime), SPEC-10.2.1 (AccessKit), SPEC-7.4.5 (DNS), SPEC-7.5.1, SPEC-9.5.3 och den frysta SPEC-F.3.1, som Arena (ABI 1.3) bygger på. W1–W2 för också in projektets första JavaScript, som webbläsaren kräver mellan sidan och webbklienten, och nya beroenden, som `CLAUDE.md` vill ha en motivering för. Det dokumentet säger om ABI:t håller: inget fryst behöver ändras. | `SPEC.md` rad 139, 162, 175, 184, 211 och 545. `conformance/manifests/arena.json` (`"abi": "1.3"`). `crates/vy-serve/src/lib.rs` rad 1278: testet kräver i dag att svaret saknar `<script`. |
| 9 | bör | Rad 7–8 och 56–58: butikerna "förbjuder" ett tillägg som kör sidorna. Det är starkare än reglerna. Chrome undantar uttryckligen kod som körs avskild från det tillägget självt får göra (dokumentet säger det på rad 49–50). Ruffle, som kör Flash-innehåll det hittar på sidor, finns i Chromes butik med omkring en miljon användare och i Mozillas. Skriv "osäkert", inte "förbjudet". Slutsatsen håller ändå, av ett bättre skäl: webbklienten kräver ingen installation och fungerar där tillägg inte finns. | K1: "code run in contexts that are isolated from extension APIs (such as iframes and sandboxed pages) are exempt". K11. |
| 10 | kan | Kostnader och drift saknas. Chromes butik tar en engångsavgift. Apple tar 99 USD per år, och det är samma medlemskap som Mac-appens signering behöver. Varje sajt serverar sin egen kopia av webbklienten: en sajt som inte uppdaterar sin `vy-serve` serverar en gammal webbklient, med dess fel, tills någon gör det. | K12. `docs/RELEASING.md` rad 178. |
| 11 | kan | Rad 28: "Skuggorna skrivs om från OpenGL till WebGL 2". Det som menas är grafikkortets små program (shaders), inte skuggor. De behöver knappast skrivas om: klienten har dem redan i den form WebGL 2 använder. | `crates/vy-render/src/gl.rs` rad 777 (`#version 300 es`). |
| 12 | kan | Smått. Rad 65: "en länk till klienten" är en `vy://`-länk till sidan, och svaret har också en förhandsbild. Rad 36: Safari tar inte emot någon egen adresstyp från en webbsida, inte ens `web+`. Rad 47: Edge har en egen butik med egna regler, och källorna gäller bara Chromes. Rad 107: det som går förlorat i farten är bland annat att rita på flera processorkärnor samtidigt. `vy-render` bygger i dag på ett C-bibliotek (zstd) och på systemets klocka, som W0 får lösa. | `crates/vy-serve/src/html.rs` rad 89. K7, K13. `crates/vy-render/src/renderer.rs` rad 722. `crates/vy-render/Cargo.toml`. |

**Fynd 7: rader i dokumentets tabell.**

| Dokumentets rad | Glappet | Belägg |
| --- | --- | --- |
| Värd-API:t, "Inget" (rad 24) | Reglerna för de 41 anropen ligger i en fil på 2 250 rader som är skriven mot wasmtime, och wasmtime går inte att ta med in i en webbläsare. Reglerna måste lösas från wasmtime, och det ändrar i den egna klientens kärna, eller skrivas en gång till. | `crates/vy-runtime/src/host.rs` |
| `storage`, "Inget" (rad 33) | Safari raderar det en sajt har sparat när besökaren har använt Safari i sju dagar utan att röra sajten. En Kanban-tavla kan alltså försvinna. | K14 |
| `net`, "Inget" (rad 32) | Det gäller bara sidans egen server. Mot en annan server måste den servern själv tillåta anropet. Taket på tre omdirigeringar (SPEC-7.5.1) och spärren mot lokala adresser (SPEC-9.5.3) kan en webbsida inte hålla själv. | `SPEC.md` rad 139 och 175 |
| En process per flik, "Inget" (rad 35) | Chrome på dator delar per domän och inte per värd: `a.exempel.se` och `b.exempel.se` kan dela process. Chrome på Android gör det bara för vissa sajter. Lagring och anrop hålls ändå isär per adress. | K15 |
| Saknas: tillgänglighet (SPEC §10) | En ritad yta är tom för en skärmläsare. Det semantiska trädet måste byggas upp som dolda element i webbsidan. Det går, men det är ett eget arbete. | `SPEC.md` rad 182–184 |
| Saknas: att skriva text ("text" i W2) | En ritad yta får ingen text från tangentbordet utan ett dolt textfält, och utan det kommer inte telefonens tangentbord fram. Det nyare sättet fanns 2024 bara i Chromium. Det här är en känd svår del för sidor som ritar sig själva. | K16 |
| Saknas: urklipp | `clipboard_read` svarar direkt. Webbläsaren svarar först senare, och frågar användaren. Anropet går inte att göra som specen beskriver det utan en omväg. | `SPEC.md` rad 96. K16 |

## Det som håller

- **Chrome.** Ett tilläggs hela funktion ska synas i den inlämnade koden. Hämtad kod får inte
  köras, och WebAssembly räknas dit. En tolk för hämtade kommandon står som exempel på överträdelse.
  Undantaget för avskild kod finns, och två API:er (Debugger och User Scripts) får köra hämtad kod
  (K1, K2).
- **Mozilla.** Ett tillägg ska vara självständigt och får inte ladda kod utifrån för att köra den
  (K3, avsnitt 4).
- **Apple.** Tillägget ligger i en app, det kräver Apple Developer Program, det går att paketera
  från vilken webbläsare som helst utan Mac, och varje inlämning granskas (K4).
- **Adresstyper.** En webbsida får bara ta emot namn från en lista eller namn som börjar med `web+`.
  Chrome 146 har tilläggens stöd bakom en flagga, och Safari har sagt nej (K6, K7).
- **Webbläsarna.** WebAssembly och WebGL 2 finns i alla fyra. Låst mus finns på dator men inte i
  Safari på iPhone och iPad. Ljud hörs först efter ett tryck. Ctrl+W, Ctrl+T och Ctrl+N är
  webbläsarens utanför helskärm, och Chromium kan lämna dem till sidan i helskärm. En webbsida kan
  fråga DNS över HTTPS (K17, K18).
- **Vy.** De fyra spec-id:na säger det dokumentet säger. `vy-serve` svarar en webbläsare med
  reservtexten och en `vy://`-länk. Förslaget bryter inte mot princip 6, så länge sidans modul
  skrivs om och inte tolkas. Inget i ABI:t eller specens frysta delar behöver röras.

## Språket

Ägaren läser vanlig svenska. De här meningarna kräver en programmerare:

- Rad 24: "Kör sidans WebAssembly mot ett värd-API" och "med importer". Förslag: "Kör sidans
  program och ger det de anrop det får göra."
- Rad 26: "Vår egen rasterisering (`vy-render`) kompileras med". Förslag: "Vi tar med vår egen kod
  som ritar."
- Rad 28: "Skuggorna" (fynd 11).
- Rad 34: "en resolver över HTTPS får frågan". Förslag: "frågan går till en tjänst på nätet som
  slår upp åt oss."
- Rad 36 och 110–111: "scheman" och "bakom en flagga". Förslag: "adresstyper, det som står före
  `://`" och "avstängt tills man själv slår på det".
- Rad 40–41: "köra sidan i en egen tråd". Förslag: "köra sidan vid sidan av resten, så att den går
  att stoppa."
- Rad 47: "Manifest V3" förklaras inte. Förslag: "Chromes nuvarande regler för tillägg."
- Rad 49–50: "avskild från tilläggets egna API:er, till exempel i en sandlådad sida". Förslag: "kod
  som inte kommer åt det tillägget självt får göra."
- Rad 91: "räkningen är klientens". Förslag: "bränslet räknas till samma tal som i den egna
  klienten."
- Rad 92: "i en huvudlös webbläsare". Förslag: "i en webbläsare utan fönster, som ett test kör."
- Rad 24–33, mittenkolumnen: Pointer Lock, Web Audio, IndexedDB, `fetch` och `canvas` står utan
  förklaring. Säg i en rad att kolumnen är webbläsarens namn på samma sak.

## Vad jag inte kunde pröva

- Om en butik faktiskt släpper igenom tillägget. Det vet bara butiken.
- Om Chrome låter en webbsida från vilken adress som helst tala med ett tillägg som inte får läsa
  sidor. Chromes sida säger inte var gränsen går.
- Om Safari delar upp sajter i egna processer i dag. WebKit byggde på det sommaren 2026.
- Om Chrome på Android fortfarande saknar tillägg. Min källa är från 2025 (K10).
- Fart och storlek. Det visar W0. Typsnitten i klienten är 1,8 MB i dag.
- Mozillas sida för Ruffle och MetaMasks förklaring gick inte att öppna härifrån. Jag har bara
  sökträffarnas rubriker. Chromes sida säger engångsavgift men inte beloppet.
- Hur en sida ska fråga efter identiteten. Vy-ID steg 2 är inte skrivet.

**Rekommendation.** Merge efter fynd 1–3. Alla tre är ändringar i texten. Fynd 4, 5, 8 och 9 bör in
innan ägaren beslutar, för de ändrar vad beslutet gäller. W0 nu är rimligt, men låt W0 svara på tre
frågor i stället för två: går bränslet att räkna till samma tal som i klienten, hur fort ritar
`vy-render` i en webbläsare, och går reglerna för anropen att lösa från wasmtime (fynd 7). Lägg
till två beslut för ägaren: om webbklienten ska kallas en Vy-klient (fynd 8), och om det räcker att
den är så säker som en vanlig webbsida (fynd 4).

## Källor

- K1: Chrome Web Store, krav för Manifest V3:
  <https://developer.chrome.com/docs/webstore/program-policies/mv3-requirements>
- K2: Chrome, kod som hämtas utifrån:
  <https://developer.chrome.com/docs/extensions/develop/migrate/remote-hosted-code>
- K3: Mozilla, regler för tillägg (uppdaterad 2026-12-01):
  <https://extensionworkshop.com/documentation/publish/add-on-policies/>
- K4: Apple, dela ut och paketera ett Safari-tillägg:
  <https://developer.apple.com/documentation/safariservices/distributing-your-safari-web-extension>,
  <https://developer.apple.com/documentation/safariservices/packaging-and-distributing-safari-web-extensions-with-app-store-connect>
- K5: MDN, `protocol_handlers` i ett tilläggs manifest:
  <https://developer.mozilla.org/docs/Mozilla/Add-ons/WebExtensions/manifest.json/protocol_handlers>
- K6: Igalia om Chrome 146 (flaggan, listan över namn, Safaris nej):
  <https://blogs.igalia.com/jfernandez/?p=1961>, och Chromiums kod, som varnar när namnet inte står
  på listan:
  <https://chromium.googlesource.com/chromium/src/+/205191a32c9db91062c5342e901b2da2d67a49e5/extensions/common/manifest_handlers/protocol_handler_info.cc>
- K7: adresstyper för webbsidor:
  <https://developer.chrome.com/docs/web-platform/best-practices/url-protocol-handler>,
  <https://caniuse.com/registerprotocolhandler>
- K8: MDN, hur en webbsida når ett tillägg (inte i Firefox, bugg 1319168):
  <https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/manifest.json/externally_connectable>
- K9: MetaMask, varför plånboken ber om lov för alla sidor:
  <https://support.metamask.io/start/learn/why-does-metamask-need-permission-to-modify-data-on-all-web-pages>
- K10: Chrome på Android och tillägg (april 2025):
  <https://www.androidcentral.com/apps-software/chrome-for-android-is-getting-extensions-but-not-like-youd-expect>
- K11: Ruffle i butikerna:
  <https://chromewebstore.google.com/detail/ruffle-flash-emulator/donbcfbmhbcapadipfkeojnmajbakjdc>,
  <https://addons.mozilla.org/firefox/addon/ruffle_rs>
- K12: Chromes avgift: <https://developer.chrome.com/docs/webstore/register>
- K13: Edges regler för tillägg:
  <https://learn.microsoft.com/legal/microsoft-edge/extensions/developer-policies>
- K14: WebKit, sju dagar för det en sajt sparat (2020): <https://webkit.org/?p=10218>
- K15: Chromium, uppdelning per sajt: <https://chromium.org/Home/chromium-security/site-isolation>
- K16: text i ritade ytor och urklipp:
  <https://developer.chrome.com/blog/introducing-editcontext-api>,
  <https://web.dev/articles/async-clipboard>
- K17: låst mus, WebGL 2 och ljud: <https://caniuse.com/pointerlock>,
  <https://bugs.webkit.org/show_bug.cgi?id=216621>, <https://caniuse.com/webgl2>,
  <https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Autoplay>
- K18: tangenter: <https://groups.google.com/a/chromium.org/g/blink-dev/c/wlRDnLbyVlk>,
  <https://developer.chrome.com/docs/capabilities/web-apis/keyboard-lock>
