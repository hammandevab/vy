# PR #177 – Kullen är en ö i kvällssol, med ett hav som speglar

Granskad: `kullen-vatten` (4f421871) mot `main` (66b996fd).

**Dom.** Slå ihop efter fynd 1 till 4. Havet, vadandet och kostnaden håller. Men marken under fyren har blivit en vass
kam, och det är dit hela spelet går. Rättningen är en rad och är prövad i en kopia.

**Vad ändrades.** Sidan `modules/kullen` har fått egna regler (mallens, med ett hav runt om), nytt utseende och en titel som
står bredvid ön i breda fönster. README och noten om v0.9.0 säger att versionen är släppt.
**Spec-id som berörs.** Inga ändras. Sidan använder SPEC-L.14 (vatten) och SPEC-L.22 (spegel).
**Risk.** Kullen är det första sajten visar. Går något fel ser varje besökare det, men ingen annan sida berörs.

## Fynd

**Hög**
1. **Toppen är en kam, och fyren står snett i den.** `rules/src/hill.rs:106`. Stranden är en lutning som räknas ända in till
   mitten, och där beror den på åt vilket håll man tittar. Ett varv runt fyren, 1,5 m ut, går marken från 3,87 till 4,87 m;
   förut skilde det 0,11. I bilden sticker en rygg av grus upp genom fyrens trappsteg, och på andra sidan hänger de i
   luften. Kullen är också 4,6 m hög i stället för 7,0, för stranden skär av den innanför ungefär 18 m.
   *Ändra till* `let beach = SEA - 0.17 * o - 0.02 * o * o.abs();`. I en kopia blir marken jämn, fyren står rätt och alla
   prov är gröna. Kullen blir då 2 m högre än i PR:ens bilder, så de två guldbilderna ska ritas om.

**Medel**
2. **Texten hamnar till vänster och resten i mitten, i fönster från 1000 × 520.** `src/menu.rs:140` och `:266`. `aside()` frågar
   bara om titeln visas, men `middle()` används också av två andra bilder:
   - *Laddningen:* "Kullen" står långt till vänster om mätaren, som är i mitten. Det ser alla, varje gång.
   - *Frågan "Vilket ska gälla?"* (Vy-ID): texten står uppe till vänster och de två knapparna mitt i fönstret.

   *Ändra så* att bara `title` och dess rader flyttas åt sidan, till exempel med mitten som ett argument till `middle`.
3. **Vaktens varning syns inte i vattnet.** `src/world.rs:1201`. Den röda solfjädern läggs 7 cm över marken, och i havet är
   det under ytan. Den som vadar ser bara en röd strimma vid strandkanten, medan slaget träffar som vanligt.
   *Lägg märket* på det högsta av marken och havet.
4. **Inget konformansfall spelar Kullen längre.** `conformance/cases.toml`, `kullen-1280x800@1`. Fallet trycker på (640, 445), där
   Spela stod förut. Nu står knappen till vänster, så trycket missar och båda guldbilderna är titeln. Inget
   fall fångar därför fynd 1. *Flytta trycket* till (238, 441), rita om bilden och trädet, och låt gärna fallet gå ända upp till fyren.

**Litet**
5. **En mörk rand mellan sanden och skummet.** `src/world.rs:283`. Marken når havets yta 0,36 till 0,53 m innanför `shore`, men det
   grunda börjar vid 0. Däremellan syns det djupa vattnet med sina speglingar, som en hård kant längs hela stranden.
   *Börja det grunda* omkring 0,8 m längre in, under sanden (inte prövat).
6. **Rummets version är fortfarande 1.** `rules/src/lib.rs:440`. Kommentaren där säger att den ska höjas när ett steg ändras. En sida som
   stod öppen före bytet släpps in i det nya rummet i stället för att få "ladda om sidan". Prövat med reglerna: inget går
   sönder, men den räknar med den gamla kullen, där en klippkant står i vägen för havet, och
   figuren rycker upp till 0,55 m i en bildruta (0,16 med rätt sida). *Höj till 2.*
7. **Texter som blev kvar.** `src/words.rs:43`, det en skärmläsare säger, nämner varken ön eller havet, och inte heller sidans
   beskrivning i `conformance/manifests/kullen.json`. `cases.toml:9480` och `tools/publish_site.sh:27` säger att reglerna är mallens.
8. **Prov som saknas.** `the_sea_is_all_round` prövar stranden, djupet och `keeps`, och det är bra. Lägg till ett som kräver att
   marken runt fyren är jämn: jag skrev ett, och det faller på den här koden. `nobody_is_stuck_anywhere_on_the_hill` letar i en
   ruta ut till 31 m, men man kan nu gå till omkring 36.
9. **Hjälpraden i panelen bryts,** och "Hoppa: Mellanslag." hamnar ensam till vänster under en centrerad rad.

## Det som höll

- **`keeps`:** ingen fastnar, kastas eller får NaN, inte heller i origo. Prövat åt 72 håll med rullningar och hopp: man stannar
  2,40 m ut, inget steg är längre än en vanlig rullning (0,14 m) och alla kommer i land igen. Sida och server kör samma kod.
- **Vakterna** går också i havet. Med en vakt i närheten blev den som ställt sig längst ut träffad i alla 36 prövade
  riktningar, som senast efter 3,5 s, så havet är inget säkert ställe.
- **Sparat spel** går in som förut: det som sparas är namn, inställningar och bästa tid, ingen plats. Den plats rummet minns åt en
  som gick ut finns bara i serverns minne.
- **Lagret:** vattnet ritas efter gräset och före glaset, som SPEC-L.14.1 kräver, och spegeln står rätt (SPEC-L.22.1). Inget ritas
  förrän alla modeller finns. Jag hittade ingen delning med noll som når bilden.
- **Kostnaden:** dyrast är 5,9 miljoner av 8, medan ön byggs. Titeln kostar 3,0 till 3,4 och spelet 3,8 till 4,5 med en spelare. Titeln
  kostar lika mycket i 3840 × 2160. Rasteriseringen tar 28 och 45 % av sin budget i de två fallen.
- **Titeln:** ingen text på text och inget utanför panelen i 1000 × 520, 1000 × 519, 999 × 520, 1000 × 1400, 1280 × 800,
  2560 × 1440 och 360 × 740. I 1400 × 300 går fälten över ingressens andra rad, men så var det redan.
- **Texterna:** 440 KB, 23 bilder, 20 modeller, 12 MB, sex ringar, fyra vågor och tolv meter stämmer. `KALLOR.md` nämner varje fil.
  v0.9.0 är släppt från 66b996fd, och båda körningarna är gröna på alla tre systemen.

**Bevis.** Reglernas sju prov är gröna. Kullens två fall är lika till 0,000 %, men se fynd 4. Bygget från HEAD är byte för byte det
som bilderna är tagna med. Fynd 1, 2, 3, 5 och 9 är sedda i bild; för frågan i fynd 2 och för fynd 3 i en ändrad kopia av
sidan, där frågan tvingades fram och en vakt ställdes vid stranden.
**Nya beroenden.** Inga. **Hotbild.** Oförändrad.
**Inte prövat.** Hela sviten, clippy, webbläsaren, ett grafikkort, Mac, fyra spelare i bild (siffran 4,9 miljoner är byggarens) och vad
de nya reglerna kostar servern.

**Rekommendation.** Slå ihop efter fynd 1 till 4. Ta 5 och 6 samtidigt: de är små.

## Uppföljning

Byggagenten har rättat alla nio.

- **1:** stranden är nu så brant inåt land att den aldrig når kullen. Kullen är 7 m hög igen och fyren står på jämn mark.
- **2:** laddningen och frågan "Vilket ska gälla?" står i mitten. Bara titelns egna rader flyttas åt sidan.
- **3:** varningen ligger på vattnet där marken är under det. Sedd i bild med en vakt som ställdes vid stranden.
- **4:** fallet trycker på Spela där knappen står och går 118 bildrutor uppåt. Båda bilderna är omritade.
- **5:** det grunda börjar 1,1 m innanför `shore`, under sanden, och skummet ligger där vattnet slutar.
- **6:** rummets version är 2.
- **7:** skärmläsarens text, manifestet och de två kommentarerna säger ön, havet och de egna reglerna.
- **8:** `the_top_is_even` kräver jämn mark runt fyren, och `nobody_is_stuck_anywhere_on_the_hill` letar ut till 36,5 m.
- **9:** hjälpen är tre rader i panelen.

Regelproven är åtta och gröna, och dyraste bilden kostar som förut.
