# Hotanalys: vyber.se som koppling för assistenter (bygg steg 3)

Skriven av byggagenten när koden var byggd (grenen `bygg-mcp`, ovanpå `bygg-server`), efter
ägarens beslut den 20 december 2026: vägen på sajten, `https://www.vyber.se/_vy/mcp`, och
inloggningen med en kod som godkänns i VyberWeb på sidan `koppla`. Steg 3 lägger ingen ABI-import
till och ändrar ingenting i klienten. Det är första gången sajten släpper in någon annans program
(claude.ai, ChatGPT, Claude Code) att göra något i en människas namn, och första gången sajten är
en auktoriseringsserver.

## Vad

**En MCP-server i `vy-serve`** (`crates/vy-serve/src/mcp.rs`), på `/_vy/mcp` på sajtens egen värd,
över Streamable HTTP: ett JSON-RPC-meddelande per `POST`, ett JSON-svar, ingen ström och ingen
session. Sju verktyg (`mcp/tools.rs`) för ett konto: handboken, mallens filer, ett bygge med bild
(steg 2), en ny bild av ett bygge, att publicera ett bygge, kontots sidor och att ta bort en.

**En auktoriseringsserver** (`mcp/oauth.rs`), OAuth 2.1:

- metadata på `/.well-known/oauth-protected-resource/_vy/mcp` (och roten) och
  `/.well-known/oauth-authorization-server`;
- Dynamic Client Registration på `/_vy/mcp/register`, som inte sparar något: klientens id är det
  den registrerade (redirect-adresser och namn) med sajtens MAC över, HMAC-SHA-256 med en nyckel
  som sajten gör första gången och håller i `sidor/mcp.key`;
- `/_vy/mcp/authorize`, en HTML-sida utan skript som visar en kod på åtta tecken och laddar om
  sig själv tills koden är godkänd, och då skickar webbläsaren tillbaka till klienten med en
  auktoriseringskod;
- `/_vy/mcp/token`, som byter koden och PKCE-verifieraren mot en åtkomsttoken (en timme) och en
  förnyelsetoken, och en förnyelsetoken mot nya.

**Godkännandet i VyberWeb.** Koden skrivs på `koppla`, samma fält som för en webbläsare (W4 steg C).
Sidan skickar den med ett intyg över en nonce till `/_vy/id/webb-code` och `/_vy/id/webb-approve`;
är koden en assistents svarar `vy-serve` själv (`Site::mcp_pairing`), annars ID-tjänsten som förut.
`webb-code` säger för en assistents kod vem som får dess token (redirect-adressens värd) och
vilken värd kontot publicerar på, och `koppla` visar det: "En assistent (claude.ai) får bygga och
publicera sidor på ada.sidor.vyber.se tills du tar bort den".

**Assistenterna** (`sidor/assistants.rs`): i kontots katalog bredvid publiceringsnycklarna, med
bara SHA-256 av varje token. Högst fem per konto, listade och borttagbara på `publicera`.

Det nya som kommer in: anrop från claude.ai:s, OpenAI:s och människors datorer med en token; en
oautentiserad registrering och en oautentiserad sida som vem som helst kan be om. Det nya som går
ut: en token som låter ett program bygga och publicera på en människas värd.

## Vem kan missbruka

1. **Den som lurar en människa att godkänna en kod** som hör till den lurandes egen klient
   (nätfiske): då får den lurande en token för människans värd.
2. **Den som kommer över en token**: hos assistentens leverantör, i en logg, på en dator.
3. **Den som vill få auktoriseringskoden skickad till sig**: en ändrad redirect-adress, en
   förfalskad klient, en kod som snappas upp på vägen.
4. **En webbläsare som är kopplad till kontot** (W4 steg C): dess webbcertifikat får sidor på
   sajten att tro att den är kontot.
5. **Ett annat konto**, eller en annan assistent: vill nå någon annans byggen eller sidor.
6. **Den som vill fylla eller hålla sajten**: många registreringar, många väntande koder, många
   anrop, långsamma kroppar.
7. **Texten i verktygens svar**: instruktioner som en assistent läser och lyder.
8. **En sida i en vanlig webbläsare**: vill använda kopplingen åt den som besöker den.
9. **Ett spärrat konto**.
10. **Den som tar sig in i `vy-serve`**.
11. **Loggen**: det som skrivs där läses av fler än servern.

## Hur begränsas det

1. **Nätfiske.** `koppla` säger exakt vad som godkänns, med värden som får token och kontots
   värd, hur länge sedan koden gjordes och om den begärdes från samma nätverk som VyberWeb är på
   (som för en webbläsare, granskning 0146 fynd 2), och varnar: godkänn bara en kod som du själv
   just fick av assistenten. Sidan i webbläsaren säger samma värd och att ingen från vyber.se ber om
   koden. En kod gäller tio minuter och godkänns en gång; högst åtta väntar från ett nätverk.
   Efteråt syns assistenten på `publicera` med värden och när den användes senast, och tas bort där;
   ett nytt lösenord och **Börja om** tar bort alla. Den lurande får bara det en assistent får
   (punkt 2), aldrig kontots identitet. Klientens eget namn (`client_name`) visas inte, eftersom vem
   som helst kan registrera sig som "Claude": bara värden som koden skickas till.
2. **En stulen token.** En åtkomsttoken gäller en timme. En förnyelsetoken tas en gång: varje
   förnyelse ger en ny, och den ersatta tas en gång till inom en minut (för ett svar som gick
   förlorat) och avslutar sedan assistenten, som OAuth 2.1 säger för publika klienter. Den nya som
   svaret bar minns sajten också: kommer den efter att den ersatta tagits en gång till, har två
   token till samma assistent, och den avslutas (granskning 0151, fynd 2). En token tas
   emot på `/_vy/mcp` och ingen annanstans: `/_vy/bygg/` tar bara en publiceringsnyckel, och
   `/_vy/sidor/`, `/_vy/keep/`, `/_vy/id/` och Brevs relä tar bara sina egna nycklar och intyg.
   Den räcker till verktygen för kontots egna jobb och värd. Sajten sparar bara SHA-256 av den.
3. **Koden till fel ställe.** Redirect-adressen måste vara en av klientens registrerade, exakt;
   bara `http://` till loopback (Claude Code) får byta port (RFC 8252). En registrerad adress är
   `https://`, eller `http://` till loopback. Klientens id är sajtens ord: ett id som sajten inte
   gjort, eller en adress klienten inte registrerat, ger en sida som säger det, och ingen
   omdirigering någonstans. Vem som helst får registrera en klient, så ett fel innan någon godkänt
   något sägs på sajtens egen sida med en länk tillbaka. Detsamma gäller när koden är godkänd: den
   som har ett konto kan godkänna sin egen begäran och ge sidans adress till någon annan, så också
   då är vägen till en annan sajt en länk som säger vart den går. Sajtens adress leder alltså aldrig
   vidare till en annan sajt av sig själv; bara ett program på den egna datorn (loopback) får svaret
   direkt. PKCE med S256 krävs; en auktoriseringskod gäller en gång, i två minuter till loopback och
   tio bakom länken, och en andra användning tar bort det den första gav. Svaret har `iss` (RFC 9207).
4. **En kopplad webbläsare** godkänner aldrig en assistent: intyget måste vara gjort med
   ID-tjänstens eget certifikat, och ett webbcertifikat vägras innan tjänsten tillfrågas.
5. **Ett annat konto.** Ett jobb och en sida är alltid tokenens kontos: ett annat kontos jobb finns
   inte (steg 2:s regel), och sidor läggs bara på kontots egen värd.
6. **Att fylla eller hålla sajten.** Registreringen sparar ingenting. Högst 4 096 koder väntar,
   högst åtta från ett nätverk (en IPv4-adress eller 64 bitar av en IPv6-adress). Ett anrop till
   `/_vy/mcp` prövas på `Origin` och token innan kroppen läses; kroppen läses i en egen tråd, med
   samma tidsgränser som steg 2, och ett konto har högst fyra anrop åt gången, sajten sexton. Ett
   anrop över 1 MiB bär ett bygges filer: ett konto har högst ett sådant åt gången, sajten fyra. Och
   ett anrop med fler än 100 000 värden i sin JSON vägras innan den tolkas, för varje värde blir
   några tiotal byte i minnet (granskning 0151, fynd 3). En
   registrering eller en tokenbegäran är högst 16 KiB, och en som är längre än det servern läser i
   förväg läses i en egen tråd, högst fyra åt gången. Byggen har steg 2:s kö och kvoter.
7. **Instruktioner i svaren.** Handboken är sajtens egen text. Kompilatorns utdata och sidornas
   namn kommer ur kontots egna filer. Inget svar har någon annans text. `vy_publish` och
   `vy_unpublish` är inte märkta `readOnlyHint` och är märkta `destructiveHint`, så ChatGPT frågar
   och claude.ai låter människan välja.
8. **En sida i en webbläsare.** Kopplingen tar ingen kaka, så en sida i en webbläsare har inget att
   använda; bara en token ger något. En `Origin` som inte är en `https://`-origin eller
   `http://` till loopback vägras (403). Inloggningssidan har `frame-ancestors 'none'`,
   `X-Frame-Options: DENY`, ingen form och inget skript, och tar ingen inmatning.
9. **Ett spärrat konto** (`VY_SIDOR_BLOCKED`) godkänner ingen assistent, och dess tokens vägras.
10. **Ett intrång i `vy-serve`** når redan de förvaltade nycklarna (steg 2). Det tillkommer
    `mcp.key`, som bara gör klient-id:n: med den kan man göra en klient, men ingen token utan en
    människas godkännande. Tokens finns bara som SHA-256.
11. **Loggen** får metoden, sökvägen utan fråga, status och längd, inget annat: ingen token, kod,
    verifierare, klient-id eller `state`.

Det som inte begränsas: en människa som godkänner en kod trots varningen, och en assistent som
människan själv kopplat och som publicerar något hon inte ville; sidan tas bort med
`vy_unpublish` eller på `publicera`. Client ID Metadata Documents stöds inte än (sajten skulle då
hämta en adress som klienten väljer), och ingen återkallelseväg enligt RFC 7009 finns: en
assistent tas bort på `publicera`.

## Test som bevisar begränsningen

Alla gröna i `cargo test`; inget är markerat `#[ignore]`.

1. **Nätfiske** (`tests/mcp.rs`, `an_assistant_is_connected_with_a_code_and_calls_the_tools`):
   `webb-code` säger `claude.ai`, kontots värd och samma nätverk; en godkänd kod godkänns inte igen.
   `a_loopback_client_is_called_back_on_any_port`: en klient på datorn visas som `localhost`.
   `koppla`s egna tester (`an_assistants_code_says_what_is_approved`) och konformansfallen
   `koppla-800x600@1-assistent` och `-assistent-kopplad`: vad sidan säger. `mcp_tests.rs`:
   koden gäller tio minuter (`a_code_waits_ten_minutes_and_an_authorization_code_two`), högst
   åtta väntar från ett nätverk (`requests_from_one_network_are_few`).
2. **Stulen token**: förnyelse ersätter, den gamla åtkomsttoken vägras, den ersatta tas en gång
   till och tredje gången avslutar den assistenten (huvudtestet); efter en minut avslutar den
   genast, och en åtkomsttoken gäller en timme
   (`the_hour_of_an_access_token_and_the_minute_of_a_replaced_refresh_token`); en som tjuven hann
   före med avslutar den när ägaren kommer med sin
   (`a_stolen_refresh_token_ends_the_assistant_within_its_minute_too`); en token vägras på
   `/_vy/bygg/` och en publiceringsnyckel på `/_vy/mcp`
   (`an_assistants_token_is_for_its_own_account_at_the_connector_alone`); på disken bara SHA-256,
   och de håller efter en omstart (`tokens_are_kept_hashed_and_hold_across_a_restart`); ett nytt
   lösenord, **Börja om** och **Ta bort** på `publicera` tar bort dem
   (`who_approves_how_many_and_how_they_go`, `sidor_tests::starting_over_takes_back_every_publishing_key`).
3. **Koden till fel ställe** (`an_assistants_token_is_for_its_own_account_at_the_connector_alone`):
   en fel verifierare vägras, en andra användning av koden tar bort assistenten, en oregistrerad
   adress, ett förfalskat klient-id och en begäran utan PKCE ger 400 utan `Location`
   (`an_error_goes_nowhere_by_itself_but_home`: felet går bara till loopback av sig själv, och
   `a_code_waits_ten_minutes_and_so_does_an_authorization_code`: en godkänd kod är en länk); `oauth::tests`: HMAC mot RFC 4231, PKCE mot RFC 7636, redirect-adresserna.
4. **Kopplad webbläsare** (`who_approves_how_many_and_how_they_go`): ett webbcertifikat för kontot
   får 403 på både `webb-code` och `webb-approve`.
5. **Annat konto**: en annan assistent får "no such job" för `vy_preview` och `vy_publish`.
6. **Fylla eller hålla**: `calls_at_once` (fyra per konto), `requests_from_one_network_are_few`,
   `a_long_token_request_is_read_apart` (en lång tokenbegäran läses i egen tråd; en för lång får
   413 olast), `a_body_that_never_comes_holds_no_worker` (kroppar som aldrig kommer, till
   tokenvägen, registreringen och `/_vy/mcp`, av varje slag, håller ingen arbetstråd; testet fällde
   en första version som läste en kort kropp som väntade på `Expect: 100-continue` i arbetstråden),
   `an_unclaimed_assistant_is_forgotten` (ett godkännande som aldrig byts mot tokens
   räknas inte efter en kvart).
7. **Instruktioner i svaren** (`tools::tests::the_tools_and_their_hints`): vilka verktyg som bara
   läser; `the_handbook_comes_in_parts_that_fit`: varje del under gränsen för ett svar.
8. **Webbläsare**: `origins` och en `Origin` från en annan sajt får 403 i
   `an_assistants_token_is_for_its_own_account_at_the_connector_alone`; sidan utan skript, form och
   ram i huvudtestet.
9. **Spärrat konto** (`who_approves_how_many_and_how_they_go`): 403 på `webb-code` och
   `webb-approve`.
10. **Loggen** (`nothing_of_a_token_or_a_code_is_logged`): binären med sin logg; ingen token,
    auktoriseringskod, verifierare, klient-id, kod, `state` eller nyckel i den.

Inte prövat här, och synligt först hos ägaren: claude.ai, ChatGPT och Claude Code mot den riktiga
sajten (`docs/bygg/README.md`, "Steg 3: byggt").
