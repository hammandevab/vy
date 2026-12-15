# Grenen fraktionsklader – Arena 24: varje fraktion har sina egna kläder

Granskad: `smasaker..fraktionsklader` (`043c07f`, `a189d42`), två commits. Jag skrev inte koden och
har inte ändrat i den. Mina tester ligger i `modules/arena/src/review_0099.rs` (fyra); en rad i
`lib.rs` tar in dem. Två är gröna och två ignorerade: de visar fynd 1 och 2.

**Dom.** Slå ihop efter fynd 1 och 2, som är små rättningar. Det mesta håller: de gamla formerna
ligger kvar i figurfilen byte för byte, kartan och granaterna byggs lika fort som förut och sidan
går in i ett rum lika tidigt, inget byggs två gånger, och alla 68 Arena-fall är som guldbilderna.
Men:

- **Måste:** ett lag bär bara en av fraktionens två agenter. Alla fem i det första laget är
  fraktionens första, alla i det andra dess andra (fynd 1). De fem nya bilderna visar två likadana.
- **Bör:** medan fraktionernas delar byggs ritas båda lagen som det blå lagets första agent; förut
  bar det röda laget det rödas (2). Byggordningen bygger först det ingen bär: i lagspelen de sex
  gamla agenterna, i Sist kvar de tio nya före de sex gamlas former på avstånd (3). `kept()` i
  `make_figures.py` jämför tabellens nummer, inte formerna (4). Sidan är 83 % av 8 MB, och ingen
  kontroll säger till före taket (5).
- **Liten:** testerna fångar inte 1–3, och fyra av de fem omritade bilderna visar inte det
  commit-texten säger (6). Småsaker (7).

**Vad ändrades.** Sexton agenter: de sex gamla, sedan två per fraktion (`figures::AGENTS`,
`agent_of_faction`, `first_of`, `PALETTES` med `with`). `make_figures.py` har tjugo nya former och
`kept()`, som tar de former filen redan har och bygger bara de nya; `--again` bygger alla. Ett lag i
en fraktion bär fraktionens agenter (`three::agent`), i Sist kvar och utanför ett rum de sex som
förut. Fraktionernas delar byggs efter granaternas eld och sot, matchens två fraktioner före ljuden
(`Three::worn`, `worn_ready`). En fraktions agent ritas hel, annars som fraktionens första, annars
som agent 0 (`Three::body`). Fem nya fall `klader-*`, fem omritade bilder, `docs/EXEMPEL.md`.

**Spec-id som berörs.** Inga ändras. SPEC-4.1.4: sidan är 6 958 194 byte av 8 388 608, 83 %;
1 430 414 kvar. Grenen tog omkring 1,26 MB (granskning 0097 mätte 5 702 249), nästan allt
figurfilen (1 466 111 → 2 712 625). SPEC-D.4.4: med allt byggt håller sidan 638 modeller och
16,2 MiB av 64; agenterna 11,7 MiB, de sex gamla 4,4. SPEC-12.2.4: dyraste bilden 92 %
(`stadentornettrangsel`), som förut.

**Risk.** Fynd 1 ser alla i varje lagspel: fem kloner per lag, och varje nytt huvud bara i det ena
laget. Fynd 2 ser den som går in i ett rum strax efter att sidan laddats, tydligast mitt i en runda:
i upp till två sekunder ser fienden ut som de egna. Inget kraschar, och ingen fråga till rummet
ändras.

**Bevis.**

- **Tester:** sidans 316 gröna och 1 ignorerat (granskning 0094); med mina 318 och 3. Mina två
  ignorerade faller med `--include-ignored`. fmt rent; clippy med testerna och för wasm32 rent.
  Grenen rör varken reglerna eller rummet; dem körde jag inte.
- **Konformans:** alla 68 Arena-fall ok, 0,000 % skillnad, med `arena.wasm` byggd av
  `tools/build_modules.sh arena` från grenens huvud och en `vy-cli` byggd tidigare (grenen ändrar
  inget under `crates/`). `klader-*` kostar 52 %, lagspelens dyraste fall 78 % (`ielden`).
- **Figurfilen:** de 36 gamla formerna, nära och på avstånd, är byte för byte de i `smasaker`, på
  samma nummer, och de sex gamlas tabellrader är oförändrade. De gamla tillverkarna har bara fått
  nya grenar för nya sorter. Körs skriptet nu utan `--again` behåller det alla 56 och bygger inga.
- **Byggordningen** (mitt gröna test): kartan är uppe efter 55 frames, granaterna efter 135,
  matchens fraktioner efter 182–183, allt utom de andra banornas egna efter 444, med och utan
  fraktioner lika. Fraktionerna håller alltså tillbaka ljuden högst 48 frames när sidan är i ett
  rum; i menyn ingenting.
- **Former:** den tyngsta nya agenten (cyborgen med visir) är 32 244 trianglar nära, den tyngsta
  gamla 27 218 (+18 %); på avstånd 13 582 mot 12 186. Största uppladdningen 142 412 byte (huvudet
  med horn) mot 129 560 förut.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen ny import. Grenen rör varken `SPEC.md`,
`docs/SPEC-fryst.txt`, `docs/ABI-*`, Hopp eller 3D-facit.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Agenten i varje läge | Lagspel med fraktioner: fel, fynd 1. Sist kvar: de sex som förut, spelaren blå (grenens test). Klient som inte är med i ett rum: `faction_of_team` ger ingen fraktion, alltså de sex. En figur som byter lag får det nya lagets fraktion i samma bild (läst; reglerna byter aldrig lag, laget är platsens udda eller jämna nummer). |
| Reserven i `Three::body` | En fraktions agent ritas hel: varje agent har alla tolv delar, så en del som saknas hämtas aldrig från någon annan. Fel reserv: fynd 2. Huvudet under hjälm: en agent som ritas hel har sitt eget bara huvud, eller sitt huvud när det är samma form (vilda håret); jag ritade barbarerna med hjälm och det ser rätt ut. Delar på avstånd: hämtas från samma agent som de nära. |
| Armarna i förstaperson | Spelarens fraktions agent, med samma reserv som kroppen (`held`, `ridden`). I `granatkastare`, `ielden`, `napalm` och `stridsrop` är det agent 0:s armar: fynd 2 och 6. |
| Byggordningen | Inget kartan eller granaterna behöver kommer senare än förut (testet ovan). `worn` är ändligt, högst fyra agenter, och kan inte svälta ljuden eller musiken; vid ny match med nya fraktioner är de oftast redan byggda. I spel byggs en del per frame som förut; den största delens uppladdning debiteras omkring 7 % av en bild. Fel ordning: fynd 3. |
| Storleken | Fynd 5. |
| Figurfilen | `kept()` ger de gamla formerna byte för byte. Kontrollen är för svag och en ändrad tillverkare märks inte: fynd 4. Formerna: de fem bilderna och sju egna (det andra laget, och med hjälmar) ser ut som texten säger på 800×600; huvudena på avstånd har jag bara sett små. |
| Testerna | Testerna över alla agenter (`tests18`, `tests.rs`, `review_0085`) prövar alla sexton: delarna, formerna på avstånd (högst 7/10), hjälmen och ögonen, ytor i ett plan, kängan; filen läses till slutet. Men inget test ritar ett lag i en fraktion: fynd 6. |
| Laddtid och minne | Se Bevis. Linjärt minne 120–123 sidor i alla fall. |

## Fynd

**1 (måste). Ett lag bär bara en av fraktionens två agenter.**

- `agent_of_faction` väljer agent efter `i % TO_A_FACTION`, platsen modulo två. Men reglerna sätter
  figuren på plats `i` i lag `i % 2` (`State::seat`), så alla i ett lag har samma rest: det första
  laget bär bara fraktionens första agent, det andra bara dess andra. (De sex gamla klarade sig för
  att tre och två inte har någon gemensam delare.)
- Så syns aldrig huvan, hornen, diademet, andningsskyddet och visiret i det första laget, och aldrig
  mörkerglasögonen, vilda håret, luvan, gasmasken och halvplåten i det andra. De fem `klader-*`
  visar två figurer av samma agent, fast fallens texter säger "mörkerglasögon och huva" och så
  vidare, och `EXEMPEL.md` säger att laget bär dem "i tur och ordning".
- Rättning: `(i / 2) % TO_A_FACTION`, platsen bland lagets. Det beror bara på platsen, så granskning
  0085 fynd 5 (kläderna står kvar när någon går) håller. De fem `klader-*` ritas om.
- Test: `review_0099_each_team_wears_both_of_its_faction_s_agents`, ignorerat: i alla 20 par av
  fraktioner bär varje lag bara en agent.

**2 (bör). Medan fraktionernas delar byggs ritas båda lagen som det blå lagets första.**

- `Three::body` ritar en fraktions agent som inte är uppe som fraktionens första, och är inte heller
  den uppe som agent 0, oavsett lag. Förut ritades det röda laget som agent 3, vars delar kommer med
  kartan (`first_parts`). `body` vet inte figurens lag.
- Sidan kan gå in i ett rum när kartan är uppe (frame 55); matchens fraktioner är uppe vid frame
  182–183, senare om bilder varit tunga (`spare_until`). I menyn byggs fraktionerna först efter
  ljuden och musiken, omkring elva sekunder in. Går spelaren in före det ser fienden, lagkamraterna
  och spelarens egna armar ut som det blå lagets första i upp till två sekunder. Vid matchens början
  står lagen i var sin ände under frysningen, men den som går in mitt i en runda ser det.
- Det syns i guldbilderna: i `granatkastare`, `ielden` och `napalm` bär infiltratörerna agent 0:s
  blå kläder, och i `stridsrop` har barbaren agent 0:s handskar.
- Rättning: reserven är lagets första agent (0 eller 3), som `three::agent` vet; till exempel låt
  `agent` ge båda, eller ge `body` lagets första.
- Test: `review_0099_the_other_team_is_not_drawn_in_the_blue_side_s_clothes_while_its_own_load`,
  ignorerat: med kartan uppe ritas alla nio andra i agent 0:s bröst, inget i agent 3:s.

**3 (bör). Byggordningen bygger först det ingen bär.**

- I lagspelen bär ingen de sex gamla, men deras övriga delar (47 uppladdningar) ligger före
  granaternas eld och sot och alltså före `worn`. Matchens fraktioner kunde vara uppe 47 frames
  tidigare, och så mycket kortare blir tiden i fynd 2.
- I Sist kvar bär ingen de tio nya, men deras 119 delar ligger i `jobs` före alla agenters former på
  avstånd. De sex gamlas former på avstånd, som granskning 0087 fynd 1 gav för att tornet på Staden
  skulle rymmas i en bild, är uppe vid uppladdning 333 i stället för omkring 214 (333 minus 119).
  Formerna på avstånd är `dear` och väntar i tunga bilder (`hold`); de nya delarna är det inte och
  byggs där.
- I lagspelen kommer matchens agenters former på avstånd efter de sex gamlas och upp till åtta andra
  agenters (uppladdning 403–451); fram till dess ritas de på avstånd med sina nära delar.
- Rättning: bygg efter vad matchen bär. I lagspelen `worn`, nära och på avstånd, före de sex gamlas
  övriga; i Sist kvar och utanför ett rum de nya efter de sex gamlas former på avstånd.
- Test: `review_0099_the_factions_come_after_the_map_and_the_grenades`, grönt: det visar ordningen
  som den är, och att kartan och granaterna inte blev senare.

**4 (bör). `kept()` jämför tabellens nummer, inte formerna.**

- Formerna numreras efter första användning. Byter en gammal agent till en ny sort som ingen annan
  bär, till exempel ett annat bröst, får den nya sorten samma nummer, tabellen är densamma, och
  `kept()` behåller den gamla formen utan ett ord. Jag prövade det i Python mot skriptet utan att
  skriva filen: agent 2 med ett nytt bröst behåller form 17 ur filen.
- Ändras en tillverkare, gammal eller ny, utan `--again` står filen kvar som den var, också det utan
  ett ord. `--again` bygger alla 56 (det tar länge), så en enda form går inte att bygga om.
- Inget test eller verktyg prövar att filen är vad skriptet gör (princip 2). Rättning: spara varje
  forms nyckel, eller en kontrollsumma av nyckeln och tillverkarens källkod, bredvid filen, och bygg
  om just de former vars nyckel ändrats.

**5 (bör, och vägen ut är ditt beslut). Sidan är 83 % av taket, och ingen kontroll säger till.**

- 6 958 194 av 8 388 608 byte; 1 430 414 kvar, 17 %. Ett steg till av samma storlek ryms med
  0,17 MB över, två gör det inte.
  Figurfilen 2,71 MB, ljuden 2,06 MB, musiken 1,09 MB och sakerna 0,43 MB är 6,29 MB av sidan.
- Taket fälls först när paketet byggs (`vy-manifest`). `tools/test_modules.sh` har redan ett tak
  för `form.wasm`; ett för `arena.wasm` på till exempel 7,5 MB skulle göra nästa ökning synlig.
- Vägen ut är inte "som ljuden": de ligger också i modulen (`include_bytes!`), och ingen import i
  ABI 1.0–1.5 läser en resurs byte för byte; resurser är bilder och typsnitt som klienten avkodar.
  Det som finns: (a) packa filen i modulen och packa upp den när sidan börjar; `xz -9` ger 1,41 MB
  (52 %), `gzip -9` 2,03 MB, men det kräver en avkodare i sidan och frames att köra den. (b) Hämta
  filen från sidans server med `fetch` (sidan har `net`), vilket gör figurerna beroende av nätet och
  fallen av fler svar. (c) En import som läser en resurs: en 1.x-utökning med hotanalys. Formerna på
  avstånd är 0,77 MB av filen.

**6 (liten). Testerna fångar inte 1–3, och bilderna inte det commit-texten säger.**

- Grenens test i `tests24` kräver bara att lagets agenter är fraktionens och att varje lag har
  någon; `review_0085` sätter nu fraktionerna till inga, så scenens tester prövar bara de sex. Inget
  test ritar ett lag i en fraktion, under hjälm eller i förstaperson.
- `a189d42` säger att fem fall ritas om för att lagen "nu bär sin fraktions kläder, och spelaren ser
  sin fraktions armar". Det stämmer för `trangsel`. De andra fyra slutar vid frame 129–139, före
  frame 182, och visar reserven i fynd 2. När 2 och 3 rättas ritas de om igen.

**7 (liten). Småsaker.**

- De sex gamla ritas fortfarande del för del: en röd agent vars delar inte är uppe är halvt sig själv
  och halvt agent 3 i Sist kvar, det grenen rättade för de nya. Läst, inte prövat.
- `agent_up(0)` och `agent_up(3)` är alltid sanna, eftersom `agents_parts` hoppar över de första
  delarna; ofarligt, för scenen ritas först när kartan är uppe.
- Figurfilen har antalet former i en byte: 112 av 255, plats för 71 nya.
- Den delade målmappen `vy-p7/modules/arena/target` gav mig `arena_rules` från en annan utcheckning
  (fem granatsorter i stället för fyra) och kompileringsfel; jag körde mina tester med en egen.

## Det jag inte prövade

Fönstret och GL-vägen, macOS och Windows. `make_figures.py --again` körde jag inte, så jag vet inte
om skriptet gör de gamla formerna byte för byte i dag; jag läste bara att de gamla tillverkarna inte
ändrats för gamla sorter. Det andra lagets agenter såg jag bara små och i motljus, och med hjälm.
Tio cyborger nära i en bild har jag inte mätt. Fynd 7 och reserven för de sex är lästa. Jag körde
inte reglernas eller rummets tester, `cargo test --workspace` i roten eller prestandagrinden.

## Rekommendation

Rätta fynd 1 och 2, ta bort `#[ignore]` från deras tester och rita om `klader-*` och de fyra
bilderna i fynd 6; slå sedan ihop. Ta fynd 3 och 4 i nästa vända. Bestäm vägen ut i fynd 5 före
nästa steg (fraktionernas vapen), och lägg in taket i `test_modules.sh` nu.

## Efter granskningen

Författaren rättade fynd 1–4. För fynd 5 valde författaren en vakt, och ägaren kan välja en annan
väg. Granskarens fyra tester är gröna, och inget av dem är ignorerat.

- **1.** Agenten väljs efter platsen bland lagets egna, `(i / 2) % 2`. Varje lag bär nu båda sina
  agenter. Fem bilder ritades om för det, `klader-*` bland dem.
- **2.** `Three::dressed` väljer vem en figur ritas som. En fraktions agent ritas som sig själv när
  dess delar är uppe, annars som fraktionens förste, och innan också han är uppe som sidans agent
  från före fraktionerna. Det röda laget ritas alltså inte som det blå medan kläderna laddas.
  Spelarens egna armar väljs på samma sätt.
- **3.** De sex agenternas övriga delar byggs nu efter granaternas eld och rök. Matchens två
  fraktioner kommer därför före dem, och deras delar sedda på håll kommer direkt efter de nära.
  Där ingen bär en fraktion, som i Sist kvar, kommer de sexs delar på håll före fraktionernas
  agenter. Fraktionernas agenter räknas som dyra att bygga i en tung bild, utom matchens två.
  Granskarens test visar nu den nya ordningen. Kartan och granaterna är uppe lika snabbt som
  förut, och ljuden väntar som mest 48 bilder.
- **4.** `res/figurer.keys` listar varje forms nyckel i filens ordning. `kept()` tar bara de gamla
  formerna när nycklarna stämmer, så en agent som bytt sort syns. En ändrad tillverkning syns
  fortfarande inte, och då krävs `--again`. Det står i funktionens kommentar.
- **5.** Författaren beslutade, och ägaren kan ändra det: `tools/test_modules.sh` har ett tak för
  `arena.wasm` på 7 400 000 byte, ungefär 1 MB under gränsen. Den som går över taket får veta att
  utrymme måste skapas först, till exempel genom att packa figurerna mindre i modulen. Det
  behövs ingen ny import för det.
- **6** står kvar. Commit-texten för `a189d42` går inte att ändra, men bilderna efter rättelsen
  visar fraktionernas kläder och armar.
- **7** står kvar. Det gäller bara läsningen.

Alla 68 Arena-fall är ritade om eller lika. 23 bilder ändrades, eftersom lagen nu bär båda
agenterna och spelarens armar är fraktionens.
