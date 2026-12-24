# PR #145 – Låst mus på Linux: fönstret slutar inte rita

Granskat: `065951a` mot `github/en-skara-flera-dragter`, och på travens topp. Jag skrev inte koden.

**Vad ändrades.** På Linux med X11 hålls musen låst genom att klienten sätter tillbaka den i fönstrets mitt. Det gjordes
efter varje händelse, och varje gång svarade systemet med en ny. Nu sätts den tillbaka bara när den har lämnat mitten med mer
än en pixel.

**Spec-id som berörs.** Inga ändrade. Rättningen hör till SPEC-E.2 (muslåsningen).

**Risk.** Två fel vore möjliga: att musen når kanten och fastnar, så att spelaren inte kan vända sig, eller att den rymmer ur
fönstret. Windows och macOS går inte den här vägen.

## Vad jag läste efter

| Fråga | Svar |
| --- | --- |
| Tappas små rörelser under en pixel? | Nej. Sidans rörelse kommer från musen själv, inte från var pekaren står. |
| Når musen kanten? | Bara mellan två händelser. Nästa rörelse sätter tillbaka den. |
| Fönstret byter storlek medan musen är låst? | Mitten räknas om vid nästa rörelse. |
| Går det att fastna igen? | Inte så: en pekare i mitten ger ingen ny händelse. Testet räknar med att systemet får avrunda en pixel. |

## Fynd

Inga att rätta.

**Kan vänta.** Testet prövar villkoret, inte händelsekedjan, som PR-texten säger. Skulle någon sätta tillbaka musen på ett
nytt ställe i koden märks det inte förrän fönstret står still.

**Bevis.** CI är grön. Byggaren har sett felet och rättningen i ett riktigt fönster under Xvfb. Jag har läst koden och inte
kört om det.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. Sidan får inget nytt; låset släpps med Escape som förut.

**Inte prövat.** Wayland, och en riktig Linuxdator med en snabb mus.

**Rekommendation.** Merge.
