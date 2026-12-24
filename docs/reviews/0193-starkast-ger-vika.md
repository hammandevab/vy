# Granskning 0193 – de starkaste ger vika, volym per flik och mono

Granskat i tre omgångar: `41988ce..c86fdb3`, rättningen `61bbd06` och rättningen `96399f2`. Jag skrev inte koden.
Radnumren gäller `96399f2`.

**Vad ändrades.** Ryms inte summan sänks ett tak över varje röst i `snd_play` och ljudlistan; begränsaren håller resten.
Nytt är också volym per flik, mono, att en placerad röst alltid hörs i båda högtalarna, en engångsvisning av
lyssningssättet och samma val i webbvisningen.

**Spec-id som berörs.** SPEC-11.3.6 och SPEC-11.3.15. Bilaga F och M är orörda.

**Risk.** Liten. Ingen väg till panik, överspill eller utslag över klientens ljudstyrka hittades i någon omgång.

**Omgång 1: tio fynd i `c86fdb3`.**

| Fynd | Nu |
| --- | --- |
| 1. Korta ljud i `snd_play` sänkte musiken 15 dB | Rättat (`lib.rs:987`), 0 dB efter 10 ms för sex klick |
| 2. En röst fastnade 16 dB nedvriden efter `skip` | Rättat (`lib.rs:670`) |
| 3. En flik på 10 % hördes starkt vid fokusbyte | Rättat, sista delen i omgång 3 (se A) |
| 4. En tyst fliks lista sänkte musiken i den som hörs | Rättat (`lib.rs:975`) |
| 5. En stark ekosvans sänkte musiken 10–17 dB | Rättat (`stage.rs:915`), högst 1,1 dB efter 10 ms |
| 6. Volym ändrad i tystnad gav olika bitar | Rättat |
| 7. Specen lovade fler visningar än koden gör | Rättat i SPEC-11.3.15, läst |
| 8. Styrplattans små steg gjorde inget | Rättat med test (`shell.rs:5685`), läst |
| 9. Förvrängning strax över taket, 40 Hz | 0,6 %, förut 1,0; före hela ändringen 0,1 |
| 10. Fem mutationer överlevde | Fyra fångas, den femte är ofarlig |

**Omgång 2: fyra fynd i `61bbd06`.**

| Fynd | Nu |
| --- | --- |
| A. En lista på 10 % gick ut på full styrka i upp till 5 ms | Rättat (`stage.rs:635`): högst 2 428, förut 16 000 |
| B. Nästa ljud började på halv styrka efter tystnad | Rättat (`lib.rs:525`, `647`, `861`): 16 000 från första provet |
| C. Spelningar gav olika bitar efter styckning | Rättat (`lib.rs:176`): 0 av 300 med flikbyten, förut 45 |
| D. Vägen för det som tonas ut var nästan oprövad | Fyra nya tester, lästa; mutationerna är inte körda om |

**Omgång 3: `96399f2`.** Inga nya fel som behöver rättas.

**Kvar och känt.**

- En lista med fullt eko, som begränsaren håller nere, kan gå ut upp till 1,5 gånger så starkt som volymen medger, i högst
  5 ms. Det är alltid under klientens ljudstyrka. Utan eko hölls gränsen i alla försök.
- En lista som byter flik eller tystas kan ligga upp till 5 ms före, beroende på hur blandningen tas. Bitarna skiljer sig då,
  som före hela ändringen (känt sedan 0192).
- Mycket på en gång sänker musiken ändå: 40 smällar med fullt eko tar den 12 dB.

**Bevis.**

- Omgång 3: 22 680 byten av flik och tystningar mitt i block, på 1, 10 och 50 % volym. 3 400 slumpade fall i tre
  styckningar med överspillskontroll: högsta prov 16 384, ingen panik. Alla sju sorter utan lista på väg ut gav lika bitar.
- `vy-audio`s egna tester är gröna.
- Fynd 1, 2, 4–6 och 9 kördes om i omgång 2, inte i omgång 3.
- **Inte kört:** `vy-shell`, `vy-cli`, webbvisningen, Windows, macOS och riktig ljudutgång. Kostnaden mättes bara i omgång 1:
  värsta fallet 33 % av en kärna mot 30–32 % förut, på en belastad maskin.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen import berättar volym, mono eller lyssningssätt.

**Rekommendation.** Merge, när projektets övriga grindar är gröna. Lyssna gärna en gång på en riktig dator först.
