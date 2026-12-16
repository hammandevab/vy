# Förslag: bilaga K, ABI 1.8 – förseglad text

> **Infört.** Ägaren sade ja den 16 december 2026 (beslut 22), och bilagan står sedan dess i
> `SPEC.md` som "ABI 1.8 under arbete (bilaga K)"; det är den som gäller. Det här är förslaget som
> det såg ut, kvar som bakgrund och för besluten. Det som skiljer: `MSG_SENT` bär ett kuvert, för en
> mottagarenhet (beslut 9), och importerna nämns där med sitt nummer. Ägarens ombud tog beslut
> 24–35 samma dag enligt rekommendationen. Hotanalysen står i
> `docs/reviews/hotanalys-forseglad-text.md`, bakgrunden i `docs/brev/README.md` (beslut 3 och
> leveranssteg 2) och skissen den bygger på i bilaga J.3 i `docs/brev/bilaga-J-forslag.md`.
>
> Numren (import 52–61, händelse 23–25, opkod 0x12–0x14) förutsätter att ABI 1.7 (bilaga J) inte
> får fler importer, händelser eller opkoder innan den fryses. Bilagan lägger ingen ny capability
> till: den gäller en sida som har `messaging` och som har bett om förseglad text i sitt manifest.
>
> Bilagan bygger på beslut 23, taget den 16 december 2026 av ägarens ombud, enligt rekommendationen och byggt i bilaga J
> (SPEC-J.2.3, J.2.4 och J.2.9): nyttolasten i ett brev har en art, 0 *text* (för användaren att
> läsa) eller 1 *sidans data* (för sidan), som `msg_seal` tar och `msg_open` säger. Utan den kan en
> klient med förseglad text inte skilja det användaren skrev från det sidan skickar. Att klienten
> får svara `E_DENIED` för text från en förseglad origin står i SPEC-J.2.3 (granskning 0111, fynd 4);
> SPEC-K.2.1 säger när en origin är förseglad.

## Vad steg 2 ändrar

I steg 1 lämnar `msg_open` texten till sidan, och sidan lämnar texten till `msg_seal`. En elak version
av sidan kan därför läsa och skicka vidare allt användaren läser och skriver i den (hotanalysen för
Brev, punkt 1). Med bilaga K:

- **Sidan får ett handtag** i stället för ett brevs text: ett tal den inte kan läsa något ur.
- **Klienten ritar texten** rakt in i display listen genom en opkod som bara bär handtaget. Modulen
  ser aldrig pixlar (SPEC-6.1.1), så det klienten ritar åt den är osynligt för den.
- **Användaren skriver i klientens skrivruta**, som klienten lägger i sidans yta där sidan ber om
  den. Tangenterna går till klienten, inte till sidan, och klienten förseglar texten och ger sidan
  kuvertet att skicka.
- **Det sidan får veta om en text** är det steg 1b redan låter reläet se (längden i block om 160 byte)
  och höjden vid högst fyra bredder i en av klientens fyra fasta stilar: ungefär hur många rader den
  har. Sidans egna typsnitt och stilar rör aldrig en förseglad text, eftersom ett typsnitt bestämmer
  hur text blir glyfer och kan göra måttet till en fråga om vad texten säger (granskning 0111, fynd
  3).
- **Sidan skickar fortfarande allt** till reläet och håller samtalen, ordningen och vem som skrev:
  layout och tillstånd lever i modulen (princip 3). Klientens nya del är liten: den håller texter,
  ritar dem, tar emot tangenter i två rutor och frågar i sin rad.

### Vad sidan kan och inte kan göra med ett handtag

| | Sidan kan | Sidan kan inte |
| --- | --- | --- |
| **Layout** | Rita brevet var den vill (`dl_letter`), i en av klientens fyra fasta stilar och i den färg den vill, klippt som annat i listan, och samma brev flera gånger, till exempel som citat. | Rita en del av texten, byta ord eller färga ett ord. Rita texten i ett eget typsnitt, en egen storlek eller vikt. Rita det vid en bredd den inte har mätt. |
| **Mått** | Få höjden vid en bredd och en fast stil (`msg_measure`), för högst fyra par per brev; bredden avrundas nedåt till 64 logiska pixlar och är minst 192. Höjden kommer som en händelse. | Få bredden, antalet tecken, var raderna bryts eller höjden vid ett femte par. Mäta med ett typsnitt den har valt, så att höjden svarar på om ett ord finns. Mäta genom tid: varje opkod kostar som en rektangel av sin ruta, vad texten än är. |
| **Rullning** | Rulla genom att flytta brevet och klippa det, eftersom den vet höjden. Gå till en sökträff som användaren har valt (`MSG_SHOW`). | Veta vilken rad användaren läser, utöver var sidan själv har rullat. |
| **Markering** | Låta användaren markera i ett brev (flagga i `dl_letter`). | Veta vad som är markerat: klienten ritar markeringen och tar Ctrl+C. |
| **Kopiering** | Ge användaren en knapp som kopierar hela brevet (`msg_copy`), efter ett tryck. | Läsa urklippet: en förseglad sida får aldrig `clipboard`. |
| **Sökning** | Lägga klientens sökruta i sin yta (`dl_find`) och få veta vilket brev användaren stegar till. | Välja vad som söks, eller få veta vilka brev som träffas innan användaren går till dem. |
| **Tillgänglighet** | Ge en nod i sitt semantiska träd brevets text (`sem_letter`), så att skärmläsaren läser den. | Läsa texten ur trädet: klienten lägger den i det träd den lämnar till systemet, inte i sidans. |
| **Skriva** | Lägga klientens skrivruta i sin yta (`dl_compose`) och få kuverten när användaren skickar, och ett handtag för det skickade. Skicka sin egen data (art 1) med `msg_seal`. | Läsa ett tecken användaren skriver, få veta när en tangent trycks, eller skicka text (art 0) i användarens namn. |
| **Vidarebefordra** | Be klienten skicka ett brev till ett samtal (`msg_forward`). | Göra det utan att klienten frågar användaren i sin rad, varje gång. |
| **Jämföra och spara** | Släppa ett handtag (`msg_drop`). | Se om två brev har samma text, eller behålla ett handtag över en omladdning eller till en annan instans. |

## Bilaga K: ABI 1.8

Tillägg till ABI 1.7 enligt SPEC-5.3.5, SPEC-D.1.2, SPEC-E.1.2, SPEC-F.1.2, SPEC-G.1.2, SPEC-H.1.2,
SPEC-I.1.2 och SPEC-J.1.2: nya nummer, inga ändrade. §5, bilaga A, C, D, E, F, G, H, I och J står
orörda och gäller fullt ut i en 1.8-klient. Hotanalys: `docs/reviews/hotanalys-forseglad-text.md`.
Bilagan fryses med den första klient som släpps med `abi_version()` 108 (SPEC-K.1.2).

### K.1 Version

- **[SPEC-K.1.1]** ABI 1.8 är ABI 1.7 med tilläggen i den här bilagan: en 1.8-klient returnerar 108 från `abi_version()` och ger `abi_minor` 8 till `vy_init`, och ingen signatur, opkod, händelse eller kod ur 1.0 till 1.7 är ändrad eller borttagen.
- **[SPEC-K.1.2]** ABI 1.8 fryses när den första klient som har den släpps. Efter det ändras ingenting i den här bilagan inom 1.x; det som kommer till i en senare minor-version får nya nummer i en bilaga för den versionen.

### K.2 Förseglad text

En förseglad sida får brev som handtag och ritar dem genom klienten. Texten bakom ett handtag, det
användaren skriver i klientens skrivruta och det användaren söker efter finns bara i klienten, i den
process som har fönstret, som plånbokens nycklar (SPEC-J.2.7).

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 52 | `msg_hold(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 1.8 |
| 53 | `msg_measure(letter: i32, w: f32, look: i32) -> i32` | `(i32, f32, i32) -> i32` | 1.8 |
| 54 | `dl_letter(letter: i32, x: f32, y: f32, w: f32, look: i32, color: i32, flags: i32) -> i32` | `(i32, f32, f32, f32, i32, i32, i32) -> i32` | 1.8 |
| 55 | `sem_letter(node_id: i32, letter: i32) -> i32` | `(i32, i32) -> i32` | 1.8 |
| 56 | `msg_talk(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 1.8 |
| 57 | `dl_compose(talk: i32, node_id: i32, x: f32, y: f32, w: f32, h: f32, look: i32, color: i32, max: i32) -> i32` | `(i32, i32, f32, f32, f32, f32, i32, i32, i32) -> i32` | 1.8 |
| 58 | `dl_find(node_id: i32, x: f32, y: f32, w: f32, h: f32, look: i32, color: i32) -> i32` | `(i32, f32, f32, f32, f32, i32, i32) -> i32` | 1.8 |
| 59 | `msg_forward(letter: i32, talk: i32) -> i32` | `(i32, i32) -> i32` | 1.8 |
| 60 | `msg_copy(letter: i32) -> i32` | `(i32) -> i32` | 1.8 |
| 61 | `msg_drop(handle: i32) -> i32` | `(i32) -> i32` | 1.8 |

| Typ | Namn | a | b | c | d | Från |
| --- | --- | --- | --- | --- | --- | --- |
| 23 | `MSG_SIZE` | begärans id | 0, eller en felkod | höjd × 100 | bredden den mättes vid |
| 24 | `MSG_SENT` | samtalets handtag | 0, eller en felkod | ptr | len |
| 25 | `MSG_SHOW` | brevets handtag | y × 100 i brevet | – | – |

- **[SPEC-K.2.1]** En sida är *förseglad* när dess manifest har `abi` 1.8 eller senare och begär `messaging` med `sealed` (SPEC-8.2.7). För en förseglad sida svarar `msg_open` `E_DENIED`, som SPEC-J.2.4 låter klienten svara, och `msg_seal` förseglar sidans data (art 1) men svarar `E_DENIED` för text (art 0), som SPEC-J.2.3 låter klienten svara för en förseglad origin. Klienten minns för origin att en förseglad sida har körts där (SPEC-9.5.7) och svarar därefter likadant till varje sida från origin, också en som inte begär `sealed`, tills användaren själv tar bort det i klientens inställningar. Importerna i den här bilagan svarar `E_DENIED` till en sida som inte är förseglad, och till en förseglad när `messaging` inte är beviljad.
- **[SPEC-K.2.2]** Ett *handtag* är ett `i32` större än 0 som klienten ger instansen för ett brev eller ett samtal. Handtagen numreras 1, 2, 3 och så vidare i den ordning klienten lägger de svar som bär dem, för brev och samtal tillsammans, och ett nummer används aldrig två gånger i instansen. Ett handtag gäller bara den instans som fick det och upphör när sidan lämnas eller laddas om och vid `msg_drop`. Ingenting om texten går att läsa ur numret, och två handtag för samma text är olika. En instans håller högst 4 096 brev, 64 samtal och 16 MiB text; ett svar som skulle ge fler får `b = E_QUOTA`, och brevet är då inte öppnat.
- **[SPEC-K.2.3]** `msg_hold(ptr, len)` är ny i 1.8 med signaturen ovan, den femtioandra importen i förteckningen. Byten vid `ptr` är ett kuvert, som i SPEC-J.2.4. Den prövar i den här ordningen och returnerar det första som gäller: `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när `len` är 0 eller över 34 322, eller byten inte ligger i modulens minne; `E_RATE` enligt SPEC-K.2.14; annars begärans id. Den kräver aldrig ett tryck. Svaret är `MSG_DONE` (SPEC-J.2.5): med `b = 0` byten som SPEC-J.2.4 säger till och med avsändarens enhets id, och sedan nyttolastens art i en byte; med art 0 (text) brevets handtag i fyra byte och ingenting av texten, med art 1 (sidans data) datans längd i fyra byte och datan. Med `b = E_ARG` och `b = E_NET` som i SPEC-J.2.4. Samma kuvert en gång till öppnas inte (sett förut), så ett brev får ett handtag.
- **[SPEC-K.2.4]** `msg_measure(letter, w, look)` är ny i 1.8, den femtiotredje importen. Klienten lägger ut brevets text som `dl_text` skulle (SPEC-6.4.3), i den fasta stilen `look` vid bredden `b = ⌊w / 64⌋ · 64` logiska pixlar, och svarar med höjden. En *fast stil* är en av fyra som klienten har för förseglad text: rollen `ui` (SPEC-6.4.2), med `emoji` för de tecken den saknar, vikten 400 och storleken 14, 16, 20 eller 24 logiska pixlar för `look` 0, 1, 2 och 3. Inget typsnitt, ingen storlek och ingen vikt som sidan har valt påverkar hur en förseglad text läggs ut. Den prövar i den här ordningen: `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när `letter` inte är ett brevs handtag i instansen, `w` inte är ett ändligt tal mellan 192 och 16 384, eller `look` inte är 0–3; `E_QUOTA` när brevet redan är mätt med fyra andra par av `b` och `look`; `E_RATE` enligt SPEC-K.2.14; annars begärans id. Svaret är `MSG_SIZE` med begärans id i `a`, `b = 0`, höjden × 100 avrundad uppåt i `c` och `b` i `d`. Ett par som redan är mätt besvaras igen och räknas inte en gång till.
- **[SPEC-K.2.5]** `dl_letter(letter, x, y, w, look, color, flags)` är ny i 1.8, den femtiofjärde importen. Den lägger en `LETTER` (SPEC-K.3.1) i den öppna listan: brevet med övre vänstra hörnet i `(x, y)`, utlagt vid bredden `⌊w / 64⌋ · 64` i den fasta stilen `look` (SPEC-K.2.4) och i färgen `color` (RGBA som i `text_style`, SPEC-5.2.5), så högt som det mättes. Den prövar i den här ordningen: `E_DL_STATE` utan öppen lista; `E_DL_FULL` när listan inte har plats (SPEC-6.1.6, SPEC-9.3.2); `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när `letter` inte är ett brevs handtag i instansen, när paret av bredd och `look` inte har mätts med ett svar som har lämnats till instansen, när `x` eller `y` inte är ändliga, eller när `flags` har en annan bit än 0 satt; annars 0. Bit 0 låter användaren markera i brevet (SPEC-K.4.3). Ett anrop som ger ett fel lägger ingenting i listan.
- **[SPEC-K.2.6]** `sem_letter(node_id, letter)` är ny i 1.8, den femtiofemte importen. Den ger noden `node_id`, som sidan har registrerat med `sem_node` i samma frame, brevets text i det träd klienten lämnar till systemet (SPEC-K.5.1), i stället för den text sidan gav noden. Den prövar: `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när ingen sådan nod finns i framen, nodens roll inte är `text`, `listitem` eller `cell`, eller `letter` inte är ett brevs handtag; annars 0. Flera noder får ha samma brev.
- **[SPEC-K.2.7]** `msg_talk(ptr, len)` är ny i 1.8, den femtiosjätte importen. Byten vid `ptr` är en mottagare som i `msg_seal` (SPEC-J.2.3): en byte 1 följd av ett nyckelpaket med längden i två byte, eller en byte 2 följd av en sessions id. Den prövar: `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när `len` är över 40 960, byten inte ligger i modulens minne eller inte har formen; `E_RATE`; annars begärans id. Klienten prövar mottagaren som för `msg_seal`: ett konto plånboken inte har brevväxlat med för origin, eller vars nyckel eller enhet har bytts, får ett samtal först när användaren har sagt ja i klientens rad efter ett tryck i sidan (SPEC-J.2.3, SPEC-11.3.11). Svaret är `MSG_DONE`: med `b = 0` samtalets handtag i fyra byte och mottagarens enhets id (16 byte); med `b = E_DENIED` sade användaren nej eller höll inte nyckelpaketet; `E_NET` och `E_ARG` som i SPEC-J.2.3; `E_QUOTA` enligt SPEC-K.2.2.
- **[SPEC-K.2.8]** `dl_compose(talk, node_id, x, y, w, h, look, color, max)` är ny i 1.8, den femtiosjunde importen. Den lägger en `COMPOSE` (SPEC-K.3.2) i den öppna listan: klientens skrivruta för samtalet i rutan `(x, y, w, h)`, med texten i den fasta stilen `look` och i färgen `color`, bunden till noden `node_id` och för högst `max` byte text. Den prövar: `E_DL_STATE`; `E_DL_FULL`; `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när `talk` inte är ett samtals handtag, noden inte är en `textbox` som registrerats i framen, `w` eller `h` inte är ändliga tal på minst 16, `max` inte ligger mellan 1 och 32 768, `look` inte är 0–3, eller listan redan har en `COMPOSE`; annars 0. Det användaren skriver i rutan är klientens (SPEC-K.4.1) och står kvar med samtalet medan instansen lever, men aldrig på disk. När användaren trycker Enter i rutan med text i den förseglar klienten texten som art 0 till samtalets mottagare, tömmer rutan och ger sidan `MSG_SENT` med samtalet i `a`: med `b = 0` och byten vid `c` och `d` sessionens id (16 byte), ett handtag för det skickade brevet (fyra byte), antalet kuvert i en byte och för varje kuvert mottagarens enhets id (16 byte), kuvertets längd i två byte och kuvertet; med `b = E_NET` har kontots certifikat gått ut (SPEC-J.2.3), och texten står kvar i rutan.
- **[SPEC-K.2.9]** `dl_find(node_id, x, y, w, h, look, color)` är ny i 1.8, den femtioåttonde importen. Den lägger en `FIND` (SPEC-K.3.3): klientens sökruta, bunden till noden `node_id`. Den prövar som `dl_compose` utom för samtalet och `max`, och `E_ARG` när listan redan har en `FIND`. Det användaren söker efter är klientens: klienten letar efter det i texterna bakom instansens brev, markerar träffarna där den ritar dem (SPEC-K.3.1), och när användaren går till en träff med Enter (nästa) eller Skift+Enter (förra) ger den sidan `MSG_SHOW` med brevets handtag i `a` och träffens y i brevet × 100, vid den bredd brevet senast ritades, i `b`. Ingenting annat om sökningen eller träffarna går till sidan.
- **[SPEC-K.2.10]** `msg_forward(letter, talk)` är ny i 1.8, den femtionionde importen. Den prövar: `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när `letter` inte är ett brevs handtag eller `talk` inte ett samtals; `E_RATE`; `E_GESTURE` när instansen inte har ett oanvänt tryck inom 1 s (som i SPEC-J.2.2); annars begärans id. Klienten frågar användaren i sin egen rad varje gång, med namnet på den brevet är från och på det konto det skulle gå till, och förseglar efter ett ja brevets text som art 0 till samtalets mottagare. Svaret är `MSG_DONE`: med `b = 0` byten som i `MSG_SENT` (SPEC-K.2.8); med `b = E_DENIED` sade användaren nej.
- **[SPEC-K.2.11]** `msg_copy(letter)` är ny i 1.8, den sextionde importen. Den prövar: `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när `letter` inte är ett brevs handtag; `E_GESTURE` när instansen inte har ett tryck, en tangent eller en textinmatning inom 1 s, som `clipboard_read` (SPEC-5.2.12); annars 0, och klienten har lagt brevets text i systemets urklipp.
- **[SPEC-K.2.12]** `msg_drop(handle)` är ny i 1.8, den sextioförsta importen. Den släpper ett brevs eller ett samtals handtag: `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när det inte är ett handtag i instansen; annars 0. Klienten glömmer texten eller utkastet, och numret används inte igen.
- **[SPEC-K.2.13]** Texten bakom ett handtag, det användaren skriver i en `COMPOSE` och det användaren söker efter i en `FIND` finns bara i den process som har fönstret, som plånbokens nycklar (SPEC-J.2.7). En klient som kör sidan i en egen process ger flikprocessen handtag, höjder och kuvert, aldrig text. Fönstrets process prövar själv det SPEC-K.2.1 till SPEC-K.2.12 säger, räknar måtten, tar tangenterna (SPEC-K.4.1), frågar i sin rad och ritar `LETTER`, `COMPOSE` och `FIND` ur sitt eget förråd. I en klient utan egen flikprocess finns ingen byte av texten någonsin i modulens minne.
- **[SPEC-K.2.14]** Importerna i den här bilagan räknas med i gränserna i SPEC-J.2.6: högst 16 begäranden som väntar och 600 den senaste minuten, för bilaga J och K tillsammans. `MSG_SIZE` och ett `MSG_DONE` för `msg_hold` lämnas tidigast före sidans nästa `vy_frame` efter begäran.
- **[SPEC-K.2.15]** En klient utan användare (SPEC-J.2.10) svarar på importerna i den här bilagan med fallets identitet, svar och frö, och lägger ut texter med referensens textformning (SPEC-11.3.2), så att samma fall ger samma handtag, höjder och kuvert. Fallets `text_input` och `key_down` medan en nod bunden till `COMPOSE` eller `FIND` har fokus går till klientens ruta, som i ett fönster.

### K.3 Opkoder

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x12 | `LETTER` | x, y, w, h: f32; letter: u32; look: u8; color: u32; flags: u8 | 27 | 1.8 |
| 0x13 | `COMPOSE` | x, y, w, h: f32; talk: u32; node: u32; look: u8; color: u32; max: u32 | 34 | 1.8 |
| 0x14 | `FIND` | x, y, w, h: f32; node: u32; look: u8; color: u32 | 26 | 1.8 |

- **[SPEC-K.3.1]** `LETTER` skapas bara av `dl_letter`, med den avrundade bredden i `w` och den mätta höjden i `h`. Den som ritar tar texten ur sitt eget förråd, lägger ut den vid `w` i den fasta stilen `look` och ritar den i `color`, med övre vänstra hörnet i `(x, y)`, och klipper den till rutan `(x, y, w, h)`. Under texten ritar den användarens markering (SPEC-K.4.3) och sökträffarna (SPEC-K.2.9). Den litar inte på listan: en `LETTER` vars handtag inte är instansens, vars par av bredd och `look` inte är mätt, vars `look` inte är 0–3, eller vars `h` inte är den höjd den själv mätte, ritar ingenting.
- **[SPEC-K.3.2]** `COMPOSE` ritar klientens skrivruta: utkastet i den fasta stilen och färgen, radbrutet vid `w`, rullat så att markören syns och klippt till rutan, med markör och markering. Klienten ritar om rutan när utkastet, markören eller markeringen ändras, utifrån den senaste listan och utan att anropa sidan: ingen `vy_frame` och ingen händelse följer av att användaren skriver. Omritningen görs bara i de bilder fönstret ändå visar, aldrig i en egen, så att sidans `vy_frame` anropas vid samma tider och med samma `dt_ms` och `now_ms` som om ingen skrev.
- **[SPEC-K.3.3]** `FIND` ritar klientens sökruta på samma sätt, med frågan och antalet träffar.
- **[SPEC-K.3.4]** I rasteriseringens budget (SPEC-5.3.3) kostar en `LETTER`, en `COMPOSE` och en `FIND` som en `RECT` med samma ruta, vad texten än är och hur den än ser ut (SPEC-9.3.7). Klienten lägger ut och rastrerar ett brevs text när paret mäts, utanför sidans frame, och ritar sedan en `LETTER` ur det: i en bild tar den tiden för sin ruta, inte för sin text.

### K.4 Tangenter, pekare och markering

- **[SPEC-K.4.1]** Medan fokus (SPEC-10.3.1) ligger på en nod som är bunden till en `COMPOSE` eller en `FIND` i den senaste listan tar klienten `KEY_DOWN`, `KEY_UP`, `TEXT_INPUT` och `IME_COMPOSE`, och sidan får ingen av dem, utom `KEY_DOWN` och `KEY_UP` för Escape (41). Tab och Skift+Tab flyttar fokus som förut, och sidan får `FOCUS` för noden. Pekarhändelser inom rutan går till klienten och inte till sidan, utom det `POINTER_DOWN` som flyttar fokus dit. Att klistra in (Ctrl+V) i rutan är klientens.
- **[SPEC-K.4.2]** Fokusmarkeringen kring rutan ritar sidan, som annan fokusmarkering (SPEC-10.3.3).
- **[SPEC-K.4.3]** I en `LETTER` med flaggan för markering markerar användaren text genom att dra med den primära knappen. Klienten ritar markeringen, och Ctrl+C (Cmd+C på en Mac) medan den finns lägger den markerade texten i systemets urklipp och lämnas inte till sidan. Sidan får pekarhändelserna som förut, men aldrig vad som är markerat.

### K.5 Tillgänglighet

- **[SPEC-K.5.1]** Det träd klienten lämnar till systemet (SPEC-10.2.1) har brevets text i en nod som `sem_letter` har bundit, utkastet i noden för en `COMPOSE` och frågan i noden för en `FIND`, och markerar dem som förseglade. Det träd sidan har registrerat har ingen av texterna. `vy-cli --dump-semantic` (SPEC-10.2.3) skriver det träd klienten lämnar, med texten och `"sealed": true` i de noderna.

### Utanför bilagan, i klientens egna mått (förslag)

- **SPEC-8.2.7** Från ABI 1.8 kan `messaging` begäras som `messaging` {sealed: true}; ett manifest med
  en lägre `abi` som har `sealed` är ogiltigt. En förseglad sida (SPEC-K.2.1) kan inte begära
  `clipboard`: ett sådant manifest är ogiltigt.
- **SPEC-9.3.7** Vad bilaga K kostar: importerna per byte de läser ur modulens minne, som `msg_open`;
  att öppna, lägga ut och mäta görs i fönstrets process och debiteras inte sidan; `LETTER`, `COMPOSE`
  och `FIND` som en `RECT` av sin ruta (SPEC-K.3.4).
- **SPEC-9.5.7** Var förseglad text finns: i fönstrets process, per instans, aldrig på disk, aldrig i
  en inspelning av devtools (SPEC-11.4.1, som spelar in handtag och höjder och vid uppspelning ritar
  förseglad text som tomma rutor), och glömd när instansen tar slut. Vilka origins som är förseglade
  sparas bredvid svaren om capabilities och glöms inte vid utloggning.
- **SPEC-10.4.3** En `textbox` som bara är bunden till en `COMPOSE` eller `FIND` kräver inte `ime`
  (SPEC-10.4.2): det är klientens ruta.
- **SPEC-11.3.12** Hur klientens skrivruta och sökruta ser ut, och hur klienten frågar om
  vidarebefordran: i den fasta stil och den färg sidan valde (SPEC-K.2.4), med klientens egen markör
  och markering; frågan i klientens rad som SPEC-11.3.11, med båda kontonas namn och ID-tjänst.
  Vilket typsnitt rollen `ui` är bestämmer klienten, och det är detsamma för alla sidor (beslut 35).

## Det semantiska trädet och skärmläsaren

Sidan bygger sitt semantiska träd som förut (SPEC-10.1.1): en `list` med samtalen, en `listitem` per
brev, en `textbox` för skrivrutan. Där en nod ska ha ett brevs text anropar sidan `sem_letter(nod,
brev)` i samma frame. Texten följer aldrig med sidans träd över gränsen mellan processerna.

I fönstrets process slår klienten ihop sidans träd med sitt förråd innan det lämnas till AccessKit
(SPEC-10.2.1): en nod som `sem_letter` har bundit får brevets text som sin text, skrivrutans nod får
utkastet som sitt värde med markören, och sökrutans nod frågan. Klienten markerar noderna som
förseglade, så att en skärmläsare kan säga det. Skärmläsaren läser alltså texten ur klientens träd,
och sidan kan inte se vad den läser, var den läser eller hur länge.

Två saker att veta:

- **Andra program på datorn** som har rätt att läsa tillgänglighetsträdet kan läsa förseglad text,
  som de kan läsa all text i alla program. Signal är likadant. Det är beslut 32.
- **Fokus är värdens** (SPEC-10.3.1) och skrivrutan en vanlig `textbox` i trädet, så Tab och
  skärmläsarens navigering når den som andra fält; det som skrivs går till klienten (SPEC-K.4.1).

## Determinism och konformanssviten

**Princip 5** säger att samma modul, samma input och samma fönster ger samma display list, byte för
byte. Med bilaga K beror sidans lista inte på någon text, bara på handtag och höjder, som kommer som
händelser och svar. Handtagen numreras i den ordning svaren läggs (SPEC-K.2.2), och höjderna räknas
med samma textformning som `dl_text` (SPEC-11.3.2). Samma händelser och svar ger alltså samma lista.
Två brev med samma höjd ger samma lista, och det är ett test
(`two_letters_of_the_same_height_give_the_same_display_list`). Det som beror på texten är pixlarna
klienten ritar, och dem ser sidan inte (SPEC-6.1.1).

Devtools spelar in händelser och svar (SPEC-11.4.1): handtag och höjder, aldrig text, eftersom texten
inte är ett svar till sidan. En uppspelning ger samma lista och ritar förseglad text som tomma rutor
(SPEC-9.5.7).

**Konformanssviten** kör utan användare (SPEC-J.2.10, SPEC-K.2.15). Ett fall för en förseglad sida
anger, som Brevs fall i dag, identiteten, svaren och fröet, och dess relä svarar med kuvert som fallets
frö gör. Klienten öppnar dem, håller texterna och ritar dem, så guldbilden visar breven som användaren
ser dem. Fallets semantiska träd är det klienten lämnar, med texterna och `"sealed": true`. Fallets
`text_input` medan skrivrutan har fokus skrivs i rutan, och fallets Enter ger ett kuvert som fallets
relä tar emot, byte för byte detsamma varje gång. Texterna i ett fall är testdata och skyddar ingenting
(hotanalysen, punkt 16).

Sviten prövar dessutom det en guldbild inte visar: att ingen byte av ett brevs text finns i modulens
minne efter någon frame (`sealed_text_never_enters_module_memory`), att sidan inte får en tangent
medan skrivrutan har fokus, och att ett brev inte ritas vid en bredd som inte är mätt. Testerna står
sist.

**SPEC-12.3.1**: bilaga K i `SPEC.md` blir omkring 14 KB, alltså omkring 3 500 tokens för varje
crate. `vy-shell` har i dag 5 387 tokens kvar under taket. Fönstrets del av bilagan får därför inte
ligga i `vy-shell`: förslaget är en ny crate `vy-sealed` med förrådet, utläggningen, skrivrutan,
sökrutan, markeringen och sammanslagningen av trädet, som `vy-shell` och `vy-cli` använder (beslut
31). Det är också den lilla, granskade delen som beslut 3 talar om. Inga nya beroenden behövs:
textformningen och rasteriseringen finns i `vy-render`.

## Ägarbeslut för steg 2

Numrerade efter besluten i `docs/brev/README.md` (1–21). Alla är tagna den 16 december 2026: 22 av
ägaren ("du gör din grej hela vägen ut"), 23 och 24–35 av ägarens ombud enligt rekommendationen.
Ägaren kan ändra dem ombudet har tagit. Beslut 35 kom till efter granskning 0111 (fynd 3) och står
efter 34.

| Nr | Beslut | Rekommendation |
| --- | --- | --- |
| 22 | Bilaga K som ABI 1.8: tio importer, tre händelser, tre opkoder och ingen ny capability | **Beslutat av ägaren**: bygg det nu, före den externa granskningen, som görs före en publik lansering (beslut 4, ändrat samma dag). Rekommendationen var att bygga efter granskningen; steg 2 ändrar inget i kryptografin, men den del som ska granskas växer. |
| 23 | Nyttolastens art i bilaga J **innan den fryses**: en byte först i varje brevs nyttolast, 0 text och 1 sidans data; `msg_seal` tar arten, `msg_open` säger den, och SPEC-J.2.3 får svara `E_DENIED` för text från en förseglad origin, som SPEC-J.2.4 redan får | **Beslutat**, taget den 16 december 2026 av ägarens ombud, enligt rekommendationen: ja, nu. Byggt i SPEC-J.2.3, J.2.4 och J.2.9 (spec-commitet `64b5d59`) och i `vy_brev::payload`, plånboken, körmiljön, fönstret, SDK:t och sidan. Att klienten får svara `E_DENIED` för text från en förseglad origin står i SPEC-J.2.3 (spec-commitet `04141d7`, granskning 0111, fynd 4); SPEC-K.2.1 säger när en origin är förseglad. |
| 24 | Hur en origin blir förseglad: sidan ber om det i manifestet (`messaging` {sealed: true}), och klienten minns det för origin så att en senare version utan `sealed` inte får klartext; bara användaren tar bort det, i klientens inställningar | **Beslutat** av ägarens ombud den 16 december 2026, enligt rekommendationen. Ja. Alternativen är sämre: att varje 1.8-klient nekar klartext till alla sidor bryter sidor för 1.7, och ett val bara i klientens inställningar skyddar bara den som hittar det. |
| 25 | Mått: höjden för högst fyra par av bredd och fast stil per brev (SPEC-K.2.4), bredden avrundad nedåt till 64 logiska pixlar och minst 192, och ett brev ritas bara vid ett mätt par | **Beslutat** av ägarens ombud den 16 december 2026, enligt rekommendationen. Ja. Sidan lär sig antalet rader vid högst fyra bredder i klientens egna stilar: längden i steg om en rad, minst omkring 16 tecken i den största stilen vid 192 pixlar, och något om var långa ord bryter raderna. Det är mer än kuvertets längd säger, men sidan kan inte rikta måttet mot ett visst ord, eftersom typsnittet och storlekarna är klientens (beslut 35). Med sidans eget typsnitt vore höjden ett orakel: en ligatur för ett ord ger ja eller nej, fyra frågor per brev (granskning 0111, fynd 3). En tabell över alla bredder vore enklare för sidan men ger en övertagen flikprocess radbrytningen vid varje bredd. |
| 26 | Sökning i steg 2: klientens sökruta (`dl_find`), och sidan får bara veta vilket brev användaren stegar till; en *läsare* (en andra modul utan nät, lagring och klocka, bilaga J.3) först senare | **Beslutat** av ägarens ombud den 16 december 2026, enligt rekommendationen. Ja. Sökningen är P0 (CON-006), och sökrutan kräver ingen ny körmiljö. Läsaren behövs för sammanfattning och förhandsvisning och är en egen bilaga med egen hotanalys. |
| 27 | Urklipp: en förseglad sida får aldrig `clipboard`, och klienten kopierar | **Beslutat** av ägarens ombud den 16 december 2026, enligt rekommendationen. Ja. Annars kopierar sidan ett brev med `msg_copy` och läser tillbaka det. |
| 28 | Vidarebefordran: klienten frågar i sin rad varje gång, eller bara när mottagaren är utanför brevets samtal | **Beslutat** av ägarens ombud den 16 december 2026, enligt rekommendationen. Varje gång. Det är en sällsynt handling, och den är den enda vägen ut för en text. |
| 29 | Länkar i förseglad text | **Beslutat** av ägarens ombud den 16 december 2026, enligt rekommendationen. Inte klickbara i steg 2, och ingen förhandsvisning. En klickbar länk är ny yta i klientens del (adresser, nya flikar, en fråga till), och förhandsvisningen hör till läsaren. |
| 30 | Formatering i förseglad text (MSG-016) | **Beslutat** av ägarens ombud den 16 december 2026, enligt rekommendationen. Ingen i steg 2. I steg 4 en liten fast formatering som klientens del läser, utan något språk (princip 6). |
| 31 | Var klientens del ligger: en ny crate `vy-sealed` med förrådet, utläggningen, rutorna, markeringen och sammanslagningen av trädet | **Beslutat** av ägarens ombud den 16 december 2026, enligt rekommendationen. Ja. Den håller `vy-shell` under SPEC-12.3.1 och gör det granskade avgränsat. Inga nya beroenden. |
| 32 | Tillgänglighet: förseglad text lämnas till systemets tillgänglighets-API som annan text, så att andra program med den rätten kan läsa den | **Beslutat** av ägarens ombud den 16 december 2026, enligt rekommendationen. Ja, och klienten säger det i sina inställningar. Att dölja texten för hjälpmedel stänger ute den som använder skärmläsare. |
| 33 | Devtools: en inspelning har handtag och höjder och aldrig text, och en uppspelning ritar tomma rutor | **Beslutat** av ägarens ombud den 16 december 2026, enligt rekommendationen. Ja. En inspelning är en fil, och text i den vore text i vila. |
| 34 | Sidan kan rita text som ser ut som ett brev men inte är det; klienten kan inte märka förseglad text så att sidan inte kan härma märket, eftersom sidan ritar var den vill i sin yta | **Beslutat** av ägarens ombud den 16 december 2026, enligt rekommendationen. Godta, och säg det. Bilaga K skyddar det användaren läser och skriver från sidan, inte användaren från en sida som visar falska brev. Skärmläsaren får klientens märkning (SPEC-K.5.1), som sidan inte kan göra. |
| 35 | Typsnitt för förseglad text: klientens roll `ui`, med `emoji` för de tecken den saknar, vikten 400 och fyra fasta storlekar, 14, 16, 20 och 24 logiska pixlar; sidan väljer storleken och färgen, aldrig typsnitt eller vikt, och samma gäller skrivrutan och sökrutan | **Beslutat** av ägarens ombud den 16 december 2026, enligt rekommendationen. Ja. Ett typsnitt bestämmer hur text blir glyfer, och med sidans eget typsnitt blir måttet en fråga om vad texten säger (granskning 0111, fynd 3). `mono` tas inte med, eftersom lika breda tecken vid smala bredder gör höjden till ett räkneverk för tecken. Det kostar att brev i en förseglad sida ser ut som klientens text och inte som sidans. |

## Tester när steget byggs

Varje mening i bilagan får sina `spec_k_*`-tester. Utöver dem:

| Test | Var | Visar |
| --- | --- | --- |
| `sealed_text_never_enters_module_memory` | `vy-cli` | efter varje frame i ett fall med tre brev och en skrivruta söks modulens minne efter varje text och utkast: ingen byte av dem finns där |
| `sealed_text_stays_in_the_window_process` | `vy-shell` | inget meddelande från fönstrets process till flikprocessen bär en byte av en text, ett utkast eller en fråga |
| `sealed_text_measures_at_most_four_widths_per_letter` | `vy-sealed`, `vy-shell` | det femte paret får `E_QUOTA`, också när flikprocessen frågar själv |
| `a_letter_is_drawn_only_at_a_measured_width`, `a_letter_costs_the_page_by_its_box` | `vy-runtime`, `vy-render` | inget ritas vid ett omätt par; kostnaden är rutans, lika för två texter med samma höjd |
| `two_letters_of_the_same_height_give_the_same_display_list` | `vy-cli` | sidans lista beror inte på texten |
| `sealed_compose_sends_no_key_or_text_to_the_page`, `the_compose_box_redraws_without_calling_the_page` | `vy-shell`, `vy-cli` | inga tangenter, ingen text och ingen `vy_frame` medan användaren skriver; Escape går fram |
| `sealed_send_goes_only_to_the_conversations_members` | `vy-sealed` | Enter förseglar till samtalets mottagare och ingen annan |
| `forward_asks_in_the_clients_row_every_time` | `vy-cli` (`brev_shell_tests.rs`) | beslut 28 |
| `plain_open_is_refused_for_a_sealed_origin`, `a_sealed_origin_stays_sealed_after_an_update_without_sealed` | `vy-shell` | beslut 24 och SPEC-K.2.1 |
| `page_data_never_draws_as_a_letter_and_text_never_reaches_the_page` | `vy-id`, `vy-sealed` | beslut 23: arten håller åt båda hållen; den första halvan finns för steg 1 (`page_data_never_draws_as_a_letter` i `modules/brev`) |
| `search_results_are_drawn_never_returned` | `vy-sealed`, `vy-cli` | bara `MSG_SHOW` för den träff användaren går till |
| `the_exposed_tree_has_the_text_and_the_pages_tree_does_not` | `vy-shell`, `vy-cli` | SPEC-K.5.1 |
| `a_sealed_page_cannot_have_clipboard`, `copy_needs_a_press_and_never_reaches_the_page` | `vy-manifest`, `vy-runtime` | beslut 27 |
| `handles_are_numbered_in_order_and_die_with_the_instance` | `vy-runtime` | SPEC-K.2.2 och determinismen |
| `devtools_record_no_sealed_text` | `vy-shell` | beslut 33 |
| `a_sealed_letter_is_measured_with_the_clients_font` | `vy-sealed`, `vy-runtime` | beslut 35 och SPEC-K.2.4 (granskning 0111, fynd 3): en sida vars eget typsnitt ger en ligatur för ett ord bredd och allt annat ingen får samma höjder för en text med och utan ordet; ett `look` utanför 0–3 och en bredd under 192 är `E_ARG` |
| `typing_does_not_change_the_pages_frame_times` | `vy-shell`, `vy-cli` | SPEC-K.3.2 (fynd 9): samma fall med och utan `text_input` i skrivrutan ger sidan samma `dt_ms` och `now_ms` i varje frame, och fönstret visar lika många bilder |
| `a_letter_is_laid_out_once_when_it_is_measured` | `vy-sealed` | SPEC-K.3.4 (fynd 9): att rita en `LETTER` i en bild lägger inte ut och rastrerar inte texten på nytt; bildens tid beror på rutan och inte på texten |
| `brev2-800x600@1-samtal`, `brev2-800x600@1-skriv` | `conformance/` | guldbilder med förseglad text och skrivruta, och det träd klienten lämnar |
