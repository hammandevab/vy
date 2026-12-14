# PR #45 – Arena 19: banorna utan höjd tas bort

Granskad: `f10a73c..abe6060`, tre commits. Jag skrev inte koden och har inte ändrat i den. Mina
tester ligger i `modules/arena/rules/src/review_0090.rs` (sju) och `modules/arena/src/review_0090.rs`
(fyra); en rad i varje `lib.rs` tar in dem. Sex är gröna och fem ignorerade: de visar fynd 1–5.

**Dom.** Slå inte ihop förrän fynd 1 och 2 är rättade. Båda är några rader. Resten håller: de tre
banorna är de enda, varje spel går till sin egen bana och stannar där, och ett gammalt
banummer från en sparad meny eller en sida av version 15 leder aldrig till fel spel.

- **Måste före merge:** det som var målat på marken på Hamnen och Kvarteret målas nu på Kanalen och
  Varvet: gula kajlinjer tvärs över kanalens botten, och gatans streck under fartyget. Bilderna
  `kanalen` och `varvet` visar det redan (fynd 1). Två fall slutar innan sidan hunnit bygga
  Kanalen: `nekad` visar "Ansluter …" i stället för rutan om att sidan inte når sin server, och
  grenen strök den texten ur det förväntade trädet; startmenyn står på svart i stället för över
  banan (fynd 2).
- **Bör:** grenens version av granskning 0064:s test, "ett anrop fullt av byten av spel stänger
  inte rummet", byter inte längre något: alla 480 byten är det rummet redan spelar (fynd 4).
- **Liten:** rumslistan säger banan med de nya numren men under samma version, så en sida av
  version 15 visar ett rum på Staden som "Ruinen" (3). En bot som skickas till vapnet på övervåningen
  i Stadens västligaste hus söderifrån blir stående; det fanns före grenen, och grenens test hoppar
  över det i stället för att lägga det i backloggen (5). Sex av sidans åtta ljus och två bilder i
  paketet (sand och gräs, 1,1 MB) används inte längre, och kod och kommentarer beskriver borttagna
  banor som om de fanns (7). EXEMPEL.md har kvar Byns siffror för Sist kvar och några fel (8).
  Fallen som prövar vad en bild kostar prövar mindre än förut (9).
- **Ägarens beslut:** menyerna erbjuder fortfarande "Alla i tur" bredvid spelets enda bana (6).

**Vad ändrades.** Hamnen, Kvarteret, Ruinen, Bangården, Lagret, Borgen, Byn och Bruket är borta.
Kvar är Kanalen (0) i Utslagning, Varvet (1) i Zoner och Staden (2) i Sist kvar. Stadens bord med
ett vapen fick var sin plats för bottarnas vägar, så att de hittar dit (699 platser blev 717).
Tester som gällde de borttagna banorna är flyttade till de tre eller borttagna. Nio fall är borta och
alla 51 Arena-bilder är ritade om. Ringens vägg byggs tidigare. Trådens version är 16.

**Spec-id som berörs.** Inga ändras. SPEC-12.2.4: se Bevis. SPEC-4.1.4: sidan är 5 043 846 byte
(5 252 151 före grenen), och gränsen är 8 MB. Rummets modul är 728 272 byte.

**Risk.** Liten för spelet: reglerna för de tre banorna är orörda utom Stadens nya platser, och
bottarna går upp och ner på Stadens höjd lika ofta som förut. Fynd 1 syns i varje match på
Kanalen och Varvet. Fynd 2 gör att konformanssviten inte längre prövar vad sidan säger utan
server. Inget kraschar.

**Bevis.**

- **Tester:** i `modules/arena` ger sidans tester 283 gröna och 2 ignorerade (grenens 281 och
  mina), och reglernas 228 gröna och 3 ignorerade (grenens 224 och mina). `vy-room` ger 17 gröna i
  `arena` (där modulen och reglerna nu jämförs i sju minuter) och alla andra gröna. fmt och clippy
  (`--all-targets -D warnings`, och wasm32) är rena i `modules/arena`, och fmt i roten.
- **Konformans** (grenens `arena.wasm`): alla 51 Arena-fall är ok. Det dyraste är 92 %
  (`stadentornettrangsel`, frame 130; 99 % före grenen), och den dyraste rasteriseringen 79 %
  (`fonsterhopp`). Att ringens vägg byggs tidigare gör ingen frame dyrare.
- **Bottarna:** `rounds -- 120` ger på Varvet, nivån medel, 58 vunna rundor av 120 för anfallarna
  (48 %), median 44 s, och 9 avgjorda av en zon (var trettonde). På Kanalen median 34 s. Det
  EXEMPEL.md säger stämmer. Stadens nya platser: 64 spel med bottar, två minuter vart, ger 66 som går
  upp på höjden och 87 som går ner; vid `f10a73c` 65 och 89
  (`review_0090_bots_on_staden_go_up_to_the_height_about_as_often_as_before`).

**Nya beroenden.** Inga. **Hotbild.** Oförändrad. Ingen ny import. Grenen rör varken `SPEC.md`,
`docs/SPEC-fryst.txt`, `docs/ABI-*`, något under `crates/` utom ett test i `vy-room`, Hopp eller
3D-facit.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Banorna och turordningen | Rätt. `MAPS` är Kanalen, Varvet, Staden. `first_for` och `next_for` ger varje spel dess egen bana från vilket nummer som helst, också från gamla nummer upp till 255 (`review_0090_one_map_for_each_game_and_the_turn_stays_on_it`). |
| Gamla nummer | Ofarliga. En inställning som rummet får med ett nummer från före grenen (3–10) blir "alla i tur" och spelar spelets bana (`…_an_old_map_number_is_each_in_turn`). Menyn sparar ett val i listan, inte ett banummer, och ett sparat val bortom listan blir dess sista, alltså spelets enda bana. |
| Trådens version 16 | Rätt överallt där den prövas: sidan och rummet, båda arbetsflödena och `vy-room`-testet som läser dem. En sida av version 15 lämnar rummet som förut. Men rumslistan har en egen version som inte ändrades (fynd 3). |
| Borttagna tester | Det som prövades på Byn prövas nu på Staden: fönsterhopp, tak, trappor, ljud mot marken, att bottarna når vapnen, att vägarna är vad marken säger. Det som bara gällde en borttagen bana (Hamnens utgångar, Bangårdens rundor) är borta med banan. `vy-room` har kvar bränsletestet för Staden med fem rum. Men ett flyttat test prövar inget längre (fynd 4). |
| Vapen 17 på Staden | En riktig brist, men inte grenens: vid `f10a73c` når boten inte vapnet vare sig söderifrån eller norrifrån; nu bara inte söderifrån. Med två minuter i stället för 30 s står den kvar utanför huset (fynd 5). |
| Ringens vägg | Byggs nu direkt efter det som varje bana behöver, före kjolarna. Den dyraste framen sjönk från 99 till 92 %, så ordningen kostar inget. `ringen` visar väggen. |
| Fallen | Jag tittade på `kanalen`, `varvet`, `ringen`, `fonsterhopp`, `kikare`, `rumslista`, `egetrum`, `nekad` och startmenyn. Beskrivningarna stämmer utom för `nekad` och startmenyn (fynd 2) och `kikare` (fynd 9). `kanalen` och `varvet` visar fynd 1. |
| EXEMPEL.md | Varvets siffror stämmer (se Bevis). Sist kvar har fel siffror och filnamn (fynd 8). |

## Fynd

**1 (måste före merge). Hamnens och Kvarterets målning hamnar på Kanalen och Varvet.**

- Det som målas på marken väljs efter banans nummer (`models::markings`): 0 fick Hamnens gula
  kajlinjer och streck, 1 Kvarterets vita streck och övergångsställen. Numren har bytt bana.
- Kanalen (0) får 212 trianglar gul målning, bland annat två linjer tvärs över kanalens botten (de
  syns i `kanalen` och `kikare`). Varvet (1) får gatstreck på golvet under fartyget (de syns i
  `varvet`) och zonbokstäverna i vitt i stället för i rödbrunt. Före grenen hade Kanalen ingen målning
  och Varvet bara bokstäverna.
- Rättning: välj målningen efter namn, eller ta bort armarna för de borttagna banorna. Rita sedan
  om bilderna som ser kanalens botten eller Varvets golv.
- Test: `review_0090_nothing_but_the_zone_letters_is_painted_on_the_maps_left`, ignorerat.

**2 (måste före merge). Två fall slutar innan Kanalen är byggd.**

- Sidan bygger banan den börjar på innan den frågar efter ett rum. Kanalen tar 56 frames, Hamnen
  tog färre. Fallen som går in i ett rum fick tio frames till, men inte dessa två.
- `nekad` (55 frames) ska visa rutan "Arena behöver nå sin server". Den visar "Ansluter …", och
  grenen strök rutans text ur `conformance/semantic/arena-nekad.json`. Fallet prövar alltså inte
  längre det det finns för.
- `arena-1280x800@1` (53 frames), "startmenyn över banan", visar menyn på en tom mörk bakgrund.
  `rumslista` likaså, men den lovar ingen bana.
- Rättning: tio frames till i båda, och rita om bilderna och trädet.
- Test: `review_0090_the_cases_before_a_room_run_until_the_first_map_is_built`, ignorerat.

**3 (liten). Rumslistan har kvar sin gamla version.**

- Listan säger varje rums bana med nummer (`wire::write_info`), och numren har ny mening. Men
  listans version (`INFO_VERSION`) är fortfarande 1.
- En sida av version 15 (sparad sedan förut, eller mot en server som inte är uppdaterad) visar då
  ett rum på Staden som "Ruinen" och ett på Varvet som "Kvarteret". Den kan inte gå in i dem.
- Rättning: version 2, så visar en gammal sida rummet utan bana, som när den inte kan läsa det.
- Test: `review_0090_the_list_of_rooms_says_the_new_numbers_in_a_new_version`, ignorerat.

**4 (bör). Ett flyttat test prövar inget längre.**

- Granskning 0064 visade att 480 byten av spel i ett och samma anrop inte stänger rummet. Varje
  byte startade en ny match, och det var det dyra.
- Förut växlade testet mellan zonspelets två banor. Nu växlar det mellan tre och två bottar.
  Rummet tillåter högst två, så båda bytena är det rummet redan spelar, och ingen match startar.
- Rättning: växla mellan en och två bottar, eller låt den som är ute få ta över eller inte.
- Test: `review_0090_the_setups_the_test_of_0064_names_in_turn_are_two`, ignorerat.

**5 (liten). En bot når inte ett vapen på Staden, och testet hoppar över det.**

- Vapnet på övervåningen i det västligaste huset söder om huvudgatan (sak 17). En bot som skickas
  dit söderifrån går några meter och står sedan stilla utanför huset, också efter två minuter.
- Det fanns före grenen, då också norrifrån. Grenens nya platser rättade norrsidan.
- Grenens test listar det som känt och är grönt. Då syns det inte i backloggen
  (`cargo test -- --ignored`).
- Test: `review_0090_a_bot_sent_from_the_south_gets_the_weapon_upstairs_in_the_westmost_house`,
  ignorerat.

**6 (ägarens beslut). "Alla i tur" och en bana.**

- Eget rum och pausmenyn visar "Alla i tur" och spelets bana. Båda valen ger samma rum.
- Att ha kvar valet passar när nya banor kommer. Att dölja det tills dess är tydligare.
- Test, grönt, visar läget: `review_0090_each_in_turn_and_the_one_map_are_the_same_room`.

**7 (liten). Rester av banorna i sidan och paketet.**

- De tre banorna använder två av sidans åtta ljus (morgonen och eftermiddagen). Koden för de andra
  sex finns kvar i ljuset, himlen, horisonten, ljuden och kartan i hörnet.
- `sand.png` och `grass.png` är golv bara för de oanvända ljusen. De är 1,1 MB av paketets 7,1 MB
  bilder och laddas ner utan att ritas.
- Kommentarer säger fortfarande "the harbour", "the village", "Byn" om det som gäller nu, till
  exempel i `maps.rs` (vad `theme` betyder), `three.rs`, `sound.rs` och `models.rs`.
- Allt kan vara värt att spara till de nya banorna, men säg det då, och skriv i EXEMPEL.md vilka ljus
  som väntar. I dag står det att tre väntar; det är sex.
- Test, grönt, visar läget: `review_0090_the_maps_use_two_of_the_eight_lights`.

**8 (liten). EXEMPEL.md och noteringen.**

- Stycket om bottarna i Sist kvar har kvar Byns siffror och namn: 144 s i median, sex av nio har
  vapen efter 30 s, ringen tar var fyrtionde, `ways_byn.rs`, `bots_play_byn_to_its_end`. På Staden
  ger `last` 118 s (67–191), 4,1 av nio med vapen och 1 av 160 i ringen. Filen heter nu
  `ways_staden.rs` och testet `bots_play_the_town_to_its_end`.
- Noteringen säger att "ett av borden" fick en plats till. Det är arton.

**9 (liten). Fallen för vad en bild kostar prövar mindre.**

- `kikare` var den dyraste utsikten genom kikarsiktet av 1 200 prövade, 82 % av budgeten. Nu är det
  en utsikt längs kanalen, mest mot en mur, på 48 %. `rokfyra` gick från 79 till 55 %.
- Ingen har letat upp den dyraste utsikten genom siktet på de tre banorna. Tornet på Staden är
  troligen dyrast.
- Inget test: det kräver en sökning bland utsikter, som granskning 0052 gjorde.

## Det jag inte prövade

Fönstret och GL-vägen, macOS och Windows har jag inte prövat: bilderna kommer från den headless
renderaren. Jag körde inte `cargo test --workspace` i roten, `tools/test_modules.sh` eller
prestandagrinden. Den dyraste utsikten genom siktet har jag inte letat upp (fynd 9).

## Rekommendation

Rätta fynd 1 och 2 och ta bort `#[ignore]` från deras tester; slå sedan ihop. Fynd 3 och 4 är en
rad var och bör tas i samma vända. Fynd 5, 7, 8 och 9 kan vänta till grenen med de nya banorna.
Fynd 6 är ägarens.

## Efter granskningen

Rättat av författaren i grenen. Granskarens tester för fynd 1–4 är inte längre ignorerade; testet
för fynd 5 står kvar ignorerat i backloggen.

- **Fynd 1.** Inget målas på marken efter banans nummer längre (`models::markings`): de tre banorna
  har bara zonbokstäverna, i rödbrunt som förut. En ny banas linjer läggs till efter dess namn.
  Bilderna `kanalen`, `kikare`, `marken`, `mvp`, `rok`, `rokkant` och `varvet` är ritade om.
  Kanalen byggs nu på 55 frames.
- **Fynd 2.** `nekad` kör 65 frames och startmenyn 63: rutan "Arena behöver nå sin server" syns
  och står i trädet igen, och menyn står över Kanalen. `fjarilskniv` är också ritad om: där syns
  nu fjärilskniven med sina blå skaft, som fallet säger; förut hann den inte byggas.
- **Fynd 3.** Rumslistans version är 2 (`wire::INFO_VERSION`), och fallet `rumslista` säger den.
  En sida av version 15 visar ett rum den inte kan läsa utan bana.
- **Fynd 4.** Testet från granskning 0064 växlar mellan en och två bottar, så att varje byte
  startar en match.
- **Fynd 5** står kvar som ett ignorerat test.
- **Fynd 6** (ägarens beslut, avgjort av författaren tills ägaren säger annat): "Alla i tur" står
  kvar, för två nya banor i varje spel kommer härnäst.
- **Fynd 7.** Vad `theme` betyder står rätt i `maps.rs`, och EXEMPEL.md säger att sex ljus och
  golven av sand och gräs väntar på de nya banorna. De sparas till dem.
- **Fynd 8.** EXEMPEL.md har Stadens siffror för bottarna i Sist kvar och rätt fil- och testnamn,
  och noteringen säger arton bord.
- **Fynd 9** väntar till grenen med de nya banorna, där den dyraste utsikten letas upp på nytt.
