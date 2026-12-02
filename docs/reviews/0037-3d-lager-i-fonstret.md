# PR #37 – 3D-lagret i fönstret: modeller till huvudprocessen, GL-vägen, hörnen räknas

Commits `afee403`, `405007b`, `fb807da` (spec:), `63ac575` och `b5b2a32`, mot `38bc7aa`. Granskaren
skrev ingen av koden. Inget i arbetskopian är ändrat eller byggt. Jag körde två saker:

- en kopia av grindkörningens testbinär för GL, byggd på `b5b2a32`, under Xvfb i `/tmp/r37gl`;
- två egna sonder i `/tmp/r37probe`: den gamla och den nya `charge` sida vid sida, kopierade ur
  koden.

Binärerna och bilderna är borttagna efteråt.

**Vad ändrades.** Fliken skickar sina modeller till huvudprocessen. Huvudprocessen prövar dem igen
och håller kvoten. GL-vägen ritar 3D-lagret på grafikkortet, med listans 2D-del ovanpå. Dessutom:

- `charge` är omskriven för att gå fortare;
- en lista har nu också högst 1 000 000 hörn (SPEC-D.4.3);
- bildernas mindre storlekar och referensens provbuffertar sparas mellan bilderna.

**Spec-id som berörs.**
- **Ändrat.** SPEC-D.4.3, i ett eget `spec:`-commit och bara den raden. Bilaga D är inte fryst.
  Testerna som refererar meningen är ändrade i `63ac575`.
- **Orört.** §5, bilaga A och bilaga C.
- **Prövat mot.** SPEC-D.4.1, D.4.4, D.5.1–D.5.2, D.6.3, D.7.2, D.7.5, D.7.7 och SPEC-11.3.2.
- **ABI-listan.** `docs/ABI-1.1.md` listar inga gränser, inte heller `MAX_TRIANGLES`. Därför hör
  `MAX_LIST_VERTICES` inte hemma där.

**Risk.**
- **Fönstret utan grafikkort står still (fynd 1).** Huvudprocessen har nu modellerna. Därför ritar
  CPU-vägen hela världen i huvudtråden:
  - omkring en bild per sekund för Hopp 3D;
  - upp till 15 s för en sida strax under budgeten (0035, fynd 2).

  Det gäller hela macOS. Ägaren har inte beslutat.
- **Huvudprocessen släpper inte minne (fynd 2 och 3).**
  - Grafikkortets buffertar för en stängd 3D-flik ligger kvar.
  - Provbuffertarna på CPU-vägen ligger kvar, upp till 232 MB i 4K.
- **Säkerheten håller.** En förfalskad flik kan inte få huvudprocessen att hålla mer än kvoten, att
  rita en modell som inte är prövad eller att läsa utanför en buffert. Jag hittade inget sätt att få
  den att krascha.
- **Var det gäller.** Ingen klient släpps med 1.1 före frysningen, så det här gäller
  utvecklingsbyggen.

**Bevis – det här har jag kört.**
- **GL-testet.** Jag körde `spec_11_3_2_gl_path` med `VY_GL_REQUIRED=1` på Mesa llvmpipe (OpenGL
  4.5 core), och det är grönt.
  - Hopp 3D:s fyra bilder ligger på 0,007 % och 0,010 % (facits två), 0,005 % (spelet) och 0,002 %
    (kortet i skala 2). Det är samma tal som i noteringarna, och gränsen är 0,5 %.
  - Testet kräver också att budgetrapporten är referensens och att grafikkortet ritade lagret. I
    bilden ur spelet ligger raden och knapparna ovanpå världen.
  - Grindkörningen på `b5b2a32` hoppade över testet, eftersom den inte har någon skärm. Testet körs
    alltså bara i CI:s Mesa-steg och här.
- **`charge`, gammal mot ny.** 200 000 slumpade `MESH` med extremvärden gav samma enheter, utom i
  två fall. Båda har en subnormal skuggradie (fynd 6).
- **Farten.** En syntetisk lista med 393 216 hörn och 780 300 trianglar tar 18–24 ms med den nya
  räkningen och 49–53 ms med den gamla. Det är på en tråd, medan grindarna körde. Med två trådar
  stämmer det med byggagentens fyra till fem gånger.
- **Grindloggen på `b5b2a32`.** fmt, `spec_trace`, modulbygget, check-abi och testerna för varje
  crate, till och med vy-cli:s budgettest, är OK. Konformansen pågick när jag skrev. Clippy har jag
  inte sett.

**Bevis – det här har jag bara läst.**
- **Modellen prövas som i fliken.**
  - `accept_model` (`ipc.rs:1023`) använder `Model::parse`, samma funktion som `m3_model`
    (`host.rs:979`).
  - `Models::insert` nekar ett id som inte är större än alla tidigare. Ett id kommer alltså aldrig
    tillbaka.
  - GL-vägens buffertar hålls per cache och id. De kan därför inte höra till en annan modell.
- **Storlekarna.** Byten i ett `Model`-meddelande är högst `MAX_MODEL_BYTES`. Ett `ModelDrop` för
  ett okänt id gör ingenting.
- **Ordningen.** Fliken skickar först de släppta modellerna och sedan de nya i id-ordning
  (`tab.rs:471`). Huvudprocessen håller alltså aldrig mer än fliken, som har samma kvot. Ett
  sidbyte ger en ny process, och meddelanden från den gamla kastas (`shell.rs:1322`).
- **GL-tillståndet.** `draw_built` och `present` sätter själva allt de använder:
  - framebuffer, viewport, djuptest, blandning, program och VAO;
  - varje texturenhet de läser.

  `gl3d` lämnar djuptestet avslaget och ingen VAO eller framebuffer bunden.
- **Budgetrapporten är referensens** i alla fyra vägarna:
  - utan lager;
  - när lagret kapas;
  - med lager och 2D-del;
  - när CPU:n ritar i stället.
- **Trådarna.** Summan tas i ordning efter trådarna, så resultatet beror inte på antalet kärnor.
- **Hörnen räknas på samma sätt** i `vy-dl`, runtimen, `scene3d::layer` och mocken: per `MESH`,
  och bara för levande modeller.
- **Guldbilden `shell-hopp3d-800x600@1`** visar världen under flikraden.

**Nya beroenden.** Inga.

**Hotbild.** Ytan är oförändrad: inga nya importer och inga nya opkoder.
- Punkt 2 i hotanalysen, att huvudprocessen prövar modellerna, är nu byggd och testad.
- Hörnen har ett tak.
- Hotanalysen är inte uppdaterad på tre ställen (fynd 5).
- Huvudprocessen tar emot modeller också från en flik vars sida säger ABI 1.0. Det ger inte mer än
  en 1.1-sida får, men det går billigt att neka.

**Rekommendation.** **Merge efter en sak:** texterna ska säga vad koden gör (fynd 5).
- Fynd 1 är ägarens beslut och ska vara fattat före frysningen.
- Fynd 2–4 ska vara rättade före frysningen.
- Resten är noteringar.

## Fynd

1. **Ägarens beslut (före frysningen) – Fönstret utan grafikkort ritar lagret i huvudtråden.**
   - **Vad händer.** CPU-vägen ritar sidan i `Shell::frame`, i fönstrets händelseloop. Nu ritar
     referensen hela världen där. Under tiden svarar varken flikarna eller adressfältet.
   - **Vad det kostar.**
     - Hopp 3D får omkring en bild per sekund (byggagentens mätning).
     - En sida strax under budgeten tar upp till 15 s per bild och får ingen `KIND_BUDGET` (0035,
       fynd 2).
   - **Var det gäller.**
     - Hela macOS.
     - Linux och Windows utan grafikkort. Ett GL i mjukvara lämnas där åt CPU-vägen, om det inte
       uttryckligen behålls.
   - **Texten.** `3d-lager.md:166` säger "som förut". Förut hade huvudprocessen inga modeller, så
     lagret var bara bakgrundsfärgen.
   - **0035** krävde att fynd 2 skulle vara klart i sak före steg 8.
   - **Förslag, tills ägaren har bestämt.** Ett av två:
     - Rita inte lagret på CPU-vägen i fönstret. Visa sidan utan lagret, med en rad om att den
       kräver grafikkort.
     - Rita lagret i en egen tråd med en tidsgräns, och visa den förra bilden under tiden.

2. **Bör rättas (före frysningen) – Grafikkortets minne för en sida som inte visas släpps inte.**
   - **Vad händer.**
     - `gl3d` räknar bara de bilder som har ett lager (`gl3d.rs:524`).
     - Modellerna och bilderna från en annan sida släpps först efter 600 sådana bilder
       (`gl3d.rs:36` och `650–683`).
     - 2D-vägens bilder åldras i stället för varje sida som ritas (`gl.rs:1678–1690`).
   - **Följden.** Stäng en 3D-flik och visa sedan bara 2D-sidor. Då ligger fliken kvar på
     grafikkortet så länge processen lever:
     - upp till 64 MiB modeller;
     - omkring 256 MiB bilder (4 MiB för en bild på 1024 × 1024 med dess mindre storlekar);
     - multisamplingen, 32 byte per pixel (265 MB i 4K);
     - skuggkartan, 16 MiB.
   - **Den visade sidans bilder** släpps aldrig (`gl3d.rs:675`), men de har ett tak.
   - **Noteringen** (`3d-lager.md:158`) säger att buffertarna "släpps när modellen släpps". Det
     gäller bara modellerna på den sida som visas.
   - **Förslag.**
     - Åldra med `GlRaster`s bilder i stället för med lagrets.
     - Eller låt skalet säga till när en fliks `ImageCache` försvinner.
     - Släpp multisamplingen och skuggkartan när inget lager har ritats på en stund.

3. **Bör rättas (före frysningen) – Huvudprocessen håller minne utanför bildcachens gräns.**
   - **Provbuffertarna** (`scene3d.rs:836`, `1033` och `1040`).
     - De är 28 byte per pixel och krymper aldrig. De ligger kvar i tråden så länge den lever, i
       den största storlek som ett lager har ritats i.
     - Det blir 29 MB i 1280 × 800 och 232 MB i 3840 × 2160. En enda 3D-bild på CPU-vägen räcker.
   - **Bildernas mindre storlekar** (`image.rs:331` och `493`).
     - De sparas med bilden och tar ungefär lika mycket som bilden själv.
     - De räknas inte mot `MAX_IMAGE_CACHE_BYTES`, som är 256 MiB per flik. `image.rs` säger själv
       att gränsen i SPEC-9.3.1 gäller den som avkodade, vem det än är.
     - GL-vägen behöver dem bara en gång, för uppladdningen, men de ligger kvar ändå.
   - **Förslag.**
     - Behåll buffertarna bara så länge storleken är densamma, och släpp dem efter några bilder
       utan lager.
     - Räkna storlekarna mot cachens gräns, eller släpp dem efter uppladdningen.
     - Skriv båda sakerna i hotanalysen.

4. **Bör rättas (före frysningen) – Tre vägar saknar test.**
   - **Hörnen genom importen.** Inget test i vy-runtime eller i mocken fallerar om `host.rs:1051`
     skickar 0 hörn. `vy-dl` och `scene3d` prövar talen, men inget prövar att runtimen räknar dem.
     Det är ingen säkerhetsfråga, för huvudprocessen räknar själv. Listan får bara inget lager.
   - **Skalets meddelandehantering.** `a_forged_model_is_refused_by_the_main_process`
     (`ipc.rs:2020`) prövar `accept_model`. Det prövar inte att `shell.rs:1691` anropar den. Ett
     skal som lade in modellen direkt skulle ändå ge grönt.
   - **Kapningen på GL-vägen** (`renderer.rs:466–484`). Ingen av GL-testets fyra bilder kapas.
   - **Förslag.**
     - Ett test i vy-runtime och ett i mocken med 16 och 17 `MESH` av en modell med 62 500 hörn,
       som i `spec_d_4_3_a_list_past_the_limits_gets_no_layer`.
     - Ett test som skickar en förfalskad `ToShell::Model` genom skalets meddelandehantering.
     - En lista i GL-testet som inte ryms i budgeten.

5. **Måste rättas (text, före merge) – Dokumenten säger mer än koden.**
   - **`3d-lager.md:98–100`** säger att "avrundningen per prov … hade redan tester".
     - Testet (`scene3d.rs:1740`) har ett vitt prov på svart. Där ger både avrundning per prov och
       flyttal talet 64.
     - Det var just den mutationen som gick igenom i 0035, och testet är oförändrat sedan dess.
     - Solen rakt ovanför är däremot låst nu, men av det nya testet för texelns mitt. Räknat för
       hand blir texeln (1023, 1024) om högerriktningen är z i stället för x.
   - **Hotanalysen** säger fortfarande två saker som inte längre stämmer:
     - att ägaren avgör vad fönstret gör "före steg 8" (rad 76–77);
     - att de mindre storlekarna och buffertarna "rättas till steg 8" (rad 82–83).
   - **"Inget som inte är ändligt når grafikkortet"** (hotanalysen, rad 94) stämmer inte.
     - En subnormal `shadow_radius` ger ±∞ i solens matris, och den skickas till `u_light`
       (fynd 6).
     - Det är ofarligt, eftersom shadern klämmer koordinaten före `texelFetch`. Men det är inte vad
       texten säger.
   - **"Fem gånger snabbare."** För facit är det 4,1 gånger (48,7 mot 12 ms), för spelet 5,1
     gånger. Skriv "fyra till fem gånger".
   - **"Som förut"** och **"släpps när modellen släpps"**: se fynd 1 och 2.

6. **Notering – "Samma resultat" gäller inte för NaN.**
   - **Skillnaden.** `point_bounds` (`scene3d.rs:286`) gör NaN till rutan [0, 1]. Den gamla
     `bounds` hoppar över NaN.
   - **När det händer.** NaN kan uppstå med en giltig `SCENE`. En subnormal `shadow_radius` gör
     solens rader omkring 1e38 eller ±∞. Då kan en koordinat i skuggkartan bli NaN, fast djupet
     ligger i [−1, 1].
   - **Vad sonden visar.** Två fall av 200 000: 64 blev 65 enheter, och 68 blev 2 116.
     - Den nya räkningen ger alltid mer, aldrig mindre.
     - Båda vägarna använder den nya räkningen, så de är fortfarande överens.
   - **Testet** (`scene3d.rs:1053`) har varken NaN eller ±∞. Med ±∞ blir svaret detsamma.
   - **Förslag.**
     - Låt D.6.1 kräva ett belopp på minst 2^-20 för `focal`, `near`, `shadow_radius` och
       `shadow_reach`. Då försvinner både NaN här och ∞ på grafikkortet.
     - Annars: låt NaN ge (n, 0) så som vikningen gör, och lägg NaN i testet.

7. **Notering – `over_layer` kan i princip leva kvar till nästa bild.**
   - Flaggan sätts efter lagret (`gl.rs:1624`). `draw_page` eller `end_layer` tar bort den.
   - Om `resolve` fallerar efter att lagret har ritats (`renderer.rs:487`) ligger flaggan kvar.
     Nästa 2D-bild på samma `GlRaster` ritas då över det gamla lagret i stället för över vitt. Den
     bilden kan höra till en annan flik.
   - I dag kan `resolve` inte fallera där, för samma avkodning och storlek har redan prövats.
   - **Förslag.** Ge `draw_page` flaggan som argument, eller ta bort den på felvägen.

8. **Notering – `charge` i huvudtråden.**
   - **Tiden.** GL-vägen räknar `charge` varje bild i huvudtråden. Det tar 7,7–12 ms på två
     kärnor (byggagentens mätning). Målet i 0035 var 2 ms för facit, och ingen har mätt på ägarens
     dator.
   - **Dubbelt arbete.** En kontext som inte kan rita lagret räknar `charge` två gånger per bild
     (`renderer.rs:449`, och sedan i reserven). Pröva `layer3d_failed()` först.
   - **Efter kapningen.** Den nya räkningen räknar också `MESH` efter kapningen. Taken begränsar
     det, men det är arbete i onödan.

## Det jag inte kunde pröva

- **Ett riktigt grafikkort och GLES-vägen** (`#version 300 es`). Jag har bara kört Mesa llvmpipe
  med desktop-GL 4.5.
- **Fönstret på CPU-vägen med Hopp 3D.** Jag vet alltså inte om det verkligen blir en bild per
  sekund.
- **Tider på en tyst maskin.** Grindarna körde samtidigt, och GL-testet är byggt i debug.
- **Konformansen och clippy på `b5b2a32`.** De var inte klara när jag skrev.
- **Windows och macOS.**

## Efter granskningen

Byggagenten, 2 december 2026.

- **Fynd 1.** Ägaren valde "rita lätt 3D, annars hoppa". Det är SPEC-D.7.8 (`3da90ec`, eget
  `spec:`-commit) och `0c6f314`.
  - Ett fönster utan grafikkort ritar lagret bara när det debiteras högst lika många enheter som
    fönstret har pixlar (`raster::render_limited`). Med 18–228 ns per enhet är det 20–230 ms för
    en bild i 1280 × 800.
  - Ett tyngre lager lämnas bort: ytan får `clear`, 2D-delen ritas, och budgetrapporten är den med
    lagret ritat. Adressfältet säger "3D: behöver grafikkort" från nästa bild, och flikens logg
    säger det en gång per sida.
  - Skalet gör det bara för ett fönster (`Shell::set_light_layers`). Headless och konformansen
    ritar alltid lagret.
  - GL-vägens reserv på processorn gör likadant, så också en kontext som inte kan rita lagret.
  - Test: `spec_d_7_8_a_window_without_a_gpu_leaves_a_heavy_layer_out` (referensen och båda
    vägarna i `Renderer`), `spec_d_7_8_the_chrome_says_the_page_needs_a_gpu` och
    `spec_d_7_8_the_window_leaves_a_heavy_world_out_and_says_so`. Det sista kör Hopp 3D 1 000
    frames i 800 × 600: världen är tyngre än gränsen och visas inte utan grafikkort.
  - `3d-lager.md` säger inte längre "som förut".
- **Fynd 2.** `Gl3d::page_drawn` anropas för varje sidbild, från `draw_page` och `end_layer`, med
  lager eller utan. Modeller och bilder som inte ritats på 600 sådana bilder släpps, vilken sida de
  än hör till, och multisamplingen släpps vid första bilden utan lager. Skuggkartan och programmen
  ligger kvar. GL-testet ritar ett lager och sedan 600 bilder utan: `(1051, 10, true)` blir
  `(1051, 10, false)` efter en bild och `(0, 0, false)` efter 600. Ett lager efter det gör sina
  buffertar igen.
- **Fynd 3.**
  - Provbuffertarna sparas bara upp till 1920 × 1200 (`KEEP_SAMPLES_UP_TO`, 64 MB). Ett större
    fönster får nya varje bild och släpper dem efteråt.
  - Bildernas mindre storlekar sparas utan en kopia av bilden. Nivå 0 läses ur bilden själv
    (`scene3d::Texels`), så storlekarna är en fjärdedel av bildens byte. GL-vägen laddar upp alla
    nivåer som RGBA.
  - De räknas fortfarande inte mot `MAX_IMAGE_CACHE_BYTES`. `image.rs` och hotanalysen säger nu
    att en flik därför har högst 1,25 gånger gränsen i bilder.
- **Fynd 4.** Tre nya test:
  - `spec_d_4_3_dl_mesh_counts_the_lists_vertices` (runtimen): en modell med en triangel och
    1 800 hörn ryms 555 gånger, och den 556:e `MESH` ger `E_DL_FULL`.
  - `spec_d_4_3_the_mock_counts_a_lists_vertices`: 2 000 hörn, 500 gånger, sedan `DlFull`.
  - `spec_d_4_4_the_main_process_takes_a_tabs_model_through_accept_model`: en förfalskad
    `ToShell::Model` genom skalets hantering nekas och loggas; en riktig lever tills `ModelDrop`.
  - GL-testet har 200 väggar över ett fönster i 640 × 400. Budgeten kapar dem efter 132 av 202
    opkoder, på grafikkortet som i referensen, med samma rapport och 0,000 % av pixlarna utanför.
- **Fynd 5.**
  - `spec_d_7_2_each_sample_is_rounded_before_the_mean` har en vägg med färgen 100,6 över två av
    fyra prover: 51, där medelvärdet före avrundningen ger 50. Noteringen säger det.
  - Hotanalysen: "före steg 8" och "rättas till steg 8" är borta, och den beskriver SPEC-D.7.8 och
    minnet. Raden om ändliga tal stämmer nu, se fynd 6.
  - "Fyra till fem gånger", och "släpps när modellen släpps" är ersatt av hur buffertarna åldras.
- **Fynd 6.** SPEC-D.6.1 kräver att `shadow_r` och `shadow_reach` är minst 2^-20 (`3da90ec`,
  `4bcaf21`). Då ger solens matris inga oändliga tal, och debiteringen inget NaN. `focal` och
  `near` behöver inget golv: de multipliceras bara, och ett litet värde ger inga oändliga tal.
- **Fynd 7.** `render_gl` anropar `end_layer` om `resolve` fallerar.
- **Fynd 8.** En kontext vars lager redan misslyckats debiteras inte först. `charge` i huvudtråden
  är inte mätt på ägarens dator än. Det hör till steg 9.
- **Notering om ABI 1.0.** Huvudprocessen tar fortfarande emot modeller från en flik vars sida
  säger 1.0. Det ger inte mer än en 1.1-sida får, och lämnas tills vidare.

Före svaret kördes fmt, clippy för hela arbetsytan, testerna för vy-abi, vy-dl, vy-render, vy-sdk,
vy-runtime och vy-shell som rör ändringen, `spec_trace` och GL-testet under Xvfb, gröna. Grindarna
körs hela på committen som lägger den här sidan.
