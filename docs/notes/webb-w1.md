# Webbvisningen W1, första delen

Grenen `webb-w1` gör punkt 1, 2 och 4 i W1-listan i `docs/webb/W0.md`: hotanalysen, reglerna och
anropsordningen lösta från wasmtime, och ett test som låser bränslets prislista. Specen, ABI:t och
de frysta delarna är orörda. Inga nya beroenden.

## Gränssnitten

Båda står i `crates/vy-runtime/src/page.rs`.

- **`PageMemory`**, två funktioner: `read(ptr, len)` och `write(ptr, len, fill)`. Reglerna i
  `host.rs` och `sealed.rs` är vanliga funktioner av värdens tillstånd, sidans minne och importens
  argument, och når minnet bara genom dem; `slice` frågar först när längden är under taket. `write`
  tar en funktion som fyller destinationen, så att `random` inte gör några byte för ett anrop som
  vägras.
- **`Engine`**, det anropsordningen behöver av motorn: de sex exporterna som `Export`, värdens
  tillstånd och sidans minne. `Runtime<E: Engine = Wasmtime>`; `Runtime::load_with` prövar hash,
  ABI, minor-version och `memory_max` innan den startar en motor, och `Runtime::load` är den med
  `Wasmtime::start`.

`crates/vy-runtime/src/wasm.rs` är klientens motor och det enda bland reglerna som känner wasmtime:
länkningen av de 61 importerna, kompileringen, butikens gränser och bränslet.

## Provet

`tools/webb-prov` bygger nu `page.rs` med reglerna och länkar dem i `src/link.rs`, som `wasm.rs` gör
för wasmtime. Kärnan kopierar bara det en regel ber om (`JsMemory`), och alla 61 anrop finns, också
3D-lagrets åtta. `fuel.mjs`: 13 av 13 fall med klientens bränsle och 0 pixlar. `granskning.mjs`:
fynd 1 är grönt (0 byte kopierade för `log` över taket, `state_put` utan `storage` och `random` över
taket, mot 16 och 64 MiB förut). Fynd 2–4 står kvar märkta.

## Mätt

- Bränslet: `fuel_price_tests.rs` kör omskrivningen på de 14 referenssidorna och på en konstgjord
  modul, och varje anrop, `vy_init` också, har samma tal som wasmtimes. `text` kostar 726 258 i sin
  `vy_init`, mer än sju frames.
- En misslyckad `memory.grow` med konstant storlek över 128 sidor kostar i båda bara sina
  instruktioner. Med en storlek på högst 128 tar wasmtime betalt för sidorna ändå, och W0:s
  omskrivning gjorde det inte; det rättades i steg 3 (nedan).
- `state_put` som vägras med `E_QUOTA` kopierade 1 MiB för 13 bränsle, också i klienten (se
  hotanalysen). Rättat i `webb-lasbransle` (SPEC-9.3.8): kvoten prövas före värdet, och en läsning
  före en vägran betalas.

## Steg 3 (grenen `webb-w1-steg3`)

W1 punkt 3, i fyra commits:

- **`vy-runtime` utan wasmtime.** Funktionen `wasmtime` är på som standard. Utan den är craten
  reglerna, kontrollen och anropsordningen; `imports.rs` har de 61 importerna som en tabell för en
  motor som inte är wasmtime. Ett test kör de 14 referenssidorna med importerna länkade typade och
  genom tabellen, och bränslet och listorna är desamma. CI kör clippy utan wasmtime.
- **Provets kärna är `vy-runtime`.** `JsEngine` är en `page::Engine`; sidan laddas genom
  `Runtime::load_with` och körs i klientens anropsordning. Ersättningen för wasmtime, filerna genom
  `#[path]`, de kopierade konstanterna och provets egen anropsordning är borta, och så är
  `openPage({ fuel: false })`.
- **`f32` som bitar** (`instrument::for_web`) och **bränslet prövat där wasmtime prövar det**,
  med en konstant storlek sedd som cranelift ser den.

`granskning.mjs`: alla tester gröna, inga märkta (fynd 1–4 och 6, och att `openPage` inte har någon
väg förbi omskrivningen). `fuel.mjs` och `browser.mjs` (Chrome 153): 13 av 13 med klientens bränsle
och 0 pixlar.

Kvar av W1: att köra sidan i en Worker med en klocka som sista skydd, att läsa hela paketet
(manifest, resurser, bilder), fler referenssidor och Tab och fokus i en webbläsare, fart och storlek,
och testerna i CI. Steg 3 ligger ovanpå `main` med `webb-lasbransle` (PR #79, rättningen av en
läsning före en vägran).

Historien (granskning 0125, fynd 4): mellan `d1fe41d` och `152766a` (före ombaseringen `73fa7eb` och
`e28677d`) föll `browser.mjs`, för att `index.html` gav kärnan bara två av dess fyra importer. Det
rättades i `5193360`, så "varje commit grön för sig" gäller inte provet i Chrome där. Hänvisningen
till `a1b7f14` står bara i meddelandet till `5193360`, inte i någon fil: det var en tidigare hash för
`d1fe41d`.

## Efter granskning 0125

- **Fynd 1, som blockerade.** `Flow` följde `br`, `br_if` och `br_table` men inte `br_on_null` och
  `br_on_non_null`, så en storlek genom dem sågs som konstanten på den andra vägen och betalades med
  den. Nu följer `Flow::step` varje hopp, också `br_on_cast` och `br_on_cast_fail`, och efter en
  instruktion den inte känner är ingenting en konstant i resten av kroppen: varje kopiering och
  fyllning efter den betalas med sin verkliga storlek och prövas efteråt. `kind` räknar bara
  instruktioner ur åtta förslag (mvp, sign_extension, saturating_float_to_int, bulk_memory,
  reference_types, simd, tail_call och function_references) och vägrar resten, trådar, undantag och
  GC inräknade. Inom de åtta vägras varje instruktion som wasmparsers egen tabell
  (`for_each_operator!`) märker som ett hopp, ett block, ett anrop eller en retur och som `kind` inte
  listar. Förslaget och märkningen läses ur tabellen när omskrivningen kompileras, så en ny
  instruktion vid nästa uppgradering vägras i stället för att räknas som rak kod, och ett test fäller
  bygget om wasmparsers lista över hopp ändras.
- **Ett fel till, i samma följning.** När jag prövade stoppet mot wasmtime stoppade klienten en sida
  en fyllning tidigare än omskrivningen. I en slinga är en lokal aldrig en konstant för cranelift
  förrän den har satts i slingan, för slingans huvud förseglas först vid `end`. `Flow` såg en lokal
  som satts före slingan som en konstant där, och en fyllning på högst 128 byte prövades då först vid
  nästa slinghuvud. Nu ser `Flow` slingan som cranelift: ingenting är en konstant i den förrän det har
  satts där, och efter `end` är lokalen det den var före slingan, om ingen väg tillbaka gav något
  annat. Prövat mot wasmtime med 100 byte tio miljoner gånger: i en slinga, efter en, genom två i
  varandra och efter ett `if`, med samma antal fyllningar före stoppet.
- På de 28 sidorna i `target/wasm` ger omskrivningen samma byte som före rättningarna, och lika
  snabbt (Arena, 7,3 MB, omkring 300 ms i Node båda gångerna). Det som har ändrats rör bara sidor som
  gör det testerna gör.
- Testerna, i CI: `review_0125_a_size_through_br_on_null_is_charged_as_wasmtime_charges_it` och
  `review_0125_a_fill_through_br_on_null_is_stopped_where_wasmtime_stops_it` i `fuel_price_tests.rs`,
  jämförda med wasmtime (granskarens sida, 12 MiB hundra gånger, stoppas efter lika många fyllningar
  som i wasmtime, och utan rättningen kör den alla hundra för 2 606 bränsle), och fem tester av `Flow`
  och `kind` i `instrument.rs`. Utanför CI: `0125 fynd 1` i `granskning.mjs`.
- **Fynd 2.** `review_0125_the_import_table_links_every_import_as_the_client_does`: en konstgjord
  sida importerar alla 61 och anropar var och en två gånger med argument som alla skiljer sig, länkad
  båda vägarna: samma bränsle och utfall i varje anrop, samma lista efter varje frame, samma svar och
  minne. Många anrop vägras tidigt (ingen resurs, inget ljud, ingen scen), så det testet ensamt
  fångade 20 av 39 byten mellan två argument av samma typ, när jag prövade dem en i taget. Därför också
  `review_0125_the_table_passes_every_argument_as_the_client_does`, som läser `wasm.rs` och
  `imports.rs` och kräver samma regel och varje argument på samma plats och med samma typ, för alla
  61.
- **Fynd 3.** `openPage` tar bara `memoryMax`, och `webb_load` har inget val för NaN: kärnan skriver
  alltid om dem. Limmet har ingen egen hård gräns; kärnan ger den (`webb_hard_limit`). En import med
  `f32` som nämns i en globals eller en tabells startvärde vägras när sidan laddas
  (`review_0125_an_f32_import_named_in_an_initializer_is_refused_for_the_web` och `0125 fynd 3` i
  `granskning.mjs`). `browser.mjs` mäter sidan som den alltid körs.
- **Ett anrop som stoppas** vid den hårda gränsen räknas nu som hela gränsen, som klienten räknar det
  (wasmtimes bränsle kvar är då 0). Felet säger 64 ms i båda; webbvisningen sa 76 ms för granskarens
  sida med 12 MiB, för att den räknade med det sista som lades till efter gränsen.

## Vakten (grenen `webb-w1-vakt`)

Ovanpå `webb-w1-steg3` (PR #80). Två saker:

- **Fynd 5 i granskning 0125: omskrivningens eget arbete.** `Flow` följer bara lokaler som kan
  bli en storlek (`sizes`), slår ihop vägarna tillbaka till en slinga när de kommer och räknar sitt
  arbete. Över `FUNCTION_WORK` (en miljon enheter) eller `MODULE_WORK` (16 miljoner) tas ingen lokal
  som konstant i resten. Varje storlek betalas då efter instruktionen och prövas där. Det är samma
  tal som wasmtimes, utom för en `memory.grow` på högst 128 sidor som misslyckas. En funktion med
  fler än 49 996 lokaler får omskrivningens fyra värden i globaler (`Scratch`) i stället för att
  vägras av webbläsaren. Granskarens sidor skrivs om på 35 och 11 ms i stället för 6 och 5,4 s. De
  28 sidorna i `target/wasm` ger samma byte som förut, och Arena skrivs om på 200 ms i stället för
  270. Taket är långt över vad de 28 sidorna använder: som mest 89 000 enheter i en funktion (Hopp
  3D) och 180 000 i en modul (Arena).
- **W1 punkt 7: en Worker med en klocka.** Se hotanalysen. `index.html`, `fuel.mjs` och
  `browser.mjs` kör sidor bara i en Worker. `granskning.mjs` och `browser.mjs` visar att en sida som
  loopar för evigt och en omskrivning som tar för lång tid stoppas av klockan, medan huvudtråden
  aldrig står still i 50 ms. Att köra en frame tar nu också meddelandet dit och tillbaka: 0,15 ms per
  frame för text i Chrome, mot 0,065 ms på huvudtråden.

Iakttaget utanför provet, inte prövat i ett releasebygge: klientens egen kompilering (cranelift i ett
testbygge) av en funktion med 2 000 lokaler och 2 000 `br_if` tog 4,4 s, och med 20 000 hopp mer än
tre minuter. En sådan sida på några hundra KB kostar alltså klienten mer än webbvisningen.

Kvar av W1 efter vakten: att läsa hela paketet (manifest, resurser, bilder), fler referenssidor
och Tab och fokus i en webbläsare, fart och storlek, och testerna i CI.

Efter granskning 0126 (rättat på samma gren):

- **Fynd 1, där bränslet skiljer sig.** Omskrivningen följer lokalerna och värdet närmast före.
  Cranelift följer hela stacken. En storlek på högst 128 som cranelift ser som konstant men
  omskrivningen inte ser blir därför olika, också före taket (genom ett tomt `block`, under andra
  värden). En fyllning kostar lika men prövas tidigare. Ett anrop strax över den hårda gränsen
  stoppas i webbvisningen men inte i klienten. En misslyckad `memory.grow` kostar sina sidor (högst
  128) i klienten men inte i webbvisningen. Texten vid `FUNCTION_WORK` och `Flow` och i
  hotanalysen säger nu just det. `review_0126_where_the_rewrite_and_wasmtime_differ` låser de tre
  mot wasmtime. Att följa hela stacken valde jag bort: det kräver varje instruktions in- och utdata,
  och ett fel där vore ett hål.
- **Fynd 2, globalerna.** En sida som inte lämnar plats för omskrivningens två globaler (sex med en
  funktion om fler än 49 996 lokaler) under gränsen 1 000 000 vägras av webbvisningen med ett skäl.
  Det är en känd skillnad mot klienten.
- **Fynd 3, Worker:n.** Den avslutas när laddningen misslyckas. En Worker i Node tar inte heller
  förälderns flaggor längre (`--input-type` från `-e` hindrade den från att starta).

## Paketet (grenen `webb-w1-paket`)

Ovanpå `webb-w1-vakt`. Två saker:

- **Provets tester i CI.** Två steg i grindjobbet efter konformansen:
  - Kärnan byggs för wasm32. zstd-sys kompilerar zstd:s C med avbildens clang och llvm-ar, som
    steget letar fram och namnger.
  - `fuel.mjs`, `granskning.mjs` och `browser.mjs` körs med avbildens Node 22 och Google Chrome.
    Inget laddas ner utom lådorna i Cargo.lock.
  - Ett test som faller, hoppas över eller inte hittar Chrome fäller bygget.
  - Lokalt med CI=true tar testerna omkring 70 s. Kärnan från tomt tar 2 min 43 s på två kärnor.
- **Kärnan läser hela paketet**, med klientens `vy-manifest`. Ägaren valde alternativ A, beslutet
  togs genom samordnaren:
  - `vy-proto` byggs inte för wasm32 (`getrandom`) och rörs inte.
  - `src/package.rs` läser paketet med `Package::unpack` och prövar signaturen med
    `Manifest::verify` mot sajtens `/.well-known/vy-key`. Sidan körs alltid i begränsat läge,
    eftersom DNS inte kan frågas från en webbsida.
  - `webb_load_package` startar modulen med manifestets hash, ABI, `memory_max` och resurser.
  - `openPackage` och `openWorkerPackage` i limmet; `?package=<namn>` i `index.html`.
    **Parametern finns bara i W1-provet**, för att pröva en sida för hand, liksom `?page=`. Den får
    inte följa med till W2: där tar webbvisningen sidans namn ur adressen den själv laddades från,
    aldrig ur en parameter (hotanalysen, "Bara sajtens egna sidor"; granskning 0128).
  - Testerna: `vy-proto`:s `webb_package.rs` ger nio paket, giltigt och manipulerat, till
    klientens `Fetcher` och till `package.rs`, och jämför. Klienten och webbvisningen säger samma
    sak om alla nio, utom att ett giltigt paket, som klienten litar på (på loopback), är obekräftat
    i webbvisningen. Testet skriver paketen och svaren till `target/webb-packages`, och
    `granskning.mjs` och `browser.mjs` håller kärnan byggd för wasm32 till samma svar, i Node och i
    Chrome. Sprites-sidan ur sitt signerade paket ritar sin guldbild med klientens bränsle: arket
    kommer ur paketet.
  - Det osignerade paketet vägras av båda: ett paket måste ha `sig` (SPEC-8.1.1). Begränsat läge
    för en osignerad sida finns bara för ett manifest utan paket.

### Efter granskning 0128

- **Fynd 1, taken.** Limmet läser paketet och nyckelfilen som de strömmar in och slutar en byte
  efter klientens tak (`readCapped`): 43 057 152 byte för ett paket, 16 384 för nyckelfilen. Det
  håller aldrig mer än taket och den sista biten. Kärnan vägrar ett paket över taket innan något
  packas upp, med klientens text efter adressen ("body over 43057152 bytes"). Den tar nyckelfilen
  som byte, prövar taket på byten och läser dem med `from_utf8_lossy`, ett BOM kvar, som
  klientens `discover_keys`. Testet har sex fall till: paketet utfyllt med en zstd-ram som hoppas
  över till taket (godtas) och en byte förbi det (vägras), granskarens 50 MiB (limmet läser
  43 057 153 byte av 52 434 914 i Chrome), och nyckelfilen efter ett BOM, med 200 ogiltiga byte i
  16 300, och en byte över taket.
- **Fynd 2.** `webb_package_info` skyddar nyckelns id som namnet. Ett fall har ett id med
  citattecken; namnet och id:t som kärnan rapporterar jämförs med paketets för varje fall.
- **Fynd 3.** Skälet heter `not_confirmed` och säger "webbvisningen kan inte bekräfta nyckeln
  (nyckelloggen, sparade nycklar och DNS prövas inte här)". Det gäller också där klienten skulle
  säga "nyckeln saknas i nyckelloggen" eller "okänd nyckel för sajten".
- **Småsaker.** `?package=` är provets (ovan). `fuel.mjs` och `browser.mjs` säger vilka fall de
  hoppar över och varför: `shell-hello-800x600@1` (skalets fall), och fyra av sprites fem, som
  inte ritas ur paketet.
- **Fynd 4, Chrome-testets städning.** `browser.mjs` tog bort Chromes profil medan Chromes
  barnprocesser ännu skrev i den, och slutade då med kod 1 efter "17 of 17" (`ENOTEMPTY`). Nu
  startas Chrome i en egen processgrupp och stängs med `Browser.close` över DevTools. Skriptet
  väntar på huvudprocessen och sedan på hela gruppen, med en signal bara till det som inte slutat
  i tid, och tar bort profilen med försök på nytt. Går den ändå inte att ta bort sägs det som en
  varning, och koden är testernas: 0, 1 när ett test faller, 2 utan Chrome.
- **Paketen på disk.** Testet i `vy-proto` skrev 133 MB till `target/webb-packages` vid varje
  körning, mest nollor. De tre utfyllda paketen skrivs nu som hur de görs (av `valid`, hur många
  byte) och hashen av de byte klienten och `package.rs` fick. `common.mjs` gör samma byte och
  prövar hashen, och provets server skickar dem som en ström. Katalogen är 156 KB.

Kvar av W1: fler referenssidor och Tab och fokus i en webbläsare, och fart och storlek.
