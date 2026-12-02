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
- [ ] 8a Före steg 8, ur granskning 0035:
      - hörnen räknas: högst 1 000 000 hörn per lista i SPEC-D.4.3 (fynd 1);
      - ägaren avgör vad fönstret utan grafikkort gör med lagret; taket är sekunder i referensen
        (fynd 2);
      - `charge` tar 45–48 ms för facit i huvudprocessen; den behöver bli snabbare för GL-vägen
        (fynd 4);
      - bildens mindre storlekar sparas mellan bilderna, och buffertarna allokeras en gång
        (fynd 5);
      - tester för det som ännu inte är låst: GL:s djup mot linjärt, avrundning per prov,
        skuggkartans prov i texelns mitt, solen rakt ovanför (fynd 3).
- [x] 6 modules/hopp3d: se "Hopp 3D" nedan.
- [x] 7 konformans: fyra fall och guldbilder. `the_3d_layer_draws_the_facit` är grön.
- [ ] 8 GL och IPC
- [ ] 9 Windows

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
