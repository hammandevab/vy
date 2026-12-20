# Granskning 0145 – webbvisningen: Arena som gäst (W4 steg B)

Granskat: `20bce8c` på grenen `webb-arena`, tre commits (`188e54c`, `2bbd71a`, `20bce8c`) ovanpå
`9197dcd` (PR 101). Jag skrev inte koden och har inte ändrat i den. Mina prov körde jag i en kopia
under `/tmp`. De är inte incheckade.

**Dom.** Slå ihop och driftsätt. Jag hittade ingen väg för en sida att nå något annat än sina egna
rum på sajten, varken genom kärnan eller genom huvudtråden. Jag hittade inte heller någon väg för en
sida från en annan sajt att räknas som sajtens egen. Fynden är fyra små saker, och inget av dem
gäller www.vyber.se i dag. Fynd 1 gör att sidor som öppnades före steg B inte längre öppnas på
andra sajter. Det bör rättas i nästa PR.

**Vad ändrades.**

- Kärnan beviljar `net` när varje origin i manifestet är webbvisningens `location.origin`. Den
  lämnar då till huvudtråden bara anrop till `<origin>/_vy/room/<sida>/` följt av 1–16 bokstäver
  `a`–`z` (`room_path`). Annat på sajten får `FETCH_DONE` med `E_DENIED`. En annan origin får
  `E_ORIGIN` av klientens regel.
- Huvudtråden prövar adressen igen (`pageFetch`). Den hämtar med `credentials: 'omit'`,
  `no-referrer`, `redirect: 'error'`, `no-store` och `same-origin`.
- `ime` ger ett tecken ur `KeyboardEvent.key`, bara från canvasen, aldrig med Ctrl, Alt eller Meta
  och bara till en sida som begär `ime` (`textOf`, `webb_text`).
- `vy-serve`: `webb::fit` stoppar bara brev och program som servern inte kan läsa.
  `webb::fit_here` prövar `net` mot serverns konfigurerade namn.
- SPEC-7.2.3 har ändrats till "webbvisningens läge", och SPEC-7.2.6 är ny. W4.md har fått avsnittet
  "Byggt", och hotanalysen har fått "W4 steg B".

**Spec-id som berörs.** SPEC-7.2.3 och SPEC-7.2.6, i §7.2, som inte är fryst. De hänvisar till
5.2.7, 5.2.8, 8.2.3 och 9.3.1 utan att ändra dem. `docs/SPEC-fryst.txt` och `docs/ABI-*.md` är orörda.

**Risk.** Ett fel här skulle låta en sida i en besökares webbläsare nå ID-tjänsten, förvaringen eller
Brevs relä på sajten. Proven nedan visar att den inte kan det.

**Bevis.**

- `cargo fmt --all --check` och provets fmt ger ingen diff. Clippy med `-D warnings` ger inga
  varningar, för `vy-serve` och för kärnan (wasm32).
- `cargo test -p vy-serve --lib webb`: 13 av 13 gröna. `cargo test -p vy-cli frozen`: 8 och 1
  gröna, bland dem `spec_d_1_2_the_frozen_text_is_as_it_was_frozen`. `spec_trace.py`: 306 av 306.
- Kärnan byggd med `--locked` blev 6 084 520 byte. `granskning.mjs`: 36 av 36. `fuel.mjs`: 13 av 13,
  med ett fall överhoppat som förut.
- `browser.mjs --served` i Chrome 153 utan fönster: 56 kontroller gick igenom och ingen föll. För
  Arena tog kärnans prövning och omskrivning 870 ms, kompileringen 7 ms, instansieringen 6 ms och
  `vy_init` 8 ms. Laddningen tog 883 ms av Worker:ns 10 s, och första bilden kom efter 1,6 s. Efter
  Enter gick antalet spelare från 0 till 1. Webbläsaren gjorde bara `/_vy/room/arena/list` och
  `join`.
- Mutationer i kopian: utan bokstavskontrollen i `room_path` faller W4-testet på
  `../../id/nonce`, som lämnas ut till huvudtråden. Utan kontrollen i `pageFetch` faller det andra
  testet på `/_vy/room/annan/join`. De 34 andra testerna är gröna.

**Nya beroenden.** Inga.

**Hotbild.** Ingen ny ABI-import. Webbvisningen beviljar nu `net` till egna rum och `ime`.
Hotanalysens avsnitt stämmer med koden. Fynd 4 är ett tillägg till den.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| 1. Sökväg och origin | **Håller.** Jag prövade 30 adresser i kärnan och i `pageFetch`. Bara `…/arena/join` och 16 bokstäver lämnas ut. Dessa får `E_DENIED` utan att något anrop görs, i båda lagren: versaler i sökväg och värd, `%6Aoin`, `%2e%2e`, `%252e%252e`, `..`, `../arena/join`, `//`, `arena//join`, `join/`, `#x`, `?x`, bokstäver i full bredd, nyrad, `\`, 17 bokstäver, 2 026 byte, `arenax`, `aren` och `Arena`. Dessa får `E_ORIGIN`: `www.vyber.se.`, `:443`, `user@`, `www.vyber.se@evil.com`, `www.vyber.se\@evil.com`, `https://[::1]` och `\`-sökväg. `vy://` och `http://` till en värd som inte är loopback får `E_ARG`. Prefixet slutar med `/`, så `arena` når inte `arenax`. Sidans namn kommer ur `location.pathname`, alltså adressen besökaren öppnade, som servern har knutit till samma paket. Origin kommer ur `location.origin`. Inget av dem kommer från modulen. På servern måste rummets namn vara exakt ett pakets namn. |
| 2. Servern | **Ingen ny väg.** En sida i VyberWeb med `net` till sin egen origin når varje sökväg på sajten. I webbvisningen når den mindre. Rummens gränser är serverns egna: 64 rum, 16 spelare per rum och anrop per spelare och sekund. Ingen gräns gäller per adress, men det är samma för VyberWeb och för `curl`. `vy-serve` sätter inga kakor (koden har inget `Set-Cookie`), och visningen skickar inga. Därför ger CSRF ingenting: en annan sajt kunde redan före den här PR:en få en besökares webbläsare att göra `POST` till `/_vy/room/` (`no-cors`), men anropet bär inget som är besökarens, och svaret går inte att läsa eftersom servern inte skickar några CORS-huvuden. `frame-ancestors 'none'` hindrar andra sajter från att rama in visningen. |
| 3. `ime` | **Håller, och är strängare än klienten.** Lyssnaren sitter på canvasen, så det som skrivs i adressfältet, i raden eller på knappen når aldrig sidan. Text ges bara för en tangent som är sidans: inte webbläsarens, och inte Escape under låset. Ctrl, Alt och Meta ger ingen text, inte heller under låset (klientens `produces_text` ger inget för Ctrl ensam). Sidan får inget mer än `KEY_DOWN` redan säger, utom tangentbordets layout, som klienten också ger. Klienten (`vy-shell`) ger `TEXT_INPUT` till varje sida, med eller utan `ime`, och text med AltGr. Webbvisningen ger alltså mindre. Inklistring finns inte. |
| 4. Specen | **Säger inget emot de frysta delarna.** Webbvisningens läge är uttryckligen inte begränsat läge, så SPEC-7.4.3 och G.2.7 binder fortfarande bara klienten. `identity` ger `E_DENIED` (`IdGrant::Off`), som SPEC-7.2.3 säger. Två meningar säger mer än koden gör (fynd 2 och 3). |
| 5. Fäller testerna? | **Ja.** Båda mutationerna fälls, se Bevis. |
| 6. `fit` och loopback | **Ingen väg.** `fit_here` beslutar bara om servern ska servera visningens sida. Själva beviljandet sker i kärnan, och den kräver exakt likhet med `location.origin`, som webbläsaren sätter. Servern jämför med sitt konfigurerade namn, aldrig med anropets `Host`. Loopbackregeln gäller bara när det namnet är loopback. |

## Fynd

**1 (inte blockerande; rätta i nästa PR). En sida som inte kan få `net` öppnas nu inte alls i tre fall.**

- `viewer.mjs` skickar alltid `site`, och `site()` i `vy-webb.mjs` kastar ett fel när `webb_site`
  vägrar. Kärnan vägrar ett namn som innehåller `/` eller `%`. Den vägrar också en origin som varken
  är `https://` eller loopback.
- Tre slags sidor träffas: sidor i en mapp, namn utanför ASCII och `vy-serve` på `http://` i ett
  lokalt nät (en telefon mot en dator).
  - Ett namn i en mapp: vy-serves eget test listar `docs/intro` bland sidorna som webbvisningen kör,
    och sajten länkar dit.
  - Ett namn utanför ASCII: `location.pathname` är procentkodat.
- Före steg B öppnades de här sidorna. Nu står "Webbvisningen kan inte öppna sidan: the core refused
  the site …", på engelska. Jag prövade i Node: `docs/intro`, `kåk`, `a%2fb` och
  `http://192.168.1.5:8080` vägras.
- www.vyber.se träffas inte, eftersom namnen är platta och i ASCII och sajten går på https.
- Rättning: låt en vägran betyda att inget beviljas, inte att ingen sida visas. Lägg till ett test
  med `docs/intro`.

**2 (liten; texten). SPEC-7.2.3 säger "körs inte" där koden kör sidan utan `net`.**

- Meningen säger att en sida som begär `net` till en annan origin än webbvisningens egen inte körs,
  och att adressen säger att sidan behöver VyberWeb. Men `vy-serve` prövar mot sitt konfigurerade
  namn (`VY_HOST_NAME`), med loopbacks tre namn som ett. Kärnan prövar mot `location.origin`, exakt.
- När sajten nås under ett annat namn körs därför sidan, men utan `net`. Det gäller Railways eget
  namn, `vyber.se` utan `www`, och `localhost` för en sida som är publicerad för `127.0.0.1`. Arena
  säger då "Sidan får inte nå sin server", och raden säger "inga behörigheter".
- Det är säkert, eftersom kärnan beslutar. Men meningen bör säga vad som händer, till exempel "och
  nås sajten under ett annat namn körs sidan utan `net`".
- `own_origin` läser inte det som står efter `]` i en IPv6-adress. `https://[::1]evil.com` räknas
  därför som egen på en sajt med namnet `localhost` utan port. Det påverkar bara beslutet om visningen
  ska serveras, eftersom kärnan aldrig beviljar `net` för en sådan origin.

**3 (liten; texter som inte stämmer).**

- Raden säger "sidan får inga behörigheter här" också för en sida som har fått `ime`, till exempel
  Kalkyl, Skriv och Widgets.
- SPEC-7.2.6 säger "ett led av små bokstäver", men koden tar högst 16. Skriv in taket i meningen
  eller ta bort det ur koden.
- Kommentaren till `webb_load_package` säger fortfarande att inget beviljas och att sidan körs i
  begränsat läge.

**4 (bra; förslag). `net` beviljas oavsett vad signaturen säger.**

- Kärnan ger `net` till egna rum också när paketet är osignerat, när signaturen inte stämmer och
  när nyckeln inte står i `/.well-known/vy-key` (`Restriction` i `package.rs`). Klienten ger `net`
  i begränsat läge bara enligt SPEC-7.4.7 och 7.4.8, och då med en signatur som stämmer.
- Det öppnar ingen ny väg. Paketet, visningens skript och rummen kommer från samma origin, och den
  som kan byta paketet kan också byta skriptet.
- Ändå är det billigt att bevilja bara vid `not_confirmed`, alltså när signaturen stämmer mot
  nyckelfilen. Hotanalysen bör säga vilket val som har gjorts. Arena påverkas inte.

## Inte prövat

- Hela `cargo test --workspace`, clippy för hela arbetsytan, modulgrinden, konformansen och
  prestandagrinden. Inte heller `browser.mjs` utan `--served` eller med `--runs 3`.
- Firefox, Edge och Safari. En dator med grafikkort, mus och svenskt tangentbord. En riktig IME:
  `isComposing` är bara prövat i Node.
- Flera spelare i samma rum, och Railway och www.vyber.se (att `VY_SITE_ORIGIN` och `VY_HOST_NAME`
  är samma sajt).
- Ett svar som aldrig kommer. Webbläsarens `fetch` har här ingen tidsgräns, så ett anrop som
  servern inte svarar på håller en av sidans 64 platser tills sidan lämnas. Jag har inte jämfört med
  klientens tidsgräns.

**Rekommendation.** Merge och driftsätt. Rätta fynd 1 i nästa PR, med ett test. Fynd 2 och 3 kan
rättas med ett `spec:`-commit och en ändrad rad. Fynd 4 kan tas när steg C ändå ändrar
beviljandet.

## Efter rättningen

Granskat: `2815e33`, tre commits (`45f7d7c`, `30fa449`, `2815e33`) ovanpå `0f4c02b`. Jag skrev inte
rättningen. Mina prov körde jag i en kopia under `/tmp`.

**Dom.** Slå ihop och driftsätt. Alla fyra fynd är rättade. Ägarens ombud har godtagit två val:

- `ime` ges också till en sida vars signatur inte håller, eftersom den bara ger tecknen från
  tangenter som sidan redan ser.
- Sidor i en mapp får inga rum tills vidare.

**Fynden.**

- **Fynd 1: rättat.** Kärnan vägrar inte längre någon sida (`webb_site` svarar inget). Origin och
  namn avgör bara om sidan får `net` (`own_rooms`). I Node öppnas nu dessa namn och origins, alla
  utan `net` och med `ime`: `docs/intro`, `k%C3%A5k`, `a%2fb`, `..`, `arena/../id`,
  `http://192.168.1.5:8080`, `https://www.vyber.se/` och `null`. I Chrome körs `/webb/docs/intro`
  och `/webb/k%C3%A5k`.
- **Fynd 2: rättat.** SPEC-7.2.3 säger nu att servern avgör efter sitt inställda namn, och att sidan
  körs utan `net` när sajten nås under ett annat namn. `own_origin` tar bara `:` och en port efter
  namnet.
  - Jag prövade 34 origins mot den. Dessa räknas som egna: den egna origin, också med versaler,
    `[::1]:8080`, `LOCALHOST:8080` och `127.0.0.1:08080`. Den sista är porten med en inledande
    nolla, som webbläsaren också läser som 8080.
  - Dessa räknas inte som egna: `[::1]evil.com`, `localhost.evil.com:8080`,
    `localhost:8080@evil.com`, `:8080.evil.com`, `:8080:8080`, `:443`, en avslutande punkt, `/`,
    `?`, `#`, `\`, `%2f`, ett användarnamn, `vy://`, `http://` utanför loopback och `vyber.se` utan
    `www`.
- **Fynd 3: rättat.** Raden säger nu vad sidan har (`modeText`). Taket på 16 bokstäver står i
  SPEC-7.2.6, och kommentaren till `webb_load_package` stämmer.
- **Fynd 4: rättat.** `net` beviljas bara när signaturen stämmer under sajtens nyckelfil
  (`not_confirmed`). Testet prövar en ändrad signatur, en annan sajts nyckel och ingen nyckelfil, och
  sidan får `net` i inget av fallen. Ett osignerat paket vägras, som klienten vägrar det (`sig` är
  obligatoriskt, SPEC-8.1.1). Testet skriver "refused, as the client refuses it".
- **Tidsgränsen.** `pageFetch` ger upp efter 30 s, för svaret och kroppen
  (`AbortSignal.timeout`). Det är samma gräns som i `vy-proto` (`fetch.rs`, `timeout_global`).

**Bevis.**

- Jag körde min lista med 30 adresser mot den nya kärnan och fick samma utfall som förut:
  - 2 lämnas ut: `join` och 16 bokstäver;
  - 19 får `E_DENIED`;
  - 7 får `E_ORIGIN`;
  - 2 får `E_ARG`.

  `pageFetch` gör inget anrop för någon av de 28 som inte lämnas ut.
- `cargo fmt` (roten och provet) och clippy med `-D warnings` (`vy-serve` och kärnan för wasm32)
  ger inga anmärkningar.
- `cargo test -p vy-serve --lib webb`: 13 av 13 gröna. `cargo test -p vy-cli frozen`: 8 och 1
  gröna. `spec_trace.py`: 306 av 306. `docs/SPEC-fryst.txt` och `docs/ABI-*.md` är orörda.
- `granskning.mjs`: 38 av 38.
- `browser.mjs --served` i Chrome 153: 59 kontroller gick igenom och ingen föll. Raden för Arena
  säger "sidan når bara sina egna rum och får text från tangentbordet här, och sparar inget".
  Laddningen tog 850 ms av 10 s. Arena gjorde bara anrop under `/_vy/room/arena/` (`list`, `join`,
  `sync`).

**Inte prövat.** Samma som ovan. Jag har inte kört om hela arbetsytan eller grindarna för moduler,
konformans och prestanda.

### CI-steget för avbilden

Granskat: `8823436` på grenen `webb-arena-gast` (PR 102), som ändrar steget "The image serves the
web view" i `.github/workflows/ci.yml`.

**Ändringen är rätt.** I CI publiceras Arena för `http://localhost:8099`, och behållaren startas med
`VY_HOST_NAME=localhost:8099`. `fit_here` räknar då Arena som sajtens egen, och `/webb/arena` ger
visningens sida. Det gamla villkoret, texten "Den här sidan behöver VyberWeb", kan alltså inte längre
hålla. Det nya kräver visningens skript, med samma mönster som för Hopp, och fäller steget om texten
står kvar.

Jag kunde inte köra Docker här, eftersom ingen daemon fanns. I stället körde jag stegets kommandon
mot `vy-serve` från grenen, med samma inställningar som behållaren: Arena publicerad för
`http://localhost:8099`, `VY_HOST_NAME=localhost:8099` och port 8099. Kärnan var en ersättare,
eftersom bara HTML prövas här. Utfall:

- det nya villkoret håller;
- det gamla fäller steget, som CI:s körning gjorde;
- serverns logg räknar upp `arena, hopp` bland sidorna som webbvisningen kör.

Nås samma server som `127.0.0.1:8099`, får Arena också visningens sida. Där körs den utan `net`
(SPEC-7.2.3).

**En sida som behöver VyberWeb finns kvar i avbilden.** Listan i uppdraget är den som serverns
logg ger, och den räknar bara upp sidor som webbvisningen kör. Dockerfilen publicerar med
`VY_SITE_AHEAD="arena brev"`. Därför lägger `publish_site.sh --list` också till `brev` och `chat`.
Mot samma server ger `/webb/brev` och `/webb/chat` texten och inget `<script`:

- `/webb/brev`: "den skickar brev, och nycklarna finns bara i VyberWeb";
- `/webb/chat`: "den hämtar från en annan sajt på nätet än den här".

**Förslag, inte blockerande.** Pröva `/webb/brev` i steget i stället för det som togs bort: texten,
och inget `<script`. Brev stannar utanför webbläsaren vad som än händer (`docs/webb/W4.md`), så
villkoret kommer att hålla, medan `chat` bara behöver VyberWeb så länge dess `net` pekar på en annan
sajt. Då stämmer också stegets kommentar igen: den säger fortfarande "a page that needs VyberWeb
with no script".

**Rekommendation.** Merge. Ta `/webb/brev` med i steget när det passar.

### Provet som hängde i CI

Granskat: `9c046ae` (`git diff 3778567 9c046ae`), städningen i `served.mjs` och `close()` i
`common.mjs`.

**Städningen är riktig, men förklaringen i kommentarerna stämmer inte.**

- **`vy-serve` slutar på SIGTERM också medan en spelare synkar.** Jag startade den som `startServe`
  gör, med Arenas rumsmodul. En klient gick med i ett rum och gjorde `sync` var 30:e ms (22 anrop).
  Efter SIGTERM tog det 5 ms innan processen slutade. Processen fångar inte SIGTERM och varken
  ignorerar eller blockerar den (`/proc/<pid>/status`). Den ignorerar bara SIGPIPE och fångar
  wasmtimes signaler för fällor. Det finns alltså inget fel i servern som städningen döljer.
- **Det som hängde var nästa navigering.** CI kör `browser.mjs --runs 3`, inte `--served`. Där gör
  `browser.mjs` `Page.navigate` i samma flik direkt efter den serverade delen. Arena hade då musen
  låst, så visningen frågade innan sidan lämnades (`beforeunload`, SPEC-7.2.4). Frågan stoppade
  navigeringen, och `send` har ingen tidsgräns. Därför gick `--served` igenom lokalt medan CI
  hängde.
- **Rättningen tar bort den orsaken.** Den släpper låset, svarar på frågan och går till
  `about:blank`, och det är ett riktigt sätt att lämna en låst sida. Frågan är visningens avsikt
  och inget fel. `close()` väntade dessutom för evigt på en process som redan hade dödats av en
  signal, och den nya kontrollen av `signalCode` är en verklig rättning. SIGKILL efter 5 s skadar
  inte.

**Förslag, inte blockerande.**

- Rätta de två kommentarerna: det är frågan innan sidan lämnas som håller provet, inte rummet som
  håller servern.
- Ge `send` i `browser.mjs` en tidsgräns, eller steget i CI en `timeout-minutes`. Då faller nästa
  hängning på minuter i stället för 50.

**Vid sidan av, inte den här PR:en.** I avbilden är `vy-serve` process 1 (`ENTRYPOINT`, utan
`--init`) och har ingen hanterare för SIGTERM. Därför ignoreras SIGTERM, med eller utan rum. En
omstart på Railway väntar då ut sin frist innan SIGKILL. CI påverkas inte, eftersom steget stoppar
med `docker rm -f`.

**Inte prövat.** Jag körde inte `browser.mjs --runs 3` före och efter rättningen. Orsaken ovan har
jag läst ut ur koden, inte sett hända.

**Rekommendation.** Merge.
