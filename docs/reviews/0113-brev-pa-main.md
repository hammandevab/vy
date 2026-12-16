# PR #68 – Brev: steg 1 och 1b till main, för ägarens prov

Granskat: det som är nytt sedan granskning 0111, `be964ad`, `419c55f`, `fefc464` och `0086239`, och
de tre som kom under granskningen: `6241c3c` (kryptografin optimerad för storlek), `9ecc1a4` (taket
30 MB) och `33dd9b1` (beslut 36). Resten av grenen granskades i 0109 och 0111. Jag skrev inte koden.

Mina tester ligger i fyra filer; en rad i varje `lib.rs` tar in dem under `src/`:

- `crates/vy-serve/src/review_0113.rs`: fyra tester.
- `crates/vy-id/src/review_0113.rs`: ett test.
- `crates/vy-cli/tests/review_0113.rs`: fem tester.
- `crates/vy-cli/src/review_0113.rs`: ett test.

Sju är gröna. Fyra är ignorerade och visar fynd 2, 3, 7 och 8.

**Dom.** Slå ihop när fynd 4 och 7 är rättade, och ta ställning till fynd 8 före provet. Det som
håller: sidan når reläet under sajtens egen origin, en annan sajt kan inte registrera eller hämta
där, startfilerna gör det de säger, `release.yml` vägrar att släppa en klient medan bilaga J är under
arbete, och inget fryst är rört.

- **Löst:** utan beslut 36 kunde Brev aldrig ansluta mot den publika servern (fynd 1).
- **Bör, före publik lansering:** en enda avsändare fyller hela reläet i 30 dagar (fynd 2), och
  enheterna har inget tak av sitt eget (fynd 3).
- **Bör, nu:** dokumenten säger emot koden (fynd 4).
- **Notering:** två fönster på samma dator delar adress hos reläet (fynd 5). `6241c3c` räckte inte
  och behövs inte längre (fynd 6).
- **Liten:** två dokument säger fortfarande 25 MB (fynd 7).
- **Ditt beslut:** med beslut 36 får en ny nyckel samma Brev-enhet som den gamla efter ett ja
  (fynd 8).

**Vad ändrades.**

- Ägarens ändrade beslut 4, 19 och 20 står i README, hotanalyserna och CLAUDE.md.
- Sidan Brev har ett originblock som Arena. `vy-publish build --origin` skriver sajtens origin i
  det, och reläet är `/_vy/brev/` under den.
- Bilden sätter `VY_BREV_RELAY=1` och publicerar Brev före en släppt klient.
- Provbygget får "Brev - person 1.cmd" och "Brev - person 2.cmd". Arena och Tassar via servern
  fyller i serverns ID-tjänst.
- `6241c3c`: `opt-level = "s"` för `vy-brev`, `curve25519-dalek` och `ed25519-dalek`.
- `9ecc1a4`: SPEC-12.3.1 säger 30 MB i stället för 25. Testet, CI och `release.yml` följer med.
- `33dd9b1`: `messaging` frågas om för en sida i SPEC-7.4.7-läget, som `identity`. Frågan börjar med
  "Obekräftad", och svaret gäller origin och hela nyckeln.

**Spec-id som berörs.** SPEC-12.3.1 (`9ecc1a4`). SPEC-7.4.7, SPEC-8.2.6 och SPEC-J.2.1 (`33dd9b1`).
`spec_trace.py` ger 267 av 267. `docs/SPEC-fryst.txt` och `docs/ABI-1.0.md` till `1.6` är orörda.

**Risk.** Reläet är på en publik server och delar volym med ID-tjänsten. Inget riktigt brev ska gå
genom Brev (beslut 4). Det som står på spel är att brev kommer fram, volymen och minnet (fynd 2 och
3), och vem som får användarens Brev-enhet (fynd 8).

**Bevis** (felsökningsbygge).

- Mina tester: `vy-serve` 2 gröna och 2 ignorerade, `vy-id` 1 grönt, `vy-cli` 4 gröna och 2
  ignorerade.
- Vid `33dd9b1`: `vy-cli` `release` 9 gröna, `abi_doc` 15 gröna (de frysta listningarna och den
  frysta texten) och `brev_shell_tests` 5 gröna. `vy-manifest` 34 gröna.
- CI: `size` var röd vid `0086239` (177 688 byte över) och vid `6241c3c` (25 119 448 byte, 119 448
  över). Vid `9ecc1a4` är alla jobb gröna.
- Guldbilderna är orörda sedan 0111.

**Nya beroenden.** Inga.

**Hotbild.** Ändrad, ingen ny import: reläet är på publikt (beslut 20), och `messaging` ges till en
obekräftad utgivare (beslut 36, hotanalysens punkt 12). Punkt 12 saknar fynd 8.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| 1. Missbruk av reläet | Se tabellen under. |
| 2. Sajtens egen origin, och en annan sajt | Rätt. `brev.wasm` byggd ur `0086239` har originblocket en gång, och `vy-publish` skriver sajtens origin i blocket och i `net`. Reläets origin är `vy://` och serverns värd, samma server (författarens `the_relay_is_under_the_origin_the_site_wrote`). En annan sajts sida får av plånboken en enhet för sin egen origin. Reläet avvisar dess publicering, också över en färsk fråga, och den har ingen kö här (grönt). Författarens test av samma sak använder en påhittad fråga och avvisas för frågan, inte för origin. `keys` och `send` svarar alla, som de svarar vem som helst med `curl`. Ett brev Ada skriver på en annan sajt når Bo som från en ny enhet (läge 2), och sedan är Adas konto i läge 2 tills Bo skriver (SPEC-J.2.4). Bara Ada själv kan orsaka det (grönt). |
| 3. Startfilerna | `VY_DATA_DIR` läses först av allt och bär identiteten, plånboken, besluten och cacherna (`paths.rs`); varje person får sin mapp. `VY_ID_SERVICE` fyller bara i rutan för att logga in, i den körningen (`shell.rs`): den byter en tjänst användaren valt förut, men bara i rutan, aldrig ett konto som är inloggat, och `id-service.txt` skrivs först efter en lyckad inloggning. Varje `.cmd` kopieras och prövas för CRLF, och `.gitattributes` ger CRLF (grönt). Stegen i filerna stämmer sedan `33dd9b1`. |
| 4. `release.yml` | Vägrar fortfarande. Steget körs mot statusraden som i dag, med 1.6 fryst och J under arbete, och med båda frysta: de två första vägras, den tredje släpps, och en generalrepetition bygger. Varje senare jobb kräver steget (grönt). `release.rs` ändrades bara för sajtens lista och `VY_BREV_RELAY=1`. |
| 5. Dokumenten | Inte helt, se fynd 4 och 7. CLAUDE.md stämmer. |
| 6. Main | Inget fryst är rört. ABI 1.6 är fortfarande under arbete, och bilaga I är orörd. SPEC-7.4.7 är en av de åtta meningar bilaga G hänvisar till, och den handlar om samma sak. Arena får bara Brev bredvid sig i `VY_SITE_AHEAD`. |

**Fråga 1.** Värden har ingen AAAA-post enligt ett uppslag härifrån, så över Railway räknas varje
IPv4-adress för sig.

| Missbruk | Vad begränsar det | Test |
| --- | --- | --- |
| Disken, kuvert | 50 000 kuvert i alla köer, omkring 200 MB. Högst 1 000 och 32 MiB i en kö, 30 dagar. En kropp är högst 1 024 byte. | `brev_relay_counts_senders_queues_and_the_whole`, `brev_relay_queue_has_a_cap_and_a_ttl`, `brev_relay_reads_at_most_a_kilobyte_over_a_socket` |
| Disken och minnet, enheter | Tre enheter per konto, annars bara ID-tjänstens tak (fynd 3). | `review_0113_an_account_keeps_three_devices_on_the_relay` (grönt) |
| En mottagares kö | 50 kuvert från en adress i en kö; 20 adresser fyller den (0111, fynd 5, godtaget i beslut 21). | `review_0111_one_home_network_cannot_fill_a_queue` (ignorerat) |
| Hela reläet | Inget utöver det ovan (fynd 2). | `review_0113_one_sender_cannot_fill_the_whole_relay` (ignorerat) |
| Trådarna | Två väntande hämtningar, en per konto och adress. | `brev_relay_waiting_fetches_are_bounded` |
| Konton i mängd | ID-tjänsten: tio om dygnet per adress, högst 100 000. | `vy-id`, `tests.rs` |
| Metadata utifrån | `keys` säger vilka namn som har Brev och tar en engångsnyckel, 120 i minuten per adress. `send` svarar 404 eller 410, så den som frågar ser om en enhet finns eller har bytts. | `brev_relay_hands_out_each_one_time_prekey_once`, `review_0109_the_relay_counts_a_v6_network_as_one` |
| Metadata inifrån | Mottagarens enhet, tid, storlek och adress, som README säger. Serverns logg hos Railway har dessutom verb, status och svarets längd för varje anrop. | `review_0109_brev_relay_logs_no_body_and_no_key` |

## Fynd

**1 (blockerade provet, löst i `33dd9b1`). Brev kunde inte ansluta mot den publika servern.**

- En värd under `up.railway.app` kan inte ha en `_vy.`-post, och SPEC-J.2.1 gav aldrig `messaging`
  i SPEC-7.4.7-läget.
- Det första `msg_device` fick `E_DENIED`, sidan sade "Du har sagt nej till brev på den här sajten",
  och startfilernas steg 2–6 kom aldrig. Reläet var ändå på, öppet för `curl` men för ingen klient.
- Efter `33dd9b1` frågar klienten ("Obekräftad …"), och plånboken publicerar enheten (prövat i
  testet för fynd 8).
- Byter sajten till en egen domän senare krävs både `VY_HOST_NAME` och `VY_SITE_ORIGIN`, annars är
  reläets origin en annan än sidans.
- Test: `review_0113_brev_opens_where_messaging_can_be_granted` (`vy-cli`), rött före `33dd9b1`,
  grönt nu.

**2 (bör, före publik lansering). En avsändare fyller hela reläet i 30 dagar.**

- `max_total` (50 000) är en pool för hela reläet, och varje adress får 1 000 kuvert.
- 50 IPv4-adresser, eller 50 /64 ur ett /56, fyller den med kuvert till 50 egna konton som ingen
  kvitterar. 50 konton tar fem dagar från en adress, eller ett dygn från fem.
- Sedan får varje brev på reläet 503, tills kuverten blir för gamla efter 30 dagar.
- Prövat med alla gränser delade med 50: 1 000 kuvert från ett /56 till 50 egna köer, och Adas brev
  till Bo från en annan adress får 503.
- Beslut 21 godtar att en kö fylls, inte hela reläet. Leveransnyckeln hjälper inte här, eftersom
  köerna är avsändarens egna.
- Rättning: när reläet är fullt går först kuvert i köer som inte har hämtats på länge, eller så
  räknas taket per mottagarkonto.
- Test: `review_0113_one_sender_cannot_fill_the_whole_relay` (`vy-serve`), ignorerat.

**3 (bör, före publik lansering). Enheterna har inget tak av sitt eget.**

- Ett konto behåller tre enheter, den nuvarande och två ersatta (grönt).
- En enhet med 100 engångsnycklar är 4 021 byte, och med sin katalog tar den 8 KiB av volymen. I
  minnet har den sitt paket och hashar av de 4 096 senaste kuverten den tagit, upp till 132 KiB.
- Bara ID-tjänstens 100 000 konton begränsar det: 300 000 enheter tar 2,5 GB av volymen, bredvid
  kuvertens 200 MB, och upp till 40 GB minne (räknat).
- Det går långsamt över IPv4, tio konton om dygnet per adress, men inget säger stopp.
- Rättning: ett tak för enheter på reläet, och ett för de kvitterade hasharna tillsammans.
- Test: `review_0113_the_relays_devices_fit_its_own_budget` (`vy-serve`), ignorerat.

**4 (bör). Dokumenten säger emot koden.**

- README, under reläet: "Bilden (`Dockerfile`) sätter inte variabeln, så den publika servern har
  inget relä." Det gör den nu.
- Hotanalysens "Läget": "Brev stannar på sin gren … och reläet är av som standard."
- README, steg 2: "väntar på beslut 22 och 24–35". De är tagna.
- Test: inget, eftersom det är text.

**5 (notering). Två fönster på samma dator delar adress hos reläet.**

- Reläet låter en hämtning per adress vänta (0109, fynd 3), och person 1 och 2 på samma dator har
  samma adress.
- Den ena får tomma svar direkt och väntar då allt längre, upp till 60 s. Ett brev till den personen
  kan ta upp till en minut.
- Skriv det i `Instruktioner.txt`, eller låt en hämtning per konto vänta.
- Test: `brev_relay_waiting_fetches_are_bounded` visar regeln.

**6 (notering). `6241c3c` räckte inte och behövs inte längre.**

- Den sparade 58 240 byte. `9ecc1a4` höjde i stället taket.
- Jag ser ingen risk för kryptot: `opt-level` byter inte backend i `curve25519-dalek`, och `subtle`
  håller sina jämförelser i konstant tid.
- Ingen har mätt tiden. Reläet och ID-tjänsten prövar signaturer under sitt lås, och plånboken gör två
  X25519 per kuvert.
- Ta bort raderna, eller mät före och efter som Cargo.toml säger om de andra cratesen.

**7 (liten). Två dokument säger fortfarande 25 MB.**

- `9ecc1a4` ändrar SPEC-12.3.1, testet, båda arbetsflödena och raden om generalrepetitionen.
- Men `docs/RELEASING.md` säger att releasen stoppas "om klienten är över 25 000 000 byte", och
  `docs/MAC.md` säger "under SPEC-12.3.1:s 25 MB".
- Kommentaren i `vy-render/src/text.rs` och `BUILD-NOTES` är historia och får stå.
- Test: `review_0113_the_size_cap_is_the_same_everywhere` (`vy-cli`), ignorerat.

**8 (ditt beslut). Beslut 36: en ny nyckel får samma Brev-enhet som den gamla.**

- Beslutet följer reglerna. Bilaga J är under arbete, och SPEC-7.4.7 och SPEC-8.2.6 står utanför
  det frysta. Efter ett uppslag som misslyckades (SPEC-7.4.8) nekar `vy-proto` allt utom `net`, också
  `messaging`.
- Det som ändras: hotanalysen sade förut att `messaging` var "strängare än `identity`: den som bara
  tagit webbservern kan inte få en Brev-enhet". Nu räcker webbservern och ett ja.
- Svaret är bundet till nyckeln, men plånbokens enhet är bara originens (SPEC-J.2.7). En sida med en
  ny nyckel frågas på nytt, och efter ett ja har den samma enhet som förut, med sessionerna och
  kontakterna användaren redan sagt ja till.
  - I steg 1 läser den alltså det som kommer och skriver i användarens namn i varje samtal, utan ny
    fråga.
  - Kontakterna ser ingenting, eftersom enheten är densamma.
  - På en bekräftad sajt pinnas nyckeln, och en ny kräver den gamlas signatur (SPEC-7.4.4).
- Frågan säger lite här. `VY_KEY` är inte satt hos Railway enligt `docs/notes/v0.6.0.md`, så
  servern signerar med en ny nyckel vid varje bygge av main. Varje bygge ger frågan igen, och en
  nyckel från den som tagit över värden ser likadan ut.
- Vem kan ta över värden: Railway, den som kan pusha till main, och den som har ägarens konton. Samma
  personer kan redan låta ID-tjänsten ljuga om en nyckel (hotanalysen, punkt 6), men då ser kontakterna
  en ny nyckel. Här ser de inget.
- Bedömning: godtagbart för provet, som inte bär riktiga brev (beslut 4), om två saker görs:
  - Sätt `VY_KEY` hos Railway före provet, så att frågan bara kommer när nyckeln verkligen byts.
  - Låt en ny nyckel vid en obekräftad origin ge en ny enhet, som kontakterna ser i läge 2. Gör det
    före den externa granskningen, eller skriv in det som en känd gräns i punkt 12.
- Test: `review_0113_another_key_at_an_unconfirmed_origin_gets_another_device` (`vy-cli`), ignorerat.
  Båda nycklarna frågas, och båda sidorna får samma enhet.

## Det jag inte prövade

- `cargo test --workspace` och konformansen. Modulernas wasm finns inte i min arbetskopia, så
  `vy-cli`:s tester av budget och guldbilder kan inte köras här. CI är grön vid `9ecc1a4`.
- Windows-bygget och klienten mot den riktiga servern. I dag svarar servern 405 på
  `/_vy/brev/nonce` och 404 på `/brev`, eftersom main inte har Brev.
- Att Railway skriver `X-Real-IP` och ersätter en som klienten skickar. Volymens storlek och minnet
  hos Railway.

## Rekommendation

- Merge efter fynd 4 och 7.
- Före provet: ta ställning till fynd 8. Sätt `VY_KEY` hos Railway, och bestäm om en ny nyckel ska ge
  en ny enhet nu eller före den externa granskningen.
- Före publik lansering: rätta fynd 2 och 3, och ta då bort `#[ignore]` från deras tester.
- Fynd 5 och 6 kan följa med.

## Efter granskningen

Koordinatorn rättade fynd 4 och 7 i commitet efter den här sidan. Rättningen rör bara dokument.

- **Fynd 4.** README säger nu att bilden slår på reläet sedan ägarens ändring. Hotanalysens läge säger att Brev ligger på main och ska granskas före en publik lansering. Steg 2 väntar inte längre på besluten.
- **Fynd 7.** `docs/RELEASING.md` och `docs/MAC.md` säger 30 MB.
- **Fynd 8.** Ägaren ombeds sätta `VY_KEY` hos Railway före provet. Nyckeln görs på hans egen dator och går aldrig genom projektet. Att en ny nyckel ska ge en ny enhet står som krav före den externa granskningen.
- **Fynd 2, 3, 5 och 6.** De står kvar med sina ignorerade tester, före en publik lansering.
