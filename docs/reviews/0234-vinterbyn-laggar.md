# #191 – Vinterbyn laggar: samma bild för en bråkdel av arbetet

Granskad gren: **fart-i-vinterbyn** (`0c4ff2c6`, inslagen ovanpå #190). Granskaren skrev inte koden, men satte kraven på räknarens tre skydd.

**Dom.** Godkänd, när byggservern är grön.

**Vad ändrades.** Ägaren sade att Vinterbyn laggar i Edge, och att kvaliteten inte får röras. Två fel låg bakom. Vy räknade igenom 435 000 trianglar i varje bild för att se om
lagret rymdes i budgeten. Och webbläsaren fick nästan 50 000 anrop per bild, för varje träd ritades för sig i skuggan, djupet, spegeln och bilden. Nu ritas lika saker i ett anrop,
varje pass hoppar över det som inte kan synas i det, och det en modell kostar hålls i minnet i högst 64 bilder.

| I Chrome, utan grafikkort | Ritningen | WebGL-anrop | Ritanrop |
|---|---|---|---|
| Vinterbyn | 58 → 23 ms | 47 852 → 3 839 | 2 359 → 644 |
| Gläntan | 35 → 19 ms | 30 748 → 3 802 | 1 353 → 537 |

Också med: en mätare med `?fart` i adressen, och att nästa bild börjar direkt när en bild blir sen, i stället för att vänta ett helt varv på skärmen.

**Spec-id som berörs.** SPEC-9.3.3 får två meningar om hur länge ett tal får hållas (egen `spec:`-commit). Måttet är klientens eget och inte fryst. SPEC-D.4.1 är orörd.

**Risk.** Att något som syns inte ritas. Det som hoppas över prövas med en kula runt modellen, böjd och blåst, mot varje pass, och det som saknar mått ritas alltid.

**Fynd.**

1. *Medel, rättat före granskningen:* i den första formen kunde en sida visa allt smått och sedan flytta ögat nära i en enda bild, och få ett lager långt över budgeten ritat helt.
   Nu räknas allt på nytt när ögat hoppar, det som är nytt räknas till det mesta det kan kosta, och inget tal är äldre än 64 bilder. Ett prov för vart och ett.
2. *Litet, kvar:* den som vrider ögat sakta kan gå över budgeten i upp till 64 bilder. Meningen i specen säger det.
3. *Litet, kvar:* högst 21 av 326 400 punkter skiljer mot förut, med högst 28 steg av 255, troligen ytor på samma djup. Gränsen i SPEC-11.3.3 är 0,5 %.

**Bevis.** Jag jämförde själv bilder före och efter för Vinterbyn, Kullen och Gläntan: 9 till 21 punkter skiljer och ögat ser ingen skillnad. Fönstrets GL-prov, facit, `vy-render` och
webbvisningens prov är gröna. Ingen guldbild är ändrad. **Inte prövat:** ett riktigt grafikkort, alltså inte heller ägarens dator. `?fart` är till för det.

**Nya beroenden.** Inga. **Hotbild.** Se fynd 1 och 2. **Rekommendation.** Merge.
