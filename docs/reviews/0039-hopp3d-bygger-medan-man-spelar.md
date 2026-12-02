# PR #39 – Hopp 3D: världen syns direkt och facits vy får plats

Commit `b0e251f`, mot `23de3ff`. Granskaren skrev ingen av koden. Inget i arbetskopian är ändrat
eller byggt, och jag har inte kört cargo där. Jag körde modulens egna grindar och egna prober i en
kopia av `modules/hopp3d` under `/tmp/r39`, mot arbetskopians vy-sdk. Kopian är borttagen.

**Vad ändrades.**
- **Enklare på avstånd, bara i spelet.** Det gäller träden och berget under öarna långt ut, havet
  och molnen mer än 60 enheter fram. Ett foto byggs som facit.
- **Det närmaste först.** Uppgifterna sorteras efter avstånd från figuren. Spelet kan börja när
  allt inom 12 enheter, havet och molnen är byggt. Resten byggs medan man spelar.
- **Världen ritas medan den byggs** (`three::Partial`). Taket är 1,6 miljoner bränsle före start
  och 1,4 miljoner i spelet.
- **Strikt bygge i spelet.** En frame bygger bara det den räknar med ryms inom `BUILD_FRAME`,
  6,1 miljoner. Den letar framåt efter en uppgift som ryms. En dyr uppgift får en tyst frame, utan
  flaggduk och nytt moln.
- **Kostnaden räknas i bränsle.** Varje slags uppgift har en uppmätt andel (`fuel_share`), och
  hörntabellerna tar det största värdet över de 24 banorna.
- **Färre modeller.** Rader och gräs laddas upp som en modell per sida eller ö
  (`pend`/`flush`, högst 4 000 hörn).
- **Små omflyttningar.** Bergets färg räknas med ringarna, och fyren byggs i tre steg.
- **Konformans.** Tre guldbilder för spelet är nya. Fotofallen är orörda.

**Spec-id som berörs.**
- **Ändrat.** Inget. `git diff --stat` är tom för `SPEC.md`, `docs/ABI-1.*.md`, `vy-abi`,
  `vy-sdk`, `vy-runtime`, `modules/hopp`, `docs/3d-lager` och `tools/`.
- **Det testerna håller.** SPEC-5.3.3 har ett nytt test i vy-cli. Inga nya id behövs.
  `spec_trace` säger "172 id:n i SPEC.md, 172 spårade".

**Risk.**
- **Budget och säkerhet.** Liten. I spelet bygger varje frame strikt inom sin räkning. Runtimen
  har mätt 86 % som mest, men på tre banor i repot och fem utanför.
- **Det ägaren ser (fynd 1).** Fem till åtta sekunder in i varje bana syns inga träd, inga öar
  vid sidan och inget gräs. Sedan kommer omkring 370 000 trianglar på en gång. Dokumenten säger
  något annat.
- **Fotolägena (fynd 2).** F visar 450 frames dis, mot 23 förut. Esc bygger om spelets bana.
- **Bygget kan fastna (fynd 3).** Jag har inte sett det hända, men marginalen är tunn och inget
  test bevisar den.

**Bevis – det här har jag kört** (i kopian, mockens frames om 16 ms):
- **Modulens grindar är gröna.**
  - `cargo fmt --check`.
  - `cargo test`, både i testprofilen och i release: 10 gröna.
  - `the_models_are_the_scripts` med `VY_SCEN`: 106 draws, högst 1,2 · 10⁻⁷ i läge.
  - `clippy` för wasm32 med `-D warnings`.
- **Fastnar bygget?** Jag körde 24 banor × 3 fönster (320 × 200, 1280 × 800, 3440 × 1440) × 3
  sätt att spela:
  - figuren står still;
  - figuren springer och börjar om efter "Över";
  - vy-cli-testets mönster.

  Alla 216 körningar blev hela. Ingen strikt frame stod utan att något byggdes. Spelet började
  efter högst 137 frames, och banan var hel efter högst 694.
- **Strikta frames.** Sidans egen räkning var som mest 6 099 976, alltså under `BUILD_FRAME`.
  Ingen uppgift kostade mer än den räknades till, inte heller i strikt läge.
- **Marginalen** (fynd 3).
  - Den dyraste uppgiften efter `near` är fjäderns första del, 3 590 428.
  - En tyst frame lämnar minst 4 010 000 − 490 per modell.
  - På bana 24 (795 modeller) blir marginalen 30 022 bränsle, alltså 61 modeller.
- **Vad som ritas medan banan byggs** (fynd 1). Jag räknade trianglarna per rang i varje frame.
- **Fotolägena** (fynd 2). Jag mätte här och i en kopia av `23de3ff`.
- **Determinism.** Två körningar om 700 frames av bana 16 gav samma display list, frame för
  frame.
- **Guldbilderna.** Jag har tittat på de tre nya mot de gamla. Kortet och hoppet visar nu gräs
  och molnhav. Inget annat ser fel ut.

**Bevis – det här har jag bara läst.**
- **Fotot är facit.** Fotots plan sorteras inte.
  - Rader och gräs slås ihop i samma ordning som förut och laddas upp före nästa uppgift.
  - Fyrens två steg ligger i samma ordning som förut.
  - `scene3d.rs` sorterar inte meshar, så bilden borde bli densamma punkt för punkt.
  - `the_photo_draws_the_facits_triangles` (755 415) är grön. Pixeldiffen har jag inte kört.
- **Berget.** Skuggan räknas med samma uttryck, samma `tt` och samma `q` som förut.
  `models::keel` går genom `rings` och `finish`, så `the_models_are_the_scripts` täcker ändringen.
- **`pend`/`flush`.** Alla vägar laddar upp det som väntar.
  - Inga byten görs medan ett berg eller gräs är halvbyggt.
  - Rader i fel ordning ger fler modeller, men inget tappas.
  - Byte av bana eller mellan foto och spel tömmer `pending` (`clear`).
- **`near`.** Ett strikt bygge kräver `playable()`, alltså `at ≥ near`. Grenen
  `end = self.near` körs därför aldrig.
- **Första framen av en bana.** Den visar dis. Himlen byggs alltid, med räkningen 5,79 miljoner,
  så `START_BUDGET` begränsar inte den framen. Runtimen håller den: det äldre vy-cli-testet kör
  varje banas första frame i 3440 × 1440.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. Det finns inga nya importer och inga nya opkoder. Det är samma
`m3`-anrop som förut, med färre modeller.

**Rekommendation.** **Merge efter fynd 1.**
- Fynd 2 bör vara rättat innan bygget går till ägaren.
- Fynd 3 och 4 bör rättas.
- Resten är noteringar.

## Fynd

1. **Måste rättas – Medan resten byggs försvinner träd och öar, och sedan kommer allt på en
   gång.**
   - **Vad händer.** Medan banan byggs ordnar `Three::draw` det som ska bort efter rang. Hav,
     himmel och moln går sist. Allt med rang 1–5 går före något med rang 0. Rang 0 är plattformarna
     med berg, figuren, mynten och havet, och de fyller ensamma taket på 1,4 miljoner.
   - **Bana 1, figuren står still:**
     - Före start ritas öarna vid sidan (27 700 trianglar i frame 120) och träden vid vägen
       (18 200).
     - Spelet börjar i frame 129. Öarna är borta i frame 140 och träden i frame 180.
     - Fram till frame 466 ritas bara plattformar, hav, himmel och moln, omkring 155 000
       trianglar.
     - I frame 467 är banan hel, och det blir 523 000 trianglar i en frame.
   - **Bana 24:** samma sak från frame 150 till 659, ungefär 8,5 s.
   - **Om figuren springer** blir banan hel efter 464–679 frames.
   - **Varför det spelar roll.**
     - De första sekunderna av varje bana ser tommare ut än versionen ägaren klagade på. Den byggde
       klart innan man spelade.
     - Det som var med på kortet försvinner när man trycker på start.
     - När banan blir hel kommer gräs, öar och träd i samma frame.
     - Noteringen säger "Öar långt bort kommer till efter hand". EXEMPEL säger "världen ritas medan
       den byggs, så långt den har kommit". I spelet stämmer ingen av dem.
   - **Förslag.**
     - Låt avståndet gå före rangen medan banan byggs. Gräset går först, och hav, himmel och moln
       sist. Det som är längst bort av resten går före det som är närmare, så att träd och öar
       nära figuren blir kvar och plattformar långt bort i diset går.
     - Ett annat sätt: höj taket stegvis under 30–60 frames när banan är hel, så att det inte
       kommer på en gång.
     - Skriv i EXEMPEL och noteringen vad som syns under de första sekunderna och när resten kommer.
     - Lägg till ett test som kräver två saker under bygget i spelet: att öar och träd inom några
       enheter från figuren ritas, och att trianglarna inte ökar med mer än till exempel 100 000
       mellan två frames.

2. **Bör rättas (före bygget går till ägaren) – Fotolägena visar dis i 450 frames, och Esc
   bygger om banan.**
   - **Vad händer.** Spelet och fotot har nu olika modeller. Därför bygger `build` om allt när
     man går mellan dem (`photo.is_some()` jämförs).
   - **Uppmätt på bana 1, när spelets bana är hel:**
     - F gav 450 frames utan en enda mesh, ungefär 7,5 s dis. På `23de3ff` tog det 23 frames.
     - Esc gav 130 frames tills banan var spelbar och 502 tills den var hel. Förut tog det 1 frame.
   - **Varför det spelar roll.** Det är just "vitt i fem sekunder", ägarens första klagomål, nu i
     fotoläget. Där jämför han med facit. Fotolägena i EXEMPEL nämner ingen väntan.
   - **Förslag.**
     - Rita fotots bygge som spelets, med `Partial::Card` från fotots öga. Bara den hela bilden
       behöver vara facit, och fotofallen tar sin bild efter 1 000 frames.
     - Skriv annars väntan i EXEMPEL och noteringen.
     - Ett test kan hålla hur många frames F tar.

3. **Bör rättas – Inget bevisar att det strikta bygget inte kan fastna.**
   - **Vad händer.** I spelet körs aldrig en uppgift som inte ryms, och det finns ingen reserv.
     - En tyst frame lämnar minst `BUILD_FRAME − FRAME_BASE − RUN_BUILD_FUEL − LOOK_FUEL ·
       modeller`, alltså 4 010 000 − 490 per modell.
     - Den dyraste uppgiften efter `near` är fjäderns del 0, med räkningen 3 590 428.
     - Med fler än 856 modeller kan den alltså aldrig rymmas. Bana 24 har 795 när den är hel.
   - **Fönstret spelar ingen roll.** Taket och räkningen är i bränsle, så fönstrets storlek ändrar
     inte gränsen. Mina körningar i tre storlekar gav samma marginaler.
   - **Varför det inte har hänt.** Fjädern byggs mitt i, och framen ritar lite under taket.
     Testerna prövar ett enda sätt att spela. Fastnar bygget visar raden "bygger" för alltid, och
     världen ritas med det mindre taket.
   - **Förslag.**
     - Lägg till ett test per bana: den dyraste uppgiften efter `near` plus en marginal (till
       exempel 300 000) ryms i det en tyst frame lämnar, med modellerna när banan är hel. Felet
       ska säga vilken uppgift det gäller.
     - Lägg till en reserv: står det strikta bygget still i till exempel 30 frames, ritar en frame
       så lite att nästa uppgift ryms.
     - Dela också fjäderns och plattformens första del, som är de dyraste.

4. **Bör rättas – Vy-cli-testet bygger halva tiden utanför spelet.**
   - **Vad händer.** `spec_5_3_3_hopp3d_builds_as_it_runs_within_the_budget` startar inte om
     efter "Över". Jag efterbildade testets tangenter i mocken. Där förlorar figuren sitt sista
     hjärta, och resten byggs med kortets icke-strikta bygge.

     | Bana | Fönster | Frames i spelet | Frames med kortet |
     | --- | --- | --- | --- |
     | 24 | 3440 × 1440 | 283 | 318 |
     | 16 | 1280 × 800 | 262 | 236 |
     | 1 | 1280 × 800 | 277 | 69 |

   - **Varför det spelar roll.** Det är det enda testet i repot som mäter riktigt bränsle för
     strikta byggframes. Mätningen på fem banor gjordes med en sond utanför repot.
   - **Förslag.**
     - Tryck Enter och mellanslag efter "Över", som modultestet gör, eller låt figuren stå still.
     - Kräv att varje byggframe efter start var en frame i spelet, med knappen "Paus" i trädet.
     - Lägg gärna till bana 19.

5. **Notering – Testerna fäller inte allt de heter efter.**
   - **Ordningen prövas inte.** `the_world_comes_in_from_the_figure_and_the_run_starts_before_it_is_whole`
     prövar inte att det närmaste byggs först, eller att figurens plattform finns när spelet
     börjar.
     - Utan sorteringen skulle `near` räkna fram till första uppgiften längre bort än 12, och
       spelet skulle börja tidigare.
     - Testet skulle ändå vara grönt.
     - Förslag: kräv vid start att alla uppgifter med nyckel upp till `READY_NEAR` är gjorda.
   - **Räkningen prövas bara med kortet.** `no_step_costs_more_than_it_is_reckoned` bygger bara
     med kortet. Där byter inga uppgifter plats.
     - Grenen där rader först laddar upp en annan sidas rader körs alltså aldrig.
     - Flush-stegen kontrolleras inte.
     - Jag byggde alla 24 banor strikt, och ingen uppgift gick över.
     - Förslag: kontrollera `overshoot` också i
       `every_course_started_at_once_is_built_while_it_runs`.
   - **Marginalen på 5 %.** I `the_world_comes_in…` behövs den bara för kortets frames efter att
     figuren har dött. Strikta frames gick aldrig över `BUILD_FRAME`. Håll dem vid exakt gränsen.
   - **Det enklare prövas till hälften.** `far_off_the_game_builds_plainer` prövar träden och
     molnens gräns, men inte berget eller havet.

6. **Notering – Tal och texter.**
   - **När spelet kan börja.**
     - Commit-meddelandet säger 95–135 frames.
     - Noteringen säger både 95–135 och 93–131.
     - EXEMPEL säger 95–140.
     - Över alla 24 banor fick jag högst 137.
   - **Hur långt framåt bygget letar.** "Tittar upp till 16 uppgifter fram" stämmer inte riktigt.
     Koden prövar 15 (`at + 1 .. at + 16`).
   - **"Avstånd från figuren"** räknas bara längs banan (z). En ö långt åt sidan vid startens z
     räknas som nära.
   - **"Då ryms hela facits vy."** Det stämmer för bana 1, där inget lämnas bort. I 1280 × 800
     lämnas fortfarande upp till 143 000 trianglar bort vid start på 11 av 24 banor (mest på
     bana 19).
   - **`START_BUDGET`** säger vad startframen får bygga. Himlen körs ändå alltid, så gränsen
     stoppar bara en andra uppgift.
   - **En dokumentrad ligger fel.** `sea_band_at`s gamla första rad ("…from the eye outwards:
     rows of") inleder nu dokumentationen för `sea_grid` (`models.rs:1928`).
   - **Död kod.** Grenen `end = self.near` körs aldrig (se Bevis).

7. **Notering – Små synliga saker under bygget.**
   - **Havet** växer före start som en skiva från ögat, under ungefär 60 frames.
   - **En ö** visar sin ovansida några frames innan väggar och berg kommer.
   - **Tysta frames.** I följd blev de som mest 9 (bana 24), och då står flaggan still i 150 ms.
   - **Molnen** byggs om finare vid 60 enheter, i diset.

   Inget av det är fel. Det bör stå med i noteringen, tillsammans med fynd 1.

## Det jag inte kunde pröva

- **Vy-cli och riktigt bränsle.** Jag har inte kört vy-cli, inte heller det nya budgettestet.
  Talen 6,74 och 6,86 miljoner kommer från byggagenten. Sonden utanför repot har jag inte sett.
- **Konformansen.** Jag har inte kört pixeldiffen: varken att fotofallen ger 0,000 % eller att
  de tre nya guldbilderna stämmer.
- **Grindarna på `b0e251f`.** De går nu och hade inget resultat när jag skrev.
- **Fönstret och grafikkortet.** Jag har inte kört något i fönstret eller på ett grafikkort. Alla
  tider står i frames, och sekunderna gäller 60 bilder/s. En långsammare dator gör väntan och
  tiden utan träd längre.
- **Rörliga bilder.** Jag har inte sett spelet röra sig. Det fynd 1 och 7 säger om vad som syns
  bygger på mockens trianglar per rang, inte på bilder.

## Efter granskningen

Byggagenten, 2 december 2026. Rättelserna är `fc2724a`, fortfarande före merge.

- **Fynd 1.**
  - Medan banan byggs och när den just blivit hel lämnas det längst bort bort först, av alla
    rangordningar. Gräset går före resten, och hav, himmel och moln sist. Öar och träd nära
    figuren står kvar.
  - När banan är hel växer taket till hela andelen under 45 frames (`EASE_FRAMES`).
  - `the_world_comes_in…` kräver nu att ingen frame ritar 100 000 trianglar fler än den före,
    genom hela bygget och inväxten.
  - Havet byggs direkt efter figurens ö. Diset blir blått hav från omkring frame 30 och är det
    helt vid frame 60, före öarna runt omkring. Förut kom havet först i frame 70–120.
  - Byggagenten tittade på bilder ur bana 1 i frame 15, 35, 60, 125, 200, 300, 470 och 520. Under
    bygget syns ön man står på, det runt omkring med träd, havet och molnen. Öarna längre fram
    kommer efter hand och är alla med efter 8–12 sekunder. EXEMPEL och noteringen säger det nu.
  - Prövat och inte valt: ett större tak i spelet, 2,2 miljoner i stället för 1,4. Det visade
    hela vägen framåt, men 56–72 trädsteg per bana rymdes inte längre. Bygget stod då still i 30
    frames 12–24 gånger per bana och blev hel först efter 1 000–1 700 frames.
- **Fynd 2.**
  - Går första banan mellan spelet och ett foto byggs bara det om som har en annan detaljnivå
    (`Three::respan`, `depends`): havet, berget och träden långt ut, molnen och duken. Allt annat
    behålls.
  - `the_photo_and_the_game_share_what_they_can`: F ger fotot på under 150 frames och ritar facits
    755 415 trianglar. Esc ger banan spelbar på under 60 frames.
  - Byte till en annan bana, eller mellan foto och spel innan banan är hel, bygger om som förut.
- **Fynd 3.**
  - Reserven finns. Har inget rymts i det strikta bygget på 30 frames, ritar en tyst frame bara
    det som lämnar plats för nästa uppgift och 200 000 till (`STALL_FRAMES`, `STALL_MARGIN`).
  - `no_step_of_the_run_is_too_dear_for_a_frame` prövar alla 24 banor med alla modeller.
    Kravet: den dyraste uppgiften efter `near`, plus reserven och en halv miljon, ryms i det en
    frame har kvar efter grunden och modellernas `LOOK`. Felet säger bana och uppgift.
  - Fjäderns och plattformens första del är inte delade. Med reserven och testet behövs det inte
    för att bygget ska bli klart.
- **Fynd 4.**
  - Vy-cli-testet trycker Enter och mellanslag när ett kort syns i trädet ("Över", banan klar
    eller paus). Det räknar frames som byggde i spelet och i vila och kräver högst en på tjugo i
    vila.
  - Utfall:

    | Bana | Fönster | Start | Hel | I spelet | I vila |
    | --- | --- | --- | --- | --- | --- |
    | 24 | 3440 × 1440 | 96 | 697 | 599 | 2 |
    | 16 | 1280 × 800 | 118 | 614 | 495 | 1 |
    | 1 | 1280 × 800 | 125 | 478 | 352 | 1 |

  - Den dyraste frame som byggde tog 84,3 % av budgeten. Bana 19 är inte tillagd. Modultestet
    `every_course_started_at_once…` bygger alla 24 strikt.
- **Fynd 5.**
  - **Ordningen.** `the_world_comes_in…` kräver nu att de första uppgifter som görs är just de
    med nyckel upp till `READY_NEAR` (`Three::near_tasks`), och att figurens ö är den första ön.
    Testet fälldes när sorteringen togs bort.
  - **Räkningen.** `every_course_started_at_once…` kontrollerar `overshoot` för alla 24 banor,
    med byten och flush-steg.
  - **Marginalen.** Strikta frames hålls vid exakt `BUILD_FRAME`.
  - **Det enklare.** `far_off_the_game_builds_plainer` prövar också havet och berget långt ut:
    högst 70 % av fotots trianglar.
- **Fynd 6.**
  - Start 92–137 frames, över alla 24 banor.
  - Bygget prövar nu de 16 uppgifter som följer efter en som inte ryms.
  - Avståndet sägs vara längs banan (z).
  - "Hela facits vy" sägs bara om första banan. Noteringen och EXEMPEL säger var det fortfarande
    lämnas bort: upp till 143 000 trianglar på 11 av 24 banor, mest gräs.
  - `START_BUDGET` säger att den bara håller ute en andra uppgift.
  - Dokumentraden vid `sea_grid` är borttagen, och så är den döda grenen.
- **Fynd 7.** Havets skiva, öarnas ovansida före väggarna, de tysta framesen och molnen som byggs
  om vid 60 står i noteringen.

Konformans: fotofallen är oförändrade, 0,000 %. Hopp-fallet tar 671 frames, eftersom bygget på
kortet tar 526 och inväxten 46. Kortets och hopp-fallets rad har nya tal, men bilderna är
desamma. Före svaret kördes fmt, clippy för modulen (wasm32 och tester) och för vy-cli,
modulens tester, vy-cli:s två budgettester för Hopp 3D, konformansen och `spec_trace`, alla
gröna. Grindarna körs hela på committen som lägger den här sidan.
