# Granskning 0125 – webbvisningen W1, steg 3: provets kärna är `vy-runtime`, och omskrivningen rättad

Granskat: `bc66d93` på grenen `webb-w1-steg3`, fem commits ovanpå `origin/webb-lasbransle`
(`87a7d49`, PR #79, granskad i 0124). Jag skrev inte koden och har inte ändrat i den. Mina prov
körde jag i en kopia utanför arbetskopian; de är inte incheckade.

**Dom.** Slå ihop efter fynd 1. Klienten gör samma sak som förut, tabellen över importerna är lika
med klientens länkning, `f32` går till reglerna som bitar, och limmet har ingen väg runt
omskrivningen. Men omskrivningens nya följning av konstanter missar två hoppinstruktioner. Då kan
en sida fylla minnet i timmar för nästan inget bränsle i webbläsaren. Felet är nytt i den här
grenen, sitter i det som ska stoppa en sida i webbvisningen, och rättningen är några rader.

**Vad ändrades.**

- `vy-runtime`: wasmtime är en valfri del, på som standard. Utan den är craten reglerna, kontrollen
  av sidans program och anropsordningen. `imports.rs` har de 61 importerna som en tabell för en
  motor som inte är wasmtime. `Host::take_pending_fuel` är publik, `Runtime` har fått `engine()`
  och `engine_mut()`. CI kör clippy utan wasmtime.
- `tools/webb-prov`: kärnan bygger `vy-runtime` utan wasmtime och laddar sidan genom
  `Runtime::load_with` med en egen motor (`JsEngine`). Borta: ersättningen för wasmtime, filerna
  genom `#[path]`, provets egen anropsordning och `openPage({ fuel: false })`. Nytt i
  omskrivningen: `f32` till importerna som bitar, och bränslet prövat efter kopiering, fyllning och
  `memory.grow`, utom när storleken är en konstant på högst 128, som i wasmtime.
- Hotanalysen och noteringen.

**Spec-id som berörs.** Inga. Diffen mot `87a7d49` är tom för `SPEC.md`, `docs/SPEC-fryst.txt` och
`docs/ABI-*.md`.

**Risk.** För klienten liten: med standardvalet körs samma kod som förut. Det som ändrats där är
`cfg`-rader, en funktionspekare till länkningen och synlighet. För webbvisningen är omskrivningen
det enda som stoppar en sida som räknar för länge, och fynd 1 är ett hål i den.

**Bevis.**

- `cargo fmt --all --check`: rent.
- `cargo clippy -p vy-runtime --all-targets -- -D warnings`: rent, med och utan standardvalen.
- `cargo test -p vy-runtime`: 171 gröna och 1 ignorerat (`review_0116`, från förut). Utan
  wasmtime: 14 gröna.
- Commit `367954f` ensam, packad ur i en egen katalog: samma kommandon, samma resultat och tal.
- `python3 tools/spec_trace.py`: 298 av 298.
- Provet, med kärnan och `vy-cli` byggda från grenen (`--locked`): `fuel.mjs` 13 av 13 fall med
  klientens bränsle och 0 pixlar. `granskning.mjs` 10 av 10 gröna, inget märkt eller överhoppat.
  `browser.mjs` i Chrome 153 utan fönster: 13 av 13 med guldbilden på canvasen och klientens
  bränsle, och ramen med 2 000 opkoder ritad (det `bc66d93` rättar).
- Konformansen för Arena med `vy-cli` från grenen: 108 av 108 gröna. 104 skiljer 0,000 %, och samma
  fyra som i 0122 och 0124 skiljer 0,016–0,042 %, under gränsen på 0,1 %.
- Det körde jag inte: de övriga 180 konformansfallen, hela `cargo test --workspace`, modulgrinden
  och prestandagrinden. Författaren anger 288 av 288, lika med `main`.

**Nya beroenden.** Inga. Rotens `Cargo.toml` och `Cargo.lock` är orörda. Provets `Cargo.lock` har
90 paket, och alla utom provet självt står i rotens med samma version och kontrollsumma. Det som
tillkommer är `vy-runtime` och `sha2` med sina beroenden, som klienten redan bygger.

**Hotbild.** För webbvisningen bättre på tre punkter (`memory_max` i limmet, NaN-bitarna, ingen väg
förbi omskrivningen) och sämre på en (fynd 1). Hotanalysen säger "grön" för fynd 4; det stämmer
inte förrän fynd 1 är rättat.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| 1. Klienten oförändrad | **Ja.** Med standardvalet går `Wasmtime::start` genom samma `link_imports` som förut; `host.rs` har bara fått synlighet och `cfg` på två testhjälpare; `CompileCache` har flyttat till `lib.rs` och heter som förut utåt. Tabellen jämförde jag maskinellt mot `wasm.rs`: alla 61 har samma namn, ordning, regel, argument på samma plats med samma omvandling, och svaret breddat på samma sätt. Ett test som fäller bygget om de glider isär finns, men det prövar bara hälften (fynd 2). |
| 2. Omskrivningen som gräns | **Nej, fynd 1.** Det jag gick igenom håller: varje slinga och varje funktion prövar bränslet när de börjar, så `call_indirect`, `call_ref`, `return_call` och `br_table` kan inte gå runt det. Undantag, `table.grow`/`fill`/`copy`/`init`, `br_on_cast` och SIMD med decimaltal vägras, likaså 64-bitars, delat och mer än ett minne. Utan delat minne stoppas `memory.atomic.wait` (prövat i Node). Strukturer och fält ur GC vägras av ABI-kontrollen. En `memory.grow` med jättestorlek misslyckas och ger -1. En kopiering eller fyllning med okänd storlek betalas efteråt och prövas där. Men omskrivningen vägrar efter en lista: det den inte känner går igenom som rak kod. |
| 3. `f32` som bitar | **Ja.** Sidan anropar en liten funktion som gör `i32.reinterpret_f32`, limmet skriver talet med `>>> 0`, och regeln gör `f32::from_bits`. Inget steg räknar om talet. Varje import med en `f32`-parameter får funktionen, efter typen och inte efter namnet, och ingen import eller export ger `f32` tillbaka. `fynd 3` är grönt: fyra NaN, två signalerande och ett negativt. En liten lucka: fynd 3 nedan. |
| 4. Beroenden och det frysta | **Inga nya, inget fryst ändrat**, se ovan. |
| 5. `openPage` | **Ja.** Den vägrar val den inte känner (testet är grönt). Limmet kompilerar bara de byte kärnan har skrivit om, och `index.html` kompilerar bara kärnan. `granskning.mjs` hoppar inte över något. Kvar är valet `nan: false` (fynd 3). |
| 6. Grindar | Se **Bevis**. |

## Fynd

**1 (blockerar). En sida kan fylla minnet utan att betala, genom `br_on_null` eller
`br_on_non_null`.**

- Omskrivningen ser en storlek som konstant när en lokal har samma konstant på varje väg dit
  (`Flow` i `tools/webb-prov/src/instrument.rs`). Den följer hoppen från `br`, `br_if` och
  `br_table`, men `br_on_null` och `br_on_non_null` hamnar i `_ => {}` (rad 1101) och räknas inte
  som en väg till blockets slut.
- Båda är tillåtna: ABI-kontrollen godtar dem, och klientens wasmtime kör dem.
- Då tror omskrivningen att lokalen håller konstanten från den andra vägen. En `memory.fill` med
  den storleken betalar konstanten, högst 128, och prövas inte efteråt.
- Jag prövade det, i en kopia. En sida vars `vy_init` fyller 12 MiB hundra gånger i en slinga,
  med storleken genom `br_on_null`:
  - klienten (`vy-cli render`) stoppar den vid den hårda gränsen, efter 64 ms logisk tid;
  - webbvisningen (`openPage` med kärnan från grenen) kör klart och räknar 2 107 bränsle för
    1,2 GiB skrivna byte. Med 64 MiB per varv blir det samma 2 107, för 6,4 GiB.
  - Ett varv kostar omkring 21 bränsle. Gränsen på 64 miljoner räcker då till omkring tre miljoner
    varv. Med 64 MiB per varv (3 ms i Node här) är det omkring två och en halv timme i ett enda
    anrop, på flikens huvudtråd så länge det inte finns någon Worker.
  - `br_on_non_null` gör samma sak.
- Felet är nytt. I `87a7d49`, och i W0, betalades varje kopiering och fyllning efteråt med sin
  verkliga storlek. Följningen av konstanter kom i `e28677d`.
- Testerna fångar det inte. Den konstgjorda modulen i `fuel_price_tests.rs` har varken
  `br_on_null` eller en storlek som är konstant genom en lokal, och `fynd 4` prövar en stor
  fyllning direkt.
- Rättning:
  - i `Flow::step`: `O::BrOnNull { relative_depth } | O::BrOnNonNull { relative_depth } =>
    self.branch(relative_depth)`, med lokalerna kvar för vägen som fortsätter;
  - ett test i `fuel_price_tests.rs`, som går i CI: en storlek genom båda instruktionerna,
    jämförd mot wasmtime. I dag tar omskrivningen betalt för 5 byte där wasmtime tar betalt för
    hela storleken.
  - Bättre på sikt: låt `kind` och `Flow` känna instruktionerna efter en lista, och vägra det de
    inte känner. wasmparser godtar fler förslag än omskrivningen räknar upp, och ett nytt
    hopp vid nästa uppgradering vore samma fel igen.

**2 (liten, före W2). Testet att tabellen följer klientens länkning prövar 30 av 61 importer.**
`the_import_table_links_what_the_client_links` kör de 14 referenssidorna, som importerar 30 av de
61. `the_table_has_every_import_once` prövar bara namnen. I dag är tabellen rätt, för jag jämförde
alla 61. Men två argument av samma typ som byter plats i någon av de andra 31 (3D-lagret, ljudet,
breven, `fetch_poll`, `pointer_lock` …) syns inte. Felet skulle bara drabba webbvisningen. En
konstgjord modul som anropar alla 61 med olika argument, länkad båda vägarna och jämförd på svar,
lista och bränsle, skulle låsa det.

**3 (små, inget före merge).**

- En import med `f32` som nämns med `ref.func` i ett globalt värde vägras inte; omskrivningen letar
  bara i export, start, tabeller och funktionernas kod. Anropas den genom en tabell körs regeln i
  klienten (`vy_init` fick `E_DL_STATE` tillbaka), medan webbvisningen stoppar sidan ("function
  signature mismatch"). Ingen väg förbi bränslet, men olika utfall. Pröva globalerna som
  tabellerna.
- `openPage({ nan: false })` finns kvar, för `browser.mjs`. Sidan har då bränsle och minnestak men
  inget NaN-val, så listan kan skilja från klientens (princip 5). Det bör ut ur limmet som serveras
  före W2.
- Limmet har en egen kopia av den hårda gränsen (`HARD_LIMIT`, 64 miljoner). Kärnan kunde ge den.

**4 (liten). Historien.** `browser.mjs` föll mellan `73fa7eb` och `e28677d`, som `bc66d93` själv
säger, så "varje commit grön för sig" gäller inte provet där. `bc66d93` hänvisar också till
`a1b7f14`, som inte finns i grenen. Det berör bara den som går tillbaka i historien.

**Rekommendation.** Slå ihop efter fynd 1: två rader i `Flow::step`, ett test i
`fuel_price_tests.rs`, och "grön" för fynd 4 i hotanalysen först när testet är det. Fynd 2 före
W2. Fynd 3 och 4 kräver inget före merge.

## Efter rättningen

Granskat: `595c8cf`. Grenen ligger nu på `origin/main` (`6ec5acb`, där #79 är inne); de fem
commits och den här sidan är desamma som förut (`git range-diff`). Rättningarna är `50c1275`,
`b7f0314`, `8f77b32` och `595c8cf`. I `crates/` är bara `fuel_price_tests.rs` ändrad, så klientens
kod är den som Arena kördes med ovan.

- **Fynd 1 är rättat.** Mitt prov stoppas nu i webbvisningen som i klienten ("call aborted after
  64 ms"), med 12 och 64 MiB per varv, genom `br_on_null` och `br_on_non_null`.
  - `Flow` följer alla hopp. En slinga ser den som cranelift: inget är en konstant i slingan förrän
    det satts där, och efter slingan bara om varje väg tillbaka bar samma värde.
  - `kind` tar bara instruktioner ur åtta förslag och vägrar varje hopp, block, anrop eller retur
    den inte listar, efter wasmparsers egen tabell. Ett test fäller bygget om tabellen ändras.
    Trådar, undantag och GC vägras nu av omskrivningen själv.
  - Jag gick igenom reglerna och prövade fem vägar till i Node: `if` utan `else`, `br_table`,
    storleken som ett blocks parameter och resultat, nästlade slingor med en väg ut, och en kopia
    genom en annan lokal och `select`. Alla stoppades efter första fyllningen.
  - De nya testerna går i CI och är inte ignorerade: två i `fuel_price_tests.rs`, och fem i
    `instrument.rs`, som `fuel_price_tests.rs` tar in.
- **Fynd 2 är rättat.** Två nya tester. Jag bytte plats på två argument i tabellen, i kopior, för
  `msg_forward`, `snd_play` och `dl_rect`. Testet som läser `wasm.rs` och `imports.rs` föll alla
  tre gångerna. Testet som kör alla 61 importer föll bara för `dl_rect`: de två andra nekas lika
  vad argumenten än är. Skyddet är alltså det första testet. Det andra lovar i sin kommentar lite
  mer än det håller, men det gör inget.
- **Fynd 3 är rättat.** En import med `f32` i en global eller en tabells startvärde vägras när
  sidan laddas. Valet `nan` är borta, och limmet tar den hårda gränsen från kärnan.
- **Fynd 4:** inget att göra.

**5 (ny, bör före W2, blockerar inte). Omskrivningens eget arbete växer med lokaler gånger hopp.**

- `Flow` kopierar alla lokaler vid varje hopp. Sedan rättningen sparar den också en kopia för varje
  väg tillbaka till en slinga.
- Jag mätte i kärnan genom `openPage`, med en funktion med 49 999 lokaler:
  - 2 000 `br_if` tillbaka till en slinga (en sida på 8 KB): kärnan tar 2,3 GB och arbetar i 6 s
    innan sidan vägras. Minnet växer i takt med hoppen, så med dubbelt så många räcker inte
    kärnans 4 GB (räknat, inte prövat).
  - 20 000 `br_if` till ett block (80 KB): 5,4 s. Den delen fanns redan i `152766a` (förut `e28677d`). En sida får
    vara 8 MiB, och tiden växer i takt med storleken: räknat omkring nio minuter.
- Det är ingen väg förbi bränslet, för det händer innan sidan körs. Men det är arbete som ingen
  gräns mäter. I dag ska det stoppas av en Worker med en klocka (W1 punkt 7), som inte finns än.
- Rättning: slå ihop vägarna tillbaka när de kommer, som `out` gör för ett block, och ha ett tak
  för arbetet. Över taket ser omskrivningen inga konstanter alls och tar betalt för varje storlek
  efteråt, vilket alltid räcker. Lägg till ett ignorerat test nu, så att det står i backloggen.
- Litet, samma ställe: omskrivningen lägger till fyra lokaler. En funktion med fler än 49 996
  lokaler, parametrarna inräknade, vägras därför av webbläsaren, medan klienten tar den.

**Grindar efter rättningen.**

- `cargo fmt --all --check`: rent.
- `cargo clippy -p vy-runtime --all-targets -- -D warnings`: rent, med och utan wasmtime. Provets
  kärna för wasm32: rent.
- `cargo test -p vy-runtime`: 181 gröna och 1 ignorerat (`review_0116`). Utan wasmtime 14.
- `spec_trace.py`: 298 av 298.
- Provet, med kärnan och `vy-cli` från grenen: `granskning.mjs` 12 av 12 och `fuel.mjs` 13 av 13.
- Inte omkört: `browser.mjs` och konformansen, som författaren kör.

**Dom efter rättningen.** Slå ihop. Bränslet håller nu i webbvisningen för allt jag har prövat.
Fynd 5 ska rättas före W2 och bör stå som ett ignorerat test redan nu, på den här grenen eller nästa.
