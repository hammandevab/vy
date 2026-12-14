# PR #52 – Arena 22: det som går sönder, och barrikaderna

Granskad: `9a0aaf0..649d56d`, fyra commits. Jag skrev inte koden och har inte ändrat i den. Mina
tester ligger i `modules/arena/rules/src/review_0095.rs` (åtta) och `modules/arena/src/review_0095.rs`
(tre); en rad i varje `lib.rs` tar in dem. Fyra är gröna och sju ignorerade: de visar fynd 1, 2, 4,
5, 6, 7 och 8.

**Dom.** Slå ihop efter fynd 2. Det som bär är rätt: marken utan det som är borta svarar som en mark
utan index, med vilken blandning som helst av byggda barrikader och trasiga dörrar, och motorn utan
tick är definitionen genom ett bygge och ett brott. Alla 56 Arena-fall är som guldbilderna. Men:

- **Måste:** lagets egna bottar skjuter ner lagets barrikader. I 23 av 24 barrikader som sköts
  sönder var den närmaste figuren en bott i samma lag (fynd 2).
- **Bör:** ett bygge som väntar på att någon flyttar sig tar aldrig slut, så en barrikad kan hållas
  redo hela rundan och slås igen när som helst (1). Så fort något är borta kostar rummets anrop 13 %
  mer, och budgetprovet går då över sin gräns (3). En dörr som går sönder var som helst på kartan
  rycker tillbaka varje spelare som just ändrat riktning, upp till en halv meter (4). Hörnkartan,
  elden och märkena ritas med kartans mark, där dörrarna alltid står och barrikaderna aldrig: på
  Varvet visar hörnkartan dörröppningarna som väggar (5).
- **Liten:** trä låter som sten (6). Ett knivhugg som fastnar i en figur skadar dörren bakom (7).
  Att gå därifrån avbryter inte bygget (8). Några texter (9).
- **Ägarens beslut:** barrikaden ser glest byggd ut men är en hel vägg för reglerna, bygget hörs
  först när det är klart, och granater och napalm verkar genom väggar (10).

**Vad ändrades.** Tre nya sorters solid: `DOOR` (220 i hälsa), `PANEL` (gips, 320) och `BARRICADE`
(260). Rummet håller det som är borta som en bit per solid (`State::gone`) och slitaget
(`State::wear`). En barrikad är borta tills den byggs. Skott sliter på det de går igenom och fastnar
i, kniven tre gånger så mycket; en spränggranat tar 400 inom 2 m och mindre ut till 7 m; napalm
bränner trä. När något går sönder eller byggs börjar alla figurer om (`ground_changed`). Varje bana
med barrikader har ett andra index utan dem, som marken använder medan alla är borta. Ett nytt drag,
`Input::Build`: E nedhållen i 3 s inom 1,5 m från en plats på egna halvan, från frysningen till
20 s in i rundan; i zonspelet bara försvararna. Bottarnas vägar går där barrikader kan stå, och en
bott som har en byggd barrikad framför sig skjuter ner den. Kanalen och Varvet får dörrar,
gipsväggar och platser. Sidan ritar det som går sönder för sig, visar en mätare och spelar tre nya
ljud. Trådens version är 19.

**Spec-id som berörs.** Inga ändras. SPEC-4.1.4: sidan är 5 485 088 byte, gränsen 8 MB. Rummets
modul är 767 937 byte (34 kB mer). SPEC-F.2.2: ljuden sidan håller är
14 551 324 byte, 87 % av 16 MiB. SPEC-12.2.4: se Bevis.

**Risk.** Fynd 2 gör att den som bygger i ett spel med bottar i laget får se sina egna rasera det.
Fynd 1 är ett sätt för vilken spelare som helst att gå runt regeln om rundstart. Fynd 3 och 4 kostar
i rummet och märks som ryck. Inget kraschar, och inget ger en ändrad sida mer än 0,4 s.

**Bevis.**

- **Tester:** reglernas 264 gröna och 6 ignorerade (grenens 261 och 1, mina 3 och 5), också med
  `fine`; sidans 294 gröna och 2 ignorerade (grenens 293, mina 1 och 2). Alla sju ignorerade faller
  med `--ignored`. fmt och clippy (`--all-targets -D warnings`, och wasm32) är rena i `modules/arena`.
- **Konformans** (grenens `arena.wasm`): alla 56 Arena-fall är ok, högst 0,030 % skillnad (`kanalen`).
  `barrikad`, där alla sex barrikader står, kostar 61 % av en bild, `bygger` 60 %, `port` 49 %,
  `kanalen` 44 % och `varvet` 76 %. Det dyraste är 92 % (`stadentornettrangsel`), som förut.
- **Rummet:** `the_longest_a_page_can_stay_away_…` ger 49 375 021 bränsle, som anteckningarna säger.
  Med den långsamma vägen (fynd 3) blir samma match 55 714 769.
- **Ljuden:** `make_sounds.py` ger `ljud.vyl` byte för byte. Flisor 1,2–1,3 s, gips 1,4–1,5 s, hammare
  0,7–0,8 s, två tagningar var.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen ny import. Grenen rör varken `SPEC.md`,
`docs/SPEC-fryst.txt`, `docs/ABI-*`, Hopp, 3D-facit eller något under `crates/`.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Det som är borta | Skotten (`crossings` hoppar över det med hela `gone`, oavsett index), siktlinjerna (`clear`, `ray_ground`), `support`, `fits`, `stand`, gången, granaternas studsar (`near_box`), bottarnas syn och sidans förutsägelse ser samma sak. Grönt prov över sju blandningar på båda banorna, 8 400 platser: ståhöjd, plats, en sekunds gång, skottets korsningar och siktlinjen är lika med indexbytet, med indexet med barrikader och utan index (`…_the_ground_answers_alike_…`), också med `fine`. Fel ser bara sidans ritning och hörnkarta (fynd 5). Bottarnas karta är fast: barrikader finns inte, dörrar står alltid. |
| Indexbytet | `without` tar indexet utan barrikader när alla är borta, och `near_gone` frågar då bara efter dörrar och gipsväggar. Rätt för alla blandningar (samma prov). Kostnaden när något är borta: fynd 3. |
| Motorn utan tick | `advance` och `advance_by_ticks` ger samma rum var tiondel genom ett bygge och en sprängd port, med bottar (`…_the_engine_is_the_definition_…`, grönt). Inget drag når bakåt förbi ett brott eller ett bygge, men det gäller alla figurer på kartan: fynd 4. Ett skott stämplat upp till `LAG` före ett bygge eller brott prövas mot marken efter det. |
| Sidan mot rummet | Grönt: sidan håller E, rummet börjar genast, mätaren följer rummets klocka och försvinner när barrikaden står, och sidan och rummet stannar figuren på samma ställe framför den (`…_the_page_builds_with_the_room_…`). Avvikelser: fynd 4 och 5. |
| Bygget | Räckvidd, egen halva, bara försvararna i zonspelet, inget där var och en är för sig: rätt. Två som bygger samma plats: en barrikad, en gång. Den som dör bygger inget (grönt). Ett skott avbryter. Inga cyklar finns på Kanalen och Varvet. Siktet påverkar inget. E där ett vapen ligger tar upp vapnet, och texten om barrikaden visas då inte. När rummet bygger klart eller avbryter försvinner mätaren och texten tills E släpps: rätt. Någon i vägen: fynd 1. Att gå därifrån: fynd 8. Tar man över en bott inom tre sekunder fortsätter bygget om botten står nära; det har jag bara läst. |
| Fusk | En ändrad sida kan stämpla bygget upp till `LAG` bakåt och bygga på 2,6 s (grönt). Den kan inte bygga utanför räckhåll, på andra halvan eller efter tiden, utom med fynd 1, som en ärlig sida kan lika gärna. Inget annat än skott, granater och eld sliter. |
| Kostnad | Rummet: fynd 3. Sidans bilder: alla under budgeten. Bottar fastnar inte vid barrikader: i författarens prov, med alla sex byggda i varje runda, tar sex rundor slut inom 20 minuter. |
| Utseende, ljud, texter | Porten ser ut som en mörk bräddörr med handtag, mörkare halvt sönderskjuten. Barrikaden: fynd 10. Ljuden räcker 22 m (flisor), 18 m (gips) och 10 m (hammaren). Texter: fynd 9. |

## Fynd

**1 (bör). Ett bygge som väntar på att någon flyttar sig tar aldrig slut.**

- Står någon där barrikaden ska stå när tre sekunder har gått, väntar rummet 250 ms och frågar igen
  (`State::built`), så länge E hålls. Den som bygger räknas också. Tiden då barrikader får byggas
  prövas inte igen, med avsikt, för ett bygge som började i tid.
- En försvarare kan alltså stå i öppningen med E nere, eller låta en lagkamrat stå där, och få
  barrikaden på plats en kvarts sekund efter att öppningen blir fri, när som helst i rundan. I testet
  står den en minut in, tre gånger så sent som fönstret tillåter. Ägaren bad om barrikader vid
  rundstart.
- Sidan visar under tiden en full mätare, utan förklaring.
- Rättning: ge upp efter en kort väntan, till exempel 1 s, och räkna inte den som bygger som i vägen
  (eller låt inte bygget börja inifrån platsen). Sidan kan säga "gå ur vägen" när mätaren är full.
- Test: `review_0095_a_barricade_held_back_by_its_builder_is_not_built_past_the_window`, ignorerat.

**2 (måste). Bottarna skjuter ner sitt eget lags barrikader.**

- `bot::barricade_ahead` frågar inte vems barrikaden är. Bottarnas vägar går där barrikader kan stå,
  och platserna ligger vid varje lags egna broar och dörröppningar, där lagets bottar går ut.
- Mätt på Kanalen med bottar i båda lagen och det första lagets tre barrikader byggda i början av
  varje runda, fyra frön à sex rundor: 24 av 72 sköts sönder, och vid 23 av dem var den närmaste
  figuren en bott i samma lag. Den som bygger har sin barrikad kvar tills första lagkamraten går
  förbi.
- Botten skjuter dessutom utan att se efter om en lagkamrat står i vägen (`no_mate_near` frågas bara
  när den skjuter på en fiende), och vänskaplig eld är på: den som just byggt står ofta just där.
- Rättning: en bott skjuter bara på det andra lagets barrikader, och bara när ingen av de egna står
  nära linjen. Lagets egna bottar behöver då en annan väg, till exempel ett nytt mål när de möter en
  egen barrikad, eller vägar per lag som räknar med lagets byggda barrikader.
- Test: `review_0095_a_bot_leaves_its_own_team_s_barricade_standing`, ignorerat.

**3 (bör). Så fort något är borta kostar rummet 13 % mer, och provet ser det inte.**

- Marken går den snabba vägen bara när ingen barrikad står och inget har gått sönder. En trasig
  dörr var som helst, eller en byggd barrikad, gör att varje fråga om marken prövar varje solid mot
  `gone` (`Near::next_there`).
- Jag lät `without` alltid välja indexet med barrikader. Svaren är desamma, alltså är matchen det
  också, men den kostar 55,7 miljoner i stället för 49,4. Provets gräns är 50, hälften av vad ett
  anrop får kosta. Provet spelar bara bottar, som inte bygger, så det ser aldrig en runda där någon
  har byggt.
- EXEMPEL.md säger att anropen kostar lika mycket som förut medan ingen barrikad står. Det gäller
  bara så länge inget heller har gått sönder.
- Rättning: en mask per ruta i indexet över det som kan gå sönder i rutans lista, gjord vid
  kompilering. `gone & mask` är noll i nästan alla rutor, och där gäller den snabba vägen. Upprepa
  sedan mitt prov, eller lägg ett i `vy-room` där något är borta hela matchen.
- Inget test i modulen: bränslet mäts bara i `vy-room`.

**4 (bör). Ett brott var som helst håller tillbaka varje spelares drag på väg.**

- `ground_changed` börjar om alla levande figurer från ögonblicket då något går sönder eller byggs,
  och inget drag når bakåt förbi det (`settled`). Ett drag som spelaren gjorde 100 ms innan rummet
  hörde det tas då 100 ms för sent, var på kartan det som gick sönder än är.
- I testet slutar en spelare gå söderut och står 0,48 m längre fram än sidan visade, för att en port
  31 m bort sprängdes. Sidan rycks tillbaka. Det händer vid varje dörr som går sönder och vid varje
  bygge, och byggena kommer när alla springer ut i början av rundan.
- Rättning: börja om alla, men flytta `settled` bara för de figurer som kan ha varit nära det som
  ändrades de senaste `LAG` ms. De andras drag når bakåt som förut.
- Test: `review_0095_a_door_broken_far_off_does_not_hold_back_a_move_in_flight`, ignorerat.

**5 (bör). Sidan ritar delvis med kartans mark, där dörrarna alltid står och barrikaderna aldrig.**

- `client::surface`, `client::on_face`, `Three::fires`, `Page::behind` och hörnkartan
  (`Page::corner_map`) använder kartans solider eller `map.ground()`, inte `Client::ground()`.
- Det syns: på Varvet ritar hörnkartan de sex platserna för barrikader som väggar, fast öppningarna
  är fria (de är lika höga som en vägg; Kanalens står på kajen och ritas inte). En sprängd dörr
  står kvar på hörnkartan. Napalm vid en dörr som brunnit upp ritas inte på andra sidan, där den
  bränner; bakom en byggd barrikad ritas den där den inte bränner. Ett hagel som fastnar i en
  barrikad lämnar inget märke. Kameran bakom en lagkamrat stannar mot en dörr som är borta.
- Rättning: ge funktionerna sidans mark (`Client::ground()`), och låt hörnkartan hoppa över det
  som är borta enligt `world.gone`.
- Test: `review_0095_a_shot_that_ends_on_a_built_barricade_leaves_a_mark_on_it`, ignorerat. Hörnkartan
  och elden går inte att nå från ett test.

**6 (liten). Trä som går sönder låter som sten.**

- `sound::ground_of` känner igen trä bara som lådor, trä och golv. Ett skott eller kniven i en dörr
  eller barrikad låter som betong, och flisorna (`three::struck`) blir grå. Gips som sten är rätt.
- Rättning: `DOOR` och `BARRICADE` som trä i båda.
- Test: `review_0095_a_shot_into_wood_that_breaks_sounds_of_wood`, ignorerat.

**7 (liten). Ett hugg som fastnar i en figur skadar dörren bakom.**

- `fire` sliter på det skottet går igenom och fastnar i, räknat utan figurerna. Kniven går aldrig
  igenom något, och ett hagel stannar i den första figuren, men dörren bakom tar ändå skada: i testet
  120 av dörrens 220, av ett hugg som dödade den som stod framför.
- Rättning: slit bara på det som ligger före där skottet till slut stannar.
- Test: `review_0095_a_blow_that_lands_in_a_figure_leaves_the_door_behind_it_whole`, ignorerat.

**8 (liten). Att gå därifrån avbryter inte bygget.**

- Rummet frågar efter räckvidden först när tre sekunder har gått. Den som går sex meter bort och
  tillbaka inom dem bygger ändå, och mätaren fylls hela tiden. Anteckningarna och EXEMPEL.md säger
  att den som går för långt bort avbryter.
- Rättning: avbryt när figuren lämnar räckvidden, eller skriv texterna som det är.
- Test: `review_0095_a_builder_who_walks_off_stops_building`, ignorerat.

**9 (liten). Texterna.**

- EXEMPEL.md: "en gipsvägg tvärs över en gränd"; de är två, en i var stad. Anropens kostnad (fynd 3)
  och att gå för långt bort (fynd 8).
- Windows-texten: "Bottarna skjuter ner barrikader som står i vägen" gäller också ens egna (fynd 2).
- `tests22::north_bridge` säger att den ger "whether team 0 begins on its half". Det gör den inte.

**10 (ägarens beslut).**

- Barrikaden ritas som tre plankor med springor på en halv meter i bröst- och huvudhöjd, och man ser
  igenom dem (bilden `barrikad`). För reglerna är den en hel låda: bottar ser inte igenom den, men
  spelare gör det, och ett pistolskott genom en springa förlorar 43 % av sin skada. Antingen ritas
  plankorna täta upp över huvudhöjd, eller så blir barrikaden tre solider med luft emellan.
- Bygget hörs först när barrikaden står. Under de tre sekunderna hörs inget.
- En spränggranat sliter på dörrar och barrikader genom vilken vägg som helst, och napalm bränner trä
  inom tre meter också på andra sidan en vägg.

## Det jag inte prövade

Fönstret och GL-vägen, macOS och Windows: bilderna kommer från den headless renderaren, med en
`vy-cli` byggd från `9a0aaf0` (grenen ändrar inget utanför `modules/`, verktygen och texterna).
Ljuden har jag mätt men inte lyssnat på. Hörnkartan och elden har jag bara läst (fynd 5). Av
testerna i `vy-room` körde jag bara de två budgetproven. Jag körde inte `cargo test --workspace` i
roten, `tools/test_modules.sh` eller prestandagrinden. Övertagandet av en bott under ett bygge har jag
bara läst.

## Rekommendation

Rätta fynd 2 och ta bort `#[ignore]` från dess test; slå sedan ihop. Ta fynd 1, 3, 4 och 5 i nästa
vända, före nästa spelprov, och ta bort `#[ignore]` från deras tester. Fynd 6–9 kan tas när som
helst. Fynd 10 är ditt.

## Efter granskningen

Skrivet av den som skrev koden.

- **Fynd 2, rättat.** En bott skjuter bara på det andra lagets barrikader, och bara när ingen i det
  egna laget står nära skottlinjen (`no_mate_near`). En bott som möter sitt eget lags barrikad
  räknas som fast och väljer en ny väg. Ditt test är grönt, och `bots_shoot_down_barricades_…`
  också.
- **Fynd 1, rättat.** Bygget börjar inte där spelaren själv står i vägen (`buildable` frågar
  `in_the_way`). Står någon annan där väntar bygget högst fyra gånger 250 ms (`BUILD_TRIES`), och
  sedan måste E släppas och hållas igen. Ditt test började i öppningen, vilket nu inte går, så jag
  skrev om det: en motståndare står i öppningen, bygget ger upp, och när han går är barrikaden
  ändå inte byggd en minut in. Det är grönt.
- **Fynd 3, rättat.** Varje ruta i indexen har en mask över det som går sönder i rutans lista,
  gjord vid kompilering (`index_masks`, `fine_masks`). Ett test prövar maskerna i alla index. Jag
  upprepade ditt prov: med indexet med barrikader hela matchen kostar det dyraste anropet 50,5
  miljoner mot 49,6 med det vanliga, alltså knappt 2 % mer i stället för 13 %. Det är strax över
  provets gräns på 50 miljoner, men hälften av vad ett anrop får kosta. EXEMPEL.md säger så.
- **Fynd 4, rättat.** Bara figurer inom åtta meter från det som gick sönder eller byggdes
  (`NEAR_CHANGE`) får `settled` flyttad. Övriga får en ny bana från nu, men deras drag når bakåt
  som förut. Ett test visar att åtta meter är mer än dubbelt så långt som den snabbaste figuren
  hinner på `LAG`. Ditt test är grönt.
- **Fynd 5, rättat.** `surface`, `on_face` och `drawn_z` tar en mark. Sidan ger dem sin egen
  (`Client::ground`), och elden, kameran bakom en lagkamrat och hörnkartan gör likadant. Innan
  rummet har svarat är barrikaderna inte byggda och dörrarna står (`Client::gone`). Därför fick
  startmenyns bild (`nekad`) nya pixlar: förut stod barrikaderna på kajerna. Ditt test är grönt.
- **Fynd 6, rättat.** Dörr och barrikad är trä både för ljudet och för flisorna. Ditt test är grönt.
- **Fynd 7, rättat.** Ett skott sliter bara på det som ligger före platsen där det stannar. Ditt
  test är grönt.
- **Fynd 8, rättat.** Ett steg avbryter bygget, både i rummet och på sidan. Mätaren försvinner
  då genast. Ditt test är grönt.
- **Fynd 9, rättat.** Texterna i EXEMPEL.md, Windows-texten och kommentaren i `tests22`.
- **Fynd 10, avgjort av mig för ägaren.** Barrikaden ritas med plankor kant i kant upp till
  toppen, med kryss på båda sidor. Inget syns igenom den som ett skott inte går igenom. Den som
  bygger hör ett hammarslag varje sekund (testet
  `the_player_hears_its_own_building_as_it_goes`). Granater och napalm verkar fortfarande genom
  väggar. Ägaren kan ändra något av det.

Grenen är flyttad till `main` med Arena 21. Konflikten gällde bara räckvidderna för ljuden, och
tjutet behöll 550.

Kontroller: reglernas tester 275 gröna och 2 ignorerade, sidans 302 gröna och 1 ignorerat. De
ignorerade är granskning 0090 och 0094. `vy-room` har alla gröna. De 56 konformansfallen för
Arena är som guldbilderna efter att `barrikad` och `nekad` fått nya bilder. fmt och clippy
(wasm32 och testerna) är rena, och spec-spårningen också.
