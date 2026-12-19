# Granskning 0140 – brev-rutan: rutan när sidan lämnar sig själv

Granskat: `a59b01d` på grenen `brev-rutan`, tre commits (`f99e8f7`, `665df75`, `a59b01d`) ovanpå
`f8e53dd` (PR #94). Jag skrev inte koden och har inte ändrat i den. Det jag prövade utöver testerna
gjorde jag i en kopia utanför grenen, eller läste i koden.

**Dom.** Slå ihop. De tre rättningarna gör det de säger, och varje test faller utan sin rättning.
Jag hittar ingen väg för en sida att få det användaren skriver efter `navigate`, eller att få fönstret
att släppa en ruta mitt i. Inget blockerar. Testet för den nya meningen i K.4.1 prövar bara halva
meningen (fynd 1). Det bör kompletteras före frysningen av bilaga K. Resten är små saker.

**Vad ändrades.**

- Lämnas sidan medan klientens ruta har tangenterna, av sidan eller av användaren, går rutan direkt.
  Nästa sida i fliken får ingen tangent utom Tab, ingen text och ingen inklistring förrän användaren
  har tryckt i den eller tryckt Tab (0135, fynd 4).
- Tryck, släpp och rörelser inom rutan som har tangenterna ger fönstret inte till sidan, och trycket
  räknas inte som sidans. Körmiljön gjorde redan så (0134, fynd 6).
- När fönstret håller tillbaka ett kopierat brev från Ctrl+V eller inmatningsmetoden står "Vy
  klistrar inte in ett kopierat brev i en sida" i adressfältet i 4 s. Undantaget för inmatningsmetoden
  gäller nu ett tecken som det ser ut, högst tio Unicode-tecken (0135, fynd 3).

**Spec-id som berörs.** SPEC-K.4.1 (bilaga K, under arbete enligt statusraden) och SPEC-11.3.13
(§11, klientens eget mått). En ny mening i var, i ett `spec:`-commit med testerna som nämner dem.

**Risk.** Liten. Felen åt fel håll gör att tangenter försvinner, inte att de når sidan.

**Bevis** (felsökningsbygge, två kärnor).

- fmt är rent. clippy med `-D warnings` är rent för `vy-shell`, `vy-sealed` och `vy-cli`.
- `vy-sealed`: 16 gröna och 1 ignorerad. `vy-shell --lib`: 124 gröna och 2 ignorerade, bland dem
  `one_character_is_what_the_user_sees_as_one`.
- `vy-cli --lib`: `brev` 13, `sealed` 8 (3 ignorerade), `review_0135` 1, `spec_k_` 13 (2
  ignorerade), `spec_11_3` 11, `abi_doc` 16, `review_0134` 4 och `review_0116` 7, alla gröna. De
  ignorerade är backlogg sedan förut; commitarna lägger inte till någon.
- `spec_trace.py`: 302 av 302. Tokentaket (SPEC-12.3.1): `vy-shell` har 366 006 av 400 000.
- Mutationer i en kopia: utan `holds` faller `a_press_in_the_clients_box_is_no_press_for_the_page`
  ("asked after a press in the box"). Utan regeln i `navigate_tab` faller
  `spec_k_4_1_the_next_page_gets_no_keys_until_the_user_presses_or_tabs` (nästa sida fick text).
  Utan tiden för raden faller `spec_11_3_13_a_copied_letter_held_back_is_said_in_the_clients_row`
  ("Ctrl+V"). Den gamla regeln för ett tecken fäller enhetstestet, som kräver att en tumme med
  hudfärg är ett tecken (läst). Kopian bygger till samma filer i den delade target-katalogen, så
  efteråt byggde jag om den riktiga koden och körde testerna gröna igen.

**Nya beroenden.** Inga.

**Hotbild.** Ingen ny import. Hotanalysen och README stämmer med koden, utom ordalydelsen i fynd 3
och 4.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Det frysta | Orört. Diffen i `SPEC.md` är två rader, SPEC-11.3.13 och SPEC-K.4.1. `docs/SPEC-fryst.txt` håller §5 och bilagorna A och C–H. Den filen och alla `docs/ABI-*.md` är orörda, och testerna för den frysta texten (`abi_doc`) är gröna. |
| Tangenterna tillbaka utan tryck? | Nej. Regeln släpps bara av ett `POINTER_DOWN` eller en Tab som fönstret självt får från fönstersystemet. Inget meddelande från flikprocessen når den, och fokus spelar ingen roll. Ett tryck som börjar före `navigate` och släpps efter räknas inte, eftersom släppet inte räknas. Medan nästa sida laddas når inga tryck den. Tab ger nästa sida tangenterna, som meningen säger. |
| Kan sidan få fönstret att släppa rutan? | Nej. Rutan släpps bara av användarens Tab eller tryck utanför. Omladdning, bakåt, levande omladdning och rensad lagring går alla genom `navigate_tab`. En krasch lämnar rutan kvar hos fönstret, och tangenterna stannar i den. En sida kan inte öppna eller byta flik. |
| Pekaren i rutan | Fönstret och körmiljön prövar samma rektangel på samma sätt: sidans logiska pixlar efter zoom, halvöppen i båda. Skalan för hidpi spelar ingen roll, så kanten avgörs lika. Ett tryck räknas en gång eller inte alls. Det tryck som flyttar fokus till rutan räknas, som K.4.1 säger. Drag: fynd 6. |
| Ett tecken ur inmatningsmetoden | Godtagbart, men vidare än texten säger (fynd 3). Ctrl+V och urklippet som ges en sida prövas fortfarande alltid. |
| Raden | Bara användarens Ctrl+V och text ur inmatningsmetoden tänder den. Urklippet som ges en sida med `clipboard` gör det inte. Sidan kan inte rita i raden och lär sig inget nytt av den. |

## Fynd

**1 (bör, före frysningen av bilaga K). Testet prövar bara halva den nya meningen i K.4.1.**

- Meningen säger "förrän användaren har tryckt i den eller tryckt Tab där". Testet prövar bara Tab.
  I en kopia där bara Tab släpper regeln, inte ett tryck, är alla testerna i `brev`, `spec_k_`,
  `review_0116`, `review_0134` och `review_0135` gröna. Testet skickar heller ingen pekarhändelse
  efter `navigate`. En ändring som lät en rörelse eller ett scroll släppa regeln skulle alltså också
  passera.
- Att rutan går redan i `navigate_tab` (`tab.sealed = None`) har inget test. Utan raden står märket
  "förseglad ruta" kvar medan nästa sida laddas, fast tangenterna inte går dit.
- `a_press_in_the_clients_box_is_no_press_for_the_page` prövar trycket men inte släpp och rörelser.
  En kopia som bara håller tillbaka `POINTER_DOWN` passerar.
- Rättning: några rader i testet. Märket är borta medan nästa sida laddas, en rörelse och ett
  scroll ger ingen tangent, och ett tryck ger tangenterna. Släppet syns till exempel genom
  att `open_external_for` inte öppnar något efter ett klick i rutan.

**2 (liten). En ruta i nästa sida som redan har tangenterna håller kvar regeln.**

- I `sealed_key` kommer kontrollen av tryck i rutan (`holds`) före raden som släpper regeln. Ett
  tryck i en ruta som har tangenterna släpper alltså inte regeln.
- I nästa sida får en ruta tangenterna utan tryck eller Tab bara genom skärmläsarens fokus
  (`focus_node`), eller genom en flikprocess som säger att noden har fokus. Då står märket, men det
  användaren skriver försvinner tills Tab eller ett tryck utanför rutan. Skärmläsarens klick i rutan
  släpper inte heller regeln. Jag läste detta i koden och körde det inte.
- Inget läcker. Rättning: släpp regeln före `holds`, och låt `focus_node`, som fönstret tar emot
  självt, räknas som att användaren flyttar fokus.

**3 (liten). "Ett tecken" är vidare än det användaren ser.**

- `one_character` godtar upp till nio osynliga tecken efter vilket tecken som helst: taggar
  (U+E0020–E007F) och variantväljare. Den godtar också kedjor med ZWJ av pilar, matematiska tecken
  och punktskrift, som syns som flera tecken. Ett exempel är "a" följt av tre taggar som stavar "hej".
- Sidan kan inte använda det. Den väljer inte vad inmatningsmetoden lämnar. Ett brev av den formen
  har avsändaren skrivit så, och avsändaren känner redan texten. K.2.11 lovar inklistring och
  urklipp, inte inmatningsmetoden. Godtagbart.
- Hotanalysens punkt 4 och README säger ändå "det användaren ser som ett tecken". Strama åt regeln:
  taggar bara efter U+1F3F4, ZWJ bara efter en bild och inte U+2800–28FF. Eller skriv vad den gör.

**4 (liten). Hotanalysen lovar lite för mycket om nästa sida.**

- Punkt 14 säger att nästa sida inte kan ta emot "det användaren fortsätter att skriva bakom ett
  falskt märke". Det gäller till användarens nästa tryck. Sidan ser rörelser utanför rutan. Den kan
  lämna sig själv strax före ett tryck som den väntar sig, till exempel när användaren har läst ett
  äldre brev och trycker i rutan igen. Efter det trycket har nästa sida tangenterna, och märket är
  borta.
- Det är samma risk som en falsk ruta på ett annat ställe i samma sida, och märket skyddar i båda
  fallen. Skriv det med en halv mening i punkt 1 och 14.
- Kvar från granskning 0135, fynd 4, andra punkten: punkt 1 säger inte att resten av texten skickas
  till det andra samtalets mottagare när sidan binder om noden.

**5 (liten). Raden om ett kopierat brev syns inte alltid.**

- Tiden hör till fönstret och inte till fliken. Byter användaren flik inom 4 s står raden i den
  andra fliken.
- I helskärm med låst mus kommer raderna inte fram för den, eftersom `bare_now` inte räknar den. Text
  ur inmatningsmetoden som hålls tillbaka där syns alltså ingenstans, fast SPEC-11.3.13 säger "står
  det i adressfältet". Under låset är Ctrl+V sidans, så bara inmatningsmetoden kan råka ut för det.
  Det är sällsynt.

**6 (inget att göra).**

- Ett drag som börjar utanför rutan och slutar i den ger sidan ett `POINTER_DOWN` utan
  `POINTER_UP`, och tvärtom. Körmiljön höll redan tillbaka släpp inom rutan, så sidor ser det redan.
- Ett tryck i rutan följer fortfarande en länk som sidan har lagt under den. Länken leder till
  `navigate` och regeln, så inget läcker. Ctrl+C medan regeln gäller ger nästa sida en
  kopieringsgest, alltså ett `clipboard_write`, som det redan gör medan rutan har tangenterna.
  Sidan kan skriva till urklippet men inte läsa det.

**Inte prövat.** Hela arbetsytan, `vy-runtime`, modulgrinden, konformansen och prestandan. Ett
riktigt fönster, en riktig inmatningsmetod, en skärmläsare samt zoom och hidpi. Det sista har jag
bara läst.

**Rekommendation.** Slå ihop. Komplettera testet i fynd 1 före frysningen av bilaga K, eftersom
testet är beviset för meningen. Fynd 2–5 hör till backloggen.

## Efter rättningen

Granskat: `e0b15fc` (kod och tester) och `67b1758` (hotanalysen och README) ovanpå `300ae37`.

- **Fynd 1: rättat.** Testet för K.4.1 körs nu både med Tab och med ett tryck. Det prövar också att
  en rörelse och ett scroll inte ger tangenterna, och att rutan och märket är borta medan nästa sida
  laddas. Trycktestet prövar att släppet i rutan inte öppnar en adress utanför Vy. Det nya
  enhetstestet `spec_k_4_1_the_pointer_in_the_box_is_the_clients` prövar rörelse, tryck och släpp.
- **Fynd 2: rättat för tryck.** Regeln släpps nu före prövningen av tryck i rutan. Den släpps
  fortfarande bara av ett `POINTER_DOWN` eller en Tab som fönstret självt får, så sidan har ingen ny
  väg tillbaka till tangenterna. Skärmläsarens fokus (`focus_node`) ger inte tangenterna tillbaka.
  Det skulle kräva en ändring i K.4.1, och ägarens ombud har beslutat att låta det vara, eftersom
  Tab redan ger tangenterna tillbaka från tangentbordet. Det godtar jag: inget läcker, och märket
  står.
- **Fynd 3: rättat.** Två vanliga tecken går aldrig igenom. Mellan dem måste det stå en ZWJ mellan
  två bilder, eller så måste de vara en flagga av två regionsbokstäver. Ett vanligt brev på flera
  tecken prövas alltså alltid. Kvar är bara text som avsändaren har gjort till ett tecken med flit:
  bilder fogade med ZWJ som inte är en känd emoji, taggar efter en svart flagga och många accenter.
  Sådan text känner avsändaren redan, och sidan väljer inte vad inmatningsmetoden lämnar.
  Hotanalysen säger nu exakt vad regeln gör.
- **Fynd 4 och 5: rättat.** Punkt 1 och 14 säger nu att skyddet gäller till användarens nästa
  tryck, och att märket skyddar efter det. Punkt 1 säger också vad som händer när sidan binder om
  noden. Raden om ett kopierat brev hör till fliken där det hände. README säger att raden inte syns
  i helskärm med låst mus, och varför det är godtagbart.
- **Mutationer** i en kopia utanför grenen. Raden per fönster fälls av "in another tab". Med bara
  `POINTER_DOWN` tillbakahållet fälls trycktestet av "opened after a click in the box". Utan att
  rutan går i `navigate_tab` fälls K.4.1-testet av "the box stayed". Med den gamla ordningen i
  `sealed_key` fälls enhetstestet. Därefter byggde jag om den riktiga koden.
- **Bevis.** `vy-shell --lib`: 125 gröna och 2 ignorerade. `vy-cli --lib`: `brev` 13, `sealed` 8
  (3 ignorerade), `spec_k_` 13 (2 ignorerade), `review_0135` 1 och `spec_12_3_1` 2, alla gröna.
  fmt är rent, och clippy med `-D warnings` är rent för `vy-shell` och `vy-cli`. `spec_trace.py`
  ger 302 av 302. Tokentaket: `vy-shell` har 366 844 av 400 000.

**Rekommendation.** Slå ihop. Inget från den här granskningen hindrar frysningen av bilaga K.
