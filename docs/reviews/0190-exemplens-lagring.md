# PR #150 – en flik tar inte tillbaka det en annan har sparat, och spelen får plats

Granskat: `0e902d5`, `f7bce70` (`spec:`), `68f7eeb`, `e9aab36` och `23f2d2a` ovanpå `c0a8561`. Jag skrev inte koden. Mina prov är
borttagna.

**Vad ändrades.** Fem spel begär 512 KB lagring i stället för 1 KB. Klienten skriver nu bara det en sida har ändrat, inte hela
flikens kopia av sajtens lagring. Webbvisningen väntar 30 s i stället för 10 på en sida som ritar i 3D.

**Spec-id som berörs.** SPEC-9.5.4 (en ny mening). SPEC-12.3.1 bryts, se fynd 1.

**Risk.** Att någon förlorar det en sida har sparat.

## Vad som var fel och är rättat

| Fel i första omgången | Nu |
| --- | --- |
| Ett öppet spel som stängdes skrev sajtens gamla lagring över det en annan flik nyss sparat. | **Rättat.** Prövat i skalet: den andra flikens värde står kvar, också efter en ögonblicksbild. |
| `spec_5_2_9_a_case_presets_stored_state` var rött. | **Rättat i koden,** men jag har inte kört testet igen. |
| `SPEL.md`, `SDK.md`, mallen och `W4.md` sa 64 eller 1 KB. | **Siffrorna är rättade.** `W4.md` fick ett nytt fel, fynd 6. |

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Räcker 512 KB? | **Ja, för spelen.** Det beviljas utan fråga, och spelen sparar själva omkring 500 byte tillsammans. |
| Två flikar | **Håller.** Olika nycklar: båda flikarnas ändringar står kvar. Samma nyckel: den som sparades sist gäller. |
| En nyckel som en annan flik tog bort | **Håller.** Den förblir borta, om inte den här sidan har ändrat den. |
| Tom lagring, tom nyckel, rensad lagring | **Håller.** En flik som inget har ändrat skriver inte tillbaka det rensade. Knappen "Rensa" i skalet är bara läst. |
| En skrivning som misslyckas | **Håller.** Ändringen skrevs när fliken stängdes. |
| Skrivs något två gånger? | **Nej.** Är inget ändrat sedan ögonblicksbilden skrivs inget. |
| Skadad eller oläslig fil | **Håller inte,** fynd 2. |
| En flikprocess som ljuger | **En ensam når inte mer än förut,** och kan inte längre ta bort det andra flikar har lagt till. Flera tillsammans: fynd 4. Läst i koden. |
| Faller de två testerna utan rättningen? | **Ja, båda.** Med rättningen är de gröna. Men se fynd 3. |
| Den nya meningen i SPEC-9.5.4 | **Stämmer** med koden, utom i fynd 2 och vid 16 MB (fynd 4). |

## Fynd

**Rättas före merge**

1. **`vy-shell` är för stor enligt specen** (SPEC-12.3.1). *Allvar: högt, lätt att rätta.* Paketet ska rymmas under 400 000
   tokens ihop med `SPEC.md` och `CLAUDE.md`. Det var 399 725 och är nu 400 886, så `spec_12_3_1_codebase_tokens` bör bli rött.
   Jag har räknat med testets regel, inte kört det. *Rättning:* flytta testerna i `storage.rs` (1 419 tokens) till `vy-cli`, som
   har plats.
2. **Kan filen inte läsas när en flik sparar försvinner allt annat i den** (`storage.rs`, `save_changes`). *Allvar: medel,
   sällsynt.* Ett läsfel räknas som en tom lagring. I mitt prov fanns `a` och `b`, filen gick inte att läsa just då, och sidan
   ändrade `a`. Efteråt fanns bara `a`, och klienten fick svaret att allt gick bra. En skadad fil ger samma sak, fast fliken har
   `b` i sin kopia. Före `68f7eeb` skrevs hela kopian, så `b` klarade sig. I Windows kan ett annat program tänkas hålla filen
   låst (inte prövat). *Rättning:* vid ett läsfel, skriv inte och försök igen vid nästa sparning. Är filen skadad, skriv flikens
   hela kopia.

**Bör med i samma PR**

3. **Testet i skalet märker inte om rättningen kopplas ur.** *Allvar: medel.* Jag tog bort minnet av vad sidan började med, på
   tre ställen var för sig: vid starten, när fliken stängs och efter en ögonblicksbild. Testet i `vy-cli` var grönt alla tre
   gångerna, fast en gammal kopia då åter skrev över en ny. Den andra fliken i testet lägger bara till en ny nyckel.
   *Rättning:* låt den också ändra `k`, och lägg till ett steg efter en ögonblicksbild.

**Kan vänta**

4. **Kvoten är inte längre ett tak för sajten.** *Allvar: lågt.* Den räknas mot flikens egen kopia. 16 flikar som var och en höll
   sig inom 1 MB gav en fil på 16 MB, utan fråga till användaren. Den sjuttonde nekades först när filen skulle skrivas, och då
   har sidan redan fått svaret att det gick bra. Att neka tidigare skulle kosta någon deras text, så valet är rimligt, men det
   bör stå i specen. Har sajten redan sparat mer än en sidas kvot sparas inte heller det sidan tar bort. Så var det förut också.
5. **Den längre klockan gäller för mycket** (`vy-webb.mjs`). *Allvar: lågt.* Varje sida som importerar `dl_scene` får 30 s på
   varje anrop, också om den aldrig ritar i 3D. Den kan bara använda det till att hålla en processorkärna och grafikkortet
   upptagna längre: bränslet, huvudtråden och vad sidan når är som förut. Skälet gäller den första bilden, så 30 s till och med
   den och sedan 10 s vore nog. Sparningen när fliken lämnas (`keep`) har kvar 10 s. Den kan stoppa en sida mitt i den första
   bilden, om användaren väljer att stanna kvar.
6. **Texter.** *Allvar: lågt.*
   - `docs/webb/W4.md:34`: kolumnen heter "Utan det", men raden säger nu "sparas i webbläsaren". Utan `storage` glöms det.
   - Webbvisningens hotanalys, rad 194, säger 2 s för varje anrop utan undantag för 3D. Kommentaren vid
     `options.loadWatchdogMs` säger att den bara gäller laddningen, men den styr också 3D-klockan.
   - Övriga 10 s i `W4.md` och `served.mjs` gäller laddningen och stämmer. Inget test prövar 3D-klockan, vare sig 10 eller 30 s.
   - `docs/EXEMPEL.md:36` säger att varje sida startas på slumpade värden. Hopp 3D, Hopp med sprites och Arena har inget
     sådant test.
7. **Kvar sedan förra omgången.** *Allvar: lågt till medel.* Anteckningar, Kanban och Inställningar begär 16 KB och Ritbord 64,
   så ett stort kalkylark kan fortfarande stänga ute dem.

**Kostnad.** En sparning på huvudtråden tar 2,7 ms i stället för 1,0 vid 1 MB, och 63 i stället för 18 vid 15 MB (optimerat bygge på
den här maskinen). Kontrollsummorna räknas två gånger; en räcker.

**Bevis.** De två testerna, med och utan rättningen. I det ena lade jag tillfälligt in steg för två flikar, ögonblicksbild och
misslyckad skrivning. Filens regler prövade jag i ett eget litet program utanför projektet. `granskning.mjs`: 44 av 44 gröna.
`spec_trace.py`: 440 av 440.

**Nya beroenden.** Inga.

**Hotbild.** Ingen ny ABI-import. Fynd 4 bör in i hotbilden för lagringen. De 30 sekunderna står i webbvisningens hotanalys.

**Inte prövat.** Hela testsviten, konformanssviten, clippy, webbläsartesterna, Windows och macOS. Den andra fliken var i alla prov en
direkt skrivning med klientens sparfunktion. Fynd 5 är läst i koden. Rättningarna är förslag som jag inte har provat.

**Rekommendation.** Merge efter fynd 1 och 2, helst med fynd 3 i samma PR. Grundfelet är rättat.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat.** Testerna för lagringsfilen ligger i `vy-cli`. `spec_12_3_1_codebase_tokens` är körd och grön.
- **Fynd 2: rättat.** Går filen inte att läsa skrivs inget: fliken får felet i sin logg, minns vad sidan började med och försöker
  igen vid nästa sparning. En skadad fil får hela sidans kopia. Båda fallen finns i testet.
- **Fynd 3: rättat.** Testet i `vy-cli` har nu en andra flik som också ändrar `k`, en omladdning och ett steg efter en
  ögonblicksbild. Jag kopplade ur `seen` när fliken stängs, och testet föll. De andra två ställena är inte prövade på det sättet.
- **Fynd 4: står i SPEC-9.5.4**, med gränsen 16 MB.
- **Fynd 5: `keep` rättat**, resten kvar. Den första bilden med 3D-lagret kan komma långt efter den första med WebGL 2, och
  webbläsaren kan hålla anropet efter den. En sida som inte ritar i 3D vinner bara att få ta sin egen tråds tid.
- **Fynd 6: rättat** i `W4.md`, hotanalysen och kommentaren. Raden i `EXEMPEL.md` om slumpade värden är kvar.
- **Fynd 7: kvar.** De sidorna läser in hela värdet, så en större kvot behöver mätas mot budgeten först.
- **Kostnaden:** kontrollsumman räknas nu en gång per sparning.
