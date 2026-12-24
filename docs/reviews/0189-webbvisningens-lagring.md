# PR #149 – en sida får spara i webbläsaren

Granskat: `961538e` (`spec:`) och `b1bf7b9` (kod) ovanpå `7a2caa2`. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En sida som begär `storage` glömde förut allt i webbvisningen när fliken laddades om. Nu sparas det i
webbläsaren, för sajten, högst 1 MB, och nästa besök börjar med det.

**Spec-id som berörs.** SPEC-7.2.8 (ny), SPEC-7.2.3.

**Risk.** Att någon förlorar det de nyss skrev, eller att raden ovanför sidan lovar att något sparas när det inte gör det.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Fel signatur eller okänd nyckel | **Håller.** Fel signatur, en annan sajts nyckel och ingen nyckelfil: ingen lagring, och det sparade går inte att läsa. |
| Udda nycklar och värden | **Håller.** Alla 256 bytevärden, tom nyckel, tomt värde och 256 byte lång nyckel kommer tillbaka lika. |
| Taket | **Håller.** En sida som begär 16 MB får 1 MB, på byten. |
| Fliken göms | **Håller.** Skrivet inom 200 ms, prövat med ett låtsat gömmande i Chrome. |
| Två flikar | **Som specen säger.** Olika nycklar står kvar. Samma nyckel: den som skriver sist vinner, som i klienten. |
| Webbläsaren svarar inte | **Håller.** Sidan startar efter två sekunder utan lagring. |
| Specens mening mot koden | **Stämmer utom i fynd 1–3.** |

## Fynd

**Rättas före merge**

1. **Det sista man gjorde försvinner vid omladdning eller när man följer en länk** (`vy-webb-worker.mjs:69`). *Allvar: medel.*
   Drabbar den som skriver något och går vidare inom en sekund. I Chrome försvann ändringen 60 gånger av 60, upp till en halv
   sekund efter den. Webbläsaren stänger sidans tråd innan skrivningen hinner klart. Klienten klarar samma sak (SPEC-9.5.4).
   Hotanalysen nämner bara en flik som stängs, och det höll i 20 försök av 20. *Rättning:* skriv den första ändringen genast
   och sedan högst en gång i sekunden. Med den i en kopia försvann 0 av 60.
2. **En sida som stoppas på ett fel tappar sin sista sekund** (`vy-webb-worker.mjs:105`). *Allvar: medel.* Gäller också en sida
   som går över sin tid. Av tre ändringar fanns en kvar vid nästa besök, den som var äldre än en sekund. Klienten sparar också
   då, enligt dess kod. *Rättning:* skriv klart innan felet skickas till huvudtråden. I en kopia fanns alla tre kvar.
3. **Raden säger "sparar" när inget sparas** (`vy-webb-worker.mjs:62`, `vy-webb.mjs:1128`). *Allvar: medel.* Med full disk i
   Chrome misslyckades varje skrivning. Sidan fick svaret att det gick bra, och raden sa fortfarande "sparar bara i den här
   webbläsaren". När det fanns plats igen skrevs ändringen inte, inte ens när fliken gömdes, bara vid nästa ändring. Samma sak
   när webbläsaren har en IndexedDB som inte går att öppna (prövat i Node). *Rättning:* försök igen, och låt raden säga som det är.
4. **Texter som inte stämmer.** *Allvar: lågt.*
   - `W5.md` säger att två flikar inte skriver över varandra. Med samma sida i två flikar blev 6 till 2: nästan alla
     exempelsidor sparar allt under en enda nyckel.
   - `docs/webb/README.md` kallar fortfarande Safari för W5 och har `storage` som något som återstår i W2b.
   - Kommentaren i `viewer.mjs:23` säger att bara `net` och `ime` beviljas.
   - Raden säger "bara i den här webbläsaren" också för en inloggad i Arena, som även sparar under kontot hos sajten. Läst i koden.

**Kan vänta**

5. **En sidas sparade kan stänga ute en annans** (SPEC-9.5.1). *Allvar: lågt, men syns för besökare.* Hela sajten delar utrymme, och
   Hopp, Hopp 3D, Block och Arena begär bara 1 KB. Med 1,1 KB sparat av en annan sida fick en sida med samma begäran `E_QUOTA` på
   varje skrivning, medan raden sa "sparar". En lång anteckning i Anteckningar räcker alltså. Klienten har samma regel. Enklast är
   att spelen begär mer, till exempel 64 KB.
6. **En post som kärnan inte kan läsa raderar allt annat** (`vy-webb.mjs:1146`). *Allvar: lågt.* Med en för lång nyckel i databasen
   började sidan tom, och dess nästa ändring tog bort också andra sidors sparade. Över 16 MB är det tvärtom: inget tas bort, men
   varje besök börjar tomt för alltid. Bara sajtens egna skript, en senare version eller många flikar samtidigt kan orsaka det.
7. **Kostnad.** *Allvar: lågt.* En skrivning av 1 MB tar 15 ms i sidans tråd, och 60 000 små värden 218 ms (Node). En sida som inte
   begär `storage` väntar också ut de två sekunderna när webbläsaren inte svarar. Där `indexedDB.databases` saknas får varje
   besökare en tom databas, tvärtemot kommentaren.

**Bevis.** `granskning.mjs` är grön, och 440 av 440 spec-id är spårade. Chrome-testerna: 75 gröna, **2 röda** (fotona av Hopp 3D,
`KeyF` och `KeyN`). De är röda med exakt samma siffror med webbfilerna från `7a2caa2`: skärmbilden är tom i den här maskinens
Chrome. De beror alltså inte på den här ändringen, men se att de är gröna i CI. `kept.rs` har samma läsning och gränser som
`storage.rs` hade; Rust-testerna, clippy och formatet är inte körda här.

**Nya beroenden.** Inga.

**Hotbild.** Ingen ny ABI-import. Hotanalysen har ett avsnitt "W5"; lägg till fynd 1 och 6 där om de inte rättas.

**Inte prövat.** Firefox, Edge, Safari och telefoner, en flik som göms på riktigt, och att stänga webbläsarens sista flik.

**Rekommendation.** Merge efter fynd 1–4. Fynd 1 och 2 är några rader var, och varje rättning bör få ett test. Fynd 5 är ett val
för ägaren.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat.** Den första ändringen skrivs genast och sedan högst en gång i sekunden (`keepsUp` i `vy-webb.mjs`), och
  när fliken lämnas ber huvudtråden Worker:n skriva det som väntar. Prövat i Chrome i `served.mjs`: tio gånger två tangenter
  och en omladdning genast, 0 av 20 förlorade. En ändring i samma ögonblick som databasen skapas, alltså den allra första på
  en sajt, kan fortfarande gå förlorad; det står i hotanalysen.
- **Hittat när fynd 1 rättades:** Chrome lägger undan en sida för bakåtknappen och fryser dess Worker. En Worker som just
  skapade databasen höll då namnet, och ingen sida på sajten kunde spara förrän den undanlagda var borta (25 av 30 gånger i
  ett eget prov med en upptagen Worker). Worker:n avslutas nu när sidan läggs undan, och sidan laddas om när man går tillbaka.
- **Fynd 2: rättat.** Worker:n skriver klart, i högst en halv sekund, innan felet går till huvudtråden. Testet stoppar sidan
  med en fälla efter tre tangenter, och nästa besök har alla tre.
- **Fynd 3: rättat.** Säger webbläsaren nej, eller svarar den inte på fem sekunder, säger raden "sidan kan inte spara,
  webbläsaren tar inte emot det". En skrivning den sa nej till görs om var femte sekund, och raden rättas när den tas emot.
- **Fynd 4: rättat** i `W5.md`, `docs/webb/README.md` och `viewer.mjs`. Raden säger "sparar i den här webbläsaren", utan "bara".
- **Fynd 5: kvar**, samma regel som i klienten. Exempelsidorna ska begära mer i en egen PR.
- **Fynd 6: rättat.** En post som ingen sida kan ha skrivit ges inte till en sida, räknas inte som borttagen av den och står
  kvar. Sidan får de poster som ryms, upp till 16 MB.
- **Fynd 7: kvar.** En post skrivs bara när den har ändrats, och en sida utan `storage` väntar bara när webbläsaren hänger.
- **De två röda fotona** är gröna i mina körningar (0,226 och 0,215 procent) och prövas i CI.
