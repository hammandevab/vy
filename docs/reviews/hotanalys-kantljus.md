# Hotanalys: kantljus i 3D-lagret (ABI 1.9, `dl_rim`)

Bilaga L.10 och L.11. En ny import, `dl_rim` (nr 68), och en ny opkod, `RIM` (0x1A).

## Vad

En sida ber klienten ge de ytor som har en viss bild en ljus kant i solens färg där ytan vänder
sig bort från ögat och solen står bakom den: kantljus på figurer i motljus. Opkoden bär en bilds
nummer och två tal (11 byte). Bilden är bara en nyckel: klienten läser den inte för kantljuset,
och den pekar inte på något minne utanför sig själv.

## Vem kan missbruka

- **En sida som vill göra klienten långsam.** Kantljuset är en term till per pixel av de ytor som
  har det, som ett ljus till, och sidan kan lägga 64 `RIM`.
- **En sida som vill få klienten att krascha eller läsa fel minne.** Talen kan vara orimliga:
  `NaN`, oändliga, negativa, `width` 0 (division); `image` kan vara 0, för stort eller inte finnas.
- **En sida som vill göra något klienten inte ska kunna.** Bildens nummer prövas mot paketets
  resurser, och opkoden bär ingen adress.
- **En sida som vill dölja vad den ritar.** Kanten lyser bara på lagrets egna ytor; 2D-delen ritas
  ovanpå som förut.

## Hur begränsas det

- **Kostnaden räknas före arbetet.** Varje `RIM` kostar 64 enheter (SPEC-9.3.3), och termen per
  pixel är konstant arbete, mindre än ett av de 16 ljusen. Högst 64 `RIM` i en lista.
- **Varje tal prövas** av `dl_rim` innan något läggs i listan (SPEC-L.10.2), och den som ritar
  prövar dem igen (SPEC-L.10.4): ett lager med en felaktig `RIM` ritas inte alls. `width` är
  minst 0,01, så ingen division med 0. `image` 0 och nummer utanför paketet vägras.
- **En lista** får ha högst en `RIM` per bild och bara efter en `LOOK` (SPEC-L.10.1): kantljus
  kräver linjärt ljus och ett grafikkort i ett fönster (SPEC-11.3.4).
- **Inget tillstånd** mellan bilderna och ingen klocka: samma lista ger samma bild (princip 5).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Ordningen av vägranden och varje tals gräns | `spec_l_10_2_*` i vy-runtime |
| Var `RIM` står, högst en per bild, efter `LOOK` | `spec_l_10_1_*` i vy-dl och vy-runtime |
| Opkoden på tråden, 11 byte | `spec_l_10_3_*` i vy-dl |
| Den som ritar litar inte på listan | `spec_l_10_4_*` i vy-render |
| Kostnaden | `spec_l_10_5_*` i vy-render |
| Kanten: där, i solens färg, bara för bildens ytor | `spec_l_11_*` i vy-render, och GL-vägen mot referensen i vy-shell |

GL-vägens fall står i `crates/vy-shell/tests/gl/kantljus.rs`: kanten på ett klot i motljus, en
kant så bred som klotet och stark, och kanten på en teckning med linjer, med en låda utan bild
bredvid. Uppmätt med Mesa llvmpipe: högst 0,002 % av pixlarna mer än 16 fel (en tongräns i
teckningen), i de andra två 0,000 %.
