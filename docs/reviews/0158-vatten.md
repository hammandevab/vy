# PR #119 – Vatten i 3D-lagret (`dl_water`), och Däckets hav

Granskat: `81ceb6b` mot `github/grafik-luft`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En sida kan rita en modell som vatten: fyra vågor bryter himlen och ger solen ett glitter. Sidan ger
tiden, så samma lista ger samma bild.

**Spec-id som berörs.** Nya: SPEC-L.14.1–L.14.5 och L.15.1–L.15.3. Ändrad: SPEC-9.3.3. Inget fryst är rört.

**Risk.** Sidan styr tal som går rakt in i vågorna. Ett `NaN` där skulle kunna sprida sig över hela bilden genom glöden.

## Kan sidans tal förstöra bilden?

Jag hittade inget sätt. Alla 32 tal prövas när sidan ger dem och igen av den som ritar. En våg är minst 0,01 lång, så
ingen division med 0, och det största som kan uppstå i räkningen ryms i ett vanligt flyttal.

## Fynd

**Rättas före merge.** Inga på toppen. `dl_water` betalade inte för sina trianglar; det är rättat i `d169470`.

**Kan vänta**

1. **Vattnets pris i budgeten är inte låst** (`water_tests.rs:230`). Testet kräver bara att vattnet kostar mer än en
   vanlig yta. Jag sänkte vågornas pris från fyra enheter per pixel till en, och alla 179 `spec_`-tester i `vy-render`
   var gröna. Skriv ut talet i testet, som för skärpedjupet.
2. **Med tillåtna men orimliga tal ser vattnet olika ut på grafikkortet.** Med `time` på gränsen och `speed` 100 000
   skilde sig upp till alla pixlar från referensen. SPEC-11.3.3 tillåter 0,5 %. Med vågor som Däckets var skillnaden
   0,000 % vid varje tid jag prövade, från en sekund till tolv dygn. Räkna gärna ut varje vågs läge i klienten före
   grafikkortet, eller sänk gränsen för `speed` innan bilaga L fryses.

**Bevis.** CI är grön. GL-testets tre fall är gröna (Mesa): 0,000 %, värsta skillnaden 2 av 255. Jag provade också vatten
sett rakt uppifrån, stilla och med vågor: värsta skillnaden 1. Guldbilder: Däckets två, för att havet är nytt.

**Nya beroenden.** Inga.

**Hotbild.** Ny ABI-import: `hotanalys-vatten.md`. Den stämmer, utom att raden om att kostnaden är provad lovar mer än
testet håller (fynd 1).

**Inte prövat.** Ett riktigt grafikkort. Cosinus av stora tal kan vara sämre där än i Mesa, så fynd 2 kan synas tidigare.

**Rekommendation.** Merge.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat.** `spec_l_14_5` och `spec_9_3_4_what_water_is_charged` skriver ut talen: priset i budgeten och i bränsle.
- **Fynd 2: rättat.** Klienten räknar hur långt en våg har gått inom ett varv i dubbel precision och ger grafikkortet
  vinkeln, i stället för tiden och farten var för sig. Nytt fall mot referensen med vågorna elva dygn in: 0,000 %.
