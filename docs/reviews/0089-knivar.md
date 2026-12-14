# PR #44 – Arena 19: knivarna stannar i handen och hörs mot det de når

Granskad: `a4751c2..8d7bc23`, ett commit. Jag skrev inte koden och har inte ändrat i den. Mina
tester ligger i `modules/arena/src/review_0089.rs` (tolv); en rad i `lib.rs` tar in dem. Nio är
gröna och tre ignorerade: de visar fynd 1–3.

**Dom.** Kan slås ihop. Inget måste rättas först. Kniven lämnar aldrig handen, och ett hugg hörs
olika i luften, mot varje slags vägg och mot en kropp. Fynd 1 bör rättas i samma vända, för det är
just det ägaren bad om.

- **Bör:** ett hugg i någon som står framför en vägg hörs både som stål mot sten och som en kropp
  (fynd 1).
- **Liten:** det tunga slaget hörs träffa väggen medan kniven fortfarande dras bakåt (2).
  Jaktkniven och macheten granskas exakt likadant (3). Musiken blir klar 9 frames senare än förut,
  och nu återstår 7 frames till gränsen i granskning 0066 (5).
- **Ägarens beslut:** kniven mot trä och kniven i en kropp är nästan samma ljud. Lyssna på dem
  (4).

**Vad ändrades.** F med kniven i handen kastar inte längre upp kniven och snurrar den inte i
fingrarna. `Toss` och `Spin` är borta. Nya är `Roll`, där underarmen rullar näven till knivens rygg,
och `Flick`, där handleden knycker spetsen ner. Den böjda kniven snurrar som förut i ringen runt
fingret, och fjärilskniven slås som förut. Sex nya ljud har två tagningar var: kniven mot gräs, sand,
sten, trä och metall, och mot en kropp. Spelarens eget hugg hörs mot väggen 90 ms in i svepet. Att
det träffade en kropp hörs när rummet säger det, och ett annats hugg hörs där det slutade.

**Spec-id som berörs.** Inga ändras. SPEC-F.2.2: ljuden som lämnas till klienten är 12 493 532
byte av 16 MiB (förut 12 216 324). SPEC-12.2.4: se Bevis. SPEC-4.1.4: sidan är 5 252 151 byte, och
gränsen är 8 MB.

**Risk.** Liten. Det som kan gå fel hörs eller syns: ett ljud för mycket eller för tidigt, eller
två knivar som granskas lika. Inget kraschar, och reglerna är orörda (`git diff -- modules/arena/rules`
är tom).

**Bevis.**

- **Tester:** sidans tester ger 278 gröna och 3 ignorerade (grenens 269 och mina), och reglernas
  227 gröna. fmt och clippy `--all-targets -D warnings` är rena i `modules/arena`.
- **Konformans** (grenens `arena.wasm`): alla 60 Arena-fall är ok. `kniv`, `fjarilskniv`,
  `fjarilsflipp` och `granska` skiljer sig 0,000 %. Fjärilsknivens första trick är fortfarande
  `Flip(1)`, och karbinen visar sina sidor. Den dyraste framen är 99 % (`stadentornettrangsel`,
  frame 120, som förut), och den dyraste bilden tar 77 % av rasteriseringens budget.
- **Egna bilder** (i en egen rot under `/tmp`, inte incheckade): fällkniven mitt i `Flick` och
  dolken mitt i `Roll`, var och en jämförd med samma kniv lyft men orörd. Spetsen tippar fram och
  ner. Näven rullar så att handryggen och knivens rygg syns. Handtaget ligger i näven, och fingrarna
  sluter sig om det.
- **Ljudpaketet:** `make_sounds.py` ger `ljud.vyl` byte för byte som den är incheckad (1 min 42 s).
  De 70 gamla ljuden är byte för byte som vid `a4751c2`.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad. Grenen rör varken `SPEC.md`,
`docs/SPEC-fryst.txt`, `docs/ABI-*`, något under `crates/`, reglerna, Hopp eller 3D-facit.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Lämnar kniven handen? | Nej. Mitt test ritar varje trick för varje kniv genom sidans egen `Three::held`, både fristående och efter ett annat trick, var 52:a ms: 2 400 bilder. I alla ligger nävens hål på handtagets mitt med 0,00 mm fel, och handtaget löper genom näven som ett grepp över handflatan. Den böjda knivens ring sitter i näven medan kniven snurrar. Fjärilsknivens näve ligger på skaftens linje, högst 61 mm från deras mitt (`…_the_knife_is_drawn_in_the_fist_through_every_trick`). |
| Handleden och armen | Håller. Underarmen når handleden i varje bild (glappet är 0,0 mm). Handleden böjer i vila 70°, i `Roll` högst 74° och i `Flick` högst 104,0°. `Show` når 103,9°, alltså samma gräns som granskning 0079 mätte. `Roll` vrider handen högst 62° kring underarmen. Det är inom vad `Show` redan gör: 72° åt ena hållet och 37° åt andra. Bladet går inte in i ärmen (0079:s test). |
| Minst två trick per kniv | Ja. Den böjda kniven och fjärilskniven har tre var (`…_every_knife_has_two_tricks_or_more`). Men se fynd 3. |
| Eget hugg mot varje material | Rätt. Spelaren ställs 0,9 m från väggar på alla elva banor och hugger. Testet täcker 15 av de 18 utseendena: betong, tegel, sandsten, puts och stenläggning låter som sten; lådor, trä och golvbräder som trä; containrar och plåt som metall; lövverk som gräs. Tak, hö och berg hittade testet inte i ögonhöjd. Golvet hörs på varje bana: sand på Ruinen och Borgen, gräs på Byn och Bruket, sten på de andra. Förväntat ljud står skrivet i testet efter uppdraget och läses inte från `ground_of` (`…_heard_on_every_stuff_of_every_map`). |
| Två gånger? | Nej. Mot en vägg hörs svepet och stålet mot sten 90 ms in, och sedan inget mer när rummets svar kommer. I luften hörs bara svepet. Ett hugg i en kropp, också genom rök, hörs som kropp en gång när rummet säger det, och träffljudet hörs en gång (`…_heard_once`). Undantaget är fynd 1. |
| Rummet säger nej | Ingen träff ger ingen kropp: sidan gissar aldrig att den träffar en kropp. Väggen däremot gissar sidan själv, som den gör med ett skotts nedslag. Vägrar rummet hugget hörs alltså väggen ändå. Det har jag läst i koden men inte prövat: sidan och rummet väntar lika länge mellan hugg, och jag hittade inget sätt att få rummet att vägra ett hugg som sidan tillåter. |
| Ett annats hugg | Rätt, och det kommer från riktiga hugg i rummet, inte påhittade händelser. Mot spelaren hörs kropp och spelarens egen smärta. Det tunga slaget låter likadant. Mot väggen hörs sten vid väggen (inom 5 cm), i luften bara svepet, och genom rök hörs kroppen (`…_another_s_knife_is_heard_as_the_room_says`). |
| Avstånd | Ett annats svep hörs till 13,8 m, kniven mot en vägg till 23,0 m och en kropp till 30,0 m. Som jämförelse hörs en kula mot en vägg till 21,6 m och ett steg till 15,4 m. Längre bort än 14 m hörs alltså ett annats kniv mot väggen utan svepet (`…_how_far_the_knife_is_heard`). Det är rimligt, men det är ägarens sak. |
| Ljudfilerna | Varje ny tagning är 214–293 ms lång och har en topp på 20 650–26 970 av 32 767. Ingen är tyst och ingen klipps (`…_the_old_sounds_are_as_they_were_and_the_new_whole`, och grenens `every_sound_is_in_the_file_and_fits`). Kniven mot sten är ljusare än svepet och kortare än en kula mot sten. Gräs och sand är nästan samma ljud, som kulornas. Se fynd 4. |
| Kostnaden | `review_0066` håller med 12 493 532 byte. Avkodningen per frame är densamma. Se fynd 5 för musiken. |

## Fynd

**1 (bör). Ett hugg i någon framför en vägg hörs också mot väggen.**

- Sidan gissar vad det egna hugget når med en stråle mot golv och väggar (`Client::pull_with`,
  `shot::ray_ground`). Strålen ser inga figurer.
- Står någon mellan spelaren och en vägg inom 1,7 m spelas stål mot sten 90 ms in. Rummet säger
  sedan att kniven träffade kroppen, och då spelas kroppen också.
- Med 40 ms till rummet hörde jag svepet, kroppen efter 56 ms och stenen efter 96 ms. Med längre
  ping kommer stenen först.
- Detsamma händer när rummets svep tar någon upp till 30° från siktet (`KNIFE_CONE`) och siktet
  självt når en vägg. Ägaren bad just om att vägg och fiende ska höras olika, och knivstrider sker
  ofta nära väggar.
- Rättning: sidan vet var de andra ritas. Pröva svepet mot dem som rummet gör, och spela inte
  väggen om någon står i svepet. Eller vänta med väggen tills rummets svar kommit.
- Test: `review_0089_a_stab_into_one_before_a_wall_is_not_heard_on_the_wall`, ignorerat.

**2 (liten). Det tunga slaget hörs träffa väggen innan det når fram.**

- Det tunga slaget dras bakåt de första 182 ms och stöts sedan fram, längst fram efter 312 ms
  (`three::knife_swing`). Väggen hörs ändå efter 90 ms (`BLADE_MEETS_MS`), samma tid som för det
  snabba hugget, alltså medan kniven är på väg bakåt.
- På en nära server kommer kroppen också innan stöten syns. Det gäller också träffljudet sedan
  tidigare.
- Rättning: en egen tid för slaget, ungefär 250 ms. Spela kroppen tidigast då.
- Test: `review_0089_the_heavy_blow_is_heard_on_the_wall_when_it_gets_there`, ignorerat (det hördes
  efter 96 ms).

**3 (liten). Jaktkniven och macheten granskas likadant.**

- Före grenen hade varje kniv sin egen följd av trick. `three::trick` säger fortfarande "each knife
  has its own", och EXEMPEL.md säger "på knivens eget sätt".
- Nu delar de sex vanliga knivarna tre rörelser. Jaktkniven och macheten har samma: `Show`, `Roll`.
  Kniven har samma två i omvänd ordning, och fällkniven och dolken delar `Flick` och `Roll`.
- Rättning: en annan ordning eller ett tredje trick för den ena, till exempel alla tre rörelserna.
- Test: `review_0089_no_two_knives_are_looked_over_alike`, ignorerat.

**4 (ägarens beslut). Kniven mot trä och kniven i en kropp är gjorda nästan lika.**

- Båda är en låg knackning eller duns på 240–320 Hz, en kvarts sekund lång
  (`blade("wood")`, `blade("flesh")`). Med mitt mått är båda 1,5–1,8 kHz ljusa. Kniven mot sten
  och svepet ligger på 3,4–5,6 kHz.
- Deras spektrum i tersband skiljer sig bara 4,5 dB. Det är nästan lika lite som kroppens två
  tagningar skiljer sig från varandra (4,1 dB).
- Trä finns nästan överallt: lådor på nio av elva banor, och hela hus med golv på Byn, Bruket och
  Staden. Ett hugg i en låda eller en dörr kan alltså låta som en träff. Kroppen är några dB
  starkare, och vid ett eget hugg hörs också träffljudet. Annars skiljer sig ljuden lite.
- Jag kan inte höra ljuden. Lyssna på `blade-wood-*.wav` och `blade-flesh-*.wav` efter
  `python3 modules/arena/res/make_sounds.py --preview <katalog>`. Skriptet skriver om
  `res/ljud.vyl` med samma bytes.
- Test, grönt, visar läget: `review_0089_the_knife_on_wood_is_near_the_knife_in_a_body`.

**5 (liten). Musiken blir klar 9 frames senare.**

- I startmenyn är spelets ljud klara efter 319 frames, mot 310 vid `a4751c2`, och musiken efter
  473 frames, mot 464. Jag mätte samma slinga på båda.
- Noteringen till Arena 18 säger "högst 460". Det stämde inte heller före grenen.
- Gränsen i `review_0066_a_match_is_heard_tune_by_tune_and_nothing_twice` är 480. Nästa ljudpaket
  av samma storlek når alltså över den.
- Test, grönt: `review_0089_the_music_is_made_nine_frames_later`.

## Det jag inte prövade

Jag kan inte höra något. Ljuden har jag mätt (längd, topp, spektrum) men inte lyssnat på. Fönstret
och GL-vägen, macOS och Windows har jag inte prövat: bilderna kommer från den headless
renderaren. Jag körde inte `cargo test --workspace` i roten, `tools/test_modules.sh`,
wasm32-clippy eller prestandagrinden. Rummet hade 40 ms tur och retur och inga bottar. Andra
fördröjningar, bottarnas knivar och en spelare som följer eller tar över en bot har jag bara läst
i koden. Ett hugg som rummet vägrar fick jag inte till.

## Rekommendation

Slå ihop. Rätta gärna fynd 1 i samma vända och ta då bort `#[ignore]` från dess test. Fynd 2 och 3
är några rader var. Fynd 4 behöver ägarens öron. Fynd 5 kräver inget nu, men ta hänsyn till
marginalen när nästa ljud kommer.

## Efter granskningen

Rättat av författaren i grenen, och granskarens tester för fynd 1–3 är inte längre ignorerade:

- **Fynd 1.** Står någon i svepet (som rummet räknar det, `KNIFE_CONE`, inom räckhåll och
  med fri väg) gissar sidan ingen vägg bakom: ett hugg i en kropp framför en vägg hörs som kroppen,
  när rummet säger det, och inte mot väggen (`Client::someone_in_swing`).
- **Fynd 2.** Det tunga slaget hörs mot väggen 250 ms in, när kniven är framme; det snabba som
  förut 90 ms in.
- **Fynd 3.** Macheten granskas i tre trick (knyck, visa, rulla), så att ingen kniv granskas som
  en annan.
- **Fynd 4** (ägarens beslut, avgjort av författaren tills ägaren hört). Kniven i trä är nu en hård,
  ihålig knackning med flisor och kniven i en kropp en dovare, blötare stöt utan något över 3 kHz:
  trä är omkring 4,7 kHz ljust, kroppen 0,4–0,5. Granskarens test håller dem nu isär
  (`review_0089_the_knife_on_wood_is_apart_from_the_knife_in_a_body`), och knackningen är
  kortare, 193 ms, så testet av längden tillåter från 150 ms. Ägaren kan lyssna och säga till.
- **Fynd 5.** Noteringen säger 473 frames för musiken. `REVIEW_0066_HELD_BYTES` är 12 486 402.
