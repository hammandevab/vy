# Inför frysningen av ABI 1.1

Skrivet av byggagenten den 4 december 2026.

## Vad ägaren bad om

Ägaren bad om att fästa läget och leverera nästa version: frysa ABI 1.1 (SPEC bilaga D) och
släppa en klient som har den. En frysning går inte att ta tillbaka. Efter den får en mening i
bilagan bara få tillägg under nya nummer, aldrig rättas. Därför lästes bilagan en gång till
innan något frystes.

Den här noteringen gäller arbetet **före** frysningen. Ingenting är fryst av det som står här:
statusraden i `SPEC.md` säger fortfarande "under arbete", och `release.yml` vägrar en release.

## Två granskningar

Två agenter som inte skrev koden läste bilagan mot klienten, den ena D.1–D.3 och
versionsreglerna, den andra 3D-lagret (D.4–D.7). Båda svarade samma sak: frys, men rätta först.
Deras texter står hela i granskning 0045.

De fann tre slags fel:

1. **Text som säger annat än klienten gör.** `dl_sprite` svarar `E_DL_FULL` också när listan
   inte har plats för opkodens byte, och gör det före resursen. Texten sade bara "65 536 opkoder".
2. **Text som tiger där klienten väljer.** Var en bilds övre vänstra hörn ligger, vad bildens
   alfa gör, var ögat står, vart en halva avrundas, vad som händer med modell nummer 2^31. En
   annan klient kunde följa texten och ändå rita något annat.
3. **Regler i bilagan som handlar om klienten och inte om sidorna.** Hur mycket bränsle en
   triangel kostar ("provisoriskt"), hur nära ett grafikkort ska rita (0,5 %, "ska skärpas"),
   och vad ett fönster utan grafikkort gör med en tung bild. Fryst hade inget av det kunnat
   ändras, varken när datorerna blir snabbare eller när talen har mätts.

## Linjen som valdes

**Det som fryses är det en sida kan bygga på:** importernas namn och typer, opkodernas byte,
felkoderna och ordningen de prövas i, gränserna, och reglerna för hur lagret ritas
(SPEC-D.7.1–D.7.6).

**Klientens egna mått står utanför bilagan**, i delar av specen som får ändras:

| Mått | Stod i | Står nu i |
| --- | --- | --- |
| Vad en `MESH` kostar i rasteriseringens budget | SPEC-D.4.1 | SPEC-9.3.3 |
| Avgiftens tal, 4 per byte och 8 per triangel | SPEC-D.4.5 | koden; D.4.5 säger bara vad som debiteras |
| Hur nära referensen ett grafikkort ska rita, 0,5 % | SPEC-D.7.7 | SPEC-11.3.3 |
| Vad ett fönster utan grafikkort gör med ett tungt lager | SPEC-D.7.8 | SPEC-11.3.4 |

En sida märker ingen av de fyra: den får samma svar och samma rapport. Klienten beter sig
precis som förut. Det som ändrats är var meningen står och vilket nummer den har.

## Vad som ändrades i klienten

Två regler är nya, båda en rad kod, båda i värden, i huvudprocessen och i SDK:ts mock:

- **`near` är minst 2^-20** (SPEC-D.6.1). Förut räckte `near > 0`, och med `near` = 1e-38 hamnade
  ett hörn oändligt långt bort i fönstret. Med golvet är varje hörn ändligt: det största tal som
  kan uppstå ligger under 2^108, och ett `f32` rymmer 2^127. Granskarens andra förslag, en regel
  om hörn som inte är ändliga, behövs därför inte.
- **`m3_model` svarar `E_QUOTA` när instansen har fått id 2^31 − 1** (SPEC-D.5.1). Förut gick
  räknaren till 2^32, och ett id över 2^31 hade sett ut som en felkod för sidan.

Ingen sida i `modules/` märker någon av dem, och ingen guldbild är ändrad.

## Tester

Varje mening som fick ny text har ett test som hade fällts av det gamla beteendet eller av det
fel granskarna beskrev.

| Mening | Test | Vad det håller |
| --- | --- | --- |
| SPEC-4.3.3 | `spec_4_3_3_a_newer_manifest_the_client_cannot_read_is_invalid` | ett nyare manifest med okänt fält är ogiltigt |
| SPEC-D.1.1 | `spec_d_1_1_a_page_is_told_the_clients_own_version` | sidan får klientens minor, inte manifestets |
| SPEC-D.1.1 | `spec_d_1_1_abi_1_1_listing` | listningen har flaggorna och de 17 gränserna |
| SPEC-D.2.2 | `spec_d_2_2_dl_sprite_refuses_what_it_cannot_draw` | också en bild med annat mått än manifestet säger |
| SPEC-D.3.2 | `spec_d_3_2_the_integers_are_exact_far_out` | granskarens vittne förbi 2^19 pixlar |
| SPEC-D.5.1 | `spec_d_5_1_the_last_id_is_the_greatest_that_is_not_negative` | sista id är 2^31 − 1 |
| SPEC-D.5.1, D.5.3, D.5.4 | `spec_d_5_two_faults_at_once_give_the_first_in_the_order` | två fel samtidigt ger det första i ordningen |
| SPEC-D.6.1 | `spec_d_6_1_scene_values_are_checked` | `near` under 2^-20 nekas |
| SPEC-D.7.3 | `spec_d_7_3_the_picture_lies_from_its_upper_left_and_has_no_alpha` | bildens riktning, punktens mitt, alfa, vit utan bild |
| SPEC-D.7.3 | `spec_d_7_3_two_sizes_are_blended_by_the_rest_of_lambda` | blandningen mellan två storlekar |
| SPEC-D.7.4 | `spec_d_7_4_the_sky_is_above_and_the_ground_below` | himmel och mark med olika färg |
| SPEC-D.7.4 | `spec_d_7_4_the_eye_is_where_the_formula_says` | ögat i −Rᵀ·t för en `view` som inte är en ren vridning |
| SPEC-D.7.5 | `spec_d_7_5_the_offset_and_the_margin_of_the_shadow` | talen 2,8 och 1/1000 |
| SPEC-D.7.6 | `spec_d_7_6_fog_is_by_depth_not_by_distance` | dimman räknas på djupet, också i bildens hörn |

Tjugosju fel lades in i klienten med flit, ett i taget, och varje fälldes av ett namngivet test:
skuggans två tal åt båda hållen, dimma på avstånd, blandningen åt fel håll och ingen blandning,
bilden upp och ned och en halv punkt fel, alfa som vikt, grå i stället för vit, himmel och mark
ombytta och hela himlen vid horisonten, ögat på två fel ställen, spritens kant i `f32` och dess
kolumn i 32 bitar, id förbi 2^31 i värden och i huvudprocessen, `near` utan golv, tre byten av
prövningarnas ordning och en struken prövning, fel minor till `vy_init`, ett bytt namn i
listningen, och en bild med fel mått som godtas.

`tools/spec_trace.py`: 174 av 174.

## Vad som inte är gjort

- **En nyare sida med ett fält som klienten inte känner visas som ett fel**, inte som "sidan är
  gjord för en nyare Vy". Det gäller till exempel en sida för ABI 1.2 som ber om ljud: klienten
  kan inte läsa manifestet och hinner aldrig jämföra versionen. SPEC-4.3.3 säger det nu som det
  är. Att läsa `abi`, `name` och `fallback` ur ett manifest som klienten annars inte kan läsa är
  inte byggt, och står som ett ignorerat test i backloggen:
  `spec_4_3_3_a_newer_page_with_what_this_client_does_not_know_says_so_too`. Det behöver vara
  byggt i en släppt klient innan den första sidan för 1.2 finns, och det hindras inte av
  frysningen.
- **Lagret är inte mätt på en dator med inbyggd grafik.** Bilagan kräver för alltid fyra prover
  per pixel, en skuggkarta på 2048 × 2048 och nio uppslag i den. Hur fort det går på en bärbar
  utan eget grafikkort vet ingen. Provbygget för Windows finns (`Spela Hopp 3D.cmd`); det är
  ägarens att köra, och det är det enda granskarna bad om som bara han kan göra.
- **Gränsen 0,5 % är mätt mot två ritare:** Mesa i CI (0,007–0,010 %) och ägarens RTX 2080 Ti
  (0,001 %). Inget kort från AMD eller Intel och ingen Mac. Talet står nu i SPEC-11.3.3 och kan
  skärpas när fler är mätta.
- **Ett lutande golv med bild har inget eget test** (granskning 0034 och 0035 bad om det).
  Blandningen mellan två storlekar prövas nu rakt framifrån, där λ är lika i hela bilden. Där λ
  ändras från pixel till pixel håller bara guldbilderna emot.
- **Fullt bildminne prövas inte genom `dl_sprite`**, bara i cachen som `dl_sprite` och `dl_image`
  delar (`spec_6_5_1_image_decode_limits` i `vy-render`).
- **Bildernas mindre storlekar räknas inte mot cachens gräns** (granskning 0037, fynd 3). Det är
  beskrivet som en fjärdedel till, inte rättat. Gränsen är klientens egen och fryses inte.
- **Vad klientens egen räkning av lagret kostar på ägarens dator** är inte mätt (0037, fynd 8).
  Sedan måttet flyttades till SPEC-9.3.3 tvingar ingen fryst mening en klient att räkna så.
- **macOS har ingen väg genom grafikkortet.** En Mac-klient som släpps nu ritar lagret på
  processorn och lämnar enligt SPEC-11.3.4 bort ett tungt lager: den visar varken Hopp 3D:s eller
  Tassars värld, bara sidornas 2D-del och en rad om att sidan behöver ett grafikkort.

## Det som fryses och inte går att ångra

Varje tal i bilagan. De som en sida kan stöta emot:

- En bild på ett lager är kvadratisk med en sida som är en 2-potens, högst 1024.
- En lista har högst 4 096 `MESH`, och deras modeller högst 1 000 000 trianglar och 1 000 000 hörn.
- En instans har högst 4 096 levande modeller om sammanlagt 64 MiB, och en modell högst 65 536
  hörn.
- En lista har en `SCENE`, först i listan, över hela fönstret. Delad skärm, en andra kamera
  eller 2D under 3D kräver en ny opkod.
- Skuggkartan är 2048 × 2048, varje pixel har fyra prover, och skuggans två tal är 2,8 och 1/1000.
- `SPRITE` har inget ledigt fält: toning eller vridning kräver en ny opkod.

Större eller annorlunda kommer i så fall som nya importer i en senare version, bredvid de gamla.
Facit använder 106 av 4 096 `MESH` och 755 000 av 1 000 000 trianglar; inget av talen är trångt
för de sidor som finns.

## Efter det här

Frysningen själv är ett eget `spec:`-commit: statusraden, stycket i bilagans huvud och en
numrerad mening om att 1.1 är fryst. Sedan låses `docs/ABI-1.1.md` till sin SHA-256, som
1.0-listningen, och versionen blir 0.4.0. Inget av det görs förrän ägaren har sagt till.
