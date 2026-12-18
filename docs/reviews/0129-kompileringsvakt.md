# Granskning 0129 – kompileringsvakten (SPEC-9.3.9)

Granskat: `1cb7fe7` på grenen `klient-kompileringsvakt`, tre commits ovanpå `origin/main` (`6ec5acb`):
`108e01d` (`spec:`), `dc730c0` (vakten) och `1cb7fe7` (noteringen). Jag skrev inte koden och har inte
ändrat i den. Mina mätningar gjorde jag med ett litet program utanför repot: wasmtime 50.0.1 i release
med klientens inställningar (bränsle, kanoniska NaN, utan relaxed SIMD, utan parallell kompilering),
tiden för `Module::new`, en maskin med 2 kärnor. Det ger samma siffror som författarens: 4 096 tomma
`loop` 384 ms, 4 096 `br_if` 204 ms.

**Dom.** Slå ihop efter fynd 1 och meningen i fynd 2. Vakten sitter rätt, räknar det den säger att
den räknar och kostar nästan inget. Men listan är inte hel. Tre former av samma slag räknas inte, och
med dem tar en modul på 132–192 KB som vakten släpper igenom 8 sekunder till över 3 minuter att
kompilera. Det är värre än fallet i 0126 (320 KB, 42 s). Rättningen är liten, och de riktiga sidorna
flyttar sig knappt. Fynd 2 är en annan sorts växt, i minnet, som vakten inte mäter. Där räcker det före
merge att meningen inte lovar mer än vakten håller.

**Vad ändrades.**

- `SPEC.md`: en ny mening, SPEC-9.3.9, i §9.3, i ett eget `spec:`-commit med två ignorerade tester.
- `vy-runtime`: ABI-kontrollens validering räknar 23 sorters instruktioner per funktion. Den tittar på
  opkoden före validatorn, i samma pass. `Runtime::load_with` vägrar en modul över någon av tre
  gränser: 4 096 i en funktion, 2^25 för kvadraterna och 2^17 i modulen. Prövningen görs efter
  hashen, ABI:t, versionen och `memory_max`, innan någon motor startar. Fem nya tester.
- `docs/notes/kompileringsvakt.md`: mätningarna bakom gränserna.

**Spec-id som berörs.** Ny: SPEC-9.3.9. Ingen mening ändras eller tas bort.

**Risk.** Utan vakten kan en sida hålla en flik och en kärna i minuter. Med vakten som den är kan
den det fortfarande, med formerna i fynd 1. Åt andra hållet kan en riktig sida vägras. Den största,
Arena, har 999 av 4 096 i en funktion, och ingen av de 29 modulerna är nära.

**Bevis.**

- `cargo fmt --all --check`: rent.
- `cargo clippy -p vy-runtime --all-targets -- -D warnings`: rent, också med `--no-default-features`.
- `cargo test -p vy-runtime`: 174 gröna och 1 ignorerat (`review_0116`, från förut), bland dem de fem
  `spec_9_3_9_*`. Samma med `--no-default-features`.
- `cargo test -p vy-cli --lib spec_`: de 15 testerna för det frysta och ABI-listningarna är gröna,
  också `spec_d_1_2_the_frozen_text_is_as_it_was_frozen`.
- `python3 tools/spec_trace.py`: 299 av 299.
- `tools/webb-prov`, som tar in `abi_check.rs` genom `#[path]`: `cargo check` rent.
- Inte kört: hela `cargo test --workspace`, modulgrinden, konformansen och prestandagrinden.

**Nya beroenden.** Inga.

**Hotbild.** Bättre, men inte så mycket som meningen säger (fynd 1 och 2).

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| 1. Det frysta | **Orört.** Diffen mot `origin/main` är tom för `docs/SPEC-fryst.txt` och `docs/ABI-*.md`. I `SPEC.md` är den en ny rad mellan SPEC-9.3.8 och SPEC-9.4.1, och §9 är inte fryst. I praktiken ändrar vakten vad en sida kan vara: en modul som det frysta ABI:t godtar kan vägras. Det är godtagbart som klientens eget mått. Inget i §5 eller bilagorna lovar att varje giltig modul kompileras, och klienten vägrar redan giltiga moduler genom wasmtimes egna gränser (50 001 lokaler, granskning 0126). Men det här är det första av klientens mått som vägrar en hel sida för hur dess kod ser ut; de andra prissätter arbete eller lämnar ett lager oritat. Ägarens ombud har redan beslutat om en vakt (noteringen), så jag ser inget nytt beslut som behövs. Ägaren bör veta att listan växer med fynd 1. |
| 2. Räkningen | **Rätt för det den räknar, men inte hel** (fynd 1 och 2). Opkoderna stämmer mot kodningen, och passet gör samma steg som `validate_all`. För alla 29 moduler gav mitt eget program samma tal som noteringen. Linjärt med bränsle, 4 096 / 16 384 i en funktion: `select` 16 / 57 ms, `global.get`/`set` 14 / 55, `i8x16.shuffle` 5 / 22, `ref.func` 24 / 87, `i64.trunc_f64_u` 32 / 151, `i32.rem_s` 23 / 129, `f32.nearest` 86 / 349, `i32.load` 12 / 64, `call` till lika många olika funktioner 0,21 / 1,06 s. `return`, `unreachable` och `return_call` avslutar ett block. Fler av dem kräver något som räknas, utom genom målen i en `br_table` (fynd 1). Testet för opkodstabellen håller tabellen och namnen lika, men säger inget om vad som saknas (fynd 4). |
| 3. Var vakten sitter | **Rätt.** `load_with` prövar före `start`, och kompileringscachen läses i `start`. En träff, också i kod som en äldre klient sparat, kommer alltså aldrig före prövningen och är ingen väg förbi. Den enda andra `Module::new` är `vy-room` (fynd 5). Flikprocessen, `vy-cli` (render, conformance, bench), `vy-publish build` och `vy-dev build` laddar alla genom `Runtime::load`. W0 på `main` räknar men laddar inte genom `load_with`. W1 finns inte på `main`, och den har jag inte prövat. |
| 4. Marginalerna | **Räcker.** Arenas största funktion har 999: 682 `br_if`, 180 `br`, 101 `loop`, 15 `br_table` och 21 bulkminne. Regelmodulen, byggd med `opt-level = 3`, har 1 046. En stor `match` blir en `br_table`, och det som driver talet är gränskontroller och slingor i inlinad kod. En funktion fyra gånger Arenas är möjlig i ett stort spel men ovanlig. `vy-publish build` säger det då, och det rättas genom att funktionen delas. |
| 5. Felet | **Tydligt**, men se fynd 3. |
| 6. Öppen punkt 1 | Se sista avsnittet. |
| 7. Grindar | Se **Bevis**. |

## Fynd

**1 (måste före merge). Tre former av samma slag räknas inte.** Varje rad är en funktion av `n` av
samma sak, och alla moduler godtas av vakten:

| Form | Modul | Räknas | Med bränsle | Utan | Minne |
| --- | --- | --- | --- | --- | --- |
| 1 000 `br_table`, var och en till 128 olika block | 132 KB | 1 000 | 42 s | 0,77 s | 120 MB |
| 2 000 sådana | 264 KB | 2 000 | 197 s | | 230 MB |
| 32 768 `memory.grow` med en storlek ur en lokal | 160 KB | 0 | 28 s | 0,27 s | 590 MB |
| 32 768 `block (param i32)` efter varandra | 192 KB | 0 | 8,5 s | 54 ms | 200 MB |
| 32 768 `block (result i32)` efter varandra | 192 KB | 0 | 8,8 s | 1,8 s | 2,3 GB |
| en `br_table` till 16 384 block med `(result i32)` | 80 KB | 1 | 0,96 s | 0,96 s | 1,6 GB |

- **`br_table`** räknas en gång, hur många mål den än har. Men varje mål är en väg ut, som en `br_if`,
  och tiden växer med kvadraten på antalet vägar. 250 och 500 `br_table` med 128 mål tar 2,3 och
  9,1 s. 500 med 32, 64 och 128 mål tar 0,6, 2,5 och 9,1 s.
- **`memory.grow`** mättes med en konstant, `i32.const 0`, och då är den linjär. Med en storlek ur en
  lokal växer den med kvadraten när bränslet är på, som `memory.fill`: 8 192 tar 2,1 s och 32 768
  tar 28 s.
- **Block med typ**, alltså `block`, `loop` eller `if` med parametrar eller resultat, växer med
  kvadraten när bränslet är på: 8 192 tar 0,67 s och 32 768 tar 8,5 s. Med resultat växer också
  minnet med kvadraten, med eller utan bränsle.
- Rättning:
  - Räkna en `br_table` som antalet mål med standardmålet, eller som antalet olika mål.
  - Räkna `memory.grow` och varje `block`, `loop` och `if` med en annan typ än `0x40`.
  - Allt är en titt på några byte, som förut.
  - De riktiga sidorna flyttar sig knappt. Arena går från 999 till 1 050 i en funktion, eller 1 104
    om varje mål räknas. Kvadraterna går från 3,35 till 3,74 miljoner och modulen från 14 217 till
    omkring 15 000. Sidorna har inget block med typ (regelmodulen har två) och högst två
    `memory.grow`.
  - Vid gränsen håller det: 4 096 `memory.grow` tar 0,63–0,76 s, ungefär som `call_indirect`, och
    4 096 block med parameter 0,29 s. 128 mål i 32 `br_table` tar 0,14 s.
  - Ändra meningen, och testet `the_count_is_of_the_instructions_named` om varje mål räknas (där har
    en `br_table` fyra mål till samma block). Lägg ett test per form.

**2 (före merge: meningen. Ett mått kan vänta). Minnet växer med lokaler gånger block, och det räknas
inte.**

- 16 000 lokaler som läses efter 16 384 tomma `block`, 172 KB och inget som räknas: 2,2 s och 1,0 GB.
- 16 000 lokaler efter 4 096 `br_if`, alltså vid gränsen: 6,8 s och 1,8 GB, och 5,4 s utan bränsle.
- Tiden och minnet växer med produkten: fyra gånger så många lokaler ger fyra gånger så mycket minne.
  wasmtime tar 50 000 lokaler, så en modul på några hundra KB når flera GB.
- Det har inte med bränslet att göra, och vakten mäter det inte. Men SPEC-9.3.9 säger att gränserna
  håller kompileringen så att "en liten modul inte kan ta sekunder eller minuter", och det gör de inte,
  inte heller efter fynd 1.
- Flikprocessen har ett tak för minnet bara i Windows: jobbet har `memory_max` plus 1 GB. I Linux och
  macOS kan kompileringen ta allt minne maskinen har.
- Rättning, en av två:
  - (a) Ett mått till, till exempel per funktion antalet lokaler och parametrar gånger antalet
    `block`, `loop`, `if`, `else`, `br_if` och mål i en `br_table`. Arena har som mest 108 000, och
    de två formerna ovan har 1,3 × 10^8 och 2,6 × 10^8.
  - (b) Att meningens sista led säger vad gränserna håller, alltså tiden som växer med kvadraten på
    det som räknas, och att resten står som öppet i noteringen.
- Jag föreslår (b) nu, och (a) eller skyddet i sista avsnittet före en publik lansering.

**3 (liten). En författare får veta det redan vid `vy-publish build`.** Noteringen säger att det inte
syns förrän klienten vägrar sidan. Men `vy-publish build` laddar modulen genom `Runtime::load` för
framekontrollen och vägrar med vaktens fel, och `vy-dev build` skriver felet som en varning. Det som
saknas är `check-abi`, som säger OK om en modul som klienten vägrar; en rad med talen där vore billig.
Felet är tydligt. Men "function 6" är ett index räknat med importerna. Funktionens namn ur
namnsektionen, när det finns, och ett råd att dela funktionen vore bättre.

**4 (liten). Testet håller tabellen mot namnen men inte listan mot wasmtime.** GC och undantag
validerar i ABI-kontrollen men kompileras inte av klientens wasmtime, som saknar `gc`. Slås det på,
eller kommer nya instruktioner med en ny wasmparser, märker inget test att de måste mätas. Två billiga
tester skulle göra det: ett som väntar sig att klientens motor vägrar en modul med `struct.new` och
`try_table`, och ett som klassar varje `Operator` utan en gren för "allt annat".

**5 (backlogg). `vy-room` har ingen vakt.** Jag håller med noteringen. Regelmodulen kommer från
sidans egen server. En server som tar emot andras moduler behöver samma vakt och samma skydd som i
sista avsnittet.

## Öppen punkt 1: sekunderna för stora moduler

Jag föreslår en tidsgräns för laddningen och ett minnestak för flikprocessen, inte en gräns för kodens
storlek:

- **Tidsgräns.** Huvudprocessen avslutar en flikprocess vars laddning tar mer än till exempel 10 s
  och visar ett fel. Skalet avslutar redan flikprocesser, och Arena kompileras på omkring 1 s.
- **Minnestak.** En tidsgräns räcker inte för minnet: 32 768 `block (param i32) (result i32)`, 96 KB,
  tog 2,3 GB på 1,5 s. Windows har redan jobbets tak. Linux och macOS behöver ett eget under laddningen, till exempel `RLIMIT_DATA` i Linux.
  wasmtimes reserverade adressrymd gör att `RLIMIT_AS` inte går att använda.
- **Varför inte en storleksgräns?** Den tar bara bort det linjära. Den skulle behöva ligga under
  1 MB för att få ner 12 s, och den stoppar inte formerna i fynd 1 och 2: 132 KB räckte för 42 s.
  Tidsgränsen och taket tar också de former som ingen har mätt än, och fynd 1 och 2 visar att sådana
  finns.
- **Behåll vakten** som första steg: den ger samma svar vid `vy-publish build` och i varje klient,
  och den ger författaren ett tydligt fel i stället för en flik som stängs.

**Rekommendation.** Slå ihop efter fynd 1 och meningen i fynd 2. Fynd 3–5 kräver inget före merge.
För öppen punkt 1 föreslår jag tidsgräns och minnestak, före en publik lansering.

## Efter rättningen

Granskat: `294c506`, fyra commits ovanpå sidan: `6c6b354` (`spec:`), `c48df27` (vakten),
`c9e4311` (`check-abi`) och `294c506` (noteringen). Jag har inte ändrat i koden.

**Dom.** Slå ihop, men bara tillsammans med grenen som bygger tidsgränsen och minnestaket, inte
före. Fynd 1, 3 och 4 är rättade. Fynd 2 är rättat i meningen, men meningen lovar nu något som
klienten inte gör än (villkoren nedan).

- **Fynd 1 är rättat.**
  - En `br_table` räknas nu en gång för varje mål, standardmålet medräknat. `memory.grow` räknas
    också. Ett `block`, en `loop` eller ett `if` med typ räknas en gång till.
  - Jag körde grenens `vy-cli check-abi` på mina former från förut, och alla vägras:
    - 1 000 `br_table` med 128 mål räknas till 128 000.
    - 32 768 `memory.grow` eller block med typ räknas till 32 768.
    - En `br_table` till 16 384 block med resultat räknas till 32 768.
    - 4 097 `memory.grow` räknas till 4 097, och 2 049 `loop (result i32)` till 4 098.
  - Vid gränsen godtas de: 4 096 `memory.grow`, 4 096 `block (result i32)` och 31 `br_table` med
    128 mål (3 968).
  - Tiden vid gränsen mätte jag med samma former i första omgången: 4 096 `memory.grow` 0,63–0,76 s
    och 4 096 block med parameter 0,29 s. Det stämmer med författarens mätning, där `call_indirect`
    är värst. Mitt mätprogram byggde jag inte om nu, för disken räckte inte.
- **De riktiga sidorna** godtas alla 28 av `check-abi`. Arena har 1 104 i en funktion, 4 010 501
  i kvadrat och 15 457 sammanlagt, samma som noteringen. Marginalen är 3,7 gånger.
- **Fynd 3 är rättat.**
  - `check-abi` skriver talen och gränserna på första raden. Vägrar klienten modulen slutar
    utskriften med klientens fel, ord för ord, och koden är 1.
  - Felet namnger funktionen ur namnsektionen, inom citattecken och kortat till 80 tecken; tecken
    som inte syns skrivs som escape. Det säger också vad som ska ändras: "Split the function into
    smaller ones".
- **Fynd 4 är rättat.**
  - Testet tar alla 618 operatorer ur wasmparsers `for_each_operator!`. Jag körde testets listor och
    makro i en egen liten crate. Där går det igenom.
  - När jag tog bort `MemorySize` ur listan över det som inte räknas föll testet med
    `operators not yet counted or not: [("mvp", "MemorySize")]`. En wasmparser med en ny operator
    fäller alltså testet. Ändras makrots form slutar testet kompilera.
  - Min premiss var delvis fel: klientens wasmtime kompilerar `ref.i31`, `i31.get_s`, `i31.get_u`,
    `ref.eq` och `extern.convert_any`. Författaren mätte dem linjära, och testet håller det.
- **Fynd 2 och meningen.**
  - SPEC-9.3.9 säger nu att gränserna bara håller den del av tiden som växer snabbare än antalet.
    Resten, alltså tid i proportion till storleken och minne av lokaler gånger block, "hålls av
    flikprocessens tidsgräns och minnestak för laddningen".
  - Det finns inte än. Ingen laddning har en tidsgräns, och ett minnestak finns bara i Windows
    (jobbet). Min form med 16 000 lokaler och 16 384 block (1,0 GB) räknas fortfarande till 0 och
    godtas, som väntat.
  - Det är godtagbart på tre villkor:
    1. Grenen slås ihop tillsammans med grenen för tidsgränsen och taket, aldrig ensam.
    2. Den grenen ger ett tak i alla tre systemen, eller så säger meningen var det gäller. Linux har
       `RLIMIT_DATA`. macOS håller inte `RLIMIT_DATA` för minne som mappas, och det är där
       wasmtime och allokatorn tar sitt, så där behövs ett annat sätt.
    3. Gärna ett ignorerat test här för en laddning som når tidsgränsen och en som når taket. Då
       syns luckan i backloggen om ordningen glider, som när specen annars kommer före koden.
- **Små saker, inget före merge:**
  - Kommentaren över `NOT_COUNTED` hänvisar till
    `spec_9_3_9_the_clients_engine_compiles_no_gc_or_exceptions`. Testet heter
    `spec_9_3_9_what_the_client_compiles_of_gc_and_exceptions`.
  - `check-abi` skriver `ABI 1.0: OK` före vägran. Sista raden och koden 1 är rätt, men en läsare
    kan stanna vid OK. En modul utan något som räknas får "0 in function 0".
  - Opkodstabellen hålls mot listorna av ett fall per instruktion som räknas och av sidorna, inte
    operator för operator. Det räcker så länge ett nytt namn i listan kommer med sitt fall.

**Bevis.**

- `cargo fmt --all --check`: rent.
- `cargo clippy -p vy-runtime -p vy-cli --all-targets -- -D warnings`: rent. `vy-runtime` med
  `--no-default-features`: rent.
- `cargo test -p vy-runtime`: 178 gröna och 1 ignorerat (`review_0116`, från förut), bland dem nio
  `spec_9_3_9_*`.
- `cargo test -p vy-cli --test bin`: 5 gröna, också `spec_9_3_9_check_abi_refuses_what_the_client_refuses`.
- `cargo test -p vy-cli --lib abi_doc::tests`: 16 gröna, det frysta och listningarna.
- Diffen mot `5d965cc` är tom för `docs/SPEC-fryst.txt` och `docs/ABI-*.md`, och meningen står kvar
  i §9.3.
- `python3 tools/spec_trace.py`: 299 av 299.
- `tools/webb-prov`: `cargo check` rent.
- Inte kört: hela `cargo test --workspace`, modulgrinden, konformansen och prestandagrinden.

**Rekommendation.** Slå ihop tillsammans med grenen för tidsgränsen och minnestaket, med villkoren
under fynd 2.
