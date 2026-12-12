# Hotanalys: ljus, glas och en bild i linjärt ljus (ABI 1.5)

Byggagenten skrev den före koden, som CLAUDE.md kräver för en ny ABI-import. Den täcker tre
importer, `dl_look`, `dl_light` och `dl_glass`, och tre opkoder, `LOOK` (0x0C, 17 byte), `LIGHT`
(0x0D, 29 byte) och `GLASS` (0x0E, 76 byte). Normativ text finns i `SPEC.md` bilaga H. Lagret de
lägger till är 3D-lagret i bilaga D, och dess hotanalys (`hotanalys-3d-lager.md`) gäller fortfarande
för allt som inte står här.

Ägaren bad om det den 11 december: äkta genomskinlighet, eld som lyser upp omgivningen och en motor
som är dubbelt så snygg.

## Vad

Tre nya saker i 3D-lagret, som sidan lägger i sin lista efter sin `SCENE` och sina `MESH`:

- **`dl_look`** säger att lagret ska ritas i linjärt ljus: bilder och hörnens färger räknas om från
  sRGB, glansiga ytor speglar himlen, dimman lyser mot solen, och bilden får en exponering, glöd
  kring det som är ljusare än en gräns, och en filmisk tonkurva innan den blir 8 bitar.
- **`dl_light`** lägger ett punktljus: en plats, en färg (0–64 per kanal) och en räckvidd. Högst
  16 per lista. Ett punktljus kastar ingen skugga.
- **`dl_glass`** ritar en modell genomskinlig eller adderande ovanpå det som redan är ritat, efter
  alla `MESH`: rök, eld, glas, en mynningsflamma. Den läser 76 byte som en `MESH` med en opacitet,
  och bildens alfa används.

Ingen ny capability, inget nät, ingen lagring, inga nya resurser. Det enda sidan får tillbaka är
statuskoder, som för `dl_mesh`.

## Vem kan missbruka

1. **En sida som vill få klienten att läsa fel minne.** Byten utanför modulens minne, ett id som
   inte är en levande modell, en bild som inte finns.
2. **En övertagen flikprocess.** Den kan skriva vilka byte som helst i en `LOOK`, `LIGHT` eller
   `GLASS` som går till huvudprocessen, i vilken ordning som helst, förbi kontrollerna i
   importerna (SPEC-9.1.2).
3. **En sida som vill få klienten att arbeta för mycket.**
   - många ljus, som vart och ett kostar arbete i varje pixel av varje `MESH`;
   - många lager glas över hela fönstret, som vart och ett ritas utan att något döljs bakom det;
   - glöden, som är ett fast arbete per pixel i fönstret, och tonkurvan;
   - enorma färger eller exponeringar som ger oändligheter eller NaN i bilden.
4. **En sida som vill krascha grafikkortets drivrutin.** NaN och oändligheter i ljus, färger och
   exponering; flyttalsbilder som drivrutinen inte klarar.
5. **Olika bild i olika klienter.** Glöden, tonkurvan och sRGB räknas olika på grafikkortet och i
   mjukvara.
6. **En sida som vill se något den inte ska.** Läsa tillbaka pixlar genom glaset, eller räkna ut
   något om datorn ur hur lång tid glöden tar.
7. **En sida som ljuger om sin version.** En modul som säger 1.4 och importerar `dl_glass`.

## Hur begränsas det

1. **Allt prövas innan det används** (SPEC-H.2.2–H.2.4). Varje tal ska vara ändligt och ligga i
   sitt intervall: exponeringen 2^-20–64, glöden 0–1, gränsen 0–64, disen 0–4, ljusets färg 0–64
   per kanal och räckvidden minst 2^-20, glasets färgton 0–64, glans och opacitet 0–1, och bara
   tre bitar i `flags`. `dl_glass` prövar modellen och bilden som `dl_mesh`. Ett fel lägger
   ingenting.
2. **Huvudprocessen litar inte på fliken** (SPEC-H.2.6). Den ritar inget lager när de nya
   opkoderna står i fel ordning, är fler än tillåtet eller har ett värde utanför reglerna, och
   ingen `GLASS` vars modell eller bild saknas. Avkodningen av listan prövar varje fält.
3. **Arbetet har ett tak** (SPEC-H.2.7, SPEC-9.3.3).
   - Högst 16 ljus per lista (SPEC-H.2.1). Varje pixel av en upplyst triangel som `k` ljus når
     kostar `(4 + k) / 4` enheter i budgeten, så att sexton ljus kostar fem gånger så mycket som
     inga där alla når. Referensen räknar bara de ljus som når triangeln, så måttet följer dess
     arbete; ett ljus som inte når något kostar bara sin opkod (granskning 0079, fynd 1).
     Grafikkortet räknar varje ljus i varje pixel, men det gör det på kortet, och i
     fönstret följer tiden inte budgeten ändå (SPEC-11.3.4, granskning 0080, fynd 3).
   - Glas räknas mot samma gräns som `MESH`: högst 4 096 tillsammans och en miljon trianglar och
     hörn tillsammans (SPEC-H.2.1), och varje glas kostar sina rutors pixlar som en `MESH`. Det
     som inte ryms ritas inte och redovisas som `KIND_BUDGET`.
   - Glöden görs på fem storlekar som var och en är en fjärdedel av den förra, så att den kostar
     mindre än en halv gång fönstrets pixlar till; `LOOK` kostar två enheter per pixel.
   - Ett fönster som ritar i mjukvara lämnar ett lager som kostar mer än fönstrets pixlar oritat,
     som förut (SPEC-11.3.4). Ett lager med `LOOK` kostar alltid mer, så i ett fönster behöver det
     ett grafikkort; utan ett fylls ytan med `clear` direkt, och inget av ljuset, glöden eller
     kurvan räknas för ett lager som inte ritas (granskning 0078, fynd 4).
4. **Inga oändligheter når bilden.** Alla tal är begränsade (punkt 1), och ljusets vikt är
   `max(0, 1 − (d / räckvidd)^4)^2 / (1 + d^2)`, som aldrig är större än 1 och aldrig delar med
   noll. Tonkurvan klämmer till 0–1 innan bilden blir 8 bitar. Ett prov i linjärt ljus kläms till
   0–65 504, det största 16-bitars flyttalet (SPEC-H.3.3), i referensen efter varje lager och på
   grafikkortet när färgen skrivs. Glas som läggs ovanpå kan ändå ta summan förbi det på kortet;
   därför läses bilden alltid så att en oändlighet eller ett NaN blir 65 504, och glödens storlekar
   ligger i 32-bitars flyttal, eftersom exponeringen kan ta dem förbi 65 504 (granskning 0078,
   fynd 3). Det enda som då kan skilja är ett helt ogenomskinligt glas över ett prov som redan gått
   förbi gränsen: kortet kan få NaN av `∞ · 0` och visar vitt där referensen visar glaset. Det
   drabbar bara sidans egen bild. Ett kort som inte kan rita i flyttal ritar lagret som ett
   fönster utan grafikkort (SPEC-11.3.4).
5. **Ett mått på skillnaden.** Referensen är reglerna i H.3, skrivna i reella tal (SPEC-D.7.7), och
   grafikkortet får skilja sig lika mycket som för resten av lagret (SPEC-11.3.3). Glöden är
   definierad som en fast pyramid av storlekar och ett fast filter, inte som ett filter med en
   radie som kortet väljer.
6. **Sidan får ingenting tillbaka.** Glaset blandas i klientens bild, som sidan aldrig kan läsa.
   Avgiften räknas i enheter av rutor och pixlar, inte med en klocka (SPEC-2.1.5), så tiden glöden
   tar syns inte för sidan.
7. **Versionen.** Importerna finns från 1.5, och en modul som säger en lägre version och importerar
   dem nekas (SPEC-4.3.4).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| 1 | `spec_h_2_2_dl_look_refuses_what_is_out_of_range`, `spec_h_2_3_dl_light_refuses_what_is_out_of_range` och `spec_h_2_4_dl_glass_refuses_a_bad_model_image_or_value` (vy-runtime) |
| 2 | `spec_h_2_6_the_drawer_trusts_no_list` (vy-render) och `spec_h_2_5_look_light_and_glass_values_are_checked` (vy-dl) |
| 3 | `spec_h_2_1_at_most_sixteen_lights_and_glass_counts_as_mesh` (vy-dl), `spec_h_2_7_glass_is_charged_and_cut_like_mesh` och `spec_9_3_3_lights_raise_what_a_lit_pixel_costs` (vy-render) |
| 3 (fönstret) | `spec_11_3_4_a_layer_with_a_look_needs_a_gpu_in_a_window` (vy-render) |
| 4 | `spec_h_3_1_a_light_s_weight_is_at_most_one`, `spec_h_3_5_the_curve_ends_in_eight_bits` och `spec_h_3_3_a_sample_holds_at_most_a_half_float` (vy-render), och fallet "past a half float" i `spec_11_3_3_the_gpu_draws_light_and_glass_within_the_tolerance` (vy-shell, med grafikkort) |
| 5 | `spec_11_3_3_the_gpu_draws_light_and_glass_within_the_tolerance` (vy-shell, med grafikkort) och Arenas konformansfall, som ritar med ABI 1.5 från Arena 16 |
| 6 | Inget nytt: sidan får bara statuskoder, som `spec_h_2_4_*` visar |
| 7 | `spec_4_3_4_*` gäller också de nya importerna, genom `vy_abi::import_since` |
