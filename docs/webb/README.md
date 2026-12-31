# Vy i de stora webbläsarna: förstudie

Ägaren bad om en första titt på att bygga Vy-klienten som ett tillägg i de stora webbläsarna, vid
sidan av den egna klienten. Det här är den titten: vad som går, vad som inte går, och vad jag
föreslår. Ingenting är byggt. Förstudien är granskad mot sina källor
(`docs/reviews/0067-webb-forstudie.md`) och ändrad efter det.

**Kort.** Det går att visa Vy-sidor i Chrome, Edge, Firefox och Safari, men det bästa sättet är inte
ett tillägg. Förslaget är två delar:

1. **En webbvisning**: Vys kärna byggd så att den körs i en vanlig webbsida. Varje Vy-sajt kan
   servera den själv, så att den som öppnar sajten i en webbläsare får den riktiga sidan i stället
   för dagens textreserv. Ingenting att installera, och det fungerar också i telefonen, där tillägg
   knappt finns.
2. **Ett tunt tillägg som är plånboken** för Vy-ID: det håller identiteten och frågar "får den här
   sidan veta vem du är?", som en kryptoplånbok gör. Det kommer efter Vy-ID steg 2, och om butikerna
   släpper igenom det vet vi först när vi frågar dem.

**Det viktigaste att veta innan något beslutas:** webbvisningen blir så säker som en vanlig
webbsida, inte så säker som den egna klienten. Den egna klienten finns kvar, är den som kan allt
och är den enda som är en Vy-klient i specens mening.

## Varför inte ett tillägg som är hela klienten

- **Reglerna är osäker mark.** Chromes nuvarande regler för tillägg säger att ett tilläggs hela
  funktion ska gå att se i den kod som lämnas in, och att kod som hämtas utifrån inte får köras;
  Chrome räknar uttryckligen WebAssembly dit. Mozilla har samma regel. Det finns ett undantag i
  Chrome för kod som inte kommer åt det tillägget självt får göra, och det finns tillägg i båda
  butikerna som kör innehåll de hittar på sidor (Ruffle, som spelar upp gamla Flash-filer). Så det
  är inte säkert förbjudet. Men ett nej vid en granskning tar bort hela klienten, och det vet bara
  butiken.
- **Ett tillägg måste installeras**, och i telefoner finns de knappt: Chrome på Android hade inga
  tillägg 2025, och i Safari delas ett tillägg ut inuti en app i App Store.
- **En vanlig webbsida får köra WebAssembly som den vill.** Den kräver ingen butik och ingen
  installation.

## Vad en Vy-klient gör, och vad webbläsaren har

Mittenkolumnen är webbläsarens namn på samma sak.

| Klienten gör | I webbläsaren | Glapp |
| --- | --- | --- |
| Kör sidans program och ger det de anrop det får göra | WebAssembly | Reglerna för de 41 anropen är i dag skrivna ihop med den motor klienten kör program i (`vy-runtime`, wasmtime), som inte går att ta med. De måste lösas från den, eller skrivas en gång till |
| Håller varje bildruta till 8 ms, räknat i bränsle (SPEC-5.3.3) | Finns inte | Störst. Se nedan |
| Ritar samma bild överallt | `canvas`, en yta att rita på | Vi tar med vår egen kod som ritar (`vy-render`), annars blir bilden inte densamma |
| Text | – | Följer med ritkoden och dess typsnitt (1,8 MB) |
| Skriva text | Ett dolt textfält | En ritad yta har inget tangentbord i telefonen och ingen inmatning för språk som japanska; det måste byggas, olika i olika webbläsare |
| Tillgänglighet (SPEC §10) | Dolda element i sidan | En ritad yta är tom för en skärmläsare; sidans beskrivning av sig själv måste speglas |
| 3D-lagret (ABI 1.1) | WebGL 2 | Litet: ritprogrammen för grafikkortet är redan skrivna i den form WebGL 2 tar |
| Låst mus (ABI 1.2) | Pointer Lock | Inget på dator. Finns inte på iPhone och iPad |
| Ljud (ABI 1.3) | Web Audio | Inget: samma regel om ett första tryck |
| Tangenter med Ctrl medan musen är låst (SPEC-F.3.1) | Går i helskärm i Chrome och Edge | I ett fönster är Ctrl+W, Ctrl+T och Ctrl+N webbläsarens. I helskärm lämnar Chrome och Edge ut dem, och dit går webbvisningen själv när ett av sajtens spel låser musen (SPEC-7.2.15) |
| Urklipp | Finns, men frågar användaren och svarar senare | Klientens anrop svarar direkt; det går inte ihop utan vidare |
| Sidan når sin egen server (`net`) | `fetch` | Inget mot sidans egen server. Andra servrar måste själva tillåta det, och klientens regler om vilka adresser som får nås (SPEC-9.5.3) och om att aldrig säga varifrån man kommer (SPEC-7.5.1) kan en webbsida inte hålla |
| Sparar lite (`storage`) | IndexedDB | Safari tar bort det en sajt sparat efter sju dagar utan besök |
| Kontrollerar utgivarens nyckel mot DNS (SPEC-7.4) | En tjänst på nätet som slår upp åt oss | Webbläsaren kan inte slå i DNS själv. Och kontrollen är inte värd något här, se nästa avsnitt |
| En process per flik (SPEC-9.1.1) | Webbläsarens egen uppdelning | Chrome på dator delar upp per domän, inte per värdnamn, och i telefonen bara för vissa sajter |
| `vy://`-adresser | Går inte | En webbsida och ett tillägg får bara ta emot adresstyper från en fast lista, eller sådana som börjar med `web+`. `vy` står inte på listan |

**Bränslet.** Den egna klienten räknar varje instruktion sidan kör och stoppar en sida som tar för
lång tid. En webbläsare räknar ingenting. Två vägar finns:

- Att skriva om sidans program innan det körs, så att det räknar själv. Det ger samma bild av en
  sida som den egna klienten ger (princip 5, determinism), men bara om räkningen blir exakt
  densamma, och den är svårare än den låter: klientens räkning är motorns egen tabell (ett per
  instruktion, noll för några, och ett per byte när minne kopieras), den står inte i specen, och den
  kan ändras när motorn uppdateras. Klienten gör dessutom om vissa decimaltal till en enda form för
  att allt ska bli lika; det gör inte webbläsaren.
- Att köra sidan vid sidan av resten och stoppa den efter en viss tid. Enklare, och det räcker för
  att en sida inte ska hänga fliken, men två datorer ger då inte säkert samma bild.

Konformanssviten kräver inte samma räkning: den kräver samma bild och samma beskrivning, och låter
en annan klient mäta sina 8 ms på sitt sätt.

## Säkerheten blir en webbsidas

I den egna klienten sitter allt förtroende i signaturen, aldrig i en server (SPEC §17): klienten är
ett program användaren själv har hämtat, och det kontrollerar varje sida.

I webbvisningen är det sajten som serverar programmet som ska kontrollera sajtens sida. Då
kontrollerar ingen: den som kan byta ut sidan kan byta ut programmet också. Signaturen, kontrollen
mot DNS, nyckelloggen, det begränsade läget och frågorna om vad en sida får göra skyddar då
ingenting. Det som skyddar är det som skyddar varje webbsida: den krypterade anslutningen och
webbläsarens egna gränser mellan sajter.

Därför två saker:

- **Webbvisningen ska inte kallas en Vy-klient.** Flera meningar i specen kan inte hålla i en
  webbläsare (SPEC-9.1.1, 7.4.5, 7.5.1, 9.5.3, 10.2.1 och den frysta F.3.1). Den är en bättre reserv
  än dagens text, och sajten säger till besökaren att den egna klienten finns.
- **Inget lösenord till Vy-ID skrivs i webbvisningen.** Sajten väljer programmet som tar emot
  lösenordet, och ur lösenordet kommer nyckeln som öppnar hela identiteten. En enda oärlig eller
  hackad sajt kunde då vara besökaren överallt. Utan plånbok är besökaren i webbvisningen okänd.

## Plånboken

En webbsida kan inte hålla en nyckel som gäller på en annan sajt: det är webbläsarens hela poäng.
Ett tillägg kan. Plånboken håller identiteten, visar frågan i sitt eget fönster där sidan inte kan
rita, signerar intyget för just den sajten och just den frågan (`docs/identitet/README.md`), och
lämnar bara intyget till sidan.

Det som inte är visat:

- **Vilka tillstånd den behöver.** I Firefox kan en sida inte tala med ett tillägg om inte
  tillägget kör kod i sidan, och det kräver tillstånd att läsa sidor. Kryptoplånböckerna ber om
  det för alla sajter.
- **Om butikerna släpper igenom den.** Mozillas regler förbjuder tillägg som ger webbsidor
  uppgifter som känner igen en användare mellan besök. En plånbok som frågar varje gång är kanske
  något annat, men det avgör Mozilla. Fråga dem innan något byggs.
- **Telefonen.** Utan tillägg ingen plånbok där.

## `vy://`-länkar

Varken en webbsida eller ett tillägg kan ta emot `vy://`. Den enkla vägen är en annan, och den hör
inte till webbläsaren: den egna klienten kan anmäla sig hos Windows, macOS och Linux som det program
som öppnar `vy://`. Då öppnar ett klick på en sådan länk klienten, i vilken webbläsare som helst.
Det gör klienten inte i dag, och det är litet att bygga.

## Steg

| | Vad | Klart när |
| --- | --- | --- |
| W0 | Ett prov som svarar på tre frågor | vi vet om bränslet går att räkna till samma tal som i klienten, hur fort ritkoden går i en webbläsare, och om reglerna för anropen går att lösa från motorn |
| W1 | Webbvisningen ritar: referenssidorna utan `net` | samma bilder som guldbilderna, i en webbläsare utan fönster som ett test kör |
| W2 | `vy-serve` serverar webbvisningen under `/webb/<sida>`; tangenter, mus och fokus, i begränsat läge (`docs/webb/W2.md`) | Hopp går att spela på www.vyber.se/webb/hopp i Chrome och Edge |
| W2b | Text och `net` (kom med W4), ljud (W3) och `storage` (`docs/webb/W5.md`) | Kanban och Kalkyl går att använda |
| W3 | 3D-lagret och låst mus | Arena går att spela i en flik i Chrome, Edge och Firefox på dator |
| W4 | Arena: låst mus och ljud (A), `net` till sajtens egna rum (B), Vy-ID på sajtens egna sidor (C) (`docs/webb/W4.md`) | Arena går att spela på www.vyber.se/webb/arena i Chrome och Edge, som gäst och inloggad |
| W5 | Det en sida sparar, i webbläsaren (`docs/webb/W5.md`) | lägret i ett spel finns kvar när fliken laddas om |
| W6 | Handkontroll, och en ritad på en pekskärm (`docs/webb/W6.md`) | ett spel med ABI 1.9 går att spela på en telefon |
| W7 | Safari på dator | när ägaren vill betala för Apples program |
| – | Plånboken, efter besked från butikerna (tidigare W4) | ett konto, flera sajter, en fråga per sajt |

Vid sidan av: klienten anmäler sig för `vy://` hos systemet.

W0 är gjort (2026-12-17): svaren, mätningarna och förslaget till W1 står i `docs/webb/W0.md`.
W2 är byggt på grenen `webb-w2` (2026-12-18): vad som skiljer sig från planen och vad som mättes
står sist i `docs/webb/W2.md`, och meningen i specen är SPEC-7.2.3. Om Railways bygge av bilden
håller syns först när grenen är på `main`.
W3 är planerat och dess första steg byggt på grenen `webb-w3` (2026-12-19): 3D-sidorna ritas med
WebGL 2 av fönstrets GPU-väg (`docs/webb/W3.md`). Planen tar inte Arena: den begär `net` och
`identity`, som webbvisningen inte beviljar (SPEC-7.2.3).
W4 är planerat på grenen `webb-arena` (2026-12-19), efter ägarens "Ja, Arena": Arena i
webbvisningen, med nätet bara till sajtens egna rum och Vy-ID bara på sajtens egna sidor, med en
webbnyckel som VyberWeb kopplar och inget lösenord i webbläsaren (`docs/webb/W4.md`). Steg A, låst mus
och ljud (W3:s steg 2 och 3), är byggt med meningarna SPEC-7.2.4 och SPEC-7.2.5, och steg B, nätet
till sajtens egna rum och text, med SPEC-7.2.3 (webbvisningens läge) och SPEC-7.2.6: Arena spelas där
som gäst. Efter granskning 0145 ges nätet bara till en sida vars signatur håller under sajtens
nyckelfil, och en sida vars namn eller origin inte ger några rum körs utan nätet i stället för att
vägras. Steg C, Vy-ID på sajtens egna sidor med en webbnyckel som VyberWeb kopplar på sidan
`koppla`, är byggt med SPEC-7.2.7; sajten behöver ägarens nyckel `VY_WEBB_ISSUER_KEY` för det
(`docs/identitet/README.md`).

Varje steg är en egen PR med egna tester. Inget av det rör ABI:t eller specens frysta delar. W2
behöver mer än en mening i specen: vad en server svarar en webbläsare, och att webbvisningen inte
är en klient. Webbvisningen blir också projektets första JavaScript, och den drar in nya beroenden
som ska motiveras var för sig.

## Det som inte går, eller blir sämre

- **Ctrl-tangenter i ett spel.** I ett fönster stänger Ctrl+W fliken, vad sidan än vill. Chrome och
  Edge lämnar ut tangenten i helskärm, så där går webbvisningen till helskärm när ett av sajtens spel
  låser musen (SPEC-7.2.15), och Ctrl+W är spelets. I helskärm stänger Ctrl+W inte fliken, inte heller i
  spelets meny. Kom helskärmen med F11 gäller det från det första trycket på sidan. Den som lämnar helskärmen, med knappen eller genom
  att hålla Escape, får vara i fönstret, också nästa gång; då frågar webbläsaren innan fliken stängs.
  Firefox och Safari lämnar inte ut tangenten alls: där är frågan det enda skyddet.
- **iPhone och iPad.** Safari där har ingen låst mus, så Arena går inte att spela. Sidor utan 3D
  och låst mus går. Sedan W6 ritar webbvisningen en handkontroll på en pekskärm, för sidor med
  ABI 1.9 eller senare; det är inte prövat på en riktig iPhone.
- **Fart.** Ritkoden körs i WebAssembly i stället för direkt på processorn. Det är långsammare, hur
  mycket vet ingen förrän W0. 3D-lagret ritas av grafikkortet som förut.
- **Storlek.** Webbvisningen med typsnitt blir några megabyte att hämta första gången.
- **Varje sajt har sin egen kopia** av webbvisningen, som kan vara gammal.

## Vad det kostar i pengar

- Chromes butik: en engångsavgift för ett utvecklarkonto.
- Apples program: 99 dollar om året, samma medlemskap som behövs för att signera klienten för Mac.
- Mozillas butik: ingen avgift. Edge har en egen butik med egna regler, som inte är lästa här.

## Vad ägaren behöver bestämma

1. Om det räcker att webbvisningen är så säker som en vanlig webbsida, när den egna klienten finns
   för den som vill ha mer.
2. Om webbvisningen är värd att bygga nu, eller efter Vy-ID steg 2. Mitt förslag: W0 nu, ett litet
   prov, och resten efter steg 2.
3. Om Safari ska med.

## Källor

- Chrome Web Store, krav på tillägg (Manifest V3):
  <https://developer.chrome.com/docs/webstore/program-policies/mv3-requirements>
- Chrome, om kod som hämtas utifrån (WebAssembly räknas dit):
  <https://developer.chrome.com/docs/extensions/develop/migrate/remote-hosted-code>
- Mozilla, regler för tillägg: <https://extensionworkshop.com/documentation/publish/add-on-policies/>
- Apple, att dela ut ett Safari-tillägg:
  <https://developer.apple.com/documentation/safariservices/distributing-your-safari-web-extension>
  och att paketera utan Mac:
  <https://developer.apple.com/documentation/safariservices/packaging-and-distributing-safari-web-extensions-with-app-store-connect>
- Adresstyper en webbsida får ta emot (`web+`):
  <https://developer.chrome.com/docs/web-platform/best-practices/url-protocol-handler>
- Adresstyper i ett tilläggs manifest, Firefox:
  <https://developer.mozilla.org/docs/Mozilla/Add-ons/WebExtensions/manifest.json/protocol_handlers>
  och Chromium (avstängt tills man själv slår på det, sedan Chrome 146, mars 2026):
  <https://blogs.igalia.com/jfernandez/?p=1961>
- Ruffle i Chromes butik:
  <https://chromewebstore.google.com/detail/ruffle-flash-emulator/donbcfbmhbcapadipfkeojnmajbakjdc>
- Fler källor, och vad som inte gick att kontrollera, står i granskningen
  (`docs/reviews/0067-webb-forstudie.md`).

Lästa 2026-12-10. Reglerna ändras; läs om dem innan W4.
