# Hotanalys: material i 3D-lagret (ABI 1.9, `dl_matter`)

Bilaga L.18 och L.19. En ny import, `dl_matter` (nr 72), och en ny opkod, `MATTER` (0x1E).

## Vad

En sida ger en av sina bilder en karta, en andra bild i paketet: dess röda kanal säger var ytan
glänser, dess gröna var den är av metall och dess blå var den lyser av sig själv, med en styrka
`glow`. Opkoden bär två bilders
nummer och ett tal (9 byte) och pekar inte på något minne utanför sig själv.

## Vem kan missbruka

- **En sida som vill göra klienten långsam.** Kartan är en bild till som läses per pixel, och sidan
  kan lägga 64 `MATTER`. Kartan avkodas som andra bilder i paketet, med deras gränser.
- **En sida som vill få klienten att krascha eller läsa fel minne.** `glow` kan vara `NaN`,
  oändlig eller negativ; bildernas nummer kan vara 0, för stora eller inte finnas; kartan kan ha
  en sida som inte är en 2-potens.
- **En sida som vill göra något klienten inte ska kunna.** Bildernas nummer prövas mot paketets
  resurser, och opkoden bär ingen adress.
- **En sida som vill dölja vad den ritar.** Det som lyser lyser i lagret; 2D-delen ritas ovanpå som
  förut.

## Hur begränsas det

- **Kostnaden räknas före arbetet.** Varje `MATTER` kostar 64 enheter (SPEC-9.3.3), högst 64 i en
  lista, och läsningen av kartan är konstant arbete per pixel.
- **Varje tal och nummer prövas** av `dl_matter` innan något läggs i listan (SPEC-L.18.2), och den
  som ritar prövar dem igen (SPEC-L.18.4). Kartan avkodas som en bild av `dl_image` (SPEC-6.5.1),
  utanför bildens budget, och måste vara kvadratisk med en sida som är en 2-potens högst 1024.
- **En lista** får ha högst en `MATTER` per bild och bara efter en `LOOK` (SPEC-L.18.1).
- **Inget tillstånd** mellan bilderna och ingen klocka: samma lista ger samma bild (princip 5).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Ordningen av vägranden och varje gräns | `spec_l_18_2_*` i vy-runtime |
| Var `MATTER` står, högst en per bild, efter `LOOK` | `spec_l_18_1_*` i vy-dl och vy-runtime |
| Opkoden på tråden, 9 byte | `spec_l_18_3_*` i vy-dl |
| Den som ritar litar inte på listan | `spec_l_18_4_*` i vy-render |
| Kostnaden | `spec_l_18_5_*` i vy-render |
| Glansen, metallen och skenet ur kartan | `spec_l_19_*` i vy-render, och GL-vägen mot referensen i vy-shell |

GL-vägens fall står i `crates/vy-shell/tests/gl/material.rs`: en låda och ett klot med en bild vars
karta lyser utan att glänsa, en vars karta glänser och lyser lite, och en av metall som glänser.
Uppmätt med Mesa llvmpipe: 0,000 % av pixlarna mer än 16 fel i de två första och 0,001 % i det
tredje.
