# Grenen landminor – Arena 24: tre landminor för 3 000

Granskad: `fraktionsklader..landminor` (`ec0fe0d`, `9612c1d`), två commits. Jag skrev inte koden och
har inte ändrat i den. Mina tester ligger i `modules/arena/rules/src/review_0100.rs` (elva) och
`modules/arena/src/review_0100.rs` (två); en rad i varje `lib.rs` tar in dem. Sex är gröna och sju
ignorerade: de visar fynd 1, 2, 3 (två), 5, 6 och 7.

**Dom.** Slå ihop efter fynd 1–3. Minorna gör det ägaren bad om, motorn utan tick håller med dem,
och de kostar rummet lite. Men:

- **Bör:** det andra lagets svar säger när en mina lades, och därmed var den ligger, på
  centimetern (fynd 1). När den som lade den går får det första laget veta var den ligger (2). En mina
  som läggs mot en vägg hamnar i väggen, och en mina går av genom en vägg och skadar då ingen (3).
- **Bör, ditt beslut:** balansen. En mina dödar ingen med full hälsa, två på samma ställe dödar
  vem som helst, och det andra laget kan aldrig se dem (4).
- **Liten:** tolv minor i rummet delas av båda lagen (5). Butiken når under fönstrets kant i
  640 × 480 (6). En nykomling på den avgångnes plats får minans dödande (7). Bevisen visar
  mindre än de säger, och rummets tester lägger ingen mina (8). Småsaker (9).

**Vad ändrades.** `nade::MINE` är en femte granat: 3 000 för tre, plats 7 i handen, tangent 8.
Avtryckaren lägger minan en halv meter framför fötterna (`lay_mine`). Efter 1,5 s är den
armerad, och var 100:e ms prövas om någon den är emot står inom 0,7 m; då går den av som en
spränggranat (`mine_beat`). Minorna försvinner vid nästa runda. I Sist kvar finns minor bland
vapnen, två åt gången. Trådens version är 21: den egna vyn har antalet minor och lagets minor,
och läggningen är tom för det andra laget. Sidan har en rad i butiken (fem rader i en grupp),
siffran i HUD, "lägg", modellen i handen och på marken med ett blinkande ljus, och ett ljud när
en lagkamrat lägger en. Ett nytt fall heter `minor`, elva bilder ritades om, och `ringen` körs nu
på frö 3.

**Spec-id som berörs.** Inga ändras. SPEC-4.1.4: `arena.wasm` är 6 972 040 byte (+5 580), 83 %
av 8 MiB och under taket på 7 400 000. SPEC-12.2.4: dyraste bilden är 98 %
(`stadentornettrangsel` frame 132); på `fraktionsklader` var det 87 % (`ielden`). Se Bevis.

**Risk.** Fynd 1 och 2 kräver en sida som läser rummets svar själv; en vanlig sida visar inget.
Fynd 3 drabbar den som står mot en vägg när den lägger en mina. Den förlorar 1 000 och märker
det först när minan smäller utan att skada någon. Inget kraschar, och rummet och sidan är
överens.

**Bevis.**

- **Tester:** reglerna har 304 gröna och 2 ignorerade, med mina 309 och 8. Sidan har 321 och 1,
  med mina 322 och 2, också i modulens `cargo test --workspace`. Mina sju ignorerade faller med
  `--include-ignored`. fmt är rent, och clippy med testerna och för wasm32 är rent. `vy-room`s 17
  Arena-tester är gröna; de fem tillsammans kostar 294 762 221 bränsle mot taket på 309 330 000.
  Bottar lägger inga minor, så den siffran prövar inte minorna.
- **Konformans:** alla 69 Arena-fall är ok med 0,000 %. Jag byggde `arena.wasm` från grenens
  huvud med `tools/build_modules.sh arena` och använde `vy-cli` i `vy-p7`. Basen byggde jag på
  samma sätt i en kopia. `stadentornettrangsel` gick från 85 % till 98 %. En kopia av grenen
  utan minans modell i byggordningen kostar lika mycket på byten när. Ökningen kommer alltså från
  bilden: matchen i Sist kvar blev en annan när minorna kom bland vapnen. Minans kod ligger inte
  bakom den. Grinden har nu 2 % kvar.
- **Motorn utan tick** (grönt test): tre minor läggs vid olika tider. Tre andra går fram och
  tillbaka över dem, en på cykel. `advance` och `advance_by_ticks` ger samma rum var 37:e ms i
  11 s, och minorna går av i båda.
- **Kostnad** (grönt test, mätt här): ett rum med tio bottar i tre minuter har 12 564 tick, med
  tolv minor utom räckhåll 14 253 (+13 %). Tiden ökar med omkring 4 %, och de dyraste tio
  sekunderna med 1–2 %. Fyra personer som står still har 0 tick i minuten utan minor och 600 med;
  det är 0,23 ms. Det fullaste svaret på Kanalen växer från 4 221 till 4 425 byte av 6 144.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen ny import. Grenen rör varken `SPEC.md`,
`docs/SPEC-fryst.txt`, `docs/ABI-*`, Hopp eller 3D-facit.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Determinism, `advance` mot `advance_by_ticks` | Håller, se Bevis. `mine_at` ingår i `next_event`, och en mina som läggs, armeras eller går av ger samma tick. |
| Rummets bränsle | Litet, se Bevis. Men inget test i `vy-room` lägger en mina (fynd 8). |
| Läckor | Vyn har bara de egna minorna och lagets minor; i Sist kvar bara de egna. Antalet gäller bara den egna figuren. Ljudet hörs bara för en lagkamrat. Men läggningen märks ändå: fynd 1 och 2. |
| Fler än man bär | Går inte. `take` kräver en mina, varje läggning drar av en, och köp kräver noll. Den som dör förlorar sina olagda minor, som granater. |
| Fel ställe | Död, frysning, mellan matcher och på cykel stoppas av `pulled`. Efter en vunnen runda går det, som med granater, och minan försvinner vid nästa runda. Genom och i väggar: fynd 3. I luften läggs minan på golvet rakt under, hur långt ner det än är (fynd 9). |
| Fel utlösning | Det egna laget, den som lade minan, döda och ingen före armeringen: aldrig (grenens test och mina). Genom en vägg: ja, fynd 3. |
| Kantfall | Den som lade minan dör: dödandet är ändå hans, som med en granat. Han går: fynd 2 och 7. Eget lag inom 7 m får 85 % av skadan, som av en spränggranat. Den som står på minan när den armeras får den under sig då. Två minor på samma ställe går av i samma slag (fynd 4). Cykel: se fynd 9. Laget följer platsen och byts aldrig under en runda. Sist kvar: den som har två och hittar två får tre, och en går förlorad. |
| Balans | Fynd 4. |
| Sidan | Tangent 8 och tangenter sparade före minan fungerar (grönt test). Butiken: fynd 6. HUD och modellen: fynd 8 och 9. `Client::fire`: fynd 9. |

## Fynd

**1 (bör). Det andra laget kan läsa när och var en mina lades.**

- Läggningen blankas för det andra laget (`write_view`), men den behåller sin tid och sin plats
  bland händelserna. En händelse av slag 0 med en tid uppstår bara så.
- I samma millisekund börjar läggarens kurs om (`rewalk`), och kursen ger var han stod. Hans
  `yaw` säger åt vilket håll han lade minan. En halv meter åt det hållet ligger minan. Testet
  räknar ut platsen ur det andra lagets svar och träffar på 0,0 m.
- `EXEMPEL.md` och grenens test lovar att det andra laget inte får minorna i svaret. Det håller
  för en vanlig sida men inte för någon som läser svaren själv. Figurernas platser är redan öppna
  för alla, men minorna var tänkta att vara dolda.
- Rättning: lägg inte läggningen bland händelserna. Laget kan i stället höra en mina som är ny i
  `w.mines`. Kör `rewalk` bara när handen byts, efter den sista minan; då ser alla att handen
  byts ändå.
- Test: `review_0100_the_other_team_cannot_tell_when_and_where_a_mine_was_laid`, ignorerat.

**2 (bör). När läggaren går ser det första laget minan.**

- Blankningen avgör laget utifrån vem som har läggarens plats nu. En tom plats är `Figure::EMPTY`,
  och den hör till lag 0. Lämnar en spelare i lag 1 rummet medan läggningen är bland de 24
  senaste händelserna, får lag 0 den med minans exakta plats. Det gäller när rummet inte fyller
  med bottar.
- Rättning: lägg läggarens lag i händelsen, till exempel i `b`. Med rättningen i fynd 1 försvinner
  felet helt.
- Test: `review_0100_a_mine_stays_hidden_from_the_other_team_when_its_layer_leaves`, ignorerat.

**3 (bör). Minor i väggar och genom väggar.**

- `lay_mine` lägger minan 0,5 m framför figurens mitt, men figuren är 0,4 m bred åt varje håll.
  Den som står mot en vägg och vänder sig mot den lägger alltså minan 0,1 m in i väggen. Väggens
  topp är för hög att stå på, så minan hamnar på golvet inne i väggen. Samma sak händer mot en
  låda som är högre än 0,3 m.
- Utlösningen frågar inte vad som står emellan. Den som står på andra sidan en tunn vägg inom 0,7 m
  utlöser minan, men smällen frågar: den skadar ingen. Det gäller panelen på Kanalen (0,2 m) med
  minan i väggen: den som står 0,50 m bort på andra sidan utlöser den, och båda har 100 kvar. Med
  minan lagd snett mot panelen, på rätt sida, utlöser den som står 0,65 m bort på andra sidan.
- Rättning: gör som `drop_held`. Lägg minan framför bara om det finns plats där
  (`fits`, `shot::clear` i midjehöjd), annars vid fötterna. Pröva sedan i `mine_beat` samma linje
  som smällen, från minan till figuren.
- Tester: `review_0100_a_mine_is_not_laid_inside_a_thin_wall` och
  `review_0100_a_mine_is_not_set_off_through_a_wall`, ignorerade.

**4 (bör, ditt beslut). Balansen.**

- Mätt med grönt test. En mina rakt under en figur med full hälsa tar 81 utan väst och 52 med
  väst och hjälm; vid kanten (0,69 m) 75 och 48. Ingen med full hälsa dör av en. Två på samma ställe
  dödar alla: den som lägger två utan att flytta sig får dem på samma punkt, och båda går av i
  samma slag. Med tre köpta blir det en säker fälla och en till.
- Det andra laget ser aldrig en mina, inte ens vid fötterna, hör ingen läggning och kan inte
  röja den. Smällen är en spränggranats och skadar alla inom 7 m som den når, eget lag 85 %.
- 3 000 är som en karbin (2 700) eller automatkarbin (3 100), och belöningen är 300 per dödad
  som för granater. Priset tycker jag är rimligt. Frågan är om osynlig och staplad är som du vill.
  Två vägar: (a) högst en mina inom ungefär 1 m från en annan; (b) det andra laget ser ett svagt
  ljus inom ungefär 2 m. Jag skulle välja (b).

**5 (liten). Tolv minor delas av båda lagen.**

- `MINES` är 12 för hela rummet. Har ett lag lagt tolv kan det andra inte lägga någon: den
  trettonde stannar i handen och inget sägs. Sidan spelar ändå läggningens ljud och byter hand
  efter den sista. Fem som köper är 15.
- Rättning: plats för 30 (tio figurer × tre), eller låt den trettonde ta läggarens egen äldsta
  plats. I Sist kvar kan en spelare hitta fler än tre.
- Test: `review_0100_each_team_may_lay_its_mines`, ignorerat.

**6 (liten). Butiken når under fönstrets kant i 640 × 480.**

- Med fem rader i en grupp blir butiken 544 px hög i ett fönster som är 480 högt. Raderna
  Landminor och Machete (480–499) och raden om hur man köper (516) hamnar under kanten. Med fyra
  rader var den 478 och fick plats. Granskning 0075 prövar butikens bild i det fönstret. I
  1280 × 800, 1280 × 720, 800 × 600 och 400 × 600 får alla rader plats.
- Test: `review_0100_every_row_of_the_shop_is_in_the_window`, ignorerat.

**7 (liten). Nykomlingen får den avgångnes minor.**

- Smällen räknar läggaren så länge platsen har någon i läggarens lag. Lagen är platsernas
  udda och jämna nummer, så den som tar en tom plats är alltid i samma lag. Den nya, som inte
  spelar förrän nästa runda, får dödandet och 300. I testet går det från 0 dödade och 800 till 1
  och 1 100. Granater har samma kontroll, men de lever i 2 s och minor en hel runda.
- Rättning: spara läggarens `since` i minan och jämför den.
- Test: `review_0100_a_mine_of_one_who_left_is_not_the_newcomer_s`, ignorerat.

**8 (liten). Bevisen visar mindre än de säger.**

- Inget test i `vy-room` lägger en mina. `same_bytes` köper bara föremål 110–112 och väljer bara
  plats 0–5, så modulen på servern kör aldrig `lay_mine` eller `mine_beat` i ett test. Lägg till
  114 och plats 7 i tärningen.
- `minor` visar en mina, inte två. Den närmaste ligger under bildens kant; jag avkodade fallets
  svar, och båda finns där. Båda är armerade och blinkar i takt, så "den närmaste blinkar" stämmer
  inte heller.
- Grenens sidtest tar minan i handen före varje läggning. Därför prövar det inte att nästa mina
  är i handen av sig själv.
- `stadentornettrangsel` ligger på 98 %. Nästa ändring av matchen i Sist kvar kan fälla grinden av
  skäl som inte har med den ändringen att göra.

**9 (liten). Småsaker.**

- HUD: siffran för antalet minor täcker minans röda ljus (syns i `minor`).
- `Client::fire`: efter den sista minan väntar sidan 600 ms och inte vapnets dragtid (300–1 000).
  Den skickar heller ingen rörelse, som den gör efter en granat (`moving_again`). Båda rättas av
  nästa svar, så det märks bara med lång fördröjning. Läst, inte prövat.
- Minorna vrids efter sin plats i listan (`k * 1.3`). När en går av vrider sig de andra på stället.
  Vrid dem efter platsen i stället. Läst.
- Slaget var 100:e ms: en cykel som passerar 65 cm från minan utlöste den 6 gånger av 10, och
  vid 69 cm 2 av 10. En som springer med kniv vid 69 cm: 5 av 10. Inom 60 cm alltid. Det tycker
  jag duger.
- I luften läggs minan på golvet rakt under, även från kajen ner i kanalen. Minor som ligger kvar
  när alla gått fortsätter att prövas i lobbyn; det är ofarligt. Läst.

## Det jag inte prövade

Fönstret och GL-vägen, macOS och Windows. Ljuden har jag läst men inte hört. Minans modell har jag
bara sett i `minor` och i handen, inte på marken på nära håll i andra vinklar. Rummets modul med
minor har jag inte kört (fynd 8); bränslet mätte jag med reglerna här, inte i wasm. Jag spelade
inte. Prestandagrinden och `cargo test --workspace` i roten körde jag inte.

## Rekommendation

Rätta fynd 1–3, ta bort `#[ignore]` från deras tester och slå sedan ihop. Bestäm fynd 4. Ta fynd 5–8
i nästa vända. Fynd 5 och 6 är små, och fynd 8 bör med innan fler ändringar görs i Sist kvar.

## Efter granskningen

Rättat av byggagenten; alla sju ignorerade tester är gröna utan `#[ignore]`.

| Fynd | Vad som gjordes |
| --- | --- |
| 1 | Läggningen är ingen händelse längre (`hap::MINE` är borta), och läggarens kurs börjar om bara när handen byts efter den sista minan. Laget hör en ny mina när den kommer i listan över minor den känner till. |
| 2 | Följer av 1: det finns ingen händelse att blanka. Testet prövar nu att det första laget varken får minan eller någon händelse vid den. |
| 3 | Minan läggs framför bara där det finns plats (`fits`) och inget står emellan i midjehöjd, annars vid fötterna, som ett släppt vapen. Den går av bara om linjen från den till bröstet eller huvudet är fri, samma linje som smällen frågar. Två tester placerade figurer i en vägg (Sist kvar spelas på Staden, inte Kanalen, och läggaren i fynd 7 stod i husets hörn); de står nu fritt. |
| 4 | Ägarens beslut tog jag enligt hans stående besked: (b). Den som står inom två meter (`MINE_SEEN`) får det andra lagets mina i svaret och ser ett svagt ljus. Priset står kvar. |
| 5 | Plats för 30 minor. Är alla tagna tar en ny platsen av läggarens äldsta, annars av den äldsta i laget som har flest. |
| 6 | Ett fönster för lågt för rader på 22 får lägre rader, ner till 16; i 640 × 480 blir de 17,5 och allt får plats. Andra fönster är som förut. |
| 7 | Minan minns läggarens `since`. Har platsen fått en ny är minan ingens: den skadar alla, och ingen får dödandet. |
| 8 | `vy-room`: med en inställning köper den första spelaren minor när den har råd och får, och lägger dem; testet kräver att minst en låg utom i Sist kvar, där det inte finns någon butik. Tärningen tar alla fem granater och plats 7. `minor` visar nu båda minorna, längre bort. Sidans test tar minan i handen en gång. |
| 9 | Antalet står bredvid bilden. Efter den sista minan väntar sidan vapnets dragtid och skickar rörelsen igen. Minorna vrids efter sin plats. Resten lämnas. |

`stadentornettrangsel` ligger kvar på 98 % av budgeten; det får nästa ändring i Sist kvar ta.
