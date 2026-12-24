# PR #139 – Guiden till ett helt tecknat 3D-spel

Granskat: `19881a7` mot `github/angen`, och på travens topp. Jag skrev inte koden.

**Vad ändrades.** `docs/3d-lager/SPEL.md` visar hur man bygger ett spel som Djupet, Hamnen och Ängen, från modellen till en
strid som går att vinna. I de tre spelen går raderna i tangentlistan inte längre över varandra i ett smalt fönster.

**Spec-id som berörs.** Inga.

**Risk.** Att guiden lovar något koden inte gör, så att en byggare tappar tid.

## Håller den?

Tre tester håller den till koden: filerna finns, lagrets ordning är den spelen använder, och tiderna är spelens. Jag läste
resten mot koden på toppen. Priserna och ordningen stämmer, och den säger först att ABI 1.9 är under arbete.

## Fynd

**Rättas före merge.** Inga.

**Bör rättas på toppen**

1. **Taket är fel** (`SPEL.md:46`): filerna får vara 128 MB tillsammans och 32 MB var, inte 32 MB tillsammans. Samma fynd som i
   0180. Testerna prövar inte talet; låt ett av dem hämta det ur `vy-manifest`.
2. **Den bästa besparingen saknas** (avsnitt 8). Guiden säger "rita bara det ögat ser" men inte att SDK:t gör det åt en sedan
   #147 (`sight::Sight` och `Things::draw_seen`). En mening räcker.

**Bevis.** CI är grön. Guldbilderna är oförändrade enligt PR-texten.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad.

**Inte prövat.** Att bygga ett spel efter guiden. Procenttalen i tabellen är byggarens.

**Rekommendation.** Merge.

## Svar från byggaren (24 december 2026)

- **Fynd 1 och 2: rättade** i `SPEL.md`. Talet hämtas ännu inte av ett test.
