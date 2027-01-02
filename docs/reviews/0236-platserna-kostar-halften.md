# #193 – Platserna kostar sidan hälften, och byggservern blir klar på halva tiden

Granskad gren: **snabbare-platser** (ovanpå #192). Granskaren skrev inte platsernas kod. Byggserverns recept skrev granskaren själv, och det prövas av att köras.

**Dom.** Godkänd, när byggservern är grön.

**Vad ändrades.** Ägaren sade att Vinterbyn laggar. Ritaren blev snabb i #191, och det här är sidans egen halva. Stolpar och träd ligger i rutor, så att bara det nära prövas. Det som
ritas prövas med lådor i stället för bollar. Träden har en form till, som tar vid fem till åtta meter bort. Byggservern kör sidornas egna prov och bilder i ett eget jobb bredvid resten.

| Miljoner bränsle per bild | Medel före | Medel nu | Högst före | Högst nu |
|---|---|---|---|---|
| Vinterbyn | 4,75 | 2,78 | 6,15 | 3,68 |
| Gläntan | 4,68 | 3,70 | 5,48 | 4,98 |

**Spec-id som berörs.** Inga.

**Risk.** Att något försvinner ur bild, eller att skuggor hoppar när man vrider sig. Lådan prövas mot samma plan som bollen och är alltid runt hela modellen, och skuggan följs ned till
platsens lägsta mark. Två genvägar som syntes är borttagna: glesa grantoppar på håll, och en enklare skugga för träd utanför bild.

**Fynd.**

1. *Litet, kvar:* bilderna är inte identiska. Kvistar och skuggkanter ligger lite annorlunda, och i ängen har var annan planta flyttats högst 25 centimeter. Inget saknas.
2. *Litet, kvar:* Vinterbyn laddar omkring 0,3 sekunder längre, för trädens nya form.
3. *Litet, kvar:* Kullen blev bara lite billigare. Där är det ängen och striden som kostar.
4. *Notering:* `gates` tog 137 minuter. Sidornas prov och bilder (60 minuter) går nu bredvid, och en mätning utan krav är borta, för jobbet `bench` mäter samma sak med krav.

**Bevis.** Platskodens, de tre sidornas och Arenas prov är gröna, även de fem blickproven. Guldbilderna är omräknade i det hopslagna, och jag har sett dem bredvid de gamla.
**Inte prövat:** en riktig webbläsare på en dator med grafikkort, och telefon.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad. **Rekommendation.** Merge.
