# Granskning 0119 – Brev: ett brev inom sekunder också när reläet inte kan vänta

Granskat: `66232ac` på `brev-snabbare`, det vill säga diffen mot `origin/main` i
`modules/brev/src/lib.rs` och `tests.rs`. Jag skrev inte koden. Mina tre tester ligger sist i
`modules/brev/src/tests.rs`. Två är gröna. Ett är ignorerat och fäller (fynd 1).

**Dom.** Slå ihop för ägarens prov. Brevet till det andra fönstret kommer nu inom fyra sekunder, och
felpausen är orörd. Men en sida som inte får vänta frågar nu reläet 15 gånger i minuten i stället för
en gång. Därför når nio sidor bakom samma adress reläets tak (fynd 1). Det bör rättas i reläet före en
publik lansering.

**Vad ändrades.** Efter ett tomt svar som kom direkt pausar sidan 2 s och sedan högst 4 s. Förut
pausade den 5 s, och pausen dubblades upp till 60 s. Testet för pausen följer med.

**Spec-id som berörs.** Inga.

**Svar på frågorna.**

1. **Brevet kommer fram inom några sekunder.** Den sida som inte får vänta hämtar högst 4 s efter
   förra svaret, plus en runda (fråga, bevis och hämtning). Två undantag fanns redan förut:
   - En dold flik hämtar inget förrän den visas.
   - Efter 429 eller 503 gäller felpausen, som är upp till 60 s.
2. **Gränserna per adress.** Två fönster på samma adress ber om 3 + 15 = 18 frågor i minuten. Taket
   är 120 (grönt test). Många användare bakom samma NAT: se fynd 1.
3. **Servern.** Den klarar det i dag. Se fynd 2.
4. **Testet gäller det det säger.** Det prövar pauserna 2 s, 4 s och 4 s igen. Med det gamla taket
   fäller testet vid den tredje pausen (jag prövade det). Kodens mening "well under the 120 one
   address may ask for" gäller däremot bara när en sida är ensam på sin adress.
5. **Felpausen är orörd.** `trouble` använder `backoff`, `RETRY_MS` och `PAUSE_MOST_MS`, och diffen
   rör inget av dem. Mitt test ger 503 och 429 om vartannat. Sidan försöker igen efter 2, 4, 8, 16,
   32, 60 och 60 s (grönt).

**1 (bör, före publik lansering). Nio sidor bakom en adress når reläets tak.**

- Reläet låter en hämtning per adress vänta, och högst två på hela reläet. Det räknar `nonce` och
  `keys` per adress, högst 120 i minuten.
- En sida som inte får vänta ber om en ny fråga var fjärde sekund, alltså 15 gånger i minuten. Förut
  gjorde den det en gång i minuten, när pausen hade vuxit till 60 s.
- Nu nås taket vid nio sidor bakom samma adress. Förut nåddes det vid ungefär 24 sidor som öppnades
  samtidigt, och vid över hundra när pausen hade vuxit. Samma adress har till exempel ett kontor, en
  skolas wifi, en mobiloperatörs CGNAT eller en VPN.
- Över taket svarar `nonce` och `keys` 429 resten av minuten:
  - Varje sida bakom adressen visar "Ingen kontakt".
  - En kontakt som läggs till då får texten "reläet känner inget sådant konto".
  - Breven tar åter upp till en minut.
- Det rättas bäst i reläet. Ett sätt är att svaret på `fetch` bär nästa fråga. Då är en runda ett
  anrop, och den räknas inte per adress. Ett annat sätt är kanalen ur beslut 11. En sida som väntar
  längre ger tillbaka minuten.
- Test: `review_0119_ten_pages_behind_one_address_stay_under_the_relays_limit` (ignorerat). Det fäller
  med 138 frågor i minuten. Talet tio har jag valt.

**2 (notering). Femton gånger fler anrop från en sida som inte får vänta.**

- En runda är två anrop, `nonce` och `fetch`, och svaret på `fetch` stänger anslutningen. Förut gjorde
  en sådan sida ungefär 2 anrop i minuten. Nu gör den 30.
- Bara två hämtningar väntar på hela reläet. Från den tredje öppna sidan gäller det alltså nästan
  alla. 100 öppna sidor ger ungefär 50 anrop i sekunden.
- `WORKERS` är 4. De två hämtningar som väntar håller var sin tråd i upp till 20 s. De korta rundorna
  delar på de två andra.
- Varje anrop tar reläets enda lås. Det kör också `expire`, som går igenom alla kuvert på reläet, upp
  till 50 000.
- Loggen märks först. Varje anrop till reläet skrivs som en rad, men rummens svar med status 200
  skrivs inte. 100 sidor ger 3 000 rader i minuten.
- Jag har inte mätt tiden per anrop.
- Test: inget. Sidans tester kan inte mäta servern.

**3 (liten). En följd som inte nämns, och en kommentar som inte stämmer.**

- `PAUSE_MS` är också pausen när klienten två gånger i rad inte har tagit något kuvert (`took`,
  `stalls > 1`). Den pausen gick också från 5 s till 2 s. Varken commit-meddelandet eller något test
  tar upp det. Den nås bara när klienten svarar `E_RATE`, så risken är liten.
- Kommentaren till `PAUSE_MOST_MS` säger "the longest pause of either kind". Nu gäller den bara
  felpausen.
- Test: inget.

**Risk.** Liten för ägarens prov. För en publik lansering, se fynd 1 och 2.

**Bevis.**

- `cargo test` i `modules/brev` ger 24 gröna och 2 ignorerade. Det ena ignorerade fanns förut, det
  andra är mitt.
- `fmt` och clippy, nativt och för wasm32, ger inga anmärkningar.
- Talen för `origin/main` tog jag med samma hjälpfunktion i en tillfällig worktree. Den är inte
  incheckad.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad, ingen ny import. Reläets gränser är desamma, men sidan når dem lättare
(fynd 1).

**Rekommendation.** Slå ihop för ägarens prov. Rätta fynd 1 i reläet före en publik lansering. Fynd 3
kan följa med.

## Efter granskningen

Koordinatorn rättade fynd 3 i commitet efter den här sidan.
- Kommentaren till `PAUSE_MOST_MS` säger att den gäller felpausen.
- Att `PAUSE_MS` också är pausen när klienten inte tar något kuvert två gånger i rad står här: den pausen är nu också 2 s.

Fynd 1 och 2 rättas i reläet före en publik lansering. Testet för fynd 1 står kvar ignorerat.

Också i den här PR:en, från koordinatorn: Windows-jobbet `platform` har fällt på main sedan Brev
slogs ihop (#68). Testet `review_0113_no_client_is_released_while_bilaga_j_is_under_work` kör
release.yml:s steg i bash, och på Windows var bash ett annat program eller saknades. Testet körs nu
bara på unix, som `release.rs` och `review_0091.rs`, där steget körs på riktigt.
