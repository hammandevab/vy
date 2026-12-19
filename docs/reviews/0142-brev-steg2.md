# Granskning 0142 – brev-steg2: vidarebefordran och markering i brev

Granskat: fyra commits på grenen `brev-steg2` ovanpå `37ef396` (`brev-rutan`, PR #96): `8f5b760`,
`0317af4`, `3ad3e04` och `f349437`. Jag skrev inte koden och har inte ändrat i den. Det jag prövade
utöver testerna gjorde jag i en kopia utanför grenen, som är borttagen, eller läste i koden.

**Dom.** Slå ihop efter fynd 1. Vidarebefordran kräver fönstrets eget tryck och ett ja i
klientens rad varje gång. Sidan får inte veta vad användaren har markerat, och en kopierad
markering klistras inte in i någon sida. Men frågan före en vidarebefordran visar bara kontonas
namn, utan ID-tjänst. Den frågan är den enda vägen ut för en text (beslut 28), så det blockerar
(fynd 1). Markeringen har tre luckor som bör stängas före frysningen av bilaga K (fynd 2–4).

**Vad ändrades.**

- `msg_forward` svarade alltid `E_DENIED` i fönstret. Nu frågar fönstret i sin rad ("Brevet från X
  skickas till Y", Skicka/Avbryt). Ett nej ger `E_DENIED`. Ett ja förseglar texten till samtalets
  mottagare, och sidan får byten som i `MSG_SENT`. Plånbokens svar på `msg_talk` bär nu kontots
  namn, men bara till fönstret.
- Användaren markerar i en `LETTER` med flaggan genom att dra. Ctrl+C lägger texten i urklippet
  och i listan över kopierade brev, och sidan får inte tangenten.
- Ett skickat utkast räknas en gång mot taket på 16 MiB (0116, fynd 5).
- Tre platshållare blev riktiga tester, och testet för 0113, fynd 7, är inte längre ignorerat.

**Spec-id som berörs.** SPEC-K.2.10, SPEC-K.4.3, SPEC-9.5.7 och SPEC-K.2.2. Bilaga K är under
arbete. `SPEC.md` är orörd.

**Risk.** Med fynd 1 kan en elak sida få användaren att skicka ett brev till fel konto med samma
namn. Fynd 2 kan ge en sida ett brevs text i urklippet utan att användaren vet om det, och sedan
kan användaren klistra in det i ett annat program.

**Bevis** (felsökningsbygge).

- fmt är rent. clippy med `-D warnings` är rent för `vy-shell`, `vy-sealed`, `vy-render` och
  `vy-cli`.
- `vy-sealed`: 18 gröna. `vy-shell --lib`: 125 gröna och 2 ignorerade (gamla).
- `vy-cli --lib`: `brev` 16, `sealed` 9, `spec_k_` 15, `spec_9_5` 2, `review_0116` 7 och
  `spec_12_3_1` 2, alla gröna och inga ignorerade.
- `review_0113` 5 av 5 och `vy-id` `brev_wallet_a_talk…` gröna. `spec_trace.py` spårar 302 av 302.
- Tokentaket: `vy-shell` har 368 672 av 400 000 (31 328 kvar).
- Mutationer. Var och en fäller sitt test:
  - namnen omkastade i frågan (`spec_k_2_10`)
  - ingen kopiering, markeringen utanför listan över kopierade brev eller markeringen inte ritad
    (`spec_k_4_3` i `vy-cli`)
  - ingen klippning av trycket (`spec_k_4_3` i `vy-sealed`)
  - brevets text i devtools logg, eller förseglade origins glömda vid utloggning (`spec_9_5_7`)
  - var och en av de tre ändringarna i kvoten (`a_sent_draft_counts_once_in_the_quota`)
  - namnet med i sidans svar på `msg_talk` (`spec_k_2_7`)
- Två mutationer överlever: fynd 6 och 7.

**Nya beroenden.** Inga.

**Hotbild.** Ingen ny import. Hotanalysen lovar mer än koden håller i tre meningar:
- punkt 5, "läser vart": fynd 1
- testraden för K.4.3, "där sidans klipp låter det synas": fynd 3
- punkt 1, "kan inte skicka text i användarens namn": fynd 8

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Frågan utan riktigt tryck? | Nej. Fönstret prövar själv `msg_press_ms`: ett tryck som fönstret gav sidan inom 1 s, i fliken som visas, i ett fönster med fokus, när ingen annan fråga eller inloggning väntar. Frågan förbrukar trycket. Jag skickade ett `MsgRequest` för vidarebefordran utan tryck, som en övertagen flikprocess skulle göra. Ingen fråga ställdes. |
| Nöta ner användaren? | En fråga per tryck. Medan en fråga visas får nästa begäran `E_DENIED`. Ett nej räknas genast. Sidan kan ändå fråga vid varje tryck, som beslut 28 säger (fynd 9). |
| Byta brev eller mottagare mellan fråga och ja? | Nej. Handtag används aldrig igen, och ett brevs text ändras inte. Ett samtals mottagare byts bara mot den session plånboken gjorde med samma konto. Släpper sidan brevet eller samtalet före svaret blir ett ja `E_DENIED`. |
| Ett konto användaren aldrig sagt ja till (K.2.7)? | Nej. Ett samtal finns bara efter ett ja eller till ett känt konto. Förseglingen bär samtalets `approved`. Har nyckeln bytts sedan dess svarar plånboken `Refused::Yes`, och eftersom trycket är förbrukat blir svaret `E_DENIED`. |
| Riktiga namn? | Ja. Namnen kommer ur plånbokens svar (`msg_open` och `msg_talk`), inte från sidan, och `name_ok` tillåter bara a–z, 0–9 och _, högst 20 tecken. Men ID-tjänsten saknas (fynd 1). |
| Ett ja räknas som i 11.3.8? | Ja. Det är samma rad och samma vapning (`ask_since`, `DIALOG_ARM_MS`) som för de andra frågorna. Det är inte prövat särskilt för vidarebefordran. |
| Läcker namnet? | Nej. Sidan får handtag och enhet, 20 byte, och testet för K.2.7 fångar en byte till. Namnet finns bara hos plånbokens tråd och fönstret, aldrig i ett `ToTab`. Se fynd 9 om en reservväg. |
| Lär sig sidan något om markeringen? | Inte texten och inte listan. En omritning anropar inte sidan (`frame_dirty` sätter inte igång någon `Tick`). Men släppet av C avslöjar om något var markerat (fynd 4). |
| Fejka `LETTER` eller flaggan? | Bara instansens egna handtag, med ett mätt par och den mätta höjden, går att markera, och kopian är alltid texten i ett av instansens brev. Men ett osynligt eller täckt brev går också att markera (fynd 2). |
| Klippen | Trycket prövas mot den synliga delen, men inte draget (fynd 3). |
| Listan över kopierade brev (K.2.11) | Ja. Testet kontrollerar att Ctrl+V i sidan inte ger något. |
| Testet för 9.5.7 | Delvis på riktigt (fynd 6). |
| Kvoten | Ingen dubbelräkning och inget glidande. En inklistring kortas vid en teckengräns (`Draft::insert`). Den kan dela ett tecken som användaren ser som ett, till exempel en accent eller en ZWJ-följd. Det är ofarligt: användaren ser rutan före Enter. Men se fynd 5. |

## Fynd

**1 (blockerar, liten rättning). Frågan före en vidarebefordran visar namnen utan ID-tjänst.**

- Ett namn är bara unikt hos sin ID-tjänst. Frågan om en motpart säger därför "Kontot bosse hos
  id.exempel.test" (SPEC-11.3.11). `chrome::Ask::Forward` har inget fält för tjänsten.
- Sidan väljer samtalet. Har användaren en gång skrivit till bosse hos en annan tjänst behövs inget
  nytt ja (K.2.7), och frågan säger bara "till bosse". Samma sak gäller "från".
- Rättning: låt plånbokens svar på `msg_talk` bära tjänstens värd också, bara till fönstret. Ett
  brevs värd finns redan i byten från `msg_open`. Skriv "bosse hos tjänst" i varje bredd, med
  värden kortad som i SPEC-11.3.8.
- Testvärlden har en enda ID-tjänst, så det här är läst i koden och inte kört.

**2 (före frysningen). Ett osynligt eller täckt brev går att markera och kopiera.**

- Jag ritade en `LETTER` med flaggan i färgen 0 (helt genomskinlig) och en ogenomskinlig `RECT`
  över hela sidan. Ett drag markerade ändå hela "hemlig kod 4711".
- I fönstret går Ctrl+C till brevets markering före värdens markering av sidans text. Den som tror
  att den kopierar en kod som sidan visar lägger alltså ett brev i systemets urklipp, utan fråga.
  Beslut 37 slopade frågan just för att markeringen är användarens egen.
- Sidan kan inte läsa tillbaka texten, men den kan be användaren klistra in den i ett annat
  program.
- Förslag:
  - Låt bara ett synligt brev gå att markera: färgen har en alfa över en gräns, och ingen senare
    opkod täcker trycket. Klienten har hela listan.
  - Eller rita markeringen över sidan, och skriv i klientens rad en stund "kopierat ur ett brev".
- K.4.3 eller K.3.1 behöver säga vilket.

**3 (före frysningen). Markeringen når förbi sidans klipp.**

- Bara trycket prövas mot den synliga delen (`seen`). Draget klipps inte.
- Försök: ett klipp som visar x 0–40 av ett brev som börjar vid x 10. Ett drag från 11 till 400
  markerade hela texten.
- Rättning: klipp pekaren till `seen` i `Instance::pointer`, och lägg till fallet i
  `spec_k_4_3_the_user_selects_in_a_letter`.

**4 (före frysningen). Sidan ser om något var markerat.**

- Fönstret behåller `KEY_DOWN` för C men lämnar `KEY_UP`. Försök:
  - drag över text och sedan Ctrl+C: sidan fick bara `KEY_UP`
  - drag förbi radens slut: sidan fick både `KEY_DOWN` och `KEY_UP`
- Med dragets koordinater lär sig sidan alltså om det fanns text mellan två punkter, till exempel
  var en rad slutar. Det är en bit per Ctrl+C, och användaren måste göra varje försök.
- Rättning: håll tillbaka släppet av en tangent vars tryck klienten tog, som `form_keys` gör för
  inloggningen. Skriv det som är kvar i hotanalysen.

**5 (bör). Kvoten släpps mellan Enter och plånbokens svar.**

- Enter tar utkastet ur räkningen innan det skickade brevet hålls.
- Försök 1: sidan höll ett brev på 1 000 byte i luckan. Sedan gav `sent` `E_QUOTA` efter att
  plånboken redan förseglat. Rutan var tom och användarens text borta. Den nådde aldrig sidan.
- Försök 2: efter `E_NET` lägger `unsent` utkastet över 16 MiB (`may_hold(0)` är falskt).
- Rättning: låt utkastets bytes räknas tills plånboken svarar, och flytta dem till brevet i
  `sent` eller tillbaka till utkastet i `unsent`. Pröva också platsen före en vidarebefordran.

**6 (bör). Testet för 9.5.7 ser inte klientens egna filer.**

- Ett skal utan fönster håller svaren i minnet och skapar aldrig sin datakatalog.
- Två mutationer passerade testet: en som skrev brevets text i datakatalogen och en som skrev
  utkastet där, båda med `fs::write`. Skrivningen misslyckades tyst med `NotFound`. I ett riktigt
  fönster finns katalogen.
- När katalogen skapades först fångade testet båda. Genomsökningen fungerar alltså, men den har
  inga filer att se.
- Ingen inspelning görs, för den kräver en flikprocess. Testet resonerar utifrån det sidan fick.
- Rättning: skapa datakatalogen (eller ge skalet ett `GrantStore` på fil), och kräv att
  genomsökningen såg minst en fil från klienten.

**7 (bör). Fönstrets egen prövning av trycket före vidarebefordran har inget test.**

- `spec_k_2_10` når bara körmiljöns `E_GESTURE`. Utan prövningen i `forward_ask` är testet grönt.
- Min förfalskade begäran faller då, och är grön mot koden som den är.
- Lägg till den, som `forge` i `spec_j_2_7`.

**8 (före frysningen). Ett vidarebefordrat brev ser ut som användarens eget.**

- Texten förseglas som art 0 i användarens namn, utan märke.
- Efter ett ja på "Brevet från mallory skickas till bosse" kan en sida alltså skicka det mallory
  skrev som användarens eget brev.
- Frågan bör säga det ("bosse får det som ett brev från dig"). Eller också bör nyttolasten märka
  en vidarebefordran, vilket kräver ett beslut före frysningen.

**9 (små).**

- `sealed_answer` ger sidan plånbokens råa byte när fliken saknar förseglad instans. För
  `msg_talk` vore namnet med. Det går inte att nå i dag (väntande begäranden töms innan nästa sida
  körs), men svara hellre `E_DENIED` för bilaga K.
- Ctrl+X kopierar också en markering i ett brev. K.4.3 nämner bara Ctrl+C.
- En vidarebefordrad kopia hålls utan namn. Vidarebefordras den igen säger frågan "från" ditt eget
  namn.
- Överväg att sluta fråga efter några nej i samma instans.

## Meningen i SPEC-11.3.13

Lägg till den, i ett eget `spec:`-commit, men inte med bara namnen. Meningen finns inte på grenen,
så jag bedömer formuleringen i byggarens sammanfattning. Meningen bör säga:

- vilken sajt som frågar
- vem brevet är från och vem det går till, båda som namn hos ID-tjänst (fynd 1)
- att mottagaren får det som ett brev från användaren (fynd 8)
- att svaren är Skicka och Avbryt, och att ett ja räknas som i SPEC-11.3.8

## Det jag inte prövade

- En riktig flikprocess och IPC över rör (testerna kör flikar som trådar), och en riktig
  inspelning.
- Två ID-tjänster med samma kontonamn.
- Cmd+C på macOS, och markeringen i GL-vägen.
- Skärmläsare, och vägen för `msg_forward` utan användare (K.2.15).
- Hela `cargo test --workspace`, konformansen och modulgrinden.

**Rekommendation.** Slå ihop efter fynd 1. Rätta 5–7 snart, de är små. Lös 2, 3, 4 och 8, och
lägg till meningen i SPEC-11.3.13 med ID-tjänsten, före frysningen av bilaga K.

## Efter rättningen

Granskat: `97cdc99`, `32800fe`, `4463f44` och `1514558` ovanpå `acc4a4e`. Försöken gjorde jag i en
kopia utanför grenen, som är borttagen.

**Dom.** Slå inte ihop än. Fynd 1–9 är rättade, och varje rättning jag muterade fäller ett test.
Men två nya fel blockerar, och båda är små att rätta. Sidan kan krascha fönstret under ett drag
(fynd A). Och en avsändare kan själv skriva vem ett vidarebefordrat brev "först var från", med vilken
text som helst, som klientens egen rad sedan visar (fynd B).

**Det frysta är orört.** `docs/SPEC-fryst.txt` och `docs/ABI-*.md` är oförändrade. Diffen i
`SPEC.md` rör bara SPEC-11.3.13 och bilaga K. `abi_doc` är grön (16 tester, bland dem
`spec_d_1_2_the_frozen_text_is_as_it_was_frozen`), och det är `abi_dump_matches_the_frozen_listing`
också.

**Bilaga J.** Ändringen hänger ihop, men står på fel ställe. Texten i SPEC-J.2.9 ("ett brev med en
annan art öppnas inte") står kvar, och undantaget för art 2 står i bilaga K:s inledning. Ingen
1.7-klient är släppt, och en sådan skulle svara `E_ARG` på art 2. Eftersom J inte är fryst bör
undantaget också stå i J.2.9, så att den som bara läser J inte missleds.

**Bevis.**

- fmt och clippy med `-D warnings` är rena för vy-shell, vy-sealed, vy-render, vy-cli, vy-id och
  vy-brev.
- vy-sealed 20, vy-brev 30, vy-id `brev` 17 och vy-shell `--lib` 126 (2 ignorerade, gamla).
- vy-cli `--lib`: `brev` 19, `sealed` 9, `spec_k_` 15, `spec_9_5` 2, `review_0116` 7, `spec_11_3`
  11, `review_0134` 4, `review_0135` 1 och `abi_doc` 16. `review_0113` 5. Alla gröna.
- `spec_trace.py`: 303 av 303. Tokentaket: vy-shell har 371 001 av 400 000.
- Mutationer i kopian. Var och en fäller ett test:
  - utan alfagränsen
  - utan klippningen av draget
  - utan att släppet av C hålls tillbaka
  - utan gränsen på tre nej
  - utan ID-tjänsten i frågan

| Fynd | Läge |
| --- | --- |
| 1 | Rättat. Båda kontona står med ID-tjänst i varje bredd. För ett brev som vidarebefordras igen, se B. |
| 2 | Rättat. Ett brev med alfa under 128 går inte att markera, markeringen ritas över allt sidan har ritat, och raden säger "Kopierat ur ett brev". |
| 3 | Rättat. Både trycket och dragets slut hålls inom det synliga. Resten med flera rader under ett klipp vid sidan av står i hotanalysen. Men se A. |
| 4 | Rättat. Efter ett tryck i brevet tar klienten både trycket och släppet av C, vad markeringen än innehåller. Resten: se C. |
| 5 | Rättat. Jag följde reservationen genom Enter, `sent`, `unsent`, `forward` och `let_go` i `msg_answer`, och felvägarna i `sent`, och hittar ingen läcka och ingen dubbel frigivning. Resten: platsen för ett av de 4 096 breven reserveras inte. Fylls den medan plånboken förseglar går texten förlorad, men inga bytes läcker. |
| 6 | Rättat. Skalet har en riktig mapp under testets, och testet kräver identitetsfilen där. |
| 7 | Rättat (`a_forward_a_tab_process_forges_without_a_press_asks_nothing`). |
| 8 | Rättat med art 2 och raden först i texten. Men se B. |
| 9 | Rättat. Ett svar för bilaga K utan instans är `E_DENIED`, Ctrl+X är sidans, och efter tre nej frågar klienten inte mer. |

**A (blockerar). Fönstret kraschar om sidan flyttar klippet medan användaren drar.**

- `Instance::pointer` klipper draget med `at.0.clamp(x, x + w)`. Den synliga delen (`seen`)
  räknas om för varje lista. Ligger brevet helt utanför klippet blir bredden negativ, och
  `f32::clamp` får panik.
- Försök i skalet: tryck i brevet, låt flikens lista rita brevet under ett klipp vid x 5000, och
  flytta pekaren. Fönstrets process fick panik.
- En elak sida kan göra det under vilket drag som helst. En chatt som rullar medan användaren drar
  gör det av misstag.
- Rättning: avsluta draget, eller hoppa över klippningen, när den synliga delen är tom. Lägg till
  ett test.

**B (blockerar, liten rättning; resten före frysningen). Avsändaren väljer själv det första kontot
i art 2.**

- `forwarded()` kräver bara giltig UTF-8 som inte är tom och inte har `@` eller kontrolltecken. Den
  prövar inte `name_ok` och inte att tjänsten är en värd.
- Försök: en avsändare förseglade art 2 med namnet "anna hos id.vy.se, skickas till dig. Sidan ser
  inte texten" följt av U+202E. Klienten höll brevet, och `name_of` gav namnet som det var. Det
  hamnar i klientens rad när sidan ber om att vidarebefordra brevet, och ett namn på upp till 255
  byte kan tränga undan mottagaren i den smala formen.
- Med ett trovärdigt påstående, som "anna" hos id.vy.se, säger raden "från anna hos id.vy.se" vid
  nästa vidarebefordran. Den verkliga avsändaren försvinner, och nästa mottagare ser anna, skickat
  av användaren.
- Vid första steget kan art 2 inte säga mer än en text av art 0 med samma rad kan, men raden och
  användarens konto gör påståendet trovärdigt.
- Rättning nu: pröva namnet med `name_ok` och tjänsten som ett certifikats tjänst prövas. Annars
  behandlas brevet som text från avsändaren, eller får `E_ARG`.
- Före frysningen: frågan för ett mottaget vidarebefordrat brev nämner också den som faktiskt skickade
  det. K.2.16 och 11.3.13 säger att det första kontot är avsändarens uppgift och ingen kontrollerad.

**C (liten). En tangent kan fastna hos sidan.**

- Försök: C trycks ned ensam, och sidan får trycket. Användaren trycker sedan Ctrl medan C
  upprepas, efter ett tryck i brevet. Klienten tar upprepningen och sväljer släppet, så sidan såg
  C gå ned men aldrig upp.
- Rättning: ta inte en C som sidan redan har sett gå ned, eller ge sidan dess släpp.

**Rekommendation.** Slå ihop efter A och kontrollen av namnet i B. Ta resten av B, undantaget i
J.2.9 och C före frysningen av bilaga K.

### A, B och C

Granskat: `7c51320`, `286936f` och `b29e62b` ovanpå `f83b222`. Mutationerna gjorde jag i en kopia
utanför grenen, som är borttagen.

**Dom.** Slå ihop. A, B och C är rättade, och platsen bland breven reserveras nu också.

- **A.** Ett brev som inte syns går inte att markera, och en pågående markering slutar när brevet
  inte längre syns. Rättningen har två lager: listan och pekaren.
  - Tas båda bort får `spec_k_4_3_the_user_selects_in_a_letter` panik i `f32::clamp`, som förut.
  - Tas bara listans bort håller pekarens lager.
- **B.** Varje brev som fönstret håller kommer från plånbokens `msg_open`, och båda vägarna där
  (`ratchet.rs`, första brevet och sessionen) går genom `payload::read`. Den kräver `name_ok` och en
  värd med port.
  - Flikprocessen kan bara skicka kuvert, aldrig öppnade byte. Jag hittar ingen annan väg in.
  - Lossas kontrollen i `vy-brev` fäller dess egna test det.
  - Frågan nämner nu också den som skickade brevet.
- **C.** En C vars tryck sidan har sett förblir sidans, också när Ctrl kommer till medan den
  upprepas. En C som klienten tog behåller klienten, både tryck och släpp. Ingen tangent fastnar åt
  något håll. Mutationen fäller `a_letter_selection_tells_the_page_nothing_and_the_latest_wins`.
- **Spec-commiten** ändrar bara SPEC-J.2.9, bilaga K:s inledning, K.2.16 och 11.3.13. J är inte
  fryst. Testet ändras i samma commit (`vy-brev`, beslut 23).
  - `docs/SPEC-fryst.txt` och `docs/ABI-*.md` är orörda.
  - `abi_doc` 16 och `abi_dump_matches_the_frozen_listing` är gröna.

**Fönstrets lösa kontroll** (`forwarded()` i `vy-sealed`) duger för sammanslagningen, eftersom allt
den får redan har prövats strängt i plånboken. Före frysningen bör fönstret ändå anropa
`vy_brev::payload::first_account`. Ett enda sätt att pröva är princip 1. Då kan inte heller en senare
väg in, som läsaren i J.3, föra ett löst namn till klientens rad.

**Bevis.** fmt och clippy med `-D warnings` är rena för de sex lådorna.
- vy-sealed 21, vy-brev 30, vy-id `brev` 18 och vy-shell `--lib` 125 (utan reproducerbarhetstestet).
- vy-cli `brev` 20, `spec_k_` 15, `spec_11_3` 11 och `abi_doc` 16. Alla gröna.
- `spec_trace.py` spårar 303 av 303. Tokentaket: vy-shell har 371 731 av 400 000.
