# Vy-ID steg 2, andra halvan: inloggningen och frågan i klienten

Gren `vyid3`, ovanpå `vyid2` (`docs/notes/vy-id-2.md`), och till slut samma PR som den (21). Den första halvan gav en sida importen
`id_sign` och en klient utan fönster som svarar. Den här ger klienten med fönster resten: vem som
är inloggad, frågan till användaren, och var nyckeln finns. Bilaga G är fortfarande **under
arbete**, och ingen klient släpps förrän ägaren säger ja till att frysa den.

## Vad som ändrades

- **`vy-id`:** `keep` – filen där en klient sparar sin identitet (bara ägarens, skriven hel,
  överskriven när den glöms), och `assertion_now`, ett intyg som alltid har ett certifikat som
  gäller: ett som går ut inom ett dygn förnyas först, med nyckeln och utan lösenord.
- **`vy-id`, `wallet.rs`:** en tråd i fönstrets process håller identiteten (klienten startar
  den; den ligger i `vy-id` för att `vy-shell` annars inte ryms i SPEC-12.3.1). Resten av
  klienten ber den om saker över en kanal (logga in, skapa konto, logga ut, intyga) och får veta
  vem som är inloggad, aldrig nyckeln. Där görs också det som inte får stoppa fönstret:
  lösenordets nyckel tar någon sekund att räkna fram, och förnyelsen går över nätet.
- **`vy-shell`, `account.rs` och `chrome.rs`:** knappen "Vy-ID" till höger om adressfältet och
  rutan den öppnar: ID-tjänst, namn, lösenord, "Logga in", "Skapa konto"; eller vem som är
  inloggad och "Logga ut". Frågan "får sidan veta vem du är?" är en fråga som de andra, under
  adressfältet.
- **`vy-shell`, `shell.rs`:** fönstrets process avgör allt. En begäran från en flik besvaras
  bara om sidans manifest begär `identity` och sidan får beviljas den; användaren frågas bara om
  skalet självt har levererat ett tryck till just den fliken den senaste sekunden, ett som
  användaren gjorde och som inte redan har lett till en fråga, fliken är den som visas, fönstret
  har fokus och ingen annan fråga väntar; och intyget görs för den origin skalet hämtade sidan
  från.
- **`vy-shell`, `ipc.rs` och `tab.rs`:** tre nya meddelanden. Flikprocessen lämnar sidans fråga
  vidare och tar emot svaret. Den har ingen nyckel.
- **`vy-cli id`** använder samma fil och samma väg till tjänsten som klienten.
- **SPEC:** SPEC-G.2.1 säger var frågan står och vad den säger, så som den blev; ny SPEC-9.5.5
  om var identiteten sparas och att lösenord aldrig sparas.

## Efter granskning 0068

Den första halvan granskades (`docs/reviews/0068-vy-id-2.md`) medan den här byggdes, och
granskningen ändrade vad fönstret ska göra. De två halvorna ligger därför i samma PR. Alla tolv
fynd är rättade, och granskarens tolv röda tester är gröna och inte längre ignorerade.

| Fynd | Vad som gjordes |
| --- | --- |
| 1 Ett nej avslöjade att användaren har ett Vy-ID | Frågan ställs också när ingen är inloggad, med svaren "Logga in" och "Nej". Ett nej sparas lika vem som än ger det. I klienten utan fönster är svaret nej när fallet saknar identitet, och det hålls som andras. |
| 2 Ett tryck räckte till många frågor | Ett tryck är använt när det har lett till en fråga, i körmiljön och i fönstrets process. Tab och tangenter som fönstersystemet hittar på räknas inte. |
| 3 Märket `identity` gick att klicka till "beviljad" | Märket säger vad sidan har. Ett klick tar tillbaka ett ja, eller ställer frågan; det ger aldrig något självt. |
| 4 Referenssidan sade "du har svarat nej tidigare" när ingen frågat | Fönstret frågar nu. En klient utan användare svarar nej, och sidans text säger det som är sant. |
| 5 Ett dubbelklick tappade svaret | Referenssidan frågar inte igen medan den väntar. |
| 6 Svar för sent i klienten utan fönster | Den svarar tills sidan inte frågar mer. |
| 7 `id::said` läste namn som inget konto kan ha | Namn hålls till SPEC-G.2.4, tjänsten till synlig ASCII utan versaler. |
| 8 30 id per minut: "sidan" eller instansen | Beslut: instansen, och meningen säger det. Granskarens test höll den andra läsningen och håller nu meningen. |
| 9 Ett falls origin prövades inte | Den ska vara skriven som klienten skriver den. |
| 10 Nytt nummer medan svaret var på väg | En begäran väntar tills `ID_SIGNED` har lämnats till sidan. |
| 11 `id::sign` svarade `Arg` före `Denied` | SDK:t prövar inget själv. |
| 12 Oklar text i bilagan | Undantagen från SPEC-5.3.1 och SPEC-5.1.6 sägs ut, SPEC-G.2.5 räknar upp vad fönstrets process prövar, SPEC-G.2.4 säger vad intyget bär och vad det betyder, SPEC-G.2.6 var ett nej tas tillbaka. |

Två saker kom till utöver fynden:

- **Ett ja gäller kontot.** Granskningen frågade var ett nej tas tillbaka; när jag skrev det såg
  jag att ett ja som bara gällde sajten följde med till nästa konto som loggade in i samma
  klient. Nu sparas ett ja med kontots nummer, glöms vid utloggning, och gäller inte för ett
  annat konto.
- **Ett intyg är ingen underskrift.** Granskningen pekade på att sajten väljer frågan och kan
  visa upp intyget. SPEC-G.2.4 säger nu vad ett intyg betyder: att klienten svarade, aldrig att
  användaren har sett frågan.

Mindre: SDK:ts avkodning slår upp bufferten på ett ställe (granskarens förslag), så en sida som
inte använder identitet växer med 46 byte (`hello`), 136 (`form`) och 138 (`widgets`) mot ABI 1.3.
`intyg.wasm` är 22 674 byte.

## Storleken (SPEC-12.3.1)

Inloggningen tog två av grindarna i SPEC-12.3.1 över taket, och båda upptäcktes först när hela
grenen kördes:

- **Kodbasen:** `crates/vy-shell` med `SPEC.md` och `CLAUDE.md` blev 400 403 tokens mot 400 000.
  Plånboken flyttades till `vy_id::wallet` (den behöver inget av ett fönster). Efter det: 394 583,
  alltså 5 417 kvar. Nästa sak som växer i skalet behöver en delning till; ljudet (`audio.rs`,
  `pace.rs`) är den naturliga.
- **Binären:** Linux-klienten blev 25 018 120 byte i CI mot 25 000 000 (24 785 928 före
  fönsterhalvan). Tre av klientens egna crates som ingen frame kör byggs nu för storlek, som
  HTTPS-stacken redan gör: `vy-id`, `vy-proto` och `vy-manifest`. Mätt här, samma bygge som CI:s
  storlekssteg (här blir binären ungefär 8 000 byte mindre än i CI, för att sökvägarna är kortare):

  | Bygge | Byte | Mot före |
  | --- | --- | --- |
  | som det var | 25 010 056 | |
  | `vy-id` för storlek | 24 991 368 | −18 688 |
  | och `vy-proto` | 24 967 304 | −42 752 |
  | och `vy-manifest` | 24 955 272 | −54 784 |

  Prövat och inte använt: `arboard` (binären blev större, 24 996 616 med `vy-id`) och `glow`
  (−3 968, och den ligger i GL-vägen). Det tunga i en inloggning, lösenordets nyckel (argon2) och
  signaturerna (ed25519-dalek), ligger i egna crates och är orörda.

## Beslut

- **Logga in är inte att säga ja.** När en sida frågar och ingen är inloggad får användaren
  välja mellan "Logga in" och "Nej". Efter en inloggning kommer frågan om just den sidan. Två
  steg, för att "vem är jag i den här klienten" och "får den här sajten veta det" är två olika
  saker, och den andra ska gå att svara nej på.
- **Den som inte har något Vy-ID kan säga nej.** Annars vore ett sparat nej ett bevis på att
  det finns en identitet, och den som saknar en kunde aldrig få slut på frågorna.
- **Att stänga inloggningen är inget svar.** Frågan står kvar tills den får ett ja eller nej.
  Under tiden kan sidan inte fråga mer.
- **En ruta som redan är öppen rörs inte av en sida.** En sida som frågar medan användaren
  skriver i rutan tömmer den inte och tar inte tangenterna dit.
- **Lösenordsfältet är enklare än de andra.** Text läggs till sist och tas bort sist. Ingen
  markör att flytta och inget att markera, så det finns inget att kopiera ut. Inklistring går,
  för den som har en lösenordshanterare.
- **Knappen står utanför adressfältet.** Det som står i fältet säger något om sidan. Det här är
  klientens eget, och det är därifrån den riktiga rutan öppnas.
- **Märket `identity` ger aldrig något självt.** De andra märkena i adressfältet går att klicka
  till beviljade. Det här får frågan i stället, för frågan säger vad sajten får veta.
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
