# PR #36 – konto: det en sida sparar under ett Vy-ID, och Arenas inställningar där

Granskad: `origin/arena17..0d0e9c0`, två commits. Jag skrev inte koden och har inte ändrat i den. Mina
tester ligger i `crates/vy-serve/src/review_0083.rs` och `modules/arena/src/review_0083.rs` (två
rader i varje `lib.rs` tar in dem). Det är elva tester, alla gröna, och de visar läget som det är.

**Dom.** Slå ihop efter fynd 1, 2 och 3.

- **Bör före merge:** klientens fråga kommer vid första trycket i sidan. Det är oftast "Spela nu",
  och då kommer spelaren in i rummet utan mus. Kommer frågan sent pausar den en runda (fynd 1).
- **Bör före merge:** på en ny klient räcker en ändring innan biljetten finns. Då skrivs klientens
  standardvärden över allt kontot hade, också tangenterna (fynd 2).
- **Bör före merge:** att ta bort kontot tar inte bort det sparade. En öppen biljett sparar
  dessutom vidare i tolv timmar, fast README lovar att allt utom namn och nummer försvinner (fynd 3).
- **Bör, liten:** ett konto kan ta alla 10 000 biljetter, och sedan får ingen annan någon på tolv
  timmar (fynd 4).
- **Liten:** 403 vid öppningen prövas om för alltid (fynd 5). Kontot börjar inte när nätet
  beviljas senare (fynd 6). Några rader text (fynd 7).

Resten håller. Inget konto når ett annat kontos fil, och ingen begäran väljer ett filnamn. Biljetten
är slumpad och hamnar aldrig i loggen. Två samtidiga sparningar lämnar alltid en hel fil. En blob från
servern kan inte ge inställningar eller tangenter som menyn själv inte kan ge.

**Vad ändrades.** När sajten är en ID-tjänst kan en sida spara upp till 991 byte per konto under
`/_vy/keep/<sida>/`. Med en nonce och ett intyg öppnar sidan en biljett med `open`, och med
biljetten skriver den över det sparade med `save`. Arena hämtar en nonce när sidan börjar och ber
klienten signera den, vid ett tryck om klienten måste fråga. Sedan tar Arena upp serverns
inställningar och tangenter, om spelaren inte har ändrat något sedan sidan började, och sparar varje
ändring där. Manifestet begär `identity`. README har ett nytt avsnitt, "Det en sida sparar", med hot.

**Spec-id som berörs.** Inga ändras. Sidan använder SPEC-G.2.2 (`id_sign`, `E_GESTURE`), SPEC-G.2.3,
SPEC-G.2.4 (intyget gäller sajtens origin) och SPEC-8.2.5 (`identity` i manifestet). Fynd 1 beror på
SPEC-11.3.8 och SPEC-E.2.2: musen låses inte medan klienten frågar. Fynd 6 beror på SPEC-7.4.7.

**Risk.** Inget kraschar, och inget konto kommer åt ett annat. Fynd 1 möter varje ny spelare en gång
per sajt, mitt i att gå in i spelet. Fynd 2 tar bort just det funktionen ska bevara. Fynd 3 lämnar
spelarnamn och inställningar kvar på volymen efter att kontot tagits bort. Fynd 4 stänger förvaringen
för alla, men spelet går ändå, med klientens egen lagring.

**Bevis.**

- **vy-serve:** `cargo test -p vy-serve` ger 32 + 1 + 11 gröna: grenens 28 i biblioteket och mina 4.
  `clippy --all-targets -D warnings` och `fmt --check` är rena.
- **Arena:** `cargo test --workspace` ger 227 + 195 gröna: grenens 220 och mina 7. wasm32-clippy med
  `-D warnings` och `fmt` är rena. `spec_trace.py` spårar 232 av 232.
- **Moduler och konformans:** `tools/build_modules.sh arena` ger sidan på 3 082 993 byte och
  regelmodulen på 799 310 byte. Med `vy-cli` i vy-frys är alla 50 Arena-fall ok, med högst 0,027 %
  avvikelse. I headless nekas hämtningen av noncen (den har inget konserverat svar), och kontot
  stannar i första framen. Inget fall prövar kontot. Det prövas bara med mock-värden.

**Nya beroenden.** Inga (`getrandom` fanns redan i vy-serve). **Hotbild.** Ingen ny ABI-import, så
CLAUDE.md kräver ingen hotanalys. Sidan använder `id_sign` (ABI 1.4), och den har
`hotanalys-identitet*.md`. Serverns nya väg har sina hot i README, men fynd 3 och 4 saknas där.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Ett konto läser eller skriver ett annats | Nej. Filen väljs av kontonumret i certifikatet som `check` har prövat. Biljetten hör till ett konto och en sida, och en annan sida får 403. Sidor på samma sajt har samma origin och kan därför öppna varandras förvaring, som med `state_put` (fynd 7). |
| Filnamn, `..`, uid | Sidnamnet måste bestå av `a–z`, `0–9`, `-` och `_`, högst 64 tecken, och vara en sida sajten har. Uid är 32 hex-tecken ur certifikatet. Jag prövade 14 varianter (`..`, `%2e%2e`, `docs/intro`, versaler, `.vyp`, mer sökväg efter verbet). Alla gav 404, och inget skrevs utom `keep/hello/<uid>`. |
| Biljetten | 32 byte från `getrandom`, och den hålls bara i minnet. Loggen skriver metod, adress, status och längd. Biljetten finns bara i kroppar, och de loggas aldrig. |
| Återspelning, annan origin | `check` tar en nonce en gång, och origin måste vara `vy://<sajtens värd>`. Byggarens test visar båda. |
| Samtidiga sparningar | Mitt test kör 2 × 300 sparningar samtidigt från två biljetter för samma konto. Filen är alltid hel (en temporär fil per biljett, sedan `rename`), och ingen `.tmp` blir kvar. Den som sparar sist vinner hela bloben. |
| Disk, minne, takt | En fil per konto och sida, högst 991 byte. På disken tar varje fil ett block (fynd 7). 10 000 biljetter tar ungefär 1–2 MB. En biljett får spara en gång i halvsekunden, men inget räknar per konto (fynd 4). En öppning kostar två av adressens 120 anrop i minuten. |
| Kroppar över 1 024 byte på en riktig socket | 413 utan att kroppen läses (byggarens test). Chunked ger 411 och `Expect` ger 417, eftersom det är samma väg i `serve_one` som ID-tjänsten tar. |
| Ingen ID-tjänst | 404 på allt under `/_vy/keep/`. Arena slutar efter första 404. |
| Fel metod, verb, version | Okänd sida eller okänt verb ger 404. En annan metod än POST ger 405 (`Allow: POST`). Fel version eller en kort kropp ger 400, och mer än 991 byte ger 413. Ordningen är densamma som ID-tjänstens. |
| Protokollet mot texten | Stämmer. `open` är version, nonce (88 byte) och intyg. Svaret är version, biljett (32 byte), längd (2 byte, little-endian) och det sparade. `save` är version, biljett och högst 991 byte, och 1 + 32 + 991 = 1 024. README säger inte little-endian (fynd 7). |
| Arena tjatar inte | Klienten minns ett nej (SPEC-G.2.1), och sidan frågar inte igen. Om fönstret självt säger nej utan att fråga (SPEC-G.2.5) eller om spelaren går därifrån, frågar nästa besök igen, högst en gång per besök. Men frågan kommer vid fel tryck (fynd 1). |
| Felkoderna | 403 efter en omstart: sidan öppnar en gång till utan att fråga, och en andra 403 stoppar den (mitt test). 429 vid sparning ger ett nytt försök om 600 ms, och vid nonce eller öppning ett nytt försök om 30 s. 404 stoppar. `E_NET` ger ett nytt försök om 30 s. `E_RATE` ger också ett nytt försök om 30 s, utom vid en sparning, som prövas igen nästa frame. `E_DENIED` stoppar och `E_GESTURE` väntar på ett tryck. 403 vid öppningen: fynd 5. |
| Trasiga blobbar | Mitt test kör 20 000 blobbar, en del helt slumpade och en del i rätt layout med slumpade byte. Inställningarna stannar inom sina gränser, ingen tangent gör två saker, och det som sparas läses tillbaka som sig självt. Det som inte har layouten ändrar ingenting. Ett namn av bara styrtecken blir tomt. Då drar sidan ett namn när spelaren går in i ett rum, som när spelaren själv tömmer fältet. |
| "Ändrat sedan sidan började" | Rätt tänkt men för grovt: det gäller hela bloben (fynd 2). |
| Headless och andra hämtningar | Kontot svarar `NotOurs` på alla andra id. Ett hämtnings-id används bara en gång, och kontot har högst en hämtning ute. Alla konformansfall är ok. |

## Fynd

**1 (bör före merge). Frågan kommer vid första trycket, också när trycket startar spelet.**

- När noncen har kommit väntar sidan på ett tryck och ber klienten vid nästa (`lib.rs:3047`,
  `account.rs:149`). Första trycket är oftast "Spela nu" (Enter eller knappen), och det ber om musen
  i samma tryck. Fönstret låser inte musen medan det frågar (`Shell::lock_may_hold`,
  `shell.rs:4360`). Spelaren hamnar därför i rummet med fri mus och kan inte ta den förrän frågan är
  besvarad.
- Om noncen kommer sent väntar sidan på nästa tryck. Det kan hända om servern är långsam, om första
  svaret var ett fel (sidan försöker igen om 30 s) eller om spelaren stod mer än 90 s i menyn. Nästa
  tryck kan då vara ett skott i en runda. Fönstret tar tillbaka musen för att fråga
  (`Shell::ask_identity`, `shell.rs:3817`), och sidan går till pausmenyn mitt i rundan.
- Rättning: be klienten bara vid ett tryck i en meny, när musen är fri och trycket inte ber om
  musen. Anropa `account.pressed` först när menyn har tagit trycket, och bara om `!self.locked &&
  !self.asked_lock` och en meny visas. Den som går direkt till "Spela nu" får då frågan nästa gång
  den klickar i en meny.
- Gröna tester som visar läget: `review_0083_the_question_comes_with_the_press_that_enters_a_room` och
  `review_0083_a_press_in_a_locked_game_raises_the_question_and_pauses_the_round`.

**2 (bör före merge). En ändring innan biljetten finns skriver en ny klients tangenter över kontots.**

- Regeln "ändrat sedan sidan började" (`lib.rs:697`) gäller hela bloben. På en ny klient räcker det
  att spelaren ändrar en sak innan biljetten öppnas. Det kan vara att dra i musens fart medan
  frågan står uppe, eller att första trycket är ett reglage. Då tar sidan inte upp något, och den
  sparar klientens standardvärden med den enda ändringen över allt kontot hade, också tangenterna
  från en annan klient.
- Rättning: ta upp värde för värde. Det spelaren inte har ändrat sedan sidan började tar sidan från
  servern, inställningarna en och en och tangenterna handling för handling. Det spelaren har ändrat
  går till servern. Det minsta är att jämföra inställningarna och tangenterna var för sig.
- Grönt test: `review_0083_one_change_before_the_session_opens_puts_a_new_clients_keys_over_the_accounts`.

**3 (bör före merge). Ett borttaget konto lämnar det sparade kvar.**

- README säger att allt utom namnet och numret försvinner när ett konto tas bort. Men
  `keep/<sida>/<konto>` ligger kvar, och för Arena innehåller filen spelarnamnet och inställningarna.
  En biljett som öppnades före kan också spara vidare i upp till tolv timmar, eftersom `save`
  (`keep.rs:225`) inte prövar om kontot lever. Bara en ny öppning nekas.
- Rättning: när `delete` har svarat 200 (`lib.rs:718`), ta bort `keep/*/<konto>` och kontots
  biljetter. Det andra sättet är att skriva i README att det sparade blir kvar.
- Grönt test: `review_0083_a_deleted_account_leaves_its_keeping_and_its_session_still_saves`.

**4 (bör, liten rättning). Ett konto kan ta alla biljetter.**

- Varje öppning ger en ny biljett som gäller i tolv timmar, och inget räknar dem per konto
  (`keep.rs:200–215`). En adress hinner öppna 60 i minuten (mitt test: 60 på 1,3 s, sedan 429). Då
  fyller ett konto från en adress tabellen på 10 000 på under tre timmar. Därefter får alla andra 503
  tills biljetterna går ut, och den som fyllde den kan hålla den full.
- Varje biljett får spara två gånger i sekunden. Ett konto med många biljetter kan alltså skriva sin
  fil tusentals gånger i sekunden.
- Tabellen fylls också utan ont uppsåt, eftersom varje sidladdning håller en biljett i tolv timmar.
- Rättning: tillåt bara några få biljetter per konto och sida, och låt en ny ta bort kontots äldsta.
  När tabellen är full, glöm den biljett som går ut först i stället för att neka. Skriv det i README.
- Grönt test: `review_0083_one_account_holds_as_many_sessions_as_it_opens`.

**5 (liten). 403 vid öppningen prövas om var 30:e sekund så länge sidan är öppen**
(`account.rs:231`). Varje försök är en nonce, en signatur och en öppning. Det händer för en spelare
vars identitet kommer från en annan ID-tjänst, eftersom vy-serves `check` bara litar på sig själv,
och för ett borttaget konto. Rättning: pröva 403 en gång till, eftersom noncen kan ha gått ut medan
spelaren svarade, och stanna sedan. Test:
`review_0083_a_refused_open_is_tried_again_every_half_minute_for_ever`.

**6 (liten). Kontot börjar inte när nätet beviljas senare.** En sida som inte får nå sin server när
den börjar (SPEC-7.4.7) stänger av kontot för besöket (`account.rs:109`). Rummen börjar igen på
`Capability { Net, granted: true }` (`lib.rs:3085`), men kontot gör det inte. Första besöket blir
utan kontot, och nästa fungerar. Test: `review_0083_the_account_does_not_begin_when_the_net_is_granted_later`.

**7 (liten, text).**

- README "Det en sida sparar": skriv att längden i två byte är little-endian. Skriv att varje fil tar
  ett block på disken (oftast 4 KiB) och att den inte tas bort (fynd 3). Skriv att sidor på samma
  sajt har samma origin och kan öppna varandras förvaring: "under sitt eget namn" är en plats, inte en
  vägg. Lägg till fynd 3 och 4 bland hoten.
- EXEMPEL och manifestet säger "sidan frågar". Det är klienten som frågar, i sin egen rad.

## Vad jag inte kunde pröva

Jag kunde inte köra fönstret och en riktig klient. Fynd 1 bygger på att jag läst `vy-shell`
(`lock_may_hold`, `ask_identity`), och mina tester levererar det fönstret skulle göra. Jag har inte
prövat Railway och dess volym. Hela `cargo test --workspace` i roten, macOS och Windows har jag inte
kört.

## Mina tester

| Test | |
| --- | --- |
| `review_0083_no_request_names_the_file_and_pages_of_a_site_share_their_keeping` (server) | grön: 14 sökvägar ger 404, en fil skrivs, och en biljett gäller bara sin sida |
| `review_0083_two_sessions_of_one_account_saving_at_once_leave_a_whole_file` (server) | grön: alltid en hel fil |
| `review_0083_a_deleted_account_leaves_its_keeping_and_its_session_still_saves` (server) | grön, fynd 3 |
| `review_0083_one_account_holds_as_many_sessions_as_it_opens` (server) | grön, fynd 4 |
| `review_0083_one_change_before_the_session_opens_puts_a_new_clients_keys_over_the_accounts` (sida) | grön, fynd 2 |
| `review_0083_the_question_comes_with_the_press_that_enters_a_room` (sida) | grön, fynd 1 |
| `review_0083_a_press_in_a_locked_game_raises_the_question_and_pauses_the_round` (sida) | grön, fynd 1 |
| `review_0083_a_refused_open_is_tried_again_every_half_minute_for_ever` (sida) | grön, fynd 5 |
| `review_0083_the_account_does_not_begin_when_the_net_is_granted_later` (sida) | grön, fynd 6 |
| `review_0083_a_forgotten_session_is_opened_again_once_without_asking` (sida) | grön: omstarten hanteras som tänkt |
| `review_0083_no_blob_from_the_server_puts_the_settings_out_of_range` (sida) | grön: 20 000 blobbar |

**Rekommendation.** Slå ihop efter fynd 1, 2 och 3. Fynd 4 är några rader i `keep.rs` och bör tas
samtidigt. Fynd 5–7 är små och kan tas i samma vända.

## Efter granskningen

Rättat av byggaren på grenen, efter sidan ovan. Granskarens tester som visade ett fel prövar nu
rättningen och säger vad de visade.

- **Fynd 1.** Sidan ber klienten signera först efter ett tryck i en meny med fri mus, och inte om
  trycket bad om musen: aldrig med trycket som går in i ett rum, och aldrig mitt i spelet. Den som
  går direkt till "Spela nu" får frågan nästa gång den trycker i en meny, till exempel i pausmenyn.
  Tester: `review_0083_the_press_that_enters_a_room_raises_no_question` och
  `review_0083_a_press_in_play_raises_no_question`.
- **Fynd 2.** Det spelaren ändrat sedan sidan började behålls inställning för inställning och
  tangent för tangent; resten kommer från servern (`account::merge`). Test:
  `review_0083_one_change_before_the_session_opens_keeps_the_accounts_keys`.
- **Fynd 3.** När ID-tjänsten tagit bort ett konto tar servern bort `keep/*/<konto>` och kontots
  biljetter. Test: `review_0083_a_deleted_account_takes_its_keeping_and_its_sessions_with_it`.
- **Fynd 4.** Högst fyra biljetter per konto och sida; en ny tar platsen av den som går ut först,
  och i en full tabell av den av alla som går ut först. Test:
  `review_0083_one_account_holds_a_few_sessions_on_a_page`.
- **Fynd 5.** En öppning som nekas med 403 prövas en gång till och sedan inte mer. Test:
  `review_0083_a_refused_open_is_tried_once_more_and_then_no_more`.
- **Fynd 6.** En sida som inte får nå sin server än väntar och börjar när nätet beviljas. Test:
  `review_0083_the_account_begins_when_the_net_is_granted`.
- **Fynd 7.** README säger little-endian, att varje fil tar ett block och försvinner med kontot, att
  sajtens sidor har samma origin och kan öppna varandras förvaring, och tar upp fynd 3 och 4 bland
  hoten. EXEMPEL och manifestet säger att det är klienten (Vy) som frågar.

