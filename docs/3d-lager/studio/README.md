# Studio: 3D-lagret mot ägarens konceptbild

Plan, skriven före koden, och sist läget när steg 1 är byggt ("Byggt"). Grenen `grafik-studio`,
från `bab55fd`. Sidan är inte normativ: det som byggs står i `SPEC.md` bilaga L, och där de skiljer
sig gäller `SPEC.md`.

**Ägarens mål** (hans ord): "jag vill att du ser till att vår grafikmotor matchar grafiken från en
studio likt de konceptbilder jag skickade".

**Konceptbilden** är ägarens egen: tre rutor ur samma scen, 400 × 75 punkter
(`konceptbild-1.png`, utanför repot). Den ligger inte i repot, som är publikt (punkt 1 under "Det
ägaren avgör"); målet står här i ord. Det som syns:

- **Platsen:** en hamn i låg kvällssol. En lång brygga av plankor med fogar, tunnor och lådor, rep
  och lyktor på stolpar. Hus med markiser till vänster, en fyr, en flygande segelskuta och fler
  skepp i diset bortom vattnet.
- **Figurerna:** fem till sju i strid, sedda snett ovanifrån bakom en av dem (tredje person).
  Svärd, en med eld, en med blått sken, en i lila rustning. Mjuka former: armar och ben böjer sig,
  kläder och hår följer med.
- **Effekterna:** ett eldklot med gnistor och rök, blå blixtar med ljus kring sig, ljusa streck
  efter svärdshugg, glöd som lyser upp plankorna där den är.
- **Ljuset:** varmt motljus, långa mjuka skuggor, dis som tar solens färg längre bort, mättade
  färger, mörkare hörn i bilden.
- **HUD:** en hälsostapel nere till vänster.

Stilen är stiliserad realism: inte foton, utan rena former, målade bilder, starkt ljus och många
effekter. Det en studio har för den är ett skelett som böjer figurerna, partiklar, material med
metall och sken, hål i ytor (segel, löv, hår), vatten, och en väg in från Blender.

> Sidorna Däcket, Djupet, Hamnen och Ängen som nämns här togs bort 30 december 2026, när Kullen hade tagit över som
> exempel. De finns i repots historia (sista commit med dem: `5d83a6fe`).

## Var 3D-lagret står

Fyra bilagor ritar i dag (`docs/3d-lager/README.md` är bakgrunden till den första):

- **Bilaga D (ABI 1.1, fryst):** modeller med läge, normal, bildkoordinat och färg; en `SCENE` med
  kamera, sol, himmels- och markljus, dimma och skuggkarta; en `MESH` per ritning med matris, bild,
  färgton, glans och tre flaggor. Högst 4 096 `MESH` och 1 000 000 trianglar per bild, 4 ×
  multisampling, bilder upprepade och trilinjära, Blinn-Phong, solens skuggkarta 2048 × 2048.
- **Bilaga H (ABI 1.5, fryst):** 16 punktljus utan skugga, `GLASS` som blandas eller lägger till
  sitt ljus, och `LOOK`: linjärt ljus, himlens spegling med Fresnel, dis mot solen, glöd och en
  filmisk tonkurva.
- **Bilaga I (ABI 1.6, under arbete):** `SHADE` med skugga i vrår, mjuka skuggor, skarpa bilder i
  flacka vinklar och solstrålar; `GRADE` med mättnad, kontrast, värme, mörka hörn och skärpa;
  `RELIEF` med höjd i bildens alfa.
- **Grafikkortets väg** (`crates/vy-render/src/gl3d.rs`, OpenGL 3.3 och ES 3.0) ritar allt det,
  också i webbvisningen med WebGL 2 (`gles.rs`, W3). **Referensen** i mjukvara
  (`scene3d.rs`) ritar samma regler, och konformansens guldbilder ritas av den (SPEC-11.3.3).

Sidan räknar fram sina modeller i kod (Hopp 3D, Tassar, Arena), och Arenas figurer är stela delar
som sidan ställer med ett skelett (`modules/arena/src/rig.rs`). Gnistor och spårljus i Arena är en
`GLASS` var, av en kub.

## Glappen

| Det i bilden | 3D-lagret i dag | Det som saknas | Minsta tillägget | Steg |
| --- | --- | --- | --- | --- |
| Figurer som böjer armar, ben, kläder | Stela delar, en `MESH` och en matris var (Arena) | Hörn som följer flera leder med vikter | Hud och leder: `m3_skin` och `dl_bend`/`BEND` (L.2). Skelett och animation räknas i sidan; klienten böjer hörnen | 1 |
| Figurer och rekvisita gjorda i Blender | Modeller räknas fram i kod; inget läser glTF | Nät, bildkoordinater, material, hud, leder och animationer från ett 3D-program | `vy-dev import`: glTF 2.0 till en tillgångsfil som `vy_sdk::asset` läser. Inget i klienten | 1 |
| Eld, gnistor, rök, blå blixtar | `GLASS` med `adderande`, punktljus, glöd: en `GLASS` per gnista, högst 4 096 `MESH` och `GLASS` sammanlagt | Tusentals små ytor mot ögat i en opkod, med färg, alfa och ruta i en atlas var, mjuka där de skär en yta | Partiklar: `dl_sparks`/`SPARKS` (L.3) | 2 |
| Streck efter svärd och magi | Ett nytt nät varje bild (`m3_model`) ritat som `GLASS` | Ett band genom punkter, vänt mot ögat | `dl_trail`/`TRAIL` (L.3) | 2 |
| Segel, rep, nät, löv, hår, markisernas frans | `MESH` läser bildens färg utan alfa (SPEC-D.7.3); `GLASS` skriver inget djup och kastar ingen skugga | Hål i ytan efter bildens alfa, också i skuggkartan och förpasset | `MATTER` med `cutout` (L.4) | 3 |
| Metall i svärd och beslag, matt trä, glödande runor | En glans per `MESH`; himlens spegling (H.3.3); självlysande bara som en hel `olyst` yta | Glans och metall per texel, sken i en del av en upplyst yta | `MATTER`: en andra bild med glans, metall och sken (L.4) | 3 |
| Kantljus på figurerna i motljus | Inget | En kant mot ögat i solens färg | `rim` i `MATTER` (L.4) | 3 |
| Vatten med vågor och speglingar | En glansig `GLASS` speglar himlen; vågor bara med ett nytt nät | Vågor i lagret, spegling av det som står över vattnet, djupets färg | `dl_water`/`WATER` (L.5) | 4 |
| Himmel, dis, ljus genom diset | Sidans `olyst` kupol; dimma efter avstånd med dis mot solen; solstrålar (I.3.7) | Dimma som tunnas ut med höjden, så att diset ligger lågt över vattnet | `AIR` med höjddimma (L.5) | 4 |
| Många tunnor, plankor, lådor, folk | En `MESH` var, högst 4 096, ett anrop till grafikkortet var | Samma modell många gånger i en opkod | `dl_many`/`MANY` (L.6) | 5 |
| Glöd kring magi och eld | `LOOK`: glöd över `bloom_from` (H.3.4) | Inget | Finns | – |
| Fogar och ådring i plankor | `RELIEF` (I.3.6) | Inget | Finns | – |
| Långa mjuka skuggor | En skuggkarta, mjuk med `SHADE` (I.3.4) | Skarpt nära ögat och långt bort samtidigt | Kaskader: klientens sak, prövas utan ABI först | 6 |
| Bildernas minne | PNG, WebP eller AVIF, högst 32 MB i paketet (SPEC-4.1.5); 3D-bilder högst 1024 × 1024; klienten avkodar till RGBA8 | Komprimerade texturer i grafikkortet; atlaser | Inget i ABI:t: verktyget packar atlaser och WebP (steg 3); klienten får komprimera vid uppladdning (BC7, ETC2) | 3, 6 |
| HUD | 2D-delen ovanpå lagret | Inget | Finns | – |

Det som inte är med: speglingar av hela scenen i allt (ray tracing), global belysning som
räknas varje bild, rörelseoskärpa, och egna grafikprogram från sidan (princip 6). Skärpedjup var
först inte med; det kom till efter steg 3 (`FOCUS`, bilaga L.8 och L.9), se "Byggt".
En sida som vill ha förbakat ljus lägger det i hörnens färg, som i dag.

## Bilaga L: ABI 1.9, förslaget

> Bilagan är fryst sedan v0.9.0 (`docs/notes/frysning-1.6-1.10.md`), och det är den i `SPEC.md` som gäller. Det här
> är förslaget som det såg ut.

Allt i tabellen som behöver ABI:t samlas i en bilaga, L, för ABI 1.9. Steg 1 skriver L.1 och L.2
i `SPEC.md` med statusraden "ABI 1.9 under arbete (bilaga L)", som för bilaga I–K; varje senare
steg lägger sin del i bilagan med ett eget `spec:`-commit medan den är under arbete. Ägaren fryser
den (SPEC-L.1.2). Vill han släppa innan alla steg är byggda fryses L med det som är byggt, och
resten flyttar till en bilaga M för ABI 1.10. `release.yml` vägrar redan så länge en bilaga är
under arbete.

Importer från nummer 62 och opkoder från 0x15, efter bilaga K. Ingen av dem kräver en capability:
allt är ritning och ren beräkning (princip 4). Ingen ny händelse.

| Nr | Import | Opkod | Steg |
| --- | --- | --- | --- |
| 62 | `m3_skin(ptr, len) -> i32`: en modell med hud | – | 1 |
| 63 | `dl_bend(model, ptr, joints) -> i32` | 0x15 `BEND` | 1 |
| 64 | `dl_sparks(ptr, count) -> i32` | 0x16 `SPARKS` | 2 |
| 65 | `dl_trail(ptr, count) -> i32` | 0x17 `TRAIL` | 2 |
| 66 | `dl_matter(ptr) -> i32` | 0x18 `MATTER` | 3 |
| 67 | `dl_water(model, ptr) -> i32` | 0x19 `WATER` | 4 |
| 68 | `dl_air(ptr) -> i32` | 0x1A `AIR` | 4 |
| 69 | `dl_many(model, ptr, count) -> i32` | 0x1B `MANY` | 5 |

Ordningen i listans 3D-del blir: `SCENE`, `MESH`, `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`,
`MATTER`, `AIR`, `BEND`, `MANY`, och sist `GLASS`, `SPARKS`, `TRAIL` och `WATER` i den ordning
sidan lägger dem. Det följer av de frysta reglerna: efter något annat än `SCENE` och `MESH` ger
`dl_mesh` och `dl_look` `E_DL_STATE` (SPEC-D.4.2, SPEC-H.2.1), och `dl_shade` kräver att det senaste
är `LOOK` eller `LIGHT` (SPEC-I.2.1). Det som ritas som en `MESH` (`BEND`, `MANY`) står därför
efter `RELIEF`, och det som blandas står bland `GLASS`.

### L.2 Hud och leder (steg 1)

- **`m3_skin(ptr, len)`** laddar upp en modell som `m3_model`, med hud: ett huvud `n, k, j: u32`
  (hörn, index och leder), `n` hörn om 44 byte (de 36 i SPEC-D.5.1, sedan fyra leder `u8` och
  fyra vikter `u8` vars summa är 255) och `k` index. Högst 65 536 hörn och 256 leder, och varje
  led i ett hörn under `j`. Modellen får ett id ur samma följd som `m3_model` ger, räknas i
  SPEC-D.4.4 med sitt `len`, och släpps med `m3_drop`. En `MESH` ritar den i viloläget.
- **`dl_bend(model, ptr, joints)`** läser det `dl_mesh` läser (72 byte) och sedan `joints`
  matriser om 3 × 4 `f32`, och lägger en `BEND`: modellen ritad som den `MESH` den vore, med varje
  hörn böjt. Ett hörn med leder `a0…a3` och vikter `b0…b3` får matrisen
  `B = Σ (b_i / 255) · J_{a_i}`, läget `B · (p, 1)` och normalen kofaktormatrisen av `B`:s övre
  3 × 3 gånger `n` (med omvänt tecken när determinanten är negativ, som SPEC-D.7.4). Allt annat –
  ljus, skugga, förpass, relief, dimma – är som för en `MESH`.
- **Gränser:** `joints` måste vara modellens `j`; högst 1 024 `BEND` och 65 536 leder i en lista;
  varje `BEND` räknas som en `MESH` i SPEC-D.4.3 (4 096, trianglarna och hörnen). En `BEND` är
  högst 74 + 48 · 256 = 12 362 byte.
- **Budget:** `m3_skin` debiteras per byte som `m3_model`; `dl_bend` per byte av sin opkod och per
  triangel som `dl_mesh` (SPEC-9.3.4). I rasteriseringens budget kostar en `BEND` som den `MESH`
  den vore, med de böjda trianglarnas rutor, och därtill en enhet per hörn (SPEC-9.3.3). Klienten
  måste alltså böja hörnens lägen på processorn för att räkna, också när grafikkortet ritar:
  annars kunde en liten modell böjas över hela fönstret till priset av sitt viloläge.
- **Grafikkortet** böjer i sitt hörnprogram: ledernas matriser ligger i en textur av `RGBA32F`,
  en rad per `BEND`, och hörnen har två attribut till (leder och vikter). Skuggkartan och
  förpasset böjer på samma sätt. Inga nya GL-anrop: allt finns i `gles.rs`.

### L.3 Partiklar och band (steg 2)

- **`dl_sparks(ptr, count)`**: ett huvud (bild, rutor per sida i atlasen 1–16, flaggor:
  `adderande`, `mjuk`; mjukhetens avstånd) och `count` partiklar om 24 byte: läge, storlek, färg
  och alfa (`u8` × 4), ruta, vridning. Varje partikel är en kvadrat vänd mot ögat, ritad som en
  `GLASS` utan djup. `mjuk` tonar ut den där den närmar sig ytan bakom, med förpassets djup
  (SPEC-I.3.1). Högst 16 384 i en opkod och 65 536 i en lista. Sidan sorterar.
- **`dl_trail(ptr, count)`**: ett band genom 2–256 punkter med läge, bredd, färg och alfa, vänt
  mot ögat, `u` längs bandet; för svärdshugg och magi. Ritas som en `GLASS`.
- **Budget:** per byte av opkoden; i rasteriseringen rutan kring varje partikel och varje bit av
  bandet. Grafikkortet ritar partiklarna som instanser av en kvadrat (`draw_arrays_instanced`,
  som redan finns).

### L.4 Ritstil (steg 3)

Ägarens beslut den 21 december: världen ska se **tecknad** ut, som rutor ur en handritad film,
inte realistisk och inte som en animerad 3D-film. Provet med AI-gjorda figurer visade att stilen
sitter i två saker: figurer och texturer målade med platta färger (innehåll, inte klient), och
ett ljus som faller i toner med tuschlinjer runt formerna (klienten). Steg 3 är det senare; det
ersätter materialen (glans, metall, sken), som passar en realistisk stil och väntar.

- **`dl_toon(ptr)`**, högst en per lista, efter `SCENE` och före varje `MESH`: ett huvud om
  32 byte med
  - `bands` 0–4: hur många toner solens ljus faller i (0: av, ljuset som i D.7.4), och `soft`
    0–0,25, hur bred övergången mellan två toner är räknat i `n·l`;
  - `shadow` (rgb, 0–2, linjärt): färgen skuggsidan får i stället för grått, multiplicerad med
    himlens och markens ljus;
  - `flat` 0–1: hur mycket himlens och markens ljus jämnas ut över en kropp (1: samma ljus
    upp och ned, som en målad yta);
  - `ink` 0–4 pixlar (i fönstrets skala), `ink_rgb` (linjärt), `edge_depth` 0,001–1 och
    `edge_angle` 0–180°: en linje där djupet hoppar mer än `edge_depth` av djupet, eller där
    normalen vänder mer än `edge_angle` mellan två grannar; bara `MESH` och `BEND` som inte är
    `olysta`, inte glas, gnistor eller band;
  - `rim` 0–2: ett smalt kantljus i solens färg där ytan vänder sig bort från ögat.
- **Ordning:** tonerna räknas i ljuset per punkt (D.7.4 och H.3.1, solen och punktljusen),
  linjen på pixlarna efter glaset och före glöden och kurvan (H.3.3–H.3.5), så att en linje
  inte glöder.
- **Budget:** per byte av opkoden, och linjen en enhet per pixel i fönstret, som `SHADE`
  (SPEC-9.3.3). Lagret med `dl_toon` kräver `LOOK`, som H.3.3, och därmed ett grafikkort i ett
  fönster (SPEC-11.3.4).
- **Kontrolleras** av referensen och GL-vägen mot varandra som BEND (högst 0,5 % av pixlarna
  mer än 16 ifrån), ett fall i sviten där Däcket ritas tecknat, och tester för varje gräns.
- **Innehållet** (inte klienten): Däckets figurer, däck, hus, kaj, segel och himmel målade med
  platta färger, gjorda med AI och hämtade med `vy-dev import` (figurerna) och som bilder
  (texturerna). Ägaren har sagt ja till att figurerna ligger i repot.

### L.5 Vatten och luft (steg 4)

- **`dl_water(model, ptr)`**: ett nät ritat som vatten: upp till fyra vågor (riktning, längd, höjd,
  fart) vid tiden `time` som sidan ger, djupets och ytans färg, hur klart det är. Vågorna flyttar
  hörnen och ger normalen per punkt; speglingen tar lagret ovanför vattnet ur bilden som redan är
  ritad (längs skärmen, med förpassets djup) och himlen där den inte når; det under vattnet syns
  efter djupet. Ingen klocka i klienten: samma `time` ger samma bild.
- **`dl_air(ptr)`**: höjddimma, en höjd och hur fort dimman tunnas ut över den, som gäller för
  dimman i SPEC-D.7.6 och diset i H.3.3.

### L.6 Många (steg 5)

- **`dl_many(model, ptr, count)`**: en modell ritad `count` gånger, med en matris och en färgton
  var och samma bild, glans och flaggor. En `MANY` räknas som en `MESH` bland de 4 096, men varje
  instans räknas i trianglarna och hörnen. Högst 4 096 instanser i en opkod och 65 536 i en
  lista. Grafikkortet behöver `draw_elements_instanced`, ett nytt anrop i `gles.rs`, i kärnans
  `webgl.rs` och i `vy-webb-gl.mjs`.

### Hur varje del kontrolleras (princip 2)

- **Varje mening har ett test.** `spec_l_*` i `vy-abi` (nummer, signaturer, opkoder),
  `vy-dl` (fält, gränser, ordningen i 3D-delen), `vy-runtime` (varje felkod i meningens ordning,
  debiteringen), `vy-sdk` (SDK:t och mocken), `vy-render` (referensens regler mot handräknade
  värden) och `vy-cli` (listningen `docs/ABI-1.9.md`). `tools/spec_trace.py` håller det.
- **Den som ritar litar inte på listan:** som SPEC-D.6.3 prövar renderaren varje värde igen, och
  huvudprocessen prövar varje modell från fliken som `m3_skin` prövade den (`vy-ipc`).
- **Konformansfall** för varje del i sidan Däcket (nedan), ritade av referensen.
- **Grafikkortet** hålls till referensen med SPEC-11.3.3:s gräns (högst 0,5 % av pixlarna mer än
  16 av 255 ifrån) i `vy-shell`s GL-test under Xvfb med Mesa, och webbvisningen i `served.mjs`.
- **Hotanalys** per steg i `docs/reviews/`, med rubrikerna CLAUDE.md kräver. Steg 1:
  `docs/reviews/hotanalys-hud-och-leder.md`.

### Determinism (princip 5)

Reglerna skrivs i reella tal som D.7, H.3 och I.3, och referensen ritar varje del: guldbilderna
ritas av den. Inget i L har en klocka eller en slump i klienten. Animationens tid, partiklarnas
lägen och vågornas `time` räknas i sidan, i `f32`, och är samma varje gång (Wasm räknar flyttal
lika överallt). Klienten böjer, ritar och blandar efter det sidan skickat.

### Webbvisningen (WebGL 2)

| Steg | Det WebGL 2 behöver | Finns |
| --- | --- | --- |
| 1 Hud och leder | `texelFetch` ur en `RGBA32F`-textur i hörnprogrammet, attribut av `u8` | Ja, utan tillägg |
| 2 Partiklar | instanser, förpassets djup i en textur av flyttal | Ja; ramar av flyttal kräver `EXT_color_buffer_float`, som `LOOK` redan gör |
| 3 Material | en textur till per bild, `discard` i skuggkartan och förpasset | Ja |
| 4 Vatten | en kopia av den multisamplade ramen (`blitFramebuffer`) som textur | Ja, med samma tillägg |
| 5 Många | `drawElementsInstanced` | Ja, men ett nytt anrop i limmet |
| 6 Komprimerade bilder | `WEBGL_compressed_texture_s3tc`, `_bptc` eller `_etc` | Olika per dator: klienten väljer, annars RGBA8 |

Hörnprogrammens uniformer räcker inte för 256 leder i ES 3.0 (minst 256 `vec4` sammanlagt),
därför texturen.

## Vägen in: glTF 2.0 från Blender

Ett verktyg i `vy-dev`, inte i klienten (princip 3):

```
vy-dev import figur.glb res/        # skriver res/figur.vyt och res/figur-0.png …
```

- **Läser** `.glb` och `.gltf` med buffertar bredvid eller som `data:`-adresser: nät med trianglar,
  `POSITION`, `NORMAL`, `TEXCOORD_0`, `COLOR_0`, `JOINTS_0`, `WEIGHTS_0` och index; material
  (`baseColorFactor`, `baseColorTexture`, `roughnessFactor`, `KHR_materials_unlit`); noderna med
  TRS eller matris; hudar med `inverseBindMatrices`; animationer med `translation`, `rotation` och
  `scale`, `STEP` och `LINEAR`.
- **Skriver** en tillgångsfil (`VYT1`, beskriven i `vy_sdk::asset`) och bilderna som PNG. Ett nät
  över 8 192 hörn delas i delar om högst så många, omkring en halv megabyte var, så att en sida kan
  ladda upp en stor modell en del per frame med `Asset::upload_next` inom framens budget
  (SPEC-9.3.4: 4 enheter bränsle per byte mot 8 000 000); en modell får ha 65 536. Provet med
  AI-gjorda figurer om 20 000 trianglar visade att en hel figur i en frame spräcker budgeten.
  Färger görs om från linjära till sRGB-byte, vikter till fyra byte som summerar till 255.
- **Vägrar med ett skäl** det som inte går: annat än trianglar, glesa accessorer, morph targets,
  fler än fyra leder per hörn (`JOINTS_1`), fler än 256 leder, bilder som inte är PNG eller inte
  kvadratiska med en sida som är en 2-potens högst 1024, och tillägg i `extensionsRequired`.
- **Sidan** tar filen som en resurs (`vy_sdk::store`, som Arena tar sina lag) eller med `include_bytes!`,
  och bilderna som resurser i manifestet. `vy_sdk::asset` laddar upp delarna (`m3_model` eller, med ABI 1.9,
  `m3_skin`; alla på en gång med `upload`, eller en per frame med `upload_next`), räknar en pose ur en animation vid en tid (leder i världen gånger sina inversa
  bindningar, rotationer med normerad linjär blandning) och ritar med `BEND` och `MESH`.
- **Varför för hand:** JSON läses med `serde_json`, som `vy-dev` redan har; resten (GLB-behållaren,
  accessorerna, base64, PNG-huvudet) är omkring 600 rader. Lådan `gltf` drar in `image`,
  `base64`, `urlencoding` och sina egna makron för ett format vars del vi använder ryms på en sida.
- **Kontrolleras** av tester i `vy-dev` med glTF-filer som testerna själva skriver (en arm med två
  leder och en animation, en bild, och en fil per vägran), och av att Däckets figurer i repot är
  exakt det `vy-dev import` gör av deras `.glb`.

## Referensscenen Däcket

`modules/dacket`, sidan "Däcket": vår egen scen, inte en kopia av konceptbilden. Ett
skeppsdäck vid en kaj i solnedgång, ritat genom 3D-lagret med allt det har vid varje steg.

- Däckets plankor med fogar (`RELIEF`), reling, mast och ett segel, tunnor, lådor, rep, två
  lyktor (`LIGHT`, `GLASS`).
- Havet (en glansig `GLASS` till steg 4), en himmel med sol och dis (`LOOK`, `SHADE` med strålar),
  en kaj med ett par hus i diset.
- Två figurer med skelett, gjorda av ett skript i repot (`modules/dacket/res/figur.py`, som skriver
  en `.glb`) och importerade med `vy-dev import`: en med svärd som hugger, en som kastar ett
  eldklot. I steg 1 böjs de med `BEND`.
- Eldklotet: en `GLASS` som lägger till sitt ljus, ett punktljus som följer det, gnistor. Steg 2
  gör gnistorna till `SPARKS` och hugget till ett `TRAIL`.
- Kameran bakom och ovanför den ena figuren, som i konceptbilden.

**Konformansfall:** `dacket-1280x800@1` (hugget i sin mitt, eldklotet på väg) och
`dacket-800x600@1-kast` (eldklotet slår ned, gnistorna). Varje steg lägger till fall för det
steget, och guldbilderna byts med ett eget `golden:`-commit när ett steg ändrar hur Däcket ser
ut. **Mot konceptbilden** mäts det av ägaren: varje steg visar Däcket före och efter i sin
granskningssida, och tabellen ovan säger vilket glapp steget tar.

## Stegen

Varje steg är en PR som ägaren kan se: en körbar Däcket, nya konformansfall och en
granskningssida.

1. **Vägen in och skelettet.** `vy-dev import` och `vy_sdk::asset` (ingen ABI); bilaga L.1–L.2 med
   `m3_skin`, `dl_bend` och `BEND` i referensen, grafikkortet och webbvisningen; hotanalysen;
   Däcket med två böjda figurer, eldklot och gnistor som `GLASS`. Det synligaste glappet i
   konceptbilden är figurerna: utan skelett ser varje figur ut som Arenas, av stela delar.
2. **Effekterna.** `SPARKS` och `TRAIL`: eld, gnistor, rök, blixtar och svärdshugg i tusental.
3. **Material.** `MATTER`: metall, glans per texel, sken, kantljus och hål (segel, rep, hår);
   verktyget läser `metallicRoughnessTexture`, `emissiveTexture` och `alphaMode: MASK` och packar
   atlaser.
4. **Vatten och luft.** `WATER` och `AIR`.
5. **Många.** `MANY` för tunnor, plankor och folk.
6. **Klientens egna mått, utan ABI:** skuggkartor i kaskader, komprimerade texturer i
   grafikkortet, mätningen på ägarens dator och referensdatorn (SPEC §13).

## Det ägaren avgör

Koordinatorn har avgjort punkterna för ägarens räkning den 20 december 2026; ägaren kan ändra dem.

1. **Konceptbilden ligger inte i repot**: repot är publikt och bilden är hans. Målet står i ord
   överst på den här sidan. Däcket får guldbilder som varje sida, men inget låst facit som
   3D-lagrets förrän ägaren har sett det och sagt ja.
2. **Ordningen:** skelettet först, partiklarna sedan.
3. **ABI 1.9:** bilaga L öppnas under arbete i steg 1:s `spec:`-commit, som I, J och K. När den
   fryses, med alla steg eller tidigare med resten i en bilaga M, avgör ägaren senare.
4. **Talen** i L.2 gäller: 256 leder, fyra vikter per hörn, 1 024 `BEND` och 65 536 leder per lista.
5. **Tillgångar i modulen** med `include_bytes!` tills vidare: de räknas i modulens 8 MB
   (SPEC-4.1.4) och i vad en träff i kompileringens cache kostar (SPEC-13.1.4). Ingen import för
   resurser med rådata (princip 3); frågan tas upp igen när paket behöver strömmas.
   **Omprövat den 22 december 2026:** Djupet fyllde halva taket med tre figurer, och ett helt spel
   ryms inte så. `res_read` (bilaga L.32) läser paketets rådatafiler, som det fått bära sedan 1.0.
   `include_bytes!` går fortfarande bra för det som är litet.
6. **Figurerna** i Däcket gör vi, i kod eller som små glTF-filer som ett skript i repot skriver.
   Senare gör ägaren eller en konstnär riktiga figurer i Blender genom `vy-dev import`. Hur det
   ser ut med figurer som en människa har gjort är inte prövat (samma osäkerhet som
   `docs/3d-lager/README.md` har).

## Byggt

Steg 1 på grenen `grafik-studio`. Det som skiljer sig från planen, och det som mättes.

- **Vägen in** (`crates/vy-dev/src/gltf.rs`, `vy-dev import`): som planen. Tillgångens format heter
  `VYT1` och filen `.vyt`, inte `VYA1`: de fyra byten var redan ett intyg ur Vy-ID (SPEC-G.2.4).
  Verktyget läser tillbaka det det skriver med sidans egen läsare (`vy_sdk::asset`), så `vy-dev`
  beror på `vy-sdk`. `vy_sdk::asset` har också `Asset::upload`, `meshes` och `bends`, som lägger en
  tillgångs stela delar som `MESH` och de med hud som `BEND`.
- **Bilaga L** står i `SPEC.md` (L.1–L.3) med statusraden "ABI 1.9 under arbete (bilaga L)", och
  därtill en mening i SPEC-9.3.3, SPEC-9.3.4 och SPEC-11.3.3. Hotanalysen är
  `docs/reviews/hotanalys-hud-och-leder.md`, listningen `docs/ABI-1.9.md`.
- **Referensen** böjer hörnen på processorn (`scene3d::bent`) och ritar en `BEND` som sin `MESH`.
  **Grafikkortet** böjer i sina tre hörnprogram, med lederna i en `RGBA32F`-textur. Inga nya
  GL-anrop: webbvisningen får samma väg genom `gles.rs`. Mätt i `vy-shell`s GL-test under Xvfb med
  Mesa llvmpipe: fyra fall (tre böjda armar i vanligt och i linjärt ljus, en led som speglar, 24
  `BEND` av samma modell) skiljer högst 0,004 % av pixlarna mer än 16 från referensen; gränsen är
  0,5 % (SPEC-11.3.3).
- **Budgeten** räknar de böjda trianglarnas rutor och en enhet per hörn, så klienten böjer
  lägena på processorn också när grafikkortet ritar; normalerna och resten av modellen böjer bara
  referensen, när den ritar (granskning 0150, fynd 3). En miljon är vad en lista får ha
  (SPEC-D.4.3), och en lista över gränsen böjs inte alls
  (`spec_l_3_1_a_list_past_the_vertices_bends_nothing`). Mätt i den här miljön (en kärna av en
  Xeon på 2,1 GHz) med 15 `BEND` om 65 536 hörn på fyra leder i 1280 × 800: lagret och budgeten
  tar 35,7 ms i release och i felsökningsbygget, mot 58,2 och 55,0 ms när lagret böjde hela
  modellen. Däckets två figurer om drygt 1 000 hörn var tar under 0,1 ms.
- **Granskning 0150** (`docs/reviews/0150-hud-och-leder.md`) är rättad: `vy-dev import` avkodar en
  adress innan den prövas och läser bara filer i modellens mapp (fynd 1), och reserverar inget
  förrän storlekarna är prövade mot bufferten, med tak för en accessor och för tillgången (fynd
  2); ledmatriserna ligger tätt i sin textur, högst 3 MiB (fynd 4); och en böjd normal delas med
  sin längd i hörnet, som SPEC-L.3.1 nu säger, med ett fall i GL-testet med de största tal
  reglerna tillåter (fynd 5).
- **Däcket** (`modules/dacket`, `docs/EXEMPEL.md`): figurerna, elden, gnistorna och bågen efter
  svärdet som `GLASS`, punktljus, relief, mjuka skuggor, strålar, skugga i vrår och bildens färg.
  Två fall, `dacket-1280x800@1` och `dacket-800x600@1-small`. Mätt i konformansen: den dyraste
  framen (havet byggs) tar 61 % av en frames bränsle, den sista framen i det stora fallet 15 %;
  lagret tar 69 % av rasteriseringens budget i 1280 × 800 och 39 % i 800 × 600. Webbvisningens
  kärna kör sidan ur ett signerat paket i Node, med klientens bränsle i den dyraste och den sista
  framen enhet för enhet, och ritar båda fallens bilder med referensen med högst 0,001 %
  avvikande pixlar (ett engångsprov, inte en del av sviten: sidan ligger inte på sajten). Det som
  gjorde scenen dyr var långa smala trianglar (repen, nu i åtta bitar) och stora platta ytor som
  kastade skugga över hela skuggkartan (däcket, nu utan skugga).

**Inte prövat:** grafikkortets väg på ett riktigt grafikkort, och att WebGL 2 i Chrome ritar en
`BEND` (webbvisningens grafikkortsväg): koden är `gl3d.rs` genom `gles.rs`, som för resten av
lagret, och granskningen såg hörnprogrammen kompilera och länka där, men inget test ritar en `BEND`
där (fynd 6). Det kräver att webbvisningens prov får en sida med ABI 1.9.

### Steg 2: gnistor och band

Byggt på grenen `grafik-gnistor`, ovanpå steg 1 och rättningarna efter granskning 0150.

- **Bilaga L.4 och L.5** står i `SPEC.md`: `dl_sparks` (import 64) och `dl_trail` (65), opkoderna
  `SPARKS` (0x16) och `TRAIL` (0x17), och reglerna för hur klienten gör kvadraterna och banden
  vända mot ögat och ritar dem som glas med hörnens alfa. Hotanalysen är
  `docs/reviews/hotanalys-gnistor-och-band.md`. Det som skiljer sig från förslaget i L.3 ovan:
  - **Inga mjuka gnistor.** `mjuk` kräver att glaset läser djupet bakom sig i samma pass, och
    WebGL 2 ger inte det utan en kopia av djupet. Det kan komma till i 1.9 innan bilagan fryses,
    som en flagga i samma opkod.
  - **`SPARKS` och `TRAIL` står bland `GLASS`**, i vilken ordning som helst med det, som den frysta
    H.2.1 redan tillåter för `dl_glass` efter varje opkod i 3D-delen. Sidan sorterar det som är
    genomskinligt.
  - **Klienten har ingen slump.** Varje gnista står i listan; sidan tar sina ur ett frö och
    framens tid (princip 5). En utsändare i SDK:t kan komma senare; Däcket har sin egen.
  - **Grafikkortet ritar hörnen som klienten gör**, en buffert för bilden med `draw_arrays`, inte
    instanser: hörnen behövs ändå på processorn för budgeten, och referensen och grafikkortet får
    då samma.
- **Mätt.** vy-shells GL-test under Xvfb med Mesa llvmpipe: fyra fall (gnistor som lägger till
  sitt ljus, gnistor som läggs över i linjärt ljus med rutor och vridning, ett band som tonar ut
  bland glas, 64 `SPARKS` om 256 gnistor), högst 0,008 % av pixlarna mer än 16 från referensen
  (gränsen 0,5 %). Att göra hörnen tar i release på en kärna här 2,7 ms för en listas högsta 65 536
  gnistor och 5,9 ms för en miljon hörn av band.
- **Däcket** har gnistor efter eldklotet och där det slår ned, rök, eldens strimma, svärdets båge i
  två band och lyktornas sken som `SPARKS` och `TRAIL`, med bilderna `gnista.png` (fyra rutor) och
  `band.png`. Den dyraste framen tar 61 % av bränslet som förut, den sista framen i det stora fallet
  26 %, och lagret 69 % och 39 % av rasteriseringens budget. Webbvisningens kärna kör sidan ur ett
  signerat paket i Node med samma bränsle och ritar båda fallen med högst 0,001 % avvikande
  pixlar (ett engångsprov).

**Inte prövat i steg 2:** samma som för `BEND`: ett riktigt grafikkort, och `SPARKS` och `TRAIL`
med WebGL 2 i Chrome.

**Kvar till steg 3:** material (L.4 i förslaget ovan); ägaren valde ritstilen i stället.

### Steg 3: ritstilen

Byggt på grenen `grafik-gnistor`, ovanpå steg 2.

- **Bilaga L.6 och L.7** står i `SPEC.md`: `dl_toon` (import 66) och opkoden `TOON` (0x18, 46
  byte), med toner, skuggsidans färg, himlens ljus gjort platt och linjer från förpasset.
  Hotanalysen är `docs/reviews/hotanalys-ritstil.md`. Referensen och grafikkortet ritar den; vy-shells
  GL-test har fyra fall för den (`crates/vy-3dfall/src/ritstil.rs`), alla med 0,000 % av pixlarna mer än 16
  från referensen under Mesa llvmpipe.
- **Däcket är tecknat.** Figurerna är gjorda med AI-modeller i tecknad stil, med skelett om 24
  leder och ett klipp var, och ytornas bilder är målade i samma stil (`modules/dacket/res/FIGURER.md`).
  Sidan laddar upp figurernas åtta delar en per frame och ritar lagret med `TOON`: två toner, en
  violett skuggsida och tuschlinjer 1,4 pixlar breda. Däcket har ingen glans, som i ritstilen
  vore en hård ljus skiva. Den dyraste framen tar 61 % av bränslet, och det stora fallets sista
  frame 33 % av bränslet och 18 % av rasteriseringens budget, det lilla 9 % (93 % och 51 % före
  måttet nedan).
- **Budgeten för ett lager med `LOOK`** (SPEC-9.3.3). Ett sådant lager ritas i ett fönster bara av
  ett grafikkort (SPEC-11.3.4), men måttet räknade det som mjukvaran arbetar: hela rutan kring
  varje polygon, i fönstret och i skuggkartan. I Däckets stora fall var rutorna 49,5 miljoner
  enheter i fönstret och 8,3 miljoner i skuggkartan, mot 4,1 miljoner för allt som räknas per
  pixel. Nu kostar en modells polygoner en åttondel av sin summa i ett lager med `LOOK`; opkodens
  64 enheter, enheterna per hörn och per pixel räknas som förut. Arenas fall med `LOOK` går från
  omkring 70 % till 16 %; Hopp 3D, utan `LOOK`, räknas som förut. Ägaren bad om förslaget.

- **Fler figurer och mer miljö** (ägaren sade ja till priset den 21 december): kaptenen vid rodret,
  matrosen vid masten och piraten som anfaller, med skelett och klipp; tunnor, lådor, lyktor,
  rephögar, roder, kanoner, en fiskebåt och fyren som tecknade modeller (`modules/dacket/src/ting.rs`);
  en målad himmel och målade husfasader. Allt i `modules/dacket/res/FIGURER.md`. Den dyraste
  framen tar 63 % av bränslet, och det stora fallets lager 20 % av rasteriseringens budget med
  måttet ovan.

### Skärpedjup

Ägaren bad den 21 december att fokus ska ligga på motorn. Konceptbilden ses lågt bakom en figur,
och det som står långt bort är mjukt som genom en kameras lins; det kunde 3D-lagret inte.

- **Bilaga L.8 och L.9** står i `SPEC.md`: `dl_focus` (import 67) och opkoden `FOCUS` (0x19, 18
  byte): ett avstånd som är skarpt, hur långt det skarpa når, hur långt det tar innan det mjuka
  är fullt, hur mjukt det blir och hur brett (en storlek i glödens pyramid, 1–4). Avståndet tas ur
  förpasset, och det mjuka vägs med hur mjuk varje pixel är, så att en skarp figur inte smetas ut
  som en gloria över en mjuk bakgrund. Hotanalysen är `docs/reviews/hotanalys-skarpedjup.md`.
  Referensen och grafikkortet ritar den; vy-shells GL-test har fyra fall (`crates/vy-3dfall/src/skarpedjup.rs`),
  alla med 0,000 % av pixlarna mer än 16 från referensen under Mesa llvmpipe.
- **Däcket ses som konceptbilden:** ögat lågt bakom svärdsmannen, längs däcket mot solen, skarpt
  där striden är och mjukt bakom. Den dyraste framen tar 63 % av bränslet, och det stora fallets
  lager 18 % av rasteriseringens budget.

### Kantljus

- **Bilaga L.10 och L.11** står i `SPEC.md`: `dl_rim` (import 68) och opkoden `RIM` (0x1A, 11
  byte): en bild, en styrka och en bredd. Ytor med bilden får en kant i solens färg där de vänder
  sig bort från ögat och solen står bakom dem. Den ges per bild, inte för hela lagret, så att
  däcket, som också ses snett långt bort, inte lyser. Hotanalysen är
  `docs/reviews/hotanalys-kantljus.md`. vy-shells GL-test har tre fall (`crates/vy-3dfall/src/kantljus.rs`),
  högst 0,002 % av pixlarna mer än 16 från referensen.
- **Däckets fem figurer** har kantljus. Den dyraste framen tar 63 % av bränslet.

### Luft

- **Bilaga L.12 och L.13** står i `SPEC.md`: `dl_air` (import 69) och opkoden `AIR` (0x1B, 9 byte):
  dimman och diset mot solen ligger som förut under en höjd och tunnas ut med en del av 1/e för
  varje `falloff` över den. Hotanalysen är `docs/reviews/hotanalys-luft.md`. vy-shells GL-test har
  två fall (`crates/vy-3dfall/src/luft.rs`), 0,000 % av pixlarna mer än 16 från referensen.
- **Däckets** dis ligger lågt över vattnet och kajen, och den målade himlen har sina färger över
  det.

### Vatten

- **Bilaga L.14 och L.15** står i `SPEC.md`: `dl_water` (import 70) och opkoden `WATER` (0x1C, 133
  byte): en modell ritad som vatten, med fyra vågor vid sidans tid som ger normalen i varje punkt,
  himlen i spegeln efter hur snett ytan ses och solens glitter. Inga hörn flyttas och ingen klocka
  finns i klienten. Det förslaget hade, att spegla det som står över vattnet ur bilden som redan är
  ritad, är inte med: himlen och solen räcker för en hamn sedd snett, och det sparar ett pass.
  Hotanalysen är `docs/reviews/hotanalys-vatten.md`. vy-shells GL-test har tre fall
  (`crates/vy-3dfall/src/vatten.rs`), 0,000 % av pixlarna mer än 16 från referensen.
- **Däckets hav** är vatten.

### Många av samma (steg 5)

- **Bilaga L.16 och L.17** står i `SPEC.md`: `dl_many` (import 71) och opkoden `MANY` (0x1D, 14 + 60
  byte per instans): en modell ritad 1–4 096 gånger med en matris och en färgton för varje
  instans, högst 65 536 i en lista. Gränserna räknar modellen en gång per instans, och sidan
  betalar bränsle för varje instans trianglar; varje instans kostar som sin `MESH` med opkodens 64
  enheter en gång. Referensen och grafikkortet ritar varje instans som en `MESH`; grafikkortet ritar
  dem ännu ett anrop var (`draw_elements_instanced` är klientens sak och kräver ingen ändring i
  ABI:t). Hotanalysen är `docs/reviews/hotanalys-manga.md`. vy-shells GL-test har två fall
  (`crates/vy-3dfall/src/manga.rs`), 0,001 % av pixlarna mer än 16 från referensen.
- **Däckets saker** ritas som `MANY`, och kajen har fått tunnor och lådor i grupper.
- **Utan linjer.** Bit 3 i `flags` säger att det en `MANY` ritar inte får tuschlinjer av sin egen
  (SPEC-L.17.2), för gräs, blad och skog långt bort. Den som står framför har sin linje kvar.
  Ängen (`modules/angen`) är byggd på det.

### Tre spel i samma grafik

Djupet, Hamnen och Ängen är spelbara scener, en för varje del av ägarens konceptbild: en boss under
vattnet, en trängsel i hamnen och en äng med en björn. De är gjorda för att hitta vad som saknas, och
gav `vy-dev import --triangles`, `vy_sdk::figure`, linjer som följer marken till horisonten
(SPEC-L.7.3), biten ovan och att sviten säger när en sida loggar fel. Hur ett sådant spel byggs står i
`docs/3d-lager/SPEL.md`, och vad varje sida har i `docs/EXEMPEL.md`.

### Material

- **Bilaga L.18 och L.19** står i `SPEC.md`: `dl_matter` (import 72) och opkoden `MATTER` (0x1E, 9
  byte): en bild får en karta, en andra bild vars röda kanal multiplicerar glansen och vars blå
  lyser i ytans egen färg, `glow` stark. Kartan läses där bilden läses. Den gröna kanalen säger var
  ytan är av metall (SPEC-L.19.2): ingen egen färg i solens och himlens ljus, och glansen i dess
  färg. Hål efter bildens alfa är inte med än. Hotanalysen är `docs/reviews/hotanalys-material.md`.
  vy-shells GL-test har två fall (`crates/vy-3dfall/src/material.rs`), 0,000 % av pixlarna mer än 16 från
  referensen.
- **Däckets lyktor** har en karta där glaset lyser.
- **Metallen** (SPEC-L.19.2) kom i en egen PR; GL-testets tredje fall är metall som glänser,
  0,001 % av pixlarna mer än 16 från referensen.

### Urklipp

- **Bilaga L.20 och L.21** står i `SPEC.md`: `dl_cut` (import 73) och opkoden `CUT` (0x1F, 7 byte):
  där en bilds alfa är under kanten `edge` finns ingen yta hos det som har bilden, varken i
  bilden, i förpasset eller i skuggkartan. Den kräver ingen `LOOK`. Hotanalysen är
  `docs/reviews/hotanalys-urklipp.md`. vy-shells GL-test har tre fall
  (`crates/vy-3dfall/src/urklipp.rs`), 0,011 %, 0,000 % och 0,002 % av pixlarna mer än 16 från
  referensen.
- **Däckets vant** är ett nät av rep på var sida från relingen upp mot masten, en platta med
  `vant.png` urklippt efter alfan, och nätets skugga faller på däcket.

### Spegling

- **Bilaga L.22 och L.23** står i `SPEC.md`: `dl_mirror` (import 74) och opkoden `MIRROR` (0x20, 9
  byte): listan ritar först en spegelbild av sina ytor sedda genom vattnets plan, bara det som står
  över det, och vattnet läser den flyttad av sina vågor, med himlen där den inte täcker. Den kostar
  ytornas rutor en gång till. Hotanalysen är `docs/reviews/hotanalys-spegling.md`. vy-shells
  GL-test har tre fall (`crates/vy-3dfall/src/spegel.rs`), 0,000 % av pixlarna mer än 16 från
  referensen.
- **Däckets hav** speglar skeppet, båten, kajen och staden; i sidans vy syns det mest till höger.

### Skugga långt bort

- **Bilaga L.24 och L.25** står i `SPEC.md`: `dl_far` (import 75) och opkoden `FAR` (0x21, 21 byte):
  en andra skuggkarta med egen mitt, radie och räckvidd, som ger skuggan där den första inte når.
  Det är två kaskader, valda av sidan, i stället för de automatiska som glappet ovan nämnde; de
  frysta reglerna för den första kartan (SPEC-D.7.5) står kvar. Hotanalysen är
  `docs/reviews/hotanalys-skugga-langt-bort.md`. vy-shells GL-test har två fall
  (`crates/vy-3dfall/src/fjarran.rs`), 0,000 % av pixlarna mer än 16 från referensen.
- **Däckets hus** kastar nu skugga, ur den andra kartan; den första är kvar kring däcket.

### Instanser i ett anrop

- **Grafikkortet ritar en `MANY`:s instanser i ett anrop** i varje pass (skuggkartorna, förpasset,
  spegelbilden och bilden), med varje instans matris, normalmatris och ton ur en buffert. Reglerna
  är desamma (SPEC-L.17.1); det är klientens sätt att rita dem.

### Genomsken

- **Bilaga L.26 och L.27** står i `SPEC.md`: `dl_sheer` (import 76) och opkoden `SHEER` (0x22, 7
  byte): solen lyser genom en bilds ytor bakifrån, i ytans egen färg och mer ju rakare den står
  mot solen, och det som skuggar baksidan håller ljuset borta. Den gör tyg, blad och papper
  tunna i motljus. Hotanalysen är `docs/reviews/hotanalys-genomsken.md`. vy-shells GL-test har två
  fall (`crates/vy-3dfall/src/genomsken.rs`), 0,001 % av pixlarna mer än 16 från referensen.
- **Däckets segel** står mellan ögat och solen och lyser varmt där den kommer igenom.

### Vind

- **Bilaga L.28 och L.29** står i `SPEC.md`: `dl_wind` (import 77) och opkoden `WIND` (0x23, 15
  byte): vinden flyttar hörnen hos det som har en bild, mer ju högre över sin fot de står, i vågor
  som går över världen i vindens riktning. Sidan ger styrkan längs x och z och var i svängningen
  vinden är, och klienten flyttar hörnen likadant i bilden, förpasset, skuggkartorna och
  spegelbilden. Gräs, strån, löv och buskar rör sig; det som böjs av ett skelett (`BEND`) gör det
  inte. Hotanalysen är `docs/reviews/hotanalys-vind.md`. vy-shells GL-test har två fall
  (`crates/vy-3dfall/src/vind.rs`), 0,011 % av pixlarna mer än 16 från referensen.

### Molnskugga

- **Bilaga L.30 och L.31** står i `SPEC.md`: `dl_clouds` (import 78) och opkoden `CLOUDS` (0x24, 19
  byte): en bild läggs över solens ljus, ställd längs solen på marken, så att det som tar emot
  skugga får mindre sol där bilden är mörk. Sidan flyttar bilden för att låta molnen driva, eller
  lägger ett lövverks fläckar under träden. Hotanalysen är `docs/reviews/hotanalys-molnskugga.md`.
  vy-shells GL-test har tre fall (`crates/vy-3dfall/src/moln.rs`), 0,000 % av pixlarna mer än 16
  från referensen.

Glappen i tabellen ovan är stängda utom komprimerade texturer, som väntar. Skuggor långt bort fick
en andra karta som sidan väljer i stället för kaskader som klienten väljer.
