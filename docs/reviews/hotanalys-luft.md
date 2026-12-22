# Hotanalys: luft i 3D-lagret (ABI 1.9, `dl_air`)

Bilaga L.12 och L.13. En ny import, `dl_air` (nr 69), och en ny opkod, `AIR` (0x1B).

## Vad

En sida ber klienten låta dimman och diset mot solen tunnas ut med höjden: tätt under en höjd
`base` och tunnare för varje `falloff` uppåt. Opkoden bär två tal (9 byte) och pekar inte på någon
resurs, modell eller minne utanför sig själv.

## Vem kan missbruka

- **En sida som vill göra klienten långsam.** Termen är en exponentialfunktion per punkt som har
  dimma, konstant arbete.
- **En sida som vill få klienten att krascha eller läsa fel minne.** Talen kan vara orimliga:
  `NaN`, oändliga, `falloff` 0 (division) eller negativ.
- **En sida som vill göra något klienten inte ska kunna.** Opkoden bär ingen adress eller resurs.
- **En sida som vill dölja vad den ritar.** Dimman tar bara lagrets egna ytor mot dimmans färg,
  som den redan gör; 2D-delen ritas ovanpå som förut.

## Hur begränsas det

- **Kostnaden räknas före arbetet.** `AIR` kostar 64 enheter (SPEC-9.3.3), högst en i en lista.
- **Varje tal prövas** av `dl_air` innan något läggs i listan (SPEC-L.12.2), och den som ritar
  prövar dem igen (SPEC-L.12.4): ett lager med en felaktig `AIR` ritas inte alls. `falloff` är
  minst 0,001, så ingen division med 0, och faktorn ligger alltid i 0–1.
- **En lista** får ha högst en `AIR`, och bara efter en `LOOK` (SPEC-L.12.1).
- **Inget tillstånd** mellan bilderna och ingen klocka: samma lista ger samma bild (princip 5).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Ordningen av vägranden och varje tals gräns | `spec_l_12_2_*` i vy-runtime |
| Var `AIR` står, högst en, efter `LOOK` | `spec_l_12_1_*` i vy-dl och vy-runtime |
| Opkoden på tråden, 9 byte | `spec_l_12_3_*` i vy-dl |
| Den som ritar litar inte på listan | `spec_l_12_4_*` i vy-render |
| Kostnaden | `spec_l_12_5_*` i vy-render |
| Dimman tunnas ut med höjden | `spec_l_13_*` i vy-render, och GL-vägen mot referensen i vy-shell |

GL-vägens fall står i `crates/vy-shell/tests/gl/luft.rs`: dimma lågt på golvet och tunn över
lådan, och diset mot solen tunnare med höjden. Uppmätt med Mesa llvmpipe: 0,000 % av pixlarna
mer än 16 fel i båda, det värsta 10 av 255.
