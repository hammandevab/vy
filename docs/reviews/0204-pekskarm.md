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

## Omgranskning vid 0312903

Granskat: rättningarna sedan `3a111fb`. Jag skrev dem inte. Inget hinder är kvar.

| Fynd | Läge | Var |
| --- | --- | --- |
| 1 Frågan syns inte hel | Rättat: allt utom frågan, svaren och ljudets märke göms, och raden blir så hög som orden. | `webb.css:98–121`, mäts i `served.mjs:1201` |
| 2 Samma ställe är ett ja | Delvis: tryck i raden räknas rätt, men ett tryck strax utanför öppnar för ett ja (fynd 14). | `vy-webb.mjs:2141–2158`, `viewer.mjs:793, 809` |
| 3 Mus efter finger | Rättat: ett musklick släpper låset, och raden kommer tillbaka, också efter en tangent utan lås. | `viewer.mjs:1051–1070` |
| 4 Koden täcker ☰ | Rättat: hörnet ligger överst. | `webb.css:278` |
| 5 Dold rad i menyerna | Rättat: specen säger nu att det är så, och "Knappar: av" ger raden tillbaka. | `SPEC.md:137`, `viewer.mjs:1095` |
| 6 Spec och hotanalys | Rättat, alla fyra ställena. | `SPEC.md:131, 137`, `hotanalys-pekskarm.md:38, 63` |
| 7 Proven | Rättat: fem av de sex missade reglerna fälls nu av `pad.mjs`, och 1–5, 8 och 9 prövas i webbläsaren. | `pad.mjs`, `served.mjs:809–912` |
| 8 Klick efter låset | Rättat: inget klick när låset har släppts. | `viewer.mjs:1029` |
| 9 Det andra fingret | Rättat: sidans egna fingrar räknas (se 18). | `viewer.mjs:1335–1338` |
| 10 Fem kontroller | Rättat: högst fyra riktiga och den ritade. Inget prov. | `viewer.mjs:989` |
| 11 Knapp i dold flik | Rättat: allt går till vila när fliken döljs. Inget prov. | `viewer.mjs:1387` |
| 12 Smått | Rättat, men frågan när sidan lämnas gav fynd 16. | `viewer.mjs:644, 1122, 1261` |
| 13 Rött CI | Rättat: `gates` är grönt på `4351f01`. De två senaste commitarna är inte pushade och inte körda i CI. | `served.mjs:1122` |

### Bör rättas före sammanslagning
14. **Samma ställe kan ändå bli ett ja** (`vy-webb.mjs:2144`). Ett tryck utanför raden räknas som en flytt hur nära det än är. På en
    smal skärm slutar Tillåt 4 px från radens kant (läst i `webb.css`). Tryck på y = 42, 41, 46 och 34, med 0,8 s emellan, gav ett ja. Det gjorde också
    Tillåt och ett ställe på sidan växelvis, fast hotanalysen säger att två ställen inte går förbi skyddet. En mus har samma lucka,
    så det är inget hinder. *Förslag:* kräv 60 px från varje ställe också utanför raden, och minns ställen inom 60 px från den.
    Skriv i hotanalysen att växlingen är kvar.
15. **Ett menat ja kan vara dött utan att något säger varför** (`viewer.mjs:775`). Ligger sidans knapp där raden växer ut, och Tillåt
    närmare än 60 px från den, är Tillåt grå hur många gånger man än trycker, tills man trycker någon annanstans. Neka fungerar.
    *Förslag:* säg det i raden medan `needsMove` gäller, till exempel "Tryck först på sidan".
16. **Ctrl+W stänger fliken utan fråga under det egna låset** (`viewer.mjs:644`). Kommentaren säger att ingen tangent där stänger en
    flik, men på en dator med pekskärm fungerar tangenterna under låset, och Ctrl och W är att ducka och gå. SPEC-7.2.4 lovar frågan
    medan musen är låst. *Förslag:* fråga om en tangent har tryckts under låset, och skriv undantaget för fingrar i specen.

### Kan vänta
17. **En tangent på en platta utan muslås** (`viewer.mjs:1070`). Efter ☰ gör en tangent låset till webbläsarens, och sidans begäran får
    `b = 4` tills ett finger trycker. Låt tangenten byta bara där `requestPointerLock` finns. Tangenten prövas inte i webbläsaren.
18. **`first` har ingen reserv** (`viewer.mjs:1335`). Uteblir `pointerleave` en gång når inget finger sidan förrän den laddas om. Jag hittade
    ingen väg dit. Ett finger med `isPrimary` är alltid det första: låt det skriva över.
19. **Tre sekunder gäller inte det sista fingret** (`viewer.mjs:807`). Ett äldre tryck räknas också, strängare än SPEC-7.2.10.

**Spec och kod** säger samma sak i de ändrade meningarna, utom i fynd 16 och 19.
**Inte prövat.** Ingen webbläsare, telefon eller Safari här. Fynd 14 och 19 är körda i Node mot reglerna; 15 delvis; 16–18 är lästa.
`pad.mjs` ger 15 av 15. Nio av tio ändringar i en kopia av reglerna föll; gränsen på fem i `padWatch` märks inte.

**Rekommendation.** Rätta 14–16, som är små, med ett prov för 14. Slå sedan ihop när CI är grönt på den nya HEAD. 17–19 kan vänta.
