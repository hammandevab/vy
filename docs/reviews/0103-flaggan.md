# Grenen flaggan – Arena 26: Flaggan på Gården, och först till tio

Granskad: `vapenset..flaggan` (`c1b7b84`, `703c142`), två commits. Jag skrev inte koden och har
inte ändrat i den. Mina tester ligger i `modules/arena/rules/src/review_0103.rs` (arton) och
`modules/arena/src/review_0103.rs` (sju); en rad i varje `lib.rs` tar in dem. Sexton är gröna och
nio ignorerade: de visar fynd 1–7.

**Dom.** Slå ihop efter fynd 1, 2, 4 och 5. Reglerna håller: motorn utan tick ger samma rum som
definitionen, platserna fylls rätt hur folk än kommer och går, Gården har ingen plats där en
spelare fastnar, starterna syns inte från varandra, och sidan läser version 24 och ritar flaggan
rätt. Men:

- **Bör:** den som kommer in mitt i en runda (en människa i bottens ställe, eller en bot i
  ställe för den som gick) står inte förrän nästa runda, upp till tre minuter. Det är vad nummer
  två i ett öppet FLAGG-rum möter (fynd 1).
- **Bör:** bottarna når inte en flagga som fallit på var tredje plats: de stannar vid den punkt
  på sina vägar som ligger närmast den (fynd 2). Och de fastnar mot skärmarna framför starterna,
  för deras vägar går rakt genom dem (fynd 4).
- **Bör:** "Tillbaka vid din start om N" syns aldrig: "X slog ut dig" står i samma rad längre än
  de tre sekunderna (fynd 5).
- **Ditt beslut:** "bäst av sju" håller inte; en runda där tiden går ut är ingens, och matchen
  går vidare tills någon har fyra (fynd 7).
- **Liten:** flaggan hänger i luften när bäraren lämnar rummet (3), kvarglömda femmor (6),
  stången genom bärarens kropp (8).

**Vad ändrades.** Ett fjärde spel, `mode::FLAG`, en mot en på en ny bana, Gården (52 × 34 m): den
som bär hem flaggan från mitten till sin start vinner rundan, den som slås ut kommer tillbaka vid
sin start efter 3 s med de vapen den köpt, och först till fyra vinner. Bottar för spelet, trådens
version 24 (flaggan och spelarens `back_at`), sidans meny, HUD, ljud och flagga i 3D. Utslagning och
Zoner är nu först till tio (`WIN` 5 → 10). Fyra nya fall, elva omritade bilder och fem semantiska
träd.

**Spec-id som berörs.** Inga ändras. SPEC-4.1.4: `arena.wasm` är 7 067 001 byte, 84 % av 8 MiB
och under taket 7 400 000 i `tools/test_modules.sh`; regelmodulen 870 209. SPEC-12.2.4: dyraste
bilden är som förut 98 % (`stadentornettrangsel` frame 132); de fyra nya kostar 45–47 %.

**Risk.** Inget kraschar, och motorn utan tick håller. Det som märks är spelet en mot en: den
andra som kommer in får vänta en hel runda (1), och en bot som inte når flaggan eller står mot en
skärm (2, 4) ger människan rundan gratis. Fynd 5 gör att spelaren inte vet när den kommer tillbaka.

**Bevis.**

- **Tester:** reglerna har 370 gröna och 9 ignorerade med mina, 359 och 2 utan. Sidan har 336 och
  3, utan mina 331 och 1. Mina nio ignorerade faller med `--ignored`. fmt är rent, och clippy med
  testerna och för wasm32 är rent.
- **`vy-room`:** 17 av 17 Arena-tester gröna. De fem rummen som hämtas ikapp kostar 281,9
  miljoner bränsle (293,2 i förra granskningen, taket 309,3); dyraste anropet 65,8 miljoner av 80.
- **Konformans:** alla 79 Arena-fall är ok. Tre avviker som på basen (`staden` 0,042 %,
  `stadentornet` 0,020, `stadencyklar` 0,042), resten 0,000. Jag har sett de fyra nya bilderna och
  menyn i 800 × 600; i `flaggtagen` hittade jag fynd 8.
- **Motorn utan tick** (grönt): tolv rum i fyra minuter, med bot eller två människor som skickar
  vad som helst, ögonblicken mitt på flaggans slag och återkomster: `advance` och
  `advance_by_ticks` ger samma rum fält för fält. Flaggan togs 165 gånger, föll 48, gick tillbaka
  av sig själv 6 och bars hem 112; 229 slogs ut, 179 kom tillbaka, 40 kom in och 40 gick.
- **Först till tio** (grönt, utskrivet): med bottar och två människor som står still tog
  Utslagning 19 rundor (9–10) på 25 min och 15 rundor (4–10) på 20 min, Zoner 12 rundor (2–10) på
  21 min. Rummet körde 89 123, 71 309 och 77 132 tick, mot 30 756, 35 178 och 31 808 när första
  laget hade fem: en match kostar 2,0–2,9 gånger så mycket bränsle som förut, och varje minut lika
  mycket. Ekonomin håller: bottarnas medel vid rundans slut stiger till 6 400–10 200, och högst en
  (Utslagning) eller två (Zoner) har taket 16 000. En flaggmatch mot en som står still: 4–0 på en
  minut, 977 tick.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen ny import. Svaret säger var flaggan är och
vem som bär den, alltså var bäraren är; men rummet skickar redan var alla figurer är, så en ändrad
sida lär sig inget mer. `back_at` skickas bara till spelaren själv. Grenen rör varken `SPEC.md`,
`docs/SPEC-fryst.txt`, `docs/ABI-*`, Hopp eller 3D-facit.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Motorn utan tick | Håller; se Bevis (grönt test). |
| Bäraren lämnar rummet | Flaggan faller vid nästa slag men blir kvar där bäraren var, i ett hopp 93 cm upp, och rummet säger inget (fynd 3). Slås bäraren ut i luften faller den till marken under (grönt test). |
| Bäraren tas över | Kan inte ske: ett lag med en människa har ingen bot (grönt test). Kommer en människa in i en bärande bots ställe faller flaggan som när bäraren lämnar (fynd 3), och människan står inte (fynd 1). |
| Två når flaggan samtidigt | Den närmare tar den; lika nära tar den lägre platsen, alltså det första lagets. Den andra tar den inte sedan (grönt test). |
| Flagga på något högt | Högsta man står på är 2,4 m (containern, lådan på lådan); därifrån når man den, men bottar hoppar inte upp (fynd 2). Den går tillbaka efter 15 s, så ingenstans blir den liggande. I luften bara när bäraren lämnar (fynd 3). |
| Rundan slut under väntan | Den som väntar står inte under rundans slut och står vid sin start när nästa börjar, med sina vapen. Slås man ut efter att flaggan burits hem väntar man också till nästa (grönt test). |
| Tillbaka mitt i köptiden | Kan köpa vid starten tills de 20 s gått; det köpta är det den kommer tillbaka med nästa gång. Västen följer inte med, som anteckningen säger ("de vapen den köpt") (grönt test). |
| En bot som tar över | Fynd 1: botten som tar platsen efter en som gick står inte förrän nästa runda. |
| Flera människor byter till flaggan | Fyra människor och sex bottar: alla fyra blir kvar, två mot två, och bottarna går. En femte får inget, båda i ett lag går och då kommer en bot, och tillbaka till Utslagning fylls lagen till fem (grönt test). |
| Kommer in, går, bara en bot per lag, `join_as` säger fullt | 40 rum, 300 steg vardera av kommer in (öppet och eget), går, värden byter spel och bottar, tiden går: 2 318 kom in, 1 232 nekades. I flaggspelet aldrig mer än en bot i ett lag och aldrig en bot bredvid en människa, och nej bara när båda lagen har en människa (grönt test). |
| Gården: fastna, nå flaggan och starten | Av 7 610 platser man når från starterna (springa, hoppa, klättra) når man flaggan och båda starterna från varenda en; till fots når man flaggan och båda starterna (grönt test). Bottar fastnar: fynd 4. |
| Smala springor, starterna syns | `no_way_is_too_narrow_to_go_through`, `review_0092_the_yards_are_hidden_from_every_height_two_climbs_reach` och `review.rs`s tre gårdstester går över alla banor och är gröna med Gården; ingen blind kula når heller från start till start (`review_0054_...`). |
| Bottarna mot en människa | En människa som jag skrev (går bottarnas vägar, siktar lite fel) mot en bot av varje skicklighet i fyra matcher, människan först: 3–4, 4–0, 4–1, 1–4. Botten tog flaggan 12 gånger och bar hem den 9 (grönt test). Men den stod still 11 s mot sin egen skärm (fynd 4). |
| Sidan: version 24 | Flaggan i mitten, buren och liggande, och `back_at`, som rummet har dem; ett svar av version 23 ger "Servern kör en annan version" (grönt test). |
| Sidan: HUD | "X tog flaggan", "X har flaggan", "Flaggan föll", "Flaggan är tillbaka i mitten", "Du har flaggan – …", "Blå tog hem flaggan och vann rundan", "Tiden är ute: …", "av 4" och flaggan på kartan, alla i tur (grönt test). Nedräkningen: fynd 5. |
| Sidan: flaggan från alla håll | Från åtta håll sex meter bort pekar tygets tunna sida inom 20° mot ögat, och tyget sitter vid stången (grönt test). Tyget fladdrar alltid till höger om stången för den som ser det. På bäraren: fynd 8. |
| Sidan: menyn i små fönster | De fyra spelen ryms i 1280 × 800, 800 × 600, 640 × 480 och 400 × 600, i fliken Spela (21 px rader, inget annat ritat över dem) och i Eget rum; ett klick på varje namn väljer det, och Spela nu med Flaggan ber om FLAGG1 (grönt test). Pausmenyn prövade jag inte. |
| Sidan: tabellen | "först till 4 rundor" i flaggspelet och "först till 10" i Utslagning; ingen tabell när man är ute i flaggspelet (grönt test). |
| Först till tio | Bränsle och ekonomi: se Bevis. Menyn, tabellen, sidans beskrivning i det semantiska trädet och EXEMPEL.md säger tio. Kvarglömda femmor: fynd 6. |

## Fynd

**1 (bör). Den som kommer in mitt i en runda står inte förrän nästa.**

- `State::seat` ger en figur som kommer in under rundans spel `alive = false` och ingen `back_at`,
  som i de andra spelen. Där har laget andra kvar, eller förlorar rundan när ingen står. I
  flaggspelet slutar inget rundan, och laget har bara den nya.
- Mitt test: en människa som kommer in i bottens ställe fem sekunder in i rundan står efter
  179,8 s, och likadant en bot i ställe för en människa som gick. Den andra kan under tiden bära
  hem flaggan ostörd. Så går det för nummer två i varje öppet FLAGG-rum där nummer ett spelar mot
  botten.
- Rättning: i flaggspelet får den som sätts in under rundans spel `back_at = t + RESPAWN`, som
  den som slagits ut (eller: rundan slutar ingens, som Sist kvar gör när en till kommer in,
  granskning 0058).
- Test: `review_0103_one_who_comes_in_mid_round_stands_as_one_put_out_does`, ignorerat.

**2 (bör). Bottarna når inte en flagga som fallit på var tredje plats.**

- Flaggan på varje plats man går till på ett rutnät av fyra meter, botten vid sin start, människan
  borta, flaggan hindrad från att gå tillbaka: på 37 av 120 platser tog botten den inte på 30 s. Den
  stod då vid den punkt på sina vägar (`Map::spots`) som ligger närmast flaggan, de flesta 4–9 m
  från den, också på balkongen.
- Varför: `bot::think` (och `bot::flag_walk` när den slåss) går vägen till den punkten så länge
  punkten ligger närmare målet än botten, och går rakt mot målet först när botten är närmare. Men
  vägen slutar i mitten av punktens ruta, och den kan ligga längre från flaggan än punkten själv.
  Botten blir stående där. Den tar flaggan i mitten och hem till sin start, för där ligger punkter.
- Rättning: gå rakt mot flaggan när botten är inom en ruta från punkten, eller låt en av de två
  punkterna i mitten (båda (0, 0) på Gården) följa flaggan där den ligger.
- Flaggan på något man hoppar eller klättrar upp på (lådor, häckar, murar, rabatter, containern,
  bänken) tar ingen bot; dess vägar går inte upp på sådant. Den går tillbaka efter 15 s; det tycker
  jag räcker.
- Tester: `review_0103_a_bot_takes_the_flag_wherever_it_lies_and_brings_it_home` och
  `review_0103_a_bot_goes_to_a_fallen_flag_and_not_to_the_spot_nearest_it`, ignorerade.

**3 (liten). Flaggan hänger i luften när bäraren lämnar rummet.**

- `flag_beat` släpper den när bäraren inte längre är kvar, men på den höjd bäraren hade vid förra
  slaget: i mitt test 93 cm upp, mitt i ett hopp. Rummet säger heller inget, så sidan varken
  skriver "Flaggan föll" eller spelar ljudet. Samma när en människa kommer in i en bärande bots
  ställe (läst). (Slås bäraren ut faller flaggan till marken, och det sägs.)
- Rättning: lägg den på det som står under (`Ground::support`) och säg `what::DROPPED`.
- Test: `review_0103_a_carrier_who_leaves_lets_the_flag_fall_to_the_floor_and_it_is_said`,
  ignorerat.

**4 (bör). Bottarna fastnar mot skärmarna.**

- En bot ställd mot en sida av någon av de tolv höga sakerna på Gården, på väg mot flaggan eller
  hem med den: i 475 av 1 400 försök stod den kvar inom en meter efter 5 s, de flesta längs
  skärmarna framför starterna. Mot en människa som spelar stod botten 11 s vid sin egen främre
  skärm medan människan bar hem flaggan, och av 98 flaggor som botten tog bar den inte hem två på
  en minut: den stod mot människans främre skärm.
- Varför: skärmarnas sidor ligger på mitten av rutorna i bottarnas nät, som därför tar rutorna på
  var sin sida för att ligga på skärmens topp. Vägen därifrån leder genom skärmen: från
  (−16,92; 5,0) till (−15,5; 5,5), andra sidan. I de andra spelen tar sig en bot som inte kommer
  någonstans ut genom att välja en annan punkt efter sex försök; i flaggspelet är målet flaggan, så
  det gör ingenting, och när den ser en fiende nollställs räkningen varje gång.
- Rättning: låt utvägen gälla i flaggspelet (en annan punkt några sekunder), och flytta skärmarna
  en kvarts meter, så att deras sidor inte ligger på rutornas mitt; eller låt vägen börja i den
  ruta som ligger på bottens egen höjd.
- Tester: `review_0103_a_bot_against_a_screen_or_a_pillar_gets_away_from_it` och
  `review_0103_a_bot_against_one_who_plays_is_not_held_still`, ignorerade.

**5 (bör). Nedräkningen syns aldrig.**

- Raden i mitten visar "Tillbaka vid din start om N" bara när den inte har ett meddelande. När
  spelaren slås ut sätter sidan "X slog ut dig", som står i 3,5 s; spelaren kommer tillbaka efter 3.
  Mitt test med sidan: under hela väntan stod "Skruv slog ut dig" där, aldrig nedräkningen.
- Fallet `flaggtillbaka` visar nedräkningen bara för att dess ögonblick slår ut spelaren utan att
  någon gör det. Det visar alltså något som inte händer i spel.
- Rättning: i flaggspelet nedräkningen före meddelandet, eller på egen rad; kortet "Slog ut dig: X"
  säger redan vem.
- Test: `review_0103_one_put_out_sees_when_it_comes_back` (sidan), ignorerat.

**6 (liten). Kvarglömda femmor, och tre spel.**

- `modules/arena/src/lib.rs` börjar "the first to five rounds wins the match", sidans manifest
  (`conformance/manifests/arena.json`) säger "Först till fem rundor" i sammanfattningen och "vinn
  fem rundor" i reserven som en webbläsare får se, `docs/multiplayer/README.md` "Först till fem
  rundor", och EXEMPEL.md "Tre spel finns." (de är fyra). Manifestet var gammalt förut också (två
  spel, gamla banor).
- Fönstrets beskrivning i det semantiska trädet säger "två lag om fem … först till tio" också i
  flaggspelet.
- Test: `review_0103_the_page_says_ten_rounds_everywhere` (sidan), ignorerat.

**7 (ditt beslut). "Bäst av sju" håller inte.**

- En runda där tiden går ut är ingens, och matchen går vidare tills någon har fyra. Två som inte
  bär hem flaggan spelar runda efter runda: efter en halvtimme är det runda 10 och 0–0. Två som
  båda försvarar kan spela hur länge som helst; tabellen säger "först till 4 rundor", menyn "Först
  till fyra rundor av sju".
- Rättning, ditt beslut: avsluta efter sju rundor (den som leder vinner, lika är oavgjort), eller
  stryk "av sju".
- Test: `review_0103_a_match_of_the_flag_is_over_after_seven_rounds`, ignorerat.

**8 (liten). Stången går genom bäraren.**

- I `flaggtagen` står stången lodrätt genom figurens mitt, från smalbenen upp genom huvudet, och
  tyget sitter över huvudet. Kommentaren och fallet säger "på ryggen, stången över axeln".
- Rättning: flytta stången ett par decimeter bakåt efter figurens riktning och börja den vid
  midjan.
- Inget test; bilden är beviset.

## Det jag inte prövade

Fönstret och GL-vägen, macOS och Windows. Jag spelade inte och hörde inte ljuden (sidan använder
befintliga: plocka, tick, larm, tappa). Pausmenyns flik för rummet i små fönster prövade jag inte.
Två mot två i flaggspelet efter ett byte prövade jag bara som platser. Bränslet för ett flaggrum
mätte jag i tick, inte i `vy-room`, vars rum inte spelar flaggan. `cargo test --workspace` i roten
och prestandagrinden körde jag inte, av `vy-room` bara Arenas tester. `tools/arena_cases.py` körde
jag inte, och jag ritade inga bilder; de i trädet stämmer med 0,000 %.

## Rekommendation

Rätta fynd 1, 2, 4 och 5, bestäm dig om fynd 7, ta bort `#[ignore]` från deras tester och slå
sedan ihop. Fynd 3, 6 och 8 kan tas i nästa vända.

## Efter granskningen

Byggaren rättade alla åtta fynd på grenen. Testerna ovan är inte längre ignorerade och är gröna.

- **1.** Den som kommer in mitt i en runda, en människa i en bots ställe eller en bot efter en som
  gick, står vid sin start med en gång, som den som slagits ut kommer tillbaka (`flag_comes_in`).
- **2.** Bottarna går till flaggan själv, inte till punkten på sina vägar närmast den: rutnätet har
  en extra karta mot en punkt (`Nav::toward_point`), och ser botten flaggan fritt på samma höjd går
  den rakt dit. Flaggan nås nu två meter upp eller ner (`REACH_UP`, en meter förut). På 171 platser
  togs den från alla där man går; bara nio på häckarnas och containerns toppar blir liggande tills
  den går tillbaka efter 15 s.
- **3.** Flaggan faller till marken under bäraren när den lämnar rummet eller tas över, och rummet
  säger att den föll (`flag_falls`), så sidan skriver det och spelar ljudet.
- **4.** Gårdens skärmar, pelare, container och lådor står på hela meter, så att rutnätets kanter
  följer deras sidor, och de två starternas punkter flyttades fram. 1 416 försök mot de tolv höga
  sakerna: ingen bot står kvar efter 5 s. Vid den låga muren i mitten, vars sidor inte står på hela
  meter, stod en bot i en ruta vars mitt rutnätet har på murens topp, och gick in i muren; nu går
  den från den närmaste ruta man går i (`Nav::beside`). Mot en människa som spelar stod botten som
  längst 2,0 s och vann en av fyra matcher. En bot långt (över 15 m) från den som bär flaggan möter
  den vid bärarens start (`MEET`).
- **5.** Raden "Tillbaka vid din start om N" står kvar under meddelandet om vem som slog ut en.
- **6.** "Fem rundor" och "Tre spel" är rättade i sidans text, sidans beskrivning, rummens
  README och EXEMPEL.md.
- **7.** Byggarens beslut: en match är som mest sju rundor. Efter den sjunde vinner den som leder,
  och lika är oavgjort ("Oavgjort efter sju rundor"). Rundor där tiden gick ut räknas som rundor.
- **8.** Den som bär flaggan har stången på ryggen, tre decimeter bakom sig från midjan och upp
  (`flaggtagen` ritad om).

Fallen `flaggan`, `flaggbar`, `flaggtagen` och `flaggtillbaka` ritades om för den flyttade banan
och stången. `arena.wasm` är 7,07 MB.
