# Granskning 0128 – webbvisningen W1: paketet läst i webbläsaren, och provet i CI

Granskat: `6c0118f` på grenen `webb-w1-paket`, tre commits (`a55205f`, `ae27ab3`, `6c0118f`) ovanpå
`3ede3b3`, huvudet för `webb-w1-vakt` (granskad i 0126). Jag skrev inte koden och har inte ändrat i
den. Mina prov körde jag i en kopia under `/tmp`; de är inte incheckade.

**Dom.** Slå ihop efter fynd 1. Kärnan läser paketet med klientens egen kod, och allt som
`Package::unpack` vägrar vägrar båda med samma text: jag prövade 20 egna fall utöver de nio. Sidan
lämnar aldrig begränsat läge, och skälet säger det. Testet kör klientens riktiga `Fetcher` och går i
CI. Men klienten slutar läsa ett paket vid 43 MB, och webbvisningen läser allt. Ett giltigt paket
med 50 MB fyllnad efter sig vägras av klienten och körs av webbvisningen. Sidan får inget mer än
vanligt, men det är just det PR:en säger inte ska hända, och rättningen är några rader och två fall
till i testet. Två små fynd till; de blockerar inte.

**Vad ändrades.**

- CI (`a55205f`): två steg i grindjobbet efter konformansen. Kärnan byggs för wasm32 med avbildens
  clang och llvm-ar, offline från låsfilen. Sedan körs `fuel.mjs`, `granskning.mjs` och
  `browser.mjs` i Node och Chrome utan fönster.
- Kärnan (`ae27ab3`): `src/package.rs` läser paketet med `Package::unpack` och prövar signaturen
  med `Manifest::verify` mot sajtens `/.well-known/vy-key`, i klientens ordning. Utan DNS blir en
  giltig signatur "inte bekräftad", och sidan körs alltid utan capabilities. `webb_load_package`
  startar modulen med manifestets hash, ABI, `memory_max` och resurser.
- Testet `webb_w1_the_web_view_reads_a_package_as_the_client_does` i `vy-proto` ger nio paket till
  klientens `Fetcher` och till `package.rs` och jämför svaren.
- Hotanalysen och noteringen (`6c0118f`).

**Spec-id som berörs.** Inga ändrade. Webbvisningen följer SPEC-7.4.3 (begränsat läge) och
SPEC-8.1.1, och gör inte DNS-halvan av SPEC-7.4.2 och SPEC-7.4.5. Diffen mot `3ede3b3` är tom för
`SPEC.md`, `docs/SPEC-fryst.txt` och `docs/ABI-*.md`.

**Risk.** För klienten ingen: i `crates/` är bara en testmodul och ett utvecklingsberoende i
`vy-proto` nytt. För webbvisningen är läsningen klientens egen kod. Risken ligger i det runt
omkring: vad limmet hämtar (fynd 1) och vad kärnan rapporterar (fynd 2).

**Bevis.**

- `cargo fmt --all --check` och provets `cargo fmt --check`: rent.
- `cargo clippy -p vy-proto --all-targets -- -D warnings`: rent. Kärnan för wasm32: clippy rent.
- `cargo test -p vy-proto`: 45 gröna, 0 ignorerade, bland dem de två nya.
- `python3 tools/spec_trace.py`: 298 av 298.
- Kärnan byggd som CI bygger den (`RUSTFLAGS=-D warnings`, clang-18, `cargo fetch --locked` och
  sedan `--locked --offline`): inga varningar, 3 min 2 s från tomt på två kärnor.
- Med `CI=true`: `fuel.mjs` 13 av 13, `granskning.mjs` 19 av 19, `browser.mjs --runs 3` i Chrome 153
  17 av 17. De nio paketen läses lika i Chrome, och sprites-sidan ur sitt paket ritar sin guldbild
  med 0 pixlar fel. Klientens bränsle kom från en `vy-cli` byggd i en annan arbetskopia, inte den här
  grenen. Talen stämde ändå till enheten, och PR:en ändrar inte klienten.
- Inte kört: hela `cargo test --workspace`, modulgrinden, konformansen, prestandan och själva
  CI-jobbet.

**Nya beroenden.** Inga nya lådor. `zstd` 0.14.3 blir utvecklingsberoende i `vy-proto`. Det är
arbetsytans `zstd`, samma som `vy-manifest` och `vy-render` redan använder. Rotens `Cargo.lock` får
en rad, inget nytt paket. Provets `Cargo.lock` får 20 paket, och alla står i rotens med samma
version och kontrollsumma.

**Hotbild.** Oförändrad för klienten. För webbvisningen är paketet och nyckelfilen ny yta. Den
läses med klientens kod, och sidan får aldrig någon capability. Hotanalysens nya avsnitt stämmer,
utom "Nyckelfilen läses upp till klientens tak" (den läses hel och prövas efteråt) och "samma vägran
som klienten" (fynd 1).

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| 1. Aldrig mildare än klienten | **Nej, i ett fall: fynd 1.** Annars ja. Mina paket, alla lästa av klientens `Fetcher`, av `package.rs` och av kärnan för wasm32 i Node: en bild som säger 100 000² och 4 096² men är 64×48 vägras av båda med samma text. Samma bild märkt `image/webp` med 4 096² godtas av båda. Där ger `dl_image` `E_RESOURCE` ("64x48 px but the manifest says 4096x4096"), samma regel som i klienten. Två poster `res/1`, en odeklarerad `res/2` och `memory_max` 4 097 vägras av båda; 4 096 körs. ABI 1.9 godtas av `Fetcher` och vägras sedan av samma ABI-kontroll (SPEC-4.3.3) som klienten kör när sidan laddas. En zstd-bomb vägras vid 43 057 152 byte i båda. Skräp efter ramen vägras, två ramar godtas, av båda. Ett giltigt signerat manifest som ber om `net`, `storage` och `clipboard` körs utan något av dem: kärnan sätter aldrig capabilities, ursprung, urklipp, identitet eller brev. Klienten märker en förseglad sida också i begränsat läge, webbvisningen gör det inte. Utan `messaging` spelar det ingen roll, för `msg_*` nekas i båda. |
| 2. Förtroende | **Ja, med fynd 3.** Inget fall lämnar begränsat läge. De fyra skäl som finns i klienten har klientens texter. Det nya skälet, "nyckeln kan inte bekräftas i DNS härifrån", säger inte att sidan är signerad eller kontrollerad. En utbytt nyckelfil med ett paket signerat av den nya nyckeln ger samma skäl som den riktiga och inget mer. Nyckelfilen hämtas med absolut sökväg från samma origin. Omdirigeringar följs, som klienten följer upp till tre. Sidan kan inte få limmet att hämta något: den har ingen `net`, bara `vy.*`. Manifestets adresser (`url`, `links`, `embeds`, `source_url`) används inte. Den enda vägen är parametern `?package=` (småsaker). |
| 3. Testet | **Ja.** Det startar en server på loopback och kör klientens `Fetcher` vid ett första besök, med ett eget lager per fall. Vägrans text jämförs exakt, och skälet till begränsat läge jämförs till sin sort. Testet är inte ignorerat och går i grindjobbet och på Windows, efter att sidorna byggts. `#[path]` kompilerar samma fil som kärnan kompilerar, mot samma `vy-manifest`. Node och Chrome håller sedan kärnan för wasm32 till samma svar på samma byte, så glappet mellan x86 och wasm32 är täckt. Testets gränser: på loopback litar klienten utan DNS, så klientens väg utanför loopback prövas inte. Och testet ger `package.rs` text, inte byte, så det ser inte nyckelfilens del av fynd 1. |
| 4. CI-steget | **Ja.** Jag byggde offline från låsfilen, och inget laddades ner. `cargo fetch` hämtar bara provets låsfil, och dess lådor står alla i rotens. Saknas clang eller llvm-ar faller steget. `--no-sandbox` sätts bara med `CI=true` (och som root, som förut). Chrome går bara till provets server, som lyssnar på 127.0.0.1. Ett test som faller ger kod 1. Ett ignorerat test i `granskning.mjs` fäller med `CI=true`; inget är ignorerat i dag. Saknas Chrome, `vy-cli`, kärnan eller paketen blir det kod 2. Tid här: testerna 67 s (20 + 3 + 44), kärnan 3 min från tomt. Grindjobbet blir omkring 2–4 minuter längre på GitHubs maskin, mindre med cachen. |
| 5. Beroenden, det frysta, klienten | Inga nya lådor, inget fryst ändrat. I `crates/` bara `vy-proto`: testmodulen, `#[cfg(test)]` i `lib.rs` och utvecklingsberoendet. |
| 6. Grindar | Se **Bevis**. |

## Fynd

**1 (blockerar). Webbvisningen läser paket och nyckelfil utan klientens tak.**

- Klienten slutar läsa ett paket vid 43 057 152 byte (`MAX_PACKAGE_DOWNLOAD_BYTES`) och en nyckelfil
  vid 16 KiB. Taken räknas i byte som de kommer över nätet.
- Limmet läser allt (`arrayBuffer()`, `text()`). Kärnan prövar bara storleken efter uppackningen
  och längden på nyckelfilens text.
- Prövat: det giltiga sprites-paketet med en zstd-ram om 50 MiB efter sig. Det är en sorts ram som
  zstd hoppar över, så paketet är 52 MB på nätet och packas upp till samma sak som förut.
  - Klienten vägrar: "…/page: body over 43057152 bytes".
  - Webbvisningen, både `package.rs` och kärnan för wasm32 i Node, läser paketet och kör sidan i
    begränsat läge.
  - Med 1 MiB fyllnad godtar båda paketet.
- Sidan vinner inget. Den är begränsad, och fyllnaden läses aldrig. Men det är ett paket som
  klienten vägrar och webbvisningen visar, och det är vad PR:en säger inte ska hända.
- Nyckelfilen: webbläsarens `text()` tar bort ett BOM och byter ogiltiga byte innan kärnan räknar.
  - Med BOM säger klienten "nyckelfilen kunde inte hämtas" och webbvisningen "nyckeln kan inte
    bekräftas i DNS härifrån".
  - 16 300 byte med 200 ogiltiga: klienten litar på sidan (loopback), webbvisningen säger
    "nyckelfilen kunde inte hämtas".
  - Bara skälet skiljer; båda kör sidan i begränsat läge.
- Rättning:
  - Kärnan vägrar ett paket över klientens tak innan det packas upp, med klientens text. Adressen
    kan komma från limmet, eller så jämförs texten utan den.
  - Kärnan tar nyckelfilen som byte, prövar 16 KiB och läser den med `from_utf8_lossy`, som
    `discover_keys` gör.
  - Limmet slutar läsa vid taket plus en byte.
  - Två fall till i `webb_package.rs`: fyllnad förbi taket, och en nyckelfil med BOM.
  - Rätta raden i hotanalysen.

**2 (liten, före W2). `webb_package_info` skriver nyckelns id utan att skydda citattecken.**

- `sig.key_id` får vara vilken text som helst och omfattas inte av signaturen.
- Prövat: ett paket med id:t `0123","identity":"aaaa…","name":"Banken`. Då säger `page.package`
  namnet "Banken" och identiteten "aaaa…" i stället för "Sprites" och paketets hash.
- `restriction` och `reason` går inte att ändra så. De står senare i JSON-texten, och det sista
  värdet gäller. Inget läser namnet eller identiteten i dag.
- Ett ensamt `"` gör JSON-texten ogiltig. Då vägrar webbvisningen en sida som klienten kör
  begränsad: strängare, och ofarligt.
- Rättning: `json_string(key_id)`, och ett testfall med ett citattecken. Det är en rad och kan tas
  med fynd 1.

**3 (text, före W2). Skälet säger att bara DNS saknas.** Webbvisningen hämtar inte heller
nyckelloggen (SPEC-7.6.2) och har inga pinnade nycklar. Där klienten säger "nyckeln saknas i
nyckelloggen" eller "okänd nyckel för sajten" visar webbvisningen DNS-skälet. Ett sådant fall är en
återkommande besökare vars sajt bytt nyckel. Inget mer beviljas, och texten påstår inte att sidan är
kontrollerad, men den är mildare än klientens. Skriv "nyckeln kan inte bekräftas härifrån", eller
pröva loggen i kärnan (`KeyLog` finns i `vy-manifest`).

**Småsaker, inget före merge.**

- `?package=<namn>` hämtar `packages/<namn>.vyp` relativt. Det kan bli vilken sökväg som helst på
  samma origin (till exempel `../x%3F`), aldrig en annan origin. Hotanalysen säger att W2 tar namnet
  ur adressen och aldrig ur en parameter, och har ett test för det i W2. Parametern får alltså inte
  följa med i det som serveras.
- Om W2 någon gång beviljar `messaging` måste förseglingen följa manifestet, som i klienten
  (`Sealing::Page`). I dag spelar det ingen roll.
- `fuel.mjs` och `browser.mjs` hoppar tyst över fall som provet inte kan köra. I dag är det
  `shell-hello-800x600@1` och fyra av sprites fem fall. "Inget hoppas över i CI" gäller testerna i
  `granskning.mjs`, inte de fallen.

**Rekommendation.** Slå ihop efter fynd 1: ett tak i kärnan och i limmet, nyckelfilen som byte, och
två fall till i testet. Fynd 2 är en rad och kan tas med. Fynd 3 före W2.

## Efter rättningen

Granskat: `95440b4`, tre commits ovanpå sidan ovan (`b2e1a02`, `9d51022`, `95440b4`). I `crates/` är
fortfarande bara testet i `vy-proto` ändrat.

- **Fynd 1 är rättat.**
  - Limmet läser paket och nyckelfil medan de strömmar in och slutar vid taket plus en byte
    (`readCapped` avbryter strömmen). Kärnan vägrar ett paket över taket innan det packas upp. Den
    tar nyckelfilen som byte och läser den med `from_utf8_lossy`, som klienten.
  - Jag körde mina fall igen: de 20 från förut och tre nya (ett id som slutar med `\`, en
    nyckelfil på 16 383 byte, och vanliga byte efter ramen förbi taket). Alla 23 gav samma svar i
    klientens `Fetcher` och i `package.rs`, och kärnan för wasm32 i Node sa detsamma.
  - 50 MiB fyllnad: klienten säger "…/page: body over 43057152 bytes", webbvisningen samma text
    utan adressen. Genom `fetch` i Node läste limmet 43 057 153 av 52 434 914 byte.
  - BOM: båda säger "nyckelfilen kunde inte hämtas". 200 ogiltiga byte i 16 300: båda godtar
    nyckelfilen.
  - Testet har sju nya fall, bland dem mina tre, och de är inte ignorerade. Det enda som skiljer i
    texten är adressen före "body over", som kärnan inte känner. Testet tar bort den och jämför
    resten.
- **Fynd 2 är rättat.** Id:t skrivs med `json_string`. Med mitt id rapporterar kärnan namnet
  "Sprites", paketets egen identitet och id:t som det står. Ett id som slutar med `\` går också
  igenom. Testet jämför namn och id i alla 16 fall, i Node och i Chrome.
- **Fynd 3 är rättat.** Skälet heter nu `not_confirmed` och lyder "webbvisningen kan inte bekräfta
  nyckeln (nyckelloggen, sparade nycklar och DNS prövas inte här)". Det säger inte att något är
  kontrollerat, och inte att bara DNS saknas. Ett test håller texten.
- **Småsakerna är rättade.** `?package=` och `?page=` är märkta som provets egna. `fuel.mjs` och
  `browser.mjs` säger vilka fall de hoppar över och varför.

**4 (ny, blockerar). Chrome-testet kan falla fast alla tester gått igenom.**

- `browser.mjs` tar bort Chromes profil när den är klar. Ibland skriver Chromes barnprocesser
  fortfarande i den när huvudprocessen har avslutats. Då faller borttagningen med `ENOTEMPTY`, och
  skriptet slutar med kod 1 efter "17 of 17".
- Här hände det i två av fyra körningar (två av tre efter rättningen). Maskinen har två kärnor och
  en annan agent bygger samtidigt, så på GitHubs maskin händer det troligen mer sällan, men inte
  aldrig. En kvarlämnad profil i `/tmp` från i natt tyder på att det hänt förut.
- Koden är äldre (`3876682`), men den här PR:en gör `browser.mjs` till en grind. Då blir grinden
  röd slumpvis.
- Rättning: låt inte städningen avgöra utfallet (varna i stället). Eller stäng Chrome med
  `Browser.close` och vänta på hela processgruppen innan profilen tas bort.

**Smått.** Testet i `vy-proto` skriver 133 MB till `target/webb-packages` vid varje körning, mest
nollor. Det fungerar, men glesa filer, eller fyllnaden gjord i Node, vore snällare mot diskar och
cachen.

**Grindar efter rättningen.**

- `cargo fmt --all --check` och provets fmt: rent. Clippy för `vy-proto` med alla mål, och för
  kärnan för wasm32: rent.
- `cargo test -p vy-proto`: 45 gröna, 0 ignorerade.
- `spec_trace.py`: 298 av 298.
- Kärnan byggd som CI bygger den: inga varningar.
- Med `CI=true`: `fuel.mjs` 13 av 13, ett fall överhoppat och utskrivet. `granskning.mjs` 21 av
  21. `browser.mjs --runs 3` 17 av 17 i alla tre körningarna, men kod 1 i två av dem (fynd 4).
- Klientens bränsle kom från `/tmp/w1/vy-cli-k`, som författaren använde. Talen stämde till
  enheten.

**Dom efter rättningen.** Slå ihop efter fynd 4. Fynd 1–3 är rättade och prövade med mina egna
paket. Webbvisningen är inte mildare än klienten i något av testets 16 fall eller mina 23. Kvar är
städningen i Chrome-testet, några rader, så att grinden inte blir röd av sig själv.

## Fynd 4 efter rättningen

Granskat: `1fe8395`, tre commits ovanpå sidan ovan (`d34241e`, `2143c29`, `1fe8395`). Bara proven
och noteringen är ändrade.

- **Fynd 4 är rättat.** Chrome startar i en egen processgrupp och stängs med `Browser.close`.
  Skriptet väntar på hela gruppen innan profilen tas bort, och en profil som ändå blir kvar ger
  bara en varning. Här, på samma upptagna maskin som förut:
  - fem körningar av `CI=true node browser.mjs --runs 3` slutade alla med kod 0 och 17 av 17,
    utan varning, utan kvarlämnad profil och utan Chrome-process kvar (75–89 s per körning);
  - med en `vy-cli` som inte svarar faller 14 tester, och koden är 1;
  - utan Chrome i `PATH` är koden 2 ("nothing run").
- **De utfyllda paketen** skrivs inte längre till disk, och `target/webb-packages` är 156 KB i
  stället för 133 MB. Node och Chrome får samma byte som klienten och `package.rs` fick:
  - jag byggde de tre paketen själv i Python och fick testets hash för alla tre;
  - jag hämtade dem hela från provets server och fick samma hash;
  - `packageCases` prövar hashen själv. Strömmen från servern prövas inte mot hashen, men en
    felaktig ström skulle fälla jämförelsen i Chrome.
- **Grindar:**
  - `cargo fmt --all --check` och clippy för `vy-proto` med alla mål: rent;
  - `cargo test -p vy-proto`: 45 gröna, 0 ignorerade;
  - `spec_trace.py`: 298 av 298;
  - med `CI=true`: `granskning.mjs` 21 av 21, `fuel.mjs` 13 av 13 (ett fall överhoppat och
    utskrivet).

**Dom.** Slå ihop. Fynd 1–4 är rättade och prövade, och inget av dem blockerar längre.
