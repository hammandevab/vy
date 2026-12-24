# PR #143 – Målade bilder i alla storlekar (`dl_picture`, ABI 1.9)

Granskat: `fff5987` mot `github/handkontroll`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En sida kan rita en del av en bild i valfri storlek utan att den blir taggig, och lägga en färg över den.

**Spec-id som berörs.** Nya: SPEC-L.34.1–L.34.4 och L.35.1–L.35.5. Inget fryst är rört.

**Risk.** Klienten räknar om bilden på processorn, i fönstrets egen process, och sparar resultatet. En sida kan försöka
läsa utanför bilden, fylla minnet eller få fönstret att stå still.

## Bild och minne

Källan prövas mot bilden två gånger, av importen och av den som ritar. Filtret kläms till källan, så det som ligger bredvid i
samma ark blandas inte in. Det sparade har två tak, 64 MB och 4 096 bilder. Regeln är heltal, och jag har läst att talen ryms
för de största måtten.

## Fynd

**Rättas före merge.** Inga.

**Bör rättas på toppen**

1. **Många små bilder kostar nästan inget i budgeten men mycket i fönstret** (`gl.rs`, `picture`, och `picture.rs:105`). Varje
   bild som inte är sparad blir en egen yta på grafikkortet och ett eget ritanrop. Taket gäller det som sparas efteråt, inte
   det en bild i fönstret ritar. Jag ritade 30 000 stycken på 1 × 1 pixel, nya varje gång. Det ryms ungefär i en sidas
   bränsle och kostar 3 % av ritbudgeten.

   | 30 000 små | Tid per bild | Ritanrop |
   | --- | --- | --- |
   | `dl_sprite` | 0,03 s | 1 |
   | `dl_picture`, samma | 0,03 s | 1 |
   | `dl_picture`, nya varje gång | 0,45 s | 30 000 |

   Fönstret står alltså nästan still för alla flikar. Mätt med Mesa på processorn; på ett grafikkort är talet ett annat, men
   anropen är lika många. Hotanalysen säger bara att bilderna "ryms i rasterbudgeten". Ta betalt för varje ny bild, till
   exempel minst 4 096 enheter, eller lägg de små i en gemensam yta.

**Kan vänta**

2. **Hela ritbudgeten i krympta bilder tar omkring en kvarts sekund per bild i 1 920 × 1 080 och 0,8 s i 4K**, mätt i ett
   provbygge; ett släppt bygge är snabbare. Budgeten är densamma som för `IMAGE`, men en `IMAGE` ritas av grafikkortet i
   fönstret och det här av processorn. Ta med det när fynd 1 får sitt pris.

**Bevis.** CI är grön. Jag gjorde fyra avsiktliga fel: en källa en pixel utanför bilden, vem som får resten av vikten, priset
för krympning och taket för det sparade. Alla fångades.

**Nya beroenden.** Inga.

**Hotbild.** Ny ABI-import: `hotanalys-malade-bilder.md`. Den stämmer, utom i fynd 1.

**Inte prövat.** Ett riktigt grafikkort.

**Rekommendation.** Merge. Fynd 1 rättas på toppen före nästa släppta klient.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat.** En bild kostar minst 4 096 enheter, hur liten den än är: högst omkring 16 000 per frame i 1280 × 800,
  mot förut så många som listan rymmer. En gemensam yta för de små är kvar att göra.
- **Fynd 2: kvar.** Priset är detsamma som för `IMAGE`.
