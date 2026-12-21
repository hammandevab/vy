# Hotanalys: skärpedjup i 3D-lagret (ABI 1.9, `dl_focus`)

Bilaga L.8 och L.9. En ny import, `dl_focus` (nr 67), och en ny opkod, `FOCUS` (0x19).

## Vad

En sida ber klienten rita 3D-lagret som genom en lins: skarpt på ett avstånd från ögat och mjukt
framför och bakom det. Opkoden bär bara tal (18 byte): avståndet, hur långt det skarpa når på varje
sida, hur långt det tar innan det mjuka är fullt, hur mjukt det blir, och hur stor oskärpan är som
en storlek i glödens pyramid (1–4). Den pekar inte på någon resurs, modell eller minne utanför sig
själv. Avståndet i varje pixel läses ur förpasset som skuggan i vrår och linjerna redan har
(SPEC-I.3.1).

## Vem kan missbruka

- **En sida som vill göra klienten långsam.** Det mjuka är ett pass över fönstrets pixlar och en
  pyramid av mindre bilder, och `FOCUS` kan tvinga fram förpasset utan `SHADE` och `TOON`.
- **En sida som vill få klienten att krascha eller läsa fel minne.** Talen kan vara orimliga:
  `NaN`, oändliga, negativa, `range` 0 (division), `size` utanför pyramiden.
- **En sida som vill göra något klienten inte ska kunna.** Opkoden bär ingen adress eller resurs,
  så den kan inte peka ut något i klienten.
- **En sida som vill dölja vad den ritar.** Det mjuka blandar bara lagrets egna pixlar med
  varandra; 2D-delen, där text och knappar ritas, ritas ovanpå som förut (SPEC-L.9.4).

## Hur begränsas det

- **Kostnaden räknas före arbetet.** `FOCUS` kostar 64 enheter och med `blur` över 0 en enhet per
  pixel, och förpasset `⌊u / 16⌋` per polygon när det inte redan ritas för `SHADE` eller `TOON`
  (SPEC-9.3.3), mot rasteriseringens budget innan lagret ritas (SPEC-D.4.1). Ett lager som inte
  ryms ritas inte.
- **Pyramiden har ett tak.** `size` är 1–4: storlek `n` görs av storleken före med fyra punkter per
  punkt, och bara storlek `n` suddas, med fem vikter längs raderna och fem längs kolumnerna. Arbetet
  per pixel är alltså litet och oberoende av talen; storlekarna under fönstret har sammanlagt
  högst en tredjedel av dess pixlar.
- **Varje tal prövas** av `dl_focus` innan något läggs i listan (SPEC-L.8.2), och den som ritar
  prövar dem igen (SPEC-L.8.4): ett lager med en felaktig `FOCUS` ritas inte alls. `range` är
  minst 0,001, så ingen division med 0; vikten `w` delas bara när den är över 0 (SPEC-L.9.3).
- **En lista** får ha högst en `FOCUS`, och bara efter en `LOOK` (SPEC-L.8.1): ett lager med
  skärpedjup kräver alltså linjärt ljus och ett grafikkort i ett fönster (SPEC-11.3.4).
- **Inget tillstånd** mellan bilderna och ingen klocka: samma lista ger samma bild (princip 5).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Ordningen av vägranden och varje tals gräns | `spec_l_8_2_*` i vy-runtime |
| Var `FOCUS` står, högst en, efter `LOOK` | `spec_l_8_1_*` i vy-dl och vy-runtime |
| Opkoden på tråden, 18 byte | `spec_l_8_3_*` i vy-dl |
| Den som ritar litar inte på listan | `spec_l_8_4_*` i vy-render |
| Kostnaden, med och utan förpass för `SHADE` och `TOON` | `spec_l_8_5_*` i vy-render |
| Avståndet, det mjuka och vikterna | `spec_l_9_*` i vy-render, och GL-vägen mot referensen i vy-shell |

GL-vägens fall står i `crates/vy-shell/tests/gl/skarpedjup.rs`: skarpt vid klotet och mjukt bakom
med glöd, skarpt vid väggen och mjukt framför den, en teckning med linjer mjuk i storlek 1, och
storlek 4 halvt mjuk med `SHADE` och `GRADE`. Uppmätt med Mesa llvmpipe: 0,000 % av pixlarna mer
än 16 fel i alla fyra, det värsta 25 av 255.
