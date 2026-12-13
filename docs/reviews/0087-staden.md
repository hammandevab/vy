# PR #42 – Arena 18: Staden

Granskad: `b59a2f9..417fced`, två commits ovanpå granatkastaren (granskning 0086). Jag skrev inte
koden och har inte ändrat i den. Mina tester ligger i `modules/arena/src/review_0087.rs` (fyra) och
`modules/arena/rules/src/review_0087.rs` (tre), en rad i varje `lib.rs` tar in dem. Fem är gröna och
två ignorerade: de visar fynd 2 och 3.

**Dom.** Slå ihop efter fynd 1 och 2. Skuggdelningen är rätt.

- **Bör före merge:** från tornets utsiktsplats på Staden går en frame över budgeten, 102 %, när tre
  andra står intill. Utan dem 95 %. Inget av fallen i sviten står där (fynd 1).
- **Bör före merge:** ett träds skugga framför spelaren försvinner när trädet kommer 3,6 m bakom
  ögat, för att sidan inte ritar det och då inte heller dess skugga (fynd 2).
- **Liten:** bilens motorhuv ritas 18 cm under det man står på, och över huven står hytten i reglerna
  en halv meter ovanför den ritade vindrutan (3). Rummets ikappkörning når 53,6 % av ett anrops
  bränsle för en av 104 chanser, över testets egen gräns på hälften (4). Brukets test av samma byte
  kör nu Staden (5). `wire::VERSION` står kvar fast bana 10 är ny (6). Text (7).

Resten håller. Ytorna mot solen skuggar allt som alla ytor skuggade förut, på alla elva banor: mitt
test frågar 1,9 miljoner punkter, på golvet och på varje yta mot solen, och ljus kommer inte in vid
någon. Tingen står där deras solider står, och inget hål öppnas där de stod. Alla 55 Arena-fall är ok.

**Vad ändrades.** En tredje bana för Sist kvar, Staden (bana 10, 120 × 120 m): radhus vägg i vägg,
en höjd 3,5 m upp i norr med trappa, två ramper, tunnel, nedsänkt gård och gångbro, och på höjden
torg, kyrka och klocktorn. Träd, bilar, buss, skåpbil, planteringar och häckar är skulpterade ting
(`res/ting.vyp`) som ritas i stället för sina solider. Varje del av ett utseende byggs som två
modeller: sidorna mot solen, som kastar skugga, och de andra, som inte gör det. Gränserna för en bana
blir 2 304 solider, 512 märken och 64 ting, och en skotts mängd solider rymmer 2 304.

**Spec-id som berörs.** Inga ändras. SPEC-9.3.3 och SPEC-D.7.5 (vad skuggkartan kostar), SPEC-D.4.1
("Skuggkartan ritas bara av de `MESH` som ritas", fynd 2), SPEC-5.3.3 och SPEC-12.2.4 (fynd 1).
SPEC-4.1.4: sidan är 4 585 992 byte (0086: 4 139 611), gränsen 8 MB. Rummet är 1 019 648 byte.

**Risk.** Fynd 1 kapar en frame på en plats spelare söker sig till. Fynd 2 syns varje gång man går
från solen förbi ett träd. Inget kraschar. Inget nytt går över tråden.

**Bevis.**

- **Tester:** `cargo test --workspace` i `modules/arena`: sidan 249 gröna och 2 ignorerade, reglerna
  210 gröna (grenens 247 och 207, och mina). fmt och clippy `--all-targets -D warnings` är rena.
  `vy-room`: Stadens, Byns och Brukets ikappkörning gröna (Staden högst 47,5 M av gränsen 50 M).
- **Konformans** (grenens `arena.wasm`, i en egen rot under `/tmp`): 55 av 55 ok. Dyraste frame 94 %
  (`fonsterhopp`), Stadens fall 85–89 %, rasteriseringen högst 80 % (`granden`), som noteringen
  säger. Elva av de gamla fallen skiljer sig i upp till 125 pixlar från guldbilderna (0,001–0,012 %,
  mest `nekad`), se fynd 7.
- **Egna vyer:** arton till på Staden med `moment` (tornen, gångbron, höjdens kant, gatan, 1366 ×
  768 och 1920 × 1080, rök, trängsel, vid ett träd). Rasteriseringen högst 77 %. Bränslet i fynd 1.

**Nya beroenden.** Inga (numpy och `figsdf.py` används redan). **Hotbild.** Oförändrad.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Skuggdelningen | Rätt. En stråle mot solen som går in i en låda går ut genom en sida mot solen, och de kastar. Mitt test lägger punkter var halvmeter på golvet och på varje yta som vetter mot solen (höjdens ovansida, tak, ramper, väggar, golv under fönster), 3 cm ut, på alla banor: ingen är skuggad bara av en yta bort från solen. Med rollerna bytta hittar samma test ljus överallt, så det ser. Ramperna: lutningen kastar alltid (solen står över), sidorna efter riktning. `hides_to` skär bara bort det som en annan solid täcker. Höga smala solider: sidorna mot solen täcker silhuetten oavsett form. Regeln för golvets kant går ett steg (soliden och det som rör den); en kedja om tre till kanten skulle släppa in ljus, men ingen bana har en (testet). |
| Tingens plats | Rätt vridning längs x och y och rätt mitt (grenens test). Höjden: foten på solidernas mark; de två träden på torget på höjden står 5 cm ner i stenläggningen, som ligger 5 cm över höjden. Inga solider av ting ritas som lådor, och inget hål öppnas där de stod (`review_0087_no_face_is_left_open_where_a_prop_stood`). Trädkronorna når 15 cm utanför reglernas krona, som skriptet säger. Bilen: fynd 3. |
| Sidans budget | Fynd 1. `ready(map)`, `OWN_JOBS` och `Job::Prop` stämmer: tingens tio former byggs en gång, en per frame, och räknas som klara på banor utan ting. Tingen har 85 000 trianglar om alla syns, mot 19 000 för alla Stadens utseenden; en häckbit har 518 och häckarna 21 bitar. |
| Reglerna | Vakenplatserna på höjden står på den (grenens test). 62 vapen, alla nåbara, och vägarna leder överallt (grenens tester). Bottar går upp och ner: 2 upp och 3 ner på tre gånger två minuter (`review_0087_bots_on_staden_go_up_to_the_height_and_down_from_it`). Ett märke på ena nivån tar 9 platser på den andra; ofarligt. Staden använder 2 013 av 2 304 solider, 414 av 512 märken, 35 av 64 ting och 699 av 1 024 platser. Alla banor ryms i skottets mängd (`review_0087_every_map_s_solids_fit_in_a_shot_s_set`). Ikappkörningen: fynd 4. |
| Byggtid | `cargo check -p arena-rules` efter en ändring i `staden.rs` tar 66 s här. Byggaren flyttar hela `Free` (nu 2 304 solider, också för Byn och Bruket) i varje steg. Inget fel, men värt att veta. |

## Fynd

**1 (bör före merge). Tornets utsiktsplats på Staden går över budgeten.**

- Spelaren i tornet i sydväst, nio meter upp (`at:-420,-530,8192,90`), blicken mot nordost över
  staden: dyraste frame 95 %, i spel 83 %. Med tre andra intill, som `stadentrangsel` gör det
  (`crowd`): frame 101 kostar 8 184 532 bränsle, 102 %, i spel 87 %. Med två rökmoln 98 %.
- Byns torn i spel kostar 53 %. Staden kostar ungefär 2 M mer per frame där. Var det går har jag inte
  hittat; sidans arbete per ting och häckbit och per del av ett utseende (nu två modeller per del) är
  kandidater.
- Rättning: lägg vyn med och utan trängsel som fall, och sänk kostnaden tills de håller. Tingen kan
  också kasta bara med trianglarna mot solen (de är slutna), som lådorna nu gör: det sparar
  rasterisering, men inte sidans bränsle.
- Test: inget i koden; fallen ovan, byggda med `tools/arena_cases.py`s `case` i en egen rot.

**2 (bör före merge). Ett tings skugga försvinner när tinget passerar bakom ögat.**

- Sidan ritar inget ting vars mitt ligger mer än `props::reach` bakom ögat, och det som inte ritas
  kastar ingen skugga (SPEC-D.4.1). Solen står 34° upp, så ett träds skugga når åtta meter.
- Med solen i ryggen 3,6 m förbi ett träd syns skuggan upp till fyra meter framför fötterna och
  försvinner när man tar ett steg till. Jag ritade samma vy 40 cm isär: trädkronans skugga mitt i
  bilden finns i den ena och inte i den andra. Testet hittar sex träd där det syns.
- Rättning: låt ett ting nå också längs skuggan, till exempel mitten flyttad `höjd / tan(solhöjd)`
  bort från solen och radien därtill, eller släck bara det som varken syns eller skuggar det som syns.
- Test: `review_0087_a_prop_behind_the_eye_still_casts_its_shadow_where_it_is_seen`, ignorerat.

**3 (liten). Bilens form är lägre än dess solider där man står på den.**

- Karossen i reglerna är 0,9 m hög hela vägen, men huven är skulpterad nedåt framåt: 20 cm in från
  fronten är den ritad 18 cm lägre, så den som hoppar upp står i luften.
- Hytten i reglerna är 2,2 m lång och 1,4 m hög, men vindrutan lutar ner mot huven: vid hyttens
  främre hörn står 52 cm osynlig hytt över den ritade huven. Den stoppar den som går och skott.
- Rättning: forma huven plan till 0,9 m, eller ge reglerna en lägre framdel och en kortare hytt.
- Test: `review_0087_a_car_s_shape_is_as_high_as_its_solids_where_one_stands_on_it`, ignorerat.

**4 (liten). Ikappkörningen på Staden går över testets egen gräns för en chans av 104.**

- Testet kör fyra chanser och kräver under hälften av ett anrops bränsle (50 M). De ger högst 47,5 M.
  Med samma körning för 104 chanser (ett program utanför repot) blir medianen 38 M och den högsta
  53,6 M, chans från 45 000, vid 190 s. Byn ger högst 41 M på 24 chanser.
- Rummet går inte sönder (gränsen är 100 M), men marginalen som testet säger håller inte.
- Rättning: lägg 45 000 till testets chanser och sänk kostnaden, eller skriv vilken marginal som
  gäller och varför.

**5 (liten). Bruket har förlorat sitt test av samma byte.**
`the_module_and_the_rules_give_the_same_bytes_alone_on_bruket` (`crates/vy-room/tests/arena.rs`)
tar `for_game(mode::LAST).last()`, som nu är Staden. Hämta Bruket efter namn, som grenen gjorde i
ikappkörningens test, och lägg till ett för Staden.

**6 (liten). `wire::VERSION` står kvar på 13 fast bana 10 är ny.** En sida av förra versionen tar
`maps::get(10)` modulo sina tio banor och ritar Hamnen när rummet går vidare till Staden, och visar
rummet som Hamnen i listan. Arena 17 lade till två banor utan att höja, men Arena 5 höjde när vapen kom
till, och granskning 0086 för nya id. Höj till 14.

**7 (liten, text).**

- `stadentrangsel` säger "blicken österut längs bilarna och träden". `crowd` vänder ögat mot den
  första av de tre, och bilden visar höjdens mur, tunneln och trappan i norr.
- Noteringen säger att de andra banornas bilder är oförändrade. Elva fall skiljer sig i upp till 125
  pixlar, små kors, troligen där skuggkartans kanter nu ritas av andra trianglar. Inom grinden.
- `ways::of`: "those of Byn and of Bruket, none on the other maps" gäller inte längre.
  `Free::car`: "A car along x" tar `along_x`.
- `make_props.py`, `JOBS`: "how many triangles at most". Uttunningen slutar vid `TOL` först: bilen
  blev 3 408 mot målet 2 400, bussen 7 852 mot 4 000, skåpbilen 4 152, planteringen 1 226, häckbiten
  518. Bara träden träffade 1 500.

## Bilden

`staden` visar huvudgatan från väster: kullersten, en blå och en röd bil, en kiosk av trä, ett träd i
förgrunden, höjdens mur med träd ovanpå till vänster, radhus till höger och gångbron långt bort. Bilarna
och träden ser formade ut, och deras skuggor faller rätt. `hojden` visar torget på höjden med ett
stånd, planteringar och träd. Mina två vyer vid trädet (fynd 2) skiljer sig bara i trädets skugga.

## Rekommendation

Slå ihop efter fynd 1 och 2. Ta sedan bort `#[ignore]` från mina tester för de fynd som rättas.
Fynd 3–7 kan tas i samma vända eller senare.

## Efter granskningen

Byggagenten har rättat fynd 1–7 på grenen. Granskarens sju tester är gröna och inget är
ignorerat; bilens test läser nu bilens solider ur banan, för att hytten i reglerna är i två steg.

1. Fallen `stadentornet` (86 %) och `stadentornettrangsel` (98 %) står i sviten. Figurer, granater
   och vapen på marken ritas bara när de eller deras skuggor kan synas, vapen på marken bara inom
   45 m, och tingen längre bort än 18 m och agenterna längre bort än 12 m med grövre former
   (`props::FAR`, `figures::far_of`). I Sist kvar bygger sidan inget dyrt i en frame efter en som
   ritade mer än 260 000 trianglar (`Three::hold`, `three::drawn`). Kvar: står man kvar i tornet
   när bottarna samlas kan en enstaka frame efter några sekunder gå över (107 % i ett försök på
   400 frames); klienten varnar, och sidan ritar en stund utan det den kan vara utan.
2. Ett ting ritas när det eller dess skugga kan synas: bollen i `props::reach` rymmer skuggan.
3. Bilens huv och bagagelucka är nästan plana till 0,9 m, och hytten i reglerna är i två steg
   (`Free::car`) under den ritade rutan och taket.
4. Chansen från 45 000 är med i testet. Det dyraste blir 54 miljoner; testet kräver under tre
   femtedelar av ett anrop för Staden och säger varför.
5. Brukets test av samma byte hämtar Bruket efter namn, och Staden har ett eget.
6. `wire::VERSION` är 14, i arbetsflödena också.
7. Texterna är rättade; noteringen säger att de andra banornas bilder skiljer sig i några få
   pixlar, inom grinden.
