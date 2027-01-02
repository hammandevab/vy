# #193 – Platserna kostar sidan hälften, vakten får ett ansikte, och byggservern blir klar på halva tiden

Granskad gren: **snabbare-platser** (ovanpå #192). Granskaren skrev inte platsernas kod. Byggserverns recept skrev granskaren själv, och det prövas av att köras.

**Dom.** Godkänd, när byggservern är grön.

**Vad ändrades.** Ägaren sade att Vinterbyn laggar. Ritaren blev snabb i #191, och det här är sidans egen halva. Stolpar och träd ligger i rutor, så att bara det nära prövas. Det som
ritas prövas med lådor i stället för bollar. Träden har en form till, som tar vid fem till åtta meter bort. Vakten i Kullen är gjord på nytt, med ansikte,
skägg, ringbrynja och en krona av glöd som lyser på honom. Byggservern kör sidornas egna prov och bilder i ett eget jobb bredvid resten.

| Miljoner bränsle per bild | Medel före | Medel nu | Högst före | Högst nu |
|---|---|---|---|---|
| Vinterbyn | 4,75 | 2,78 | 6,15 | 3,68 |
| Gläntan | 4,68 | 3,70 | 5,48 | 4,98 |

**Spec-id som berörs.** Inga.

**Risk.** Att något försvinner ur bild, eller att skuggor hoppar när man vrider sig. Lådan prövas mot samma plan som bollen och är alltid runt hela modellen, och skuggan följs ned till
platsens lägsta mark. Två genvägar som syntes är borttagna: glesa grantoppar på håll, och en enklare skugga för träd utanför bild.

**Fynd.**

1. *Stort, rättat vid hopslagningen:* när Skärgården laddades gick en bild till 8,5 miljoner, över taket på 8. Koden sökte platsens lägsta punkt bland 136 000 höjder i samma bild som
   marken lästes in. Sökningen har en egen bild nu, och ingen av de 127 bilderna går över 6,5.
2. *Stort, rättat här:* #191 kunde hacka när man vred sig. Räknaren av lagrets kostnad räknade då om allt på en gång, i mätprovet upp till 93 ms i Vinterbyn och 64 ms i Gläntan. Nu
   räknas bara de bitar som behövs: 14 och 3,8 ms som värst, 1,8 i mitten. De tre skydden från #191 är desamma, och ett prov för vart och ett faller när skyddet tas bort.
3. *Litet, kvar:* bilderna är inte identiska. Kvistar och skuggkanter ligger lite annorlunda, och i ängen har var annan planta flyttats högst 25 centimeter. Inget saknas.
4. *Litet, kvar:* Vinterbyn laddar omkring 0,3 sekunder längre, för trädens nya form.
5. *Litet, kvar:* Kullen blev bara lite billigare. Där är det ängen och striden som kostar.
6. *Litet, kvar:* `vy-render` är nästan fullt (399 487 av 400 000, SPEC-12.3.1). Nästa ändring där måste börja med att flytta ut något.
7. *Notering:* `gates` tog 137 minuter. Sidornas prov och bilder (60 minuter) går nu bredvid, och en mätning utan krav är borta, för jobbet `bench` mäter samma sak med krav.

**Bevis.** Platskodens, de tre sidornas och Arenas prov är gröna, även de fem blickproven. Guldbilderna är omräknade i det hopslagna, och jag har sett dem bredvid de gamla.
**Inte prövat:** en riktig webbläsare på en dator med grafikkort, och telefon.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad. **Rekommendation.** Merge.
