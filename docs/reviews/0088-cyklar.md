# PR #43 – Arena 19: cyklar på Staden

Granskad: `29ff3a8..7905a3d`, ett commit. Jag skrev inte koden och har inte ändrat i den. Mina
tester ligger i `modules/arena/rules/src/review_0088.rs` (nio), `modules/arena/src/review_0088.rs`
(elva) och `crates/vy-room/tests/arena.rs` (ett); en rad i varje `lib.rs` tar in dem. Tretton är
gröna och åtta ignorerade: de visar fynd 1–7.

**Dom.** Slå inte ihop förrän fynd 1 är rättat. Reglerna håller: jag hittade inget sätt att fuska
till sig något med cykeln.

- **Måste före merge:** en cykels riktning och färg går inte över tråden. På varje sida står alla
  cyklar på marken åt samma håll och är blå. "Åtta cyklar i sex färger" och "vänd längs gatan"
  stämmer i rummet men syns inte hos någon spelare (fynd 1).
- **Bör:** i en vy som kostar mycket (tornet på Staden) byggs cyklarna aldrig. Den som cyklar ser
  sina händer runt ett styre som inte finns, och de andra sitter i luften (fynd 6).
- **Liten:** cykeln i förstaperson blinkar i fel färg när man sätter sig (2). En cykel försvinner när
  den som cyklar lämnar rummet (3). Ctrl på cykeln skickar ett drag fyra gånger i sekunden (4).
  Rummet ger den som cyklar väst och granater som sidan aldrig ber om (5). Noteringens förklaring av
  `granden` stämmer inte, och två bilder visar inte det de säger (7).
- **Ägarens beslut:** en cykel åker som en människa går, lika fort åt sidan och baklänges (8).

**Vad ändrades.** Staden får åtta cyklar som ligger på marken som vapen gör. Spelaren tar en med E,
åker 8 m/s, skjuter inte, duckar inte och tar inga vapen. Den kliver av med E, G eller ett vapen i
handen, och den som slås ut lämnar cykeln där den föll. Cykeln och den som cyklar är formade och
ritade, och i förstaperson syns styret. Tråden har version 15 och plats för 80 saker på marken.

**Spec-id som berörs.** Inga ändras. SPEC-5.3.3 och SPEC-12.2.4 gäller budgeten (fynd 6 och
måtten nedan). SPEC-4.1.4: sidan är 5 194 796 byte, och gränsen är 8 MB. Rummet är 1 022 704 byte.

**Risk.** Fynd 1 gör att det nya ser fel ut för alla spelare: färgerna saknas och cyklarna står
tvärs över gatorna. Fynd 6 gör cyklarna osynliga där sidan sparar. Inget kraschar. Rummet och
modulen ger samma bytes.

**Bevis.**

- **Tester:** i `modules/arena` är sidans tester 261 gröna och 6 ignorerade, och reglernas 225
  gröna och 2 ignorerade (grenens 256 och 218, och mina). fmt och clippy `--all-targets -D
  warnings` är rena. `vy-room` har 21 gröna tester i `arena`. Stadens ikappkörning kostar högst
  54,2 M, och gränsen är 60 M. Arbetsflödena väntar på version 15.
- **Konformans** (grenens `arena.wasm`): alla 60 Arena-fall är ok. Det dyraste är 99 %
  (`stadentornettrangsel`, frame 120), och de tre nya fallen ligger på 67, 69 och 65 %, som
  noteringen säger. `staden` skiljer sig 0,082 %, se fynd 7.
- **Egna fall** (i en egen rot under `/tmp`, inte incheckade): tornet med tre cyklister intill
  98 %, och med spelaren på cykel också 98 %. Höjden med fyra cyklister 66 %, gatan 64 %. Över 400
  frames i tornet med cyklister når det 99,6 %. Cyklar gör alltså ingen frame dyrare än tornet.
  Men i tornet byggs de inte (fynd 6). När de byggs först (blicken ner mot golvet, sedan ut över
  staden) blir det 102 % efter 330 frames. Utan cyklister blir samma rörelse 107 %: det är tornets
  rest från granskning 0087 och kommer inte från cyklarna.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad. Ingen ny import. Grenen rör varken `SPEC.md`,
`docs/SPEC-fryst.txt`, `docs/ABI-*`, något under `crates/`, Hopp eller 3D-facit.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Fusk | Håller. Två spelare skickar påhittade inputs i alla ordningar genom nio spel: drag bakåt i tiden, skott, kast, knivhugg, varje plats i handen, köp, släpp, upplock av alla id och övertagande. De ställs ibland vid en cykel och slås ibland ut. Ändå finns alltid åtta cyklar, i sina färger, liggande eller ridna, och aldrig två av en. Den som cyklar skjuter och kastar inget, går högst 512 och duckar inte. Ingen hand är ogiltig, och ingen cyklar in i nästa spel (`review_0088_no_inputs_lose_make_or_misuse_a_bike`: 2 974 inputs på cykel och 5 526 nekade upplock). Farten är högst 512,0 i alla 16 riktningar med varje flagga, också med drag bakåt i tiden (`…_no_faster_than_a_bike_and_never_ducks`). En cykel tas bara inom räckhåll och bara en gång. Den tas inte med en cykels hand, ett köp eller ett övertagande (`…_taken_only_at_it_and_only_once`). Granaten kräver att man kliver av först (`…_fires_stabs_and_throws_nothing`). Undantagen är fynd 3 och 5. |
| 80 saker på marken | Kan inte hända på Staden. Marken rymmer högst 62 vapen och 8 cyklar, och testet såg aldrig fler än 70. Om listan ändå vore full skulle den sak som legat längst tas bort. |
| Bottarna | Spelar som om cyklarna inte fanns. Två rum med samma frö, det ena utan cyklar, ger samma kroppar, händer och vapen på marken var fjärdedels sekund i två minuter (`…_bots_play_staden_as_if_the_bikes_were_not_there`). |
| Tråden | Rätt. Det fullaste svaret är 3 893 av 6 144 byte (även 4 096 hade räckt), och ett svar med 81 saker nekas (`…_the_fullest_answer_has_room_and_no_more_is_read`). Men fynd 1. |
| Rummet | Fyra spelare letar upp var sin cykel, cyklar, kliver av och på och skjuter. Modulen och reglerna ger samma bytes i fem minuter, alla fyra cyklade och det dyraste anropet kostade 1,6 M (`review_0088_the_module_and_the_rules_give_the_same_bytes_with_riders_on_staden`). |
| Sidan | Den gissar rätt när rummet säger nej: den som inte fick cykeln står till fots igen, och kniven fungerar (`…_takes_the_room_s_no_to_a_bike`). Tangenterna gör på sidan vad de gör i rummet (`…_keys_on_a_bike_do_on_the_page…`). Den som cyklar visar ingen mynningsflamma eller knivhugg, eftersom den inte håller något. Fynd 2, 4 och 5. |
| Ritningen | Pedalerna är högst 3,5 cm från fötterna hela varvet runt (`…_the_pedals_go_round_with_the_feet`); grenens test såg bara vevarna i grundläget. Huvudet är högst 14 cm från reglernas huvud när blicken ligger inom en halv radian, och aldrig längre bort än hos en stående figur (`…_a_rider_s_head_is_where_a_shot_looks_for_it`). Sidan vrider cykeln rätt så fort den får veta riktningen (`…_drawn_along_the_way_the_rules_have_it`). Fynd 1, 2 och 6. |
| Byggordningen | Inget före cyklarna har flyttats: alla fall utanför Staden ger samma bild som förut. Det som kommer efter cyklarna, Stadens kjolar, kommer sex frames senare: nya `granden` efter 135 frames är pixel för pixel gamla `granden` efter 129. Cyklarna kommer upp i tid på gatan, men aldrig i tornet (fynd 6). |
| Guldbilderna | Se fynd 7. |

## Fynd

**1 (måste före merge). En cykels riktning och färg går inte över tråden.**

- Det här är grenens huvudsak, och det syns inte. En cykel på marken har riktningen i `mag` och
  färgen i `spare`, och sidan ritar den med dem. Men `wire::write_view` skickar bara id, sak, vem
  och plats för saker på marken. `read_view` sätter resten till 0.
- För spelaren står varje cykel på marken åt samma håll och är blå. `stadencykel` säger "vänd längs
  gatan", men cykeln står tvärs över gatan. I `staden` står en blå cykel tvärs över huvudgatan.
  Sidan sätter spelaren på en blå cykel, och färgen byts när rummet svarar.
- Rättning: skriv `mag` och `spare` för varje sak på marken. Det blir två byte per sak; det fullaste
  svaret växer då till 4 053 byte. Version 15 räcker, eftersom ingen sida med 15 har släppts. Gör
  sedan om bilderna där en cykel syns: `stadencykel`, `stadencyklar`, `stadencyklister`, `hojden`,
  `stadentrangsel` och `staden`.
- Test: `review_0088_a_lying_bike_s_way_and_paint_go_over_the_wire` (reglerna) och
  `review_0088_the_page_gets_on_a_bike_in_the_paint_the_room_gives_it` (sidan), ignorerade.

**2 (liten). Cykeln i förstaperson målas efter rummets hand.** `Three::ridden` tar färgen från
rummets hand. Från att spelaren sätter sig tills rummet svarar ritas styret därför i den första
färgen (blått). Ta `c.hand`. Test: `review_0088_the_bike_one_rides_is_drawn_in_its_paint_at_once`,
ignorerat.

**3 (liten). Den som lämnar rummet på en cykel tar den med sig.** `State::leave` (och tidsgränsen
för en sida som slutat fråga) tömmer platsen, och cykeln är borta resten av spelet. Den som slås ut
lämnar cykeln (`fall_from`), och den som går bör göra detsamma. Test:
`review_0088_a_rider_who_leaves_leaves_the_bike`, ignorerat.

**4 (liten). Ctrl på cykeln skickar samma drag fyra gånger i sekunden.** Rummet tar ingen duck från
den som cyklar. Då ser `Client::keys` att rummet inte gör det tangenterna ber om, och säger draget
igen var 250:e ms. Det blev 12 drag på tre sekunder, mot 1 till fots. Jämför med den duck som
rummet tar. Test: `review_0088_ctrl_on_a_bike_is_said_once`, ignorerat.

**5 (liten). Rummet ger den som cyklar väst och granater, men sidan ber aldrig om dem.**
`State::pick` nekar den som cyklar bara vapen. `Client::drop_near` erbjuder inget, med kommentaren
"One who rides takes up nothing". Den som skriver en egen sida kan samla väst och granater i 8 m/s.
Bestäm vilket som gäller och gör de två lika. Test:
`review_0088_what_the_room_gives_one_who_rides_the_page_asks_for`, ignorerat.

**6 (bör). I en vy som kostar mycket byggs cyklarna aldrig.**

- I Sist kvar bygger sidan inget dyrt efter en frame med mer än 260 000 trianglar (`Three::hold`),
  och cyklarnas sex former räknas som dyra.
- I tornet med tre cyklister intill (mitt fall, 160, 250 och 400 frames) syns spelarens händer, men
  inget styre. De andra sitter på ingenting, och ingen cykel står på marken. På gatan är cyklarna
  uppe inom 129 frames.
- Rättning: bygg cyklarna även när sidan håller igen, när någon i närheten cyklar. Eller rita den
  som cyklar till fots tills cykeln finns. Mät sedan tornet med cyklarna byggda.
- Test: `review_0088_a_bike_ridden_is_drawn_in_a_view_that_costs_much`, ignorerat.

**7 (liten, text och bilder).**

- Förklaringen av `granden` stämmer inte. Rummets svar är samma byte för byte som förut, utom de
  åtta cyklarna, och bottarna gör samma sak (`…_the_room_of_the_town_s_cases_is_the_same_but_for_the_bikes`).
  Bilden ändrades av att Stadens kjolar (skuggan längs väggarnas fot) kommer sex frames senare. Nya
  `granden` efter 135 frames är gamla efter 129, pixel för pixel.
- `staden` borde också ha ändrats: där syns nu en cykel. Fallet går igenom med 0,082 %, och
  gränsen är 0,1 %.
- `stadencykel` säger "nyckeln som tar den", men spelaren står 3,1 m från cykeln. Räckvidden är
  1,2 m, så ingen tangent visas. Test: `review_0088_the_bike_case_stands_the_player_at_a_bike`,
  ignorerat.

**8 (ägarens beslut). En cykel åker som en människa går.** Den åker 8 m/s åt alla håll, också åt
sidan och baklänges (mätt i 16 riktningar). Den ritas vänd dit spelaren tittar, så den glider i
sidled och vrider sig på stället med musen. Reglerna behandlar den som cyklar som en figur, så
inget hindrar en cykel i trappor och hus. Den ritade cykeln är 1,8 m lång och reglernas figur 0,6
m, så framhjulet går in i väggar. Om cykeln ska styras som en cykel är ägarens beslut.

## Det jag inte prövade

Riktiga fönster (GL), macOS och Windows: jag körde bara konformansen headless på Linux. Jag körde
inte `cargo test --workspace` i roten, `tools/test_modules.sh` eller prestandagrinden; bara
`vy-room`, Arenas två paket och `spec_trace`. Trappor, tornet och hopp från höjden på cykel har jag
inte cyklat i reglerna; mina fall flyttar spelarna dit. Ljudet och tangenttipset har jag läst i
koden men inte hört eller sett. Den gamla sidans kostnad i tornet byggde jag inte, så skillnaden
98 → 99 % har jag inte mätt själv. De tio tingens former är byte för byte som förut, och cykelns är
2 976 och 454 trianglar; det kontrollerade jag med ett skript, inte med ett test.

## Rekommendation

Rätta fynd 1 och gör om bilderna. Ta sedan bort `#[ignore]` från mina tester för de fynd som rättas.
Fynd 6 bör tas i samma vända. Fynd 2–5 och 7 kan tas nu eller senare, och fynd 8 är ägarens.

## Efter granskningen

Rättat av författaren i grenen, och granskarens tester för fynd 1–7 är inte längre ignorerade:

- **Fynd 1.** Varje sak på marken har med sig `mag` och `spare` över tråden (två byte till; det
  fullaste svaret är 4 053 av 6 144). Cyklarna står åt sitt håll i sin färg hos alla. Bilderna där
  en cykel syns är gjorda om: `stadencykel`, `stadencyklar`, `hojden`, `stadentrangsel` och
  `staden`. Granskarens test av det fullaste svaret räknar nu en sak som 18 byte.
- **Fynd 2.** Cykeln i förstaperson målas efter sidans egen hand.
- **Fynd 3.** Den som lämnar rummet på en cykel lämnar den där den var (`State::unseat`).
- **Fynd 4.** Sidan ber inte om en duck på cykeln, så draget sägs inte om och om igen.
- **Fynd 5.** Den som cyklar tar inte upp något alls i rummet, som sidan.
- **Fynd 6.** Cyklarna byggs också när sidan håller igen, om någon cyklar (`Three::ridden`, som
  sidan sätter). Granskarens test sätter den som sidan gör. Tornet med tre andra intill är
  fortfarande 99 %.
- **Fynd 7.** Noteringen förklarar `granden` som granskaren fann. I `stadencykel` står spelaren
  inom räckhåll och ser ner på cykeln, och tangenten syns.
- **Fynd 8** (ägarens beslut). Jag föreslår att ägaren låter det vara så här tills vidare, och att
  en cykel styrs mer som en cykel (full fart bara framåt, långsamt åt sidan och bakåt) när
  rörelserna görs om med sprint och glidning: det kräver att rummet och sidan räknar farten av
  riktningen mot blicken på samma sätt, och det hör till det arbetet.
