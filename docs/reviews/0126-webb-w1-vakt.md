# Granskning 0126 – webbvisningen W1: vakten, och ett tak för omskrivningens arbete

Granskat: `478a329` på grenen `webb-w1-vakt`, tre commits (`95361f8`, `2a32edc`, `478a329`) ovanpå
`77ae605`, huvudet för PR #80 (granskad i 0125). Jag skrev inte koden och har inte ändrat i den.
Mina prov körde jag i kopior under `/tmp`; de är inte incheckade.

**Dom.** Slå ihop. Taket håller: efter det tar omskrivningen bara en storlek som skrivs direkt före
instruktionen som konstant, och allt annat betalas efteråt med sin verkliga storlek och prövas. Min
sida som når taket och sedan fyller 12 MiB per varv genom en lokal stoppas på samma varv som i
klienten. Worker:n och klockan gör det de ska, och huvudtråden står inte still. Fyra fynd, inget
blockerar: tre små före W2, och ett som gäller klienten och hör till backloggen.

**Vad ändrades.**

- `instrument.rs` (fynd 5 i 0125): `Flow` följer bara lokaler som kan bli en storlek, slår ihop
  vägarna tillbaka till en slinga när de kommer och räknar sitt arbete. Över 2^20 enheter i en
  funktion eller 2^24 i en modul tas ingen lokal som konstant i resten. En funktion med fler än
  49 996 lokaler får omskrivningens fyra värden i fyra globaler i stället för lokaler.
- `openWorkerPage` och `web/vy-webb-worker.mjs` (W1 punkt 7): sidan och kärnan körs i en Worker.
  Huvudtråden har en klocka, 2 s per anrop och 10 s för laddningen, och avslutar Worker:n när den
  går ut. `index.html`, `fuel.mjs` och `browser.mjs` kör sidor bara så.
- Hotanalysen och noteringen.

**Spec-id som berörs.** Inga. Diffen mot `77ae605` är tom för `SPEC.md`, `docs/SPEC-fryst.txt` och
`docs/ABI-*.md`. I `crates/` är bara `fuel_price_tests.rs` ändrad, så klientens kod är orörd.

**Risk.** För klienten ingen. För webbvisningen är omskrivningen det som stoppar en sida som räknar
för länge; ett fel i taket vore ett hål där. Jag hittade inget.

**Bevis.**

- `cargo fmt --all --check`: rent.
- `cargo clippy -p vy-runtime --all-targets -- -D warnings`: rent, med och utan wasmtime. Provets
  kärna för wasm32: rent.
- `cargo test -p vy-runtime`: 184 gröna och 1 ignorerat (`review_0116`, från förut), bland dem de tre
  nya. Utan wasmtime: 14 gröna.
- `python3 tools/spec_trace.py`: 298 av 298.
- Provet, med kärnan byggd från grenen: `granskning.mjs` 16 av 16, `fuel.mjs` 13 av 13 (klientens
  bränsle, 0 pixlar fel), `browser.mjs` i Chrome 153 utan fönster 14 av 14 (vakten: sidan som loopar
  stoppad efter 21 ms, Arenas laddning efter 53 ms, längsta paus på huvudtråden 5,6 och 12,2 ms).
- Inte kört: hela `cargo test --workspace`, modulgrinden, konformansen och prestandagrinden.

**Nya beroenden.** Inga. Rotens och provets `Cargo.toml` och `Cargo.lock` är orörda. Worker:n är
webbläsarens `Worker` och Nodes `worker_threads`.

**Hotbild.** Bättre för webbvisningen: omskrivningens arbete har en gräns, och Worker:n med klocka
finns. Hotanalysens nya rader stämmer, utom det fynd 1 säger.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| 1. Taket | **Håller.** Efter taket är en storlek konstant bara om `i32.const` ger den direkt före instruktionen (bara `nop` emellan); den ser cranelift också, och den är vad den är. En lokal, `local.tee`, en global, `select`, ett blocks parameter och räkning med konstanter ger "okänd": betalas efteråt och prövas. Före taket följer `sizes` och `Flow` samma kedja (`local.get`, `nop`, `local.tee`), så en följd lokal får bara värden från en konstant eller en annan följd lokal, och arbetet räknas innan det görs. Prövat i Node mot `vy-cli`: en sida som når taket och sedan fyller 12 MiB per varv genom en lokal och `br_on_null` går igenom med 5 varv och stoppas på det sjätte, i båda, med och utan taket. Fyllningar genom `local.tee`, en global, `select`, ett blocks parameter, räkning med konstanter och en ren konstant stoppas också i båda. Att nå taket med flit ger inget: sidan betalar lika mycket och prövas tidigare; undantaget, en misslyckad `memory.grow`, ger den inget arbete (fynd 1). |
| 2. Globalerna för fyra värden | **Rätt.** De exporteras inte, och sidan kan inte nämna dem: dess kod valideras innan de finns. Varje värde sätts och läses i en rak följd av omskrivningens egna instruktioner utan anrop, så varken rekursion eller en import kommer emellan. Prövat mot wasmtime: en rekursiv funktion med 49 999 lokaler, `memory.grow` som lyckas och misslyckas med svaret använt efter det rekursiva anropet, fyllning och NaN: samma bränsle i alla anrop, vid tre minnestak. V8 tar 50 000 lokaler och vägrar 50 001, som klienten. |
| 3. Taket mätt på en räknare | **Ja.** Testerna jämför räknarna `flow_most` och `flow_work` med taken, inte tid, och de är inte ignorerade. Jag räknade de 28 sidorna i `target/wasm` själv: som mest 88 823 enheter i en funktion (Hopp 3D) och 179 674 i en modul (Arena), tolv och 93 gånger under taken. Alla 28 skrivs om till samma byte som i `77ae605`. En modul vid modultaket skrivs om på 0,2 s i kärnan. |
| 4. Worker och klocka | **Ja, utom fynd 3.** `index.html` anropar bara `openWorkerPage`. Metodlistan är fast och vägrar `__proto__`, `constructor`, `close` och okända `op` (prövat direkt mot Worker:n). Varje anrop har sin klocka, och bara svaret med samma id stoppar den; längre, 0, `NaN` och okända val vägras. Efter stoppet nekas varje anrop och Worker:n arbetar inte (3 ms CPU sekunden efter). Sidan når inte `postMessage`. Pausmätningen håller: samma sida på huvudtråden ger 102 ms paus, i Worker:n 1,3 ms. |
| 5. Beroenden, det frysta, klienten | Inga nya, inget fryst ändrat, i `crates/` bara testfilen. |
| 6. Klientens kompilering | **Behöver ett skydd**, fynd 4. |
| 7. Grindar | Se **Bevis**. |

## Fynd

**1 (liten, texten före W2). "Samma bränsle som wasmtime" har två kanter, och de finns också före
taket.**

- Där cranelift ser en storlek på högst 128 som konstant men omskrivningen inte gör det, tar wasmtime
  betalt före instruktionen och prövar inte; omskrivningen tar betalt efteråt och prövar. Efter taket
  gäller det varje sådan storlek i en lokal. Men det gäller redan före taket, utan lokal: en
  `i32.const` följd av ett tomt `block`, eller av ett värde som läggs på och släpps. De fallen skrivs
  om till samma byte i `77ae605`, så det är inte nytt här.
- Mätt mot wasmtime: en frame med en `memory.grow` på 5 sidor som misslyckas kostar 5 mer i klienten
  än i webbvisningen (15 mot 10), både genom ett tomt `block` före taket och genom en lokal efter.
  Författaren nämner bara det senare. En fyllning på 100 genom en lokal efter taket kostar lika i båda.
- "Prövat tidigare" kan ändra utfallet vid den hårda gränsen: en `vy_init` som räknar nästan ända dit
  och sist fyller 100 byte genom ett tomt `block`, och så hamnar strax över gränsen, släpps igenom av
  `vy-cli` men stoppas av webbvisningen. Med `nop` i stället för `block` släpper båda igenom den.
- Sidan vinner inget: webbvisningen är den strängare, och en misslyckad `memory.grow` med okänd
  storlek kostar inga sidor i klienten heller.
- Rättning: säg i hotanalysen och vid `FUNCTION_WORK` att det gäller varje storlek som cranelift ser
  som konstant men omskrivningen inte, före och efter taket, och att ett anrop nära den hårda gränsen
  då kan stoppas i webbvisningen men inte i klienten. Gärna ett test som låser skillnaden efter taket
  (en lokal med 100 och med 5: fyllningen lika, den misslyckade `memory.grow` högst 128 ifrån).

**2 (liten, före W2). Antalet globaler har samma gräns som lokalerna hade.** En sida med 1 000 000
globaler godtas av ABI-kontrollen och körs av `vy-cli`, men webbvisningen vägras av V8: "globals count
of 1000002 exceeds internal limit of 1000000". Omskrivningen lägger till två globaler (sedan W0) och
nu fyra till när en funktion har fler än 49 996 lokaler. Det är samma sorts skillnad som lokalerna i
fynd 5 i 0125. Bestäm före W2 om klienten ska vägra över 999 994 globaler eller om skillnaden skrivs
in i hotanalysen.

**3 (liten, före W2). En sida som kärnan vägrar vid laddningen lämnar sin Worker igång.**
`openWorkerPage` avslutar Worker:n bara när klockan går ut eller vid `close()`. Svarar kärnan att den
vägrar sidan, kastar `openWorkerPage` felet men lämnar Worker:n, med kärnan i den, vid liv. I Node
avslutas inte processen (prövat: igång efter 10 s); i en flik lever Worker:n lika länge som fliken.
Rättning: avsluta Worker:n när laddningen inte lyckas, och ett test för det i `granskning.mjs`.

**4 (backlogg, klienten, utanför PR:en). Klientens kompilering tar kvadratisk tid i antalet hopp
till ett block.** Mätt med ett releasebygge av wasmtime 50.0.1 med klientens inställningar (bränsle,
NaN, utan relaxed SIMD), i en egen crate med rotens `Cargo.lock`, utan klientens LTO:

- 2 000 lokaler och 2 000 `br_if`: 71 ms. Författarens 4,4 s var ett testbygge.
- `br_if` till samma block, med 2 lokaler: 10 000 tar 0,8 s, 40 000 tar 10,5 s och 80 000 (en sida
  på 320 KB) tar 42 s. Lokalerna spelar ingen roll: 20 000 hopp tar 2,7–2,8 s med 200, 2 000 och
  49 999 lokaler.
- Utan bränsle tar 10 000 och 40 000 hopp 24 och 108 ms. Det kvadratiska kommer alltså av bränslet.
- Räknat, inte prövat: en sida på 1 MB omkring sju minuter, en på 8 MiB timmar. SPEC-13.1.4 ger
  300 KB högst 60 ms. Webbvisningen laddar sidan med 80 000 hopp på 78 ms och har sin klocka.
- Skalet kompilerar i flikens process, så fönstret svarar, men fliken står still och en kärna arbetar
  tills fliken stängs. `vy-cli` hänger. `vy-room` kompilerar webbplatsens egen rumsmodul på samma sätt.
- Förslag: en tidsgräns för laddningen i flikens process (skalet avslutar redan flikprocesser), eller
  att ABI-kontrollen vägrar en funktion med fler än några tusen hopp till samma etikett. Lägg ett
  ignorerat test i backloggen nu.

**Rekommendation.** Slå ihop. Före W2: rätta texten om bränslet (fynd 1), avsluta Worker:n när
laddningen vägras (fynd 3) och bestäm vad som gäller för globalerna (fynd 2). Fynd 4 gäller klienten
och hör till backloggen, som ett ignorerat test.

## Efter rättningen

Granskat: `a5415c0`, tre commits ovanpå sidan ovan (`89a1f0d`, `af0d686`, `a5415c0`). I `crates/`
är fortfarande bara `fuel_price_tests.rs` ändrad.

- **Fynd 1 är rättat, med text och test.** Kommentaren vid `Flow` och `FUNCTION_WORK` och
  hotanalysen säger nu var det skiljer, före och efter taket: en fyllning kostar lika men prövas
  tidigare, ett anrop strax över den hårda gränsen stoppas bara i webbvisningen, och en misslyckad
  `memory.grow` kostar sina sidor bara i klienten. Det stämmer med mina mätningar. Att webbvisningen
  annars aldrig är mildare än klienten stämmer också så långt jag kan se: det skulle kräva att
  omskrivningen såg en konstant som cranelift inte ser, och något sådant fall har jag inte hittat,
  varken i 0125 eller här. `review_0126_where_the_rewrite_and_wasmtime_differ` låser alla tre mot
  wasmtime. Vid gränsen kör testet den omskrivna modulen i ett wasmtime utan bränsle, så det är
  omskrivningens egen kontroll som stoppar anropet. Att inte följa hela stacken är ett rimligt val.
- **Fynd 2 är rättat.** I Node laddas min sida med 999 998 globaler, och den med 1 000 000 vägras med
  skälet "the web view cannot show this page". Testet prövar båda gränserna, också med en funktion
  med 49 999 lokaler. Skillnaden står i hotanalysen som känd.
- **Fynd 3 är rättat.** Mitt prov med en vägrad sida avslutas nu efter 3 ms i stället för att hänga.
  Det nya testet kör en vägrad sida, en laddning som klockan stoppar och en stängd sida i en egen
  process, som måste avslutas av sig själv.
- **Fynd 4** gäller klienten och står kvar för backloggen.

**Småsaker kvar, inget före merge.**

- Noteringen `docs/notes/webb-w1.md` anger fortfarande testbyggets tider (4,4 s och över tre
  minuter). I releasebygget är det 71 ms för 2 000 lokaler och 2 000 hopp, men 42 s för 80 000 hopp
  till ett block. Tiden växer kvadratiskt med hoppen, och det kommer av bränslet (fynd 4).
- Två äldre rader i hotanalysen säger mer än som gäller nu: "Omskrivningen prövar där wasmtime
  prövar" och, i tabellen, "en konstant storlek ser den som cranelift gör". Den nya punkten under
  dem säger hur det faktiskt är.
- Ett anrop som slutar över den hårda gränsen utan att stoppas räknas som 64 000 000 i klienten,
  eftersom wasmtime inte kan ha mindre än noll kvar. I webbvisningen räknas det med sitt verkliga
  tal, till exempel 64 000 066. Båda räknar framen som över budget. Limmet kan räkna sådana anrop som
  gränsen, som det redan gör med ett stoppat anrop.

**Grindar efter rättningen.**

- `cargo fmt --all --check`: rent. Clippy för `vy-runtime`: rent med och utan wasmtime. Kärnan för
  wasm32: rent.
- `cargo test -p vy-runtime`: 186 gröna och 1 ignorerat (`review_0116`), utan wasmtime 14. De två nya
  testerna är inte ignorerade.
- `spec_trace.py`: 298 av 298.
- `granskning.mjs`: 17 av 17. `fuel.mjs`: 13 av 13. `browser.mjs` i Chrome 153: 14 av 14.
- Mina prov körde jag om med den nya kärnan, med samma utfall som förut. Sidan som når taket går
  igenom 5 varv och stoppas på det sjätte. Vid den hårda gränsen stoppas sidan med `block` och
  släpps sidan med `nop`.

**Dom efter rättningen.** Slå ihop. Fynd 1–3 är rättade och prövade. Kvar är tre små textrader och
fynd 4, som gäller klienten och hör till backloggen.
