# Förslag: bilaga J, ABI 1.7 – förseglade brev

> **Infört.** Bilagan står sedan steg 1 i `SPEC.md` (bilaga J, "ABI 1.7 under arbete"), och det
> är den som gäller. Det här är förslaget som det såg ut, kvar som bakgrund. Det som skiljer:
> `msg_seal` ger inte `E_GESTURE` utan ber om ett tryck först när plånboken säger att en fråga
> behövs, och svarar annars `E_DENIED`; `E_NET` från `msg_seal` och `msg_open` när avsändarens
> certifikat har gått ut och plånboken inte har pinnat nyckeln (beslut 17); klientens egna mått
> står i SPEC-9.3.6, SPEC-9.5.6 och SPEC-11.3.11; och J.2.10 säger hur en klient utan användare
> svarar. Sedan steg 1b (dold avsändare) säger J.2.9 att kuvertet döljer sin avsändare, och J.2.4:s
> gräns för ett kuvert är 34 322 byte. Sedan beslut 23 bär varje brev en art, text eller sidans data; J.2.4:s
> läge 1 gäller ett konto användaren inte har skrivit till, tills användaren skriver (granskning
> 0111); och J.2.3 nämner `E_DENIED` för text från en förseglad origin, vilket ingen origin är i 1.7.

> **Förslag, inte normativt.** Det här är texten som bilaga J i `SPEC.md` skulle få, skriven i
> specens stil så att den kan läsas och prövas. Inget av den står i `SPEC.md`, och ingen kod
> följer den än. Den förs in med ett eget `spec:`-commit först när ägaren har sagt ja, med
> statusraden "ABI 1.7 under arbete (bilaga J)". Hotanalysen står i
> `docs/reviews/hotanalys-brev.md`, bakgrunden i `docs/brev/README.md`.
>
> Numren (import 49–51, händelse 22, capability 8) förutsätter att ABI 1.6 (bilaga I) inte får
> fler importer, händelser eller capabilities innan den fryses. Får den det flyttas numren här.
>
> Bilagan tar bara med det steg 1 behöver: brev i klartext till sidan, med nycklarna i
> klientens plånbok. Steg 2, förseglad text som sidan aldrig ser, kräver fler importer och står
> skisserad sist (J.3) som en senare minor-version. Den här bilagan är skriven så att steg 2 inte
> behöver ändra något i den: klienten får alltid neka klartext (SPEC-J.2.4).

---

## Bilaga J: ABI 1.7

Tillägg till ABI 1.6 enligt SPEC-5.3.5, SPEC-D.1.2, SPEC-E.1.2, SPEC-F.1.2, SPEC-G.1.2, SPEC-H.1.2 och
SPEC-I.1.2: nya nummer, inga ändrade. §5, bilaga A, C, D, E, F, G, H och I står orörda och gäller fullt ut
i en 1.7-klient. Bilagan gäller ABI:ts minor-version, den som står i manifestets `abi`. Hotanalys:
`docs/reviews/hotanalys-brev.md`. Bilagan fryses med den första klient som släpps med `abi_version()` 107
(SPEC-J.1.2); statusraden överst säger vilken release det är.

### J.1 Version

- **[SPEC-J.1.1]** ABI 1.7 är ABI 1.6 med tilläggen i den här bilagan: en 1.7-klient returnerar 107 från `abi_version()` och ger `abi_minor` 7 till `vy_init`, och ingen signatur, opkod, händelse eller kod ur 1.0 till 1.6 är ändrad eller borttagen.
- **[SPEC-J.1.2]** ABI 1.7 fryses när den första klient som har den släpps. Efter det ändras ingenting i den här bilagan inom 1.x, liksom §5, bilaga A, C, D, E, F, G, H och I inte ändras sedan ABI 1.0 till 1.6 frystes; det som kommer till i en senare minor-version får nya nummer i en bilaga för den versionen.

### J.2 Brev

En sida kan be klienten försegla och öppna brev mellan användaren och andra Vy-ID-konton. Nycklarna
som gör det finns i klientens plånbok (`vy_id::wallet`), i den process som har fönstret, och aldrig i
sidan: sidan lämnar text och får ett kuvert, lämnar ett kuvert och får text. Kuvertet är det enda sidan
skickar till sitt relä, och ingenting i det öppnas av reläet. Formaten står i `crates/vy-brev`.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 49 | `msg_device(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 1.7 |
| 50 | `msg_seal(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 1.7 |
| 51 | `msg_open(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 1.7 |

| Typ | Namn | a | b | c | d | Från |
| --- | --- | --- | --- | --- | --- | --- |
| 22 | `MSG_DONE` | begärans id | 0, eller en felkod | ptr | len | 1.7 |

| Id | Capability | Från |
| --- | --- | --- |
| 8 | `messaging` | 1.7 |

- **[SPEC-J.2.1]** `messaging` är en capability som är ny i 1.7: ett manifest med `abi` 1.7 eller senare får begära den som `messaging` {}, och dess id i `CAPABILITY` är 8. Den beviljas aldrig utan fråga och aldrig i begränsat läge (SPEC-7.4.3), inte heller för en sida som SPEC-7.4.7 eller SPEC-7.4.8 gäller. Klienten frågar användaren första gången sidan anropar `msg_device`, i sin egen rad som SPEC-G.2.1 säger, och frågan säger vilken sajt som frågar och vad ett ja betyder: att sajten får veta vem användaren är (kontots namn, nummer och ID-tjänst, som för `identity`) och att klienten gör en enhet åt användaren för sajten, med nycklar som stannar i klienten, och förseglar och öppnar brev i användarens namn när sidan ber om det. Frågan ställs också när ingen identitet finns, och besvaras då som i SPEC-G.2.1; ett nej sparas och gäller lika vem som än ger det. Svaret gäller origin (SPEC-9.5.1) och det konto det gavs för, och tas tillbaka som SPEC-G.2.6 säger för `identity`: när användaren tar tillbaka det, eller loggar ut, får varje öppen sida med origin `CAPABILITY` med `a = 8` och `b = 0`, och plånboken förseglar och öppnar ingenting mer för origin.
- **[SPEC-J.2.2]** `msg_device(ptr, len)` är ny i 1.7 med signaturen ovan, den fyrtionionde importen i förteckningen. Byten vid `ptr` är en åtgärd i en byte, 1 *publicera* eller 2 *bevisa*, och en fråga från sidans relä, 1–1 024 byte. Den är ett undantag från SPEC-5.3.1 som `id_sign` (SPEC-G.2.2): en sida vars manifest begär `messaging` får anropa den innan användaren har svarat, och det är anropet som får klienten att fråga. Den prövar i den här ordningen och returnerar det första som gäller: `E_DENIED` när manifestet inte begär `messaging`, när sidan körs i begränsat läge, eller när användaren har svarat nej för origin; `E_ARG` när `len` är under 2 eller över 1 025, åtgärden inte är 1 eller 2, eller byten inte ligger i modulens minne; `E_RATE` enligt SPEC-J.2.6; `E_GESTURE` när klienten skulle behöva fråga användaren något för att svara och instansen inte har ett oanvänt tryck inom 1 s (ett tryck som i SPEC-G.2.2); annars begärans id. Svaret är `MSG_DONE` (SPEC-J.2.5). Med åtgärden 1 är dess byte enhetens publicering för reläet: kontots Vy-ID-certifikat, enhetens certifikat signerat med kontots nyckel, en signerad förnyckel och de engångsnycklar som inte publicerats förut, signerat med enhetens nyckel över origin och frågan (`vy_brev::Device::publication`). Med åtgärden 2 är det enhetens bevis för reläet, dess id och en signatur över origin och frågan (`vy_brev::Device::prove`). Plånboken gör enheten för origin och konto första gången den behövs. Origin är den klienten hämtade sidan från, skriven som i SPEC-G.2.4, aldrig en sidan uppger.
- **[SPEC-J.2.3]** `msg_seal(ptr, len)` är ny i 1.7 med signaturen ovan, den femtionde importen i förteckningen. Byten vid `ptr` är mottagaren och texten: en byte 1 följd av ett nyckelpaket från reläet med längden i två byte (`vy_brev::Published::bundle`), för en ny session, eller en byte 2 följd av en sessions id (16 byte); sedan textens längd i fyra byte och texten, högst 32 768 byte. Den prövar i den här ordningen och returnerar det första som gäller: `E_DENIED` som i SPEC-J.2.2, eller när `messaging` inte är beviljad; `E_ARG` när `len` är över 40 960, byten inte ligger i modulens minne eller inte har den formen; `E_RATE` enligt SPEC-J.2.6; `E_GESTURE` när mottagaren är ett konto som plånboken inte har brevväxlat med för origin, eller ett vars nyckel har bytts sedan, och instansen inte har ett oanvänt tryck inom 1 s; annars begärans id. Plånboken prövar själv nyckelpaketets signaturer, att dess Vy-ID-certifikat är utfärdat av en ID-tjänst den litar på (SPEC-J.2.8) och att certifikatets nyckel är den som signerade enheten. Ett konto plånboken inte har brevväxlat med för origin, och ett vars nyckel har bytts, får inget kuvert förrän användaren har sagt ja i klientens egen rad, där klienten säger kontots namn och ID-tjänst och, vid ett byte, att nyckeln är en annan än förut. Svaret är `MSG_DONE`: med `b = 0` sessionens id (16 byte), mottagarens enhets id (16 byte) och kuvertet; med `b = E_DENIED` sade användaren nej, eller också prövades nyckelpaketet inte; med `b = E_ARG` fanns ingen sådan session.
- **[SPEC-J.2.4]** `msg_open(ptr, len)` är ny i 1.7 med signaturen ovan, den femtioförsta importen i förteckningen. Byten vid `ptr` är ett kuvert, högst `vy_brev::envelope::MAX_ENVELOPE` byte. Den prövar i den här ordningen och returnerar det första som gäller: `E_DENIED` som i SPEC-J.2.3; `E_ARG` när `len` är 0 eller över gränsen, eller byten inte ligger i modulens minne; `E_RATE` enligt SPEC-J.2.6; annars begärans id. Den kräver aldrig ett tryck och frågar aldrig användaren. Svaret är `MSG_DONE`: med `b = 0` sessionens id (16 byte), ett läge i en byte (0 ett konto plånboken känner med samma nyckel, 1 ett första brev från ett konto den inte känner, 2 ett känt konto med en ny nyckel), ID-tjänstens värd med längden i en byte, kontots nummer (16 byte), kontots namn med längden i en byte, avsändarens enhets id (16 byte), textens längd i fyra byte och texten; med `b = E_ARG` öppnades kuvertet inte, av vilket skäl som helst (fel form, en annan mottagare, en annan session, ändrat, sett förut eller för gammalt), och sidan får inte veta vilket. Med läget 2 visar klienten bytet i sin egen yta (SPEC-9.6.1). Klienten får alltid svara `b = E_DENIED` i stället för att lämna text till sidan, när användaren har bestämt att text från origin bara visas förseglad; det är ett svar som en sida ska tåla.
- **[SPEC-J.2.5]** En begäran som fått ett id får exakt ett svar, `MSG_DONE` med begärans id i `a`. Med `b = 0` är `c` och `d` pekare och längd för svarets byte, lagda i modulens minne genom `vy_alloc` och giltiga tills hanteraren returnerar, som för `TEXT_INPUT`. Med `b = E_OOM` gav `vy_alloc` ingen plats, som i SPEC-G.2.3, och det sidan bad om är inte gjort: ett kuvert som förseglades kastas och dess sessions kedja står kvar där den stod före, och ett kuvert som öppnades är inte öppnat. Med en felkod är `c` och `d` 0. En sida som lämnas eller laddas om får inget svar på det som väntade, och det som väntade görs inte.
- **[SPEC-J.2.6]** En instans har högst 16 begäranden som väntar på sitt svar, och högst 600 begäranden den senaste minuten enligt värdens klocka; en begäran utöver det får `E_RATE`.
- **[SPEC-J.2.7]** Plånbokens nycklar finns bara i den process som har fönstret, som identitetens (SPEC-G.2.5). En klient som kör sidan i en egen process låter flikprocessen be om publiceringar, bevis, kuvert och texter, men aldrig göra något av dem. Fönstrets process prövar själv det SPEC-J.2.2 till SPEC-J.2.6 säger: manifestet, användarens svar, trycket, att fliken visas och att fönstret har fokus innan den frågar något, och sidans begäranden per minut. Den förseglar och öppnar bara för den origin den själv hämtade sidan från och det konto som är inloggat, och dess sessioner, enheter och svar för en origin används aldrig för en annan.
- **[SPEC-J.2.8]** Vilka ID-tjänster plånboken litar på för andras certifikat, hur den sparar enhetens nycklar och sessioner, och hur den frågar och visar ett nyckelbyte, är klientens eget mått och inte en del av ABI:t (förslag: SPEC-9.5.6 och SPEC-11.3.11). Ett meddelandes text sparar plånboken aldrig.
- **[SPEC-J.2.9]** Det ett kuvert bär, och hur det förseglas, är `vy_brev`s format i den version kuvertets första byte anger. En 1.7-klient förseglar med version 1 och öppnar bara den.
- **[SPEC-J.2.10]** En klient utan användare, som headless-rendering och konformanssviten, svarar på importerna som den här bilagan säger med den identitet, de motparter och de svar fallet anger: fallets identitet som i SPEC-G.2.8, motparternas enheter och kuvert, och om användaren svarar ja eller nej på varje fråga. All slump plånboken använder kommer då från fallets frö, så att samma fall ger samma kuvert och samma svar, byte för byte. Svaret kommer före nästa händelse eller `vy_frame`.

### J.3 Skiss, inte en del av 1.7: förseglad text (steg 2)

Inte normativt, och inte en del av förslaget till 1.7. Steg 2 kräver en senare minor-version med en
egen bilaga och en egen hotanalys. Det skisseras här bara för att visa att J.2 inte stänger vägen.
Förslaget som gör skissen till importer står i `docs/brev/bilaga-K-forslag.md` (ABI 1.8).

- `msg_open` får en form som ger ett handtag, ett `i32` som sidan inte kan läsa något ur, i stället för
  text. Handtaget gäller instansen och dör med den.
- `dl_sealed(handle, x, y, w, style) -> i64` lägger en opkod i listan som klienten ritar med texten
  bakom handtaget. Den svarar med höjden, aldrig bredden, och för högst fyra bredder per handtag,
  avrundade till 64 logiska pixlar: varje ny bredd säger sidan något om var raderna bryts.
- `msg_compose(x, y, w, h)` lägger klientens egen skrivruta i sidans yta. Medan den har tangenterna
  går ingen `KEY_DOWN`, `TEXT_INPUT` eller `IME_COMPOSE` till sidan, och Enter förseglar texten till
  konversationens mottagare, som klienten känner, och ger sidan kuverten.
- En konversation är ett handtag på en mottagarlista som användaren har godkänt i klientens rad. Att
  vidarebefordra ett handtag till någon utanför den kräver ett nytt ja där.
- Sökning, sammanfattning och länkförhandsvisning görs av klientens granskade del eller av en
  *läsare*: en andra modul i paketet som klienten kör utan nät, utan lagring och utan klocka, och vars
  enda utdata är en display list i en ruta som sidan anvisat. Ingenting går tillbaka till sidan, och
  läsaren körs i fasta tidsluckor så att dess arbete inte syns i sidans klocka.
- En klient som har förseglad text svarar `E_DENIED` på klartextformen för en origin där användaren
  valt det (SPEC-J.2.4), så att en äldre eller elak version av sidan inte kan be om klartext i stället.

### Utanför bilagan, i klientens egna mått (förslag)

- **SPEC-8.2.6** Från ABI 1.7 finns capabilityn `messaging` {}: ett manifest med `abi` 1.7 eller senare
  får begära den, och ett manifest med en lägre `abi` som begär den är ogiltigt. Den beviljas aldrig
  automatiskt, aldrig utan fråga och aldrig i begränsat läge (SPEC-J.2.1).
- **SPEC-9.3.6** Vad importerna i bilaga J kostar av frame-budgeten: per byte som kopieras ur och in i
  modulens minne, som `id_sign`. Att försegla och öppna görs i plånbokens tråd och debiteras inte sidan.
- **SPEC-9.5.6** Var plånboken sparar enhetens nycklar, förnycklar, sessioner och pinnade konton: i en
  fil bredvid identiteten (SPEC-9.5.5), läsbar bara för användaren, och som glöms med den när
  användaren loggar ut. Aldrig ett meddelandes text. (Ägarbeslut 6 i `docs/brev/README.md`.)
- **SPEC-11.3.11** Hur klienten frågar om `messaging`, om en ny motpart och om ett nyckelbyte: i sin egen
  rad som SPEC-11.3.8 säger, med kontots namn och ID-tjänst och, vid ett byte, säkerhetsnumret för det
  gamla och det nya.
