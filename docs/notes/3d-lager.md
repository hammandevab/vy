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
- **Avgift.**
  - `m3_model` kostar 1 bränsle per byte. Det är att läsa och pröva en gång.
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
- [ ] 5 vy-sdk
- [ ] 6 modules/hopp3d
- [ ] 7 konformans
- [ ] 8 GL och IPC
- [ ] 9 Windows
