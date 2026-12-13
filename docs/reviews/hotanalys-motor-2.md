# Hotanalys: skugga i vrår, mjuka skuggor, skarpa bilder, solstrålar, bildens färg och relief (ABI 1.6)

Byggagenten skrev den före koden, som CLAUDE.md kräver för en ny ABI-import. Den täcker tre
importer, `dl_shade`, `dl_grade` och `dl_relief`, och tre opkoder, `SHADE` (0x0F, 15 byte),
`GRADE` (0x10, 21 byte) och `RELIEF` (0x11, 7 byte). Normativ text finns i `SPEC.md` bilaga I.
Lagret de lägger till är 3D-lagret i bilaga D i linjärt ljus (bilaga H), och deras hotanalyser
(`hotanalys-3d-lager.md`, `hotanalys-ljus-och-glas.md`) gäller fortfarande för allt som inte står
här.

Ägaren bad om det den 12 december: en grafikmotor som är minst dubbelt så snygg som den i 1.5.

## Vad

Tre nya saker i 3D-lagret, som sidan lägger i sin lista efter sin `LOOK` och sina `LIGHT` och före
sina `GLASS`. Alla tre kräver en `LOOK`.

- **`dl_shade`** säger hur ljuset faller:
  - *skugga i vrår* (`ao_radius`, `ao_strength`): klienten ritar listans upplysta `MESH` en gång
    till, bara djup och normal i varje pixels mitt (förpasset), och mörkar himlens ljus där
    andra ytor står nära: i hörn, under en låda, där en vägg möter marken;
  - *mjuka skuggor* (`soft`, 0–4): solens skugga läses ur fler texlar med fallande vikt;
  - *skarpa bilder* (`sharp`, 1–16): en bild som ses i flack vinkel, som marken framför ögat,
    läses i upp till 16 punkter längs det håll den dras ut, i stället för suddigare;
  - *solstrålar* (`shafts`, 0–4): ljus från solens punkt i fönstret, skymt av det som står i
    vägen.
- **`dl_grade`** säger hur bilden färdigställs efter tonkurvan: mättnad, kontrast, värme, mörkare
  hörn och skärpa mot de fyra pixlarna intill.
- **`dl_relief`** säger att en bild i paketet har en höjd i sin alfa, och hur djup den är i meter:
  varje upplyst `MESH` med den bilden ritas med normaler som följer höjden, så att fogar,
  sprickor och ådring fångar och skuggar ljuset.

Ingen ny capability, inget nät, ingen lagring, inga nya resurser. Det enda sidan får tillbaka är
statuskoder, som för `dl_look`.

## Vem kan missbruka

1. **En sida som vill få klienten att läsa fel minne.** Byten utanför modulens minne, en bild som
   inte finns, en bild med en sida som inte är en 2-potens.
2. **En övertagen flikprocess.** Den kan skriva vilka byte som helst i en `SHADE`, `GRADE` eller
   `RELIEF` som går till huvudprocessen, i vilken ordning som helst, förbi kontrollerna i
   importerna (SPEC-9.1.2).
3. **En sida som vill få klienten att arbeta för mycket.**
   - förpasset, som ritar alla upplysta `MESH` en gång till;
   - skuggan i vrår (16 punkter per pixel), utjämningen (16 grannar) och strålarna (32 punkter per
     pixel), som är ett fast arbete per pixel i fönstret;
   - skarpa bilder, upp till 16 läsningar av bilden per pixel och yta i stället för en;
   - mjuka skuggor, upp till 81 texlar per pixel i stället för 9;
   - relief, fyra läsningar till per storlek av bilden.
4. **En sida som vill krascha grafikkortets drivrutin.** NaN och oändligheter i radier, djup och
   färger; division med noll när reliefens ytriktningar saknas; en flyttalsbild som drivrutinen
   inte kan rita i.
5. **Olika bild i olika klienter.** Skuggan i vrår jämför djup, och strålarna och skuggan läser
   bilder: grafikkortet och mjukvaran räknar inte på samma sätt.
6. **En sida som vill se något den inte ska.** Läsa tillbaka djup eller pixlar genom förpasset,
   eller räkna ut något om datorn ur hur lång tid passen tar.
7. **En sida som ljuger om sin version.** En modul som säger 1.5 och importerar `dl_shade`.

## Hur begränsas det

1. **Allt prövas innan det används** (SPEC-I.2.2–I.2.4). Varje tal ska ligga i sitt intervall,
   vilket inget NaN och ingen oändlighet gör: radien 2^-20–16 meter, styrkan 0–1, `soft` 0–4,
   `sharp` 1–16, strålarna 0–4, mättnad 0–2, kontrast 0,5–2, värme −1–1, hörnen 0–1, skärpan 0–1, reliefens
   djup 2^-20–1 meter. `dl_relief` prövar bilden som `dl_glass` och tar högst en `RELIEF` per bild
   och högst 64 per lista. Ett fel lägger ingenting.
2. **Huvudprocessen litar inte på fliken** (SPEC-I.2.6). Den ritar inget lager när de nya opkoderna
   står i fel ordning, är fler än tillåtet eller har ett värde utanför reglerna. En `RELIEF` vars
   bild saknas gäller inte, och bildens ytor ritas utan relief. Avkodningen av listan prövar varje
   fält.
3. **Arbetet har ett tak** (SPEC-I.2.7, SPEC-9.3.3).
   - Förpasset ritar bara de `MESH` som ritas, och varje polygon av dem kostar en sextondel av sin
     ruta till i budgeten; det som inte ryms ritas inte och redovisas som `KIND_BUDGET`, som förut.
     På ett grafikkort skriver förpasset bara djup och en normal, utan ljus och bilder.
   - Skuggan i vrår, utjämningen och strålarna är var för sig ett fast antal läsningar per pixel i
     fönstret, oberoende av listan, och `SHADE` kostar en enhet per pixel i fönstret.
   - Skarpa bilder och mjuka skuggor gör varje pixel som redan är betald dyrare, högst 16 läsningar
     av bilden och 81 texlar. På ett grafikkort är det mest läsningar ur cachen; budgeten följer
     inte tiden i fönstret ändå (SPEC-11.3.4, granskning 0080, fynd 3), och det som blir långsamt
     är sidans egen frame. Det dyraste en lista kan göra är fortfarande att fylla budgeten med
     `MESH` över hela fönstret, som i 1.5, men med `soft` 4, `sharp` 16 och relief på varje yta tar
     referensen omkring 2,5 gånger så lång tid för samma budget, och skuggan i vrår och strålarna
     mer per enhet än resten (granskning 0084, fynd 3). Klientens mått (SPEC-9.3.3, utanför den
     frysta bilagan) ska följa det arbetet bättre; det är öppet (`docs/notes/motor-2.md`).
   - Ett fönster som ritar i mjukvara ritar inget lager med `LOOK` (SPEC-11.3.4), och alla tre
     kräver en `LOOK`: ingenting av det nya ritas på processorn i ett fönster. Headless och
     konformanssviten ritar det, utan klocka.
4. **Inga oändligheter når bilden.** Alla tal är begränsade (punkt 1). Skuggan i vrår ligger
   mellan 0 och 1, och utjämningen räknar alltid pixeln själv, så den delar aldrig med noll.
   Reliefens ytriktningar är 0 när de inte finns (`δ = 0`), och en normal med längden 0 förblir 0.
   Strålarna är högst `exposure · 4 · sun` och läggs till före glöden, som redan läser det som gått
   förbi ett halvt flyttal som det största det rymmer (SPEC-H.3.3). Bildens färg kläms till 0–1
   innan den blir 8 bitar. Förpassets djup och normaler ligger i 32-bitars flyttal på kortet.
5. **Ett mått på skillnaden.** Referensen är reglerna i I.3, skrivna i reella tal (SPEC-D.7.7), och
   grafikkortet får skilja sig lika mycket som för resten av lagret (SPEC-11.3.3). Skuggan i vrår
   är 16 jämförelser i fasta punkter, så en jämförelse som faller olika ändrar en pixel med högst
   en sextondel av styrkan innan utjämningen, och mindre efter. Skarpa bilder och reliefen är
   definierade med derivatorna i pixelns mitt; grafikkortet tar dem ur skillnader mellan grannar,
   som det redan gör för bildens storlek.
6. **Sidan får ingenting tillbaka.** Förpasset, skuggan i vrår och strålarna finns bara i
   klientens bild, som sidan aldrig kan läsa. Avgiften räknas i enheter av rutor och pixlar, inte
   med en klocka (SPEC-2.1.5).
7. **Versionen.** Importerna finns från 1.6, och en modul som säger en lägre version och importerar
   dem nekas (SPEC-4.3.4).

## Test som bevisar begränsningen

- Importernas prövning, ordningen och opkodernas byte: `spec_i_2_*` i `vy-runtime` och `vy-dl`.
- Att den som ritar inte litar på listan: `spec_i_2_6_the_drawer_trusts_no_list` i `vy-render`, och
  prövningen av värdena i `vy-dl` (`spec_i_2_2_shade_grade_and_relief_values_are_checked`).
- Budgeten: `spec_9_3_3_*` och `spec_i_2_7_*` i `vy-render`.
- Reglerna för hur det ritas: `spec_i_3_*` i `vy-render`, och grafikkortets väg mot referensen i
  `vy-shell/tests/gl.rs`.
- Versionen: `spec_i_1_1_*` och `check-abi` i `vy-cli`.
