# Granskning 0139 – Brev: en runda är ett anrop (granskning 0119, fynd 1 och 2)

Granskat: `2e6261a` på `brev-runda`, ovanpå `10e4b41` (PR #93). Jag skrev inte koden. Mina prov
gjordes i kopior utanför repot. Inget av dem ligger kvar.

**Dom.** Slå ihop. Rättningen gör det 0119 bad om. Tio sidor bakom en adress frågar inte `nonce`
efter starten, och en runda är ett anrop. Sidor från förut får exakt samma byte som förut. Ingen
utan enhetens nyckel kan förbruka dess frågor. Tre saker är kvar, och ingen av dem stoppar en
sammanslagning:

- **Notering:** en fråga ur ett svar är en vanlig fråga. En adress som har flera konton kan nu hålla
  fler frågor än 240 (fynd 1).
- **Liten:** när reläet startar om visar en sida "Ingen kontakt" i 2 s (fynd 2). Ett test hänger i
  stället för att fälla (fynd 3).
- **Godkänt:** tolkningen och sidor från förut (fynd 4). Giltigheten, `NEXT_MS` och `expire` (fynd 5).
  Testet för tio sidor (fynd 6).

**Vad ändrades.** Svaret på `fetch`, och på en `ack` som ber om det, slutar nu med nästa fråga.
Reläet räknar sådana frågor per enhet, högst 120 i minuten. `expire` körs högst en gång i sekunden.

**Spec-id som berörs.** Inga. Reläets format står inte i specen. `spec_trace.py` ger 301 av 301.

**Risk.** Om det här är fel kan en adress eller ett konto få fler frågor än taket medger, eller så
får en sida från förut fel svar och visar "Ingen kontakt".

**1 (notering). En adress kan hålla fler frågor än förut.**

- Frågan är inte bunden till enheten. Den gäller för `device`, `fetch`, `ack` och `delete`, precis
  som en fråga från `nonce`. `keys` och `send` tar ingen fråga.
- Varje anrop tar en fråga och ger högst en tillbaka. Alla frågor börjar alltså i `nonce`, som räknas
  per adress. En adress kan inte registrera fler enheter än förut.
- Men en kedja förnyar frågans två minuter. Förut höll en adress högst 240 frågor samtidigt. Nu kan
  den hålla 240 till för varje konto den har.
- Jag prövade det i en kopia: en adress med två konton höll 480 giltiga frågor samtidigt, och reläet
  tog emot alla 480.
- Taket på 10 000 frågor kan då fyllas från en adress med ungefär 41 konton, om de förnyar sina
  frågor precis i tid. ID-tjänsten ger 10 konton per adress och dygn. Förut behövdes 42 adresser
  samtidigt. Med IPv6 räknas varje /64 som en adress, så båda
  vägarna är billiga. Taket blir alltså inte lättare att fylla. På samma sätt kan en adress nu göra
  120 rundor i minuten för varje konto, och varje runda tar reläets lås.
- README säger att "reläet har aldrig fler frågor än förut". Det stämmer för summan, men inte för
  en enskild adress.
- Förslag, inget krav: bind frågan till enheten och låt en enhet ha högst två frågor ute.

**2 (liten). En omstart ger "Ingen kontakt" i 2 s.**

- Frågorna finns bara i minnet. En sida som har fått en fråga och pausar när reläet startar om, får
  403 på nästa `fetch`.
- Jag prövade det i en kopia. Sidan visar "Ingen kontakt" ("reläet svarade inte som det ska") och
  frågar `nonce` efter 2 000 ms. Förut frågade en sådan sida `nonce` efter pausen och märkte inget.
- Det gäller alla sidor som reläet inte lät vänta, vid varje driftsättning.
- Rättning: vid 403 över en fråga ur ett svar, fråga `nonce` genast en gång, som `Device` gör.

**3 (liten). Testet för taket per enhet hänger när taket försvinner.** I
`review_0119_a_device_gets_at_most_120_next_challenges_a_minute` slutar loopen först när svaret
saknar fråga. Utan räkningen per enhet slutar den aldrig. Jag stoppade den efter två minuter. CI
skulle köra tills tiden tar slut. Sätt en övre gräns på loopen.

**4 (godkänt). Tolkningen och sidor från förut.**

- `fetch` har en fast längd. En `ack` är 1 + 8n byte, eller 1 + 8n + 1 med en 2 sist. De längderna kan
  inte förväxlas. Fel ger 400 innan frågan tas.
- Jag körde samma 47 anrop mot reläet från `10e4b41` och från `2e6261a` och jämförde svaren byte för
  byte. Alla former som en sida från förut skickar gav samma byte: `fetch` med 0 eller 1, `ack` utan
  byte efter id:na, och fel längd.
- Bara de nya formerna skiljer sig. 2 och 3 ger 32 byte mer. Andra bitar ger 400, där det gamla
  reläet svarade 200 utan att vänta. `ack` med en 2 sist ger frågan, där det gamla svarade 400.
- Det egna testet jämför byte för tomma svar och för en `ack` från förut. För ett brev jämför det
  svaret med 2 mot svaret med 0.
- En ny sida mot ett gammalt relä väntar aldrig och frågar `nonce` varje runda. Det är som före
  rättningen. Sidan och reläet byggs i samma bild, så det händer bara om reläet inte har uppdaterats.

**5 (godkänt). Giltighet, `NEXT_MS` och `expire`.**

- En fråga gäller en gång: det andra försöket ger 403. Den räknas först efter ett giltigt bevis.
  Ingen utan enhetens nyckel kan alltså få frågor eller förbruka en annan enhets 120.
- Frågan ur en hämtning som väntade gäller två minuter från svaret. Sidan använder den i högst
  60 s. Testet prövar gränsen på båda sidor.
- `expire` körs genast när klockan har gått bakåt.
- Ett kuvert kan hämtas upp till en sekund efter sina 30 dagar, och det räknas en sekund längre mot
  avsändarens tak. Det är godtagbart.

**6 (godkänt). Testet för tio sidor mäter det 0119 menade.** Hjälpfunktionen svarar som reläet. Den
ger nästa fråga bara när sidan ber om den, och räknar det som reläet räknar per adress. Jag stängde
av sidans användning av frågan ur svaret. Då fäller testet med exakt 138 i minuten, och tre andra
tester fäller också. Reläets test kör 150 rundor från en adress på en minut, och adressen har 100
`nonce` kvar.

**Bevis** (felsökningsbygge).

- `vy-serve --lib`: 86 gröna och 1 ignorerat (0111 fynd 5, beslut 21). 1 test är rött av en orsak i
  miljön: `arena_is_played_over_a_socket` hittar inte `target/rooms/arena.wasm` i arbetskopian.
  Commiten rör inte rummen.
- Clippy med `-D warnings` och `cargo fmt --all --check` går igenom.
- `modules/brev`: fmt går igenom, 30 tester är gröna och 1 är ignorerat (fanns förut). Clippy för
  wasm32 går igenom.
- Sex mutanter av `brev.rs`:
  - Fem fäller ett test: ingen förlängning efter en väntan, valfri byte efter `ack`, valfria bitar i
    `fetch`, ingen hänsyn till att klockan gått bakåt, och nästa fråga utan att sidan bett om den.
  - En hänger (fynd 3): ingen räkning per enhet.
- En mutant av sidan fäller fyra tester (fynd 6).

**Det jag inte prövade.**

- Riktiga anrop över HTTP, eller flera trådar samtidigt.
- En riktig klient med en dold flik.
- Hur lång tid ett anrop tar, och hur mycket loggen växer.
- Hela arbetsytan, konformanssviten, `tools/build_modules.sh`, och macOS och Windows.

**Nya beroenden.** Inga.

**Hotbild.** Ingen ny import. För fynd 1: frågor räknas nu per enhet, inte per adress. En adress med
många konton får därför mer av reläets tak och lås än förut. Med IPv6 var det redan billigt.

**Rekommendation.** Slå ihop. Fynd 2 och 3 är små och kan rättas i nästa commit. Fynd 1 är en
notering. Ta ställning till en gräns per enhet före en publik lansering.

## Efter rättningen

Granskat: `c4b2e89`, som rättar fynd 1–3. Mina prov gjordes i en kopia utanför repot, och den är
borttagen.

- **Fynd 1 är rättat.** En fråga ur ett svar ligger nu för sig, bunden till enheten som fick den. Den
  gäller bara den enhetens `fetch` och `ack`, inte en annan enhets och inte `device` eller `delete`.
  Ett försök med fel enhet tar den inte. En enhet har högst två ute. Frågorna från `nonce` är lika
  många som förut, per adress och på hela reläet, och en adress håller högst två till per enhet. Jag
  hittade inget nytt sätt att tömma frågorna. Mutanter som släpper bindningen, taket på två eller
  låter `delete` ta frågan fäller det nya testet.
- **Fynd 2 är rättat.** Vid 403 över en fråga ur ett svar frågar sidan `nonce` genast och skickar
  igen, utan "Ingen kontakt". Försöket görs bara en gång, eftersom den nya frågan kommer från `nonce`
  och ett 403 över den är ett fel som förut. En mutant utan rättningen och en som försöker igen
  också efter `nonce` fäller båda det nya testet.
- **Fynd 3 är rättat.** Loopen slutar efter 240 rundor. Utan räkningen per enhet fäller testet nu i
  stället för att hänga.
- `vy-serve --lib`: 87 gröna och 1 ignorerat. Testet för Arena är rött bara för att
  `target/rooms/arena.wasm` saknas i arbetskopian. Clippy och fmt går igenom. `modules/brev`: 31
  gröna och 1 ignorerat, och fmt och clippy för wasm32 går igenom.

**Dom.** Slå ihop. Inga fynd är öppna.
