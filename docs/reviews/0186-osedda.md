# PR #147 – Det ögat inte ser ritas inte (`vy_sdk::sight`)

Granskat: `1830a70` mot `github/storre-paket`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** SDK:t kan räkna ut vad en scens öga ser, så att sidan lämnar bort resten och sparar budget. En rörelses
rätta tidpunkt hittas också snabbare.

**Spec-id som berörs.** Inga. ABI:t och klienten är inte ändrade.

**Risk.** Att något som syns försvinner ur bilden. Bara den som väljer `draw_seen` berörs; `draw` är som förut.

## Fynd

**Rättas före merge.** Inga.

**Kan vänta**

1. **En sak kan försvinna ur vattnets spegelbild** (`sight.rs:76`, `sees`). Speglingen (`MIRROR`, SPEC-L.23.1) ritar listans
   saker en gång till, uppochned. En lykta ovanför bildens kant syns inte själv men kan synas i vattnet. Jag ställde ögat en
   meter över vattnet, 20 grader nedåt, och en lykta tre meter upp: spegelbilden är i bild, men både `sees` och
   `sees_shadow` säger nej. Guiden säger bara "det som syns eller vars skugga syns". Säg i `docs/SDK.md` att en scen med
   `MIRROR` ska fråga för den speglade platsen också, eller lägg till en sådan fråga i `Sight`.

**Bevis.** CI är grön. Jag körde SDK:ts fyra tester av `sight` här. Det starkaste slumpar tusen klot och ögon och kräver att
inget med en punkt i bild lämnas bort, inte heller något vars skugga är i bild. Rörelsernas nya sökväg ger samma värden:
gissningen snävar bara in sökningen som fanns.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. En sida kan bara ge sig själv mindre att rita.

**Inte prövat.** Siffran om 83 % av budgeten, som är mätt på en sida utanför repot.

**Rekommendation.** Merge.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat.** `Sight::mirrored(höjd)` räknar också det som bara syns i vattnet, och `docs/SDK.md` säger när den
  behövs.
