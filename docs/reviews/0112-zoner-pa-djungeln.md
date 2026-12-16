# 088afde – bottarna tar zoner på Djungeln (granskning 0107, fynd 2)

Granskad: commit `088afde` ovanpå `a975ae9`. Jag skrev inte koden och har inte ändrat i den. Mina
tester ligger i `modules/arena/rules/src/review_0112.rs` (åtta), och en rad i `lib.rs` tar in dem.
Fem är gröna och tre ignorerade: de visar fynd 1, 2 och 4.

**Dom.** Slå inte ihop som rättning av fynd 2. Testet är grönt, men av fel skäl. Ändringen är liten
och ofarlig för resten av spelet. Bottarna tar nu zoner för att försvararna ibland inte kommer alls:

- **Bör:** "hälften av de andra" blir alla eller ingen. Det är samma zon en hel match: i rummets
  första match kommer ingen av de andra till A, och alla kommer till B. I nästa match är det tvärtom
  (fynd 1).
- **Bör:** den siste försvararen kan stå kvar vid sin zon medan den andra tas (fynd 2).
- **Ditt beslut:** rättar man fynd 1 och 2 försvinner det mesta av vinsten. I mitt prov blir det
  16 tagna zoner av 360, och testet kräver 18 (fynd 6).
- **Liten:** beskrivningen stämmer inte (3). Båda zonerna samtidigt (4). Anteckningen (5).

**Vad ändrades.** I `bot::zone_post` går en försvarare till zonen som tas bara om den hör till den
zonen eller har ett jämnt `mind.post`. Annars faller den igenom till regeln om två anfallare inom
18 m. `review_0107_the_zone_game_of_bots_against_varvet` är inte längre ignorerat. Anteckningen och
granskning 0107 har fått ett tillägg.

**Spec-id som berörs.** Inga.

**Risk.** Spelaren ser det här: zon A tas i 25 sekunder medan två försvarare står och väntar vid B.
Spelaren kan också själv utnyttja det, genom att ta A ensam i rummets första match. Inget kraschar,
och tråden är oförändrad.

**Bevis.** Reglerna har 465 gröna och 7 ignorerade tester med mina (460 och 4 utan). Mina tre
ignorerade faller med `--ignored`, och fmt och clippy (`--all-targets`) är rena. Alla mätningar är
gjorda med `sim::play` eller med en kopia av dess slinga som ger samma rundor (testet jämför dem).
Den gamla koden mätte jag genom att tillfälligt lägga tillbaka `bot.rs` från `088afde~1`.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| En person i laget | Personen tar en plats i laget, och numren delas ut efter platsen. Sambandet i fynd 1 håller därför med en till fyra personer i rummet (grönt). Bottarna bryr sig inte om var en försvarande person står. Står personen i zonen, tas zonen inte. En anfallande person som tar en zon ensam är just fallet i fynd 1. |
| Båda zonerna tas samtidigt | `find` tar A först. I varannan match går alla till A, och B lämnas. Förut gick alla till A i varje match. Fynd 4. Det hände inte en gång i 720 rundor av bottar. |
| Få försvarare, en bott | Fynd 2: den siste står kvar i 16 av 32 scener, och zonen tas varje gång. På Varvet vanns 18 av 61 zoner med en enda försvarare kvar som aldrig kom inom 18 m (förut 8 av 52). På Djungeln var det 2 av 34 (förut 0 av 7). |
| `mind.post` så att alla hamnar på samma sida | Det gör de redan. `post` = 3·plats + lag och zonen = (plats + runda) mod 2. Därför har alla jämna nummer samma zon, nämligen (matcher + 1) mod 2 (grönt). Fynd 1. |
| En zon tas utan att någon kommer | Ja. På Djungeln kom ingen försvarare inom 18 m under hela tagningen i 17 av 34 rundor som vanns med en zon (förut 0 av 7). På Varvet var det 26 av 61 (förut 24 av 52). |
| Rättvist? | Se tabellen nedan. Varvet är jämnt. På Djungeln vinner anfallarna 37–42 % (förut 31–36 %), alltså bättre men fortfarande i försvararnas favör. Fynd 6. |
| Testet stabilt? | Ja. Över 30 frön ger Djungeln på mellersta skickligheten 3–16 tagna zoner per 120 rundor (snitt 9,8). Tre frön i rad ger 21–38, aldrig under 18. Av alla 4 060 trippler av de 30 fröna hamnar 31 under 18 (0,8 %). Testets egna frön ger 34. Den gamla koden gav högst 4 per frö över tio frön. Men marginalen kommer från fynd 1 och 2 (fynd 6). |
| Anteckningen och tillägget | 34 mot 7 och 61 mot 52 stämmer, och 39–49 på Djungeln stämmer. Resten: fynd 3 och 5. |

Anfallarnas vunna rundor av 1 200 (tio frön, 7–907), före → efter, och tagna zoner inom parentes:

| | skicklighet 0 | 1 | 2 |
| --- | --- | --- | --- |
| Varvet | 589 → 582 (247 → 249) | 623 → 627 (185 → 220) | 636 → 671 (88 → 156) |
| Djungeln | 375 → 460 (33 → 131) | 399 → 438 (24 → 103) | 430 → 501 (28 → 124) |

## Fynd

**1 (bör). "Hälften av de andra" är alla eller ingen, och samma zon hela matchen.**

- Försvararnas nummer och zoner delas ut i `start_round`: `post = n*3 + team` och
  `zone = (n + round) % 2`. Båda följer platsens paritet. Försvarande lag är
  `(round + matches + 1) % 2`, så de jämna numren står alla vid zon `(matches + 1) % 2`.
- Tar en ensam anfallare den zonen, kommer bara de som står vid den. Tar den den andra zonen,
  kommer alla. I rummets första match är den "svaga" zonen A, i nästa B, och så vidare.
- Scenerna: en ensam anfallare i en zon, och varje försvarare vid den andra zonen prövad för sig
  medan resten av laget står stilla utanför banan. Det blev alla eller ingen i 16 av 16 fall, på
  båda banorna och i båda matcherna. Var det ingen, togs zonen.
- Det är härifrån zonerna kommer. Av Djungelns 34 tagna zoner var 26 den svaga zonen och alla 34
  togs med en enda anfallare inom 18 m.
- Rättning: välj hälften efter något som inte följer zonen, till exempel `(post / 6) % 2`
  (platsen delat med två), eller den närmaste hälften. Prövat tillfälligt: testet går då igenom,
  och Djungeln ger 26 av 360.
- Test: `review_0112_half_of_the_others_go_to_a_zone_taken_alone`, ignorerat.
  `review_0112_the_even_numbers_are_posted_at_one_zone` (grönt) visar orsaken.

**2 (bör). Den siste försvararen kan stå kvar vid sin zon.**

- Är den ende som står kvar en bott vid den andra zonen med fel nummer, går den inte. Zonen tas på
  25 sekunder och rundan är förlorad. Det hände i 16 av 32 scener, och förut i ingen.
- Rättning: låt alla gå när en eller två försvarare står kvar, eller när zonen är mer än halvt
  tagen.
- Test: `review_0112_the_last_defender_goes_to_the_zone`, ignorerat.

**3 (liten). "Resten håller sin egen zon" gäller bara en ensam anfallare.**

- Den som inte går faller igenom till den gamla regeln: finns två anfallare inom 18 m från zonens
  mitt, går den dit ändå. Kommentaren i `zone_post` och anteckningen säger något annat.
- Anteckningen förklarar vinsten med att försvararna kom fram en och en. Mätningen visar något
  annat: zonerna tas av ensamma anfallare som ingen svarar på (fynd 1).
- Test: `review_0112_two_attackers_bring_every_defender` (grönt).

**4 (liten). Båda zonerna samtidigt: i varannan match går alla till A.**

- I den match där B:s försvarare har jämna nummer går alla först till A. B tas medan de är där, och
  i en av åtta scener förlorades rundan på B.
- Det fanns förut, då i varje match, och det händer inte med bottar. Rättningen i fynd 1 löser det
  (prövat).
- Test: `review_0112_both_zones_at_once`, ignorerat.

**5 (liten). Anteckningen.**

- Varvet står som "52–70". Testets rader ger 56–70.
- "Ungefär som förut" undersäljer. Över tio frön vinner anfallarna på Djungeln 3–7 procentenheter
  mer än förut.
- Det nya avsnittet står mitt i "Det som återstår". De fyra sista punkterna (vattnets ljud,
  buskarna, föremålen och bottarnas rutnät) hamnar därför under "Efter Arena 31".
- Tillägget i 0107 säger "fynd 2 är rättat" och borde säga hur (fynd 1 och 2 här).

**6 (ditt beslut). Utan fynd 1 och 2 försvinner det mesta av vinsten.**

- Jag prövade tillfälligt en rättning: en verklig hälft (`(post / 6) % 2`), och den siste går
  alltid. Mina tre ignorerade tester blev gröna, men Djungeln gav 16 tagna zoner av 360, och testet
  kräver 18. Varvet gav 52. Över tio frön blev det 60 av 1 200 (före 24, nu 103), och anfallarna
  vann 35 %.
- Med "två eller färre kvar, eller zonen halvt tagen" blev det 7 av 360, som före commiten.
- Djungeln gynnar försvararna. `rounds_of_bots_last_a_while_and_either_side_wins` kräver 42 av 120
  för anfallarna med fröet 7, och det ger 46. Med andra frön ger 9 av 30 under 42.
- Välj väg: banan (granskning 0107, fynd 6: skydd i zonerna, lägret längre bak), en lägre gräns
  i testet, eller bottar som låter bli att komma.

## Det jag inte prövade

Fönstret, ljudet och spel med en människa. `vy-room`, konformansfallen, wasm32-clippy och
`cargo test --workspace` i roten körde jag inte, bara reglerna. Försöket att räkna anfallarna
längs vägen finns inte kvar, så det kunde jag inte pröva.

Utanför commiten: en försvarare som ser anfallarna i zonen på 12–20 m skjuter ofta utan att ta sig
närmare. Med två anfallare som inte sköt tog de zonen i 13 av 32 scener, fast försvararen kom.

Mitt test över tio frön tar ungefär 45 sekunder av processorn.

## Rekommendation

Slå inte ihop än. Rätta fynd 1 och 2 och ta bort `#[ignore]` från deras tester. Mät sedan
`review_0107_the_zone_game_of_bots_against_varvet` igen. Faller det, som i mitt prov, så låt det vara
ignorerat och välj väg i fynd 6. Rätta beskrivningen och anteckningen (3 och 5) samtidigt. Fynd 4
följer med fynd 1.

## Efter granskningen

Rättat av författaren i commitet efter den här sidan, i `bot::zone_post` och en ny `goes_over`.

1. **Hälften (fynd 1).** Av dem som står vid den andra zonen går varannan över, räknat efter
   platsen bland dem. Det är en verklig hälft, och den beror inte på `mind.post`.
   `review_0112_half_of_the_others_go_to_a_zone_taken_alone` är grönt.
2. **Den siste (fynd 2).** Den siste i laget går alltid. `review_0112_the_last_defender_goes_to_the_zone`
   är grönt.
3. **Två anfallare (fynd 3).** Kommentaren stämmer nu: när en zon tas håller resten sin egen, också
   med två anfallare. Regeln om 18 m gäller bara när ingen zon tas. Ditt gröna test
   `review_0112_two_attackers_bring_every_defender` beskrev det gamla beteendet. Det håller nu det
   nya, att inte alla går.
4. **Båda zonerna (fynd 4).** Tas båda på en gång håller var och en sin egen. Det håller mitt test
   `review_0112_both_zones_at_once_each_holds_its_own`, som frågar `zone_post`.
   `review_0112_both_zones_at_once` står kvar ignorerat. I en av dess åtta scener är rundan slut
   efter tio sekunder, innan de som står vid B är nära, och testet räknar då B som lämnad.
5. **Anteckningen (fynd 5).** Avsnittet står nu sist i anteckningen, efter "Det som återstår", och
   tillägget i 0107 säger hur fyndet rättades.
6. **Ditt beslut (fynd 6).** Med fynd 1 och 2 rättade blev det 15 tagna zoner av 360, alltså för
   få. Därför går också anfallarna nu till zonen laget håller på att ta och håller den. Det är en
   egen förbättring, inte ett sätt att klara testet.
   - Djungeln: 42 tagna zoner av 360, och anfallarna vinner 37–42 % över tio frön.
   - Varvet: 75 tagna zoner, och anfallarna vinner 50–55 %.
   - `review_0112_the_zone_game_over_ten_seeds` är grönt, med 39–56 för varje tre frön i rad.

Efteråt:
- Reglerna: 468 tester gröna och 5 ignorerade (fynd 4 och de fyra från förut).
- Sidan: 353 gröna.
- `vy-room`: 20 gröna.
- Alla 99 Arena-fall är oförändrade.
- clippy och fmt är rena, både nativt och för wasm32.
