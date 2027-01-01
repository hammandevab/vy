# #187 – Kullen, Gläntan och Vinterbyn låter

Granskad gren: **ljud** (bygger på #186). Granskaren skrev inte koden.

**Dom.** Godkänd, när byggservern är grön.

**Vad ändrades.** En plats kan nu ha ljud: `vy_place::Heard` läser två filer som smedjan gör ur receptets `[ljud]`, och sidan får allt med ett anrop. Vinden och suset hörs
från två håll, bäcken och dyningen där de är, fåglar eller ugglan då och då från olika håll, elden i stugan, isen som knakar och steg som låter av det man går på. Under tak
är vinden dämpad. Kullens gamla vind och steg är borta, så att inget låter dubbelt.

**Spec-id som berörs.** Inga. Ljudlistan är ABI 1.10, som är släppt. **Risk.** Smaken: alla ljud är räknade av egen kod, och ingen människa har lyssnat än.

**Fynd.**

1. *Medel, kvar:* ingen har hört ljuden. De är mätta: −26 till −31 LUFS, högsta topp −8,7 dBTP, inget klippt och inga klick i skarvarna av 60 bitar. Om något låter konstgjort
   ska det sänkas eller tas bort; varje del har ett eget tal i receptet.
2. *Litet, kvar:* stegen har fem varianter per underlag. På en lång promenad i snö känns de igen.
3. *Litet, kvar:* filerna väger 1,3 till 1,4 MB per sida.

**Bevis.** `vy-place` med prov för att filen läses, att det närmaste vattnet hörs och att en sida utan filer är tyst i stället för trasig. Guldbilderna för Gläntan och
Vinterbyn är lika, och Kullens två är omgjorda: vakterna står i en annan stund av sin rörelse (0,13 och 0,07 procent). Dyraste bilden är 6,4 miljoner av 8.
**Inte prövat:** webbläsare och telefon, och med öronen.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: filerna är sidans egna, och fel i dem ger tystnad. **Rekommendation.** Merge, efter #186.
