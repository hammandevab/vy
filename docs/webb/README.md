# Vy i de stora webbläsarna: förstudie

Ägaren bad om en första titt på att bygga Vy-klienten som ett tillägg i de stora webbläsarna, vid
sidan av den egna klienten. Det här är den titten: vad som går, vad som inte går, och vad jag
föreslår. Ingenting är byggt.

**Kort.** Det går, men inte som ett tillägg som självt kör sidorna. Butikerna för tillägg förbjuder
tillägg som hämtar och kör kod, och en Vy-sida är just kod som hämtas. Lösningen är två delar:

1. **En webbklient**: Vys kärna kompilerad till WebAssembly, som körs i en vanlig webbsida. Varje
   Vy-sajt kan servera den själv, så att den som öppnar sajten i Chrome, Edge, Firefox eller Safari
   får den riktiga sidan i stället för dagens textreserv. Ingenting att installera.
2. **Ett tunt tillägg**: plånboken. Det håller identiteten (Vy-ID), frågar "får den här sidan veta
   vem du är?" och signerar intyget, och det gör `vy://`-länkar klickbara. Det är samma roll som
   en kryptoplånbok har i webbläsaren, och det kör ingen hämtad kod.

Den egna klienten finns kvar och är den som kan allt. Webbklienten är vägen in för den som inte har
den.

## Vad en Vy-klient gör, och vad webbläsaren redan har

| Klienten gör | I webbläsaren | Glapp |
| --- | --- | --- |
| Kör sidans WebAssembly mot ett värd-API | `WebAssembly` med importer, i alla fyra | Inget |
| Håller varje frame till 8 ms räknat i bränsle (SPEC-5.3.3) | Finns inte | Störst. Se nedan |
| Ritar display-listan, pixel för pixel lika överallt | `canvas` | Vår egen rasterisering (`vy-render`) kompileras med, annars blir bilden inte densamma |
| Text | – | Följer med `vy-render` och dess typsnitt |
| 3D-lagret (ABI 1.1) | WebGL 2 | Skuggorna skrivs om från OpenGL till WebGL 2, som är nära |
| Låst mus (ABI 1.2) | Pointer Lock | Inget på dator. Finns inte på iPhone |
| Ljud (ABI 1.3) | Web Audio | Inget: samma regel om ett första tryck |
| Tangenter med Ctrl medan musen är låst (SPEC-F.3.1) | Går inte | Ctrl+W är alltid webbläsarens. I helskärm kan Chromium låsa fler tangenter |
| Sidan når sin egen server (`net`) | `fetch` | Inget när sidan och webbklienten kommer från samma sajt |
| Sparar lite (`storage`) | IndexedDB | Inget |
| Kontrollerar utgivarens nyckel mot DNS (SPEC-7.4) | DNS över HTTPS | Webbläsaren kan inte slå i DNS själv; en resolver över HTTPS får frågan |
| En process per flik (SPEC-9.1.1) | Webbläsarens egen uppdelning per sajt | Inget när varje Vy-sajt är sin egen webbadress |
| `vy://`-adresser | Går inte att registrera | En webbsida får bara ta emot scheman som börjar med `web+`; adressen blir den vanliga `https://` |

**Bränslet.** Den egna klienten räknar varje instruktion sidan kör och stoppar en sida som tar för
lång tid. En webbläsare räknar ingenting. Två vägar finns: att skriva om sidans modul innan den
körs så att den räknar själv (så gör de som kör WebAssembly i blockkedjor), eller att köra sidan i
en egen tråd och avbryta den efter en tid. Den första ger samma räkning som klienten och är vad
konformanssviten kräver; den andra är enklare och räcker för att en sida inte ska kunna hänga
fliken. Det här är den del som behöver ett prov innan något lovas.

## Vad butikerna tillåter

- **Chrome och Edge (Manifest V3).** Ett tilläggs hela funktion ska gå att se i den kod som lämnas
  in. Att köra kod som hämtas utifrån är inte tillåtet, och Chrome räknar uttryckligen WebAssembly
  dit. Att bygga en tolk för kommandon som hämtas utifrån är inte heller tillåtet. Undantaget är
  kod som körs avskild från tilläggets egna API:er, till exempel i en sandlådad sida.
- **Firefox.** Samma regel: ett tillägg ska vara självständigt och får inte ladda kod utifrån för
  att köra den.
- **Safari.** Ett tillägg delas ut inuti en app i App Store, och det kräver medlemskap i Apple
  Developer Program. Det går numera att paketera utan en Mac. Apple granskar varje version.

En Vy-klient som tillägg vore alltså ett tillägg vars hela mening är att hämta och köra andras kod.
Det är precis det reglerna är skrivna mot, och även om undantaget för avskild kod kunde räcka i
Chrome är det en dålig grund att bygga på: ett nej vid en granskning tar bort hela klienten.

En vanlig webbsida får däremot hämta och köra WebAssembly som den vill. Därför webbklienten.

## Förslaget

**Webbklienten serveras av varje Vy-sajt.** I dag svarar `vy-serve` en vanlig webbläsare med
sidans textreserv och en länk till klienten. I stället kan svaret vara webbklienten, som hämtar
sidans paket från samma sajt och kör det. Det ger tre saker gratis:

- Sidan och webbklienten kommer från samma adress, så sidan når sin server utan särskilda
  tillstånd, och webbläsarens egen uppdelning håller isär sajterna.
- Ingen central tjänst behövs, och ingen måste lita på någon annan än sajten den redan besöker.
- Länken som delas är en vanlig `https://`-länk, som öppnar sidan både i en webbläsare och (genom
  `vy://`) i klienten.

Priset är att sajten själv väljer vilken webbklient den serverar. Signaturen på paketet skyddar då
inte mot sajten själv, bara mot någon på vägen. Så är det med varje webbsida, och den egna klienten
finns för den som vill ha mer än så.

**Tillägget är plånboken.** En webbsida kan inte hålla en nyckel som gäller på en annan sajt: det
är webbläsarens hela poäng. Ett tillägg kan. Det håller identiteten, visar frågan i sitt eget
fönster där sidan inte kan rita, signerar intyget för just den sajten och just den frågan
(`docs/identitet/README.md`), och lämnar bara intyget till sidan. Lösenordet skrivs aldrig i en
sida. Utan tillägget kan en besökare ändå logga in med namn och lösenord, en sajt i taget.

Tillägget är litet, kör ingen hämtad kod och ber inte om tillstånd att läsa webbsidor. Det är den
sortens tillägg butikerna släpper igenom.

## Steg

| | Vad | Klart när |
| --- | --- | --- |
| W0 | Ett prov: `vy-render` och `hello` i en webbsida, och bränslet räknat genom att modulen skrivs om | provet ritar guldbilden, och räkningen är klientens |
| W1 | Webbklienten ritar: referenssidorna utan `net` | konformansfallen för dem är gröna i en huvudlös webbläsare |
| W2 | Tangenter, mus, text, `storage`, `net`, ljud | Kanban och Kalkyl går att använda; `vy-serve` serverar webbklienten som reserv |
| W3 | 3D-lagret i WebGL 2 och låst mus | Arena går att spela i en flik i Chrome, Edge och Firefox |
| W4 | Tillägget som plånbok, efter Vy-ID steg 2 | ett konto, flera sajter, en fråga per sajt; i Chromes och Firefox butiker |
| W5 | Safari | när ägaren vill betala för Apples program |

Varje steg är en egen PR med egna tester. Inget av det rör ABI:t eller specens frysta delar; W2
lägger en mening till i specen om vad en server svarar en webbläsare.

## Det som inte går, eller blir sämre

- **Ctrl-tangenter i ett spel.** Ctrl+W stänger fliken, vad sidan än vill. Duck på Ctrl får en
  annan tangent i webbläsaren, eller helskärm i Chromium.
- **iPhone och iPad.** Safari där har ingen låst mus, så Arena går inte att spela. Sidor utan 3D
  och låst mus går.
- **Fart.** Rasteriseringen körs i WebAssembly i stället för direkt på processorn. Det är
  långsammare, hur mycket vet ingen förrän W0. 3D-lagret ritas av grafikkortet som förut.
- **Storlek.** Webbklienten med typsnitt blir några megabyte att hämta första gången.
- **`vy://` i adressfältet.** Går inte i någon webbläsare. Chromium har stöd för att ett tillägg
  tar emot egna scheman bakom en flagga sedan Chrome 146, Firefox har det, Safari har sagt nej.

## Vad ägaren behöver bestämma

1. Om webbklienten är värd att bygga nu, eller efter Vy-ID steg 2. Mitt förslag: W0 nu (ett litet
   prov som svarar på om bränslet går att räkna och hur fort det går), resten efter steg 2,
   eftersom plånboken behöver det.
2. Om Safari ska med. Det kostar Apples årsavgift och en granskning per version.

## Källor

- Chrome Web Store, tilläggskrav för Manifest V3:
  <https://developer.chrome.com/docs/webstore/program-policies/mv3-requirements>
- Chrome, om kod som hämtas utifrån (WebAssembly räknas dit):
  <https://developer.chrome.com/docs/extensions/develop/migrate/remote-hosted-code>
- Mozilla, regler för tillägg: <https://extensionworkshop.com/documentation/publish/add-on-policies/>
- Apple, att dela ut ett Safari-tillägg:
  <https://developer.apple.com/documentation/safariservices/distributing-your-safari-web-extension>
  och att paketera utan Mac:
  <https://developer.apple.com/documentation/safariservices/packaging-and-distributing-safari-web-extensions-with-app-store-connect>
- Scheman en webbsida får ta emot (`web+`):
  <https://developer.chrome.com/docs/web-platform/best-practices/url-protocol-handler>
- Egna scheman i ett tilläggs manifest, Firefox:
  <https://developer.mozilla.org/docs/Mozilla/Add-ons/WebExtensions/manifest.json/protocol_handlers>
  och Chromium (bakom en flagga i Chrome 146, mars 2026): <https://blogs.igalia.com/jfernandez/?p=1961>

Lästa 2026-12-10. Reglerna ändras; läs om dem innan W4.
