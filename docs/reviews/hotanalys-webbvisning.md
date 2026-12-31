# Hotanalys: webbvisningen (W1 till W4)

Skriven av byggagenten före koden, som granskningarna 0067 och 0120 bad om. Webbvisningen är Vys
kärna i en vanlig webbsida, så att den som öppnar www.vyber.se i en webbläsare får sidan och inte
bara textreserven (`docs/webb/README.md`). Provet W0 visade att det går (`docs/webb/W0.md`). Den här
sidan säger vad som kan gå fel när provet blir något som körs på riktigt, och vad som ska hindra det.
Den rör inte ABI:t och ingen fryst del av specen.

Läget för varje begränsning står i tabellen sist: "grön" finns och är grön, "W1 punkt N" kommer i
den punkten av W1-listan i `docs/webb/W0.md`.

## Vad

En webbsida på sajtens egen origin hämtar två program och kör dem i webbläsaren:

- **Kärnan** (Rust byggt för wasm32): klientens regler för anropen (`vy-runtime`), dess kontroll av
  sidans program, omskrivningen som räknar bränslet, och `vy-render` med typsnitten.
- **Sidans program**, omskrivet av kärnan innan det körs, så att det räknar sitt bränsle, ger
  klientens NaN-bitar och inte kan växa förbi sitt `memory_max`.

Mellan dem står limmet i JavaScript. Det ger sidan bara `vy.*`, och varje sådan funktion är ett
anrop av kärnans regler. Bilden läggs på en canvas.

Sedan W1 ("läsa hela paketet") läser kärnan det signerade paketet som sajten serverar, med
manifestet, modulen och resurserna (bilder och typsnitt). Den använder klientens egen kod ur
`vy-manifest` byggd för wasm32 och prövar signaturen mot sajtens `/.well-known/vy-key`. Se
avsnittet om paketet nedan.

Sedan ABI 1.10 hämtar webbvisningen inte längre ett helt paket utan manifestet och sedan varje fil för
sig (SPEC-7.3.3). Kärnan prövar dem som klienten prövar samma form, och det nya står i
`hotanalys-filer-medan-sidan-kors.md`.

W1 ritar referenssidorna utan `net`. Inget `storage`, inget urklipp, ingen identitet och inga brev.
W2 (`docs/webb/W2.md`) låter `vy-serve` servera webbvisningen på sajten, under `/webb/<sida>`, med
tangentbord, mus och fokus. Den beviljar fortfarande ingen capability. Det som är nytt i W2 står i
avsnitten "W2: …" nedan. W3 (`docs/webb/W3.md`) ritar 3D-sidorna med webbläsarens WebGL 2; det står
i avsnittet "W3: …". W4 (`docs/webb/W4.md`) tar Arena till webbvisningen i tre steg: steg A, låst
mus och ljud (W3:s steg 2 och 3), står i avsnittet "W4 steg A: …", och steg B, `net` till sajtens
egna rum och text från tangenterna, i "W4 steg B: …", och steg C, Vy-ID på sajtens egna sidor med
en webbnyckel som VyberWeb kopplar, i "W4 steg C: …".

## Vem kan missbruka

1. **Sidan**, en publicerad sida som gör fel eller vill illa. Den kan be om allt ABI:t låter den be
   om, i vilken ordning som helst, med vilka längder och pekare som helst. Den vill hänga fliken,
   äta minne, få kärnan att läsa eller skriva fel byte, ta sig ut till JavaScript, eller se vilken
   dator den kör på.
2. **Sajten**, eller den som har tagit över dess server, bygge eller lagring. Den väljer limmet och
   kärnan som besökaren kör.
3. **En annan sajt.** Den kan lägga webbvisningen i en ram, länka till den med egna parametrar, eller
   försöka få den att köra ett paket härifrån under vyber.se:s origin.
4. **Nätet mellan besökaren och sajten.**

## Hur begränsas det

### Säkerheten är en webbsidas, inte klientens (2, 4)

I klienten sitter förtroendet i signaturen och i klienten, som användaren själv har hämtat
(SPEC §17). I webbvisningen serverar sajten både sidan och programmet som skulle kontrollera den.
Den som kan byta sidan kan byta kontrollen. Signaturen, kontrollen mot DNS, det begränsade läget och
frågorna om tillstånd skyddar då ingenting mot sajten. Det som skyddar besökaren är det som skyddar
varje webbsida: TLS, webbläsarens sandlåda och gränsen mellan origins.

Därför:

- **Webbvisningen kallas inte en Vy-klient**, och sidan säger att VyberWeb finns för den som vill ha
  mer. Flera meningar i specen kan den inte hålla (SPEC-9.1.1, 7.4.5, 7.5.1, 9.5.3, 10.2.1, F.3.1).
- **Ingen hemlighet i webbvisningen.** Inget lösenord till Vy-ID, ingen nyckel, inga brev. Sajten
  sätter inga kakor som något på sajten litar på, så att ett fel i limmet inte ger mer än sidan har,
  och sidans anrop till sina rum görs utan kakor (W4 steg B).
- **Nätet:** HTTPS med HSTS, som resten av sajten. Inget mer kan göras här.

Kontrollerna nedan skyddar besökaren mot **sidan** (1) och mot **andra sajter** (3), inte mot sajten
(2). De ska vara lika hårda som klientens ändå: samma regler ska ge samma bild, och en sida som
hänger en flik är lika illa i båda.

### Sidan kommer inte åt något utom sina anrop (1)

Granskning 0120, fynd 5, håller: sidan får bara `vy.*`. ABI-kontrollen vägrar en import utanför
`vy`, ett importerat minne och en startfunktion; omskrivningen vägrar undantag, så att sidan inte
kan fånga limmets stopp och köra vidare. Sidan och kärnan är två instanser med var sitt minne.
Kärnan läser och skriver sidans minne bara genom de två funktionerna nedan.

### Fynd 1: kopieringen per anrop (1)

I W0 kopierade limmet allt ett anrop pekade på innan regeln kördes, med slutet på sidans minne som
enda gräns, och för 0 bränsle. `log(1, 0, 0x7fffffff)` kopierade 16 MiB.

- **Reglerna läser och skriver sidans minne genom två funktioner**, `PageMemory::read` och
  `PageMemory::write` i `vy-runtime`, och får aldrig minnet helt. Regeln prövar sitt tillstånd och
  sitt tak först; `slice` frågar minnet om exakt `len` byte, och bara när `len` är under taket.
  Limmet kopierar alltså bara det en regel ber om, efter tak och tillstånd. Det största taket är en
  modell för `m3_model`, omkring 8 MiB, och kopian släpps när anropet är klart. Kärnan håller ingen
  spegel av sidans minne.
- **En läsning före en vägran var obetald, och rättas före W2.** Några regler läste först och
  vägrade sedan av ett annat skäl utan att ta betalt. Det gällde **klienten också**, men i
  webbvisningen är varje läsning en kopia, så där var det större (granskning 0122, fynd 1):
  - `snd_sample` som vägras med `E_QUOTA` kopierade 4 194 304 byte för 0 bränsle, det största
    fallet;
  - `state_put` som vägras med `E_QUOTA` kopierade upp till 1 MiB. 1 000 sådana anrop i en frame
    kostade 13 002 bränsle och tog 27 ms i klienten (felsökningsbygge), alltså minuter innan den
    hårda gränsen stoppar framen;
  - mindre: `msg_seal` och `msg_open` (upp till 40 KiB) före `E_RATE`, `dl_text` (64 KiB) när
    framens text är full.

  Rättningen (SPEC-9.3.8, grenen `webb-lasbransle`) har två delar. Det ett anrop kan nekas för av
  längderna och id:n ensamma prövas innan de byte det gäller läses: ljudets och lagringens kvot,
  ett tak, en modell som inte lever, ett urklipp värden inte har. Det ett anrop läser före en sådan
  prövning betalas: lagringens nyckel, som kvoten behöver, och adressen i `fetch_begin`, vars egna
  prövningar kommer före kroppens tak. Ett ljud över kvoten läses alltså inte alls, som
  SPEC-9.3.5 och den frysta SPEC-F.2.2 ("utan kopia") säger. Det som bara kan avgöras av byten
  själva betalas: `slice` räknar varje byte den läser, och anropet betalar minst 1 bränsle per
  läst byte (`FUEL_PER_READ_BYTE`), nekat eller inte. **Rättningen ska vara inne innan
  webbvisningen kör sidor på sajten (W2).**

### Fynd 2: `memory_max` över taket (1)

W0:s kärna tog ett `memory_max` som klienten vägrar, och sidan i webbläsaren tog talet ur
manifestet utan att pröva det. Med 65 536 sidor kan sidans minne växa till 4 GiB.

- **Samma kod prövar talet:** ordningen sidan anropas i, och laddningen, ligger i `vy-runtime`
  bakom ett gränssnitt för motorn, och laddningen vägrar 0 och allt över 4 096 sidor
  (SPEC-8.1.3) innan en motor ens får sidan. Webbvisningen får alltså ingen egen kopia av `load`.
- **Omskrivningen sätter minnets `max` till `memory_max`**, så att en `memory.grow` förbi det ger
  -1 som i klienten.
- Med 4 096 sidor är sidans minne högst 256 MiB. Kärnans eget (typsnitt, avkodade bilder, listan
  på högst 32 MiB, modellerna på högst 64 MiB) har samma tak som i klienten.

### Fynd 3: signalerande NaN genom JavaScript (1)

Ett `f32` som sidan skickar till ett anrop blir ett tal i JavaScript och sedan `f32` igen, och ett
signalerande NaN blir tyst på vägen (0x7fa00001 blir 0x7fe00001). Klienten skriver sidans bitar i
listan, så listorna skilde sig, mot princip 5.

- **Omskrivningen skickar `f32` som bitar:** varje import med `f32` får i sidans program en liten
  funktion som gör `i32.reinterpret_f32` och anropar limmet med `i32`. Limmet ser aldrig ett
  `f32` från sidan. Inget anrop returnerar `f32`. Det enda `f32` som går åt andra hållet är
  fönstrets skala till `vy_init` och `vy_resize`, som kommer från värden och aldrig är NaN.

### Fynd 4: var sidan stoppas (1)

Wasmtime prövar bränslet direkt efter varje kopiering eller fyllning av minne som inte är liten,
och efter en `memory.grow` som lyckas. W0:s omskrivning lade till kostnaden men prövade först vid
nästa funktion eller slinga, så en `memory.fill` på 65 miljoner byte gick förbi taket och nästa
anrop kördes med 0 bränsle kvar. Med `storage` vore det en skrivning som klienten aldrig gör.

- **Omskrivningen prövar där wasmtime prövar**, efter samma instruktioner, och stoppar sidan där.
- **Prislistan låses med ett test i klienten:** omskrivningen körs på varje referenssida, och på en
  konstgjord modul med varje sorts instruktion, kopiering, fyllning och `memory.grow` som lyckas och
  misslyckas, och dess tal jämförs med wasmtimes eget, för `vy_init` och för varje frame och
  händelse. Byter klienten version av wasmtime och listan ändras, fäller testet bygget i stället för
  att två program ger olika tal.
- **Omskrivningen räknar bara det den känner** (granskning 0125, fynd 1). En storlek som cranelift
  ser som en konstant på högst 128 betalas med instruktionerna och prövas inte efteråt; ser
  omskrivningen en konstant där cranelift inte gör det, betalar sidan för lite. Den följde inte
  `br_on_null` och `br_on_non_null`, och en sida kunde fylla 1,2 GiB för 2 107 bränsle. Nu följer den
  varje hopp och ser en slinga som cranelift (inget är en konstant i den förrän det satts där). Efter
  en instruktion den inte känner tar den ingenting som en konstant, och den vägrar varje instruktion
  utanför åtta förslag och varje hopp, block, anrop eller retur som den inte listar, efter
  wasmparsers egen tabell. En ny instruktion vid nästa uppgradering av wasmparser vägras alltså i
  stället för att räknas som rak kod.
- **Där omskrivningen och wasmtime skiljer sig** (granskning 0126, fynd 1). Omskrivningen följer
  lokalerna och värdet som instruktionen närmast före lämnar; cranelift följer varje värde på
  stacken. En storlek på högst 128 som når en kopiering, fyllning eller `memory.grow` på annat
  sätt är en konstant för cranelift men inte för omskrivningen: under andra värden, genom ett tomt
  `block`, eller genom en lokal efter arbetets tak (nedan). Det gäller före taket också.
  - wasmtime tar betalt före instruktionen och prövar inte efteråt. Omskrivningen tar betalt efter
    den och prövar där.
  - En kopiering eller fyllning kostar lika mycket båda vägarna, men prövas tidigare i webbvisningen.
    Ett anrop som slutar högst så mycket över den hårda gränsen släpps igenom av klienten och stoppas
    av webbvisningen.
  - En `memory.grow` av en sådan storlek som misslyckas kostar sina sidor i klienten (högst 128),
    men inget för sidorna i webbvisningen. Klienten tar inte heller betalt för sidorna när en
    `memory.grow` med en storlek cranelift inte ser som konstant misslyckas. Sidan kan alltså inte
    göra något i webbvisningen som den inte kan i klienten, och en misslyckad `memory.grow` gör
    inget arbete.
  - Webbvisningen är alltså den strängare, utom för den misslyckade `memory.grow`.
    `review_0126_where_the_rewrite_and_wasmtime_differ` låser alla tre mot wasmtime. Att följa hela
    stacken som cranelift skulle kräva att omskrivningen kände varje instruktions in- och utdata,
    och ett fel där vore ett hål åt andra hållet.

### Huvudtråden eller en Worker (1)

I W0 körs sidan på webbsidans huvudtråd. Bränslet stoppar en sida som räknar för länge vid den
hårda gränsen, 64 miljoner enheter, omkring 64 ms. Det får fliken att hacka men inte hänga, och
ritningen (3–10 ms per bild i W0) tävlar ändå med besökarens klick. Det som hänger fliken är arbete
som bränslet inte mäter: läsningen före en vägran ovan tog två minuter, och ett fel i omskrivningen
eller kärnan kan ta hur lång tid som helst. Så länge går fliken inte att rulla, klicka i eller
stänga.

- **Sidan och kärnan körs i en dedikerad `Worker`** (byggt i W1 punkt 7: `openWorkerPage` och
  `web/vy-webb-worker.mjs`). Huvudtråden kör aldrig kärnan, omskrivningen eller sidan. Den skickar
  varje anrop som ett meddelande, ett metodnamn ur en fast lista, och ritar pixlarna som kommer
  tillbaka (utan kopia) med `putImageData`. Det som bara finns på huvudtråden (det dolda textfältet
  för text, urklipp, låst mus) blir meddelanden när W2 och W3 behöver dem.
- **Worker:n avslutas med sidan:** vid `close()`, när klockan går ut och när laddningen misslyckas
  (granskning 0126, fynd 3). En sida som kärnan vägrar lämnar ingen Worker efter sig.
- **En klocka på huvudtråden som sista skydd:** svarar Worker:n inte inom 2 sekunder på ett anrop
  (30 när sidan ritas med WebGL 2, se W3), eller inom 10 sekunder när sidan laddas (kontroll, omskrivning, kompilering, start), avslutar
  huvudtråden den (`terminate`) och säger att sidan stoppades. Provet visar det på en statusrad,
  och webbvisningen ska visa textreserven när W2 serverar den. Klockorna kan göras kortare för ett
  test men aldrig längre. Bränslet är gränsen som ger samma utfall överallt; klockan finns för
  arbete som bränslet inte mäter och för ett fel i omskrivningen eller i kärnan.
- Ingen `SharedArrayBuffer` och inga trådar: sidan har ingen klocka finare än den värden ger.

### Omskrivningens eget arbete (granskning 0125, fynd 5)

Omskrivningen arbetar innan sidan körs, och det arbetet mäter inget bränsle. Den följde varje lokal
genom varje hopp, och efter rättningen av slingorna sparade den en kopia av alla lokaler för varje
väg tillbaka. En sida på 8 KB tog 2,3 GB och 6 s, och en på 8 MiB hade kunnat ta minuter. Den lade
också till fyra lokaler, så en funktion med fler än 49 996 vägrades av webbläsaren men togs av
klienten.

- **Bara de lokaler som kan bli en storlek följs:** de som läses precis före en kopiering,
  fyllning eller `memory.grow`, och de som kopieras till dem. Vägarna tillbaka till en slinga slås
  ihop när de kommer.
- **Arbetet har ett tak:** en miljon enheter för en funktion och 16 miljoner för en modul. Över
  taket tas ingen lokal som konstant, och varje storlek betalas med sin verkliga storlek efter
  instruktionen. Där cranelift ser en konstant skiljer det sig från wasmtime så som står under
  fynd 4 ovan. Vad omskrivningen håller är aldrig mer än vad den har arbetat, högst 16 MiB. De
  28 sidorna i `target/wasm` ligger långt under (som mest 89 000 enheter i en funktion) och skrivs
  om till samma byte som före rättningen.
- **En funktion med fler än 49 996 lokaler** får omskrivningens fyra värden i globaler i stället
  för i lokaler, och körs i webbläsaren som i klienten.
- **En känd skillnad: globalerna** (granskning 0126, fynd 2). En modul får ha 1 000 000 globaler i
  klienten och i en webbläsare. Omskrivningen behöver två egna, räknaren och dess gräns, och fyra
  till för en funktion med fler än 49 996 lokaler. Räknaren måste vara en global som limmet läser.
  En sida som har för många globaler för att de ska få plats tas av klienten men vägras av
  webbvisningen, med skälet "the web view cannot show this page". En sida behöver aldrig så många.
- Klockan i Worker:n är skyddet för det som ändå tar för lång tid, till exempel webbläsarens egen
  kompilering av en sådan sida.

### `openPage({ fuel: false })` följer inte med (1)

W0:s lim har ett val som kör sidan utan omskrivning, för att mäta vad omskrivningen kostar. Då
finns varken bränsle, minnestak eller NaN-val.

- **Limmet har ingen väg förbi omskrivningen.** Det instansierar bara de byte kärnan har skrivit om,
  och `openPage` vägrar val den inte känner. Sedan granskning 0125 (fynd 3) finns inte heller valet
  att låta bli att skriva om NaN, och limmet tar den hårda gränsen från kärnan i stället för att ha
  en egen. Vad omskrivningen kostar mättes i W0 (`W0.md`).

### En CSP för sidan som serverar webbvisningen (1, 3)

Dagens HTML från `vy-serve` har ingen JavaScript och en CSP som säger det (`CSP_HTML`:
`default-src 'none'`, egna bilder och egen inbäddad stil). Webbvisningens sida behöver skript och
WebAssembly, men inget annat:

```
default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self';
connect-src 'self'; style-src 'self'; img-src 'self';
base-uri 'none'; form-action 'none'; frame-ancestors 'none';
require-trusted-types-for 'script'
```

- `script-src 'self'` utan `'unsafe-inline'`: allt skript ligger i egna filer (W0:s `index.html` har
  ett inbäddat skript, som flyttar ut). `'wasm-unsafe-eval'` behövs för att kompilera WebAssembly;
  det tillåter ingen `eval` av JavaScript.
- `connect-src 'self'`: kärnan, typsnitten och paketen hämtas från sajten själv. Inget annat.
- `frame-ancestors 'none'`: ingen annan sajt kan lägga sidan i en ram och lura fram ett klick.
- `require-trusted-types-for 'script'`, där webbläsaren har det: en tilldelning till `innerHTML` i
  limmet blir ett fel. Limmet skriver bara text (`textContent`).
- Dessutom: `X-Content-Type-Options: nosniff`, `Cross-Origin-Opener-Policy: same-origin`,
  `Cross-Origin-Resource-Policy: same-origin` på kärnan och paketen, `Referrer-Policy: no-referrer`
  (som SPEC-7.5.1 i klienten), och `Permissions-Policy` som stänger kamera, mikrofon, plats och
  liknande.

### Bara sajtens egna sidor (3)

En webbvisning på www.vyber.se som kör ett paket från en annan sajt ger det paketet vyber.se:s
origin: dess lagring, dess server. Därför tar webbvisningen sidans namn ur den adress den själv
laddades från, aldrig ur en parameter eller en annan adress, och hämtar paketet med `connect-src
'self'`. En annan sajt kan länka till en sida på www.vyber.se, inte få en egen sida körd där.

### Ett paket läst i webbläsaren (1, 2, 4)

**Vad.** Webbvisningen hämtar sidans paket och sajtens `/.well-known/vy-key` från sin egen origin
(`connect-src 'self'`) och ger båda till kärnan, i Worker:n. Kärnan läser paketet med klientens
`Package::unpack`, samma funktion som klientens `Fetcher` anropar. Den gör ingen kopia i JavaScript
och använder `vy-manifest` byggt för wasm32, zstd:s C-kod inräknad, kompilerad med clang. Kärnan
prövar sedan signaturen med `Manifest::verify` och startar modulen med det manifestet säger: hash,
ABI, `memory_max` och resurserna med sina bildstorlekar, som klientens fönster ger dem till en
flik.

**Vem kan missbruka.** Sidans utgivare (1) kan skriva ett paket som ska få kärnan att packa upp
för mycket, läsa fel eller tro på fel manifest: en zstd-bomb, poster i fel ordning, för långa
resurser, CBOR som inte är kanonisk, en okänd capability, en bild eller ett typsnitt som är fel
byggt. Den som har tagit över sajtens lagring (2) eller nätet utan TLS (4) kan byta paketet eller
nyckelfilen.

**Hur det begränsas.**

- **Samma vägran som klienten, med samma text.** Kärnan vägrar det `Package::unpack` vägrar:
  - zstd som inte går att läsa eller som packar upp till mer än `MAX_PACKAGE_BYTES` (taket gäller
    medan den packar upp);
  - tar med fel poster;
  - ett manifest som inte går att avkoda, utan signatur eller med en okänd capability;
  - en modul eller resurs vars hash eller storlek inte stämmer.

  Texten är klientens (`package: …`).
- **Klientens tak, räknat som klienten räknar.** Limmet läser paketet och nyckelfilen som de
  strömmar in och slutar en byte efter klientens tak: 43 057 152 byte för ett paket, 16 KiB för
  nyckelfilen (`readCapped`). Kärnan vägrar ett paket över taket innan något packas upp, med
  klientens text ("body over 43057152 bytes"; klienten sätter adressen före). Nyckelfilen ges
  till kärnan som byte, prövas mot taket i byte och läses med `from_utf8_lossy`, ett BOM kvar,
  som klienten läser den. Ett test håller limmets och kärnans tak lika med klientens, och
  jämför klientens och webbvisningens svar för ett paket utfyllt till taket och förbi det, och
  för nyckelfiler med BOM, med ogiltiga byte och över taket (granskning 0128, fynd 1).
- **Signaturen prövas som vid ett första besök i klienten, utom DNS.** Ordningen är:
  osignerad, nyckelfilen, nyckeln i den, signaturen under nyckeln. **Webbläsaren kan inte göra
  DNS-halvan av SPEC-7.4.2 och SPEC-7.4.5**, att nyckeln också står i `_vy.<värd>`, eftersom en
  webbsida inte kan fråga DNS. Även en sida vars signatur håller är alltså inte bekräftad, och
  webbvisningen lämnar **aldrig begränsat läge i W1** (SPEC-7.4.3): ingen capability beviljas.
  Skälet visas som klienten visar sitt ("begränsat läge: …").
- **Nyckelloggen (SPEC-7.6.2) och pinnarna** hämtas och sparas inte. De kan bara lägga till skäl
  att begränsa en sida, och sidan är redan begränsad. Därför säger webbvisningen inte att bara
  DNS saknas, utan "webbvisningen kan inte bekräfta nyckeln (nyckelloggen, sparade nycklar och
  DNS prövas inte här)", också där klienten skulle säga "nyckeln saknas i nyckelloggen" eller
  "okänd nyckel för sajten" (granskning 0128, fynd 3).
- **En utbytt nyckelfil** på samma origin kan få ett förfalskat paket att se ut som signerat med en
  publicerad nyckel. Det är samma läge som klienten har vid ett första besök utan DNS, och sidan
  får ändå ingenting mer.
- **Allt detta körs i kärnan, i Worker:n.** Uppackning och avkodning sker i kärnans eget minne i
  wasm, och klockan stoppar en uppackning som tar för lång tid.
- **Vägen till capabilities i webbvisningen**, om den någonsin ska ge sådana (W3 eller senare),
  är att dela `vy-proto` bakom en funktion `net`, som `vy-runtime` delades bakom `wasmtime`. Då
  kan klientens förtroendebeslut och dess `grants` byggas för wasm32 utan `ureq` och `getrandom`.
  `getrandom` med `js` vore nya beroenden och används inte. Hur DNS-halvan skulle göras från en
  webbsida är en öppen fråga.

### Vad en server svarar en webbläsare (3)

I dag: en webbläsare (`Accept: text/html`) får HTML med sidans textreserv, utan skript, och
klienten får paketet eller manifestet för samma adress (SPEC-7.2.1); svaret har `Vary: Accept`.
Det står kvar i W2. Hotanalysen tänkte sig först att samma adress skulle ge webbvisningen. W2
väljer en egen adress, `/webb/<sida>`: den som inte kör skript, sökmotorer och skärmläsare får
samma sida som förut, och webbvisningen förväxlas aldrig med textreserven. `/<sida>` och
förstasidan får en länk "Öppna i webbläsaren" för de sidor webbvisningen kör. Det behöver en mening
i specen utanför de frysta delarna (§7.2), som förstudien säger.

### W2: vad sajten serverar (2, 3)

**Vad.** `vy-serve` serverar `/webb/<sida>`, en HTML utan skript och stil i sig, och filerna under
`/webb/assets/<v>/`: `viewer.mjs`, limmet, Worker:n, kärnan och stilen. `<v>` är de första 16
hextecknen av SHA-256 över filerna. Kärnan byggs i bildens byggstadie med clang och llvm ur bildens
Debian (`docs/webb/W2.md`).

**Vem kan missbruka.** Sajten själv (2), som alltid i webbvisningen. En annan sajt (3), med länkar
och ramar. Den som kan påverka bygget (2), genom paketen som byggstadiet hämtar.

**Hur det begränsas.**

- **Bara sajtens egna sidor.** `/webb/<namn>` svarar 404 för ett namn sajten inte publicerar.
  `viewer.mjs` tar sidans namn ur `location.pathname` och hämtar `/<namn>` och
  `/.well-known/vy-key` från samma origin (`connect-src 'self'`). Ingen parameter läses:
  `?package=` och `?page=` finns bara i provets `index.html`, som inte serveras.
- **CSP:n i avsnittet ovan**, nu skickad av `vy-serve` på `/webb/<sida>` och på filerna (en
  Worker lyder under den CSP dess skript kom med), med `style-src 'self'` utan `'unsafe-inline'`,
  och inget skript i HTML:en. `require-trusted-types-for 'script'` med `trusted-types vy-webb`:
  den enda policyn som får skapas är limmets, och den släpper bara igenom adressen till
  `vy-webb-worker.mjs` bredvid limmet. Ett inbäddat skript, `eval` och en Worker ur något annat
  vägras. Filerna under `/webb/assets/`, paketen och manifesten, modulerna och resurserna under
  `/_vy/` och nyckelfilen har `Cross-Origin-Resource-Policy: same-origin`, så en annan sajt kan
  inte bädda in kärnan eller läsa paketen genom en egen sida.
- **En version byts aldrig.** Filerna sparas i ett år (`immutable`) under sin version, och HTML:en
  (`no-cache`) namnger dagens. En rättning av limmet når besökaren vid nästa sidladdning; en gammal
  version kan inte blandas med en ny, eftersom filerna hänvisar till varandra inom samma `<v>`.
- **Bygget.** Byggstadiet installerar `clang` och `llvm` med apt ur bildens egen Debian, och lådorna
  för kärnan hämtas av cargo ur `Cargo.lock`, som för klienten. Inget av byggverktygen följer med
  till bilden, som är `FROM scratch`. Kärnan är ett program sajten skickar till besökaren; den är
  lika betrodd som sajten (se "Säkerheten är en webbsidas").

### W2: tangentbord, mus och fokus (1)

**Vad.** `viewer.mjs` tar `keydown`, `keyup`, pekarhändelser och hjulet på canvasen och skickar dem
som klientens händelser till Worker:n, ett meddelande per händelse ur en fast lista.

**Vem kan missbruka.** Sidan (1): den vill ha fler tangenter än sina, hålla kvar fokus, eller se
sådant webbläsaren vet om användaren.

**Hur det begränsas.**

- Limmet skickar bara det klienten skickar: `KeyboardEvent.code`, som kärnan slår upp i
  klientens egen tabell (`crates/vy-keys`, som `vy-shell` också använder) och ger sidan som HID-kod,
  modifierarbitarna, pekarens läge i logiska bildpunkter och hjulets steg. En tangent tabellen inte
  har når ingen sida. Inget annat ur webbläsarens händelser når sidan, inte tidsstämplar, inte
  `key` med tecknet, inte tryck eller lutning.
- Tab konsumeras av kärnan (SPEC-10.3.1) medan canvasen har fokus. Klientens egna genvägar
  (Ctrl eller Cmd med L, F, T, W, Tab, M, `+`, `-` och 0; Alt med pilarna åt sidan; F5, F11, F12)
  och F6 ger kärnan ingen sida, varken trycket eller släppet, och limmet hindrar aldrig webbläsaren
  i dem (granskning 0133, fynd 3). Användaren kommer alltid ur canvasen och fliken, och raden
  ovanför canvasen säger hur i varje bredd: F6 eller Ctrl+L, Cmd+L på en Mac.
- En levande sidas `random` är klientens ChaCha20 med en nyckel ur webbläsarens
  `crypto.getRandomValues`, ny för varje sida (SPEC-5.2.11, granskning 0133, fynd 1). Utan den
  visas ingen sida levande.
- Ingen text i W2 (`ime` beviljades inte); sedan W4 steg B får en sida som begär `ime` det tecken en
  tangent ger (avsnittet "W4 steg B"). Det som kräver en fråga till användaren finns inte i W2. Låst
  mus och ljud: avsnittet "W4 steg A" nedan (i W2 svarade `pointer_lock` att klienten inte kan
  låsa, SPEC-E.2.2, och inget ljud spelades).
- Sidor som begär `net`, `identity` eller `messaging` startades inte i W2; `/webb/<sida>` visar
  textreserven och säger att sidan behöver VyberWeb. Sedan W4 steg B gäller det bara `messaging` och
  `net` till en annan origin än sajtens egen.

### W3: 3D-lagret med WebGL 2 (1)

**Vad.** För en sida vars program importerar `dl_scene` flyttar `viewer.mjs` canvasen till Worker:n
(`transferControlToOffscreen`), och kärnan ritar den med fönstrets GPU-väg (`vy-render`, `gl.rs` och
`gl3d.rs`) genom webbläsarens WebGL 2. Kärnan importerar 76 funktioner ur modulen `webgl`, en per
anrop i `vy-render`:s GL-gränssnitt (`gles.rs`), och `vy-webb-gl.mjs` gör samma anrop i WebGL 2.

**Vem kan missbruka.** Sidan (1): den vill nå WebGL själv, ge grafikkortet mer än det klarar, läsa
något ur det, eller få Worker:n att stå still.

**Hur det begränsas.**

- **Sidan når inte WebGL.** Modulen `webgl` är kärnans importer, inte sidans: sidans program får
  bara `vy.*`, som förut (ABI-kontrollen vägrar allt annat). Shaderna är vägens egna texter. Sidan
  ger bara tal: listans `SCENE` och `MESH`, som `vy-dl` och `scene3d::layer` prövar som i klienten
  (SPEC-D.6.3), och modeller och bilder, som `m3_model` och `dl_mesh` prövar (SPEC-D.5.1,
  SPEC-D.5.4).
- **Mängden** är fönstrets: listans gränser (SPEC-D.4.3), modellernas (SPEC-D.4.4) och budgeten
  för lagret och 2D-delen (SPEC-D.4.1, SPEC-9.3.3). Grafikkortet får samma arbete som fönstrets för
  samma lista.
- **Ingenting läses tillbaka till sidan.** `readPixels` görs bara av vägens egna kontroller när den
  byggs (fyllningen och sprites, mot referensen), in i kärnans minne.
- **Webbläsarens gränser** gäller WebGL som för varje webbsida. En förlorad kontext ger ett GL-fel,
  och sidan stoppas med skälet; den ritas inte i mjukvara.
- **Klockan.** `gpu()` och varje anrop efter har 30 s i stället för 2 s: webbläsaren håller Worker:n
  medan drivrutinen kompilerar lagrets shaders och medan grafikkortet ritar bilderna före, i
  mjukvara sekunder. Sidans egen tid hålls av bränslet som förut, och huvudtråden står aldrig
  still: en sida som hänger kan ligga kvar i en halv minut, och fliken går att stänga.
- **CSP och Trusted Types** är oförändrade. `vy-webb-gl.mjs` är en fil till under
  `/webb/assets/<v>/`, importerad av limmet under `script-src 'self'`.

### W4 steg A: låst mus och ljud (1)

**Vad.** En levande sida som ber om låst mus (ABI 1.2) får webbläsarens Pointer Lock, och det den
spelar (ABI 1.3) hörs genom webbläsarens Web Audio (SPEC-7.2.4, SPEC-7.2.5). Kärnan håller sidan till
bilaga E och F som klienten, säger huvudtråden vad sidan bett om (`webb_host`), ger sidan
webbläsarens svar och rörelse (`webb_lock`, `webb_delta`), och blandar ljudet med fönstrets egen
blandning (`vy_audio::Mixer`, `webb_mix`). Huvudtråden (`viewer.mjs`) prövar det fönstrets process
prövar, ber webbläsaren om låset och spelar blandningen.

**Vem kan missbruka.** Sidan (1): den vill låsa musen utan att användaren har bett om det, hålla kvar
den, få tangenter som är användarens väg ut, se ut som webbvisningens rad, spela ljud utan ett tryck,
i en dold flik eller för högt, fylla minnet med ljud, eller lära sig något om användaren av hur ljudet
spelas.

**Hur begränsas det.**

- **Inget lås utan tryck.** Kärnans regel (SPEC-E.2.1) ger `E_GESTURE` utan ett tryck inom 1 s och
  efter det senaste släppet med `b` 1 eller 2. Huvudtråden prövar samma sak med de tryck den själv
  har lämnat (ett tryck räknas tills sidan har svarat på det och på ett släpp inom samma sekund), och att fliken visas och dokumentet har fokus, innan den ber webbläsaren (SPEC-E.2.7).
  Webbläsaren kräver dessutom sin egen gest. Allt som vägras ger `b = 3`.
- **Användaren kommer alltid ut.** Escape är webbläsarens och släpper låset; tangenten, dess
  upprepningar och dess släpp når aldrig sidan: `viewer.mjs` håller dem som `vy-shell` håller dem
  (`escape_held`), tills en ny Escape som inte är en upprepning, också när webbläsaren själv tog
  trycket (granskning 0144, fynd 3). Webbläsaren släpper låset när fönstret tappar fokus och när
  fliken döljs, och kärnan gör det för sidan när fliken döljs. En ny låsning kräver ett nytt tryck.
- **Raden.** Medan musen är låst säger raden ovanför canvasen "Musen är låst. Escape släpper den.".
  Sidan ritar bara i canvasen, men sidans namn, upp till 80 tecken, står i raden. Därför har orden om
  låset raden för sig medan musen är låst: märket, namnet, vägen ut ur canvasen och länken döljs, och
  orden bryts hellre på två rader än kapas. Namnet ger annars alltid plats först, med "…" (granskning
  0144, fynd 2). Webbläsaren visar dessutom sin egen rad om Escape.
- **Att lämna sidan under låset.** Ctrl+W, Ctrl+T och Ctrl+N är webbläsarens, utom i helskärm i Chrome
  och Edge, dit visningen går själv när en av sajtens egna sidor låser musen (SPEC-7.2.15, granskning
  0223): en sida under ett konto får det bara när
  användaren redan har gått till helskärm med F11, för en främmande sida ska inte kunna fylla skärmen utan
  att användaren har bett om det, och raden överst säger sajtens värd och hur man lämnar. Medan musen är låst,
  och medan en Ctrl är nere på en sida som har haft musen låst, avbryter visningen `beforeunload`, så att
  webbläsaren frågar innan fliken stängs eller sidan lämnas (SPEC-7.2.4). Utan låset frågas
  ingenting.
- **Tangenter under låset** är sidans som i klienten (SPEC-F.3.1, SPEC-11.3.7), utom Ctrl+M, som
  tystar sidan, och Meta, som inte är Ctrl. De tangenter webbläsaren aldrig lämnar till en sida
  (Ctrl+W, Ctrl+T, Ctrl+N) gör webbläsaren vad den vill med: sidan kan inte hindra någon från att
  stänga fliken.
- **Rörelsen** är webbläsarens `movementX` och `movementY`, summerade till en `POINTER_DELTA` före
  nästa frame som i klienten, och klick bär sidans mitt (SPEC-E.2.3). Sidan får inte veta var pekaren
  står medan musen är låst.
- **Inget ljud utan tryck.** Kärnans regel ger `E_GESTURE` (SPEC-F.2.5), och webbläsarens
  `AudioContext` görs först vid en gest i canvasen som webbläsaren räknar som en (inte Escape, inte
  ett finger som sätts ned), och återupptas vid nästa sådan gest så länge den inte går (granskning
  0144, fynd 4).
- **Fönstrets blandning och dess gränser.** Varje ljud och spelning prövas igen av `Mixer::add` och
  `Mixer::play` (SPEC-F.2.9): 256 ljud, 16 MiB, 32 som låter på en gång, styrkor och takt i sina
  intervall. Summan hålls till klientens egen ljudstyrka, halva utgångens fulla utslag
  (SPEC-11.3.6). Ett block av blandningen är högst en sekund, och huvudtråden köar högst 80 ms före
  det som hörs. Blandningen görs i Worker:n, där sidan också körs; huvudtråden håller därför själv
  varje prov till halva utslaget innan det spelas (`audioOut`, granskning 0144, fynd 6).
- **Tyst när sidan inte syns.** När fliken döljs eller dokumentet tappar fokus tystnar allt och
  fortsätter inte (SPEC-F.2.6): kärnan släpper rösterna, huvudtråden stoppar och kopplar loss det
  som är köat och släpper ett block som var på väg, och en dold flik tystas av kärnan vad limmet än
  säger. Knappen i raden och Ctrl+M tystar sidan; medan den är tystad köar huvudtråden ingenting,
  vad Worker:n än skickar.
- **Inget tillbaka till sidan.** Huvudtråden säger aldrig sidan något om ljudet; sidans svar är
  desamma hörd, tystad eller utan utgång (SPEC-F.2.7), och där ingenting spelas går tiden ändå
  (SPEC-F.2.8).
- **CSP:n är oförändrad.** Ingen `AudioWorklet` och inga nya filer.

### W4 steg B: nätet till sajtens egna rum, och text (1, 2, 3)

**Vad.** Webbvisningen beviljar `net` till en signerad sida vars `net` bara nämner webbvisningens
egen origin (`location.origin`), och då bara för anrop till sidans egna rum, `/_vy/room/<sida>/` och
ett led av högst 16 små bokstäver (SPEC-7.2.6). Sidan själv kör i Worker:n och når inget nät: kärnan tar sidans
anrop ur klientens regler (SPEC-5.2.7, SPEC-5.2.8, SPEC-9.3.1), släpper till huvudtråden bara de
till rummen, och huvudtråden gör dem med webbläsarens `fetch` (`pageFetch`) och ger svaret tillbaka
genom klientens ordning. En sida som begär `ime` får det tecken en tangent ger som `TEXT_INPUT`
(`textOf`). `identity` beviljas inte: Arena spelar som gäst. Webbvisningens läge är inte begränsat
läge (SPEC-7.2.3), och raden säger vad sidan får, rakt ut (`modeText`): "sidan når bara sina egna
rum och får text från tangentbordet här, och sparar inget", eller bara den ena delen, eller "får
inga behörigheter" för en sida som inte fått någon av dem (granskning 0145, fynd 3).

**Vem kan missbruka.** Sidan (1): den vill nå något annat på sajten (ID-tjänsten, förvaringen,
Brevs relä, en annan sidas rum), en annan sajt, eller samma server under ett annat namn; skicka
besökarens kakor med; följa en omdirigering bort; läsa svar större än klienten tar; belasta rummen;
få text som användaren inte skrev där. Sajten (2), som alltid. En annan sajt (3), som vill få en
sida härifrån att tala med sitt rum eller tvärtom.

**Hur begränsas det.**

- **Bara egna rum.** Kärnan släpper till huvudtråden bara ett anrop vars adress är
  `<origin>/_vy/room/<sida>/` och ett led av `a`–`z` (`room_path`), där origin är webbvisningens
  egen och sidan namnet i dess adress. Allt annat på sajten görs av ingen, och sidan får
  `FETCH_DONE` med `E_DENIED`: `..`, en fråga, en kodad bokstav, en annan sidas rum, ID-tjänsten,
  sajtens sidor. Huvudtråden prövar samma sak en gång till innan den gör något (`pageFetch`).
- **Bara egen origin.** `net` beviljas bara när varje origin i manifestet är webbvisningens egen;
  annars beviljas den inte alls, och `vy-serve` visar sidan inte i webbvisningen (`webb::fit_here`).
  Servern prövar mot det namn den är inställd att ha (`own_origin`: efter namnet får bara `:` och en
  port stå, så `https://[::1]evil.example` är ingen loopback; granskning 0145, fynd 2). Når en
  webbläsare sajten under ett annat namn körs sidan ändå, utan `net` (SPEC-7.2.3). Ett anrop till en
  annan origin, eller till samma server under ett annat namn, får `E_ORIGIN` av klientens regel innan
  något görs, och CSP:n (`connect-src 'self'`) stoppar ändå allt annat.
- **Bara en sida vars signatur håller** (granskning 0145, fynd 4, ägarens val genom granskaren).
  `net` beviljas bara när paketets signatur stämmer under en nyckel i sajtens nyckelfil
  (`Restriction::NotConfirmed`, `own_rooms` i kärnan). En osignerad sida, en vars signatur inte
  stämmer, en som är signerad med en nyckel sajten inte publicerar och en som laddas utan att
  nyckelfilen gick att hämta körs utan `net`. Klienten beviljar ingen capability alls i begränsat
  läge; webbvisningen kan inte bekräfta nyckeln mer än så (DNS och nyckelloggen prövas inte), men
  den ger inte heller nätet till ett paket som någon annan än nyckelns ägare har lagt på sajten.
  `ime` ges ändå: den ger sidan bara tecknet för en tangent som den redan ser som `KEY_DOWN`.
- **Ett namn eller en origin utan rum stoppar inget** (granskning 0145, fynd 1). Ett namn i en
  katalog (`docs/intro`), ett som inte är ASCII eller har ett kodat `/`, och en origin som klienten
  inte tar (webbvisningen över `http://` på ett lokalt nät) ger inga rum, och sidan körs utan `net`
  som i W2. Kärnan vägrar ingen sida för det (`webb_site` svarar inget), och huvudtråden vägrar inget.
- **Ett anrop som ingen svarar.** `pageFetch` ger upp ett anrop efter 30 s, svar och kropp
  (`AbortSignal.timeout`, `FETCH_TIMEOUT_MS`), med `E_NET`: klientens tid för hela anropet
  (`vy-proto`, `Options::new`). En server som aldrig svarar håller alltså en av sidans 64 platser
  (SPEC-9.3.1) lika länge här som i klienten, inte för alltid.
- **Inget följer med.** `credentials: 'omit'` (inga kakor), `referrerPolicy: 'no-referrer'`,
  `redirect: 'error'` (en omdirigering ger `E_NET`), `cache: 'no-store'` och `mode: 'same-origin'`.
  Svaret läses till klientens tak och en byte (64 MiB, `readCapped`), och kärnan svarar
  `E_TOO_LARGE` för det som är över.
- **Klientens gränser.** 64 öppna anrop och 256 MB i minuten (SPEC-9.3.1), adressens och kroppens
  tak (SPEC-9.3.2): det är klientens egna regler i kärnan. Rummen har sina egna gränser på servern,
  som för VyberWeb.
- **Rummet ser det det ser från VyberWeb**: en besökares adress och sidans anrop. Ingen kaka och
  inget annat från webbläsaren.
- **Text bara från tangenterna.** Ett enda tecken som inte är ett styrtecken, ur `KeyboardEvent.key`,
  för en tangent utan Ctrl, Alt och Meta som sidan får, medan canvasen har tangentbordet: ingen
  inklistring, ingen sammansättning. Kärnan tar bara ett sådant tecken, och bara för en sida med
  `ime`. Sidan ser redan samma tangent som `KEY_DOWN`.
- **Identitet beviljas inte.** En sida som begär `identity` får `E_DENIED`; Arenas fråga efter en
  nonce hos ID-tjänsten görs aldrig. Sedan steg C (nedan) gäller det en sajt som inte är sin egen
  ID-tjänst, saknar nyckeln för webbutfärdaren, eller en webbläsare som inte är kopplad.

### W4 steg C: Vy-ID på sajtens egna sidor, med en webbnyckel som VyberWeb kopplar (1, 2, 3)

**Vad.** På en sajt som är sin egen ID-tjänst, och har en nyckel för webbutfärdaren
(`VY_WEBB_ISSUER_KEY`), kan en webbläsare få vara användaren på sajtens egna sidor
(SPEC-7.2.7). Webbvisningen gör en Ed25519-nyckel med WebCrypto som inte går att läsa ut
(`extractable: false`) och sparar den i sajtens IndexedDB (`webId`, `idbStore`). Den ber
tjänsten om en kod (`webb-begin`, signerat med webbnyckeln); användaren skriver koden i VyberWeb
på sajtens sida `koppla` och godkänner den med `id_sign` som i dag (`webb-approve`, med ett intyg
med identitetens eget certifikat). Webbläsaren hämtar sedan webbcertifikat (`webb-cert`): `VYC1`
för webbnyckeln och kontot, från en egen utfärdare med en egen nyckel och värden `webb.<värd>`, ett
dygn åt gången, högst 30 dagar från godkännandet. När en sida frågar (`id_sign`) frågar
webbvisningen användaren i sin rad, efter att ha släppt musens lås med `b = 2`, och signerar
`VYA1` med webbnyckeln för `vy://` och tjänstens värd. Sidan når då också `/_vy/id/nonce` och
`/_vy/keep/<sida>/`. Användaren tar bort kopplingen i webbläsaren (Logga ut, `webb-end`) eller i
VyberWeb (`webb-list`, `webb-remove`).

**Vem kan missbruka.** Sidan (1): vill veta vem användaren är utan att fråga, få frågan besvarad med
ett tryck som var menat för något annat, nå något mer av tjänsten än noncen och sin egen förvaring,
eller få ett intyg som gäller någon annanstans. Sajten (2): den kan alltid ändra vad webbvisningen
gör, och är redan tjänsten. En annan sajt eller en angripare på nätet (3): vill använda ett
webbcertifikat, en webbnyckel eller en kod någon annanstans, lura en användare att godkänna en
främmande webbläsares kod, eller få plånboken i VyberWeb att lita på en webbnyckel för Brev.

**Hur begränsas det.**

- **Inget lösenord och ingen identitetsnyckel i webbläsaren.** Inget fält tar emot ett lösenord, och
  identitetens nyckel lämnar aldrig VyberWeb. Webbläsaren har bara sin egen nyckel.
- **Webbnyckeln går inte att läsa ut.** WebCrypto gör den med `extractable: false`; prövat i Node
  (`exportKey` vägras) och i Chrome (nyckeln i IndexedDB är `private`, `Ed25519`, inte
  `extractable`). Varje skript från sajtens origin kan använda den medan en sida är öppen, men CSP:n
  och Trusted Types släpper bara in sajtens egna filer.
- **Webbcertifikaten gäller bara hos tjänsten själv.** De har en egen utfärdare med en egen nyckel
  och värden `webb.<värd>`, som tjänsten inte publicerar på `/.well-known/vy-id`. En server med en
  släppt `vy-id` hittar ingen tjänst med det namnet och vägrar intyget (`Error::Issuer`), för en
  annan sajt och för den här, och en som listar webbnyckeln under tjänstens namn vägrar det också:
  certifikatet säger sin egen utfärdare. Tjänsten själv godtar det bara i `check` (och därmed i
  `/_vy/keep/`), bara för sin egen origin och bara medan kopplingen finns och kontot lever.
- **Det webbläsaren gör kopplar aldrig en webbläsare.** `webb-approve`, `webb-list` och
  `webb-remove` tar bara identitetens eget certifikat, aldrig ett webbcertifikat, och bara för
  sajtens egen origin.
- **Plånboken pinnar aldrig en webbnyckel för Brev, och reläet tar ingen.** Plånboken godtar ett
  certifikat för en annans konto bara när den ID-tjänst som användarens egen identitet kommer från
  har signerat det (SPEC-9.5.6); webbutfärdaren har en annan nyckel och ett annat namn. Brevs relä
  prövar en enhets certifikat mot tjänstens egen nyckel och värd och vägrar ett webbcertifikat
  (granskning 0146, fynd 5).
- **Koden.** Åtta tecken ur 32 (40 bitar), fem minuter, en gång, en kod per webbnyckel. Den godkänns
  bara i VyberWeb, efter ett tryck, med intyget, och sidan `koppla` säger vad det betyder och att
  ingen från sajten ber om en kod. Innan Godkänn visar sidan hur länge sedan koden gjordes och om
  den begärdes från samma nätverk som VyberWeb är på nu eller från ett annat (`webb-code`, med
  intyget), med varningen "Godkänn bara en kod som din egen webbläsare visar just nu." och, för ett
  annat nätverk, "Har någon bett dig skriva in koden, godkänn den inte." En kod som ändras efter
  granskningen granskas igen. Tio fel koder i timmen per konto, och sedan väntar kontot;
  tjänstens gräns på 120 anrop i minuten per adress gäller som förut. Högst åtta väntande koder per
  adress, så att några få adresser inte tar alla 65 536. En webbläsare som väntar på sin kod frågar
  `webb-wait`, utan nonce, under en egen gräns: väntan tar inget av det adressen får fråga tjänsten
  annars. Högst fem kopplade webbläsare per konto: den sjätte vägras tills användaren tar bort en.
- **Tiderna.** Ett webbcertifikat gäller ett dygn och förnyas med webbnyckeln, aldrig längre än 30
  dagar från godkännandet; sedan kopplar användaren igen. En borttagen koppling ger inga fler
  certifikat, ett som redan finns blir ingen i `check` med en gång, och en session under
  `/_vy/keep/` som webbläsaren öppnade slutar gälla vid nästa sparande: sessionen minns
  webbnyckeln, och varje sparande frågar tjänsten om kopplingen finns (granskning 0146, fynd 1).
  Logga ut, Ta bort i `koppla`, ett nytt lösenord och ett borttaget konto tar bort kopplingen. Går
  filen med kopplingarna inte att skriva svarar tjänsten 500 och ingenting är ändrat, så att en
  koppling som sades vara borta aldrig kommer tillbaka efter en omstart.
- **Frågan.** Bara direkt efter ett tryck som webbvisningen gav sidan, ett tryck per fråga, med
  fliken synlig, dokumentet i fokus och ingen annan fråga framme (`idRules`, SPEC-G.2.5); musens lås
  släpps först med `b = 2`, inget lås ges medan frågan står (`lockRules`), också inte ett som
  webbläsaren ger sent för en begäran från före frågan: det släpps genast och sidan får `b = 3`.
  Kom frågan under pekaren (i raden) räknas ett ja först när pekaren har flyttats därifrån
  (SPEC-11.3.8). Ett ja räknas först
  när frågan har stått i 0,7 s (knappen är av till dess, och klockan börjar om när fliken har varit
  dold). Ett ja sparas i webbläsaren tills kopplingen tas bort; ett nej gäller besöket.
- **Bara sajtens egna sidor, och bara med egna rum.** `identity` beviljas bara en sida som får `net`
  till sina egna rum (egen origin, ett namn som är ett led, en signatur som håller under sajtens
  nyckelfil) och bara när sajtens sida säger att den är sin egen ID-tjänst under just det namn
  webbläsaren nådde den på (`<meta name="vy-id">` lika med `location.host`). Kärnan och huvudtråden
  släpper båda bara `/_vy/id/nonce` och `/_vy/keep/<sida>/` och ett led utöver rummen.
- **Utan nyckel, inget.** Utan `VY_WEBB_ISSUER_KEY` svarar tjänsten 503 på `webb-begin`,
  `webb-cert` och `webb-approve`, sajtens sida säger inget om att den kopplar webbläsare, och
  webbvisningen kör sidan som gäst. Nyckeln läses ur miljön, aldrig från kommandoraden, skrivs aldrig
  ut (inte heller av `{:?}`) och får inte vara tjänstens egen.

**Det som blir kvar: nätfiske med koden** (granskning 0146, fynd 2). En angripare öppnar sajten i
sin egen webbläsare, får en kod och lurar någon att skriva in den på `koppla` och trycka på
Godkänn ("skriv koden så får du …"). Har användaren redan sagt ja till sajten i VyberWeb frågar
klienten ingenting mer. Den som har lurat fram ett godkännande är sedan användaren på **sajtens
egna sidor i upp till 30 dagar**: den läser och skriver det sidorna sparar under kontot (Arenas
inställningar och tangenter), och allt som senare tar sajtens `check`. Den når **inte** lösenordet,
inte identitetens nyckel, inte Brev, inte andra sajter och inte VyberWeb, och den kan inte koppla,
lista eller ta bort webbläsare. Det tar slut när användaren tar bort webbläsaren på `koppla`, byter
lösenord eller tar bort kontot, och senast efter 30 dagar. `koppla` visar före Godkänn hur gammal
koden är och om den begärdes från ett annat nätverk, med varningen. Att det räcker så har
koordinatorn beslutat, som företräder ägaren: det som blir kvar är att en användare godkänner en
kod från ett annat nätverk trots varningen. Ägaren får veta det med raka ord innan nyckeln sätts
på sajten.

**Vad webbläsaren skyddar, och inte, jämfört med plånboken i VyberWeb:**

| | VyberWeb | Webbvisningen (steg C) |
| --- | --- | --- |
| Nyckeln | identitetens, i klientens datakatalog, bara i fönstrets process (SPEC-G.2.5) | en egen webbnyckel i sajtens IndexedDB, som inget skript kan läsa ut, men som varje skript från sajtens origin kan använda medan en sida är öppen |
| Lösenordet | skrivs bara i klientens egen ruta | skrivs aldrig i webbläsaren |
| Var intyget gäller | varje sajt användaren säger ja till | bara sajtens egna sidor, hos sajtens egen tjänst |
| Certifikatet | tjänstens, sju dagar, förnyas med identitetens nyckel | webbutfärdarens, ett dygn, förnyas med webbnyckeln, högst 30 dagar från godkännandet |
| Frågan | i klientens rad, där varken sidan eller sajten kan rita | i webbvisningens rad: sidan kan inte rita där, men sajten bestämmer vad raden säger |
| Brev | plånbokens nycklar, pinnade motparter | inga brev, och plånboken pinnar aldrig en webbnyckel |
| Om sajten är oärlig eller hackad | den kan inte använda användarens nyckel någonstans | den kan använda webbnyckeln på sin egen sajt så länge kopplingen gäller, men intygen gäller inte på andra sajter; den kan redan utfärda certifikat med tjänstens nyckel |
| Om datorn har skadlig kod | den kan läsa identitetsfilen | den kan använda webbnyckeln genom webbläsaren, inte läsa ut den |
| Ta tillbaka | logga ut | Logga ut i webbläsaren, Ta bort i VyberWeb på `koppla`, eller ett nytt lösenord; det webbläsaren öppnat hos sajten slutar gälla med kopplingen |
| Glöms | när användaren loggar ut | också när webbläsaren rensar sajtens data; Safari gör det efter sju dagar utan besök |
| Utan nyckel för webbutfärdaren | – | ingen koppling; sidan körs som gäst |

### W5: det en sida sparar i webbläsaren (1, 2, 3)

**Vad.** En sida som begär `storage` får spara i webbläsaren (SPEC-7.2.8): kärnan håller lagringen som i klienten, och
Worker:n läser den ur sajtens IndexedDB (`vy-webb-lager`) innan sidan startar och skriver tillbaka det sidan har ändrat.
Sidan når aldrig IndexedDB; den har `state_put`, `state_get` och `state_delete`, och kärnan har deras regler.

- **En sida som fyller disken.** Högst 1 MB för sidan, prövat i kärnan (`E_QUOTA`), som klienten ger utan fråga. Det som
  redan står där när sidan startar räknas med. Mer än 16 MB i IndexedDB har ingen sida skrivit: då börjar sidan tom.
- **En sajt som läser en annans.** IndexedDB är webbläsarens per origin. Sajter som delar värd med andra (`ada.sidor.vyber.se`)
  har var sin origin. Sidorna på samma sajt har samma lagring, som i klienten (SPEC-9.5.1): sajten är den som ger ut dem.
- **En sida med fel signatur** får ingen lagring, så en fil som någon bytt ut på vägen läser inte det den riktiga sidan sparat.
- **Den som delar dator.** Det sparade ligger kvar i webbläsaren, också efter "Logga ut". Raden säger "sparar i den här
  webbläsaren", och webbläsarens "rensa webbplatsdata" tar bort det. En sida som vill hålla något till ett konto har `/_vy/keep/`.
- **Spårning.** Sajten sätter fortfarande inga kakor. En sida kan minnas en webbläsare på sin egen sajt, som vilken webbsida
  som helst kan, men inte på någon annans, och den når bara sina egna rum (SPEC-7.2.6).
- **Trasiga byte och poster ingen sida kan ha skrivit** (en för lång nyckel, mer än 16 MB) ges inte till sidan, och räknas inte
  heller som borttagna av den: de står kvar. En skrivning är en transaktion: allt eller inget.
- **Något går förlorat.** Den första ändringen skrivs genast och sedan högst en gång i sekunden, och det sista när fliken göms
  och när sidan stoppas. En flik som lämnas i samma ögonblick som något ändras kan tappa just det, särskilt
  den allra första ändringen på en sajt, då databasen skapas.
  Säger webbläsaren nej till en skrivning säger raden "kan inte spara", och den görs om.
- **En undanlagd sida låser databasen.** Webbläsaren fryser en sida den lägger undan för bakåtknappen, och en Worker som just
  skapade databasen höll då namnet för hela sajten. Worker:n avslutas när sidan läggs undan.
- **En webbläsare som inte svarar.** Läsningen har två sekunder; sedan startar sidan utan lagring och raden säger det.

**Test:** `W5: a page keeps its storage in the browser and starts with it again` i `granskning.mjs` (kärnan, två flikar,
fel signatur, ingen lagring, trasiga byte, poster ingen sida skrivit), `W5: a page's storage is written at once …` (takten och
ett nytt försök), och `served.mjs` i Chrome: nästa besök har det som räknades, också när fliken laddas om genast och när sidan
stoppas, och raden säger när webbläsaren inte tar emot det.

### W6: handkontroll och pekskärm (1)

Webbvisningen läser användarens handkontroll och ritar en egen på en pekskärm (SPEC-7.2.9,
SPEC-7.2.10). Det står för sig, i `hotanalys-pekskarm.md`.

## Test som bevisar begränsningen

| Begränsning | Test | Läge |
| --- | --- | --- |
| Fynd 1, tak | `review_0120_finding_1_nothing_is_read_above_a_cap` och `review_0120_finding_1_a_read_is_the_range_the_page_gave` (vy-runtime, `page_tests.rs`): varje import som läser en längd anropas med `i32::MAX` och med allt beviljat, och minnet tillfrågas om 0 byte; med 4 byte läser var och en sina 4 | grön |
| Fynd 1, tillstånd | `review_0120_finding_1_nothing_is_read_without_the_capability` (vy-runtime): utan tillstånd läses ingenting, vilken längd det än är | grön |
| Fynd 1, 3D-lagret och skrivning | `review_0120_finding_1_the_3d_structures_are_read_at_their_size` och `review_0120_finding_1_a_write_outside_memory_writes_nothing` (vy-runtime); `review_0120_the_rules_name_nothing_of_wasmtime` (vy-runtime): reglerna nämner inget ur wasmtime | grön |
| Fynd 1 i limmet | `fynd 1` i `tools/webb-prov/test/granskning.mjs`: provets kärna läser genom `PageMemory` (`JsMemory` i `src/lib.rs`), och 0 byte kopieras där W0 kopierade 16 och 64 MiB | grön (Node, i CI sedan `webb-w1-paket`) |
| Fynd 1, läsning före vägran | `spec_9_3_8_every_byte_read_is_paid_refused_or_not`, `spec_9_3_8_a_refused_read_is_paid_in_the_frame`, `review_0122_finding_1_a_read_before_a_refusal_is_paid` och `review_0122_finding_1_past_a_quota_nothing_is_read` (vy-runtime, `page_tests.rs`) | grön, före W2 |
| Fynd 2 | `review_0120_finding_2_memory_max_is_refused_before_any_engine` (vy-runtime): 0, 4 097 och 65 536 sidor vägras utan att motorn startas, 4 096 tas | grön |
| Fynd 2 i limmet | `fynd 2` i `granskning.mjs`: provets kärna laddar genom `Runtime::load_with` och vägrar 4 097 och 65 536 sidor | grön (Node, i CI sedan `webb-w1-paket`) |
| Samma anropsordning | `review_0120_the_call_order_reaches_the_page_through_the_engine` (vy-runtime): frames, händelser, fokus och Tab, text i sidans minne, `vy_resize` och `vy_suspend` når en annan motor som de sex exporterna, i klientens ordning och för samma bränsle | grön |
| Importerna som en tabell | `the_import_table_links_what_the_client_links` (vy-runtime): de 14 referenssidorna med importerna länkade typade och genom tabellen (`imports.rs`) ger samma bränsle och listor; `review_0125_the_import_table_links_every_import_as_the_client_does`: en konstgjord sida anropar alla 61 två gånger med argument som alla skiljer sig, samma bränsle, listor, svar och minne båda vägarna; `review_0125_the_table_passes_every_argument_as_the_client_does`: för alla 61 samma regel och varje argument på samma plats med samma typ, läst ur `wasm.rs` och `imports.rs` | grön |
| Fynd 3 | `review_0120_nan_argument_bits_reach_the_list` (vy-runtime, klientens sida) och `fynd 3` i `granskning.mjs`: fyra NaN, två av dem signalerande, når listan med sina bitar; `review_0125_an_f32_import_named_in_an_initializer_is_refused_for_the_web` (vy-runtime): en import med `f32` som nämns i en globals eller en tabells startvärde vägras när sidan laddas | grön (limmet i Node, i CI sedan `webb-w1-paket`) |
| Fynd 4 | `review_0120_a_fill_past_the_limit_stops_before_the_next_import` (vy-runtime, klientens sida) och `fynd 4` i `granskning.mjs`: ingen regel körs efter en `memory.fill` som gått förbi gränsen; `review_0125_a_fill_through_br_on_null_is_stopped_where_wasmtime_stops_it` (vy-runtime, `fuel_price_tests.rs`) och `0125 fynd 1` i `granskning.mjs`: en fyllning med en storlek genom `br_on_null` eller `br_on_non_null` stoppas där wasmtime stoppar den | grön (limmet i Node, i CI sedan `webb-w1-paket`) |
| Prislistan | `review_0120_the_rewrite_counts_what_wasmtime_counts_for_every_reference_page` (vy-runtime, `fuel_price_tests.rs`): omskrivningen körs på de 14 referenssidorna, och varje anrop jämförs med wasmtimes tal, `vy_init`, frames och händelser; `..._for_every_kind_of_instruction` och `review_0120_the_rewrite_counts_a_failed_grow_as_wasmtime_does`: en konstgjord modul med varje sorts instruktion, kopiering och fyllning med känd och okänd storlek, och `memory.grow` som lyckas och misslyckas | grön |
| Prislistan, stoppet | omskrivningen prövar efter samma instruktioner som wasmtime (`post_translate_bulk_op`), och en konstant storlek ser den som cranelift gör, också genom en lokal. `review_0125_a_size_through_br_on_null_is_charged_as_wasmtime_charges_it` och `review_0125_a_fill_through_br_on_null_is_stopped_where_wasmtime_stops_it` (vy-runtime): en storlek genom `br_on_null` och `br_on_non_null`, i en slinga, efter en, genom två i varandra och efter ett `if` betalas som i wasmtime och stoppas efter lika många fyllningar; fem tester i `instrument.rs`: `Flow` följer varje hopp och ser en slinga som cranelift, tar ingenting som konstant efter en instruktion den inte känner, och `kind` vägrar det den inte listar, och varje hopp i wasmparsers tabell är listat; `review_0126_where_the_rewrite_and_wasmtime_differ` (vy-runtime): där cranelift ser en konstant som omskrivningen inte ser (här genom ett tomt `block`) kostar en fyllning lika, en misslyckad `memory.grow` på 5 sidor 5 mindre i webbvisningen, och ett anrop som slutar strax över gränsen släpps igenom av wasmtime och stoppas av omskrivningen | grön |
| Fynd 5 | de två gröna testerna i `granskning.mjs` (importer, minne, start, undantag; kopiering inom sidans minne) | grön |
| Worker | `W1 punkt 7: a page that loops for ever ...` och `... a rewrite that takes too long ...` i `granskning.mjs` (Node) och raden `watchdog` i `browser.mjs` (Chrome utan fönster): en sida vars frame loopar för evigt och Arenas laddning stoppas av klockan, ett anrop efter stoppet nekas, och huvudtråden står aldrig still i 50 ms under tiden (som längst 1,6 och 7 ms i Node, 4,1 och 8,5 ms i Chrome); `openWorkerPage takes no longer clock ...`: klockan kan inte göras längre; `fuel.mjs` och `browser.mjs` kör alla fall i en Worker; `0126 fynd 3: no Worker is left running ...`: en Node-process med en vägrad sida, en laddning som klockan stoppar och en stängd sida slutar av sig själv | grön (Node och Chrome, i CI sedan `webb-w1-paket`) |
| Paketet | `webb_w1_the_web_view_reads_a_package_as_the_client_does` (vy-proto): sexton paket, giltigt och manipulerat (en byte i modulen, en för lång resurs, en okänd capability, avhuggen zstd, en ändrad signatur, en nyckel sajten inte publicerar, osignerat, ingen nyckelfil; utfyllt till taket, en byte förbi det och med 50 MiB; nyckelfilen efter ett BOM, med 200 ogiltiga byte i 16 300 och en byte över taket; ett nyckel-id med citattecken), lästa av klientens `Fetcher` och av kärnans `package.rs`, båda som byte: samma vägran med samma text och samma skäl till begränsat läge, och ett giltigt paket som klienten litar på (loopback) är obekräftat i webbvisningen; `webb_w1_the_caps_are_the_clients`; `W1: the core reads each package as the client does` (med namnet och nyckel-id:t kärnan rapporterar), `granskning 0128, fynd 1: the glue reads to the cap plus one byte and no further`, `granskning 0128, fynd 3: ...` och `... draws the golden image from its own resource` i `granskning.mjs`, och raderna `packages` och `the package valid` i `browser.mjs`: samma paket i kärnan byggd för wasm32, i Node och i Chrome genom limmets `fetch` (av 50 MiB-paketet läses 43 057 153 byte), i tråden och i en Worker, och sprites-sidan ur sitt paket ritar guldbilden med klientens bränsle | grön (i CI sedan `webb-w1-paket`) |
| Omskrivningens arbete | `review_0125_finding_5_the_rewrites_work_is_bounded`, `..._a_module_has_a_limit_of_its_own` och `..._a_function_with_49_999_locals_is_rewritten` (vy-runtime, `fuel_price_tests.rs`): granskarens sidor kostar under 10 000 och 100 000 enheter, sidor som når taket stannar där och betalar ändå som i wasmtime, en modul stannar vid sitt tak, och en funktion med 49 999 lokaler körs med samma bränsle; `0125 fynd 5` i `granskning.mjs`: granskarens sidor godtas av V8; `review_0126_a_page_with_too_many_globals_for_the_web_view_is_refused` (vy-runtime): 999 998 och 999 994 globaler (med en funktion om 49 999 lokaler) skrivs om under gränsen, 999 999 och 999 995 vägras med skälet | grön |
| `fuel: false` | `openPage has no way around the rewrite` i `granskning.mjs`: `openPage` vägrar `fuel: false`, `nan: false` och val den inte känner, och limmet kompilerar bara de byte kärnan har skrivit om; `0125 fynd 3`: den hårda gränsen är kärnans | grön (Node, i CI sedan `webb-w1-paket`) |
| CSP | `spec_7_2_3_the_viewer_page_has_the_strict_headers` (vy-serve, `webb_tests.rs`): sidans rubriker och CSP, ett skript och det genom sin adress, ingen stil i HTML:en; `served.mjs` (kört av `browser.mjs`, Chrome utan fönster mot en riktig `vy-serve`): Hopp ritar under CSP:n, och en `fetch` till en annan origin, ett inbäddat skript, `eval` och en Worker ur en `data:`-adress vägras, med `connect-src` och `require-trusted-types-for` som skäl | grön |
| Bara egna sidor | `spec_7_2_3_only_the_sites_own_pages_by_their_path` (vy-serve): `?package=` och `?page=` ändrar inget, 404 för ett namn som inte är publicerat, för `/webb/`, en katalog, `..` och `%2e%2e`, ett tomt led (`//evil.example`), `https://`, `.well-known` och `_vy`, och 405 för `POST`; `served.mjs`: `/webb/hopp?package=chat` ritar Hopps guldbild | grön |
| Versionerna | `w2_the_files_are_versioned_by_their_hash` (vy-serve): filerna under `/webb/assets/<v>/` med rätt typ, `immutable`, CORP, `nosniff` och CSP, 404 för en annan `<v>`, ett annat namn och `..`, och en ändrad fil ger en ny `<v>`; `w2_half_a_viewer_does_not_start`: en sajt där en fil saknas startar inte | grön |
| Tangenter och fokus | `spec_10_3_1_the_key_table_is_pinned` och `spec_10_3_1_the_table_agrees_with_the_frozen_listing` (vy-keys): tabellen är klientens, tangent för tangent; i `granskning.mjs` `W2: every key of the client's table reaches the page with its HID code, and no other key`, `... the modifier keys, the buttons and the wheel ...` och `... Tab by its name moves the focus as in the client, and Hopp jumps on its keys` (dokumentets Tab-fall och `hopp-800x600@1-jump` ger sina guldbilder); `served.mjs`: tangenter, Skift, Escape, klick, högerklick och hjul från Chrome når sidan som klientens händelser, Tab når den inte och tangentbordet stannar på canvasen, och Space startar Hopp | grön |
| Låset och ljudet (W4 steg A) | `W3: a live page's mouse lock is the browser's to give, under the client's rules (SPEC-7.2.4)` (`granskning.mjs`): begäran går till webbläsaren och inte till sidan, svaret (1, 3 och 4) och rörelsen når sidan som i klienten, Escape släpper och når inte sidan, ett sent släpp tappas, Ctrl+L är sidans under låset men inte Ctrl+M, Cmd+L och F6, och en Ctrl som hölls när låset släpptes; `W3: a live page's sound is the window's mix, heard only while it may be (SPEC-7.2.5)`: inget före ett tryck, blandningen är fönstrets (toppen halva ljudets), tystad går den vidare ohörd, inte hörd tystnar den och fortsätter inte, svaren är desamma, tiden går där inget spelas, ett block är högst en sekund, och en dold flik tystas; `served.mjs` i Chrome: ingen utgång före ett tryck, Web Audio spelar blandningen efter ett klick, låset ges, rörelsen, Ctrl+L under låset men inte Ctrl+M, knappen och Ctrl+M tystar och slår på, Escape släpper utan att nå sidan, och märket går när ljuden tagit slut | grön (Node och Chrome) |
| Huvudtrådens prövning, Escape och utgången (granskning 0144) | `granskning 0144, fynd 5` (`granskning.mjs`): `lockRules` ber webbläsaren bara efter ett tryck inom 1 s, inget släpp sedan dess, en flik som visas, ett dokument med fokus och ingen begäran som väntar, och svarar 4 utan Pointer Lock; `fynd 3`: en Escape under låset, dess upprepningar och dess släpp når ingenting förrän en ny Escape, också när webbläsaren tog trycket, och en Ctrl från låset glöms när den släpps eller canvasen tappar tangentbordet; `fynd 4 och 6`: gesterna, `resume()` vid nästa gest, prov klämda till 16 383, inget köat medan sidan är tystad, ett block på väg släpps och det köade stoppas och kopplas loss; `served.mjs`: utan fokus får sidan `b = 3`, raden om låset är hel vid 800 och 480 pixlar bredvid ett namn på 80 breda bokstäver, Escape hållen i 700 ms når inte sidan men nästa Escape gör det, ingen utgång startar av Escape men av nästa klick, tystad köas inget, och `beforeunload` avbryts bara under låset. Varje test faller när dess rättning tas bort | grön (Node och Chrome) |
| Webbläsarens tangenter | `0133 fynd 3: the client's shortcuts and F6 reach no page, and their releases neither` (`granskning.mjs`): 17 genvägar med sina modifierare och släppet utan dem når inte sidan, men L, F7, AltGr+L, en pil och Skift+W gör det; `served.mjs`: F6, Ctrl+L, Cmd+L och F12 ur Chrome når inte sidan, och raden säger "F6 eller Ctrl+L tar dig ut ur sidan" | grön |
| Slumpen | `0133 fynd 1: a live page draws from the browser's CSPRNG, a headless one from the seed` (`granskning.mjs`): två levande laddningar drar olika byte, två huvudlösa samma, och utan `crypto.getRandomValues` öppnas ingen sida levande; `served.mjs`: två besök av samma sida i Chrome drar olika byte | grön |
| En dold flik | `0133 fynd 2: hidden, the page gets vy_suspend before VISIBILITY 0, on the browser's clock` (`granskning.mjs`) | grön |
| CORP och gzip | `w2_packages_and_the_key_file_are_same_origin_resources` och `w2_the_files_go_gzipped_to_a_browser_that_takes_it` (vy-serve): CORP på paket, manifest, modul och nyckelfil; gzip efter `Accept-Encoding` (också `q=0` och `*`), `Vary`, över TCP, och en `.gz` som inte är sin fil stoppar servern; `the_site_script_publishes_what_it_lists` (vy-cli): `publish_site.sh` skriver en `.gz` per fil som `gzip -d` ger tillbaka, och vägrar en gammal kärna; CI:s jobb `server` frågar bilden | grön |
| Nätet till egna rum, och text (W4 steg B) | `spec_7_2_6_net_only_to_the_sites_own_origin` (vy-serve): `own_origin` för 28 fall (schema, värd, port, loopbacks namn, en sökväg, ett användarnamn, något annat än en port efter namnet: `https://[::1]evil.example`, `:8080x`, `:`, `:99999`, `[::1` utan slut), och på en sajt sidor med `net` till sin egen origin och med `identity` körs, en med `net` också till en annan sajt och en med brev gör det inte; `W4 stage B: a page reaches its own rooms …` (`granskning.mjs`): egna rum ges till huvudtråden och svaret till sidan, en annan sidas rum, ID-tjänsten, `..`, en fråga, en kodad bokstav och en sida på sajten får `E_DENIED` utan att göras, en annan origin och samma server under ett annat namn `E_ORIGIN`, text ett tecken i taget och inget annat, och ingen `net` eller text för en sida som också nämner en annan origin, öppnas utan webbvisningens origin eller inte begär `net`; `W4 stage B: the main thread makes only the rooms' requests …`: `pageFetch` gör bara egna rum, utan kakor, `Referer` och omdirigering, läser till taket och en byte, och `textOf`; `served.mjs` i Chrome: testsidan `rum` når sina rum hos `vy-serve` (404, den har inga), allt annat får `E_DENIED` eller `E_ORIGIN`, webbläsaren gör bara anropet till `/_vy/room/rum/join`, och tangenten 1 ger texten "1"; Arena går in i ett rum som gäst och gör bara anrop under `/_vy/room/arena/`. Varje test faller när dess prövning tas bort ur kärnan eller limmet | grön (Node och Chrome) |
| Namn, origin och signatur (granskning 0145) | `0145 fynd 1 and 4: …` (`granskning.mjs`): en sida öppnas med `ime` och utan `net` för `docs/intro`, `k%C3%A5k`, `kåk`, `a%2fb`, `..`, inget namn, `http://192.168.1.5:8080` (också för en sida som nämner just den), `null` och en origin med sökväg; och utan `net` för en ändrad signatur, en nyckel sajten inte publicerar och ingen nyckelfil, medan samma paket med sajtens nyckelfil når sina rum; ett osignerat paket vägras, som klienten vägrar det. `0145: the row says what the page has …`: raden för de fyra fallen, och `pageFetch` ger `E_NET` när ingen svarar och när kroppen aldrig tar slut, med samma tid som klientens (läst ur `fetch.rs`). `served.mjs` i Chrome: `/webb/docs/intro` körs utan sina rum, med raden om text, och `/webb/k%C3%A5k` körs. Testet faller när kärnan beviljar `net` utan att signaturen håller och när limmet vägrar ett namn | grön (Node och Chrome) |
| Vy-ID i webbläsaren (W4 steg C) | `vy-id` (`webb_tests.rs`): `spec_7_2_7_a_browser_is_paired_from_vyberweb` (kod, väntan, godkännande med identiteten, ett `VYC1` av webbutfärdaren för webbnyckeln i ett dygn, och `check` säger kontot), `..._a_web_certificate_holds_nowhere_else` (`verify_assertion` med tjänsten bland de betrodda vägrar det, för en annan sajt och för den här, också med webbnyckeln under tjänstens namn; `check` vägrar en annan origin), `..._a_web_key_pairs_nothing` (godkänna, lista och ta bort med ett webbintyg eller för en annan origin: 403), `..._codes_certificates_and_pairings_end` (fem minuter, 30 dagar och inte en sekund till, fem webbläsare, tio fel koder), `..._a_pairing_is_ended_from_either_side` (`webb-end`, `webb-remove`, ett annat kontos webbläsare, ett borttaget konto), `..._no_web_issuer_no_web_certificates` (503, och tjänstens egen nyckel godtas inte), `..._pairings_are_kept_codes_are_not` (filen bara för ägaren, kvar efter en omstart); `brev_tests.rs`: `spec_7_2_7_the_wallet_never_pins_a_web_certificate`; `vy-serve`: `spec_7_2_7_a_paired_browser_keeps_for_the_account` (det sidan sparar från webbläsaren läser Ada i VyberWeb), `spec_7_2_7_no_web_issuer_key_no_pairing`, `spec_7_2_7_the_viewer_is_told_of_pairing_only_with_a_web_issuer` (och nyckeln skrivs inte av `{:?}`); `koppla` (modulens tester och tre konformansfall): koden, intyget till `webb-approve`, listan och borttagningen; `granskning.mjs`: `W4 step C: identity only with its own rooms …` (bara med egna rum och erbjudande, `CAPABILITY` före intyget, ett nej för besöket, noncen och den egna förvaringen och inget annat), `… the question needs a press …` (`idRules`, och inget lås medan frågan står), `… a browser paired from VyberWeb is the account …` (WebCrypto-nyckeln mot en riktig `vy-serve`: inte utläsbar, intyget godtas av `check`, inte för en annan origin, och inte efter `webb-end`), och `pageFetch` med och utan `identity`; `served.mjs` i Chrome: Logga in, koden godkänd med `vy-cli id`, raden "Inloggad som ada", nyckeln i IndexedDB, låset släppt med `b = 2` före frågan, Tillåt genast räknas inte, Tillåt efter 0,7 s ger `CAPABILITY` och intyget, Arena sparar sina inställningar under kontot utan att fråga, och Ta bort i VyberWeb och Logga ut i webbläsaren | grön (Rust, Node och Chrome) |
| Vy-ID i webbläsaren efter granskning 0146 | `keep_tests.rs`: `review_0146_finding_1_a_removed_pairing_ends_its_sessions` (efter `webb-end`, `webb-remove` och ett nytt lösenord vägras ett sparande med den gamla sessionen, Adas egen går vidare); `webb_tests.rs` (vy-id): `review_0146_finding_2_a_new_password_unpairs_every_browser`, `..._the_code_says_its_age_and_network`, `review_0146_finding_5_an_unwritten_removal_fails_and_changes_nothing` (500, och kopplingen kvar i minnet och efter en omstart), `review_0146_finding_6_waiting_has_a_limit_of_its_own`, `..._codes_per_address`; `brev_tests.rs` (vy-serve): `review_0146_brev_relay_refuses_a_web_certificate`; `koppla`: koden granskas före Godkänn, samma och annat nätverk, varningen, och i webbvisningen "Öppna sidan i VyberWeb" (fallet `koppla-800x600@1-webbvisning`, som `granskning.mjs` ritar ur kärnan till pixeln); `granskning.mjs`: ett lås som ges medan frågan står vägras, ett ja under pekaren väntar på att den flyttas, och `webb-wait` mot en riktig `vy-serve`; `served.mjs` i Chrome: en fråga under pekaren, där ett tryck utan att flytta inte är ett ja | grön (Rust, Node och Chrome) |
| Sidor som behöver VyberWeb | `w2_pages_the_viewer_does_not_run_say_why` (vy-serve) och `served.mjs`: en sida som begär `net` till en annan sajt har textreserven, skälet och länken till VyberWeb men inget skript; `w2_the_browser_link_only_where_the_viewer_runs_the_page`: länken "Öppna i webbläsaren" bara för de sidor webbvisningen kör, och ingen alls på en sajt utan den | grön |
| 3D-lagret med WebGL 2 | `w3_a_page_with_the_3d_layer_runs` (vy-serve): en sida som importerar `dl_scene` får visningens sida med CSP:n, och `vy-webb-gl.mjs` serveras under samma version; `w3_the_constants_are_glows` och `w3_the_gpu_path_names_only_the_interface` (vy-render): gränssnittet är `glow`:s, konstant för konstant, och GPU-vägen når GL bara genom det; `w3_fit_by_its_branches` (vy-serve): `net`, `identity` och `messaging` behöver VyberWeb också för en 3D-sida, ett program servern inte kan läsa likaså, och allt annat körs; `served.mjs`: Hopp 3D och Tassar ritas i Worker:n av grafikkortet med WebGL 2 under CSP:n, och Hopp 3D:s två foton är facit inom 0,3 % (snävare än gränsen 0,5 % för ett grafikkort, SPEC-11.3.3), men inte utan figuren; `W3: readPixels lands in the core's memory at any pointer ...` (`granskning.mjs`): limmet ger kärnans 76 importer och läser pixlar rätt också vid en pekare som inte är justerad | grön (Chrome med SwiftShader) |

## Vad som inte är prövat

- Att Safari, Firefox och Edge håller CSP:n på samma sätt som Chrome. Testerna kör Chrome.
- `require-trusted-types-for` finns inte i alla webbläsare; där den saknas skyddar den inget.
- En extern granskning av sandlådan (M4) gäller klienten, inte webbvisningen.
- Paket som `vy-publish` inte kan göra, till exempel med en bild eller ett typsnitt som är fel
  byggt, prövas av klientens egna tester av `vy-render`, inte med webbvisningen.
- **W3** (granskning 0143, fynd 3 och 4):
  - Ett riktigt grafikkort. Testerna ritar WebGL 2 med Chromes SwiftShader, i mjukvara.
  - Ramarna av flyttal som ljuset, glöden och skuggan i hörn behöver (bilaga H och I:
    `RGBA16F`, också multisamplat, `RGBA32F` och `R16F`, med `EXT_color_buffer_float`). Hopp 3D
    och Tassar är ABI 1.1 och ritar inget av det. Fönstrets test av samma kod är grönt, men ingen
    sida med `LOOK` eller `dl_shade` ritas i webbvisningen. Det ska prövas innan en sådan sida
    visas där.
  - En förlorad WebGL-kontext. Att GL-felet stoppar sidan med skälet är resonerat, inte prövat.
  - Raden när WebGL 2 saknas, och raden när grafikkortet inte ritar lagret.
  - Att en 3D-sida vars anrop hänger stoppas av klockan efter 30 s.
  - Firefox och Edge.
- **W4 steg A:**
  - En riktig dator med mus och högtalare. Testerna kör Chrome utan fönster, där Chrome ger låset
    efter ett klick men vägrade en begäran som kom av en tangent utan ett klick före.
  - En riktig fokusförlust och en dold flik i Chrome: Chrome utan fönster ändrar inte
    `document.hasFocus()` och döljer inte en flik när en ny öppnas. Testet byter ut
    `document.hasFocus` för låsets prövning; kärnans del och att utgången stoppar det köade är
    prövade i Node.
  - Att Chrome visar sin fråga när Ctrl+W trycks under låset; testet prövar bara att visningen
    avbryter `beforeunload`.
  - Firefox och Edge, pekskärm, och en webbläsare utan Pointer Lock (`b = 4`) eller utan Web Audio.
- **W4 steg B:**
  - Arena mot en riktig server på nätet och med fler spelare: testet spelar mot `vy-serve` på
    loopback, som enda spelaren, en stund.
  - Railway: att `VY_SITE_ORIGIN` (som Arena publiceras för) och `VY_HOST_NAME` (som `vy-serve`
    prövar mot) är samma sajt, `www.vyber.se`. Annars visas Arena inte i webbvisningen. Når någon
    sajten som `vyber.se` körs Arena där utan sina rum.
  - Ett riktigt anrop som hänger i 30 s i Chrome: tiden är prövad i Node med en kortare tid.
  - Text med AltGr (Ctrl och Alt): den ges inte, så `@` och liknande på svenska tangentbord når
    ingen sida. Rumskoder och namn behöver dem inte.
- **W5:** Firefox, Edge och Safari, som tar bort det sparade efter sju dagar utan besök, en flik som göms på riktigt, och att
  stänga webbläsarens sista flik mitt i en rad ändringar.
- **W4 steg C:**
  - Sidan `koppla` i en riktig VyberWeb: modulen är prövad mot SDK:ns värd och i tre konformansfall,
    och protokollet med `vy-cli id` mot en riktig `vy-serve`, men ingen människa har godkänt en kod
    i fönstret.
  - Firefox, Edge och Safari: Ed25519 i WebCrypto och nycklar i IndexedDB är prövade i Chrome och
    Node. Där Ed25519 saknas säger raden det, och sidan körs som gäst.
  - Railway: att `VY_WEBB_ISSUER_KEY` är satt, och att sajten är ID-tjänst (en volym på `/data`).
  - Ett webbcertifikat som förnyas efter ett dygn i en flik som står öppen: förnyelsen är prövad i
    Node och Rust, inte efter ett dygn i Chrome.
