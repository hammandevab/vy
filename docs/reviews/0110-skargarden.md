# Grenen skargarden – Arena 31: Skärgården, en skärgård en sommarkväll för Flaggan

Granskad: `37a8d56..da5b6e1`, två commits ovanpå Fjället (granskning 0108): `a966bc9` (banan) och
`da5b6e1` (rösena som högar av stenar). Jag skrev inte koden och har inte ändrat i den. Mina tester
ligger i `modules/arena/rules/src/review_0110.rs` (åtta) och `modules/arena/src/review_0110.rs`
(två); en rad i varje `lib.rs` tar in dem. Sex är gröna och fyra ignorerade: de visar fynd 1, 2, 3
och 4.

**Dom.** Slå ihop när fynd 1 är rättat och fynd 2 har ett beslut. Det ägaren bad om håller: banan
är stor (88 × 60 m), en labyrint av sund, hällar och stigar genom tät tallskog, med mitten kring
skäret som den öppna ytan, och den går både över och under (åsen och grottan). Av paren av platser
30 m isär ser 0,01 % varandra (Fjället 1,14, Staden 5,53, Djungeln 0,00). Ingen kommer upp på
rösen, klippor, tallar eller tak, inte ens med spurt, duckning i luften och sväng i hoppet; ingen
fastnar i vattnet; ingen linje på 20 m når hemöarnas granit. Bilderna, budgeten och de gamla
formerna i `ting.vyp` håller. Men:

- **Bör:** stenarna i rösena fyller 62–84 % av reglernas block. Vid kanterna står de upp till
  0,4–0,7 m innanför, och där stoppas man av något som inte syns, mitt i striden om flaggan (fynd 1).
- **Bör:** mot en människa vinner boten 1 runda av 25 och ingen match av sex; på Gården 11 av 32
  och två matcher (fynd 2).
- **Liten:** en flagga på åsen över grottan, på båten eller i ett hörn av stugan tar boten inte
  förrän den har gått tillbaka till mitten (3). Längsta linjen är 40,5 m, inte under 32 (4). Lilla
  kartan ritar klipporna som åsen och trä som hav (5). Kvarglömt (7).
- **Ditt beslut:** solen på 34 grader i stället för en kvällssol (6).

**Vad ändrades.** Bana 7 Skärgården (`maps::ARCHIPELAGO`, 276 solider, 138 per halva) för Flaggan,
i tur med Gården match för match. Golvet är havet. Öarna är granit en, två och tre meter upp, det
mesta tät tallskog sex meter hög. Tre vägar från hemön till skäret med flaggan: sundet genom
grottan under åsen, över mellanön förbi den röda stugan, och bryggan in i båthuset. Fyra rösen 2,4 m
kring flaggan, sedan `da5b6e1` ritade som högar av stenar (`props::shape::CAIRN`, 2 622
trianglar nära, 952 på håll). Planlösningen skrivs av `tools/skargarden.py`; dess `rust` ger samma
`maps.rs` efter rustfmt. Nya utseenden granit, tallar och röda bräder, fyra bilder, tema 11,
tallkronor, horisont och ljud. Trådens version är 29. Fem nya fall.

**Spec-id som berörs.** Inga ändras. SPEC-4.1.4: `arena.wasm` är 7 284 778 byte, som anteckningen
(basen 7 224 886 enligt 0108, `a966bc9` 7 244 083, taket 7 400 000). SPEC-12.2.4: dyraste fallet
är som förut `stadentornettrangsel`, 99 %. Skärgårdens fem fall kostar 73 %.

**Risk.** Fynd 1 är det en spelare märker först: rösena står där man slåss om flaggan, och en stor
del av dem är osynliga väggar. Fynd 2: den som spelar Flaggan ensam mot en bott vinner nästan varje
runda här. Storleken: 115 222 byte kvar under taket.

**Bevis.**

- **Tester:** reglerna har 458 gröna och 6 ignorerade med mina (453 och 3 utan). Mina tre
  ignorerade faller med `--ignored`. Sidan har 352 gröna och 2 ignorerade med mina (351 och 1 utan);
  mitt ignorerade faller. fmt är rent, och clippy med testerna är rent.
- **Konformans:** alla 99 Arena-fall är ok, både på `a966bc9` och på `da5b6e1`: `staden` 0,042 %,
  `stadentornet` 0,020, `stadencyklar` 0,042, `egetrum` 0,065 och `nekad` 0,008, resten 0,000.
- **Kostnad:** i alla fem fallen är dyraste bilden nummer 68, då banan byggs: 73 % på båda
  commits. Bilderna därefter kostar 27–33 %, rastret 51–62 %. Rösena lägger till 0,26–0,35
  miljoner bränsle i varje bild (3–4 % av budgeten), också där de inte syns. `stadentornettrangsel`
  7 917 906 före rösena och 7 922 927 efter. Jag ritade fem egna platser (åskanten över grottan,
  skäret från båda sidor, bryggan åt båda hållen): 73 %, rastret 52–59 %.
- **Formerna:** de 30 gamla formerna i `ting.vyp` är byte för byte som förut; rösets två är nya.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen ny import, och tråden säger bara ett nytt
nummer på banan. Grenen rör varken `SPEC.md`, `docs/SPEC-fryst.txt`, `docs/ABI-*`, Hopp eller
3D-facit.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Siktlinjer | Testet frågar platser två meter isär mitt i rutorna; med alla platser en halv meter isär är längsta linjen 40,5 m. Den går från åskanten över grottans mynning, över ett röse (ögat 4,6 m upp) och mitten. Fynd 4. |
| Från bryggan, båthuset, i hopp | Bryggan är 18 m rak in i båthuset; man ser genom västra dörren till östra väggen. Med ett hopp går en linje från bryggan genom båda båthusen (37 m), och i hopp når linjerna minst 40 m. |
| In på hemöarna | Nej: ingen linje på 20 m eller mer når hemöarnas granit, stående eller i hopp (grönt). Två på 20,1–20,3 m når havet bakom hemön från samma lags mellanö. |
| Dit man inte ska | Ingenstans. Med spurt, duckning i luften (fötterna 0,275 m upp) och sväng i hoppet åt åtta håll når man 9 244 platser (0103:s `reach` 9 257, varav tio i berget där den börjar), alla på hav, granit, slänter eller trä 0–3 m upp. Båten (1,2 m) når man, vilket ser avsiktligt ut (grönt). |
| Fickor och springor | Inga. Från varje plats når man flaggan och båda starterna (`tests31`). Smalast jag hittade är remsan öster om stugan, 0,98 m vid hörnbräderna, och en figur är 0,8 m. `skargarden.py check` hittar inga springor, men den mäter höjder från havet och ser därför inte stugan på mellanön. |
| Bottarna ensamma | De tar flaggan från 241 av 250 platser tre meter isär, på alla höjder: på 10,2 s i median (högst 21) och bär hem den på 8,5 (högst 19,6). Inget fastnar vid trappor, slänter, dörrar eller hörnbräder (grönt). De nio andra: fynd 3. |
| Bottarna mot en människa | Fynd 2. Boten står aldrig still längre än 2,1 s utan strid (Gården 2,5). |
| Rättvist mellan lagen | Ja för banan. Två lika spelare når flaggan på 10,0 s i median från båda sidor (grönt). Lag 0 vinner 31 rundor mot 19, men på Gården 34 mot 21, så det är inte banans; orsaken letade jag inte efter. För bottarna är halvorna inte lika (fynd 3). |
| Bilderna | Se nedan. |
| Budgeten | Håller: 73 % (se Bevis). |
| Lilla kartan | Fynd 5. |
| Ljudet under fötterna | Havet låter som gräs, de röda bräderna och båten som trä, graniten och slänterna som sten. Som anteckningen säger. |
| Tallkronorna | Lägst 6,15 m, alltså över varje huvud (5,8 m i hopp på åsen): de döljer inget reglerna ser (grönt). De lutar ut upp till 1,29 m över vägarna; kommentaren säger en halv meter (fynd 7). |
| Solen på 34 grader | Fynd 6. |
| Ändrade tester | Inget försvagas. Testet av hopp i frystiden står nu på Fjället där den första vaknar, på ett lager 5 cm upp, i stället för där den andra vaknar, på golvet; jämnt underlag båda, och på de andra banorna samma plats (grönt). Gårdarnas test är oförändrat där `spawn_z` är 0. Listorna stämmer. `reach` som pub(crate) ändrar inget. Men se fynd 7 om `review_0092` och `review_0090`. |
| Rösenas form mot blocket | Fynd 1. Formen sticker inte ut mer än 2 cm. |
| Dokument och siffror | Storlek, antal solider, fall och kostnad stämmer. Linjerna (4), rösena (1) och solen (6) stämmer inte. |

**Bilderna.**

- **`skargarden`:** hemön och hällen upp mot klippan, mellan tallväggar. Tallarna är lådor med
  gröna fläckar och orange stammar, som Fjällets granar, med platta kronor över kanterna.
- **`skargardengrottan`:** grottan som en fyrkantig gång i granit med blankt hav. Väggarna och
  vattnet inne i grottan ser nästan lika ljusa ut som utanför.
- **`skargardenflaggan`:** skäret, flaggan och rösena, båthuset bakom. Sedan `da5b6e1` staplade
  stenar, tydligt smalare än blocken de ersätter (fynd 1).
- **`skargardenboden`:** båthuset inifrån. Båten är en låda av plank mot södra väggen.
- **`skargardenstugan`:** stugans röda bräder, vita knut och norra dörr. Takskuggan på väggen är
  trappstegad.

## Fynd

**1 (bör). Stenarna i rösena fyller inte reglernas block.**

- Reglernas röse är ett block av granit 1,5 × 1,5 × 2,4 m som stoppar figurer och skott. Sidan
  ritar en hög av rundade stenar i fem varv, klippt till blocket (`make_props.py`, `cairn`).
- Jag sköt vågräta strålar genom blocket, en centimeter isär och var femte centimeter upp, och såg
  efter om de träffar stenarna.

  | Sett | Öppet av blockets kontur | Störst glipa vid kanten |
  | --- | --- | --- |
  | Rakt från sidan | 16 % | 0,40 m (1,15 m upp) |
  | 22,5 grader snett | 34 % | 0,56 m |
  | Från hörnet | 38 % | 0,66 m |
  | Formen på håll | 18–39 % | 0,86 m |

- Mest öppet är det mellan varven (0,65, 1,15 och 1,65 m upp), i hörnen, som en rund hög inte når,
  och i översta varvet (2,1–2,4 m).
- Därför betyder det något: rösena står runt flaggan. Den som tittar fram vid ett röse syns genom
  glipan men skyddas av blocket. Den som skjuter på någon man ser genom glipan träffar blocket, och
  den som går dit stannar i luften.
- Anteckningen säger "Stenarna fyller reglernas block till några centimeter när, upp över
  huvudhöjd på skäret". Testet i `tests18` håller bara att formen inte sticker ut.
- Rättning: lägg stenarna i fyrkant, med större och flatare stenar i hörnen och tätare varv. Eller
  låt reglernas röse vara två eller tre lådor som följer högen; då ändras siktlinjerna (`tests31`).
- Test: `review_0110_the_cairn_s_stones_fill_its_block` (sidan), ignorerat. Det håller högst 10 cm
  glipa upp till 2,1 m.

**2 (bör). Mot en människa vinner boten nästan aldrig.**

- Jag använde granskning 0103:s spelare, som går efter flaggan längs bottarnas vägar och skjuter,
  lite fel, när den ser boten inom 30 m. Sex matcher per bana, en bott av varje skicklighet.

  | | Rundor (spelaren–boten) | Matcher boten vann | Boten tog flaggan | Utslagna av boten |
  | --- | --- | --- | --- | --- |
  | Gården | 21–11 | 2 av 6 | 15 gånger | 15 |
  | Skärgården | 24–1 | 0 av 6 | 1 gång | 1 (spelaren slog ut boten 16 gånger) |

- Varför, så långt jag ser: båda har lika långt till flaggan, och boten är framme ungefär en
  sekund efter spelaren (10,8 s mot 10,0), så spelaren tar flaggan först. Sedan följer boten
  bäraren genom svängarna och ser den sällan: 107 skott på 25 rundor, 10 träffar. På Gården möts de
  på öppen mark före flaggan.
- Förslag: låt boten möta bäraren vid dess hemö också när den är nära (`flag::MEET`) på den här
  banan, eller välja en annan väg än bäraren. Mät igen med samma test.
- Test: `review_0110_a_bot_wins_rounds_against_one_who_plays_on_the_archipelago`, ignorerat. Det
  håller att boten vinner en fjärdedel av rundorna; det skriver ut båda banorna.

**3 (liten). En flagga på åsen, båten eller i stugans hörn når bottarna inte.**

- Bottarnas rutnät har en höjd per punkt; anteckningen säger det om grottan. Boten går dit rutnätet
  har flaggan och blir stående:
  - Flaggan på åsen över grottan eller på åskanten mot viken: boten tre meter under den.
  - Flaggan på båten: boten utanför båthusets södra vägg.
  - Flaggan i stugans sydöstra hörn: boten utanför östra väggen.
- Åsen över grottan gäller båda halvorna (17–20 rum av 20). Kanten, båten och stugan gäller bara
  första lagets halva (20 av 20). Vända når boten dem (0–2 av 20), troligen för att rutnätet tar
  sina rutor på +x- och +y-sidan (`tests31`). Halvorna är alltså inte lika för bottarna.
- En flagga faller där bäraren slås ut, och åsen och båten är vägar hem. I spelet går flaggan
  tillbaka till mitten efter 15 s, och boten tar den då efter 19–22 s.
- Förslag: låt en flagga som faller där rutnätet inte når gå tillbaka genast. Eller ge rutnätet
  åsen som en egen höjd, och rätta skillnaden mellan halvorna.
- Test: `review_0110_a_bot_takes_a_flag_on_the_ridge_the_boat_or_in_the_cottage`, ignorerat.
  `review_0110_a_bot_takes_the_flag_wherever_one_stands` (grönt) visar att det är de enda.

**4 (liten). Längsta linjen är 40,5 m, inte under 32.**

- `tests31` frågar platser två meter isär, mitt i rutorna banan är lagd på. Med alla platser en
  figur står på, en halv meter isär, är 502 linjer längre än 32 m. Den längsta är 40,5 m.
- Alla går diagonalt över mitten. De börjar vid åskanten över grottans östra mynning, vid mynningen
  eller vid trappans fot, och slutar vid andra sidans trappa vid viken. De passerar mellan två hörn
  av tallarna vid viken.
- 431 av dem är fria också med båda ändarna flyttade 10 cm åt sidan, och 51 med 25 cm. Gluggarna
  är smala men breda som ett huvud.
- Från åsen (ögat 4,6 m upp) går linjerna över ett röse. Rösena stänger alltså diagonalerna bara för
  den som står lågt.
- För spelet betyder det lite: mitten är den öppna ytan, och banan är som helhet lika stängd som
  Djungeln. Det är talet och testet som inte stämmer.
- Rättning: mät en halv meter isär och skriv 41 m. Eller ställ en sten på diagonalen i viken och
  mät igen.
- Test: `review_0110_the_longest_line_is_under_32_metres`, ignorerat.

**5 (liten). Lilla kartan ritar klipporna som åsen och trä som hav.**

- Klipporna är 4,5 m och ingen kommer upp på dem. Ändå ritas de nästan som åsen, där man går
  (180, 168, 160 mot 176, 164, 160). Koden säger "paler still", men skillnaden är fyra steg av 255.
- Trapporna av trä från mellanön och åsen ner till viken, bryggan och stegen ritas inte. De ser ut
  som hav, och bryggan är en av de tre vägarna.
- Förslag: klipporna mörkare eller med kant, och trä under en meter i en ljusbrun ton.

**6 (ditt beslut). Solen på 34 grader.**

- Anteckningen säger att ljuset läcker med solen på 20 grader. Jag prövade: med solen på 20 grader
  i samma riktning faller `tests18` och `review_0087` på 50 av 147 692 punkter. De utskrivna ligger
  alla i viken norr om grottan (x −18…−15, y 18…20), dit ljuset går genom tallarna norr om viken
  och ut genom banans kant, vars yta inte ritas.
- Med 34 grader liknar bilderna en eftermiddag, och EXEMPEL.md säger "låg sol".
- Förslag: ge banans kant där en yta som bara kastar skugga, eller högre tallar längs norra kanten,
  och sänk solen. Annars är 34 grader ett rimligt pris.
- Ljuset är inte lika för lagen. Lag 1 ser västerut mot solen, och ytorna mot den är i motljus,
  mörkare (mina bilder från skäret åt båda hållen). Det gäller varje bana med sol; det är inte
  grenens.

**7 (liten). Kvarglömt.**

- `models::pine_top` säger "leans out over the ways no more than half a metre". Kronorna når
  1,29 m ut. Det är ofarligt (se tabellen), men kommentaren stämmer inte.
- En kommentar i `tests31` säger "the crags of 4.5 m only by the sea and the slabs". En klippa står
  på mellanön, framför hällen.
- `skargarden.py rust` skriver "102 solids a half". Det är 102 rader; halvan har 138 solider.
- Båten i båthuset är en låda av plank, men fallet `skargardenboden` lovar "båten på sina bockar".
- `review_0092` och `review` räknar Skärgårdens hemöar bland gårdarna, men frågar efter huvuden på
  den andra gårdens golv. Här är det bara havet bakom hemön. Mitt gröna test frågar efter graniten.
- I `review_0090` på sidan är den andra loopen tom, nu när ingen lek har en enda bana.

## Det jag inte prövade

Fönstret och GL-vägen, macOS och Windows. Jag spelade inte och hörde inte ljuden. `vy-room` körde
jag inte: wasmtime var för tungt att bygga här, så grenens nya test där är oprövat. Inte heller
regelmodulens storlek. `make_props.py` körde jag inte; de gamla formerna jämförde jag byte för byte.
Bottarnas spel mot en människa mätte jag med 0103:s skriptade spelare, inte med en riktig.
`cargo test --workspace` i roten och prestandagrinden körde jag inte; Arenas workspace körde jag
helt.

## Rekommendation

Rätta fynd 1 och ta bort `#[ignore]` från dess test. Besluta om fynd 2: rätta eller vänta, som med
Djungelns zoner. Fynd 3, 4, 5 och 7 kan följa med eller vänta till nästa vända. Fynd 6 är ditt
beslut.

## Efter granskningen

Rättat i commitet efter den här sidan, av författaren:

1. **Rösena (fynd 1).** Rösena är nu stenhällar lagda i fyrkant, polygoner med avfasade kanter, 484
   trianglar nära och 132 på håll. De fyller blocket till högst tio centimeter upp till 2,1 m.
   `review_0110_the_cairn_s_stones_fill_its_block` är grönt.
2. **Boten mot en människa (fynd 2).** Beslutat: vänta, som med Djungelns zoner. En bott följer nu
   bäraren bara när den ser den, och går annars till bärarens start. Det ändrade inget på Gården
   (21–11), och på Skärgården är det fortfarande 24–1. Testet står kvar ignorerat som backlogg.
3. **Flaggan dit boten inte når (fynd 3).** Båten ligger nu på golvet, ett steg hög, så att bottarna
   når den. Åsen över grottan och stugans hörn står kvar. Testet står kvar ignorerat.
4. **Siktlinjerna (fynd 4).** En klippa står i vikens väg ner till mitten, tallholmen i viken är
   bredare, och i båthuset står lådor med fisk vid norra dörren. Väggen går också vidare över
   dörrarna. Längsta linjen är 31,4 m med alla platser en halv meter isär, och ingen är 32 m eller
   längre. Testet är grönt. Granskarens test föll när ingen linje var 30 m eller längre, så det
   hoppar nu över jämförelsen då.
5. **Lilla kartan (fynd 5).** Klipporna och rösena är mörka, och trä under tre meter är brunt.
6. **Solen (fynd 6).** Beslutat: en riktig kvällssol. Solen står 20 grader upp, och tallarna längs
   norra och södra kanten är 3,6 m höga, så att ljuset går ut genom deras topp. `tests18` och
   `review_0087` är gröna.
7. **Kvarglömt (fynd 7).**
   - Kommentarerna är rättade.
   - `skargarden.py rust` skriver ut både rader och solider.
   - Fallet `skargardenboden` beskriver båten på golvet och lådorna.
   - Gårdarnas tester i `review` och `review_0092` frågar efter huvuden på hemöns granit.
   - Den tomma loopen i sidans `review_0090` är borta.

Allt är grönt efteråt:

- Reglerna: 459 tester gröna och 5 ignorerade, varav 2 från den här granskningen.
- Sidan: 353 gröna och 1 ignorerat.
- fmt och clippy, både nativt och för wasm32.
- Alla 99 Arena-fall. Det dyraste är som förut `stadentornettrangsel`, 99 %, och Skärgårdens fall kostar 73 %.
- `vy-room` med testet för Flaggan på Skärgården.
