# Granskning 0204 – Handkontroll och pekskärm i webbvisningen (W6)

Granskat: PR #162, grenen `pekskarm` vid `3a111fb`. Jag skrev inte koden.

**Vad ändrades.** Webbvisningen läser användarens handkontroll. På en pekskärm ritar den dessutom en egen handkontroll över
sidan och svarar själv på sidans begäran om muslåset.

**Spec-id som berörs.** Nya: SPEC-7.2.9 och 7.2.10. Ändrade: SPEC-7.2.4 och L.33.3. Inget fryst rörs: bilaga L är under
arbete, och `docs/SPEC-fryst.txt` och ABI-listningarna är orörda.

**Risk.** Den som drabbas är användaren med en telefon, som kan säga ja till en fråga som inte går att läsa, och den som har en
bärbar dator med pekskärm.

**Svaret på huvudfrågan.** En sida får inte låset, `PAD`, rörelse eller klick utan en beröring, och användaren kommer alltid ut.
Men frågan om vem man är håller inte på en telefon: den syns inte hel, och skyddet mot ett oavsiktligt ja är borta.

## Fynd

**Hinder**

1. **Frågan om identitet går inte att läsa på en telefon** (`webb.css:117–128`, `viewer.mjs:1082`). "Knappar" och "Helskärm" står kvar
   i raden medan den frågar. Uppmätt i Chrome: på 360 px får texten ingen bredd, och bara "ditt namn" skymtar bakom Tillåt. På 667 px
   är första och sista raden kapade, också på 844 px, där hela texten får plats utan de två knapparna. På 360 px räcker det inte att
   ta bort dem. Användaren ser alltså inte vilken sajt som frågar eller vad den får veta (SPEC-G.2.1, 11.3.8).
   *Förslag:* göm allt utom frågan och svaren, som för koden, och låt raden bli högre. Mät i `served.mjs` på samma bredder som koden.
2. **Nästa tryck på samma ställe räknas som ett ja** (`viewer.mjs:785–788`, `idRules.moved` i `vy-webb.mjs:2122`). Kommer frågan under
   pekaren ska ett ja räknas först när pekaren har flyttats, så att ett tryck till inte är ett ja (SPEC-7.2.7, 11.3.8). Nu räknas varje
   nytt finger som en flytt, också det som trycker på Tillåt. I Chrome gav ett tryck en halv pixel bredvid det förra, 0,9 s
   senare, ett sparat ja. En sida som får någon att trycka om och om igen där Tillåt kommer får alltså namn och kontonummer.
   Före PR:en räknades inget sådant tryck. Skyddet kom efter granskning 0146, fynd 4. Hotanalysen nämner inte ändringen.
   *Förslag:* för ett finger ska först ett tryck utanför raden, eller ett tydligt stycke från det förra, räknas som en flytt.
13. **CI är rött på PR:ens egna webbprov** (jobbet `gates` på `3a111fb`; main är grön). Provet stannar halvvägs, och det efter det körs inte.
    Där finns två fel:
    - Orden om koden kapas på 360 och 390 px (`webb.css`, `data-code`). Det är ett riktigt fel i raden. Här syns det på 360 px: 54 px text
      i 42. På 390 px avgör typsnittet.
    - Resten är provets eget fel (`served.mjs:1012`). `clearDeviceMetricsOverride` lämnar ett fönster på 780 × 437, och nästa klick, på
      y = 444, hamnar utanför. Tangenterna når då inte sidan, så låset, frågan och Arenas sparade läge faller. Jag återskapade
      det, och med 800 × 644 satt igen fungerar alltihop. *Förslag:* sätt tillbaka provets mått där i stället för att nollställa.

**Bör rättas före sammanslagning**

3. **En dator med pekskärm tappar musen, och sedan raden** (`viewer.mjs:903–910, 947, 1035`). Rör man sidan med ett finger och låser
   med en tangent får man det egna låset. Musen gör då ingenting, och inget säger varför; tangenterna fungerar. Efter Escape och ett
   musklick låser webbläsaren musen på riktigt, men `data-phone` ligger kvar. Raden är dold, så "Musen är låst. Escape släpper den."
   syns aldrig (SPEC-7.2.4, E.2.5). Båda är sedda i Chrome. *Förslag:* ett musklick under det egna låset släpper det, och raden kommer
   tillbaka när pekaren är en mus.
4. **Koden för Vy-ID täcker ☰ under låset** (`webb.css:257–262, 271`). Loggar man in och spelar vidare medan koden väntar ligger raden
   över hörnets knapp. Ett tryck där gör ingenting. På en telefon måste man först trycka Avbryt, i upp till fem minuter. SPEC-7.2.10
   säger att knappen står framme så länge låset gäller. *Förslag:* hörnet över raden också då.
5. **Raden är dold också när ingen kontroll ritas** (`viewer.mjs:945–949`). SPEC-7.2.10 tillåter det bara medan kontrollen ritas. Koden
   döljer den från det första låset tills fliken laddas om: i spelets menyer, och efter att användaren har valt "Knappar: av".
   `served.mjs` prövar att det är så. *Förslag:* bestäm vilket som gäller. Ska raden vara dold i menyerna måste specen säga det.
6. **Specen och hotanalysen säger på fyra ställen något annat än koden.**
   - SPEC-7.2.4 kräver ett tryck inom 1 s. `lockRules` (`vy-webb.mjs:1149`) godtar ett äldre så länge sidan inte har svarat på
     det; 29 s gick bra i mitt prov. Det är rimligt, för kärnan prövar själv, men det måste stå.
   - SPEC-7.2.4 säger utan undantag att raden visar att musen är låst och att Escape släpper den. Under det egna låset gör den inte det.
     Säg att ☰ är svaret på E.2.5 där, och att en pixel med fingret är 2,6 enheter.
   - Hotanalysen säger att sekunden räknas från sidans svar. Den räknas från trycket: svar efter 1,2 s och begäran efter 1,3 s nekas.
   - Hotanalysen säger att sidan inte får veta att det är en pekskärm. Det kan den räkna ut: `PAD` med spak före någon knapp kommer bara
     från den ritade, och rörelsen går i steg om 2,6. Det är litet, men skriv det.
7. **Proven missar det som gick fel.** Jag ändrade reglerna på 18 ställen i en kopia, och `pad.mjs` föll för 12. Den märkte inte:
   `pointercancel` som inte släpper fingret (en knapp fastnar nere), två fingrar på samma knapp där det ena lyfts, en femte
   kontroll, att RB:s väntan tar slut i `take`, att `clear` glömmer rörelsen och att en knapp utan lås vrider blicken. Klicket av ett
   kort tryck, blur, frågan under låset och en mus efter ett finger prövas inte i någon webbläsare. *Förslag:* minst `pointercancel`,
   två fingrar och fynd 1–4.

**Kan vänta**

8. **Ett klick mitt i sidan efter att låset har släppts** (`viewer.mjs:1015`). Med "Knappar: på" ligger lagret kvar när låset tar slut.
   Ett kort tryck som började under låset blir då ett klick i sidans mitt, där användaren inte rörde. Pröva `ownLock` före klicket.
9. **Det andra fingret når inte sidan** (`viewer.mjs:1295`). Med "Knappar: på" utan lås och tummen på spaken är nästa finger inte
   `isPrimary`, och sidan får inget av det. Räkna sidans egna fingrar i stället.
10. **Fem kontroller, inte fyra** (`vy-webb.mjs:1318`). Gränsen gäller listan där den ritade ligger sist. En femte riktig läses, och då
    försvinner den ritade. Kapa de riktiga vid fyra i `padTurn` (SPEC-7.2.9).
11. **En knapp som trycks medan fliken är dold räknas när den visas** (`viewer.mjs:1336`). `requestAnimationFrame` står stilla, så
    `watch.rest()` körs inte (SPEC-L.33.3, L.33.4). Kör den i `visibilitychange`.
12. **Smått.** "Vänd telefonen" går inte att stänga och täcker toppen av varje stående 3D-sida med ABI 1.9. Under det egna låset frågar
    webbläsaren innan sidan lämnas, fast hotanalysen säger att telefonens sätt att lämna är orörda. Beskedet att webbläsaren inte tar
    emot det sidan sparar syns inte medan raden är dold.

## Det som stämmer

- **Låset och trycken.** En knapp eller spak på kontrollen är inget tryck för lås eller identitet. Efter ☰ krävs ett nytt tryck. En flik
  som döljs släpper låset med `b = 2`, också utan `blur`. Frågan släpper låset först, med `b = 2`, och kontrollen är i vila medan den står.
- **Sidor med ABI under 1.9** får ingen kontroll och webbläsarens eget lås, som förut.
- **Vridning och storlek.** Kontrollen läggs om före nästa bild (läst, inte kört).

**Bevis.** `pad.mjs` ger 10 av 10 och `spec_trace.py` 464 av 464. Fynd 1–5, 8 och 9 är sedda i Chrome med pekskärm påslagen, med grenens
webbvisning och en kärna som redan var byggd. Fynd 6, 10 och 11 är körda i Node.

**Nya beroenden.** Inga.

**Hotbild.** Ny hotanalys, `hotanalys-pekskarm.md`. Den saknar fynd 2, och tre påståenden i den stämmer inte (fynd 6 och 12).

**Inte prövat.** En riktig telefon, Safari, en riktig handkontroll och en stor sida. Hela `granskning.mjs`, `served.mjs` och cargo-testerna
har jag läst men inte kört här; CI visar att allt i `gates` före webbproven är grönt, även cargo-testerna.

**Rekommendation.** Slå inte ihop än. Rätta fynd 1, 2 och 13, som är små, och 3–7 i samma vända. Resten kan vänta. Rättningarna, som
började med `36afb3e`, är inte granskade här och behöver en omgranskning.
