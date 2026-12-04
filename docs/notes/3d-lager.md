# 3D-lagret – byggagentens noteringar

Ägaren sa ja till facit och bad om bygget den 1 december 2026. Han valde att 3D-lagret byggs in i
ABI 1.1, som inte är fryst, bredvid sprites. När han har provat det beslutar han om allt fryses och
släpps samtidigt. Efter det kommer ljud och multiplayer.

## Beslut

- **Placering.** Bilaga D (ABI 1.1) får avsnitten D.4–D.7. Importerna har nummer 34–37 och
  opkoderna 0x0A–0x0B. Inget nytt ABI-nummer.
- **Importer.**
  - `m3_model(ptr, len)` laddar upp en modell ur modulens minne och ger ett id.
  - `m3_drop(model)` släpper en modell.
  - `dl_scene(ptr)` lägger en `SCENE` med kamera, ljus, dimma och skuggområde.
  - `dl_mesh(model, ptr)` lägger en `MESH` med matris och material.
- **Modellens format.** Det är little-endian:
  - u32 antal hörn n, från 1 till 65 536;
  - u32 antal index k, en multipel av 3, minst 3;
  - n hörn om 36 byte: f32 läge[3], f32 normal[3], f32 uv[2] och u8 r, g, b, 0;
  - k index som u16.
  Färgen är 8 bitar, som regel 1 säger.
- **En väg.** Modeller laddas bara upp ur minnet (princip 1). Bilder kommer ur paketet, som för
  `dl_image`.
- **Ordning i listan.** En `SCENE` och dess `MESH` står först i listan, före varje 2D-opkod, och det
  finns högst en `SCENE` per lista. Lagret ritas först och 2D ovanpå (regel 10).
- **Gränser.**
  - Per lista: högst 4 096 `MESH` och 1 000 000 trianglar (regel 11).
  - Per sida: högst 64 MiB modeller och 4 096 levande modeller.
  - Bilder i ett material ska vara kvadratiska, med sidor som är 2-potenser och högst 1024.
- **Taket för arbetet (granskning 0034, fynd 2).** Lagret räknas mot rasteriseringens budget före
  listans 2D-del (SPEC-D.4.1): en enhet per pixel i rutan kring varje klippt triangel i fönstret,
  och per texel i rutan i skuggkartan när den kastar skugga. Den första `MESH` som inte ryms ritas
  inte, inte heller något efter den. `scene3d::charge` räknar, och samma räkning ska GL-vägen
  använda i steg 8, så att båda ritar samma `MESH`. Facit kostar 35,5 miljoner enheter i Hopps vy
  och 40,2 miljoner i den nära, av 67,1 miljoner i 1280 × 800.
- **Avgift.**
  - `m3_model` kostar 4 bränsle per byte när den läser byten: fliken och huvudprocessen läser och
    prövar var sin gång, 0,47 ns per byte, och marginalen är ungefär två gånger.
  - `dl_mesh` kostar som andra `dl_*`: opkodens byte gånger 8, och därtill 8 per triangel i modellen.
  - 8 per triangel är RTX 2080 Ti:s 0,77 ns per triangel gånger tio. Det är provisoriskt, tills
    referensmaskinen är mätt.
- **Referensen.** `vy-render` ritar lagret i mjukvara, exakt efter reglerna. Konformansens guldbilder
  kommer därifrån. GL-vägen får skilja högst 0,5 % av punkterna med mer än 16 av 255 från referensen;
  det är samma mått som facit.
- **Processerna.**
  - Fliken skickar `ToShell::Model` en gång och `ToShell::ModelDrop` när modellen släpps.
  - Huvudprocessen håller modellerna i en `Models` bredvid sina bilder.
- **Hopp 3D.**
  - `modules/hopp3d` är en kopia av Hopp som ritar med lagret. Modellerna är `modeller.py` i Rust,
    byggda en bit per frame under budget.
  - Två lägen bara för konformansen: utan rader och med närbilden.
- **Facit.** `the_3d_layer_draws_the_facit` blir grön när guldbilderna för `hopp3d` ligger inom
  0,5 % av facit.

## Ordning

1. `spec:` bilaga D.4–D.7, med ignorerade tester som backlogg, och hotanalysen.
2. `vy-abi` och `vy-dl`: importerna, opkoderna och prövningen av dem.
3. `vy-runtime`: importerna, modellerna, avgiften och gränserna.
4. `vy-render`: referensen i mjukvara, med ett test mot `scen.bin` och facit.
5. `vy-sdk`: anropen.
6. `modules/hopp3d`.
7. Konformansfall och guldbilder.
8. GL-vägen och IPC i `vy-shell`.
9. Provbygget för Windows med Hopp 3D.

Varje steg får grindarna och en granskningssida.

## Läge

- [x] 1 spec: SPEC D.4–D.7, `docs/reviews/hotanalys-3d-lager.md`.
- [x] 2 vy-abi (import 34–37, `SCENE` 0x0A, `MESH` 0x0B, `vy_abi::m3`) och vy-dl (`Scene`, `Mesh`,
      `may_scene`, `may_mesh`, ordningen och gränserna).
- [x] 3 vy-runtime: importerna, `FUEL_PER_MODEL_BYTE` och `FUEL_PER_TRIANGLE`. Modellerna ligger i
      `ImageCache::models` (`vy_render::Models`).
- [x] 4 vy-render:
      - `scene3d.rs` är referensen.
      - `raster::render` ritar lagret under listan.
      - Snabbvägen och GL-vägen ritar en lista med `SCENE` med referensen. GL-vägen laddar sedan
        upp bilden.
      - `tools/koncept3d/prov --reference` jämför referensen med facit: 0,010 % och 0,020 % av
        punkterna skiljer mer än 16. Det tar 0,9–1,0 s i release.
      - Provmönstret är det speglade (6, 14), (14, 10), (2, 6), (10, 2). D3D:s mönster föll med
        0,73–0,87 %.
- [x] 5 vy-sdk: `vy_sdk::m3` (`Model`, `upload`, `drop_model`, `Scene`, `Mesh`), `Frame::scene` och
      `Frame::mesh`, och mocken.
- [x] 5b Taket för arbetet och det D.7 inte sade (granskning 0034, fynd 2, 3, 6 och 8):
      `scene3d::charge`, `draw` av det som ryms, kofaktormatrisen, ingen skuggkarta utan något som
      kastar och tar emot, modellbyten för 4 bränsle, `gate()` som inte avslutar 3D-delen för ett
      nekat anrop. Referensen ligger kvar på 0,010 % och 0,020 % från facit.
- [x] 8a Före steg 8, ur granskning 0035:
      - hörnen räknas: högst 1 000 000 hörn per lista i SPEC-D.4.3 (fynd 1), i listan, runtimen,
        referensen och mocken;
      - fönstret utan grafikkort: se "Steg 8" nedan (fynd 2);
      - `charge` är fyra till fem gånger snabbare med samma resultat (fynd 4);
      - bildens mindre storlekar görs en gång och sparas med bilden, och referensens buffertar
        används om mellan bilderna (fynd 5);
      - tester: `spec_d_7_2_depth_is_the_projections_not_linear` och
        `spec_d_7_5_a_texel_is_taken_at_its_centre`, som också låser solen rakt ovanför (fynd
        3). Avrundningen per prov fick sitt test först i granskning 0037, fynd 5:
        `spec_d_7_2_each_sample_is_rounded_before_the_mean`, där två prover på 100,6 ger 51 och
        medelvärdet före avrundningen skulle ge 50.
- [x] 6 modules/hopp3d: se "Hopp 3D" nedan.
- [x] 7 konformans: fyra fall och guldbilder. `the_3d_layer_draws_the_facit` är grön.
- [x] 8 GL och IPC: se "Steg 8" nedan.
- [x] 9 Windows: se "Steg 9" nedan.

## Hopp 3D (steg 6 och 7)

- **Modellerna** är `modeller.py` i Rust (`modules/hopp3d/src/models.rs`). Första banan blir exakt
  facits 106 ritningar och 755 415 trianglar; mot `scen.bin` skiljer lägen högst 1,2 · 10⁻⁷ och
  färger inte alls. `the_models_are_the_scripts` jämför hörn för hörn mot `scen.bin` (ignorerat,
  eftersom `scen.py` kräver numpy) och `the_facits_frame_adds_up` räknar efter summorna. Sidan
  bygger samma modeller i bitar; `the_photo_draws_the_facits_triangles` håller vad bitarna blir
  tillsammans. Slumpen
  är numpys PCG64 och bruset skriptets, steg för steg.
- **Beroende:** `libm` 0.2.16 för sin, cos, exp, pow, atan2, sqrt och floor i `f64` utan `std`.
  Det finns redan i arbetsytans lås och drar inte in något. Att skriva det själv vore inte 200
  rader: det är facits flyttal, och de måste bli bit för bit desamma som skriptets. På wasm32
  utan `std` är libm:s sqrt och floor mjukvara (instruktionerna kräver nightly), så sidan undviker
  dem i det den gör varje frame.
- **Bygget** är uppgifter med uppskattad kostnad (`three::plan`). En frame kör uppgifter tills
  ungefär 7 miljoner bränsle är uppskattat, och ritar då ingen värld. En uppgift som ensam är
  större än det körs ensam, och det fanns en: alla fiender i en uppgift tog 18 miljoner på bana 16
  och 19. Nu är en fiendes del en uppgift. Banorna tar omkring 440–580 frames.
- **Taket i spelet** är 4,9 miljoner bränsle för det som ritas: 8 per triangel och 820 per `MESH`
  (`three::DRAW_FUEL`, `MESH_FUEL`). Först var taket 560 000 trianglar och en hel rang åt gången
  lämnades bort, vilket på de flesta banor tog bort allt gräs. Nu lämnas det längst bort av den
  högsta rangen bort först. Resten av framen är spelet, raden, en blick på varje modell (490
  bränsle styck) och en ny duk eller ett nytt moln, aldrig båda.
- **Mätt** med `fuelprobe` och `spec_5_3_3_hopp3d_keeps_the_budget_through_a_run`: den dyraste
  framen är en byggframe på bana 24, 7,0 miljoner (88 %). När banan är byggd kostar en frame som
  mest omkring 83 %, också i 3440 × 1440. Raden räknar framens kostnad ur det sidan ritade och
  räknade, och ligger inom 8 hundradelar.
- **Fotolägena** tar bara Esc, F och N. Utan sållning och tak går en annan bana än den första
  över budgeten (8,3–9,0 miljoner), så fotot får inte ligga kvar under ett spel (granskning 0036,
  fynd 1, `a_photo_takes_only_esc_f_and_n`).
- **Fallen:**
  - `hopp3d-1280x800@1` och `-nara` är facits två bilder, tangenterna F och N;
  - `hopp3d-800x600@1` är kortet före start när banan är byggd;
  - `hopp3d-800x600@1-jump` är Hopps två hopp.
  Fotolägena ligger på 0,010 % och 0,020 % från facit, samma som `tools/koncept3d/prov
  --reference`.
- **SDK:** `m3::upload` tar modellens byte, så att Hopp 3D kan skriva dem själv utan att bygga en
  `Model` först. Det finns ett sätt: en `Model` laddas upp med `m3::upload(&model.to_bytes())`
  (granskning 0036, fynd 5). `Model::to_bytes` skriver i en buffert av rätt storlek, och
  `Mesh`s 72 byte ligger på stacken.

## Steg 8: fönstret ritar lagret

- **Modellerna till huvudprocessen.** Fliken skickar `ToShell::Model` med modellens byte en gång,
  före den första frame som kan rita den, och `ToShell::ModelDrop` när den släppts; de släppta
  först. Huvudprocessen prövar varje modell igen och håller fliken till kvoten
  (`ipc::accept_model`). Skalfallet `shell-hopp3d-800x600@1` kör Hopp 3D genom båda processerna.
- **GL-vägen** (`vy-render/src/gl3d.rs`). Referensen avgör vad som ritas: `scene3d::layer` vilka
  `MESH` det finns och `scene3d::charge` hur många som ryms. Grafikkortet ritar dem med facits
  shaders, anpassade till reglerna: skuggkarta 2048 × 2048 i 32 bitar, fyra prover per pixel,
  bildernas mindre storlekar som referensen gör dem, och samma förskjutning och marginal för
  skuggan. Sedan ritas listans 2D-del ovanpå, och redovisningen börjar där lagret slutade.
  Modellernas buffertar och bilderna sparas mellan bilderna. En modell som sidan släpper släpps
  direkt; allt annat åldras med varje bild som fönstret ritar av en sida, med lager eller utan, och
  släpps efter 600 bilder utan att ha ritats. Multisamplingen släpps vid första bilden utan lager
  (granskning 0037, fynd 2). Kvar på kortet blir bara programmen och skuggkartan, 16 MiB.
- **Mätt med Mesa llvmpipe** (`spec_11_3_2_gl_path`): facits två bilder 0,007 % och 0,010 % av
  pixlarna mer än 16 från referensen, en bild ur spelet 0,005 %, startkortet i skala 2 0,002 %.
  Gränsen är 0,5 % (SPEC-D.7.7). Budgetrapporten är referensens.
- **`charge`** placerar varje hörn en gång, räknar golv och tak på heltal (en dator utan SSE 4.1
  anropar annars en funktion för varje) och räknar modellerna på flera trådar. Facits bild tar
  12 ms och en bild ur spelet 7,7 ms på två kärnor, mot 48,7 och 39,4 ms förut, med samma
  resultat. På ägarens dator med fler kärnor bör det bli några få ms.
- **Fönstret utan grafikkort** (ägarens beslut den 2 december; meningen var då SPEC-D.7.8 och är sedan den 4 december SPEC-11.3.4). Förut hade
  huvudprocessen inga modeller, och lagret var bara bakgrundsfärgen. Med modellerna där skulle
  referensen rita hela världen i fönstrets tråd: omkring en bild per sekund för Hopp 3D, och upp
  till 15 s för en sida strax under budgeten. Nu ritar ett fönster utan grafikkort lagret bara när
  det debiteras högst lika många enheter som fönstret har pixlar. Med 18–228 ns per enhet i
  referensen (granskning 0035, fynd 2) är det 20–230 ms för en bild i 1280 × 800.
  Annars fylls lagrets yta med `clear`, 2D-delen ritas ovanpå, och adressfältet säger "3D: behöver
  grafikkort"; flikens logg säger det en gång per sida. Budgetrapporten är densamma som när lagret
  ritas, så sidan märker ingen skillnad. Headless och konformansen ritar alltid lagret.
  - Det gäller macOS, som saknar GL-väg, och Windows och Linux utan grafikkort. Ett fönster vars
    GL inte kan rita lagret (för gammal version, eller en duk större än texturerna) gör likadant.
  - Hopp 3D:s värld i 800 × 600 är tyngre än gränsen och visas alltså inte utan grafikkort
    (`spec_11_3_4_the_window_leaves_a_heavy_world_out_and_says_so`).
- **Minnet i huvudprocessen** (granskning 0037, fynd 3).
  - Bildernas mindre storlekar sparas utan en kopia av bilden själv: de är en fjärdedel av
    bildens byte. De räknas inte mot `MAX_IMAGE_CACHE_BYTES`, så en flik har högst 1,25 gånger
    gränsen i bilder.
  - Referensens provbuffertar sparas till nästa bild bara upp till 1920 × 1200, 64 MB. Större
    fönster får nya buffertar varje bild och släpper dem efteråt.

## Steg 9: provbygget för Windows

- **Hopp 3D i provbygget.** `windows-prov.yml` bygger `hopp3d.vyp` med de fem bilderna, och
  `Spela Hopp 3D.cmd` öppnar det. När fönstret stängs säger det svarta fönstret vem som ritade
  3D-lagret: grafikkortet, processorn, eller ingen (SPEC-11.3.4).
- **Klientens rader.**
  - Fönstret skriver en rad på stderr första gången grafikkortet, processorn eller ingen ritar
    ett lager (`Shell::take_layer_line`). Ett lager som ingen ritar, för att listan bryter mot
    SPEC-D.6.3, räknas inte (`vy_render::LayerFate::None`).
  - En kontext som ritar sidan men inte lagret säger varför, en gång, på stderr och i flikens
    logg ("GL cannot draw the 3D layer").
  - När fönstret stängs skriver det vad grafikkortets bilder med ett lager tog i fönstrets tråd.
    Den första bilden står för sig, eftersom den kompilerar shaders och laddar upp modellerna.
    För resten står `charge` för sig (`FrameInfo::layer_charge`) och hela sidbilden för sig:
    `charge`, GL-anropen och 2D-delen. Det är median, 95 % och den långsammaste, med närmaste
    rang. Det är inte grafikkortets egen tid, som GL-testet mäter med `GL_TIME_ELAPSED`.
  - Raden ger ägarens mätning av `charge` (granskning 0037, fynd 8). SPEC §13 har inga mål för
    3D-lagret, så den är ingen del av M3:s grind.
- **Prövat.**
  - CI tar en skärmbild av Hopp 3D efter 1 000 tick, headless, och prövar `.cmd`-filens sex
    utslag mot sex loggar.
  - `the_windows_test_build_looks_for_lines_the_client_prints` håller strängarna som
    `.cmd`-filerna söker till kod som klienten kör, inte till tester eller kommentarer.
  - GL-testet kör Hopp 3D genom skalet som fönstret gör: grafikkortet ritar lagret, raden sägs en
    gång och `charge` är tidtagen.

## Efter ägarens provkörning: världen syns direkt, och mer av facits vy får plats

Ägaren spelade Windows-paketet den 2 december: "i början på varje bana så är det vitt i 5 sekunder"
och "ingen bakgrundsgrafik". Båda stämde. Banan byggdes i 438 frames med bara dis på skärmen, och
när man spelade fick bara omkring 570 000 av facits 755 000 trianglar plats, så gräset och molnhavet
lämnades bort.

- **Enklare på avstånd** (bara i spelet; ett foto byggs som facit, modell för modell, och
  `the_models_are_the_scripts` och fotofallen är oförändrade).
  - Träden på öarna långt ut: en niondel av trianglarna (`models::Detail::Plain`).
  - Berget under öarna långt ut: 9 ringar och 32 segment i stället för 18 och 64.
  - Havet: 104 ringar och 192 segment i stället för 130 och 256.
  - Molnen mer än 60 enheter framför ögat: 20 trianglar per puff. Ett moln som kommer närmare
    byggs om finare, i diset, och det gamla ligger kvar tills det nya finns.
  - `far_off_the_game_builds_plainer` håller alla fyra: havet och berget högst 70 % av facits
    trianglar, träden en femtedel, och molnens gräns vid 60.
  - Kortet före start i 800 × 600 drar 522 000 trianglar med gräs och molnhav, mot 565 000 utan
    dem förut, och en bild ur spelet 559 000.
  - Hela facits vy ryms på första banan. På 11 av 24 banor lämnas fortfarande upp till 143 000
    trianglar bort vid start i 1280 × 800, mest gräs långt bort; på bana 16 och 19 även träd vid
    sidan av vägen (upp till 74 000 trianglar) och några moln (16 000).
- **Det närmaste först.** Uppgifterna sorteras efter avstånd från figuren längs banan (bara z: en
  ö långt åt sidan vid startens z räknas som nära), det bakom dubbelt så långt. Först figurens ö,
  sedan havet, från ögat och utåt, så att diset blir blått hav från omkring frame 30 och är det
  helt vid frame 60. Sedan det
  runt omkring inom 12 enheter och molnen. Då kan spelet börja, efter 92–137 frames över alla 24
  banor. Resten byggs medan man spelar, i den ordningen, och gräset sist av det som är lika nära.
  `the_world_comes_in_from_the_figure_and_the_run_starts_before_it_is_whole` håller att figurens
  ö byggs först och att spelet börjar före frame 300.
- **Världen ritas medan den byggs** (`three::Partial`). Före start ritas det som finns inom 1,6
  miljoner bränsle, i spelet inom 1,4 miljoner. Av allt lämnas det längst bort bort först, gräset
  före resten, och havet, himlen och molnen sist, så att det nära figuren står kvar och spelet
  börjar i himlen. När banan är hel växer andelen till hela under 45 frames (`EASE_FRAMES`), så
  att det som saknades kommer in efter hand; testet ovan håller att ingen frame ritar 100 000
  trianglar fler än den före. Bygget får det som är kvar av en frame på 6,1 miljoner som sidan
  räknar den, och i spelet går ingen frame över det.
- **Bygget räknas i bränsle.** Varje slags uppgift har en andel av sin gamla uppskattning, mätt
  mot runtimens bränsle i 2 559 frames (`three::fuel_share`). Delar som figurens, trädens,
  plattformarnas och fiendernas räknas med det flesta hörn någon av de 24 banorna ger dem.
  `no_step_costs_more_than_it_is_reckoned` och `every_course_started_at_once_is_built_while_it_runs`
  håller att ingen uppgift kostar mer än den räknas till, i ett bygge före start och i ett bygge
  medan man spelar.
- **Bygget kan inte stå still.** I spelet bygger en frame bara det den räknar med att det ryms. Den
  prövar de 16 uppgifter som följer efter en som inte ryms, och en dyr uppgift får en tyst frame
  utan flaggduk och nytt moln. Har inget fått plats på 30 frames ritar en tyst frame så lite att
  den dyraste gör det (`STALL_FRAMES`). `no_step_of_the_run_is_too_dear_for_a_frame` håller att
  varje uppgift efter start ryms i en sådan frame med minst en halv miljon över, på alla 24 banor.
- **Mellan spelet och ett foto** byggs bara det om som har en annan detaljnivå på första banan:
  havet, berget och träden långt ut, molnen och duken. F tar fotot på under 150 frames och Esc
  banan tillbaka på under 60 (`the_photo_and_the_game_share_what_they_can`); förut byggdes hela
  banan om, och F visade dis i 450 frames.
- **Färre modeller.** Rader av en sida och bitar av en ös gräs laddas upp som en modell när sidan
  eller gräset är klart, eller vid 4 000 hörn, i ett eget steg. Kortet före start har 37 kB
  display list, omkring 510 `MESH`.
- **Berget skuggas med sina ringar.** Bergets färg räknas när ringen läggs, samma tal som förut,
  så att sista steget blir litet nog för en frame i spelet.
- **Mätt med runtimen** (vy-cli:s budgettester, som börjar om när figuren har fallit för många
  gånger). Spelet började efter 96, 118 och 125 frames på banorna 24, 16 och 1, och banan var hel
  efter 697, 614 och 478. Av de frames som byggde efter start var 1–2 per bana i vila bakom ett
  kort, resten i spelet. Ingen frame gick över budgeten. Den dyraste frame som byggde tog 84 %,
  den dyraste i spelet 6,86 miljoner (86 %).
- **Det som syns de första sekunderna.** Medan resten byggs ritas omkring 157 000 trianglar: ön
  man står på och det runt omkring med träden, havet och molnen. Öarna längre fram längs vägen
  kommer till efter hand och är alla med efter omkring 8–12 sekunder. Havet växer som en skiva
  från ögat under omkring 30 frames. En ö visar sin ovansida några frames innan väggar och berg
  kommer. Granskaren såg som mest 9 tysta frames i följd (bana 24), och då står flaggan still i
  150 ms.
