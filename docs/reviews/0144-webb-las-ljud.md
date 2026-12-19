# Granskning 0144 – webbvisningen: låst mus och ljud (W4 steg A)

Granskat: `e93d6ac` på grenen `webb-arena`, tre commits (`e30a5e2`, `765b16e`, `e93d6ac`) ovanpå
`62af30e` (PR 100). Jag skrev inte koden och har inte ändrat i den. Mina prov körde jag i en kopia
under `/tmp`; de är inte incheckade.

**Dom.** Slå ihop när fynd 1 är rättat: ett test som faller ungefär varannan gång. Ingen sida kan
låsa musen utan ett nytt tryck, hålla kvar användaren eller spela ljud före ett tryck. Kärnan håller
sidan till bilaga E och F som klienten. Tre saker som de nya meningarna lovar håller ändå inte i
Chrome, och de bör rättas innan någon annan än ägaren ser sidan:

- raden som säger att musen är låst syns inte i ett vanligt fönster (fynd 2);
- en Escape som hålls kvar når sidan (fynd 3);
- ljudet startar aldrig om det första trycket är Escape (fynd 4).

Fynd 7 och 8 gäller planen för steg B och C.

**Vad ändrades.**

- Kärnan svarar inte längre `b = 4` på `pointer_lock`. Den säger till huvudtråden när sidan ber om
  låset eller släpper det (`webb_host`). Webbläsarens svar och musens rörelse når sidan genom
  klientens ordning (`webb_lock`, `webb_delta`). Ljudet blandas av `vy_audio::Mixer`, fönstrets egen
  blandning (`webb_mix`).
- Innan `viewer.mjs` ber webbläsaren om låset prövar den fyra saker: ett tryck i canvasen inom 1 s,
  inget släpp sedan dess, att fliken visas och att dokumentet har fokus. Raden säger "Musen är
  låst. Escape släpper den.". Web Audio startar vid första trycket och köar 80 ms framåt. En knapp
  och Ctrl+M tystar sidan.
- SPEC-7.2.4 och SPEC-7.2.5 är nya. `spec_trace.py` läser också `.mjs`. W4.md och hotanalysens
  avsnitt "W4 steg A" är nya.

**Spec-id som berörs.** De nya SPEC-7.2.4 och SPEC-7.2.5 står i §7.2, som inte är fryst. De hänvisar
till E.2.1–E.2.7, F.2.1–F.2.9, F.3.1 och 11.3.5–11.3.7 utan att ändra dem. `docs/SPEC-fryst.txt` och
`docs/ABI-*.md` är orörda.

**Risk.** Felen gäller vägen ut ur låset och det användaren ser. En sida kan inte låsa musen eller
spela ljud på egen hand. Men raden om låset kan försvinna (fynd 2), och Escape når sidan (fynd 3).
Webbläsarens egen ruta om Escape finns kvar i båda fallen.

**Bevis.**

- `cargo fmt --all --check` och provets fmt: rent. Clippy för kärnan (wasm32, `-D warnings`): rent.
- `spec_trace.py`: 304 av 304. `cargo test -p vy-cli frozen`: 8 gröna, bland dem
  `spec_d_1_2_the_frozen_text_is_as_it_was_frozen`. Specen skiljer sig med två nya rader i §7.2.
- Kärnan byggd med `--locked` är 6 076 334 byte, samma som byggagentens. Provets låsfil fick
  `vy-audio`, `windows-sys` 0.61.2 och `windows-link` 0.2.1, samma versioner som i rotens låsfil.
- `granskning.mjs`: 31 av 31. `fuel.mjs`: 13 av 13, ett fall överhoppat och utskrivet.
- `browser.mjs --served` i Chrome 153 utan fönster, två körningar: en gång 39 av 39, en gång föll
  "a key" (fynd 1). Prov i kopian med testsidan `las` står under fynden.
- Inte kört:
  - hela `cargo test --workspace` och clippy för arbetsytan;
  - modulgrinden, konformansen och prestandagrinden;
  - `browser.mjs --runs 3`;
  - Firefox, Edge och en dator med mus och högtalare.

**Nya beroenden.** Kärnan beror på `vy-audio`, som redan finns i trädet. Rotens `Cargo.lock` är orörd.

**Hotbild.** Ingen ABI-import är ny. Hotanalysens avsnitt stämmer med koden, utom på två punkter:

- "Sidan ritar bara i canvasen" räcker inte, för sidans namn står i raden (fynd 2).
- Escape når sidan när tangenten hålls kvar (fynd 3).

Inget test i dess testtabell prövar huvudtrådens egen prövning (fynd 5).

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| 1. Fryst och samstämt | **Håller.** Meningarna följer bilaga E: lås bara efter ett tryck inom 1 s och efter det senaste släppet (E.2.1, E.2.7), ett enda svar med `b` 3 eller 4 (E.2.2), `b = 1` för Escape och `b = 2` för en dold flik eller ett fönster utan fokus (E.2.4), raden (E.2.5) och Tab (E.2.6). Ljudet följer bilaga F: inget före ett tryck, bara hörd flik med fokus, fönstrets blandning, märket 1,5 s och tystnad (F.2.5–F.2.9, 11.3.6). Meningen säger själv var webbvisningen skiljer sig. Rörelsen är webbläsarens `movementX`, inte rå som i 11.3.5. Ctrl+W, Ctrl+T och Ctrl+N är webbläsarens, så F.3.1 och det andra trycket i 11.3.7 håller inte. Det får webbvisningen: den är ingen klient (SPEC-7.2.3), och hotanalysen räknar F.3.1 till det den inte kan hålla. Två löften håller inte i Chrome: raden (fynd 2) och Escape (fynd 3). |
| 2. Säkerhet | **Lås utan tryck:** nej. Kärnan ger `E_GESTURE` (E.2.1). Huvudtråden prövar själv sina egna tryck, fokus och flik. Chrome kräver dessutom en gest. Efter Escape krävs ett nytt tryck i både kärnan och huvudtråden. En begäran som väntar ger ingen ny, och en vägrad går bara att göra om inom samma sekund. Ett klick på raden eller knappen är inget tryck i canvasen. Att sidan får låsa vid vilket tryck som helst i sidan är bilaga E:s regel, som i klienten. **Fast i låset:** nej. Escape är webbläsarens. Fokus som försvinner och en dold flik släpper låset. **Ctrl under låset:** sidan får bara tangenterna. Den kan inte få webbläsaren att göra något. Ctrl+W, Ctrl+T, Ctrl+N och Ctrl+Tab är kvar hos webbläsaren, och Ctrl+Tab släpper låset. **Ljud:** ingen utgång före ett klick (prövat). Blandningen kläms till halva fulla utslaget (`Mixer::mix`) och spelas utan förstärkning: toppen var 4 000 för ett ljud på 8 000. Tystnaden prövas i kärnan, men se fynd 6. |
| 3. `spec_trace.py` | **Håller.** Skriptet har alltid räknat varje förekomst av ett id i `.rs`- och `.md`-filer, kommentarer också. Ett testnamn som `spec_7_2_3_…` räknas inte alls. `.mjs` läses likadant, och CI kör `granskning.mjs` och `browser.mjs`. I dag ändrar det ingenting: utan `.mjs` blir det också 304 av 304, eftersom `lib.rs` nämner båda id:na. |
| 4. W4-planen | **Två fel, i övrigt i ordning.** Ingen fryst rad ändras. VYC1 är fryst i G.2.4, men där står bara "en nivå (en byte)" utan lista, så `level::WEBB` ändrar ingen rad. Det är rätt beslut att ha en nyckel som inte går att läsa ut, inget lösenord i webbläsaren och inga kakor. Den minsta `ime` ger sidan inget den inte redan ser som `KEY_DOWN`. Felen är fynd 7 (läget) och fynd 8 (certifikatet). |
| 5. Fäller testerna? | **Kärnans test: ja**, efter läsning. Varje regel har en egen kontroll, och den gamla kärnan svarar `b = 4` och fäller den första. **Huvudtrådens: delvis.** Ljud före ett tryck och tystnaden med knappen fäller `served.mjs`. Huvudtrådens prövning och Escape-filtret gör det inte (fynd 5). |

## Fynd

**1 (före merge). Kontrollen "a key" i `served.mjs` faller ungefär varannan gång.**

- Den kräver att sidans sista händelse är `POINTER_LOCK 1`. Testet skickar tangentens släpp direkt
  efter trycket. Hinner Chrome ge låset före släppet blir sidans sista händelse `KEY_UP` A. Låset var
  givet och raden rätt varje gång.
- Kontrollen föll i två av fem körningar här, mina tre i kopian medräknade. CI kör samma test.
- Rättning: pröva låset innan tangenten släpps, eller låt testsidan minnas `POINTER_LOCK 1`.

**2 (före driftsättning). Raden om låset syns inte i ett vanligt fönster, och sidan kan trycka bort den.**

- `#vy-status` är det enda i raden som krymper. Märket, sidans namn, "F6 eller Ctrl+L …",
  ljudknappen och "Öppna i VyberWeb" krymper inte.
- I testets eget fönster, 800 px brett, var raden 33 px bred när musen var låst. Texten behöver
  255 px, så det syntes ungefär "Mu…". Testet läser bara `textContent`. I en kopia av raden med
  `webb.css` var raden 0 px vid 600 och 800 px och 145 px vid 1 024 px.
- Sidans namn är sidans eget, upp till 80 tecken (SPEC-8.1.1), och det krymper inte. Med 80 tecken
  var raden 0 px vid 1 280 px, och med 80 breda tecken också vid 1 920 px. Namnet kan dessutom se ut
  som raden.
- Det gällde redan raden "Begränsat läge" (SPEC-7.2.3). Nu är det vägen ut som försvinner, och den
  lovar SPEC-7.2.4 och E.2.5.
- Rättning: låt inte raden krympa medan musen är låst. Låt namnet och "F6 eller Ctrl+L" ge plats; de
  gäller inte under låset, där Ctrl+L går till sidan. Ge namnet `min-width: 0` och "…". Lägg till ett
  test som kräver att texten ryms, vid 800 px och med ett namn på 80 tecken.

**3 (före driftsättning). En Escape som hålls kvar når sidan.**

- Chrome tar ofta Escape-trycket själv. Sidan får då rätt `POINTER_LOCK 0 1`, men `viewer.mjs`
  stoppar släppet bara inom 300 ms. Tangentens upprepningar stoppas inte alls, inte heller när
  trycket går till kärnan.
- I kopian höll jag Escape i 700 ms med en upprepning. Sidan fick `KEY_DOWN` Escape med `c = 1`
  och sedan `KEY_UP` Escape. Testet håller tangenten i 200 ms.
- SPEC-7.2.4 och E.2.4 säger att varken tangenten eller dess släpp når sidan. `vy-shell` håller det
  med ett tillstånd, `escape_held`, inte med en tid.
- Rättning: gör som `vy-shell`. Efter ett släpp stoppas Escapes upprepningar och första släpp,
  tills ett nytt Escape-tryck som inte är en upprepning. Lägg till ett test som håller tangenten
  längre än 300 ms.

**4 (före driftsättning). Ljudet startar aldrig om det första trycket är Escape.**

- `startAudio()` gör en `AudioContext` vid första trycket, och aldrig igen. Escape ger ingen
  användargest i Chrome, så kontexten blir `suspended`. Ingen gör `resume()` vid nästa tryck.
- I kopian, med Escape först och sedan ett klick: utgången var `suspended`, inget var köat, och
  sidan hördes inte förrän den laddades om. Knappen sa ändå "Sidan hörs: tysta".
- Med pekskärm väntar jag mig samma fel, för ett `pointerdown` från ett finger är ingen gest. Det
  har jag inte prövat.
- Rättning: `resume()` vid varje tryck så länge kontexten inte går, och ett test med Escape först.

**5 (före driftsättning). Huvudtrådens prövning och Escape-filtret har inget test.**

- I kopian tog jag bort två saker: kraven på tryck, släpp och fokus i `askLock`, och Escape-filtret.
  `served.mjs` var lika grön; bara fynd 1 föll.
- Prövningen är andra linjen (SPEC-E.2.7). En ärlig kärna ber aldrig om låset utan ett tryck, så
  en testsida når inte prövningen. Lägg den i en ren funktion i `vy-webb.mjs` och pröva den i
  `granskning.mjs` med tid, släpp, dold flik och fokus. Hotanalysens tabell bör säga att den inte är
  prövad tills dess.

**6 (före driftsättning, små). Ljudet när sidan inte hörs, och vem som håller tystnaden.**

- `pump` kan ha ett block på väg från kärnan när fliken döljs. Det köas efter att `silence()` har
  stoppat allt, så upp till 80 ms ljud spelas efter tystnaden. SPEC-7.2.5 säger "fortsätter
  aldrig". Rättning: pröva `audio.heard` efter `await page.mix`.
- Tystnaden och ljudstyrkan hålls bara av kärnan i Worker:n, där sidan också körs. För låset är
  huvudtråden fönstrets process (SPEC-E.2.7). Ljudets prövning (SPEC-F.2.9, som SPEC-7.2.5 hänvisar
  till) görs däremot på sidans sida. Huvudtråden kan billigt klämma varje prov till halva utslaget,
  och använda `skip` i stället för `mix` medan sidan är tystad.

**7 (före steg B). Planen beviljar `identity` i det den kallar begränsat läge.**

- W4 (a) föreslår en ny SPEC-7.2.3. Där säger webbvisningen att sidan körs "i begränsat läge
  (SPEC-7.4.3)", och ändå beviljar den `net`, `ime` och `identity`.
- SPEC-7.4.3 säger att begränsat läge inte ger några capabilities, utom enligt 7.4.7 och 7.4.8. Den
  frysta SPEC-G.2.7 säger att `identity` aldrig beviljas där, utom enligt 7.4.7. I dag säger raden
  "sidan får inga behörigheter här".
- Förslag: ge webbvisningens läge ett eget namn; W4 (e) säger redan "webbvisningens läge". Låt
  SPEC-7.2.3 inte hänvisa till 7.4.3 för det. Då behöver varken 7.4.3 eller G.2.7 ändras.

**8 (före steg C). Dagens `vy-id` godtar ett webbcertifikat för vilken sajt som helst.**

- W4 (b) säger att en annan sajts server som använder `vy-id` aldrig godtar ett webbcertifikat.
  Det gäller först efter steg C. `verify_assertion` läser inte nivån (`crates/vy-id/src/lib.rs`,
  rad 333–372). Varje server med en släppt `vy-id` som litar på tjänsten godtar ett intyg som
  webbnyckeln har gjort för serverns origin.
- Planen svarar att bara webbvisningen gör intyget. Men enligt W4:s egen tabell kan varje skript från
  sajtens origin använda nyckeln. Ett skript som tagit sig in på sajten skulle då räcka för att vara
  användaren på andra sajter, och det är mindre än att ta tjänstens nyckel.
- Förslag: utfärda webbcertifikaten under en egen utfärdare, med en egen värd i certifikatet och en
  egen nyckel, som ingen annan sajt har i sin lista. Då vägrar också släppta `vy-id` dem, och
  formatet i G.2.4 är detsamma.
- Samma steg: innan frågan står i webbvisningens rad ska låset släppas med `b = 2`, och lås ska
  vägras medan frågan väntar (E.2.4, E.2.2), som i klienten.

**Småsaker, efter läsning, kan vänta.**

- Kärnan glömmer en Ctrl från låset när canvasen tappar fokus, men `viewer.mjs` gör det inte. Den
  första Ctrl-kombinationen efteråt stoppas då av båda och når varken webbläsaren eller sidan.
- `requestPointerLock({ unadjustedMovement: true })` ger råa rörelser i Chrome och Edge, som
  fönstret (11.3.5). Utan den följer siktet systemets acceleration, och det märks i Arena.
- En `beforeunload` medan sidan har haft låset skulle låta webbläsaren fråga innan Ctrl+W stänger
  fliken. Det ligger nära det andra trycket i 11.3.7, men då måste SPEC-7.2.4 ändras.

**Rekommendation.** Slå ihop när fynd 1 är rättat. Rätta fynd 2–4 innan sidan visas för någon annan
än ägaren. Var och en är några rader och behöver ett test (fynd 5). Fynd 6 kan göras samtidigt.
Fynd 7 och 8 bör stå i W4.md innan steg B och C byggs. Ägaren bör pröva på en riktig dator: hålla
Escape, börja med Escape, och läsa raden i ett fönster som är en halv skärm brett.

## Efter rättningen

Granskat: `7376834`, fyra commits (`46c1fd6`, `a8e1b39`, `4c09cec`, `7376834`) ovanpå den här sidan
(`c1f5bb5`). Kärnan är oförändrad; rättningarna ligger i `viewer.mjs`, `vy-webb.mjs`, `webb.css`,
testerna, en mening i specen och W4.md.

- **Fynd 1, rättat.** Testsidan minns sitt senaste `POINTER_LOCK` på ett eget streck, så ordningen
  mellan låset och tangentens släpp spelar ingen roll. `browser.mjs --served` gick grönt två gånger
  i rad här, 45 kontroller varje gång.
- **Fynd 2, rättat.** Medan musen är låst döljs märket, sidans namn, "F6 eller Ctrl+L" och länken,
  och orden om låset bryts hellre på två rader än kapas. Namnet ger alltid plats först, med "…".
  Testet mäter texten bredvid ett namn på 80 tecken: hela 255 px vid både 800 och 480 px.
- **Fynd 3, rättat.** Escape hålls med en flagga, som i `vy-shell`. Testet håller tangenten 700 ms
  med upprepningar, och nästa Escape når sidan. När jag i en kopia lät upprepningar och släpp gå
  till sidan föll testet i `granskning.mjs`.
- **Fynd 4, rättat.** Utgången görs och återupptas vid varje tryck som webbläsaren räknar som en
  gest. Escape räknas inte; ett finger räknas när det lyfts. I Chrome: Escape först gav ingen
  utgång, och klicket efter det startade den. Utan `resume()` föll testet i kopian.
- **Fynd 5, rättat.** Huvudtrådens prövning är rena funktioner (`lockRules`) med test i Node. I
  Chrome vägrar visningen med `b = 3` när `document.hasFocus` ger falskt, fast kärnan lät sidan be.
  När jag i kopian tog bort kraven på tryck, släpp och fokus föll testet.
- **Fynd 6, rättat.** `audioOut` på huvudtråden kastar ett block som var på väg när sidan slutade
  höras eller tystades. Medan sidan är tystad köas ingenting, och varje prov kläms till ±16 383.
  Testerna i Node och Chrome prövar det.
- **Fynd 7, rättat i planen.** Steg B kallar läget "webbvisningens läge" och säger att det inte är
  begränsat läge. SPEC-7.4.3 och den frysta SPEC-G.2.7 står orörda och gäller bara klienten.
- **Fynd 8, rättat i planen.** Webbcertifikaten utfärdas med en egen nyckel och en egen värd,
  `webb.<sajtens värd>`, i samma `VYC1`-format. En släppt `vy-id` har inte den värden i sin lista
  och vägrar dem (`Error::Issuer`). Plånboken pinnar dem aldrig, eftersom utfärdaren inte är
  användarens ID-tjänst (SPEC-9.5.6, oförändrad). Låset släpps med `b = 2` innan frågan visas. Ingen
  fryst rad ändras.
- **Småsakerna, gjorda.** `unadjustedMovement` används med reserv vid `NotSupportedError`; Chrome utan
  fönster har den inte. En Ctrl från låset glöms när canvasen tappar tangentbordet, som i kärnan.
  `beforeunload` frågar bara medan musen är låst eller en Ctrl från låset är nere.
- **Specen (`4c09cec`).** Bara SPEC-7.2.4:s sista led har ändrats: frågan före `beforeunload` i
  stället för det andra trycket på Ctrl+W. Det säger inte emot F.3.1 eller 11.3.7, och användaren
  kan alltid välja att lämna sidan.

**Grindar.**

- fmt: rent. `spec_trace.py`: 304 av 304.
- `cargo test -p vy-cli frozen`: 8 gröna. `SPEC.md` skiljer sig med en rad.
- Kärnan: 6 076 334 byte. `granskning.mjs`: 34 av 34.
- `browser.mjs --served`: 45 av 45, två gånger.
- Inte kört:
  - hela arbetsytans test och clippy;
  - modulgrinden, konformansen och prestandagrinden;
  - Firefox och Edge;
  - att Chrome verkligen visar sin fråga vid Ctrl+W. Testet prövar bara att `beforeunload` avbryts.

**Dom efter rättningen.** Slå ihop. Inget blockerar. Ägaren bör pröva på en riktig dator med mus och
högtalare: hålla Escape, börja med Escape, Ctrl+W under låset och raden i ett halvbrett fönster.
