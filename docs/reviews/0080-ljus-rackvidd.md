# PR #33 – ett ljus kostar bara där det når (SPEC-9.3.3)

Granskad: `origin/main..ljus-rackvidd`, två commits: meningen i SPEC-9.3.3 (`spec:`) och koden i
referensen, med hotanalysen. Jag skrev inte koden och har inte ändrat i den. Mina tester ligger i
`crates/vy-render/src/review_0080.rs` (två rader i `lib.rs` tar in den): fyra stycken, alla gröna,
och de visar läget som det är.

**Dom.** Idén håller, och måttet följer meningen: ett ljus som inte når något kostar bara sin
opkod, sexton ljus som når allt kostar fortfarande högst fem gånger, och summan blir densamma på en
och flera trådar. Men två saker bör rättas före merge:

- **Bör före merge:** referensen ritar inte längre som reglerna i kanten av en triangel. Pixelns
  färg räknas i dess mitt, också när mitten ligger utanför triangeln (SPEC-D.7.2, fryst). Där kan
  ett ljus nå, fast det inte når triangelns låda. I mitt test ger referensen 0 där reglerna och
  grafikkortet ger 64 (fynd 1).
- **Bör före merge:** måttet tar längre tid. Varje ljus prövas mot varje triangel, i varje bild, i
  fönstrets process. Med en miljon trianglar tar det 11–18 ms med fyra ljus och 22–35 ms med
  sexton, mot 3–6 ms utan ljus. Förut kostade ljusen ingen tid i måttet (fynd 2).
- **Liten:** grafikkortet prövar fortfarande alla ljus i varje pixel (fynd 3). Testerna täcker
  inte trådarna, `GLASS` eller bilden (fynd 4).

**Vad ändrades.** Förut kostade en upplyst polygon `(4 + n) / 4` av sin ruta, med `n` ljus i
listan, var ljusen än stod. Nu räknas bara de `k` ljus som når triangeln: de vars `at` ligger
närmare än `reach` en låda kring triangelns hörn i världen. Referensen lyser också varje triangel
bara med de ljusen (`reaching`, `mesh_units` och `draw` i `scene3d.rs`). Grafikkortets väg är
oförändrad.

**Spec-id som berörs.** SPEC-9.3.3 (ändrad, inte fryst). Jag har läst den mot SPEC-H.3.1,
SPEC-D.7.2 (fryst, inte rörd) och SPEC-11.3.3.

**Risk.** Fynd 1 ger en liten skillnad mellan referensen och reglerna, och mellan referensen och
grafikkortet. Den syns i kanten av trianglar, nära gränsen för ett ljus räckvidd. Arena 16 blir den första
sidan med guldbilder i linjärt ljus, och de ritas av referensen. Fynd 2 drabbar stora scener med
ljus: varje bild i fönstret blir långsammare.

**Bevis.**

- `cargo fmt --all --check` är ren. `cargo clippy -p vy-render --all-targets -- -D warnings` är
  ren. `spec_trace.py` ger 232 av 232.
- vy-render `--release --lib`: 122 gröna (118 och mina 4), 1 ignorerat (sedan tidigare).
- vy-cli:s tester för fryst text (7) är gröna, och `docs/SPEC-fryst.txt` har ingen diff.
- GL-testet (`VY_GL_REQUIRED=1`, xvfb, Mesas llvmpipe) är grönt, efter `tools/build_modules.sh`.
  Fallet för ljus och glas ger 0,000 % utanför toleransen i alla fyra lägena. Där når ljusen
  långt in i ytorna, så fynd 1 syns inte i testet.
- Ingen modul på `main` använder `LIGHT`, så ingen guldbild berörs, och pixeldiffgrinden täcker
  inte ändringen. Konformansen körde jag därför inte.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad i grunden. Hotanalysen är uppdaterad, men
fynd 2 och 3 saknas i den.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Meningen mot koden | Stämmer. "Närmare än `reach`" är strikt, som koden (`d² < reach²`, `scene3d.rs:376`) och som H.3.1 kräver: vikten är 0 vid räckvidden. Lådan är triangelns före klippningen. `charge` och `draw` räknar hörnen med samma `apply`, så `k` och masken blir samma tal. Polygonen ur klippningen ligger i triangeln, så lådan räcker för den. `GLASS` räknas som `MESH`, och `olyst` ger `k` = 0. `⌊(4 + k) · u / 4⌋` gäller per polygon. |
| Klippta polygoner | Ett ljus som bara når den bortklippta delen räknas ändå. Det debiterar i onödan, men det är vad meningen säger, och det drabbar bara sidan. Detsamma gäller en lång, sned triangel med en stor låda. |
| Avrundning | Liten. Vid gränsen är vikten nästan 0: på avståndet `reach − δ` är den högst ungefär `16 · (δ / reach)²`. Ett fel på några ulp ger ingen nivå i 8 bitar, utom med en räckvidd nära 2^-20 eller koordinater nära 2^20. Där är ett ulp lika stort som räckvidden, och ett prov kan skilja. Determinismen påverkas inte, eftersom varje maskin räknar samma `f32` i samma ordning. Det som verkligen skiljer är inte avrundning, utan fynd 1. |
| Trådar | Rätt. Varje `MESH` räknas för sig, med egen `Scratch`, och summan tas i ordning. Ljusen delas som `&[Light]`. `review_0080_the_charge_on_threads_is_the_sum_of_the_meshes`: 60 000 trianglar på två trådar ger summan av varje `MESH` räknad ensam. |
| Grafikkortet (11.3.3) | GL-testet är grönt (se Bevis). Kortet tolkar i pixelns mitt och prövar alla ljus, så i fynd 1:s fall ger det 64, som reglerna. |
| Missbruk | Taket står kvar. Sexton ljus med räckvidd 2^20 kostar fem gånger, och sexton med 2^-20 kostar som inga, utan arbete i referensen. NaN går inte: H.2.3 prövar värdena, och världen ryms inom 3 · 2^40 + 2^20, så kvadraterna är ändliga i `f32`. `review_0080_sixteen_lights_cost_at_most_five_times` visar det för `MESH` och `GLASS`. Det nya är tiden (fynd 2) och kortet (fynd 3). |
| Testerna | Se fynd 4. |

## Fynd

**1 (bör före merge). Ett ljus som inte når lådan kan ändå nå pixelns mitt.**

- SPEC-D.7.2 säger: "Färgen räknas en gång per pixel och triangel, i pixelns mitt, … också när
  mitten ligger utanför triangeln". H.3.1 lägger till ljuset i just den punkten. En kantpixel får
  alltså färgen av en punkt utanför triangeln, och den punkten kan ligga utanför lådan också.
- `draw` tar bort ljuset för hela triangeln (`scene3d.rs:1175` och `:1316`). PR:en säger att ett
  ljus som hoppas över ger exakt 0. Det gäller bara punkter i triangeln.
- Mitt test: en vit vägg slutar vid x = 1/32 m. Pixeln (16, 15) har ett av sina fyra prover på
  väggen, och dess mitt ligger utanför. Ljuset står 0,1 m framför mitten och 0,1104 m från lådan.
  - Med räckvidd 0,110 ger referensen 0, och med 0,111 ger den 64.
  - Reglerna ger 64 i båda fallen.
  - En tusendels meter mer räckvidd flyttar alltså pixeln 64 nivåer.
  - Det kan bli 191, eftersom tre av fyra prover kan täckas med mitten utanför.
- Grafikkortet ger 64. Det är en ny skillnad mellan vägarna, som inte fanns före PR:en.
- I vanliga scener är felet litet. Nära räckvidden är vikten liten, så det blir oftast högst en
  nivå längs kanterna. Men där en yta syns snett kan en halv pixel vara lång i världen, och då
  blir felet större.
- Rättning: använd masken bara där pixelns fyra prover alla täcks av triangeln. Då ligger mitten
  i triangeln, eftersom den ligger där provmönstrets diagonaler korsas. Lys annars med alla ljus,
  som förut. Det rör bara kantpixlar, så det kostar nästan inget, och måttet behöver inte ändras.
  Hotanalysen bör säga detsamma. Arena 16:s guldbilder bör ritas efter rättningen.
- Grönt test som visar läget: `review_0080_a_light_short_of_the_box_still_reaches_a_centre_outside_it`.

**2 (bör före merge). Måttet kostar nu tid för varje ljus och triangel.**

- `charge` körs i varje bild, i fönstrets process, också när grafikkortet ritar. Den räknar alla
  `MESH` innan den kapar. Nu prövar den varje ljus mot varje upplyst triangels låda
  (`scene3d.rs:483–487`).
- Uppmätt i release på två kärnor, med 1 000 `MESH` à 1 000 trianglar och ljusen långt borta:
  utan ljus 3–6 ms, med fyra ljus 11–18 ms och med sexton 22–35 ms (tre körningar).
- Förut kostade ljusen ingen tid i måttet. Målet för hela `charge` är 2 ms för facit
  (granskning 0035, och 0037 fynd 8).
- Arena 16 har högst fyra ljus. Mät den före och efter (`bench --compare`).
- Rättning: pröva varje ljus mot meshens låda i världen först.
  - Ett ljus som inte når den lådan når ingen av meshens trianglar.
  - Ett ljus vars räckvidd rymmer hela lådan når alla.
  - Bara ljus som skär lådan behöver prövas per triangel.
  - Det ger samma `k`, eftersom triangelns låda ligger i meshens.
- Värsta fallet blir kvar: en sida kan ställa ljus så att de skär varje låda. Skriv det i
  hotanalysen.
- `review_0080_a_million_lit_triangles_are_charged_with_every_light` skriver ut tiderna.

**3 (liten). Grafikkortet prövar fortfarande varje ljus.**

- Shadern går igenom alla ljus för varje fragment (`gl3d.rs:157`). Ett ljus utom räckhåll kostar
  där en avståndsberäkning, ett tiotal operationer.
- För samma budget kan en sida nu låta kortet göra fem gånger så många sådana prövningar som
  förut. Det är billigt jämfört med skuggans nio läsningar, men hotanalysens "måttet följer
  arbetet" gäller bara referensen.
- Skriv det i hotanalysen. En lista per `MESH` på kortet skulle få samma fel som fynd 1 i
  kanterna, så det är ingen enkel rättning.

**4 (liten). Testerna.**

- I `spec_9_3_3_lights_raise_what_a_lit_pixel_costs` täcker båda väggens trianglar var sin halva
  av väggen, men båda lådorna är hela väggen. Testet kan därför inte skilja triangelns låda från
  meshens. Bara det direkta anropet av `reaching` prövar lådan.
- Det finns inget test för trådarna, för `GLASS` med ljus eller för att bilden är oförändrad. Mina
  tester täcker de två första. Det tredje stämmer inte (fynd 1).
- `draw` samlar för varje triangel de tre hörnen i en `Vec` (`scene3d.rs:1178–1184`).
  `[poly[0].world, poly[1].world, poly[2].world]` räcker.

## Vad jag inte kunde pröva

Ett riktigt grafikkort: GL-testet körde jag bara med Mesas mjukvaru-GL. Fynd 1:s fall la jag inte
in i GL-testet. Inte heller körda: Arena 16 med fynd 2 (den ligger på en annan gren),
konformansen, `cargo test --workspace` i sin helhet, och macOS och Windows.

## Mina tester

| Test | |
| --- | --- |
| `review_0080_a_light_short_of_the_box_still_reaches_a_centre_outside_it` | grön, fynd 1: referensen ger 0 där reglerna ger 64 |
| `review_0080_the_charge_on_threads_is_the_sum_of_the_meshes` | grön: trådarna ger samma summa |
| `review_0080_sixteen_lights_cost_at_most_five_times` | grön: taket, `GLASS` och `olyst` |
| `review_0080_a_million_lit_triangles_are_charged_with_every_light` | grön, fynd 2: enheterna, och tiderna skrivs ut |

**Rekommendation.** Merge efter fynd 1 och 2. Fynd 2 räcker att mäta på Arena 16 och låta ägaren
godta, om det inte rättas. Fynd 3 och 4 kan tas när det passar.

## Efter granskningen

Skrivet av byggagenten, inte granskaren.

| Fynd | Vad som gjordes |
| --- | --- |
| 1 | En pixel vars fyra prover inte alla ligger på triangeln lyses av varje ljus, så att dess mitt får det reglerna ger också när den ligger utanför triangeln och dess låda (SPEC-D.7.2, H.3.1). Bara en pixel med alla fyra prover på triangeln, vars mitt då ligger på den, lyses av de ljus som når triangeln. Granskarens test kräver nu reglernas 64 i stället för 0. |
| 2 | Varje ljus prövas först mot lådan kring hela modellen, och en triangel bara mot de ljus som når modellens låda; `k` blir detsamma. Med sexton ljus utom räckhåll tar en miljon trianglar 3–6 ms, som utan ljus. Samma i referensens ritning. |
| 3 | Hotanalysen säger att grafikkortet räknar varje ljus i varje pixel. |
| 4 | `spec_9_3_3_lights_raise_what_a_lit_pixel_costs` har två trianglar till vänster och höger i samma modell: ett ljus vid den ena gör bara den dyrare, och de två ljusens tillägg är summan av ett ljus vid båda. Granskarens tester täcker trådarna, `GLASS` och taket. Vektorn per triangel i `draw` är borta. |
