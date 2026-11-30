# PR #30 – vy: `dl_sprite` och `SPRITE` byggda (ABI 1.1, SPEC bilaga D)

Granskat: `2f4346e` (specen efter granskning 0029) och `0869c68` (bygget, 61 filer) på grenen `abi-1.1`, i
eget arbetsträd, av en agent som inte skrev dem. Omfånget är ägarens beslut och omprövas inte här.

**Vad ändrades.** Ritregeln för `SPRITE` står nu själv och i heltal (SPEC-D.3.2), och en sida för en nyare
klient visar sin `fallback` med en rad om versionen (SPEC-4.3.3). Bygget lägger till importen `dl_sprite`,
opkoden i referensen, fönstrets mjukvaruväg och GL-skuggaren, manifestets minor-version hela vägen till
flikprocessen, `Frame::sprite` i SDK:t, referenssida 13 med fem guldbilder och en spärr mot release.

**Spec-id som berörs.** SPEC-4.3.3, 4.3.4, D.1.1, D.2.1, D.2.2, D.3.1–D.3.4. Lästa mot dem: 5.3.3, 5.3.5,
6.3.1, 6.5.1, 8.3.1, 9.1.2, 11.3.2.

**Risk.** Koden gör det texten säger, så långt jag har kunnat pröva. Det som kan bli fel ligger runt den.
(1) Fryses bilaga D som den står går avrundningen att läsa på två sätt, och två klienter väljer då olika
källpixel för en sprite som sticker ut över dukens vänstra eller övre kant (fynd 1). (2) GL-vägen har bara mött
llvmpipe, dess självprov når aldrig tal över 2^31, och klienten säger inte om provet föll (fynd 4–5).
(3) Testerna bevisar mindre än hotanalysen säger: tio mutanter som inte är likvärdiga överlevde (fynd 3, 4,
6, 7, 10). Drabbade: sidförfattare och den som bygger en andra klient. Inget av det når en användare före
frysning och release, som `release.yml` vägrar.

**Bevis.** Kört av granskaren, felsökningsbygge, GL på llvmpipe (Mesa 25.2.8):
- Granskning 0029: fynd 1–5 och 10–12 är åtgärdade; 6, 7 och 8 delvis (fynd 2 och 4–7 här); 9 väntar på
  ägaren, och `SPRITE` ärver inte längre felet.
- Frysningen håller: `docs/ABI-1.0.md` har SHA-256 `641abd66…3e70`; §5 och bilaga A är byte för byte som i
  `24c3dd5`, bilaga C så när som på en tomrad; ingen guldbild är ändrad; de 21 äldre modulerna är
  `ABI 1.0: OK`, `sprites` är 1.1 och byggs om till samma 9 587 byte. `IMAGE` ritas av samma uttryck som förut.
- Konformans: 133 fall, alla 0,000 %. GL-testet grönt; anteckningens tal stämmer (1 869 instanser, 480
  sprites och 6 749 506 pixlar utan avvikelse, 0,191 % och som mest 33 under klipp).
- En egen modell av SPEC-D.3.2 (numpy `float32`, heltal i Python) mot `SpritePlace`: 60 000 fall, koordinater
  till ±2^24, skala till 8, duk till 16 384, källa till 8 192. Samma kanter, pixlar och kolumner, och
  skuggarens summa under 2^32 i varje fall.
- 77 mutanter: 62 fällda, 15 överlevde (tabell nedan). De 15 skalen är riktiga tester med samma namn; inget
  test är borttaget. `spec_trace` 152/152, `rustfmt` utan diff, clippy på sex av bibliotekens crates.
- Arket är original: `generate.py` ger `ark.png` byte för byte. Fuzzmålet hänger inte: korpus och 1 500
  muterade listor ritas på under en sekund, och 180 000 till med ett annat frö gav ingen panik.

**Nya beroenden.** Inga. Arbetsytans `Cargo.toml` och `Cargo.lock` är orörda; `modules/sprites` beror bara
på `vy-sdk`.

**Hotbild.** Ny ABI-import: [`hotanalys-dl-sprite.md`](hotanalys-dl-sprite.md). Hot 1–3 och 5 håller i prov: i
värden och i ritvägarna fälls varje mutant som släpper en källrektangel utanför bilden, en okänd bit eller
fel version, och den som ritar frågar den bild den själv har. Hot 6 är läst, inte kört. Hot 4 (olika bild i
olika klienter) är inte stängt: fynd 1, 3 och 4.

**Rekommendation.** Merge efter fynd 2 (ett påstående om `vy-dev` som inte är sant) och fynd 8
(prestandagrinden körd och redovisad). Frys inte bilaga D före fynd 1 och 3–6, och låt ägarens dator köra
GL-vägen först efter fynd 5.

## Fynd

1. **Bör rättas, före frysningen – SPEC-D.3.2 går att läsa på två sätt.** `SPEC.md:396`.
   - "Närmaste sextondel (halva uppåt)" säger inte vart en negativ halva går. Koden och testerna räknar
     `⌊16·v + ½⌋` (mot plus oändligheten); "halva från noll", som `round()` i C, är en lika rimlig läsning.
     Exempel: `x = −12,875`, `w = 20`, skala 1,25, källbredd 64. Kanten är −257,5 sextondelar: `L = −257`
     eller `−258`, och pixelkolumn 1 får källkolumn 44 eller 45. Halvor uppstår vid åttondels koordinater i
     skala 1,25. I koden hålls riktningen av en enda rad (`at(-0.03125, …).l == 0`, `raster.rs`).
     Förslag: skriv formeln, *"`L = ⌊16·(x·s) + ½⌋`, och likadant för `R`, `T` och `B`"*.
   - "Räknade i `f32` i den ordningen": säg att summan `x + w` avrundas till `f32` först och produkten
     sedan, var för sig till närmaste (IEEE 754 binary32, ingen sammanslagen multiplikation), och att `s` är
     skalan i SPEC-6.3.1 som `f32`.
   - Utanför texten: klienten ritar ingenting när en kant har belopp över 2^31 (`sixteenths`,
     `raster.rs:909`). Det nås bara vid skala över 64. Skriv in gränsen i SPEC-D.3.4 eller begränsa skalan.
   - SPEC-D.2.2 räknar upp villkoren för `E_RESOURCE` men inte det fjärde koden har: paketets avkodade bilder
     ryms inte (256 MB, `image.rs`). Sammansättningen ("bildens egen alfa") är som för `IMAGE` inte bestämd
     till biten; regeln är exakt om vilken pixel, inte om blandningen.

2. **Måste rättas före merge – `vy-dev build` vägrar inte.** `docs/SDK.md:166` och `docs/notes/abi-1.1.md:120`
   säger att `vy-dev build` vägrar bygga en sida som anropar `sprite` under ett utkast som säger 1.0. Prövat:
   en ny mallsida med ett `f.sprite(…)` och `"abi": "1.0"` ger `ABI 1.1: OK`, en *varning* ("the frame check
   could not run the module … SPEC-4.3.4"), `ok`, slutkod 0 och ett signerat paket. Steg 2 prövar modulen utan
   utkastets version (`vy-dev/src/build.rs:190`), och en frame-kontroll som inte går är en varning (`:248`).
   Klienten avvisar sedan sidan (prövat i `vy-shell`), så inget farligt händer, men meningen är falsk och
   testet granskning 0029:6 bad om för `vy-dev` finns inte. Förslag: `report.newer_than(draft.abi.minor)` i
   steg 2 och fel om det ger problem, med ett test i `vy-dev`; eller stryk `vy-dev` ur de två meningarna.

3. **Bör rättas – ordningen `(x + w)·s` prövas inte av något test.** Mutanten `x·s + w·s` (`raster.rs:920`)
   överlever hela `vy-render`. Modellen i testet (`rule_edges`, `lib.rs`) har samma uttryck som koden, och de
   slumpade fallen träffar skillnaden för sällan: 25 av 3 000 000 i mitt svep. Vittne: `x = 35,156`,
   `w = 3,669`, skala 1,25 ger `R = 776` enligt texten och 777 med den andra ordningen, och pixel 48 ritas
   eller inte. Det är den här meningen SDK-guidens löfte om brickor (`x += w`) vilar på. Förslag: tre fasta
   fall i `spec_d_3_2_sprite_placement_in_integers` med `L` och `R` som utskrivna heltal, räknade utanför koden.

4. **Bör rättas – GL: självprovet når aldrig tal över 2^31.** Kommentaren (`gl.rs:931`) säger att täljaren
   där passerar 2^31 och att en division med tecken då blir fel. Den största täljaren i de tjugo fasta fallen
   är 1 215 945 216, 57 % av 2^31: remsorna är `fill::MAX_SIDE` = 8 191 långa (`gl.rs:947`), inte dukens
   16 384. En skuggare som delar med tecken klarar provet och hela GL-testet. Med en egen rad i testet (duk
   16 384 × 2, ark 8 192 brett) ritar den skuggaren 2 812 pixlar fel, som mest 187 nivåer, på GL och utan att
   lämna över; den riktiga skuggaren ritar samma rad utan avvikelse, så räkningen över 2^31 stämmer på
   llvmpipe. Förslag: låt sprite-provets remsor vara `MAX_CANVAS_SIDE_PX.min(max_texture)` och lägg till
   `x = −60 000`, `w = 16 000 000`. Två saker till som inget test fäller: klämningen mot `SPRITE_MAX_SPAN`
   (behövs från skala 8) och att provet alls körs när rastreraren skapas (`gl.rs:832`).

5. **Bör rättas – klienten säger inte om sprite-provet föll.** `GlRaster::sprites()` anropas bara av testet.
   Loggraden i `vy-shell/src/gl.rs:313` säger hur polygonernas prov gick men ingenting om sprites; faller
   provet ritas varje bild med en sprite tyst av processorn. På ägarens kort är den raden det enda sättet att
   se utfallet av det som aldrig mött ett kort. Förslag: lägg utfallet i `describe()`, och låt det bära antalet
   prövade sprites så att GL-testet kan kräva att provet kördes.

6. **Bör rättas – skadespårningen: `op_eq` utan `src` överlever.** En figur som byter ruta på stället ritas
   då inte om i fönstrets mjukvaruväg. Koden jämför `src` (`renderer.rs:797`), men redigeringen i testet byter
   alltid `flags` samtidigt (`renderer.rs:1119`), så testet kan inte skilja. Granskning 0029:7 bad om just
   det, och hotanalysens tabell säger att det prövas. Förslag: en gren som bara ändrar `src`, en som bara
   ändrar `flags`.

7. **Bör rättas – SDK:ts mock: ordningen och `flags` är oprövade.** Tre mutanter i `mock.rs:505` överlever:
   utan kontroll av `flags`, med `E_ARG` före `E_RESOURCE`, och utan kontroll av resursen. `Frame::sprite`
   stoppar id 0 själv och `Mirror` kan inte uttrycka en okänd bit, så `spec_d_2_1_sprite_binding` når aldrig
   dit, tvärtemot hotanalysens rad för hot 1. Förslag: tre anrop av `raw::dl_sprite` inne i en frame.

8. **Måste rättas före merge – prestandagrinden är varken körd eller nämnd.** CLAUDE.md kräver `bench
   --compare` före och efter av varje PR. Tidigare commits har skrivit ut när den inte körts; här står
   ingenting, i commit eller anteckning. Den här gången rör ändringen det benchen mäter: den inre slingan för
   `IMAGE` är omlagd kring `composite` med två slutna funktioner, och benchens bild ritar 40 bilder genom
   den. Dessutom läggs tjugo ritningar med avläsning och ett ark om 8 192 × 3 till varje start av
   GL-rastreraren (SPEC-13.1.1). Jag har inte kunnat mäta (inget release-bygge här). Förslag: kör benchen på
   `24c3dd5` och `0869c68` i samma session och skriv talen i anteckningen, med vad självprovet tar.

9. **Bör rättas – en klient med 1.1 kan lämna repot förbi spärren.** `macos-app.yml` bygger `Vy.app` från
   `main` och lägger den som artefakt, och `docs/MAC.md:8` pekar användare dit. Spärren i `release.yml` är
   rätt skriven (en tagg ger tom `dry_run` och stopp; följande jobb hoppas över), men den hänger på en fras i
   `SPEC.md` som inget test binder till `IMPORTS_1_1`. Förslag: samma steg i `macos-app.yml`, och ett test i
   `vy-cli` som kräver frasen så länge `docs/ABI-1.1.md` inte är låst till en SHA-256.

10. **Notering – tester som är tunnare än de ser ut.** `dl_sprite` med tom eller negativ rektangel prövad
    före resursen överlever (lägg `[0, 0, 0, 0]` och `[-1, 0, 1, 1]` till raden med felaktiga id:n,
    `vy-runtime/src/tests.rs:4462`). Raden om nyare klient visas också för en avvisad sida med klientens egen
    version om villkoret är `>=` (`shell.rs:2312`); inget test har en sådan sida med `fallback`. En skuggare
    som delar i flyttal fälls av 4 pixlar av 155 636 i självprovet och av ingen av de 460 genererade.

11. **Notering – texter som inte stämmer.**
    - Felet börjar "module violates ABI 1.0:" (`vy-runtime/src/lib.rs:131`), också i vyn "Sidan kräver en
      nyare Vy" och när modulen bryter mot 1.1. Bör rättas; en rad.
    - `docs/ABI-1.1.md:5` och `abi_doc.rs`: "inte fryst förrän en klient med 1.1 är släppt". Bilagan säger
      sedan 0029:8 att den fryses genom ett `spec:`-commit före varje release.
    - `docs/notes/abi-1.1.md:31`: "varje ny mening har ett ignorerat test" gällde före bygget.
    - `README.md:17`: "byggd på `main`"; grenen är `abi-1.1` tills den är sammanslagen.
    - `docs/SDK.md:164` och hotanalysen: "tre lager ryms, ett fjärde inte" gäller fönster om en megapixel
      eller mer. I 1280 × 800 ryms fyra, i 800 × 600 åtta.
    - Hotanalysens rad för `spec_d_3_2_…` säger "och klipp"; det testet har inga klipp (de finns i
      speglingstestet och i de slumpade listorna).
    - `shell.rs:4498`: kommentaren till `find_tab` har hamnat överst i kommentaren till `needs_newer_client`.
    - `spec_4_3_3_a_newer_minor_is_refused` i `vy-manifest` prövar att manifestet *godkänns*;
      `AbiVersion::runs_on` används bara i tester. Mallen i `vy-dev` säger att `check-abi` slutar med
      `ABI 1.0: OK`, vilket inte gäller en sida med sprites.

12. **Notering – IPC och inspelningar.** `Load` fick sitt nya fält mitt i meddelandet, och en `.vyrec` är
    råa meddelanden utan version. En `Load` i den släppta klientens form avkodas inte (`Err(Short)`,
    `Err(Value("entries"))` i två prov): gamla inspelningar går inte att spela upp. Det felar rent, och
    anteckningen nämner det inte. Kodcachen berörs inte: `verify` körs före varje laddning, också vid träff.

13. **Notering – övrigt.** Guldbilderna för `sprites` innehåller en `IMAGE` med `fit` 2 (hela arket), så en
    rättning av 0029:9 kan ändra dem. En sprite som listan ljuger om stoppas två gånger på väg till
    grafikkortet: det torra passet lämnar inget avtryck, och GL-armen frågar `Source::part` igen. Var för sig
    går vakterna att ta bort utan att något test märker det; tillsammans fälls det (tabellen). För koordinater
    över 2^24 finns bara den första vakten: GL-armen har ingen egen `sane`. En sida med bara sprites får sin
    bild skickad till huvudprocessen (`tab.rs:443` går efter vad som är avkodat), men ingen sådan sida är körd.

## Mutanter

En rad ändrad i taget, återställd efter varje. Testkommando per grupp: `cargo test -p vy-render --lib`,
fyra tester i `vy-runtime`, `cargo test -p vy-sdk`, `spec_4_3` och `ipc::tests` i `vy-shell`, och GL-testet.

| Mutant | Utfall |
| --- | --- |
| `sixteenths` utan `+ 0,5`; halva från noll; halva till jämnt | fällda (halva från noll bara av en rad i `spec_d_3_2_sprite_placement_in_integers`) |
| mitt på vänsterkanten utanför; mitt på högerkanten innanför; kolumn utan `+ 8`; rad räknad med bredden | fällda |
| spegling glömd i x; i y (`Source`) | fällda av `spec_d_3_3` |
| `Source::part` utan `flags`; med bit 7 tillåten; utan `w = 0`; utan gräns i x eller y; en pixel för generös i x eller y | fällda av `spec_d_3_4` |
| debitering för det synliga i stället för hela; ingen debitering; utan `sane`; utan avtryck | fällda |
| **`(x + w)·s` räknat som `x·s + w·s`** | **överlevde** (fynd 3) |
| **`op_eq` utan `src`** | **överlevde** (fynd 6); utan `flags`: fälld |
| `sixteenths` utan gränsen 2^31 | överlevde; likvärdig under skala 64 |
| avtryck också för en sprite listan ljuger om | överlevde; likvärdig i pixlar |
| M3-rastreraren (testkod): utan spegling, utan `+ 0,5`, utan `flags`, högerkant innanför | fällda; **halva från noll överlevde** |
| `dl_sprite`: `flags` före resursen; utan `flags`; bara låga byten; en pixel för generös; utan `sx ≥ 0`, `sy ≥ 0`, `sw ≥ 1`; utan `E_DL_FULL`; utan `E_DL_STATE`; summor i 32 bitar; id i 16 bitar; utan debitering | fällda av `spec_d_2_1` och `spec_d_2_2` |
| **`dl_sprite`: tom eller negativ rektangel prövad före resursen** | **överlevde** (fynd 10) |
| `verify` utan prövning mot klientens minor; utan `newer_than`; `>=`; alltid klientens egen minor | fällda |
| **mocken: utan `flags`; `E_ARG` före `E_RESOURCE`; utan resurskontroll; utan räkning av opkoder** | **överlevde** (fynd 7) |
| mocken: en pixel för generös; `Frame::sprite` utan spegling, med ombytta fält, utan id 0, utan räkning; `Source::cell` som slår runt | fällda |
| `tab.rs` eller `shell.rs` med klientens egen minor; raden om nyare klient borta, under `fallback`, eller alltid; minor tappad i IPC | fällda |
| **raden om nyare klient med `>=`** | **överlevde** (fynd 10) |
| skuggaren: division i flyttal; utan rest; utan spegling i y; ett fallet prov som inte stoppar | fällda |
| **skuggaren: division med tecken** | **överlevde** (fynd 4) |
| **utan klämning mot `SPRITE_MAX_SPAN`; utan självprov vid start** | **överlevde** (fynd 4) |
| GL-armen utan egen kontroll av källan | överlevde; nås inte utan avtryck. Tillsammans med avtryck för en ljugande sprite: fälld ("12 instances with them and 2 without") |

## Det jag inte har prövat

- Inget riktigt grafikkort, bara llvmpipe. Inget på macOS eller Windows.
- Hela `cargo test --workspace` är inte kört. Körda: `vy-abi`, `vy-dl`, `vy-manifest`, `vy-sdk`, `vy-render`
  (bibliotekets alla), `vy-runtime` (bibliotekets alla), i `vy-shell` bara `spec_4_3`, `ipc::tests`,
  `fuzz_regressions` och GL-testet, i `vy-cli` bara `abi_doc`, `spec_4_3_4` och konformansen, i `vy-publish`
  bara `spec_4_3_4`. Inte `vy-proto`, `vy-serve` eller testerna i `vy-dev`. Clippy bara på `vy-abi`, `vy-dl`,
  `vy-manifest`, `vy-render`, `vy-runtime` och `vy-sdk` med förvalda funktioner, inte på `vy-shell` eller
  med `gl`.
- Prestanda: inget release-bygge och ingen `bench` (fynd 8). Vikten 16 i rasterbudgeten är inte mätt.
- `release.yml`, `macos-app.yml` och `publish_site.sh` är lästa, inte körda. `vy-publish build` som program
  är läst (felet kommer före paketet skrivs), inte kört; bara `check_frames` i testet.
- Fuzzern själv (nightly) är inte körd, bara korpus och mutationspasset på stable (30 000 varv per frö).
- Ett ark större än kortets största textur; en sida med bara sprites genom flikprocessen; ett paket med
  nyare minor hämtat över `vy://` (testet öppnar en lokal fil med utkast); en flikprocess av annan version
  än huvudprocessen; en inspelning från v0.3.2 spelad i klienten (bara avkodningen av dess `Load`).
- Min modell av SPEC-D.3.2 är min läsning av texten, med halvor mot plus oändligheten. Den visar att koden
  följer den läsningen, inte att texten bara har den (fynd 1).
- Ingen släppt klient är körd mot `sprites`; att v0.3.2 visar `fallback` är läst ur granskning 0029.
