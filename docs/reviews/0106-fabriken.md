# Grenen fabriken – Arena 28: Fabriken, en fabrikshall med rum och korridorer

Granskad: `c4..fabriken` (`57a75f6`), en commit ovanpå `e62df21`. Jag skrev inte koden och har inte
ändrat i den. Mina tester ligger i `modules/arena/rules/src/review_0106.rs` (femton) och
`modules/arena/src/review_0106.rs` (tre); en rad i varje `lib.rs` tar in dem. Tretton är gröna och
fem ignorerade: de visar fynd 2–5. Fynd 1 visas av två tester som redan finns i `vy-room` och är
röda på grenen.

**Dom.** Slå ihop efter fynd 1, 2 och 3. Hallen är det ägaren bad om i stort: rum och korridorer
bakom väggar sju meter höga, tre vägar från varje start som är lika långa för båda lagen, mitten
som enda öppna yta med sex vägar in, ingen återvändsgränd på golvet. Stålportarna håller mot allt
utom sprängdeg, motorn utan tick ger samma rum, och bottarna spelar banan utan att fastna. Men:

- **Bör:** att öppna ett rum på Fabriken kostar 13,0 miljoner bränsle på servern, där två tester i
  `vy-room` håller 10. `cargo test --workspace` faller (fynd 1).
- **Bör:** anteckningen säger att de längsta siktlinjerna är omkring 25 meter. Den längsta är 80
  meter, och 104 par av rum ser varandra över mer än 30 meter, längs dörrar som står i rad (fynd 2).
- **Bör:** räcket på balkongerna är en osynlig skiva i reglerna. Sidan ritar stolpar och två
  ledstänger, men skivan stoppar sikt och pistolskott och tar 62 % av en karbins (fynd 3).
- **Liten:** en fjärdedel av varje hylla ser genomsiktlig ut men stoppar allt (fynd 4). Kvarglömt
  (fynd 8).
- **Ditt beslut:** pannrummets stålport öppnar ingen ny väg (5). Bottarna använder varken
  stålportarna eller balkongerna (6). Väggarna är målade med containerbilden (7).

**Vad ändrades.** Bana 4 Fabriken (`maps::FACTORY`, 96 × 80 m, 462 solider) för Utslagning. Den
turas om med Kanalen match för match, och ett rum utan vald bana öppnar på den ena eller den andra
efter sitt frö. Planlösningen skrivs i `tools/fabriken.py`, och dess `rust` ger exakt raderna i
`maps.rs`. `look::WELDED` är en igensvetsad stålport (1 000) som bara sprängdeg tar
(`look::blast_only`: skott, granater och eld nöter 0). Åtta andra utseenden är nya. Två bilder och
tema 8 (hallens ljus, ingen horisont). Sidan ritar räcken och hyllor som egna former. Trådens
version är 26, och CI-strängarna säger 26. Tre nya fall, och pausmenyn visar Fabriken.

**Spec-id som berörs.** Inga ändras. SPEC-4.1.4: `arena.wasm` är 7 106 136 byte (taket
7 400 000), regelmodulen 946 437. SPEC-12.2.4: dyraste bilden är som förut
`stadentornettrangsel`, 98,6 % (98,3 % på basen, mätt här). Fabrikens fall kostar 68–69 %.

**Risk.** Med fynd 1 är CI röd. Fynd 2 och 3 är det spelaren märker: långa siktlinjer där banan ska
vara en labyrint, och skott mot en figur bakom ett räcke som inte går fram. Banan har 231 av 240
möjliga solider per halva (`MOST`), och bottarnas rutnät läser de första 512 utan att säga till
(`nav::SOLIDS`, här 462). Anteckningen lovar fler föremål, och det ryms nio till per halva. De två
bilder på andra banor som jag mätte på basen kostar 0,3–0,4 % mer. Den dyraste ligger nu 1,4 % från
taket.

**Bevis.**

- **Tester:** reglerna har 411 gröna och 5 ignorerade med mina, 399 och 2 utan. Sidan har 344 och
  3, utan mina 343 och 1. Mina fem ignorerade faller med `--ignored`. fmt är rent, och clippy är
  rent med testerna och för wasm32.
- **`vy-room`:** 21 av 23 Arena-tester är gröna, bland dem
  `the_workflows_expect_the_wire_s_version`. Två är röda (fynd 1). När en sida hämtar ikapp kostar
  de fem rummen 302,5 miljoner bränsle (279,3 i förra granskningen, taket 309,3). Det dyraste är
  77,1 miljoner, där testet håller 80: rummet från 0 öppnar nu på Fabriken. Med banan vald i åtta
  rum var Fabriken högst 45,5 (summa 316,2) och Kanalen 62,9 (431,6), så att hämta ikapp är inte
  dyrare där. Den tillfälliga testfilen är borttagen.
- **Konformans:** `tools/arena_cases.py` skriver samma `cases.toml`. Alla 84 Arena-fall är ok;
  `staden` 0,042 %, `stadentornet` 0,020 och `stadencyklar` 0,042 som förut, resten 0,000. Jag
  ritade nio egna platser och har tagit bort dem: mitten, norra rörgången, de långa linjerna,
  stålportarna, en hylla på nära håll och balkongen nedifrån. Alla kostar 68 % och rastret 58–83 %.
  Fabriken byggs på 56 bilder, Kanalen på 55.
- **Motorn utan tick** (grönt): åtta rum på Fabriken, fyra minuter vart. Barrikaderna byggs i varje
  runda, halva bottarna har sprängdeg och människor gör vad som helst. 109 stålportar sprängdes, 5
  barrikader bröts och 238 smällar gick av. `advance` och `advance_by_ticks` ger samma rum fält för
  fält.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen ny import. Tråden säger bara ett nytt
nummer på banan. Grenen rör varken `SPEC.md`, `docs/SPEC-fryst.txt`, `docs/ABI-*`, Hopp eller
3D-facit.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Siktlinjer | Mätta öga mot öga, 1,6 m över golv, låga lådor och balkonger. Varje par platser två meter isär prövades, och ändarna flyttades sedan en kvarts meter i taget. Den längsta är 80,5 m. Över mittens golv är den längsta 27,8 m, från en balkong 40,3 m. Fynd 2. |
| Flaskhalsar | In i mitten: sex vägar. Från varje halva Linjen (6 m bred) och två dörrar (3 m), plus balkongens trappa. Med stålportarna sprängda blir det åtta. In till varje lag: tre (Lagret 4 m, Linjen 6 m, Verkstaden 4 m) (grönt). |
| Tider | Kortaste vägen på bottarnas rutnät, med kniv (5 m/s). Till mitten: Linjen 38 m (7,5 s), Verkstaden 45 m (9,0 s), Lagret 56 m (11,3 s). Till det andra lagets start: Linjen 101 m (20,3 s), flankerna 117 m (23,4 s). Samma för båda lagen (grönt). Halvans norra och södra flank är inte lika långa till mitten, men lagen möts likadant. |
| Döda vinklar, återvändsgränder | På golvet har varje rum minst två vägar (kajen och Pannrummet två). Balkongen nås bara av trappan i kontoret, men man kommer ner med ett hopp över räcket, oskadd (grönt). Platsen som skyddar för mycket är balkongen bakom räcket: fynd 3. Annars är siktlinjerna lika åt båda håll, eftersom golvet är plant. |
| Ser passerbart ut men är det inte | Räcket: fynd 3. Hyllorna: fynd 4. Inget annat hittade jag: `fabriken.py check` hittar inga springor, och testerna mot springor är gröna. |
| Bottarna | Fyra mot fyra, sex rum om 20 min: 19–25 rundor, 0–2 på tid. Lagen vann 75 och 50 rundor. Ingen bot stod 10 s still borta från en plats; längst stod en 6,4 s. De lämnade gården genom Lagret 21 %, Linjen 62 % och Verkstaden 17 %, båda lagen. På balkongerna var de 2,5–7,5 s per rum (grönt). Fynd 6. (Med en människa åt sidan, som i 0104, blir det fyra mot fem.) |
| Stålportarna | Alla vapen prövades mot alla fyra portar från båda sidor: ett magasin eller 20 hugg, också tungt hugg och yxa. Två spränggranater, en granatkastares skott och en napalm i 7 s nöter 0. Sprängdeg på 3,9 m tar porten, på 4,1 m inte (grönt). Rälsgeväret skjuter genom en port (1 m stål) och slår ut den bakom; porten står kvar. Förrådets port ger mitten en fjärde väg in på den halvan. Pannrummets: fynd 5. Bottarna: fynd 6. |
| Motorn utan tick | Håller; se Bevis. |
| Kostnaden | Ramtid: se Bevis. Banan syns 56 bilder efter att sidan vet den. Bränslet: fynd 1. |
| Bilderna | Räcken, hyllor, takfönster med ljusstrimmor, lampor och stålportar (mörka, blå karm, gult och svart band) ritas som tänkt. Jag såg inga hål. Flimmer kan inte prövas i stillbilder. Skuggans kant är trappstegad högt upp på en vägg i `fabriken` (övre högra hörnet). Väggarna: fynd 7. |
| Övrigt | Av 40 frön öppnar 23 rum på Kanalen och 17 på Fabriken (grönt). Pausmenyn visar "Alla i tur, Kanalen, Fabriken", och rumslistan tar namnet ur `MAPS`. En sida av version 25 får "annan version", eftersom de befintliga testerna med `VERSION - 1` nu prövar 25 (grönt). CI-strängarna säger 26. |

## Fynd

**1 (bör). Anropet som öppnar ett rum på Fabriken kostar 13 % av ett anrop. CI är röd.**

- I `vy-room` kostar det anrop som öppnar rummet och börjar matchen 13,0 miljoner bränsle på
  Fabriken mot 7,2 på Kanalen. Två tester håller en tiondel, och deras rum öppnar på Fabriken efter
  fröet: `the_module_on_a_server_and_the_rules_at_home_give_the_same_bytes` och
  `review_0092_the_module_and_the_rules_give_the_same_bytes_with_sprints`. Båda är röda.
- Varför: bottarnas rutnät (`Nav::build`) läggs i det anropet, och samma kostnad kommer när en match
  byter till Fabriken. Nativt tog rutnätet 0,46 ms mot Kanalens 0,28 och Varvets 0,34. Utan de 146
  solider som ligger sju meter upp eller högre (tak, balkar, lampor, travers) tog det 0,32 ms, med
  samma vägar på varje ruta man går till.
- Rättning: låt `Nav::build` hoppa över det som ligger över rutnätets högsta höjd plus en figur.
  Eller höj gränsen i de två testerna med en förklaring, som granskning 0082 gjorde för Varvet.
- Test: de två i `vy-room`. Mitt `review_0106_what_opening_a_room_on_the_factory_costs` skriver ut
  tiderna.

**2 (bör). Siktlinjerna är inte 25 meter utan upp till 80, längs dörrar i rad.**

- 104 par av rum ser varandra över mer än 30 m, 52 över 40 m och 12 över 50 m. De längsta (varje
  linje finns också vriden på den andra halvan):
  - 80,5 m från Lagrets nordvästra hörn, genom dörren till norra rörgången, längs den och in genom
    dörren till det andra lagets Pannrum. Båda lagens flanker ligger alltså i samma skottlinje.
  - 68,6 m från Pannrummet till Lagret på egen halva, genom fem dörrar i rad vid x −26…−23.
    Linjen korsar alla tre vägarna.
  - 66,5 m från Lagret till norra rörgångens bortre ände.
  - 59,7 m från kajen där laget börjar, genom kajens dörr, Lastgården och Linjen, till mittens
    bortre hörn på det andra lagets halva.
- Det är långa linjer för en prickskytt i en bana som ska vara en labyrint, och det motsäger
  anteckningen.
- Rättning: flytta dörrarna så att de inte står i rad, främst Förrådets och Verktygsrummets mot
  Linjen och Lagrets mot Pannrummets över rörgången. Ställ något högre än ögat i rörgångarna och i
  Lastgården, i linjen från kajens dörr. Ett mål kan vara inget över 40 m och ingen linje in på
  gården.
- Test: `review_0106_the_longest_sightlines_are_about_25_metres` (håller 30 m), ignorerat. Det
  skriver ut de 24 längsta.

**3 (bör). Räcket på balkongen är en skiva i reglerna och stolpar på sidan.**

- I reglerna är räcket en plåt, 1 m hög och 20 cm tjock (`look::RAIL`). Den stoppar pistolens skott,
  tar 62 % av karbinens och stoppar varje siktlinje. Sidan ritar stolpar och två ledstänger, som
  täcker 15,6 % av den.
- Den som duckar vid räcket syns hel på skärmen. I reglerna syns dess bröst från 0 av 536 platser
  på mittens golv och huvudet från 42–70; utan skivan syns båda från 294–328. Själv ser den bröstet
  på 7–14 platser. Spelare nedanför skjuter på en figur de ser, och skotten stannar i luften eller
  når fram med en tredjedel. Bottarna ser bara huvudet, och från få platser.
- Rättning: rita räcket som en plåtskärm (sidan), eller gör regelns räcke till bara överliggaren,
  så att sikt och skott går under den.
- Test: `review_0106_the_rail_hides_no_more_than_it_shows` (reglerna) och
  `review_0106_the_rail_drawn_covers_the_plate_the_rules_hold` (sidan), ignorerade.

**4 (liten). Hyllorna är genomsiktliga till en fjärdedel.**

- I reglerna är en hylla ett block, 4,5 m högt och 1 m djupt. Det stoppar sikt och alla skott
  utom de starkaste. Sidan lämnar luckor ovanför godset och vid stolparna. Rakt igenom, upp till
  1,8 m, täcker det ritade 73,5–75,6 %. Man ser en figur bakom hyllan men träffar den inte, och en
  människa ser bottar som inte ser henne (`r106hylla`, ritad och borttagen).
- Rättning: låt godset fylla hyllplanen eller ge hyllan en bakvägg (sidan).
- Test: `review_0106_a_rack_drawn_hides_what_its_block_stops` (sidan), ignorerat.

**5 (ditt beslut). Pannrummets stålport öppnar ingen ny väg.**

- Pannrummet har en öppen dörr till södra rörgången fem meter från porten. Sprängd sparar porten
  högst 7 m var man än står. Förrådets port ger däremot mitten en ny väg in och sparar upp till
  24,5 m.
- Förslag: sätt porten där den öppnar något nytt (till exempel mot Labbet), eller stäng den öppna
  dörren bredvid.
- Test: `review_0106_each_steel_door_opens_a_way_that_was_not_there`, ignorerat.

**6 (ditt beslut). Bottarna använder varken stålportarna eller balkongerna.**

- Bottar lägger sprängdeg bara vid barrikader, aldrig vid en stålport. Deras rutnät är banan som
  den ser ut när rundan börjar. I 40 minuter med båda portarna in i mitten sprängda i varje runda
  gick ingen bot genom dem, mot 144 gånger genom kontorets dörr bredvid. Rutnätet har en höjd per
  punkt, så balkongen finns inte i det; bottarna är där 2,5–7,5 s per 20 min, troligen när de jagar
  någon. Trasiga dörrar på Kanalen är väggar för dem på samma sätt.
- Test: `review_0106_what_bots_do_with_the_steel_doors`, grönt.

**7 (ditt beslut). Väggarna är containerbilden.**

- `look::CLADDING` målas med `image::CONTAINER`, med samma rostränder i ljusare ton, och godset på
  hyllorna med lådbilden. Ägaren bad om att inte återanvända miljön med tegel och containrar, och i
  `fabriken`, `fabrikenlagret` och norra rörgången ser väggarna ut som containersidor.
- Förslag: en egen bild av korrugerad plåt, i `make_textures.py` som de två nya.

**8 (liten). Kvarglömt.**

- "Bruket" står där Fabriken menas i tre nya kommentarer: dokumentationen av `wire::VERSION`,
  `tests2.rs` och testet i `menu.rs`. Bruket var en annan bana, borttagen i Arena 19.
- I `tools/fabriken.py` säger docstringen `python3 layout.py plan.png > half.rs`, och slingan
  `for (y0, y1) in ...: pass` gör inget.
- I `maps.rs` står kommentaren "The games of the first maps, and of those of the zone game" nu över
  `FACTORY`, skild från konstanterna den gäller.
- `review_0090_the_maps_use_two_of_the_eight_lights` prövar nu fyra av nio.

## Det jag inte prövade

Jag prövade inte fönstret och GL-vägen, och inte macOS och Windows. Jag spelade inte och hörde inte
ljuden; stålporten låter som gips när den sprängs. Jag mätte inte bränslet för ett rum i `vy-room`
där stålportar sprängs, och jag prövade inte människor som bygger barrikader mot bottar.
Siktlinjerna mätte jag stående, på ett rutnät om två meter. Duckande mätte jag bara på balkongen.
`cargo test --workspace` i roten och prestandagrinden körde jag inte; `vy-room` körde jag. Jag
ritade inga bilder i trädet.

## Rekommendation

Rätta fynd 1, 2 och 3, ta bort `#[ignore]` från testerna för 2 och 3 och slå sedan ihop. Fynd 4 och
8 kan vänta till nästa vända. Fynd 5–7 är ditt beslut.

## Efter granskningen

Byggaren rättade fynd 1–4, 7 och 8 och beslutade om fynd 5 och 6.

- **1.** Bottarnas rutnät hoppar över det som börjar högre än en figur når (`nav::build`: tak,
  balkar, travers, lampor). `cargo test -p vy-room` är grönt, alla 47.
- **2.** Planlösningen är gjord om i `tools/fabriken.py`:
  - Dörrarna in och ut ur Linjen, Förrådet, Verktygsrummet, Lastgården och Labbet står inte längre i
    rad.
  - Väggar tvärs över rörgångarna gör vägen där krokig.
  - Labbet och kontoret är delade av en vägg med en dörr, och trappan till balkongen går längs
    kontorets södra vägg.
  - Lådtravar och maskiner står där en dörr såg in i nästa rum: i Lastgården framför lastkajens
    dörrar, i verkstaden och i Linjen före mitten.
  - Lamporna sitter på varannan balklängd, så att halvan ryms i 240 solider (nu 222 rader och en
    trappa om 14 steg).
  - Den längsta linjen är nu 39,6 m, Linjen till norra rörgången. 43 par av rum ser varandra över
    30 m och inga över 40 m. Ingen linje på 20 m eller mer når in på en lastkaj.
  - Testet håller 40 m och att ingen linje når kajen, granskningens mål. 30 m går inte så länge
    mitten är öppen och 24 m bred: rummen på var sida om den ser varandra 37 m genom dess dörrar.
  - Bottarnas plats i Lastgården flyttades två meter ut ur den större pallstapeln.
- **3.** I reglerna är räcket bara överliggaren, 4,35–4,5 m (sikt och skott går under). Sidan ritar
  överliggaren lika hög, och den täcker hela den skivan (1,0).
- **4.** Godset fyller hyllan från stolpe till stolpe och upp till nästa hyllplan. Upp till 1,8 m
  täcker det ritade 99,5–100 %.
- **5.** Byggarens beslut: pannrummets vanliga dörr till södra rörgången är borta. Den igensvetsade
  porten är pannrummets enda väg dit, och `each_steel_door_opens_a_way_that_was_not_there` är grönt.
- **6.** Byggarens beslut: kvar, och skrivet under "Det som återstår" i `docs/notes/arena-28.md`. Ett
  rutnät som byggs om när en port går sönder är ett eget arbete.
- **7.** `look::CLADDING` har en egen bild av korrugerad plåt, `cladding.png`, och godset på
  hyllorna har `goods.png`, båda ur `make_textures.py`.
- **8.** "Bruket" är "Fabriken" i de tre kommentarerna, docstringen och den tomma slingan i
  `fabriken.py` är rättade, och kommentaren om de första banornas spel står över sina konstanter.

Två tester utanför granskningen ändrades:

- `review_a_room_moves_every_figure_one_step_a_millisecond` (0063) godtar nu att en figur lyfts när
  den som står under den reser sig i ett sent drag. På Fabriken stod en bot på en spelares huvud.
- `review_0096` öppnar sitt rum på Kanalen, där dess platser ligger.

`tests24` fann att räckets mellersta stång slutade i samma plan som ändstolpen. Den går nu från stolpe
till stolpe.

Alla tester i reglerna (414), på sidan (346) och i `vy-room` är gröna. Clippy, för maskinen och för
wasm32, och rustfmt är rena. De tre fallen för Fabriken har nya bilder och kostar 70 % av budgeten.
Dyraste fallet är som förut `stadentornettrangsel`, 99 %.
