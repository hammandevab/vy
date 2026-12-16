# Grenen djungeln – Arena 29: Djungeln, en djungel med stigar och gläntor för Zoner

Granskad: `6cdd3e4..a8dd520`, en commit ovanpå Fabriken (granskning 0106). Jag skrev inte koden och
har inte ändrat i den. Mina tester ligger i `modules/arena/rules/src/review_0107.rs` (arton) och
`modules/arena/src/review_0107.rs` (tre); en rad i varje `lib.rs` tar in dem. Sjutton är gröna och
fyra ignorerade: de visar fynd 1, 2, 3 och 5. Fynd 4 visas av ett test som redan finns och är rött
på grenen.

**Dom.** Slå inte ihop än; rätta fynd 1–4 först. Det ägaren bad om håller i stort: banan är stor
(96 × 80 m), byggd av djungel, sandsten, trä och vatten utan tegel och containrar, och den är en
labyrint av stigar med gläntor emellan. Det finns ingen stor öppen yta att skjuta över: den största
gläntan, mitten, har 275 m² där man står och ingen linje över 22 m inom sig, den längsta
siktlinjen på hela banan är 34 m, och ingen linje på 20 m når in i ett läger. Templets avsatser,
bäcken, spången, ramtiden och bränslet håller. Men som bana för Zoner:

- **Bör:** stigen från templet österut slutar en meter före ravinen. Zon A nås därför av anfallarna
  bara genom försvararnas ficka, och banans norra del leder inte till någon zon (fynd 1).
- **Bör:** bottarna tar nästan aldrig en zon på Djungeln: i 3 rundor av 360, mot 52 på Varvet.
  Zonspelet blir att slå ut varandra (fynd 2).
- **Bör:** två av tre hyddor och båda gångarna går inte att gå till. Bakväggen på hyddan vid
  trappan står tvärs över gången (fynd 3).
- **Bör:** CI är röd: ett befintligt test på sidan faller på den nya texten i EXEMPEL.md (fynd 4).
- **Liten:** längsta siktlinjen är 34 m, inte 30,6 (5); bäcken slutar tvärt vid mittlinjen (7);
  kvarglömt (8). **Ditt beslut:** zonerna har lite skydd, och försvararna är där 15 s före
  anfallarna (6).

**Vad ändrades.** Bana 5 Djungeln (`maps::JUNGLE_MAP`, 96 × 80 m, 204 solider, 102 per halva) för
Zoner. Den turas om med Varvet match för match, och ett rum utan vald bana öppnar på den ena eller
den andra efter sitt frö (40 frön: Varvet 23, Djungeln 17). Planlösningen skrivs i
`tools/djungeln.py`, och dess `rust` ger exakt raderna i `maps.rs`. Nya utseenden: `look::JUNGLE`
(sex meter, stoppar alla skott, går inte sönder) och `look::WATER` (fem centimeter). Tre nya
bilder, tema 9 (ljus och dis), trädkronor över djungelns kanter (`models::canopy`), en horisont med
höga lövträd, ljud och minikarta. Trådens version är 27, och CI-strängarna säger 27. Tre nya fall,
och alla Arena-fall om för versionen. `tests29` håller siktlinjerna och vägarna till zonerna.

**Spec-id som berörs.** Inga ändras. SPEC-4.1.4: `arena.wasm` är 7 122 690 byte (taket
7 400 000), regelmodulen 966 955. SPEC-12.2.4: dyraste bilden är som förut
`stadentornettrangsel`, 99 %. Djungelns tre fall kostar 72–74 %.

**Risk.** Med fynd 4 är CI röd. Fynd 1 och 2 är det spelaren märker: anfallarna har en väg till
zon A, rakt genom försvararnas ficka, och som anfallare vinner bottarna nästan bara genom att slå ut
alla. Fynd 3: byn ser ut att ha tre hyddor att slåss i, men man kommer upp i en. Banan använder 102
av 240 möjliga solider per halva, så det finns plats för rättningarna och för mer.

**Bevis.**

- **Tester:** reglerna har 430 gröna och 6 ignorerade med mina (416 och 2 utan). Mina fyra
  ignorerade faller med `--ignored`. Sidan har 348 gröna, 1 röd (fynd 4) och 1 ignorerad med mina
  tre. fmt är rent, och clippy med testerna är rent.
- **`vy-room`:** 47 av 47 gröna, bland dem `the_workflows_expect_the_wire_s_version`. Anropen i
  testerna som jämför modulen med reglerna kostar högst 7,2–9,7 miljoner bränsle (de håller 10); på
  Djungeln 9,56 (fynd 8). När en sida hämtar ikapp, åtta rum i Zoner per bana med ett tillfälligt
  test som är borttaget: Djungeln 448,0 miljoner, dyraste anropet 72,3; Varvet 451,0 och 76,6
  (taket 80). Bottarnas rutnät tar 0,36 ms på Djungeln mot Varvets 0,39.
- **Konformans:** `tools/arena_cases.py` skriver samma `cases.toml` och manifest. Alla 87
  Arena-fall är ok: `staden` 0,042 %, `stadentornet` 0,020, `stadencyklar` 0,042, `egetrum` 0,065
  och `nekad` 0,005, resten 0,000. (`egetrum`s guldbild visar bara Kanalen i Utslagnings lista, där
  sidan sedan Arena 28 också visar Fabriken; inte den här grenen.) Jag ritade sju egna platser
  utanför trädet: mitten, bäcken med spången, ravinen, försvararnas ficka, byn från flodens stig,
  mittens norra utgång och templet från stigen österut. Alla kostar 72 %, rastret 46–81 %.
  Djungeln byggs på 51 bilder, Varvet på 56.
- **Motorn utan tick** (grönt): åtta rum i Zoner på Djungeln, fyra minuter vart, med människor som
  flyttades 1 041 gånger till trappan, hyddorna, gången, templets topp, bäcken, spången och
  zonerna; 29 rundor, 3 vunna med en zon. `advance` och `advance_by_ticks` ger samma rum fält för
  fält.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen ny import, och tråden säger bara ett nytt
nummer på banan. Grenen rör varken `SPEC.md`, `docs/SPEC-fryst.txt`, `docs/ABI-*`, Hopp eller
3D-facit.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Stor, inte tegel och containrar, djungel | Ja: 96 × 80 m som Varvet och Fabriken, av djungel, sandsten, trä, halm, klippa och vatten (grönt). |
| En stor öppen yta att skjuta över | Nej. Störst är mitten (275 m², längsta linjen inom den 22 m), floden (272 m², 23 m), byarna (221 m², 20 m) och templens gårdar (202 m², 19 m). Längsta siktlinjen 34,3 m, mätt öga mot öga mellan alla platser man når; ingen på 20 m in i ett läger (grönt). Talet: fynd 5. |
| Stråk och flaskhalsar | Från varje läger tre stigar: till byn, till templet och till fickan. In i mitten sex vägar, in till varje zons gård tre öppningar: från försvararnas läger, från deras ficka och från floden eller ravinen. Men templets tredje är en återvändsgränd: fynd 1. Inga andra återvändsgränder (grönt). |
| Anfallarnas vägar till zonerna | Till B söderifrån 98 m (19,6 s med kniv) eller genom försvararnas ficka 105 m. Till A bara genom fickan, 106 m (21,2 s). På Varvet 77 m (15,5 s) till båda. Fynd 1. |
| Försvararnas rotation | A till B 56 m (11,2 s) genom lägret, 64 m genom fickan. Försvararna når A på 5,0 s och B på 5,6 s (Varvet 6,8 och 5,8). Fynd 6. |
| Skydd i zonerna | Bröst-högt från mynningen av försvararnas lägerstig ses 83 % av A och 77 % av B, från flodens stig 86 % av B, från templets topp 86 % av A. Bara 4 av 329 platser i zonerna syns från ingen mynning. Fynd 6. |
| Startplatsernas säkerhet | Ingen linje på 20 m eller mer in i ett läger, och `review_0092`s test att lägren inte syns från höjder man klättrar till gäller nu också Djungeln (grönt). Anfallarna har 95 m (19 s) till försvararnas läger. |
| Hyddor och avsatser | Templet: man springer och hoppar upp till översta avsatsen, 3,6 m, på 2,2 s (grönt). Hyddorna: fynd 3. Bottarna går inte upp på någotdera, som anteckningen säger. Utom templet, trappan och hyddan vid den når man inget högre än 1,2 m; ingen kommer upp på djungeln, de höga klipporna, murarna eller taken (grönt). |
| Fastna, springor, svävande | `djungeln.py check` och mitt eget sök hittar inga springor och ingen plats man kommer in i men inte ut ur. Gången in i den andra hyddan är 0,8 m vid sidoväggen, lika bred som en figur, men den går. Gångarna har inga stolpar men vilar på hyddorna. |
| Zonerna, 4 m | A ligger på gården vid de rasade murarna och på templets nedersta avsats (1,2 m, räknas); B mellan hyddorna, under dem och vid trappans fot. Avsats 2 och 3 och hyddornas golv är över 2 m och räknas inte. Att ta dem: fynd 2. |
| Bäcken | Fem centimeter. Man går i den lika fort som på torr mark (14,4 m på 3 s) och kliver upp på spången (0,30 m) utan hopp (grönt). Den låter som gräs, som anteckningen säger. Slutet: fynd 7. |
| Kronorna mot det reglerna ser | Kronorna och stammarna går ner till 5,5 m och lutar ut upp till 3,1 m över stigarna. Det högsta huvud som står är 5,4 m (på templets topp). Kronorna döljer alltså inget reglerna visar, och inget skott mellan två som står går genom en krona (grönt). Djungelns block är täta på sidan som i reglerna; ett rälsgevär går inte genom fyra meter av den (grönt). |
| Bottarnas rundor | Fyra mot fyra, sex rum om 20 min: 147 rundor. Anfallarna vann 55 (1 med en zon), försvararna 92 (5 på tid). Anfallarna kom in på försvararnas halva genom fickan 332 gånger, söderifrån 268, norrifrån aldrig (fynd 1). Båda lagen vinner (grönt), men zonerna: fynd 2. |
| Ramtid, storlek, bränsle | Se Bevis (grönt). |

## Fynd

**1 (bör). Templets stig österut är en återvändsgränd, och zon A har en väg in för anfallarna.**

- I planen går en stig från varje tempels gård österut till ravinen (`cut(-26, -29, -20, -25)` och
  `cut(-20, -29, -16, -22)`). Den slutar vid x −16, och ravinen börjar vid x −15. Emellan står en
  meter djungel (`.b(-160, -290, -150, -220, 120, JUNGLE)`), och ravinens andra del rör stigen bara
  i ett hörn. Ingen kommer igenom, på någon av halvorna.
- Följden på försvararnas halva: zon A har två vägar in, från försvararnas läger och från deras
  ficka. Anfallarna når A bara genom fickan, där försvararna också går mellan zonerna. Floden och
  ravinen norr om mitten leder inte till någon zon, bara tillbaka till mitten och anfallarnas by.
  Zon B har två vägar för anfallarna.
- `tests29` mäter att vägarna är lika långa, inte hur många de är, och `djungeln.py check` söker
  springor, inte vägar.
- Rättning: hugg upp metern, `cut(-16, -29, -15, -22)` i planen. Med den borta (prövat bara på
  bottarnas vägar) når anfallarna A norrifrån på 95 m, 18,9 s, kortare än genom fickan.
- Test: `review_0107_the_temple_trail_meets_the_ravine`, ignorerat. `review_0107_dead_ends`
  (grönt) visar att de två stigarna är de enda återvändsgränderna.

**2 (bör). Bottarna tar nästan aldrig en zon på Djungeln.**

- `sim::play` som `tests2` spelar den, 120 rundor, mellersta skickligheten, tre frön: anfallarna tog
  en zon i 52 rundor av 360 på Varvet och i 3 på Djungeln. De vann 38–48 av 120 på Djungeln och
  63–64 på Varvet, på Djungeln nästan alla genom att slå ut alla. I mina rum fyra mot fyra togs zon
  A en gång på 147 rundor och B aldrig.
- `tests2` håller anfallarna till 42–80 av 120 med fröet 7; Djungeln ger 46. Med fröet 207 ger den
  38, och testet skulle falla.
- Varför, troligen: fynd 1 (en väg till A) och fynd 6 (försvararna är vid zonen 15 s före, och
  zonerna är öppna gårdar).
- Rättning: rätta fynd 1 och mät igen. Räcker det inte: flytta försvararnas läger bakåt eller
  zonerna mot mitten, så att försvararnas försprång blir som på Varvet (ungefär 9 s), eller ge
  zonerna skydd (fynd 6).
- Test: `review_0107_the_zone_game_of_bots_against_varvet`, ignorerat. Det håller en tagen zon i
  var tjugonde runda och skriver ut alla skickligheter för båda banorna.

**3 (bör). Två av tre hyddor och båda gångarna går inte att gå till.**

- Trappan går upp till hyddan vid fickans stig. Gången därifrån till den andra hyddan börjar vid den
  första hyddans bakvägg, som står från golvet upp till taket tvärs över hela gångens bredd. Den som
  går mot gången blir stående vid väggen. Den andra och den tredje (västra) hyddan och gången mellan
  dem nås bara den vägen. Gående, duckande och klättrande når man hyddan vid trappan och inget annat
  där uppe, på båda halvorna.
- Ett hopp från trappans översta steg, norrut och sedan styrt österut i luften runt väggens hörn,
  landar på gången: 10 av 54 försök, alla från samma kant. Bottarna gör det aldrig.
- Anteckningen säger "en trappa och gångar mellan dem", EXEMPEL.md "Hyddornas golv, gångarna mellan
  dem och templets avsatser går att stå på", och fallet `djungelnbyn` visar gångarna.
- Rättning: en öppning i bakväggen där gången möter den, eller hyddan vänd så att väggen står mot
  söder. Gör samtidigt gången in i den andra hyddan bredare än 0,8 m.
- Test: `review_0107_every_hut_and_walkway_is_reached`, ignorerat.
  `review_0107_the_walkway_from_the_hut_by_the_stair` (grönt) skriver ut försöken.

**4 (bör). CI är röd: ett test på sidan faller på EXEMPEL.md.**

- `review_0103_the_page_says_ten_rounds_everywhere` läser de första 600 byte av Arenas avsnitt i
  EXEMPEL.md. Med grenens nya mening ("Utslagning och Zoner två var som turas om") hamnar byte 600
  mitt i ett "ö", och testet faller ("end byte index 600 is not a char boundary"). På basen låg
  gränsen mellan två tecken. `tools/test_modules.sh` faller, och därmed CI.
- Rättning: låt testet räkna tecken i stället för byte (`char_indices().nth(600)`), så faller det
  inte nästa gång texten ändras.
- Test: det som finns, rött på grenen.

**5 (liten). Längsta siktlinjen är 34,3 m, inte 30,6.**

- `tests29` mäter mellan punkter två meter isär. Med ändarna flyttade en kvarts meter åt gången:
  34,3 m från mittens norra kant snett genom svängarna i stigen till försvararnas ficka och över
  fickan till stigen därifrån mot B; 33,3 m från byn till floden; 32,5 m längs bäcken över
  mittlinjen. Testet håller
  32 m, anteckningen säger 30,6 och EXEMPEL.md 31.
- För spelet betyder fyra meter lite. Det är talet och testets gräns som inte stämmer.
- Rättning: höj gränsen i `tests29` till 35 m och skriv 34, eller ställ en buske i stigens sista
  sväng mot mitten.
- Test: `review_0107_the_longest_sightlines`, ignorerat (håller 32 m).

**6 (ditt beslut). Zonerna har lite skydd, och försvararna är där 15 s före anfallarna.**

- Försvararna når A på 5,0 s och B på 5,6 s, anfallarna på 21,2 och 19,6 s. På Varvet är det
  5,8–6,8 s mot 15,5.
- I zonerna står lite att gömma sig bakom: A har två rasade murar i kanten och templets fot, B
  stolparna och trappan. Från templets topp ses 86 % av A. Det kan vara meningen, gårdar är öppna,
  men ägaren bad om "öppna ytor som komplement", och här är zonerna de öppna ytorna. Med fynd 2 är
  det troligen en del av varför ingen tar en zon.
- Förslag: en eller två låga saker (ett stenblock, en fallen stock) i varje zon, och försvararnas
  läger några meter längre bak.
- Test: `review_0107_how_the_zones_are_covered` och `review_0107_the_ways_to_the_zones`, gröna,
  skriver ut talen.

**7 (liten). Bäcken slutar tvärt vid mittlinjen.**

- Bäcken (x −18…0, y 27…30) och dess vridna tvilling slutar båda vid x 0, mitt i den öppna ravinen
  på den andra halvan. Där syns en rak vattenkant på skogsmarken.
- Förslag: låt bäcken sluta i djungeln vid flodens kant, eller fortsätt den genom ravinen.

**8 (liten). Kvarglömt.**

- `vy-room`s test `the_module_and_the_rules_give_the_same_bytes_with_zones_on_the_shipyard` tar den
  sista banan för Zoner, nu Djungeln, men heter och beskrivs som Varvet. Varvet prövas fortfarande
  av testet före det.
- Anteckningen säger att kronorna står över sex meter. De går ner till 5,5 m. Ofarligt (se
  tabellen), men texten stämmer inte.
- EXEMPEL.md: "Försvararna når båda på en tredjedel av anfallarnas väg". Det är en fjärdedel
  (25–28 m mot 98–106).
- `tools/djungeln.py` har två kommentarer över bäcken; den första ("a rope bridge three metres up")
  är kvar från en annan plan.
- `tests29::places` räknar golv och gångar på hyddorna som man inte når (fynd 3) som platser.

## Det jag inte prövade

Fönstret och GL-vägen, macOS och Windows. Jag spelade inte och hörde inte ljuden. Bottarna prövade
jag inte med rättningen i fynd 1, bara deras vägar. Siktlinjerna mätte jag stående, inte duckande
eller i hopp; ett hopp på templets topp når 6,4 m, men toppen ligger mer än fyra meter från
djungelns kant. `cargo test --workspace` i roten och prestandagrinden körde jag inte; `vy-room`
körde jag helt. Jag ritade sju bilder utanför trädet och lämnar inga i det. Utanför grenen: på
Varvet som på Djungeln står försvarande bottar ibland och hoppar i sitt läger de första 20
sekunderna av en runda (`review_0107_bots_that_stand_on_varvet_and_on_the_jungle` skriver ut var).

## Rekommendation

Rätta fynd 1, 3 och 4 och ta bort `#[ignore]` från testerna för 1 och 3. Mät sedan fynd 2 igen:
slå ihop när bottarna tar zoner, eller när du har bestämt att det får vänta. Fynd 5, 7 och 8 kan
vänta till nästa vända. Fynd 6 är ditt beslut.

## Efter granskningen

Byggaren rättade fynd 1, 3, 4, 5, 7 och 8, gjorde en del av fynd 6 och beslutade om fynd 2.

- **1.** Metern djungel är huggen (`cut(-20, -29, -15, -22)` i planen). Stigen från templet går ner i
  ravinen. Anfallarna når A norrut på 99 m och genom fickan på 112. Det finns inga återvändsgränder.
  - En mur av ruinen, 4,5 m hög, står framför stigen på templets gård. Den hindrar att man ser från
    pyramidens topp genom stigen in i ravinen.
  - Den östra rasade muren är flyttad en meter så att den inte står för nära ruinen.
- **2.** Byggarens beslut: väntar.
  - Med fynd 1 och 6 tar bottarna en zon i 3–12 rundor av 360, mot 52 på Varvet. Talet hoppar
    mellan dem när zon B flyttas en och en halv meter, så banan förklarar det inte ensam.
  - Anfallarna vinner 36–53 av 120. Testet är kvar ignorerat.
  - Det står under "Det som återstår" i `docs/notes/arena-29.md`, med en gissning om bottarnas rop
    på hjälp genom djungeln.
- **3.** Hyddan vid trappan har en dörr i bakväggen där gången börjar. Gången ligger 1,5 m längre
  västerut, så att den inte når sidoväggen i den andra hyddan. Alla tre hyddor och båda gångarna
  nås.
- **4.** `review_0103_the_page_says_ten_rounds_everywhere` läser de första 600 tecknen, inte byten.
- **5.** Nu är den längsta linjen 32,0 m och testet grönt.
  - Det står nya buskar i svängen mellan byn och floden och i svängen mellan fickan och mitten.
  - Stenen vid bäcken är förlängd, och ruinen från fynd 1 tar också sina linjer.
- **6.** Delvis gjort, ditt beslut om resten.
  - **I A:** en staty mellan de rasade murarna och en fallen pelare framför pyramiden. Zonens mitt
    flyttade 1,5 m för statyn.
  - **I B:** en trave lådor vid den första hyddan och en vedtrave mellan hyddorna.
  - **Vad som ses:** 48 % av A ses nu från lägrets stig (förut 83 %), 40 % från fickans och inget
    från ravinens. B: 71, 39 och 56 % (förut 77, – och 86).
  - **Försvararnas läger** är kvar: 28 m till var zon mot anfallarnas 99–101.
- **7.** Bäcken svänger norrut in i djungeln före mittlinjen. Stenen på stranden står på andra sidan.
- **8.**
  - `vy-room` prövar nu Varvet med namn, och ett nytt test, `..._with_zones_in_the_jungle`, prövar
    Djungeln.
  - Anteckningen säger 5,5 m om kronorna och 32 m om linjerna.
  - EXEMPEL.md säger metrarna i stället för "en tredjedel".
  - Den gamla kommentaren om repbron i `djungeln.py` är borta.
  - Hyddorna nås nu, så `tests29::places` räknar rätt.

Byggarens rättningar ändrade fyra av granskningens gröna tester:

- `the_ways_to_the_zones` håller att vägen norrut nu finns.
- `dead_ends` håller att det inte finns några återvändsgränder.
- `the_temple_trail_meets_the_ravine` prövar inte längre en huggen meter för sig, eftersom den nu är
  huggen i banan.
- `the_temple_and_the_stream` springer från öster om statyn och går längs bäckens norra kant, där
  stenen inte står i vattnet.

Testerna för fynd 1, 3 och 5 är inte längre ignorerade. Två platser för bottarna flyttade ut ur
statyn och vedtraven.

Alla tester är gröna: reglerna 433 (3 ignorerade, varav fynd 2), sidan 349 och `vy-room` 48.
Clippy, för maskinen och för wasm32, och rustfmt är rena. Djungelns tre fall har nya bilder, och
kamerorna står inte längre i statyn och lådtraven. Dyraste fallet är som förut
`stadentornettrangsel`, 99 %.

**Senare (16 december, efter Arena 31):** fynd 2 är rättat.

- Försvararna:
  - de som står vid zonen som tas går dit;
  - av de andra går varannan över, och den siste alltid;
  - resten håller sin egen zon.
- Anfallarna går till zonen laget tar och håller den.

Nu tar anfallarna en zon i 42 rundor av 360 på Djungeln, och testet är grönt (granskning 0112,
`docs/notes/arena-29.md`).
