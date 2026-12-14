# PR #51 – Arena 21: glidning med två tryck på ducka, och cykeln som sladdar

Granskad: `a7c0a3b..9a0aaf0`, en commit. Jag skrev inte koden och har inte ändrat i den. Mina
tester ligger i `modules/arena/rules/src/review_0094.rs` (fem) och `modules/arena/src/review_0094.rs`
(sex); en rad i varje `lib.rs` tar in dem. Sju är gröna och fyra ignorerade: de visar fynd 1–4.

**Dom.** Kan slås ihop: inget måste. Två snabba tryck ger samma glidning på sidan och i rummet,
också med sena drag och tryck som delas på två frågor, och ingen cykel går fortare än en cykel åt
något håll. Alla 53 Arena-fall är som guldbilderna. Men tre saker märks för den som provar det nya,
och de bör tas före nästa spelprov:

- **Bör:** cyklar man åt sidan medan musen vrids snabbt tar rummet det som bakåt, i halv fart, och
  sidan rycks tillbaka mer än en meter (fynd 2). Däcken tjuter när man svänger med musen och cyklar
  rakt fram, utan att något går åt sidan (3). Den som sladdar ritas med huvudet 32 cm från där
  skotten träffar det (5).
- **Liten:** rummet tar sidans ord för de två trycken. En ändrad sida glider på ett tryck, men vinner
  bara 0,25 m (1). Ett andra tryck försvinner om släppet och trycket kommer mellan samma två bilder
  (4). Sladden hoppar 27 grader vid snett bakåt (6). Några texter och ett testnamn stämmer inte (7).
- **Ägarens beslut:** man kan glida bakåt och åt sidan, att trycka ducka i takt glider, tjutet är
  lika starkt som ett pistolskott, och cykeln lutar sig mot sladden (8).

**Vad ändrades.** Glidningen kräver två tryck på ducka inom 0,3 s (`DOUBLE_TAP_MS`, som W två
gånger) när man springer eller spurtar. Sidan räknar trycken i `Page::pressed` och sätter en ny
flagga, `slide`, på draget som trycker ducka. Rummet glider bara på det draget. Det första trycket
duckar och slutar spurten, så glidningen börjar ur löpningen; den är lika snabb. Trådens version
är 18. Cykeln går åt sidan i full fart igen, bakåt i halv. Två nya ljud: `ride` varje halvt varv av
vevarna, `screech` var 0,6 s medan cykeln går mer än 3 m/s åt sidan (skrap på gräs och sand). En
annan cyklist som går åt sidan ritas vriden upp till 0,64 radianer mot färden och lutad 0,18.

**Spec-id som berörs.** Inga ändras. SPEC-4.1.4: sidan är 5 337 545 byte, gränsen 8 MB. Rummets
modul är 734 227 byte. SPEC-F.2.2: ljuden sidan håller är 13 892 562 byte, 83 % av 16 MiB. SPEC-12.2.4:
se Bevis.

**Risk.** Fynd 2 och 3 märks för varje cyklist som svänger. Fynd 5 gör det svårare att träffa
huvudet på en cyklist som sladdar. Inget av det är fusk av betydelse. Inget kraschar.

**Bevis.**

- **Tester:** i `modules/arena` ger reglernas tester 256 gröna och 2 ignorerade (grenens 252 och 1,
  mina 4 och 1) och sidans 296 gröna och 3 ignorerade (grenens 293, mina 3 och 3). Alla fyra
  ignorerade faller med `--ignored`. fmt och clippy (`--all-targets -D warnings`, och wasm32) är
  rena i `modules/arena`.
- **Konformans** (grenens `arena.wasm`): alla 53 Arena-fall är ok, 0,000 % skillnad. `glid` kostar
  67 % av en bild. Det dyraste är 92 % (`stadentornettrangsel`, frame 130), som förut.
- **Ljuden:** `make_sounds.py` ger `ljud.vyl` byte för byte. `ride` är 0,55 s, `screech` 0,80 s,
  tre tagningar var. Den starkaste tiondelen av varje, gånger dess styrka i `sound::reach`: tjutet
  0,15–0,16, ett pistolskott 0,14–0,19, glidning på hårt 0,08–0,09, steg på gräs 0,07–0,08,
  rullandet 0,05–0,06.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad. Ingen ny import. Grenen rör varken `SPEC.md`,
`docs/SPEC-fryst.txt`, `docs/ABI-*`, Hopp eller 3D-facit; under `crates/` bara ett fält i två tester
i `vy-room`.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Sidan mot rummet | Båda jämför samma sak: ducka nedtryckt, inte i förra draget, och flaggan. Tryck i två frågor, sena drag och drag upp till `LAG` bakåt ger samma glidning; 0092:s tester av sena glidningar är gröna med flaggan. Oense: cykeln i snabba svängar (2) och tryck som försvinner (4). |
| Fusk med flaggan | Flaggan på ett enda tryck glider (1). Det ger 180 ms och 0,25 m, ingen andning (`…_one_flagged_press_gains_little_over_two_honest_ones`). Ingen glidning på cykel, med siktet uppe, när man går, utan andning eller i frysningen, flagga eller inte. |
| Dubbeltrycket på sidan | Trycken räknas från tangenthändelser utan upprepning. Ctrl levereras till sidan medan musen är låst (SPEC-F.3.1). Tryck i butiken, i menyn och som död räknas inte. I frysningen och med siktet uppe glider varken sidan eller rummet. Grönt test genom `Page::pressed`: 96 ms mellan trycken glider, 352 ms gör det inte. Det som brister: fynd 4. |
| Cykeln åt sidan i rummet | Högst en cykels fart åt alla håll, bakåt hälften (`…_a_rider_goes_no_faster_than_a_bike_any_way`). Bottar cyklar inte. Träffytor och kroppens låda vrids inte, så sidled ändrar inget där. Det enda som fortfarande antar att man ser åt det håll man åker: fynd 2. |
| Ljuden | Vid full fart rullar det 3,6 gånger i sekunden, alltså två `ride` samtidigt, och tjutet ligger 0,2 s över sig självt. En cyklist som sladdar tar omkring 3,4 av sidans röster, och den som är långt bort hörs inte. Styrkan: 8. Tjut som inte är sladd: 3. |
| Sladden | Tecknen stämmer: åt höger vrids cykeln åt höger och lutar åt höger (+x är figurens höger, och `turn_z(-lean)` sänker den). Inget fladder i låg fart, eftersom sladden växer från 1 m/s. När man byter från framåt till bakåt går farten genom noll. Däremot vid 137,5 grader: 6. Huvudet: 5. |
| Texter och tester | Båda arbetsflödena väntar sig version 18, och testet som läser dem stämmer. Windows-texterna stämmer. EXEMPEL.md och ett testnamn: 7. |

## Fynd

**1 (liten). Rummet tar sidans ord för de två trycken.**

- Rummet glider på varje tryck i löpning som har flaggan: också på det första trycket efter en lång
  löpning, och på ett andra tryck en sekund efter det första. En ändrad sida glider alltså på ett
  tryck, som i Arena 20.
- Vinsten är liten. Glidningen är lika snabb ur löpning som ur spurt, så den som fuskar vinner bara
  tiden mellan trycken: glidningen börjar 180 ms tidigare och figuren är 0,25 m längre fram.
- Rättning: rummet ser varje tryck som ett drag (ducka går från uppe till nere, med sin stämpel). Det
  kan spara stämpeln och ge glidning bara när förra trycket kom inom 0,3 s, med 0,1 s marginal. Då
  behöver sidan skicka varje tryck som ett drag (se 4). Det går också att låta det vara: regeln är
  en bekvämlighet, inte en fråga om balans.
- Test: `review_0094_the_room_slides_only_on_a_second_press_within_0_3_s`, ignorerat.

**2 (bör). Åt sidan i en snabb sväng tar rummet det som bakåt.**

- Rummet avgör om en cyklist åker bakåt utifrån hur figuren ser ut när draget tas
  (`State::moved_as`). En frågas drag tas före dess sikte, så ett drag som gjordes efter en vridning
  bedöms mot siktet i frågan före.
- Åt sidan är 90 grader och bakåt börjar vid 112,5. Det räcker alltså med 22,5 graders vridning
  mellan två frågor. Frågorna går en i taget, så med 100 ms svarstid räcker 225 grader i sekunden.
  Åker man då åt sidan åt samma håll som musen vrids, går cykeln i halv fart i rummet men i full fart
  på sidan. Vid 30 graders vridning skiljer det 1,2 m efter 0,3 s. När svaret kommer rycks sidan
  tillbaka, och efter 250 ms säger den draget igen. Utan vridning är de överens.
- Rättning: sidan räknar med samma sikte som rummet använder, alltså det hon skickade i förra
  frågan. Då är de överens, och cykeln går i halv fart en kort stund i snabba svängar. Ett annat sätt
  är att draget får med sitt eget sikte, och att rummet tar det om det ligger nära förra siktet.
- Test: `review_0094_a_strafe_on_a_bike_in_a_quick_turn_goes_as_the_page_shows`, ignorerat.

**3 (bör). Däcken tjuter i svängar.**

- Tjutet räknar farten åt sidan med farten utjämnad över 80 ms (`Pace::vel`), men med siktet som
  musen har just i den bilden.
- Cyklar man rakt fram och vrider musen fortare än omkring 250 grader i sekunden ligger farten så
  långt efter siktet att den är över 3 m/s åt sidan. Då tjuter cykeln fast ingen tangent åt sidan är
  nedtryckt; 260 grader i sekunden räcker. En sväng på 90 grader på en tredjedel sekund ger ett
  tjut, lika starkt som ett pistolskott, som hörs 14 m bort. En annan cyklist räknas på samma sätt;
  det har jag inte provat.
- Rättning: räkna sladden ur dragets riktning mot siktet. För den egna cykeln: höger eller vänster
  nedtryckt. För andra: rummets `dir` mot `yaw`, gånger farten.
- Tester: `review_0094_a_rider_turning_forward_does_not_squeal`, ignorerat. Det gröna
  `…_a_strafe_on_a_bike_squeals_every_0_6_s` visar att den som åker åt sidan får det som ska komma:
  tre tjut och fyra eller fem rullningar på 1,3 s.

**4 (liten). Ett andra tryck kan försvinna.**

- Sidan räknar trycken från tangenthändelserna, men berättar om dem med den ducka den ser nedtryckt i
  varje bild. Kommer släppet och det andra trycket mellan samma två bilder, ser båda bilderna ducka
  nere. Då skickas inget drag som släpper den, trycket blir inget tryck (`duck && !self.duck`), och
  glidningen försvinner både på sidan och i rummet.
- Samma sak händer med ett andra tryck som är kortare än en bild. Vid 60 bilder i sekunden är det
  ovanligt, men vid ett ryck på 50 ms eller mer händer det.
- Rättning: när sidan har fått ett andra tryck som inte syns som ett tryck i bilden, skickar den ett
  ändå. Det blir ett drag som släpper ducka och ett som trycker den, med samma stämpel (eller tvärtom
  om tangenten redan är uppe).
- Test: `review_0094_a_second_press_after_a_let_go_in_the_same_frame_slides`, ignorerat.

**5 (bör). Den som sladdar ritas med huvudet utanför där det träffas.**

- Ryttarens huvud ritas 1,62 m upp, över figurens mitt, precis där kulan sitter som skotten träffar
  (`rig::ride` och `shot::UP`). Upprätt är huvudet 9 cm från kulans mitt.
- Men sladden vrider och lutar hela figuren kring fötterna. Åt sidan i full fart hamnar huvudet
  32 cm från kulans mitt; kulans radie är 16 cm. Snett framåt blir det 24 cm, och åt sidan i 3 m/s
  18 cm. Ett skott mot det ritade huvudet missar både huvudet och kroppen, eftersom kroppen bara går
  upp till 1,42 m.
- Rättning: luta och vrid cykeln kring en punkt i huvudhöjd, så att hjulen glider ut under
  ryttaren. Eller luta bara cykeln. Lägg gärna sladdens matris i en funktion i `rig`, så att ett
  test kan nå den.
- Test: `review_0094_a_rider_drawn_drifting_has_its_head_out_of_its_ball`. Det är grönt och är en
  mätning med `rig::pose` och grenens största vinklar. Det når inte `Three::figure`, så det blir inte
  rött eller grönt av en rättning.

**6 (liten). Sladden hoppar vid snett bakåt.**

- Mellan 0 och 137,5 grader från siktet (2,4 radianer) vrids cykeln mot färden. Över gränsen
  vrids den inte alls.
- Snett bakåt (S och D) är 135 grader, alltså bara 2,5 grader från gränsen, och där vrids cykeln
  27 grader (halv fart). Det räcker att farten släpar några grader efter siktet, till exempel när
  musen vrids lite åt vänster, så hoppar cykeln 27 grader fram och tillbaka. Från D till S passerar
  den gränsen en gång, med ett ryck.
- Det här har jag räknat ut men inte sett, eftersom inget fall visar en annan cyklist som åker åt
  sidan.
- Rättning: låt sladden avta mjukt mot 180 grader i stället för att sluta vid en gräns.
- Inget test, eftersom ritningen inte går att nå (se 5).

**7 (liten). Texterna och testerna.**

- EXEMPEL.md säger fortfarande om Staden att cykeln "skjuter inte, duckar inte och hörs inte". Nu
  hörs den.
- Testet `review_0092_the_room_rides_a_bike_forward_and_back_only` visar nu motsatsen, att cykeln
  går åt sidan i full fart. Det behöver ett nytt namn.
- Grenen sätter `slide: duck` i alla testhjälpare. Därför visar inget av dess tester att ett enda
  tryck inte glider i rummet. Sidans räkning av trycken prövas bara av fallet `glid`. Mina två gröna
  tester (`…_a_duck_without_the_flag_is_no_slide_and_the_flagged_one_is` och
  `…_two_presses_within_0_3_s_slide_and_slower_ones_do_not`) täcker det nu.

**8 (ägarens beslut).**

- Glidningen kommer ur löpning åt vilket håll som helst. Den som springer baklänges glider baklänges,
  2,5 m på 0,3 s, fortare än något annat till fots (`…_a_slide_goes_the_way_the_run_does_back_too`,
  grönt). Så har det varit sedan granskning 0092, men med två tryck blir det ett medvetet drag.
- Den som trycker ducka i takt när den springer, för att väja, glider nu på andra trycket och får
  betala 1,2 s andning.
- Tjutet är vid cykeln lika starkt som ett pistolskott, hörs 14 m bort och låter så länge man åker åt
  sidan.
- Cykeln lutar sig åt samma håll som den sladdar. En cykel som glider åt sidan lutar sig i
  verkligheten åt andra hållet, in i svängen som en speedwayförare, annars välter den.

## Det jag inte prövade

Fönstret och GL-vägen, macOS och Windows: bilderna kommer från den headless renderaren. Ljuden har
jag mätt men inte lyssnat på. Sladden har jag bara räknat på (fynd 5 och 6), och jag har inte provat
tjutet för andra cyklister. Testerna i `vy-room` körde jag inte; där lägger grenen bara till ett fält.
Jag körde inte heller `cargo test --workspace` i roten, `tools/test_modules.sh` eller
prestandagrinden. Konformansen körde jag med en `vy-cli` som var byggd från samma commit.

## Rekommendation

Slå ihop. Ta fynd 2, 3 och 5 i nästa vända, före nästa spelprov, och ta då bort `#[ignore]` från
testerna för 2 och 3. Fynd 5:s mätning behöver bytas mot ett test av själva ritningen när den
rättas. Fynd 1, 4, 6 och 7 kan vänta. Fynd 8 är ditt beslut.

## Efter granskningen

Skrivet av den som skrev koden.

- **Fynd 2, rättat.** Sidan avgör om en cyklist åker bakåt med samma sikte som rummet använder när
  det tar draget, alltså det som förra frågan sade (`Client::judged_yaw`). I en snabb sväng går
  cykeln då i halv fart en kort stund både på sidan och i rummet. Ditt test är grönt.
- **Fynd 3, rättat.** Tjutet räknas ur det håll tangenterna skickar cykeln, jämfört med siktet,
  gånger farten. För andra cyklister används rummets `dir` och `yaw`. En sväng med musen rakt fram
  tjuter inte. Ditt test är grönt.
- **Fynd 5, rättat.** Sladden vrider och lutar cykeln kring ryttarens huvud
  (`rig::bike::HEAD_UP`), så att hjulen glider ut under och huvudet ritas där det träffas. Ditt test
  mäter nu också den nya vridningen: huvudet ligger inom kulan.
- **Fynd 6, rättat.** Sladden följer sinus av vinkeln mellan färden och siktet. Den är störst rakt
  åt sidan och avtar mjukt mot rakt bakåt, utan gräns. Den största vridningen är 0,4 radianer.
- **Fynd 7, rättat.** EXEMPEL.md säger att cykeln hörs och tjuter. Testet heter
  `review_0092_the_room_rides_a_bike_sideways_in_full_and_back_at_half`.
- **Fynd 1 och 4: som de är.** Vinsten för en ändrad sida är 0,25 m. Ett andra tryck som försvinner
  mellan två bilder kräver tryck kortare än en bild. Båda testerna står kvar som ignorerade.
- **Fynd 8, avgjort.** Glidning åt alla håll ur löpningen och glidning med ducka i takt får vara
  som de är: det är vad dubbeltrycket ger. Tjutet sänks till ungefär hälften av ett pistolskott
  (`reach`: 550 i stället för 800). Cykeln lutar sig in i sladden, som i ett spel snarare än i
  verkligheten. Ägaren kan ändra något av det.

Kontroller: reglernas tester 256 gröna och 2 ignorerade, sidans 298 gröna och 1 ignorerat. De 53
konformansfallen för Arena är som guldbilderna. fmt och clippy (wasm32) är rena.
