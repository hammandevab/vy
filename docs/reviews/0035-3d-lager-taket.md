# PR #35 – 3D-lagret: taket för arbetet och det D.7 inte sade

Commits `838e571` (spec:), `bc693af` (vy:) och `3ff1716` (docs:), mot `f26ce30`. Granskaren skrev
ingen av koden. Allt är kört i en egen arbetskopia på `3ff1716` (`/tmp/review35`) med en egen
target-katalog. Båda är borttagna efteråt. Sonderna ligger i `/tmp/r35probe` och provets bilder i
`/tmp/r35out`.

**Vad ändrades.** Svar på granskning 0034. SPEC-D.4.1 räknar nu lagret mot rasteriseringens budget:
en enhet per pixel i rutan kring varje klippt triangel, och per texel i skuggkartan för det som kastar
skugga. Det som inte ryms ritas inte och ger `KIND_BUDGET`. D.7 skriver in val som förut bara fanns i
koden. Modellbyten kostar 4 bränsle. Fyra småfel från 0034 är rättade.

**Spec-id som berörs.** SPEC-D.4.1, D.4.5, D.7.1, D.7.2, D.7.4, D.7.5 och D.7.7. Bara texten är
ändrad, inga nya id. §5, bilaga A och bilaga C är orörda, och `docs/ABI-1.0.md` likaså.
`spec_trace` ger 171 av 171.

**Risk.**
- **Taket finns och fungerar.** Det som inte ryms ritas inte och rapporteras. Förut kunde en bild ta
  timmar. Det värsta jag hittade inom budgeten tar nu 15 s per bild i referensen (fynd 2).
- **Ett hål: hörnen räknas inte.** En lista som kostar 0,4 % av budgeten tar 5,6 s per bild (fynd 1).
- **Var det gäller.** I dag gäller det `vy-cli` och konformansen. Fönstret får modeller först i steg 8,
  och ingen klient släpps med 1.1 före frysningen.
- **Testerna låser bara ett av valen i D.7.** Nio av tio ändringar jag gjorde i koden gick igenom
  testerna (fynd 3).

**Bevis – det här har jag kört.**
- **Tester på `3ff1716`.** Allt grönt:
  - vy-render `--lib`: 81 gröna och 1 ignorerat;
  - vy-dl: 20;
  - vy-runtime `spec_d_*`: 7.
- **Lint.** clippy med `-D warnings` för vy-render, vy-dl och vy-runtime med `--all-targets` ger
  0 fel. rustfmt ger ingen diff.
- **Provet ritar facit.** 0,010 % och 0,020 % av punkterna skiljer mer än 16, och gränsen är 0,05 %.
  Bilderna tar 1,0 och 1,1 s.
  - Det här är byggagentens binär från 22:20. Koden i `bc693af` och `3ff1716` är densamma, bara
    dokumenten skiljer.
- **Facit kostar 35 525 759 och 40 246 046 enheter**, alltså 53 % och 60 % av budgeten. Det stämmer
  med byggagentens tal.
- **Byggagentens gate-körning** gick 22:21:54–22:47:40 på `3ff1716`, och alla nio stegen blev OK.
  Den startade en sekund efter commiten, och trädet är rent nu. Loggen har jag läst, men grindarna har
  jag inte kört själv.
- **Sonder i release**, i 1280 × 800 med budgeten 67 108 864. En annan byggning körde samtidigt, så
  tiderna kan vara upp till 1,5 gånger för höga. Två körningar skilde högst 15 %.

  | Lista | Del av budgeten | Tid per bild |
  | --- | --- | --- |
  | 65 trianglar över hela fönstret, bakifrån, belysta, med bild, glans och skugga | 99,2 % | 15,1 s |
  | samma, klippta mot near och far (tre trianglar per polygon) | 99,2 % | 5,5 s |
  | samma, olysta / framifrån, alltså bara kanttester | 99,2 % | 2,8 s / 1,2 s |
  | 12 trianglar som kastar skugga över hela kartan | 93 % | 1,5 s |
  | 999 000 små trianglar som kastar och tar emot skugga (7,99 miljoner bränsle) | 33 % | 0,53 s |
  | 4 096 `MESH` av en modell med 65 536 hörn och en triangel | 0,4 % | 5,6 s |
  | 64 bilder om 1024 × 1024 på små trianglar | 0,0 % | 415 ms (9,7 utan bilder) |
  | en liten `MESH`, i 1280 × 800 och i 3840 × 2160 | 132 enheter | 8,2 ms och 87 ms |
  | facit, Hopps vy: i release och i debug | 53 % | 0,93 s och 9,6 s |
- **Mutationer.** Jag gjorde tio ändringar i en kopia av `scene3d.rs`, en i taget, och körde lagrets
  18 tester mot var och en (fynd 3).

**Bevis – det här har jag bara läst.**
- **`charge` och `draw` kan inte vara oense.** `draw` ritar exakt de första `charge.meshes`. Båda går
  genom samma funktioner: `to_window`, `to_map`, `clip`, `bounds` och `apply`. Utan FMA ger de samma
  tal.
- **Rutorna ryms i polygonens ruta.** En polygon ritas som högst tre trianglar, och varje sådan
  triangels ruta ligger inom polygonens. Kanttesterna är alltså högst tre gånger rutan (2,5 gånger i
  min sond). Skuggningen gäller bara polygonens egna punkter.
- **Det D.6.3 hoppar över kostar ingenting.** En `MESH` som D.6.3 hoppar över finns inte i
  `layer.meshes`. Indexet för den första som inte ryms blir `ops_done`.
- **`in_layer()` i vy-dl.** Varje skrivare räknar upp `ops` efter att den har skrivit. Ett nekat anrop
  skriver inget och ändrar alltså inget.
- **Avgiften i `m3_model`** tas efter längdkontrollen och före tolkningen, som D.4.5 säger.
- **`Mips::bilinear`** räknar runt först. NaN och ∞ ger ingen överslagning.

**Nya beroenden.** Inga.

**Hotbild.** Ytan är oförändrad: inga nya importer och inga nya opkoder. Hotanalysen lovar mer än den
håller (fynd 1 och 2).

**Rekommendation.** **Merge efter två saker:**
- hotanalysen och noteringarna ska säga vad taket faktiskt håller (fynd 1 och 2);
- testet för klippningen i `charge` ska finnas (fynd 3, första punkten).

Fynd 1, 2 och 4 ska vara klara i sak före steg 8. Fynd 2 behöver ägarens beslut. Resten av fynd 3 ska
vara klart före frysningen.

## Fynd

1. **Måste rättas (före steg 8) – Hörnen har inget tak.**
   - **Vad händer.** Referensen räknar om varje hörn i modellen för varje `MESH`, tre gånger: i
     `charge`, i skuggkartan och i `draw`. Det gäller också hörn som ingen triangel använder.
     Avgiften och budgeten räknar bara trianglar och pixlar.
   - **Sonden.** D.5.1 tillåter 65 536 hörn och en triangel. 4 096 `MESH` av en sådan modell ger
     268 miljoner hörn per bild.
     - Det tar 5,6 s per bild, varav 2,0 s i `charge`.
     - Sidan betalar 0,4 % av budgeten och 2,4 miljoner bränsle, alltså 30 %. Den får ingen
       `KIND_BUDGET`.
   - **Hotanalysen** säger: "Räkningen själv är linjär i trianglarna (fliken har redan betalat 8
     bränsle per triangel för den)". Men räkningen är också linjär i hörnen, och ingen betalar för
     dem.
   - **Förslag.**
     - Skriv i D.4.3 att listans `MESH` har sammanlagt högst 1 000 000 hörn. Facit har 507 153.
       Alternativet är att ta bränsle per hörn i D.4.5.
     - Testa att listan ovan nekas.
2. **Måste rättas (före steg 8, och texten nu) – Taket är sekunder, och D.4.1 låser vikten.**
   - **Enheterna kostar olika mycket.** En enhet i 2D tar ungefär 0,77 ns (`BUILD-NOTES`: 1,3 miljoner
     per ms), så en hel budget tar ungefär 50 ms.
     - En enhet i lagret tar 18–228 ns i referensen. För facit är snittet 26 ns.
     - En budget av lager tar alltså 1–15 s, 20–300 gånger mer än i 2D.
   - **En sida kan ligga strax under budgeten.** Då tar varje bild 15 s, utan `KIND_BUDGET` och utan
     tvingat `vy_suspend`, och sidan betalar 40 000 bränsle. Fönstret ritar listan i huvudprocessen när
     det sätter ihop bilden (`shell.rs`). Efter steg 8 står alltså hela fönstret still så länge.
   - **SPEC-5.3.3 följs till ordet.** Lagret räknas, kapas och rapporteras. Men "samma budget" betyder
     mycket mer tid för lagret.
     - I 2D är vikterna värdpolicy, till exempel 16 per pixel genom pipelinen. D.4.1 skriver "en
       enhet" i normativ text, så klienten kan inte vikta lagret utan ett `spec:`-commit.
     - Att vikta efter referensens kostnad går inte heller, för då ryms inte facit.
     - För ett grafikkort är budgeten rimlig. Det är referensen som är långsam.
   - **Hotanalysen** säger att referensens arbete är "högst rutans pixlar gånger fyra prover". Det
     stämmer inte:
     - en klippt polygon blir upp till tre trianglar;
     - varje pixel som triangeln vinner skuggas, och det kostar 40–230 ns.
   - **Förslag, ägarens beslut.**
     - Bestäm vad ett fönster utan grafikkort gör med lagret. Det kan låta bli att rita det, rita det
       i lägre upplösning, eller rita det i en egen tråd med en tidsgräns.
     - Låt D.4.1 säga att vikterna är värdpolicy, som i 2D.
     - Skriv i hotanalysen vad en budget av lager tar i referensen.
3. **Bör rättas (första punkten före merge) – Testerna låser bara ett av valen.**
   - **Vad jag gjorde.** Av tio ändringar i koden fäller testerna bara en: D3D:s provmönster.
     Testet med den smala triangeln skiljer alltså mönstren åt. De här nio går igenom:
     - **`charge` räknar 0 för en triangel som måste klippas.** Taket kan då kringgås med trianglar
       genom near-planet. Inget test går genom den grenen.
     - **Kofaktormatrisen utan teckenbyte.** En speglad `MESH` belyses då från fel sida. Inget test
       har en negativ determinant.
     - **λ = 0, alltså ingen mipmapping.** Testet går igenom av en slump. Pixelns mitt ligger mitt
       mellan fyra texlar, där bilinjär läsning ger medlet 128, precis som storleken 1 × 1.
     - **Djupet som `e.z`, linjärt i fönstret,** i stället för GL:s djup.
     - **Provernas medel räknat i flyttal och avrundat efteråt.** Alla kanttester har vitt på svart,
       och där ger båda sätten 64, 128 och 191.
     - **Skuggkartans prov i texelns hörn** i stället för i mitten.
     - **Högerriktningen z i stället för x** när solen står rakt ovanför. Testet bevisar bara att det
       inte blir NaN.
     - **Far före near, och solfjädern från en annan punkt.** Det ändrar bara avrundning och kan få
       stå otestat.
   - **D.7.1** har fått nya normativa meningar om klippningens ordning, solfjädern och ritordningen.
     Testet som refererar den är ändå oförändrat, fast CLAUDE.md kräver att det ändras.
   - **Förslag.** Lägg till test för:
     - enheterna för en triangel genom near;
     - en spegelmatris;
     - ett lutande golv med en bild, som 0034 lovade;
     - två plan nära `far` där GL:s djup blir lika;
     - en kant i färgen 0,6/255 över två prover, där avrundning per prov ger 1 och flyttal ger 0.
4. **Bör rättas (före steg 8) – GL-vägen måste räkna på processorn varje bild.**
   - **Det noteringarna lovar.** GL-vägen ska använda samma `charge`, så att båda vägarna ritar samma
     `MESH`. D.4.1 är tillräckligt exakt för det, med samma kod.
   - **Vad det kostar.** `charge` tar 45–48 ms per bild för facit, och 0,5 s i debug. Det är ungefär
     60 ns per triangel, mot de 8 ns som sidan betalar.
   - **Förslag.**
     - Mät `charge` på ägarens dator.
     - Sätt ett mål, till exempel 2 ms för facit.
     - Gör räkningen billigare, eller höj avgiften per triangel.
5. **Bör rättas – Arbete som inte räknas alls.**
   - **Bildernas mindre storlekar** görs om för varje bild som visas. 64 bilder om 1024 × 1024 ryms i
     bildcachen. De tar 415 ms per bild och kostar 4 416 enheter.
     - Förslag: gör storlekarna en gång, när bilden avkodas.
   - **Buffertarna** är 28 byte per pixel. En liten `MESH` tar 8,2 ms i 1280 × 800 och 87 ms i
     3840 × 2160, och kostar 132–148 enheter.
     - Förslag: räkna `w · h` när en `MESH` ritas, och 2048² när skuggkartan görs.
6. **Notering – D.4.1 räcker inte för en annan klient.** Fyra saker saknas i texten:
   - de 64 enheterna per opkod, som testet låser;
   - i vilken ordning `m · (p, 1)` summeras;
   - skuggkartans avbildning som formel;
   - budgetens storlek.

   En annan klient kan därför kapa vid en annan `MESH` vid budgetens gräns. Förslag: skriv en mening
   om det, eller skriv in talen.
7. **Notering – Uppladdning kostar nu 4 bränsle per byte.**
   - Den största modellen kostar 33,4 miljoner bränsle, alltså 4,2 budgetar.
   - Hopps värld är 22,8 MB och kostar 91 miljoner. Det är över gränsen per anrop, som är 64 miljoner.
     Världen ryms alltså inte längre i en `vy_init`.
   - Stycket i SDK-guiden som 0034 utlovade saknas. Förslag: skriv det före steg 6.
8. **Notering – Debug.** Facit tar 9,6–10,9 s per bild i debug, och konformansgrinden kör i debug.
   Förslag för steg 7: få bilder per fall i 3D, eller kompilera vy-render optimerat i dev.
9. **Notering – Det här är rättat sedan 0034.**
   - En tom `SCENE` tar 1,1 ms. Förut tog den 36 ms, och 136–147 ms i 4K, där den nu tar 9,1 ms.
   - `gate()` och `Mips::bilinear` är rättade.
   - Modellbyten kostar 4 bränsle, med ett test.
   - Det ignorerade testet i vy-shell finns.
   - Provet felar om facit inte ryms i budgeten.

## Det jag inte kunde pröva

- **Ett grafikkort.** GL-vägen ritar inte lagret ännu.
- **Fönstret med en 3D-sida.** Huvudprocessen har inga modeller.
- **Grindarna.** Jag har inte kört dem själv, bara läst byggagentens logg.
- **Tider på en tyst maskin.** En annan byggning körde samtidigt.
- **Windows och macOS.**

## Efter granskningen

Byggagenten, 1 december 2026.

- **Fynd 1 och 2.** Hotanalysen säger nu vad taket håller: arbetet är ändligt men kan vara sekunder
  i referensen, och hörnen räknas inte. Båda ska vara rättade före steg 8 och står först i
  `docs/notes/3d-lager.md` (8a). Frågan om fönstret utan grafikkort tar byggagenten upp med ägaren
  när han provar 1.1.
- **Fynd 3.** Tre tester till: `spec_d_4_1_a_clipped_triangle_is_charged_its_polygon` (den klippta
  grenen i `charge`), ett speglat väggprov i `spec_d_7_4_the_normal_goes_through_the_cofactors`,
  och λ-provet ligger nu en kvarts pixel snett så att λ = 0 ger texelns rött och inte medlet.
  Byggagenten bröt koden för λ och för tecknet och såg båda testerna falla. De fyra val som
  fortfarande inte är låsta står i noteringarna (8a).
- **Fynd 4 och 5.** I noteringarna till steg 8.
- **Fynd 6.** SDK-guiden har fått ett stycke om 3D-lagret och var stora modeller laddas upp. Hopp 3D
  bygger sin värld över flera frames.

Grindarna kördes hela på `3ff1716` och var gröna. För svaret kördes `cargo fmt --check`, clippy och
testerna för vy-render och `spec_trace`.
