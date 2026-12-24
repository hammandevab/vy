# Hotanalys: vind i 3D-lagret (ABI 1.9, `dl_wind`)

Bilaga L.28 och L.29. En ny import, `dl_wind` (nr 77), och en ny opkod, `WIND` (0x23).

## Vad

En sida låter vinden flytta hörnen hos det som har en av dess bilder: gräs, löv, segel och flaggor
svänger, mer ju högre över sin fot hörnet står, i vågor som går över världen i vindens riktning.
Importen tar bildens nummer, vindens styrka längs x och z och var i svängningen den är (`phase`),
och läser inget minne; opkoden bär numret och de tre talen (15 byte) och pekar inte på något
utanför sig själv.

## Vem kan missbruka

- **En sida som vill göra klienten långsam.** Varje hörn hos det som har bilden flyttas i varje
  pass, och sidan kan lägga 64 `WIND`.
- **En sida som vill få klienten att krascha eller läsa fel minne.** Talen kan vara `NaN`,
  oändliga, negativa eller stora; bildens nummer kan vara 0, för stort eller inte finnas.
- **En sida som vill göra något klienten inte ska kunna.** Bildens nummer prövas mot paketets
  resurser, och importen tar ingen adress.
- **En sida som vill dölja vad den ritar.** Hörnen flyttas i lagret; 2D-delen ritas ovanpå som
  förut, och ett hörn flyttas högst sin höjd över foten, så att inget flyger iväg.
- **En sida som vill köra över budgeten.** Ett hörn flyttas upp till sin egen höjd över
  foten, och den får vara stor: en sida kan ställa sina trianglar utanför fönstret och låta vinden
  blåsa in dem över hela bilden. Därför räknas rutorna kring hörnen där vinden har dem
  (SPEC-9.3.3). Det som flyttas utanför fönstret klipps som förut.

## Hur begränsas det

- **Kostnaden räknas före arbetet.** Varje `WIND` kostar 64 enheter (SPEC-9.3.3), högst 64 i en
  lista, och flytten är konstant arbete per hörn, som matrisen.
- **Varje tal och nummer prövas** av `dl_wind` innan något läggs i listan (SPEC-L.28.2): `x` och
  `z` i −1–1 och `phase` i 0–2π, så att sinus aldrig får ett stort tal; den som ritar prövar dem
  igen (SPEC-L.28.4).
- **En lista** får ha högst en `WIND` per bild (SPEC-L.28.1).
- **Inget tillstånd** mellan bilderna och ingen klocka: sidan ger svängningen, och samma lista ger
  samma bild (princip 5).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Ordningen av vägranden och varje gräns | `spec_l_28_2_*` i vy-runtime |
| Var `WIND` står, högst en per bild | `spec_l_28_1_*` i vy-dl och vy-runtime |
| Opkoden på tråden, 15 byte | `spec_l_28_3_*` i vy-dl |
| Den som ritar litar inte på listan | `spec_l_28_4_*` i vy-render |
| Kostnaden | `spec_l_28_5_*` i vy-render |
| Hörnen flyttade, och flytten överallt där de ritas | `spec_l_29_*` i vy-render, och GL-vägen mot referensen i vy-shell |

GL-vägens fall står i `crates/vy-3dfall/src/vind.rs`: en äng av grässtrån ritade som en `MANY` och ett
högt strå som en `MESH`, alla med samma bild, i en vind snett över bilden; och samma med mjuka
skuggor och skuggan i hörn, så att också förpasset flyttar hörnen. Uppmätt med Mesa llvmpipe:
0,011 % av pixlarna mer än 16 ifrån referensen i båda.
