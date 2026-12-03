# PR #42 – vy-render: en path börjar likadant vad som än ritades före den

**Vad ändrades.** Ritkoden återanvänder en byggare för paths, och efter en form som byggdes men
aldrig ritades saknade nästa path startpunkt om den började med en linje eller kurva. Nu lämnas
alltid en ny byggare kvar, så en sådan path börjar i (0, 0); ett nytt test och nattens fuzzfil
följer med.

**Spec-id som berörs.** SPEC-C.1.2 (bara kodningen, orörd), SPEC-11.3.2, SPEC-9.1.2. Var en path
utan moveTo börjar står inte i specen (fynd 3).

**Risk.** Felet fanns före ändringen, och en vanlig sida kunde utlösa det: `dl_path` tar emot en
path som börjar med lineTo. Då dog `vy-cli render` och konformansen på den listan. Klienten dog
inte, men fönstrets bild kunde bli avklippt, och i ett fall lämnade flikens renderare sin snabba väg
för gott (fynd 1). Rättningen är en liten hjälpfunktion och fyra anrop, och jag hittar ingen väg
förbi den. Det som återstår är att testet inte vaktar två av de ställen som var trasiga (fynd 2).

**Bevis.**

*Körde och såg, dagens kod:* `cargo test -p vy-render --lib` 89 gröna, 1 ignorerat
(`spec_13_2_1_raster_budget`, rörs inte). `cargo test -p vy-shell --test fuzz_regressions` 4 gröna.
Konformansen efter rättningen: 160 av 160 `ok`, alla `diff 0.000 %`, slutkod 0; ingen guldbild
ändrad. `tools/spec_trace.py`: 172 av 172.

*Körde och såg, kopia under /tmp.* Kopian har en strömbrytare på de fyra ställena: av är dagens
kod, på är raden som stod där förut (`std::mem::take`). Jag checkade alltså inte ut den gamla
committen.
- Gamla raden, debug: nya testet faller, inget annat. Fylld: tiny-skia `edge_builder.rs:324`.
  Med streck: `stroker.rs:918`, `segment_count >= 0`, samma stopp som fuzzen. Testet fångar båda.
- Fuzzfilen: panik på `stroker.rs:918` med gamla raden, 36 ops ritade med rättningen.
- Gamla raden, release, 200 × 200: fylld ger panik i `vy_render::render` (`edge_builder.rs:317`,
  index utanför). Med streck ingen panik, men 975 pixlar ritade i stället för 1 377.
- Rättningen, release: 24 ritningar (fylld och streck, fyra olika förspel, referensen och fönstrets
  snabba väg i ett och fyra band) ger samma bild som samma path med moveTo(0, 0) utskrivet, och
  snabba vägen redovisar samma budget som referensen.

*Läste.* Orsaken i tiny-skia-path 0.12.0: härledd `Default` har `move_to_required == false`,
`new()` har `true`. Varje ställe som sätter byggaren ger nu en som börjar med moveTo. M3-rasteriseraren,
GL-vägen och klippmasken bygger från `PathBuilder::new()`; GL:s egna polygoner kräver moveTo först.
Text ritas som glyfbilder, inte paths. Övriga `std::mem::take` i vy-render gäller `Vec`, `HashMap`
och `Resource`, där default och `new` är lika. Commit-meddelandet och kommentaren stämmer utom i
fynd 1.

*Inte kontrollerat.* GL-testerna (kräver Xvfb) och GL-bilden. macOS och Windows. Övriga grindar;
byggagenten kör dem. GitHub-körningen 47004385456. Om någon guldbild har en path utan moveTo.
Klienten startades inte: vad användaren ser (fynd 4) är läst.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. Ingen ny ABI-yta. Ett sätt för en sida att fälla headless-ritningen är borta.

**Rekommendation.** Merge efter fynd 2 (testet utökas, ett tjugotal rader). Fynd 3 är ägarens
beslut och hindrar inte merge.

## Fynd

1. **Fönstret drabbades också före rättningen; commit-meddelandet säger att det inte gjorde det.**
   Mätt med gamla raden i release, 200 × 200:
   - Efter en path som inte ritas fick snabba vägen ingen panik (det stämmer), men i fyra band
     blev bilden avklippt: 5 720 av 7 840 pixlar fylld, 1 130 av 1 377 med streck. För den fyllda
     blev budgeten också en annan, 50 640 enheter mot 67 240. Skälet: passet som räknar varje ops
     yta hade samma fel, så ytan saknade (0, 0). GL-vägen ritar inom samma ytor (läst, inte kört).
   - Efter en rundad rektangel utan bredd på en halv pixel (`rect(10.5, 5, 0, 10, radie 3)`), som
     syns men inte ger någon form, fick snabba vägen panik och gav upp för gott. Referensen fick
     samma panik, så bildrutan blev sidans fel. Nästa bildruta ritades, av referensen. (I fyra band
     hamnade mina två ops i olika band: då ingen panik, men avklippt bild.)
   - Fuzzens egen lista fick däremot aldrig snabba vägen att ge upp (tre storlekar, ett och fyra
     band, debug och release).

   Rättningen täcker allt detta (mätt, se Bevis). Ingen kodåtgärd. Meddelandet går inte att ändra
   utan att skriva om historiken; den här sidan är rättelsen. Kommentaren vid `take_builder` bör
   nämna rundad rektangel utan bredd eller höjd bland det som byggs men inte ritas.

2. **Testet vaktar inte allt som var trasigt.** Jag lade in gamla raden på ett ställe i taget:
   - där en path med streck byggs: testet faller;
   - där en fylld path byggs: testet faller;
   - bara vid rundad rektangel: alla 89 tester gröna, och `render` får panik i release (fynd 1);
   - bara i passet som räknar ytor och budget åt fönstret: alla 89 gröna, och fönstrets bild blir
     avklippt (fynd 1);
   - bara vid de två vanliga rektanglarna: alla gröna; jag hittade ingen lista som når felet där.

   Förslag: lägg en rundad rektangel utan bredd bland det som ritas före, och rita samma listor
   genom `Renderer` i flera band, jämfört med `render` i bild och rapport. Nattens fuzz ritar bara
   med `render` (`fuzz/src/entry.rs`), så fönstrets väg fuzzas inte; värt en egen uppgift.

3. **Ägarens beslut: regeln står inte i specen.** SPEC-C.1.2 säger hur kommandona kodas, inte var
   en path utan moveTo börjar, eller var nästa segment börjar efter close. Testet heter
   `spec_c_1_2_…` men vaktar ett beteende som bara finns i koden (tiny-skias, och det M3 ritade;
   budgeten räknar redan längden från (0, 0)). En annan klient kan rita annorlunda och ändå klara
   sviten. Bilaga C är fryst, §6 är det inte. Tre vägar:
   a) en ny normativ mening i §6 med eget id och `spec:`-commit, testet pekas dit, gärna ett
      konformansfall (min rekommendation);
   b) lämna det odefinierat;
   c) vägra sådana paths, men det ändrar `dl_path` i fryst §5 och är inte 1.x.

4. **Vad användaren ser när referensvägen får panik** (läst i `renderer.rs` 262–300, `shell.rs`
   2803–2820 och vy-shells `gl.rs` 256–260; själva fångsten såg jag fungera i release). Paniken
   fångas och blir ett fel för den bildrutan. Sidan ritas inte, sidytan blir utan bild, och flikens
   logg får raden `[host] display list not rendered: the rasterizer failed on this display list: …`.
   Ingen felsida, inget i chrome. Utan GL görs försöket om vid varje omritning, med en loggrad
   till varje gång; med GL visas inget förrän sidan ändras. Klienten och andra flikar går vidare:
   varje flik har sin egen renderare, och release byggs utan `panic = "abort"`. En flik som gett
   upp snabba vägen stannar på referensen tills den stängs (renderaren skapas en gång per flik) och
   loggar det. Inget av detta ändras här.

5. **Litet, utanför ändringen.** Devtools markerar en PATH efter dess punkter (`devtools.rs`
   230–252), så för en path utan moveTo saknar markeringen (0, 0).

## Efter granskningen

Byggagenten, 3 december 2026. Granskaren läste `88a0205`. Den committen var inte uppskickad, så
jag har gjort om den i stället för att lägga en rättelse ovanpå: den heter nu `816e60a`, med
samma rad i ritkoden, det större testet och ett meddelande som stämmer.

- **Fynd 1, fönstret drabbades också.** Rättat i text. Commit-meddelandet och kommentaren vid
  `take_builder` säger nu vad granskaren mätte: avklippt bild och för låg budget i flera band, och
  efter en rundad rektangel utan bredd panik i den snabba vägen, som då lämnades för gott i den
  fliken. Rättningen i koden är densamma; den täckte redan detta.
- **Fynd 2, testet.** Rättat. Testet ritar nu också efter en rundad rektangel utan bredd, och
  varje lista genom fönstrets renderare i ett och fyra band, två bildrutor: samma bild och samma
  rapport som `render`, och renderaren är kvar i sin snabba väg. Jag lade tillbaka den gamla
  raden på ett ställe i taget:

  | Den gamla raden bara | Testet |
  | --- | --- |
  | där en path byggs | faller (tiny-skias kantbyggare) |
  | vid den rundade rektangeln | faller (tiny-skias kantbyggare) |
  | i passet som mäter ytor åt fönstret | faller (fönstret ger en annan rapport eller bild) |

  De två vanliga rektanglarna prövade jag inte; granskaren fann ingen lista som når felet där.
  Testet heter nu `a_path_without_a_move_to_begins_at_the_origin`, utan spec-id i namnet, eftersom
  ingen mening i specen säger det (fynd 3).
- **Fynd 3, regeln står inte i specen.** Inte gjort; ägarens beslut. Min rekommendation är
  granskarens väg a: en ny mening i §6 om att en path utan moveTo börjar i (0, 0), med eget id,
  ett `spec:`-commit och ett konformansfall. Tills dess vaktar testet det koden gör.
- **Fynd 4.** Inget att rätta. Det är nu skrivet i commit-meddelandet vad som hände i fönstret.
- **Fynd 5, devtools markering.** Inte gjort. Markeringen av en path utan moveTo saknar (0, 0).
- **Uppföljning, inte gjord:** nattens fuzz ritar bara med `render`. Att också rita genom fönstrets
  renderare i band och jämföra skulle låta fuzzen pröva SPEC-11.3.2. Det är en egen uppgift,
  eftersom en ny jämförelse i fuzzen kan hitta mer än detta.
