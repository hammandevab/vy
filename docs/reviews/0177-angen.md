# PR #138 – Ängen: en blomsteräng att rädda, med en björn

Granskat: `8ed42a9` mot `github/grafik-gras`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En ny exempelsida: svärdsmannen och hans björn på en vid äng mot tre taggrötter. Gräset ritas bara där ögat
ser, svajar i vinden och blommar igen när en rot är borta.

**Spec-id som berörs.** Inga. Klientens kod är inte ändrad.

**Risk.** Liten. Sidan ber om inga rättigheter. Den ligger närmast budgeten av de tre spelen, 79 % i den dyraste bilden enligt
PR-texten, så den tål minst att klientens priser höjs.

**Fynd.** Inga i den här PR:en. Startfilen för Windows har samma fel som Djupets, se 0187, fynd 2.

**Bevis.** CI är grön, och budgeten prövas där för varje bild i sidans tre fall. Spelets sex egna tester är gröna här. Jag lät
ängen ta en minut på sig att blomma i stället för knappt tre sekunder, och testet `the_meadow_blooms_again` föll. Björnen och
träden hålls till källfilerna av ett test i `vy-dev`.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. Modellfilerna bär inga namn eller sökvägar, och `FIGURER.md` säger hur de gjordes och att ägaren har
sagt ja.

**Inte prövat.** Siffran 79 % har jag inte räknat om. Spelkänslan och ett riktigt grafikkort. Kör den på ägarens dator efter
att priserna i 3D-lagret är rättade: höjs de har Ängen minst utrymme.

**Rekommendation.** Merge.
