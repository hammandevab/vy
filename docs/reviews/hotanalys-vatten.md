# Hotanalys: vatten i 3D-lagret (ABI 1.9, `dl_water`)

Bilaga L.14 och L.15. En ny import, `dl_water` (nr 70), och en ny opkod, `WATER` (0x1C).

## Vad

En sida ber klienten rita en av sina modeller som vatten: upp till fyra vågor ger varje punkt en
normal vid en tid sidan ger, och ytan speglar himlen och solen efter hur snett den ses. Opkoden
bär en modells id, en matris, en färg, tiden och fyra vågor (133 byte). Den pekar på en modell som
sidan själv har laddat upp, som en `MESH` gör, och på inget annat.

## Vem kan missbruka

- **En sida som vill göra klienten långsam.** Vågorna räknas per pixel (fyra cosinus), och en stor
  vattenyta täcker hela fönstret. Sidan kan lägga 16 `WATER`.
- **En sida som vill få klienten att krascha eller läsa fel minne.** Talen kan vara orimliga:
  `NaN`, oändliga, `length` 0 (division), enorma `time` eller `speed` som gör `θ` meningslös;
  `model` kan vara ett id som inte finns eller är släppt.
- **En sida som vill göra något klienten inte ska kunna.** Modellens id prövas som för en `MESH`
  och en `GLASS`; opkoden bär ingen adress.
- **En sida som vill dölja vad den ritar.** Vattnet ritas i lagret som en `MESH`; 2D-delen ritas
  ovanpå som förut.

## Hur begränsas det

- **Kostnaden räknas före arbetet.** En `WATER` kostar som en `MESH` som inte kastar skugga, och
  fyra enheter till per pixel i rutan kring varje polygon för vågorna (SPEC-9.3.3), mot
  rasteriseringens budget innan den ritas. En `WATER` som inte ryms ritas inte. Den räknas bland
  de 4 096 `MESH` och mot listans trianglar och hörn, och högst 16 i en lista.
- **Varje tal prövas** av `dl_water` innan något läggs i listan (SPEC-L.14.2), och den som ritar
  prövar dem igen (SPEC-L.14.4). `length` är minst 0,01, så ingen division med 0; `time`, `speed`
  och `angle` har tak, så att `θ` är ett ändligt tal.
- **En lista** får bara ha `WATER` efter en `LOOK` (SPEC-L.14.1): vatten kräver linjärt ljus och ett
  grafikkort i ett fönster (SPEC-11.3.4).
- **Inget tillstånd** mellan bilderna och ingen klocka: tiden är sidans, och samma lista ger samma
  bild (princip 5).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Ordningen av vägranden och varje tals gräns | `spec_l_14_2_*` i vy-runtime |
| Var `WATER` står, högst 16, efter `LOOK` | `spec_l_14_1_*` i vy-dl och vy-runtime |
| Opkoden på tråden, 133 byte | `spec_l_14_3_*` i vy-dl |
| Den som ritar litar inte på listan | `spec_l_14_4_*` i vy-render |
| Kostnaden | `spec_l_14_5_*` i vy-render |
| Vågornas normal, spegeln och glittret | `spec_l_15_*` i vy-render, och GL-vägen mot referensen i vy-shell |

GL-vägens fall står i `crates/vy-shell/tests/gl/vatten.rs`: tre vågor med solens glitter, stilla
vatten som speglar himlen, och vågorna vid en senare tid, under en låda och ett klot. Uppmätt med
Mesa llvmpipe: 0,000 % av pixlarna mer än 16 fel i alla tre, det värsta 2 av 255.
