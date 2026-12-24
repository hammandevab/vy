# PR #137 – Gräs utan tuschlinjer

Granskat: `cdccf14` mot `github/hamnen`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En sida kan rita många exemplar av en modell utan tuschlinjer runt dem. En äng blir då inte svart kludd, och
den som står i gräset har sin linje kvar.

**Spec-id som berörs.** Ny: SPEC-L.17.2. Ändrad: SPEC-L.16.2. Inget fryst är rört.

**Risk.** Liten. Märkningen "utan linjer" sparas som ett minustecken på pixelns djup. Allt annat som läser djupet måste bortse
från tecknet, annars blir skuggor i hörn, solstrålar eller skärpedjup fel över gräset.

## Läser alla djupet rätt?

Ja. Jag gick igenom alla steg på grafikkortet som läser det: linjerna, skuggan i hörn, utjämningen, solstrålarna och
skärpedjupet. Alla går genom samma funktion, som tar bort tecknet. Ett djup är alltid större än noll, så märkningen kan inte
blandas ihop med "ingen yta".

## Fynd

**Rättas före merge.** Inga.

**Kan vänta**

1. **Solstrålar och skärpedjup över gräs har inget fall i GL-testet** (`vy-3dfall/src/vind.rs`). Fallet har bara skuggan i hörn.
   Koden är rätt i dag; ett fall till håller den så.

**Bevis.** CI är grön. Biten prövas av importen: 16 och högre nekas, och den gamla `dl_mesh` tar den inte. Jag lät grafikkortet
strunta i märkningen, och GL-testets nya fall avvek med 2,4 % av pixlarna (gränsen är 0,5 %). Som koden är avviker 0,011 %.
Inga guldbilder ändrades: de sidor som finns ber om linjer som förut.

**Nya beroenden.** Inga.

**Hotbild.** Ingen ny import, bara en ny bit i `dl_many`. `hotanalys-manga.md` på toppen har den med: biten tar bara bort linjer
runt det sidan själv ritar, och priset är detsamma.

**Inte prövat.** Ett riktigt grafikkort. Fynd 1 är läst i koden, inte kört.

**Rekommendation.** Merge.
