# Hotanalys: ritstilen i 3D-lagret (ABI 1.9, `dl_toon`)

Bilaga L.6 och L.7. En ny import, `dl_toon` (nr 66), och en ny opkod, `TOON` (0x18).

## Vad

En sida ber klienten rita 3D-lagret tecknat: solens och lampornas ljus i 1–4 toner, en färg på
skuggsidan, ljuset från himlen utjämnat över en kropp, och tuschlinjer där djupet hoppar eller en
yta viker sig. Opkoden bär bara tal (46 byte); den pekar inte på någon resurs, modell eller minne
utanför sig själv. Linjerna räknas ur förpasset som skuggan i vrår redan har (SPEC-I.3.1): djupet
och normalen i varje pixel.

## Vem kan missbruka

- **En sida som vill göra klienten långsam.** Linjerna är ett pass över fönstrets pixlar, och de
  kan tvinga fram förpasset utan `SHADE`. En bred linje (`ink` 4 i skala 3 ger 12 pixlar) gör varje
  kant till en ruta av pixlar.
- **En sida som vill få klienten att krascha eller läsa fel minne.** Talen kan vara orimliga:
  `NaN`, oändliga, negativa, `bands` utanför 0–4, `edge` 0 (division).
- **En sida som vill göra något klienten inte ska kunna.** Opkoden bär ingen adress eller resurs,
  så den kan inte peka ut något i klienten.
- **En sida som vill dölja vad den ritar.** Linjerna ritas i en färg sidan väljer, ovanpå bilden;
  det är inget mer än en `RECT` i 2D-delen redan kan.

## Hur begränsas det

- **Kostnaden räknas före arbetet.** `TOON` kostar 64 enheter och med linjer en enhet per pixel,
  och förpasset `⌊u / 16⌋` per polygon när det inte redan ritas för `SHADE` (SPEC-9.3.3), mot
  rasteriseringens budget innan lagret ritas (SPEC-D.4.1). Ett lager som inte ryms ritas inte.
- **Bredden har ett tak.** `ink` är högst 4 logiska pixlar; att sprida en kant över `W × W` pixlar
  görs som två pass om `W` (rader, sedan kolumner), alltså högst `2 · W` steg per pixel.
- **Varje tal prövas** av `dl_toon` innan något läggs i listan (SPEC-L.6.2), och den som ritar
  prövar dem igen (SPEC-L.6.4): ett lager med en felaktig `TOON` ritas inte alls. `edge` är minst
  0,001, så ingen division med 0.
- **En lista** får ha högst en `TOON`, och bara efter en `LOOK` (SPEC-L.6.1): ett lager med
  ritstil kräver alltså linjärt ljus och ett grafikkort i ett fönster (SPEC-11.3.4).
- **Inget tillstånd** mellan bilderna och ingen klocka: samma lista ger samma bild (princip 5).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Ordningen av vägranden och varje tals gräns | `spec_l_6_2_*` i vy-runtime |
| Var `TOON` står, högst en, efter `LOOK` | `spec_l_6_1_*` i vy-dl och vy-runtime |
| Opkoden på tråden, 46 byte | `spec_l_6_3_*` i vy-dl |
| Den som ritar litar inte på listan | `spec_l_6_4_*` i vy-render |
| Kostnaden, med och utan förpass för `SHADE` | `spec_l_6_5_*` i vy-render |
| Tonerna, skuggans färg, linjerna och deras bredd | `spec_l_7_*` i vy-render, och GL-vägen mot referensen i vy-shell |

GL-vägens fall står i `crates/vy-shell/tests/gl/ritstil.rs`: toner utan linjer, linjer en, två
och tre pixlar breda, med glöd, med bara kanter, och med `SHADE` och `GRADE`. Uppmätt med Mesa
llvmpipe: 0,000 % av pixlarna mer än 16 fel i alla fyra, det värsta 40 av 255 på en tongräns.
