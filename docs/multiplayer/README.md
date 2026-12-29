# Multiplayer: rum och en motor utan tick

**Status:** byggt som ett första steg, och rummen är inte normativa. Arena i förstaperson kräver
muslåsningen (ABI 1.2, `SPEC.md` bilaga E, fryst sedan v0.5.0) och sedan den fick ljud ABI 1.3
(bilaga F, fryst sedan v0.6.0); Vy 0.6.0 eller senare spelar den. Rummen finns i
`crates/vy-room` och `vy-serve`, reglerna och sidan i `modules/arena`, hotanalysen i
`docs/reviews/hotanalys-rum.md` och byggagentens noteringar i `docs/notes/multiplayer.md`. Vad som
ska bli normativ text avgör ägaren när han har spelat (sist på sidan).

Ägaren bad den 5 december 2026 om multiplayer först: all beräkning på servern, en motor utan tick,
och ett arenaspel i 3D för 2–10 spelare på en server med flera rundor per match. Samma dag sa han
ja till att ABI 1.2 byggs ("Men bygg abi 1.2 också då!").

## Det viktigaste att veta först

**Den publika servern ligger på `www.vyber.se`** sedan den 17 december 2026, med utgivarens
nyckel i en TXT-post vid `_vy.www.vyber.se` (`docs/notes/vyber-se.md`): där litar klienten på
sidan utan fråga. Det som följer gäller en adress utan en sådan post, som Railways eget namn.

**Från en adress utan nyckel i DNS frågar Vy först.** En sida får rättigheter när klienten litar
på utgivarens nyckel, och vid första besöket ska nyckeln stå både på servern och i DNS
(SPEC-7.4.2, SPEC-7.4.5). Under `railway.app` går det inte att lägga en DNS-post, så en sida
därifrån körs i begränsat läge (SPEC-7.4.3). Ägaren valde den 6 december 2026 att behålla Railway
("Kör på railway som innan") och att regeln ändras: en sida som bara DNS håller utanför, och vars
nyckel servern själv publicerar, får fråga om `net` till sin egen server och inget annat
(SPEC-7.4.7, hotanalysen `docs/reviews/hotanalys-obekraftad-nyckel.md`). Användaren ser frågan
"Utgivaren av <värd> är inte bekräftad. Får sidor därifrån skicka och ta emot data från sin
server?" (kortare i ett smalt fönster), och svaret sparas för adressen och nyckeln.

Det kräver en klient med regeln, v0.4.1 eller senare. Vy 0.4.0 frågar inte. Där kan
Arena ändå spelas med ett klick på den grå knappen `net` i adressfältet, genom en brist som 0.4.0
har (samma klick ger där vilken sida som helst vilken rättighet som helst; rättat i klienten med
regeln, hotanalysen säger mer). Vägarna att spela är därför:

- **På den egna datorn.** `localhost` har inget DNS och är undantaget. Provbygget för Windows har
  Arena med en liten server (`Spela Arena.cmd`), och `docs/EXEMPEL.md` säger hur det körs ur
  repot.
- **Från den publika servern**, med v0.4.1 eller senare (eller `Spela Arena via servern.cmd` i
  provbygget). Den som öppnar Arena därifrån samtidigt hamnar i samma rum. Svaret på frågan gäller
  sajtens nyckel, och den är densamma mellan byggen bara om `VY_KEY` är satt hos Railway.
- **En adress ägaren äger**, kopplad till Railway, med nyckeln i en TXT-post vid `_vy.<värd>`,
  som `www.vyber.se` sedan den 17 december 2026.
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
   Servern håller rummen i minnet och lämnar ut dem under `/_vy/room/<namn>/`. `vy-dev build` bygger
   regelmodulen i projektets `room/` och lägger den där, och `vy-dev serve` har samma rum medan man bygger.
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
funktionerna, och inga andra; de två sista får saknas. `now` är millisekunder sedan rummet öppnades, och varje anrop har
ett `now` som inte är mindre än det förra.

| Export | Betydelse |
| --- | --- |
| `room_abi() -> i32` | kontraktets version, 1 |
| `room_alloc(len: i32) -> i32` | en buffert i modulens minne som värden skriver en fråga i, eller 0 |
| `room_open(seed: i64)` | rummet öppnas; `seed` är rummets enda slump, från serverns slumpkälla |
| `room_join(now: i64, ptr: i32, len: i32) -> i32` | en spelare kommer in; svaret är spelarens plats (0–255) eller negativt när rummet är fullt |
| `room_leave(now: i64, slot: i32)` | spelaren på platsen lämnar |
| `room_sync(now: i64, slot: i32, ptr: i32, len: i32) -> i64` | spelarens fråga (dess byte är spelets egna); svaret är `ptr << 32 \| len` till det spelaren ska få |
| `room_info(now: i64) -> i64` | får saknas: vad rummet är nu, i spelets egna byte, för listan av rum (`list`); svaret är `ptr << 32 \| len`, högst 32 byte (`vy_room::MAX_INFO`). Arena räknar inte rummet vidare för den, så en lista kostar nästan inget |
| `room_who(now: i64, slot: i32, ptr: i32, len: i32)` | får saknas: vem spelaren på platsen är, när servern har kontrollerat det: kontots nummer (16 byte) och efter det namnet (UTF-8). En gång för varje plats, efter `room_join` |

Ett nytt spel skriver inte de här funktionerna själv: `vy_rules::room!(spelets regler, antal platser)` gör alla åtta, och
`vy_sdk::table::Table` är sidans halva (guiden, "Ensam eller flera vid samma bord").

Utan importer kan modulen inte nå klocka, slump, nät, disk eller någon annan sida. Allt den vet
kommer genom anropen. Samma följd av anrop ger därför samma svar, byte för byte, på vilken server
som helst (princip 5). Testet `the_module_on_a_server_and_the_rules_at_home_give_the_same_bytes`
håller Arenas modul, körd av värden, mot reglerna körda direkt.

## Protokollet mellan sida och server

Sex anrop, alla `POST` med binär kropp, under `/_vy/room/<namn>/`:

| Väg | Kropp | Svar |
| --- | --- | --- |
| `join` | rumskodens längd (med biten `0x80`, `vy_room::LISTED`, när rummet får räknas), rumskoden (0–8 bokstäver och siffror; ingen = fullaste öppna rum med plats, eller ett nytt) och det spelet vill veta om spelaren | biljett (16 byte), plats, rumskodens längd, rumskoden |
| `sync` | biljett och spelets fråga | spelets svar |
| `leave` | biljett | tomt |
| `count` | antalet rumskoder (högst 32), och för varje dess längd och koden | en byte per kod: hur många spelare rummet har, 0 för en kod inget rum har |
| `list` | tom | antalet rum (högst 64, `vy_room::MAX_LIST`), och för varje rumskodens längd och koden, hur många spelare det har, och längden och byten av det `room_info` säger om det (inget när modulen saknar den) |
| `who` | biljett, en nonce från `/_vy/id/nonce` (88 byte) och klientens intyg över den | tomt |

`count` räknar bara rum som får räknas, och `list` tar bara upp dem: ett rum vars första spelare satte biten `0x80` i kodens
längd, och de rum servern ger den som ber om vilket som helst. En sida sätter biten för de rum den
öppnar för vem som helst, och för ett eget rum bara när den som skapar det har bett om det (i Arena
rutan "Visa rummet i listan", Arena 14). Ett annat eget rum bakom en kod får aldrig biten och syns
inte, inte heller för den som nämner varje kod (granskning 0064, fynd 1); att en annan sätter biten
när rummet redan finns ändrar ingenting.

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

## Vem en spelare är

Ett spel som sparar något åt sina spelare, visar deras namn eller stänger av någon behöver veta vem som
sitter på platsen. Det sidan själv säger i `join` duger inte till det. `who` låter servern ta reda på det,
med samma Vy-ID som spelaren redan är inloggad med:

1. Sidan går in som vanligt med `join` och får sin biljett. En gäst spelar vidare utan namn.
2. Sidan hämtar en nonce: `POST /_vy/id/nonce` med kroppen `1`. Svaret är versionen (en byte) och noncen
   (88 byte).
3. Sidan ber klienten intyga den: `vy_sdk::id::sign(nonce)`, med capabilityn `identity`. Klienten frågar
   användaren den första gången. Intyget kommer som händelsen `IdSigned`.
4. Sidan skickar `biljett + nonce + intyg` till `/_vy/room/<namn>/who`.

Servern kontrollerar intyget (det gäller bara den här sajten, och noncen en gång) och säger det till regelmodulen
genom `room_who`. Kontots nummer är detsamma varje gång, i programmet och i webbläsaren, även om namnet byts:
spara under numret, visa namnet. En plats får ett namn en gång. Att samma konto redan sitter på en annan plats
är spelets sak att se. Svaren är de andra anropens, och dessutom `403` för ett intyg som inte håller och `404`
när regelmodulen inte har `room_who` eller servern inte tar emot några konton.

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

Sedan banorna fick höjd rör sig en figur inte längre rätlinjigt mellan två knapptryck: den går
uppför en trappa ett steg i taget, hoppar, faller och duckar under saker. Definitionen är fortfarande
ett steg per millisekund (`Ground::step`): figuren flyttas längs golvet, kliver upp på det som är
högst 30 centimeter högre, och faller med en fart som ändras var femtionde millisekund, så att allt
förblir heltal. Motorn letar i stället efter en sträcka av likadana steg (`Ground::run`): hur många
millisekunder framåt samma förflyttning gäller innan något ändras (en kant, en vägg, ett tak, golvet
under ett fall, nästa ändring av fallfarten). Ett egenskapstest håller sträckorna mot stegen bland
slumpade lådor, trappor och tak, 1 500 omgångar i varje körning.

Testerna som bär påståendet: motorn och definitionen får samma slumpade knapptryck och ska ha
samma läge i varje jämförd millisekund, fält för fält, genom hela matcher med bottar
(`the_engine_and_the_definition_agree_…`). Varje sökning framåt hålls dessutom mot att ta stegen
ett i taget, också bland slumpade väggar som rör vid varandra. Granskaren av PR #47 skrev egna
tester som gick längre för spelet som det var då, med skott som flög och en ring som krympte:
varje millisekund som motorn hoppade över kördes med definitionen och skulle inte ändra något. De
testerna lämnade repot när Arena blev ett spel i förstaperson (commit 4c50762); det de prövade
som finns kvar, sökningen framåt mot stegen, bärs i dag av egenskapstestet ovan.

Granskaren av PR #50 skrev en ny `review.rs` för världen med höjd
(`docs/reviews/0050-arena-hojd.md`). Den håller sträckorna mot stegen på de tre banorna som de
spelas och bland lådor vars höjder ligger precis på gränsen för vad en figur ryms under eller kliver
upp på, och den håller ett helt rum mot en skugga av varje figur som bara tar ett steg per
millisekund, också när en förflyttning når bakåt i tiden. Tre fel som granskaren planterade i
rummets regler (ett hopp i frysfasen, ett hopp av en utslagen, en förflyttning som når förbi det
rummet redan har avgjort) gick igenom författarens tester och fångas av dem. Det granskningen fann
(en gård som syntes från ett hopp, en bot som gick fram och tillbaka vid en trappa, och ett minne
som gick att tränga undan) är rättat, och proven som visade det är gröna.

Vad det kostar: en sekund av ett rum med tio figurer mitt i en runda kostar omkring 1,6 miljoner
bränsle, under en millisekund av en processorkärna (hela taket på 100 miljoner tog granskaren 19
millisekunder). Ett rum där alla står still kostar en händelse var trettionde sekund.

## Arena

Sedan v0.5.0 är Arena ett spel i förstaperson, med inspiration från den sortens lagspel där man
köper vapen i början av varje runda (`docs/EXEMPEL.md` har styrningen och vapnen).

- Två lag om fem. Den som kommer in hamnar i laget med färst människor, i en bots ställe; bottar
  fyller lagen så länge någon människa är kvar (om rummet har bottar). Går den sista blir rummet
  tomt och vilar.
- **Vad ett rum spelar** bestämmer den som kommer in först: spelet (utslagning eller zoner),
  banan (en bestämd eller alla i tur och ordning) och bottarna (inga, lätta, medel, svåra). Sidan
  säger det när den går in: efter rumskoden kommer en byte som säger att ett val följer (1 för ett
  eget rum, 2 för ett öppet), fyra byte val och sedan namnet (`arena_rules::wire::write_join`).
  En sida som bara skickar namnet, som före den här versionen, får ett rum som spelar som rum
  alltid har gjort. I ett eget rum är den som varit där längst värd och kan byta valet; det
  börjar en ny match. Ett öppet rum har ingen värd och ändras inte av någon som är i det, och
  det spelar spelet som alla öppna rum spelar det: alla banor i tur och ordning, bottar på
  medel. De öppna rummens koder är sidans egna (`UT1`, `ZON1` och uppåt); servern vet inte vad
  ett öppet rum är. Regelmodulen håller isär dem ändå: den som ber om ett öppet rum släpps bara
  in i ett rum som är öppet och spelar samma spel, och annars svarar servern att rummet är
  fullt, så sidan tar nästa kod. Den som gör ett eget rum under ett öppet rums kod, eller öppnar
  det med en ändrad sida, får alltså ingen som valde "Spela nu" (granskning 0052, fynd 5). Den
  som skriver ett öppet rums kod för hand kommer in i det.
- **Zonspelet.** Lagen anfaller varannan runda. Anfallarna börjar vid den ena änden, försvararna
  vid den andra, där banans två zoner ligger. En zon räknas upp 100 ms i taget medan minst en
  anfallare och ingen försvarare står i den, står stilla medan båda lagen gör det, och räknas ner
  annars (50 ms per 100, eller 200 med en försvarare ensam i zonen). 25 sekunder vinner rundan
  för anfallarna; tar de två minuterna slut vinner försvararna, om inte en zon tas just då
  (rundan går då vidare, högst en halv minut), och ett lag som slås ut har förlorat. Faller de
  sista i båda lagen på en gång är rundan ingens, också i utslagning.
- **Granaterna** flyger i hela tal, 20 ms i taget, med tyngd och studs mot banans ytor, och går
  av 1,6 sekunder efter kastet. Rummet räknar skadan (spränggranaten), hur länge var och en är
  bländad efter avstånd och blickens håll (bländgranaten) och var molnet står (rökgranaten).
  Rök skymmer sikten för bottarna som en vägg gör; för människor ritar sidan molnet, och rummet
  kan inte hindra en ändrad sida från att låta bli. Detsamma gäller bländningen: en ändrad sida
  ritar inget vitt, och kan dessutom säga att figuren ser bort när granaten går av och bli
  bländad en tredjedel så länge. Det är samma gräns som för allt annat som bara ritas: rummet
  skickar var figurerna är, också bakom en vägg. En granat som går av när rundan är avgjord
  skadar ingen.
- En runda börjar med sex sekunder då alla står still, vänder sig och handlar; butiken är öppen i
  20 sekunder från rundans start och bara nära lagets startplats. Sedan går rundan i högst 105
  sekunder. Det lag som slår ut det andra vinner; tar tiden slut vinner laget med flest kvar, och
  med lika många ingen. Först till tio rundor vinner matchen (fem före Arena 26), och nästa match spelas på nästa bana.
- Pengar som i förebilden: 800 att börja med, 3 250 för en vunnen runda, 1 400 och 500 till per
  förlust i rad (högst 3 400) för en förlorad, och en summa per utslagen motståndare som beror på
  vapnet. Den som står kvar när rundan tar slut behåller sina vapen och sin väst.
- Skotten träffar direkt: rummet följer varje skott från ögat till det första det möter, i hela
  tal, och prövar det mot var figurerna var när spelaren sköt (högst 400 ms bakåt). Väggar och
  tak stoppar skott; låga lådor och murar skyddar kroppen men inte huvudet. Ett skott i huvudet
  tar fyra gånger så mycket.
- Banorna har höjd: trappor, lådor, avsatser, tak och låga murar. En figur hoppar en meter,
  duckar till 1,25 meter och kommer upp på det som är högst 1,3 meter. Den som duckar är ett mindre
  mål med ögat lägre, och träffas där kroppen då är. Varje lag börjar bakom en mur med tre
  utgångar, och testerna håller att ingen ser från den ena gården in i den andra.
- Bottarna har tre nivåer (hur fort de reagerar, hur brett de siktar, hur fort siktet sätter sig
  och om de siktar på huvudet); den svåraste är som bottarna var i v0.5.0.
- Bottarna köper för sina pengar, går till platser på banan längs en väg som räknats ut för
  banan (ett rutnät på en halv meter som känner trappor, avsatser och kanter), vänder sig mot den
  de ser eller den som skjuter på dem, och skjuter efter en tid som beror på hur skickliga de är,
  med ett sikte som blir bättre ju längre de tittar. De siktar på huvudet eller bröstet, duckar
  när de skjuter på långt håll, hoppar när de har fastnat och väntar upp till två sekunder innan
  de ger sig av när rundan börjar. Längs en väg bestämmer de sig på nytt när de är framme vid
  rutan de skickades till, så att de inte går förbi en sväng, och de tar bara sikte längre fram än
  nästa ruta över plan mark (granskning 0050, fynd 2).
- Figurerna, banorna och vapnens namn är egna.

Servern bestämmer allt. Sidan ritar läget, och fyra saker gör att det känns som ett spel vid
musen och tangentbordet (`modules/arena/src/client.rs`):

- Varje förflyttning och varje skott stämplas med rummets tid som sidan ser den. Rummet tar dem
  från den tiden, så den egna figuren går direkt på skärmen och hamnar där rummet sedan har den, och
  ett skott möter det spelaren såg.
- Sidan går den egna figuren från rummets senaste bana för den genom alla förflyttningar som
  rummet inte har fått än, med rummets egen gångregel.
- En annans figur som visar sig ha svängt glider över på sin nya bana i stället för att hoppa.
- Allt rummet inte har fått sägs igen i varje fråga, med sitt nummer; rummet tar varje nummer en
  gång. En fråga som tappas kostar bara tid, och ett skott blir aldrig två.
- Rummet minns 24 banor per figur och prövar skott mot var den var upp till 400 ms bakåt. En
  förflyttning, ett vapenbyte, ett sikte eller ett köp som skulle tränga ut en så färsk bana ur
  minnet tas inte: den som skickar sådant fortare än en hand gör det blir inte svårare att träffa
  (granskning 0050, fynd 3). Sidan ser på rummets svar vad som inte togs: en förflyttning säger den
  igen, och vapnet i handen är alltid rummets.

En begäran kostar rummet bränsle. Tio sekunder med nio bottar räknas på omkring 22 miljoner av
100 miljoner, och testerna (`crates/vy-room/tests/arena.rs`) håller det under en tredjedel. Det
dyraste är bottarnas syn: en siktlinje prövas bara mot de lådor som kan ligga i vägen, och en bot
letar efter två motståndare åt gången.

## ABI 1.2

ABI 1.2 är muslåsningen (`SPEC.md` bilaga E, `docs/reviews/hotanalys-muslasning.md`): pekaren
hålls kvar och sidan får musens rörelse, så att man kan se sig om. Den kräver ingen capability:
ett tryck, Escape och klientens rad i adressfältet är vad som skyddar användaren. Den fungerar
därför också i begränsat läge, som Arena på den publika servern. ABI 1.2 är fryst sedan v0.5.0,
den första klient som har den.

Kanalen där servern skickar själv (`docs/reviews/hotanalys-kanal.md`) kom inte med: spelet
fungerar med frågor, och kanalen får vänta till en senare version.

## Vad som är ägarens beslut

- **Kanalen**, och när den ska byggas.
- **Normativ text för rummen.** Om rummen ska in i `SPEC.md` som en egen del, och om regelmodulen
  ska bindas till paketets signatur med ett fält i manifestet (v0.4.0 avvisar ett manifest med ett
  fält den inte känner, SPEC-4.3.3). I dag är regelmodulen en fil bredvid paketet som operatören
  har lagt där.

Två förbättringar av klienten som var tänkta som 0.4.1 följer med i 0.5.0: att ett nyare manifest
läses milt, och att en fliks anrop görs samtidigt i stället för i kö.
