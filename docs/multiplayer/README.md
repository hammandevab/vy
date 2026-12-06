# Multiplayer: rum och en motor utan tick

**Status:** byggt som ett första steg, och inte normativt. Ingenting i ABI:t är ändrat: ABI 1.0
och 1.1 är frysta och orörda, och klienten v0.4.0 spelar Arena som den är. Rummen finns i
`crates/vy-room` och `vy-serve`, reglerna och sidan i `modules/arena`, hotanalysen i
`docs/reviews/hotanalys-rum.md` och byggagentens noteringar i `docs/notes/multiplayer.md`. Vad som
ska bli normativ text avgör ägaren när han har spelat (sist på sidan).

Ägaren bad den 5 december 2026 om multiplayer först: all beräkning på servern, en motor utan tick,
och ett arenaspel i 3D för 2–10 spelare på en server med flera rundor per match. Samma dag sa han
ja till att ABI 1.2 byggs ("Men bygg abi 1.2 också då!").

## Det viktigaste att veta först

**Från den publika Railway-adressen frågar Vy först.** En sida får rättigheter när klienten litar
på utgivarens nyckel, och vid första besöket ska nyckeln stå både på servern och i DNS
(SPEC-7.4.2, SPEC-7.4.5). Under `railway.app` går det inte att lägga en DNS-post, så en sida
därifrån körs i begränsat läge (SPEC-7.4.3). Ägaren valde den 6 december 2026 att behålla Railway
("Kör på railway som innan") och att regeln ändras: en sida som bara DNS håller utanför, och vars
nyckel servern själv publicerar, får fråga om `net` till sin egen server och inget annat
(SPEC-7.4.7, hotanalysen `docs/reviews/hotanalys-obekraftad-nyckel.md`). Användaren ser frågan
"Utgivaren av <värd> är inte bekräftad. Får sidor därifrån skicka och ta emot data från sin
server?" (kortare i ett smalt fönster), och svaret sparas för adressen och nyckeln.

Det kräver en klient med regeln, som ännu bara finns i provbygget. Vy 0.4.0 frågar inte. Där kan
Arena ändå spelas med ett klick på den grå knappen `net` i adressfältet, genom en brist som 0.4.0
har (samma klick ger där vilken sida som helst vilken rättighet som helst; rättat i klienten med
regeln, hotanalysen säger mer). Vägarna att spela är därför:

- **På den egna datorn.** `localhost` har inget DNS och är undantaget. Provbygget för Windows har
  Arena med en liten server (`Spela Arena.cmd`), och `docs/EXEMPEL.md` säger hur det körs ur
  repot.
- **Från den publika servern**, med en klient som har SPEC-7.4.7 (`Spela Arena via servern.cmd` i
  provbygget). Den som öppnar Arena därifrån samtidigt hamnar i samma rum. Svaret på frågan gäller
  sajtens nyckel, och den är densamma mellan byggen bara om `VY_KEY` är satt hos Railway.
- **En adress ägaren äger**, kopplad till Railway, med nyckeln i en TXT-post vid `_vy.<värd>`.
  Då litar varje klient på sidan utan fråga, också 0.4.0. Sajten ska då byggas för den
  adressen: sätt `VY_SITE_ORIGIN=https://<värd>` som byggvariabel hos Railway (annars signeras
  Arena för Railways eget värdnamn, och sidan når inte sin server från den nya adressen), och
  `VY_HOST_NAME=<värd>` för länkarna. `GET /_vy/room/arena` på servern visar vilken adress sidan
  är signerad att nå.

**Den publika servern har rum.** Bygget av serverns bild lägger regelmodulen bredvid sidan för
varje adress det får (`VY_SITE_ORIGIN`, annars `RAILWAY_PUBLIC_DOMAIN`), och lämnar den utanför
bara när ingen adress är given (`Dockerfile`). Mellan den 5 och 6 december lämnades den utanför
också under `up.railway.app`, eftersom ingen sida kunde nå den därifrån.

## Läget före

- En sidas modul körs hos spelaren, i flikens sandbox. Servern lämnade ut signerade paket och
  räknade ingenting.
- En sida når nätet bara genom `fetch_begin` (SPEC-5.2.7): en fråga och ett svar, och hela svaret
  buffras innan sidan får det. Det finns ingen kanal där servern skickar själv.
- Klienten v0.4.0 gör en fliks anrop ett i taget, i den ordning sidan ställde dem
  (`crates/vy-shell/src/page.rs`, `spawn_request_worker`). En fråga som servern håller kvar
  spärrar alltså nästa.
- Det finns ingen muslåsning och ingen relativ musrörelse: pekaren kommer som en plats i fönstret.
  Förstaperson med fri mus går inte.
- En sida får inte veta sin egen adress, och `net` gäller de origins manifestet räknar upp
  (SPEC-5.2.8).

## Vad som är byggt

1. **Rum.** `vy-serve` ger en sida rum när `<namn>.room.wasm` ligger bredvid `<namn>.vyp`.
   Servern håller rummen i minnet och lämnar ut dem under `/_vy/room/<namn>/`.
2. **Regelmodul.** Spelets regler är en egen WebAssembly-modul utan en enda import. Servern kör
   den instängd, med bränsle och minnestak. Servern har inget spel inbyggt: nästa spel är en ny
   regelmodul bredvid sitt paket, inte en ny server.
3. **Utan tick.** Servern anropar regelmodulen bara när en spelare frågar, och skickar med vad
   klockan är. Reglerna räknar då fram exakt vad som har hänt sedan sist. Ingen tråd, ingen
   timer: ett rum som ingen frågar om kostar ingenting.
4. **Fråga och svar.** Sidan skickar vad spelaren vill och får rummets läge i samma anrop, ett
   anrop i taget, så ofta svaren hinner komma och som mest ett per frame. Det är vad v0.4.0 kan.
   Läget beskriver rörelse, inte platser: "härifrån, så här fort, från den här tidpunkten". Sidan
   ritar mellan svaren utan att gissa.
5. **Sajtens origin i sidan.** `vy-publish build --origin` skriver sajtens origin i sidans modul
   och gör den till manifestets enda `net`-origin, som en klient som litar på sidan beviljar utan
   att fråga (SPEC-8.2.3).

## Regelmodulen

En regelmodul är WebAssembly core utan importer, med minnet exporterat som `memory` och de här
funktionerna, och inga andra. `now` är millisekunder sedan rummet öppnades, och varje anrop har
ett `now` som inte är mindre än det förra.

| Export | Betydelse |
| --- | --- |
| `room_abi() -> i32` | kontraktets version, 1 |
| `room_alloc(len: i32) -> i32` | en buffert i modulens minne som värden skriver en fråga i, eller 0 |
| `room_open(seed: i64)` | rummet öppnas; `seed` är rummets enda slump, från serverns slumpkälla |
| `room_join(now: i64, ptr: i32, len: i32) -> i32` | en spelare kommer in; svaret är spelarens plats (0–255) eller negativt när rummet är fullt |
| `room_leave(now: i64, slot: i32)` | spelaren på platsen lämnar |
| `room_sync(now: i64, slot: i32, ptr: i32, len: i32) -> i64` | spelarens fråga (dess byte är spelets egna); svaret är `ptr << 32 \| len` till det spelaren ska få |

Utan importer kan modulen inte nå klocka, slump, nät, disk eller någon annan sida. Allt den vet
kommer genom anropen. Samma följd av anrop ger därför samma svar, byte för byte, på vilken server
som helst (princip 5). Testet `the_module_on_a_server_and_the_rules_at_home_give_the_same_bytes`
håller Arenas modul, körd av värden, mot reglerna körda direkt.

## Protokollet mellan sida och server

Tre anrop, alla `POST` med binär kropp, under `/_vy/room/<namn>/`:

| Väg | Kropp | Svar |
| --- | --- | --- |
| `join` | rumskodens längd, rumskoden (0–8 bokstäver och siffror; ingen = fullaste öppna rum med plats, eller ett nytt) och det spelet vill veta om spelaren | biljett (16 byte), plats, rumskodens längd, rumskoden |
| `sync` | biljett och spelets fråga | spelets svar |
| `leave` | biljett | tomt |

Biljetten är slump från servern och står i kroppen, aldrig i adressen. `404` är en sida utan rum,
`400` en kropp som inte är en begäran eller är längre än spelet tar emot, `410` en biljett som inte
gäller längre (sidan ber då om ett nytt rum), `503` fullt, `429` för många frågor och `500` ett
rum vars modul föll. En kropp får vara högst 537 byte och ska ha sin längd uppgiven: en längre
får `413`, en utan längd `411`, en som väntar på klartecken (`Expect`) `417` och en begäran med
`Connection: upgrade` `400`. Servern läser aldrig en kropp som inte redan är mottagen i sin
helhet (högst 1 024 byte); allt annat avvisas oläst. `GET /_vy/room/<namn>` säger i klartext hur många rum och spelare servern har, hur många
begäranden den har svarat på och vilken adress sidan är signerad att nå, eller varför sidans
regelmodul avvisades. En fråga som får svar skrivs inte i serverns logg.

Gränserna står i hotanalysen: 64 rum, 16 spelare i ett rum, 120 frågor i sekunden per spelare,
tio sekunders tystnad innan en spelare räknas som borta, 100 miljoner bränsle per anrop.

En regelmodul läses när servern startar. Byts ett pakets regler ska servern startas om; annars
kör den de gamla reglerna mot den nya sidan.

## Utan tick: hur reglerna räknar

Tiden är hela millisekunder. Reglerna är skrivna som om världen stegades en millisekund i taget:
varje figur tar sitt steg, ringen ser vem som är utanför, varje skott tar sitt steg och träffar
eller tar slut, den som inte har någon kraft kvar är ute, den som håller i avtryckaren skjuter,
fasen går vidare och bottarna bestämmer sig. Det är definitionen (`State::tick`).

Motorn stegar inte. Mellan två händelser rör sig allt rätlinjigt, så motorn räknar ut den första
millisekund där något kan ändras: en figur når en vägg eller släpper den, ett skott når en figur,
en vägg eller sitt längsta håll, en figur går över ringens kant, någons kraft tar slut, en fas är
över. Dit hoppar den (`State::advance`), kör det enda ticket och räknar nästa. Allt är heltal
(64 000 enheter på en meter, ett helt antal enheter per millisekund), så var något är efter `k`
steg är `a + k · s` exakt, och "första steget där …" har ett enda svar.

Testerna som bär påståendet: motorn och definitionen får samma slumpade knapptryck och ska ha
samma läge i varje jämförd millisekund, fält för fält, genom hela matcher med bottar
(`the_engine_and_the_definition_agree_…`). Varje sökning framåt hålls dessutom mot att ta stegen
ett i taget, också bland slumpade väggar som rör vid varandra. Granskaren av PR #47 skrev egna
tester som går längre (`modules/arena/rules/src/review.rs`): varje millisekund som motorn hoppar
över körs med definitionen och ska inte ändra något, spelarna jagar varandra med avsikt, och
det som bara snuddar (ett skott, ringens kant) prövas för sig. Tre fel som granskaren planterade
i motorn gick igenom författarens tester och fångas av dem.

Vad det kostar: en sekund av ett rum med tio figurer mitt i en runda kostar omkring 1,6 miljoner
bränsle, under en millisekund av en processorkärna (hela taket på 100 miljoner tog granskaren 19
millisekunder). Ett rum där alla står still kostar en händelse var trettionde sekund.

## Arena

- 2–10 spelare i ett rum, sedda snett uppifrån. WASD eller piltangenterna springer, pekaren
  siktar, knappen skjuter. Fyra träffar tar ut en figur.
- En ring krymper i fyra steg mot en punkt som slumpas för varje runda, från 46 meter till
  ingenting på 70 sekunder. Utanför ringen tar kraften slut. Den som står kvar sist vinner rundan;
  faller de sista samtidigt vinner ingen.
- En match är fem rundor. Flest vunna rundor vinner matchen, och en ny börjar.
- Den som kommer in under nedräkningen är med i rundan; den som kommer in mitt i en runda ser på
  tills nästa börjar. En bot lämnar sin plats åt en spelare när rummet är fullt.
- B lägger till en bot och N tar bort en, så att en ensam spelare kan prova. Bottarna spelas av
  reglerna, med rummets egen slump. N tar inte bort en bot som står kvar i en pågående runda
  (det vore ett sätt att avgöra rundan med en tangent), utan en som redan är ute, eller ingen.
  En spelare som kommer in i ett fullt rum får en bots plats, helst en som är ute; står alla
  kvar får den sistas plats ändå.
- Den som lämnar rummet tar sina skott med sig, och den som sedan får platsen ärver ingenting.
- Figurerna och världen är egna.

Servern bestämmer allt. Sidan ritar läget, och tre saker gör att det känns som ett spel vid
tangentbordet (`modules/arena/src/client.rs`):

- Den egna figuren går när tangenten trycks, med samma gångregel som rummet, och ritas så långt
  före rummet som tangenterna tar på sig att nå dit. När svaret kommer flyttas den dit rummet har
  den, över 90 millisekunder.
- En annans figur som visar sig ha svängt glider över på sin nya bana i stället för att hoppa.
- Det spelaren håller nere skickas som ett läge, inte som knapptryck: varje fråga säger det
  rummet inte har fått veta än, så en fråga som tappas på vägen kostar bara tid. Det som sägs en
  enda gång (ett kort klick, B och N) minns sidan tills frågan har fått svar, och säger det igen
  om den inte fick något. Var det svaret och inte frågan som gick förlorat kan rummet då få det
  två gånger: en bot för mycket, eller en avtryckare som hålls ett ögonblick längre.
- När fliken döljs ritar sidan inte och frågar inte. Det sista den gör är att säga till rummet
  att figuren står still och att avtryckaren är släppt. Kommer spelaren tillbaka inom tio
  sekunder är den kvar i rummet; annars har rummet släppt den, och sidan ber om ett nytt.
  Avskedet hörs efter frågan som kan vara på väg bara för att klienten v0.4.0 sänder en fliks
  anrop i den ordning de ställdes. Den dag en fliks anrop görs samtidigt (tänkt till 0.5.0)
  ska frågorna numreras, så att rummet kan kasta en som kommer för sent.

## ABI 1.2

Ägaren har sagt ja till att ABI 1.2 byggs. Den får två delar, var och en med egen hotanalys i
`docs/reviews/` före koden och egna meningar i en ny bilaga E:

- **En kanal** där servern skickar själv: sidan öppnar den mot en origin i sin `net`-lista, och
  meddelanden kommer som händelser. Med den behöver sidan inte fråga.
- **Muslåsning**: pekaren hålls kvar i fönstret och sidan får musens rörelse i stället för dess
  plats, så att man kan titta runt. Det ger en Arena i förstaperson.

1.2 byggs efter det här steget, så att kanalen formas av vad spelet behövde. Reglerna och rummen
är desamma för båda sidorna. 1.2 är under arbete tills ägaren fryser bilagan, och ingen klient
släpps före det (CLAUDE.md); under tiden provas den med ett testbygge.

## Vad som är ägarens beslut

- **Släppet av en klient med SPEC-7.4.7** (0.4.1), så att andra än provbyggets användare kan
  spela från den publika adressen. Regeln är byggd och provad; att släppa den är ägarens beslut.
- **Frysningen av 1.2**, och därmed nästa släpp (0.5.0).
- **Normativ text för rummen.** Om rummen ska in i `SPEC.md` som en egen del, och om regelmodulen
  ska bindas till paketets signatur med ett fält i manifestet (v0.4.0 avvisar ett manifest med ett
  fält den inte känner, SPEC-4.3.3). I dag är regelmodulen en fil bredvid paketet som operatören
  har lagt där.

Två förbättringar av klienten som var tänkta som 0.4.1 följer med i 0.5.0: att ett nyare manifest
läses milt, och att en fliks anrop görs samtidigt i stället för i kö.
