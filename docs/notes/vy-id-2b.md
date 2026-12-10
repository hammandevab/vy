# Vy-ID steg 2, andra halvan: inloggningen och frågan i klienten

Gren `vyid3`, ovanpå `vyid2` (`docs/notes/vy-id-2.md`). Den första halvan gav en sida importen
`id_sign` och en klient utan fönster som svarar. Den här ger klienten med fönster resten: vem som
är inloggad, frågan till användaren, och var nyckeln finns. Bilaga G är fortfarande **under
arbete**, och ingen klient släpps förrän ägaren säger ja till att frysa den.

## Vad som ändrades

- **`vy-id`:** `keep` – filen där en klient sparar sin identitet (bara ägarens, skriven hel,
  överskriven när den glöms), och `assertion_now`, ett intyg som alltid har ett certifikat som
  gäller: ett som går ut inom ett dygn förnyas först, med nyckeln och utan lösenord.
- **`vy-shell`, `identity.rs`:** en tråd i fönstrets process håller identiteten. Resten av
  klienten ber den om saker över en kanal (logga in, skapa konto, logga ut, intyga) och får veta
  vem som är inloggad, aldrig nyckeln. Där görs också det som inte får stoppa fönstret:
  lösenordets nyckel tar någon sekund att räkna fram, och förnyelsen går över nätet.
- **`vy-shell`, `account.rs` och `chrome.rs`:** knappen "Vy-ID" till höger om adressfältet och
  rutan den öppnar: ID-tjänst, namn, lösenord, "Logga in", "Skapa konto"; eller vem som är
  inloggad och "Logga ut". Frågan "får sidan veta vem du är?" är en fråga som de andra, under
  adressfältet.
- **`vy-shell`, `shell.rs`:** fönstrets process avgör allt. En begäran från en flik besvaras
  bara om sidans manifest begär `identity` och sidan får beviljas den; användaren frågas bara om
  skalet självt har levererat ett tryck till just den fliken den senaste sekunden, fliken är den
  som visas och fönstret har fokus; och intyget görs för den origin skalet hämtade sidan från.
- **`vy-shell`, `ipc.rs` och `tab.rs`:** tre nya meddelanden. Flikprocessen lämnar sidans fråga
  vidare och tar emot svaret. Den har ingen nyckel.
- **`vy-cli id`** använder samma fil och samma väg till tjänsten som klienten.
- **SPEC:** SPEC-G.2.1 säger var frågan står och vad den säger, så som den blev; ny SPEC-9.5.5
  om var identiteten sparas och att lösenord aldrig sparas.

## Beslut

- **Logga in är inte att säga ja.** När en sida frågar och ingen är inloggad öppnas
  inloggningen; efter den kommer frågan om just den sidan. Två steg, för att "vem är jag i den
  här klienten" och "får den här sajten veta det" är två olika saker, och den andra ska gå att
  svara nej på.
- **Ett nej sparas, ett avbrott gör det inte.** Den som stänger inloggningsrutan har inte svarat
  på frågan om sidan, och ska kunna trycka igen. Vad en sida kan utläsa av skillnaden står i
  hotanalysen, punkt 8.
- **En ruta som redan är öppen rörs inte av en sida.** En sida som frågar medan användaren
  skriver i rutan tömmer den inte och tar inte tangenterna dit.
- **Lösenordsfältet är enklare än de andra.** Text läggs till sist och tas bort sist. Ingen
  markör att flytta och inget att markera, så det finns inget att kopiera ut. Inklistring går,
  för den som har en lösenordshanterare.
- **Knappen står utanför adressfältet.** Det som står i fältet säger något om sidan. Det här är
  klientens eget, och det är därifrån den riktiga rutan öppnas.
- **Märket `identity` i adressfältet är ett av sidans märken**, som `net` och `clipboard`: ett
  klick tar tillbaka, ett till ger. Men svaret sparas för sig och är aldrig något en sida har
  från laddningen.
- **Nytt beroende för `vy-shell`:** `vy-id` med `client`. Det är en crate i arbetsytan, och det
  den drar in (argon2, zeroize, ring) kom in i trädet med `vy-cli id` i steg 1.

## Inte gjort, inte prövat

- **Ingen har loggat in i ett riktigt fönster.** Testerna kör klientens modell utan fönster och
  med flikar som trådar; flödet med en riktig flikprocess går genom samma meddelanden, som är
  prövade för sig.
- **Provbygget för Windows har inte inloggningen med sig än.** Det är vägen för ägaren att prova
  utan release: en lokal server som också är ID-tjänst, och sidan Intyg mot den.
- **En sidas server prövar inget intyg än**, och Arena vet inte vem en spelare är.
- **Skärmläsare** når varken rutan eller frågan (klientens träd har adressfältet och sidan).
- **Ingen mätning mot SPEC §13.** Klienten startar en tråd till och läser en liten fil vid
  start; kallstarten är inte mätt före och efter.
