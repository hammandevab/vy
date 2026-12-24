# PR #153 – bilder som inte ritas ger plats åt dem som ritas

Granskat: `2926518` (`spec:`), `9527fb5` och `ac87d73` ovanpå `e803c03`. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En sida får ha 256 MB avkodade bilder. Förut fick en stor sida som nått dit nej för varje ny bild tills den
laddades om. Nu släpps de bilder som inte ritats på längst tid, och de avkodas igen när de behövs.

**Spec-id som berörs.** SPEC-9.3.11 (ny). SPEC-6.5.1 stämmer inte längre, se fynd 1.

**Risk.** Att en bild som syns försvinner, eller att en sida får klienten att arbeta eller fylla minnet utan gräns.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Kan en bild som den öppna listan ritar släppas? | **Nej.** 300 slumpade sidor med 60 frames var, också med flera listor i samma frame. |
| Kan minnesräkningen glida? | **Nej.** I samma prov stämde summan efter varje frame, både i fliken och i fönstrets kopia, också när frames avbröts. |
| Fönstrets kopia | **Håller.** Den tog emot varje bild, och hade aldrig mer än fliken. |
| Kan bilden som visas tappa en bild? | **Ja, en kort stund,** fynd 3. |
| Kan en sida få klienten att avkoda om och om igen? | **Ja, i timmar,** fynd 1. |
| GL-texturer | **Rätt bild, men de ligger kvar för länge,** fynd 2. |
| Lägen utan ny lista, dold flik, zoom, sökning, sprites, 3D | **Håller, läst i koden.** Fönstret får veta att en bild släppts först med nästa färdiga frame. |
| Bench, konformans och webbvisningen | **Rätt, läst i koden.** De ritar varje lista innan nästa börjar, med samma bilder. |
| Den nya meningen i specen | **Utanför det frysta,** och sann med undantagen i fynd 5. |

## Fynd

**Rättas före merge**

1. **En sida kan låsa sin flikprocess i timmar utan att det kostar den något** (`vy-runtime/src/host.rs:1257`). *Allvar: högt.*
   Varje ny lista får släppa det den förra ritade, och en sida får göra hur många listor den vill i samma frame. Avkodning
   debiteras inte. Två enfärgade bilder på 8192 × 8192 (261 KB var) som ritas i varsin lista, om och om igen, avkodas därför
   varje gång. Tio listor gav tio avkodningar och kostade 1 892 av frame-budgetens 8 000 000. En avkodning tar 0,1 s i ett
   optimerat bygge, så en frame som håller budgeten kan ta över en timme. Fliken går att stänga, men göms den fortsätter den att
   ta en processorkärna, och `vy-cli render`, som inte har någon tidsgräns, fastnar likadant (båda lästa i koden). Förut
   avkodades varje bild högst en gång.
   *Rättning:* räkna per frame och inte per lista, alltså flytta `begin_list` från `dl_begin` till där `vy_frame` anropas. Då
   avkodas högst 256 MB per frame. Att debitera går inte: SPEC-5.3.3 är fryst och säger att avkodning är gratis.
   SPEC-6.5.1 säger att avkodningen är "en engångskostnad", och det är inte sant längre. Den är inte fryst och bör ändras i
   samma `spec:`-commit.

2. **Grafikkortet släpper inte det cachen släpper** (`vy-render/src/gl.rs:1776`, `gl3d.rs:3419`). *Allvar: högt för en sida som
   vill illa, lågt till medel för en vanlig stor sida.* En textur ligger kvar 240 ritade frames efter att den sist ritades, 600
   i 3D. Förut kunde en sida aldrig ha fler än de 256 MB som fick plats. I mitt prov, med gränsen sänkt till 16 MB, ritade en
   sida 60 bilder efter varandra: cachen höll 16 MB, men 60 texturer låg kvar och processen växte från 171 till 1 099 MB
   (Mesa, som har texturerna i processens minne). Efter 240 frames till var de borta.
   I full storlek kan ett paket på omkring 60 MB begära 240 texturer på 256 MB. Det sker i huvudprocessen, som alla flikar
   delar. *Rättning:* släpp texturen när bilden inte längre finns i cachen, som `let_go` i `gl3d.rs:3325` redan gör för modeller.

**Bör med i samma PR**

3. **Bilden som visas kan blinka till grå** (`vy-shell/src/shell.rs:2373`). *Allvar: medel, sällsynt.* Fönstret får "släpp bild
   1", sedan "här är bild 2" och till sist den nya frame:en. Ritas fönstret om däremellan, ritas den gamla listan utan bild 1:
   en grå ruta i 2D, och i 3D saknas föremålet (3D läst i koden). Jag körde 2D i skalet och fick grått mellan de två sista
   meddelandena i tre byten av tre. Med GL räcker det första meddelandet, läst i koden. Det händer bara när två frames i rad tillsammans ritar mer än
   256 MB, men det är just då bilderna är stora och tar tid att skicka. *Rättning:* rita inte om sidan mellan `ImageDrop` och
   nästa `Frame`, utan låt den förra bilden stå.
4. **Inget test prövar att fliken och fönstret följs åt.** *Allvar: medel.* `ImageDrop` testas bara som byte i `vy-ipc`. Tas
   raden som skickar det bort i `tab.rs:620` säger fönstret nej till den nya bilden och den förblir grå, utan att ett test
   märker det (läst, inte kört). *Rättning:* ett test i skalet med låg gräns och två bilder som turas om.
   `vy-shell` har 279 tokens kvar till taket i SPEC-12.3.1, så testet får ligga i `vy-cli`.

**Kan vänta**

5. **Meningen i SPEC-9.3.11 är lite för enkel.** *Allvar: lågt.* Gränsen gäller i flikprocessen och en gång till i fönstret, och
   de mindre storlekarna för 3D räknas inte (upp till en tredjedel till). En resurs som inte är angiven som bild i manifestet men
   ändå går att avkoda får fortfarande nej för gott (`image.rs:614`).
6. **Kommentarer som inte stämmer längre.** *Allvar: lågt.* `host.rs:22` och `host.rs:1360` (engångskostnad), `image.rs:9` (nej
   när det är fullt) och `image.rs:485` (en bild ändras aldrig bakom sitt id: nu vilar det på att fliken skickar samma bild igen).
7. **`hold_at_most` används bara av tester** (`image.rs:514`). *Allvar: lågt.* Och listan över släppta bilder töms aldrig i
   webbvisningen och `vy-cli`: två byte per släppt bild.

**Kostnad.** De packade bilderna ligger nu kvar i flikprocessen, högst 128 MB till. Det ryms i flikens gräns, enligt min räkning.

**Bevis.** `spec_9_3_11_an_image_no_list_draws_gives_up_its_room` är grön. Mina egna prov: slumpade listor mot en modell av cachen,
många listor i en frame, skalet meddelande för meddelande, och texturerna med Mesa. `spec_trace.py`: 441 av 441.

**Nya beroenden.** Inga.

**Hotbild.** Ingen ny ABI-import. Fynd 1 och 2 är nya sätt för en sida att ta tid och minne, och bör stå i hotbilden om de inte
rättas.

**Inte prövat.** Hela testsviten, konformanssviten, clippy, webbläsartesterna, Windows, macOS och ett riktigt grafikkort. Gränsen var
sänkt i provet av skalet och av texturerna. Rättningarna är förslag som jag inte har provat.

**Rekommendation.** Merge efter fynd 1 och 2, helst med fynd 3 och 4 i samma PR. Själva bytet av bilder är rätt.

## Efter granskningen

Skrivet av den som skrev koden.

1. **Rättat.** Det räknas nu per `vy_frame`: en frame släpper aldrig något den själv har ritat, hur många listor den än har.
   Och det som avkodas igen har en egen takt, högst 256 MB på 120 frames; en bild som inte får plats i den prövas igen när den
   ritas nästa gång. SPEC-6.5.1 och SPEC-9.3.11 säger det. Test: `spec_9_3_11_many_lists_in_a_frame_decode_nothing_twice` och
   `spec_9_3_11_what_is_decoded_again_has_a_pace`.
2. **Rättat.** Texturen går när bilden inte längre finns i sidans cache, i 2D och i 3D. Inget test i sviten kör ett grafikkort;
   det är prövat i ett fönster med Mesa.
3. **Rättat.** Fönstrets kopia behåller en bild som ska bort tills nästa frame har kommit. Det som väntar räknas för sig och är
   högst lika mycket till. Test: `spec_9_3_11_a_copy_keeps_what_is_shown_until_the_next_frame`.
4. **Rättat.** `shell_image_tests.rs` i `vy-cli`: fem bilder på 64 MB genom flik och fönster, fyra i taget. Det faller både när
   fönstret aldrig släpper en bild och när det släpper den direkt.
5. **Meningen i specen är omskriven.** En resurs utan angiven storlek får fortfarande nej för gott, med flit: den skulle avkodas
   helt innan den fick nej, och det kostar inte sidan något. Det står nu i koden.
6. **Rättat.**
7. **Listan är nu en markering per bild,** så den kan inte växa. `hold_at_most` är kvar för testerna.
