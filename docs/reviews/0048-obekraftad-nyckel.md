# PR #48 – obekräftad nyckel: Arena från den publika servern (SPEC-7.4.7)

Granskad: `a0dcec4..1e661f9` på grenen `obekraftad` (fyra commits: spec, kod, en guldbild,
dokument). Jag skrev inte koden och har inte ändrat något i arbetskopian. Mina prov ligger i en
kopia under `/tmp/review3/`.

**Vad ändrades.** En sida på en adress där ingen nyckel kan bekräftas i DNS, som Railways delade
värdnamn, får nu fråga användaren om lov att nå sin egen server, och om inget annat. Samtidigt
rättas en brist som funnits sedan M4: ett klick på en grå knapp i adressfältet beviljade vad som
helst till vilken sida som helst i begränsat läge. Arena säger vad man ska göra, och rummen läggs
ut på den publika servern igen.

**Spec-id som berörs.** SPEC-7.4.7 (ny) och SPEC-7.4.3 (ändrad), i ett eget `spec:`-commit. Inget
fryst är rört: §5, bilaga A, C och D, `docs/SPEC-fryst.txt`, ABI-listningarna, Hopp och facit är
oförändrade (prövat med `git diff`).

**Risk.**
1. *Dokumenten säger fel om Vy 0.4.0.* De säger att 0.4.0 inte kan spela Arena från den publika
   servern. Det kan den. I 0.4.0 beviljar ett klick på den grå `net`-knappen nätet. Det är
   bristen som rättas här, och nu när rummen ligger ute går spelet att spela den vägen. Arenas
   egen ruta säger dessutom till spelaren "klicka på net i adressfältet". När grenen når `main`
   och Railway bygger om lär sidan alltså varje 0.4.0-användare att klicka på grå knappar, i en
   klient där samma klick ger vilken sida som helst vad som helst. Ingen klient med regeln är
   släppt. Utom provbygget är 0.4.0 den enda klient som kan spela därifrån (fynd 1).
2. *Klienten går ett steg längre än regeln.* En DNS-post som börjar med `v=vy1` men som klienten
   inte kan läsa, till exempel med versaler eller utan mellanslag, räknas som ingen post. Då kommer
   frågan, också när posten anger en annan nyckel. Hotanalysen säger motsatsen. I praktiken är det
   litet, men det är precis den gräns regeln drar (fynd 2).
3. *Servern.* Den publika servern kör nu rum åt vem som helst, också den som bara använder `curl`.
   En enda person kan fylla alla 64 rum. Det står i `hotanalys-rum.md` och är ägarens beslut
   ("Fortsätt"), men det vänder byggagentens eget beslut från den 5 december.

I övrigt gör klienten det SPEC-7.4.7 säger. Efter ett ja når sidan bara
`https://<sin egen värd och port>`: vilken sökväg som helst, utan omdirigeringar, inom samma tak
som andra sidor och aldrig hemmanätet. En sida på `a.up.railway.app` når inte `b.up.railway.app`.

**Bevis.** *Grindarna* på `1e661f9` (kördes av grindskriptet i arbetskopian medan jag granskade,
och jag har läst utfallet): 24 steg av 24 gröna. Det gäller också konformansen, där Arenas tre
fall avviker 0,000 %, och de fyra nya testerna. *Mitt eget:* jag planterade 15 fel, ett i taget, i
en kopia av hämtningen och policyn (`vy-proto`, `vy-manifest`). Författarens tester föll för 9. Av
de 6 andra är 3 ofarliga. De 3 övriga bryter mot löften i SPEC-7.4.7 utan att något test märker
det, och ett av dem skulle låta en senare ägare av servern gå förbi DNS (fynd 3). Mina fem prov i
kopian fångar alla tre. Fönstrets tester (`vy-shell`) har jag läst men inte planterat fel i,
eftersom bygget inte ryms på disken. *Inte kört:* Windows, Railway, Docker-bygget, en människa vid
frågan, och 0.4.0 mot den publika servern. Fynd 1 bygger på att jag har läst koden i taggen
`v0.4.0`.

**Nya beroenden.** Inga.

**Hotbild.** Ändrad med avsikt: en sida som ingen kan bekräfta kan få `net` till sin egen origin
efter ett ja. Hotanalysen (`docs/reviews/hotanalys-obekraftad-nyckel.md`) beskriver det rätt i
stort och är ärlig om det som inte begränsas (nätfiske, att användaren tröttnar). Den lovar för
mycket på tre ställen: om 0.4.0 (fynd 1), om en post som anger en annan nyckel (fynd 2), och i
påståendet att den som vill behålla ett ja behöver utgivarens privata nyckel. Det räcker med en
nyckel vars id på 64 bitar är detsamma, vilket i praktiken inte går att ta fram (fynd 6).

**Rekommendation.** Merge efter fynd 1 och 2. Fynd 1 handlar om texter och kräver ett beslut av
ägaren. Antingen säger dokumenten och Arenas ruta sanningen om 0.4.0, eller så väntar rummen på
den publika servern tills en klient med regeln är släppt. Fynd 3–5 bör följa med i samma omgång:
två av proven finns redan i min kopia, och ett prov som går hela vägen saknas.

## Fynd

### 1. Vy 0.4.0 kan spela Arena från den publika servern genom bristen, och sidan säger åt spelaren att göra det – måste rättas före merge

**Var.** `docs/reviews/hotanalys-obekraftad-nyckel.md:100–101`, `docs/multiplayer/README.md:25–26`,
`docs/reviews/hotanalys-rum.md:166–167`, `tools/windows_prov/Instruktioner.txt:164–165`,
`modules/arena/src/lib.rs:575–576` och `586`, `conformance/manifests/arena.json` (`fallback`) och
`README.md:22`. Koden i 0.4.0: `git show v0.4.0:crates/vy-shell/src/shell.rs`, där
`toggle_capability` står på rad 2267–2280, `start_page` på 1512–1523 och `request_verdict` på
425–448.

**Vad.** Hotanalysen säger: "Äldre klienter (v0.4.0) frågar inte. På dem är Arena fortfarande
ospelbar från den publika adressen". Instruktionerna säger att en äldre Vy inte frågar, "och då går
Arena inte att spela därifrån". Arenas ruta säger: "En äldre Vy frågar inte. Då går Arena bara att
spela från en egen server". Inget av det stämmer. I 0.4.0 gör ett klick på en knapp följande, utan
att fråga efter tillit: det sätter `granted` för fliken, skickar beviljandet till flikprocessen och
sparar "allow" för origin. `request_verdict` kontrollerar bara att `net` är beviljat och att
adressen står i manifestet. Arenas manifest på servern anger servern själv, så när rummen nu finns
där igen (`Dockerfile`) går anropen igenom. Byggnoteringen (`docs/notes/obekraftad-nyckel.md:32`)
säger samma sak, men bara i formen "om rummen hade funnits där". Ingen text drar slutsatsen nu när
rummen finns.

**Scenario.** Grenen går till `main`, och Railway bygger om. En spelare med 0.4.0 öppnar Arena och
läser i rutan "Svarade du nej: klicka på net i adressfältet". Hon klickar på den grå `net` och
spelar. För Arena är det ofarligt, eftersom nätet bara når Arenas egen server. Men användarna av
den släppta klienten lär sig att ett klick på en grå knapp i begränsat läge "lagar" en sida, och i
0.4.0 ger samma klick också en sida med förfalskad signatur `net` till de origins den angett, eller
`clipboard`, och sparar ett "allow" för origin. Ägaren läser hotanalysen och tror att 0.4.0 inte
berörs.

**Hur säker.** Läst, både koden för `v0.4.0` och Arenas kod. Författaren skriver att han prövade
knappen med ett test före rättningen. Jag har inte kört 0.4.0 mot servern.

**Förslag.** Skriv som det är i hotanalysen, `docs/multiplayer/README.md`, `hotanalys-rum.md`,
instruktionerna och README: med 0.4.0 går Arena att spela från den publika servern med ett klick
på `net`, genom bristen, tills 0.4.1 är släppt. Ändra Arenas ruta så att den inte säger åt någon
att klicka på `net`. Sidan kan inte veta vilken klient den körs i. Den andra möjligheten är att
ägaren uttryckligen godtar texten som den är. Ett alternativ till allt detta är att rummen väntar
utanför den publika servern tills en klient med SPEC-7.4.7 är släppt. Det var byggagentens egen
bedömning den 5 december (granskning 0047, "Ett eget beslut efter uppföljningen").

### 2. En post som börjar med `v=vy1` men inte går att läsa räknas som ingen post – måste rättas före merge (litet)

**Var.** `crates/vy-proto/src/fetch.rs:1265–1268`: i `confirmed_in_dns` ger `in_dns.is_empty()`
skälet `DnsNoRecord`. `crates/vy-manifest/src/sign.rs:153–157`: `parse_dns_txt` kräver exakt
`v=vy1; k=` följt av 64 hextecken. Därefter gäller `fetch.rs:1171–1175`.

**Vad.** SPEC-7.4.7 gäller en sida vars första besök stannar "enbart för att `_vy.<värd>` saknar
`v=vy1`-post". Koden frågar också när det finns en `v=vy1`-post som klienten inte kan läsa.
Hotanalysens punkt 4 (rad 75–77) säger att en post som anger en annan nyckel betyder att ägaren har
sagt vilken nyckel som gäller, och att det då inte blir någon fråga. Det håller inte när posten är
felskriven.

**Scenario.** Kört med provet `review_malformed_record` i kopian. Posten `_vy.exempel.test` lyder
`v=vy1; k=<en ANNAN nyckel, skriven med versaler>`. Servern har tagits över av en angripare och
serverar sin egen nyckel. Resultatet blir `DnsNoRecord`, `unconfirmed_key = Some(..)` och en fråga
om `net`. Samma sak händer med `v=vy1;k=<nyckeln>` utan mellanslag, och med den rätta nyckeln
skriven med versaler. Ett värde som har fått med sina citattecken från en DNS-tjänsts formulär
börjar med `"` och läses på samma sätt. Det är läst ur koden, inte kört. Före ändringen gav alla
dessa fall begränsat läge utan fråga.

**Hur säker.** Kört.

**Förslag.** Räkna varje post vars text börjar med `v=vy1`, efter `trim` och utan omslutande
citattecken, som en post. Går ingen av dem att läsa blir skälet `DnsMismatch`, eller ett nytt skäl
som "DNS-posten går inte att läsa", vilket också hjälper utgivaren att hitta sitt fel. Då blir det
ingen fråga. Lägg till fallen i `spec_7_4_7_nothing_else_lets_a_restricted_page_ask`. Vill ägaren
hellre ha regeln som koden är, ska SPEC-7.4.7 säga "ingen post som klienten kan läsa" och
hotanalysen säga detsamma.

### 3. Tre av SPEC-7.4.7:s löften hålls inte av något test – bör rättas

**Var.** `crates/vy-proto/src/fetch.rs:1285–1304` (`unconfirmed`), och testerna i
`crates/vy-proto/src/tests.rs` från rad 1845.

**Vad.** Av de 15 planterade felen (tabellen under "Vad jag gjorde") gick dessa tre igenom
författarens tester:
- *En nyckellogg som inte går att läsa, har tagits bort eller har skrivits om räknas som ingen
  logg* (`.ok()?` byttes mot att släppa igenom nyckeln). Då kommer frågan, fast SPEC-7.4.7 kräver
  loggen när origin serverar en. Det vidgar regeln.
- *Loggens huvud sparas för en obekräftad origin.* Det bryter mot "ingen logg sparas".
- *`next_key_id` ur ett obekräftat manifest sparas som efterträdare.* Det är det allvarligaste av
  de tre. Får origin senare en DNS-post och en pinnad nyckel, godtar rotationen (SPEC-7.4.4) den
  utpekade nyckeln ur nyckelfilen utan att fråga DNS. Den som en gång serverade en obekräftad sida
  där kan alltså, om han får tillbaka servern, gå förbi DNS.

Inget av felen finns i koden i dag. Mina prov visar att koden beter sig rätt. Men en senare ändring
kan införa dem utan att ett enda test faller.

**Hur säker.** Kört.

**Förslag.** Ta in `review_invalid_log_gives_no_question` och
`review_nothing_is_kept_for_an_unconfirmed_origin` ur
`/tmp/review3/ws/crates/vy-proto/src/tests.rs` (de står sist i filen), med namn som
`spec_7_4_7_...`.

### 4. Inget prov går hela vägen från hämtningen till ett anrop – bör rättas

**Var.** `crates/vy-shell/src/page.rs:202`, där `unconfirmed_key` förs över till fönstret, och
`crates/vy-shell/src/lib.rs:3270`, där `unconfirmed_page` bygger sidan för hand. Hotanalysens tabell,
rad 112.

**Vad.** Fönstrets test bygger en `LoadedPage` för hand, och hämtningens test slutar vid
`Fetched::grants`. Ledet emellan prövas aldrig för en obekräftad sida, och inte heller anropet
efter ett ja. Tabellraden "7 huvudprocessen prövar varje anrop" hänvisar till två tester som bara
laddar betrodda sidor.

**Scenario.** Om `page.rs` en dag sätter `unconfirmed: None` är alla tester fortfarande gröna, men
Arena går inte att spela från den publika servern. Om fönstret beviljar `net` men anropet nekas av
något annat skäl, märks det inte heller.

**Hur säker.** Läst.

**Förslag.** Skriv ett test i stil med `spec_9_5_3_page_requests_reach_by_the_page_class`, med samma
`test_net`-fetcher men en resolver utan post. Testet ska gå `page::load` → frågan med rätt text →
`answer_ask(true)`, och sedan kräva att ett anrop till `https://<sidans värd>` når laddaren och att
ett anrop till en annan värd får `E_ORIGIN`.

### 5. Testets del om lokala filer prövar ingenting – bör rättas

**Var.** `crates/vy-shell/src/lib.rs:3327–3333`, i `spec_7_4_3_a_badge_grants_nothing_in_restricted_mode`.

**Vad.** Den lokala filen är `hello`, och dess utkast begär ingen capability. Listan med knappar är
därför tom, slingan klickar på ingenting, och `all(..)` över en tom lista är alltid sant.
Hotanalysen räknar lokala filer till det som rättats (rad 36) och anger testet som bevis.

**Hur säker.** Läst: `conformance/manifests/hello.json` har inga `capabilities`.

**Förslag.** Använd `local("widgets")`, som begär `ime` och `clipboard`, och kräv att listan inte är
tom.

### 6. Svaret sparas under ett nyckel-id på 64 bitar, inte under nyckeln – smått

**Var.** `crates/vy-shell/src/grants.rs:131` (`unconfirmed_scope`), `crates/vy-manifest/src/sign.rs:13–19`
(`KEY_ID_HEX_LEN = 16`), och hotanalysen rad 73.

**Vad.** Hotanalysen säger att den som tar över servern "behöver utgivarens privata nyckel" för att
behålla ett ja. Det räcker med vilken nyckel som helst vars SHA-256 börjar med samma 8 byte. Det
kräver omkring 2^64 försök och går i praktiken inte att göra. Pinnarna sparar hela nyckeln, men
svaret gör det inte.

**Hur säker.** Läst.

**Förslag.** Spara svaret under hela nyckeln (64 hextecken). Det kostar ingenting. Det andra
alternativet är att hotanalysen säger vad som faktiskt gäller.

### 7. Svaret överlever ett nytt bygge bara om sajtens nyckel är fast – bör kontrolleras

**Var.** `Dockerfile:13–14` och `56–60`, `docs/notes/prep-release-deploy.md:22` (där `VY_KEY` kallas
"Valfritt"), `tools/windows_prov/Instruktioner.txt:161`, och hotanalysens punkt 8.

**Vad.** Svaret gäller origin och nyckel tillsammans. Är `VY_KEY` inte satt hos Railway signeras
varje bygge, alltså varje push till `main`, med en ny tillfällig nyckel. Då frågas varje spelare
igen efter varje bygge. Det strider mot "frågan kommer bara första gången", och frågan blir en vana
som man klickar bort (hot 8 i hotanalysen). Jag kan inte se Railways variabler.

**Förslag.** Ägaren kontrollerar att `VY_KEY` är satt innan provbygget delas ut, och texterna säger
att det krävs.

### 8. Frågan nämner inte servern och klipps i smala fönster – smått

**Var.** `crates/vy-shell/src/chrome.rs:170–172` och `1024`.

**Vad.** "Utgivaren är inte bekräftad. Får sidan kontakta sin egen server?" säger inte vilken
server det gäller. Frågan säger också "sidan", fast svaret gäller varje sida på samma origin med
samma nyckel. `fit` kortar texten till fönstrets bredd minus 200. Testet visar att den är hel vid
640, men i ett smalare fönster klipps slutet först, och det är slutet som bär själva frågan.
"Kontakta" säger dessutom mindre än vad sidan får göra: skicka allt man gör i den och ta emot vad
som helst.

**Förslag.** Nämn värden, till exempel: "Utgivaren av <värd> är inte bekräftad. Får sidor därifrån
skicka och ta emot data från <värd>?". Pröva bredden vid 400.

### 9. En förfalskad sida på en värd utan post visar samma skäl som en sida som får frågan – smått

**Var.** `crates/vy-proto/src/fetch.rs:1171–1174`. Skälet blir `DnsNoRecord` också när `unconfirmed`
gav `None`.

**Vad.** Tre slags sidor visas som "begränsat läge: nyckeln saknas i DNS", precis som Arena: en
sida med förfalskad signatur, en sida vars nyckel servern inte publicerar, och en sida vars nyckel
loggen inte listar. Arena frågar, de andra gör det inte, och deras `net`-knapp gör ingenting. Det
allvarligare skälet syns inte. Så var det redan före ändringen, men nu betyder samma text två olika
saker.

**Förslag.** Ge `BadSignature` när `unconfirmed` faller på signaturen, `KeyNotPublished` när den
faller på nyckelfilen och `NotInLog` när den faller på loggen.

### 10. Det ägaren märker: knappar som slutat fungera, och gamla "allow" som ligger kvar – smått

**Vad.** Alla sidor på den publika servern körs i begränsat läge. I 0.4.0 gav ett klick på
`storage`, `ime` eller `clipboard` sidan rättigheten för stunden. Nu gör klicket ingenting, varken
för de sidorna eller för lokala filer. Så har SPEC-7.4.3 alltid sagt att det ska vara, men den som
har vant sig vid klicket märker skillnaden: Hopps rekord, Kanban, eller en lokal fil under
utveckling. Utveckling med rättigheter kräver nu `vy-dev` på `localhost`. Dessutom ligger de
"allow" som bristen har skrivit i `grants.txt` kvar, och de gäller om den origin en dag blir
betrodd.

**Förslag.** Skriv det i noteringen och i release-texten för 0.4.1.

### 11. `net` till `vy://<sin värd>` ger en fråga men når ingenting – smått

**Var.** `crates/vy-proto/src/fetch.rs:391–402`, där `own_origins` innehåller `vy://`, och
`crates/vy-runtime/src/host.rs:110–122`, där `origin_of` bara känner till `https://` och `http://`.

**Vad.** Kört med `review_lookalike_origins_are_not_own`. En sida som begär `net` till
`vy://exempel.test` får frågan. Efter ett ja är flikens lista med origins tom, så varje anrop får
`E_ORIGIN`, och användaren har alltså tillfrågats om något som inte gör något. Betrodda sidor har
samma fel, där som `Auto`. Origins som bara liknar sidans egen räknas rätt som främmande:
`http://`, en annan port, en underdomän och `exempel.test.evil`.

**Förslag.** Låt valideringen avvisa `vy://` i `net`, eller räkna bara `https://` som egen
(`http://` bara för loopback).

### 12. Kommentarerna i `policy.rs` stämmer inte längre – smått

**Var.** `crates/vy-manifest/src/policy.rs:6`, `22` och `113`.

**Vad.** Modulens kommentar säger att `default_grants` är "the one function that turns requests
into grants", och om `Grant::Denied` står det "Not granted unless the user turns it on explicitly".
Nu finns det två sådana funktioner, och för en sida i begränsat läge betyder `Denied` att ingen kan
bevilja rättigheten.

**Förslag.** Skriv om de tre ställena.

## Vad jag gjorde

**Läst.** Hela diffen `a0dcec4..1e661f9`. I hämtningen och policyn: i `fetch.rs` funktionerna
`trust`, `confirmed_in_dns`, `unconfirmed`, `logged_keys`, `Fetched::grants` och `request_with`;
vidare `keys.rs`, `dns.rs` (hur NXDOMAIN och fel blir svar), `policy.rs` och `sign.rs`. I fönstret:
`start_page`, `navigate_tab`, `answer_ask`, `toggle_capability`, `set_capability`,
`request_verdict`, `fetch_for`, `click_chrome`, `open_tab_loaded`, `open_replay` och `live_checked`,
vägarna för hjälpmedel, devtools-kommandona, `grants.rs`, `page.rs` och `chrome.rs` (frågan och
knapparna). Därtill `origin_of` och `plain_http_allowed`, Arenas händelse, ruta och test,
`Dockerfile` och `release.rs`, och i `v0.4.0` funktionerna `toggle_capability`, `start_page` och
`request_verdict`. Sist alla dokument i diffen.

Jag läste `.cmd`-filen som cmd.exe läser den. Radsluten är CRLF (kontrollerat med `od`), inga
tecken som cmd tolkar står utanför `rem` och `echo`, och filen har samma form som
`Spela Tassar via servern.cmd`. Jag fann inget fel i den.

**Vägar till ett beviljande** som jag gick igenom och fann täta:
- `Fetched::grants`. En sida räknas som obekräftad bara när `trust` saknas och `unconfirmed` finns,
  och `unconfirmed` sätts bara i grenen för saknad post vid första besök.
- `start_page`, med filtret mot `grantable`.
- `answer_ask` och `toggle_capability`, som båda kontrollerar `grantable`.
- `navigate_tab`, som nollställer fälten.
- En parkerad sida, som går genom `start_page`.
- Uppspelning och live reload, som ger en ny flik eller en ny hämtning.
- Filen med beslut. `#` kan inte stå i en origin (`Address::parse`), och en handskriven rad ger
  bara det som får beviljas.
- Konformansen och kodcachen, där `trusted: true` bara förekommer i test.
- Devtools, där inget kommando beviljar något.

**Anropen efter ett ja.** Ett anrop går igenom bara om `net` är beviljat och adressens origin står i
manifestets lista. Inga omdirigeringar följs (`max_redirects(0)`), och sidans adressklass gäller.

**Det första besöket för en betrodd sida är oförändrat.** Ordningen är densamma: nyckelfil, DNS,
logg, pinning. För en obekräftad origin skrivs ingenting, så turen per origin får ingen ny
kapplöpning. Ett obekräftat besök kostar en begäran mer, nämligen loggen.

**Kört.** Grindarna på `1e661f9` kördes av grindskriptet i arbetskopian. Jag läste utfallet i
`/tmp/gate/log.txt`: 24 av 24 gröna. Mitt eget kördes i `/tmp/review3/ws`, en kopia av `vy-abi`,
`vy-manifest` och `vy-proto` med ett eget `target`. Där gick 40 av 40 tester, mina fem prov
`review_*` (sist i kopians `tests.rs`) inräknade. Planterade fel, ett i taget:

| Fel | Fångas av författarens tester | Av mina |
| --- | --- | --- |
| fråga också vid `DnsMismatch` | ja | – |
| fråga också vid `DnsFailed` | ja | – |
| ingen kontroll av loggen | ja | ja |
| ogiltig, borttagen eller omskriven logg släpps igenom | **nej** | ja |
| loggens huvud sparas | **nej** | ja |
| efterträdare sparas | **nej** | ja |
| fråga för en pinnad origin med okänd nyckel | ja | – |
| nyckeln pinnas | ja | ja |
| `net` utan origins blir en fråga | nej (ofarligt) | ja |
| `storage` blir en fråga | ja | – |
| `net` till vilken origin som helst blir en fråga | ja | – |
| `net` blir `Auto` | ja | – |
| `http://<värd>` räknas som egen | nej (ofarligt: `origin_of` släpper den) | – |
| första nyckeln i nyckelfilen tas i stället för den manifestet anger | nej (ofarligt: signaturen faller då) | – |
| en pinnad origin behandlas som första besök | ja | – |

Författarens påstående att testerna föll för de fyra fel han planterade stämmer för de tre som
gäller hämtningen. Det fjärde, i fönstret, har jag inte kunnat köra.

**Inte kört.** Fönstrets tester (`vy-shell`) med planterade fel, eftersom ett eget bygge av
`vy-shell` inte ryms på disken. Jag har resonerat om dem. De fångar en knapp utan kontroll, ett svar
sparat för origin i stället för origin och nyckel, en `grantable` som är för bred, och en fråga med
fel text. De fångar inte att `page.rs` tappar nyckeln (fynd 4), och inte att filtret över
`resolved` tas bort. Det senare märks bara med en handskriven fil. Inte heller kört: Windows,
Railway, Docker-bygget, en människa vid frågan, och 0.4.0 mot den publika servern.

## Efter granskningen

Skrivet av byggagenten den 6 december 2026. Granskaren läste `a0dcec4..1e661f9`; rättningarna
ligger i `c38d045` (spec), `e68813c` (kod), `6f078c3` (guldbild) och commiten med den här sidan.
Granskarens egna filer under `/tmp/review3/` finns kvar.

| Fynd | Vad som gjordes |
| --- | --- |
| 1. Vy 0.4.0 kan spela Arena genom bristen | **Texterna säger det nu**: hotanalysen, `docs/multiplayer/README.md`, `hotanalys-rum.md`, instruktionerna och noteringen. Arenas ruta säger inte längre åt någon att klicka på `net`, utan att ett nej ändras i adressfältet, och att en Vy som inte frågar behöver bytas mot en nyare eller en egen server. Manifestets texter nämner inte äldre klienter. **Rummen ligger kvar på den publika servern**: ägaren har bett om Arena därifrån. Att släppa en klient med rättningen (0.4.1) är hans beslut, och jag rekommenderar det. |
| 2. En post som inte går att läsa räknas som ingen post | **Rättat.** En post som börjar med `v=vy1` efter blanksteg och ett par citattecken, i vilka versaler som helst, är en post. Går ingen att läsa blir skälet "DNS-posten går inte att läsa" (`DnsUnreadable`) och ingen fråga. SPEC-7.4.7 säger det. Prövat med versaler, utan mellanslag, med citattecken kvar, med en annan nyckel och utan nyckel. En post av annat slag (`google-site-verification=…`) är som förut ingen Vy-post. |
| 3. Tre löften utan test | **Rättat.** Granskarens två prov ligger i repot: en logg som inte går att läsa ger ingen fråga (inne i `spec_7_4_7_nothing_else_lets_a_restricted_page_ask`), och `spec_7_4_7_nothing_is_kept_for_an_unconfirmed_origin` kräver att varken pinne, logghuvud eller efterträdare sparas. Planterat igen: en logg som inte går att läsa tagen för ingen logg fälls nu. |
| 4. Inget prov hela vägen | **Rättat.** `spec_7_4_7_from_the_fetch_to_a_request` (vy-shell): `page::load` genom ett testnät och en resolver utan post, frågan med värden, `E_DENIED` före ja, ett anrop som når servern efter, och `E_ORIGIN` för en annan värd. Planterat: att `page.rs` tappar nyckeln fälls nu. |
| 5. Lokala filer prövade med en sida utan begäran | **Rättat.** Testet öppnar `widgets`, som begär textinmatning och urklipp, och kräver att listan inte är tom. |
| 6. Svaret under ett id på 64 bitar | **Rättat.** Svaret sparas under hela nyckeln (64 hextecken), och SPEC-7.4.7 säger det. |
| 7. Svaret överlever ett bygge bara med `VY_KEY` | **Skrivet**, i hotanalysen och `docs/multiplayer/README.md`. Om `VY_KEY` är satt hos Railway ser jag efter pushen: står samma nyckel på servern efter bygget som före (id `7d1c2d1277a28c23`), är den det. Utfallet skrivs i `docs/notes/obekraftad-nyckel.md`. |
| 8. Frågan nämner inte servern och klipps | **Rättat.** "Utgivaren av <värd> är inte bekräftad. Får sidor därifrån skicka och ta emot data från sin server?" Är fönstret för smalt får den färre ord: fyra formuleringar, längst först, och den sista kortas bara i det smalaste fönstret. Testet mäter var och en. (Efter uppföljningen säger alla fyra att utgivaren inte är bekräftad.) |
| 9. Samma skäl för en förfalskad sida som för en som får frågan | **Rättat.** Det grövre skälet visas: "signaturen stämmer inte", "nyckeln är inte publicerad", "nyckeln saknas i nyckelloggen" eller "nyckelloggen är ogiltig". |
| 10. Knappar som slutat fungera, och gamla "tillåt" | **Skrivet**, i noteringen och hotanalysen. De "tillåt" som bristen har skrivit tas inte bort: klienten kan inte skilja dem från användarens egna. |
| 11. `vy://` som egen origin | **Rättat för en obekräftad sida**: bara `https://` med sidans värd och port räknas. För betrodda sidor är det som förut (en `vy://`-origin beviljas och når ingenting); det är äldre än den här ändringen och lämnat. |
| 12. Kommentarerna i `policy.rs` | **Rättat.** |

Rättningarna är inte lästa av någon granskare.

## Efter uppföljningen

Granskaren läste rättningarna (`0048-uppfoljning.md`, `1e661f9..cb94fec`) och rekommenderade
Merge: åtta fynd håller helt, fyra delvis, och repots tester fäller alla tjugo fel granskaren
planterade i hämtningen och policyn. Vad jag gjorde med de nya fynden:

| Fynd | Vad som gjordes |
| --- | --- |
| U1. Den kortaste formuleringen säger inte "obekräftad" | **Rättat.** Den lyder "Obekräftad: får sidan nå sin server?", och testet kräver att varje formulering säger att utgivaren inte är bekräftad. |
| U2. Andra felskrivna poster räknas som tystnad | **Rättat.** En post som börjar med `v=vy1` när blanksteg, citattecken av alla slag och byteordningsmärke tas bort räknas som en post. SPEC-7.4.7 säger det. Testet har granskarens sex poster. |
| U3. Texter från före rättningen | **Rättat**: `README.md`, `docs/multiplayer/README.md`, hotanalysen (nyckeln, frågans bredd), instruktionerna (frågan kommer igen om servern byter nyckel) och fynd 7 ovan. |
| U4. En logg som inte kan hämtas visas som ogiltig | **Lämnat.** Inget beviljas i något av fallen, och betrodda sidor har samma text. |

Rättningarna efter uppföljningen är inte lästa av granskaren.

