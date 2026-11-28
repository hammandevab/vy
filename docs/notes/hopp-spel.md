# Hopp: ett helt spel

2026-11-28, efter `d08608e`. Ägaren bad om ett helt spel att presstesta klienten med: många banor,
topplista, fiender. Hopp har nu 24 banor i fyra världar, tre fiender, liv, poäng och en topplista
som sparas. `docs/notes/hopp.md` beskriver det första spelet och `docs/notes/hopp-grafik.md` bilden
och de fem nivåerna; talen där gäller versionerna före den här. `docs/EXEMPEL.md` har det som
gäller nu.

## Vad som är byggt

- **Banan är data** (`course.rs`). Plattformar, mynt, fiender, hjärtan, öar och träd ligger i en
  `Course` som världen äger. Första commit på grenen är bara den ändringen: modulens 46 tester och
  de tio dåvarande fallen gick oförändrade mot samma guldbilder.
- **Generatorn** (`Course::build`). Bana 1 är den handgjorda. Bana 2–24 byggs ur numret: bitar
  läggs en efter en, var och en helt längre bort än den förra, så två plattformar aldrig är över
  varandra. En bit är en liten ö ett hopp bort, en plattform som åker (bortåt, i sidled eller
  uppåt) med en ö där den vänder, en fjäder med en ö högt över, eller en vilö med flagga. Gapet är
  en del av vad ett hopp räcker, från 0,24 till 0,34 på bana 2 och till 0,70 på bana 24. Talen
  kommer ur en xorshift på numret och hålls i tiondelar.
- **Fiender** (`Mob`). Var en fiende är beror bara på klockan, som för plattformarna. De som går
  har en fil tvärs över en vilö, i den bortre halvan och på senare banor i den hitre också; mitten
  av ön är alltid fri. Den som svävar far tvärs över ett gap.
- **Regler** (`world.rs`): liv, träff (kastas bakåt, 1,4 s skydd), hopp på en fiende, hjärtan,
  förlust. Ett fall under skyddstiden kostar inget liv: den som kastades av ön av en träff har
  redan betalat.
- **Sidan** (`lib.rs`, `board.rs`): banval före start, poäng över banorna, kort mellan banorna
  och när loppet är slut, topplista med `state_put`. Nekad lagring: listan i minnet.
- **Fyra utseenden** (`look.rs`): himmel, hav, dis, öar, träd och gräs per värld. Pennan bär
  banans färger.

## Spelaren i kod

Förut gick boten rakt på: spring mot nästa plattforms mitt, hoppa vid kanten, vänta på en
plattform som rör sig. Nu prövar den vägen till nästa mitt på en kopia av världen innan den lämnar
där den står, och står kvar medan den vägen slutar i ett fall eller en träff. Det räcker för
fiender, för plattformar som går upp och ned och för svävare över gap, utan en regel per sak.
Världen är densamma varje gång, så det som gick bra på kopian går bra på riktigt.

Boten klarar alla 24 banor med varje mynt och hjärta, utan fall och utan träff, på 12 till 42
sekunder; banans tid (2,5 s per plattform, och 2,5 till för varje som rör sig) är 30 till 85.

Tre saker boten lärde mig om generatorn:

- Mynt över en plattform som åker i sidled går inte att lova: boten kliver på och av var som
  helst på dess väg. De hänger nu bara över plattformar som åker bortåt eller uppåt.
- En ö som bara syns måste vara utom räckhåll också från huvudet på en fiende som går att hoppa
  på. Testet räknar det nu, och generatorn håller öarna 7 enheter från där en fiende går.
- Botens väntregel för plattformar som rör sig gällde alla par. På en byggd bana med ett gap över
  1,35 stod boten kvar för alltid.

## Ett fel i det gamla skriptet

Konformansfallet `-max` är botens tangenter. Skriptet skrev ut det första trycket på mellanslag
(tangenten hålls från start) men gav inte sidan det i testet. I sviten gav det ett hopp vid
starten som testet aldrig såg. Första banan tålde skillnaden och fallet gick igenom granskning
0021. Bana 19 tålde den inte: i sviten tappade figuren ett liv och två mynt medan testet sade
inga träffar. Jag hittade det genom att jämföra figurens plats bit för bit mellan sviten och
testet var hundrade bild.

Nu startar mellanslag loppet och hålls, och skriptet ger sidan varje händelse det skriver ut,
genom samma `event` som sviten använder. Trädens rad (mynt, liv, poäng, tid) är densamma i sviten
som i testet för alla fyra spelen. Det är också den enda kontrollen här av att wasm och det
nativa testbygget räknar lika.

## Budgeten på byggda banor

En byggd bana har fler öar i sikte än den första. Första mätningen på nivå 5: 6,85 M räknat i
1280 × 800 (bana 16) och över taket i 3440 × 1440. Det som ändrades:

- **Gräset tunnas ut med avståndet.** Blommor från 9 till 24 pixlar per enhet, strån från 16 till
  40, mätt i ett fönster 800 högt. Förut var det allt eller inget vid 9 och 16.
- **Mynt långt bort** ritas som en skiva (under 3,5 pixlar) eller skiva med kant (under 7,5).
- **Trösklar:** hängande gräs från 20 pixlar per enhet (förut 14), rutor när en ruta är 12 pixlar
  (förut 9).
- **Nivå 5** är något glesare: 2,0 strån per ytenhet (förut 2,7), 1,1 blommor (1,3), rutor 0,75
  (0,7), hängande gräs var 0,6 (0,45).
- **Kulissens del** är 1,6 M (förut 1,9).
- **Taket** är 6,55 M (förut 6,9), för det som ritas på nivå 1 kostar mer på en byggd bana: som
  mest 0,94 M på bana 23, mot 0,7 på den första.

Efter det, räknat av sidan: botens spel som mest 5,99 M i 3440 × 1440 (bana 3), ett fall från
startön 6,11 M i 7680 × 1200. Med riktigt bränsle: 6,05 M som mest (bana 16 i 3440 × 1440).

Stegen mellan nivåerna blev mindre upptill: nivå 5 skickar nu 64 kB mot nivå 4:s 48 (förut 71
mot 49). Testet `five_levels` kräver att varje nivå debiteras minst 1,25 gånger den förra (förut
1,3) och nivå 5 minst 8 gånger nivå 1 (förut 9).

## Sidans räkning

Räkningen låg 3 hundradelar under på första banan och 6 under på bana 19. Sidans eget arbete
växer med hur många lådor den ser efter och ordnar, och det fanns inte i räkningen. Jag lät sidan
skriva ut vad den räknat, antal lådor, ting och rutor för varje bild, körde 13 000 bilder i
runtimen och anpassade med minsta kvadrater:

| Del | Förut | Nu |
| --- | --- | --- |
| per bild | 180 000 | 55 000 |
| per låda den ser efter | – | 3 800 |
| per ting i kvadrat (ritordningen) | – | 39 |
| per rektangel | 400 | 255 |
| per yta | 1 050 | 905 |
| per ruta i glittrets och molnens rutnät | 60 | 154 |

Efter det: som mest 2,5 hundradelar under och 1,7 över på de körningar anpassningen gjordes på,
och 2,2 under och 2,5 över på tre banor den inte sett (8, 12 och 24, på nivå 5, 2 och 4).
Testets gräns är 4 åt båda håll. Talen är en anpassning, inte en härledning: 3 800 per låda är
mer än åtta hörn borde kosta, och delen tar säkert upp annat som växer med banan.

## Tester

Modulen har 63 tester (46 förut), 19 sekunder. De är byggda med `opt-level = 2`
(`[profile.test]`), för de spelar varje bana många gånger. Nya eller omskrivna, i urval:

- `every_course_can_be_finished_with_every_coin`, `every_hop_is_within_reach`,
  `a_course_is_its_number`: alla 24 banor.
- `what_is_only_seen_is_out_of_reach`, `the_trees_stand_on_their_islands`: nu alla banor.
- `a_foe_is_jumped_on`, `a_foe_run_into_costs_a_heart`, `a_fall_costs_a_heart`,
  `a_heart_is_picked_up`, `a_foe_goes_there_and_back`: reglerna.
- `the_course_is_chosen_before_the_run`, `a_run_goes_on_from_course_to_course`,
  `the_last_heart_ends_the_run`, `the_last_course_ends_the_run`: sidans gång.
- `the_list_is_kept`, `without_storage_the_list_lasts_as_long_as_the_page`,
  `the_list_is_the_five_best`: listan.
- `the_highest_level_fits_a_frame`, `the_lowest_level_is_the_plain_rest`: budgeten på alla banor.
- `the_conformance_cases_are_the_bots_games`: fyra fall är botens spel.

I `vy-cli`: `spec_5_3_3_hopp_keeps_the_budget_through_a_run` (åtta banor, riktigt bränsle) och
`spec_5_3_3_hopp_starts_on_any_stored_value` (nytt).

Konformansfallen för Hopp är sexton (tio förut).

## Prestandagrinden

Modulen är 153 432 byte (112 849 förut). `compile.hopp` och `raster.page.hopp` låg redan över
grindens 5 % efter grafiken (granskning 0021:7), och ägaren har inte svarat på om undantaget
godtas. Det här gör modulen större igen. `vy-cli bench --compare` är inte kört på den här grenen.

## Inte gjort

- Ingen människa har spelat banorna. Att boten klarar dem säger att de går att klara, inte att de
  är roliga eller lagom svåra.
- Banorna går bara rakt bortåt med steg åt sidan; ingen vänder eller går i ring.
- Bana 1 har inga fiender.
- En fiende kan inte hoppas på av en figur som står still under den, och två fiender möts aldrig:
  de har var sin fil.
- Topplistan har inga namn och ingen tid. På den publika adressen körs sidan i begränsat läge, så
  där sparas listan inte förrän sajten har en betrodd domän.
- GL-vägen är bara körd på en grafikdrivrutin i mjukvara.
- Spelet styrs bara med tangentbord.
