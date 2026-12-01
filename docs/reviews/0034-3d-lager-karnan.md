# PR #34 – 3D-lagret: specen och kärnan

Commits `ecc5c55` (spec:), `1db0e5c` (vy:) och `cd695b7` (tools:), mot `bf4e9cb`. Granskaren skrev
ingen av koden. Allt är kört i en egen arbetskopia på `cd695b7` (`/tmp/review34`, borttagen efteråt).
Sonderna ligger i `/tmp/r34probe` och bilderna i `/tmp/r34out`.

**Vad ändrades.** Bilaga D får D.4–D.7: fyra importer (`m3_model`, `m3_drop`, `dl_scene`, `dl_mesh`),
två opkoder (`SCENE`, `MESH`), gränser, avgifter och reglerna för hur lagret ritas, med en hotanalys.
Koden finns i vy-abi, vy-dl och vy-runtime, och vy-render har en referens i mjukvara. Huvudprocessen,
SDK:t, GL-vägen och Hopp 3D är kvar.

**Spec-id som berörs.** SPEC-D.4.1–D.7.7, 19 nya, och bilaga D:s inledning. §5, bilaga A och bilaga C
är orörda, och `docs/ABI-1.0.md` har 0 ändrade rader. `spec_trace` ger 171 av 171 på `cd695b7`, men
152 av 171 på spec-commiten ensam (fynd 8).

**Risk.**
- På `cd695b7` är två grindar röda. Två commits efter granskningen rättar det (fynd 1).
- En sida kan få den som ritar att arbeta i timmar för en budget (fynd 2).
  - I dag gäller det `vy-cli` och konformansen.
  - I fönstret kostar redan en tom `SCENE` 36–147 ms per bild.
  - När huvudprocessen får modeller (steg 8) gäller det fönstret fullt ut.
- D.7 säger inte allt som referensen gör, och D.7.7 gör koden till specen (fynd 3).
- Ingen yta i ABI 1.0 rörs, och ingen klient släpps med 1.1 före frysningen.

**Bevis – det här har jag kört.**
- **Gate-körningen i bakgrunden bevisar inget om PR:en.** Kl. 21:28–21:31, medan den pågick, fick
  arbetsträdet ocommittade ändringar i `vy-sdk`.
  - Teststeget kompilerade inte, så inga tester kördes. Modultesterna föll av samma skäl.
  - Clippy föll på PR:ens egen kod (fynd 1).
  - fmt, `spec_trace`, modulbygget och check-abi blev klara innan ändringarna kom. Konformansen och
    GL-testet använder inte `vy-sdk`. De sex stegen var gröna.
- **Referensen ritar facit.** Jag byggde provet på nytt från `cd695b7` i release.
  - 0,010 % och 0,020 % av punkterna skiljer mer än 16. Bilderna tar 1,1 och 0,9 s. Det stämmer med
    byggagentens tal.
  - Den färdiga binären i `/tmp/koncept/provtarget` (byggd 21:21) gav 0,732 % och 0,874 % och "NOT
    alike". Det är de tal byggagenten anger för D3D:s mönster, så den byggdes före bytet av mönster.
  - Den är nu ersatt med en binär från `cd695b7`. Den gamla ligger i `/tmp/r34work`.
- **Tester på `cd695b7`.**
  - Gröna: vy-abi (29), vy-dl (20), vy-render `scene3d`, `model` och `renderer` (17), och vy-runtime
    `spec_d_*` och `spec_5_2_all_imports_linked` (8).
  - Röda: `spec_5_2_all_imports_bound` i vy-sdk, och `cargo clippy -p vy-render --all-targets -- -D
    warnings` med tre fel.
  - Provet har inget att anmärka på i rustfmt och clippy, och det bygger med `--locked`.
- **ABI-listningarna** stämmer med `vy-cli abi-dump` för både 1.0 och 1.1.
- **Sonder i release** (fynd 2, 3 och 6).
  - Vad som mäts: kostnaden för en tom `SCENE`, för trianglar som täcker hela fönstret och för att läsa
    den största modellen.
  - Vad som prövas: vad en matris med determinanten 0 och en sol rakt ovanför ger.
  - Sonderna lägger modellerna direkt i `ImageCache`, förbi avgiften. Avgifterna har jag räknat ut för
    hand.

**Bevis – det här har jag bara läst.**
- **Ordningen i D.5.1–D.5.4** är exakt den ordning `host.rs` prövar i, och felkoderna är desamma.
- **`layer()` följer D.6.3.** I fem fall ritas inget lager:
  - `SCENE` är ogiltig;
  - `SCENE` står inte först;
  - en `SCENE` eller `MESH` står efter 3D-delen;
  - listan har fler än 4 096 `MESH`;
  - listan har fler än en miljon trianglar.

  En `MESH` ritas inte om modellen saknas, bilden är fel eller ett värde är ogiltigt.
- **D.7 i `scene3d.rs`.** Jag har läst:
  - klippningen mot near och far före projektionen;
  - topp-vänster-regeln i f64;
  - interpolationen, som är perspektivriktig, och derivatorna i pixelns mitt;
  - bildens mindre storlekar, som är `(a + b + c + d + 2) / 4`;
  - ljuset och normalmatrisen;
  - skuggkartan, med förskjutning och marginal;
  - dimman och medlet av proverna.

  Jag hittade ingen panik i release. Index är prövade och divisioner skyddade. Ett NaN ger svart, men
  ingen krasch. Fynd 8 har ett undantag i debug.
- **Snabbvägen och GL-vägen.** En lista som börjar med `SCENE` ritas hel av referensen.
  - `last = None`, så nästa bild ritas också hel.
  - GL-vägen laddar upp bilden.
  - En panik fångas av referensens `catch_unwind` och kostar bara den bilden.
  - Spårningen av ändrade ytor förblir konsekvent.
- **Kvoten och avgiften.**
  - 64 MiB och 4 096 modeller prövas innan modellen läggs in.
  - En modell kostar högst 8,36 miljoner bränsle. Det är under gränsen per anrop, som är 64 miljoner.

**Nya beroenden.** Inga i klienten. Provet får vy-abi, vy-dl och vy-render som sökvägsberoenden, och
commit-texten säger det. Provets lås har 37 nya paket, alla ur vy-renders träd. Fem av dem har
nyare versioner än i arbetsytans lås (fynd 8).

**Hotbild.** Ny: fyra importer och två opkoder, med `docs/reviews/hotanalys-3d-lager.md`. Den påstår
en gräns som inte håller (fynd 2), och två av testerna den nämner finns inte (fynd 5).

**Rekommendation.** **Merge med `95df76c` och `5626ccc` (fynd 1), efter en hel gate-körning på ett rent
träd och efter att hotanalysens text har rättats (fynd 2).**
- Fynd 2 i sak, alltså en gräns för lagrets arbete i spec och kod, ska vara klar innan huvudprocessen
  får modeller (steg 8).
- Fynd 3–5 ska vara klara före frysningen. Fynd 4 behöver ägarens beslut.

## Fynd

1. **Måste rättas (rättat efter granskningen) – Test- och lint-grinden är röda på `cd695b7`.**
   - **SDK-testet.** `spec_5_2_all_imports_bound` i vy-sdk listar 33 importer, men
     `vy_abi::imports()` har nu 37. Testet faller, och jag har kört det. SDK:t är steg 5 och inte med
     i de tre commits som granskas.
   - **Clippy.** `-D warnings` ger tre fel: två `needless_range_loop` i `scene3d.rs` (rad 678 och 687)
     och en `type_complexity` i testerna i `model.rs` (rad 219).
   - **Efter granskningen** kom `95df76c` (clippy) och `5626ccc` (vy-sdk, 572 rader). På `5626ccc` gav
     clippy för vy-abi, vy-dl, vy-render, vy-runtime och vy-sdk 0 fel, och `spec_5_2_*` i vy-sdk var
     grönt. SDK-koden har jag inte granskat.
   - **Förslag.** Ta med båda commits i PR:en. Kör grindarna på ett träd som ingen redigerar i medan
     körningen pågår.
2. **Måste rättas (före steg 8) – Lagrets arbete har inget tak som betyder något.**
   - **Avgiften räknar trianglar, men arbetet är trianglar gånger pixlar.** D.4.3 tillåter en miljon
     trianglar som täcker hela fönstret, och de kostar 8 miljoner bränsle, alltså en budget.
   - **Mätt i release, i 1280 × 800.**
     - 1 000 trianglar över hela fönstret tar 16,6 s.
     - Kastar och tar de emot skugga tar de 50 s.
     - Ritas de bakifrån, så att varje triangel vinner varje pixel, tar det 96 ms per triangel.
     - En miljon trianglar tar alltså 5–27 timmar för en bild.
     - Sidan betalar 8 000 bränsle för de 1 000 trianglarna, en tusendel av budgeten, och 6 116 en gång
       för modellen.
   - **Pixelbudgeten i SPEC-5.3.3 gäller inte lagret.** `raster::render` ritar lagret innan duken och
     dess budget finns.
     - SPEC-5.3.3 hör till 1.0 och gäller fullt ut i 1.1. Koden bryter alltså mot en fryst regel.
     - Grinden för bildbudgeten (SPEC-12.2.4) ser inte heller lagret.
   - **Redan en tom `SCENE` kostar.** Den tar 36 ms i 1280 × 800, 103–116 ms i 2560 × 1600 och
     136–147 ms i 3840 × 2160. En tom lista tar 2–4 ms.
     - Skälet: buffertarna för fyra prover per pixel och skuggkartan på 16 MB allokeras varje bild.
     - Huvudprocessen har inga modeller, så det här gör den i dag med varje bild som har en `SCENE`.
       Sidan betalar ungefär 1 400 bränsle för det.
   - **Facit tar själv 0,9–1,1 s i referensen**, ungefär 125 budgetar. Tills GL-vägen ritar lagret
     körs referensen i huvudprocessen. På datorer utan GL körs den alltid.
   - **Hotanalysen säger "Arbetet växer med trianglarna och fönstret, och båda har tak".** Men
     produkten av dem är 10^12.
   - **Förslag.**
     - Skriv i D.4 att lagret räknas mot budgeten i SPEC-5.3.3. Räkna till exempel enheter per pixel i
       varje triangels ruta i fönstret och per texel i skuggkartan.
     - När budgeten tar slut ritas inte resten av lagret, och det levereras som `KIND_BUDGET`.
     - Allokera ingenting när ingen `MESH` ritas, och ingen skuggkarta när inget kastar skugga.
     - Testa att en lista med en miljon trianglar över hela fönstret blir klar inom en fast gräns.
     - Rätta hotanalysen nu.
3. **Bör rättas – D.7 lämnar val åt koden, och D.7.7 gör koden till specen.**
   - **D.7.7.** Texten säger "Referensen är den ritning i mjukvara som vy-render gör efter D.7". Men
     CLAUDE.md säger att specen är källkoden och att koden får skrivas om. Här ändrar en omskrivning av
     `scene3d.rs` vad som är rätt.
   - **Två luckor har jag prövat.**
     - **Matris med determinanten 0.** Den är tillåten enligt D.5.4, till exempel skalan 0 längs z.
       Normalmatrisen delar då med 0, och en belyst `MESH` blir svart (0, 0, 0). Olyst blir den rätt.
     - **Solen rakt ovanför eller under.** Då finns ingen "uppåtriktning mot världens y" (D.7.5).
       Referensen väljer x som höger. Ett grafikkort som följer texten får NaN.
   - **Fler val gör bara koden.**
     - **Djupet.** Texten säger att det närmaste `e.z` vinner. Referensen jämför GL:s djup i f32, och vid
       lika djup vinner den triangel som ritades först.
     - **Normalen** normeras per pixel efter interpolationen, inte per hörn.
     - **Proverna.** Varje prov avrundas till 8 bitar före medlet, och medlet är
       `(a + b + c + d + 2) / 4`.
     - **Skuggkartan** har ett prov per texel, i texelns mitt, med topp-vänster-regeln. Grannar utanför
       kanten kläms.
     - **Avgiften.** D.4.5 tar betalt "per byte av len", men koden tar inget för ett anrop som nekas
       före kopian.
   - **Förslag.** Skriv in varje val i D.7 med ett test, i ett `spec:`-commit. Låt D.7.7 säga att
     konformansens guldbilder är referensen.
4. **Bör rättas (ägarens beslut) – Gränsen 0,5 % blev normativ, fast det finns data för att skärpa den.**
   - README säger att 0,5 % är grovt och ska skärpas när riktiga grafikkort har rapporterat. Granskning
     0033 (fynd 4) visade att hela figuren ryms under 0,5 % i Hopps vy.
   - Nu finns talen. RTX 2080 Ti ligger 0,001 % från facit, och referensen 0,010–0,020 %.
   - Ändå gör D.7.7 0,5 % till regeln för varje grafikkort. CI håller referensen vid 0,5 %
     (`--limit 0.005`), medan GL-steget har 0,01 %.
   - **Förslag.** Låt ägaren välja gräns, till exempel 0,1 % i D.7.7 och 0,05 % för referensen i CI.
5. **Bör rättas – Jämförelsen mellan referensen och facit körs inte när referensen ändras.**
   - **Arbetsflödet.** `koncept3d.yml` körs bara när `tools/koncept3d/**`, `docs/3d-lager/**` eller
     arbetsflödet självt ändras, och bara på `main`. En ändring i `scene3d.rs` startar det inte.
   - **Provmönstret.** Enhetstesterna (32 × 32) skiljer inte det valda provmönstret från D3D:s. Testet
     har en lodrät kant, och båda mönstren har samma x-lägen: 2, 6, 10 och 14 sextondelar.
   - **Det enhetstesterna inte heller prövar:**
     - λ ur derivatorna;
     - normalmatrisen när skalan skiljer mellan axlarna;
     - skugga till en del (1/9–8/9 av de 3 × 3 texlarna);
     - att lagret inte ritas över gränserna i D.4.3.
   - **Hotanalysens tester.**
     - Två finns inte, inte heller som ignorerade: `spec_d_7_7_the_reference_draws_the_facit`
       (vy-render) och `a_forged_model_is_refused_by_the_main_process` (vy-shell).
     - Fyra andra har ett annat namn eller ligger i en annan crate.
     - CLAUDE.md säger att ignorerade tester är backloggen.
   - **Förslag.**
     - Lägg `crates/vy-abi/**`, `crates/vy-dl/**` och `crates/vy-render/**` i arbetsflödets `paths`.
     - Lägg till ett test med en vågrät kant och ett med ett lutande golv med en bild.
     - Lägg in de två testerna som `#[ignore]` med skäl, och rätta namnen i hotanalysen.
6. **Notering – Avgiften per modellbyte har ingen marginal. Det här betyder avgifterna för Hopp.**
   - **Ingen marginal.** Att läsa den största modellen (8,36 MB) tar 3,9 ms här, alltså 0,47 ns per
     byte. Huvudprocessen ska göra samma sak efter steg 8.
     - Avgiften 1 per byte är alltså ungefär vad arbetet kostar, utan marginal. För byten i en lista är
       marginalen ungefär åtta gånger.
     - Koden motiverar avgiften med att en modell läses en gång och ritas många gånger. Det säger något
       om priset, men det mäter inte arbetet.
   - **Stora modeller.** En modell av största storlek kostar 1,05 budget. Den kan alltså inte laddas upp
     i en `vy_frame` utan att budgeten överskrids.
     - I `vy_init` och `vy_event` gäller bara gränsen per anrop. Det räcker till ungefär sju sådana
       modeller.
     - Hopps värld är 22,8 MB. I `vy_frame` tar uppladdningen minst tre bilder. I `vy_init` ryms hela
       världen i ett anrop.
   - **Trianglarna.** Hopps 755 415 trianglar kostar 6,0 miljoner bränsle per bild, 75 % av budgeten.
     Spelet får ungefär 2 ms kvar.
   - **Förslag.** Mät, och ge modellbyten marginal som byten i en lista. Skriv i SDK-guiden var stora
     modeller ska laddas upp.
7. **Notering – Det här saknas innan fönstret ritar lagret.**
   - **Huvudprocessen har inga modeller.** `tab.images` får aldrig några. En 3D-sida i fönstret visar
     alltså bara `clear` och 2D-delen, och referensen ritar hela bilden varje gång.
   - **Processerna.** Det finns inget `ToShell::Model` och inget `ModelDrop`, och `Models::insert`
     används inte. Två saker är inte gjorda: kvoten per flik i huvudprocessen, och ordningen mellan en
     släppt modell och listan.
   - **Steg 5–9** återstår: SDK:t, Hopp 3D, konformansfallen, GL-vägen och provbygget för Windows.
8. **Notering – Småsaker.**
   - **D.4.2.** `gate()` avslutar 3D-delen innan opkoden kan nekas.
     - Exempel: en `dl_clip_pop` utan push efter en `MESH` ger `E_DL_CLIP` och skriver inget. Ändå får
       nästa `dl_mesh` `E_DL_STATE`, fast den senaste opkoden är `MESH`.
     - Avsluta 3D-delen först när något skrivs.
   - **`docs/ABI-1.1.md`** listar `m3_model` och `m3_drop` under "display list (SPEC-D.2.1)". Raden är
     hårdkodad i `abi_doc.rs`.
   - **`docs/3d-lager/README.md`** stämmer inte längre.
     - Statusraden säger att inget av lagret står i `SPEC.md` eller finns i klienten.
     - Regel 8 säger att punkten flyttas 0,035, och facits grafikprogram har samma tal. D.7.5 säger
       `2,8 · shadow_r / 2048`, vilket blir 0,0355 för Hopps radie 26.
     - README har fasta tal för near, far och skuggkartans räckvidd (0,3, 900 och 80). Nu väljer sidan
       dem.
   - **Spec-commiten ensam** lämnar 19 id ospårade (152 av 171). Noteringarna lovade ignorerade tester
     som backlogg.
   - **Provets lås** har fem paket i nyare versioner än arbetsytans: arrayvec 0.7.9, rangemap 1.9.0,
     zstd 0.14.5, zstd-safe 8.4.0 och zstd-sys 2.2.0. Referensen i CI byggs alltså med andra versioner än
     klienten.
   - **`Mips::bilinear`.** `x0 + 1` kan slå över när `u` är enormt, till exempel i en pixelmitt utanför
     triangeln där 1/z närmar sig 0.
     - I debug ger det panik, som referensens `catch_unwind` fångar. I release slår talet runt.
     - Det här har jag bara läst, inte framkallat.

## Det jag inte kunde pröva

- **Ett grafikkort.** GL-vägen ritar inte lagret ännu.
- **Fönstret med en 3D-sida.** Huvudprocessen har inga modeller.
- **GitHub Actions.** `koncept3d` körs bara på `main`.
- **Hela arbetsytan och `tools/test_modules.sh` på `cd695b7`.** Jag fick inte köra hela arbetsytan, och
  körningen i bakgrunden gällde ett annat träd. PR:en ändrar varken `modules/` eller `vy-sdk`.
- **Windows och macOS.**

## Efter granskningen

Byggagenten, 1 december 2026.

- **Fynd 1.** `95df76c` och `5626ccc` ingår i PR:en. Grindarna kördes om från början på `5626ccc`,
  på ett träd som ingen redigerade i medan de körde; resultatet står i commit-texten.
- **Fynd 2.** Hotanalysen säger nu att arbetet saknar tak, och hur taket ser ut. Taket självt är
  nästa PR, före steg 8: SPEC-D.4.1 räknar lagret mot rasteriseringens budget, en enhet per pixel
  i varje klippt triangels ruta i fönstret och per texel i dess ruta i skuggkartan. Det som inte
  ryms ritas inte och levereras som `KIND_BUDGET`. Facit kostar 35,5 miljoner enheter i Hopps vy
  och 40,2 miljoner i den nära, av 67,1 miljoner i 1280 × 800. Samma PR allokerar ingenting när
  ingen `MESH` ritas och ingen skuggkarta när inget kastar och tar emot skugga.
- **Fynd 3.** I samma PR, med ett `spec:`-commit och ett test för varje val: klippningens ordning
  och solfjädern, GL:s djup och att den första triangeln behåller ett lika djup, avrundningen av
  proverna, normalen genom kofaktormatrisen (en matris med determinanten 0 ger då en normal och
  inte svart), solen rakt ovanför, skuggkartans prov och kanter, och avgiften för ett nekat
  anrop. D.7.7 säger att reglerna i D.7 är referensen.
- **Fynd 4.** Byggagentens rekommendation, som ägaren tar ställning till när han provar 1.1:
  gränsen för ett grafikkort står kvar på 0,5 % tills ett andra märke av grafikkort är mätt,
  eftersom bara ett kort har rapporterat. Referensen i CI hålls nu vid 0,05 % (`--limit 0.0005`)
  i stället för 0,5 %.
- **Fynd 5.** Arbetsflödet `koncept3d` körs nu också när vy-abi, vy-dl eller vy-render ändras.
  Hotanalysens testnamn är rättade. `a_forged_model_is_refused_by_the_main_process` blir ett
  ignorerat test i vy-shell i nästa PR, och `spec_d_7_7_the_reference_draws_the_facit` är strukket
  till förmån för `the_3d_layer_draws_the_facit` och arbetsflödet. Testerna för en vågrät kant,
  ett lutande golv med bild, normalmatrisen med olika skala, skugga till en del och gränserna i
  D.4.3 kommer med fynd 3.
- **Fynd 6.** Avgiften per modellbyte blir 4 i nästa PR, så att den ger marginal mot att både
  fliken och huvudprocessen läser byten. Hopp 3D laddar upp sin värld i flera bilder, och
  SDK-guiden får ett stycke om var stora modeller laddas upp.
- **Fynd 7.** Steg 8, som förut.
- **Fynd 8.** `docs/ABI-1.1.md` grupperar nu `m3_model` och `m3_drop` som modeller och `dl_scene`
  och `dl_mesh` som 3D-lagrets opkoder. README:s status, regel 8 och sidans val av `near`, `far`
  och räckvidd är rättade. Provets lås har samma versioner som arbetsytans. `gate()` och
  `Mips::bilinear` rättas i nästa PR.
