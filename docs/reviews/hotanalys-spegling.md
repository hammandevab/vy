# Hotanalys: spegling i vattnet (ABI 1.9, `dl_mirror`)

Bilaga L.22 och L.23. En ny import, `dl_mirror` (nr 74), och en ny opkod, `MIRROR` (0x20).

## Vad

En sida ger listan ett vattenplan, `height`, och hur mycket vågorna flyttar det speglade,
`ripple`. Klienten ritar då en spegelbild av lagrets ytor sedda genom planet, och vattnet läser
den där det speglar. Importen tar två tal och läser inget minne; opkoden bär talen (9 byte) och
pekar inte på något utanför sig själv.

## Vem kan missbruka

- **En sida som vill göra klienten långsam.** Spegelbilden ritar lagrets ytor en gång till. Det
  är det dyraste i tillägget.
- **En sida som vill få klienten att krascha eller läsa fel minne.** Talen kan vara `NaN`,
  oändliga eller stora; vågorna kan flytta läsningen utanför fönstret.
- **En sida som vill göra något klienten inte ska kunna.** Importen tar ingen adress och inget
  nummer; spegelbilden är lagrets egna ytor.
- **En sida som vill dölja vad den ritar.** Spegelbilden syns bara i vattnet; 2D-delen ritas ovanpå
  som förut, och klientens egna ytor ligger utanför lagret.

## Hur begränsas det

- **Kostnaden räknas före arbetet.** `MIRROR` kostar 64 enheter, och varje yta som ritas i
  spegelbilden kostar sina rutor i fönstret en gång till (SPEC-9.3.3, SPEC-L.22.5), och bilden
  själv en enhet per pixel i fönstret; det som inte ryms i budgeten ritas inte, i spegelbilden som
  i bilden. Högst en `MIRROR` i en lista.
- **Minnet** på grafikkortet är lagrets eget en gång till, omkring 460 MB i ett 4K-fönster (räknat),
  och växer inte med listan. Det släpps när en sida inte har speglat på 600 bilder, och genast när
  en bild saknar 3D-lager.
- **Varje tal prövas** av `dl_mirror` innan något läggs i listan (SPEC-L.22.2), och den som ritar
  prövar dem igen (SPEC-L.22.4). Läsningen i spegelbilden kläms till fönstret (SPEC-L.23.2).
- **En lista** får ha en `MIRROR` bara efter en `LOOK`, bland lagrets inställningar (SPEC-L.22.1).
- **Inget tillstånd** mellan bilderna och ingen klocka: samma lista ger samma bild (princip 5).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Ordningen av vägranden och varje gräns | `spec_l_22_2_*` i vy-runtime |
| Var `MIRROR` står, högst en, efter `LOOK` | `spec_l_22_1_*` i vy-dl och vy-runtime |
| Opkoden på tråden, 9 byte | `spec_l_22_3_*` i vy-dl |
| Den som ritar litar inte på listan | `spec_l_22_4_*` i vy-render |
| Kostnaden | `spec_l_22_5_*` i vy-render |
| Spegelbilden och vattnet som läser den | `spec_l_23_*` i vy-render, och GL-vägen mot referensen i vy-shell |

GL-vägens fall står i `crates/vy-3dfall/src/spegel.rs`: golvet som vatten framför väggen, med
två lådor och ett klot som står i det och en låda under det som spegeln lämnar ute; stilla vatten,
vågor som flyttar spegelbilden, och med ett ljus och toner. Uppmätt med Mesa llvmpipe: 0,000 % av
pixlarna mer än 16 fel i alla tre.
