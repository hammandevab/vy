# PR #110 – vyber.se som koppling för assistenter (steg 3)

Granskat: `07b2981`, åtta commits ovanpå `4f39247` (main). Jag skrev inte koden.

**Vad ändrades.** En assistent i claude.ai, ChatGPT eller Claude Code kan bygga en sida på vyber.se,
se en bild av den och publicera den åt en människa. Människan godkänner assistenten en gång i
VyberWeb, på sidan `koppla`, med en kod på åtta tecken. `publicera` listar assistenterna och tar bort
dem.

**Spec-id som berörs.** Inga. `SPEC.md`, det frysta och `vy-abi` är orörda.

**Risk.** För första gången får andras program göra saker i en människas namn på sajten. Ett fel kan
låta någon publicera på en annans adress, eller låta vem som helst med ett konto stoppa vyber.se.
Kopplingen har ingen egen strömbrytare: den slås på av sig själv där byggtjänsten är på.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Inloggningen | **Håller, utom fynd 2.** Koden går bara till en adress som assistenten har registrerat, och går inte att byta in utan assistentens hemlighet (PKCE). En kod som används två gånger tar bort assistenten. En kopplad webbläsare kan inte godkänna. |
| Ett konto når aldrig ett annats | **Håller.** Jobb, sidor och värd tas från token, aldrig ur anropet. |
| Hemligheter | **Håller.** Bara SHA-256 av varje token på disken. Loggen har metod, väg, status och längd. |
| Tak och tidsgränser | **Finns, men räcker inte:** fynd 1 och 3. |
| 404 när det är avstängt | **Håller**, på alla sex vägarna. På en användares egen värd finns kopplingen inte heller (404, eller 405 för `POST`). |

**Bevis.**

- `tests/mcp.rs`: 8 av 9 gröna i första körningen, den nionde är fynd 1. CI är grön.
- Jag tog bort åtta skydd, ett i taget. Testerna fångade sex: webbläsarens certifikat, PKCE, återanvänd
  kod, assistentens id vid förnyelse, nytt lösenord och andras jobb. Två fångades inte: fynd 5.
  Ett nionde, ägarkollen medan ett anrop väntar på ett jobb, fångades inte heller, men gör ingen skada:
  nästa kontroll nekar ändå.
- Fynd 1–4 är körda med kastade tester mot en riktig server på den här maskinen. Allt är återställt.

**Nya beroenden.** Inga.

**Hotbild.** Ny: `hotanalys-mcp-koppling.md`. Den stämmer med koden utom i punkt 2 (fynd 2) och punkt 6
(fynd 1 och 3).

## Ska rättas före merge

**1. En ny anslutning kan bli stående i 30 sekunder, och ett nytt test faller ibland av det.**
`a_body_that_never_comes_holds_no_worker` (`tests/mcp.rs:1448`) föll i 15 av 400 körningar. Felet är
äldre än PR:et och sitter i HTTP-biblioteket (`vendor/tiny_http/src/util/task_pool.rs:72`): kommer två
anslutningar tätt och bara en tråd är ledig, får den andra vänta tills någon annan är klar. Långsamma
klienter kan alltså fördröja andra besökare på hela sajten. Rättning: jämför med köns längd,
`<= queue.len()` i stället för `== 0`. Med den raden föll 0 av 400. Skriv in den i `VY.md`.

**2. En tjuv kan behålla en stulen förnyelsetoken utan att det märks**
(`crates/vy-serve/src/sidor/assistants.rs:398`). En ersatt token godtas en gång till inom en minut.
Används den då av en tjuv glöms ägarens nya token bort i stället för att räknas som ersatt. I mitt prov
fick ägaren sedan bara "not known here", medan tjuvens token fortsatte att gälla och gick att förnya.
Tjuven måste träffa rätt minut, men PR-texten och hotanalysen lovar att detta avslutar assistenten.
Rättning: minns också den token som hoppades över, och ta bort assistenten om den dyker upp.

**3. Ett enda konto kan ta flera gigabyte minne** (`crates/vy-serve/src/mcp.rs:68`, `:532` och `:566`).
Ett anrop får vara 17 MB och tolkas som JSON i sin helhet, och sedan kopieras parametrarna. Ett anrop
på 16 MB med bara nollor tog processen till omkring 0,66 GB. Fyra samtidiga från samma konto, som är
tillåtet, tog den till 2,4 GB. Sexton, sajtens tak, blir omkring 10 GB (räknat, inte mätt). Byggvägen i steg 2
tar 0,4 GB och släpper bara fram ett bygge per konto. Rättning: kopiera inte, och ge stora anrop samma
tak som steg 2, ett per konto och fyra i hela sajten.

## Kan vänta

**4. En länk till vyber.se kan skicka vidare till vilken sajt som helst** (`mcp/oauth.rs:615`). Vem som
helst får registrera en adress, och en felaktig begäran skickar då besökaren direkt dit, utan en
fråga. Det passar den som vill lura någon med en länk som börjar med www.vyber.se. Visa felet på
sajtens egen sida i stället. Rätta gärna innan kopplingen annonseras.

**5. Två skydd saknar test** (`mcp/oauth.rs:807` och `:810`): att koden byts in av samma assistent och
med samma adress. Utelämnas de godtas bytet ändå; PKCE skyddar.

**6. Mindre saker.**

- `state` har ingen längdgräns (`mcp/oauth.rs:674`): 2 MB godtogs, från vem som helst, och ligger i
  minnet i tio minuter.
- Fyra konton med fyra långsamma anrop var fyller sajtens sexton platser, och då får alla andra 503
  (läst, inte provat).
- `webb-code` svarar olika för en rätt och en fel kod innan intyget är prövat (`mcp.rs:713`). Med 40
  bitar i koden går det inte att utnyttja, men pröva intyget först.
- `koppla` har rubriken "Koppla en webbläsare" och fältet "Koden från webbläsaren" även för en
  assistent.

**Kvarstående risk, känd:** den som luras att skriva in någon annans kod ger bort rätten att publicera.
`koppla` varnar och säger om koden kom från ett annat nätverk. Det är ägarens beslut från den
20 december.

## Inte prövat

claude.ai, ChatGPT och Claude Code mot den riktiga sajten, och Railways mellanserver: den kan ha egna
gränser som mildrar fynd 1 och `state`. Jag vet inte om byggtjänsten redan är på i drift. Är den det
slås kopplingen på när det här PR:et driftsätts.

**Rekommendation.** Merge efter fynd 1–3.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat** som föreslaget, och inskrivet i `VY.md` (punkt 9). `a_body_that_never_comes_holds_no_worker` föll
  0 av 150 gånger efteråt.
- **Fynd 2: rättat.** Sajten minns varje token som hoppades över, högst 32 per assistent, också efter en omstart. Dyker en
  upp avslutas assistenten. Testet provar också en tjuv som "tappar" svar med flit för att få ägarens token glömd.
- **Fynd 3: rättat på tre sätt.** Parametrarna kopieras inte. Ett anrop över 1 MiB räknas för sig: ett per konto och fyra i
  hela sajten. Och ett anrop med fler än 100 000 värden vägras innan det tolkas, så nollorna i provet kommer inte dit.
- **Fynd 4: rättat** i PR:en efter #148. Ett fel innan någon godkänt något sägs på sajtens egen sida, med en länk tillbaka. Bara ett
  program på den egna datorn skickas svaret direkt.
- **Fynd 5 och 6: kvar.**
