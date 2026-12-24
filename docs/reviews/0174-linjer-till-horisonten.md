# PR #135 – Tuschlinjer ända till horisonten, och sviten säger till om sidors fel

Granskat: `ce10d84` mot `github/sdk-figurer`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** Mark och hav långt bort blev svarta av tuschlinjer; det är rättat. Testsviten skriver ut när en sida loggar
fel. Knappen "Börja" i Djupet gick inte att klicka på, och det gör den nu.

**Spec-id som berörs.** Ändrad: SPEC-L.7.3 (bilaga L, inte fryst).

**Risk.** Den nya regeln gissar var en yta fortsätter, och drar ingen linje där gissningen stämmer. Gissar den för generöst
försvinner linjer som ska finnas.

## Försvinner linjer som ska finnas?

Jag hittade inga. Jag jämförde Däckets och Djupets guldbilder före och efter. Figurer, tunnor och rep har sina linjer kvar. Det
som försvann är streck på marken långt bort, på havet och på valens buk, alla mitt på en yta.

Regeln kan räkna med tal från pixlar utan yta. I referensen är det ofarligt, och på grafikkortet är en sådan pixel redan en
kant. Sidan styr inget nytt, och priset är detsamma: en enhet per pixel.

## Fynd

**Rättas före merge.** Inga.

**Kan vänta**

1. **En sida som loggar fel får ändå godkänt** (`vy-cli/src/main.rs:354`). Sviten skriver ut en rad, men slutar grönt. Den som
   inte läser CI-loggen ser inget, och det var just så Djupets knapp slank igenom. I dag loggar ingen sida fel: jag sökte i
   CI-loggen för #137, där raden inte finns en enda gång. Låt den alltså fälla fallet nu, medan det inte kostar något.

**Bevis.** CI är grön. Jag satte tillbaka den gamla regeln på grafikkortets väg: det nya fallet med golv till horisonten avvek
med 12,9 % av pixlarna (gränsen är 0,5 %), så testet fångar felet. Som koden är avviker 0,000 %. Fem guldbilder ändrades,
Däckets två och Djupets tre, för att strecken är borta. Djupets träd har fått sin knapp.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. Ingen ny ABI-import.

**Inte prövat.** Ett riktigt grafikkort. Hamnen och Ängen före och efter, eftersom de kom senare i traven.

**Rekommendation.** Merge. Fynd 1 är några rader på toppen.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat.** Ett fall vars sida loggar ett fel fälls, och `--update` skriver ingen guldbild för det.
