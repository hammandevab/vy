# PR – jämna kanter i tecknad stil och snabb budget (0199)

Granskat: `ad1e20f..78639d0`, tio commits. Jag skrev inte koden. Mina prov låg i en kopia och är inte kvar i grenen.

**Vad ändrades.** I tecknad stil jämnas trappstegen längs kanterna, lika i referensen och i fönstret. Fönstret frågar om ett 3D-lager ryms
i budgeten genom en övre gräns i stället för att räkna varje triangel. Dessutom: texten har en egen låda (`vy-text`), grafikkortet ritar det
främsta först och läser skuggan färre gånger, webben frågar sällan efter GL-fel, och SDK:t skriver exemplar, gnistor och band en rad i taget.

**Spec-id som berörs.** Ny: SPEC-L.7.5. Ändrad: SPEC-9.3.3. Koden rör också D.4.1, D.7.2, I.3.4 och 12.3.1. Inget fryst är ändrat.

**Risk.** Kantjämningen är rätt. Risken ligger i den snabba budgeten: en tung sida kan bli långsammare än förut, och en illvillig kan rita mer
än den får.

## Fynd

**Rättas före merge**

1. **En grind är röd: `vy-render` är för stor** (hög). Lådan har 407 416 tokens och taket är 400 000 (SPEC-12.3.1). Testet
   `spec_12_3_1_codebase_tokens` har fallit sedan `c7861be`. Flytta `rough.rs` med dess tester, eller något annat, till en egen låda.
   `vy-shell` har bara 699 tokens kvar.
2. **Den övre gränsen är ibland för låg** (medel, `rough.rs`). Sidan slipper då budgeten och varningen `KIND_BUDGET`. Två hål:
   - *Leder* (rad 84 och 360): en led som förstorar en miljon gånger och en matris som förminskar lika mycket. Lagret kostar 114,6 miljoner
     av budgetens 67,1, men gränsen säger 29,5. Referensen ritar 8 av 15 figurer, fönstret alla.
   - *Närplanet* (rad 491): trianglar utanför bilden som går genom ett `near` som är mycket litet mot koordinaterna. Med 0,001 mot 100 000
     säger gränsen 0 där räkningen ger 24 miljoner. Med 0,00001 mot 1 000 ritade referensen inget av lagret och fönstret allt.

   Av 60 000 slumpade listor med extrema tal blev gränsen för låg 189 gånger. Jag provade två små rättningar: räkna in ledernas egen storlek i
   avrundningen, och räkna hela fönstret när avrundningen är stor mot `near`. Då blev det 0 gånger. Vanliga sidor når knappast hit.
3. **Den snabba vägen är långsammast när sidan är tyngst** (medel, `scene3d.rs:1119`). Slingan räknar triangel för triangel och ger aldrig
   upp. En stad med 432 640 trianglar, på två kärnor:

   | Lagret tar | Ny väg | Förut |
   | --- | --- | --- |
   | till 60 % av budgeten | 0,2–2 ms | 12–13 ms |
   | 80 % | 26 ms | 12 ms |
   | 90 % | 42 ms | 10 ms |
   | mer än budgeten | 53 ms och sedan den gamla räkningen, 10 ms | 10 ms |

   Ge upp när en åttondel av trianglarna är räknade: då kostade försöket högst 11 ms i samma stad.

**Bör rättas snart**

4. **En förlorad WebGL-kontext märks sent** (medel, `webgl.rs:392`). Inget anrop kastar fel, och efter de första 700 frågorna ställs bara var
   1 009:e. Bilden kan stå tom i 336 rutor: 6 sekunder vid 60 rutor i sekunden, mycket längre för en sida som ritar sällan. `docs/webb/W3.md`
   lovar att sidan stoppas med skälet. Slut på grafikminne efter starten märks lika sent, med delar av bilden borta så länge.
   Fråga `isContextLost()` varje ruta: den svarade hundra gånger snabbare än `getError` här.

**Kan vänta**

5. **Vid exakt lika djup kan fönstret visa en annan yta än referensen** (låg, `gl3d.rs:1384`). SPEC-D.7.2 säger att den som ritas först vinner.
   En stor vägg och sedan en liten tavla i samma plan: referensen visar väggen, fönstret tavlan. Skriv in undantaget i SPEC-11.3.3.
6. **Kantjämningens bild släpps inte** när man lämnar en 3D-sida (låg, `gl3d.rs:3475`). `page_drawn` släpper de andra men inte
   `post.bytes`. Mätt: en textur för mycket efter 700 rutor. I ett 4K-fönster är det 33 MB.
7. **Specen säger emot sig själv** (låg). Inledningen till L.7 säger att reglerna är i reella tal, inte gäller `olyst` och att glas och gnistor
   ritas som förut. SPEC-L.7.5 räknar i heltal och jämnar hela bilden. Rätta innan bilaga L fryses.
8. **Testerna för kanterna är svagare än de låter** (låg). Inget av de fyra i `even.rs` märker om kanter längs kolumner behandlas fel. Testet i
   `toon_tests.rs:404` säger sig pröva med `GRADE` och utan `TOON`, men gör det inte.
9. **`vy-text` saknas** i strukturen i `CLAUDE.md` och bland sökvägarna som startar `koncept3d.yml` (låg).
10. **Första rutan med en ny modell mäter den** (låg): 136 ms för 900 000 trianglar. Mätningens minne räknas inte mot sidans gräns.
11. **GL lovar inte hur skuggans jämförelser vägs ihop** (låg). Det avgör drivrutinen, och inget prövar det vid start.

## Det jag prövade

- **SPEC-L.7.5** skriven en gång till ur texten: samma byte som `evened` och shadern på 14,5 miljoner pixlar. Shadern gav rätt byte också i
  WebGL 2 i Chromium. Fönsterbyte, första bilden, med och utan `TOON` om vartannat: rätt.
- **Skuggans vikter**, k = 0 till 4: högst 1 av 255 från referensen, utom en enda pixel.
- **Budgetens kant** med 2D ovanpå, på GL: samma trunkering och `ops_done` som referensen i alla vanliga fall. Bara fynd 2 skilde.
- **SDK:ts rader:** samma byte som förut på 200 000 slumpade värden av varje slag.

**Bevis.** `vy-render` 246 gröna, `vy-sdk` och facit för 3D-lagret gröna, GL-testet grönt på Mesa, spårningen 457 av 457,
fmt och clippy för `vy-render` rena. `733eb6c` har ett rött test som `78639d0` rättar. Elva guldbilder ändrades, 4–10 % av pixlarna. Min egen
räkning på de gamla bilderna ger de nya på minst 96 % av pixlarna. I tre av dem såg jag efter: resten är text och mätare ovanpå.

**Nya beroenden.** Inga utifrån. `vy-text` är flyttad kod.

**Hotbild.** Ingen ny import. Till dess fynd 2 är rättat kan en sida ge grafikkortet mer arbete än budgeten tillåter. Skyddet som då är kvar är
att fönstret stänger av lager som tar för lång tid (SPEC-11.3.4).

**Inte prövat.** Ett riktigt grafikkort, Windows, macOS, webbvisningen från början till slut och hela konformanssviten. Tiderna är från ett
debugbygge där `vy-render` är optimerad.

**Rekommendation.** Merge efter fynd 1–3. Fynd 4 bör in i samma ändring. Resten kan komma efter.

## Efter granskningen

Skrivet av den som skrev koden.

- **1, rättat:** GL-gränssnittet och 3D-lagrets program har egna lådor, `vy-gles` och `vy-glsl`. `vy-render` har 390 908 tokens.
- **2, rättat** som föreslaget. Två tester med granskarens fientliga fall är röda utan rättningen.
- **3, rättat:** försöket ger upp när en åttondel av trianglarna är räknade, men aldrig före 4 096.
- **4, rättat:** `isContextLost()` frågas varje gång. Slut på grafikminne märks fortfarande sent.
- **6, 7, 8 och 9, rättade,** utom strukturen i `CLAUDE.md`, som är ägarens fil.
- **5, 10 och 11 står kvar.**
- **Funnet efteråt, i Chrome** (det granskaren inte kunde pröva): en 3D-sida utan bild på sin första modell, som Hopp 3D,
  stannade i webbvisningen. Skuggkartan låg kvar på enhet 0 där den hade gjorts, och WebGL 2 vägrar en vanlig sampler på en textur som
  jämför. Rättat i `new_shadow_map`; `browser.mjs` är röd utan rättningen och 18 av 18 med den. Testet av kärnans GL-anrop väntade
  77 i stället för 78, och `Rough::ball` fanns i byggen utan `gpu`: båda rättade.
