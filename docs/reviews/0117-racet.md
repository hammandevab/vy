# Grenen racet – Arena 32: Racet, sex cyklar med två på var, åtta varv på Virveln

Granskad: `fbad2d4..29a4a9a`, fyra commits ovanpå main: `6ade43b` (reglerna), `ede4433` (sidan),
`62c9203` (bilderna) och `29a4a9a` (dokumenten). Jag skrev inte koden och har inte ändrat i den.
Mina tester ligger i `modules/arena/rules/src/review_0117.rs` (elva) och
`modules/arena/src/review_0117.rs` (ett). En rad i varje `lib.rs` tar in dem. Sex är gröna och sex
ignorerade: de visar fynd 1, 2, 4, 5, 6 och 7.

**Dom.** Slå ihop när fynd 1 och 6 är rättade och fynd 2 och 3 har ditt beslut. Det du bad om
finns: två på varje cykel, en förare som styr, hoppar och boostar och en passagerare som skjuter,
plockar saker och köper för pengar som hittas. Sex cyklar, åtta varv, och den som först går i mål
vinner. Ingen kommer runt en port. Bron, hoppet och genvägen ligger alla inom portarna. Ett lopp
fastnar inte. Rummet blir detsamma framräknat i ett svep som en millisekund i taget, också med
människor i det. Storleken, bildbudgeten, rummets bränsle och alla 108 Arena-fall håller. Men:

- **Bör:** genvägen lönar sig varje varv, också utan pengar till tullen (fynd 1). Ett jaktskal som
  avfyras i genvägen spränger bredvid den egna cykeln (fynd 6).
- **Ditt beslut:** raksträckorna är fria siktlinjer på upp till 132 m, och banan är tre gånger så
  öppen som Staden (fynd 2). Bottarna är 7,5 % långsammare än en människa på varje raksträcka
  (fynd 3).
- **Liten:** tullen går att köra förbi på däcken (4). Vid målfoto vinner den lägsta cykelns nummer
  (5). Cyklarna tappar ekrarna vid 9 m (7). Kvarglömt (8).

**Vad ändrades.** Spelet `mode::RACE` med reglerna i `race.rs` och bottarna i `race_bot.rs`. Banan
Virveln (`virveln.rs`, skriven av `tools/virveln.py`): en oval om 160 × 80 m med doserade kurvor,
bro och tunnel, och en genväg med tull. Ett rum har 12 platser i stället för 10, och tråden är
version 30. På sidan finns menyn, HUD:en, passageraren på pakethållaren och butiken. Två nya
bilder, tema 12, nio nya fall och sex omritade menybilder.

**Spec-id som berörs.** Inga ändras.
- SPEC-4.1.4: `arena.wasm` är 7 323 887 byte, byte för byte som författarens. Det är 76 113 byte
  under taket 7 400 000.
- SPEC-12.2.4: det dyraste fallet är som förut `stadentornettrangsel`, 99 %.

**Risk.** Fynd 1 är det en spelare lär sig först, och det gör rättvisan i fynd 3 till en fråga om
vem som vet. Fynd 6 skadar den egna föraren på den väg som lönar sig mest. Under storlekstaket finns
1 % kvar: nästa bana eller nästa spel får inte plats utan att något krymper.

**Bevis.**

- **Tester:**
  - Reglerna: 495 gröna och 10 ignorerade med mina (489 och 5 utan).
  - Sidan: 356 gröna och 2 ignorerade med mitt (356 och 1 utan).
  - Med `--ignored` faller mina sex.
  - fmt är rent, och clippy med testerna (`-D warnings`) är rent.
- **Rummet:** `vy-room`s 22 Arena-tester är gröna.
  - Racet: det dyraste anropet kostar 7,50 miljoner bränsle. Att komma ikapp 10 s kostar högst
    30,1 miljoner av 100 (27,4–30,1 i tre rum).
  - De andra spelen med 12 platser: Kanalens fem rum kostar 273 miljoner tillsammans (gränsen är
    309), och Staden högst 50,7.
  - Regelmodulen är 1 197 849 byte (taket är 4 MB) och tar 30 sidor minne, 1,97 MB av 16.
- **Konformans:** alla 108 Arena-fall är ok.
  - Avvikelser: `staden` 0,042 %, `stadencyklar` 0,042, `stadentornet` 0,020 och `nekad` 0,016.
    Resten är 0,000.
  - Virvelns nio fall kostar 48–84 %. Dyrast är `virvelnkurvan`, 84 % i bild 104, när banan just
    kan ritas. De sista bilderna kostar 30–68 %.
- **Menybilderna:**
  - I fliken Spela har Racet tillkommit, och raderna är 18 px.
  - I Eget rum och pausmenyn är Racet en rad om 28 px, och kryssrutorna har flyttat ner lika mycket.
  - I Eget rum står också Fabriken i banlistan. Sidan har ritat den sedan Arena 28: pausens
    semantiska träd på main har den. Den gamla guldbilden saknade den inom gränsen 0,1 %
    (0,044 %). Inget annat har ändrats.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen ny import, bara en ny version av tråden
och två bitar i `join`. Grenen rör inte `SPEC.md`, `docs/SPEC-fryst.txt`, `docs/ABI-*`, Hopp
eller 3D-facit. Inga varumärken syns i spelet. Mario Kart, Daytona och NASCAR nämns bara i
anteckningen och i en kommentar i `race.rs`.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Ägarens önskemål | Två per cykel, förare och passagerare, 8 varv, 6 cyklar, boost, hopp, pengar, butik och vapen: ja. Varje del har ett test hos författaren (`tests32`). |
| Genvägar förbi portarna | Nej. Bortom båda ändarna av varje port står något högre än en cykel når (4,3 m från bron): läktare, tält eller mur. Varje port är 4 m djup, och en boostad cykel går 1,68 m på ett slag (grönt). Bron och hoppet ligger mellan port 4 och 5, och genvägen går genom port 6. Men se fynd 1 och 4 om tullen. |
| Fastnar ett lopp? | Nej. Efter tio minuter vinner den som kommit längst, och nästa lopp börjar. Går alla ut blir rummet tomt och väntar, och nästa som kommer in får ett nytt lopp (grönt). Ingen bott fastnade i fyra lopp (grönt). |
| Öppna ytor | Fynd 2. Ingen ser tvärs över innerplanen (grönt). |
| Når bottarna allt? | Ja. I fyra lopp tog de bron 106 gånger och tunneln 80, och ingen fastnade. När en cykel körde åtta varv hade de andra bottarnas minst sju (cykel 0, vars passagerare satt still, sex eller sju). Genvägen tog de 16 gånger av 192, alltid med pengar (fynd 1). Av mynten ligger bara tunnelns sju inom en meter från deras linje. |
| Skuggor och ljus | Täta: `tests18` och `review_0087` frågar Virveln också, och de är gröna. Trappstegen saknar kjolar, men inget läcker där testerna frågar. |
| 925 tusendelar | Fynd 3. |
| Människa som förare med en bott bakom | Vinner 7 av 16 (anteckningen säger 8 av 16 med samma frön). |
| En ensam människa | Bottar fyller elva platser, och människan kör cykel 0 eller sitter bakom en bott. När hon går blir rummet tomt (grönt). |
| Rummet med 12 | Se Bevis. Andra spels tester ändrades bara där platserna räknas (`SLOTS` till `SIDES`), där listor av banor och teman fick Virveln, och för att hoppa över Virveln där testet behöver bottarnas gitter. Inget försvagas för de gamla banorna. Granskningstestet för stegen varje millisekund hoppar över racet. Mitt test täcker det med fyra människor som styr bakåt i tiden, hoppar, boostar, skjuter, köper och använder saker (grönt). |
| Ritningen på kort håll | Fynd 7. |
| Namn | Originella. Bottarna Ventil och Pedal, sakerna olja, mina, jaktskal, sköld, nitro, pengapåse och åska. |

## Fynd

**1 (bör). Genvägen lönar sig alltid, också utan pengar.**

- Jag körde från bakrakan förbi tunneln till port 7 som bottarnas bästa förare:

  | Väg | Tid |
  | --- | --- |
  | Genom kurvan | 8,70 s |
  | Genom genvägen, betalt | 6,60 s |
  | Genom genvägen, utan pengar (slir i 1,3 s, 30 i skada) | 7,50 s |

- Den som vet tar alltså genvägen varje varv. Bottarna tar den bara när cykeln har 250, och de
  köper för pengarna var tredje sekund. I fyra lopp med bara bottar tog de den 16 gånger av 192.
- Med samma testspelare som tar genvägen varje varv vinner människan 11 av 16 lopp i stället för 7.
- Rättning: låt tullen utan pengar kosta mer än genvägen sparar, till exempel en bom som stoppar
  cykeln i 3 s. Låt sedan bottarna ta genvägen när den lönar sig.
- Test: `review_0117_the_shortcut_without_money_is_no_faster_than_the_turn`, ignorerat.

**2 (ditt beslut). Virveln är den öppnaste banan.**

- Jag mätte som granskning 0108: platser 3 m isär och par 30 m eller mer isär. Av paren ser 15,0 %
  varandra, öga mot öga.
  - Det är 19 762 par av 131 841. 890 linjer är över 100 m.
  - Den längsta är 132 m, längs framrakans inre kant från västra kurvans dosering till östra.
  - Staden har 5,4 %, Fjället 1,15 % och Djungeln och Skärgården 0,00–0,01 %.
- Innerplanen skymmer det tvärs över (grönt). Varje raksträcka är däremot en fri fil om 12 × 120 m,
  in i båda kurvorna. Genvägen är rak från mynning till mynning: från västra kurvans södra del ser
  man genom den till bakrakans slut, 67 m (53 linjer över 60 m).
- En oval à la Daytona är öppen. Du har sagt nej till stora öppna ytor att skjuta över.
- Bottarna skjuter bara inom 35 m. En människa med automatkarbin skjuter längre.
- Förslag, om du vill stänga den: något mitt på raksträckorna som bryter linjen, till exempel
  reklamskyltar på pelare, en rad däck i en chikan eller en andra bro på framrakan.
- Test: `review_0117_virveln_is_no_more_open_than_staden`, ignorerat. Det håller Stadens 5,5 %.

**3 (ditt beslut). Bottarna kör 925 tusendelar av en människas takt.**

- Jag lät en spelare köra cykel 0 i 16 lopp (frö 20–35) mot medelsvåra bottar:

  | Spelare | Vann | Cykel 0 föll per lopp | En bottcykel föll |
  | --- | --- | --- | --- |
  | Förare som bottarnas bästa, en bott bakom (författarens) | 7 av 16 | 4,1 | 3,2 |
  | Samma, med genvägen varje varv | 11 av 16 | 4,4 | 3,4 |
  | Passagerare bakom en bott, missar aldrig inom 50 m | 11 av 16 | 1,3 | 4,4 |

- Skotten avgör, som författaren säger. Den som faller minst vinner.
- Att bottarna är långsammare är rimligt för att en människa ska vinna ungefär hälften. Men det syns:
  på varje raksträcka går människan 8 % fortare än varje bott.
- En riktig människa styr sämre än testspelaren. Hon vet å andra sidan om genvägen, mynten och
  sakerna, och då vinner hon de flesta loppen.
- Förslag: lika takt, och en bott som saktar in när den leder före människorna och skyndar på när
  den ligger efter (som i spelen racet liknar). Eller behåll 925 och mät igen när fynd 1 är rättat.
- Test: `review_0117_who_wins_against_the_bots`, grönt. Det skriver ut tabellen.

**4 (liten). Tullen går att köra förbi på däcken.**

- Tullen är filen mellan portalens två stolpar, x −51 till −46. Stolparna står på däcken bredvid
  filen. Däcken är en meter höga, och en cykel hoppar upp på dem: från filen landar den på
  (−45,40; 15,00), en meter upp.
- På östra däcken, med mitten högst tio centimeter utanför filen, passerar cykeln stolpen med fem
  centimeters marginal och är aldrig i tullen. Den betalar inget och slirar inte.
- Fönstret är smalt. Det räcker för den som letar.
- Rättning: låt tullens ruta ta med däcken (x −52 till −45). Eller räkna tullen när cykeln korsar
  portalens linje, som mynten räknas längs vägen.
- Test: `review_0117_nobody_rides_past_the_toll_on_the_tyres`, ignorerat.

**5 (liten). Vid målfoto vinner cykeln med lägst nummer.**

- `race_beat` går igenom cyklarna i nummerordning och avslutar loppet vid den första som är i
  målporten. Två cyklar som kommer i mål på samma slag (en tiondels sekund, 1,2 m) avgörs därför av
  sina nummer.
- I testet ligger cykel 3 en och en halv meter längre över linjen, men cykel 0 vinner.
- Cykel 0 är den förste som kom in i rummet.
- Rättning: ta alla som går i mål på slaget, och låt den som kommit längst förbi linjen vinna.
- Test: `review_0117_in_a_close_finish_the_one_first_over_the_line_wins`, ignorerat.

**6 (bör). Ett jaktskal som avfyras i genvägen spränger vid den egna cykeln.**

- Skalet flyger först mot linjens punkt efter den närmaste (`line_after`). I genvägen ligger den
  punkten i västra kurvan, bakom däck och tält.
- Skalet träffar däcken bredvid filen genast, två meter från den egna cykeln. Det tar 38 av förarens
  100.
- Bottarna använder skal var som helst när de inte leder. Människor tar genvägen varje varv (fynd
  1).
- Rättning: låt skalet följa cykelns egen väg (`CUT` och `BRIDGE` med `way_at`), eller ta första
  punkten som syns (`shot::clear`).
- Test: `review_0117_a_shell_fired_in_the_shortcut_leaves_its_own_bike_whole`, ignorerat.

**7 (liten). Cyklarna tappar ekrarna vid 9 m.**

- I racet ritas en cykel i sin form på håll från 9 m och en figur i sin från 7 m. Formerna på håll
  är gjorda för 18 m och 12 m.
- En cykels hjul på håll är bara ett däck: ingen fälg, inget nav och inga ekrar.
- Jag ritade samma pack två gånger med cyklarna 0,6 m längre bort i den andra. På 9 m är ett hjul
  ungefär femtio pixlar brett i ett fönster 1 280 pixlar brett. Ekrarna och den blanka fälgen
  försvinner tydligt när cykeln passerar 9 m.
- Figurerna vid 7 m skiljer sig nästan inte.
- I ett lopp passerar cyklarna i packet 9 m hela tiden.
- Rättning: en form på håll med fälg och ekrar som en skiva med en bild, eller ett mellanläge.
  Mät bilden igen; i dag kostar Virvelns dyraste 84 %.
- Test (sidan): `review_0117_a_bike_drawn_far_in_a_race_keeps_its_spokes`, ignorerat.

**8 (liten). Kvarglömt.**

- **Sakerna:**
  - Föraren kan också använda cykelns sak med X. Det står "from either seat" i `client.ability`,
    och `race_use` frågar inte vem det är.
  - EXEMPEL.md och anteckningen säger att passageraren gör det, och förarens rad längst ner nämner
    inte X.
  - Bestäm vem som ska göra det, och skriv det.
- **Oljan:**
  - Oljan känns bara av på racets slag, en gång i tiondelen.
  - Mynt och lådor räknas längs hela vägen sedan förra slaget.
  - En cykel som passerar 1,4–1,6 m från oljans mitt slirar därför eller inte beroende på slaget.
- **Manifestet:** reservtexten säger "Två spel finns". Det var fel redan före grenen, men nu är de
  fem.

## Det jag inte prövade

- Fönstret, GL-vägen, macOS och Windows.
- Jag spelade inte och hörde inte ljuden.
- Bottarnas spel mot en människa mätte jag med skriptade spelare, inte riktiga.
- `vy-room`s tester körde jag med författarens bygge av testet. Det är byggt av samma commit, och
  regelmodulen är byte för byte som min.
- `cargo test --workspace` i roten och prestandagrinden körde jag inte. Arenas arbetsyta körde jag
  helt.

## Rekommendation

- Rätta fynd 1 och 6, och ta bort `#[ignore]` från deras tester.
- Besluta om fynd 2 och 3. Mät fynd 3 igen när fynd 1 är rättat.
- Fynd 4, 5, 7 och 8 kan följa med eller vänta till nästa vända.

## Efter granskningen

Rättat av författaren, i egna commits ovanpå granskningen:

- **Fynd 1 (rättat).** Tullen är en bom. Den som betalar kör igenom i sladdens takt i 2,3 s, den
  som inte kan betala i 4,3 s och tar 30 i skada. Med granskarens prov från bakrakan till port 7:
  kurvan 8,70 s, genvägen betald 8,22 s, obetald 9,60 s (förut 6,60 och 7,50). Testet är inte
  längre ignorerat.
- **Fynd 2 (ombudets beslut: får vara öppnare, men med siktskydd).** Fyra reklampelare, 1,2 m i
  fyrkant och 3,5 m höga, står längs raksträckornas kanter: de yttre 1,6 m från muren (mot den
  kom solen in i sömmen), den inre på däcken. Mätt som granskningen: 14,42 % av paren ser
  varandra (15,0), den längsta linjen är 129 m (132), och 821 linjer är över 100 m (890). En femte pelare mitt på framrakan gav 13,7 %,
  men bottarna fastnade mot den; den togs bort. Testet som håller Stadens 5,5 % är kvar
  ignorerat.
- **Fynd 3 (ombudets beslut: balansen behålls).** Anteckningens 8 av 16 är rättad: granskningen
  mätte 7 av 16 före rättningarna, och efter tullen vann samma spelare 8 av 16.
- **Fynd 4 (rättat).** Tullen tar också däcken en meter på var sida om filen. Testet är inte
  längre ignorerat.
- **Fynd 5 (rättat).** Av cyklarna som går över mållinjen på samma slag vinner den som kommit
  längst över den. Testet är inte längre ignorerat.
- **Fynd 6 (rättat).** Den radiostyrda drönaren (jaktskalet förut, se nedan) flyger till första
  punkten på linjen som den ser, och ser den ingen flyger den rakt fram tills den gör det. Den
  sprängs inte vid den egna cykeln. Testet är inte längre ignorerat.
- **Fynd 7 (lämnas, ombudets beslut).**
- **Fynd 8 (rättat).** Båda på cykeln använder dess sak med X, och förarens rad säger det; en
  människa ensam med en bott bakom ska kunna använda den. Oljan känns längs hela vägen sedan
  förra slaget (nytt test i `tests32`). Manifestets sammanfattning och reservtext säger fem spel
  och dagens banor.

Ägarens tillägg efter granskningen:

- **Byte efter varje varv.** När en cykel går över mållinjen och ett nytt varv börjar byter
  föraren och passageraren plats, människor som bottar. Personen tar med sig namn, bottflagga,
  poäng och det dess sida har skickat; platsen behåller kropp, cykel, det man har i händerna,
  hälsan och cykelns pengar, köp, boostar och sak. Rummets server känner var och en vid den plats
  den kom in på, och reglerna räknar ut var den sitter (`State::seat_of`). I 0,5 s efter bytet
  skjuter, boostar och använder ingen på cykeln något. Sidan säger "Byte! Du kör nu" eller "Byte!
  Du skjuter nu" med ett ljud och låter ögat glida över på 0,4 s. Menyns val är var man börjar.
  Testpersonerna i `against_bots` och `bots_race` här kör när de sitter fram och skjuter (eller
  sitter still) när de sitter bak, och `shoot_true` skjuter från den plats personen sitter på.
  Med bytet vinner en människa som kör som bottarnas bästa och skjuter utan att missa bak 9 av
  16, med genvägen varje varv 4 av 16, och en som börjar bak 13 av 16. Fallen räknas per person.
- **Inget med Mario Kart som förebild.** Jaktskalet är en radiostyrd drönare (en mörk kropp på
  fyra armar med rotorer och en blinkande lampa), och åskan är en störsändare som slår ut kraften
  i alla andras cyklar i 2,5 s. Ägarens citat om banan står kvar i anteckningen, men inte i koden.
