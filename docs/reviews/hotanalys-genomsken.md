# Hotanalys: genomsken i 3D-lagret (ABI 1.9, `dl_sheer`)

Bilaga L.26 och L.27. En ny import, `dl_sheer` (nr 76), och en ny opkod, `SHEER` (0x22).

## Vad

En sida ger en av sina bilder genomsken, `amount`: det som har bilden tar emot solens ljus också
på sin baksida, som ett segel eller ett löv i motljus. Importen tar bildens nummer och ett tal och
läser inget minne; opkoden bär numret och talet (7 byte) och pekar inte på något utanför sig själv.

## Vem kan missbruka

- **En sida som vill göra klienten långsam.** Genomskenet läser skuggkartan en gång till per pixel
  för det som har bilden, och sidan kan lägga 64 `SHEER`.
- **En sida som vill få klienten att krascha eller läsa fel minne.** `amount` kan vara `NaN`,
  oändlig, negativ eller stor; bildens nummer kan vara 0, för stort eller inte finnas.
- **En sida som vill göra något klienten inte ska kunna.** Bildens nummer prövas mot paketets
  resurser, och importen tar ingen adress.
- **En sida som vill dölja vad den ritar.** Ljuset syns i lagret; 2D-delen ritas ovanpå som förut.

## Hur begränsas det

- **Kostnaden räknas före arbetet.** Varje `SHEER` kostar 64 enheter (SPEC-9.3.3), högst 64 i en
  lista, och den andra läsningen av skuggkartan är konstant arbete per pixel.
- **Varje tal och nummer prövas** av `dl_sheer` innan något läggs i listan (SPEC-L.26.2), och den
  som ritar prövar dem igen (SPEC-L.26.4).
- **En lista** får ha högst en `SHEER` per bild, efter en `LOOK` (SPEC-L.26.1).
- **Inget tillstånd** mellan bilderna och ingen klocka: samma lista ger samma bild (princip 5).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Ordningen av vägranden och varje gräns | `spec_l_26_2_*` i vy-runtime |
| Var `SHEER` står, högst en per bild, efter `LOOK` | `spec_l_26_1_*` i vy-dl och vy-runtime |
| Opkoden på tråden, 7 byte | `spec_l_26_3_*` i vy-dl |
| Den som ritar litar inte på listan | `spec_l_26_4_*` i vy-render |
| Kostnaden | `spec_l_26_5_*` i vy-render |
| Ljuset genom baksidan, och skuggan på den | `spec_l_27_*` i vy-render, och GL-vägen mot referensen i vy-shell |

GL-vägens fall står i `crates/vy-3dfall/src/genomsken.rs`: ett segel och ett klot i motljus mot en
låg sol, och samma med en låda bakom seglet som skuggar en del av det och mjuka skuggor. Uppmätt
med Mesa llvmpipe: 0,001 % av pixlarna mer än 16 ifrån referensen i båda, den största skillnaden 28.
