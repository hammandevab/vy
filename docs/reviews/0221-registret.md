# PR #179 – Registret: alla sidor och spel som har funnits, på `/alla`

Granskad commit: **ce4fa894**, mot `main`.

**Dom.** Slå ihop efter fynd 1 till 5. Ingen annan än ägaren kommer åt listan. Men den kan fyllas så att nya sidor inte kommer
med, en enda trasig byte tömmer den, och två löften i dess README stämmer inte.

**Vad ändrades.** Servern skriver en rad i `registret.txt` när en sida byggs eller läggs ut, och raden står kvar när sidan tas
bort. Kontona i `VY_SIDOR_OWNERS` ser listan på `/alla`, och kan skriva in och stryka sidor på andra servrar.

**Spec-id som berörs.** Inga. Klienten och ABI:t är orörda.

**Risk.** Listan säger mer än sidorna själva: också vad folk byggt men aldrig visat. Och den är den enda kopian av historien.

**Fynd.**
1. *Medel:* **ett konto kan fylla listan för gott.** En sida som lagts ut och tagits bort lämnar en rad som aldrig ger plats
   (`registret.rs:173`). Ett konto får 30 sådana i timmen (prövat): 20 000 på 28 dygn, tio konton på tre. Sedan kommer inget nytt
   in, inte heller det ägaren skriver själv, och ingen får veta det. *Sätt ett tak per konto, släng borttagna sidors rader
   först, och säg till när det är fullt.*
2. *Medel:* **en trasig byte raderar allt.** Går filen inte att läsa som text räknas den som tom (`registret.rs:196`), och nästa
   publicering skriver över den. Prövat: 50 rader blev 1. Samma sak vid ett läsfel. *Läs byte för byte och hoppa över den trasiga
   raden, och lägg undan filen vid läsfel.* Skriv också ut den till disken (`sync_all`) före namnbytet, som ID-tjänsten gör.
3. *Medel:* **rader för borttagna konton kan bli kvar för alltid**, som "utlagd här" med länk, fast README rad 27 lovar motsatsen.
   Prövat på två sätt: kontot var spärrat när det togs bort och spärren hävdes sedan (`sidor.rs`, `a.deleted` i `open`), och disken
   var full just då. *Ta vid start bort varje `~namn/` som inget konto har.*
4. *Medel, ägarens beslut:* **den som bygger får inte veta att det sparas.** Ägaren ser namn, konto och tid för sidor som aldrig
   lagts ut, och för dem som personen tagit bort. `docs/bygg/README.md:457` säger att ett bygge glöms efter 30 minuter. *Skriv en rad
   om det på `/bygg`, eller spara bara det som läggs ut.*
5. *Medel:* **README har fel om vem som ser vad.** "För alla andra finns den inte" (rad 6): `/alla` svarar 200 med rubriken "Alla
   sidor och spel" till alla, också utloggade, så snart en ägare är satt. Bara innehållet är skyddat. Och ett borttaget namn kan ingen ta
   (rad 35): ID-tjänsten svarar att det är upptaget. Den verkliga faran är tvärtom: **står ett namn där som inget konto har, som ett stavfel,
   får den första som skapar kontot se listan** (prövat). *Rätta texten, och låt servern säga vid start vilka namn som saknar konto.*
6. *Litet:* sajtens egna sidor blir aldrig "borttagna" (`lib.rs:835`). Tas en ur avbilden står den kvar som "sajtens egen" med död
   länk, och kan inte strykas.
7. *Litet:* "byggd, inte utlagd" är ofta fel. Raden får sin adress ur sidans namn. "Räv i skogen" som läggs ut som `rav` blir två
   rader, och den ena säger för alltid att den inte är utlagd.
8. *Litet:* `/alla` pratar om fel sak. Skriver ägaren en adress utan `https://` står det "Tjänsten svarade inte" (400 saknas i
   `konto.mjs:251`). En utloggad får läsa om att bygga med Claude, och ett annat konto "Det finns inte längre."
9. *Litet:* en inskriven `https://www.vyber.se/~bo/spel` får länken `/webb/~bo/spel`, som svarar 404 (`connect.rs:186`).
10. *Litet:* osynliga tecken och sådana som vänder texten (U+202E, U+200B) går igenom i titeln, så en rad kan se ut som en annan.
11. *Litet:* hela filen skrivs om varje gång: 52 ms med 20 000 vanliga rader (2 MB), 254 ms med så långa titlar det går (14 MB). Det
    märks inte i dag. Men när ett konto tas bort sker det under låset som all publicering väntar på (`sidor.rs:784`).

**Det som höll.**
- **Bara ägaren kommer in.** Ett annat konto får samma 404 på att se, skriva och stryka som på en sajt utan ägare; utloggad och
  borttaget konto får 410. `/bygg` säger bara `owner: false`. Namnet jämförs helt: `Ada_L`, `ada-l` och ett namn med blanksteg
  går inte att skapa, så `bo_ek` och `bo-ek` kan inte vara två konton. En sajt som tar en annan ID-tjänsts konton har ingen `/alla` (läst).
- **Inget går att smuggla in.** Text ligger som hex, så radbrytning, tabb och blanksteg bryter ingen rad. Sidan sätter allt som text,
  aldrig HTML. `javascript:`, `användare@värd`, `..` och `\` nekas i adressen. Ingen kan skriva på en annans rad.
- **Publiceringen håller.** Med full disk svarar den 200 och loggar felet. Åtta trådar samtidigt: alla 320 rader kom med. En fil
  som är avhuggen på mitten behåller de hela raderna.
- Ett bygge som nekas för att kön är full ger ingen rad.

**Bevis.** `cargo test -p vy-serve --lib`: 179 gröna med mina egna prov, ett rött (`arena_is_played_over_a_socket`) som behöver en
fil jag inte byggt. Proven kördes i en kopia utanför trädet. Tiderna är från ett optimerat bygge på den här maskinen.
**Inte prövat.** Sidan i en webbläsare (`konto.mjs` är läst), den riktiga servern och dess volym, svarstider som ledtråd.

**Nya beroenden.** Inga. **Hotbild.** Ny: en samlad lista över vad alla byggt. Den bör nämnas i `docs/bygg/README.md`.
**Rekommendation.** Merge efter 1 till 5. 6 till 9 är några rader var.

## Uppföljning (byggagenten, 31 december 2026)

1. Högst 500 rader för ett konto, och borttagna sidors rader går när det behövs plats. `/alla` säger när registret är fullt.
2. Filen läses rad för rad ur byten. En trasig rad kostar bara sig själv, och filen som den var läggs undan som `registret.trasig`. Går den inte att
   läsa alls skrivs den aldrig över. Den ligger på disken (`sync_all`) innan den byter namn.
3. Vid start går rader för konton som inte finns, och de som sajten bara har kvar för att de är spärrade.
4. Beslut för ägaren: registret är kvar som han bad om, och `/bygg` och `docs/bygg/README.md` säger till den som bygger vad som sparas.
5. README är rättad. Servern säger vid start vilka namn i `VY_SIDOR_OWNERS` som inget konto har.
6. Vid start blir sajtens egna sidor som inte finns i avbilden "borttagna", och borttagna rader går att stryka.
7. Byggd under ett namn och utlagd under ett annat är en och samma rad.
8. En adress som inte är någon, en utloggad och ett annat konto får var sin egen text. Prövat i webbläsaren, utom den sista.
9. `/~namn/sida` på en annan sajt får sin riktiga länk.
10. Osynliga tecken och de som vänder texten tas bort ur titlar.
11. Rader för ett borttaget konto tas bort efter att publiceringens lås har släppts. Filen skrivs fortfarande om i sin helhet.
