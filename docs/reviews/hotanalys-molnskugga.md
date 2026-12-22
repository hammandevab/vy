# Hotanalys: molnskugga i 3D-lagret (ABI 1.9, `dl_clouds`)

Bilaga L.30 och L.31. En ny import, `dl_clouds` (nr 78), och en ny opkod, `CLOUDS` (0x24).

## Vad

En sida lägger en av sina bilder över solens ljus: bilden ställs längs solen på marken, utdragen
`scale` och flyttad `x` och `z`, och det som tar emot skugga får mindre sol där bilden är mörk,
`strength` som mest. Molnskuggor som driver över en äng, eller prickigt ljus under ett lövverk.
Importen tar bildens nummer och fyra tal och läser inget minne; opkoden bär numret och talen
(19 byte) och pekar inte på något utanför sig själv.

## Vem kan missbruka

- **En sida som vill göra klienten långsam.** Bilden läses en gång till per punkt som tar emot
  skugga. Det är en `CLOUDS` i en lista.
- **En sida som vill få klienten att krascha eller läsa fel minne.** Talen kan vara `NaN`,
  oändliga, negativa eller stora; bildens nummer kan vara 0, för stort, inte finnas eller vara en
  bild av fel storlek.
- **En sida som vill göra något klienten inte ska kunna.** Bildens nummer prövas mot paketets
  resurser, och importen tar ingen adress.
- **En sida som vill dölja vad den ritar.** Bilden gör bara solens ljus svagare i lagret; 2D-delen
  ritas ovanpå som förut.

## Hur begränsas det

- **Kostnaden räknas före arbetet.** En `CLOUDS` kostar 64 enheter (SPEC-9.3.3), högst en i en
  lista, och läsningen är konstant arbete per pixel.
- **Varje tal och nummer prövas** av `dl_clouds` innan något läggs i listan (SPEC-L.30.2): `scale`
  i 2^-20–2^20, `x` och `z` i 0–1 och `strength` i 0–1, och bilden avkodas som för `dl_image`
  och måste vara kvadratisk med en sida som är en tvåpotens på högst 1024; den som ritar prövar
  allt igen (SPEC-L.30.4).
- **Läsningen** sker upprepad i bilden, så att ingen punkt hamnar utanför den, och solens höjd
  räknas som minst 1/16, så att ingen division går mot noll (SPEC-L.31.1).
- **Inget tillstånd** mellan bilderna och ingen klocka: sidan flyttar molnen, och samma lista ger
  samma bild (princip 5).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Ordningen av vägranden och varje gräns | `spec_l_30_2_*` i vy-runtime |
| Var `CLOUDS` står, högst en | `spec_l_30_1_*` i vy-dl och vy-runtime |
| Opkoden på tråden, 19 byte | `spec_l_30_3_*` i vy-dl |
| Den som ritar litar inte på listan | `spec_l_30_4_*` i vy-render |
| Kostnaden | `spec_l_30_5_*` i vy-render |
| Solen svagare där bilden är mörk, också utan skuggkarta | `spec_l_31_*` i vy-render, och GL-vägen mot referensen i vy-shell |

GL-vägens fall står i `crates/vy-3dfall/src/moln.rs`: ett golv och en vägg med en låda och ett klot under
moln och en sol från sidan, i vanligt ljus; i linjärt ljus med mjuka skuggor; och utan något som
kastar skugga, så att molnen står ensamma. Uppmätt med Mesa llvmpipe: 0,000 % av pixlarna mer än
16 ifrån referensen i alla tre, den största skillnaden 22.
