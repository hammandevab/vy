# Hotanalys: många av samma i 3D-lagret (ABI 1.9, `dl_many`)

Bilaga L.16 och L.17. En ny import, `dl_many` (nr 71), och en ny opkod, `MANY` (0x1D).

## Vad

En sida ber klienten rita en av sina modeller många gånger: en bild, en glans och flaggor för
alla, och en matris och en färgton för varje instans, upp till 4 096 i en opkod. Det är samma sak
som många `MESH`, med mindre i listan. Opkoden pekar på en modell som sidan själv har laddat upp
och en bild i paketet, som en `MESH` gör, och på inget annat.

## Vem kan missbruka

- **En sida som vill göra klienten långsam.** En liten opkod kan be om mycket ritande: 4 096
  instanser av en modell med tusentals trianglar.
- **En sida som vill få klienten att krascha eller läsa fel minne.** `count` kan vara 0, negativt
  eller enormt, och `ptr` med `count` kan peka utanför minnet; talen kan vara orimliga.
- **En sida som vill göra något klienten inte ska kunna.** Modellens och bildens id prövas som för
  en `MESH`; opkoden bär ingen adress.
- **En sida som vill dölja vad den ritar.** Instanserna ritas i lagret som `MESH`; 2D-delen ritas
  ovanpå som förut. Biten `utan linjer` (SPEC-L.17.2) tar bort tuschlinjer runt det sidan själv
  ritar och ger den inget den inte hade utan `TOON`.

## Hur begränsas det

- **Gränserna gäller instanserna.** Varje instans räknas med modellens trianglar och hörn mot
  listans 1 000 000 (SPEC-D.4.3), och listan har högst 65 536 instanser; `dl_many` prövar det
  innan något läses (SPEC-L.16.2).
- **Kostnaden räknas före arbetet.** Varje instans kostar som den `MESH` den vore (SPEC-9.3.3), mot
  rasteriseringens budget innan den ritas, och den första som inte ryms ritas inte, och inget
  efter den (SPEC-L.16.5).
- **Varje tal prövas** av `dl_many` innan något läggs i listan, och `count` och längden prövas innan
  byten läses: `12 + 60 · count` byte, högst 245 772, och bara när de ligger i modulens minne. Den
  som ritar prövar allt igen (SPEC-L.16.4).
- **Inget tillstånd** mellan bilderna och ingen klocka: samma lista ger samma bild (princip 5).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Ordningen av vägranden, `count` och varje tals gräns | `spec_l_16_2_*` i vy-runtime |
| Bara bitarna 0–3 i `flags` | `spec_l_17_2_*` i vy-runtime och `spec_l_16_3_*` i vy-dl |
| Var `MANY` står, och gränserna för instanserna | `spec_l_16_1_*` i vy-dl och vy-runtime |
| Opkoden på tråden | `spec_l_16_3_*` i vy-dl |
| Den som ritar litar inte på listan | `spec_l_16_4_*` i vy-render |
| Kostnaden, och budgeten som skär av vid en instans | `spec_l_16_5_*` i vy-render |
| Instanserna ritade som `MESH` | `spec_l_17_*` i vy-render, och GL-vägen mot referensen i vy-shell |

GL-vägens fall står i `crates/vy-3dfall/src/manga.rs`: en rad lådor i olika storlek och ton,
och en ring av klot med lådorna, som kastar och tar emot skugga. Uppmätt med Mesa llvmpipe:
0,001 % av pixlarna mer än 16 fel i båda, på skuggornas kanter.
