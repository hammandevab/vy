# Vy – arbetsbeskrivning för agenter

Du bygger **Vy**: en klient för ett nytt innehållsformat där sidor är WebAssembly-moduler
som ritar sig själva via ett minimalt värd-API, hämtas över HTTPS med `vy://`-adresser
och körs i en sandbox. Ingen HTML, ingen CSS, ingen JavaScript-motor.

`SPEC.md` är källkoden. Koden är en byggartefakt. Läs det här dokumentet helt innan du gör något.

## Sanningskällor, i prioritetsordning

1. **`SPEC.md`** – varje normativ mening har ett id (`SPEC-5.1.3`). Ändra aldrig en normativ mening
   utan att ändra testet som refererar den. En ändring i specen är ett eget commit med `spec:` som prefix.
2. **Konformanssviten** – `cargo test --workspace` + `tools/spec_trace.py` + `conformance/`.
   En klient som passerar sviten är en Vy-klient. Inget annat krävs eller räcker.
3. **Koden** – får skrivas om helt så länge 1 och 2 är gröna.

## ABI 1.0, 1.1, 1.2, 1.3, 1.4 och 1.5 är frysta

Sedan M2 gäller SPEC-5.3.5: inget i SPEC §5, bilaga A eller bilaga C får ändras. `docs/ABI-1.0.md`
genereras ur `vy-abi` och ett test fäller bygget om listningen glider. En ny import, event-typ eller
opkod är en 1.x-utökning med nytt nummer, egen hotanalys i `docs/reviews/` och ett `spec:`-commit;
en ändrad signatur är 2.0. Allt annat (SDK, verktyg, klient, server) får ändras fritt.

Sedan v0.4.0 gäller SPEC-D.1.2 för ABI 1.1 (SPEC bilaga D: sprites och 3D-lagret, fem importer
och tre opkoder): inget i bilagan får ändras. `docs/ABI-1.1.md`
genereras ur `vy-abi` som 1.0-listningen, och båda är låsta till sin SHA-256. Klientens egna mått
för 3D-lagret står utanför bilagan och får ändras (SPEC-9.3.3, SPEC-9.3.4, SPEC-11.3.3,
SPEC-11.3.4), men de meningarna ska finnas kvar: bilagan hänvisar till dem.

Sedan v0.5.0 gäller SPEC-E.1.2 för ABI 1.2 (SPEC bilaga E: muslåsningen, en import och två
event-typer) på samma sätt; `docs/ABI-1.2.md` är låst till sin SHA-256. Klientens mått för
musens rörelse står utanför bilagan och får ändras (SPEC-11.3.5), men meningen ska finnas kvar.

Sedan v0.6.0 gäller SPEC-F.1.2 för ABI 1.3 (SPEC bilaga F: ljud, tre importer, och tangenter med
Ctrl medan musen är låst) på samma sätt; `docs/ABI-1.3.md` är låst till sin SHA-256. Klientens
mått för ljudet och för tangenterna kring låset står utanför bilagan och får ändras (SPEC-9.3.5,
SPEC-11.3.6, SPEC-11.3.7), men meningarna ska finnas kvar.

Sedan v0.7.0 gäller SPEC-G.1.2 för ABI 1.4 (SPEC bilaga G: identitet, en import, en event-typ och
capabilityn `identity`) på samma sätt; `docs/ABI-1.4.md` är låst till sin SHA-256. Hur klienten
frågar användaren (SPEC-11.3.8) och var den sparar identiteten (SPEC-9.5.5) står utanför bilagan
och får ändras, men de åtta meningar bilagan hänvisar till ska finnas kvar och handla om samma sak:
SPEC-7.4.3, SPEC-7.4.7, SPEC-8.2.5, SPEC-9.2.1, SPEC-9.5.1, SPEC-9.6.1, SPEC-10.3.1 och
SPEC-11.3.8. Användarens identitet hålls av en tråd i fönstrets process (`vy_id::wallet`, som
`vy-shell` startar) och ingen annanstans; lösenord skrivs bara i klientens egen ruta
(`account.rs`). Läget står i `docs/identitet/README.md`.

Det frysta (§5, bilaga A, C, D, E, F, G och H) hålls av `docs/SPEC-fryst.txt`: en kontrollsumma för varje del
i sin helhet och för varje numrerad mening och tabell, och ett test som fäller bygget när en rad i
en fryst del ändras, kommer till eller försvinner. Ändra aldrig en rad i den filen. Det en senare
minor-version lägger till står i en egen bilaga, som 1.1 står i bilaga D, 1.2 i bilaga E, 1.3 i
bilaga F, 1.4 i bilaga G och 1.5 i bilaga H. Den publika sajten visar bara sidor för släppta ABI-versioner (`tools/publish_site.sh`).

Sedan v0.8.0 gäller SPEC-H.1.2 för ABI 1.5 (SPEC bilaga H: ljus, glas och linjärt ljus i
3D-lagret, tre importer och tre opkoder) på samma sätt; `docs/ABI-1.5.md` är låst till sin
SHA-256. Klientens mått för ljuset och glaset står utanför bilagan och får ändras (SPEC-9.3.3,
SPEC-9.3.4, SPEC-11.3.3, SPEC-11.3.4), men de fem meningar utanför de frysta delarna som bilagan
hänvisar till ska finnas kvar och handla om samma sak: SPEC-6.1.6, SPEC-6.5.1, SPEC-9.3.2,
SPEC-9.3.3 och SPEC-11.3.3. Hotanalysen står i `docs/reviews/hotanalys-ljus-och-glas.md`.

En ny minor-version är under arbete tills ägaren beslutar att frysa dess bilaga, med ett
`spec:`-commit som ändrar statusraden i `SPEC.md`. **Ingen klient släpps före det**
(`release.yml` vägrar när statusraden säger "under arbete").

## Sex principer (SPEC §2) – när två kolliderar vinner den som står högre

1. Maskinen är den primära författaren. Ett kanoniskt sätt att göra varje sak. Inga alias.
2. Verifiering före läsbarhet. Allt som kan kontrolleras av en maskin ska det.
3. Minimal yta. Värd-API:t har under 40 funktioner i 1.0. Layout och tillstånd lever i modulen.
4. Ingen ambient auktoritet. Allt utanför ren beräkning och ritning är en capability.
5. Determinism. Samma modul, samma input, samma fönster ger samma display list, byte för byte.
6. Kompilera ner, aldrig tolka. Klienten innehåller ingen tolk för något språk.

## Så arbetar du

- **En uppgift = ett test som ska bli grönt.** Formulera alltid din uppgift så: "gör `spec_5_1_1_*` grön
  utan att bryta något annat". Aldrig "bygg renderaren".
- **Ignorerade tester är backloggen.** `cargo test --workspace -- --ignored` visar allt som återstår.
  När du implementerar något: ta bort `#[ignore]`, aldrig testet.
- **Headless först.** M1 är `vy-cli render` till PNG. Rör inte `vy-shell` förrän M1:s guldbilder är gröna.
- **Lägg inget i klienten "för enkelhetens skull".** Fråga dig vid varje tillägg: kan detta leva i
  modulen eller SDK:t i stället? Oftast ja (princip 3).
- **Nya beroenden kräver motivering** i PR-texten: vad det gör, varför det inte går att skriva själv
  på 200 rader, och vad det drar in transitivt.
- **Ingen ny ABI-import utan hotanalys** – en sida i `docs/reviews/` med rubrikerna
  *Vad*, *Vem kan missbruka*, *Hur begränsas det*, *Test som bevisar begränsningen*.
- **Hopp är ägarens spel.** Ändra inte hur `modules/hopp` ser ut eller känns utan ägarens uttryckliga
  ja; prova en idé i en kopia, som `modules/hoppsprite`. Ägaren har spelat båda och föredrar Hopp
  (`docs/notes/hoppsprite.md`).
- **3D-lagret har facit.** Bilderna i `docs/3d-lager/facit/` är det ägaren har sett och ändras inte
  utan hans uttryckliga ja (`the_3d_facit_is_pinned`). Lagret är byggt och fryst (SPEC bilaga
  D.4–D.7); en ny väg att rita det är klar först när `the_3d_layer_draws_the_facit` är grön.

## Grindar som varje PR måste passera

| Grind | Krav | Kommando |
| --- | --- | --- |
| Format | `rustfmt` utan diff | `cargo fmt --all --check` |
| Lint | clippy utan varningar | `cargo clippy --workspace --all-targets -- -D warnings` |
| Test | alla icke-ignorerade tester gröna | `cargo test --workspace` |
| Spec-spårning | varje `SPEC-id` har minst en testreferens | `python3 tools/spec_trace.py` |
| Modul | `modules/*` bygger till wasm och passerar ABI-kontroll; varje moduls fmt, nativa tester och wasm32-clippy | `tools/build_modules.sh && cargo run -p vy-cli -- check-abi target/wasm/hello.wasm && tools/test_modules.sh` |
| Pixeldiff (från M1) | max 0,1 % avvikande pixlar mot `conformance/golden/` | `cargo run -p vy-cli -- conformance` |
| Frame-budget (från M5) | ingen frame i ett konformansfall över 8 ms-budgeten (SPEC-12.2.4) | samma kommando; `--stats` visar vad varje fall kostar |
| Prestanda (från M3) | ingen regression över 5 % mot SPEC §13, mätt före och efter på samma maskin i samma session; CI rapporterar bara (maskinerna skiljer sig 1,5 gånger) | `cargo run --release -p vy-cli -- bench --compare <rapporten före>` |

## Granskning

Varje PR får en granskningssida i `docs/reviews/<nummer>-<slug>.md`, skriven av en agent som
**inte** skrev koden. Mallen finns i `docs/reviews/README.md`. Människan läser granskningssidan,
aldrig koden. Skriv den för en läsare som har fem minuter.

## Milstolpar

| | Leverans | Grind |
| --- | --- | --- |
| M0 ✓ | numrerad spec, testskal, CI, `hello` bygger till wasm | spec granskad av ägaren |
| M1 ✓ | `vy-runtime`, `vy-dl`, `vy-render`, `vy-cli render` till PNG | 20 guldbilder gröna på Linux + macOS |
| M2 ✓ | Rust-SDK, tio referenssidor | ABI 1.0 fryst, inga öppna frågor i SPEC §15 |
| M3 | `vy-shell`, `vy-proto`, processisolering – levererat | prestandabudget SPEC §13 hållen: **öppen** tills SPEC-13.2.1 (GL-vägen) och SPEC-13.1.1 är mätta på ägarens dator och SPEC-13.1.4 hålls: den kalla halvan (i dag 2–3 ms per KB kod, budgeten ger 0,2) och cacheträffen för den största sidan (Hopp 3D, 274 KB: 1,0–1,1 ms på GitHubs maskin, budgeten ger under 1) |
| M4 | signering, semantiskt träd, devtools, fuzz, macOS + Windows – levererat | hotanalys klar; extern sandbox-granskning: **öppen**, görs av någon utanför projektet |
| M5 ✓ | reproducerbara byggen, publicerad svit, SDK-docs | utomstående agent publicerar en sida på < 1 h: 13,5 minuter mot releasen v0.3.0 (`docs/notes/m5-slut.md`) |

## Struktur

```
SPEC.md              specen, numrerad – källkoden
crates/vy-abi        konstanter delade av värd och moduler (no_std)
crates/vy-manifest   CBOR-schema, validering, capability-policy
crates/vy-proto      vy://-adresser, hämtning, cache, signatur
crates/vy-dl         display list-buffert och validering
crates/vy-runtime    wasmtime-instans, ABI-importer, budget
crates/vy-render     rasterisering (mjukvara som referens, OpenGL i fönstret), text
crates/vy-audio      ljudet: sidornas ljud blandat och skickat till systemets utgång (bilaga F)
crates/vy-pad        maskinens handkontroller, för sidan som visas (bilaga L.33)
crates/vy-shell      fönster, flikar, adressfält (rörs ej före M3)
crates/vy-cli        headless: render, check-abi, conformance, bench, id
crates/vy-publish    keygen, build, inspect – utkast + modul + resurser till signerat paket
crates/vy-serve      statisk server: paket, nycklar, index, HTML-reserv, rum under /_vy/room/, ID-tjänst under /_vy/id/, Brevs relä under /_vy/brev/ (av som standard; på i bilden med VY_BREV_RELAY=1, beslut 20), användares sidor under /_vy/sidor/ och byggen under /_vy/bygg/ (VY_BYGG_URL)
crates/vy-room       rum för sidor med flera spelare: en sidas regelmodul (wasm utan importer) körd med bränsle och minnestak
crates/vy-dev        new, build, serve – projektmallen och utvecklingsservern för Studio; build/publish --remote
crates/vy-bygg       byggtjänsten (docs/bygg/README.md, steg 2): en sidas filer byggda offline i en sandlåda mot vy-sdk ensamt; Dockerfile.bygg
crates/vy-id         Vy-ID: identiteten som en nyckel i klienten, kontona som håller den, och intygen en sidas server kontrollerar
crates/vy-brev       Brev: kuvertet med dold avsändare, X3DH och Double Ratchet på ring och curve25519-dalek (ogranskad till publik lansering, beslut 4; docs/brev/README.md)
crates/vy-sealed     förseglad text (bilaga K): förrådet, de fasta stilarna, skrivrutan och sökrutan i fönstrets process
vendor/tiny_http     tiny_http 0.12.0 med en rättning (VY.md där); byggs in genom [patch.crates-io]
modules/hello        referensmodul 0 – text och en rektangel
modules/studio       Studio – sidan som kör en agent mot ett projekt, lokalt genom vy-dev
modules/widgets      referenssida 12 – alla komponenter i vy_sdk::ui
modules/sprites      referenssida 13 – dl_sprite (ABI 1.1): ett ark i delar, speglat och skalat
modules/intyg        referenssida 14 – id_sign (ABI 1.4): en sida som ber klienten intyga vem användaren är
modules/ljud         referenssida 15 – ljudlistan (ABI 1.10): ljud med plats, musik i lager, rum
modules/brev         Brev, steg 2 (ABI 1.8, under arbete): brev förseglade, öppnade och ritade av klienten
modules/{kanban,kalkyl,rita,skriv,block,rymd,hopp,dockor,hoppsprite,hopp3d,tassar,arena}  exempelsidorna (docs/EXEMPEL.md)
modules/arena/{rules,room}  Arenas regler utan tick och dess regelmodul för servern (target/rooms/arena.wasm)
conformance/         guldbilder, förväntade semantiska träd och manifestutkast per modul
tools/               spec_trace.py, build_modules.sh, test_modules.sh, arena_cases.py (Arenas konformansfall)
tools/ljud           qoa.py: WAV till QOA och tillbaka, för sidor med inspelat ljud (vy_sdk::qoa avkodar)
tools/koncept3d      konceptet och 3D-provet som 3D-lagret byggdes efter; inte en del av klienten
tools/webb-prov      W0 för webbvisningen (docs/webb/W0.md): klientens regler och vy-render i en webbsida; inte en del av klienten
docs/SDK.md          guiden till vy-sdk och vy_sdk::ui, med en hel exempelsida
docs/EXEMPEL.md      de tolv exempelsidorna och hur de körs lokalt
docs/multiplayer/    rum och en motor utan tick, och muslåsningen i ABI 1.2: vad som är byggt
docs/identitet/      Vy-ID: tanken, stegen och ID-tjänsten över HTTP
docs/brev/           Brev: hotmodell, beslut, leveranssteg och förslagen till bilaga J och K
docs/3d-lager/       bakgrunden till 3D-lagret: förslaget som det såg ut, och facit
docs/webb/           förstudie: Vy i de stora webbläsarna, som webbvisning och som plånbok för Vy-ID
docs/reviews/        granskningssidor, en per PR
docs/notes/          byggagentens noteringar per gren
```

## Språk

Spec, commit-meddelanden och granskningssidor på svenska. Kod, identifierare och felmeddelanden
på engelska. Inga emoji i kod eller commits.
