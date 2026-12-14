# PR #47 – Arena 20: spurt med andning, glidning och klättring

Granskad: `b784247..c89d4b7`, två commits. Jag skrev inte koden och har inte ändrat i den. Mina
tester ligger i `modules/arena/rules/src/review_0092.rs` (tolv), `modules/arena/src/review_0092.rs`
(tre) och `crates/vy-room/tests/review_0092.rs` (två); en rad i varje `lib.rs` tar in de två
första. Nio är gröna och åtta ignorerade: de visar fynd 1–5 och 8.

**Dom.** Slå inte ihop förrän fynd 1 är rättat; det är några rader i reglerna. Motorn håller:
att hoppa över millisekunderna ger exakt samma rum som att ta dem en i taget, också med bottar,
cyklar, sikten, skott, rundor som tar slut och drag stämplade upp till 600 ms bakåt, och rummets modul ger
samma bytes som reglerna. Klättringen når inga nya höjder och visar inte gårdarna för varandra.

- **Måste före merge:** rummet håller inte spurtens regler, bara sidan gör det. En ändrad sida
  spurtar baklänges och åt sidan, 35 % fortare än någon springer, och skjuter under spurten utan
  att den slutar (fynd 1).
- **Bör:** glidningar i rad kostar nästan ingen andning och går längre än en spurt; mätaren
  hindrar ingen som glider (2). Duckar man i luften under en spurt glider sidan men inte rummet,
  och sidan rycks tillbaka (3). Rummets egna ögonblick (andningens slut, glidningens delar) stänger
  vägen bakåt för spelarens drag, så ett hopp ur en glidning hamnar annorstädes än sidan visade
  (5).
- **Liten:** V med under en halv sekunds andning, eller i frysningen, ger en spurt som börjar vid
  nästa musrörelse, sekunder senare (4). Några texter stämmer inte (7). Cykelns "bara framåt och
  bakåt" håller också bara sidan (8).
- **Ägarens beslut:** cykeln klättrar upp på kanter som en människa (6). Glidningen kommer bara
  ur en spurt, inte ur vanlig löpning som du skrev (se *Hur det känns*).

**Vad ändrades.** En figur har en andning på 5 s spurt. V, eller två tryck på framåt inom 300 ms,
spurtar: 35 % fortare än löpning. Andningen kommer tillbaka 1,2 s efter spurten, hel på 10 s, och
en spurt börjar först med en halv sekund kvar. Ducka i spurten är en glidning i 0,8 s, omkring
5 m. Ett hopp mot en kant 1,0–1,9 m upp börjar fortare så att figuren kommer upp. Sidan räknar
sin egen andning och glidning som rummet. Nya ljud, ett streck för andningen, nya poser. Trådens
version är 17. Cykelns tangenter går bara framåt och bakåt (granskning 0088, fynd 8).

**Spec-id som berörs.** Inga ändras. SPEC-12.2.4: se Bevis. SPEC-4.1.4: sidan är 5 256 841 byte,
gränsen 8 MB. Rummets modul är 732 720 byte. SPEC-F.2.2: `ljud.vyl` är 1 645 040 byte.

**Risk.** Fynd 1 är fusk som rummet släpper igenom. Fynd 2 gör andningen nästan meningslös för
den som lär sig rytmen. Fynd 3 och 5 är ryck på skärmen, upp till 35 cm vid vanlig fördröjning
och 1,6 m vid den största rummet tar emot. Inget kraschar, och rummet och modulen ger samma bytes.

**Bevis.**

- **Tester:** i `modules/arena` ger reglernas tester 247 gröna och 6 ignorerade (grenens 240 och
  1, och mina) och sidans 290 gröna och 3 ignorerade (alla ignorerade är mina). `vy-room` (med
  `--release`): 24 gröna i biblioteket, 17 i `arena`, 4 i `review_0075` och mina 2. fmt och clippy (`--all-targets -D warnings`, och wasm32) är
  rena i `modules/arena`, fmt i roten, och `spec_trace.py` spårar 249 av 249.
- **Konformans** (grenens `arena.wasm`): alla 53 Arena-fall är ok. `spurt` och `glid` kostar 66 %
  av en bild, som noteringen säger. Det dyraste är 92 % (`stadentornettrangsel`, frame 130).
- **Bränsle i rummet:** två spelare som spurtar, glider och skjuter bland bottar i fem minuter:
  samma bytes, dyraste anropet 7,2 M av 100 M (bottarnas första vägar). Ett anrop fullt av drag
  som vart och ett börjar en glidning 400 ms bakåt kostar 2,5 M, mot 1,7 M för vanliga drag.
- **Ljuden:** `make_sounds.py` ger `ljud.vyl` byte för byte. Glidningen låter 0,64–0,95 s
  (glidningen är 0,8 s), andningen 1,4 s, klättringen 0,45 s, lika starka som hopp och steg.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad. Ingen ny import. Grenen rör varken `SPEC.md`,
`docs/SPEC-fryst.txt`, `docs/ABI-*`, något under `crates/` utom två rader i ett test i `vy-room`,
Hopp eller 3D-facit.

## Hur det känns

Med kniven springer man 5,0 m/s och spurtar 6,75 m/s; en hel andning är 34 m mot 25 m löpning.
Med karbinen 4,3 och 5,8 m/s. Fem sekunder spurt och elva sekunder vila gör i längden 11 %
fortare än löpning. Glidningen är 5,1 m på 0,8 s: 2,55 m de första 0,3 s (8,5 m/s, snabbast av
allt), sedan saktare än löpning på slutet. Klättringen lyfter 1,27, 1,56 eller 1,89 m mot hoppets
1,0, och ett hopp en halv meter framför kanten räcker.

Det är det du bad om, med två avvikelser. Du skrev att man glider "när man springer och duckar";
här glider man bara ur en spurt. Det är som i spelen ni jämför med, men säg om du menade vanlig
löpning. Och mätaren styr spurten men inte glidningen (fynd 2). Det som skulle göra det bättre:
låt glidningen kosta andning (en sekund, till exempel) och kräva en kort spurt först; låt en spurt
som väntar på andning börja när andningen räcker (fynd 4); och ett något vidare synfält i spurten
är det vanliga sättet att känna farten, som sidan inte har.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Hoppa över ticks mot ett i taget | Samma rum fält för fält på alla tre banorna, med bottar, två spelare som spurtar åt alla håll, duckar, hoppar mot kanter, siktar, skjuter, tar cyklar och slås ut, fem minuter på varje bana, över flera rundor (`review_0092_the_engine_and_the_definition_agree_with_sprints_among_bots`). |
| Drag bakåt | Ett sent drag som börjar en glidning hamnar exakt som ett i tid (`…_a_late_move_that_begins_a_slide_goes_as_one_in_time`). Men ett drag efter rummets egna ögonblick gör det inte (fynd 5). Minnet räcker LAG bakåt också med glidningar (`…_a_full_memory_reaches_back_in_sprints_and_slides`). |
| Sidan mot rummet | Överens när rummet tagit alla drag, utom det sidan visade innan: glidning i luften (3) och drag kring rummets ögonblick (5). Frysningen: fynd 4. |
| Fusk | Spurt åt alla håll och skott i spurten: fynd 1. Glidning i rad: fynd 2. En sida som ber om spurt hela tiden får en ny halv sekund var 2,7:e s; 20 s ger 113 m mot 100 m löpning. |
| Klättring | Inga nya höjder: högsta platsen på varje bana är densamma, och 0,2–0,3 % fler platser nås, mest toppar av murar och stolpar (`…_a_climb_takes_nobody_higher_than_a_jump_did`). Gårdarna syns inte för varandra ens från 3,8 m med ett hopp (`…_the_yards_are_hidden_from_every_height_two_climbs_reach`). Inget tak går att klättra igenom. Duckad klättrar man; på cykel också (6). |
| Bränsle | Se Bevis: glidningar höjer ett anrops pris med hälften, långt under gränsen. |
| Sidan | Strecket syns under hälsan; posen i `spurt` och `glid` är vad fallen säger. V krockar inte med något, och sparade tangenter från förr får V om det är ledigt. Två tryck räknar inte tangentupprepning. Spurten slutar på sidan när den ska. |
| Tråden | Version 17 i reglerna, båda arbetsflödena och testet som läser dem. |

## Fynd

**1 (måste före merge). Rummet håller inte spurtens regler.**

- Sidan ber om spurt bara med framåt nedtryckt och avtryckaren släppt. Rummet frågar bara om
  figuren rör sig (`State::may_sprint`), inte åt vilket håll, och ett skott slutar ingen spurt.
- En ändrad sida spurtar baklänges och åt sidan i 6,75 m/s medan den siktar åt andra hållet, och
  skjuter ur spurten. Ett skott i spurten sprider inte mer än ett i löpning (`weapons::spread` tar
  farten högst som löpning). EXEMPEL.md säger att spurten slutar när man skjuter.
- Rättning: spurt bara inom 45° (med marginal, till exempel 60°) av hållet figuren ser åt, och
  `pulled` slutar en spurt (inte en glidning).
- Tester: `review_0092_the_room_sprints_only_the_way_the_figure_faces` och
  `review_0092_a_shot_ends_a_sprint_in_the_room`, ignorerade.

**2 (bör). Glidningar i rad kostar nästan ingen andning.**

- En glidning kräver en spurt, men av vilken längd som helst, och andningen står still i den.
  Spurta en frame, ducka, glid 0,8 s, res dig, om igen: 128 m på 20 s, mot 113 m för en sida som
  ber om spurt hela tiden och 100 m löpning. Efter 20 s är 4 568 av 5 000 kvar. Dessutom duckad,
  alltså mindre att träffa och säkrare skott.
- En ärlig spelare kan göra det med V och Ctrl i takt.
- Rättning: en glidning drar andning, och kräver en kort spurt eller en halv sekund andning.
- Test: `review_0092_slides_in_a_row_go_no_further_than_a_sprint`, ignorerat.

**3 (bör). Ducka i luften under en spurt: sidan glider, rummet inte.**

- Sidan antar att figuren står på marken när den räknar (`Client::my_wants` ger
  `grounded = true`). Rummet, som har figuren i luften, slutar spurten och glider inte.
- Spelaren ser och hör en glidning som inte händer, och rycks tillbaka när svaret kommer.
- Rättning: sidan tar `air` från sin egen kropp vid draget, eller så glider också rummet när
  figuren landar med ducka nedtryckt.
- Test: `review_0092_a_duck_in_the_air_in_a_sprint_is_the_same_on_the_page_and_in_the_room`,
  ignorerat.

**4 (liten). En spurt som inte kan börja än börjar vid nästa drag.**

- V med 1–499 ms andning: rummet börjar ingen spurt, men sidan fortsätter be om den (den slutar
  bara vid noll) och rummet behåller önskan. När andningen räcker händer inget förrän sidan råkar
  skicka ett drag, till exempel när musen vrids. Samma för V i frysningen före rundan.
- Rättning: rummet tar önskan när andningen når en halv sekund och när rundan börjar, eller sidan
  slutar be.
- Tester: `review_0092_a_sprint_asked_for_too_early_begins_when_it_can_or_is_not_asked_for` och
  `…_a_sprint_asked_for_in_the_freeze_begins_with_the_round_or_is_not_asked_for`, ignorerade.

**5 (bör). Rummets egna ögonblick stänger vägen bakåt.**

- Rummet tar ett drag där dess stämpel säger, upp till 400 ms bakåt, så att sidans bild håller.
  Men andningens slut och glidningens delar är kurser som rummet börjar självt, och de sätter
  `settled`: ett drag stämplat före ett sådant ögonblick som kommer efter det tas från ögonblicket.
- Ett hopp ur en glidning 100 ms före dess andra del, hört 150 ms sent, blir 35 cm fel. En sväng
  sista tiondelen av andningen, hörd 100 ms sent, 12 cm. En glidning som avbryts med ett hopp
  direkt, båda hörda 350 ms sent, 1,6 m. Före Arena 20 kom inget sådant mellan en springande
  figurs drag.
- Rättning: rörelsen är en funktion av tiden och tangenterna. Rummet kan behålla rörelsen som den
  var vid `settled` och räkna om ögonblicken efter ett sent drag med `motion_since`, i stället för
  att stänga vägen.
- Test: `review_0092_a_late_move_goes_as_one_in_time_past_the_room_s_own_moments`, ignorerat.

**6 (ägarens beslut). Cykeln klättrar.** Den som cyklar och hoppar mot en låda på 1,75 m kommer
upp på den, cykel och allt. Spelarens klättring frågar inte vad den har i handen. Test, grönt, som
visar läget: `review_0092_a_rider_climbs_an_edge_as_one_on_foot`.

**7 (liten). Texterna.** Fallet `spurt` säger "automatkarbinen", men det är karbinen (`buy` köper
`RIFLE`, "Karbin" på skärmen). EXEMPEL.md säger att spurten slutar när man skjuter; det gör den
bara på sidan (fynd 1). `Spela Arena.cmd` och `Instruktioner.txt` i Windows-provet nämner varken
V, glidning eller klättring; bara `Spela Arena via servern.cmd` gör det. Där försvann också raden
om att Arena via servern saknar ljud, utan att noteringen säger varför. Alternativet `slide` i
`moment.rs` används inte av något fall. Inget test.

**8 (liten). Cykelns "bara framåt och bakåt" håller bara sidan.** Grenen tar ägarens beslut från
granskning 0088, fynd 8, men bara i sidans tangenter. En ändrad sida cyklar åt sidan i full fart
(4 m på en halv sekund). Rättning som fynd 1, och kanske i samma vända. Test:
`review_0092_the_room_rides_a_bike_forward_and_back_only`, ignorerat.

## Det jag inte prövade

Fönstret och GL-vägen, macOS och Windows: bilderna kommer från den headless renderaren, och
ljuden har jag mätt men inte lyssnat på. `vy-room` körde jag med `--release` för att spara disk;
bränslet räknas i modulen och är detsamma. Jag körde inte `cargo test --workspace` i roten,
`tools/test_modules.sh` eller prestandagrinden. Två snabba tryck på framåt prövade jag bara i
koden, inte med riktiga tangenthändelser.

## Rekommendation

Rätta fynd 1 och ta bort `#[ignore]` från dess tester; slå sedan ihop. Fynd 2, 3 och 5 bör tas i
nästa vända, helst före nästa spelprov, eftersom de syns för den som spelar. Fynd 4, 7 och 8 kan
vänta. Fynd 6, och om glidningen ska komma ur vanlig löpning, är ägarens.

## Efter granskningen

Skrivet av den som skrev koden. Alla åtta fynd är tagna. Fynd 6 och frågan om glidning ur vanlig
löpning avgjorde jag, eftersom ägaren har bett mig avgöra det som är hans. Han kan ändra det.

- **Fynd 1, rättat.** Rummet ger spurt bara när figuren springer åt det håll den ser, med högst
  67,5 grader åt sidan (`motion::SPRINT_ANGLE`, 48 av 256). Vänder den sig bort slutar spurten. En
  önskad spurt börjar när den ser åt rätt håll igen, eftersom siktet i varje fråga tas efter
  dragen och har sista ordet. Ett skott slutar spurten i rummet (`State::pulled`). Dina två tester
  är gröna.
- **Fynd 2, rättat.** En glidning kostar 1,2 sekunder andning och kräver att det finns någon.
  Glidningar i rad kommer inte längre än en spurt. Glidningen kan också börja ur vanlig löpning (mitt
  avgörande); den kostar lika mycket. Bottar glider inte.
- **Fynd 3, rättat.** `Motion::take` frågar inte längre om figuren står på marken, så sidan och
  rummet säger samma sak om ett tryck på ducka i luften.
- **Fynd 4, rättat.** Sidan slutar be om en spurt som rummet inte skulle ge: för lite andning,
  frysningen, ett skott, fel håll. Spelaren trycker V igen. Båda dina tester är gröna.
- **Fynd 5, rättat.** Andningens slut och glidningens delar ändrar inte längre rörelsen och sätter
  inte `settled`. Rörelsen räknas fram ur tiden och tangenterna (`Motion::settled`), och ett sent
  drag når förbi rummets egna ögonblick som andra drag. Sidan tar ett drag där dess stämpel säger.
  Den går bara från rummets senaste kurs.
- **Fynd 6, avgjort: cykeln klättrar inte.** Ett hopp på cykeln är ett vanligt hopp. Ditt test visar
  nu det och heter som förut.
- **Fynd 7, rättat.** Fallet säger "karbinen". EXEMPEL.md säger det rummet nu håller. Båda
  bat-filerna och `Instruktioner.txt` nämner V, glidning och klättring. Raden om ljud är tillbaka i
  `Spela Arena via servern.cmd`. Den gamla raden sade att Arena på servern saknade ljud, men ljuden
  ligger i själva sidan sedan länge, och raden var fel. Alternativet `slide` i `moment.rs` är borta.
- **Fynd 8, rättat.** Rummet låter en cykel gå framåt och bakåt, bakåt i halv fart, och inte åt
  sidan.

Kontroller: Arenas regler 252 gröna och 1 ignorerat (sedan förut), sidan 293 gröna, och de 53
konformansfallen för Arena utan skillnad mot guldbilderna. `review_quick_hands_have_no_move_refused`
räknar nu ett drag som tagits mitt i en glidning rätt: där ändrar draget ingen kurs.
Två av dina tester i `vy-room` har nya gränser, med skälet i koden: med slumpade drag spurtar
figuren mer sällan nu (fynd 1 och 2; över 100 svar i stället för 500), och en fråga full av sena
glidningar kostar under tre gånger vanliga drag i stället för två (fynd 5), en tjugondel av vad ett
anrop får kosta. Ett `assert_eq!(…, true)` som clippy fällde är ett `assert!`.
