# Hotanalys: att logga in i webbläsaren, och en inloggning för alla sajter

Gäller SPEC-7.2.7, SPEC-7.2.11 och SPEC-7.2.12: `/logga-in` och `/konto`, passnycklarna och passet mellan
sajter. Ingen ny import och ingenting nytt i klienten VyberWeb: det är ID-tjänsten, webbvisningen och de
sajter som tar tjänstens konton.

## Vad

En person gör ett konto, eller loggar in, i en webbläsare med en passnyckel. En annan sajt skickar dit
webbläsaren och får den tillbaka inloggad. Personen svarar ja en gång för varje sajt. Den som gör sajten
ställer inte in något.

## Vem kan missbruka

- **En sida som ser ut som inloggningen** och vill ha något att logga in med.
- **En sajt som tar kontona** och vill bli personen på en annan sajt, eller hos tjänsten.
- **En sajt som vill veta vem någon är** utan att få ett ja.
- **Den som skickar en länk** och vill att mottagarens inloggning ska hamna hos avsändaren, eller tvärtom.
- **Den som ser adresser**: loggar, tillägg, historik, någon bredvid.
- **Den som sitter vid en öppen dator** en stund.
- **Den som stjäl en fil** från tjänsten.
- **En bot** som vill ta alla namn eller fylla tjänsten.

## Hur begränsas det

| Hot | Begränsning |
| --- | --- |
| En falsk inloggningssida ber om lösenordet | Det finns inget att skriva: inget lösenord till Vy-ID skrivs i en webbläsare. En passnyckel används av webbläsaren bara på den adress den gjordes för, och tjänsten prövar dessutom vilken adress webbläsaren säger att det var |
| Ett svar från passnyckeln spelas upp igen, eller används av en annan webbläsare | Den signerar en fråga från tjänsten som gäller en gång i två minuter **och** webbläsarens egen nyckel, och begäran är signerad med den nyckeln, så ingen loggar in någon annans webbläsare |
| Två konton i samma webbläsare: det ena tas bort från det andras sida, eller får dess assistent | När sidan ber om passnyckeln igen godtas bara kontots egna, och varje begäran säger vilket konto sidan visar. Har någon annan loggat in under tiden händer ingenting |
| En kopierad passnyckel | En nyckel som räknar måste ha räknat vidare |
| Någon trycker på en enhet som inte vet vem det är | Bara svar där enheten säger att den kände igen personen godtas |
| En sajt använder sitt pass hos en annan | Passet nämner den enda sajt det gäller |
| Någon ser passet i en adress | Det står efter `#`, som inte skickas till någon server, och tas bort innan sidan startar. Det gäller i två minuter, en gång, och bara för den webbläsare som bad om det: koden i passet hör till dess nyckel |
| En länk som får mig att logga in som någon annan, eller någon annan som mig | Koden i passet måste vara min egen webbläsares. Med avsändarens kod får min webbläsare ett pass den inte kan använda, och avsändaren ser det aldrig: det går till sajten det gäller, i min webbläsare |
| En länk som skickar passet någon annanstans | Vägen tillbaka är alltid till webbvisningen på den sajt som frågan nämnde, som tar bort passet ur adressen. En annan sökväg är ingen fråga alls |
| En sajt frågar i smyg | Ingen sajt når tjänstens svar från sin egen sida, `/logga-in` kan inte ligga i en annan sida (`frame-ancestors 'none'`), och första gången frågas personen |
| Ett dubbelklick på en annan sida blir ett ja här | Ja-knappen är av tills frågan har synts i 0,7 s i ett fönster som används. Tiden börjar om när fönstret döljs, täcks så att det tappar fokus, eller ändrar storlek |
| En länk till inloggningen som leder till en falsk sajt, också för den som säger nej | Ett nej stannar på tjänstens sida, med en länk tillbaka |
| Ett pass används som intyg eller certifikat, eller tvärtom | Var sak signeras med sin egen etikett (`vy_id::tag`), och ett pass har sina egna första byte |
| Den som lånar datorn lägger till en egen passnyckel eller en publiceringsnyckel och kommer tillbaka | Lägga till, ta bort och ta bort kontot, godkänna en assistent och göra en nyckel kräver en inloggning alldeles nyss (en minut, eller tio för ett konto utan passnyckel), alltså personens passnyckel igen. `/_vy/sidor/open`, som VyberWeb använder, tar inte emot en webbläsares certifikat alls |
| Den som en gång fick sin webbläsare godkänd på `koppla` lägger till en egen passnyckel | Den räknas på `koppla` i VyberWeb, och därifrån tar ägaren bort alla passnycklar och webbläsare med ett tryck, hur gamla de än är: det kan bara den som har identiteten. Den loggar in igen tills någon gör det, eller byter lösenord. **Den som godkänner någon annans kod ger bort mer än 30 dagar**, och sidan säger det innan |
| Någon annan har personens lösenord eller en nyckel | Ett nytt lösenord avslutar varje webbläsare, passnyckel, session, publiceringsnyckel och assistent. Går det inte att skriva ner säger servern det |
| En server som dör mitt i ett borttaget konto | När den startar tar den bort det som hör till konton som är borttagna |
| Personen låser ut sig | Den sista vägen in går inte att ta bort, och sidan ber om en andra passnyckel |
| Någon har fått en webbläsare inloggad | `/konto` visar alla, och loggar ut en eller alla andra |
| Någon gissar koden som ger programmet kontot | Åtta tecken, tio minuter, en gång. Tio fel från en adress får den att vänta en timme; koden är kvar, så ingen avslutar någon annans genom att gissa. Den slutar gälla när webbläsaren den visades i loggas ut och när lösenordet byts |
| Den som har fått en webbläsare godkänd på `koppla`, eller lånar en, tar hela kontot med koden | Har kontot ett lösenord ges koden bara efter en inloggning med en passnyckel som har varit kontots i ett dygn. En webbläsare som är kopplad med en kod får den aldrig, inte heller med en passnyckel den själv nyss har lagt till: personen har ett dygn på sig att se den på `koppla` eller `/konto`, eller att byta lösenord, och då är den borta. Har kontot inget lösenord räcker en inloggning under den senaste minuten: alltså kontots passnyckel |
| Den som sätter sig vid en dator där någon just har loggat in, eller har fått en webbläsare godkänd, lägger till en egen passnyckel och tar bort personens | Har kontot en passnyckel frågas den om igen när det har gått en minut. En passnyckel som är yngre än ett dygn tar inte bort en som är äldre än den själv, och inte ett konto som har ett lösenord. En borttagen passnyckel loggar ut de webbläsare som kom in med den |
| Någon har användarens lösenord, eller filen med identiteten från hens dator | Den som har en passnyckel loggar in på `/konto`, trycker "Byt lösenord" och väljer ett nytt i VyberWeb. Kontot får en ny identitet, så den stulna är ingens, på sajten som har kontona genast, och hos andra sajter och i Brevs relä inom sju dagar, när certifikatet går ut. Alla andra webbläsare loggas ut, och sessionerna för det sidor sparar avslutas |
| `passkeys` stjäls | Den har bara publika halvor |
| Bottar tar namn | Ett namn i taget och webbläsare, högst åtta på en gång från en adress, och tjänstens vanliga gränser per minut. **Det stoppar inte den som har många adresser och tid**; det gjorde inte lösenorden heller |
| Webbutfärdarens nyckel | Servern gör den själv, i en fil som bara den läser, bredvid `issuer.key`. Den gäller bara hos sajten som gjorde den |

## Det som inte begränsas

- **En sajt som har fått ett ja har namnet och kontonumret för alltid.** Numret är detsamma på alla sajter
  som tar tjänstens konton, och namnet är unikt, så två sajter kan se att det är samma person. Frågan
  säger det.
- **Ett borttaget konto, eller ett nytt lösenord, avslutar inte en annan sajts inloggning.** Den tar slut
  inom 30 dagar, eller när man loggar ut där. Alternativet är att varje sajt frågar tjänsten hela tiden,
  och då vet tjänsten vad alla gör.
- **`www.vyber.se` är det alla litar på.** Den som tar över den servern är vem som helst på alla sajter
  som tar dess konton. Det är priset för att ingen ska behöva ställa in något; en sajt som inte vill
  det har `VY_ID_TRUST=nej` eller sin egen tjänst.
- **Försvinner kontots enda passnyckel är kontot borta**, om man inte har tagit in det i VyberWeb med ett
  lösenord. Det finns ingen e-post att återställa med.
- **En webbläsare med ett elakt tillägg** ser allt som sidan ser.
- **Att byta lösenordet med en kod tar inte bort passnycklarna**, för det är en av dem som gör det. En främmande som
  har funnits i mer än ett dygn är kvar tills personen tar bort den på samma sida. Den visar bara när var och en
  lades till. Ett nytt lösenord med `vy-cli id password` tar bort alla.
- **Vilken passnyckel en webbläsare kom in med** finns bara i minnet. Efter en omstart loggar en borttagen passnyckel
  inte ut sin webbläsare; det gör `/konto` och `koppla`.
- **Dör servern precis när lösenordet har bytts** kan kontots publiceringsnycklar vara kvar efter omstarten. De syns
  och tas bort på `/bygg`.
- **Den som driver tjänsten kan stänga ett kontots sidor men inte dess inloggning.**
- **Den som har väldigt många adresser** (ett helt IPv6-nät av storleken /48) kan göra tjänsten upptagen för andra,
  och ta namn. Det var så förut också (granskning 0065).

## Test som bevisar begränsningen

- `crates/vy-id/src/passkey_tests.rs` (`spec_7_2_11_*`, `spec_7_2_12_*`): fel adress, fel ändamål, inbäddad
  sida, utan igenkänning, återspelad fråga, en annan webbläsares nyckel, räknaren, namnet som hålls, tio
  minuter, den sista vägen in, ett nytt lösenord; passet för en annan sajt, en annan kod, två gånger, för
  sent, under fel nyckel och som certifikat.
- `spec_7_2_7_a_site_makes_its_own_web_issuers_key` och `webb_tests.rs` (`vy-serve`): nyckeln, sidorna och
  deras säkerhetshuvuden.
- `spec_7_2_12_a_site_takes_accounts_without_being_told_to` (`vy-dev`): `www.vyber.se` av sig självt, en
  annan tjänst, och `nej`.
- `review_0206_*` i `passkey_tests.rs` och `connect_tests.rs`: en annans passnyckel, ett annat konto i samma
  webbläsare, en förfalskad inloggning, en webbläsares certifikat hos `open`, vad ett nytt lösenord avslutar
  och en omstart mitt i en borttagning.
- `tools/webb-prov/test/konto.mjs`, i Chrome med en virtuell passnyckel: konto, två sajter, en fråga, ett
  gammalt pass, nej, en fråga som inte har synts, någon annan som loggar in medan sidan visar ett konto, fel adresser, en andra passnyckel, utloggning och ett borttaget konto.
- `tools/webb-prov/test/served.mjs`: koden från VyberWeb, på samma inloggningssida.
