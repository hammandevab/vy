# Brev: säkra brev mellan Vy-ID

> **Steg 1, 1b och 2.** Säker text mellan två Vy-ID genom reläet, bara i minnet: plånboken, reläet, ABI 1.7
> (SPEC bilaga J, fryst sedan v0.9.0), frågorna i klienten och sidan `modules/brev`, och sedan steg 1b
> dold avsändare: reläet ser inte vem som skickar ett kuvert. **Steg 2, förseglad text (bilaga K,
> ABI 1.8, fryst sedan v0.9.0), är byggt i delar** (beslut 22): sidan `modules/brev` är förseglad och ser
> aldrig ett brevs text; vad som står kvar i fönstret står under "Steg 2". Inget här skyddar ett
> riktigt meddelande än.
> **Protokollkoden i `crates/vy-brev` har inte granskats av någon kryptograf.** Ägaren ändrade den
> 16 december 2026 när det ska ske: en extern granskning görs före en publik lansering, inte före
> prov eller sammanslagning med main (beslut 4 och 19). Produktspecifikationen säger detsamma
> ("extern kryptografisk granskning före publik lansering"). Bilagorna J och K är frysta
> med v0.9.0: det låser hur en sida ber om brev, inte protokollet i `vy-brev`, som granskningen får ändra. Brev
> är ett prov i v0.9.0 också, och sidan säger det.
>
> **Brev slås ihop med main och provas i Windows-provbygget** (beslut 19, ändrat av ägaren den 16
> december 2026). Den publika sajten är ID-tjänst och kör reläet: bilden sätter `VY_BREV_RELAY=1`
> och sidan Brev, som låg där före sin release (beslut 20, ändrat samma dag).
> `vy-serve` har reläet av som standard utan variabeln.
>
> **Prova på Windows.** Provbygget har två startfiler, "Brev - person 1.cmd" och "Brev - person
> 2.cmd", som öppnar `vy://www.vyber.se/brev` med var sin plånbok
> (`VY_DATA_DIR`) och sajten förvald som ID-tjänst (`VY_ID_SERVICE`). Sajten ligger på ägarens
> domän sedan den 17 december 2026, med utgivarens nyckel i DNS (`_vy.www.vyber.se`, SPEC-7.4.5).
> Saknas posten frågar VyberWeb först om sidan får kontakta sin server och sedan om Brev, båda med
> orden att utgivaren inte är bekräftad (SPEC-7.4.7, SPEC-J.2.1, beslut 36), som under
> `up.railway.app`.

## På fem minuter

**Vad Brev är.** En budbärare som Signal, men en Vy-sida: brev mellan två personer och i grupper,
krypterade hela vägen, med ditt Vy-ID som konto i stället för ett telefonnummer. Produkten beskrivs
i ägarens specifikation (Implementation Specification 2.0, 252 krav). Dess tekniska val (Swift,
Kotlin, SQLite, Go, APNs, FCM) gäller inte här: allt byggs på Vys sätt.

**Hur säkert.** Sju saker, som ägaren valde:

1. **Reläet är dumt.** Servern lagrar och skickar vidare förseglade kuvert per mottagarenhet, en tid.
   Den ser aldrig en text och har ingen nyckel som öppnar ett brev.
2. **Nycklarna finns bara i klientens plånbok**, i fönstrets process, aldrig i sidan och aldrig på
   servern. Sidan ber klienten försegla och öppna, som den i dag ber om ett intyg (`id_sign`).
3. **Förseglad text (steg 2).** Klientens lilla, granskade del öppnar brevet och ritar texten rakt in
   i display listen. Sidan flyttar bara handtag den inte kan läsa. Då kan inte ens en elak version av
   sidan läcka ett brev.
4. **Ingenting i vila.** Sidan får ingen lagring: historiken finns i minnet medan fönstret är öppet.
5. **Kod som går att kontrollera.** Signerade paket och reproducerbara byggen, som Vy redan har.
6. **Vy-ID, inte telefonnummer.**
7. **Ingen pixelström.** Varianten där servern ritar och klienten visar bilder är struken: då läser
   servern allt.

**Vad som är gjort nu.** Fas 0: det här dokumentet, hotanalysen (`docs/reviews/hotanalys-brev.md`),
förslaget till ABI 1.7 (`docs/brev/bilaga-J-forslag.md`) och spiken `crates/vy-brev` (kuvertet, X3DH
och Double Ratchet på `ring` och `curve25519-dalek`). Steg 1 (se "Leveranssteg"): plånboken håller
enheter, sessioner och pinnade nycklar (`vy_id::brev`), reläet står i `vy-serve` under
`/_vy/brev/`, bilaga J står i `SPEC.md` som ABI 1.7 under arbete med värdsidan i `vy-runtime`, SDK:t
har `vy_sdk::msg`, fönstret frågar i sin egen rad, sviten svarar utan användare (SPEC-J.2.10), och
sidan `modules/brev` har kontakter, samtal och skrivruta. Steg 1b (beslut 8): varje kuvert är förseglat
till mottagarenhetens identitetsnyckel med avsändarens certifikat inuti, som Signals dolda avsändare, så
att reläet bara ser mottagarens enhet och längden. Inga nya beroenden.

**Känd gräns i steg 1.** Sidan får texten: `msg_open` lämnar den till sidan, och sidan lämnar texten
till `msg_seal`. En elak version av sidan, eller en sajt som tagits över, kan alltså läsa och skicka
vidare det användaren läser och skriver i den. Nycklarna kommer aldrig ut, och reläet ser bara kuvert,
men skyddet mot sidan själv kommer först med steg 2 (förseglad text). Tills dess ska Brev inte bära
något som inte tål att sajten läser det.

**Det viktigaste att bestämma** (alla beslut, med motivering, står sist):

| Beslut | Rekommendation |
| --- | --- |
| libsignal (AGPL-3.0) eller egen implementation av Signals publicerade protokoll | Egen, på `ring` och dalek-cratesen, som spiken; extern granskning före riktig användning |
| Extern kryptografisk granskning: när | **Ändrat av ägaren** den 16 december 2026: före publik lansering, inte före prov eller sammanslagning med main (beslut 4) |
| Bilaga J som ABI 1.7 | Ja till förslaget för steg 1; förseglad text i en senare bilaga |
| Postkvant (ML-KEM, PQXDH och SPQR): kräver en ny crate | Ja före publik lansering, inte i steg 1 |
| Grupper: parvis kryptering eller MLS (RFC 9420) | Parvis upp till 100 medlemmar i steg 3; MLS när grupper på 1 000 behövs |
| Nyttolastens art (text eller sidans data) i bilaga J innan den fryses (beslut 23) | **Beslutat**, taget den 16 december 2026 av ägarens ombud, enligt rekommendationen: arten står i SPEC-J.2.3, J.2.4 och J.2.9 och är byggd |
| Bilaga K som ABI 1.8, förseglad text (beslut 22–35, i `docs/brev/bilaga-K-forslag.md`) | **Beslutat**: ägaren sade ja till att bygga steg 2 nu den 16 december 2026 (beslut 22), och ägarens ombud tog 24–35 samma dag enligt rekommendationen; ägaren kan ändra dem |

**Vad som inte går på Vy.** Telefonnummer och SMS, push genom APNs och FCM, röst- och videosamtal,
kamera, mikrofon och video, betalplånboken (OPS-004) och moln-AI. Skälen står i kravkartan.

**Nästa steg.**

1. Ägaren provar Brev i Windows-provbygget mot den publika sajten, som är ID-tjänst och kör reläet.
2. Steg 2, förseglad text, byggs nu som ABI 1.8 efter `docs/brev/bilaga-K-forslag.md` och hotanalysen
   `docs/reviews/hotanalys-forseglad-text.md` (beslut 22; 23–35 är tagna). Sidan får handtag i
   stället för text, klienten ritar breven och har skrivrutan och sökrutan, och texten finns bara i
   fönstrets process.
3. Extern kryptografisk granskning av spiken, steg 1, 1b och 2 före en publik lansering (beslut 4).

---

## Vad Brev är

Brev är tre delar som delar ett format:

- **Sidan** (`modules/brev`, byggd i steg 1, förseglad i steg 2): en vanlig Vy-sida med `"abi":
  "1.8"` och `messaging` {sealed: true}. Den lägger ut konversationerna och flyttar kuvert mellan
  plånboken och reläet; klienten ritar breven och har rutan användaren skriver i. Den har `net` mot
  sin egen origin och capabilityn `messaging`, men ingen `storage`.
- **Plånboken** i klienten (`vy_id::wallet`, utökad): håller användarens Vy-ID som i dag, och för
  Brev en enhet per sajt med enhetens nycklar och sessionerna med andras enheter.
- **Reläet** (`/_vy/brev/` i `vy-serve`): publika nyckelpaket och en kö av kuvert per enhet.

Gemensamt för alla tre är `crates/vy-brev`: kuvertets format, nyckelpaketen och protokollkoden.

## Säkerhetsmodellen

| | Vad det betyder | Vad det inte skyddar mot |
| --- | --- | --- |
| Dumt relä | Reläet lagrar publika nyckelpaket och kuvert, med en tid att leva, och prövar Ed25519-signaturer på det enheter publicerar och på bevisen för att hämta en kö. Sedan steg 1b ser det inte vem som skickade ett kuvert. | Metadata: reläet ser vilken enhet som får ett kuvert, när, hur stort (i block om 160 byte) och från vilken adress; en adress som också hämtar en kö kan kopplas till sin enhet. |
| Nycklar i plånboken | Enhetens nycklar och sessionernas kedjor finns i en tråd i fönstrets process. Sidan får publika nycklar, signaturer, kuvert och (i steg 1) text, aldrig en nyckel. | I steg 1 läser sidan texten. En elak version av sidan kan läsa det som kommer medan den körs. |
| Förseglad text | Steg 2: sidan får handtag, klienten ritar texten. Sökning och sammanfattning görs av klienten eller av en läsare utan nät. | Det som syns på skärmen, och det som läcker genom mått och tid; se hotanalysen, punkt 15. |
| Inget i vila | Sidan har ingen `storage`. Plånboken sparar aldrig en text. | Plånbokens fil med enhetens nycklar (ägarbeslut 6). En upplåst dator med Brev öppet. |
| Kontrollerbar kod | Signerade paket, pinnad utgivarnyckel, transparenslogg för nycklar, reproducerbara byggen. | En elak version till en enda användare: loggen visar nycklar, inte paket (ägarbeslut 13). |
| Vy-ID | Kontot är ett Vy-ID. Kontots nyckel går i god för varje enhet; ID-tjänstens certifikat säger vems kontot är. | En ID-tjänst som ljuger om vems en nyckel är, första gången två personer skriver; se hotanalysen, punkt 6. |
| Ingen pixelström | Servern ritar ingenting. | – |

Vy ger tre saker som en vanlig app inte har, och som Brev bygger på: sidan kan inte läsa pixlar
(SPEC-6.1.1), så det klienten ritar åt den är osynligt för den; klientens egen rad kan ingen sida rita
i (SPEC-9.6.1), så en fråga där är alltid klientens; och en flikprocess utan nät och filer
(SPEC-9.1.3) kan be om saker men inte göra dem.

## Arkitekturen

```
 Adas dator                                       Reläet (vy-serve)                     Bos dator
+--------------------------------------+        +---------------------------+        +---------------------------+
| Brev-sidan (wasm)                    |        | /_vy/brev/                |        | Brev-sidan (wasm)         |
|   ritar, tar emot tangenter,         | kuvert | nyckelpaket (publika)     | kuvert |                           |
|   flyttar kuvert; ingen storage      | -----> | en kö per enhet, med TTL  | -----> |                           |
|        |  msg_seal / msg_open        | HTTPS  | prövar signaturer         | HTTPS  |        |                  |
|        v  (ABI 1.7, bilaga J)        |        | ingen nyckel som öppnar   |        |        v                  |
| Klienten, fönstrets process          |        +---------------------------+        | Klienten                  |
|   plånboken (vy_id::wallet):         |                                             |   plånboken               |
|   Vy-ID-nyckeln, enheten för sajten, |                                             |                           |
|   sessionerna (vy-brev)              |                                             |                           |
|   frågor i klientens egen rad        |                                             |                           |
+--------------------------------------+                                             +---------------------------+
```

### Sidan

| Gör | Gör inte |
| --- | --- |
| Ritar listan av konversationer och breven (steg 1), eller platser för dem (steg 2) | Har en nyckel, någonsin |
| Hämtar en fråga från reläet och ber plånboken om enhetens publicering och bevis (`msg_device`) | Bestämmer vem ett brev får gå till utan användarens ja |
| Hämtar en motparts nyckelpaket och ber plånboken försegla (`msg_seal`) | Sparar något på disk |
| Hämtar sin kö och ber plånboken öppna (`msg_open`), kvitterar det den tagit emot | Öppnar ett kuvert själv |

### Klienten och plånboken

Plånboken är den tråd i fönstrets process som redan håller Vy-ID (`vy_id::wallet`,
`docs/identitet/README.md`). Den utökas med Brev-delen, skriven med `crates/vy-brev`:

- **En enhet per sajt och konto.** Den görs första gången en sajt med `messaging` frågar: en
  X25519-identitetsnyckel, en Ed25519-nyckel som signerar för enheten, en signerad förnyckel och
  engångsnycklar. Vy-ID-nyckeln signerar enhetens certifikat, och det är allt den signerar för Brev.
  Ingen nyckel som öppnar något görs ur Vy-ID-nyckeln: den kan hämtas från ID-tjänsten med
  lösenordet, och den som gissar lösenordet ska inte kunna läsa gamla brev.
- **Sessioner**, en per motpartsenhet, med Double Ratchets kedjor: högst 256 per sajt, och av dem
  högst 32 med enheter som användaren inte har sagt ja till (främlingars första brev och okända
  enheter). En sådan trycker aldrig ut en session som användaren har sagt ja till (granskning 0109,
  fynd 2).
- **Pinnade konton**: plånboken minns vilken kontonyckel och vilken enhet varje motpart hade, per
  sajt. En ny nyckel eller en ny enhet är ett byte: brevet öppnas med läget 2 ("ny enhet, bekräfta"
  i sidan), och inget förseglas till den förrän användaren har sagt ja i klientens rad, som när
  Signal säger att säkerhetsnumret har ändrats (fynd 1).
- **Frågor i klientens rad** (som `identity`, SPEC-11.3.8): om `messaging` första gången, om att skriva
  till ett nytt konto, och om att godta en ny nyckel eller enhet. Frågorna kräver ett tryck i sidan
  precis innan.
- **Prövningen görs här**, inte i flikprocessen: manifestet, användarens svar, trycket, att fliken
  visas, takten (SPEC-J.2.7 i förslaget).

### Reläet: `/_vy/brev/` i `vy-serve`

Byggs i steg 1, som `/_vy/id/` och `/_vy/keep/`: varje anrop en `POST` med en binär kropp som börjar
med versionen 1. Formaten och prövningen ligger i `crates/vy-brev`, så att reläet och plånboken läser
samma byte.

| Verb | Kropp | Svar | Prövning |
| --- | --- | --- | --- |
| `nonce` | – | en fråga, 32 byte, som gäller två minuter, en gång | per adress |
| `device` | fråga, publicering | – | `verify_publication`; Vy-ID-certifikatet med `vy_id::verify_cert` mot reläets egen ID-tjänst och dess nyckel lika med enhetens kontonyckel; certifikatet i sin tid, eller utgånget högst ett dygn (fynd 7); en ny enhet för kontot ersätter den gamla, vars kö står kvar åt den (steg 1, fynd 1); högst 10 000 enheter på reläet, nuvarande och ersatta tillsammans (granskning 0113, fynd 3); när de är så många får ett konto som har en enhet där ändå en ny, i stället för sin äldsta, och ett konto som inte har någon får 503 `the relay is full`, som sidan visar som "Brev är fullt just nu" (granskning 0138, fynd 2). Ett nej är 403, och två av dem säger varför med orden sidan läser (`modules/brev/src/relay.rs`, granskning 0132): `not an account of this ID service` och `the account's certificate has run out`; sidan visar då "Ditt Vy-ID fungerar inte här" |
| `keys` | ID-tjänst, kontots nummer | ett nyckelpaket med en engångsnyckel, som då är reläets inte längre | per adress, så att ingen tömmer någons engångsnycklar fort |
| `send` | ett kuvert | dess id i kön | `vy_brev::peek`: bara kuvert av den förseglade formen (steg 1b), och till en enhet som finns; 60 i minuten per adress (IPv6 per /64), högst 50 väntande från en adress i en kö och 1 000 i alla, 1 000 i en kö och 50 000 på reläet (fynd 3); när de 50 000 är fulla ändå fem till i varje kö och fem från varje adress, och annars 503 (granskning 0113, fynd 2); 410 till en ersatt enhet; ingen avsändare krävs, och ingen syns |
| `fetch` | fråga, bevis, markör, och en byte med vad den ber om: 1 att reläet får vänta, 2 nästa fråga | kuvert efter markören, och sist nästa fråga när den bad om den; väntar en stund när inget finns, högst två i taget och en per konto och adress; en ersatt enhet får det som är kvar och sedan 410 | `verify_proof` med enhetens nyckel; nästa fråga räknas per enhet, högst 120 i minuten (granskning 0119), och gäller bara enhetens egen `fetch` och `ack`, högst två ute (granskning 0139) |
| `ack` | fråga, bevis, kuvertens id, och 2 när den ber om nästa fråga | –, eller nästa fråga | bara egen kö; nästa fråga som för `fetch` |
| `delete` | fråga, bevis | – | tar bort enhetens kö och nyckelpaket |

Det reläet sparar: nyckelpaketen (publika) och köerna, på volymen som ID-tjänstens konton, med en tid
att leva (ägarbeslut 7). Det sparar inga kroppar i loggen och inga adresser längre än räknarna behöver;
vilken adress ett kuvert kom från finns bara i minnet, och vem som skickade det vet reläet inte (steg 1b).

**Reläet är av som standard i `vy-serve`** (beslut 20). Servern öppnar det bara när det slås på med
`VY_BREV_RELAY=1` eller `--brev-relay`, och bara på en sajt som är ID-tjänst. Av svarar allt under
`/_vy/brev/` 404, också på en ID-tjänst, och ingenting sparas för det. Testet
`brev_relay_is_off_unless_it_is_turned_on` prövar båda lägena. Bilden (`Dockerfile`) sätter
variabeln sedan den 16 december 2026, när ägaren ändrade beslut 20 för sitt prov: den publika
servern har ett relä. Granskning 0113 fann två sätt att fylla det (fynd 2 och 3); de är rättade så
som står härnäst.

**Ett fullt relä är inte fullt för alla** (granskning 0113, fynd 2). Förut räckte 50 adresser och 50
egna konton för att fylla de 50 000 kuverten med kuvert till de egna köerna, som ingen kvitterar, och
sedan fick varje brev på reläet 503 i 30 dagar. Nu tar varje kö fem kuvert till när de 50 000 är
fulla, och varje adress får ha fem sådana som väntar. Den som fyller reläet genom sina egna köer
fyller alltså ingen annans. Kuverten som kom på det sättet räknas för sig, också i filens namn (det
slutar på `-p`), så att en omstart inte gör om räkningen per kö och ett kuvert som en främling lagt i
någons kö innan reläet blev fullt inte tar mottagarens fem. Räkningen per adress börjar om vid en
omstart, som de andra gränserna per adress, eftersom adressen aldrig skrivs till disk. Inget kuvert som väntar tas någonsin bort för att
göra plats. Det valdes framför de två andra sätten granskningen nämnde:

- Att först ta bort kuvert i köer som inte har hämtats på länge låter en främling ta bort andras brev
  billigt. Den som fyller reläet håller sina egna köer färska genom att hämta, eller byter ut sitt
  skräp genom att kvittera och skicka igen, 60 i minuten per adress, och då är det breven till den
  som är bortrest som går. Att ta bort ur den längsta kön går inte heller: med `send` öppet för alla
  (beslut 21) sprider den som fyller reläet sitt skräp i allas köer, och då är det köerna med riktiga
  brev som blir längst.
- Att bara räkna taket per mottagare, utan ett tak för hela reläet, ger volymen ett tak bara genom
  taket för enheter: 10 000 köer om 1 000 kuvert, omkring 40 GB.

Det som återstår: den som har en adress per kö kan fylla också de fem, som den redan i dag kan fylla
en hel kö med tjugo /64 (beslut 21, granskning 0111, fynd 5). Att stänga en kö kostar alltså ungefär
en adress, inte femtio för alla. Med leveransnyckeln (beslut 21, steg 4) kan i huvudsak kontakter
lägga kuvert i en kö, och då kan ingen främling ta någons fem. Testet är
`review_0113_one_sender_cannot_fill_the_whole_relay`, och
`brev_relay_keeps_a_promise_to_each_queue_when_it_is_full` visar räkningen per kö och adress, över en
omstart och efter en kvittering.

**Enheterna och hasharna har tak** (granskning 0113, fynd 3). Reläet håller högst 10 000 enheter,
nuvarande och ersatta tillsammans. Varje konto kan ha tre (den nuvarande och två ersatta), så 3 334
konton med tre var fyller taket. När det är fullt får ett konto som redan har en enhet på reläet
ändå en ny, till exempel när användaren byter dator: den nya tar platsen från kontots äldsta enhet,
en ersatt först och den nuvarande sist, så att antalet inte växer (granskning 0138, fynd 2). Räcker
inte kontots egna enheter för att göra plats, till exempel när taket har sänkts under antalet, tas
ingen bort och den nya får 503 (granskning 0138, B). Tas den
nuvarande bort på det sättet försvinner också det som väntade i dess kö, och den som skriver till den
får 404, så att sidan hämtar den nya enhetens nycklar. Ett konto som inte har någon enhet där får 503
med orden `the relay is full`; sidan säger då "Brev är fullt just nu" och att det inte finns plats
för fler, och försöker igen efter en paus. En enhet som redan finns registrerar sig som förut.
Reläet minns högst 65 536 kvitterade kuverts hashar för alla enheter tillsammans, och glömmer de
äldsta först; förut minns varje enhet 4 096, utan tak för alla. Hasharna är ett skydd till:
plånboken öppnar inte ett kuvert den sett förut. Testerna är
`review_0113_the_relays_devices_fit_its_own_budget`, `brev_relay_holds_at_most_max_devices`,
`brev_relay_remembers_at_most_max_seen_hashes` och, i sidan, `a_full_relay_is_said_as_such`.

**Filerna ligger så att taket håller** (granskning 0138, fynd 1). En katalog lämnar aldrig tillbaka
det utrymme dess namn har tagit: på ext4 tar en kö som en gång har haft 1 000 kuvert 68 KiB, också
när bara ett är kvar. Förut hade varje enhet en egen `q/`, som dessutom stod kvar när kön var tom,
och en ersatt enhet en fil `replaced` på ett block. Nu ligger alla köers kuvert i en katalog,
`brev/queue/`, med enhetens id först i varje namn, och den tar som mest vad de flesta kuvert som har
funnits samtidigt tog: uppmätt 11 MB för 100 000 kuvert, 16 MB efter att de alla har tagits ut och
lagts in på nytt tre gånger. En ersatt enhet märks med en tom fil, `replaced-` och tiden, som inte tar
något block. En start flyttar en enhets `q/` och `replaced` från förut dit de ligger nu
(`brev_relay_moves_the_files_of_before`). Den gamla filen `replaced` tas bort först när det nya
märket finns, och så länge den ligger kvar läser reläet den
(`brev_relay_keeps_a_device_replaced_when_its_mark_cannot_be_moved`). Den som går tillbaka till en
version före granskning 0138 får inte med sig kuverten i `brev/queue/` förrän versionen är tillbaka.
Den versionen läser inte heller de nya märkena, så en enhet som har ersatts efter driftsättningen ser
då ut som kontots nuvarande.

Det reläet då tar som mest, med block om 4 KiB och uppmätt på ext4: 50 000 kuvert och 5 för var och en
av 10 000 köer, ett block var och omkring 160 byte för namnet, omkring 426 MB; och 10 000 enheter, två
block var (katalogen och filen med alla engångsnycklar, med eller utan märket) och namnet, omkring
84 MB. Sammanlagt omkring 510 MB av volymen, under 520 MB. I minnet tar enheternas paket och hasharna
omkring 45 MB, under 64 MiB; engångsnycklarna tar så mycket som de är, inte vad vektorn växte till.
`review_0113_the_relays_devices_fit_its_own_budget` mäter en enhet och ett kuvert på disken och håller
reläet till de talen. Det som återstår: den som har 3 334 konton hos ID-tjänsten, tio om dygnet per
adress, kan fylla taket för enheter, och sedan får inget nytt konto plats förrän en enhet tas bort,
som ID-tjänstens eget tak på 100 000 konton kan fyllas. Konton som redan har en enhet där fungerar som
förut, också på en ny dator.

**En runda är ett anrop** (granskning 0119, fynd 1 och 2). Förut började varje runda med `nonce`, och
reläet räknar `nonce` per adress, högst 120 i minuten. En sida som reläet inte kan låta vänta går runt
var fjärde sekund. Då nådde nio sidor bakom samma adress taket, till exempel på ett kontor, en skolas
wifi, en mobiloperatörs CGNAT eller en VPN. Över taket svarade `nonce` och `keys` 429 resten av
minuten, och varje sida bakom adressen visade "Ingen kontakt".

- Nu ber sidans `fetch` om nästa fråga: den sista byten är 3, alltså 1 för att reläet får vänta och 2
  för nästa fråga. Reläet lägger frågan sist i svaret, efter kuverten.
- En `ack` över en fråga från ett svar ber om nästa på samma sätt, med en byte 2 efter kuvertens id.
  Svaret är då bara versionen och frågan.
- En fråga ur ett svar är enhetens egen (granskning 0139, fynd 1). Den gäller bara enhetens egen
  `fetch` och `ack`, inte en annan enhets och inte `device` eller `delete`. En enhet har högst två ute,
  en för vart och ett av två fönster med samma konto, och en tredje tar den äldstas plats. Förut var
  den en fråga som alla andra, och varje runda förnyade dess två minuter. Då höll en adress lika många
  frågor som dess konton gick runt med, utöver dem från `nonce`: granskaren höll 480 med två konton.
- Frågorna från `nonce` är därför lika många som förut, både per adress (120 i minuten, som gäller två
  minuter var) och på hela reläet (10 000). En fråga ur ett svar räknas inte bland dem. Utöver dem
  håller en adress högst två för varje enhet som går runt där, och reläet högst två för var och en av
  sina högst 10 000 enheter. En sida håller en fråga i taget.
- Frågorna i svaren räknas per enhet, högst 120 i minuten, inte per adress. En sida går runt högst 15
  gånger i minuten när den inte får vänta, och omkring 126 gånger när den kvitterar en kö på tusen
  kuvert, sexton åt gången. Över 120 har svaret ingen fråga, och sidan frågar `nonce` som förut.
- En fråga från en hämtning som väntade gäller två minuter från svaret, inte från början av väntan.
- Sidan använder en fråga från ett svar i högst en minut (`NEXT_MS`). En dold flik får inga bilder
  och kan sova längre, och då frågar sidan `nonce` i stället för att få 403.
- Reläet har frågorna bara i minnet, så efter en omstart får en sida 403 över en fråga från ett svar.
  Sidan frågar då `nonce` genast, en gång, och visar inte "Ingen kontakt" (granskning 0139, fynd 2).
  Samma sak gäller när en enhets fråga har fått lämna plats åt två nyare. Ett 403 över frågan från
  `nonce` är ett fel, som förut.

En runda är alltså ett anrop i stället för två. En sida som inte får vänta gör 15 anrop i minuten i
stället för 30, och 100 sådana sidor ger omkring 25 anrop i sekunden i stället för 50. Reläet går
också igenom alla köer efter kuvert vars tid har gått ut högst en gång i sekunden, inte vid varje
anrop (fynd 2). Ett sådant kuvert kan då hämtas upp till en sekund efter sina 30 dagar.

Sidor från förut fungerar som förut. En klient kan ha sidan från förut sparad. Dess `fetch` slutar med
1 eller 0 och dess `ack` med kuvertens id, och svaren är desamma som förut, utan någon fråga. Därför
är versionen fortfarande 1. En ny sida fungerar också mot ett relä från förut: svaret har ingen fråga,
så sidan frågar `nonce`, och den ber bara om nästa fråga i en `ack` när frågan kom från ett svar.
Reläet från förut läser däremot 3 som att sidan inte får vänta, så sidan väntar aldrig där och går
runt var fjärde sekund. Sidan och reläet byggs i samma bild, så det händer bara med ett relä som inte
har uppdaterats. Det som återstår: varje anrop tar fortfarande reläets enda lås och skrivs som en rad
i loggen, och bara två hämtningar väntar åt gången (beslut 11). Kanalen ur beslut 11 är vägen vidare.

| Test | Var | Visar |
| --- | --- | --- |
| `review_0119_ten_pages_behind_one_address_stay_under_the_relays_limit`, `review_0119_a_round_is_one_request` | `modules/brev` | tio sidor bakom en adress frågar inte `nonce` alls efter starten, och en runda är ett anrop |
| `review_0119_a_letter_is_fetched_and_acknowledged_without_nonce`, `review_0119_a_stale_challenge_from_an_answer_is_not_used` | `modules/brev` | ett brev hämtas och kvitteras med frågorna från svaren; en fråga äldre än en minut används inte |
| `review_0119_ten_pages_behind_one_address_go_round_past_the_limit` | `vy-serve` | 150 rundor från en adress på en minut, och adressen har lika många `nonce` kvar |
| `review_0119_a_page_of_before_gets_the_answers_it_always_got`, `review_0119_a_device_gets_at_most_120_next_challenges_a_minute`, `review_0119_a_waiting_fetchs_challenge_holds_from_its_answer` | `vy-serve` | sidor från förut får samma svar; taket per enhet; frågan efter en väntan gäller från svaret |
| `review_0119_the_relay_looks_for_old_envelopes_at_most_once_a_second` | `vy-serve` | `expire` körs högst en gång i sekunden, och genast när klockan har gått bakåt |
| `review_0139_a_challenge_from_an_answer_is_its_devices_and_two_at_most` | `vy-serve` | två konton på en adress gör 100 frågor ur svar, och fyra gäller, två för varje; en annan enhet, `delete` och `device` kan inte ta dem |
| `review_0139_a_relay_that_started_again_costs_no_contact` | `modules/brev` | ett 403 över en fråga ur ett svar följs genast av `nonce`, utan "Ingen kontakt", för `fetch` och `ack` |

Två saker i `vy-serve` som steg 1 måste ta hänsyn till: servern har fyra arbetstrådar (`WORKERS`),
så en hämtning som väntar på post får inte binda en tråd länge (ägarbeslut 11); och en dold flik får
inga bilder (SPEC-6.2.1), så sidan hämtar post genom att kedja sina anrop, med reläet som väntar.

### `crates/vy-brev`

Spiken i fas 0, och koden som plånboken och reläet delar sedan steg 1. Ren Rust, `#![forbid(unsafe_code)]`, inga nya
beroenden.

| Del | Vad |
| --- | --- |
| `envelope` | Kuvertet utåt: version, typ 3, mottagarens enhet, en engångsnyckel, avsändarens tagg och det förseglade innehållet i block om 160 byte. Innehållet: avsändarens enhetscertifikat och Vy-ID-certifikat och det inre brevet (version, typ, mottagarens enhet, X3DH-delen i ett första brev eller sessionens id, ratchet-nyckeln, PN, N, längd och den förseglade texten). Varje längd prövas. `peek` säger vart ett kuvert ska utan att öppna det, och det är allt reläet läser. |
| `sealed` | Dold avsändare (steg 1b): det yttre lagret, förseglat till mottagarenhetens identitetsnyckel, och avsändarens tagg, som bara avsändarens identitetsnyckel kan göra. |
| `Device` | En enhets nycklar, dess certifikat, publiceringen för reläet och beviset för kön. X3DH åt båda hållen (`initiate`, `accept`), och kuvertets yttre lager (`seal`, `unseal`). |
| `Session` | Double Ratchet: det inre brevet, och `open` av ett kuvert vars avsändare är sessionens motpart. Ett kuvert som inte öppnas ändrar ingenting. |
| `verify_publication`, `verify_proof`, `Published::bundle` | Det reläet behöver. |

### Ett brev från Ada till Bo

1. Bos sida hämtar en fråga från reläet, ber plånboken om enhetens publicering och lämnar den till
   reläet. Första gången frågar Bos klient: "Får brev.exempel veta vem du är och skicka brev i ditt
   namn?" Reläet prövar alla signaturer och sparar nyckelpaketet.
2. Ada skriver till "bo". Hennes sida hämtar Bos nyckelpaket och lämnar det och texten till
   plånboken. Plånboken prövar paketet: Bos kontonyckel har signerat enheten, ID-tjänsten har
   signerat Bos certifikat. Bo är ny för Ada, så Adas klient frågar i sin rad: "Skriva till bo hos
   id.exempel?". Efter ett ja gör plånboken X3DH och förseglar. Sidan får kuvertet och lämnar det
   till reläet.
3. Bos sida hämtar sin kö med ett bevis från plånboken och lämnar kuvertet till plånboken. Reläet
   vet bara att kuvertet var till Bos enhet. Plånboken öppnar det yttre lagret, ser Adas certifikat
   och att det är hennes identitetsnyckel som förseglade, gör sin halva av X3DH med samma nyckel och
   öppnar brevet. Sidan får "från ada hos id.exempel, ny" och texten. Sidan kvitterar, och reläet
   glömmer kuvertet.
4. Bo svarar: plånboken tar ett steg i ratcheten, och varje svar har nya nycklar.

## Protokollval och licenser

### Varför inte libsignal

libsignal, Signals eget bibliotek, är licensierat under GNU AGPLv3, och dess README säger att
användning utanför Signal inte stöds och att API:erna kan ändras utan förvarning. Vy är MIT. Att
länka in libsignal gör Brev, och med det klienten, till AGPL: det kan bara ägaren besluta, och det
vore ett byte av licens för hela projektet (beslut 1). Rekommendationen är att inte göra det.

### Vad vi bygger i stället

Signals protokoll är publicerade och fria att implementera: **X3DH** för det första mötet (Signal,
revision 1, 2016) och **Double Ratchet** för breven (Signal; revision 4 från november 2025 lägger
till en postkvant-del, som inte är med här). Spiken implementerar båda på primitiver som redan finns
i trädet: X25519 med `curve25519-dalek`, HKDF, HMAC, SHA-256 och ChaCha20-Poly1305 med `ring`,
Ed25519 med `ed25519-dalek`, och `zeroize`, `subtle` och `getrandom`. Ingen primitiv är egen.

`ring`s X25519 går inte att använda: dess nycklar kan bara användas en gång, och X3DH:s
identitetsnyckel, den signerade förnyckeln och Double Ratchets nycklar används flera gånger.

### Avvikelser från Signals text, för granskningen

1. **Förnyckelns signatur.** X3DH signerar den signerade förnyckeln med identitetsnyckeln genom
   XEdDSA. Här signerar enhetens Ed25519-nyckel, som kontots nyckel (Vy-ID) går i god för i enhetens
   certifikat. Två nycklar i stället för en, men ingen omvandling mellan kurvformer.
2. **Kryptot för ett brev.** Double Ratchet rekommenderar SIV eller CBC med HMAC (avsnitt 7.2). Här
   ChaCha20-Poly1305 med nyckel och nonce ur HKDF av brevnyckeln, vilket avsnitt 3.1 tillåter eftersom
   varje brevnyckel används en gång.
3. **Double Ratchets huvud krypteras inte med avsnitt 4:s variant.** Hela det inre brevet, huvud och
   allt, ligger i stället i kuvertets förseglade innehåll (steg 1b), så reläet ser varken sessionen,
   ratchet-nyckeln eller numren. Mottagarens enhet ligger både i det inre autentiserade huvudet och i
   det yttre lagrets associerade data, så ett första brev som skickas vidare till en annan enhet
   öppnas inte där (X3DH avsnitt 4.8).
4. **Avsändarens certifikat ligger i varje kuvert**, förseglat, och mottagaren kontrollerar att det
   gäller den identitetsnyckel som gjorde avsändarens tagg och, i ett första brev, den X3DH använde.
5. **Ett första brev utan engångsnyckel** kan spelas upp igen enligt X3DH avsnitt 4.2. Här minns
   enheten de 4 096 senaste basnycklarna och avvisar en som kommer igen.
6. **Utfyllnad** till block om 160 byte, av kuvertets hela innehåll (steg 1b). Det inre brevet fylls
   inte ut för sig. Avsändarens Vy-ID-certifikat fylls ut som om kontots namn vore det längsta, 20
   byte, så att längden inte säger vem av ID-tjänstens konton som skrev (granskning 0111, fynd 6).
   Signals avsändarcertifikat har nästan fast längd av sig själv.
7. **Gränser:** högst 1 000 överhoppade nycklar i en kedja och 1 000 sparade i en session (exemplet i
   Double Ratchet avsnitt 8.4), högst 32 KiB text och 100 engångsnycklar.

Avvikelser från Signals dolda avsändare (sealed sender, steg 1b, beslut 8). Signal har beskrivit den
i inlägget "Technology preview: Sealed sender for Signal" (2018), och version 2 i kommentaren till
`sealed_sender_multi_recipient_encrypt` i libsignal.

8. **Avsändarens certifikat utfärdas inte av reläet.** Hos Signal hämtar klienten ett kortlivat
   certifikat från servern (nummer, identitetsnyckel, tid), som mottagaren prövar mot en betrodd rot.
   Här är certifikatet enhetens certifikat (kontots nyckel går i god för enhetens nycklar) och
   kontots Vy-ID-certifikat (ID-tjänsten går i god för kontots nyckel, en vecka). Mottagarens
   plånbok prövar dem mot sin egen ID-tjänst (beslut 10), sina pinnade enheter (fynd 1) och
   certifikatets tid (beslut 17), som för ett första brev i steg 1. Reläet kan alltså inte utfärda ett
   certifikat i någon annans namn.
9. **Konstruktionen är version 2:s för en mottagare.** Version 1 har två lager: först en
   engångsnyckel som förseglar avsändarens identitetsnyckel, sedan en nyckel ur avsändarens och
   mottagarens identitetsnycklar som förseglar resten, med AES-CTR och HMAC. Version 2 (flera
   mottagare) drar ett slumptal M, gör engångsnyckeln E ur M, förseglar innehållet en gång med
   AES-GCM-SIV och ger varje mottagare M maskerat med DH(E, mottagaren) och en tagg AT ur DH(avsändaren,
   mottagaren). Att innehållet förseglas med just AES-GCM-SIV står inte i libsignals beskrivning av
   funktionen; det är inte prövat mot koden (granskning 0111, fynd 10). Här finns en mottagare: E är färsk slump och inget M behövs, innehållet förseglas med
   ChaCha20-Poly1305 under en nyckel och nonce ur HKDF av DH(E, mottagarens identitetsnyckel), och
   taggen är 16 byte HMAC-SHA-256 under en nyckel ur HKDF av DH(avsändarens identitetsnyckel,
   mottagarens), över kuvertets huvud och hela det förseglade innehållet. Mottagaren läser avsändarens
   identitetsnyckel ur certifikatet i innehållet, som i version 2.
10. **Ingen leveransnyckel** (Signals delivery token). Hos Signal måste den som skickar med dold
    avsändare visa en nyckel härledd ur mottagarens profilnyckel, så att i huvudsak kontakter kan
    det, och servern ersätter den räkning per avsändare som inloggningen gav. Brevs relä har aldrig
    vetat vem som skickar: `send` krävde ingen avsändare redan i steg 1 och räknas per adress (fynd
    3), så ingenting av det försvinner med steg 1b. En leveransnyckel kräver en profilnyckel som
    kontakterna delar (steg 4) och är beslut 21.
11. **Ett senare brev är lika långt som ett första.** Innehållet fylls ut som om det inre huvudet
    vore ett första brevs, så att reläet inte kan se på längden att någon ny börjar skriva. Hos
    Signal är ett första brev längre.
12. **Mottagarens enhet står i kuvertet**, inte bara i begäran, eftersom reläets `send` läser den
    där (`peek`). Signals server vet också mottagaren.
13. **Taggen täcker hela kuvertet.** Signals tagg täcker E, den maskerade nyckeln och de två
    identitetsnycklarna men inte chiffertexten. Här är den HMAC över kuvertets huvud och hela det
    förseglade innehållet, vilket är strängare (granskning 0111, fynd 10).
14. **Ett brev går på en egen anslutning**, som hos Signal, där ett förseglat brev skickas utan
    inloggning på en annan anslutning än den som säger vem klienten är. Här finns ingen inloggning,
    men sidans `fetch`, `ack` och `delete` bär enhetens bevis. Klienten skickar därför `send` och
    `keys` på en anslutning som ingen annan begäran har gått på eller går på (`vy-proto`), och
    reläet avslutar varje anslutning efter sitt svar, utom efter en nonce (granskning 0111, fynd 2).

Vad som är kvar för en granskare att titta extra på står också i toppkommentaren i
`crates/vy-brev/src/lib.rs`: att `zeroize` inte når kopior som kompilatorn gör när ett värde flyttas,
och att `ring` inte utplånar sina egna nyckelscheman.

### Postkvant

Signal har PQXDH (2023) för det första mötet och sedan oktober 2025 SPQR, en postkvant-ratchet
som tillsammans med Double Ratchet blir en "Triple Ratchet", båda med ML-KEM. Utan det kan den som
sparar kuvert i dag öppna dem med en framtida kvantdator. `ring` 0.17 har inget ML-KEM, så det kräver
en ny crate (beslut 2).

### Grupper: parvis eller MLS

Tre vägar:

- **Parvis** (rekommenderas för steg 3): ett gruppbrev förseglas en gång per medlemsenhet med de
  sessioner som redan finns. Ingen ny kryptografi. Kostnaden växer med gruppen: 100 medlemmar är 100
  förseglingar och 100 kuvert per brev, vilket går; 1 000 (GRP-003) gör det inte bra. Gruppens
  medlemslista och roller är en signerad, krypterad tillståndskedja med epoker, som medlemmarna
  håller; reläet ser bara kuvert.
- **Sender keys**, som Signal använder för grupper: en kedja per avsändare som skickas parvis. Ännu
  ett protokoll att granska.
- **MLS (RFC 9420)**: byggt för stora grupper, logaritmisk kostnad för medlemsändringar. Kräver en
  ny crate: OpenMLS (MIT) eller mls-rs (Apache-2.0 eller MIT), båda med många egna beroenden; att
  skriva MLS själv är för stort och för riskabelt. Beslut 3.

### Licenser i trädet

| Crate | Licens | Används till |
| --- | --- | --- |
| `ring` 0.17 | Apache-2.0 och ISC | HKDF, HMAC, SHA-256, ChaCha20-Poly1305 |
| `curve25519-dalek` 5 | BSD-3-Clause | X25519 |
| `ed25519-dalek` 3 | BSD-3-Clause | Ed25519 |
| `subtle` 2 | BSD-3-Clause | jämförelse i konstant tid |
| `zeroize` 1 | Apache-2.0 eller MIT | utplåning |
| `getrandom` 0.2 | MIT eller Apache-2.0 | systemets slump |
| libsignal | AGPL-3.0 | används inte (beslut 1) |
| OpenMLS / mls-rs | MIT / Apache-2.0 eller MIT | används inte (beslut 3) |

Alla sex i trädet finns redan i `Cargo.lock` genom `vy-id` och `ed25519-dalek`; `Cargo.lock` får bara
posten för `vy-brev` själv.

## Hottabell: Signal, pixelvarianten och Brev

"Pixelvarianten" är den ägaren strök: servern kör appen och skickar bilder, klienten visar dem.

| Hot | Signal | Pixelvarianten | Brev steg 1 | Brev steg 2 |
| --- | --- | --- | --- | --- |
| Någon avlyssnar nätet | TLS och E2EE: ser inget innehåll | Bara TLS | HTTPS och E2EE: ser inget innehåll | Som steg 1 |
| Servern bryts in i, eller operatören läser | Ser inget innehåll | Ser allt: servern har texten för att rita den | Ser inget innehåll | Som steg 1 |
| Servern ger ut fel nyckel (står mellan två) | Säkerhetsnummer, varning vid nyckelbyte | Behövs inte: servern läser ändå | Kontonyckeln och enheten pinnas, ett byte av någon av dem visas i sidan och i klientens rad och kräver ett ja; Vy-ID-certifikatet binder nyckel till konto | Som steg 1 |
| ID-katalogen ljuger första gången | Servern mappar nummer till nyckel; säkerhetsnummer | – | ID-tjänsten är den svaga punkten; säkerhetsnummer (steg 4) eller nyckeltransparens (beslut 12) | Som steg 1 |
| Servern ser vem som skriver till vem | Dold avsändare döljer avsändaren i de flesta brev; adressen syns | Ser allt | Steg 1b: ser mottagarens enhet, storlek i block, tid och adress; inte avsändaren, sessionen eller om brevet är ett första | Som steg 1b |
| Appen eller sidan är buggig eller elak | Läser allt: appen har text och nycklar | Servern är appen: läser allt | Sidan läser texten medan den körs, aldrig nycklarna; signerade paket och reproducerbara byggen | Sidan ser ingen text |
| En elak version till en enda person | Appbutiken; svårt att se | Osynligt | Loggen visar nycklar, inte paket (beslut 13) | Sidan ser ingen text; klientens del är det som granskas |
| Stulen dator, avstängd | Databas på disk, nyckeln i systemets nyckelring | Inget på datorn | Ingen historik på disk; plånbokens fil har enhetens nycklar och sessioner (beslut 6) | Som steg 1 |
| Stulen dator, upplåst och öppen | Allt som visas och finns | Allt | Det som visas | Det som visas |
| En elak motpart | Kan kopiera det den får | Samma | Samma; tak för luckor, storlek och takt | Samma |
| Skräppost | Förfrågningar, takt, captcha | Servern avgör | Förfrågningar (CNT-002), takt per adress; Vy-ID-konton kostar (tio om dygnet per adress) | Som steg 1 |
| Elaka bilagor | Tolkas i appen | Tolkas på servern | Inga bilagor förrän steg 6, då med egen hotanalys | Som steg 1 |
| Kvantdator i framtiden | PQXDH och SPQR | Bara TLS | Inget skydd (beslut 2) | Som steg 1 |
| Sökning, AI och förhandsvisning läcker | Lokalt; länkar hämtas av avsändaren | Allt på servern | I sidan, i minnet; sidans `net` når bara reläets origin, där en elak sida också kan skicka texten | Klienten eller en läsare utan nät |
| Sidokanaler i gränssnittet | – | – | – | Mått och tid; begränsade, se hotanalysen punkt 15 |

## Kravkarta

Steg: **1** säker text 1:1, **2** förseglad text, **3** grupper, **4** chattens funktioner,
**5** flera enheter, **6** bilagor och bilder. Steg 4–6 kommer efter 2, så att varje funktion byggs
en gång, i den form som klarar förseglad text. "Utanför" betyder att det inte går på Vy i dag, eller
att det hör till något annat än Brev.

### Områdena

| Område | Var det hamnar | Steg |
| --- | --- | --- |
| IAM, identitet och konto | Vy-ID (finns): namn, konto, lösenord, borttagning. Enheter i plånboken och reläet. Telefon och SMS utanför; passkeys och MFA hör till Vy-ID:s steg 3 | 1, 5 |
| MSG, meddelanden | Text: plånboken och reläet. Funktioner (svar, redigera, reaktioner) i nyttolasten. AI-funktionerna (MSG-033–040): bara lokalt, i läsaren, efter steg 2 | 1–4; AI senare |
| CON, konversationer | I sidan, i minnet; sökning aldrig på servern (steg 2: i klienten eller läsaren) | 1, 4 |
| GRP, grupper | Parvis kryptering, signerad gruppstat med epoker; communities och kanaler (GRP-014, 015) är publika domäner och egna förstudier | 3, 4 |
| RTC, samtal | Utanför: kräver mikrofon, kamera, ljud i realtid och ett medierelä | – |
| MED, media och filer | Kräver `file` (§16) och bilder ur minnet: ny ABI med egen hotanalys; video och kamera utanför | 6 |
| STS, stories och status (inga P0) | Stories är parvisa brev med kort tid att leva; plats (STS-015–017) kräver `geo` | efter 6 |
| CNT, kontakter | Kontakter läggs till med namn; ingen adressbok finns att läsa | 1, 4 |
| PRV, integritet | Försvinnande är standard (inget i vila); applås är klientens sak | 1, 4 |
| NTF, aviseringar | Ingen push: klienten har ingen pushkanal och ingen bakgrund; märke på fliken medan klienten är öppen | 1, 4 |
| DEV, enheter och backup | Länkning och återkallelse i steg 5; backup strider mot "inget i vila" och är ett beslut | 5 |
| UX (inga P0) | Tema och språk i sidan; skärmläsare och tangentbord genom Vys semantiska träd (SPEC-10) | 4 |
| AI (inga P0) | Lokalt först: en läsare utan nät (steg 2). Moln-AI (AI-002) är en ny mottagare av klartext: utanför, se beslut 15 | efter 2 |
| WRK (inga P0) | Uppgifter, kalender, beslutslogg och anteckningar som data i brev; samtidig redigering kräver en egen säkerhetsdesign | senare |
| AUT (inga P0) | En bot är ett eget Vy-ID-konto med en egen enhet, någon annanstans; OAuth och webhooks hör till en integrationstjänst utanför reläet | senare |
| OPS (inga P0) | Support och rapporter visar exakt vad som delas; donationer och betalplånboken (OPS-004) utanför; adminportalen ser bara räknare | senare |

### Varje P0-krav

**IAM**

| Krav | Var | Steg |
| --- | --- | --- |
| IAM-001 Registrering via telefonnummer | Utanför: kontot är ett Vy-ID (ägarens val 6) | – |
| IAM-002 SMS- och samtalsverifiering | Utanför: inga telefonnummer, ingen SMS-leverantör; Vy-ID:s inloggning ersätter | – |
| IAM-005 Unikt användarnamn | Vy-ID:s namn, unikt hos sin ID-tjänst (finns) | 1 |
| IAM-006 Profilbild och profilinformation | Namnet från Vy-ID i steg 1; en krypterad profil i brev till kontakterna i steg 4; bilden kräver bilder ur minnet | 4, 6 |
| IAM-007 QR-baserad kontaktdelning | Visa: sidan ritar koden (steg 4). Skanna: kräver kamera, utanför i dag | 4 |
| IAM-008 Personlig kontaktlänk | Ingen import ger en sida sin egen adress i dag, så `vy://…/brev?till=ada` kan inte läsas av sidan: kräver en liten ny import, annars visar länken namnet att skriva in | 4 |
| IAM-009 Dölj telefonnummer | Uppfyllt: inget nummer finns | 1 |
| IAM-010 Ändra telefonnummer | Utanför: inget nummer. Ett byte av Vy-ID-namn finns inte i Vy-ID; kontakter pinnar kontots nyckel och nummer, så det vore möjligt utan nyckelbyte | – |
| IAM-011 Radera konto | Vy-ID:s `delete` finns; reläets `delete` tar bort kö och nycklar, plånboken glömmer enheten | 1 |
| IAM-012 PIN och registreringslås | Låset: en ny enhet syns som nyckelbyte (steg 1) och kräver en befintlig enhets ja (steg 5). En PIN för återställning (Signals SVR) kräver säkra enklaver: utanför | 1, 5 |
| IAM-013 Passkeys / WebAuthn | Hör till Vy-ID:s steg 3 (säkrare inloggning); WebAuthn är ett webbläsar-API, en Vy-klient använder systemets egen | – |
| IAM-014 Multifaktorautentisering | Vy-ID:s steg 3. Brevs nycklar kan ändå inte hämtas med lösenordet | – |
| IAM-024 Enhetsbaserad sessionshantering | En enhet per konto och sajt i steg 1, synlig i klientens yta; lista och återkalla i steg 5 | 1, 5 |

**MSG**

| Krav | Var | Steg |
| --- | --- | --- |
| MSG-001 Krypterade privata meddelanden | Plånboken, reläet, `vy-brev` | 1 |
| MSG-002 Gruppmeddelanden | Parvis, se ovan | 3 |
| MSG-003 Emojis, GIF och stickers | Emoji: typsnittsrollen `emoji` (SPEC-6.4.2), steg 1. Stickers ur sidans paket: steg 4. GIF och egna stickers kräver bilder ur minnet (steg 6); animation utanför i dag | 1, 4, 6 |
| MSG-004 Röstmeddelanden | Uppspelning går (ABI 1.3); inspelning kräver mikrofon: utanför i dag | – |
| MSG-005 Bilder och video | Bilder: `file` och bilder ur minnet, ny ABI, och krypterade blobbar. Video: ingen avkodare i klienten, utanför | 6 |
| MSG-006 Dokument och filbilagor | `file` (§16), krypterade blobbar, filnyckeln i brevet | 6 |
| MSG-007 Kontakt- och platsdelning | Kontakt (ett Vy-ID i brevet): steg 4. Plats kräver `geo`: utanför i dag | 4 |
| MSG-008 Svara och citera | Nyttolasten (`reply_to`); i steg 2 ritar klienten citatet | 4 |
| MSG-009 Vidarebefordra | Nyttolasten; i steg 2 kräver en ny mottagare ett ja i klientens rad | 4 |
| MSG-010 Redigera meddelanden | Nyttolasten (revision) | 4 |
| MSG-011 Redigeringshistorik | I minnet | 4 |
| MSG-012 Radera för alla | En gravsten i nyttolasten; mottagarens kopia kan inte garanteras borta | 4 |
| MSG-013 Emoji-reaktioner | Nyttolasten | 4 |
| MSG-014 Leverans- och läsbekräftelser | Leveranskvitto (krypterat) i steg 1; läskvitto i steg 4 med PRV-002 | 1, 4 |
| MSG-015 Skrivindikatorer | Krypterat; i steg 2 skickar klienten dem, sidan vet inte när användaren skriver | 4 |
| MSG-016 Textformatering | I steg 2 läser klientens granskade del en liten fast formatering, inget språk (princip 6) | 4 |
| MSG-017 Meddelandeutkast | I sidans minne; inget på disk | 1 |
| MSG-018 Note to Self | En konversation med det egna kontot; utan lagring lever den bara medan fönstret är öppet, och blir meningsfull med flera enheter | 4, 5 |

**CON**

| Krav | Var | Steg |
| --- | --- | --- |
| CON-001 Fästa konversationer | Sidan, i minnet; glöms vid stängning om inte beslut 6 ger krypterad lokal historik | 4 |
| CON-002 Arkivera konversationer | Som CON-001 | 4 |
| CON-003 Markera läst/oläst | Sidan, i minnet | 1 |
| CON-004 Fästa meddelanden | Nyttolasten | 4 |
| CON-006 Sökning i konversationer | Steg 1 i sidan; steg 2 i klienten eller läsaren; aldrig på servern | 1, 2 |
| CON-007 Visa delade medier och filer | Följer bilagor | 6 |

**GRP**

| Krav | Var | Steg |
| --- | --- | --- |
| GRP-001 Skapa privata grupper | Parvis kryptering, gruppstat hos medlemmarna | 3 |
| GRP-002 Gruppnamn, bild och beskrivning | Namn och beskrivning i gruppstaten; bilden i steg 6 | 3, 6 |
| GRP-004 Administratörsroller | Roller i den signerade gruppstaten; reläet ser dem inte | 3 |
| GRP-005 Inbjudningslänkar och QR-koder | Som IAM-007 och IAM-008 | 3, 4 |
| GRP-006 Godkännande av nya medlemmar | En administratör signerar ändringen | 3 |
| GRP-007 Medlemsadministration | Signerade ändringar med epoker | 3 |
| GRP-008 Behörighetsstyrning | I gruppstaten; varje medlems plånbok prövar | 3 |
| GRP-009 Omnämnanden | Nyttolasten | 4 |

**RTC**

| Krav | Var | Steg |
| --- | --- | --- |
| RTC-001 Krypterade röstsamtal | Utanför: kräver mikrofon och ljud i realtid in (ABI), ett medierelä (TURN/SFU) med UDP och egen nyckelhantering för mediaramar; inget av det finns i Vy | – |
| RTC-002 Krypterade videosamtal | Utanför: dessutom kamera och videoavkodning | – |
| RTC-007 Mikrofon- och kamerakontroll | Följer samtal | – |
| RTC-008 Samtalshistorik | Följer samtal | – |
| RTC-011 IP-skydd via relä | Brev går redan bara genom reläet, aldrig direkt mellan två datorer; för samtal följer det samtal | 1 |

**MED**

| Krav | Var | Steg |
| --- | --- | --- |
| MED-001 Bilder och video | Som MSG-005 | 6 |
| MED-002 Kamera och videoinspelning | Utanför: ingen kamera i Vy | – |
| MED-006 Bildtexter | Med bilder | 6 |
| MED-007 View Once | Klienten ritar och glömmer (steg 2-formen); en skärmbild kan inte hindras | 6 |
| MED-010 Krypterad filöverföring | Slumpad nyckel per fil, krypterade bitar med ett manifest, blobbar på reläet | 6 |
| MED-028 Automatisk borttagning av EXIF-metadata | Innan bilden förseglas | 6 |

**CNT, PRV, NTF och DEV**

| Krav | Var | Steg |
| --- | --- | --- |
| CNT-001 Kontaktimport med integritet | Uppfyllt: Vy har ingen adressbok att läsa, och reläet har bara nyckelpaket | 1 |
| CNT-002 Kontaktförfrågningar och inbjudan | Ett konto användaren inte har skrivit till är en förfrågan (läge 1 i `msg_open`) från dess första brev, av vilken art som helst, tills användaren skriver; inga kvitton förrän användaren svarat | 1 |
| CNT-003 Blockering och spamrapport | Blockering i plånboken (en enhet i steg 1); rapporten (OPS-002) visar exakt vad som delas | 1, 4 |
| PRV-001 Försvinnande meddelanden | Standard: allt försvinner när fönstret stängs. En tid per chatt i steg 4 | 1, 4 |
| PRV-002 Läskvitton och skrivindikatorer | Av-knapparna hindrar det som skickas | 4 |
| PRV-003 Applås och skärmskydd | Klientens sak för alla sidor, inte Brevs; Vy-klienten har det inte i dag | – |
| NTF-001 Push och samtalsavisering | Utanför: ingen pushkanal och ingen bakgrund i klienten, och en dold flik ritar inte (SPEC-6.2.1). Ett märke på fliken medan klienten är öppen; systemaviseringar kräver `notify` (§16) | 1 |
| NTF-002 Tystning och ljud | Sidan; ljud genom ABI 1.3 efter ett tryck | 4 |
| NTF-003 Förhandsvisning och låsskärm | Följer NTF-001: inga systemaviseringar, ingen låsskärm | – |
| DEV-001 QR-länkning och återkallelse | En befintlig enhet godkänner en ny med en kod som skrivs in (QR kräver kamera); en återkallad enhet tas bort ur reläets lista | 5 |
| DEV-002 Offline och historiksynk | Varje enhet fungerar själv; historik bara efter godkännande, och bara om historik finns (beslut 6) | 5 |
| DEV-003 Krypterad backup | Strider mot "inget i vila": beslut 14 | – |

### Utanför Vy, eller utanför Brev

| Vad | Varför |
| --- | --- |
| Telefonnummer, SMS, samtalsverifiering (IAM-001, 002, 010) | Kontot är ett Vy-ID (ägarens val); SMS kräver en leverantör och ett nummer |
| APNs och FCM (NTF-001, 003, specens del C) | Vy-klienten har ingen pushkanal och kör ingenting i bakgrunden; en push skulle också säga Apple och Google när någon får post |
| Röst- och videosamtal (RTC) | Kräver mikrofon, kamera, ljud och video i realtid genom ABI:t och ett medierelä; en egen förstudie |
| Video, kamera, inspelning (MSG-004, 005, MED-002) | Ingen kamera, mikrofon eller videoavkodare i klienten |
| Plats (MSG-007, STS-015–017) | Ingen `geo` |
| Betalplånboken (OPS-004), donationer och abonnemang (OPS-003) | Pengar och regelverk; inget med brev att göra |
| Moln-AI (AI-002, MSG-033–037 i molnet) | En ny mottagare av klartext; strider mot ett dumt relä. Lokalt i en läsare går, efter steg 2 |
| Passkeys och MFA (IAM-013, 014) | Hör till Vy-ID, inte Brev |
| Applås (PRV-003) | Klientens sak för alla sidor |
| Backup på server (DEV-003, DEV-008) | Strider mot "inget i vila"; beslut 14 |

### Specens tekniska del, översatt till Vy

| Specen säger | I Brev |
| --- | --- |
| Swift, Kotlin, delad Rust-kärna, desktop | En Vy-sida (wasm) och Vy-klienten på Linux, macOS och Windows; kärnan är `vy-brev` |
| SQLite med kryptering, OS-nyckellager | Ingen databas: historiken i minnet; plånbokens fil som identitetens (beslut 6) |
| Go eller Rust, PostgreSQL, Redis, objektlagring, kö | `vy-serve` (Rust); filer på volymen som ID-tjänstens; räknare i minnet; köer per enhet |
| WebSocket för realtid | Hämtning som väntar en stund, eller kanalen ur `hotanalys-kanal.md` (beslut 11) |
| HTTPS `/v1`, JSON, protobuf, bearer-token | `/_vy/brev/`, binära format i `vy-brev`; inga token: varje begäran bär ett bevis signerat av enheten över en färsk fråga |
| TLS 1.3 utöver E2EE | `vy://` är HTTPS (SPEC-7.1.3) |
| Signerade byggen, SBOM, reproducerbart | Signerade paket och reproducerbara byggen finns (SPEC-7.4, SPEC-9.7.1) |
| Envelope v1 med `message_id`, `expires_at` | Kuvertet i `vy-brev`: identiteten är (ratchet-nyckel, N); tid att leva sätter reläet |

## Leveranssteg

Varje steg är klart när dess tester är gröna, inget annat (CLAUDE.md: en uppgift är ett test). Namnen
nedan är testerna som ska skrivas; de som finns är markerade.

### Steg 0: spiken (fas 0)

I `crates/vy-brev/src/tests.rs`, **gröna**: `a_round_trip_both_ways`,
`a_round_trip_without_a_one_time_prekey`, `padding_hides_the_length_within_a_block`,
`out_of_order_delivery`, `a_replay_is_rejected`, `a_tampered_byte_is_rejected`,
`skipped_message_keys_are_capped`, `keys_are_wiped_on_drop`, `a_wrong_recipient_cannot_open`,
`a_one_time_prekey_is_used_once`, `a_rotated_signed_prekey_still_takes_messages_on_their_way`,
`a_publication_holds_only_for_its_relay_and_challenge`,
`a_proof_holds_only_for_its_device_relay_and_challenge`,
`a_device_certificate_holds_only_for_its_account`, `a_key_of_low_order_is_refused`,
`the_envelope_is_versioned_and_length_checked`, `a_message_under_the_signed_prekey_is_refused`,
`property_random_and_mangled_envelopes_never_open`,
`property_random_conversations_open_each_message_once`.

### Steg 1: säker text 1:1, bara i minnet

**Byggt** på grenen `brev-1`, efter beslut 1–18. Bilaga J står i `SPEC.md` som "ABI 1.7 under
arbete"; ingen klient med den släpps förrän ägaren fryser den.

Vad steg 1 levererar:

- **Plånboken** (`crates/vy-id/src/brev.rs`, `wallet.rs`): en enhet per origin och konto, med
  signerad förnyckel och engångsnycklar; sessionerna, högst 32 av dem med enheter användaren inte har
  sagt ja till; de kontonycklar och enheter den har pinnat. Allt i en fil bredvid identitetens,
  läsbar bara för användaren, som glöms vid utloggning; ett kuvert som inte öppnas skriver inte om
  den. Ett brevs text sparas aldrig. Plånboken litar bara på sin egen ID-tjänst (beslut 10) och
  godtar ett utgånget certifikat bara för en nyckel och en enhet den redan har pinnat (beslut 17).
- **Reläet** (`crates/vy-serve/src/brev.rs`): `/_vy/brev/` med `nonce`, `device`, `keys`, `send`,
  `fetch`, `ack` och `delete`; Vy-ID-certifierad registrering, engångsnycklar som lämnas ut en gång,
  en kö per enhet med 30 dagars tid, högst 1 000 kuvert och 32 MiB, på volymen; `send` räknat per
  adress, högst 50 kuvert från en adress i en kö och 50 000 på reläet; hämtning som väntar högst
  20 s, högst två i taget och en per konto och adress; inget i loggen. En ny enhet ersätter den
  gamla (beslut 9), vars kö står kvar åt den, och den som skriver till den gamla får 410. Av som
  standard (beslut 20).
- **ABI 1.7** (SPEC bilaga J, `docs/ABI-1.7.md`): `msg_device`, `msg_seal`, `msg_open`, händelsen
  `MSG_DONE` och capabilityn `messaging`; värdsidan i `vy-runtime`; `vy_sdk::msg` i SDK:t.
- **Fönstret** (`crates/vy-shell/src/shell/brev.rs`): huvudprocessen prövar allt flikprocessen
  säger, frågar om `messaging` och om en ny motpart i sin egen rad, bara efter ett tryck den själv
  gav sidan, och låter plånbokstråden försegla och öppna för den origin den hämtade sidan från.
- **Sviten utan användare** (SPEC-J.2.10, `vy-cli`): ett fall anger identitet, svaren och ett frö,
  och all slump i plånboken kommer ur fröet, så samma fall ger samma kuvert byte för byte.
- **Sidan** (`modules/brev`): kontakter efter Vy-ID-namn, samtal och skrivruta, allt i minnet; ingen
  `storage`. Ett brev är högst 280 byte i steg 1 (sidans `MAX_INPUT`), så att ett första brev med
  avsändarens två certifikat ryms i reläets 1 024 byte (beslut 18). Sidan öppnar högst så många
  kuvert som klienten tar och hämtar resten igen, väntar med växande paus efter ett tomt svar som kom
  direkt och efter ett fel, har en knapp för att försöka igen, visar "ny enhet, bekräfta" och att den
  egna enheten har ersatts, och varje kontakt är en knapp som nås med tangentbordet (granskning 0109,
  fynd 1, 4 och 5). En paus räknas i bilder som sidan ber om, och en dold flik får inga (SPEC-6.2.1):
  den fortsätter när den visas igen.

| Test | Var | Visar |
| --- | --- | --- |
| `spec_j_1_1_*`, `spec_j_2_1_*` … `spec_j_2_10_*`, `spec_8_2_6_*`, `spec_9_3_6_*`, `spec_11_3_11_*` | `vy-abi`, `vy-manifest`, `vy-runtime`, `vy-sdk`, `vy-shell`, `vy-cli` | varje numrerad mening i bilaga J och klientens mått (`tools/spec_trace.py`) |
| `brev_relay_carries_a_letter_and_never_holds_its_text` | `vy-serve` | ett brev åt båda hållen; på disken finns ingen byte av texten; kvitterat är borta |
| `brev_relay_refuses_what_is_not_signed` | `vy-serve` | registrering kräver reläets egen ID-tjänsts certifikat och en färsk fråga; hämta, kvittera och radera kräver enhetens bevis |
| `brev_relay_hands_out_each_one_time_prekey_once` | `vy-serve` | `keys` |
| `brev_relay_queue_has_a_cap_and_a_ttl` | `vy-serve` | tak, tid att leva, samma kuvert igen avvisas, bara kuvert av formen |
| `brev_relay_waiting_fetches_are_bounded` | `vy-serve` | en väntande hämtning binder inte trådarna |
| `brev_relay_delete_removes_queue_and_keys` | `vy-serve` | IAM-011 |
| `brev_relay_a_new_device_replaces_the_old` | `vy-serve` | en enhet per konto (beslut 9); den gamlas kö står kvar åt den, `send` till den och dess hämtning efter kön ger 410 |
| `brev_relay_counts_senders_queues_and_the_whole`, `brev_relay_registers_a_certificate_at_most_a_day_past_its_time`, `brev_relay_is_off_unless_it_is_turned_on` | `vy-serve` | gränserna per adress, kö och relä; certifikatets tid vid `device`; strömbrytaren (granskning 0109) |
| `brev_relay_names_a_vy_id_from_another_service`, `a_vy_id_from_another_service_is_named_as_such` | `vy-serve`, `modules/brev` | reläets ord för ett Vy-ID från en annan ID-tjänst, och vad sidan säger då (granskning 0132) |
| `review_0109_*` (sju) | `vy-serve` | två klienter genom ett relä, loggen, och fynd 3 och 7 |
| `review_0109_*` (tre) | `vy-id` | ny enhet syns (fynd 1), främlingar trycker inte ut samtal (fynd 2), uppspelning och ändrade byte |
| `brev_relay_reads_at_most_a_kilobyte_over_a_socket` | `vy-serve` | beslut 18 |
| `brev_wallet_*` (nio) och `brev_the_wallet_thread_seals_opens_and_forgets_at_a_logout` | `vy-id` | plånboken: båda hållen, filen utan text, origin, pinning och nyckelbyte, en ny enhet som inte är bekräftad också efter en omstart, egen ID-tjänst, inga nycklar ut, beslut 17 åt båda hållen |
| `spec_j_2_1_asked_at_the_first_msg_device_and_answered_by_the_wallet`, `spec_j_2_7_the_main_process_decides_and_asks_only_after_its_own_press`, `brev_new_peer_needs_a_yes_in_the_clients_row`, `messaging_is_never_granted_in_restricted_mode` | `vy-cli` (`brev_shell_tests.rs`) | fönstret med en plånbok och en ID-tjänst i processen |
| `manifest_asks_for_no_storage`, och sidans tester mot `vy_sdk::mock` | `modules/brev` | inget i vila; vad sidan ber reläet och klienten om, och i vilken ordning; pauser, nya försök, alla kuvert, ny enhet och tangentbordet (granskning 0109) |
| `brev-800x600@1`, `brev-800x600@1-samtal`, `brev-800x600@1-nej` | `conformance/` | guldbilder: tom start, ett samtal med ett mottaget och ett skickat brev, och sidan efter ett nej |

Inte gjort i steg 1, och öppet:

- De två testerna som saknades, loggen utan kropp och nyckel och två klienter genom ett relä, skrev
  granskaren: `review_0109_brev_relay_logs_no_body_and_no_key` och
  `review_0109_brev_two_clients_through_one_relay` (`vy-serve`).
- Granskarens `review_0109_an_offline_page_tries_again` (`modules/brev`) står kvar som ignorerad. Den
  börjar med ett tomt svar som kom direkt och väntar sig att sidan frågar igen direkt, vilket
  testet före den förbjuder. Samma sak med klockan flyttad före felet prövas i
  `an_offline_page_tries_again_after_a_pause_and_at_a_press`.
- Klientens fråga i raden säger "en annan nyckel än förut" också för en ny enhet, och bilaga J:s
  läge 2 heter "ett känt konto med en ny nyckel". En ny enhet har nya nycklar, så det stämmer, men en
  tydligare ordalydelse i `vy-shell` och i SPEC-9.5.6 och SPEC-J.2.4 ("ny nyckel eller enhet") är kvar
  att göra, specen i ett eget `spec:`-commit.
- En paus i sidan räknas i bilder, så en dold flik hämtar inget förrän den visas igen. Breven väntar
  på reläet under tiden.
- Reläet räknar IPv6 per /64 som ID-tjänsten. Den som har ett helt /48 har 65 536 sådana. Det finns
  ingen koll av ledigt utrymme på volymen (std har ingen), bara taken på kuvert och enheter. Sedan
  granskning 0113 (fynd 3) minns reläet högst 65 536 kvitterade kuverts hashar för alla enheter
  tillsammans, i stället för 4 096 per enhet utan tak för alla.
- Frågan om `messaging` har ingen guldbild av klientens rad: ett skalfall i sviten har inga händelser
  och ingen inloggad användare, så frågan kommer aldrig upp där. Ordalydelsen prövas i
  `spec_11_3_11_the_questions_of_brev`, flödet i `brev_shell_tests.rs`, och guldbilden `-nej` visar
  sidan efter svaret.
- Sidans relä är `https://brev.exempel.test` i koden och manifestet; en sajt som publicerar sidan
  bygger den med sin egen origin.

### Steg 1b: dold avsändare

**Byggt** på grenen `brev-1`, efter beslut 8. Reläet ser inte längre vem som skickar ett kuvert:
bara mottagarens enhet, längden i block om 160 byte, tiden och adressen begäran kom från.

Vad steg 1b levererar:

- **Kuvertet** (`crates/vy-brev`, `envelope.rs` och `sealed.rs`) har en form utåt: version, typ 3,
  mottagarens enhet, en färsk engångsnyckel E, avsändarens tagg (16 byte) och det förseglade
  innehållet. Innehållet är avsändarens enhetscertifikat, dess Vy-ID-certifikat och det inre brevet
  (steg 1:s kuvert utan avsändarens intro och utan egen utfyllnad), utfyllt till block om 160 byte så
  att ett första och ett senare brev är lika långa. Det förseglas med ChaCha20-Poly1305 under en
  nyckel ur DH(E, mottagarens identitetsnyckel), och taggen görs ur DH(avsändarens identitetsnyckel,
  mottagarens), som Signals dolda avsändare version 2 för en mottagare. Avvikelserna står under
  "Avvikelser från Signals text", punkt 8–12.
- **Plånboken** (`vy_id::brev`) öppnar det yttre lagret först (`Device::unseal`): det ska vara till
  den egna enheten, öppnas, ha ett enhetscertifikat vars signatur håller och en tagg av just den
  enhetens identitetsnyckel. Först sedan letar den upp sessionen. En session tar bara ett kuvert vars
  avsändare är sessionens motpart, och ett första brev bara om X3DH:s identitetsnyckel är den som
  gjorde taggen. Vem brevet är från avgörs som förut på Vy-ID-certifikatet, pinnarna och tiden
  (beslut 10 och 17). Varje kuvert bär avsändarens nyaste Vy-ID-certifikat, och sessionen behåller
  det. Plånbokens fil heter nu `VYM3` och sessionernas `BRS2`: en fil från steg 1 läses inte, och
  plånboken gör en ny enhet, som kontakterna ser som en ny enhet. Användaren får veta det i
  klientens egen rad, ett utropstecken vid kontots namn och en mening i kontots ruta (granskning
  0111, fynd 8). Brev som väntar hos reläet på den gamla enheten går förlorade: ingen kan öppna dem,
  och reläet glömmer dem med den gamla enheten efter 30 dagar. Den som skriver till den gamla
  enheten får 410 och hämtar den nyas nycklar. Det gäller bara grenen, där ingen klient är släppt;
  efter ett släpp behövs en flytt av filen.
- **Reläet** (`vy-serve`) läser mottagaren med `vy_brev::peek`, som bara godtar den förseglade formen:
  ett inre brev för sig, som skulle visa avsändaren, tas inte emot. Räkningen per adress är densamma
  som efter granskning 0109 (fynd 3).
- **ABI 1.7**: SPEC-J.2.9 säger att kuvertet döljer sin avsändare, och SPEC-J.2.4:s gräns för ett
  kuvert är 34 322 byte i stället för 34 230 (spec-commitet `8c55d0e`). Sidan ändras inte: den läser
  inget i ett kuvert, och dess tre guldbilder är exakt som förut. Konformansfallet `brev-samtal` har
  en ny kö, gjord ur samma frö.
- **Storlek** (beslut 18): ett första brev med 280 byte text, sidans längsta, ryms i reläets 1 024
  byte så länge kontots namn och ID-tjänstens värd tillsammans är högst 59 byte (60 före beslut 23,
  vars art är en byte till). Sedan granskning 0111 (fynd 6) räknas namnet alltid som 20 byte, det
  längsta, så gränsen är att värden är högst 39 byte. Då är kuvertet 882 byte; med en byte till blir
  det 1 042, och reläet avvisar det oläst med 413. Före steg 1b fick namn och värd vara 210 byte.
  Konformansfallets ID-tjänst `brev.exempel.test` är 17 byte.

| Test | Var | Visar |
| --- | --- | --- |
| `spec_j_2_9_an_envelope_shows_its_recipient_and_not_its_sender` | `vy-brev` | ett första och ett senare kuvert åt båda hållen bär ingen byte av avsändarens enhets id, nycklar, certifikat, sessionens id, basnyckeln eller det inre huvudet; två kuvert delar inget efter mottagaren |
| `a_first_and_a_later_letter_are_as_long` | `vy-brev` | samma text och avsändare ger samma längd, första brev eller inte |
| `the_sender_is_proven_by_its_certificate_and_its_tag` | `vy-brev` | en annans certifikat, ett ändrat certifikat, ett annat enhets inre brev förseglat på nytt, och en engångsnyckel av låg ordning avvisas; en session tar bara sin motparts kuvert |
| `the_envelope_is_versioned_and_length_checked`, `a_wrong_recipient_cannot_open`, `a_message_under_the_signed_prekey_is_refused`, `a_check_that_says_no_changes_nothing` | `vy-brev` | spikens tester, skrivna om för det yttre lagret |
| `brev_wallet_an_envelope_names_its_sender_inside_only` | `vy-id` | kuvertet sidan får bär inget av avsändarens konto, namn, nyckel, certifikat, enhet eller session, och mottagarens plånbok säger ändå vem det är från |
| `brev_wallet_a_long_letter_fits_the_relay_while_name_and_host_are_short` | `vy-id` | gränsen för ett brev på 280 byte: 882 byte med namn och värd på 59, 1 042 med 60 (efter beslut 23) |
| `brev_relay_keeps_and_logs_nothing_of_who_sent_a_letter` | `vy-serve` | genom en server med loggen på, över sockets: köernas filer och deras namn har inget av avsändaren, och loggen inget namn och inget konto, ingen nyckel, enhet eller session i hex |
| `brev_relay_counts_sealed_letters_per_address` | `vy-serve` | räkningen per adress håller för förseglade brev från riktiga plånböcker: tre från en adress in i en kö, det fjärde avvisas, en annan adress kommer in |
| `spec_j_2_4_the_abi_takes_the_envelopes_the_wallet_reads`, `spec_j_2_10_the_brev_cases_hold_what_their_seed_makes` | `vy-cli` | ABI:ts gräns är plånbokens; fallets kö är det fröet gör |

Efter granskning 0111:

| Test | Var | Visar |
| --- | --- | --- |
| `spec_j_2_4_an_account_is_a_request_until_the_user_writes_to_it`, `review_0111_a_strangers_text_after_page_data_is_still_a_request` | `vy-id` | ett konto användaren inte har skrivit till är en förfrågan (läge 1) från första brevet, av vilken art som helst, tills användaren skriver (fynd 1) |
| `spec_j_2_3_a_1_7_wallet_seals_text_wherever_it_seals_data`, `spec_j_2_3_no_page_can_ask_for_a_sealed_origin_in_1_7` | `vy-id`, `vy-manifest` | ingen origin är förseglad i 1.7, så klienten svarar aldrig `E_DENIED` för art 0 där den förseglar sidans data (fynd 4) |
| `brev_a_letter_goes_on_a_connection_of_its_own` | `vy-proto` | `send` och `keys` går var och en på en anslutning som ingen annan begäran har gått på eller går på; sidans andra begäranden delar en som förut (fynd 2) |
| `brev_relay_ends_a_connection_after_every_answer_but_a_nonce`, `review_0111_a_proof_and_a_letter_share_no_connection` | `vy-serve` | reläet avslutar anslutningen efter varje svar utom en nonce, och ett brev som ändå kommer efter på den får inget svar (fynd 2) |
| `the_room_of_an_account_cert_hides_its_length`, `review_0111_the_length_does_not_tell_the_senders_name` | `vy-brev`, `vy-id` | ett namn på 3 och ett på 20 byte ger lika långa kuvert för varje textlängd 0–280 (fynd 6) |
| `brev_a_file_the_wallet_does_not_read_is_said_to_the_user` | `vy-id` | en fil från steg 1 sägs i klientens rad efter en omstart och en inloggning, och en fil som läses säger inget (fynd 8) |

Inte gjort i steg 1b, och öppet:

- **Leveransnyckel** (Signals delivery token): beslut 21. Utan den kan vem som helst lägga kuvert i en
  kö, som i steg 1, inom gränserna per adress.
- **Känd gräns: ett hemnätverk fyller vem som helsts kö** (granskning 0111, fynd 5). Reläet räknar
  en IPv6-adress per /64, och en internetleverantör ger ofta ett /56 eller ett /48. Tjugo /64 lägger
  1 000 kuvert i en kö, och en kontakts brev får 429 tills sidan har öppnat och kvitterat dem, högst
  600 i minuten, eller i 30 dagar. Ägarens ombud har valt att vänta på leveransnyckeln (beslut 21,
  steg 4) i stället för att räkna andelen per /48: med den kan i huvudsak kontakter fylla en kö.
  Reläet är på i provsajtens bild sedan den 16 december 2026 (beslut 20), så gränsen gäller där
  tills dess. Testet `review_0111_one_home_network_cannot_fill_a_queue` står ignorerat.
- **Adressen och tiden.** Sedan granskning 0111 (fynd 2) bär ingen anslutning både enhetens bevis och
  ett brev (avvikelse 14). Adressen och tiden återstår: en sida som hämtar sin kö med enhetens bevis
  och sedan skickar från samma adress visar reläet att någon på den adressen skickade något nu, och
  `keys` följt av `send` att någon där börjar skriva till enheten. Bakom NAT, CGNAT eller VPN delar
  många samma adress. Signal har samma läge. Bakom en mellanserver (`behind_proxy`) avslutar reläet
  anslutningen från mellanservern; klientens anslutning till mellanservern avslutar klienten själv
  efter `send` och `keys`, men efter `fetch` håller den den öppen om mellanservern gör det.
- **Adresserna i minnet.** Reläet håller adressen för varje väntande kuvert i minnet, upp till 30
  dagar, för räkningen per kö (granskning 0109, fynd 3). Den skrivs aldrig till disk
  (`review_0111_the_address_of_a_letter_is_never_on_the_disk`), men den som bryter sig in i en server
  som kör läser adresserna som de väntande kuverten kom från.
- **Plånbokens arbete.** Varje kuvert kostar nu två X25519 och en Ed25519-kontroll innan plånboken vet
  om det är äkta, högst 600 begäranden i minuten per sida (SPEC-J.2.6).
- **Mottagaren kan göra ett kuvert "från" avsändaren till sig själv**, eftersom taggen bygger på
  DH(avsändaren, mottagaren). Så är det i Signal också: taggen bevisar avsändaren för mottagaren,
  inte för någon annan.
- **Gränsen för långa brev** ovan: en sajt med en lång värd behöver ett kortare `MAX_INPUT` i sidan,
  eller en läsare för större kroppar (beslut 18).
- Den externa granskningen (beslut 4) gäller nu också `sealed.rs`.

### Beslut 23: nyttolastens art

**Byggt** på grenen `brev-1`, taget den 16 december 2026 av ägarens ombud, enligt rekommendationen, medan bilaga J är under arbete. Varje brevs nyttolast börjar med
sin art i en byte, 0 text eller 1 sidans data, förseglad med texten (`vy_brev::payload`). `msg_seal` tar
arten efter mottagaren och `msg_open` säger den efter avsändarens enhet (SPEC-J.2.3, J.2.4 och J.2.9,
spec-commitet `64b5d59`); `vy_sdk::msg::seal_to` och `seal_in` tar den, och `Opened::art` säger den. En
annan art är fel form hos sidan, körmiljön och fönstret, och ett brev med en annan art öppnas inte och
ändrar ingenting i plånboken. I steg 1 går båda arterna till sidan; sidan Brev förseglar det användaren
skriver som text och ritar aldrig sidans data som ett brev. Att klienten får svara `E_DENIED` för
text från en förseglad origin står sedan granskning 0111 i SPEC-J.2.3 (spec-commitet `04141d7`), och
i 1.7 är ingen origin förseglad; när en origin blir det hör till bilaga K. Ett första brev räknas som
första av vilken art det än är: en främling som först skickar sidans data är en förfrågan också när
texten kommer (läge 1, granskning 0111, fynd 1). Arten tar en byte: ett brev på 280 byte ryms nu med namn och värd på
högst 59 byte.

| Test | Var | Visar |
| --- | --- | --- |
| `the_art_comes_first_and_is_one_of_two`, `the_art_of_a_letter_goes_through_and_a_strange_one_opens_nowhere` | `vy-brev` | arten först och en av två; den går igenom åt båda hållen, i ett första och ett senare brev; en annan art öppnas inte och ändrar ingenting |
| `brev_wallet_the_art_of_a_letter_holds_both_ways` | `vy-id` | den art en sida ger `msg_seal` är den den andra sidan får av `msg_open`, åt båda hållen; en annan art förseglas inte |
| `spec_j_2_3_msg_seal_needs_messaging_and_its_form`, `spec_j_2_7_the_main_process_tries_the_form_again`, `spec_j_2_5_msg_requests_and_answers` | `vy-runtime`, `vy-shell`, `vy-sdk` | formen med arten, och en annan art som fel form |
| `page_data_never_draws_as_a_letter` | `modules/brev` | sidans data blir varken ett brev, ett samtal eller en förfrågan, och kvitteras |

### Steg 2: förseglad text

**Byggt i delar** på grenen `brev-2`. Bilaga K står i `SPEC.md` som "ABI 1.8 under arbete"; ingen
klient med den släpps förrän ägaren fryser den. Det byggda:

- **Klientens del** (`crates/vy-sealed`, beslut 31): förrådet, de fyra fasta stilarna, mätningen,
  skrivrutan och sökrutan, och det träd klienten lämnar. Värdsidan i `vy-runtime`, opkoderna i
  `vy-dl` och `vy-render`, `vy_sdk::sealed`, och `messaging` {sealed: true} i `vy-manifest`.
- **Fönstret** (`vy-shell`): en förseglad origin minns för gott, klartext nekas, breven öppnas,
  mäts och ritas i fönstrets process, samtal och vidarebefordran frågas om i klientens rad, med
  båda kontona och deras ID-tjänst, tangenterna går till rutan, och användaren markerar i ett brev
  och kopierar med Ctrl+C utan att sidan får veta vad. En vidarebefordran förseglas som art 2 med
  det konto brevet först var från, och mottagaren ser "Vidarebefordrat från {namn}@{tjänst}" först
  i brevet (SPEC-K.2.16). Efter tre nej till en vidarebefordran frågar klienten inte mer förrän
  sidan laddas om. Prövat i `brev_shell_tests.rs` (SPEC-K.2.1, K.2.7, K.2.10, K.2.16, K.4.3,
  9.5.7).
- **Sviten utan användare** (SPEC-K.2.15): fallen `brev2-800x600@1-samtal` och `-skriv`, och
  testerna i `crates/vy-cli/src/sealed_tests.rs` (SPEC-K.2.13, 2.15, 3.2, 4.1, 4.2, 5.1) mot dem.
- **Sidan** (`modules/brev`): handtag i stället för text (`sealed::hold`), breven mätta vid en
  bredd av 64:or från 192 till 384 och ritade av klienten, ett tryck i skrivfältet ber om ett
  samtal (`talk_in`, `talk_to`), klientens skrivruta i fältet, och kuvertet från `MSG_SENT` till
  reläet. Knappen Skicka finns inte: bara Enter i klientens ruta skickar.

Kvar i fönstret: texterna i trädet till AccessKit (SPEC-K.5.1;
bindningarna från `sem_letter` går ännu inte över till fönstret), att ta bort en förseglad origin
i inställningarna, och fönstrets halva av SPEC-K.2.13, K.3.2 och K.4.1. Sidan har ingen sökruta än
(`dl_find`).

Granskning 0116: fönstret prövar själv trycket före `msg_copy` (fynd 1), och en text det har
kopierat ur ett brev klistras aldrig in i en sida från en förseglad origin (fynd 2). `msg_copy`
frågar dessutom i klientens rad varje gång, och sidan får inte veta svaret (beslut 37). Fynd 3: en
ruta som användaren gav fokus har tangenterna tills användaren flyttar fokus, vad sidan än gör med
rutan (beslut 38), och klientens adressfält säger när en riktig ruta har dem (beslut 39). Fynd 5: ett
skickat utkast räknas en gång mot taket på 16 MiB, och en inklistring som inte ryms kortas till det
som ryms utan att räkningen glider. Sedan granskning 0142, fynd 5, håller ett utkast som förseglas
sina byte tills plånboken svarar, och en vidarebefordran platsen för sin kopia.

Granskning 0142: frågan före en vidarebefordran visar båda kontona med ID-tjänst (fynd 1), en
markering hålls till det användaren ser och ritas över sidan, och raden säger "Kopierat ur ett
brev" efter Ctrl+C (fynd 2 och 3); Ctrl+C efter ett tryck i ett brev är klientens, trycket och
släppet (fynd 4); fönstrets prövning av trycket före en vidarebefordran har ett test (fynd 7); och
ett vidarebefordrat brev ser inte ut som användarens eget (fynd 8, SPEC-K.2.16). Efter rättningen:
markeringen tar slut när sidan flyttar brevet ur sitt klipp under ett drag, i stället för att
fönstret fallerar (fynd A); det första kontot i en vidarebefordran är avsändarens uppgift, prövas
till formen som i ett certifikat och öppnas annars inte, och frågan före en ny vidarebefordran
nämner också den som skickade brevet (fynd B); ett C som sidan sett gå ned ser den gå upp (fynd C);
och ett brev som förseglas håller också sin plats bland de 4 096 breven.

Granskning 0134: en text som fönstret har kopierat ur ett brev ges aldrig till någon sida, vilken
origin den än har, varken som urklippet, med Ctrl+V eller som text ur inmatningsmetoden (fynd 2 och
3, beslut 40). SPEC-K.2.11 säger nu precis vad sidan kan lära sig av frågan om en kopia: aldrig
texten, men att klienten frågade (låset släpps) och att användaren sade ja (Ctrl+V ger ingen text).
SPEC-K.4.1 säger att en ruta som sidan binder till noden med fokus får tangenterna, och SPEC-K.2.15
att en klient utan användare kopierar utan att fråga (fynd 1 och 5). Fynd 4, att listan över
kopierade brev glöms vid en omstart, är kvar i backloggen.

Granskning 0135, fynd 3 och 4, och 0134, fynd 6: när fönstret håller tillbaka en inklistring eller
en text från inmatningsmetoden som är ett kopierat brev står "Vy klistrar inte in ett kopierat brev
i en sida" i adressfältet i fyra sekunder, i den flik där det hände (SPEC-11.3.13). I helskärm med
låst mus, när raderna har gett plats åt sidan, syns raden inte, och så får det vara: där är Ctrl+V
sidans, och bara text ur inmatningsmetoden kan hållas tillbaka (granskning 0140, fynd 5). Det
användaren ser som ett tecken ur inmatningsmetoden prövas inte längre: högst tio Unicode-tecken,
ett tecken med accenter, en variantväljare eller en hudfärg efter sig, en flagga, taggar efter en
svart flagga eller bilder fogade med ZWJ (hotanalysen, punkt 4, säger exakt vad). Lämnas sidan medan
en ruta har tangenterna, också med `navigate`, får nästa sida i fliken ingen tangent utom Tab och
ingen text förrän användaren har tryckt i den eller tryckt Tab där (SPEC-K.4.1). Ett tryck inom
klientens ruta ger fönstret inte till sidan och räknar det inte som sidans tryck, som körmiljön
inte heller gör.

Förslaget: ABI 1.8, bilaga K, i `docs/brev/bilaga-K-forslag.md`, med hotanalysen
`docs/reviews/hotanalys-forseglad-text.md`. Tio importer, tre händelser och tre opkoder: sidan får ett
handtag för varje brev och ritar det genom klienten (`msg_hold`, `msg_measure`, `dl_letter`,
`sem_letter`), användaren skriver och söker i klientens rutor i sidans yta (`msg_talk`, `dl_compose`,
`dl_find`), och klienten vidarebefordrar, kopierar och släpper (`msg_forward`, `msg_copy`, `msg_drop`).
Texten finns bara i fönstrets process, och den läggs ut och ritas bara i klientens fasta stilar,
aldrig i sidans typsnitt, så att höjden inte kan fråga efter ett ord (granskning 0111, fynd 3, beslut
35). Det bygger på beslut 23, som är taget och byggt i bilaga J. Beslut 22 och 24–36 är tagna; steg 2 byggs på grenen `brev-2`.
Läsaren ur bilaga J.3 (en andra modul för sammanfattning och förhandsvisning) är inte med; beslut 26.

| Test | Var | Visar |
| --- | --- | --- |
| `sealed_text_never_enters_module_memory` | `vy-cli` | efter varje frame söks modulens minne efter texternas och utkastets byte: de finns inte där |
| `sealed_text_stays_in_the_window_process` | `vy-shell` | inget meddelande till flikprocessen bär en text, ett utkast eller en fråga |
| `sealed_text_measures_at_most_four_widths_per_letter` | `vy-sealed`, `vy-shell` | mätningen läcker högst så mycket, också för en övertagen flikprocess |
| `a_letter_is_drawn_only_at_a_measured_width`, `a_letter_costs_the_page_by_its_box`, `two_letters_of_the_same_height_give_the_same_display_list` | `vy-runtime`, `vy-render`, `vy-cli` | sidans lista och budget beror inte på texten |
| `sealed_compose_sends_no_key_or_text_to_the_page`, `the_compose_box_redraws_without_calling_the_page` | `vy-shell`, `vy-cli` | skrivrutan tar tangenterna och ritas om utan sidan |
| `sealed_send_goes_only_to_the_conversations_members` | `vy-sealed` | sidan väljer inte mottagare |
| `spec_k_2_10_forward_asks_in_the_clients_row_every_time` | `vy-cli` | ja i klientens rad, varje gång, med båda namnen (beslut 28) |
| `spec_k_4_3_a_selection_is_copied_by_the_client` | `vy-cli`, `vy-sealed` | markeringen ritas av klienten, och Ctrl+C ges inte till sidan |
| `plain_open_is_refused_for_a_sealed_origin`, `a_sealed_origin_stays_sealed_after_an_update_without_sealed` | `vy-shell` | klartextformen nekas, också efter en uppdatering (beslut 24) |
| `page_data_never_draws_as_a_letter_and_text_never_reaches_the_page` | `vy-id`, `vy-sealed` | nyttolastens art håller åt båda hållen (beslut 23); den första halvan finns redan för steg 1, `page_data_never_draws_as_a_letter` i `modules/brev` |
| `search_results_are_drawn_never_returned` | `vy-sealed`, `vy-cli` | sidan får bara den träff användaren går till |
| `the_exposed_tree_has_the_text_and_the_pages_tree_does_not` | `vy-shell`, `vy-cli` | skärmläsaren får texten ur klientens träd |
| `a_sealed_page_cannot_have_clipboard`, `copy_needs_a_press_and_never_reaches_the_page` | `vy-manifest`, `vy-runtime` | urklippet (beslut 27) |
| `spec_9_5_7_sealed_text_is_never_on_disk` | `vy-cli` | per instans, ingen text i en fil eller i det en inspelning håller (beslut 33) |
| `brev2-800x600@1-samtal`, `brev2-800x600@1-skriv` | `conformance/` | guldbilder med förseglad text och skrivruta; **finns**, med `sealed_tests.rs` mot dem |

### Steg 3: grupper

| Test | Visar |
| --- | --- |
| `group_message_is_sealed_once_per_member_device` | parvis |
| `removed_member_cannot_open_new_messages` | specens testkontrakt för GRP |
| `new_member_gets_no_old_history` | specens del C, grupp och samtal |
| `group_change_is_signed_by_an_admin_and_has_an_epoch`, `old_epoch_is_refused` | auktoriserade epoker |
| `membership_change_is_shown_in_the_clients_surface` | ingen tyst ny medlem |
| `group_of_100_seals_within_budget` | kostnaden håller |

### Senare steg

- **4, chattens funktioner:** svar, redigering, radering för alla, reaktioner, läskvitton och
  skrivindikator med av-knappar, formatering, stickers ur paketet, säkerhetsnummer (CNT-005), tid per
  chatt. Varje funktion som ett test på nyttolasten och ett i steg 2-formen.
- **5, flera enheter:** länka med en kod, återkalla, sända till alla en mottagares enheter, kvitton
  mellan egna enheter. Kräver beslut om historik (6).
- **6, bilagor:** `file` och bilder ur minnet som ny ABI med hotanalys (avkodning i fönstrets process
  är ny yta), krypterade blobbar på reläet, EXIF bort.
- **Inte planerat:** samtal, video, push, betalning, moln-AI.

## Ägarens beslut

Beslut 1–16 togs den 16 december 2026 som de rekommenderades, av koordinatorn enligt ägarens
stående regel att koordinatorn fattar ägarbesluten och att ägaren kan ändra dem i efterhand.
Beslut 17 och 18 kom under steg 1, och 19 och 20 med granskning 0109; de står sist. Beslut 21 kom med
steg 1b. Den 16 december 2026 ändrade ägaren beslut 4, 19 och 20, och ägarens ombud tog beslut 21
enligt rekommendationen. Beslut 22–35, för steg 2, står i `docs/brev/bilaga-K-forslag.md`: ägaren
sade ja till 22 den 16 december 2026, och ägarens ombud tog 23 och 24–35 samma dag enligt
rekommendationen. Beslut 36 kom med provet på Windows och står efter 21, 37–39 med granskning
0116 och 40 med granskning 0134. Ägaren kan ändra varje beslut som ombudet har tagit.

| Nr | Beslut | Rekommendation |
| --- | --- | --- |
| 1 | libsignal (AGPL-3.0, användning utanför Signal stöds inte) mot egen implementation av Signals publicerade protokoll | Egen implementation på `ring` och dalek-cratesen, som spiken. Att ta libsignal kräver att hela Vy blir AGPL. |
| 2 | Postkvant: PQXDH och SPQR kräver ML-KEM, alltså en ny crate (till exempel RustCrypto `ml-kem` eller `libcrux-ml-kem`) | Ja, före publik lansering men efter steg 1; välj crate efter en granskning av dess beroenden. |
| 3 | Grupper: parvis, sender keys eller MLS (OpenMLS, MIT; mls-rs, Apache-2.0 eller MIT) | Parvis upp till 100 medlemmar i steg 3. MLS först när grupper på 1 000 (GRP-003) behövs, som eget beslut om en ny crate. |
| 4 | Extern kryptografisk granskning: vem och när | **Ändrat av ägaren** den 16 december 2026: "Ingen ska granska krypteringen i första läget"; en kryptograf utan band till projektet granskar spiken och steg 1, 1b och 2 före en publik lansering, inte före prov eller sammanslagning med main. Rekommendationen var att granska innan något riktigt brev skickas, och det gäller fortfarande: provet bär inga riktiga brev. |
| 5 | Bilaga J som ABI 1.7: tre importer, en händelse, capabilityn `messaging` | Ja för steg 1. Förseglad text i en senare bilaga, när steg 1 har körts. |
| 6 | Plånbokens tillstånd: enhetens nycklar och sessioner sparas i plånbokens fil (som identiteten), eller allt bara i minnet (en ny enhet vid varje start) | Spara nycklar och sessioner, aldrig brev. Allt i minnet gör varje omstart till ett nyckelbyte för alla kontakter och tappar brev som väntar. |
| 7 | Reläets lagring och tid att leva | På volymen, 30 dagar som specen föreslår, högst 1 000 kuvert och 32 MiB per enhet. |
| 8 | Dold avsändare: ett yttre lager förseglat till mottagarens identitetsnyckel | Ja, som ett steg 1b före publik användning; ännu en del att granska. Byggt i steg 1b. |
| 9 | En eller flera enheter per konto i steg 1 | En. En ny ersätter den gamla, och kontakterna ser ett nyckelbyte. Flera i steg 5. Sedan granskning 0109 (fynd 1) pinnar plånboken också enheten, så det stämmer, och reläet behåller den gamla enhetens kö åt den i stället för att radera den. |
| 10 | Vilka ID-tjänster plånboken litar på för andras certifikat | Bara den egna, samma som reläets, i steg 1–3. |
| 11 | Realtid: hämtning som väntar, eller kanalen (`docs/reviews/hotanalys-kanal.md`) | En hämtning som väntar högst 20 s med högst två väntande i taget i steg 1, eftersom `vy-serve` har fyra trådar; kanalen när en andra sida behöver den. |
| 12 | Nyckeltransparens för kontonycklar (mot en ID-tjänst som ljuger) | Senare; säkerhetsnummer i steg 4 först. |
| 13 | Logg över paketens hash (mot en elak version till en enda person) | Ja, som en utökning av SPEC-7.6; det gäller alla sidor med hemligheter, inte bara Brev. |
| 14 | Backup och historik på disk (DEV-003, CON-001) | Nej i steg 1–3. Om ja senare: krypterat med en nyckel användaren håller, och ett uttryckligt val. |
| 15 | Stryka telefon, SMS, push, samtal, video, betalplånbok och moln-AI ur Brev | Ja. Samtal kan bli en egen förstudie; moln-AI och betalningar bör inte in i en säker budbärare. |
| 16 | Ett relä eller federation (ett relä per värd) | Ett relä, på projektets sajt, i steg 1–3. |
| 17 | Ett Vy-ID-certifikat vars tid har gått ut (det gäller en vecka) | Beslutat av koordinatorn: det godtas bara för en kontonyckel som plånboken redan har pinnat, och en pin görs bara med ett certifikat i sin tid. En första kontakt, en ny pin och ett nyckelbyte kräver alltså ett certifikat i sin tid, så en gammal läckt nyckel med ett utgånget certifikat kan inte börja som en ny identitet, medan en veckogammal rad från en känd kontakt öppnas. Ett första brev med ett utgånget certifikat avvisas med `E_NET` och lämnas i kön utan att något i plånboken ändras; det öppnas när avsändaren har förnyat och ett brev med det nya certifikatet har kommit. Koordinatorn skrev "bara om pinnen gjordes när certifikatet var giltigt"; jag läser det som att pinnen gjordes med ett certifikat i sin tid. Den strängare läsningen, att just brevets certifikat ska ha varit i sin tid när pinnen gjordes, skulle göra att det köade första brevet aldrig öppnas, vilket regelns andra halva säger att det ska. Plånboken förnyar själv identitetens certifikat innan den publicerar eller förseglar, när det har mindre än ett dygn kvar. |
| 18 | Reläet läser ingen kropp över 1 024 byte: `vy-serve` läser aldrig mer, för att en långsam avsändare inte ska kunna hålla en av dess fyra trådar (`vendor/tiny_http/VY.md`, granskning 0047) | Säkraste valet, utan ägarens svar: gränsen står kvar i steg 1. Ett brevs text är då högst 280 byte i steg 1 (sidans `MAX_INPUT`): ett första brev bär också avsändarens två certifikat, och 280 byte ryms med marginal. En publicering bär högst tio engångsnycklar; resten följer med nästa. Ett längre brev avvisas oläst med 413, och sidan säger att det är för långt. En läsare med tidsgräns för större kroppar är ett senare beslut. |
| 19 | Var Brev ligger innan det är granskat utifrån (granskning 0109, fynd 6): med ABI 1.7 på main kan ABI 1.6 inte släppas förrän bilaga J fryses | **Ändrat av ägaren** den 16 december 2026: Brev slås ihop med main nu och provas i Windows-provbygget; den externa granskningen görs före en publik lansering (beslut 4). Ombudet hade beslutat att Brev skulle stanna på grenen till granskningen. Med bilaga J på main vägrar `release.yml` att släppa en klient tills ägaren fryser den. |
| 20 | Reläet på en publik server (granskning 0109, domen) | **Ändrat av ägaren** den 16 december 2026: på i bilden. Dockerfile sätter `VY_BREV_RELAY=1`, sajten är ID-tjänst med sin volym på `/data`, och sidan Brev publiceras på sajten före en släppt klient (`VY_SITE_AHEAD`) så att Windows-provbygget når den och reläet på samma origin. `vy-serve` har reläet av som standard utan variabeln eller `--brev-relay`, och av svarar det 404 också på en ID-tjänst. Det som gäller för ett publikt relä före beslut 21 står i "Steg 1b" (en känd gräns: ett hemnätverk kan fylla en kö). |
| 21 | Leveransnyckel för `send` (Signals delivery token): den som skickar visar en nyckel härledd ur mottagarens profilnyckel, så att i huvudsak kontakter kan lägga kuvert i en kö | **Beslutat** av ägarens ombud den 16 december 2026, enligt rekommendationen: leveransnyckeln byggs med profilen i steg 4, före en publik lansering; främlingars första brev får då en egen väg, som Signals val att ta emot från alla. Inte i steg 1b: reläet har aldrig vetat vem som skickar, och räkningen per adress är densamma som förut. Till dess godtas på provsajten att ett hemnätverk med ett /56 kan fylla vem som helsts kö (granskning 0111, fynd 5): det stör att brev kommer fram, inte vad någon kan läsa, och ombudet räknar inte per /48 i stället. |
| 36 | `messaging` för en sida vars utgivare DNS inte bekräftar (SPEC-7.4.7): provsajten under `up.railway.app` kan inte ha en post i DNS, och utan den fick Brev aldrig `messaging` | **Beslutat** av ägarens ombud den 16 december 2026, enligt rekommendationen: den frågas om som `identity` (SPEC-G.2.7), frågan säger att utgivaren inte är bekräftad, och svaret gäller origin och hela nyckeln tillsammans och sparas så, så att en annan nyckel frågas på nytt (SPEC-J.2.1). Efter ett uppslag som misslyckades (SPEC-7.4.8) ges den aldrig. Den som tar över webbservern och byter nyckel får en ny fråga, inte en Brev-enhet. |
| 37 | `msg_copy` (SPEC-K.2.11): efter granskning 0116 (fynd 2) kunde en förseglad sida lägga ett brev i systemets urklipp efter vilket tryck som helst, där andra program och urklippets historik kan läsa det | **Beslutat** av ägarens ombud den 18 december 2026: klienten frågar i sin rad varje gång, som för vidarebefordran (beslut 28), på ett oanvänt tryck som en fråga; `msg_copy` svarar 0 och sidan får aldrig veta svaret. Användarens egen markering och Ctrl+C (SPEC-K.4.3) frågar inte. |
| 38 | Tangenterna när sidan slutar binda skrivrutan (SPEC-K.4.1, granskning 0116, fynd 3): sidan kunde ta det användaren skrev genom att sluta binda rutan, eller ta bort noden, och rita en egen ruta på samma ställe | **Beslutat** av ägarens ombud den 18 december 2026: en ruta som användaren gav fokus har tangenterna tills användaren flyttar fokus med Tab eller ett tryck utanför den, eller lämnar sidan; det användaren skriver hamnar i samtalets utkast och aldrig hos sidan. Fönstrets process går efter det den själv har sett, inte efter flikprocessens besked om fokus (SPEC-K.2.13). |
| 39 | Hur användaren vet att en ruta är klientens (granskning 0116, fynd 3) | **Beslutat** av ägarens ombud den 18 december 2026: medan en riktig ruta har tangenterna står "förseglad ruta: sidan ser inte det du skriver" i adressfältet, där sidan inte kan rita, och raderna står kvar i helskärm; frågan om `messaging` säger om sidan är förseglad (1.8) eller läser breven (1.7) (SPEC-11.3.13). |
| 40 | Ett kopierat brev och andra sidor (granskning 0134, fynd 3): efter ett ja till `msg_copy` gav fönstret brevet som urklippet till varje sida med `clipboard` vid nästa tryck, vilken origin den än hade, och en Ctrl+V i en sida utanför en förseglad origin gav den texten | **Beslutat** av ägarens ombud den 18 december 2026, det säkra valet: klienten ger aldrig en text som den har kopierat ur ett brev till någon sida, vilken origin den än har, varken som urklippet (SPEC-5.2.12), vid en inklistring (SPEC-8.2.4) eller som text som inmatningsmetoden lämnar (fynd 2); det är strängare än granskningens val (a), som lät Ctrl+V vara. Användaren kan klistra in brevet i klientens skrivruta och i andra program. En sida läser då ett tomt urklipp, och Ctrl+V ger den ingen text (SPEC-K.2.11). |

Efter beslut 18 behövde bygget av steg 1 inget nytt ägarbeslut; 19 och 20 kom med granskning 0109.
Två val gjordes utan ägarbeslut, som tekniska:
bilaga J tog `vy-shell` med `SPEC.md` och `CLAUDE.md` över SPEC-12.3.1:s 400 000 tokens, och
fönstrets tester av låset, tangenterna och ljudet flyttades oförändrade till
`crates/vy-cli/src/shell_lock_tests.rs`, som identitetens tester flyttats förut; och Brev står inte i
`docs/EXEMPEL.md`, eftersom den har sin egen bilaga och sitt eget dokument och väntar på en klient som
inte är släppt.

## Vad spiken är och inte är

`crates/vy-brev` visar att Signals två protokoll går att bygga på det som redan finns i trädet, utan
egna primitiver och utan nya beroenden, och att kuvertet går att pröva hårt: 30 tester sedan granskning
0111 (två av dem granskarens), bland dem två egenskapstester med enbart std, och varje bit av ett
kuvert vänd för sig. Reläet, plånboken, sidan och ABI:t står i steg 1 och använder den. Den har inte granskats av någon kryptograf. Avvikelserna från
Signals text står ovan och i toppkommentaren i `crates/vy-brev/src/lib.rs`; det är där en granskare
börjar.

Källor: Signals specifikationer för X3DH, PQXDH och Double Ratchet (signal.org/docs), Signals
inlägg om SPQR (oktober 2025), libsignals README (licens och stöd), RFC 9420 (MLS), och crates.io för
licenserna.
