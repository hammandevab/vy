# Inför frysningen av ABI 1.1

Skrivet av byggagenten den 4 december 2026.

## Vad ägaren bad om

Ägaren bad om att fästa läget och leverera nästa version: frysa ABI 1.1 (SPEC bilaga D) och
släppa en klient som har den. En frysning går inte att ta tillbaka. Efter den får en mening i
bilagan bara få tillägg under nya nummer, aldrig rättas. Därför lästes bilagan en gång till
innan något frystes.

Den här noteringen gäller arbetet **före** frysningen. Vad frysningen själv ändrade står sist.

## Tre granskningar

Två agenter som inte skrev koden läste bilagan mot klienten, den ena D.1–D.3 och
versionsreglerna, den andra 3D-lagret (D.4–D.7). Båda svarade samma sak: frys, men rätta först.
En tredje granskade rättningarna (granskning 0045) och fann ett fel till som måste bort och fyra
saker som borde rättas medan texten gick att ändra, och sedan i en uppföljning ett fel i just
den mening som hade rättats. Alla texterna står hela i `docs/reviews/0045-infor-frysningen.md`.

De fann tre slags fel:

1. **Text som säger annat än klienten gör.** `dl_sprite` svarar `E_DL_FULL` också när listan
   inte har plats för opkodens byte, och gör det före resursen. Texten sade bara "65 536 opkoder".
2. **Text som tiger där klienten väljer.** Var en bilds övre vänstra hörn ligger, vad bildens
   alfa gör, var ögat står, vart en halva avrundas, vad som händer med modell nummer 2^31, vilka
   bildstorlekar som läses. En annan klient kunde följa texten och ändå rita något annat.
3. **Regler i bilagan som handlar om klienten och inte om sidorna.** Hur mycket bränsle en
   triangel kostar ("provisoriskt"), hur nära ett grafikkort ska rita (0,5 %, "ska skärpas"),
   och när ett fönster utan grafikkort lämnar bort en tung bild. Fryst hade inget av det kunnat
   ändras, varken när datorerna blir snabbare eller när talen har mätts.

## Linjen som valdes

**Det som fryses är det en sida kan bygga på:** importernas namn och typer, opkodernas byte,
det sidan själv lägger i minnet, felkoderna och ordningen de prövas i, gränserna, och reglerna
för hur lagret ritas (SPEC-D.7.1–D.7.6).

**Klientens egna mått står utanför bilagan**, i delar av specen som får ändras:

| Mått | Stod i | Står nu i | Kvar i bilagan |
| --- | --- | --- | --- |
| Vad en `MESH` kostar i rasteriseringens budget | SPEC-D.4.1 | SPEC-9.3.3 | vad sidan märker när budgeten tar slut |
| Avgiften: per byte, per triangel, 4 och 8 | SPEC-D.4.5 | SPEC-9.3.4 och koden | att avgiften är klientens egen, och att byte som nekas olästa inte debiteras |
| Hur nära reglerna ett grafikkort ska rita, 0,5 % | SPEC-D.7.7 | SPEC-11.3.3 | att reglerna är referensen |
| När ett fönster som inte ritar lagret på ett grafikkort lämnar bort det | SPEC-D.7.8 | SPEC-11.3.4 | att det får göra det, och att sidan då inte märker något (SPEC-D.7.8) |

En sida märker ingen av de fyra: den får samma svar och samma redovisning. Klienten beter sig
som förut.

Den sista raden gjordes fel två gånger. Först flyttades meningen och numret ströks, så att
bilagan sade utan förbehåll att lagret alltid ritas, och ett nummer som äldre granskningar
använder blev ledigt (granskning 0045, fynd 1). Sedan kom SPEC-D.7.8 tillbaka med orden "listans
övriga opkoder ritas", och det gör klienten inte alltid: ryms lagret inte i budgeten kapas
listan där, vare sig lagret ritas eller lämnas (uppföljningen, U1). Nu säger meningen att allt
utom lagrets yta sker som om lagret hade ritats, och att rätten gäller varje fönster som inte
ritar lagret på ett grafikkort, också ett vars kort inte kan (U2).

## Vad som ändrades i klienten

Tre saker, alla små:

- **`near` är minst 2^-20** (SPEC-D.6.1). Förut räckte `near > 0`, och med `near` = 1e-38 hamnade
  ett hörn oändligt långt bort i fönstret. Med golvet är varje hörn ändligt: det största tal som
  kan uppstå ligger under 2^108 för varje skala upp till 28, och ett `f32` rymmer 2^127.
  Granskarens andra förslag, en regel om hörn som inte är ändliga, behövs därför inte.
- **`m3_model` svarar `E_QUOTA` när instansen har fått id 2^31 − 1** (SPEC-D.5.1). Förut gick
  räknaren till 2^32, och ett id över 2^31 hade sett ut som en felkod för sidan.
- **En mycket kort `sun_dir` blir rätt riktning** (granskning 0045, fynd 11). Texten säger att
  solens riktning normeras, och tillåter varje vektor utom noll. En vektor kortare än ungefär
  1e-22 gav fel sol, i referensen och på grafikkortet. En vektor av vanlig längd normeras bit
  för bit som förut.

De två första står i värden, i huvudprocessen och i SDK:ts mock. Ingen sida i `modules/` märker
någon av de tre, och ingen guldbild är ändrad.

Ritreglernas tal (provernas lägen, blänkets exponent, skuggans 2,8, 1/1000 och 3 × 3) och det
sidan själv skriver i minnet (ett hörns fält, det `dl_mesh` läser) står nu i `vy-abi`, och
ritaren tar dem därifrån. Därmed står de i listningen `docs/ABI-1.1.md`, som låses vid
frysningen: en ändring av något av dem i koden fäller då bygget.

## Tester

| Mening | Test | Vad det håller |
| --- | --- | --- |
| SPEC-4.3.3 | `spec_4_3_3_a_newer_manifest_the_client_cannot_read_is_invalid` | ett nyare manifest med okänt fält är ogiltigt |
| SPEC-9.3.4, D.4.5 | `spec_9_3_4_what_the_3d_imports_are_charged` | en nekad `dl_mesh` betalar ingen triangel; byte som nekas olästa debiteras inte |
| SPEC-D.1.1 | `spec_d_1_1_a_page_is_told_the_clients_own_version` | sidan får klientens minor, inte manifestets |
| SPEC-D.1.1 | `spec_d_1_1_abi_1_1_listing` | listningen har flaggorna, gränserna, det sidan skriver och reglernas tal |
| SPEC-D.2.2 | `spec_d_2_2_dl_sprite_refuses_what_it_cannot_draw` | också en bild med annat mått än manifestet säger |
| SPEC-D.3.2 | `spec_d_3_2_the_integers_are_exact_far_out` | granskarens vittne förbi 2^19 pixlar |
| SPEC-D.5.1 | `spec_d_5_1_the_last_id_is_the_greatest_that_is_not_negative` | sista id är 2^31 − 1 |
| SPEC-D.5.1, D.6.1 | `spec_d_5_1_the_mock_has_the_hosts_last_id_and_least_near` | mocken har samma två regler som värden |
| SPEC-D.5.1 m.fl. | `spec_d_5_1_what_a_page_writes_adds_up` | fälten summerar till 36, 72 och 172 byte |
| SPEC-D.5.1, D.5.3, D.5.4 | `spec_d_5_two_faults_at_once_give_the_first_in_the_order` | två fel samtidigt ger det första i ordningen |
| SPEC-D.6.1 | `spec_d_6_1_scene_values_are_checked` | `near` under 2^-20 nekas |
| SPEC-D.7.3 | `spec_d_7_3_the_picture_lies_from_its_upper_left_and_has_no_alpha` | bildens riktning, punktens mitt, alfa, vit utan bild |
| SPEC-D.7.3 | `spec_d_7_3_two_sizes_are_blended_by_the_rest_of_lambda` | blandningen mellan två storlekar |
| SPEC-D.7.3 | `spec_d_7_3_the_size_follows_the_greater_stretch` | den största av de två längderna väljer storlek, åt båda hållen |
| SPEC-D.7.4 | `spec_d_7_4_the_sky_is_above_and_the_ground_below` | himmel och mark med olika färg, också för en lutande normal |
| SPEC-D.7.4 | `spec_d_7_4_the_eye_is_where_the_formula_says` | ögat i −Rᵀ·t för en `view` som inte är en ren vridning |
| SPEC-D.7.4 | `spec_d_7_4_a_short_sun_is_still_a_direction` | en mycket kort `sun_dir` |
| SPEC-D.7.5 | `spec_d_7_5_the_offset_and_the_margin_of_the_shadow` | talen 2,8 och 1/1000 i en bild |
| SPEC-D.7.2, D.7.5 | `spec_d_7_5_the_numbers_are_the_abis`, `spec_d_7_5_the_numbers_of_the_rules`, `spec_d_7_5_the_program_has_the_numbers_of_the_rules` | reglernas tal är `vy-abi`s, exakt, i referensen och i grafikkortets program |
| SPEC-D.7.6 | `spec_d_7_6_fog_is_by_depth_not_by_distance` | dimman räknas på djupet, också i bildens hörn |
| SPEC-D.7.8, 11.3.4 | `spec_11_3_4_a_window_without_a_gpu_leaves_a_heavy_layer_out` | lagret lämnas, 2D-delen ritas, samma redovisning |
| SPEC-D.7.8, D.4.1 | `spec_d_7_8_a_layer_past_the_budget_is_cut_the_same_when_left_out` | ett lager som inte ryms i budgeten kapar listan också när det lämnas |

Två ändrade meningar har inget eget test: SPEC-D.7.2 (en halva avrundas uppåt) och SPEC-D.7.5
(vad en överkant är i skuggkartan). Båda rör bara exakta lika-lägen.

**Fyrtionio fel lades in i klienten med flit**, ett i taget, i tre omgångar, och varje fälldes
till slut:

- Första omgången, 27: skuggans två tal åt båda hållen, dimma på avstånd, blandningen åt fel håll
  och ingen blandning, bilden upp och ned och en halv punkt fel, alfa som vikt, grå i stället för
  vit, himmel och mark ombytta och hela himlen vid horisonten, ögat på två fel ställen, spritens
  kant i `f32` och dess kolumn i 32 bitar, id förbi 2^31 i värden och i huvudprocessen, `near`
  utan golv, tre byten av prövningarnas ordning och en struken prövning, fel minor till
  `vy_init`, ett bytt namn i listningen, och en bild med fel mått som godtas.
- Andra omgången, 17, de åtta granskning 0045 pekade ut och nio till: mockens två regler, skuggans
  marginal 1/1024 och förskjutning 2,7 och 2,9, himmel och mark efter normalens höjd i kubik, den
  minsta längden i stället för den största, en nekad `dl_mesh` som betalar per triangel, en kort
  sol normerad i `f32`, fel fält i det `dl_mesh` läser och i ett hörn, ett prov på fel plats, och
  i grafikkortets program en annan exponent, 5 × 5 texlar och ombytt himmel och mark. Det sista
  fälldes av GL-testerna mot Hopp 3D:s bilder (2–48 % av pixlarna skilde mer än 16 nivåer,
  gränsen är 0,5 %).

- Tredje omgången, 5, efter uppföljningen: ett lämnat lager som inte kapar listan, bildstorleken
  efter längden längs x ensam och längs y ensam, den minsta längden en gång till, och en mock
  som tar vilken `tint` som helst.

Två gånger höll mina egna tester inte första gången. Testet för den största längden ritade en
bild som blev grå också med felet inlagt, och är omgjort. Mockens gräns för `tint` hade inget
test alls, och har fått ett.

`tools/spec_trace.py`: 176 av 176.

## Vad som inte är gjort

- **En nyare sida med ett fält som klienten inte känner visas som ett fel**, inte som "sidan är
  gjord för en nyare Vy". Det gäller till exempel en sida för ABI 1.2 som ber om ljud: klienten
  kan inte läsa manifestet och hinner aldrig jämföra versionen. SPEC-4.3.3 säger det nu som det
  är. Varje klient som släpps utan det bättre beteendet visar felet tills den byts ut, och
  v0.4.0 blir en sådan. Det bättre beteendet är att läsa `abi`, `name` och `fallback` ur ett
  manifest som klienten annars inte kan läsa. Det rör vägen där signaturen prövas och vad
  klienten visar ur ett manifest den inte förstår, och ska därför ha en egen ändring med egen
  hotbild, inte följa med här. Det står som ett ignorerat test i backloggen,
  `spec_4_3_3_a_newer_page_with_what_this_client_does_not_know_says_so_too`. Testet går genom
  ett lokalt utkast; det verkliga fallet är ett hämtat manifest (`vy-proto`), och det ska prövas
  när det byggs. Frysningen hindrar det inte. Granskning 0045 (fynd 4) vill att ägaren avgör om
  v0.4.0 ska vänta på det.
- **Lagret är inte mätt på en dator med inbyggd grafik.** Bilagan kräver för alltid fyra prover
  per pixel, en skuggkarta på 2048 × 2048 och nio uppslag i den. Hur fort det går på en bärbar
  utan eget grafikkort vet ingen. Provbygget för Windows finns (`Spela Hopp 3D.cmd`); det är
  ägarens att köra. Det binder mindre än det gjorde: hur nära en klient måste rita står nu
  utanför det frysta, och ett fönster får lämna ett för tungt lager oritat (SPEC-D.7.8).
- **Måttet 0,5 % är mätt mot två ritare:** Mesa i CI (0,007–0,010 %) och, med 3D-provet som står
  utanför klienten, ägarens RTX 2080 Ti (0,001 %). Inget kort från AMD eller Intel och ingen
  Mac. Talet står i SPEC-11.3.3 och kan skärpas när fler är mätta. Den som lättar på det lättar
  på hela D.7.
- **En andra klient i mjukvara hålls fortfarande till 0,1 % mot guldbilderna** (SPEC-12.2.2).
  Granskaren av 3D-lagret föreslog att måttet för grafikkort skulle gälla varje annan
  implementation också där. Det är inte gjort; §12 fryses inte.
- **Ett lutande golv med bild har inget eget test** (granskning 0034 och 0035 bad om det).
  Blandningen mellan två storlekar prövas rakt framifrån, där λ är lika i hela bilden. Där λ
  ändras från pixel till pixel håller bara guldbilderna emot.
- **Fullt bildminne prövas inte genom `dl_sprite`**, bara i cachen som `dl_sprite` och `dl_image`
  delar (`spec_6_5_1_image_decode_limits` i `vy-render`).
- **Bildernas mindre storlekar räknas inte mot cachens gräns** (granskning 0037, fynd 3). Det är
  beskrivet som en fjärdedel till, inte rättat. Gränsen är klientens egen och fryses inte.
- **Vad klientens egen räkning av lagret kostar på ägarens dator** är inte mätt (0037, fynd 8).
  Sedan måttet flyttades till SPEC-9.3.3 tvingar ingen fryst mening en klient att räkna så.
- **macOS har ingen väg genom grafikkortet.** En Mac-klient som släpps nu ritar lagret på
  processorn och lämnar bort ett tungt lager (SPEC-11.3.4): den visar varken Hopp 3D:s eller
  Tassars värld, bara sidornas 2D-del och en rad om att sidan behöver ett grafikkort.
- **Prestandagrinden (`bench --compare`) är inte körd** för de här ändringarna. De lägger till
  två jämförelser och en gren för korta vektorer.

## Det som fryses och inte går att ångra

Varje tal i bilagan. De som en sida kan stöta emot:

- Inget läge, ingen normal, inget matristal och inget scenvärde har ett belopp över 2^20.
- En bild på ett lager är kvadratisk med en sida som är en 2-potens, högst 1024.
- En modell har högst 65 536 hörn och 3 000 000 index.
- En lista har högst 4 096 `MESH`, och deras modeller, räknade en gång per `MESH`, högst
  1 000 000 trianglar och 1 000 000 hörn.
- En instans har högst 4 096 levande modeller om sammanlagt 64 MiB, och får högst 2^31 − 1 id.
- `near`, `shadow_r` och `shadow_reach` är minst 2^-20.
- `tint` och ljusets färger är högst 2; `gloss`, `clear` och `fog_most` högst 1.
- En lista har en `SCENE`, först i listan, över hela fönstret. Delad skärm, en andra kamera
  eller 2D under 3D kräver en ny opkod.
- Skuggkartan är 2048 × 2048, varje pixel har fyra prover, och skuggans tal är 2,8, 1/1000 och
  3 × 3.
- `SPRITE` har inget ledigt fält: toning eller vridning kräver en ny opkod.

Större eller annorlunda kommer i så fall som nya importer i en senare version, bredvid de gamla.
Facit använder 106 av 4 096 `MESH` och 755 000 av 1 000 000 trianglar; inget av talen är trångt
för de sidor som finns.

Bilagan hänvisar till meningar som inte fryses: SPEC-4.5.1, 6.1.6, 6.3.1, 6.5.1, 9.3.2, 9.3.3,
9.3.4, 11.3.3 och 11.3.4. De får ändras, men måste finnas kvar och handla om samma sak.

## Frysningen

Gjord på ägarens beslut, i tre commits efter den här noteringens arbete:

1. **`spec: ABI 1.1 är fryst`.** Statusraden säger "ABI 1.1 fryst sedan v0.4.0", stycket i
   bilagans huvud som sade att bilagan får ändras är ersatt, och SPEC-D.1.2 säger att ingenting
   i bilagan ändras inom 1.x efter att den första klienten med ABI 1.1 är släppt. Meningen
   nämner ingen version: det gör statusraden, som går att rätta om releasen måste göras om
   under ett annat nummer (granskning 0046, fynd 1). Det en senare minor-version lägger till
   får en egen bilaga.
2. **Låsningen.**
   - `docs/ABI-1.1.md` säger att den är fryst och är låst till sin SHA-256 av
     `spec_d_1_2_abi_1_1_listing_is_frozen`, som 1.0-listningen.
   - `docs/SPEC-fryst.txt` har en kontrollsumma för varje fryst del i sin helhet, §5, bilaga A
     och C (ABI 1.0) och bilaga D, och för varje numrerad mening och tabell i dem. Testet
     `spec_d_1_2_the_frozen_text_is_as_it_was_frozen` fäller bygget när en rad i en fryst del
     ändras, kommer till eller försvinner, med eller utan nummer, och prövar att varje mening
     det frysta hänvisar till finns (granskning 0045, fynd 8 och 14; 0046, fynd 2). Texten för
     ABI 1.0 är byte för byte den i v0.3.0 och v0.3.2.
   - Testet som krävde orden "under arbete" i statusraden är ersatt av
     `an_abi_under_work_is_not_released`: statusraden har orden precis när bygget bär en
     minor-version som inte är fryst. De tre arbetsflödena letar fortfarande efter dem, och ett
     bygge med ABI 1.2 faller tills orden står där (granskning 0046, fynd 7).
   - Sajten har sidorna för 1.1, tjugofyra sidor, och `Dockerfile` namnger ingen sida före sin
     release. Hopp 3D:s förhandsbild tas när banan är byggd.
   - `CLAUDE.md`, README, guiderna och provbyggets texter säger att 1.1 är fryst.
3. **`release: v0.4.0`** (`docs/notes/v0.4.0.md`).

Det som står under "Vad som inte är gjort" ovan gäller fortfarande. Till det kommer två saker
ur granskning 0046: en mycket kort normal ger fel ljus i klienten (fynd 11; texten är rätt), och
fyra ställen där texten tiger och som bara kan fyllas under nya nummer i en senare version
(fynd 13), till exempel vad `dl_mesh` svarar när klientens bildminne är fullt.

Det som en sida aldrig kan räkna med att få ändrat, utöver talen ovan (granskning 0046):

- Ryms lagret inte i bildens budget ritas inte heller sidans 2D-del.
- En sida får aldrig veta att dess värld inte visas, till exempel på en Mac.
- En `SCENE` per bild, först, över hela fönstret; en sol; båda sidor av varje triangel; ingen
  genomskinlighet.
- Sprites: närmaste granne och spegling, inget mer.
