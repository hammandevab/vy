# #194 – Grafikkortet slipper det som ingen ser, och det man gör syns fortare

Granskad gren: **kortet-slipper** (`f7167693`). Granskaren skrev inte koden.

**Dom.** Godkänd, när byggservern är grön.

**Vad ändrades.** Tredje delen av svaret på att Vinterbyn laggar: grafikkortets eget arbete. Hål i löv och grenar kastas innan ljuset räknas. Lampor som inte når en punkt hoppas över.
Det närmaste ritas först. Skuggkartan ritas bara där ögat kan se en skugga, och spegeln bara där vattnet syns. Bilderna packas upp av egna trådar medan sidan gör sina modeller, så att
starten står stilla hälften så länge. Kortet får en bild att rita och en som väntar, inte fler, så att en tangent syns fortare. Modellerna och deras mått ligger i en egen krate.

| Ritat utan grafikkort | Före | Nu |
|---|---|---|
| Vinterbyn | 2 450 ms | 1 720 ms |
| Gläntan | 3 131 ms | 2 420 ms |
| Arena | 1 903 ms | 1 383 ms |
| Kullen, med spegeln | 1 902 ms | 1 609 ms |
| Längsta stoppet vid starten, Vinterbyn | 4,0–4,3 s | 1,4–1,8 s |
| Från tangent till bild i en tung sida | 211–314 ms | 145–161 ms |

**Spec-id som berörs.** Inga nya meningar. Bilden hålls mot mjukvaruvägen som SPEC-11.3.3 säger.

**Risk.** Att något som syns inte ritas: en skugga från ett träd bakom ögat, eller vatten i kanten av bilden. Området i skuggkartan är en månghörning runt allt ögat kan se, prövad med
punkter på måfå, och när talen inte räcker ritas allt. Runt vattnet ritas så långt vågorna flyttar spegelbilden.

**Fynd.**

1. *Stort, rättat i grenen:* att nästa bild började direkt (#191) gjorde att en tangent kom fram senare, 109–156 ms mot 75–112 innan. Nu är det 62.
2. *Litet, kvar:* högst 24 av 326 400 punkter skiljer mot förut, för att ytor på samma djup ritas i en annan ordning. Gränsen är 0,5 %.
3. *Litet, kvar:* trådarna som packar upp bilder har ingen egen klocka. De dör med sidans tråd, och en bild som inte blir klar packas upp av sidan som förut.
4. *Valt bort:* en väg som sänker upplösningen på svaga datorkort är byggd men inte med. Ägaren har sagt att kvaliteten inte får röras, så det är hans beslut.

**Bevis.** Fönstrets GL-prov, facit, 14 guldbilder utan skillnad, clippy och webbprovens 18 delar är gröna i grenen. Jag har läst vad som hoppas över och varför.
**Inte prövat:** ett riktigt grafikkort, Edge och telefon.

**Nya beroenden.** Inga utifrån. `vy-model` är utbruten ur `vy-render`. **Hotbild.** Oförändrad: bilderna packas upp av samma kod, i trådar utan sidans behörigheter.
**Rekommendation.** Merge.
