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

## Efter granskning 0069

Den andra halvan granskades av en annan agent (`docs/reviews/0069-vy-id-2b.md`): femton fynd.
Fjorton är rättade här och granskarens tretton röda tester för dem är gröna och inte längre
ignorerade. Det femtonde (fynd 10) är nästa ändring, och dess test är ignorerat tills dess.

| Fynd | Vad som gjordes |
| --- | --- |
| 1 Ett klick i rutan bredvid ett fält gav sidan tangenterna | Ett klick som inte träffar ett fält låter tangenterna vara. |
| 2 Efter ett tryck i sidan gick tangenterna dit medan rutan stod kvar | Medan inloggningen är öppen får ingen sida tangenter, text eller tryck. Rutan stängs med Avbryt eller Escape. Den flyttar sig inte längre när en fråga kommer eller går. |
| 3 En annan flik med samma sajt fick intyg medan märket sade nej | Efter varje svar och varje klick på märket gås alla flikar igenom: de får `CAPABILITY`, visar det, och en fråga eller begäran som svaret avgör avgörs. |
| 4 Rutan föreslog sidans egen värd som ID-tjänst | Rutan fyller bara i den tjänst användaren själv valde: den klienten startades för (`VY_ID_SERVICE`, som provbyggets fil sätter), annars den förra inloggningens (sparas i `id-service.txt`). Annars tomt. |
| 5 En sajt med långt namn frågade utan att nämnas | Frågan nämner sajten med slutet av namnet (`host_tail`) i varje formulering utom den för ett mycket smalt fönster. Adressfältet ändras med fynd 10. |
| 6 Sidan såg på rutans höjd om någon var inloggad | Rutan är lika stor för alla. Den som loggar ut medan frågan står ger sidan ingenting: frågan blir frågan om att logga in. |
| 7 En fil som inte gick att läsa skrevs över av en inloggning | Inloggningen nekas, och rutan säger vilken fil det gäller. |
| 8 En tjänst som inte svarar frågades vid varje begäran | En minuts paus efter ett misslyckat försök. Fönstrets process räknar också själv 30 begäranden i minuten per flik. |
| 9 Ett certifikat som tjänsten inte förnyar blev användarens nej | Sidan får `E_NET`, och SPEC-G.2.3 säger det. Användaren får veta: knappen visar ett utropstecken och rutan säger varför. |
| 10 Frågan och rutan står i sidans yta | **Inte rättat här.** Nästa ändring flyttar frågan in i klientens rad och hänger rutan i knappen. Guiderna och instruktionerna säger nu som det är. |
| 11 Lösenordsfältet lämnade det skrivna i minnet | Ett block, begärt en gång, som aldrig växer; det som suddas skrivs över. |
| 12 Släppet av en tangent gick till sidan när rutan stängts | Tangenter som trycktes medan rutan var öppen får aldrig sitt släpp levererat till en sida. |
| 13 Frågan stod kvar när sidans process dött | Den går med sidan. |
| 14 Den som ändrade ett nej vid märket och loggade in fick aldrig frågan | Klicket på märket glömmer nejet innan det frågar. |
| 15 Bilagan och koden sade olika | SPEC-G.2.2 (begränsat läge), G.2.3 (`E_NET`), G.2.5 (fönstrets egen räkning), G.2.6 (varje öppen sida), 9.5.5 (filens rättigheter där systemet har sådana). |

Smått som också är gjort: `grants.txt` är bara ägarens (den bär nu kontonummer), inmatningsmetoden
är av i lösenordsfältet, en utloggning som inte kan ta bort filen säger det till användaren, och
referenssidan säger rätt sak vid `E_NET`.

För att få plats (SPEC-12.3.1) flyttades skalets identitetstester till `vy-cli`
(`identity_tests.rs`), där granskaren också lade sina. De kör `vy-shell` utifrån.

## Storleken (SPEC-12.3.1)

Inloggningen tog två av grindarna i SPEC-12.3.1 över taket, och båda upptäcktes först när hela
grenen kördes:

- **Kodbasen:** `crates/vy-shell` med `SPEC.md` och `CLAUDE.md` blev 400 403 tokens mot 400 000.
  Plånboken flyttades till `vy_id::wallet` (den behöver inget av ett fönster), och skalets
  identitetstester till `vy-cli`. Efter det och rättningarna efter granskning 0069: 389 290,
  alltså 10 710 kvar. Nästa större sak i skalet behöver en delning till; ljudet (`audio.rs`,
  `pace.rs`) är den naturliga.
- **Binären:** Linux-klienten blev 25 018 120 byte i CI mot 25 000 000 (24 785 928 före
  fönsterhalvan). Tre av klientens egna crates som ingen frame kör byggs nu för storlek, som
  HTTPS-stacken redan gör: `vy-id`, `vy-proto` och `vy-manifest`. CI mätte sedan 24 955 272 byte:
  62 848 mindre, och 44 728 under taket. Stegen mättes här, med samma bygge som CI:s storlekssteg.
  Det sista ger samma tal som CI; det första gav 8 064 byte mindre än CI, och jag vet inte varför:

  | Bygge | Byte | Mot före |
  | --- | --- | --- |
  | som det var | 25 010 056 | |
  | `vy-id` för storlek | 24 991 368 | −18 688 |
  | och `vy-proto` | 24 967 304 | −42 752 |
  | och `vy-manifest` | 24 955 272 | −54 784 |

  **Tiden, före och efter** (granskning 0069 bad om den före merge). `vy-cli bench` på samma
  maskin i samma session, 100 körningar per rad, bygget före `c168b27` mot grenens huvud:

  | Rad | Före (P50) | Efter (P50) | Budget |
  | --- | --- | --- | --- |
  | flikprocess: start, laddning, första display list (hello) | 14,69 ms | 15,06 och 14,80 ms | 150 ms |
  | Enter till första bild (hello, lokal fil) | 29,33 ms | 29,11 och 28,81 ms | 100 ms |
  | Enter till första bild (text, lokal fil) | 39,27 ms | 39,19 och 39,28 ms | 100 ms |
  | pekarhändelse till pixel (dashboard) | 2,75 ms | 2,73 ms | 16 ms |

  Det är raderna där `vy-manifest` och `vy-proto` är med, och ingen har flyttat sig. Hela
  jämförelsen flaggade två av 27 kompileringsrader (`document` 30,22 till 33,71 ms, `form` 42,16
  till 45,78), som inte rör de tre crates. Mätta om tre gånger var gav de 30,51 till 32,09 och
  41,57 till 43,24, utan anmärkning: brus på den här maskinen.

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

- **Frågan och rutan ligger över sidans yta** (granskning 0069, fynd 10). Nästa ändring. Bilaga G
  fryses inte före den.
- **Ingen har loggat in i ett riktigt fönster.** Testerna kör klientens modell utan fönster och
  med flikar som trådar; flödet med en riktig flikprocess går genom samma meddelanden, som är
  prövade för sig.
- **Provbygget för Windows** har `Prova Vy-ID.cmd`, men arbetsflödet som bygger det går bara på
  GitHubs Windows-maskin och körs först när grenen ligger på `main`.
- **En sidas server prövar inget intyg än**, och Arena vet inte vem en spelare är.
- **Skärmläsare** når varken rutan eller frågan (klientens träd har adressfältet och sidan).
- **Ingen mätning mot SPEC §13.** Klienten startar en tråd till och läser en liten fil vid
  start; kallstarten är inte mätt före och efter.
