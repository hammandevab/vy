# Hotanalys: urklipp i 3D-lagret (ABI 1.9, `dl_cut`)

Bilaga L.20 och L.21. En ny import, `dl_cut` (nr 73), och en ny opkod, `CUT` (0x1F).

## Vad

En sida ger en av sina bilder en kant i alfan, `edge`: där bildens alfa är under kanten finns
ingen yta hos det som har bilden, varken i bilden, i förpasset eller i skuggkartan. Så blir en
platta ett löv, ett segel med trasig kant eller ett staket, med skuggan efter. Importen tar
bildens nummer och ett tal och läser inget minne; opkoden bär numret och talet (7 byte) och pekar
inte på något utanför sig själv.

## Vem kan missbruka

- **En sida som vill göra klienten långsam.** Alfan läses per pixel i bilden och förpasset och per
  texel i skuggkartan, och sidan kan lägga 64 `CUT`. Ett hål gör inte arbetet större än att rita
  ytan hel: provet görs där pixeln ändå skulle skuggas.
- **En sida som vill få klienten att krascha eller läsa fel minne.** `edge` kan vara `NaN`,
  oändlig, negativ eller över 1; bildens nummer kan vara 0, för stort eller inte finnas.
- **En sida som vill göra något klienten inte ska kunna.** Bildens nummer prövas mot paketets
  resurser, och importen tar ingen adress.
- **En sida som vill dölja vad den ritar.** Ett hål visar det som står bakom i lagret; 2D-delen
  ritas ovanpå som förut, och klientens egna ytor ligger utanför lagret.

## Hur begränsas det

- **Kostnaden räknas före arbetet.** Varje `CUT` kostar 64 enheter (SPEC-9.3.3), högst 64 i en
  lista, och läsningen av alfan är konstant arbete per pixel och texel som redan räknas för ytan.
- **Varje tal och nummer prövas** av `dl_cut` innan något läggs i listan (SPEC-L.20.2), och den
  som ritar prövar dem igen (SPEC-L.20.4). Bilden är en bild i paketet som den `MESH` som har den
  redan kräver.
- **En lista** får ha högst en `CUT` per bild, i lagrets inställningar före dess `BEND`, `MANY`
  och `WATER` (SPEC-L.20.1).
- **Inget tillstånd** mellan bilderna och ingen klocka: samma lista ger samma bild (princip 5).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Ordningen av vägranden och varje gräns | `spec_l_20_2_*` i vy-runtime |
| Var `CUT` står, högst en per bild | `spec_l_20_1_*` i vy-dl och vy-runtime |
| Opkoden på tråden, 7 byte | `spec_l_20_3_*` i vy-dl |
| Den som ritar litar inte på listan | `spec_l_20_4_*` i vy-render |
| Kostnaden | `spec_l_20_5_*` i vy-render |
| Hålen i bilden, förpasset och skuggkartan | `spec_l_21_*` i vy-render, och GL-vägen mot referensen i vy-shell |

GL-vägens fall står i `crates/vy-3dfall/src/urklipp.rs`: ett staket av ribbor på golvet framför
väggen och ett tak av löv ovanför, vars skugga faller genom hålen; i vanligt ljus, i linjärt ljus
med skugga i hörn, mjuka skuggor och skarpa bilder, och tecknat med linjer där staketet är tre
instanser av en `MANY`. Uppmätt med Mesa llvmpipe: 0,011 %, 0,000 % och 0,002 % av pixlarna mer än
16 fel.
