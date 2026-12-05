# Uppföljning av granskning 0047: de fyra commiterna efter `eb41125`

Granskat: `eb41125..92ae876` på grenen `multiplayer` (`f4252b1` kopian av `tiny_http`, `66c92cf`
rättningarna, `995e2a7` guldbilden, `92ae876` granskningssidorna). Jag skrev inte koden och är inte
den första granskaren. Jag har inte ändrat något i `/home/claude/vy` och inte rört GitHub. Allt jag
har skapat ligger under `/tmp/review2/`.

Hur säkert står vid varje fynd: **kört** (jag har sett det hända), **läst** (följer av koden),
**troligt** (jag har inte kunnat pröva det här).

## 1. I korthet

Femton av de arton fynden är rättade som "Efter granskningen" säger; 1, 6 och 8 håller bara
delvis. **Fynd 8 är inte stängt:** en rumsbegäran med huvudet `Connection: upgrade` läses
fortfarande av en arbetare, och nu utan gräns, så fyra sådana anslutningar tystar servern och en
enda som sänder utan slut fyller dess minne (U1, kört mot serverns egen binär; före rättningen
lästes högst 1 050 byte). En spelare som skickar för långa frågor räknas som närvarande utan att
rummets klocka går, så meningen "aldrig mer än tio sekunder efter" är fel och rummet faller sedan
på bränslet (U2, kört med Arenas riktiga modul). Kopian av HTTP-biblioteket har ett äldre fel som
rättningen inte rör: varje anslutning vars första rad säger `HTTP/2.0` lämnar en tråd och två
filhandtag kvar för alltid (U3, kört). Grindarna är gröna på `92ae876` (klart 20:20 UTC), men
granskningssidan lovar på två ställen besked "sist på sidan" som inte står där (U4). Windows,
Docker, Railway och de två arbetsflödena har jag inte kunnat köra; `Spela Arena.cmd` är läst rad
för rad som `cmd.exe` läser den, och jag fann inget fel i den.

**Rekommendation: Merge efter U1.** U2, U3 och U4 bör rättas strax efter. Provbygget för Windows
ska ha gått i arbetsflödet innan ägaren får det.

## 2. De arton fynden

| Fynd | Utfall | Varför |
| --- | --- | --- |
| 1. `vy-dev` bygger inte | håller delvis | Koden håller: fältet finns (`crates/vy-dev/src/serve.rs:436`), och grindarna på `92ae876` blev gröna. Meningen "grindarna är körda på den nya toppen (sist på sidan)" höll inte när den skrevs: körningen började 19:45:26, fem sekunder efter commiten, och blev klar 20:20:22. Sidan har inget sådant stycke. |
| 2. En för lång kropp stänger ett rum | håller | `give` svarar `None` när modulen inte har plats (`crates/vy-room/src/lib.rs:312`), och det blir `400` i `seat` och `sync` (rad 629, 780). Servern släpper fram 512 byte (rad 93). Testet med Arenas modul är grönt. En spelare kan ändå stänga det rum den själv sitter i på ett annat sätt: U2. |
| 3. Misslyckade anrop stängs aldrig | håller | `answered` läser varje anrop till slut eller avbryter det (`modules/arena/src/lib.rs:329–344`). Testernas nät behåller misslyckade anrop och kräver högst ett öppet efter varje bild (`tests.rs:166`). Gröna i min kopia. |
| 4. Provbygget för Windows | håller (läst, inte kört) | Läst som `cmd.exe`: första dubbelklicket startar servern och väntar på den, andra finner servern och tar logg nummer 2. Se "Vad jag tror händer på Windows" nedan. Arbetsflödets sista prov visar mindre än dess notis säger (U7). |
| 5. Tabellen utanför minnestaket | håller | `.table_elements(65 536)` (`crates/vy-room/src/lib.rs:235`), och fallet 0xF5 i `a_module_that_misbehaves_…` är grönt. |
| 6. Det dyraste anropet | håller delvis | Ett rum där alla har tystnat, eller som är för gammalt, släpps utan anrop (rad 540–547); testerna är gröna, och jag mätte om: 24 171 115 bränsle. Men "aldrig mer än tio sekunder efter" är inte sant: U2. |
| 7. Det som sägs en gång tappas | håller | `carried` och `unanswered` (`client.rs:233, 273`; `lib.rs:382`). Testerna gröna. Bieffekter: U5. |
| 8. Servern kan stoppas utifrån | håller delvis | a) En uppgiven petabyte avbryter inte längre: `Drop` är borta, och CI-jobbets två `curl`-rader gav 413 och 411 fyrtio gånger av fyrtio mot serverns binär. b) "Rättat för arbetarna" gäller inte `Connection: upgrade`, som dessutom för tillbaka minne utan tak: U1. |
| 9. 120 frågor i sekunden | håller | `LEAST_ASK_MS = 12` (`lib.rs:73, 312`). Testet ger 40–90 frågor i sekunden vid 4, 7 och 16 ms per bild. |
| 10. Varje fråga en rad i loggen | håller | `lib.rs:1051`. Sett i den riktiga serverns logg: besvarade frågor saknas, avvisade står där. |
| 11. Publiceringen | håller | Bygget skriver sin origin (`Dockerfile:58–60`), servern skriver den vid start och på statusraden (sett: `arena may reach: …`), CI-jobbet kräver den (`ci.yml:150, 161`), `release.rs` kör Dockerfilens egen rad. Jobbets `curl`-steg gav mot serverns binär precis det jobbet kräver. Docker är inte kört. |
| 12. Sidan säger aldrig att den går | håller (dold flik) | `part` och `parting` (`lib.rs:274`, `client.rs:251`). Värden nollar tangenterna när fliken döljs (SPEC-5.2.6), och klienten sänder en fliks anrop i ordning (`crates/vy-shell/src/page.rs:611`), så avskedet hörs efter frågan som är på väg. Smått: U5. `leave` används inte, som sidan säger. |
| 13. Arena på sajten | håller | Rutan ritas (`lib.rs:560, 609`), guldbilden visar den (jag har sett bilden), och sammanfattningen, reservtexten och README säger det. |
| 14. `join` när det fullaste rummet faller | håller | `lib.rs:696–701` och `seat_in_new` (rad 722). Testet grönt. Ett rum som faller så lämnar ingen rad i loggen (U8). |
| 15. Granskarens tester i repot | håller | Jämfört med `/tmp/review/rules/src/review.rs`: rubriken och fem radbrytningar från `rustfmt` skiljer, inget annat. Hela reglernas testfil tog 8,9 s här. Gröna också med de ändrade reglerna. |
| 16. Tal och ord | håller | Prövat: 24 miljoner (24 171 115 i testets utskrift), 0,57 miljoner (568 895), 537 byte, 811 rader ("drygt 800"), 655 byte. De inspelade svaren i `cases.toml` är fortfarande byte för byte vad `examples/moment.rs` skriver ut (kört). Nya ord som inte stämmer: U4. |
| 17. Smått | håller | `unseat` tar skott och märke (`rules/src/lib.rs:945–961`), `RemoveBot` (rad 1041–1050), `clean_name` (`wire.rs:45`), mocken, klockan (`client.rs:325`). Motorn och definitionen: `next_event` räknas ur läget varje gång och inget om skott sparas vid sidan av, så inget blir gammalt; de jämförande testerna och `review.rs` är gröna. En bot som står i en runda tas fortfarande bort när en spelare kommer in i ett fullt rum (rad 969); det är avsett, men meningen i tre dokument gäller bara N. |
| 18. `wasmtime` i servern | håller | Motiveringen står på sidan. `Hosted` bygger motorn först när en regelmodul läggs till (`rooms.rs:91–108`): `add` anropas bara när sajten öppnas, låsen tas ett i taget, och `*rooms = Some(new)` sätts först när modulen är godtagen, så inget blir halvbyggt. |

### Vad jag tror händer på Windows (fynd 4, inte kört)

- **Första dubbelklicket.** `curl.exe` mot statusraden misslyckas (ingen server; på Windows tar det
  upp till två sekunder). `call :starta` öppnar servern i ett minimerat fönster. Slingan `:vanta`
  frågar igen tills servern svarar, högst tjugo gånger. Proven `2>nul (>>"%LOG%" (call ))` lyckas
  för `vy-logg-arena.txt`, och klienten öppnas med loggen dit. Fördröjning: två till tre sekunder.
- **Andra dubbelklicket.** Servern svarar, så `:starta` hoppas över. Den första loggen hålls öppen
  för skrivning av det första fönstrets `cmd.exe`, så proven misslyckas tyst och nästa namn,
  `vy-logg-arena-2.txt`, tas.
- **Varför jag tror på det.** Etiketterna är ASCII, radsluten är CRLF i en ren utcheckning
  (`.gitattributes`), `%~dp0` gäller filen också inne i `call :starta`, `%TRY%`, `%N%` och
  `%ERRORLEVEL%` står på egna rader och läses när raden körs, och sökvägar står inom citattecken.
  `goto` efter `chcp 65001` i en fil med å, ä och ö finns redan i `Spela Hopp 3D.cmd`; `call
  :etikett` under samma förhållanden finns ingen annanstans i mappen.
- **I arbetsflödet** läser steget rätt: `taskkill` först, filen två gånger med `VY_PROV_ARGS`, en
  `cmd /c ping … 2>vy-logg-arena.txt` som håller den första loggen under andra körningen. Utan
  `curl.exe` (Windows före 1803) startas en server till vid andra dubbelklicket; den kan inte ta
  porten och stänger sig själv.

### Meningar i "Efter granskningen" som inte stämmer

1. Rad 1: "grindarna är körda på den nya toppen (sist på sidan)". Stycket finns inte. Grindarna
   gick efter commiten. De är gröna nu.
2. Rad 4: "Om det gick står sist på sidan." Det står inte där. Referensen `github/multiplayer`
   pekar på `92ae876`, så grenen är pushad; om arbetsflödena har gått vet jag inte.
3. Rad 4: arbetsflödet "kräver … två fönster i ett rum". Det kräver minst två besvarade
   begäranden sammanlagt, vilket ett fönster klarar ensamt (U7).
4. Rad 6: "Ett rum är därför aldrig mer än tio sekunder efter." Fel, se U2.
5. Rad 8: "Servern läser bara en kropp som redan är i minnet och avvisar varje annan oläst", och
   "b) Rättat för arbetarna". Fel för `Connection: upgrade`, se U1.
6. Inledningen: granskarens filer under `/tmp/review/` "finns inte kvar, utom testerna av
   reglerna". Kvar finns `rules/`, `mut/`, `tinyhttp/`, `tree/` och fem utskrifter. Borta är
   `host/`, alltså programmet och utskrifterna bakom fynd 2, 5, 6 och 9.
7. Rad 15: "orörda utom rubriken". Också fem radbrytningar från `rustfmt`. Ofarligt.
8. Rad 17: "en bot som står kvar i en runda tas inte bort". Sant för N; en spelare som kommer in i
   ett fullt rum tar fortfarande den sista bottens plats, i runda eller inte.

Sant, och prövat där det gick: `0.12.0` är bibliotekets senaste version (docs.rs visar den som
senaste), fem ändrade ställen i kopian, alla märkta `Vy`.

## 3. Nya fynd

### Måste rättas före merge

#### U1. En rumsbegäran med `Connection: upgrade` läses av en arbetare, utan gräns

- **Vad.** Kopian av `tiny_http` märker en begäran som "den sista på sin anslutning" när kroppen
  ligger kvar oläst, men inte i grenen för `Connection: upgrade`. Där får hanteraren hela
  anslutningen som läsare, och `last_on_connection()` svarar falskt. `serve_one` tar det som att
  kroppen redan är läst och anropar `read_to_end` på anslutningen själv. Läsningen slutar när den
  andra sidan stänger, och det finns inget tak.
- **Var.** `vendor/tiny_http/src/request.rs:208–210` (grenen sätter inte flaggan),
  `crates/vy-serve/src/lib.rs:1019–1029` (rad 1028: `read_to_end` utan `take`). Före rättningen
  stod där `.take(most)`, 1 050 byte.
- **Scenario 1, servern tystnar.** Fyra anslutningar skickar
  `POST /_vy/room/arena/sync HTTP/1.1`, `Host: x`, `Connection: upgrade`, en tom rad, och sedan
  ingenting. Serverns fyra arbetare står i läsningen. `GET /` och statusraden fick inget svar på
  fem sekunder; när de fyra stängdes svarade servern igen. Ingen biljett behövs. Sidan behöver
  inte ens ha rum: att läsa avgörs av metoden och av att adressen börjar med `/_vy/room/`
  (rad 1015–1016; det sista är läst, inte kört).
- **Scenario 2, minnet.** En sådan anslutning sänder 600 MiB. Serverns minne gick från 36 MB till
  684 MB; jag slutade där. Samma mängd uppgiven med `Content-Length` avvisades oläst med 413 och
  minnet stod still. Hur det slutar har jag inte kört: tar minnet slut avbryts processen, och
  rummen med den.
- **Hur säkert.** Kört, mot en kopia av `target/debug/vy-serve` ur grindarnas byggkatalog (med
  rättningarna i: den svarar 411 och 413 och visar "requests answered"), med Arena och dess
  regelmodul i sajten. Utskrifter: `serve/upgrade-hold.out`,
  `upgrade-memory.out`, `length-control.out`. Om Railways mellanserver släpper fram huvudet på en
  `POST` vet jag inte. Mot en server som nås direkt behövs ingenting mer.
- **Vad det motsäger.** `hotanalys-rum.md:79` ("En arbetare väntar därför aldrig på en kropp"),
  `vendor/tiny_http/VY.md:26–28` (regeln räknar upp tre slags kroppar och glömmer den fjärde),
  commit `66c92cf`, och rad 8 i "Efter granskningen". Testet
  `a_body_that_never_comes_holds_no_worker` har fyra slags huvuden, inte det här.
- **Förslag.** Sätt `last_on_connection = true` också i grenen för `Connection: upgrade`; då
  svarar `serve_one` 411, 413 eller 417 utan att läsa. Läs aldrig utan tak i `serve_one` (`take`
  tillbaka). Lägg `Connection: upgrade` i testet, och ett prov som sänder mer än taket. Rätta de
  tre texterna.

### Bör rättas

#### U2. En spelare håller sitt rums klocka still med för långa frågor, och rummet faller sedan

- **Vad.** `Rooms::sync` skriver `p.seen = now` innan modulen har fått frågan. En fråga som är
  längre än modulen tar emot (257–512 byte för Arena) avvisas med 400 utan att modulen anropas med
  klockan. Spelaren räknas alltså som närvarande, rummet sopas inte, och rummets tid står still.
  Nästa riktiga anrop ska räkna ikapp allt.
- **Var.** `crates/vy-room/src/lib.rs:775` och 780.
- **Scenario.** En spelare med nio bottar skickar en fråga på 300 byte var nionde sekund.

  | Så länge | Nästa vanliga fråga |
  | --- | --- |
  | 30 s | svar, 27,2 miljoner bränsle (dokumenten säger som mest 24) |
  | 60 s | svar, 54,8 miljoner |
  | 120 s, 180 s, 300 s | `500`, rummet stängt, "rooms that failed: 1" |

  257 och 512 byte ger samma sak. Kommer en främling och ber om vilket rum som helst efter tre
  minuter faller det stillastående rummet på hans begäran; han får ett nytt rum, och räknaren står
  på 1.
- **Vem det drabbar.** Bara rummet där avsändaren är den enda som frågar: andras frågor flyttar
  klockan. Ingen annan förlorar ett rum. Men räknaren som ska visa fel i en modul går upp av en
  spelares eget görande, varje sådant rum kostar ett helt bränsletak med rummens lås hållet, och tre
  påståenden är fel: "aldrig mer än tio sekunder efter" (`hotanalys-rum.md:57`, kommentaren vid
  `sweep`, "Efter granskningen" rad 6), "det dyraste riktiga anropet är därför tio sekunder"
  (rad 59), och testnamnet `nothing_a_player_sends_closes_an_arena_room`.
- **Hur säkert.** Kört: `room/harness.rs`, länkat mot det `vy-room` grindarna byggde, med
  `target/rooms/arena.wasm`. Utskrifter i `room/stall.out` och `stranger.out`.
- **Vid sidan av.** Utan det här knepet är ett rum som mest 10,25 sekunder efter, inte 10: `sweep`
  arbetar högst fyra gånger i sekunden. Det har ingen betydelse (`room/behind.out`).
- **Förslag.** Räkna en fråga som livstecken först när modulen har tagit emot den: flytta
  `p.seen = now` till grenen `Ok(Some(view))`. Ett test med Arenas modul: långa frågor i tre
  minuter, sedan en vanlig, ska ge `410` och `broken == 0`.

#### U3. Kopian av `tiny_http`: en första rad med `HTTP/2.0` lämnar en tråd och två filhandtag för alltid

- **Vad.** För en begäran vars första rad säger `HTTP/2.0` eller `HTTP/3.0` skriver biblioteket
  `505` genom en skrivare som väntar på begärans egen skrivare, som lever i samma tråd. Tråden
  väntar för alltid, också efter att klienten har stängt. Ingen begäran lämnas till servern.
- **Var.** `vendor/tiny_http/src/client.rs:229–239`. Felet är bibliotekets eget och fanns före
  rättningen: den orörda 0.12.0 gör likadant (`th/leak-upstream.out`). Rättningen har inte gjort
  det värre. Regeln om olästa kroppar berörs inte, eftersom den vägen aldrig läser vidare.
- **Scenario.** 300 anslutningar skickar `GET / HTTP/2.0` och stänger. Sju sekunder senare har
  `vy-serve` 306 trådar (10 före) och 605 öppna filer (5 före). Med ett tak på 256 öppna filer:
  efter 126 anslutningar avbryts bibliotekets mottagartråd
  (`vendor/tiny_http/src/util/refined_tcp_stream.rs:18`, `try_clone().unwrap()`). Processen lever
  kvar och vägrar varje anslutning tills någon startar om den.
- **Hur säkert.** Kört, mot serverns binär (`serve/version.out`, `version-nolimit.out`) och mot
  biblioteket för sig (`th/leak.out`, `deaf.out`).
- **Vem det rör.** En server som nås direkt från nätet. En mellanserver skriver sin egen första
  rad, så bakom Railway bör det inte nå fram; det har jag inte prövat. På ägarens Windows-dator
  lyssnar servern bara på den egna datorn.
- **Varför det står här.** Repot äger nu kopian. `VY.md` ("Vad som inte är rättat") och
  hotanalysen säger att en anslutning som tiger kostar en tråd "tills andra sidan stänger den".
  Här släpps tråden aldrig, och angriparen behöver inte hålla något öppet.
- **Förslag.** Svara 505 genom begäran själv och avsluta anslutningen (`return None`). Annars:
  skriv in det i `VY.md` och hotanalysen.

#### U4. Dokumenten säger mer än som är gjort

Utöver listan under tabellen ovan:

| Var | Står | Är |
| --- | --- | --- |
| "Efter granskningen", rad 1 och 4 | besked "sist på sidan" | finns inte; grindarna är gröna, arbetsflödena okända |
| `hotanalys-rum.md:57–61` | aldrig mer än tio sekunder efter; det dyraste anropet tio sekunder | U2 |
| `hotanalys-rum.md:79` | en arbetare väntar aldrig på en kropp | U1 |
| `hotanalys-rum.md:84–86` | en tyst anslutning kostar en tråd tills andra sidan stänger | U3 |
| `hotanalys-rum.md:99` | utan slump stannar servern | när den startar går den i stället upp utan rum och säger varför på statusraden (`rooms.rs:95`, läst); senare avbryts den, som texten säger |
| `vendor/tiny_http/VY.md:26` | tre slags kroppar lämnas åt hanteraren | fyra: `Connection: upgrade` också (U1) |
| `vendor/tiny_http/VY.md:43` | kostnaden är en ny anslutning | och ibland ett avbrott i stället för svaret (U6) |
| `docs/multiplayer/README.md:104–106` | 413, 411 och 417 "alla utan att läsas" | en kropp på 538–1 024 byte läses av biblioteket och får sedan 413 |

### Smått

#### U5. Sidan: följder av `carried` och `parting`

- **Ett klick görs bakom spelarens rygg.** `parting` nollar `pulled` (`client.rs:256`, med
  kommentaren att ett klick som rummet inte hört inte ska göras bakom spelarens rygg) men inte
  `carried`. Går frågan med klicket förlorad medan fliken döljs lägger `unanswered` tillbaka
  klicket, och figuren skjuter ett skott när fliken visas igen, utan att spelaren rör något.
  *Kört*: `review2_a_click_whose_question_is_lost_while_hiding`, ett skott.
- **Figuren ritas längre fram efter en dold flik.** `parting` lägger ett drag i `asked` med
  tiden då fliken doldes. Svaret som bekräftar det kommer först när fliken visas, och tiden emellan
  räknas som nätets fördröjning (högst 400 ms). *Kört*: `lead` gick från 32 till 124 ms efter tre
  sekunder dold. Det rättar sig efter några tangenttryck.
- **Ett `fetch_begin` som avvisas tappar det frågan bar.** `Client::ask` har redan flyttat klick
  och bottar till `carried` när `fetch_begin` svarar fel (`lib.rs:323`), och ingen anropar
  `unanswered`. *Läst.* Det händer knappast i dag.
- **Svar av en annan version.** Kan sidan inte läsa svaren (svarens version skiljer sig, vilket
  kan hända eftersom regelmodulen bara läses när servern startar) sägs allt "en gång" om i varje
  fråga. *Kört*: ett tryck på B gav
  39 frågor om en bot på två sekunder och ett fullt rum, och ett kort klick höll avtryckaren nere
  i 116 bilder av 120. Före rättningen av fynd 7 gav ett tryck en bot.
- Avskedet kommer fram efter frågan på väg bara för att klienten sänder en fliks anrop i ordning.
  Det står i README men inte i specen.

Förslag för de två första: låt `parting` nolla `carried.0`, och ta bort draget ur `asked` eller
ge det tiden 0.

#### U6. Kopian av biblioteket

- **Ett eget test i kopian faller.** `util::equal_reader::tests::test_not_enough`
  (`vendor/tiny_http/src/util/equal_reader.rs:96`) prövar just utläsningen som togs bort. Inget
  kör det, eftersom `vendor` står utanför arbetsytan. *Kört* i en kopia: 8 gröna, 1 rött.
  `VY.md` säger "inga tester"; testerna i källfilerna följde med. Ta bort testet eller vänd på det.
- **Ett avbrott i stället för svaret.** När servern svarar utan att läsa och stänger, kan en
  klient som ännu sänder få ett avbrott. *Kört* med `ureq` 3.5.1, klientens eget bibliotek, på
  Linux: 2 000 byte, 413 femtio gånger av femtio; 200 000 byte, 413 fyrtiofyra gånger och "Broken
  pipe" sex; 5 MB, "Broken pipe" tjugo av tjugo. För `vy-serve` gäller det bara begäranden som
  ändå avvisas. För `vy-dev` betyder det att ett uppdrag långt över 64 KB ger sidan ett nätfel i
  stället för svaret att det var för långt. Windows har jag inte prövat.
- **Jag fann inget som fungerade för `vy-dev` och nu är trasigt.** Kroppar på 5 000 och 60 000
  byte som hanteraren läser hela gav 200 med `Connection: close`, och nästa begäran gick på en ny
  anslutning (`th/ureq.out`). `ureq` sänder inte `Expect` av sig själv (läst i dess källa).
  `vy-dev` självt har jag inte kört; dess tester är gröna i grindarna.
- **Oförändrat från biblioteket, och beroende av mellanservern:** av två `Content-Length` tas den
  första, och `+5` tas som 5. En mellanserver ska avvisa båda. *Läst.*

#### U7. Arbetsflödets prov av `Spela Arena.cmd` visar mindre än notisen säger

`windows-prov.yml:197` kräver "requests answered" minst 2. Ett fönster som kommer in och frågar en
gång ger 2; notisen på rad 199 säger "two windows in a room". Provet av en enda server (rad 188)
ser inte heller om filen försökte starta en till, för en andra server kan inte ta porten och är
då borta innan den räknas. Att den andra loggen finns visar däremot att loggnamnen fungerar. *Läst.*
Förslag: kräv minst 4, eller fråga statusraden efter varje fönster.

#### U8. Tre små saker

- Ett rum som faller när någon ber om vilket rum som helst (`crates/vy-room/src/lib.rs:699`)
  räknas men skrivs inte i loggen; raden skrivs bara när felet går tillbaka till den som frågade
  (`rooms.rs:190`). Detsamma gäller ett rum som faller i `sweep`. *Läst.*
- `tools/publish_site.sh` skriver sidans paket (rad 211) innan det ser efter att regelmodulen är
  byggd. Skriptet stannar som det ska, men `arena.vyp` ligger då kvar i katalogen. *Läst.*
- `CLAUDE.md` fick en rad i strukturlistan (`vendor/tiny_http`). Den är riktig; ägaren bör veta
  att filen ändrades.

## 4. Vad jag gjorde

**Läst i sin helhet:** skillnaden mellan kopian och den orörda `tiny_http` 0.12.0 (fem filer
skiljer, `Cargo.toml` är lika) och kopians `request.rs`, `client.rs`, `sequential.rs`,
`refined_tcp_stream.rs`, `equal_reader.rs`, `task_pool.rs`, serverslingan i `lib.rs` och
`raw_print` i `response.rs`; `serve_one`, `rooms.rs` och ändringarna i `room_tests.rs` och
`main.rs`; hela `crates/vy-room/src/lib.rs` och ändringarna i dess tester; `modules/arena`:
`client.rs`, de delar av `lib.rs` som rör servern, ändringarna i `tests.rs`, hela
`rules/src/lib.rs`, `room/src/lib.rs`, `clean_name`; `Spela Arena.cmd` rad för rad och tre andra
`.cmd` i mappen att jämföra med; ändringarna i `windows-prov.yml`, `ci.yml`, `Dockerfile`,
`publish_site.sh`, `release.rs`, mocken; hotanalysen, `VY.md`, de två granskningssidorna och
ändringarna i README, noteringen och EXEMPEL. Hur klienten avgör nätet för en sida och i vilken
ordning den sänder anrop (`vy-runtime/src/host.rs`, `vy-shell/src/page.rs`, `shell.rs`,
`vy-proto`): bara läst, de är orörda.

**Kört, allt under `/tmp/review2/`:**

| Var | Vad | Visade |
| --- | --- | --- |
| `serve/probe.py` och `*.out`, `serve*.log` | grindarnas egen `vy-serve` (kopierad ur `target/debug` efter att grindarna var klara), en sajt med Arena, på 127.0.0.1 några sekunder åt gången | U1, U3, fynd 8, 10, 11 |
| `th/harness/src/main.rs`, `th/*.out` | kopian av biblioteket med `serve_one`s läsregel avskriven; den orörda 0.12.0 som jämförelse; kopians egna tester | U1, U3, U6 |
| `th/ureqh/src/main.rs`, `th/ureq.out` | `ureq` 3.5.1 mot kopian, kroppar från 500 byte till 5 MB | U6 |
| `room/harness.rs`, `room/*.out` | `vy-room` som grindarna byggde det, med `target/rooms/arena.wasm` | U2 |
| `tree/modules/arena/src/tests.rs`, sist i filen; `arena-review2.out` | tre egna tester av sidan i en kopia av modulen | U5 |
| samma kopia | modulens alla tester, och `examples/moment.rs` mot `conformance/cases.toml` | fynd 3, 15, 16, 17 |
| `/home/claude/vy`, efter `ALL DONE` | `cargo test -p vy-room --test arena -- --nocapture` | 24 171 115 och 568 895 bränsle |

De kopierade binärerna och byggkatalogerna har jag tagit bort för diskens skull; källorna och
utskrifterna ligger kvar. `room/harness.rs` länkas med `rustc` mot `target/debug/deps`. Jag
gjorde en sökning på nätet, om bibliotekets senaste version och inget om projektet.

**Grindarna** har jag inte kört själv. Jag har följt `/tmp/gate/log.txt`: körningen på `92ae876`
(`dirty: 0`) började 19:45:26 och slutade 20:20:22 med varje steg OK: format, spårning, moduler,
ABI-kontroll, alla paketens tester, modulernas tester, konformansen, clippy och GL. Mina prov mot
biblioteket för sig, mot `vy-room` och sidans tester i kopian gick 19:59–20:07, medan grindarnas
steg `test-vy-cli-conformance` och `test-vy-cli-rest` pågick; ett av dem tog tre gigabyte minne i
tre sekunder. Båda stegen blev OK. `room/harness.rs` länkades då genom att bara läsa ur `target/`.
Proven mot serverns binär och `cargo test` i arbetskopian gick efter `ALL DONE`. Arbetskopian var
ren före och efter (`git status`: inga rader).

**Orört, prövat med `git diff --stat`:** `SPEC.md`, `docs/SPEC-fryst.txt`, de två
ABI-listningarna, Hopp, Hopp 3D, facit, `vy-shell`, `vy-runtime`, `vy-proto`, `vy-abi`, `vy-dl`,
`vy-render`, `vy-manifest`, `vy-publish` och `conformance/cases.toml`. Commit-texterna är på
svenska och utan emoji.

**Inte kontrollerat:**

- **Windows.** `Spela Arena.cmd` och arbetsflödets steg är lästa, inte körda. Hur ett avbrott efter
  ett oläst svar ter sig för en klient på Windows vet jag inte.
- **Docker och Railway.** Bilden är inte byggd. Vad Railways mellanserver släpper fram
  (`Connection: upgrade`, en första rad med `HTTP/2.0`, kroppar utan uppgiven längd) och om
  `RAILWAY_PUBLIC_DOMAIN` finns vid bygget vet jag inte. Sänder mellanservern en kropp vidare utan
  uppgiven längd får varje rumsbegäran 411.
- **GitHub.** Jag har inte sett om jobben `server` och `windows-prov` har gått.
- **Att de två nya servertesterna faller med den gamla `Drop` tillbaka**, som `VY.md` säger. Jag
  har inte lagt tillbaka den.
- **`vy-dev` självt** mot en riktig klient. Jag körde klientens bibliotek mot kopian med
  `vy-dev`s läsregel, inte `vy-dev`.
- **Hur spelet känns**, och Mac.
