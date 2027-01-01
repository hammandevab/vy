# #186 – Vinterbyn, och vinter och natt i platserna

Granskad gren: **vinterbyn** (med Skärgården, 0229). Granskaren skrev inte koden för platserna eller sidan, men valde bilderna och ordningen på första sidan.

**Dom.** Godkänd, när byggservern är grön.

**Vad ändrades.** En ny sida: en liten by vid en frusen sjö, en vinternatt med norrsken, att gå omkring i. Platserna (`vy-place`) kan nu ha snöfall, rök ur skorstenar,
glitter i snön, måne, stjärnor och norrsken, is som speglar, och hus med innertak som ögat håller sig under. Vinterbyn och Arena ligger på första sidan bredvid de andra.

**Spec-id som berörs.** Inga. Sidan är ABI 1.10 och ber inte om något. **Risk.** Låg: nya ritningar bakom sådant som en plats måste be om. Kullens, Gläntans och
Skärgårdens bilder är lika till sista punkten.

**Fynd.**

1. *Litet, kvar:* en skorstensrök räknar 45 puffar och en snöstorm 1 500 flingor i varje bild, också när de är bakom ögat. Det ryms: den dyraste bilden är 6,2 miljoner av 8 på
   en telefon, och 5,9 på en dator.
2. *Litet, kvar:* i isen syns norrskenet bara svagt och stilla. Motorn speglar inte det som rör sig.
3. *Litet, kvar:* byn är tyst. Snö under fötterna, vind och elden i stugan hade gjort mycket.
4. *Litet, kvar:* platsens filer är 9 MB, några av dem Kullens. Starten är ungefär som Gläntans.

**Bevis.** Två guldbilder och ett semantiskt träd, `vy-place` 7 av 7, clippy och format rena. Granskaren har kört sidans, Kullens, Gläntans och Skärgårdens fall själv och sett
byn från sex håll i båda ritarna. **Inte prövat:** webbläsare, telefon, riktigt grafikkort.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: antal tak, skorstenar och lyktor i en fil är begränsade till 64, och talen hålls inom sina gränser (`Weather::read`).
**Rekommendation.** Merge, tillsammans med Skärgården (0229).
