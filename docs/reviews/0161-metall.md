# PR #122 – Metall i materialets karta

Granskat: `264c0e0` mot `github/grafik-matter`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** Kartans gröna kanal, som inte användes, säger nu var ytan är av metall: där har den ingen egen matt färg,
och glansen får ytans färg. GL-testets fall flyttade också till en egen låda, `vy-3dfall`.

**Spec-id som berörs.** Ny: SPEC-L.19.2. Ändrad: SPEC-L.19.1. Inget fryst är rört, och opkoden är oförändrad.

**Risk.** Liten. Det är en ändrad formel för ytor som redan har en karta. En sida utan karta ska se ut precis som förut.

## Fynd

Inga.

## Det jag prövade

- **Utan karta** är andelen metall 0, och färg och glans multipliceras med exakt 1. PR-texten säger att Hopp 3D, Tassar,
  Däcket och Arena är oförändrade. Det stämmer med koden, och inga guldbilder är ändrade.
- **Referensen och grafikkortet** räknar samma sak på alla ställen specen räknar upp: solen, himlen, marken, ljusen och
  himlens glans. Skenet räknas med ytans hela färg, som specen säger.
- **Flytten till `vy-3dfall`** tappar inga fall: alla grupper körs i GL-testet, och jag har kört dem.

**Bevis.** CI är grön. Ett nytt test för L.19.2, och GL-fallet "metall som glänser" är grönt (Mesa): 0,001 % av pixlarna
avviker. Inga guldbilder ändrades.

**Nya beroenden.** Inga utifrån. `vy-3dfall` är en egen låda som bara testerna använder.

**Hotbild.** Oförändrad: ingen ny import. `hotanalys-material.md` har fått med metallen.

**Inte prövat.** Ett riktigt grafikkort. Konformanssviten har jag inte kört själv; CI har.

**Rekommendation.** Merge. Grenen saknar det sista commit:et i #121 och har samma ändring i ett eget; de går ihop utan
konflikt.
