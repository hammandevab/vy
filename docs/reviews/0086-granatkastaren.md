# PR #40 – Arena 18: granatkastaren

Granskad: `origin/agenter..46ed7e5` på grenen `granatkastare`, två commits ovanpå PR #39 (granskning
0085). Jag skrev inte koden och har inte ändrat i den. Mina tester ligger i
`modules/arena/rules/src/review_0086.rs` (sex) och `modules/arena/src/review_0086.rs` (ett), en rad
i varje `lib.rs` tar in dem. Två är gröna och fem ignorerade: de visar fynd 1–5.

**Dom.** Slå ihop efter fynd 1 och 2. Fynd 3 bör med.

- **Bör före merge:** rundan smäller i ansiktet på den som skjuter när en lagkamrat står i honom
  (fynd 1).
- **Bör före merge:** en runda som träffar ett tak underifrån skadar ingen (fynd 2).
- **Bör:** bottar tar upp granatkastaren och skjuter den på nära håll, och skadar sig själva (fynd 3).
- **Liten:** siktet öppnar sig fast rundan går rakt (4). Vänstra handen håller om luft (5). På långt
  håll låter den som ett prickskyttegevär (6). `wire::VERSION` står kvar (7). Text (8).

Resten håller. Rundan går inte genom tunna väggar eller genom kroppar. Ljudpaketet och fallen går
att bygga om till samma byte. Alla 51 Arena-fall är identiska med guldbilderna.

**Vad ändrades.** Ett tolfte vapen, granatkastaren (id 11, 3 200, gruppen Tunga, trumma 4 + 8).
Ett skott lägger en runda (`nade::SHELL`, sort 4) i granattabellen. Den flyger i 31 m/s, faller som
en granat och smäller där den först möter golv, vägg eller figur (`flight` med `stop`,
`shell_hits`), med upp till 115 inom 5 m. Sidan ritar den nosen först och låter den smälla som en
spränggranat, med eget skott- och omladdningsljud. `AS_WEAPON` och `STORM` flyttar till 12 och 13.

**Spec-id som berörs.** Inga ändras. SPEC-4.1.4: sidan är 4 139 611 byte (ljudet växer 16 033),
gränsen är 8 MB. SPEC-12.2.4: se Bevis.

**Risk.** Fynd 1–3 slår ut eller skadar fel figur i spel. Inget kraschar. Rummet bygger till wasm utan
importer (803 047 byte).

**Bevis.**

- **Tester:** `cargo test --workspace` i `modules/arena`: sidan 243 gröna och 1 ignorerat, reglerna 202
  gröna och 4 ignorerade (grenens 243 och 200, och mina). fmt och clippy `--all-targets -D warnings`
  är rena.
- **Konformans** (grenens `arena.wasm`): 51 av 51 ok, alla 0,000 %. Dyraste frame 90 %
  (`fonsterhopp`), rasterisering högst 66 %. `granatkastare` kostar 69 %. Butiksbilderna (`kop`,
  `kopbild`, `knivar`) ändras bara i rutan Tunga, som har en fjärde rad: "Granatkastare $ 3200".
- **Byggen:** `tools/arena_cases.py` ger samma `cases.toml` och manifest. `make_sounds.py` ger samma
  `ljud.vyl` (numpy 2.5.3, scipy 1.18.1). Filen har 70 ljud, granatkastarens på plats 11, och de 69
  andra är desamma som förut. Det stämmer med `sound::cue` (`FAR` = 12, `COUNT` = 70).

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen ny import.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Tunnling i 31 m/s | Rätt. Varje beat är en sträcka (0,625 m) mot lådor utvidgade med rundans storlek. Mitt test skjuter vinkelrätt mot varje vägg tunnare än ett beat på alla banor och får smällen på rätt sida. |
| Sträckan mot figurer | Rätt: hela beatets sträcka, kapad där den mötte marken. Mitt test skjuter på en figur sex meter bort och får smällen på dess framsida. Undantagen är fynd 1 och 2. |
| Självskada, vådabeskjutning | Som spränggranaten: skytten tar full skada, eget lag 85 %. Skytten skyddas bara under 150 ms (fynd 1). |
| Mellan rundor | Samma väg som spränggranaten: ingen skada när man inte får slåss, och en ny runda tömmer tabellen. Läst. |
| Tolv platser | Är tabellen full skjuts rundan ändå (trumman minskar, skottet hörs) men flyger inte. Det står i koden. |
| Händelser med `NOBODY` | Skottet sägs vid ögat utan mål. Sidan ritar inget spår, ingen träff och ingen hylsa för det. |
| Andra sidor | Flyger rundan med `flight(stop)` och döljer den där den möter något. Att den träffat en figur vet de först vid smällen, så den kan synas en bit genom figuren. Smällen ritas och hörs som en spränggranat. |
| Eget skott | Sidan förutsäger inte sin egen runda: den syns när rummets svar kommer. Ljud, eld och rekyl kommer direkt. |
| Id 11–13, iterationer | Butiken, flödet (`weapon_name`), belöningen, vapnen på marken och testerna följer med. Lådorna på Sist kvar innehåller den inte. Bottarna köper den inte, men se fynd 3. |
| Grepp | Tredje person: samma grepp som alla långa vapen. Första person: fynd 5. |

## Fynd

**1 (bör före merge). Rundan smäller på en lagkamrat som skytten står i.**

- Figurer går igenom varandra. Därför går ett skott förbi en lagkamrat vars mitt är närmare ögat än
  `MATE_ROOM`, 0,6 m (granskning 0061, fynd 1). Rundan gör inte det: `shell_hits` hoppar bara över
  skytten själv.
- Rundan börjar 0,5 m framför ögat. Står lagkamraten 45 cm framför skytten, börjar den inne i honom
  och smäller i första beatet. Skytten har då 16–22 kvar och lagkamraten 22–29. Jag sköt rakt fram,
  lite nedåt och lite uppåt.
- Rättning: låt rundan under `SHELL_SAFE` passera en lagkamrat vars mitt var närmare skyttens öga
  än `MATE_ROOM`, som skotten gör.
- Test: `review_0086_a_round_passes_a_teammate_the_shooter_stands_in`, ignorerat.

**2 (bör före merge). Skadan räknas från 0,25 m rakt ovanför där rundan stannade.**

- Det passar en granat som ligger på golvet (`goes_off`). En runda som träffar något underifrån
  stannar 6 cm under det, och punkten hamnar 19 cm in i det. Inget är fritt från en punkt inne i
  ett block, så ingen skadas.
- Hamnen har passager under containrar. En runda i taket där skadar inte den som står under, en
  meter bort (100 kvar).
- Det omvända: en runda som träffar en lådas framsida mindre än 25 cm under kanten räknas från en
  punkt ovanför lådan. Den kan då nå den som hukar bakom.
- Rättning: flytta punkten bakåt längs banan, eller ut från ytan den träffade, i stället för uppåt.
  Gör det också när rundan träffar en figur. Spränggranaten kan behålla sitt lyft.
- Test: `review_0086_a_round_that_meets_a_roof_from_below_harms_who_stands_under_it`, ignorerat.

**3 (bör). Bottar tar upp granatkastaren och skjuter den som ett gevär.**

- De köper den inte. Men en bot utan långt vapen tar upp ett som ligger (`drop_for`, `wanted_drop`),
  också granatkastaren efter en spelare som fallit. Sedan siktar den rakt på bröstet, utan båge, på
  alla avstånd och också nära.
- I testet tar boten upp den och skjuter mot en spelare 2,5 m bort. Den egna rundan ger den 22 i skada.
- Noteringen och `EXEMPEL.md` säger bara "Bottarna köper den inte".
- Rättning: låt bottar lämna den på marken. Det andra sättet är att lära dem skjuta den, med båge och
  inte närmare än 5 m.
- Test: `review_0086_a_bot_does_not_burst_a_launcher_s_round_on_itself`, ignorerat.

**4 (liten). Siktet öppnar sig fast rundan går rakt.** Vapnets `spread` (260) och `running` (1 400)
används inte av reglerna, men sidans sikte öppnar sig med dem, mest när man springer. Sätt dem till
0, eller låt rundan avvika som ett skott. Kommentaren i `WEAPONS` säger att `damage` och `reach` är
oanvända, men bottarna använder `reach`. Test: `review_0086_a_launcher_s_rounds_stray_as_its_crosshair_opens`,
ignorerat.

**5 (liten). Vänstra handen håller om luft.** Den andra handen på ett långt vapen sluter sig om
ett framstycke längs pipan (`three::grips`). Där granatkastarens `arms::fore` ligger finns bara ett
lodrätt handtag, 3,4 cm djupt. Handen håller därför om luft framför och bakom det, och handtaget går
genom fingrarna. Alla andra långa vapen har något under hela handen. I fallet skyms det av trumman.
Lägg `fore` på det olivgröna framstycket, eller håll handen som om ett lodrätt handtag. Test (sidan):
`review_0086_the_other_hand_closes_round_the_launcher_s_fore_end`, ignorerat.

**6 (liten). På långt håll låter den som ett prickskyttegevär.** `far_of` ger den tunga vikten.
Bortom 32 m spelas `far/sniper`, med knall, fast dunsen nära saknar knall, som noteringen säger. Ett
eget avlägset ljud, eller dunsen dämpad, rättar det.

**7 (liten). `wire::VERSION` står kvar på 12.** Id 11, 12 och 13 och granatsort 4 betyder nu något
annat. En sida av förra versionen kan möta ett nytt rum, till exempel efter en uppdatering. Den ritar
då den som bär granatkastaren utan vapen. Den skriver "Spränggranat" för den som slogs ut av en och
"Ringen" för en granat, och ritar rundan som en brandgranat som studsar. Arena 5 höjde versionen när
vapen kom till. Höj till 13.

**8 (liten, text).** Dokumentationen till `throw` ("Figure `i` throws the grenade...") står nu
överst i `launch`, så `throw` saknar egen. Gränsen i granskning 0066:s test vidgas från 460 till 480
frames. Det är rimligt för det större ljudpaketet, men det är en granskares gräns.

## Bilden

`granatkastare` visar Hamnen vid rundans början. Vapnet hålls lågt till höger. Den korta svarta
pipan pekar upp mot siktet, och en stor åttkantig olivgrön trumma fyller mitten av skärmens nedre
del, med en stålskiva baktill och ett svart sikte ovanpå. Ramen och kolven går ner mot högra hörnet.
Vänstra handsken syns bredvid trumman, men det den håller är dolt (fynd 5). I rutan nere till höger
står "4 / 8 Granatkastare", och i facket finns en liten bild av vapnet. Det ser ut som en
trumgranatkastare. Hur stor trumman ska vara nära ögat är en smaksak för ägaren.

## Rekommendation

Slå ihop efter fynd 1 och 2, helst också 3. Ta sedan bort `#[ignore]` från mina tester för de fynd
som rättas. Fynd 4–8 kan tas i samma vända eller senare.

## Efter granskningen

Byggagenten har rättat alla åtta fynd på grenen. Granskarens sju tester är gröna och inget är
ignorerat.

1. Rundan passerar under sina första 150 ms också en lagkamrat vars mitt står närmare skytten än
   `MATE_ROOM`, som skotten gör (`State::shell_hits`).
2. En runda räknar skadan från en punkt 15 cm bakåt längs sin bana från där den stannade, i stället
   för 25 cm rakt upp. Den smäller därför på rätt sida av det den mötte, också ett tak underifrån och
   en figur. Spränggranaten behåller sitt lyft.
3. Bottar tar inte upp granatkastaren (`drop_for`, `wanted_drop`). Noteringen och `EXEMPEL.md` säger det.
4. Rundan avviker som ett skott, så mycket som siktet har öppnat sig (`weapons::STRAY`). Kommentaren
   i `WEAPONS` säger att bottarna använder `reach`.
5. Det lodräta handtaget är borta. Den andra handen håller om ett olivgrönt framstycke längs pipan,
   och fallet `granatkastare` har fått en ny bild där handen syns under pipan.
6. På långt håll spelas den lätta vikten, utan knall.
7. `wire::VERSION` är 13. Alla Arenas fall är skrivna om med den nya versionen; bara
   `granatkastare` ser annorlunda ut.
8. `throw` har sin egen dokumentation igen.

Dyraste frame i Arenas fall är fortfarande 90 % av budgeten.
