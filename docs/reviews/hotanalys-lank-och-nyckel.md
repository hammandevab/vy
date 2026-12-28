# Hotanalys: en länk och en nyckel, och användares sidor i webbläsaren

Gäller `/bygg`, `/_vy/sidor/browser` (`crates/vy-serve/src/connect.rs`), nycklarna `vybk_…` och
`/~<namn>/<sida>` (SPEC-7.2.13). Ovanpå `hotanalys-mcp-koppling.md` och `hotanalys-publicering.md`, som
gäller som förut. Ingen ny import och inget nytt i klienten.

## Vad

En inloggad person godkänner en assistent i webbläsaren, eller gör en nyckel åt den. Assistenten bygger och
publicerar sidor. Sidorna körs i vem som helsts webbläsare, på sajtens egen värd.

## Vem kan missbruka

- **Den som publicerar en sida** och vill åt besökaren, sajten eller en annan persons sidor.
- **Den som skickar en länk** som får någon att godkänna en assistent som inte är deras.
- **Den som kommer över en nyckel**, i ett repo, en skärmdump eller en delad chatt.
- **Den som lånar en öppen dator.**
- **Den som vill fylla loggen eller volymen** med anmälningar.

## Hur begränsas det

| Hot | Begränsning |
| --- | --- |
| En sida når sajtens konton, rum eller det andra sidor sparar | Dess namn är inget enda led, så webbvisningen ger den varken `net` eller `identity`, vad manifestet än begär. Lagret är kontots eget. Filer och nyckel läses bara under kontots plats |
| En sida kör JavaScript på sajten | Den är WebAssembly och når bara det webbvisningen räcker den; sajtens policy tillåter bara sajtens egna skript |
| En sida ritar en falsk inloggning | Den har inget nät att skicka något med. Raden ovanför, där den inte kan rita, säger vem som har gjort den, och Vy-ID har inget lösenord att skriva i en webbläsare |
| En sida utger sig för att vara sajtens | Dess signatur prövas mot kontots nyckel, aldrig sajtens, och adressen har namnet i sig |
| Olagligt eller elakt innehåll | Varje sida har en länk till att anmäla den. Anmälan står i sajtens logg, och ägaren tar ned kontots sidor med en variabel |
| Loggen eller volymen fylls | 60 anmälningar i timmen, 300 tecken var, en rad var, och högst 1 MiB sparat |
| Någon får mig att godkänna sin assistent | Koden går till **min** webbläsare och vidare till den assistent som begäran nämner, och assistentens klient vägrar en kod den inte bad om där (`state`). Frågan säger vart svaret går, och varnar för en värd vi inte känner igen |
| En elak assistent med egen adress | Den får det frågan säger om jag trycker Tillåt: bygga, publicera och ta bort sidor. Inte logga in, läsa det sparade eller göra en nyckel |
| Nyckeln läcker | Den öppnar bara kopplingen: inte publiceringen med egen nyckel, inte `/_vy/bygg/`, inte kontot. Den syns på `/bygg` med när den användes, och tas bort där. Den gäller i ett år |
| Den som lånar datorn kopplar något som blir kvar | Godkänna och göra en nyckel kräver en inloggning under de senaste tio minuterna: passnyckeln igen |
| En annan sajt får webbläsaren att göra något | Varje begäran är signerad med webbläsarens nyckel, som inte går att läsa ut, över en fråga som gäller en gång |

## Det som inte begränsas

- **Den som har nyckeln, eller assistenten, kan byta ut eller ta bort alla kontots sidor** tills den tas bort.
- **En sida kan vara störande eller skrämmande** innan någon har anmält den. Ingen granskar i förväg.
- **Webbvisningen delar origin med inloggningen.** Skulle det finnas ett fel i webbvisningen som lät en sida
  köra JavaScript nådde den webbläsarens nyckel (men kunde inte läsa ut den). En egen värd per användare
  (`VY_SIDOR_ZONE`) vore starkare, och webbvisningen kan flytta dit när DNS finns.

## Test som bevisar begränsningen

- `spec_7_2_13_a_users_page_opens_in_a_browser_on_the_site` (`vy-serve`): huvudena, nyckeln, filerna,
  vägarna som inte finns, anmälningarna och en sida som är nedtagen.
- `a_key_is_made_in_the_browser_and_opens_the_connector_alone`: vad nyckeln inte öppnar, året, tio
  minuter, en annan persons webbläsare, en begäran två gånger och ändrad, och hur många.
- `an_assistant_is_approved_in_the_browser`: hela vägen med PKCE, nej, två gånger och den gamla sidan.
- `the_page_with_the_link_is_where_pages_are_shown`: var sidan finns och dess huvuden.
- `tools/webb-prov/test/konto.mjs`, i Chrome: länken, en nyckel som en assistent använder, frågan från
  claude.ai och från en okänd värd, och en publicerad sida som minns sitt eget och inte sajtens.
