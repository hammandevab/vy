# Grenen cykeln – Arena 24: cykeln skadar den den kör på, och rullar vidare

Granskad: `landminor..cykeln` (`3cd3e9d`, `fd01b1c`), två commits. Jag skrev inte koden och har
inte ändrat i den. Mina tester ligger i `modules/arena/rules/src/review_0101.rs` (tio) och
`modules/arena/src/review_0101.rs` (ett); en rad i varje `lib.rs` tar in dem. Fem är gröna och
sex ignorerade: de visar fynd 2 (tre), 3, 4 och 5.

**Dom.** Slå ihop efter fynd 1 och 2. Cykeln som rullar vidare gör det du bad om, och motorn utan
tick håller med både den och påkörningen. Men:

- **Bör:** CI blir röd. Ett test i `vy-room` kräver att arbetsflödena nämner trådens version, och
  två kommentarer säger fortfarande 21 (fynd 1).
- **Bör:** påkörningen fungerar mot den som står still, men missar oftast den som springer mot
  cyklisten, och två cyklar som möts åker rakt igenom varandra (fynd 2). Det var kollisionen du
  bad om.
- **Liten:** den som sitter still på en cykel kostar rummet tio gånger så många tick (3). Sidan
  rullar cykeln in i väggar mellan rummets svar, och rummet låter den falla flera meter på en gång
  (4). En nykomling får den avgångnes träff (5). Småsaker (6).

**Vad ändrades.** `ride.rs` är nytt. En cyklist i minst tre femtedelar av full fart som kör på
någon tar 20 av dess hälsa, högst en gång i sekunden per person, och stannar där som förut. Det
prövas var 100:e ms och i sista millisekunden innan cyklisten stoppas. Den som hoppar av i fart
lämnar en cykel som rullar vidare som en granat av ett nytt slag (`BIKE_ROLL`). Den saktar in,
stoppas av väggar, tar upp till 30 av den första den når och lägger sig där, annars efter sex–sju
meter. Den skadar aldrig den som hoppade av, och ingen av dem skadar det egna laget. Trådens
version är 22. Sidan tar den rullande cykeln vidare mellan rummets svar och ritar den upprätt. Ett
nytt fall heter `cykelrullar`, och `stadencyklister` ritades om.

**Spec-id som berörs.** Inga ändras. SPEC-4.1.4: `arena.wasm` är 6 974 232 byte (+669 mot basen,
byggd här på samma sätt), 83 % av 8 MiB och under taket 7 400 000. SPEC-12.2.4: dyraste bilden är
som förut 98 % (`stadentornettrangsel` frame 132); de två nya bilderna kostar 64 %.

**Risk.** Inget kraschar, och rummet och sidan är överens. Fynd 1 gör CI röd. Fynd 2 märks av den
som cyklar: den som springer emot skadas oftast inte, och två cyklister möts utan att stanna. Det
senare fanns redan i Arena 19, men nu ska en kollision ge skada.

**Bevis.**

- **Tester:** reglerna har 320 gröna och 2 ignorerade, med mina 325 och 7. Sidan har 324 och 1,
  med mina 324 och 2. Mina sex ignorerade faller med `--include-ignored`. fmt är rent, och clippy
  med testerna och för wasm32 är rent.
- **`vy-room`:** 16 av 17 Arena-tester är gröna; det sjuttonde är fynd 1. De fem rummen som hämtas
  ikapp kostar tillsammans 295,0 miljoner bränsle mot taket 309,3, och Stadens fem högst 49,1
  miljoner av 60. Bottar cyklar inte, så de siffrorna säger inget om cyklarna. Rummet med fyra
  cyklister (granskning 0088) ger samma byte i modulen som i reglerna.
- **Konformans:** alla 70 Arena-fall är ok. Fem avviker 0,009–0,088 % (`nekad`, `rok`, `staden`,
  `stadentornet`, `stadencyklar`), lika mycket på basen med samma `vy-cli`; grenen rör inte deras
  bilder. `cykelrullar` visar en röd cykel upprätt på huvudgatan, som beskrivningen säger. I
  `stadencyklister` står de andra nu still på sina cyklar (annars kör de på varandra och kliver
  av), och två till syns intill spelaren. Båda ser rätt ut.
- **Motorn utan tick** (grönt test): sex rum på Staden, 12 s vardera. Två cyklister kör på två
  gående som går in i deras väg, svänger, hoppar av i fart och upp igen: 28 påkörningar, 6
  rullande cyklar, 6 utslagna av en cykel. `advance` och `advance_by_ticks` ger samma rum var 37:e
  ms, och staden har sina åtta cyklar hela tiden.
- **Den rullande cykeln** (grönt test): 15 152 cyklar lämnade i full fart överallt på Staden där en
  figur kan stå (var tredje meter, på marken, i övervåningarna och på höjden, åt åtta håll). Alla
  lägger sig på kartan, där en cykel får plats och där en figur når den.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen ny import. Grenen rör varken `SPEC.md`,
`docs/SPEC-fryst.txt`, `docs/ABI-*`, Hopp eller 3D-facit.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Determinism | Håller (se Bevis), också när någon slås ut av en cykel eller på en. |
| Missade påkörningar | Rakt och snett mot den som står: träff. Upp och ned för Stadens två ramper: träff (grönt test). Mot den som rör sig, och en halv meter från mitten: fynd 2. |
| Falska påkörningar | Den som cyklar förbi 0,7 m från någon, kör ikapp en som springer åt samma håll eller trycker på mot en den redan står mot skadar ingen (grönt test). Genom en vägg går det inte på Staden: genom de tunnaste är det minst en meter mellan två figurer, och påkörningen når under en meter. Två cyklar som möts: fynd 2. |
| Den rullande cykeln | Väggar stoppar den, trappor och ramper tar den som en figur, och den hamnar aldrig i en vägg eller utanför kartan. Över en kant faller den på en gång (fynd 4). Minor går bara av för figurer, så den rullar över dem. |
| Fulla listor | Med rummets tolv granatplatser tagna blir cykeln stående vid fötterna, som förut (grönt test). Listan över det som ligger på marken (80) blir aldrig full på Staden, som har 62 vapen och 8 cyklar. |
| Åtta cyklar | Alltid åtta: liggande, cyklade eller rullande. Granskning 0088:s prov räknar nu de rullande, och mitt prov räknar var 37:e ms. Den som slås ut i fart lämnar en rullande cykel, och en runda som tar slut medan den rullar börjar med de åtta där kartan har dem (grönt test). |
| Vem får den | Cyklisten får träffen och dödandet, flödet säger "Cykel", och skadan räknas när hjälp delas ut. Pengarna blir knivens 1 500 (`weapons::get` har ingen cykel), men i Sist kvar finns ingen butik. Den som har gått: fynd 5. I Sist kvar är alla fiender. Skyddet för eget lag gäller bara i proven, för cyklar finns bara på Staden, och Staden spelas bara i Sist kvar. |
| Rummets kostnad | Fynd 3. |
| Sidan | Rummet och sidan ser samma cykel i samma färg. Mellan svaren: fynd 4. Nära och långt bort ritas den med samma modeller som en stående cykel; läst. |
| Balans | 20 är ett halvt knivhugg (kniven tar 40 var 450:e ms), högst en gång i sekunden per person, och cyklisten stannar. Den rullande tar upp till 30, men då är cykeln borta. Västen tar inte av något av dem. Jag tycker det är "lite skada". |

## Fynd

**1 (bör). CI blir röd på trådens version.**

- `vy-room`s test `the_workflows_expect_the_wire_s_version` kräver att `ci.yml` och
  `windows-prov.yml` både prövar och nämner trådens version. Grenen ändrade prövningen till 22,
  men kommentarerna säger "version 21 of the wire" (rad 168 och 166). Testet faller: "ci.yml does
  not say version 22 of the wire".
- Rättning: 21 till 22 i de två kommentarerna.

**2 (bör). Påkörningen missar den som rör sig, och två cyklar åker igenom varandra.**

- (a) Den som springer mot en cyklist i full fart stoppar cykeln, men skadas bara i 11 av 30 möten
  (avståndet ändrat 10 cm i taget).
- (b) Två cyklister som möts i full fart åker rakt igenom varandra, 30 av 30. Om någon skadas
  avgörs av var slaget var 100:e ms råkar hitta dem: en eller båda i 22 av 30, båda i 8. Att de
  åker igenom varandra är från Arena 19: rummet planerar vem som kan komma i vems väg som om
  ingen gick fortare än 400 enheter i ms (`FASTEST`), men en cykel går 512 och en glidning 544.
  Basen gör likadant, 30 av 30.
- (c) Den som står en halv meter eller lite mer från cyklistens linje stoppar cykeln tvärt men
  skadas inte. Skadan gäller inom 0,5 m (`RAM_WIDE`), och kropparna stoppar varandra ut till 0,65 m.
- Varför: påkörningen prövas bara medan cykeln går fort, var 100:e ms och i sista millisekunden
  innan den stoppas. Men cykeln stannar mot rutan för var den andra är om 100 ms, alltså innan de
  rör varandra, och står still när de möts. Och när den andra kommer emot i fart tas cyklistens
  väg om först när de redan går in i varandra (samma `FASTEST`), så den sista millisekunden prövas
  aldrig. I en kopia med `FASTEST` 560 åker två cyklar inte längre igenom varandra, men bara den
  ena skadas (30 av 30), och löparen skadas i 7 av 30. Det räcker alltså inte att höja `FASTEST`.
- Rättning: avgör påkörningen när en cyklist i fart stoppas av en figur, det vill säga när den
  figuren står i dess väg (`blocks`) och den nya farten är under `RAM_FAST`. Då skadas den, och
  möts två cyklar skadas båda. Höj `FASTEST` till det snabbaste någon går. Låt `RAM_WIDE` vara
  kropparnas 0,65 m. Då behövs kanske inte slaget var 100:e ms (fynd 3).
- Tester: `review_0101_one_who_runs_at_a_rider_is_harmed`,
  `review_0101_two_riders_head_on_stop_and_both_are_harmed` och
  `review_0101_one_that_stops_the_bike_off_its_middle_is_harmed`, ignorerade.

**3 (liten). Den som sitter still på en cykel kostar rummet.**

- Slaget var 100:e ms går så länge någon sitter på en cykel, men bara den som cyklar fort kan
  skada någon. Den som sitter still på cykeln får rummet att köra 600 tick i minuten, mot 60 till
  fots (ringens slag). I ett rum med tio på Staden, där en cyklar omkring, är 590 av 4 444 tick i
  minuten slaget.
- Ett sådant tick gör nästan inget, men bränslet räknas på servern, och inget test i `vy-room` har
  en cyklist i ett rum som hämtas ikapp.
- Rättning: pröva bara cyklister i minst `RAM_FAST`. Farten ändras aldrig utan att kursen tas om,
  så kroken i `anchor` fångar den som sätter fart igen.
- Test: `review_0101_a_rider_standing_still_costs_the_room_no_more_than_one_on_foot`, ignorerat.

**4 (liten). Den rullande cykeln vid väggar och kanter.**

- Sidan tar cykeln vidare rakt fram mellan rummets svar, utan att fråga vad som står i vägen.
  Rullar den mot en vägg ritar sidan den in i väggen tills nästa svar kommer: 120 ms efter svaret
  0,73 m förbi där rummet har lagt den. Sedan hoppar den tillbaka och faller omkull.
- I rummet faller cykeln över en kant ner till golvet under på ett slag om 20 ms, upp till 6 m.
  Det hände i 1 524 av mina 15 152 rullningar. På sidan svävar den kvar i höjd tills svaret kommer.
- Rättning: lägg cykelns steg i reglerna som en funktion som både rummet och sidan använder, som
  `nade::flight` för granater, och låt den falla som en granat gör.
- Test: `review_0101_the_page_does_not_roll_a_bike_into_a_wall` (sidan), ignorerat.

**5 (liten). Nykomlingen får den avgångnes träff.**

- Den som hoppar av i fart och sedan går: den som tar platsen får träffen när cykeln kör på någon
  (och dödandet, om den dödar). Minorna rättades för samma sak i granskning 0100 (fynd 7). Cykeln
  rullar ett par sekunder, så det händer sällan.
- Rättning: som minorna, minns när cyklisten kom (`since`) och jämför.
- Test: `review_0101_a_rolling_bike_of_one_who_left_is_not_the_newcomer_s`, ignorerat.

**6 (liten). Småsaker.** Läst, inte prövat.

- Den rullande cykeln hörs inte. En cyklad cykel hörs när den rullar.
- Cykeln börjar rulla där cyklisten står, så de första tiondelarna av en sekund ritas den runt
  kameran. Jag har inte sett hur det ser ut.
- `rammed` sätts innan laget prövas. I ett lagspel skulle den som en lagkamrat kört på vara
  skyddad mot en fiendes cykel i en sekund. Lagspelen har inga cyklar.

## Det jag inte prövade

Fönstret och GL-vägen, macOS och Windows. Jag spelade inte och har bara sett cykeln rulla i
stillbilden `cykelrullar`. Ljuden har jag läst men inte hört. Rummets kostnad med en cyklist mätte
jag i tick med reglerna här, inte i bränsle i wasm. `cargo test --workspace` i roten och
prestandagrinden körde jag inte, av `vy-room` bara Arenas tester. `tools/arena_cases.py` körde jag
inte, eftersom det skriver om `cases.toml`; fallen stämmer med grenens `arena.wasm`.

## Rekommendation

Rätta fynd 1 och 2, ta bort `#[ignore]` från fynd 2:s tester och slå sedan ihop. Fynd 3 kan följa
med rättningen av 2. Ta fynd 4–6 i nästa vända.

## Efter granskningen

Rättat av byggagenten; alla sex ignorerade tester är gröna utan `#[ignore]`.

| Fynd | Vad som gjordes |
| --- | --- |
| 1 | Kommentarerna i `ci.yml` och `windows-prov.yml` säger version 22. |
| 2 | Påkörningen avgörs nu när en cyklist i fart stannar (`State::anchor`, `ride::stopped`): den den står emot, eller som kommer emot den inom rummets 100 ms, framför den inom sextio grader, och som den kom emot minst tre femtedelar så fort, skadas. Slaget var 100:e ms och tittet före löpets slut är borta. Rummet räknar en cyklist som 512 i stället för 400 när det planerar vem som kan komma i vägen (`time_to_meet`), så två cyklister möts och stannar. Alla tre testerna gröna (30 av 30). |
| 3 | Följer av 2: rummet tittar bara när en cyklist i fart stannar, aldrig på en som står still. |
| 4 | Rummet och sidan rullar cykeln med samma funktion (`ride::rolled`): sidan stannar den vid väggen, och vid en kant där golvet faller mer än ett steg stannar den i stället för att falla. Granskarens test av alla rullningar på Staden pekar nu på 0 fall längre än ett steg. |
| 5 | En rullande cykel vars förare går blir ingens (`disown_rolling`), som minan i granskning 0100. |
| 6 | Den rullande cykelns däck hörs, glesare och svagare ju långsammare den går, och den ritas inte medan den är kvar runt ögat på den som hoppade av. `rammed` sätts bara när någon skadas. |
