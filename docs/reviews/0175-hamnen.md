# PR #136 – Hamnen: en strid mot 140 skuggor

Granskat: `2c9387f` mot `github/grafik-linjer`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En ny exempelsida: svärdsmannen på en kaj i solnedgång mot en hop som reser sig i vågor, upp till 44 på en
gång. SDK:t får `Things::meshes_at` för en sak som far förbi, och Djupets ljud ligger i en fil som båda sidorna använder.

**Spec-id som berörs.** Inga. Klientens kod är inte ändrad.

**Risk.** Liten. Sidan ber om inga rättigheter. Den är den fullaste scenen hittills, så risken är att den blir för tung och
stoppas av klienten.

**Fynd.** Inga i den här PR:en. Startfilen för Windows har samma fel som Djupets, se 0187, fynd 2.

**Bevis.** CI är grön, och budgeten prövas där för varje bild i sidans tre fall. Spelets fem egna tester är gröna här. Jag lät
nio skuggor slå på samma gång i stället för högst fyra, och testet `the_crowd_takes_turns` föll. Modellerna hålls till
källfilerna av ett test i `vy-dev`.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. Modellfilerna bär inga namn eller sökvägar, och `FIGURER.md` säger hur de gjordes och att ägaren har
sagt ja.

**Inte prövat.** Siffran 70 % av budgeten har jag inte räknat om. Spelkänslan, och hur en full kaj går på ett riktigt
grafikkort: ta med den när SPEC-13.2.1 mäts på ägarens dator.

**Rekommendation.** Merge.
