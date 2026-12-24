# Hotanalys: 3D-lagret (ABI 1.1)

Byggagenten skrev den före koden, som CLAUDE.md kräver för en ny ABI-import. Den täcker fyra
importer, `m3_model`, `m3_drop`, `dl_scene` och `dl_mesh`, och två opkoder, `SCENE` (0x0A, 173 byte)
och `MESH` (0x0B, 72 byte). Normativ text finns i `SPEC.md` bilaga D.4–D.7. Förslaget och facit
finns i `docs/3d-lager/README.md`.

Testerna som nämns här är backloggen. Ett test som ännu inte kan köras är ignorerat med ett skäl,
och den här sidan säger vilket test som ska bevisa varje begränsning. Granskning 0034 rättade
testnamnen och påståendet om arbetets tak (punkt 3), och taket finns sedan granskning 0035.

## Vad

En sida laddar upp modeller ur sitt eget minne. Varje frame ritar den dem med en kamera, en sol,
dimma och en skuggkarta, under sidans vanliga ritning. Klienten ritar med fasta regler (SPEC-D.7).
Sidan kan inte skicka egna grafikprogram, läsa pixlar eller välja något grafikkortet kan utöver
reglerna.

- **`m3_model`** kopierar upp till 8 + 36 · 65 536 + 2 · 3 000 000 byte (8,4 MB) ur modulens minne,
  prövar dem och ger ett id. Huvudprocessen får samma byte en gång.
- **`m3_drop`** släpper ett id.
- **`dl_scene` och `dl_mesh`** läser 172 respektive 72 byte och lägger en opkod i listan.

Ingen ny capability, inget nät, ingen lagring. Bilderna i materialen är paketets egna, som för
`dl_image`. Det enda sidan får tillbaka är statuskoder och modellernas id.

## Vem kan missbruka

1. **En sida som vill få klienten att läsa fel minne.** Ett index utanför modellens hörn, en
   modell vars `len` inte stämmer med `n` och `k`, eller ett id som inte finns.
2. **En övertagen flikprocess.** Den kan skriva vilka byte som helst i en `SCENE`, en `MESH` eller
   en modell som går till huvudprocessen, förbi kontrollerna i importerna (SPEC-9.1.2).
3. **En sida som vill få klienten att arbeta eller minnas för mycket.**
   - många eller stora modeller;
   - många `MESH` per frame;
   - modeller som aldrig släpps;
   - enorma eller oändliga koordinater;
   - matriser som gör trianglar stora som himlen;
   - en skuggkarta och fyra prover per pixel i ett stort fönster.
4. **En sida som vill krascha grafikkortets drivrutin.** NaN och oändligheter i hörn och matriser,
   degenererade trianglar, eller ett djup som ligger utanför det kortet räknar med.
5. **Olika bild i olika klienter.** Grafikkort räknar flyttal på olika sätt och väljer olika
   storlekar av en bild. Ett mått på tillåten skillnad behövs, annars betyder guldbilderna inget.
6. **En sida som vill se något den inte ska.** Läsa andra flikars modeller, eller räkna ut något
   om datorn ur hur lång tid lagret tar.
7. **En sida som ljuger om sin version.** En modul som säger 1.0 och importerar `m3_model`.

## Hur begränsas det

1. **Allt prövas innan det används.** `m3_model` prövar `len` mot `n` och `k` och varje index mot
   `n`. Varje läge, normal och bildkoordinat ska vara ett ändligt tal med belopp högst 2^20
   (SPEC-D.5.1). `dl_mesh` prövar att id:t är levande och att bilden finns och har rätt form
   (SPEC-D.5.4). Ett fel kopierar och lägger ingenting.
2. **Huvudprocessen litar inte på fliken** (SPEC-D.6.3).
   - Den prövar varje modell den får som `m3_model` gör.
   - Den ritar inte ett lager vars `SCENE` och `MESH` står fel, är för många eller har ett värde
     utanför reglerna.
   - Den ritar inte en `MESH` vars modell eller bild saknas eller har fel form.
   - Avkodningen av listan prövar varje fält.
3. **Gränser per frame och per instans** (SPEC-D.4.3–D.4.5).
   - Per frame: högst 4 096 `MESH`, 1 000 000 trianglar och 1 000 000 hörn.
   - Per instans: högst 4 096 levande modeller och 64 MiB modeller.
   - Byten kostar bränsle, och varje triangel 8. En frame med en miljon trianglar kostar alltså
     8 miljoner, hela budgeten (SPEC-5.3.3).
   - Skuggkartan är alltid 2048 × 2048, och proverna är fyra per pixel i fönstret.
   - **Arbetet att rita har ett tak i pixlar (SPEC-D.4.1).** Avgiften räknar trianglar, men arbetet
     är trianglar gånger pixlar: utan tak tog en miljon trianglar över hela fönstret timmar i
     referensen (granskning 0034, fynd 2).
     - Lagret räknas mot rasteriseringens budget i SPEC-5.3.3, före listans övriga opkoder.
     - Varje triangel kostar en enhet per pixel i rutan kring sin klippta polygon i fönstret, och
       per texel i sin ruta i skuggkartan när den kastar skugga.
     - **Vad taket håller (granskning 0035, fynd 2).** Det gör arbetet ändligt, men inte litet. En
       enhet i 2D är ungefär 0,77 ns i referensen; en enhet i lagret är 18–228 ns, eftersom varje
       pixel i rutan prövas mot fyra prover och kan ljussättas, läsa bild och skuggkarta. En lista
       strax under budgeten tar därför upp till 15 s per bild i referensen.
     - **Med `LOOK` är taket åtta gånger högre (granskning 0153, fynd 1).** Där kostar en polygon en
       åttondel av sin ruta, för ett riktigt spel med många små trianglar använder redan upp till
       78 % av budgeten så. En lista strax under budgeten kan då täcka fönstret omkring 500 gånger.
       Det är **inte mätt** på ett grafikkort: för innehållet i exempelsidorna är det några
       millisekunder, men en elak lista kan ta sekunder på ett inbyggt kort. Innan bilaga L fryses
       ska klienten därför mäta vad lagret tar på kortet och lämna det oritat när det tar för lång
       tid; det ignorerade testet `spec_11_3_4_a_layer_too_slow_for_the_card_is_left_out` står för det.
     - **Ett fönster utan grafikkort ritar bara lätt 3D (SPEC-11.3.4, förut SPEC-D.7.8; ägarens beslut).** Där ritas
       lagret bara när det debiteras högst lika många enheter som fönstret har pixlar: 20–230 ms
       för en bild i 1280 × 800. Ett tyngre lager lämnas bort: ytan får `clear`, 2D-delen ritas, och
       adressfältet säger att sidan behöver ett grafikkort. En sida kan alltså inte frysa
       fönstret med 3D. Den kan bara göra sin egen värld osynlig.
     - **Hörnen räknas (granskning 0035, fynd 1).** En modell kan ha 65 536 hörn och en
       triangel; 4 096 sådana var 268 miljoner hörn att flytta för nästan ingen budget, 5,6 s per
       bild i referensen. Nu har en lista högst 1 000 000 hörn (SPEC-D.4.3; facit har 507 153), och
       en `dl_mesh` som skulle gå över ger `E_DL_FULL`.
     - Arbete och minne som inte räknas i budgeten:
       - Bildens mindre storlekar görs en gång och sparas med bilden. De är en fjärdedel av
         bildens byte och räknas inte mot cachens gräns, så en flik har högst 1,25 gånger
         `MAX_IMAGE_CACHE_BYTES` i bilder.
       - Buffertarna för fyra prover per pixel sparas mellan bilderna upp till 1920 × 1200
         (64 MB). Ett större fönster får nya varje bild, 87 ms i 4K, och släpper dem efteråt.
       - På grafikkortet åldras modellerna, bilderna och multisamplingen med varje bild fönstret
         ritar, med lager eller utan. En sida som inte längre visas släpps efter 600 bilder, och
         multisamplingen vid första bilden utan lager (granskning 0037, fynd 2).
     - Den första `MESH` som inte ryms ritas inte, inte heller något efter den, och överskridandet
       levereras som `KIND_BUDGET`.
     - Räkningen själv är linjär i hörnen och trianglarna, som båda har tak (fliken har redan
       betalat 8 bränsle per triangel för den). Huvudprocessen gör den varje bild: varje hörn
       placeras en gång, och modellerna räknas på flera trådar. En bild ur Hopp 3D tar 7–12 ms
       på två kärnor.
     - En lista utan `MESH` som ritas allokerar bara duken, och skuggkartan görs bara när något
       både kastar och tar emot skugga.
   - Trianglar klipps mot `near` och `far` innan de projiceras (SPEC-D.7.1), så ingen punkt delas
     med noll eller hamnar oändligt långt bort.
4. **Inget som inte är ändligt når grafikkortet.** Varje tal i en modell, en `SCENE` och en `MESH` är
   ändligt med belopp högst 2^20 (SPEC-D.5.1, D.6.1, D.5.4).
   - `shadow_r` och `shadow_reach` är dessutom minst 2^-20 (SPEC-D.6.1). Ett subnormalt värde var
     giltigt och gav ±∞ i solens matris, som gick till grafikkortet, och NaN i debiteringen
     (granskning 0037, fynd 5 och 6).
   - `near` är också minst 2^-20 (SPEC-D.6.1, sedan den 4 december 2026). Fönstrets x och y delas
     med ett djup som kan vara `near`, och med `near` = 1e-38 hamnade ett hörn oändligt långt bort
     (granskningen före frysningen; det som stod här förut, att `near` bara multipliceras, var
     fel). Med golvet ligger varje hörn under 2^108 i fönstret, och ett `f32` rymmer 2^127.
     `focal` multipliceras bara.
   - Grafikprogrammen är klientens egna och fasta.
   - Djupet ligger mellan `near` och `far`.
   - Färger kläms till 0–1 (SPEC-D.7.6).
   - En degenererad triangel täcker inga prover.
5. **Referensen och ett mått** (SPEC-D.7.7 och SPEC-11.3.3). Mjukvaran i `vy-render` ritar exakt efter reglerna,
   och guldbilderna kommer därifrån. Ett grafikkort får skilja högst 0,5 % av pixlarna med mer än
   16 av 255. Måttet är facits: ägarens RTX 2080 Ti låg på 0,001 %.
6. **Inget går tillbaka till sidan.**
   - Id:n gäller bara i instansen.
   - Huvudprocessen håller varje fliks modeller för sig.
   - Sidan får ingen tid för ritningen, och inga pixlar.
   - Avgiften räknas per byte och triangel, inte med en klocka (SPEC-2.1.5).
7. **Versionen.** Importerna finns från 1.1, och en modul som säger 1.0 och importerar dem nekas
   (SPEC-4.3.4).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| 1 | `spec_d_5_1_m3_model_gives_ids_and_refuses_what_is_not_a_model` och `spec_d_5_4_dl_mesh_refuses_a_bad_model_or_image` (vy-runtime), `spec_d_5_1_m3_model_refuses_what_is_not_a_model` (vy-render) |
| 2 | `spec_d_6_3_the_drawer_trusts_no_list` (vy-render) och `a_forged_model_is_refused_by_the_main_process` (vy-shell, ignorerat tills huvudprocessen får modeller i steg 8) |
| 3 | `spec_d_4_3_a_list_holds_at_most_4096_meshes_and_a_million_triangles` (vy-dl), `spec_d_4_4_an_instance_holds_at_most_4096_models_and_64_mib` (vy-render) och `spec_d_4_5_models_bytes_and_triangles_are_charged` (vy-runtime); för arbetets tak `spec_d_4_1_the_layer_is_charged_by_its_boxes`, `spec_d_4_1_what_does_not_fit_is_cut_and_reported` och `spec_d_4_1_a_million_triangles_over_the_window_draw_nothing` (vy-render) |
| 4 | `spec_d_6_1_scene_values_are_checked` och `spec_d_5_4_mesh_values_are_checked` (vy-dl), `spec_d_7_1_triangles_are_clipped_before_they_are_projected` (vy-render) |
| 5 | `the_3d_layer_draws_the_facit` (vy-cli, ignorerat tills Hopp 3D har sina konformansfall) och referensens jämförelse med facit i `.github/workflows/koncept3d.yml` |
| 6 | `spec_d_5_2_a_dropped_id_never_comes_back` (vy-runtime och vy-render) |
| 7 | `spec_4_3_4_*` gäller också de nya importerna, genom `vy_abi::import_since` |
