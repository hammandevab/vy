# Grenen fjallet – Arena 30: Fjället, ett fjäll i snö med granskog, pist, tunnel och skidor för Sist kvar

Granskad: `87ff52a..7cedc85`, en commit ovanpå Djungeln (granskning 0107). Jag skrev inte koden och
har inte ändrat i den. Mina tester ligger i `modules/arena/rules/src/review_0108.rs` (elva) och
`modules/arena/src/review_0108.rs` (ett); en rad i varje `lib.rs` tar in dem. Åtta är gröna och
fyra ignorerade: de visar fynd 1 (två tester), 2 och 3.

**Dom.** Slå ihop när fynd 1 är rättat. Det ägaren bad om håller: banan är en labyrint av stigar
genom tät granskog, med pisten som en öppen huvudgata rakt igenom, och den är inte för stängd.
1,15 % av paren av platser 30 m isär ser varandra, mot 5,5 % på Staden; 71 % av de långa linjerna
går längs pisten. Tunneln, gården, gångbron (på och under), backarna, trapporna och alla hus nås,
bottarna spelar banan till slut lika fort som Staden, skidorna fungerar och cyklarna på Staden är
som förut. Tornfallen på Staden kostar det de gjorde (+0,2 %). Modulens tester, fmt, clippy och
Arenas konformansfall är gröna. Men:

- **Bör:** från tornets utsikt på platån klättrar man upp på bröstvärnet och hoppar ner på
  granskogen, sex meter över platån. Därifrån går man över 500 m² skog och ut på hotellets tak,
  dit ingen bott kommer och där sidan ritar grantoppar som reglerna inte vet om (fynd 1).
- **Liten:** man ser genom tunneln på snedden, från byn upp till 66 m in i gårdens hörn;
  anteckningen säger att ingen gör det (2). Vid ett par skidor säger tangenten "cykla" (3).
  Kvarglömt (5).
- **Ditt beslut:** den sista ringen, sex meter, hamnar helt i skogen i 3 % av spelen som varar
  så länge (4).

**Vad ändrades.** Bana 6 Fjället (`fjallet::FJALLET`, 120 × 120 m, 761 solider) för Sist kvar, i tur
med Staden match för match. Tre steg: dalen, platån 3,5 m upp och toppen 7 m upp. Allt är granskog
(`look::FIRS`, 6 m, inget skott går igenom) utom där `tools/fjallet.py` hugger stigar och gläntor,
en ruta var sjätte meter. Pisten är 12 m bred från toppen till dalen, med snövallar och en gångbro.
Tunneln svänger under platån till en nedsänkt gård med en trappa upp. Där finns stugor, värdshus,
hotell, torn, skiduthyrning, fjällstugor och linbanan. Tio par skidor där Staden har cyklar:
`weapons::SKIS` är cykelns färger 6 och 7, på banor med `SNOW_THEME`. Sidan ritar skidor, stavar,
en åkare som stakar och händerna med stavarna i första person. Nya utseenden och bilder, tema 10,
grantoppar längs skogens kanter. `Three::look_mask` gör att sidan inte letar igenom en banas
solider efter utseenden den inte har. Trådens version är 28. Sju nya fall.

**Spec-id som berörs.** Inga ändras. SPEC-4.1.4: `arena.wasm` är 7 224 720 byte (basen 7 123 274,
taket 7 400 000), regelmodulen 1 077 268. SPEC-12.2.4: dyraste fallet är som förut
`stadentornettrangsel`, 99 %. Fjällets sju fall kostar 81–82 %.

**Risk.** Fynd 1 är det en spelare hittar: tornet är en stege upp på skogen, och skogen är en
skyttepall över hela platån. Utan tornet når man inget annat där uppe (prövat). Storleken:
175 280 byte kvar under taket. Fjället tog 101 446; en bana till av det slaget får plats, två inte.

**Bevis.**

- **Tester:** reglerna har 443 gröna och 6 ignorerade med mina (435 och 3 utan). Mina tre
  ignorerade faller med `--ignored`. Sidan har 350 gröna och 2 ignorerade med mitt (350 och 1 utan).
  fmt är rent, och clippy med testerna är rent.
- **Konformans:** `tools/arena_cases.py` skriver samma `cases.toml` och manifest. Alla 94
  Arena-fall är ok: `staden` 0,042 %, `stadentornet` 0,020, `stadencyklar` 0,042, `egetrum` 0,065
  och `nekad` 0,007, resten 0,000.
- **Kostnad mot basen:** jag byggde basens `arena.wasm` och körde samma fall.
  - `stadentornet`: 6 082 526 bränsle före, 6 095 167 nu (76 %).
  - `stadentornettrangsel`: 7 892 262 före, 7 907 632 nu (99 %).
  - `staden`: 5 450 079 före, 5 465 439 nu.
  - Fjällets fall: 6,50–6,55 miljoner (81–82 %), rastret 57–85 %.
- **Servern:** `vy-room` körde jag inte (se sist). I stället: att hämta ikapp tio sekunder i ett
  rum med bottar kostar på Fjället 0,46 gånger så mycket tid som på Staden, femton rum var.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen ny import, och tråden säger bara ett nytt
nummer på banan. Grenen rör varken `SPEC.md`, `docs/SPEC-fryst.txt`, `docs/ABI-*`, Hopp eller
3D-facit.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Labyrint, öppna ytor som komplement | Ja. Samma mått som `tests30`: Fjället 1,15 %, Staden 5,53, Varvet 7,18, Fabriken 0,04, Djungeln 0,00. Utanför pisten 0,29 %; de längsta linjerna där är tvärgator över pisten (72 m över platån, 71 m genom bron). Skogen tar 35 % av rutorna, stigarna är sex meter breda (grönt). |
| Pisten som huvudgatan | Ja. 12 m bred och rak; man ser 114 m från dalens södra kant till toppen (Stadens längsta linje 124 m). 3 698 av 5 202 linjer på 30 m eller mer går längs den. Vallarna står i mitten och lämnar fyra meter fritt på var sida (grönt). |
| För stängd? | Nej, att döma av bottarna: sex spel var tar 73–140 s på Fjället och 68–130 s på Staden. 3–6 har vapen efter en minut (Staden 2–5). 4–5 bottar är uppe på platån eller toppen samtidigt (grönt). |
| Vägar | En figur som går, duckar och klättrar når tunnelns tre delar, gården och dess trappa, gångbrons däck och vägen under den, båda backarna och trappan till platån, alla tre vägar till toppen, de tre stugorna, starthuset, båda stationerna, uthyrningen, hotellets övervåning och tornets utsikt. Den når också alla 337 platser i bottarnas vägar (grönt). Men också skogen: fynd 1. |
| Tunneln | Den svänger två gånger, men inte nog: fynd 2. |
| Bottarna till slut (`tests7`) | `tests7` är grönt för båda banorna, tre spel var. Mina sex var slutar alla med en kvar; alla slogs ut med vapen, ingen av ringen. Bottarna tar inga skidor, som anteckningen säger. |
| Skidor i reglerna | `SKIS = 6` av `BIKE_PAINTS = 8`. Fjällets tio par får färg 6 och 7 om vartannat, Stadens åtta cyklar 0–5, 0, 1 som förut (grönt). På skidor åker man 8 m/s, uppför pistens backe och gångbrons trappa lika fort (som en cykel). |
| Skidor på sidan | Panelen säger "åker" och "Skidor" (grönt i mitt test), och flödet säger "Skidor" (`weapon_name_on`). Liggande skidor har stavarna över sig och glider platt. Men tangenten vid ett par: fynd 3. |
| Cyklarna på Staden | Oförändrade: `stadencykel`, `cykelrullar` och `stadencyklister` 0,000 %, `stadencyklar` 0,042 % som på basen. |
| Tornfallen och `look_mask` | Tillbaka där de var, +0,2 % (se Bevis). Grenen utan masken byggde jag inte; anteckningen säger 84 och 105 %. |
| Grantopparna mot reglerna | På marken bredvid skogen döljer de inget. 558 av 115 026 linjer på 10 m eller mer (0,5 %) går lägre än 3,1 m över en skog, där sidan kan rita en topp som reglerna inte har. Nästan alla går från tornets utsikt eller toppen (grönt). |
| Bilderna | Se nedan. |

**De sju bilderna.**

- **Granskogen** ser ut som väggar av snötyngda granar, med koner ovanpå. Den är tydligt
  ogenomtränglig, vilket är meningen.
- **`fjallet`:** pisten under gångbron, med vallar uppåt och en figur långt bort. Bilden visar det
  den lovar.
- **`fjalletlinbanan`:** stolpen, en gondol och vajern bakom en snövall. Uppe till höger syns en
  solbelyst skogsvägg som en blek, platt yta.
- **`fjallettoppen`:** visar toppens del av pisten och dimman. Platån och dalen ligger under kanten
  och syns inte, fast fallets text lovar "hela pisten".
- **`fjallettunneln`:** mynningen i klippan och väggen i första svängen.
- **`fjalletskidor`:** stavarnas grepp är så nära ögat att de ser ut som svarta plattor.
- **`fjalletskidakare` och `fjalletuthyrning`:** åkarna och de liggande skidorna ser ut som de ska.

## Fynd

**1 (bör). Från tornets utsikt hoppar man ner på granskogen och går på den.**

- Tornet står på platån vägg i vägg med skogen på sin östra sida, och skogen står två meter från
  dess södra.
- Bröstvärnet på utsikten är 1,1 m högt, och man klättrar upp på det med ett hopp. Utsikten
  ligger 12,5 m upp och skogens topp 9,5 m upp.
- Med reglernas egna steg:
  - Den som springer österut och hoppar en gång står på skogen efter en sekund. Sedan går den
    söderut på skogen.
  - Från bröstvärnet tar ett hopp i spurt en 5,8 m ut. Västerut når det precis skogen sex meter
    bort, söderut skogen två meter bort.
  - Genom fönstret på andra våningen, lika högt som skogen, kommer man inte ut (0 av 48 försök).
- Den som går, duckar och klättrar når därifrån 500 m² av platåns skog, hotellets tak (9,5 m) och
  uthyrningens tak (6,25 m). Utan något över 13 m (bröstvärnet och räcket vid trappan på utsikten)
  når den inget av det: tornet är den enda vägen upp.
- Därför betyder det något:
  - Därifrån ser man ner i platåns stigar och gläntor, sex meter upp.
  - Ingen bott kommer dit.
  - Sidan ritar grantoppar där uppe som reglerna inte har. Den som står där skjuter och blir
    skjuten genom toppar som sidan visar.
  - Banan på Staden har inget sådant: där når man inget tak (grönt).
- Rättning: låt tornet stå i en glänta där ingen skog står närmare bröstvärnet än sju meter.
  Eller gör bröstvärnet för högt att klättra över, bara på Fjället (`tower` delas med Staden).
  Eller ta bort tornet från Fjället.
- Test: `review_0108_nobody_stands_on_the_firs` och `review_0108_from_the_lookout_onto_the_firs`,
  ignorerade.

**2 (liten). Man ser genom tunneln på snedden.**

- Anteckningen och EXEMPEL.md: "Svängen gör att ingen ser rakt igenom". Tunnelns tre delar är fyra
  meter breda. Det lämnar en sned linje genom alla tre, från dalen sydost om mynningen in i den
  sista delen och gårdens västra hörn.
- 1 014 platser i dalen (en halv meter isär) ser in. De ligger från mynningen (10 m) ända bort
  till stugan söder om bygatan, genom dess dörr (66,6 m).
- För spelet: en smal glugg, men den som går ut ur gården syns från byn, och tvärtom.
- Rättning: ett block i den mellersta delen, eller en längre mellersta del så att den sista ligger
  längre västerut.
- Test: `review_0108_nobody_sees_through_the_tunnel`, ignorerat.

**3 (liten). Vid ett par skidor säger tangenten "cykla".**

- Panelen och flödet säger "Skidor", men raden som visar tangenten vid ett par säger fortfarande
  "E – cykla" (`Page::frame`, `bike_near(...).map(|_| "cykla")`). Det syns inte i något fall,
  eftersom inget fall står inom räckhåll.
- Rättning: "åk skidor" när paret är skidor (`d.spare >= weapons::SKIS`).
- Test: `review_0108_the_key_at_a_pair_of_skis` (sidan), ignorerat. Det håller också att panelen
  säger "åker" och "Skidor".

**4 (ditt beslut). Den sista ringen hamnar ibland helt i skogen.**

- Ringens plan väljer mitter utan att se på banan.
  - Av 2 000 planer har ringen på 15 m alltid plats att stå.
  - Ringen på 6 m (från 4:32 in i spelet) har ingen plats att stå i 60 fall och under 4 m² i 34
    till.
  - På Staden: aldrig.
- Då tar alla skada tills en är kvar, och den som hade mest hälsa vinner. Bottarnas spel är slut
  efter 73–140 s, långt innan; människor kan hålla på längre.
- Förslag: låt planen dra mitten till närmaste plats i bottarnas vägar. Det ändrar ringarna på
  Staden också.
- Test: `review_0108_where_the_ring_ends`, grönt, skriver ut talen.

**5 (liten). Kvarglömt.**

- EXEMPEL.md, avsnittet om Sist kvar: "Fjället (Arena 30, se nedan …)". Fjällets stycke står
  ovanför.
- `tools/fjallet.py`: överst står klippan "at y = 5" och toppen "x 5 and over". Planen och
  `fjallet.rs` säger 6.
- Anteckningen:
  - `arena.wasm` är 7 224 570 byte; mitt bygge ger 7 224 720.
  - Staden har 5,4 %; samma test ger 5,53.
  - De sju fallen kostar 78–82 %; jag får 81–82.
- `vy-room` prövar inte Fjället. Efter granskning 0107 fick Djungeln ett eget test som jämför
  modulen med reglerna, och Sist kvar prövas där bara på Staden. Ett för Fjället vore billigt.

## Det jag inte prövade

Fönstret och GL-vägen, macOS och Windows. Jag spelade inte och hörde inte ljuden. `vy-room` körde
jag inte: wasmtime var för tungt att bygga på den här maskinen. I stället mätte jag tiden att
hämta ikapp, utan bränsle. Grenen utan `look_mask` byggde jag inte, bara basen. Siktlinjerna
mätte jag stående, inte duckande eller i hopp. `cargo test --workspace` i roten och
prestandagrinden körde jag inte; modulens `cargo test --workspace` körde jag helt.

## Rekommendation

Rätta fynd 1 och ta bort `#[ignore]` från dess två tester. Prova då också hopp i spurt från det
som är högst kvar. Fynd 2, 3 och 5 kan följa med eller vänta till nästa vända. Fynd 4 är ditt
beslut.

## Efter granskningen

Rättat av den som skrev koden, i en commit efter den här sidan:

- **Fynd 1.** Tornets utsikt på Fjället har ett räcke mellan pelarna, en meter över bröstvärnet
  (glappet på en meter mellan dem är för lågt för en figur, ens duckad). Ögat ser ut under
  det. Staden har kvar tornet som det var. Granskarens två tester för fyndet är gröna utan
  `#[ignore]`.
- **Fynd 2.** Tunnelns mynning ligger nu tolv meter öster om dess sista del (x −23…−19 i stället för
  −29…−25), så ingen linje går genom alla tre delarna. Bottarnas vägar har tre platser i svängen.
  `review_0108_nobody_sees_through_the_tunnel` är grönt utan `#[ignore]`; i
  `review_0108_where_a_figure_gets_on_the_mountain` står mynningen på sin nya plats.
- **Fynd 3.** Vid ett par skidor säger tangenten "åk skidor". Testet är grönt utan `#[ignore]`.
- **Fynd 4.** Beslut: rättat. Där den sista ringen inte har någon plats att stå på flyttas dess
  mitt till närmaste av bottarnas platser som håller den inne i ringen före. Finns ingen sådan
  flyttas ringen före också (`Storm::with_room`). Av 2 000 planer flyttas 38 på Fjället och ingen
  på Staden, och ingen sista ring saknar plats (`tests30::the_last_ring_falls_where_there_is_room_to_stand`).
  Planen går över tråden som förut, så sidan behöver inget nytt.
- **Fynd 5.** Rättat:
  - "se ovan" i EXEMPEL.md.
  - "y = 6" och "x 6" överst i `tools/fjallet.py`.
  - Anteckningens tal, mätta på nytt: 7 224 886 byte, Staden 5,5 %, fallen 81–83 %.
  - Ett test i `vy-room` för Fjället.
- **Bilderna.** `fjallettoppen` står nu vid backen ner från toppen och visar pisten ner mot platån
  och dalen. I `fjalletskidor` sitter greppen lägre och längre bort.
