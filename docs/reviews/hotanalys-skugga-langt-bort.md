# Hotanalys: skugga långt bort (ABI 1.9, `dl_far`)

Bilaga L.24 och L.25. En ny import, `dl_far` (nr 75), och en ny opkod, `FAR` (0x21).

## Vad

En sida ger listan en andra skuggkarta: dess mitt och hur långt den når åt sidorna (`radius`) och
längs solen (`reach`). Där den första kartan inte når får en punkt sin skugga ur den andra, så att
hus och fyr långt bort har skuggor medan figurerna nära har skarpa. Importen tar fem tal och läser
inget minne; opkoden bär talen (21 byte) och pekar inte på något utanför sig själv.

## Vem kan missbruka

- **En sida som vill göra klienten långsam.** Den andra kartan ritar lagrets skuggande ytor en
  gång till, i en karta om 2048 × 2048 texlar.
- **En sida som vill få klienten att krascha eller läsa fel minne.** Talen kan vara `NaN`,
  oändliga, stora eller noll.
- **En sida som vill göra något klienten inte ska kunna.** Importen tar ingen adress och inget
  nummer; kartan är lagrets egna ytor sedda från solen.
- **En sida som vill dölja vad den ritar.** Skuggan syns bara i lagret; 2D-delen ritas ovanpå som
  förut.

## Hur begränsas det

- **Kostnaden räknas före arbetet.** `FAR` kostar 64 enheter, och varje yta som kastar skugga
  kostar sina rutor i den andra kartan, som i den första (SPEC-9.3.3, SPEC-L.24.5); det som inte
  ryms i budgeten ritas inte. Högst en `FAR` i en lista, och kartan har samma storlek som den
  första.
- **Varje tal prövas** av `dl_far` innan något läggs i listan (SPEC-L.24.2), med samma gränser som
  scenens skugga (SPEC-D.6.1), och den som ritar prövar dem igen (SPEC-L.24.4).
- **Inget tillstånd** mellan bilderna och ingen klocka: samma lista ger samma bild (princip 5).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Ordningen av vägranden och varje gräns | `spec_l_24_2_*` i vy-runtime |
| Var `FAR` står, högst en | `spec_l_24_1_*` i vy-dl och vy-runtime |
| Opkoden på tråden, 21 byte | `spec_l_24_3_*` i vy-dl |
| Den som ritar litar inte på listan | `spec_l_24_4_*` i vy-render |
| Kostnaden | `spec_l_24_5_*` i vy-render |
| Skuggan ur den andra kartan där den första inte når | `spec_l_25_*` i vy-render, och GL-vägen mot referensen i vy-shell |

GL-vägens fall står i `crates/vy-3dfall/src/fjarran.rs`: den första kartan når bara 1,5 kring
lådan till vänster, så att den vridna lådan och klotet får sina skuggor ur den andra; i vanligt
ljus och i linjärt ljus med mjuka skuggor. Uppmätt med Mesa llvmpipe: 0,000 % av pixlarna mer än
16 fel i båda.
