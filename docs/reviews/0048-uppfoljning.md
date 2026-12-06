# Uppföljning av granskning 0048 – rättningarna

Granskat: `1e661f9..cb94fec` på `obekraftad` (`c38d045` spec, `e68813c` kod, `6f078c3` guldbild,
`cb94fec` dokument). Jag har inte ändrat något i arbetskopian.

Rättningarna gör det de säger. Alla tolv fynd är åtgärdade: åtta håller helt och fyra delvis.
Inget av det som står kvar är en säkerhetsbrist. Grindarna är gröna, 24 av 24. Jag planterade 20
fel i hämtningen och policyn, ett i taget, och repots egna tester fångar alla 20. Förra gången
fångade de 9 av 15. Kvar finns två saker:
- den kortaste formuleringen av frågan säger inte att utgivaren är obekräftad, fast SPEC-7.4.7
  kräver det (U1);
- några texter säger fortfarande det som gällde före rättningen (U3).

**Rekommendation: Merge.** U1 och U3 kan rättas efteråt; det är små ändringar.

| Fynd | Bedömning |
| --- | --- |
| 1. 0.4.0 och den publika servern | **Håller delvis.** Hotanalysen, `docs/multiplayer/README.md`, `hotanalys-rum.md`, instruktionerna och noteringen säger nu att 0.4.0 kan spela med ett klick på `net` genom bristen, och Arenas ruta säger inte längre åt någon att klicka. `README.md:22` är däremot orörd och säger att Vy frågar, vilket ingen släppt Vy gör (U3). |
| 2. Oläslig post räknades som ingen post | **Håller.** `DnsUnreadable` ger skäl men ingen fråga. Mina tre poster från förra gången ger nu det skälet, och testet täcker versaler, saknat mellanslag, citattecken, en annan nyckel och en tom nyckel. Kantfall finns kvar (U2). |
| 3. Tre löften utan test | **Håller.** Alla tre fel jag planterade igen (ogiltig logg släpps igenom, logghuvud sparas, efterträdare sparas) fälls nu av repots tester. |
| 4. Inget prov hela vägen | **Håller.** `spec_7_4_7_from_the_fetch_to_a_request` går från `page::load` genom frågan. Före ja ger anropet `E_DENIED`, efter ja ger det 200, och en annan värd ger `E_ORIGIN`. Testet kör på en annan port än standardporten, och det fäller ett `page.rs` som tappar nyckeln (läst). |
| 5. Lokala filer | **Håller.** Testet öppnar `widgets` och kräver att listan med knappar inte är tom. |
| 6. Svaret under ett id på 64 bitar | **Håller.** Scopet är nu `origin#<64 hextecken>`, och SPEC-7.4.7 säger "hela nyckeln". Hotanalysens punkt 7 talar fortfarande om "nyckel-id:t" (U3). |
| 7. `VY_KEY` | **Håller delvis.** Villkoret står i hotanalysen och i `docs/multiplayer/README.md`. Men `Instruktioner.txt:161` lovar fortfarande "frågan kommer bara första gången", och "Efter granskningen" säger "Utfallet står sist på sidan", fast inget utfall står där (U3). |
| 8. Frågan nämner inte servern och klipps | **Håller delvis.** Värden nämns, och formuleringen väljs efter bredden. Den kortaste säger dock inte "obekräftad" (U1), och `docs/multiplayer/README.md:22` citerar den gamla frågan (U3). |
| 9. Samma skäl för förfalskad sida | **Håller.** Det grövre skälet visas, och testerna kräver `KeyNotPublished`, `BadSignature`, `NotInLog` och `LogInvalid`. Ingen väg till tillit har ändrats: ändringen ligger bara i grenen för saknad post. |
| 10. Knappar som slutat fungera, gamla "tillåt" | **Håller.** Det står i noteringen och i hotanalysen. |
| 11. `vy://` som egen origin | **Håller.** För en obekräftad sida räknas bara `https://` med sidans värd och port. `own_origins[1]` är alltid `https://<värd[:port]>`. Att betrodda sidor är oförändrade står i texten. |
| 12. Kommentarerna i `policy.rs` | **Håller.** |

## Nya fynd

### U1. Den kortaste formuleringen säger inte att utgivaren är obekräftad – bör rättas

**Var.** `crates/vy-shell/src/chrome.rs:189` ("Tillåt nät till sidans server?"), valet på rad 1042–1048, och kommentaren på rad 173.

**Vad.** SPEC-7.4.7 säger att klienten "säger att utgivaren inte är bekräftad". Den fjärde
formuleringen gör inte det. Kommentaren hävdar att en kortare formulering bara stryker sådant som
adressfältet redan säger. Men i ett smalt fönster visar adressfältet bara "begränsat läge", utan
skäl, och inte "obekräftad utgivare".

**Scenario.** Ett fönster eller en sidyta som är smalare än omkring 490 px men minst 320 px. Det
gäller till exempel med devtools öppna i ett litet fönster. Användaren ser bara "Tillåt nät till
sidans server?". Under omkring 375 px kortas också den. Måtten är uppmätta med samma typsnitt,
DejaVu Sans 13 px, i PIL och inte i klientens egen textmotor. I testet syns det vid 320.

**Hur säker.** Läst; måtten är troliga.

**Förslag.** Låt den kortaste formuleringen behålla ordet, till exempel "Obekräftad: tillåt nät
till sidans server?". Kräv i testet att varje formulering innehåller "bekräftad".

### U2. Andra felskrivna poster räknas fortfarande som tystnad – smått

**Var.** `crates/vy-proto/src/fetch.rs:1444` (`looks_like_vy_record`).

**Vad.** Jag körde dessa poster (`review_edge_records` i kopian). Alla gav `DnsNoRecord` och en fråga:
- typografiska citattecken (“…”);
- bara ett inledande `"`;
- enkla citattecken (`'…'`);
- ett BOM-tecken först;
- `v = vy1; …`;
- dubbla par citattecken.

Det stämmer med specens ordalydelse ("ett par citattecken"), men inte med dess skäl: ägaren har
sagt något. `v=vy10` och `v=vy1 ; k=` räknas som en post och ger ingen fråga, och `v=vy2` räknas
som tystnad. Båda delarna är rätt enligt specen.

**Hur säker.** Kört.

**Förslag.** Räkna varje post som innehåller `vy1` efter `v=`, oavsett skiftläge och blanksteg och
var den står, som en post. Det är enklare och strängare. Alternativt lämnas det som det är och
skrivs in bland det som inte begränsas.

### U3. Texter som säger det som gällde före rättningen – smått

- `README.md:22`: "från den publika Railway-adressen frågar Vy först". Ingen släppt Vy gör det, och 0.4.0 spelar genom bristen.
- `docs/multiplayer/README.md:22`: citerar den gamla frågan ("Får sidan kontakta sin egen server?").
- `docs/reviews/hotanalys-obekraftad-nyckel.md:103`: "Nyckel-id:t som svaret sparas under". Det är nu hela nyckeln.
- `tools/windows_prov/Instruktioner.txt:161`: "frågan kommer bara första gången", utan villkoret om `VY_KEY`.
- `docs/reviews/0048-obekraftad-nyckel.md:369`: "Utfallet står sist på sidan". Inget utfall står där på `cb94fec`.
- `docs/reviews/0048-obekraftad-nyckel.md:370` och `hotanalys-obekraftad-nyckel.md:108`: "förblir en fråga" och "alltid en fråga". Under omkring 375 px kortas den sista formuleringen, så frågetecknet kan falla bort. Se också U1.

**Förslag.** Rätta raderna.

### U4. En logg som inte kan hämtas visas som "nyckelloggen är ogiltig" – smått

**Var.** `crates/vy-proto/src/fetch.rs:1337` (`?` på `logged_keys`) och `1406` (en annan status än 200 eller 404 blir `LogInvalid`).

**Vad.** Före rättningen visade en sida på Railway "nyckeln saknas i DNS" när `/.well-known/vy-log`
tillfälligt svarade 502 eller inte gick att nå. Nu visar den "nyckelloggen är ogiltig". Ingen
fråga ges i något av fallen, så det som beviljas är detsamma. Betrodda sidor har haft samma text
för samma fel hela tiden.

**Hur säker.** Läst.

**Förslag.** Skilj ett fel vid hämtningen från en logg som inte håller, med en egen text som
"nyckelloggen kunde inte hämtas". Det kan också vänta.

## Vad jag gjorde

**Läst.** Hela diffen `1e661f9..cb94fec` och avsnittet "Efter granskningen". Specens nya mening.
`trust`, `confirmed_in_dns`, `unconfirmed`, `looks_like_vy_record` och `Fetched::grants`. I fönstret
`question`, `wordings` och `draw_dialog`, de nya testerna, och Arenas ruta. Den översta delen av
repots `0048-obekraftad-nyckel.md` är byte för byte min sida.

**Kört.** Grindarna på `cb94fec` kördes av grindskriptet i arbetskopian, och jag läste utfallet:
24 av 24 gröna, och de sex testerna för 7.4.3 och 7.4.7 är gröna. Min kopia `/tmp/review3/ws`
byggdes om från `cb94fec`. Där gick repots 36 tester i `vy-proto` och mina 6 prov, och sedan
planterade jag 20 fel med `/tmp/review3/faults/plant2.py`:
- 12 från förra gången som fortfarande gäller;
- `looks_like_vy_record` avstängd, skiftlägeskänslig, eller utan citattecken;
- egen origin som tar med `vy://`, som jämför bara början av strängen, eller som struntar i porten;
- svaret sparat under nyckel-id:t;
- det grövre skälet bortkastat.

Repots tester fäller alla 20.

**Uppmätt.** Formuleringarnas bredd mättes med PIL och DejaVu Sans 13 px. Den första formuleringen
med Railways värdnamn kräver omkring 1 010 px, så den syns precis i standardfönstret (1 024).

**Inte kört.** Fönstrets tester med planterade fel (bygget ryms inte), Windows och Railway.
