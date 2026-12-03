# PR #40 – Tassar: ett samarbetsspel för två, och höger Ctrl som sidans tangent

Commit `6341811`, `10681df` och `7d353d1`, mot `2c2d136`. Granskaren skrev ingen av koden. Inget i
arbetskopian är ändrat. Modulens tester och de grindar uppdraget pekade ut är körda i repot. Egna
prober och medvetna fel är körda i kopior av `modules/tassar` under `/tmp`, mot arbetskopians
vy-sdk och med repots verktygskedja 1.97.0.

**Vad ändrades.**
- **Tassar** (`modules/tassar`): ett spel för två vid samma tangentbord, ritat i 3D-lagret. Två
  hundar, fem banor på fem platser, 13 egna tester, sex konformansfall och ett budgettest.
- **vy-shell**: höger Ctrl ensam gör inga kortkommandon när inget textfält har fokus.
- **Texter och provbygge**: EXEMPEL.md, noteringar, och Tassar i Windows-provet med egen `.cmd`.

**Spec-id som berörs.**
- **Ändrat:** inget. `git diff --stat` är tom för `SPEC.md`, `vy-abi`, `docs/ABI-1.*.md`,
  `modules/hopp`, `modules/hopp3d`, `vy-sdk`, `vy-runtime`, `vy-render` och `docs/3d-lager`.
- **Det testerna håller:** SPEC-5.3.3 och SPEC-12.2.4 (nytt test i vy-cli), SPEC-D.4.1.
  `spec_trace` säger "172 id:n i SPEC.md, 172 spårade".
- **Motsägs:** SPEC-8.2.4, för höger Ctrl (fynd 3).

**Risk.**
- **Det ägaren möter när han spelar.** I huset (bana 3) finns en grop som bara R tar en ur, och
  en knapp som inte syns när den behövs (fynd 1 och 2). Båda ligger på vägen genom banan.
- **Alla som använder klienten.** Höger Ctrl slutar kopiera, söka, zooma och byta flik på alla
  sidor där inget textfält har fokus, inte bara i spel (fynd 3).
- **Budget och säkerhet.** Liten. Dyraste bildruta är 45 % av bränslet. Dyraste bild jag hittade
  är 47 % av rasteriseringens budget. Sidan begär ingen capability och har inga nya importer.
- **Påståendet "ingen klarar banan ensam".** Det stämmer i mina sökningar: varje bana har moment
  som kräver två (tabellen nedan). Men testet som ska bevisa det bevisar det inte (fynd 4).

**Bevis – det här har jag kört.**
- **Modulens grindar är gröna.** `cargo fmt --check`, `cargo test` (13 gröna på 0,1 s) och clippy
  för wasm32 med `-D warnings`. `check-abi` säger "ABI 1.1: OK". Modulen är 187 773 byte och byggd
  efter sista ändringen i källan.
- **Konformansen** (`conformance --stats tassar`): sex nya fall, 0,000 % avvikelse, träden
  stämmer. Dyraste bildruta 3 559 634 bränsle (44 %), en bildruta i spel 0,35–0,51 M. Inga äldre
  guldbilder är ändrade, och inget ignorerat test har blivit grönt: allt är nytt.
- **Budgettestet** `spec_5_3_3_tassar_keeps_the_budget_on_every_course`: grönt på 141 s. Det
  skriver 45,0 % (hamnen byggs) och 37 % för bilden (trädgården i 1280 × 800).
- **Skalets test** `the_right_ctrl_key_alone_is_the_pages`: grönt på 3,3 s.
- **Tolv medvetna fel**, ett i taget, mot modulens 13 tester:

  | Felet | Fälldes av |
  | --- | --- |
  | Färgat golv bär båda hundarna | `a_floor_carries_only_its_dog` |
  | Rosa ledning nöjer sig med en knapp | `the_wires_do_what_they_say` |
  | Kopplet borta | `the_leash_holds_the_two_within_the_eye` |
  | Ingen kan stå på den andras huvud | tre tester |
  | Alla knappar dröjer 6 s | fyra tester |
  | Trädgårdens bro ligger alltid ute | **inget** |
  | Alla sex skjutbroar ligger alltid ute | **inget** |
  | Hoppet 2,9 högt i stället för 1,7 | **inget** |
  | Broarna ute, hoppet 2,9 och kopplet borta | bara koppeltestet |
  | Kojan nöjer sig med en hund | **inget** |
  | Vänster Ctrl hoppar också för Lakrits | **inget** |
  | sin och atan2 ur std i stället för libm | **inget** |

- **En ensam hund, sträcka för sträcka.** Kopplet av, den andra kvar vid starten, 60 000
  slumpade försök per sträcka och hund (17 sträckor). Det är en sökning, inget bevis.
- **Mått ur spelet:** ett hopp är 1,70 högt och 3,41 långt. En ensam hund klarar ett gap på 4,46
  och en kant på 2,0. Från kompisens huvud i ett språng bär det över ett gap på 8,06.
- **Vad ögat ser.** Jag räknade siktlinjen från ögat till hundar och knappar, mot alla block.
- **Vilken rad som visas när.** Jag loggade raden nederst medan testspelarna gick varje bana.
- **34 egna bilder** genom `vy-cli conformance --root /tmp/…`: varje mötesplats och kojan på
  alla banor, med hundarna ihop och isär, samt 400 × 600 och skala 2. Bilderna vid mötesplatserna
  är gjorda med modulens `peek`-bygge, som ritar likadant.
- **Guldbilderna.** Jag har tittat på alla sex och på Hopp 3D:s. De fem platserna är tydligt
  olika: grön trädgård med damm, brygga i kvällssol, rum med parkett och soffa, tak om natten,
  snö. Ingen liknar Hopp 3D:s öar i himlen. Hundarna går lätt att skilja: Kex ljus med hängöron
  och orange halsduk, Lakrits mörk med spetsiga öron och blå. Inget är trasigt. Figurerna är
  byggda av sidans egna rundade lådor, och jag ser ingen likhet med någon känd figur.

**Bevis – det här har jag bara läst.**
- **Skalets nya regel** (`shell.rs:3427–3450`, `window.rs:582–588`). Jag har inte kunnat lägga
  in fel i vy-shell: disken har 4 GB fritt, och ett eget bygge ryms inte.
- **Inte kört:** hela sviten, `cargo test --workspace`, clippy för arbetsytan och
  `tools/test_modules.sh` (en annan process kör dem). Inte heller fönstret med grafikkort eller
  `.cmd`-filen i Windows.
- **Inte prövat:** om alla 22 ben går att ta (testspelarna tar 17), och påståendet att världen
  är för tung för processorn i ett fönster utan grafikkort (SPEC-D.7.8).

**Nya beroenden.** `libm 0.2.16`, låst, samma som `hopp3d` redan har. Den drar inte in något
(`Cargo.lock`: libm, vy-abi, vy-sdk). Commit-texten säger vad den gör och vad den drar in. Den
säger inte varför det inte går på 200 egna rader; skälet "lika på alla maskiner" räcker för mig.

**Hotbild.** Oförändrad. Inga nya importer eller opkoder. Skalets regel ger sidan fler
tangenter men ingen ny rätt: med höger Ctrl får den färre skrivningar till urklippet, inte fler.

**Rekommendation.** **Merge efter fynd 1, 2 och 3.**
- Fynd 4–8 bör rättas, helst innan provbygget går till ägaren.
- Resten är noteringar.

## Banorna, moment för moment

| Bana | Moment | Krävs två? |
| --- | --- | --- |
| 1 Trädgården | bäcken (2,2 bred) | nej, som tänkt |
| | dammen (7 bred, gul bro) | ja |
| | terrassen (2,6 hög) och hissen | ja |
| | rosa knapparna | ja |
| 2 Hamnen | flotten | ja, men en ensam hund kan ta sig över (fynd 5) |
| | språngbrädan | ja |
| | vindbryggan | nej: den som håller knappen hinner själv över |
| 3 Huset | gången med dammsugarna | ja |
| | möblerna, diskhon | nej, som tänkt |
| | köksbänken och lådan | ja |
| | rosa knapparna | ja |
| 4 Taken | orange och blå bro | ja, den andra måste åka |
| | en väg var | nej |
| | sista gapet (6 brett) | ja |
| 5 Fjället | kanten och isstegen | ja |
| | de två broarna | ja |
| | linbanan | nej, den går själv |
| | gejsern | ja |
| | rosa knapparna | ja |

Kan ett fall eller en mötesplats lämna någon strandsatt? Jag hittade inget läge där R inte
hjälper. Jag hittade ett läge där bara R hjälper (fynd 1) och ett där det krävs R eller ett
fall med flit (fynd 8). I övrigt räcker det att den som är kvar håller en knapp eller lånar ut
huvudet.

## Fynd

1. **Måste rättas – I huset finns en grop som man inte kommer ur, och hunden syns inte där.**
   - **Vad händer.** Mellan köksbänken och hyllan med kojan (z 63–69) ligger golvet 4,6 lägre.
     Där finns varken vatten eller fallgräns. En hund som går över bänkens kant innan bron är ute,
     eller kliver av skärbrädan åt sidan, landar där. Det räknas inte som fall, och bara R tar
     den därifrån.
   - **Det syns inte.** Hela gropen är skymd av bänken: 341 av 341 platser där en hund kan stå.
     Raden nederst säger då "Kojan! Ställ er båda på mattan framför den." eller talar om de rosa
     knapparna. Ingen av dem nämner R.
   - **Så prövade jag.** Kex gick rakt fram från bänken och stod sedan på (0; 0; 68,7) med 0
     fall. 4 000 slumpade tangentval tog honom högst 1,70 upp. `course.rs:705–727` har ingen zon
     där. Överallt annars slutar ett snedsteg i ett fall och en ny start på mötesplatsen.
   - **Förslag.** Lägg en zon på gropens golv, som i trädgårdens bassäng. Lägg också ett test:
     från varje plats där en hund kan stå finns en väg vidare eller ett fall.

2. **Måste rättas – Husets bortre gula knapp syns inte när den behövs, och raden kommer för
   sent.**
   - **Knappen.** Den ligger på (3; 23,4), fyra enheter bakom en bokhylla som är 2,2 hög
     (`course.rs:634`, `644`). Med Kex på den hitre knappen är den skymd var Lakrits än står i
     eller bortom gången (fyra lägen prövade, också vid kopplets slut). Den som står på den har
     fötterna skymda. Knappen syns först när båda är förbi gången. Noteringen säger själv att en kant över
     2 skymmer.
   - **Raden.** Den väljs efter mitten mellan hundarna (`lib.rs:336`). "Stanna dem från den här
     sidan också" kom när Kex redan var mitt i gången (z 17,6) och Lakrits stod på knappen.
   - **Samma sak i trädgården.** "Den blå knappen kör hissen" kom i bildruta 1373, när Kex redan
     stod uppe. Dessförinnan stod det "Hoppa upp på kompisens huvud", fast en redan var uppe.
   - **Förslag.** Flytta knappen till gångens mynning, (0; 21,5): där syns den i alla fyra lägen.
     Låt raden följa den hund som är längst fram. Lägg ett test som räknar siktlinjen till varje
     knapp i de lägen banans väg har.

3. **Måste rättas eller beslutas – Höger Ctrl följer inte längre SPEC-8.2.4, och alla sidor
   tappar höger Ctrl som kortkommando.**
   - **Vad koden gör.** Med höger Ctrl ensam och inget textfält i fokus blir `ctrl` falskt
     (`shell.rs:3446–3450`). Då hoppas blocket på rad 3524 över. Ctrl+V klistrar inte in. Ctrl+C
     och Ctrl+X ger ingen kopieringsgest och kopierar inte markerad text. Ctrl+A markerar inte.
     L, F, T, W, Tab och zoomen gör ingenting. Sidan får tangenterna med Ctrl-biten satt, så
     SPEC-A.5.1 håller.
   - **Mot specen.** SPEC-8.2.4 lovar att sidans skrivning till urklippet lyckas under "det
     `KEY_DOWN` för Ctrl+C eller Ctrl+X som värden levererat", och att Ctrl+V kommer som
     `TEXT_INPUT`. Sidan kan inte skilja höger Ctrl från vänster. Med höger får den nu tangenten
     men nekas skrivningen, och får ingen text.
   - **På vanliga sidor.** Den som markerar text i ett dokument och trycker höger Ctrl+C får
     ingenting i urklippet. Höger Ctrl+F söker inte, och höger Ctrl med plus zoomar inte.
   - **Så prövade jag.** Läst, inte kört. Testerna för SPEC-8.2.4 skickar bara modifierarbiten
     och går därför vägen "en Ctrl som skalet aldrig såg gå ner", som är som förut.
   - **Förslag.** Låt höger Ctrl ensam bara stänga av skalets egna kommandon (L, F, T, W, Tab,
     zoom, markera allt). Behåll C, X och V: C och X når sidan ändå, och ingen av dem är en
     tangent i spelet. Lägg ett test som trycker ner höger Ctrl och sedan C. Det andra valet är
     att ändra meningen i SPEC-8.2.4 i ett eget `spec:`-commit, med ägarens ja.
   - **Till ägaren.** Regeln gäller alla sidor, också efter förslaget: höger Ctrl+W stänger inte
     en flik, höger Ctrl+F söker inte. Det är priset för höger Ctrl som hopptangent.

4. **Bör rättas – Testet `no_course_can_be_finished_by_one` bevisar inte att ingen klarar banan
   ensam.**
   - **Varför.** Testet låter en hund gå båda spelarnas steg i tur och ordning, med den andra
     kvar vid starten. Kopplet stoppar den 18 enheter från starten, och kojorna ligger 55–97 bort.
     Utan koppel går den fram och tillbaka och fastnar ändå. Villkoret godtar dessutom varje fall
     (`tests.rs:158`).
   - **Så prövade jag.** Broarna ute, hoppet 2,9 högt och kopplet borta: testet är fortfarande
     grönt. "Kojan nöjer sig med en hund" fälls inte av något test.
   - **Förslag.** Tre små tester i stället: (a) en hund på kojans matta vinner inte, två gör det;
     (b) varje gap som en knapp överbryggar är bredare än 4,46 och varje kant för två högre än
     2,0, mätt ur spelet; (c) en sökning som min, från varje mötesplats med kopplet av.
     Rätta sedan orden i EXEMPEL.md och commit-texten.

5. **Bör rättas – Flotten i hamnen går att ta ensam.**
   - **Hur.** Stå på gröna knappen tills flotten är över. Släpp, spring, hoppa på flotten när den
     kommer tillbaka, spring över den och hoppa av dess bortre ände. 402 av 35 640 prövade sätt
     tog en ensam hund över, med kopplet på. Det första hoppet har gott om tid. Det andra har
     ungefär 20–80 ms.
   - **Förslag.** Flytta bortre bryggan en enhet längre bort, eller låt flotten gå hem fortare.

6. **Bör rättas – Uppgifter i texterna stämmer inte med vad jag mätte.**

   | Var | Det står | Jag mätte |
   | --- | --- | --- |
   | EXEMPEL.md 553, commit `10681df` | högst 2 000 hörn per bildruta | 2 019–3 776; taket är 4 499 |
   | EXEMPEL.md 564, noteringen 39 | dyraste bild 37 % | 47 % (trädgårdens mötesplats), 45 % (fjällets tredje) |
   | EXEMPEL.md 527 | ett hopp räcker till 1,7 | en kant på 2,0 går att ta ensam |
   | EXEMPEL.md 532, raden i huset | dammsugarna "går att kliva på" | de är 0,5 höga: man måste hoppa |
   | noteringen 35 | störst modell är en häck | det är terrassen, `Block(6)` |

   - **Hörnen.** `three.rs:249` tar modeller tills summan nått 2 000, och stannar inte före.
     Bränslet håller ändå: 45 %.
   - **Bilden.** Mina tal är från 1280 × 800, med hundarna stående på mötesplatsen. Budgettestet
     mäter bilden vid kortet och i bildruta 90, nära starten (`budget_tests.rs:2222`, `2240`).
     Mät i stället vid varje mötesplats och vid kojan.
   - **Dammsugarna** har jag läst, inte kört: ett kliv är högst 0,3 (`STEP_UP`).
   - **EXEMPEL.md rad 5** säger att varje exempelsida bara har vy-sdk som beroende. `hopp3d` och
     `tassar` har också libm.

7. **Bör rättas – En hiss eller språngbräda som kommer ner på en hund kastar den åt sidan eller
   ger ett fall.**
   - **Vad händer.** Den som trampar på knappen först lyfter brädan tom. Kompisen går in under
     den. När knappen släpps flyttas hunden 1,34 enheter i sidled på en bildruta. Står den nära
     väggen räknas det som ett fall, och den börjar om på mötesplatsen.
   - **Så prövade jag.** Sju lägen under trädgårdens hiss och hamnens bräda: två gav fall, två
     gav flytten på 1,34 (`world.rs:617–652`).
   - **Förslag.** Låt det som kommer ner stanna på hundens huvud, eller skjut hunden ut i den
     takt plattan rör sig.

8. **Bör rättas – På fjället kan de två hamna på var sin sida om broarna utan väg till
   varandra.**
   - **Vad händer.** Båda är över den orange och den blå bron men har inte stått på mattan vid
     z 41 samtidigt. Faller Lakrits då, kommer han ner före den orange bron, som inte bär honom.
     Kex kan inte gå tillbaka över den blå. Det krävs R, eller att Kex faller med flit.
   - **Så prövade jag.** Ensam kom Lakrits till z 22,2 från den mötesplatsen. Gapen är 6 breda,
     och en ensam hund klarar 4,46.
   - **Mot noteringen.** Den säger att ingen kan hamna där den andra inte når (rad 27).
   - **Förslag.** Gör klippan mellan broarna till mötesplats, eller lägg mattan över hela vägen
     direkt efter den blå bron.

9. **Notering – Skalets regel har luckor i kanterna.** Allt är läst, inte kört.
   - **Fönstret tappar fokus med höger Ctrl nere.** Tangenten släpps då för skalet
     (`window.rs:582`). Kommer fokus tillbaka medan den fortfarande hålls, är nästa Ctrl+W ett
     kortkommando och stänger fliken, tills skalet ser en Ctrl gå ner igen.
   - **Flik utan sida.** Regeln frågar bara om ett textfält har fokus, inte om det finns en sida.
     I en tom flik utan fokus i adressfältet gör höger Ctrl+L och höger Ctrl+T ingenting.
   - **Alt+vänsterpil** går fortfarande bakåt i historiken (`shell.rs:3489`). Kex tumme ligger
     vid vänster Alt och Lakrits håller pilarna. AltGr, grannen till höger Ctrl, räknas som Alt.
   - **Vänster Ctrl+W** stänger fortfarande fliken, intill Kex W.
   - **Testet** prövar inte sökfältet, ett textfält på sidan, fokusförlusten eller att sidan
     verkligen fick tangenten med Ctrl-biten.
   - **Ingen höger Ctrl.** Många bärbara och Mac-tangentbord saknar tangenten. Lakrits kan då
     inte hoppa, och spelet har ingen annan tangent för det. Ägaren bad om just höger Ctrl.

10. **Notering – Två hundar kan mer än banorna räknar med.**
    - **Språng från huvudet.** Den som bär springer och hoppar, och den som åker hoppar i slutet
      av bågen. Den når över ett gap på 8,06. Så kom en hund över husets, takens och fjällets
      sista gap (6 breda). Den andra blir kvar, och de rosa knapparna vill ha båda. I huset
      hamnar bäraren i gropen.
    - **Häcken.** Från terrassen når en hund häckens topp (5,0) via huvudet och kan gå längs den
      förbi bassängen.
    - **Bron som dras in.** Den som står stilla på en bro när knappen släpps bärs till kanten,
      skrapas av där och faller. Den som går mot land kliver upp.
    - Ingenting av det låser spelet: ett fall eller R räcker.

11. **Notering – Färgorden.**
    - **"Den blå knappen"** är turkos (`3CD2E6`). Blått (`4C70F2`) betyder på taken och fjället
      "bär bara Lakrits". På fjället finns båda.
    - **"Den gula knappen"** ser orange ut i hamnens kvällsljus, och orange är Kex färg.
    - Texterna i övrigt är rak och riktig svenska: korten, raderna, manifestet, `.cmd`-filen och
      instruktionerna.

12. **Notering – Tre andra tester lovar mer än de håller.**
    - **`the_same_keys_give_the_same_game`** kör samma sak två gånger i samma process. Det
      fångar inte en maskin som räknar annorlunda. Lägg in ett känt slutvärde att jämföra med.
    - **`the_keys_are_a_dog_each`** prövar W, D och pil upp och höger, inte A, S, vänster och
      ner. Raden 385 är alltid sann. Inget test säger att andra tangenter inte styr.
    - **`no_model_is_more_than_a_frame_builds`** håller 2 500 hörn per modell. Talet har ingen
      koppling till `CORNERS_A_FRAME` (2 000) eller till bränslet.

13. **Notering – Det semantiska trädet säger vad spelet är, inte vad som händer.**
    - En läsare får veta: spelet, banan, ben, tid, fall och raden om vad som ska göras.
    - Den får inte veta: var hundarna står, vilken knapp som är nere, att någon föll eller att
      en mötesplats togs. För ett spel i realtid är det rimligt.
    - Bildnoden upprepar raden i fältet och byter därför text varje sekund. Låt den vara fast.

14. **Notering – Det jag ser i bilderna.**
    - **Gula streck på gräset.** Där trädgårdens bro vilar sticker dess två kanter upp som streck.
      I guldbilden går ett av dem rakt genom Kex.
    - **Fältet överst** täcker kojan i fjärran på flera banor.
    - **På taken** är Lakrits mörk mot mörkblått. Han syns, men sämre än på de andra banorna.
    - **400 × 600** fungerar: kortet får plats och hundarna syns under det. Namnskyltarna nuddar
      varandra.

15. **Notering – Provbygget för Windows.**
    - `Spela Tassar.cmd` säger inte vem som ritade världen, som den för Hopp 3D gör. Utan
      grafikkort visas bara fältet och raderna (SPEC-D.7.8), och instruktionerna nämner det inte.
    - Filen är märkt `eol=crlf`, och arbetsflödet kontrollerar radsluten.

Proberna ligger kvar i `/tmp/tassar-probe/src/probe.rs` och bilderna i `/tmp/vyroot*/`. Byggena
under `/tmp` är borttagna.

## Efter granskningen

Byggagenten, 3 december 2026. Rättelserna ligger i committen efter de tre som granskades.

- **Fynd 1, gropen i huset.** Rättat.
  - Mellan köksbänken och hyllan står nu en spis som är på. Den som kliver dit börjar om på
    mötesplatsen, och spisen syns från bänken. Raden nederst säger att spisen är på.
  - Nytt test, `nowhere_to_stand_is_a_hidden_pit`: på varje block i varje bana, ett steg i
    taget, ska en hund som kan stå där synas från ögat eller stå bakom något som är högst ett
    huvud högre än den. Soffans armstöd sänktes från 3,0 till 2,3 för att klara det.
- **Fynd 2, knappen som inte syntes och raden som kom för sent.** Rättat.
  - Husets bortre gula knapp ligger i gångens mynning, (0; 21,5).
  - Raden nederst följer den hund som är längst fram. Hamnens rad om flotten byter först när
    den första är över.
  - Nytt test, `every_button_is_seen_when_it_is_needed`: siktlinjen från ögat till varje knapp
    och till hunden på den, med den andra hunden bredvid, på ledningens andra knappar och på
    varje mötesplats inom kopplet.
- **Fynd 3, höger Ctrl och SPEC-8.2.4.** Rättat som granskaren föreslog; specen är orörd.
  - Höger Ctrl ensam stänger bara av skalets egna kommandon: flikar, adressfält, sök, zoom och
    markera allt. Kopiera, klipp ut och klistra in fungerar med vilken Ctrl som helst.
  - Testet trycker nu ner höger Ctrl och sedan C med sidans text markerad, och läser urklippet.
  - **Till ägaren:** regeln gäller alla sidor. Höger Ctrl+W stänger inte en flik och höger
    Ctrl+F söker inte, utom när ett textfält har fokus. Det är priset för höger Ctrl som
    hopptangent. Säg till om du hellre vill ha en annan tangent för Lakrits.
- **Fynd 4, testet om en ensam hund.** Ersatt.
  - `what_two_do_together_one_cannot_do_alone` mäter i spelet vad en hund klarar ensam: ett gap
    på 4,62 och en kant på 2,00. Varje bro som en knapp håller ut, varje golv för en och varje
    hiss ska vara till för mer än så.
  - `the_kennel_and_the_meeting_places_want_both`: en hund på kojans matta vinner inte, två gör
    det.
  - `nothing_is_out_before_its_button_is_held`: ingen bro ligger ute från start, och en ensam
    hund i trädgården kommer över bäcken men inte över dammen.
  - Granskarens sökning med slumpade tangenter är inte gjord till ett test. EXEMPEL.md säger nu
    vad testerna håller, och vilka tre moment som inte kräver två.
- **Fynd 5, flotten.** Rättat. Flotten går hem på en sekund (6 enheter per sekund i stället för
  2,6). `the_raft_is_not_caught_by_the_one_who_sent_it` prövar 30 sätt att lämna knappen och
  hoppa; alla slutar i vattnet.
- **Fynd 6, uppgifterna.** Rättade.
  - EXEMPEL.md säger hur bygget räknar hörn (under 4 500 per bildruta), 47 % för dyraste bild,
    att en hund tar en kant på 2,0, att dammsugarna går att hoppa upp på, och att Hopp 3D och
    Tassar också har `libm`. Noteringen säger att största modellen är terrassen.
  - Nytt budgettest, `spec_5_3_3_tassar_is_played_through_within_the_budget`: `vy-cli` spelar
    varje bana från start till kortet vid kojan i den byggda modulen, med tangenterna som
    modulens två testspelare tryckte (`modules/tassar/ways/`). Varje bildruta hålls mot budgeten
    och bilden mäts var sjätte sekund och vid kojan.

    | Bana | Bildrutor | Dyraste bildruta | Dyraste bild |
    | --- | --- | --- | --- |
    | 1 Trädgården | 2 201 | 38 % | 47 % |
    | 2 Hamnen | 2 339 | 45 % | 26 % |
    | 3 Huset | 2 641 | 38 % | 40 % |
    | 4 Taken | 2 220 | 38 % | 31 % |
    | 5 Fjället | 3 751 | 38 % | 44 % |

    Talen är från körningen före rättelserna i banorna; grindarna kör testet igen.
  - Den byggda modulen kom fram med samma tid och samma ben som den inbyggda körningen, på alla
    fem banor. Det svarar också på fynd 12 om att samma tangenter ger samma spel på en annan
    maskin.
- **Fynd 7, hissen som kommer ner på en hund.** Rättat. Det som kommer ner stannar på huvudet
  och väntar tills hunden har gått (`what_comes_down_waits_on_a_dogs_head`).
- **Fynd 8, fjället.** Rättat.
  - Klippan mellan broarna är en mötesplats, och mattan efter den blå bron ligger där bron
    slutar. På taken ligger mattorna också där broarna slutar.
  - Den som åker på den andras huvud räknas som på mattan, så de två tar mötesplatsen i samma
    steg som de kommer över.
- **Fynd 9, skalets kantfall.** Inte ändrat; ägarens val.
  - Fokusförlust med höger Ctrl nere, en tom flik, och Alt+vänsterpil som går bakåt är kvar som
    granskaren beskriver dem.
  - Lakrits har ingen annan hopptangent än höger Ctrl. Ägaren bad om den.
- **Fynd 10, språng från huvudet.** Inte ändrat. Den som tar sig över ensam hjälper ingen: den
  andra blir kvar, och knapparna och kojan vill ha båda. I huset slutar bäraren nu på spisen.
- **Fynd 11, färgorden.** Rättat. Texterna säger "den turkosa knappen". Knapparna lyser nu
  själva, så gult är gult också i hamnens kvällsljus.
- **Fynd 12, tre tester.** Rättat.
  - `the_keys_are_a_dog_each` prövar alla fyra riktningar och hoppet för varje hund, att den
    andra står still, och att vänster Ctrl, höger Skift, Q och 0 på siffertangenterna inte gör
    något.
  - `no_model_is_more_than_a_frame_builds` håller modellerna mot `MODEL_MOST`, och ett villkor
    vid bygget binder det talet och `CORNERS_A_FRAME` till bränslet.
- **Fynd 13, bildnoden.** Rättat. Den säger vad bilden är och ändras inte varje sekund.
- **Fynd 14, provbygget.** Instruktionerna säger nu att spelet behöver grafikkortet och vilken
  logg som ska skickas. `.cmd`-filen säger fortfarande inte vem som ritade.

Fyra av granskarens medvetna fel som inget test fällde har byggagenten lagt in igen, ett i taget,
i en kopia av modulen:

| Felet | Fälls nu av |
| --- | --- |
| Alla broar som en knapp håller ligger alltid ute | `nothing_is_out_before_its_button_is_held` och fem till |
| Hoppet 2,9 högt | `what_two_do_together_one_cannot_do_alone` och de inspelade tangenterna |
| Kojan nöjer sig med en hund | `the_kennel_and_the_meeting_places_want_both` |
| Vänster Ctrl hoppar också för Lakrits | `the_keys_are_a_dog_each` |

"sin och atan2 ur std" går inte att lägga in: modulen byggs utan std.
