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
| Ett svar från passnyckeln spelas upp igen, eller används av en annan webbläsare | Den signerar en fråga från tjänsten som gäller en gång i två minuter **och** webbläsarens egen nyckel |
| En kopierad passnyckel | En nyckel som räknar måste ha räknat vidare |
| Någon trycker på en enhet som inte vet vem det är | Bara svar där enheten säger att den kände igen personen godtas |
| En sajt använder sitt pass hos en annan | Passet nämner den enda sajt det gäller |
| Någon ser passet i en adress | Det står efter `#`, som inte skickas till någon server, och tas bort innan sidan startar. Det gäller i två minuter, en gång, och bara för den webbläsare som bad om det: koden i passet hör till dess nyckel |
| En länk som får mig att logga in som någon annan, eller någon annan som mig | Koden i passet måste vara min egen webbläsares. Med avsändarens kod får min webbläsare ett pass den inte kan använda, och avsändaren ser det aldrig: det går till sajten det gäller, i min webbläsare |
| En länk som skickar passet någon annanstans | Vägen tillbaka är alltid till den sajt som frågan nämnde, och en sökväg som kan leda bort från den blir `/` |
| En sajt frågar i smyg | Ingen sajt når tjänstens svar från sin egen sida, `/logga-in` kan inte ligga i en annan sida (`frame-ancestors 'none'`), och första gången frågas personen. Ett ja räknas först efter 0,7 s |
| Ett pass används som intyg eller certifikat, eller tvärtom | Var sak signeras med sin egen etikett (`vy_id::tag`), och ett pass har sina egna första byte |
| Den som lånar datorn lägger till en egen passnyckel och kommer tillbaka | Lägga till, ta bort och ta bort kontot kräver en inloggning under de senaste tio minuterna, alltså personens passnyckel igen |
| Personen låser ut sig | Den sista vägen in går inte att ta bort, och sidan ber om en andra passnyckel |
| Någon har fått en webbläsare inloggad | `/konto` visar alla, och loggar ut en eller alla andra |
| Någon gissar koden som ger programmet kontot, eller lurar till sig den | Åtta tecken, tio minuter, en gång, och fem fel avslutar den. Den ges bara till en webbläsare som loggade in nyss, som redan kan lägga till en passnyckel eller ta bort kontot. Koden står med namnet, och sidan säger att den skrivs i VyberWeb |
| Någon har användarens lösenord, eller filen med identiteten från hens dator | Den som har en passnyckel loggar in på `/konto`, trycker "Byt lösenord" och väljer ett nytt i VyberWeb. Kontot får en ny identitet, så den stulna är ingens, på sajten som har kontona genast och hos andra inom sju dagar, när certifikatet går ut. Alla andra webbläsare loggas ut |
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

## Test som bevisar begränsningen

- `crates/vy-id/src/passkey_tests.rs` (`spec_7_2_11_*`, `spec_7_2_12_*`): fel adress, fel ändamål, inbäddad
  sida, utan igenkänning, återspelad fråga, en annan webbläsares nyckel, räknaren, namnet som hålls, tio
  minuter, den sista vägen in, ett nytt lösenord; passet för en annan sajt, en annan kod, två gånger, för
  sent, under fel nyckel och som certifikat.
- `spec_7_2_7_a_site_makes_its_own_web_issuers_key` och `webb_tests.rs` (`vy-serve`): nyckeln, sidorna och
  deras säkerhetshuvuden.
- `spec_7_2_12_a_site_takes_accounts_without_being_told_to` (`vy-dev`): `www.vyber.se` av sig självt, en
  annan tjänst, och `nej`.
- `tools/webb-prov/test/konto.mjs`, i Chrome med en virtuell passnyckel: konto, två sajter, en fråga, ett
  gammalt pass, nej, fel adresser, en andra passnyckel, utloggning och ett borttaget konto.
- `tools/webb-prov/test/served.mjs`: koden från VyberWeb, på samma inloggningssida.
