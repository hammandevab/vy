# PR #133 – `vy-dev import --triangles`: en grövre variant av en modell

Granskat: `3bdc833` mot `github/djupet`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** Verktyget som gör om en 3D-fil till en tillgång kan nu också göra den grövre. Djupets valv långt bort är
gjort så.

**Spec-id som berörs.** Inga. Klienten är inte ändrad.

**Risk.** Den som bygger en sida öppnar en fil från nätet på sin egen dator. Filen kan få verktyget att läsa eller skriva fel
fil, eller att aldrig bli klart.

## Filer

En `.gltf` får bara nämna filer bredvid sig själv, och en länk ut ur mappen nekas. `--name` får inte innehålla en mapp. Med
`--name` skrivs bilderna ändå under filens eget namn, som avsett: den grova och den hela delar bild. Jag hittade ingen väg ut.

## Fynd

**Rättas före merge.** Inga.

**Bör rättas på toppen**

1. **En platt rund yta kan få verktyget att hänga** (`gltf/simplify.rs:213`, `moving`). När många trianglar möts i ett hörn
   jämförs alla med alla, för varje granne, i varje varv. Jag gav den en skiva med alla trianglar runt mitten, som locket på
   en cylinder:

   | Trianglar runt ett hörn | Tid |
   | --- | --- |
   | 256 | 0,4 s |
   | 512 | 11 s |
   | 1 024 | 173 s |

   Tiden blir omkring 16 gånger längre för varje fördubbling, så 4 096 tar omkring ett halvt dygn (räknat). Filen är då
   mindre än en bild. En vanlig modell med ett fint lock råkar också ut för det, och verktyget säger ingenting under tiden.
   Låt ett hörn med fler än till exempel 64 trianglar stå kvar. En boll med 65 000 trianglar tog 6 s, så resten är bra.

**Bevis.** CI är grön. De fyra testerna av formen säger det PR-texten säger. Mätningen gjordes med filen byggd för sig, med
full optimering. Guldbilder: Djupets tre, för att valvet långt bort är nytt.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. Byggservern kör inte importen, så fynd 1 når bara den egna datorn.

**Inte prövat.** Främmande GLB-filer med flit gjorda trasiga; avläsningen av filen är äldre och granskades i 0150.

**Rekommendation.** Merge. Fynd 1 rättas på toppen.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat.** Ett hörn med fler än 64 trianglar står kvar. Ett lock på 1 024 trianglar är klart på en bråkdel av en
  sekund (`a_lid_does_not_take_all_day`).
