# Bygghandboken – `vy-dev handbook` och `docs/BYGGHANDBOK.md`

Granskad: `origin/main..81d3a5d`, ett commit. Jag skrev inte koden och har inte ändrat i den. Mina
tester ligger i `crates/vy-dev/tests/review_0098.rs` (fem): två är gröna och tre ignorerade, för
fynd 2, 3 och 7.

**Dom.** Slå ihop. Det som bär är rätt. Filen i repot är byte för byte det `vy-dev handbook` ger,
och testet fäller bygget när en källa ändras utan att filen görs om. Rubrikerna ligger rätt. I
handboken finns inget från ABI 1.6 och inga nycklar, e-postadresser eller privata sökvägar. Men:

- **Bör:** vakten mot 1.6 är svag och släpper igenom det mest troliga läckaget, ett avsnitt om
  1.6 i SDK.md. Inget knyter heller handboken till statusraden i SPEC.md (fynd 1). Handboken
  räcker för en 2D-sida men inte för ett 3D-spel (2 och 3) eller ett spel med rum (4).
- **Liten:** förordet har ett fel och några brister (5). Hänvisningar går till filer som
  assistenten inte har (6). `vy-dev handbook | head` får panik (7).
- **Ägarens beslut:** del 9 och delar av del 10 är skrivna för projektet, inte för den som bygger
  en sida (8).

**Vad ändrades.** `vy-dev handbook [--out <fil>]` sätter ihop ett svenskt förord, DEVELOPING.md,
SDK.md, ABI-listningarna 1.0–1.5, rummen och Vy-ID till en Markdown-fil, med varje dels rubriker en
nivå ner. Resultatet ligger i `docs/BYGGHANDBOK.md` (2 045 rader, 118 KB), och DEVELOPING.md har
fått ett avsnitt om att bygga med en assistent i en chatt.

**Spec-id som berörs.** Inga. Grenen rör inte `SPEC.md`, `docs/SPEC-fryst.txt` eller `docs/ABI-*`.

**Risk.** Om handboken är fel bygger assistenten fel, och användaren får skicka tillbaka felen.
Ingen klient och ingen sajt påverkas. Det allvarliga vore text om ABI 1.6 i handboken före
releasen: en sida byggd efter den avvisas av varje släppt klient (fynd 1).

**Bevis.**

- `vy-dev handbook` till stdout och med `--out` ger samma byte som `docs/BYGGHANDBOK.md` (`cmp`).
- `vy-dev`:s bibliotekstester är gröna, 29 stycken, varav grenens tre. Av mina fem är två gröna
  och tre ignorerade, och de tre faller med `--ignored`. `rustfmt --check` och
  `cargo clippy -p vy-dev --all-targets -- -D warnings` går rent igenom.
- I ett tillfälligt prov, som jag tog bort efteråt, lade jag till raden "#### Skugga i vrår
  (ABI 1.6)" i handboken. Grenens vakt släppte igenom den, men min fällde den. Med rubriken
  för 1.3-listningen borttagen klarar sig grenens test ändå.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen import, och inget i klienten.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Filen i repot | Den är exakt utdatan (se Bevis). Testet tar in filen och alla källor med `include_str!`, som cargo bevakar, så en ändrad källa utan ny fil fäller `cargo test`. `.gitattributes` håller LF också på Windows. |
| Rubrikerna | Rubrikerna utanför kod går ner en nivå, och en `#` i kod (`#![cfg_attr…]`) står kvar. Kodstaketen går jämnt ut i varje källa. Överst ligger titeln och "Del 1"–"Del 10", i samma ordning som "Delarna", och ingen rubrik hoppar över en nivå (grönt prov). Två rubriker i rad per del: fynd 6. |
| ABI 1.6 | Ingenting finns: inget namn ur 1.6-listningen, inget "ABI 1.6", ingen bilaga I, inget SPEC-I-id. Om vakten: fynd 1. |
| Hemligt | Inga nycklar, tokens, e-postadresser eller privata sökvägar. Den publika serverns adress står inte med. Det interna: fynd 8. |
| Kommandon | Jag prövade dem mot användningstexterna: `vy-dev new/build/serve/handbook`, `vy-cli check-abi/render`, `vy-publish keygen/build/inspect` och `vy-serve` med `--dir`, `--port`, `--bind`, `--public-key`, `--id-dir` och `--host-name`. Också namnet `<namn>.room.wasm`, mallens fem filer och `#![cfg_attr(not(test), no_std)]`, repots adress och att releasezippen har `vy-publish` och `vy-serve`. Allt stämmer. Det som saknas: fynd 2–4. |
| Räcker den | För en 2D-sida, ja. Det hela exemplet `att-gora` (som `sdk_guide_example_builds` bygger), komponenterna, manifestet, budgeten, testerna och publiceringen räcker. För 3D: fynd 2 och 3. För rum: fynd 4. Storleken går bra för ett Claude-projekt. |
| Förordet | Fynd 5. |
| Koden | 115 rader, liten och lätt att läsa. `down` klarar inte kodblock med `~~~` eller rubriker på nivå 6 (de skulle få nivå 7). Inga sådana finns i källorna i dag. Fynd 7. |

## Fynd

**1 (bör). Vakten mot ABI 1.6 håller inte, och inget knyter handboken till statusraden.**

- `the_handbook_has_the_released_abi_and_no_more` letar bara efter "Vy ABI 1.6", rubriken på
  listningen. En rad som "#### Skugga i vrår (ABI 1.6)" i SDK.md går igenom. Det är så det gick
  förra gången: SDK.md fick sitt avsnitt om 1.5 (`2604c25`) före frysningen (`1d727ad`). Görs det
  likadant för 1.6, tvingar grenens eget test in avsnittet i `docs/BYGGHANDBOK.md`, som
  DEVELOPING.md kallar "handboken för den senaste versionen". Den filen följer `main`, inte
  releasen.
- Testets andra halva, att "ABI 1.0" till "ABI 1.5" står i texten, är redan sann av förordet. Den
  märker inte om en listning faller bort.
- Åt andra hållet: listan över delar står i koden. När 1.6 fryses påminner inget om att listningen
  ska in, och nästa release kan inte komma före frysningen. Den skulle alltså få en handbok utan 1.6.
- Rättning: låt testet läsa statusraden i SPEC.md, som mitt gör. Håll sedan det som gäller en version
  under arbete ute ur handboken, till exempel genom att `handbook()` hoppar över varje avsnitt vars
  rubrik nämner en sådan version. Kalla filen i repot handboken för `main`, eller gör den ur den
  senaste taggen.
- Test: `review_0098_the_handbook_follows_the_status_line_of_the_spec` är grönt i dag. Det fäller
  bygget om handboken nämner en version under arbete, dess bilaga, dess SPEC-id eller ett namn som
  dess listning lägger till. Det fäller också om en version som statusraden kallar fryst saknar sin
  listning.

**2 (bör). Ett 3D-spel går inte att skriva med bara handboken.**

- Förordet skickar spelen till del 4, som är ABI:ts register. Sidan skriver mot `vy_sdk::m3`, och
  den typen beskrivs inte: fälten i `m3::Scene` och `m3::Mesh` saknas, liksom `Model::new`,
  `vertex`, `triangle` och `Mesh::new`. `Scene` har ingen `Default`, så alla 17 fälten måste skrivas,
  och listningens namn skiljer sig från SDK:ts: `cx, cy` mot `centre`, `shadow_c`/`shadow_r` mot
  `shadow_centre`/`shadow_radius`, `m[12]` mot `matrix` och `flags` mot `unlit`, `casts` och
  `receives`.
- Hur ögat ligger (x åt höger, y uppåt, z längs blicken, och `focal` i logiska pixlar för en enhet
  på avståndet 1) står bara i rustdoc och i SPEC bilaga D. Assistenten gissar, och användaren får
  skicka tillbaka kompileringsfel tills det stämmer.
- Rättning: ett avsnitt i SDK.md med en hel liten scen (en låda, ögat och solen), byggd av ett test
  som `sdk_guide_example_builds`. Då kommer den med i handboken.
- Test: `review_0098_a_3d_page_can_be_written_from_the_handbook_alone`, ignorerat.

**3 (bör). Med `vy-cli render` som handboken lär ut går det inte att se en sida med bilder eller en
sida som bygger över flera frames.**

- `--resource <fil>` (en per resurs, i manifestets ordning) och `--frames` står ingenstans. Utan
  `--resource` svarar värden `E_RESOURCE` på varje bild (SPEC-6.5.1). Utan `--frames` ritas bara
  den första framen, och SDK.md råder en sida med en stor värld att ladda upp den över flera.
- Projektmallens `CLAUDE.md` har `--resource`, men handboken tog inte med den.
- Rättning: en rad i förordets steg 5 och i DEVELOPING.md under "För hand".
- Test: `review_0098_the_handbook_renders_a_page_with_images_and_many_frames`, ignorerat.

**4 (bör). Det står inte hur ett spel med rum byggs och provas lokalt.**

- Del 9 har regelmodulens exporter och protokollet. Den säger inte hur en regelmodul blir en fil: en
  crate med `crate-type = ["cdylib"]`, `no_std` och utan `vy-sdk`, så att den inte importerar något.
- `vy-dev serve`, som enligt förordet visar sidan medan man bygger, har inga rum och ingen
  ID-tjänst (`serve.rs`, rad 437). Ett spel med rum måste byggas med
  `vy-publish build --origin http://localhost:8080` och serveras av `vy-serve --dir`, med
  `<namn>.room.wasm` bredvid. Det står bara utspritt, och delvis i EXEMPEL.md, som inte är med.
- Rättning: ett kort avsnitt med stegen för ett spel med rum, i `docs/multiplayer/README.md` eller
  DEVELOPING.md.
- Inget test, eftersom det gäller text.

**5 (liten). Förordet.**

- "`tassar` (ett spel med rum)" stämmer inte. Tassar spelas av två vid samma tangentbord och
  begär ingenting (EXEMPEL.md). Bara Arena har rum.
- Arena på `main` kräver ABI 1.6 (`conformance/manifests/arena.json`). "Fullständiga exempel finns
  i repots `modules/`" leder alltså till kod som ingen släppt klient kör. Peka på taggen.
- "Vem som spelar kan sidans server veta genom Vy-ID": rummen vet det inte (del 10, "Det som inte
  är byggt än"). Skriv det.
- I steg 5 saknas `--grant`, fast mallens sida har ett textfält och begär `ime`.
- I övrigt är svenskan enkel och rätt, och förordet lovar inget som projektet inte håller.

**6 (liten). Hänvisningar till filer som assistenten inte har.**

- Del 1 hänvisar två gånger till "docs/SDK.md", som är del 2 i handboken. Del 2 hänvisar till
  "huvudet på `conformance/cases.toml` i repot", och del 3–8 och 10 till `SPEC.md` och till
  källfiler.
- Rättning: en mening i förordet om att be användaren om filen ur taggen när en del hänvisar utanför
  handboken. Eller skriv om länkarna när delarna sätts ihop.
- Varje del har dessutom två rubriker i rad, till exempel "Del 3: Värdens anrop: ABI 1.0" och sedan
  "Vy ABI 1.0 – fryst förteckning". Det är bara kosmetiskt.

**7 (liten). `vy-dev handbook | head` får panik.**

- Utdata som ingen läser ger "failed printing to stdout: Broken pipe" och slutkoden 101. Med
  `--out` till en katalog som inte finns blir felet "No such file or directory", utan sökväg.
- Rättning: skriv med `std::io::Write` och låt ett `BrokenPipe` sluta tyst. Ge `fs::write` ett
  sammanhang som de andra kommandona har.
- Test: `review_0098_the_handbook_to_a_closed_pipe_does_not_panic`, ignorerat.

**8 (ägarens beslut). Del 9 och delar av del 10 är skrivna för projektet.**

- Där står ägarens beslut med datum och citat, Railway (på 15 rader), granskningar och
  PR-nummer, Arenas regler i detalj och en beskrivning av en brist i v0.4.0 ("samma klick ger där
  vilken sida som helst vilken rättighet som helst").
- Inget av det är hemligt, för allt står redan i repot. Men det är omkring 300 rader som en
  assistent läser som instruktioner. Antingen tas de med som de är, eller så får handboken en
  kortare del om rum och Vy-ID för den som bygger (se fynd 4).

## Det jag inte prövade

Jag har inte gett handboken till en assistent och låtit den bygga en sida, och jag har inte byggt
mallen till wasm. Jag körde inte `cargo test --workspace` eller de andra grindarna, bara
`vy-dev`:s bibliotekstester, grenens tre och mina fem, och spec-spårningen (251 av 251). Att testet
fäller bygget när en källa ändras har jag inte prövat genom att ändra en källa, eftersom jag inte
får röra dem; det följer av `include_str!`. Windows och macOS har jag inte prövat.

## Rekommendation

Slå ihop. Ta fynd 1 senast i den PR som skriver om 1.6 i SDK.md: lägg in mitt test eller ersätt
grenens med det. Ta fynd 2–4 innan handboken nämns för någon utanför projektet, och ta bort
`#[ignore]` från testerna för 2 och 3. Fynd 5–7 kan tas när som helst. Fynd 8 är ditt.

## Efter granskningen

Författaren tog alla fynd. Alla fem testerna i `review_0098.rs` är gröna, och inget är ignorerat.

- **1.** `handbook::UNDER_WORK` räknar upp versionerna under arbete, i dag 1.6. Ett avsnitt vars
  rubrik nämner en sådan version tas bort ur handboken, var det än står och med allt under sig.
  Granskarens test håller listan mot statusraden i `SPEC.md`. Grenens eget test kräver nu
  listningens rubrik för varje fryst version. Ett nytt test visar att avsnitt tas bort.
- **2.** SDK.md har fått ett stycke om ögat och matriserna: hur `view`, `matrix`, `focal` och
  `centre` ligger, fälten i `Mesh` och hur en modell byggs. Där finns också en hel liten 3D-sida,
  en kub som snurrar på ett golv. Den behöver ingen `libm` och ber om nästa frame. Det nya testet
  `sdk_guide_3d_example_builds` bygger den till wasm som en modul för ABI 1.1 och kör fem frames
  och sidans egen test.
- **3.** `--grant`, `--resource` och `--frames` står nu i förordets steg 5 och i DEVELOPING.md
  under "För hand".
- **4.** Förordet har ett nytt stycke: "Ett spel med rum, på den egna datorn". Det tar upp
  regelmodulens crate, `vy-publish build --origin http://localhost:8080` och
  `vy-serve --dir` med `<namn>.room.wasm`, och säger att `vy-dev serve` saknar rum.
- **5.** Tassar beskrivs nu rätt. Exemplen pekar på taggen för versionen. Det står att rummen ännu
  inte vet vem som spelar.
- **6.** Förordet säger att assistenten ska be om filen ur taggen när en del hänvisar utanför
  handboken, och att `docs/SDK.md` är del 2. De dubbla rubrikerna står kvar.
- **7.** `vy-dev handbook | head` slutar tyst, och `--out` säger vilken fil det gällde.
- **8.** Författaren beslutade, och ägaren kan ändra det: handboken lämnar bort tre avsnitt i del
  9 ("Det viktigaste att veta först", "Arena" och "Vad som är ägarens beslut") och avsnittet
  "På Railway" i del 10. Det som gäller den som bygger står kvar.
